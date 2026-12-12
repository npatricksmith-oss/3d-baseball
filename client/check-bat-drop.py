"""Pass -BbStagingLog replay logs for saved 7855 plays 58, 6 and 9, in any order."""
import math
import re
import sys
from pathlib import Path


def check(path):
    log = Path(path).read_text(errors="replace")
    loaded = re.search(r"BB_SAVED_PLAY loaded seed=7855 play=(\d+) ", log)
    if not loaded or "BB_RESULT" not in log:
        sys.exit(f"Incomplete replay: {path}")
    play = int(loaded[1])
    rows = [dict(token.split("=") for token in line.split("BB_BATDROP ")[1].split())
            for line in log.splitlines() if "BB_BATDROP " in line]
    if play == 9:
        if rows:
            sys.exit("Bat discarded on a continuing count")
        return play
    if play not in (6, 58) or len(rows) < 30:
        sys.exit(f"Missing bat flight: {path}")
    samples = []
    for row in rows:
        dt = float(row["dt"])
        knob, tip = (tuple(map(float, row[key].split(","))) for key in ("knob", "tip"))
        if abs(math.dist(knob, tip) - 86.36) > 0.1 or min(knob[2], tip[2]) < 3.4:
            sys.exit(f"Distorted or buried bat: {row}")
        if int(row["walk"]) != int(play == 6):
            sys.exit(f"Wrong drop type: {row}")
        if samples:
            t, k, b = samples[-1]
            if not 0 <= dt - t < 0.08 or max(math.dist(k, knob), math.dist(b, tip)) > 850 * (dt - t) + 0.2:
                sys.exit(f"Discontinuous drop: {row}")
        samples.append((dt, knob, tip))
    # Recorded contact on 58 at 0.494 s, ball four on 6 at 0.728 s.
    release = float(rows[0]["t"]) - samples[0][0]
    low, high = (0.93, 1.14) if play == 6 else (0.75, 0.96)
    if not low <= release <= high or samples[0][0] > 0.06 or samples[0][1][2] < 90:
        sys.exit(f"Wrong release on {play}: {rows[0]}")
    end, k, b = samples[-1]
    if end < 1.4 or max(k[2], b[2]) > 5 or max(abs(k[0]), abs(b[0])) > 95:
        sys.exit(f"Bat did not settle near home: {rows[-1]}")
    side = (k[1] + b[1]) / 2
    if not 120 < side * (-1 if play == 6 else 1) < 185:
        sys.exit(f"Wrong side or distance: {rows[-1]}")
    if any(max(math.dist(a, k), math.dist(c, b)) > 0.1 for t, a, c in samples if t > 1.1):
        sys.exit(f"Bat kept moving on {play}")
    print(f"Play {play}: released at {release:.3f} s, resting {side:.1f} cm across from home")
    return play


if __name__ == "__main__" and {check(p) for p in sys.argv[1:]} != {6, 9, 58}:
    sys.exit(__doc__)
