"""Compile the project's actual delivery tables, windup and two-bone solver."""

import os, shlex, subprocess as sp
from pathlib import Path

src = Path("../../client/Source/BaseballClient")
cpp = (src / "BbPose.cpp").read_text()
h = (src / "BbPose.h").read_text()


def part(t, a, b):
    i = t.index(a)
    return t[i : t.index(b, i)]


p = Path("../../out/pitcher")
code = '#include "shim.h"\n#include "BbBaseRetarget.inl"\n'
code += part(h, "struct FBbStick", "static constexpr int32 Num") + "};\n"
code += (
    "namespace BbMotion {\n"
    + "".join(
        l + "\n"
        for l in h.splitlines()
        if "constexpr float" in l
        and any(k in l for k in ["DeliveryStartS", "WindupStartS", "DeliveryEndS"])
    )
    + "FBbStick Delivery(float,const FBbSkeleton&,const FBbMotionGround&,bool,double,bool);}\nnamespace {\n"
)
code += part(cpp, "void TwoBone(", "\n}") + "\n"
code += part(cpp, "void Stand(FBbStick&", "FVector BbMotion::DeliverySweep")
(p / "tracks.cpp").write_text(code + '\n#include "sample.h"\n')
# CXX may name another compiler, e.g. Unreal's bundled clang (see README).
cxx = shlex.split(os.environ.get("CXX", "g++"))
sp.run([*cxx, "-std=c++17", "-O2", "-I.", f"-I{src}", p / "tracks.cpp", "-o", p / "sample"], check=True)
sp.run(["./sample"], cwd=p, check=True)
