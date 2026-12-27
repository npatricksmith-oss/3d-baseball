#!/usr/bin/env python3
"""Where infielders' throws reach first base, and how often they give an out (issues #873, #908).

    python3 analysis/statcast/throws_to_first.py 2024 --cache DIR

Source: Baseball Savant, First Base Receiving
(https://baseballsavant.mlb.com/leaderboard/first-base-scoops-receiving): every throw to first
by a second baseman, third baseman or shortstop that came within 8 ft of the bag, with where it
was let go and where it was at the 8 ft perimeter or in the glove. Throws farther off are not
in it. Each thrower's answer is kept in DIR, so that a second run asks for nothing.
"""

import argparse
import csv
import io
import json
import math
import pathlib
import subprocess
import time

SITE = "https://baseballsavant.mlb.com/leaderboard/"
FT = 0.3048
POSITIONS = {4: "2B", 5: "3B", 6: "SS"}


def get(path, cache):
    if not cache.exists():
        # curl: the site refuses Python's own client.
        done = subprocess.run(
            ["curl", "-sfg", "--retry", "4", SITE + path], capture_output=True, check=True
        )
        cache.write_bytes(done.stdout)
        time.sleep(0.2)
    return cache.read_text(encoding="utf-8-sig")


def throws(season, folder):
    query = f"season[]={season}&min=1&gameType[]=R"
    listing = get(
        f"first-base-scoops-receiving?type=throw_fielder_id&{query}&csv=true",
        folder / f"throwers-{season}.csv",
    )
    for man in csv.DictReader(io.StringIO(listing)):
        text = get(
            f"services/first-base-receiving/{man['id']}?type=throw_fielder_id&{query}",
            folder / f"{season}-{man['id']}.json",
        )
        for x in json.loads(text)["data"]:
            yield man["id"], x


def across(x):
    """Metres to the side of the line from the hand to the bag, and the throw's length."""
    ox, oy = x["intercept_ball_was_released_x"], x["intercept_ball_was_released_y"]
    lx, ly = x["bag_x"] - ox, x["bag_y"] - oy
    length = math.hypot(lx, ly)
    dx, dy = x["catch_x"] - ox, x["catch_y"] - oy
    along, side = (dx * lx + dy * ly) / length, (dx * ly - dy * lx) / length
    # Straight on from where it was seen to the bag.
    return side * length / along * FT, length * FT


def rows(season, folder):
    for man, x in throws(season, folder):
        if x["intercept_ball_was_released_x"] is None or x["catch_x"] is None:
            continue
        wide, length = across(x)
        if not 5 < length < 80:
            continue
        yield {
            "man": man,
            "pos": x["throw_pos_id"],
            "length": length,
            "wide": wide,
            "z": x["catch_z"] * FT,
            "kind": x["throw_location_code_full"][3:],
            "out": x["is_hit_into_play_field_out"],
            "bin": x["bin_time_X10"],
            "released": x["intercept_ball_was_released_time"],
            "flight": x["time_at_catch"] - x["intercept_ball_was_released_time"],
        }


KINDS = ["On Target", "Wide", "High", "Low", "Scoop", "Bounce"]
IN_HAND_S = 0.2


def table(name, found):
    """Throws with time in hand: each kind's share by position, and how often it gave an out."""
    found = [x for x in found if x["kind"] in KINDS and x["margin"] >= IN_HAND_S]
    print(f"{name}: {len(found)} throws that beat the runner by {IN_HAND_S} s or more")
    print(f"{'':10}" + "".join(f"{p:>8}" for p in POSITIONS.values()) + f"{'out':>8}")
    for kind in KINDS:
        of = [x for x in found if x["kind"] == kind]
        shares = [
            sum(x["pos"] == p for x in of) / max(1, sum(x["pos"] == p for x in found))
            for p in POSITIONS
        ]
        outs = sum(x["out"] for x in of) / max(1, len(of))
        print(f"{kind:10}" + "".join(f"{100 * s:7.1f}%" for s in shares) + f"{100 * outs:7.1f}%")


def games(path):
    with path.open() as f:
        for x in csv.DictReader(f):
            if int(x["pos"]) in POSITIONS:
                yield {
                    "pos": int(x["pos"]),
                    "kind": x["kind"],
                    "out": int(x["out"]),
                    "margin": float(x["margin"]),
                }


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("season", type=int)
    ask.add_argument("--cache", type=pathlib.Path, required=True)
    ask.add_argument("--csv", type=pathlib.Path, help="write one row for each throw here")
    ask.add_argument("--sim", type=pathlib.Path, help="the CSV of bb_game's first_throw_probe")
    args = ask.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    found = list(rows(args.season, args.cache))
    if args.csv:
        with args.csv.open("w", newline="") as f:
            out = csv.DictWriter(f, found[0].keys())
            out.writeheader()
            out.writerows(found)
    print(f"{args.season}: {len(found)} throws")
    table("MLB", [{**x, "margin": x["bin"] / 10} for x in found if x["bin"] is not None])
    if args.sim:
        table("The game", list(games(args.sim)))


if __name__ == "__main__":
    main()
