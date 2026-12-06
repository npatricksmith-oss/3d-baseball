# Working on the game in the cloud

Set up 2026-12-01 from Anthropic's documentation as read that day ([projects](https://code.claude.com/docs/en/claude-projects), [cloud sessions](https://code.claude.com/docs/en/claude-code-on-the-web), [environments](https://code.claude.com/docs/en/cloud-environments)). **First run in the cloud 2026-12-01** (main `6206f6f`): the facts marked "seen" below were measured then; the others still come from the documentation only.

A cloud session is a Claude Code session on an Anthropic machine with a fresh clone of this repository from GitHub. A **Claude Project** (claude.ai/code) groups such sessions: a coordinator the owner talks to, which starts a separate session (a "thread") for each job. The older "Projects" in the claude.ai chat app are a different thing: they hold reference files for a conversation and cannot build, test or commit.

A session knows it is in the cloud when `CLAUDE_CODE_REMOTE` is `true`.

## What can be done there

Yes: everything that needs only the sim's code and tests. The rules engine and its scenario corpus, the scorer and statistics, league and season work, the physics models and the Python oracle, research and sourcing items, specs and docs.

No:

- **Anything under `client/`, and any judgment of how the game looks or moves.** There is no Unreal Engine and no graphics card. `bin/play.sh`, the `client-check` skill and saved plays stay on the laptop.
- **Schema edits (`sim/schemas/*.fbs`).** The generated code is committed and was made with the laptop container's `flatc`; a different version rewrites all of it.

Also yes: **a change that can alter a game.** The standard run for the metrics ledger takes under 5 minutes in the cloud (below), and the cloud gives the same games as the laptop: on main `6206f6f` its numbers equal the ledger's newest ones to the last digit printed (seen; table below).

## What is different from the laptop

AGENTS.md "Toolchain on this machine" describes the laptop. In the cloud:

- **Run `bin/cloud-setup.sh` first.** It installs the laptop's Rust version if the machine's differs, and prints the CPU count, memory and free disk. Then `export PATH=$HOME/.cargo/bin:$PATH` in each shell. Seen: the machine came with Rust 1.97.0; the script installed 1.99.1 in 21 s.
- The machine (seen) is Ubuntu 24.04 with gcc 13.3, Python 3.13 and `uv`; 4 CPUs and 16 GB of memory. No zig linker shim and no toolbox container are needed. `taskset` and `nice` exist but are not needed: there is no heat guard and no `CARGO_BUILD_JOBS` limit. No `flatc`.
- **No job queue.** `bin/job.sh` needs a daemon that is not there. Run builds and tests directly, with output sent to a file under `sim/target/codex-probes/`.
- **Time limits.** A foreground command stops at 10 minutes. A background command (the Bash tool's `run_in_background`) runs for 30 minutes by default and up to 2 hours with a longer `timeout`. Seen: background runs of 20 and 8 minutes went on after the turn ended, and their end started a new turn. The documentation says the machine is paused a while after the session goes idle and what runs then is lost, so start no run that must outlive the session. `BASH_DEFAULT_TIMEOUT_MS` and `BASH_MAX_TIMEOUT_MS` in the project's environment settings are said to raise the limits (not tried; not needed so far).
- **Disk.** The machine has a fixed allowance; `df` showed 60 GB free at the start (seen). `sim/target` was 6.2 GB after `cargo test --workspace` and 8.3 GB after the release `sim-cli` too. Build only what the job needs.
- **Times on a fresh machine** (seen, 4 CPUs, Rust 1.99.1):

  | Step | Time |
  |---|---|
  | `cargo test --workspace --no-run` (first build) | 7 min 49 s |
  | `cargo test --workspace` (run, after that build) | 11 min 48 s; 588 passed, 0 failed, 4 ignored. Slowest: `bb_game` unit tests 340 s, `throwing` 126 s, `accounting` 118 s |
  | `cargo build --release -p bb_cli` (with Rerun) | 5 min 32 s, after the test build |
  | `cargo build --release -p bb_cli --no-default-features` | 24 s, in its own target dir |
  | `sim-cli games --n 300`, one seed set | 2 min 13 s – 2 min 28 s |
  | Python oracle tests | 6 s |

  So `cargo test --workspace` always goes in the background: it is longer than the foreground limit.
- No herdr and no Workers tab: the independent review is a second thread (next section). Hooks and permissions from `.claude/settings.json` are not loaded in a project's threads.
- **The laptop's saved notes and the owner's personal rules file do not travel.** What a cloud session needs from them is in the project's instructions (last section).
- **Usage comes from the same weekly pool as everything else** (CLAUDE.md "Usage budget"), and a project spends it faster than one session. One thread at a time unless the owner asks for more; no scheduled tasks unless he asks.

## The standard run in the cloud

The ledger's standard run (docs/metrics-ledger.md, "How to add a row") is two sets of 300 games. In the cloud, build `sim-cli` without the Rerun viewer: the games are the same (seen: seed set 0 gave the identical report, line for line, with and without Rerun) and the build takes seconds, not minutes. Run it as one background command:

```bash
cd sim && export PATH=$HOME/.cargo/bin:$PATH && P=target/codex-probes && mkdir -p $P \
  && CARGO_TARGET_DIR=target/std cargo build --release -p bb_cli --no-default-features \
  && for s in 0 1000; do target/std/release/sim-cli games --n 300 --seed $s > $P/std-$(git rev-parse --short HEAD)-seed$s.txt; done
```

Seen: 4 min 36 s in all, the build included, with both reports equal line for line to those of the plain `cargo run` commands. It fits in one background command with the default 30-minute limit. The separate `target/std` keeps this build from disturbing the test build's files.

- **Before and after.** Run it on the commit the branch starts from, then on the final commit. For the "before" run, use a second worktree (`git worktree add ../base <commit>`) and the same command there, or take the ledger's numbers if its newest row was measured on that exact commit.
- **The time line is wrong in the cloud.** `sim-cli games` always starts 16 threads, and its "ms per game per core" multiplies by 16. On the cloud's 4 CPUs, divide that figure by 4 to compare with the laptop's. Seen: 147.7 s wall for 300 games is about 1.97 s per game per core, against the laptop's 5.1 s in the ledger (the laptop runs 16 threads on 8 cores with `nice`, so the two are not like for like; compare times only within one machine).
- **Cross-check (seen, 2026-12-01, main `6206f6f`).** The ledger's newest numbers (runners on every pitch, after its review fixes) against the cloud's:

  | Measure | Ledger, seed 0 [1000] | Cloud, seed 0 [1000] |
  |---|---|---|
  | Runs per team-game | 4.24 [4.24] | 4.24 [4.24] |
  | K% | 22.0 [22.0] | 22.0 [22.0] |
  | BB% | 8.1 [8.1] | 8.1 [8.1] |
  | HR/PA | 2.99% [2.43%] | 2.99% [2.43%] |
  | Reached on ball in play | 33.5% [34.0%] | 33.5% [34.0%] |
  | Rules warnings | none | none |

  No test compares a game with a digest recorded on the laptop (the determinism tests compare two runs on one machine), so this table is the cross-machine check.

## How cloud work reaches `main` (owner Q83, 2026-12-01)

The owner: "the cloud work can be tested and merged", and "I don't plan to run cloud and laptop at the same time. If I do I will work with a coordinator from the laptop". On 2026-12-05 he allowed both at once (rule 6).

1. A cloud thread does one job from TASKS.md by itself: reads the state, diagnoses, writes the code and its tests, as CLAUDE.md "The Coordinator" describes. The project's coordinator points the thread at the TASKS.md item; it does not restate the job.
2. The thread works on a `work/<topic>` branch, commits in small steps and pushes the branch as it goes, because the cloud machine is not kept.
3. **Tested.** On the final commit: `touch` the changed sources and run `cargo test --workspace`. A change that can alter a game also gets the standard run before and after, both on the cloud machine, and its ledger row.
4. **Reviewed.** One independent review per substantive change set, as on the laptop, by a second thread that wrote none of it. Its brief is the one the `independent-review` skill describes (§2); it writes only the review file. Opus at high effort for a change that can alter a game, Sonnet at medium otherwise, where the project lets a thread's model be chosen; say which was used. The author thread fixes the findings and writes the Resolution. (The Coordinator's reading: the owner's ruling spoke of testing and merging and did not lift the review rule.)
5. **Merged.** The thread merges the branch into `main` and pushes, as CLAUDE.md "Merging" says, then updates TASKS.md "Resume here". Never a force-push.
6. **Laptop and cloud may run at the same time** (owner, 2026-12-05: "it's fine if the cloud and laptop run at the same time as long as no issues will arise because of it"; before that they were not run together). So that none arise, on either machine:
   - Start with `git pull --ff-only`, and `git fetch` again just before merging: the other side may have pushed since.
   - If `main` moved, merge it into the work branch, run `cargo test --workspace` again on the combined code (and, for a change that can alter a game, the standard run), and give the ledger row both the own-branch and the merged figures. Then fast-forward `main` and push. Never a force-push.
   - A conflict in TASKS.md, the ledger or a spec keeps both sides' text. The two sides do not take the same TASKS.md item, and only one of them works in `sim/crates/bb_game/src/live.rs` at a time (TASKS.md "Open sim work").
   - Each machine queues its own runs; the laptop's one-run-at-a-time limit is about its heat, not about the cloud.

## One-time set-up (owner)

1. Projects are in beta: at claude.ai/code, check that "Projects" is offered on the account.
2. Install the Claude GitHub App on the repository (<https://github.com/apps/claude>).
3. In the laptop's Claude Code session, type `/send-to-project`. It creates the project, attaches this repository and sends the first job. If the command is not offered, create the project at claude.ai/code and choose the repository there.
4. In the project's settings: paste the instructions below (Memory), and pick the model and effort for threads (General).

The first job for a new project (run setup, tests and the standard run, and correct this file) was done on 2026-12-01; its findings are above.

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
