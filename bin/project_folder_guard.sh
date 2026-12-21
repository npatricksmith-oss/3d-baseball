#!/usr/bin/env bash
# 3D Baseball project folder guard
# Keeps the project folder on main (AGENTS.md rule 2). On the laptop Nathan plays from, the
# launchers play whatever is checked out in ~/Projects/3D Baseball, so agents work in folders
# of their own. This check refuses a commit made in the project folder and speaks up when the
# folder is switched off main. Work folders made with `git worktree add` are never affected.
#   project_folder_guard.sh --install     turn the check on for this copy (bin/install_launcher.sh does this)
#   project_folder_guard.sh --uninstall   turn it off again
# Git keeps hooks inside .git, which is never pushed or cloned. Each copy therefore starts with the
# check off, and a cloud agent's fresh clone stays free to commit.
# --install copies this whole file to .git/hooks/pre-commit and post-checkout. The copies keep
# working when the folder is switched to a branch that predates this file. Install again to
# pick up a newer version.
set -euo pipefail

SELF="$(readlink -f "${BASH_SOURCE[0]}")"
MARK='# 3D Baseball project folder guard'
HOOKS=(pre-commit post-checkout)

advice() {
  cat >&2 <<'EOF'
Make a folder of your own and work there:
  git worktree add ../bb-<short-topic> -b <agent>/<short-topic> origin/main
EOF
}

# Git runs the installed copies under the hook's name. Anything else is a person or the installer.
action="$(basename "$0")"
[[ " ${HOOKS[*]} " == *" $action "* ]] || action="${1:-}"

case "$action" in
  --install | --uninstall)
    ROOT="$(cd "$(dirname "$SELF")/.." && pwd -P)"
    [[ -d "$ROOT/.git" && ! -L "$ROOT/.git" ]] || {
      echo "Run this from the project folder, not from a work folder." >&2
      exit 1
    }
    # Look at every hook before touching one, so a refusal changes nothing.
    for name in "${HOOKS[@]}"; do
      hook="$ROOT/.git/hooks/$name"
      if [[ -L "$hook" ]] || { [[ -e "$hook" ]] && [[ "$(sed -n 2p "$hook")" != "$MARK" ]]; }; then
        echo "Leaving .git/hooks/$name alone. It is not this check's hook." >&2
        exit 1
      fi
    done
    mkdir -p "$ROOT/.git/hooks"
    for name in "${HOOKS[@]}"; do
      hook="$ROOT/.git/hooks/$name"
      if [[ "$action" == --uninstall ]]; then
        rm -f "$hook"
      elif ! cmp -s "$SELF" "$hook"; then
        # Under a new name first, so a commit never meets a half-written hook.
        install -m 755 "$SELF" "$hook.new"
        mv -f "$hook.new" "$hook"
      fi
    done
    if [[ "$action" == --install ]]; then
      echo "Commits in $ROOT are now refused. Agents work in their own folders."
    else
      echo "Turned off the commit check in $ROOT."
    fi
    ;;
  pre-commit | post-checkout)
    # A work folder has a Git directory of its own under .git/worktrees. Only the project folder shares the main one.
    [[ "$(git rev-parse --path-format=absolute --git-dir)" == "$(git rev-parse --path-format=absolute --git-common-dir)" ]] || exit 0
    if [[ "$action" == pre-commit ]]; then
      echo "This is the project folder. It stays on main and takes no commits (AGENTS.md rule 2)." >&2
      advice
      echo "To take along edits you already made here: git stash, git switch main, make the folder, then git stash pop inside it." >&2
      exit 1
    fi
    # post-checkout gets the old commit, the new commit and 1 for a branch switch. Git ignores its result.
    branch="$(git branch --show-current)"
    if [[ "${3:-}" == 1 && "$branch" != main ]]; then
      echo "Warning: this is the project folder and it stays on main (AGENTS.md rule 2). It is now on ${branch:-no branch}." >&2
      echo "Put it back with: git switch main" >&2
      advice
    fi
    ;;
  *)
    sed -n '3,8s/^# \{0,1\}//p' "$SELF" >&2
    exit 2
    ;;
esac
