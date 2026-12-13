"""Check a charging pickup and handoff in -BbStagingLog at 30 or 60 fps.

Use 67906/31, 7855/113, 7855/44, 51001/112, 58186/89, 67906/17 and the low feed. Include
58186/83 to test a stationary fielder receiving a wide short hop.
"""
from collections import defaultdict
import math
from pathlib import Path
import re
import sys


def check(path):
    pickups, transfers = defaultdict(list), defaultdict(list)
    short_hop = False
    log = Path(path).read_text(errors="replace")
    for line in log.splitlines():
        if "loaded seed=58186 play=83 " in log and "BB_CATCH play=83 agent=0x084 " in line:
            short_hop = True
            if float(re.search(r"glove_off=([.\d]+)", line)[1]) > 2:
                sys.exit(f"Missed the short hop: {line}")
        if "BB_TRANSFER " in line:
            r = dict(re.findall(r"(\w+)=([-\w.]+)", line.split("BB_TRANSFER ")[1]))
            if .90 <= float(r["phase"]) <= 1.05:
                transfers[r["agent"]].append(float(r["gap_cm"]))
        if "BB_PICKUP " in line:
            r = dict(re.findall(r"(\w+)=([-\w.]+)", line.split("BB_PICKUP ")[1]))
            pickups[r.pop("agent")].append({k: float(v) for k, v in r.items()})

    if not pickups and not short_hop:
        sys.exit(f"No ground ball pickup or short hop in {path}")
    for agent in sorted(set(pickups) | ({"0x084"} if short_hop else set())):
        gaps = transfers[agent]
        if not gaps or max(gaps) > 1:
            sys.exit(f"{agent} failed to meet the pocket during transfer: {gaps}")
        if agent not in pickups:
            print(agent, f"short hop, max handoff gap {max(gaps):.2f} cm")
            continue
        stance = [p for p in pickups[agent] if abs(p["t"]) <= .06]
        if len(stance) < 3 or stance[0]["t"] > -.025 or stance[-1]["t"] < .025:
            sys.exit(f"Missing pickup stance for {agent}")
        touch = min(stance, key=lambda p: abs(p["t"]))
        if touch["swing"] < 8 or any(p["down"] != touch["down"] for p in stance):
            sys.exit(f"Lost the free step or changed feet at the catch: {touch}")
        if min(p["knee"] for p in stance) < 8 or touch["hips"] < 30:
            sys.exit(f"Knee or hip grounded during pickup: {touch}")
        if min(touch["lead"], touch["trail"]) <= 0:
            sys.exit(f"Knee folded behind the hips at contact: {touch}")
        spread = max(math.dist((a["x"], a["y"]), (b["x"], b["y"])) for a in stance for b in stance)
        height = max(abs(p["z"]) for p in stance)
        print(int(touch["play"]), agent, f"foot {int(touch['down'])}, drift {spread:.2f} cm, "
              f"height {height:.2f} cm, max handoff gap {max(gaps):.2f} cm")
        if spread > 1 or height > 1:
            sys.exit(f"{agent} lost the pickup plant in {path}")


if __name__ == "__main__":
    for filename in sys.argv[1:]:
        check(filename)
