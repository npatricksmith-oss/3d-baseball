# Leads off first and second with the next base open, for runners who did not go on the pitch
# (Statcast, Baseball Savant "Basestealing Run Value", runner_moved=Hold), against the sim's
# (sim/crates/bb_game/examples/lead_mix.rs). Means over runners weighted by opportunities, ft:
# primary at the pitcher's first move, then the gain to the release. Read 2026-12-23.
# Savant has no such table for runners on third.
# Usage: python3 -I runner_leads.py <cache dir> [first year] [last year]
import json, os, subprocess, sys
d = sys.argv[1]
first, last = int(sys.argv[2]) if len(sys.argv) > 2 else 2023, int(sys.argv[3]) if len(sys.argv) > 3 else 2026
URL = ('https://baseballsavant.mlb.com/leaderboard/basestealing-run-value?game_type=Regular&n=0&pitch_hand='
       '&runner_moved=Hold&target_base={}&prior_pk=All&split=no&season_start={}&season_end={}')
for target, base in (('2B', 'first'), ('3B', 'second')):
    pooled = []
    for year in range(first, last + 1):
        path = os.path.join(d, f'leads_{target}_{year}.html')
        if not os.path.exists(path):
            subprocess.run(['curl', '-sf', '-A', 'Mozilla/5.0', '-o', path, URL.format(target, year, year)], check=True)
        s = open(path, encoding='utf-8').read()
        rows = json.JSONDecoder().raw_decode(s[s.index('const data = ') + 13:])[0]
        rows = [r for r in rows if r['r_primary_lead'] and r['r_secondary_lead']]
        assert rows and all(r['start_year'] == year and r['n_sb'] + r['n_cs'] == 0 for r in rows)
        pooled += rows
        for label, g in ((year, rows),) + (((f'{first}-{last}', pooled),) if year == last else ()):
            n = sum(r['n_init'] for r in g)
            mean = lambda k: sum(float(r[k]) * r['n_init'] for r in g) / n
            p, q = mean('r_primary_lead'), mean('r_secondary_lead')
            print(f'{base} {label}: opportunities {n}, primary {p:.2f}, at the release {q:.2f} (gain {q - p:.2f})')
