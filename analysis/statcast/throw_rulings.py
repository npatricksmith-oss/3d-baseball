#!/usr/bin/env python3
"""How MLB's scorers rule throws to first that give no out: a hit or an error (issue #873).

    python3 analysis/statcast/throw_rulings.py 2024 --cache DIR

Sources: Savant First Base Receiving (`throws_to_first.py`, same DIR) for the throw and for how
long the ball was at first before the batter, and the play's text from statsapi.mlb.com for the
ruling. Third basemen and shortstops. Answers are kept in DIR.
"""

import argparse
import collections
import concurrent.futures
import json
import pathlib

import throws_to_first as first

FIELDS = "allPlays,result,description,playEvents,playId"
THROWERS = {5: "throwing error by third baseman", 6: "throwing error by shortstop"}


def texts(game, folder):
    """Each pitch of the game, and what the play it ended was called."""
    path = folder / f"plays-{game}.json"
    if not path.exists():
        url = f"https://statsapi.mlb.com/api/v1/game/{game}/playByPlay?fields={FIELDS}"
        done = first.subprocess.run(
            ["curl", "-sfg", "--retry", "4", url], capture_output=True, check=True
        )
        path.write_bytes(done.stdout)
    for play in json.loads(path.read_text())["allPlays"]:
        for event in play["playEvents"]:
            if event.get("playId"):
                yield event["playId"], play["result"].get("description", "")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("season", type=int)
    parser.add_argument("--cache", type=pathlib.Path, required=True)
    args = parser.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    safe = {
        x["play_id"]: x
        for _, x in first.throws(args.season, args.cache)
        if x["throw_pos_id"] in THROWERS and not x["is_hit_into_play_field_out"]
    }
    games = sorted({x["game_pk"] for x in safe.values()})
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        ruled = dict(p for game in pool.map(lambda g: list(texts(g, args.cache)), games) for p in game)
    rows = collections.defaultdict(collections.Counter)
    for play, x in safe.items():
        text = ruled.get(play, "")
        charged = THROWERS[x["throw_pos_id"]] in text
        rows[x["bin_time_X10"]]["error" if charged else "no"] += 1
    print(f"{len(safe)} throws to first with no out")
    print("ball before the batter, s   throws   the thrower charged")
    for tenths, n in sorted(rows.items(), key=lambda r: (r[0] is None, r[0])):
        ahead = "?" if tenths is None else f"{tenths / 10:.1f}"
        print(f"{ahead:>25}   {n.total():6}   {n['error'] / n.total():18.0%}")


if __name__ == "__main__":
    main()
