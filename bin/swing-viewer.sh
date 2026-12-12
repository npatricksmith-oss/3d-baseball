#!/bin/bash
# Interactive swing-only 3D review studio (4 camera angles, slow-mo loop, frame stepping).
#   bin/swing-viewer.sh [seed] [extra UnrealEditor args]
# Controls:
#   1-4 / C         Camera angle (1 Open Side, 2 Pitcher View, 3 Behind Catcher, 4 Overhead)
#   Space           Pause / Resume
#   Left / Right    Step -10 ms / +10 ms (auto-pauses)
#   Down / Up       Step -50 ms / +50 ms (auto-pauses)
#   - / =           Speed ladder (0.10x, 0.25x, 0.50x, 0.75x, 1.00x)
#   N / Enter       Next swing
#   P / R           Previous swing
#   L               Restart current swing from stance (-350 ms)
#   T               Toggle Swings Only vs Swings + Takes
#   Z               Toggle strike zone box
#   Q / Esc         Quit
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
if [ -z "${1:-}" ] || [[ "${1:-}" == -* ]]; then
  SEED=7
else
  SEED="$1"
  shift
fi
# --lineup saves both batting orders side by side at five swing landmarks.
if [[ "${1:-}" == --lineup ]]; then
  shift
  started=$(python3 -c 'import time; print(time.time_ns() // 1_000_000)')
  "$HERE/../client/run.sh" "$SEED" -RenderOffscreen -BbSwingLineup "$@"
  exec python3 "$HERE/../client/compare-swings.py" --since-ms "$started"
fi
exec "$HERE/../client/run.sh" "$SEED" -BbSwingViewer "$@"
