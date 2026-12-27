#!/usr/bin/env python3
"""How many runners are put out going on to second, third and home on batted balls (issue #337).

    python3 analysis/retrosheet/outs_on_bases.py DIR [--sim CSV --games N]

DIR holds Retrosheet event files (2024*.EVA, 2024*.EVN; the Chadwick mirror has them). An out
counts when the scorer marks a runner as out on his way (`2XH(82)`). Forced runners put out on a
ground ball are mostly written another way, so this is close to the tag plays. The table splits
them by who had the batted ball first. `--sim`: the CSV of bb_game's outs_on_bases example.
"""

import argparse
import collections
import csv
import pathlib
import re

BASES = {"2": "second", "3": "third", "H": "home"}
NO_BALL_IN_PLAY = re.compile(r"(K|W|I|HP|NP|SB|CS|PO|WP|PB|OA|BK|DI)")
OUT = re.compile(r"[B123]X([23H])((?:\([^)]*\))*)")


def outs(line):
    main, _, moves = line.rstrip().split(",", 6)[6].partition(".")
    first = re.search(r"\d", main)
    if NO_BALL_IN_PLAY.match(main) or not first:
        return
    for move in moves.split(";"):
        out = OUT.match(move)
        # An error in the brackets: he was safe after all.
        if out and not re.search(r"\(\d*E\d", out[2]):
            yield out[1], int(first[0]) >= 7


def mlb(folder):
    games, found = 0, collections.Counter()
    for file in sorted(folder.glob("*.EV?")):
        for line in file.read_text(encoding="latin1").splitlines():
            games += line.startswith("id,")
            if line.startswith("play,"):
                found.update(outs(line))
    return games, found


def played(file):
    with file.open() as f:
        return collections.Counter(
            ("H" if x["base"] == "4" else x["base"], int(x["first"]) >= 7)
            for x in csv.DictReader(f)
        )


def table(name, games, found):
    print(f"\n{name}, {games} games: runners out in 100 games (number)")
    print(f"{'':8}{'infielder first':>20}{'outfielder first':>20}")
    for base, at in BASES.items():
        row = [found[base, outfield] for outfield in (False, True)]
        print(f"{at:8}" + "".join(f"{100 * n / games:13.1f} ({n:4})" for n in row))


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("folder", type=pathlib.Path)
    ask.add_argument("--sim", type=pathlib.Path)
    ask.add_argument("--games", type=int, default=300)
    args = ask.parse_args()
    table("MLB", *mlb(args.folder))
    if args.sim:
        table("The game", args.games, played(args.sim))


if __name__ == "__main__":
    main()
