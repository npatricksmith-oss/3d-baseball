"""MLB 2024 (Statcast search CSV, regular season): runner from first (first base only occupied)
on a double, scored or not, by outs (0-1 / 2) and launch-angle band; and the same from the sim's
`double_mix` CSVs. Usage:
  python3 -I first_home_double_by_type.py <savant dir with d-*.csv and names.json> [double_mix csv ...]
Savant: statcast_search/csv?all=true&hfAB=double%7C&hfSea=2024%7C&hfGT=R%7C&player_type=batter&type=details
by month (game_date_gt / game_date_lt). names.json: statsapi api/v1/people?personIds=... (id -> fullName)
for every on_1b id. A runner scored when the play text has "<his name> scores"."""
import csv, glob, json, math, sys, collections

def band(la):
    return 'GB<10' if la < 10 else 'LD10-25' if la < 25 else 'FB25+'

def main():
    sv = sys.argv[1]
    names = json.load(open(f'{sv}/names.json'))
    mlb = collections.defaultdict(lambda: [0, 0]); sim = collections.defaultdict(lambda: [0, 0])
    for f in sorted(glob.glob(f'{sv}/d-*.csv')):
        for r in csv.DictReader(open(f, encoding='utf-8-sig')):
            if not r['on_1b'] or r['on_2b'] or r['on_3b'] or not r['launch_angle']:
                continue
            nm = names.get(r['on_1b']); d = r['des']
            if not nm or nm not in d:
                continue
            sc = d[d.index(nm) + len(nm):].lstrip().startswith('scores')
            for k in [(int(r['outs_when_up']) >= 2, band(float(r['launch_angle']))), (int(r['outs_when_up']) >= 2, 'all')]:
                mlb[k][0] += 1; mlb[k][1] += sc
    for f in sys.argv[2:]:
        for r in csv.DictReader(open(f)):
            if r['hit'] != '2' or r['on1'] != '1' or r['on2'] != '0':
                continue
            for k in [(int(r['outs']) >= 2, band(float(r['la']))), (int(r['outs']) >= 2, 'all')]:
                sim[k][0] += 1; sim[k][1] += r['r1_end'] == '4'
    for k in sorted(set(mlb) | set(sim)):
        m = mlb[k]; s = sim[k]; p = s[1] / max(s[0], 1)
        print('2 out ' if k[0] else '0-1 out', k[1].ljust(8), 'MLB n %4d %4.1f%%' % (m[0], 100 * m[1] / max(m[0], 1)),
              '| sim n %4d %4.1f%% ±%.1f' % (s[0], 100 * p, 100 * math.sqrt(p * (1 - p) / max(s[0], 1))))

if __name__ == '__main__':
    main()
