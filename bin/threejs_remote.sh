#!/usr/bin/env bash
# Watch 3D Baseball on the laptop you are sitting at while the game runs on another one.
# Run this on the laptop you are sitting at. It signs in to the game laptop over SSH, starts
# bin/threejs_launcher.py there and opens the viewer in this laptop's browser through the same
# SSH connection. The game page stays private to the two machines.
#   threejs_remote.sh --install [HOST]   add "3D Baseball (on HOST)" to this laptop's app menu
#   threejs_remote.sh [HOST]             ask for a seed and what to watch, then play
#   threejs_remote.sh [HOST] [--seed N] --reel | --whole-game | --inning N [--half top|bottom|both]
# HOST is the game laptop's SSH name. It defaults to $BB_HOST, then "fedora".
# Stop with Ctrl+C or by closing the window. That also stops the game on the other laptop.
set -euo pipefail

HOST="${BB_HOST:-fedora}"
GAME='Projects/3D Baseball' # the main copy of the game, under the home folder on the game laptop
read -r -a SSH <<<"${BB_SSH:-ssh}"

stop() {
  echo "$1" >&2
  if [[ -t 0 && -t 1 ]]; then read -r -p "Press Enter to close. " _ || true; fi
  exit 1
}

install=0 seed="" mode="" inning="" half="both" host_given=0
while (($#)); do
  case "$1" in
    --install) install=1 ;;
    --seed) seed="${2-}"; shift ;;
    --reel) mode=reel ;;
    --whole-game) mode=whole ;;
    --inning) mode=inning; inning="${2-}"; shift ;;
    --half) half="${2-}"; shift ;;
    -h | --help) sed -n '2,10s/^# \{0,1\}//p' "${BASH_SOURCE[0]}"; exit 0 ;;
    -*) stop "Unknown option $1. Try --help." ;;
    *) ((host_given == 0)) || stop "Give one laptop name, not two."; HOST="$1"; host_given=1 ;;
  esac
  shift
done
[[ "$HOST" =~ ^[A-Za-z0-9][A-Za-z0-9._@-]*$ ]] || stop "\"$HOST\" is not a laptop name SSH can use."

if ((install)); then
  data="${XDG_DATA_HOME:-$HOME/.local/share}"
  program="$HOME/.local/bin/3d-baseball-remote"
  shortcut="$data/applications/3d-baseball-remote.desktop"
  icon="$data/icons/3d-baseball.svg"
  mkdir -p "$HOME/.local/bin" "$data/applications" "$data/icons"
  [[ "${BASH_SOURCE[0]}" -ef "$program" ]] || install -m 755 "${BASH_SOURCE[0]}" "$program"
  if "${SSH[@]}" -o BatchMode=yes -o ConnectTimeout=10 "$HOST" "cat \"\$HOME/$GAME/bin/icon.svg\"" >"$icon.new" 2>/dev/null \
    && [[ -s "$icon.new" ]]; then
    mv "$icon.new" "$icon"
  else
    rm -f "$icon.new"
    echo "Could not sign in to $HOST just now, so the shortcut has a plain icon." >&2
    echo "Check that $HOST is on and that \"ssh $HOST\" works from this laptop." >&2
    [[ -f "$icon" ]] || icon=applications-games
  fi
  cat >"$shortcut" <<EOF
[Desktop Entry]
Type=Application
Name=3D Baseball (on $HOST)
GenericName=Baseball Replay Viewer
Comment=Play a game on $HOST and watch it in this laptop's browser
Exec="$program" $HOST
Icon=$icon
Terminal=true
Categories=Game;SportsGame;
Keywords=baseball;sim;threejs;remote;
EOF
  chmod 755 "$shortcut"
  update-desktop-database "$data/applications" 2>/dev/null || true
  echo "Installed $shortcut"
  echo "Find \"3D Baseball (on $HOST)\" in the app menu, or run 3d-baseball-remote in a terminal."
  exit 0
fi

if [[ -z "$mode" && -t 0 ]]; then
  echo "3D Baseball, played on $HOST and watched here."
  [[ -n "$seed" ]] || read -r -p "Seed (press Enter for a new game): " seed
  echo "Watch:  1) the whole game   2) one inning   3) the six-play reel"
  read -r -p "Choose 1, 2 or 3 (Enter for the whole game): " pick
  case "$pick" in
    "" | 1) mode=whole ;;
    2) mode=inning; read -r -p "Which inning? " inning ;;
    3) mode=reel ;;
    *) stop "Choose 1, 2 or 3." ;;
  esac
fi
[[ "$seed" =~ ^[0-9]*$ ]] || stop "Use a whole number for the seed, or leave it blank for a new game."
options="--serve${seed:+ $seed}"
case "${mode:-whole}" in
  whole) options+=" --whole-game" ;;
  inning)
    [[ "$inning" =~ ^[0-9]+$ ]] || stop "Use a whole number for the inning, such as 1 or 9."
    [[ "$half" =~ ^(top|bottom|both)$ ]] || stop "The half is top, bottom or both."
    options+=" --inning $inning --half $half"
    ;;
esac

folder="$(mktemp -d)"
link="$folder/link"
hang_up() {
  [[ ! -S "$link" ]] || "${SSH[@]}" -o ControlPath="$link" -O exit "$HOST" >/dev/null 2>&1 || true
  rm -rf "$folder"
}
trap hang_up EXIT

echo "Signing in to $HOST. The first game after an update can take a few minutes."
set +e
"${SSH[@]}" -o ControlMaster=yes -o ControlPath="$link" -o ControlPersist=no \
  -o ServerAliveInterval=15 -o ServerAliveCountMax=4 \
  "$HOST" "cd \"\$HOME/$GAME\" && exec /usr/bin/python3 bin/threejs_launcher.py $options" 2>&1 \
  | while IFS= read -r line; do
    if [[ "$line" =~ ^URL\ (http://127\.0\.0\.1:([0-9]+)/)$ ]]; then
      url="${BASH_REMATCH[1]}" port="${BASH_REMATCH[2]}"
      # The same port number on both laptops, so the page's address is the one the game expects.
      if ! "${SSH[@]}" -o ControlPath="$link" -O forward -L "127.0.0.1:$port:127.0.0.1:$port" "$HOST" </dev/null; then
        echo "This laptop is already using port $port. Close the other game that runs from a terminal here, then start again."
        "${SSH[@]}" -o ControlPath="$link" -O exit "$HOST" >/dev/null 2>&1
        exit 1
      fi
      echo "Ready: $url"
      echo "Keep this window open while you watch. Close it, or press Ctrl+C, to stop the game."
      xdg-open "$url" >/dev/null 2>&1 </dev/null || open "$url" >/dev/null 2>&1 </dev/null \
        || echo "Open that address in this laptop's browser."
    else
      echo "$line"
    fi
  done
status=("${PIPESTATUS[@]}")
set -e
((status[0] != 255)) || stop "Lost the connection to $HOST, or could not sign in. Check that it is on and awake and that \"ssh $HOST\" works from this laptop."
((status[0] == 0 && status[1] == 0)) || stop "The game stopped with a problem. See the lines above."
