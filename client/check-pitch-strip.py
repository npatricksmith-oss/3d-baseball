"""Check seed 7, -BbPitchStrip -BbPitchStripStep=10, including -NullRHI."""
import math
from pathlib import Path
import re
import sys


def check(log):
    poses = {}
    for line in log.splitlines():
        if "BB_PITCHPOSE " not in line:
            continue
        fields = dict(re.findall(r"(\w+)=([^ ]+)", line))
        t = round(1000 * float(fields["t"]))
        poses[t] = fields

    def point(t, key):
        return tuple(map(float, poses[t][key].strip("()").split(",")))

    if not all(t in poses for t in range(-1100, 591, 10)):
        sys.exit("Incomplete delivery, expected a 10 ms strip")
    # Side view, measured against the moving lead hip. The old knee stayed
    # 22 cm toward home and never rose above the hip.
    hip, knee = point(-840, "lead_hip"), point(-840, "lead_knee")
    if not (hip[1] - 16 < knee[1] < hip[1] and knee[2] > hip[2] + 8):
        sys.exit("Missing high, slightly coiled lift")
    if abs(max(range(-1100, -500, 10), key=lambda t: point(t, "lead_knee")[2]) + 840) > 20:
        sys.exit("Lift out of sync with runner commitment")
    # During the arm circle the old elbow jumped 22 cm in 10 ms.
    for t in range(-450, -169, 10):
        if math.dist(point(t, "throw_elbow"), point(t - 10, "throw_elbow")) > 7:
            sys.exit(f"Throwing elbow jumped at {t} ms")
    if float(poses[-170]["sep"]) < 30:
        sys.exit("Shoulders opened with the hips before plant")
    if any(max(point(t, "leg_short")) > 1 for t in range(-1100, 591, 10)):
        sys.exit("Foot more than 1 cm short of target")
    if float(poses[0]["hand_off"]) > 1:
        sys.exit("Missed the sim release point")
    # The ball used to stop at the release point before leaving the hand.
    for t in (-20, -10, 0):
        if point(t, "hold")[1] - point(t - 10, "hold")[1] < 10:
            sys.exit(f"Hand stalled before release at {t} ms")
    print("Delivery passed from lift through recovery")


if __name__ == "__main__":
    check(Path(sys.argv[1]).read_text())
