"""Check solved stance contacts and crow-hop travel in saved fielding plays."""
import math
import re
import sys
from collections import defaultdict
from pathlib import Path


def check_hop(log, agent, play, drive):
    # Airborne feet alone used to pass even when the player hopped backward.
    # Measure in centimetres along the flight for both throwing sides.
    def at(t):
        return min(drive, key=lambda p: abs(p["t"] - t))

    begin, land, release = at(-.43), at(-.27), at(0)
    through = [p["hips"] for p in drive if -.43 <= p["t"] <= .15]
    if (land["rear"] < begin["rear"] + 20 or not 70 <= release["front"] - land["rear"] <= 110
            or release["hips"] < begin["hips"] + 65
            or at(.15)["hips"] < release["hips"] + 10
            or any(a > b + 1 for a, b in zip(through, through[1:]))):
        sys.exit(f"{agent} lost forward travel on the crow hop: {begin}, {land}, {release}")
    if max(p["rear_bend"] for p in drive if -.30 <= p["t"] <= -.18) - at(-.09)["rear_bend"] < 15:
        sys.exit(f"{agent} did not drive off the replacement step")

    toss = re.search(rf"BB_TOSS play={play} agent={agent} release=([\d.]+)", log)
    if not toss:
        sys.exit(f"No timed throw for {agent}")
    hand = re.search(rf"BB_LETGO play={play} agent={agent} .*?hand_off=([.0-9]+)", log)
    if not hand or float(hand[1]) > 1:
        sys.exit(f"{agent} missed the ball at the visible release point")
    zero = float(toss[1])
    samples = [(float(t) - zero, int(shown)) for t, shown in re.findall(
        rf"BB_SHADOW play={play} t=([\d.]+) reset=0 shown=(\d)", log)]
    held = [shown for t, shown in samples if -.43 <= t < -.01]
    free = [shown for t, shown in samples if .01 < t < .30]
    if not held or any(held) or not free or not all(free):
        sys.exit(f"{agent} wrong shadow during possession or flight: {held}, {free}")
    print(f"{agent} forward travel {release['hips'] - begin['hips']:.1f} cm, shadow timing checked")


def check(path):
    log = Path(path).read_text(errors="replace")
    by_throw = defaultdict(list)
    hips = defaultdict(list)
    for line in log.splitlines():
        if "BB_CLEATS " in line:
            tag, samples = "BB_CLEATS ", by_throw
        elif "BB_DRIVE " in line:
            tag, samples = "BB_DRIVE ", hips
        else:
            continue
        fields = dict(re.findall(r"(\w+)=([-\w.]+)", line.split(tag)[1]))
        agent = fields.pop("agent")
        samples[agent].append({k: float(v) for k, v in fields.items()})
    if not by_throw:
        sys.exit(f"No contacts in {path}")
    for agent, rows in by_throw.items():
        play = int(rows[0]["play"])
        # On a running feed the heel lifts earlier, keeping the knee
        # from snapping straight as the hips cross the push foot.
        bends = [p["rear_bend"] for p in hips[agent] if -.14 <= p["t"] <= 0]
        if not bends or min(bends) < 10:
            sys.exit(f"{agent} missing drive or locked rear knee: {bends}")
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
        if (play, agent) in ((44, "0x188"), (17, "0x087"), (112, "0x189")):
            check_hop(log, agent, play, hips[agent])
            if not any(p["hop"] and p["z"] > 2 and p["rz"] > 2 for p in rows):
                sys.exit("No airborne replacement step before long throw")
        if (play, agent) in ((89, "0x086"), (112, "0x189")):
            # The final timeline sample interpolates to the holding
            # height on these rollers. It must not turn into a chest catch.
            touch = re.search(rf"BB_CATCHRUN play={play} agent={agent} .*?run_mps=([.0-9]+) "
                              r"thrown=0 ball_z_cm=([.0-9]+)", log)
            if not touch or float(touch[1]) < 5 or float(touch[2]) > 12:
                sys.exit(f"{agent} lost the running ground ball")
            if f"BB_PICKUP play={play} agent={agent} " not in log:
                sys.exit(f"{agent} missed the ground-ball step")
            exchanges = [(float(phase), float(gap), float(forward))
                         for phase, gap, forward in re.findall(
                             rf"BB_TRANSFER play={play} agent={agent} phase=([.0-9]+) "
                             r"gap_cm=([.0-9]+) pocket_y=([-.0-9]+)", log)]
            gaps = [gap for phase, gap, _ in exchanges if .9 <= phase <= 1.05]
            if not gaps or max(gaps) > 1 or any(y < -15 for phase, _, y in exchanges if phase <= 1.05):
                sys.exit(f"{agent} lost the running catch during transfer: {exchanges}")
        if play == 89 and agent == "0x086" and rows[0]["run"] < 0.9:
            sys.exit("Shortstop did not throw on the move")
        # The old pose held a flat shoe as the stance moved beneath it.
        # Check the steps into and out of the brace as well as contact.
        for start, end in ((-.43, -.32), (.105, .28)):
            if not any(start <= p["t"] <= end and p["z"] >= 5 for p in rows):
                sys.exit(f"{agent} never lifted the stride shoe between {start} and {end}")
        # A planted shoe is read at the cleats under the ball of the foot (cx, cy, cz):
        # they stay where they are while the heel comes up off the ground.
        for side, start, end in (("r", -0.27, -0.14), ("", -0.075, 0.09)):
            stance = [p for p in rows if start <= p["t"] <= end]
            if len(stance) < 3 or stance[-1]["t"] - stance[0]["t"] < 0.06:
                sys.exit(f"Missing stance for {agent} at {start}")
            xy = [(p[side+"cx"], p[side+"cy"]) for p in stance]
            drift = max(math.dist(a, b) for a in xy for b in xy)
            height = max(abs(p[side+"cz"]) for p in stance)
            print(play, agent, side or "front", f"drift {drift:.2f} cm, height {height:.2f} cm")
            if drift > 1 or height > 1:
                sys.exit(f"Lost stance at {start} in {path}")


if __name__ == "__main__":
    for name in sys.argv[1:]:
        check(name)
