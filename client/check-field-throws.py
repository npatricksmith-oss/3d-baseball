"""Check a -BbStagingLog replay of saved seed 67906 play 31 at 30 or 60 fps.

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

        # The visible glove closes before the bare hand takes possession.
        grips = rows("GRIP")
        closed = [i for i, p in enumerate(grips) if float(p["close"]) > .95
                  and float(p["curl"]) < .05 and float(p["transfer"]) == 0]
        carried = [i for i, p in enumerate(grips) if float(p["curl"]) > .95
                   and float(p["close"]) < .05 and float(p["transfer"]) == 1]
        if not closed or not carried or max(closed) >= min(carried):
            sys.exit(f"{agent} missed glove closure or finger wrap")
        power = rows("POWER")
        release = next((p for p in power if float(p["t"]) == 0), None)
        if not release or float(release["arm"]) < 58 or float(release["forward"]) < 34:
            sys.exit(f"{agent} arm folded at release: {release}")
        if not any(-.26 <= float(p["t"]) <= -.10 and float(p["forward"]) < -38 for p in power):
            sys.exit(f"{agent} cut the backswing short")
        if not any(.08 <= float(p["t"]) <= .19 and float(p["lean"]) > 5 for p in power):
            sys.exit(f"{agent} missing glove-side finish")

        # During the handoff the grip should meet the moving pocket.
        # The 0.15 phase window spans just over one frame at 30 fps.
        gaps = [float(p["gap_cm"]) for p in rows("TRANSFER")
                if 0.9 <= float(p["phase"]) <= 1.05]
        if not gaps or max(gaps) > 2:
            sys.exit(f"{agent} missed the glove pocket during transfer: {gaps}")
        print(f"{agent} maximum handoff gap {max(gaps)} cm")
        # The hips must drive forward as the rear leg extends. A planted
        # shoe alone also passes for a throw made entirely with the arm.
        drive = rows("DRIVE")
        if not drive:
            sys.exit(f"Missing lower-body samples for {agent}")
        load = min(drive, key=lambda p: abs(float(p["t"]) + .215))
        push = min(drive, key=lambda p: abs(float(p["t"]) + .075))
        let_go = min(drive, key=lambda p: abs(float(p["t"])))
        # The knee's opening is taken from its deepest bend to the release, not between
        # the load and push instants: with the heel let up off the ground the knee goes
        # on bending after the load (the hips are still coming over the foot) and opens
        # in the last tenth of a second.
        deepest = max(float(p["rear_bend"]) for p in drive if -.25 <= float(p["t"]) <= -.075)
        if (deepest - float(let_go["rear_bend"]) < 20
                or float(let_go["hips"]) - float(load["hips"]) < 25
                or float(let_go["hip_z"]) - float(load["hip_z"]) < 6):
            sys.exit(f"{agent} missing drive through the throw")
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
        # The third baseman used to lock his knee twice between plant and
        # release, losing 20 degrees of flexion in one frame on the second lock.
        plant = [p for p in poses if -0.14 <= float(p["t"]) <= 0.05]
        bend = [float(p["front_knee_deg"]) for p in plant]
        if (len(plant) < 5 or float(plant[0]["t"]) > -0.10
                or float(plant[-1]["t"]) < 0.02 or min(bend) < 10
                or max(float(p["front_short_cm"]) for p in plant) > 0.5):
            sys.exit(f"{agent} front leg lost its plant: {bend}")
        # Catch a snap even if both endpoints stay bent. Allow 12 degrees
        # per 60 Hz frame and scale for actual sample intervals.
        for a, b in zip(plant, plant[1:]):
            dt = float(b["t"]) - float(a["t"])
            change = abs(float(b["front_knee_deg"]) - float(a["front_knee_deg"]))
            if dt > 0.045 or change > 720 * dt + 1:
                sys.exit(f"{agent} discontinuous plant: {a}, {b}")
        if agent == "0x184":
            # He steps away after the relay. By 0.30 s the walk must be
            # carrying the legs again, as in the original replay.
            step = min(poses, key=lambda p: abs(float(p["t"]) - 0.30))
            if abs(float(step["t"]) - 0.30) > 0.03 or float(step["legs"]) > 0.25:
                sys.exit(f"Relay man held the plant into his walk: {step}")
        print(f"{agent} shoulder lead {lead} cm, follow-through {follow['lead_cm']} cm")


if __name__ == "__main__":
    check(Path(sys.argv[1]).read_text(errors="replace"))
