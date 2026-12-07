# Runner's speed-up from rest and leads, Statcast against the sim (2026-12-07).
# Usage: python3 -I runner_start_and_leads.py <cache dir> [year]
# Downloads to the cache dir (Baseball Savant, read 2026-12-07):
#   90-ft running splits  /leaderboard/running_splits?type=raw&year=Y&min=5 (JSON in the page)
#   sprint speed          /leaderboard/sprint_speed?min_season=Y&max_season=Y&min=5&csv=true
#   lead distances        /leaderboard/basestealing-run-value?target_base=2B|3B&year=Y (JSON in the page)
# The 90-ft splits clock starts at the batter's first move toward first, not at contact (MLB
# glossary "90-foot Running Splits"; the split-90 time is ~0.4 s under home-to-first, and the
# gap follows Savant's seconds_decoil, r = 0.98), and each run is scaled to 90 ft: so it is a
# 90-ft dash from a standing start, the sim's v = vmax(1 - exp(-t/tau)) from rest.
import json, math, os, re, statistics as st, subprocess, sys, csv
d, year = sys.argv[1], (sys.argv[2] if len(sys.argv) > 2 else '2024')
S = 'https://baseballsavant.mlb.com/leaderboard/'
def get(name, url):
    p = os.path.join(d, name)
    if not os.path.exists(p):
        subprocess.run(['curl', '-s', '-o', p, url], check=True)
    return open(p, encoding='utf-8-sig').read()
def page_json(s):
    i = s.index('var data = [') + len('var data = ')
    return json.JSONDecoder().raw_decode(s[i:])[0]
splits = page_json(get(f'splits{year}.html', f'{S}running_splits?type=raw&bats=&year={year}&position=&team=&min=5'))
ss = {r['player_id']: r for r in csv.DictReader(get(f'ss{year}.csv', f'{S}sprint_speed?min_season={year}&max_season={year}&position=&team=&min=5&csv=true').splitlines())}
FT, VMAX, TAU = 0.3048, 8.2, 0.76  # sim league runner: 26.9 ft/s, tau (bb_agents::running)
def t_sim(dm, v=VMAX, tau=TAU):
    lo, hi = 0.0, 20.0
    for _ in range(80):
        m = (lo + hi) / 2
        if v * m - v * tau * (1 - math.exp(-m / tau)) < dm: lo = m
        else: hi = m
    return lo
marks = [5, 10, 20, 30, 45, 60, 90]
print(f'90-ft splits {year}, s from first move, by sprint speed (ft/s); sim = standing start at that top speed, tau {TAU}')
for lo in (26, 27, 28):
    g = [r for r in splits if r['player_id'] in ss and lo <= float(ss[r['player_id']]['sprint_speed']) < lo + 1]
    sp = st.mean(float(ss[r['player_id']]['sprint_speed']) for r in g)
    mlb = [st.mean(float(r[f'seconds_since_hit_{x:03d}']) for r in g) for x in marks]
    sim = [t_sim(x * FT, sp * FT) for x in marks]
    print(f'  {lo}-{lo+1} (n {len(g)}, mean {sp:.1f}):', ' '.join(f'{x}ft {a:.2f}/{b:.2f}' for x, a, b in zip(marks, mlb, sim)), '(MLB/sim)')
print('lead distances, mean over runners weighted by opportunities (ft): primary at first move, secondary at release')
for tb, base in (('2B', 'first'), ('3B', 'second')):
    s = get(f'lead{tb}{year}.html', f'{S}basestealing-run-value?game_type=Regular&n=0&pitch_hand=&runner_moved=All&target_base={tb}&prior_pk=All&split=no&r_split=r_split&team=&type=Ind&with_team_only=1&expanded=0&year={year}')
    col = lambda k: [float(x) for x in re.findall(r'"%s":"([0-9.]+)"' % k, s)]
    n = [int(x) for x in re.findall(r'"n_init":(\d+)', s)]
    p, q = col('r_primary_lead'), col('r_secondary_lead')
    W = sum(n)
    print(f'  {base}: runners {len(n)}, primary {sum(a*b for a,b in zip(n,p))/W:.2f}, at release {sum(a*b for a,b in zip(n,q))/W:.2f}')
