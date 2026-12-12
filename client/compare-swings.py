"""Build side-by-side sheets from the most recent -BbSwingLineup run."""
from pathlib import Path
import re
import shutil
import subprocess

saved = Path(__file__).resolve().parent / "Saved"
shots = saved / "Shots"
log = (saved / "Logs/BaseballClient.log").read_text(errors="replace")
hitters = re.findall(r"BB_LINEUP batter=(\d+) style=(\w+) left=(\d) play=(\d+)", log)
if not hitters or "BB_RESULT" not in log or log.count("BB_SWINGSTRIP done") != len(hitters):
    raise SystemExit("Missing or incomplete -BbSwingLineup run")
if len({h[0] for h in hitters}) != len(hitters):
    raise SystemExit("Duplicate batter in lineup capture")
if len(hitters) < 18:
    print(f"Captured {len(hitters)} hitters with full swings. Others had no qualifying swing.")
magick = ["magick", "montage"] if shutil.which("magick") else ["montage"]
for angle in ("side", "pitcher", "catcher", "top"):
    for club, side in enumerate(("away", "home")):
        order = sorted((h for h in hitters if int(h[0]) >> 8 == club), key=lambda h: int(h[0]))
        if not order:
            continue
        args = []
        for frame, phase in enumerate(("Stance", "Lift", "Plant", "Contact zone", "Finish")):
            for batter, style, left, play in order:
                path = shots / f"lineup_{batter}_{angle}_{frame}.png"
                if not path.is_file() or path.stem not in log:
                    raise SystemExit(f"Missing capture for play {play} at {path}")
                label = f"{phase}   {style}   {'L' if left == '1' else 'R'}   #{play}"
                args.extend(["-label", label, str(path)])
        out = shots / f"lineup_{side}_{angle}.jpg"
        subprocess.run(magick + ["-background", "#14202d", "-fill", "white", "-font",
                       "DejaVu-Sans", "-pointsize", "14", *args, "-tile", f"{len(order)}x5",
                       "-geometry", "320x180+2+4", "-quality", "92", str(out)], check=True)
        print(out)
