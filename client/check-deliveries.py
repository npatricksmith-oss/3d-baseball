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
    # On these inning-ending outs, looking at the result of the pitch
    # used to hide runners who were on base at the start of the play.
    if any(f"loaded seed={seed} play={index} " in log for seed, index in
           ((67906, 31), (67906, 22), (7855, 198))) and (windup or not int(bases)):
        sys.exit(f"Lost the runners before the third out on play {play}")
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
    if "rubber" not in set_pos:
        sys.exit("Expected measurements against the rubber in field coordinates")
    if windup:
        if frame(-2.0)["lead"] - set_pos["rubber"] < -2 or set_pos["lead"] - set_pos["rubber"] > -14 or set_pos["wrist"] < frame(-2.0)["wrist"] + 22:
            sys.exit(f"Missing rocker or hand lift on {play}")
    elif set_pos["lead"] - set_pos["rubber"] < 38:
        sys.exit(f"Stretch lost its set on {play}")
    pivot = [p for p in rows if p["t"] < -.31]
    if max(abs(p["rear"]) for p in pivot) > 1 or max(p["short_cm"] for p in pivot) > 1:
        sys.exit(f"Rubber contact lost on {play}: {max(pivot, key=lambda p:p['short_cm'])}")
    if frame(-.84)["lift"] < 50 or abs(frame(0)["lead"] - 148) > 2:
        sys.exit(f"Stride changed on {play}")
    # Release height and player scale vary across saved plays. Check the
    # resulting extension, including for mirrored deliveries.
    pitch = [dict(re.findall(r"(\w+)=([-.\d]+)", line))
             for line in log.splitlines() if "BB_POWER " in line and "pitch=1 " in line]
    release = next((p for p in pitch if float(p["t"]) == 0), None)
    if not release or float(release["arm"]) < 60 or float(release["forward"]) < 30:
        sys.exit(f"Short pitching arm on {play}: {release}")
    if not any(.08 <= float(p["t"]) <= .18 and float(p["lean"]) > 16 for p in pitch):
        sys.exit(f"No glove-side finish on {play}")
    print(play, "windup" if windup else "stretch", "rubber and stride checked")
    return windup


if __name__ == "__main__":
    if {check(path) for path in sys.argv[1:]} != {False, True}:
        sys.exit("Supply both deliveries")
