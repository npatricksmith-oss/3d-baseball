"""Check -BbStagingLog playback of the saved 7855/26 popup at 30 or 60 fps."""
import re
import sys
from pathlib import Path


def check(log):
    if "BB_SAVED_PLAY loaded seed=7855 play=26 " not in log:
        sys.exit("Expected saved play 7855/26")
    rows = [dict(re.findall(r"(\w+)=([-\d.]+)", line)) for line in log.splitlines()
            if "BB_FIRSTSTEP play=26 " in line]
    for pos in range(3, 10):
        frames = [r for r in rows if int(r["pos"]) == pos and 0.16 <= float(r["t"]) <= 0.75]
        if len(frames) < 14 or float(frames[0]["t"]) > 0.20 or float(frames[-1]["t"]) < 0.70:
            sys.exit(f"Missing first steps for position {pos}")
        turns = [abs(float(r["turn_deg"])) for r in frames]
        distance = sum(float(r["step_cm"]) for r in frames)
        # On this recording the shortstop hardly moves, while first base
        # opens away from the plate. Old playback turned them 64 and 136 degrees.
        if pos == 6 and (frames[0]["pending"] != "1" or distance > 15 or sum(turns) > 10):
            sys.exit("Shortstop turned in place or reacted late")
        if pos == 3 and (distance < 75 or not 25 < sum(turns) < 90
                         or not any(int(r["gait"]) in (3, 4, 5) for r in frames)):
            sys.exit("First baseman failed to open with his steps")
        for r, turn in zip(frames, turns):
            if turn > 0.6 * float(r["step_cm"]) + 0.01:
                sys.exit(f"Turn outran the feet: {r}")
        print(f"Position {pos}: {distance:.1f} cm, {sum(turns):.1f} degrees, peak {max(turns):.1f}")


if __name__ == "__main__":
    check(Path(sys.argv[1]).read_text(errors="replace"))
