# Outfielders' jump, MLB league values (2026-12-07, docs/calibration/2026-12-07-outfield-jump.md).
# Source: Baseball Savant's Outfielder Jump leaderboard page
#   https://baseballsavant.mlb.com/leaderboard/outfield_jump?year=<Y>&min=1
# whose embedded `var data = [...]` holds, per outfielder, the absolute feet of each part
# (f_reaction_distance: first 1.5 s after the pitch's release; f_burst_distance: 1.5-3.0 s;
# f_routing_distance: feet lost against the direct line; f_bootup_distance: the jump, feet
# toward the ball in 3 s), on plays of 90% catch probability or less, plus f_sprint_speed_all2star
# (his best 1-s speed on those plays, ft/s; column undocumented) and the outs/safe split.
# Usage: fetch the pages into a new empty directory, then
#   python3 -I analysis/statcast/of_jump_league.py <dir>/oj2022.html ... > data/of_jump_league.json
import json, re, sys
KEYS = ['f_reaction_distance', 'f_burst_distance', 'f_routing_distance', 'f_bootup_distance', 'f_sprint_speed_all2star',
        'avg_opportunity_time', 'outs_f_sprint_speed', 'safe_f_sprint_speed', 'outs_f_bootup_distance', 'safe_f_bootup_distance']
out = {}
for f in sys.argv[1:]:
    s = open(f).read()
    j = re.search(r'var data = \[', s).end() - 1
    depth = 0
    for k in range(j, len(s)):
        depth += {'[': 1, ']': -1}.get(s[k], 0)
        if depth == 0:
            break
    rows = json.loads(s[j:k + 1])
    acc, w = {}, {}
    for r in rows:
        if r.get('year') is None:
            continue
        for key in KEYS:
            n = int(r['n_outs'] if key.startswith('outs_') else r['n_safe'] if key.startswith('safe_') else r['n'])
            try:
                v = float(r[key])
            except (TypeError, ValueError):
                continue
            acc[key] = acc.get(key, 0.0) + n * v; w[key] = w.get(key, 0) + n
    year = rows[0]['year']
    out[year] = {'players': len(rows), 'plays': sum(int(r['n']) for r in rows), 'outs': sum(int(r['n_outs']) for r in rows),
                 **{k: round(acc[k] / w[k], 2) for k in KEYS}}
print(json.dumps(out, indent=1))
