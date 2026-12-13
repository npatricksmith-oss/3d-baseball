"""Check seed 7, -BbPitchStrip -BbPitchStripStep=10, including -NullRHI."""
import math
from pathlib import Path
import re
import sys


def check(log):
    poses = {}
    power = {}
    for line in log.splitlines():
        if "BB_POWER " in line and "pitch=1 " in line:
            data = dict(re.findall(r"(\w+)=([^ ]+)", line))
            power[round(1000 * float(data["t"]))] = data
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
    # Measure relative to the throwing shoulder, independent of camera
    # angle or where the actor origin travels after the stride.
    if not set(poses).issubset(power):
        sys.exit("Missing shoulder and ball measurements")
    if min(float(power[t]["thigh"]) for t in range(-500, -249, 10)) < 15:
        sys.exit("Ball cut through the rear thigh on the hand break")
    if min(float(power[t]["forward"]) for t in range(-310, -169, 10)) > -42:
        sys.exit("Short arm draw")
    if float(power[-360]["rear"]) < 75 or float(power[-170]["rear"]) > 25:
        sys.exit("Missing load and extension off the rubber")
    if float(poses[-250]["knee_lead"]) < 40:
        sys.exit("Lead knee unfolded too early in the stride")
    if float(power[0]["arm"]) < 60 or float(power[0]["forward"]) < 32:
        sys.exit("Short release")
    if float(power[100]["lean"]) < 16:
        sys.exit("Missing glove-side follow-through")
    print("Delivery passed from lift through recovery")


if __name__ == "__main__":
    check(Path(sys.argv[1]).read_text())
