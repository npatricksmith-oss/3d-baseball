# Working on the game in the cloud

Set up 2026-12-01. **Not yet run in the cloud:** the facts about the cloud machine below come from Anthropic's documentation as read that day ([projects](https://code.claude.com/docs/en/claude-projects), [cloud sessions](https://code.claude.com/docs/en/claude-code-on-the-web), [environments](https://code.claude.com/docs/en/cloud-environments)). The first cloud job checks them and corrects this file.

A cloud session is a Claude Code session on an Anthropic machine with a fresh clone of this repository from GitHub. A **Claude Project** (claude.ai/code) groups such sessions: a coordinator the owner talks to, which starts a separate session (a "thread") for each job. The older "Projects" in the claude.ai chat app are a different thing: they hold reference files for a conversation and cannot build, test or commit.

A session knows it is in the cloud when `CLAUDE_CODE_REMOTE` is `true`.

## What can be done there

Yes: everything that needs only the sim's code and tests. The rules engine and its scenario corpus, the scorer and statistics, league and season work, the physics models and the Python oracle, research and sourcing items, specs and docs.

No:

- **Anything under `client/`, and any judgment of how the game looks or moves.** There is no Unreal Engine and no graphics card. `bin/play.sh`, the `client-check` skill and saved plays stay on the laptop.
- **Schema edits (`sim/schemas/*.fbs`).** The generated code is committed and was made with the laptop container's `flatc`; a different version rewrites all of it.

Not yet: **a change that can alter a game.** It needs the standard run for the metrics ledger before and after, and nobody has run that in the cloud. The machine has 4 CPUs to the laptop's 16 threads, and a command cannot be left running after the session's turn ends (below). The first cloud job times the standard run and writes here how to run it; until then such a change waits on its branch.

## What is different from the laptop

AGENTS.md "Toolchain on this machine" describes the laptop. In the cloud:

- **Run `bin/cloud-setup.sh` first.** It installs the laptop's Rust version if the machine's differs, and prints the CPU count, memory and free disk. Then `export PATH=$HOME/.cargo/bin:$PATH` in each shell.
- The machine is Ubuntu with gcc: no zig linker shim, no toolbox container, no `taskset`, `nice` or `CARGO_BUILD_JOBS` limit, no heat guard.
- **No job queue.** `bin/job.sh` needs a daemon that is not there. Run builds and tests directly, with output sent to a file under `sim/target/codex-probes/`.
- **Nothing keeps running after the turn ends.** The machine pauses a few minutes after the session goes idle and what was running is lost. A foreground command stops at 10 minutes and a background one about 30 minutes later. So a long run is started in the background and watched to its end inside the same turn. The documentation says `BASH_DEFAULT_TIMEOUT_MS` and `BASH_MAX_TIMEOUT_MS`, set in the project's environment settings, raise both limits (not yet tried).
- **About 30 GB of disk.** Build only what the job needs. `cargo test --workspace` is the full check. `sim-cli` built with `--no-default-features` leaves out the Rerun viewer and most of the build (not yet tried there).
- No herdr and no Workers tab: the independent review is a second thread (next section). Hooks and permissions from `.claude/settings.json` are not loaded in a project's threads.
- **The laptop's saved notes and the owner's personal rules file do not travel.** What a cloud session needs from them is in the project's instructions (last section).
- **Usage comes from the same weekly pool as everything else** (CLAUDE.md "Usage budget"), and a project spends it faster than one session. One thread at a time unless the owner asks for more; no scheduled tasks unless he asks.

## How cloud work reaches `main` (owner Q83, 2026-12-01)

The owner: "the cloud work can be tested and merged", and "I don't plan to run cloud and laptop at the same time. If I do I will work with a coordinator from the laptop".

1. A cloud thread does one job from TASKS.md by itself: reads the state, diagnoses, writes the code and its tests, as CLAUDE.md "The Coordinator" describes. The project's coordinator points the thread at the TASKS.md item; it does not restate the job.
2. The thread works on a `work/<topic>` branch, commits in small steps and pushes the branch as it goes, because the cloud machine is not kept.
3. **Tested.** On the final commit: `touch` the changed sources and run `cargo test --workspace`. A change that can alter a game also gets the standard run before and after, both on the cloud machine, and its ledger row.
4. **Reviewed.** One independent review per substantive change set, as on the laptop, by a second thread that wrote none of it. Its brief is the one the `independent-review` skill describes (§2); it writes only the review file. Opus at high effort for a change that can alter a game, Sonnet at medium otherwise, where the project lets a thread's model be chosen; say which was used. The author thread fixes the findings and writes the Resolution. (The Coordinator's reading: the owner's ruling spoke of testing and merging and did not lift the review rule.)
5. **Merged.** The thread merges the branch into `main` and pushes, as CLAUDE.md "Merging" says, then updates TASKS.md "Resume here". Never a force-push.
6. **Laptop and cloud are not run at the same time.** A laptop session starts with `git pull --ff-only`. If the owner does run both, he says so and works with the laptop's Coordinator (the Coordinator's reading: a cloud thread then pushes its branch and leaves the merge to the laptop).

## One-time set-up (owner)

1. Projects are in beta: at claude.ai/code, check that "Projects" is offered on the account.
2. Install the Claude GitHub App on the repository (<https://github.com/apps/claude>).
3. In the laptop's Claude Code session, type `/send-to-project`. It creates the project, attaches this repository and sends the first job. If the command is not offered, create the project at claude.ai/code and choose the repository there.
4. In the project's settings: paste the instructions below (Memory), and pick the model and effort for threads (General).

First job for a new project: run `bin/cloud-setup.sh` and `cargo test --workspace`, then report the Rust version found, how long the build and the tests took, the disk used, and whether any test that compares against a recorded game differs from the laptop. Then time the standard run (docs/metrics-ledger.md) on `main`, compare its numbers with the ledger's current ones, and write here how to run it within the limits above. Correct this file from what was found.

## Project instructions

Paste into the project's settings. They are sent to every thread.

```text
Read CLAUDE.md, AGENTS.md and docs/cloud.md in the repository before anything else. docs/cloud.md says which of the laptop's rules change in the cloud.

Work
- One thread does one job from TASKS.md by itself: it reads the state, diagnoses, writes the code and the tests. The coordinator points it at the TASKS.md item and does not restate the job. One thread at a time unless the owner asks for more.
- Work on a work/<topic> branch and push it as you go. When the job is tested and reviewed as docs/cloud.md says, merge it into main and push. Never force-push. If the owner says the laptop is in use too, push the branch and leave the merge to the laptop.
- Nothing under client/. No claims about how anything looks or moves: that is checked on the owner's laptop.
- Usage is a weekly pool shared with the owner's other services. No scheduled tasks unless he asks. If a long run fails twice, stop and report.

The game
- Every outcome comes from the players' physical and mental attributes and the ball's physics, never from a probability or a formula that fixes the result. To the owner say "replayable from its seed", not "deterministic".
- The motion of the players determines the outcome, not the other way round. Nothing later in a motion may change anything earlier: a mistake in execution runs forward from the moment it happens, and no motion is built backward from where it should end. Whether a body "absorbs" an error is the owner's decision.
- Every player is different and each must be realistic across the whole range of ratings. Never offer "accept the unrealistic case for now".
- Before tuning an ability value, look for a bug in a player's decision or movement. Compare runs on the same seeds; small samples differ by about 0.2 runs a game.
- The owner's swing rulings Q41 and later are recorded only in PLAN.md on the branch archive/swing-and-body-experiments. Check there before any decision about the swing or the batter's body.

Talking to the owner
- Plain words about building a baseball game: what the batter, pitcher, fielder or ball does. No file names, section numbers or labels made up during the work.
- A problem that would stop the work or change its direction goes first, alone, and is restated at the very end with any decision waiting on him. He reads the end first. Say plainly whether anything is waiting on him.
- A decision for him is a real question: what the game does now, what is wrong, the choices, a recommendation. It takes the next free Q number in PLAN.md and TASKS.md. Keep questions for real forks; on a small open detail make the sensible baseball choice, write it down and carry on.
- An example he gives is something to get in the ballpark of, not a target to copy number for number. Read his words at their plainest meaning. Quote him exactly or say "my reading".
- A surprising finding that has not been checked independently is reported as unchecked, and questions that rest on it wait until it has been.
```
