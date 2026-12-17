#!/usr/bin/env bash
# Add "3D Baseball" to the desktop's app menu (GNOME Activities / app grid).
# Pin it from there with right-click > Pin to Dash. Right-click also offers a chosen seed
# and the Rerun viewer.
# Disable it with: bin/install_launcher.sh --uninstall
set -euo pipefail

ROOT="$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd -P)"
APPS="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
DESKTOP="${APPS}/3d-baseball.desktop"

if [[ "${1:-}" == "--uninstall" ]]; then
  if [[ -f "$DESKTOP" ]]; then
    mv --backup=numbered "$DESKTOP" "$DESKTOP.disabled"
  fi
  update-desktop-database "$APPS" 2>/dev/null || true
  echo "Disabled ${DESKTOP}"
  exit 0
fi

if [[ "$APPS" == "$HOME/.local/share/applications" && ( "$ROOT" != "$HOME/Projects/3D Baseball" || ! -d "$ROOT/.git" ) ]]; then
  echo "Install from the main game folder in ~/Projects/3D Baseball." >&2
  exit 1
fi
/usr/bin/python3 -c 'import gi; gi.require_version("Adw", "1"); from gi.repository import Adw; assert hasattr(Adw, "SwitchRow")' || {
  echo "The launcher needs Python 3 with PyGObject and libadwaita 1.4 or later." >&2
  exit 1
}
mkdir -p "$APPS"
# Desktop-entry Exec quoting: the path has a space, so it is double-quoted.
cat >"$DESKTOP" <<EOF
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
chmod +x "$DESKTOP"
desktop-file-validate "$DESKTOP" 2>/dev/null || true
update-desktop-database "$APPS" 2>/dev/null || true
echo "Installed ${DESKTOP}"
echo "Find \"3D Baseball\" in Activities; right-click it and choose Pin to Dash to keep it handy."
