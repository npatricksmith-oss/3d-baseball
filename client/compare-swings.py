"""Build side-by-side sheets from the most recent -BbSwingLineup run."""
import argparse
from pathlib import Path
import re
import shutil
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--since-ms", type=int, default=0, help="Earliest acceptable run start in Unix milliseconds")
args = parser.parse_args()
saved = Path(__file__).resolve().parent / "Saved"
shots = saved / "Shots"
log = (saved / "Logs/BaseballClient.log").read_text(errors="replace")
starts = re.findall(r"BB_LINEUP_START unix_ms=(\d+)", log)
if len(starts) != 1 or int(starts[0]) < args.since_ms:
    raise SystemExit("Missing or stale lineup run")
start_ns = int(starts[0]) * 1_000_000
captures = set(re.findall(r'Tracing Screenshot "(lineup_\w+)" taken with size:', log))
hitters = re.findall(r"BB_LINEUP batter=(\d+) style=(\w+) left=(\d) play=(\d+)", log)
if not hitters or "BB_RESULT" not in log or log.count("BB_SWINGSTRIP done") != len(hitters):
    raise SystemExit("Missing or incomplete -BbSwingLineup run")
if len({h[0] for h in hitters}) != len(hitters):
    raise SystemExit("Duplicate batter in lineup capture")
if len(hitters) < 18:
    print(f"Captured {len(hitters)} hitters with full swings. Others had no qualifying swing.")
magick = ["magick", "montage"] if shutil.which("magick") else ["montage"]
# Check actual poses before making sheets. No two hitters should share the
# same stance and kick, and the front foot must be down by the plant.
reach = re.findall(r"BB_SWINGPOSE .*?leg_short=\(([\d.]+),([\d.]+)\)", log)
if len(reach) != 5 * len(hitters) or any(max(float(a), float(b)) > 1 for a, b in reach):
    raise SystemExit("Check foot placement in the lineup poses")
signatures = set()
for batter, style, left, play in hitters:
    poses = re.findall(rf"BB_LINEUP_POSE batter={batter} frame=(\d) width=([-\d.]+) open=([-\d.]+) lift=([-\d.]+)", log)
    if [p[0] for p in poses] != list("01234"):
        raise SystemExit(f"Incomplete motion on play {play}")
    if abs(float(poses[0][3])) > .1 or float(poses[1][3]) < 1 or abs(float(poses[2][3])) > .1:
        raise SystemExit(f"Check lead foot on play {play}")
    signature = poses[0][1:3] + (poses[1][3],)
    if signature in signatures:
        raise SystemExit(f"Repeated stance and lift on play {play}")
    signatures.add(signature)
# Validate the whole run before replacing even the first comparison sheet.
angles = ("side", "pitcher", "catcher", "top", "broadcast")
for batter, _, _, play in hitters:
    for angle in angles:
        for frame in range(5):
            path = shots / f"lineup_{batter}_{angle}_{frame}.png"
            if path.stem not in captures or not path.is_file():
                raise SystemExit(f"Missing capture for play {play} at {path}")
            if path.stat().st_mtime_ns < start_ns:
                raise SystemExit(f"Stale capture for play {play} at {path}")
for angle in angles:
    for club, side in enumerate(("away", "home")):
        order = sorted((h for h in hitters if int(h[0]) >> 8 == club), key=lambda h: int(h[0]))
        if not order:
            continue
        args = []
        for frame, phase in enumerate(("Stance", "Lift", "Plant", "Contact zone", "Finish")):
            for batter, style, left, play in order:
                path = shots / f"lineup_{batter}_{angle}_{frame}.png"
                label = f"{phase}   {style}   {'L' if left == '1' else 'R'}   #{play}"
                args.extend(["-label", label, str(path)])
        out = shots / f"lineup_{side}_{angle}.jpg"
        subprocess.run(magick + ["-background", "#14202d", "-fill", "white", "-font",
                       "DejaVu-Sans", "-pointsize", "14", *args, "-tile", f"{len(order)}x5",
                       "-geometry", "320x180+2+4", "-quality", "92", str(out)], check=True)
        print(out)
