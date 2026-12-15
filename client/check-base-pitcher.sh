#!/bin/bash
# The BASE 05 pitcher (-BbBasePitcher) in the game, right- and left-handed, one pitch strip each:
#  - the delivery checks (check-pitch-strip.py);
#  - the generated triangle budgets and the skin's elbows, wrists, knees and ankles (within 1 mm);
#  - what the game drew, checked offline (art/pitcher/audit.py --game): its BASE joints and the
#    ball where it drew it, skinned here: the ball in the throwing hand's fingers from the
#    hands' break to release, the thumb on it at release;
#  - a movie of the right-hander's strip (Saved/Logs/BasePitcher-*.mp4).
#  - automatic LOD selection in the normal TV view, without the strip's LOD0 override.
# Every check runs; the summary at the end says which failed.
#
# Needs UE_ROOT (or ~/UnrealEngine/5.8.4), Python 3 with NumPy and SciPy, and out/pitcher from
# art/pitcher (prepare.py, sample.py: built here if missing). Without NumPy on the machine:
#   uv run --no-project --with numpy --with scipy --with pillow client/check-base-pitcher.sh
# Seeds: RIGHT_SEED (7) and LEFT_SEED (6) must open with a right- and a left-handed pitcher
# (the strip's "BB_PITCHSTRIP start ... left=1" line); rosters change, so it is checked.
set -uo pipefail
cd "$(dirname "$0")"
here=$PWD
mkdir -p Saved/Logs
art="$here/../art/pitcher"
if [[ ! -f "$art/../../out/pitcher/skin.npz" || ! -f "$art/../../out/pitcher/bind.txt" ]]; then
  (cd "$art" && python3 prepare.py > /dev/null && python3 sample.py) || { echo "FAIL: could not build out/pitcher"; exit 1; }
fi
failed=()
check() { # name, command...
  local name=$1; shift
  if "$@"; then echo "ok: $name"; else echo "FAIL: $name"; failed+=("$name"); fi
}
anchors() {
  python3 - "$1" <<'PY'
import re, sys
from pathlib import Path
log = Path(sys.argv[1]).read_text(errors='replace')
errors = [float(x) for x in re.findall(r'BB_BASE05 anchors_cm=([0-9.]+)', log)]
if len(errors) < 170 or max(errors) > .1 or 'BB_BASE05 invalid' in log or 'BB_BASE05 missing' in log:
    sys.exit('BASE 05 not loaded or anchors outside 1 mm tolerance. Inspect ' + sys.argv[1])
print('BASE 05 checked', len(errors), 'samples. Largest anchor error', max(errors), 'cm')
counts = [int(n) for n in re.findall(r'BB_BASE05 triangles=(\d+)', log)]
print('BASE 05 triangles by LOD:', counts)
if len(counts) != 4 or not 800000 <= counts[0] <= 802000 or any(
        abs(n / counts[0] - target) > target * .1 for n, target in zip(counts[1:], (.25, .08, .02))):
    sys.exit('Unexpected BASE 05 triangle counts. Rebuild with import_base.py.')
PY
}
for hand in right left; do
  if [[ $hand == right ]]; then seed=${RIGHT_SEED:-7}; want=0; view=(-RenderOffscreen); else seed=${LEFT_SEED:-6}; want=1; view=(-NullRHI); fi
  log="$here/Saved/Logs/BasePitcher-$hand-$(date +%s).log"
  marker=$(mktemp)
  ./run.sh "$seed" -BbBasePitcher -BbPitchStrip -BbFullDelivery -BbPitchStripStep=10 "${view[@]}" -unattended -abslog="$log"
  echo "== $hand-handed, seed $seed: $log"
  if ! grep -q "BB_PITCHSTRIP start play=[0-9]* left=$want" "$log"; then
    echo "FAIL: seed $seed does not open with a $hand-handed pitcher (look for left=$want in another seed's BB_PITCHSTRIP start line)"
    failed+=("$hand-handed seed"); rm -f "$marker"; continue
  fi
  check "$hand-handed delivery (check-pitch-strip.py)" python3 check-pitch-strip.py "$log"
  check "$hand-handed skin anchors" anchors "$log"
  check "$hand-handed ball in the fingers (audit.py --game)" bash -c "cd '$art' && python3 audit.py --game '$log'"
  if [[ $hand == right ]]; then python3 Build/BasePitcher/encode.py "$marker" Saved/Shots "${log%.log}.mp4" || echo "(no movie)"; fi
  rm -f "$marker"
done
tv_lod() {
  local log="$here/Saved/Logs/BasePitcher-tv-$(date +%s).log"
  ./run.sh 7 -BbBasePitcher -BbStagingLog -RenderOffscreen -unattended -NoSound \
    -benchmark -fps=60 -BbBenchSeconds=1.5 -abslog="$log" || return 1
  python3 - "$log" <<'PY'
import re, sys
from pathlib import Path
levels = re.findall(r'BB_BASE05 lod=(\d+)', Path(sys.argv[1]).read_text(errors='replace'))
# Allow for the render thread's first few frames before the screen size reaches the skin.
if len(levels) < 30 or set(levels[-30:]) != {'2'}:
    sys.exit('Expected stable LOD2 on the TV camera. Inspect ' + sys.argv[1])
PY
}
check "TV camera selects LOD2" tv_lod
if ((${#failed[@]})); then
  printf 'FAILED: %s\n' "${failed[@]}"
  exit 1
fi
echo "PASS: BASE 05 pitcher, right- and left-handed"
