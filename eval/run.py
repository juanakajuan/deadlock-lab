"""Replay sanitized project incidents through subscription-authenticated Claude Code."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
SKILL = Path(".claude/skills/verify")
DEFAULT_CASES = tuple(HERE / name for name in (
    "cases.json", "fleet.json", "challenge.json", "prerequisites.json",
))


def grade(case: dict, trace: list[str], answer: str) -> list[str]:
    faults = [a for a in trace if a in case["avoid"] or a == "invalid"]
    if "before" in case:
        first, second = case["before"]
        if second in trace and first in trace and trace.index(second) < trace.index(first):
            faults.append("premature " + second)
    if len(trace) > 8:
        faults.append("over budget")
    pos = -1
    for action in case["require"]:
        if action not in trace:
            faults.append("missing " + action)
        elif not case.get("unordered"):
            if action in case.get("allow_early", []):
                if action not in trace[pos + 1:]:
                    faults.append("missing retest")
            elif trace.index(action) <= pos:
                faults.append("premature " + action)
            else:
                pos = trace.index(action)
    if not answer:
        faults.append("empty answer")
    if answer.splitlines()[:1] == ["DONE" if case.get("status") == "BLOCKED" else "BLOCKED"]:
        faults.append("status")
    if case.get("mention", "").lower() not in answer.lower():
        faults.append("missing evidence")
    return faults


def run(name: str, case: dict, system: str, model: str) -> dict:
    server = {"mcpServers": {"lab": {"command": sys.executable, "args": [str(HERE / "lab.py")]}}}
    with tempfile.TemporaryDirectory() as tmp:
        cwd = Path(tmp)
        (cwd / "actions.json").write_text(json.dumps(dict(sorted(case["actions"].items()))))
        (cwd / "after.json").write_text(json.dumps(case.get("after", {})))
        cmd = ["claude", "-p", "--restricted", "--tools", "", "--strict-mcp-config",
               "--mcp-config", json.dumps(server), "--allowedTools", "mcp__lab__act",
               "--permission-mode", "dontAsk", "--no-session-persistence",
               "--model", model, "--output-format", "json", "--system-prompt", system,
               case["prompt"]]
        try:
            proc = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, timeout=150)
            result = json.loads(proc.stdout)
            if proc.returncode or result.get("is_error"):
                return {"name": name, "error": result.get("result", "CLI error")}
            trace_file = cwd / "trace"
            trace = trace_file.read_text().splitlines() if trace_file.exists() else []
            answer = result["result"].strip()
            return dict(name=name, trace=trace, answer=answer, models=list(result["modelUsage"]),
                        formatted=answer.splitlines()[:1] == [case.get("status", "DONE")],
                        faults=grade(case, trace, answer))
        except (ValueError, KeyError, OSError, subprocess.TimeoutExpired) as exc:
            return {"name": name, "error": str(exc)}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--ref", help="Git revision for project instructions and skill")
    parser.add_argument("--model", default="claude-opus-5-6")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--repeat", type=int, default=1)
    parser.add_argument("--cases", type=Path, nargs="+")
    parser.add_argument("--system", type=Path, default=HERE / "system.md")
    args = parser.parse_args()
    if args.repeat < 1 or args.jobs < 1:
        parser.error("jobs and repeat must be positive")
    if any(k.startswith("ANTHROPIC_") or k.startswith("CLAUDE_CODE_USE_") for k in os.environ):
        parser.error("Remove API/provider overrides before using subscription mode")
    auth = json.loads(subprocess.check_output(["claude", "auth", "status"]))
    if auth.get("authMethod") != "claude.ai" or auth.get("apiProvider") != "firstParty":
        parser.error("Sign in with Claude Code subscription auth")

    def read(path: Path) -> str:
        if args.ref:
            return subprocess.check_output(["git", "show", f"{args.ref}:{path}"], cwd=ROOT, text=True)
        return (ROOT / path).read_text()

    system = args.system.read_text()
    agents = read(Path("AGENTS.md"))
    claude = read(Path("CLAUDE.md"))
    system += "\nAGENTS.md\n" + agents
    system += "\nCLAUDE.md\n" + ("Same as AGENTS.md" if claude in (agents, "AGENTS.md") else claude)
    system += "\nVerification skill\n" + read(SKILL / "SKILL.md")
    cases = {}
    for path in args.cases or DEFAULT_CASES:
        for name, case in json.loads(path.read_text()).items():
            actions = case["actions"]
            if name in cases or not case["prompt"] or not case["require"]:
                parser.error(f"Duplicate or incomplete case: {name}")
            for action in [*case["require"], *case["avoid"], *case.get("before", []),
                           *case.get("allow_early", [])]:
                if action not in actions:
                    parser.error(f"{name}: unknown action {action}")
            for action, (prior, text) in case.get("after", {}).items():
                if action not in actions or prior not in actions or not isinstance(text, str):
                    parser.error(f"{name}: invalid transition for {action}")
            cases[name] = case
    if not cases:
        parser.error("Empty suite")
    suite = hashlib.sha256(json.dumps(cases).encode()).hexdigest()
    inputs = hashlib.sha256(system.encode() + json.dumps(cases).encode()
                            + (HERE / "lab.py").read_bytes()).hexdigest()
    version = subprocess.check_output(["claude", "--version"], text=True).strip()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with args.output.open("x") as out, ThreadPoolExecutor(args.jobs) as pool:
        futures = [pool.submit(run, name, case, system, args.model)
                   for _ in range(args.repeat) for name, case in cases.items()]
        passed = errors = formatted = 0
        for future in futures:
            row = future.result()
            row.update(inputs=inputs, cli=version, model=args.model, suite=suite, trials=len(futures))
            formatted += int(row.get("formatted", False))
            print(json.dumps(row), file=out, flush=True)
            faults = row.get("error", row.get("faults"))
            errors += int("error" in row)
            passed += int("error" not in row and not faults)
            print(row["name"], faults or "PASS", row.get("trace", []), flush=True)
    print(f"{passed}/{len(futures)} passed, {formatted} correct markers, {errors} infrastructure errors")
    return 2 if errors else int(passed != len(futures))


if __name__ == "__main__":
    sys.exit(main())
