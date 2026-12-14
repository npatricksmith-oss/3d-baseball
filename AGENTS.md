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
