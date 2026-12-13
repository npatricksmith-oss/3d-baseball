"""Check hand orientation and timing on -BbStagingLog fielding replays."""
from collections import defaultdict
from pathlib import Path
import re
import sys


def angle(a, b):
    return abs((a - b + 180) % 360 - 180)


def check(path):
    samples = defaultdict(lambda: defaultdict(list))
    log = Path(path).read_text(errors="replace")
    for line in log.splitlines():
        hit = re.search(r"BB_(RECEPTION|TRANSFER|CATCHRUN|PICKUP) play=(\d+) agent=(0x\w+) (.*)", line)
        if hit:
            tag, play, agent, rest = hit.groups()
            samples[play, agent][tag].append({
                k: float(v) for k, v in re.findall(r"(\w+)=([-\d.]+)", rest)
            })
    grounders = {(51001, 112): "0x189", (58186, 89): "0x086", (67906, 31): "0x185",
                 (7855, 113): "0x085", (7855, 44): "0x188", (58186, 28): "0x184",
                 (67906, 17): "0x087"}
    expected = {**grounders, (7855, 26): "0x086"}
    rollers = set()
    for seed, play in re.findall(r"loaded seed=(\d+) play=(\d+)", log):
        target = expected.get((int(seed), int(play)))
        if (int(seed), int(play)) in grounders:
            rollers.add((play, target))
        if target and not samples[play, target]["RECEPTION"]:
            sys.exit(f"{seed}/{play} missing reception for {target}")
    checked = 0
    for (play, agent), group in samples.items():
        poses = group["RECEPTION"]
        if not poses:
            continue
        name = f"{play} {agent}"

        def at(t):
            return min(poses, key=lambda p: abs(p["t"] - t))

        catch = at(0)
        if abs(catch["t"]) > .002:
            sys.exit(f"{name} missing contact")
        if catch["facing"] < .96 or abs(catch["fingers"]) > .2:
            sys.exit(f"{name} pointed fingertips into the arrival: {catch}")
        if any(p["close"] > .05 for p in poses if p["t"] <= 0) or at(.07)["close"] < .9:
            sys.exit(f"{name} must close after contact")
        if (play, agent) in rollers:
            if catch["line_cm"] > 1 or any(p["line_cm"] > 1 for p in poses if p["t"] == 0):
                sys.exit(f"{name} missed the incoming grounder: {catch}")
            if not group["PICKUP"] or catch["y"] < 20 or catch["z"] > 12 or at(-.10)["z"] > 25:
                sys.exit(f"{name} did not field low and in front: {catch}")
            if angle(catch["hips"], catch["chest"]) < 8:
                sys.exit(f"{name} lost waist rotation")
            turn = [p for p in poses if -.04 <= p["t"] <= .27]
            for a, b in zip(turn, turn[1:]):
                if angle(a["yaw"], b["yaw"]) > 600 * (b["t"] - a["t"]) + 2:
                    sys.exit(f"{name} snapped to throw at {b['t']}")
            if angle(at(.065)["yaw"], catch["yaw"]) > 8:
                sys.exit(f"{name} turned away before the pickup")
        transfer = group["TRANSFER"]
        grip = [p for p in transfer if .9 <= p["phase"] <= 1.05]
        if not grip or max(p["gap_cm"] for p in grip) > 1:
            sys.exit(f"{name} missed exchange: {grip}")
        if any(p["open"] < .95 or p["outside"] < 7 for p in grip):
            sys.exit(f"{name} took the ball through the leather: {grip}")
        if any(p["outside"] < 4 for p in transfer if .73 <= p["phase"] <= 1.25):
            sys.exit(f"{name} wrist crossed the pocket")
        checked += 1
        print(name, "open at contact, transfer through palm checked")
    if not checked:
        sys.exit(f"No receptions in {path}")


if __name__ == "__main__":
    for filename in sys.argv[1:]:
        check(filename)
