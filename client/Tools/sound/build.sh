#!/bin/bash
# Compile the sound tool, run its checks, and write the listening set (docs/sound.md).
#   client/Tools/sound/build.sh [preview-dir]   (default: client/Saved/SoundPreview)
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$HERE/../../Saved/SoundPreview}"
BIN="$HERE/../../Saved/sound_tool"
mkdir -p "$(dirname "$BIN")" "$OUT"
c++ -std=c++20 -O2 -Wall -Wextra -o "$BIN" "$HERE/sound_tool.cpp"
"$BIN" check
"$BIN" preview "$OUT"
