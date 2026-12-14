# Agent Instructions

## Branching & Git Workflow

This repository is worked on concurrently across multiple cloud agent environments (Claude, Codex, and Antigravity). To keep `main` clean and avoid diverging branches across environments:

1. **Never commit or push directly to `main`.** Treat `origin/main` on GitHub as the single source of truth and any local `main` branch as read-only.
2. **Always branch from the latest `origin/main`** before making edits:
   ```bash
   git fetch origin
   git checkout -b <agent>/<short-topic> origin/main
   ```
3. **Use an environment prefix for branch names:**
   - Claude: `claude/<short-topic>` (or the session-assigned `claude/...` branch)
   - Codex: `codex/<short-topic>`
   - Antigravity: `agy/<short-topic>`
4. **Land changes via Pull Request only.** Push your feature branch and open a PR targeting `main` rather than merging locally into `main`.
5. **Minimize merge conflicts on shared files.** Keep branches scoped and short-lived, and avoid unrelated edits to shared root trackers (`TASKS.md`, `PLAN.md`, `observations.md`) inside feature branches unless directly part of the task.
6. **Link issue work to its issue with a draft PR.** When your task comes from a GitHub issue:
   - Name the branch after it: `<agent>/issue-<N>-<short-topic>` (for example `codex/issue-12-bullpen-fatigue`).
   - Put `#<N>` in your commit messages.
   - After your first push, open a **draft** PR targeting `main` whose description includes `Fixes #<N>`, so the work shows up on the issue while it is in progress. Keep pushing to the same branch, then mark the PR ready for review when you're done.
   - If your environment can't open a PR, say so in your final report and give the branch name, so someone can open it for you.
7. **Who merges.** Only threads in Nathan's claude.ai "3D Baseball" project may merge their own PRs to `main` (his standing OK, 2026-12-13). Every other agent (laptop Claude Code, Codex, cloud runs, Antigravity) never merges: Nathan merges.
