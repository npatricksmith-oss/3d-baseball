# Leads of the men who stole second and third against those who stayed (Statcast, Baseball
# Savant "Basestealing Run Value", runner_moved=Advance and Hold), 2023 on. Means over runners
# weighted by opportunities, ft: at the pitcher's first move, and at the release.
# "Advance" holds the safe ones only. Read 2026-12-26.
# Usage: python3 -I steal_leads.py <cache dir> [first year] [last year]
import json, os, subprocess, sys
d = sys.argv[1]
first, last = int(sys.argv[2]) if len(sys.argv) > 2 else 2023, int(sys.argv[3]) if len(sys.argv) > 3 else 2026
URL = ('https://baseballsavant.mlb.com/leaderboard/basestealing-run-value?game_type=Regular&n=0&pitch_hand='
       '&runner_moved={}&target_base={}&prior_pk=All&split=no&season_start={}&season_end={}')
for target, base in (('2B', 'first'), ('3B', 'second')):
    for moved in ('Advance', 'Hold'):
        path = os.path.join(d, f'steal_leads_{target}_{moved}_{first}_{last}.html')
        if not os.path.exists(path):
            subprocess.run(['curl', '-sf', '-A', 'Mozilla/5.0', '-o', path, URL.format(moved, target, first, last)], check=True)
        s = open(path, encoding='utf-8').read()
        rows = json.JSONDecoder().raw_decode(s[s.index('const data = ') + 13:])[0]
        rows = [r for r in rows if r['r_primary_lead'] and r['r_secondary_lead']]
        n = sum(r['n_init'] for r in rows)
        mean = lambda k: sum(float(r[k]) * r['n_init'] for r in rows) / n
        p, q = mean('r_primary_lead'), mean('r_secondary_lead')
        print(f'off {base}, {moved}: pitches {n}, steals {sum(r["n_sb"] for r in rows)}, first move {p:.2f}, release {q:.2f} (gain {q - p:.2f})')
