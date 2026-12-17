#!/bin/bash
# Build the sim library and the client, then play a game in a window.
#   client/run.sh [seed] [extra UnrealEditor arguments]
# -BbBasePitcher for the mound only, -BbBaseLineup for all active players.
# Unattended checks: add -RenderOffscreen and -BbShots=6 (screenshots to client/Saved/Shots,
# then quit) or -BbBenchSeconds=60 (log frame rate and memory as BB_RESULT, then quit).
set -euo pipefail
UE="${UE_ROOT:-$HOME/UnrealEngine/5.8.4}"
HERE="$(cd "$(dirname "$0")" && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
(cd "$HERE/../sim" && cargo build --release -p bb_ffi)
# Human figures: the engine's mannequin and its idle, walk and jog clips, copied from the
# engine's own templates. They are Epic's binary assets, so they stay out of the repository.
if [ ! -f "$HERE/Content/Characters/Mannequins/Meshes/SKM_Manny_Simple.uasset" ]; then
  mkdir -p "$HERE/Content/Characters"
  cp -r "$UE/Templates/TemplateResources/High/Characters/Content/Mannequins" "$HERE/Content/Characters/"
fi
"$UE/Engine/Build/BatchFiles/Linux/Build.sh" BaseballClientEditor Linux Development -project="$HERE/BaseballClient.uproject"
# Optional BASE 05. Author the native skeletal asset only on first use or change.
for arg in "$@"; do
  if [[ "$arg" == -BbBasePitcher || "$arg" == -BbBaseLineup ]]; then
    SRC="$HERE/Build/BasePitcher"
    DST="$HERE/Content/BasePitcher"
    if [[ ! -f "$DST/BASE05.uasset" || ! -f "$DST/M_Larks.uasset" || ! -f "$DST/Larks.uasset" ||
          "$SRC/BASE05.fbx" -nt "$DST/BASE05.uasset" || "$SRC/Larks.png" -nt "$DST/Larks.uasset" ||
          "$SRC/import_base.py" -nt "$DST/M_Larks.uasset" ]]; then
      "$UE/Engine/Binaries/Linux/UnrealEditor" "$HERE/BaseballClient.uproject" \
        -run=pythonscript -script="$SRC/import_base.py" -EnablePlugins=PythonScriptPlugin,EditorScriptingUtilities \
        -unattended -nosplash -NullRHI -NoSound -NoP4 -ExecCmds="Interchange.FeatureFlags.Import.FBX 0"
      test -s "$DST/BASE05.uasset" && test -s "$DST/Larks.uasset" && test -s "$DST/M_Larks.uasset" || exit 1
    fi
    if [[ ( "$arg" == -BbBaseLineup || " $* " == *" -BbLeague"* ) && ( ! -s "$DST/M_Lineup.uasset" ||
          "$SRC/lineup_material.py" -nt "$DST/M_Lineup.uasset" ) ]]; then
      "$UE/Engine/Binaries/Linux/UnrealEditor" "$HERE/BaseballClient.uproject" \
        -run=pythonscript -script="$SRC/lineup_material.py" -EnablePlugins=PythonScriptPlugin,EditorScriptingUtilities \
        -unattended -nosplash -NullRHI -NoSound -NoP4
      test -s "$DST/M_Lineup.uasset" || exit 1
    fi
  fi
done
if [ -z "${1:-}" ] || [[ "${1:-}" == -* ]]; then
  SEED=7
else
  SEED="$1"
  shift
fi
# Capped at 120 fps for watching: uncapped it renders ~300 fps and keeps five cores busy.
# Pass -BbUncapped to measure.
CAP=(-ExecCmds="t.MaxFPS 120")
for a in "$@"; do [ "$a" = "-BbUncapped" ] && CAP=(); done
exec "$UE/Engine/Binaries/Linux/UnrealEditor" "$HERE/BaseballClient.uproject" -game -windowed -ResX=1600 -ResY=900 -nosplash -BbSeed="$SEED" "${CAP[@]}" "$@"
