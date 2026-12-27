"""How far hitters are apart, in a league of the game and in MLB (issue #909).

  python3 analysis/league/hitter_spread.py SAVANT_DAYS MLB_CUSTOM MLB_BATS out.csv [out2.csv ...]

SAVANT_DAYS: a folder with whole days of Statcast pitches (`sc_*.csv`, as ev_la_bins.py). They say what
a ball is worth from its exit speed and launch angle, the same table for both sides.
MLB_CUSTOM, MLB_BATS: globs of Baseball Savant's yearly "custom" and "bat-tracking" leaderboards
(qualified hitters, csv=true), one file a year with the year in its name.
out.csv: from `cargo run --release -p bb_league --example hitter_spread` (it writes out.csv.bip too).

"True" spreads have the luck of one season taken out: in MLB from the same men a year later, in the
game from each man's own sample.
"""
import glob
import re
import sys

import numpy as np
import pandas as pd

MPH = 1 / 0.44704


def values(folder):
    """wOBA of a ball in play by exit speed (4 mph) and launch angle (5 degrees), and the chance of a
    home run by distance (10 ft) and direction (9 degrees from the middle)."""
    use = ["events", "description", "launch_speed", "launch_angle", "estimated_woba_using_speedangle",
           "hit_distance_sc", "hc_x", "hc_y"]
    d = pd.concat(pd.read_csv(f, usecols=use, encoding="utf-8-sig") for f in glob.glob(folder + "/sc_*.csv"))
    d = d[d.description == "hit_into_play"].dropna(subset=use[2:])
    woba = d.groupby([bins(d.launch_speed, 4, 48, 116), bins(d.launch_angle, 5, -60, 70)])[use[4]].mean()
    spray = np.degrees(np.arctan2(d.hc_x - 125.42, 198.27 - d.hc_y)).abs()
    hr = (d.events == "home_run").groupby([bins(d.hit_distance_sc, 10, 300, 450), bins(spray, 9, 0, 44)]).mean()
    return woba, hr


def bins(x, w, lo, hi):
    return (np.clip(x, lo, hi) // w).astype(int).to_numpy()


def look(table, *keys):
    return table.reindex(pd.MultiIndex.from_tuples(list(zip(*keys)))).to_numpy()


def game(path, table, homers):
    d = pd.read_csv(path).set_index("i")
    b = pd.read_csv(path + ".bip")
    ev = b.ev_mps * MPH
    b["x"] = look(table, bins(ev, 4, 48, 116), bins(b.la, 5, -60, 70))
    b["x"] = b.x.fillna(0.1)
    b["ev"] = ev
    b["hr"] = look(homers, bins(b.dist_m / 0.3048, 10, 300, 450), bins(b.spray.abs(), 9, 0, 44))
    b["hr"] = b.hr.fillna(1.0) * (b.la > 15)
    b["hard"] = ev >= 95
    b["sweet"] = b.la.between(8, 32)
    b["gb"], b["pop"] = b.la < 10, b.la > 50
    g = b.groupby("i")
    pa = d.k + d.bb + d.hbp + d.bip
    n = d.bip.clip(lower=1)
    r = pd.DataFrame(index=d.index)
    var = {}

    def add(name, hits, of):
        p = hits / of
        r[name], var[name] = p * 100, (p * (1 - p) / of).mean() * 1e4

    add("K%", d.k, pa)
    add("BB%", d.bb, pa)
    add("HR%", g.hr.sum(), pa)
    add("Hard-hit%", g.hard.sum(), n)
    add("Sweet-spot%", g.sweet.sum(), n)
    add("GB%", g.gb.sum(), n)
    add("Pop-up%", g["pop"].sum(), n)
    swings = d.z_swing + d.o_swing
    add("Whiff%", swings - d.z_contact - d.o_contact, swings)
    add("Swing%", swings, d.pitches)
    add("Chase%", d.o_swing, d.pitches - d.zone)
    add("Zone contact%", d.z_contact, d.z_swing)
    add("Chase contact%", d.o_contact, d.o_swing.clip(lower=1))
    r["Exit speed"], var["Exit speed"] = g.ev.mean(), (g.ev.var() / n).mean()
    r["Launch angle"], var["Launch angle"] = g.la.mean(), (g.la.var() / n).mean()
    r["xwOBA on contact"], var["xwOBA on contact"] = g.x.mean(), (g.x.var() / n).mean()
    walks = 0.69 * d.bb + 0.72 * d.hbp
    r["xwOBA"] = (g.x.sum() + walks) / pa
    second = (b.x**2).groupby(b.i).sum() + 0.69**2 * d.bb + 0.72**2 * d.hbp
    var["xwOBA"] = ((second / pa - r.xwOBA**2) / pa).mean()
    r["Bat speed"], var["Bat speed"] = d.bat_mps * MPH, 0.0
    return d, r, var


NAMES = {
    "k_percent": "K%", "bb_percent": "BB%", "hr": "HR%", "hard_hit_percent": "Hard-hit%",
    "sweet_spot_percent": "Sweet-spot%", "groundballs_percent": "GB%", "popups_percent": "Pop-up%",
    "whiff_percent": "Whiff%", "swing_percent": "Swing%", "oz_swing_percent": "Chase%",
    "iz_contact_percent": "Zone contact%", "oz_contact_percent": "Chase contact%",
    "exit_velocity_avg": "Exit speed", "launch_angle_avg": "Launch angle", "xcon": "xwOBA on contact",
    "xwoba": "xwOBA", "avg_bat_speed": "Bat speed",
}


def mlb(custom, bats):
    years = {}
    for f in glob.glob(custom):
        y = int(re.search(r"20\d\d", f.rsplit("/", 1)[-1])[0])
        d = pd.read_csv(f, encoding="utf-8-sig").set_index("player_id")
        d["hr"] = 100 * d.home_run / d.pa
        d["xcon"] = (d.xwoba.astype(float) * d.pa - 0.72 * d.pa * d.bb_percent / 100) / (
            d.pa * (1 - (d.k_percent + d.bb_percent) / 100))
        years[y] = d
    for f in glob.glob(bats):
        y = int(re.search(r"20\d\d", f.rsplit("/", 1)[-1])[0])
        years[y] = years[y].join(pd.read_csv(f, encoding="utf-8-sig").set_index("id")[["avg_bat_speed"]])
    out = {}
    for c, name in NAMES.items():
        s = {y: d[c].astype(float).dropna() for y, d in years.items() if c in d}
        cov = [s[y].align(s[y + 1], "inner") for y in s if y + 1 in s]
        cov = [np.cov(a, b)[0, 1] for a, b in cov if len(a) > 20]
        pairs = pd.concat([d[["avg_bat_speed", c]].astype(float).set_axis(["b", "v"], axis=1) for d in years.values()]).dropna()
        out[name] = (np.mean([v.mean() for v in s.values()]), max(np.mean(cov), 0) ** 0.5,
                     np.polyfit(pairs.b, pairs.v, 1)[0] * 2.81)
    return out


def main():
    tables = values(sys.argv[1])
    real = mlb(sys.argv[2], sys.argv[3])
    games = [game(p, *tables) for p in sys.argv[4:]]
    print(f"{'':18}{'MLB mean':>9}{'true sd':>8}{'/10 bat':>8}   the game: mean, true sd, for ten points of bat speed")
    for name, (m, sd, slope) in real.items():
        row = f"{name:18}{m:9.3f}{sd:8.3f}{slope:8.3f}"
        for d, r, var in games:
            v = r[name]
            t = max(v.var() - var[name], 0) ** 0.5
            row += f" |{v.mean():8.3f}{t:8.3f}{np.polyfit(r['Bat speed'], v, 1)[0] * 2.81:8.3f}"
        print(row)
    marks = ["BatSpeed", "Vision", "Adjustability", "Timing", "BatControl", "QuickHands", "SpinRecognition", "Discipline"]
    for d, r, _ in games:
        g = d[["g_" + a for a in marks]]
        disc = g.copy()
        disc["g_Discipline"] = disc.g_Discipline.clip(upper=50)
        x = np.column_stack([np.ones(len(d)), (disc - 50) / 10])
        print("\n" + " " * 18 + "".join(f"{a[:8]:>9}" for a in marks) + "   R2 of what is not luck")
        print(f"{'grade, mean':18}" + "".join(f"{v:9.1f}" for v in g.mean()))
        print(f"{'grade, sd':18}" + "".join(f"{v:9.1f}" for v in g.std()))
        for name in ["K%", "BB%", "HR%", "Whiff%", "Chase%", "Exit speed", "Launch angle", "Sweet-spot%", "xwOBA on contact", "xwOBA"]:
            c, *_ = np.linalg.lstsq(x, r[name], rcond=None)
            fit = (x @ c).var()
            print(f"{name:18}" + "".join(f"{v:9.3f}" for v in c[1:]) + f"   {fit / max(r[name].var() - games[0][2][name], 1e-9):.2f}")


main()
