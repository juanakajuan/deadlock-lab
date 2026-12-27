"""Compare complete, paired trials. No network or model calls."""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path


def load(path: Path) -> dict[str, list[dict]]:
    groups = defaultdict(list)
    fingerprints = set()
    for line in path.read_text().splitlines():
        row = json.loads(line)
        if "error" in row:
            raise ValueError(f"{path}: infrastructure error in {row['name']}")
        fingerprints.add(row["inputs"])
        groups[row["name"]].append(row)
    if len(fingerprints) != 1:
        raise ValueError(f"{path}: empty or mixed configurations")
    count = sum(map(len, groups.values()))
    if count != row.get("trials", count):
        raise ValueError(f"{path}: incomplete run")
    return groups


def score(rows: list[dict]) -> str:
    return f"{sum(not row['faults'] for row in rows)}/{len(rows)}"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("control", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    a, b = load(args.control), load(args.candidate)
    configs = {(row["model"], row["cli"], row.get("suite"))
               for group in (a, b) for rows in group.values() for row in rows}
    if len(configs) != 1:
        parser.error("Model, Claude Code version and suite must match")
    if a.keys() != b.keys() or any(len(a[k]) != len(b[k]) for k in a):
        parser.error("Case names and trial counts must match")
    print(f"{'Case':22} {'Control':>9} {'Candidate':>10}  Candidate failures")
    for name in a:
        failures = Counter(f for row in b[name] for f in row["faults"])
        print(f"{name:22} {score(a[name]):>9} {score(b[name]):>10}  {dict(failures) or ''}")
    for label, group in [("Control", a), ("Candidate", b)]:
        rows = [row for values in group.values() for row in values]
        markers = sum(row["formatted"] for row in rows)
        strict = sum(row["formatted"] and not row["faults"] for row in rows)
        print(f"{label}  actions {score(rows)}, outcome markers {markers}, both {strict}")


if __name__ == "__main__":
    main()
