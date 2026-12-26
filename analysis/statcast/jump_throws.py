#!/usr/bin/env python3
"""How a jump throw differs from an infielder's other throws to first.

    python3 analysis/statcast/jump_throws.py 2024 --cache DIR [--workers N]

MLB's highlight clips (statsapi.mlb.com, game content) name the jump throws in their titles. Each
clip carries the id of its play, which gives the path of the throw in Baseball Savant's First Base
Receiving service (see throws_to_first.py, which shares the cache). The speed is compared with what
the same man throws over that length (see hurried_throw_speed.py). The second table shows how often
the ball leaves from so high that the man must have jumped.
"""

import argparse
import collections
import concurrent.futures
import json
import pathlib
import re
import statistics
import subprocess

from arm_slot import path
from hurried_throw_speed import AT_EASE, share
from throws_to_first import throws

CONTENT = "https://statsapi.mlb.com/api/v1/game/{}/content"
NAMED = re.compile(
    r"(jump|leap)\w*[ -]?(and spins )?(throw|toss)|jumps and throws|mid-?air", re.I
)
LENGTHS = [30, 35, 40, 44, 60]
JUMP_FROM_Z = 2.15


def clips(game):
    """(play id, title) of the game's clips that speak of a jump throw."""
    done = subprocess.run(
        ["curl", "-sfg", "--retry", "4", CONTENT.format(game)], capture_output=True, check=True
    )
    shown = (json.loads(done.stdout).get("highlights") or {}).get("highlights") or {}
    for item in shown.get("items") or []:
        title = item.get("headline") or ""
        if NAMED.search(f"{title} | {item.get('description') or item.get('blurb') or ''}"):
            yield item.get("guid"), title


def main():
    args = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    args.add_argument("season", type=int)
    args.add_argument("--cache", type=pathlib.Path, required=True)
    args.add_argument("--workers", type=int, default=16)
    args = args.parse_args()
    found, own = {}, collections.defaultdict(list)
    for man, x in throws(args.season, args.cache):
        p = path(x)
        if not p:
            continue
        found[x["play_id"]] = man, x, p
        spare = x["bin_time_X10"]
        if spare is not None and AT_EASE[0] <= spare / 10 <= AT_EASE[1] and p["speed"] > 20:
            own[man].append(p["speed"] / share(p["length"]))
    games = sorted({x["game_pk"] for _, x, _ in found.values()})
    with concurrent.futures.ThreadPoolExecutor(args.workers) as pool:
        named = [c for game in pool.map(lambda g: list(clips(g)), games) for c in game]
    print(f"{args.season}: {len(games)} games, {len(named)} clips of a jump throw")
    rows = []
    for play, title in named:
        if play not in found:
            continue
        man, x, p = found[play]
        usual = statistics.median(own[man]) * share(p["length"]) if len(own[man]) > 10 else None
        rows.append((p["length"], p["speed"], p["z"], usual and p["speed"] / usual))
        kind = x["throw_location_code_full"][3:]
        part = f"{rows[-1][3]:.2f}" if usual else "-"
        print(f"{x['throw_pos_id']} {p['length']:5.1f} m {p['speed']:5.1f} m/s, {part} of his usual, "
              f"from {p['z']:.2f} m, {kind}: {title}")
    for name, column in zip(["length, m", "speed, m/s", "height, m", "part"], zip(*rows)):
        column = [v for v in column if v]
        print(f"{name}: middle {statistics.median(column):.2f}, {min(column):.2f} to {max(column):.2f}")
    print(f"\nShare of the shortstops' throws let go above {JUMP_FROM_Z} m, by length")
    for low, high in zip(LENGTHS, LENGTHS[1:]):
        z = [p["z"] for _, x, p in found.values()
             if x["throw_pos_id"] == 6 and low <= p["length"] < high]
        print(f"{low} to {high} m: {statistics.mean(v > JUMP_FROM_Z for v in z):.3f} of {len(z)}")
    print("\nHow the long throws from short and third come in")
    for name, high_hand in (("above 2.2 m", True), ("lower", False)):
        came = [x for _, x, p in found.values() if x["throw_pos_id"] in (5, 6)
                and p["length"] >= 38 and (p["z"] > 2.2) == high_hand]
        kinds = collections.Counter(x["throw_location_code_full"][3:] for x in came)
        parts = ", ".join(f"{k} {n / len(came):.2f}" for k, n in kinds.most_common())
        out = statistics.mean(x["is_hit_into_play_field_out"] for x in came)
        print(f"{name}: {len(came)} throws, {parts}; out {out:.2f}")


if __name__ == "__main__":
    main()
