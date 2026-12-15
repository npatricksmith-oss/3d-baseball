#!/bin/bash
# The checks that need no Blender: weights, the sampled delivery, props, the audit, the
# left/right mirror test and the ball in the hand. Outputs go to out/pitcher.
#   bash art/pitcher/check.sh
# Needs Python 3 with NumPy, SciPy and Pillow, and a C++17 compiler: g++, or set CXX (README).
set -euo pipefail
cd "$(dirname "$0")"
export OPENBLAS_NUM_THREADS=1
out=../../out/pitcher
mkdir -p "$out"
python3 prepare.py > "$out/weights.log"
python3 sample.py
python3 gear.py
python3 audit.py | tee "$out/audit.log"
python3 mirror_test.py | tail -1
python3 grip.py
