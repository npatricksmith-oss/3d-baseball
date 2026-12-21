#!/usr/bin/env bash
# Add "3D Baseball" and "3D Baseball (Three.js)" to the desktop's app menu (GNOME Activities /
# app grid). Pin either from there with right-click > Pin to Dash. Right-click on "3D Baseball"
# also offers a chosen seed and the Rerun viewer; the Three.js entry opens the replay viewer in
# the browser (a new game, a seed, an inning, or a saved game).
# It also turns on bin/project_folder_guard.sh, which keeps this folder on main for the launchers.
# Disable both with: bin/install_launcher.sh --uninstall
set -euo pipefail

ROOT="$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd -P)"
APPS="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
DESKTOP="${APPS}/3d-baseball.desktop"
THREEJS="${APPS}/3d-baseball-threejs.desktop"

if [[ "${1:-}" != "--uninstall" ]]; then
  if [[ "$APPS" == "$HOME/.local/share/applications" && ( "$ROOT" != "$HOME/Projects/3D Baseball" || ! -d "$ROOT/.git" ) ]]; then
    echo "Install from the main game folder in ~/Projects/3D Baseball." >&2
    exit 1
  fi
  /usr/bin/python3 -c 'import gi; gi.require_version("Adw", "1"); from gi.repository import Adw; assert hasattr(Adw, "SwitchRow")' || {
    echo "The launcher needs Python 3 with PyGObject and libadwaita 1.4 or later." >&2
    exit 1
  }
elif [[ ! -d "$APPS" ]]; then
  exit 0
fi
mkdir -p "$APPS"
# Desktop-entry Exec quoting: the path has a space, so it is double-quoted.
desktop=$(cat <<EOF
[Desktop Entry]
Type=Application
Name=3D Baseball
GenericName=Baseball Simulation
Comment=Open a league, watch an exhibition game or replay a saved play
Exec=/usr/bin/python3 "${ROOT}/bin/launcher.py"
Icon=${ROOT}/bin/icon.svg
Terminal=false
Categories=Game;SportsGame;
Keywords=baseball;sim;
StartupNotify=true
Actions=Seed;Rerun;

[Desktop Action Seed]
Name=Play a Chosen Seed…
Exec=/usr/bin/python3 "${ROOT}/bin/launcher.py" --ask

[Desktop Action Rerun]
Name=Open in the Rerun Viewer
Exec=/usr/bin/python3 "${ROOT}/bin/launcher.py" --rerun
EOF
)
threejs=$(cat <<EOF
[Desktop Entry]
Type=Application
Name=3D Baseball (Three.js)
GenericName=Baseball Replay Viewer
Comment=Watch a brand-new game in your browser, or open a saved one
Exec=/usr/bin/python3 "${ROOT}/bin/threejs_launcher.py"
Icon=${ROOT}/bin/icon.svg
Terminal=false
Categories=Game;SportsGame;
Keywords=baseball;sim;threejs;browser;
StartupNotify=true
EOF
)
# Compare both shortcuts before touching either. Reinstalling identical entries
# is a no-op. Even a late collision cannot be truncated or followed.
PYTHONPATH="$ROOT/bin" /usr/bin/python3 -P - "$APPS" "${1:-}" "$desktop" "$threejs" <<'PYTHON'
import os
import sys
from threejs_files import create, directory, publish, read_file

_, apps, action, desktop, threejs = sys.argv
entries = {"3d-baseball.desktop": desktop, "3d-baseball-threejs.desktop": threejs}
with directory(apps) as folder:
    existing = set()
    for name, text in entries.items():
        try:
            if read_file(folder, name) != (text + "\n").encode():
                raise ValueError("contents differ")
        except FileNotFoundError:
            continue
        except (ValueError, OSError) as error:
            sys.exit(f"Leaving {name} alone. It is not this launcher's shortcut ({error}).")
        existing.add(name)
    for name, text in entries.items():
        if action == "--uninstall":
            if name in existing:
                suffix = 0
                while True:
                    try:
                        publish(folder, name, name + ".disabled" + (f".{suffix}" if suffix else ""))
                        break
                    except FileExistsError:
                        suffix += 1
        elif name not in existing:
            with create(folder, name) as file:
                file.write((text + "\n").encode())
                os.fchmod(file.fileno(), 0o755)
PYTHON
# The shortcuts play whatever this folder has checked out, so a real install also turns on the
# check that keeps agents' commits out of it (AGENTS.md rule 2). A trial install elsewhere does not.
if [[ "$APPS" == "$HOME/.local/share/applications" && -d "$ROOT/.git" ]]; then
  "$ROOT/bin/project_folder_guard.sh" "$([[ "${1:-}" == "--uninstall" ]] && echo --uninstall || echo --install)"
fi
if [[ "${1:-}" == "--uninstall" ]]; then
  update-desktop-database "$APPS" 2>/dev/null || true
  echo "Disabled the 3D Baseball shortcuts."
  exit 0
fi
desktop-file-validate "$DESKTOP" "$THREEJS" 2>/dev/null || true
update-desktop-database "$APPS" 2>/dev/null || true
echo "Installed ${DESKTOP}"
echo "Installed ${THREEJS}"
echo "Find \"3D Baseball\" and \"3D Baseball (Three.js)\" in Activities; right-click one and choose Pin to Dash to keep it handy."
