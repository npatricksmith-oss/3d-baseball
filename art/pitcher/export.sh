set -eu
out=../../out/pitcher
blender -b -t 4 --factory-startup --python-exit-code 1 -P build.py > "$out/blender.log" 2>&1
blender -b -t 4 --factory-startup --python-exit-code 1 -P verify_fbx.py > "$out/verify.log" 2>&1
cp "$out/BASE05.fbx" "$out/Larks.png" ../../client/Build/BasePitcher/
blender -b "$out/BASE05-Delivery.blend" -t 3 --python-exit-code 1 -P verify_reload.py > "$out/reload.log" 2>&1
