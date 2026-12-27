# Double plays the first baseman starts, MLB 2022-2026 (docs/calibration/2026-12-26-first-base-double-plays.md).
# Input: a CSV of ground balls he fielded with a runner on first and fewer than two out that
# ended in a force out or a double play (Savant statcast_search, position 3, events force_out,
# grounded_into_double_play, double_play). Usage:
#   python3 -I analysis/statcast/first_base_double_plays.py <first.csv>
# Prints, by how far from first he fielded the ball: throws to second, how many became double
# plays, and who took the throw back at first.
import collections, csv, math, re, sys

CODE = {'pitcher': '1', 'catcher': '2', 'first baseman': '3', 'second baseman': '4', 'third baseman': '5', 'shortstop': '6'}
BAG = (19.4, 19.4)  # m, home plate at (0, 0)


def men(row):
    """The fielders in the first sentence of the play's description, in order."""
    text = re.sub(r'\b(Jr|Sr|[A-Z])\.', '', row['des'])  # these dots end no sentence
    return ''.join(CODE[m] for m in re.findall('|'.join(CODE), text.split('.')[0]))


def from_bag(row):
    x, y = 0.762 * (float(row['hc_x']) - 125.42), 0.762 * (198.27 - float(row['hc_y']))
    return math.hypot(x - BAG[0], y - BAG[1])


table = collections.defaultdict(collections.Counter)
for row in csv.DictReader(open(sys.argv[1], encoding='utf-8-sig')):
    who = men(row)
    if not row['hc_x'] or len(who) < 2 or who[0] != '3' or who[1] not in '46':
        continue
    c = table[min(int(from_bag(row) // 2) * 2, 10)]
    back = who[2] if len(who) > 2 else ''
    if row['events'] != 'force_out' and not back:
        c['first, then second'] += 1  # he stepped on first and threw to second for the tag
        continue
    c['throws'] += 1
    if row['events'] != 'force_out':
        c['turned'] += 1
        c[back] += 1
total = collections.Counter()
for metres in sorted(table):
    total.update(table[metres])
for name, c in [(f'{k} m+', table[k]) for k in sorted(table)] + [('all', total)]:
    turned = c['turned']
    print(f"{name:6} throws to second {c['throws']:5}  turned {turned:4} = {100 * turned / max(1, c['throws']):.0f}%"
          f"  back to: 1B {c['3']} P {c['1']} 2B {c['4']}  first then second {c['first, then second']}")
