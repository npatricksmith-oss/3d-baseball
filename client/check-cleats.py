"""Check solved stance contacts on 67906/31, 58186/89, 7855/44 or 7855/113."""
import math
import re
import sys
from collections import defaultdict
from pathlib import Path


def check(path):
    log = Path(path).read_text(errors="replace")
    by_throw = defaultdict(list)
    for line in log.splitlines():
        if "BB_CLEATS " in line:
            fields = dict(re.findall(r"(\w+)=([-\w.]+)", line.split("BB_CLEATS ")[1]))
            agent = fields.pop("agent")
            by_throw[agent].append({k: float(v) for k, v in fields.items()})
    if not by_throw:
        sys.exit(f"No contacts in {path}")
    for agent, rows in by_throw.items():
        play = int(rows[0]["play"])
        if play == 28 and agent == "0x184":
            if not rows[0]["flip"] or "from_z_cm=89" not in log:
                sys.exit("Low force feed was not an underhand flip")
            release = re.search(r"BB_LETGO play=28 agent=0x184 .*?hand_off=([.0-9]+)", log)
            gather = []
            for line in log.splitlines():
                if "BB_FIELDTHROW play=28 agent=0x184 " in line:
                    r = dict(re.findall(r"(\w+)=([-\w.]+)", line.split("BB_FIELDTHROW ")[1]))
                    if -.40 <= float(r["t"]) <= -.12:
                        gather.append(float(r["front_short_cm"]))
            if not gather or max(gather) > 2:
                sys.exit(f"Lead leg overextended before the running feed: {gather}")
            if not release or float(release[1]) > 1:
                sys.exit("Lost low feed at release")
        if play == 44 and agent == "0x188":
            if not any(p["hop"] and p["z"] > 2 and p["rz"] > 2 for p in rows):
                sys.exit("No airborne replacement step before long throw")
        if play == 89 and agent == "0x086" and rows[0]["run"] < 0.9:
            sys.exit("Shortstop did not throw on the move")
        # The old pose held a flat shoe as the stance moved beneath it.
        # Check the steps into and out of the brace as well as contact.
        for start, end in ((-.43, -.32), (.105, .28)):
            if not any(start <= p["t"] <= end and p["z"] >= 5 for p in rows):
                sys.exit(f"{agent} never lifted the stride shoe between {start} and {end}")
        for side, start, end in (("r", -0.27, -0.14), ("", -0.075, 0.09)):
            stance = [p for p in rows if start <= p["t"] <= end]
            if len(stance) < 3 or stance[-1]["t"] - stance[0]["t"] < 0.06:
                sys.exit(f"Missing stance for {agent} at {start}")
            xy = [(p[side+"x"], p[side+"y"]) for p in stance]
            drift = max(math.dist(a, b) for a in xy for b in xy)
            height = max(abs(p[side+"z"]) for p in stance)
            print(play, agent, side or "front", f"drift {drift:.2f} cm, height {height:.2f} cm")
            if drift > 1 or height > 1:
                sys.exit(f"Lost stance at {start} in {path}")


if __name__ == "__main__":
    for name in sys.argv[1:]:
        check(name)
