"""Build and validate Player Master 04 from a fresh checkout."""
import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
REV = "a8bc2d54ff0ac92e78ff71431b1023eda42bf482"
BASE = f"https://raw.githubusercontent.com/makehumancommunity/makehuman/{REV}/makehuman/data/"
INPUTS = {
    "body.obj": ("3dobjs/base.obj", "8e761e6624b8f54536409135d1636da63b32486a90d4897f84e121d144f6fb4c"),
    "male.target": ("targets/macrodetails/caucasian-male-young.target", "70e228ba7164737dae664454394536fc5935fa48d333c1a97d77e2dc6eacc5f5"),
    "second.target": ("targets/macrodetails/african-male-young.target", "894abc1fbb3d28543a51fef16f89d5d4bdf9aa2e1534413339811a3d47818b7d"),
    "maxaverage.target": ("targets/macrodetails/universal-male-young-maxmuscle-averageweight.target", "c171ff9cc95e96273beb3e3b1969a01988c2d4982ebc6fe04bf81cf72ee3b295"),
    "averagemax.target": ("targets/macrodetails/universal-male-young-averagemuscle-maxweight.target", "3e77ff5a07a9b870db5226507e1cf8a295f0e09c109fb72142770f5f50427b5e"),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--blender", default="blender")
    parser.add_argument("--inputs", type=Path, help="Use the five original files from an existing package, without downloading.")
    args = parser.parse_args()
    output = args.output.resolve()
    with tempfile.TemporaryDirectory(prefix="baseball-player-master-") as tmp:
        stage = Path(tmp)
        for name, (path, expected) in INPUTS.items():
            if args.inputs:
                data = (args.inputs / name).read_bytes()
            else:
                with urlopen(BASE + path, timeout=45) as response:
                    data = response.read()
            if hashlib.sha256(data).hexdigest() != expected:
                raise ValueError(f"Unexpected content for {name}; expected SHA-256 {expected}.")
            (stage / name).write_bytes(data)
        for script in ("source.py", "form.py", "export.py"):
            shutil.copyfile(HERE / "authoring" / script, stage / script)
        subprocess.run([sys.executable, "export.py"], cwd=stage, check=True)
        blender = [args.blender, "-b"]
        switches = ["--python-exit-code", "1", "-P"]
        built = stage / "output"
        subprocess.run(blender + ["--factory-startup"] + switches +
                       [str(HERE / "build.py"), "--", str(built), str(stage / "player.json")], check=True)
        model = built / "Player-Master-04.blend"
        for flags in ([], ["--", "--render-density"]):
            subprocess.run(blender + [str(model)] + switches +
                           [str(HERE / "verify04.py")] + flags, check=True)
        output.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(model, output / model.name)


if __name__ == "__main__":
    main()
