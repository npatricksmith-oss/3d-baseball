"""Where the batter ends when an infielder's throw to first is charged as an error (issue #133).

Usage: python3 -I overthrows_at_first.py <dir with *.EVA/*.EVN> [more dirs]
Ground balls and bunts only. Two groups: reached on the throwing error (many of these only
pulled the first baseman off the bag), and an infield hit plus a throwing error that gave the
batter another base (a hit with a bad throw and no extra base is not charged, so not seen).
Compare with sim/crates/bb_game/examples/overthrow_probe.rs.
"""
import collections
import glob
import re
import sys

for folder in sys.argv[1:]:
    count, games = collections.Counter(), 0
    for path in glob.glob(f"{folder}/*.EV*"):
        for line in open(path, encoding="latin1"):
            games += line.startswith("id,")
            if not line.startswith("play,"):
                continue
            basic, _, advances = line.strip().split(",", 6)[6].partition(".")
            head, *mods = basic.split("/")
            if not any(re.match(r"B?G", m) for m in mods):
                continue
            batter = next((a for a in advances.split(";") if a.startswith("B")), "")
            # Where he ended: put out there, or the base.
            end = "out at " + batter[2] if batter[1:2] == "X" else batter[2:3] or "1"
            if re.match(r"E[1-6]$", head) and any(m.startswith("TH") for m in mods):
                count["error", end] += 1
            elif re.match(r"S[1-6]?\d*$", head) and re.search(r"\(E[1-6]/TH", batter):
                count["hit and error", end] += 1
    print(folder, games, "games")
    for (kind, end), n in sorted(count.items()):
        print(f"  {kind:14} batter ends {end:9} {n:4}  {n / games:.4f} a game")
