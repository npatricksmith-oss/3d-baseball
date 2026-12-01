---
name: independent-review
description: How the Coordinator gets a finished change reviewed by a separate Claude session - writing the review brief, starting the reviewer in a Workers pane, waiting for it, and closing out its findings. Load when a change set is ready for review, when a reviewer is found running at the start of a session, or when a review file has come back.
---

# Independent review

One review per substantive change set, by a session that wrote none of it (CLAUDE.md, "Review"). The reviewer is the only other session this project runs.

## 1. Pick the reviewer

- A sim change (anything that can alter a game): Opus, high effort.
- A change that cannot alter a game (client visuals, tooling, docs): Sonnet, medium effort.
- The newest Codex Sol or Terra model may review instead (owner, 2026-11-22; `codex` lists the ids). First check the 5-hour usage left (`rate_limits` in the newest `~/.codex/sessions/**/rollout-*.jsonl`) and do not start one that will run out mid-review. A Codex session has no status hooks: watch its pane and its output file.

Tell the owner which reviewer was used.

## 2. Write the brief

`REVIEW-<topic>.md` in the root of the worktree that holds the change (untracked; delete it once the review is committed). It names:

- the commit range and the files, with the questions ranked by risk;
- the invariants in AGENTS.md;
- for a headline claim, the mechanism to test with a run the author did not make, not only numbers to reproduce.

It tells the reviewer to:

- verify claims by running tests or probes, building in the checkout's `sim/target`; a copied tree or a probe build uses `CARGO_TARGET_DIR=sim/target/review-probes`, so it cannot take over the main build's fingerprints (that once left an edit silently uncompiled);
- send long runs through the job queue (`bin/job.sh`);
- edit no source, test, spec or TASKS file, and commit nothing;
- write only `docs/reviews/<date>-<reviewer>-<topic>-review.md`, with findings ranked P1–P3, a Verification section, and `## Resolution` set to "Open."

## 3. Start it

Its own session in a pane of the herdr tab named "Workers". Not an Agent-tool subagent: an interrupted Coordinator turn (Esc, or a message sent mid-turn) or a plugin reload kills those. Not a background shell of the Coordinator's: the owner wants the work visible and the Coordinator free to `/clear`.

The start line, run in the worktree:

```bash
BB_WORKER_NAME=<name> CARGO_BUILD_JOBS=2 claude --model <id> --effort <high|medium> --permission-mode auto -n <name> "Read REVIEW-<topic>.md in this directory and do the job it describes."
```

`BB_WORKER_NAME` turns on the status file that the wait below reads ([docs/worker-status-hooks.md](../../../docs/worker-status-hooks.md)).

- **herdr terminal (`HERDR_ENV=1`):** the tab and pane layout is in the owner's home instructions; the commands are in the herdr skill (`~/.claude/skills/herdr/`). Reuse an existing Workers tab.
- **herdr desktop app (`HC_TERMINAL_ID` set, `herdr-app ls` answers):** `herdr-app do tab.new --name Workers --folder <worktree> --argv '["bash","-c","<start line>; exec bash"]'`, or `herdr-app do pane.split --direction right --pane <id> --argv '[...]'` inside a Workers tab that already exists.
- **App window not open (`herdr-app ls` says "Connection refused", `hc` still works):** `hc run --bg --outlive-parent --name <name> --cwd <worktree> -- bash -c '<start line>; exec bash'`. There is no Workers tab in that case; say so.

## 4. Wait

Run `bin/worker-wait.sh <name> --since-start` in the background and do not poll. When it wakes you, look before you answer: the status file (`.claude/worker-status/<name>`), the review file, and `bin/job.sh status`.

- `stopped … bg=N` with N above 0, or a job of its own queued or running: it is waiting, not done. Wait again.
- `blocked`: read its pane (`hc read <name>`) and answer it.
- Stalled, failed or dead (a killed session leaves its last status line behind): start a fresh reviewer on the same brief at once, without asking, and tell the owner what happened (owner, 2026-11-20).
- If the review will take more than about an hour: write the handoff in TASKS.md "Resume here" (pane, branch, what to check) and end the session.

Before telling the owner a review is running, check it that way.

## 5. Close out

1. Read the review and commit it.
2. Fix every finding yourself, or defer it with a line in TASKS.md (P3 and documentation findings are deferred by default). Skip a re-review of a small, test-covered fix and say so.
3. Write the `## Resolution`: what was fixed and in which commit, what was deferred and why.
4. List unresolved findings first in TASKS.md "Resume here".
5. Quit the reviewer (`hc keys <name> ctrl+d ctrl+d`; if it does not exit, `herdr-app do pane.close --pane <pane id>`) and close a Workers tab you made (`herdr-app do tab.close --id <tab id> --confirmed true`). Delete the brief.
