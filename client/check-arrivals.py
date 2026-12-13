"""Inspect -BbStagingLog from 7855/113, 7855/44 or an uncontested stop."""
import math
import re
import sys
from collections import defaultdict
from pathlib import Path


def check(filename):
    log = Path(filename).read_text(errors="replace")
    rows = defaultdict(list)
    scores = defaultdict(list)
    for line in log.splitlines():
        if "BB_SCORE_STEP " in line:
            r = dict(re.findall(r"(\w+)=([-\w.]+)", line.split("BB_SCORE_STEP ")[1]))
            scores[r.pop("agent")].append({k: float(v) for k, v in r.items()})
        if "BB_ARRIVE " in line:
            r = dict(re.findall(r"(\w+)=([-\w.]+)", line.split("BB_ARRIVE ")[1]))
            rows[r.pop("agent")].append({k: float(v) for k, v in r.items()})
    if "loaded seed=51001 play=112 " in log:
        room = [float(v) for v in re.findall(r"BB_COVER_STEP play=112 base=3 agent=0x185 .*?distance=([.0-9]+)", log)]
        if len(room) < 5 or min(room) < .80:
            sys.exit("Third baseman is crowding the uncontested stop on 51001/112")
        print(f"Cover waits {min(room):.2f} m from third")
    if "loaded seed=7855 play=44 " in log:
        if not scores["0x009"] or scores["0x009"][0]["speed"] < 7:
            sys.exit("Missing run through home on 7855/44")
    for agent, samples in scores.items():
        v = samples[0]["speed"]
        if samples[0]["t"] > .06 or samples[-1]["t"] < v / 4:
            sys.exit(f"Incomplete run through home for {agent}")
        for p in samples:
            t = min(p["t"], v / 4)
            if abs(p["along"] - t * (v - 2 * t)) > .01:
                sys.exit(f"Broken run through plate for {agent} at {p}")
        print(agent, f"through plate at {v:.2f} m/s, stops after {samples[-1]['along']:.2f} m")
    if not rows and not scores:
        sys.exit("No arrivals")
    if "loaded seed=7855 play=113 " in log:
        if "BB_FORCE_SLIDE play=113 agent=0x104 base=2" not in log:
            sys.exit("Missing continuation on the force at second")
        lane = [float(v) for v in re.findall(r"BB_FORCE_CLEAR play=113 base=2 agent=0x084 .*?lane=([.0-9]+)", log)]
        if len(lane) < 3 or max(lane) < .75 or min(lane) < .40:
            sys.exit(f"Receiver walked through the restored slide: {lane}")
        samples = rows["0x104"]
        touch = min(samples, key=lambda p: abs(p["t"]))
        if not touch["slide"] or abs(touch["t"]) > .04 or touch["hip_z"] > 25:
            sys.exit(f"Runner not down at touch: {touch}")
        gap = [math.hypot(p["x"], p["y"] - 27.432*math.sqrt(2)) for p in samples if p["t"] <= .05]
        if gap[0] < 1.5 or gap[-1] > .06 or any(b > a+.02 for a, b in zip(gap, gap[1:])):
            sys.exit(f"Bad approach {gap}")
        print("Force at second: runner slides to bag")
    for agent, samples in rows.items():
        stance = [p for p in samples if .015 < p["t"] < .36]
        if len(stance) < 5:
            sys.exit(f"No settled stance for {agent}")
        feet = [(p["foot_x"], p["foot_y"]) for p in stance]
        drift = max(math.dist(a, b) for a in feet for b in feet)
        if drift > 1.0:
            sys.exit(f"{agent} moved off bag {drift:.2f} cm")
        print(agent, "slide" if stance[0]["slide"] else "brake", f"stance drift {drift:.2f} cm")


if __name__ == "__main__":
    for filename in sys.argv[1:]:
        check(filename)
