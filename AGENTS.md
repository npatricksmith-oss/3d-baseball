# Agent Instructions

## Simulate the players, then score the play

**Put players with different bodies, skills and judgment on a 3D field and watch them play baseball.** Never pick a result and work backward to make the players act it out.

Read [owner decision D28](PLAN.md#0-purpose) and the [current implementation](PLAN.md#2-architecture) before changing gameplay, movement, equipment or replays. D28 governs when an old spec, issue or test assumes a player must make a particular play.

Apply the [six principles for physical play](PLAN.md#six-principles-for-physical-play) when designing, implementing or reviewing a change.

1. **Give each player his own body and abilities in Rust.** Use his dimensions, handedness, fixed bones and joint limits. Keep equipment attached to the body that moves it.
2. **Run one game in one 3D world.** Use the same Rust players, ball, field and clock throughout the play. Keep gameplay identical with the viewer and recording off. A miss must allow the rest of the play to unfold.
3. **Use the player's attributes.** Trace how his observations, reaction, judgment and skill affect his decisions and execution. Let him adjust to new information within his movement limits. Never give him the true future flight or the eventual call.
4. **Give the rules engine timed physical facts.** Distinguish contact from control. Measure touches and tags. When replacing a shortcut, name it and show both a successful attempt and a physically possible failure. Old results may change.
5. **Have Three.js display Rust's timeline.** Interpolate without changing the order, timing or presence of contacts. Check playback with the ruling hidden. Never stretch a limb, steer a free ball or infer a missing touch from the score. Preserve old recordings and flag missing evidence.
6. **Share physical geometry.** Use one specification for dimensions, attachment points and contact surfaces in Rust and Three.js. Check the rendered meshes as well as joints. Test that a visible shoe touches when Rust measures a touch and stays clear when Rust measures a gap. Report discrepancies with the player, time, surfaces and both measured distances.

**[Phase 5 at first base](PLAN.md#phase-5-in-live-games).** Integrate the physical body into the existing live player's decisions and movement. Use the separate comparison for diagnosis only. Do not tune demonstration plays or force agreement with earlier calls.

**Current client (owner, 2026-12-18).** Unreal (`client/`) is paused. Three.js, sim and league jobs must leave `client/` untouched and change `sim/crates/bb_ffi` only as needed to compile. Three.js tasks live in GitHub Issues ([label `threejs`](https://github.com/npatricksmith-oss/3d-baseball/issues?q=is%3Aopen+label%3Athreejs)).

**Tasks.** GitHub Issues is the source of truth for open tasks, organized with milestones and labels (`sim`, `threejs`, `league`, `owner-first`, `priority-A`, `priority-B`, `priority-C`, `later`, `partial`, `needs-decision`, `unreal-paused`). [docs/league-tasks.md](docs/league-tasks.md), [docs/simulation-backlog.md](docs/simulation-backlog.md), and the open items in [observations.md](observations.md) are slim indexes linking each item to its `#N` issue. Close tasks with `Fixes #<N>` in your PR (rule 6) instead of rewriting the full task text in Markdown.

**Play reports.** Moments Nathan flags in the Three.js viewer are GitHub issues labelled `play-report` (`gh issue list --label play-report`). Each gives his note, the seed, play, moment, how to reopen it and any pictures (stored on the `play-report-pictures` branch). Before you change anything, run `bin/play_reports.py <N>`: it replays the moment as he saw it and takes pictures from the same camera. Add `--today` to check your fix. He reads your comments in the viewer's **Reports** window, so write them in plain words. See [the launcher guide](docs/threejs-launcher.md#flagging-a-play-for-the-agents).

**Replies to Nathan (owner, 2026-12-20).** Put stats, test counts, and background first, and end each chat reply or status message with a short **Action items** (or **Bottom line**) section containing the most important info and next steps, so Nathan doesn't have to pick through details to see what moves the project forward. For project status summaries, lead with a short **Summary** bullet list of counts, group details in the middle (for example **Actively in Progress**, **CI Runs Currently Running**, **Open PRs Ready for Review**, and **Just Merged**), and finish with a short **Bottom line** section listing the main takeaway and numbered next steps. Rule 8 still applies to PR bodies (plain words first, details after).

## Branching & Git Workflow

This repository is worked on concurrently across multiple cloud agent environments (Claude, Codex, and Antigravity). To keep `main` clean and avoid diverging branches across environments:

1. **Never commit or push directly to `main`.** Treat `origin/main` on GitHub as the single source of truth and any local `main` branch as read-only.
2. **Work in a folder of your own, branched from the latest `origin/main`. The project folder stays on `main` (Nathan, 2026-12-20).** On Nathan's laptops the launchers play whatever `~/Projects/3D Baseball` has checked out, so that folder is his to play from: never switch its branch, edit or commit there. Before making edits, make your own folder from it:
   ```bash
   git fetch origin
   git worktree add ../bb-<short-topic> -b <agent>/<short-topic> origin/main
   cd ../bb-<short-topic>
   ```
   - A cloud environment's fresh clone is already a folder of your own. Branch there with `git checkout -b <agent>/<short-topic> origin/main`.
   - Remove your folder once its PR is merged or closed (`git worktree remove ../bb-<short-topic>`).
   - Two guards back this up on the laptop. The launchers put a clean project folder back on `main` before each game. `bin/project_folder_guard.sh`, turned on by `bin/install_launcher.sh`, refuses commits there and warns when the folder leaves `main`. If either one stops you, move your work to your own folder. Don't work around it.
3. **Use an environment prefix for branch names:**
   - Claude: `claude/<short-topic>` (or the session-assigned `claude/...` branch)
   - Codex: `codex/<short-topic>`
   - Antigravity: `agy/<short-topic>`
4. **Land changes via Pull Request only.** Push your feature branch and open a PR targeting `main` rather than merging locally into `main`.
5. **Check active work and minimize merge conflicts on shared files.** Before choosing a task or starting edits, check open and draft PRs (`gh pr list --state open --json number,title,headRefName,isDraft,labels`, or `gh api 'repos/npatricksmith-oss/3d-baseball/pulls?state=open&per_page=100'` where `gh pr` is not available) so Claude, Codex, and Antigravity know what else is running. If another open PR touches the same task or area, pick a different task or warn Nathan before editing. Keep branches scoped and short-lived, and avoid unrelated edits to shared root trackers (`PLAN.md`, `observations.md`) inside feature branches unless directly part of the task.
6. **Claim work with a draft PR before writing code (and link issues).** The open draft PR is the claim. A review or a fix of an existing PR uses that PR: open no second one, and follow your brief on what to post there. For any other task, a study included:
   - **Open a draft PR before the main implementation.** Branch from `origin/main`, push a tiny initial commit (or `git commit --allow-empty -m "Claim <short topic>"`), and open a **draft** PR targeting `main` listing the folders or files you expect to touch, with labels `in-progress` and your agent (`claude`, `codex`, or `antigravity`). Remove `in-progress` when you mark the PR ready for review.
   - **Re-check immediately after opening the draft PR.** List the open PRs again. If a lower-numbered open PR claims the same task, close your draft PR with a short stand-down comment and switch tasks right away.
   - **Post status notes on your PR.** Write "resuming", "finished" and similar notes as comments on your own PR, not on an issue.
   - When your task comes from a GitHub issue:
     - Name the branch after it: `<agent>/issue-<N>-<short-topic>` (for example `codex/issue-12-bullpen-fatigue`).
     - Put `#<N>` in your commit messages.
     - Include `Fixes #<N>` in the draft PR description so the work shows up on the issue while it is in progress.
     - If your environment can't open a PR, say so in your final report and give the branch name, so someone can open it for you.
7. **Who merges.** Don't merge a PR unless Nathan, or Rocky (his assistant), tells you to merge that PR (Nathan, 2026-12-14). Threads in his claude.ai "3D Baseball" project keep their standing OK to merge their own PRs (2026-12-13). Whoever merges first gets a separate review, by an agent that didn't write the change, when it is large or affects game results, saves or replays (Nathan, 2026-12-29). A smaller change relies on GitHub's checks and the automatic Codex Review. Fix what either one finds before merging.
8. **Document every change (Nathan, 2026-12-14).**
   - **Commits:** a short title saying what changed. The final commit of a change (or the PR) also says why and how you checked it (tests run, saved plays, numbers). A one-line edit to a doc can skip the body.
   - **Pull requests:** the PR body uses the four headings of `.github/pull_request_template.md` (what changed, why, how it was tested, docs updated) plus its change-log line. GitHub fills the template in only in the web page, so with `gh pr create` copy the headings into `--body` yourself. Write it for Nathan, who is not a programmer: plain words first, details after. Open drafts (rule 6) with the change-log sentence in place. Finish the other sections before marking the PR ready.
   - **Docs:** if the change alters how the game behaves or how the project works, update the doc that describes it (`docs/`, a README, `observations.md`) in the same PR, keeping edits to the shared trackers to what your change needs (rule 5). If no doc needs a change, say so in the PR.
   - **Change log:** write one plain-English sentence under `## Change-log line` when you open the PR, even a draft. If the work turns out differently, update the sentence before marking the PR ready. Leave `CHANGELOG.md` out of your branch. The required **Changelog line** check enforces the entry. GitHub adds merged entries to `CHANGELOG.md` on `main` by itself. Don't open follow-up PRs for individual entries. PRs changing only `CHANGELOG.md` are exempt from writing a sentence. See [changelog automation](docs/changelog.md).

## Tests

9. **Tests never depend on a particular play or outcome (Nathan, 2026-12-18).** Code changes are allowed to change how games play out. A test must not pick a play by its seed and play number, a player's name or a fixed index, and must not expect a game to keep a particular result. Find the plays to check by what happens in them (for example every long stretch at first, every solo home run), check all of them, and fail if none are found. This applies to fixes for a play Nathan reported too: test the behaviour, not that play. Same version plus same seed must still give the same game, and saves must still load.

10. **Run the tests for what you changed. GitHub runs the rest (Nathan, 2026-12-29).** This covers builds, fixes and reviews by every agent, on any machine.
    - Run only the focused tests for the files and behaviour you changed, plus any new tests you wrote. Don't run the full suites (`cargo test --workspace` in `sim/`, `npm test` in `threejs/`) yourself. GitHub Actions runs each suite your change can affect on the PR, merged with `main`, and again on `main` after the merge. When nothing a suite covers changed, its check passes without running it.
    - GitHub does not run most Python tests, such as the launcher's (`bin/test_threejs_*.py`) and `analysis/oracle/test_*.py`. When you change Python code, run the tests that cover it yourself, including any viewer test that calls it.
    - Before you call a PR finished, push it and list the focused tests you ran with their pass and fail counts. If a GitHub check fails because of your change, fix it.
    - Don't restart work or repeat tests because `main` moved. Merge `main` into your branch only when GitHub shows a conflict or you need something from it.
    - Reviewers follow the same rule: focused tests and small checks of their own, not the full suites.

11. **Movement and looks need clips (Nathan, 2026-12-29).** When a change affects how people in the Three.js viewer look or move, stills and passing tests are not enough. Add short slow-motion before and after clips from the real viewer to the PR (quarter speed, `.mp4`, in a `motion` folder under `docs/media/` with the issue number in the name, at most 4 clips and about 6 MB in all), from Broadcast and a side view where it helps. Go through your own after clips frame by frame before marking the PR ready: limbs crossing or passing through each other, sliding or floating shoes, popping knees or hips, stiff arms, cloth poking through or folding oddly.

12. **Rust checklist.** For changes to `sim/`, its reference data or Rust checks, follow [Rust testing](docs/rust-testing.md).
    - [ ] Run the focused tests for the crates and modules you changed. Preserve same-seed repeatability, recording parity and save compatibility.
    - [ ] Leave the full workspace, example and league save tests and the formatting and Clippy comparison to GitHub's **Tests** and **Quality** checks. Both must pass on the PR's final commit.
    - [ ] For changes that can affect gameplay, compare both 300-game sets before and after, following the [metrics ledger](docs/metrics-ledger.md). GitHub does this only when you start it (**Actions → Rust → Run workflow**, calibration option). Record matching game digests if they justify skipping the runs.
    - [ ] Report what you ran, with passes, failures, ignored tests and anything skipped, with reasons.
