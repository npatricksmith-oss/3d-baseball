#!/usr/bin/env python3
"""The numbers real major leaguers wear, by position, for bb_league's `shirts.rs`.

    python3 -I analysis/league/jersey_numbers.py CACHE.json          # shares by position
    python3 -I analysis/league/jersey_numbers.py CACHE.json --rust   # the table in shirts.rs

Source: MLB's public Stats API, the 26-man active roster of each of the 30 clubs on 10 August of
2022 to 2026 (statsapi.mlb.com/api/v1/teams/<id>/roster?rosterType=active&date=<date>). The rows
are fetched once and kept in CACHE.json; no names are kept. A man on five rosters counts five
times. Left out: designated hitters, two-way players and men listed only as "OF" or "IF" (no one
position), and 0 and 00, because the game's numbers go from 1 to 99.
"""

import json
import pathlib
import sys
import urllib.request

API = "https://statsapi.mlb.com/api/v1"
YEARS = range(2022, 2027)
GROUPS = {
    "PITCHER": ["P"],
    "CATCHER": ["C"],
    "CORNER": ["1B", "3B"],
    "MIDDLE": ["2B", "SS"],
    "OUTFIELD": ["LF", "CF", "RF"],
}


def get(url):
    with urllib.request.urlopen(url, timeout=60) as r:
        return json.load(r)


def fetch():
    rows = []
    for year in YEARS:
        for team in get(f"{API}/teams?sportId=1&season={year}")["teams"]:
            url = f"{API}/teams/{team['id']}/roster?rosterType=active&date={year}-08-10"
            for man in get(url)["roster"]:
                rows.append([year, man["position"]["abbreviation"], man.get("jerseyNumber", "")])
    return rows


def counts(rows, positions):
    out = [0] * 100
    for _, position, number in rows:
        if position in positions and number.isdigit():
            out[int(number)] += 1
    return out[1:]


def main():
    cache = pathlib.Path(sys.argv[1])
    if not cache.exists():
        cache.write_text(json.dumps(fetch()))
    rows = json.loads(cache.read_text())
    for name, positions in GROUPS.items():
        c = counts(rows, positions)
        if "--rust" in sys.argv:
            print(f"const {name}: [u16; 99] = [")
            for i in range(0, 99, 20):
                print("    " + ", ".join(map(str, c[i : i + 20])) + ",")
            print("];")
        else:
            total = sum(c)
            shares = [f"{100 * sum(c[a:b]) / total:4.0f}%" for a, b in [(0, 9), (9, 29), (29, 59), (59, 99)]]
            print(f"{name:9} {total:5} men   1-9 {shares[0]}   10-29 {shares[1]}   30-59 {shares[2]}   60-99 {shares[3]}")


if __name__ == "__main__":
    main()
