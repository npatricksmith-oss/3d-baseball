#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
export OPENBLAS_NUM_THREADS=1
out=../../out/pitcher
mkdir -p "$out"
python3 prepare.py > "$out/weights.log"
python3 sample.py
python3 gear.py
python3 audit.py | tee "$out/audit.log"
bash export.sh
