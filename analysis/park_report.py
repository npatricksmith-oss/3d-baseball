"""Check the matched samples and print the park and Denver tables (stdlib only)."""

import argparse
import csv
import json
from collections import Counter, defaultdict
from math import sqrt
from pathlib import Path
from statistics import mean, median, stdev


def se(values):
    return stdev(values) / sqrt(len(values))


def factor(xs, ys):
    ratio = mean(xs) / mean(ys)
    residuals = [x - ratio * y for x, y in zip(xs, ys, strict=True)]
    return ratio, se(residuals) / mean(ys)


def column(rows, key):
    return [int(row[key]) for row in rows]


def park_report(path):
    games = {}
    warnings = Counter()
    with open(path) as source:
        for row in csv.DictReader(source):
            key = int(row["park"]), int(row["seed"])
            if key in games:
                raise ValueError(f"duplicate game {key}")
            if len(bytes.fromhex(row["digest"])) != 32:
                raise ValueError(f"bad digest for {key}")
            games[key] = row
            if row["warnings"]:
                warnings.update(row["warnings"].split("|"))
    ids = [255, *range(30)]
    seeds = range(1000)
    if games.keys() != {(i, s) for i in ids for s in seeds}:
        raise ValueError("expected each seed 0–999 once at each of the 31 fields")
    parks = {255: ("Cedar Hollow", 15)}
    catalog = Path(__file__).resolve().parents[1] / "docs/park-visuals.md"
    for line in catalog.read_text().splitlines():
        cells = [s.strip() for s in line.strip("|").split("|")]
        if len(cells) == 7 and cells[0].isdigit():
            parks[int(cells[0])] = cells[2], int(cells[-1].replace(",", ""))
    ref = [games[255, s] for s in seeds]
    print(f"{len(games)} games. Warnings {dict(warnings)}\n")
    print("| ID | Park | R/G | HR/G | Non-HR H/G | 2B/G | 3B/G | Foul outs/G | Run factor ± SE | HR factor ± SE | Δ 2B/G ± SE |")
    print("|---:|:---" + "|---:" * 9 + "|")
    for i in ids:
        rows = [games[i, s] for s in seeds]
        name, elevation = parks[i]
        if any(int(row["feet"]) != elevation for row in rows):
            raise ValueError(f"wrong elevation at {name}")
        fields = ["runs", "hr", "non_hr_hits", "doubles", "triples", "foul_outs"]
        stats = [f"{mean(column(rows, k)):.3f}" for k in fields]
        for k in ("runs", "hr"):
            ratio, error = factor(column(rows, k), column(ref, k))
            stats.append(f"{ratio:.3f} ± {error:.3f}")
        delta = [x - y for x, y in zip(column(rows, "doubles"), column(ref, "doubles"))]
        print(f"| {i} | {name} | " + " | ".join(stats) + f" | {mean(delta):+.3f} ± {se(delta):.3f} |")
    return games


def denver_report(path, games):
    plays = defaultdict(list)
    results = {}
    cases = ["cedar", "high", "deep", "tall", "denver", "low"]
    with open(path) as source:
        for line in source:
            if not line.startswith("{"):
                continue
            row = json.loads(line)
            key = row["case"], row["seed"]
            if "play" in row:
                plays[key].append(row)
            elif key in results:
                raise ValueError(f"duplicate control {key}")
            else:
                results[key] = row
    seeds = range(200)
    if results.keys() != {(c, s) for c in cases for s in seeds}:
        raise ValueError("expected all six cases for each seed 0–199")
    if not plays.keys() <= results.keys():
        raise ValueError("play trace without a game")
    for (case, seed), row in results.items():
        if sum(p["double"] for p in plays[case, seed]) != row["doubles"]:
            raise ValueError(f"incomplete traces for {case} {seed}")
        if case in ("cedar", "denver"):
            game = games[255 if case == "cedar" else 27, seed]
            if row["digest"] != game["digest"] or any(
                row[k] != int(game[k]) for k in ("runs", "hr", "doubles", "foul_outs")
            ):
                raise ValueError(f"recording changed game {case} {seed}")
    print("\n| Field | R/G | HR/G | 2B/G | Foul outs/G | Air to wall 2B | Ground then wall 2B | Other 2B |")
    print("|:---" + "|---:" * 7 + "|")
    counts = {}
    defense = []
    warnings = Counter(w for game in results.values() for w in game["warnings"])
    for case in cases:
        rows = [results[case, s] for s in seeds]
        counts[case] = column(rows, "doubles")
        stats = [mean(column(rows, k)) for k in ("runs", "hr", "doubles", "foul_outs")]
        events = [p for s in seeds for p in plays[case, s]]
        doubles = [p for p in events if p["double"]]
        walls = [p for p in doubles if p["wall"] is not None]
        air = [p for p in walls if p["ground"] is None or p["wall"] < p["ground"]]
        print(f"| {case} | " + " | ".join(f"{v:.3f}" for v in stats)
              + f" | {len(air)} | {len(walls)-len(air)} | {len(doubles)-len(walls)} |")
        projected = [p for p in events if p["potential"]]
        defense.append((case, len(projected), sum(p["caught"] for p in projected),
                        sum(p["wall"] is not None for p in projected),
                        sum(p["double"] for p in projected)))
        if case == "denver":
            print_trace = {
                "doubles": len(doubles),
                "clears": [sum(col) for col in zip(*(p["clears"] for p in doubles), strict=True)],
                "clears at depth but blocked by height": sum(
                    p["clears"][2] and not p["clears"][3] for p in air
                ),
                "air doubles with deflection": sum(p["deflection"] for p in air),
                "air doubles with pickup": sum(bool(p["glove"]) for p in air),
                "median pickup delay": median(p["glove"][0] - p["wall"] for p in air if p["glove"]),
                "median pickup depth": median(p["glove"][2] for p in air if p["glove"]),
                "median first release": median(p["release"] for p in air if p["release"] is not None),
                "median second": median(p["second"] for p in air if p["second"] is not None),
            }
    print("\n| Field | Projected air caroms | Caught | Reached wall | Doubles |")
    print("|:---|---:|---:|---:|---:|")
    for row in defense:
        print("| " + " | ".join(map(str, row)) + " |")
    print("\nControl warnings", dict(warnings))
    print("Denver", print_trace)
    for a, b in [("cedar", "denver"), ("cedar", "high"), ("high", "deep"), ("deep", "tall"),
                 ("tall", "denver"), ("high", "denver"), ("low", "denver"), ("cedar", "low")]:
        delta = [y - x for x, y in zip(counts[a], counts[b])]
        print(f"{a} → {b}  {mean(delta):+.3f} ± {se(delta):.3f} doubles/game")

    interaction = [
        (counts["denver"][s] - counts["low"][s]) - (counts["high"][s] - counts["cedar"][s])
        for s in seeds
    ]
    print(f"Elevation × layout  {mean(interaction):+.3f} ± {se(interaction):.3f} doubles/game")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv", help="park_factors 1000 --csv 0")
    parser.add_argument("traces", help="denver_doubles --ignored --nocapture output")
    args = parser.parse_args()
    denver_report(args.traces, park_report(args.csv))
