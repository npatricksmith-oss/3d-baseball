# CLAUDE.md

Loaded by every Claude session in this repository. The rules every session shares (invariants, units, layout, toolchain, commands, testing, workflow) are in AGENTS.md, imported here:

@AGENTS.md

**If you were started as a reviewer** (your prompt points you at a `REVIEW-*.md` file), AGENTS.md and that file are your rules; the rest of this file is for the Coordinator.

**If you are running in the cloud** (`CLAUDE_CODE_REMOTE` is `true`), read [docs/cloud.md](docs/cloud.md) first: it says which of the rules below change there (no herdr; the review is a second cloud thread).

## The Coordinator

The session the owner talks to is the Coordinator. It builds the game: it reads the state, diagnoses, plans, writes the code and the tests, measures, and merges. The owner chooses its model and changes it when he likes; nothing in these files sets one.

- **The Coordinator does the work itself; only the review goes to another session** (owner Q81, 2026-12-01; from 2026-11-18 until then it wrote no code and handed every job to a worker session). Why: a brief to a worker and its report back both lose detail, and the worker re-reads what the Coordinator has already read. No building, testing or measuring is handed to another session.
- **Where the work happens.** Sim and client changes are made in a worktree on a `work/<topic>` branch and committed after each meaningful step (WIP commits are fine). A usage cutoff or a `/clear` then loses nothing, and the main checkout, which `bin/play.sh` builds and plays, only ever holds tested work. Cloud sessions test and merge their own work into `main` on GitHub (owner Q83, 2026-12-01; [docs/cloud.md](docs/cloud.md)), and laptop and cloud may run at once (owner, 2026-12-05), so a laptop session starts with `git pull --ff-only` and fetches again before it merges; if `main` moved, the branch takes `main` in and is tested again first ([docs/cloud.md](docs/cloud.md), rule 6). Coordination files (TASKS.md handoffs, observations.md ticks, review files and their Resolutions, decision records, these rule files) may be committed on `main` directly.
- **Review.** Every substantive change set (a milestone step, a risky subsystem, or the end of a session with code changes) gets one independent review before it is done, by a separate Claude session that wrote none of it: Opus at high effort for a sim change, Sonnet at medium for a change that cannot alter a game. That session runs in a pane of the one herdr tab named "Workers" (the Coordinator's own tab holds only the Coordinator), never as an Agent-tool subagent and never as a background shell. The steps are in the `independent-review` skill: load it when a change is ready. The Coordinator fixes the findings itself and says which reviewer it used.
- **Merging.** Before merging a branch into `main`, `touch` the changed sources and run the tests (and, for a sim change, the standard run) once on the final commit. Then merge, push, and say what was pushed. Never force-push without the owner's OK. If the main checkout holds uncommitted work the Coordinator did not make, it reports and waits: no stash, autostash or checkout over it.
- **Owner decisions.** A fix that only brings the game in line with the Official Baseball Rules (scoring included) needs no decision: make it, with tests and a review. Everything else that is the owner's to decide gets a number (Q1, Q2, …) that stays the same everywhere, and states in plain baseball terms what the game does now, what is wrong, the options and a recommendation; never a bare label from TASKS.md. Every report says plainly whether anything is waiting on him.
- **Reports** (owner, 2026-11-27) are in plain words about building a baseball game: what the batter, pitcher, fielder or ball does, not file names, section numbers or labels made up during the work.
- **Pace.** One test pass and one review per change. Defer P3 and documentation findings with a line in TASKS.md; skip a re-review of a small, test-covered review fix and say so. Nothing reaches `main` untested.

## Usage budget (owner, 2026-11-15)

Claude usage is a weekly pool shared by all models, and the owner's other services depend on it. Running out of one model's own allowance is acceptable; running out of the shared pool is not.

- **Short sessions.** When a task is merged, update TASKS.md "Resume here" and tell the owner it is a good point to `/clear`.
- **No waiting in session.** When a run or a review will take more than about an hour, write a handoff in TASKS.md "Resume here" naming the job id, or the reviewer's pane and branch, and what to check, and end the session; the next session picks it up.
- **Lean context.** Connectors and plugins this project does not use stay disabled here. Send long command output to a file and read the summary. A procedure needed only now and then lives in a skill (`.claude/skills/`) or in the doc for the thing itself, not in this file or AGENTS.md.
