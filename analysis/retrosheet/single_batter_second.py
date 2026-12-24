"""The batter on an outfield single (issue #124): the share who take second, and who are put out
there, straight from the outfielder or through another man. Retrosheet event files.
Usage: single_batter_second.py FILE.EV? ..."""
import re
import sys
from collections import Counter

c = Counter()
for path in sys.argv[1:]:
    bases = 0
    half = None
    lines = open(path, encoding="latin-1").read().splitlines()
    for ln in lines:
        p = ln.split(",")
        if p[0] != "play":
            continue
        ev = p[6]
        if not re.match(r"S[789]", ev):
            continue
        adv = ev.split(".", 1)[1] if "." in ev else ""
        on = "men on" if re.search(r"(^|;)[123][-X]", adv) else "nobody moved up"
        c[on, "singles"] += 1
        x = re.search(r"BX2\((\d+)[^)]*\)", adv)
        if x and "E" not in x.group(0):
            c[on, "out at second, " + ("straight" if len(x.group(1)) == 2 else "through another man")] += 1
        elif re.search(r"B-2", adv):
            err = re.search(r"B-2\([^;]*E", adv) or re.search(r"(^|;)[123][-X][^;]*E\d", adv)
            c[on, "took second" + (" (error)" if err else "")] += 1
for k in sorted(c):
    print(f"{k[0]:16} {k[1]:40} {c[k]}")
