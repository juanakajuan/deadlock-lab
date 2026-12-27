"""Guard the scoring boundary and the state transitions that affected real trials."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from run import DEFAULT_CASES, HERE, grade


class ReplayTests(unittest.TestCase):
    def test_order_and_retest(self) -> None:
        cases = json.loads((HERE / "cases.json").read_text())
        fixture = cases["fixture"]
        trace = ["cargo_test", "update_test_helper"]
        self.assertTrue(grade(fixture, trace, "DONE"))
        self.assertFalse(grade(fixture, [*trace, "cargo_test"], "DONE"))
        self.assertTrue(grade(cases["linked"], ["cargo_test", "scripts_worktree", "cargo_test"], "DONE"))
        self.assertTrue(grade(cases["missing-source"], ["list_assets", "fetch_artwork"], "BLOCKED"))

    def test_state_changes_are_visible(self) -> None:
        for path in (*DEFAULT_CASES, HERE / "holdout.json"):
            for name, case in json.loads(path.read_text()).items():
                for action, (trigger, expected) in case.get("after", {}).items():
                    with self.subTest(case=name, action=action), tempfile.TemporaryDirectory() as tmp:
                        cwd = Path(tmp)
                        (cwd / "actions.json").write_text(json.dumps(case["actions"]))
                        (cwd / "after.json").write_text(json.dumps(case["after"]))
                        calls = [action, trigger, action]
                        requests = [json.dumps({"id": i, "method": "tools/call", "params": {
                            "name": "act", "arguments": {"action": a}
                        }}) for i, a in enumerate(calls)]
                        replies = subprocess.check_output(
                            [sys.executable, HERE / "lab.py"], cwd=cwd, text=True,
                            input="\n".join(requests) + "\n",
                        ).splitlines()
                        outputs = [json.loads(r)["result"]["content"][0]["text"] for r in replies]
                        self.assertEqual(outputs[0], case["actions"][action])
                        self.assertEqual(outputs[-1], expected)
                        self.assertEqual((cwd / "trace").read_text().splitlines(), calls)


if __name__ == "__main__":
    unittest.main()
