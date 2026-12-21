#!/usr/bin/env bash
# Keeps the project folder on main (AGENTS.md rule 2). On the laptop Nathan plays from, the
# launchers play whatever is checked out in ~/Projects/3D Baseball, so agents work in folders
# of their own. This check refuses a commit made in the project folder and speaks up when the
# folder is switched off main. Work folders made with `git worktree add` are never affected.
#   project_folder_guard.sh --install     turn the check on for this copy (bin/install_launcher.sh does this)
#   project_folder_guard.sh --uninstall   turn it off again
# Git keeps hooks inside .git, which is never pushed or cloned. Each copy therefore starts with the
# check off, and a cloud agent's fresh clone stays free to commit.
set -euo pipefail

ROOT="$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/.." && pwd -P)"
HOOKS=(pre-commit post-checkout)
# The hook finds this script through the project folder, so it follows main with no reinstall.
STUB='#!/bin/sh
# Installed by bin/project_folder_guard.sh --install (AGENTS.md rule 2). Remove with --uninstall.
guard="$(git rev-parse --path-format=absolute --git-common-dir)/../bin/project_folder_guard.sh"
[ -x "$guard" ] || exit 0
exec "$guard" "$(basename "$0")" "$@"'

advice() {
  cat >&2 <<'EOF'
Make a folder of your own and work there:
  git worktree add ../bb-<short-topic> -b <agent>/<short-topic> origin/main
EOF
}

case "${1:-}" in
  --install | --uninstall)
    [[ -d "$ROOT/.git" && ! -L "$ROOT/.git" ]] || {
      echo "Run this from the project folder, not from a work folder." >&2
      exit 1
    }
    # Look at every hook before touching one, so a refusal changes nothing.
    for name in "${HOOKS[@]}"; do
      hook="$ROOT/.git/hooks/$name"
      if [[ -L "$hook" ]] || { [[ -e "$hook" ]] && [[ "$(cat "$hook")" != "$STUB" ]]; }; then
        echo "Leaving .git/hooks/$name alone. It is not this check's hook." >&2
        exit 1
      fi
    done
    mkdir -p "$ROOT/.git/hooks"
    for name in "${HOOKS[@]}"; do
      hook="$ROOT/.git/hooks/$name"
      if [[ "$1" == --uninstall ]]; then
        rm -f "$hook"
      elif [[ ! -e "$hook" ]]; then
        printf '%s\n' "$STUB" >"$hook"
        chmod 755 "$hook"
      fi
    done
    if [[ "$1" == --install ]]; then
      echo "Commits in $ROOT are now refused. Agents work in their own folders."
    else
      echo "Turned off the commit check in $ROOT."
    fi
    ;;
  pre-commit | post-checkout)
    # A work folder has a Git directory of its own under .git/worktrees. Only the project folder shares the main one.
    [[ "$(git rev-parse --path-format=absolute --git-dir)" == "$(git rev-parse --path-format=absolute --git-common-dir)" ]] || exit 0
    if [[ "$1" == pre-commit ]]; then
      echo "This is the project folder. It stays on main and takes no commits (AGENTS.md rule 2)." >&2
      advice
      echo "To take along edits you already made here: git stash, git switch main, make the folder, then git stash pop inside it." >&2
      exit 1
    fi
    # post-checkout: old commit, new commit, 1 for a branch switch. Git ignores this hook's result.
    branch="$(git branch --show-current)"
    if [[ "${4:-}" == 1 && "$branch" != main ]]; then
      echo "Warning: this is the project folder and it stays on main (AGENTS.md rule 2). It is now on ${branch:-no branch}." >&2
      echo "Put it back with: git switch main" >&2
      advice
    fi
    ;;
  *)
    sed -n '2,7s/^# \{0,1\}//p' "${BASH_SOURCE[0]}" >&2
    exit 2
    ;;
esac
