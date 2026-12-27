#!/usr/bin/env python3
"""What fielders were doing when they made an error, by position (issue #873).

    python3 analysis/retrosheet/errors_by_kind.py DIR [--list POSITION]

DIR holds Retrosheet event files (*.EVA, *.EVN; the Chadwick mirror has them). Numbers are errors
a club and 162 games. `--list 3` prints the plays with an error by the first baseman.
"""

import argparse
import collections
import pathlib
import re

ERROR = re.compile(r"E(\d)((?:/TH[23H1]?)?)")


def errors(event):
    """(position, kind) of each error in one event."""
    main, _, moves = event.partition(".")
    found = []
    # Every advance or out that names an error, and the play itself.
    for part, on_play in [(p, True) for p in main.split(";")] + [
        (m, False) for m in moves.split(";")
    ]:
        for e in ERROR.finditer(part):
            position, thrown = int(e[1]), e[2].startswith("/TH")
            found.append((position, kind(main, part, on_play, e, thrown), thrown))
    # One wild throw can be written behind two runners.
    return dict.fromkeys(found)


def kind(main, part, on_play, e, thrown):
    batted = re.match(r"(S|D|T|HR|DGR|FC|E|\d)", main) and not re.match(r"(SB|DI)", main)
    if main.startswith("C/E") or main.startswith("C/"):
        return "interference"
    if main.startswith("FLE"):
        return "foul fly dropped"
    if re.match(r"PO(?!CS)", main) and on_play or "PO" in main and not batted:
        return "pickoff, thrown" if thrown else "pickoff, caught"
    if re.search(r"(SB|CS|DI)", main) and not batted:
        return "steal, thrown" if thrown else "steal, caught"
    if not batted:
        return "after a pitch, thrown" if thrown else "after a pitch, other"
    if thrown:
        if "/BG" in main or "/SH" in main or "/BP" in main:
            return "bunt, thrown"
        outfielder = int(e[1]) >= 7
        return "outfield throw" if outfielder else "batted ball, thrown"
    # `63E3`, `6E3`: somebody threw it to him.
    before = part[: e.start()]
    if re.search(r"\d$", before):
        return "throw not caught"
    if on_play and part.startswith("E"):
        if re.search(r"/(F|P|L|BP)", main):
            return "ball in the air dropped"
        return "bunt missed" if "/BG" in main else "ground ball missed"
    return "ball got away (runners advance)"


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("folder", type=pathlib.Path)
    ask.add_argument("--list", type=int)
    args = ask.parse_args()
    games, table = 0, collections.Counter()
    for file in sorted(args.folder.glob("*.EV?")):
        for line in file.read_text(encoding="latin1").splitlines():
            games += line.startswith("id,")
            if not line.startswith("play,"):
                continue
            event = line.rstrip().split(",", 6)[6]
            for position, what, _ in errors(event):
                table[position, what] += 1
                if args.list == position:
                    print(f"{what:34}{event}")
    club = 162 / (2 * games)
    kinds = sorted({k for _, k in table}, key=lambda k: -sum(n for (_, q), n in table.items() if q == k))
    print(f"{games} games, errors a club and 162 games\n{'':34}" + "".join(f"{p:6}" for p in range(1, 10)) + "   all")
    for k in kinds + [None]:
        row = [sum(n for (q, w), n in table.items() if q == p and k in (w, None)) * club for p in range(1, 10)]
        print(f"{k or 'all':34}" + "".join(f"{x:6.1f}" for x in row) + f"{sum(row):6.1f}")


if __name__ == "__main__":
    main()
