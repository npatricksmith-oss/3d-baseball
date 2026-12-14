#!/bin/bash
# Run on the Linux Unreal worker with UE_ROOT set to the local installation.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p Saved/Logs
log="$PWD/Saved/Logs/BasePitcher-$(date +%s).log"
marker=$(mktemp)
trap 'rm -f "$marker"' EXIT
./run.sh 7 -BbBasePitcher -BbPitchStrip -BbFullDelivery -BbPitchStripStep=10 -RenderOffscreen -unattended -abslog="$log"
python3 check-pitch-strip.py "$log"
python3 - "$log" <<'PY'
import re,sys
from pathlib import Path
log=Path(sys.argv[1]).read_text(errors='replace')
errors=[float(x) for x in re.findall(r'BB_BASE05 anchors_cm=([0-9.]+)',log)]
if len(errors)<170 or max(errors)>.1 or 'BB_BASE05 invalid' in log or 'BB_BASE05 missing' in log:
    sys.exit('BASE 05 not loaded or anchors outside 1 mm tolerance. Inspect '+sys.argv[1])
print('BASE 05 checked',len(errors),'samples. Largest anchor error',max(errors),'cm')
PY
python3 Build/BasePitcher/encode.py "$marker" Saved/Shots "${log%.log}.mp4"
