"""Check a completed -BbSwingStrip run with all four outcomes in client/Saved."""
import re
from pathlib import Path

saved = Path(__file__).resolve().parent / "Saved"
log = (saved / "Logs/BaseballClient.log").read_text(errors="replace")
if "BB_RESULT" not in log:
    raise SystemExit("Incomplete run")

for index, kind in enumerate(("hit", "whiff", "take", "check")):
    start = re.search(rf"BB_SWINGSTRIP start kind={index} .*? end=([-\d.]+) peak_turn=([\d.]+)", log)
    launch = re.search(r" begin=([-\d.]+) ", start[0]) if start else None
    if not launch:
        raise SystemExit(f"Missing {kind} launch timing")
    begin = float(launch[1])
    if (kind == "take" and begin != -1) or (kind != "take" and begin < 0.22):
        raise SystemExit(f"Unexpected {kind} launch during the shared load")
    if kind == "check" and begin > 0.300:
        # The bat is still loaded at 300 ms. The hips may lead, but mustn't
        # have made a half swing while the hands are at the shoulder.
        early = re.search(r"BB_SWINGPOSE kind=3 t=0.300 .*? hip=([-\d.]+)", log)
        if not early or float(early[1]) > 15:
            raise SystemExit("Early check opened during the load")
    done = re.search(rf"BB_SWINGSTRIP done kind={kind} frames=(\d+)", log)
    if not start or not done:
        raise SystemExit(f"Missing {kind} strip")
    times = [round(float(t) * 1000) for t in re.findall(rf"BB_SWINGPOSE kind={index} t=(-?[\d.]+)", log)]
    # The old finish pulled the lead foot 2.8 cm off its mark. Allow
    # the sub-centimetre solver residual of the braced reference pose.
    reach = re.findall(rf"BB_SWINGPOSE kind={index} .*?leg_short=\(([\d.]+),([\d.]+)\)", log)
    if len(reach) != len(times) or any(max(float(a), float(b)) > 1 for a, b in reach):
        raise SystemExit(f"Check foot placement during {kind}")
    samples = list(range(-300, -300 + 10 * int(done[1]), 10))
    # On contact the batter can switch to running after the recorded finish.
    # Keep checking all four images even when the batting pose no longer applies.
    if kind == "hit":
        if not times or times[-1] < round(float(start[1]) * 1000) or times != samples[:len(times)]:
            raise SystemExit("Incomplete contact through the swing finish")
    elif not times or times != samples:
        raise SystemExit(f"Missing or misaligned {kind} poses")
    if kind in ("whiff", "check"):
        if (float(start[2]) < 65) != (kind == "check"):
            raise SystemExit(f"Wrong turn for {kind}")
        # Body return and full-swing finish hold in player-visuals §9.
        recovery = times[-1] - round(float(start[1]) * 1000)
        expected = 990 if kind == "whiff" else 750
        if not expected <= recovery <= expected + 10:
            raise SystemExit(f"{kind} stopped {recovery} ms after the bat track")
    for frame, t in enumerate(samples):
        tag = f"m{-t:03}" if t < 0 else f"p{t:03}"
        for angle in ("side", "pitcher", "catcher", "top"):
            path = saved / "Shots" / f"swingstrip_{kind}_{angle}_{frame:03}_{tag}ms.png"
            with path.open("rb") as f:
                if f.read(8) != b"\x89PNG\r\n\x1a\n":
                    raise SystemExit(f"Invalid screenshot {path}")
    print(f"{kind}: {len(times)} poses, {len(samples)} samples × 4 views through {samples[-1]} ms")
