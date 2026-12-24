#!/usr/bin/env python3
"""How hard MLB fielders throw, by length and situation (issues #125 and #126).

    python3 -I analysis/statcast/throw_speeds.py CACHE [--games 600] [--sim sim.csv]

Sources, fetched once into the folder CACHE:
- Baseball Savant's arm-strength leaderboard (CSV, 2023-2026) and, for 2024, every tracked throw
  of each player on it (`/leaderboard/arm-strength/<player>/<year>`: position, mph, play id);
- MLB's Stats API play-by-play of a random sample of 2024 games, joined by play id.

A throw's length is from where the ball was fielded (the hit coordinates, good to 1-2 m) to the
base. "Share" is the throw against its thrower's own hardest throws there: the mean of his top 1%
at first base, 5% at second, third and short, 10% in the outfield (Savant's arm strength).

`--sim` takes the CSV of the game's probe (`cargo run --release -p bb_game --example
throw_speeds -- 200 1000 > sim.csv`) and prints the same tables for it. Standard library
and curl.
"""
import argparse
import collections
import concurrent.futures
import csv
import io
import json
import math
import pathlib
import random
import statistics
import subprocess

SAVANT = "https://baseballsavant.mlb.com/leaderboard/arm-strength"
API = "https://statsapi.mlb.com/api/v1"
FIELDS = (
    "allPlays,result,event,eventType,count,outs,runners,movement,originBase,outBase,isOut,credits,"
    "player,id,position,code,credit,playEvents,playId,details,isInPlay,hitData,launchSpeed,"
    "launchAngle,trajectory,coordinates,coordX,coordY"
)
YEARS = (2023, 2024, 2025, 2026)
POS = {3: "1B", 4: "2B", 5: "3B", 6: "SS", 7: "LF", 8: "CF", 9: "RF"}
TOP = {3: 0.01, 4: 0.05, 5: 0.05, 6: 0.05, 7: 0.10, 8: 0.10, 9: 0.10}
QUALIFY = {3: 100, 4: 75, 5: 75, 6: 75, 7: 50, 8: 50, 9: 50}
# The game's typical arm by position (bb_game::play::ARM_MEAN_MPH), to put the game's throws on
# the same scale.
SIM_TOP = {3: 75.2, 4: 78.2, 5: 83.6, 6: 84.5, 7: 86.3, 8: 88.3, 9: 89.1}
TEAM_GAMES = 4860
FT = 0.3048
BASES = {1: (19.4, 19.4), 2: (0.0, 38.8), 3: (-19.4, 19.4)}
BINS = ((0, 8), (8, 12), (12, 16), (16, 20), (20, 25), (25, 30), (30, 35), (35, 40), (40, 45), (45, 60))


def get(path, url):
    """The text at `url`, kept in the file `path`."""
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["curl", "-sSf", "-m", "60", "--retry", "2", "-o", str(path), url], check=True)
    return path.read_text(encoding="utf-8-sig")


def get_all(jobs):
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        return list(pool.map(lambda j: get(*j), jobs))


def top_mean(speeds, pos):
    s = sorted(speeds, reverse=True)
    return statistics.mean(s[: max(1, round(TOP[pos] * len(s)))])


def line(values):
    v = sorted(values)
    q = " ".join(f"{v[int(p * (len(v) - 1))]:.2f}" for p in (0.1, 0.5, 0.9))
    return f"n {len(v):5d}  mean {statistics.mean(v):.3f}  sd {statistics.pstdev(v):.3f}  p10/50/90 {q}"


def leaderboard(cache):
    print("Average player's arm strength, mph (players' means weighted by throws)")
    boards = {}
    for y in YEARS:
        text = get(cache / f"arm{y}.csv", f"{SAVANT}?type=player&year={y}&minThrows=1&pos=&team=&csv=true")
        boards[y] = list(csv.DictReader(io.StringIO(text)))
    for p, name in POS.items():
        means = []
        for y in YEARS:
            k = name.lower()
            q = [(int(r[f"total_throws_{k}"]), float(r[f"arm_{k}"])) for r in boards[y] if r[f"arm_{k}"]]
            q = [x for x in q if x[0] >= QUALIFY[p]]
            means.append(sum(n * a for n, a in q) / sum(n for n, _ in q))
        print(f"  {name}: " + " ".join(f"{m:.1f}" for m in means) + f"  mean {statistics.mean(means):.1f}")
    return [r["player_id"] for r in boards[2024]]


def tracked(cache, players):
    """Every tracked throw of 2024: by play id, and each man's hardest mean by position."""
    texts = get_all([(cache / "throws" / f"{i}.json", f"{SAVANT}/{i}/2024") for i in players])
    plays, by_man = collections.defaultdict(list), collections.defaultdict(list)
    for t in (t for text in texts for t in json.loads(text)):
        if t["metric"] and t["pos"] in POS:
            plays[t["play_id"]].append((t["pos"], t["fielder_id"], t["metric"]))
            by_man[t["pos"], t["fielder_id"]].append(t["metric"])
    top = {k: top_mean(v, k[0]) for k, v in by_man.items() if len(v) >= 100}
    print("\nAll the league's throws together (Savant's printed average), and throws a team-game")
    for p, name in POS.items():
        v = [m for (q, _), ms in by_man.items() if q == p for m in ms]
        hard = " ".join(f">={c}: {sum(m >= c for m in v) / TEAM_GAMES:.2f}" for c in (60, 70, 80))
        print(f"  {name}: top share {top_mean(v, p):.1f} mph; {len(v) / TEAM_GAMES:.2f} tracked, {hard}")
    return plays, top


def play_rows(cache, plays, top, games):
    """The throws of the sampled games with their play: fielder, share, length, what happened."""
    sched = get(cache / "schedule.json", f"{API}/schedule?sportId=1&season=2024&gameType=R&startDate=2024-03-20&endDate=2024-09-30&fields=dates,games,gamePk,status,codedGameState")
    final = sorted({g["gamePk"] for d in json.loads(sched)["dates"] for g in d["games"] if g["status"]["codedGameState"] == "F"})
    random.seed(1)
    picks = random.sample(final, min(games, len(final)))
    texts = get_all([(cache / "plays" / f"{g}.json", f"{API}/game/{g}/playByPlay?fields={FIELDS}") for g in picks])
    rows = []
    for p in (p for text in texts for p in json.loads(text).get("allPlays", [])):
        hit = [e for e in p["playEvents"] if e.get("details", {}).get("isInPlay")]
        c = hit[-1].get("hitData", {}).get("coordinates", {}) if hit else {}
        if "coordX" not in c:
            continue
        x, y = (c["coordX"] - 125.42) * 2.495 * FT, (198.27 - c["coordY"]) * 2.495 * FT
        moved = {r["movement"]["originBase"] for r in p["runners"]} - {None}
        assists = set()  # (position, base) of each out made by a throw straight to the putout
        for r in p["runners"]:
            who = [(int(k["position"]["code"]), k["credit"]) for k in r.get("credits", []) if k["credit"].startswith(("f_assist", "f_putout"))]
            if r["movement"].get("isOut") and len(who) > 1 and who[0][1].startswith("f_assist"):
                assists.add((who[0][0], (r["movement"]["outBase"] or "0")[0]))
        for pos, man, mph in plays.get(hit[-1].get("playId"), []):
            if (pos, man) in top:
                h = hit[-1]["hitData"]
                rows.append({"pos": pos, "mph": mph, "share": mph / top[pos, man], "at": (x, y), "ev": h.get("launchSpeed") or 0.0, "ground": h.get("trajectory") == "ground_ball", "event": p["result"].get("event", ""), "moved": moved, "assists": assists})
    return rows


def infield(rows):
    for base in (1, 2):
        print(f"\nInfielders' throws for an out to {'first' if base == 1 else 'second'} on grounders, share of own hardest, by length (m)")
        for lo, hi in BINS:
            s = [r for r in rows if r["pos"] in (4, 5, 6) and r["ground"] and (r["pos"], str(base)) in r["assists"] and lo <= math.dist(r["at"], BASES[base]) < hi]
            if base == 1:  # a double play's throw to first is the pivot man's, from the bag
                s = [r for r in s if r["event"] != "Grounded Into DP"]
            over = [r["share"] for r in s if r["mph"] >= 45]
            if len(over) >= 8:
                print(f"  {lo:2d}-{hi:2d}: {line(over)}  (under 45 mph, flips: {1 - len(over) / len(s):.0%})")
    print("\nThe same to first, 25 m and longer, by exit speed (mph): no more speed with less time")
    for lo, hi in ((0, 70), (70, 80), (80, 90), (90, 100), (100, 125)):
        s = [r["share"] for r in rows if r["pos"] in (5, 6) and r["ground"] and (r["pos"], "1") in r["assists"] and lo <= r["ev"] < hi and math.dist(r["at"], BASES[1]) >= 25]
        print(f"  {lo:3d}-{hi:3d}: {line(s)}")
    s = [r["share"] for r in rows if r["pos"] == 3 and r["ground"] and (3, "2") in r["assists"] and 20 < math.dist(r["at"], BASES[2]) < 32]
    print(f"\nFirst baseman to second, 20-32 m (share of his hardest 1%): {line(s)}")


def double_plays(rows):
    print("\nDouble plays on grounders: the feed to second, then the throw to first on the pivot, share and mph")
    dp = [r for r in rows if r["ground"] and r["event"] == "Grounded Into DP"]
    for base, who in (("2", (3, 4, 5, 6)), ("1", (4, 6))):
        for p in who:
            s = [r for r in dp if r["pos"] == p and (p, base) in r["assists"]]
            print(f"  {POS[p]} to {base}: {line([r['share'] for r in s])}  ({statistics.mean(r['mph'] for r in s):.1f} mph, under 45: {sum(r['mph'] < 45 for r in s) / len(s):.0%})")
    print("\nThrows of 45 mph and up on grounders fielded 35-45 m from first: infield singles against outs")
    for p in (5, 6):
        for event in ("Single", "Groundout"):
            s = [r["share"] for r in rows if r["pos"] == p and r["ground"] and r["event"] == event and r["mph"] >= 45 and 35 <= math.dist(r["at"], BASES[1]) < 45]
            print(f"  {POS[p]} {event}: {line(s)}")


def situation(event, moved):
    if event in ("Single", "Double"):
        return event.lower() + (", bases empty" if not moved else ", R2 on" if "2B" in moved else ", R1 on" if "1B" in moved else ", R3 on")
    if event == "Sac Fly":
        return "sacrifice fly"
    if event in ("Flyout", "Lineout", "Pop Out"):
        return "caught, a runner moved" if moved else "caught, nobody moved"
    return "other"


def outfield(rows):
    print("\nOutfielders' throws, share of own hardest 10%, by situation")
    g = collections.defaultdict(list)
    for r in rows:
        if r["pos"] >= 7:
            g[situation(r["event"], r["moved"])].append(r["share"])
            if any(q == r["pos"] for q, _ in r["assists"]):
                g["(put a runner out)"].append(r["share"])
    for k, v in sorted(g.items()):
        if len(v) > 9:
            print(f"  {k:24s} {line(v)}")


def sim(path):
    rows = [dict(r, pos=int(r["pos"]), mph=float(r["mph"]), length=float(r["length_m"])) for r in csv.DictReader(open(path))]
    games = len({r["seed"] for r in rows})
    print(f"\n=== The game, {games} games ===")
    for p, name in POS.items():
        v = [r["mph"] for r in rows if r["pos"] == p]
        hard = " ".join(f">={c}: {sum(m >= c for m in v) / 2 / games:.2f}" for c in (60, 70, 80))
        print(f"  {name}: {len(v) / 2 / games:.2f} throws a team-game, {hard}")
    for p, base in ((4, 1), (5, 1), (6, 1), (4, 2), (5, 2), (6, 2)):
        v = [r["mph"] / SIM_TOP[p] for r in rows if r["pos"] == p and r["first"] == "1" and float(r["la_deg"]) < 10 and r["out_base"] == str(base)]
        if len(v) > 9:
            print(f"  {POS[p]} to {base}, grounder, out there: {line(v)}  ({statistics.mean(v) * SIM_TOP[p]:.1f} mph)")
    g = collections.defaultdict(list)
    for r in rows:
        if r["pos"] >= 7:
            on = {b for b, x in zip(("1B", "2B", "3B"), r["on"]) if x == "1"}
            event = {"Hit(1)": "Single", "Hit(2)": "Double", "Out": "Flyout"}.get(r["result"], "")
            k = situation(event, on).replace("a runner moved", "runners on").replace("nobody moved", "bases empty")
            g[k].append(r["mph"] / SIM_TOP[r["pos"]])
    for k, v in sorted(g.items()):
        if len(v) > 9:
            print(f"  {k:24s} {line(v)}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cache", type=pathlib.Path)
    ap.add_argument("--games", type=int, default=600)
    ap.add_argument("--sim", help="CSV of the game's throw_speeds probe")
    a = ap.parse_args()
    plays, top = tracked(a.cache, leaderboard(a.cache))
    rows = play_rows(a.cache, plays, top, a.games)
    infield(rows)
    double_plays(rows)
    outfield(rows)
    if a.sim:
        sim(a.sim)


if __name__ == "__main__":
    main()
