"""Mirror test for the BASE 05 retarget (left-handed pitchers). Run after sample.py."""

import os, shlex, subprocess as sp, sys
from pathlib import Path

src = Path("../../client/Source/BaseballClient")
p = Path("../../out/pitcher")
cxx = shlex.split(os.environ.get("CXX", "g++"))
sp.run([*cxx, "-std=c++17", "-O2", "-I.", f"-I{src}", "mirror_test.cpp", "-o", p / "mirror_test"], check=True)
sys.exit(sp.run(["./mirror_test"], cwd=p).returncode)
