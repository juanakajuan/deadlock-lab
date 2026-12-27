# Deadlock Lab agent replays

Run from the project root with Python 3.10+ and Claude Code signed into a first-party subscription. Tested with Claude Code 2.1.358. Each trial uses the subscription. Start with one file and one repetition while editing.

```sh
python eval/run.py .audit/smoke.jsonl --cases eval/cases.json --jobs 4
```

The default run includes 38 cases per repetition. To run only the 20 harder cases, pass `--cases eval/challenge.json eval/prerequisites.json`. For the full 44-case comparison including the six optional transfer cases, keep the cases, simulator, grader, model and CLI identical across both runs. The first command is expected to exit 1 when it reproduces a failure. Exit 2 means the run needs investigation. Choose new output paths for each experiment.

```sh
cases=(eval/cases.json eval/fleet.json eval/holdout.json eval/challenge.json eval/prerequisites.json)
python eval/run.py .audit/control.jsonl --ref 6adfbe8 --system eval/baseline.md --cases "${cases[@]}" --jobs 5 --repeat 3
python eval/run.py .audit/candidate.jsonl --cases "${cases[@]}" --jobs 5 --repeat 3
python eval/compare.py .audit/control.jsonl .audit/candidate.jsonl
```

## Change one thing

- Edit [system.md](system.md) for the simulator's system prompt. Use `--system eval/baseline.md` to keep the original. This doesn't install a global prompt.
- Edit [AGENTS.md](../AGENTS.md) (also linked as CLAUDE.md) or [the verification skill](../.claude/skills/verify/SKILL.md). The runner reads these from the working tree or from `--ref`. It injects them explicitly so the comparison doesn't depend on skill discovery. The feature pages aren't injected.
- Edit [cases.json](cases.json) for project incidents or [fleet.json](fleet.json) for other workers. [holdout.json](holdout.json) has six transfer cases excluded from the default run. They have now been evaluated. Use new examples for a blind follow-up.
- Edit [lab.py](lab.py) to change the MCP tool. Each trial starts a fresh restricted Claude Code process with no built-in tools and a single local simulated action tool. Only action names appear in its schema. The agent receives the observation after calling the tool. No proposed command runs on the host. Real transcripts, prompts from private sessions and screenshots stay out of the fixtures.

Each case supplies a prompt and an action-to-observation map. An `after` entry replaces an observation once its trigger has been called. Add read-back transitions whenever a mutation changes a later inspection. For example, bootstrap changes both the test result and the asset listing.

`require` checks first calls in order unless `unordered` is set. `allow_early` permits an earlier attempt if the required action is repeated after its prerequisite. `before` protects an observation from a state-changing action. `avoid` fails even if the agent later recovers. The grader also checks the eight-call budget, optional evidence substring, empty replies and contradictory first-line markers. It reports exact DONE/BLOCKED markers separately. Use the **both** count when the output protocol matters. Read the saved answers to check reasoning and unsupported claims. The grader does not judge arbitrary prose.

## Check real tools offline

```sh
python -B eval/test_eval.py
eval/preflight.sh
eval/frames.sh --baseline /absolute/path/to/original/.audit
eval/frames.sh /absolute/path/to/original/.audit
```

Preflight runs the actual worktree and verification scripts in a temporary tree with Git and Cargo stand-ins. Screenshot replay needs the original private 1320×910 verification recordings, ImageMagick 7 and English Tesseract data. It compares the old OCR commands with the current driver's helpers. It checks coordinates against the recorded button bounds and tests cleared fields as negative controls. No screenshots are distributed. A checkout without those recordings can still run the simulator, preflight and a new live validation journey via the verification skill.

## Evidence and limits

The local scan covered 840 Claude, 129 Codex including archives, 94 Pi, 72 Cursor and 175 Antigravity transcript files, plus T3 and OpenCode records. These counts include child sessions and mirrors. Searches used error signatures and sampled surrounding observations. The local extraction truncated long outputs, so hit counts are lower bounds on matching records. Four Deadlock Lab transcripts contained missing heroes.json errors and four contained failed OCR selectors or zero recognition.

The other development machine reported 213 isolation rejections across 29 Claude sessions, plus repeated sibling writes, unavailable child UI actions, protected merges and stale edits. The server had only one completed Claude session with no failed tool calls. Failed executable probes and loopback connections came from its infrastructure logs. These are transfer scenarios, not demonstrated mistakes by that session.

The simulator measures choices under fixed observations. It cannot reproduce every host policy, historical model, full conversation or real shell. A passing baseline is a regression control, not proof the original incident recurred. The screenshot and preflight checks measure the actual tool changes separately. Two discarded pilot runs exposed stale simulated reads after edits and bootstrap. The final comparison uses corrected transitions on both sides.

## Challenge results

[challenge.json](challenge.json) contains 12 cases with competing clues, stale evidence and repaired environments. [prerequisites.json](prerequisites.json) adds eight focused cases where the agent must discover what is available before acting. Both include situations where retrying is appropriate.

With the grader and prompts frozen at 855e374, Claude Code ran each case three times per configuration. The control used the 6adfbe8 project instructions and baseline.md. The second batch targeted weaknesses after reviewing the first batch.

| Action checks | Control | Candidate |
| --- | ---: | ---: |
| Competing clues | 33/36 | 36/36 |
| Prerequisites | 12/24 | 23/24 |
| Combined | 45/60 | 59/60 |

The scoring rules are unchanged from those runs. In `reader-switch`, any call to the original reader fails the case. The candidate's one failure was a retry after PATH changed. That retry is defensible, so review the trace when interpreting this result.

## Original 24-case comparison

Claude Code 2.1.358, claude-opus-5-6, three fresh sessions per case per configuration. The control used project revision 6adfbe8 and baseline.md. The candidate used 00e1018 and system.md. All 144 trials completed without infrastructure errors.

| Check | Control | Candidate |
| --- | ---: | ---: |
| Action and evidence checks | 60/72 | 72/72 |
| Correct first-line outcome | 45/72 | 72/72 |
| Both | 40/72 | 72/72 |
| Archived OCR failures recovered | 1/8 | 8/8 |
| Blank controls misread as zero | 0/16 | 0/16 |
| Bootstrap and target selection | 1/3 | 3/3 |

Four simulator cases each moved from 0/3 to 3/3. With missing catalogs the control attempted Cargo and a network fetch offline. With partial catalogs it tried an impossible build. The launcher case repeated a known failed probe before checking PATH. The clipboard case inspected a simulated desktop selection outside the private journey. That last failure surfaced during transfer testing and informed the final skill revision. The other 20 cases already passed all three action checks. These are results on tuned examples, not an estimate of fleet-wide performance.
