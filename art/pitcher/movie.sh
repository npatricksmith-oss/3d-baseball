#!/bin/bash
set -eu
cd "$(dirname "$0")"
export MESA_SHADER_CACHE_DISABLE=true OPENBLAS_NUM_THREADS=1
python3 review.py movie
