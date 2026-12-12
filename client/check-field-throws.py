"""Check a -BbStagingLog replay of saved seed 67906 play 31 at 60 fps.

Pass client/Saved/Logs/BaseballClient.log as the only argument.
"""
import re
import sys
from pathlib import Path


def check(log):
    if "BB_SAVED_PLAY loaded seed=67906 play=31 " not in log:
        sys.exit("Expected seed 67906 play 31")
    for agent in ("0x185", "0x184"):
        def rows(tag):
            marker = f"BB_{tag} play=31 agent={agent} "
            return [dict(re.findall(r"(\w+)=([-\d.]+)", line.split(marker)[1]))
                    for line in log.splitlines() if marker in line]

        poses = rows("FIELDTHROW")
        releases = rows("LETGO")
        if not releases or not poses:
            sys.exit(f"Missing throw by {agent}")
        at = min(poses, key=lambda p: abs(float(p["t"])))
        follow = min(poses, key=lambda p: abs(float(p["t"]) - 0.15))
        lead = float(at["lead_cm"])
        # Both used to release within 3 cm of vertical. Require a visible
        # forward bend, continued weight transfer and contact with the ball.
        if not (abs(float(at["t"])) < 0.002 and 0.13 <= float(follow["t"]) <= 0.17
                and 7 <= lead < float(follow["lead_cm"])
                and float(at["shown"]) >= 0.95 and float(at["front_short_cm"]) <= 1
                and float(releases[0]["hand_off"]) <= 1):
            sys.exit(f"{agent} failed: {at}, {follow}, {releases[0]}")
        print(f"{agent} shoulder lead {lead} cm, follow-through {follow['lead_cm']} cm")


if __name__ == "__main__":
    check(Path(sys.argv[1]).read_text(errors="replace"))
