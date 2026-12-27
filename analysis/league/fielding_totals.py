#!/usr/bin/env python3
"""MLB putouts, assists and errors for one club's season, by position, with the share of runs
that were unearned (issue #331).

    python3 analysis/league/fielding_totals.py 2023 2024 2025

Source: MLB Stats API (statsapi.mlb.com), regular season. Every figure is the league's total
divided by 30 clubs.
"""

import collections
import json
import sys
import urllib.request

API = "https://statsapi.mlb.com/api/v1/"
COUNTS = ("putOuts", "assists", "errors", "throwingErrors")
POSITIONS = ("P", "C", "1B", "2B", "3B", "SS", "LF", "CF", "RF")
PAGE = 1000


def splits(query):
    with urllib.request.urlopen(API + query, timeout=60) as answer:
        return json.load(answer)["stats"][0]["splits"]


def fielders(season):
    """Every player's line at every position."""
    rows = []
    while True:
        page = splits(
            f"stats?stats=season&group=fielding&season={season}&sportIds=1&gameType=R"
            f"&playerPool=ALL&limit={PAGE}&offset={len(rows)}"
        )
        rows += page
        if len(page) < PAGE:
            return rows


def show(name, count):
    made = count["putOuts"] + count["assists"]
    figures = "".join(f"{count[key] / 30:>16.1f}" for key in COUNTS)
    print(f"{name:<6}{figures}{made / (made + count['errors']):>8.4f}")


for season in sys.argv[1:] or ["2024"]:
    print(f"\n{season:<6}" + "".join(f"{key:>16}" for key in COUNTS) + f"{'pct':>8}")
    total = collections.Counter()
    by_position = collections.defaultdict(collections.Counter)
    for row in fielders(season):
        for key in COUNTS:
            number = row["stat"].get(key) or 0
            by_position[row["position"]["abbreviation"]][key] += number
            total[key] += number
    for position in POSITIONS:
        show(position, by_position[position])
    show("Club", total)
    clubs = splits(f"teams/stats?season={season}&sportIds=1&stats=season&group=pitching&gameType=R")
    runs = sum(row["stat"]["runs"] for row in clubs)
    earned = sum(row["stat"]["earnedRuns"] for row in clubs)
    print(f"Unearned runs: {100 * (runs - earned) / runs:.1f}%")
