"""Check -BbStagingLog for a bases-empty pitch and a pitch with runners."""
from pathlib import Path
import re
import sys


def check(path):
    log = Path(path).read_text(errors="replace")
    m = re.search(r"BB_DELIVERY play=(\d+) bases=(\d+) windup=(\d+) preroll=([.\d]+)", log)
    if not m:
        sys.exit("Missing delivery selection")
    play, bases, wind, lead = m.groups()
    windup = wind == "1"
    if windup != (int(bases) == 0) or float(lead) != (2.30 if windup else 1.40):
        sys.exit(f"Unexpected delivery {m.groups()}")
    rows = [{k: float(v) for k, v in re.findall(r"(\w+)=([-.\d]+)", line)}
            for line in log.splitlines() if "BB_MOUND " in line]
    if not rows:
        sys.exit("No mound samples")

    def frame(t):
        sample = min(rows, key=lambda p: abs(p["t"] - t))
        if abs(sample["t"] - t) > .04:
            sys.exit(f"No sample at {t}")
        return sample

    set_pos = frame(-1.35)
    if windup:
        if frame(-2.0)["lead"] < -2 or set_pos["lead"] > -14 or set_pos["wrist"] < frame(-2.0)["wrist"] + 22:
            sys.exit(f"Missing rocker or hand lift on {play}")
    elif set_pos["lead"] < 38:
        sys.exit(f"Stretch lost its set on {play}")
    pivot = [p for p in rows if p["t"] < -.4]
    if max(abs(p["rear"]) for p in pivot) > 1 or max(p["short_cm"] for p in pivot) > 1:
        sys.exit(f"Rubber contact lost on {play}: {max(pivot, key=lambda p:p['short_cm'])}")
    if frame(-.84)["lift"] < 50 or abs(frame(0)["lead"] - 140) > 2:
        sys.exit(f"Stride changed on {play}")
    print(play, "windup" if windup else "stretch", "rubber and stride checked")
    return windup


if __name__ == "__main__":
    if {check(path) for path in sys.argv[1:]} != {False, True}:
        sys.exit("Supply both deliveries")
