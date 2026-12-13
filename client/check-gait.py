"""Check world-space forefoot support in -BbFootLog replays of 7855/44 and 113."""
from pathlib import Path
import re
import statistics
import sys


def check(path):
    log = Path(path).read_text(errors="replace")
    if not re.search(r"BB_SAVED_PLAY loaded seed=7855 play=(44|113) ", log):
        sys.exit("Expected saved 7855/44 or 7855/113")
    groups = {"fielders": [], "runners": []}
    swing = []
    for line in log.splitlines():
        if "BB_CLEARANCE " in line:
            p = dict(re.findall(r"(\w+)=([-\w.]+)", line.split("BB_CLEARANCE ")[1]))
            if float(p["speed"]) >= 110 and float(p["raw"]) <= 1.8:
                swing.append(float(p["height"]))
        if "BB_STUD " not in line:
            continue
        p = dict(re.findall(r"(\w+)=([-\w.]+)", line.split("BB_STUD ")[1]))
        groups["fielders" if int(p["agent"], 16) & 128 else "runners"].append(p)
    if len(swing) < 10 or min(swing) < -.1 or statistics.median(swing) < 3:
        sys.exit(f"Swing foot failed to clear the ground: {len(swing)} samples, min {min(swing, default=0)}")
    print(f"passing foot: {len(swing)} samples, median clearance {statistics.median(swing):.2f} cm")
    for name, frames in groups.items():
        # Include turning, walking and shuffling as well as forward sprints.
        # Blends at landing and toe-off are deliberately not fixed.
        stance = [p for p in frames if float(p["pin"]) >= .99]
        if len(stance) < 80 or len(stance) < .35 * len(frames):
            sys.exit(f"{name}: insufficient support frames ({len(stance)} of {len(frames)})")
        raw = statistics.mean(float(p["raw"]) for p in stance)
        errors = sorted(float(p["drift"]) for p in stance)
        mean = statistics.mean(errors)
        p95 = errors[int(.95 * len(errors))]
        print(f"{name}: {len(stance)} fully weighted samples, "
              f"mean drift {raw:.2f} -> {mean:.2f} cm, p95 {p95:.2f}, max {max(errors):.2f}")
        if mean > .5 or mean > raw * .25 or p95 > 2:
            sys.exit(f"{name}: excessive drift")


if __name__ == "__main__":
    for arg in sys.argv[1:]:
        check(arg)
