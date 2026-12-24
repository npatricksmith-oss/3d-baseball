# Runner's model of an outfielder (2026-12-10, docs/calibration/2026-12-10-runner-fielder-model.md).
# Fits the runner's catch read's fielder terms (live.rs RUNNER_FIELDER_START_S, RUNNER_FIELDER_ROUTE_MPS)
# by maximum likelihood to Statcast's outfield catch rates by opportunity time (pitch release to
# the ball coming down) and distance (fielder's spot to where it comes down):
# data/catch_rate_grid.json (see catch_grid.py). The model is the runner's, with the true landing
# point (no read or curve doubt): the chance the fielder's glove gets there is
# phi((REACH + run(t - start) - d) / sqrt(glove^2 + speed spread^2 + (route * (t - start))^2)),
# run(t) = v (t - tau (1 - exp(-t/tau))), v = 8.0 m/s, tau = 0.9 s, top-speed spread 0.45 m/s,
# REACH 1.0 m, glove 0.30 m, t = opportunity time less a 0.42 s pitch flight.
# With a third argument `dive` the glove also gets there in a dive, 1.5 m farther, held 0.55 of
# the time (live.rs `runner_reach_chance`; docs/calibration/2026-12-24-fly-misjudged.md).
# Usage: python3 -I analysis/statcast/runner_fielder_fit.py analysis/statcast/data/catch_rate_grid.json [dive]
import json, math, sys
g = json.load(open(sys.argv[1]))
PF, V, TAU, SPREAD, REACH, GLOVE = 0.42, 8.0, 0.9, 0.45, 1.0, 0.30
DIVE, DIVE_P = 1.5, 0.55 if sys.argv[2:] == ['dive'] else 0.0
def run(t, v=V): return 0.0 if t <= 0 else v * (t - TAU * (1 - math.exp(-t / TAU)))
def phi(x): return 0.5 * (1 + math.erf(x / math.sqrt(2)))
rows = [(float(r['opportunity_time']), int(r['distance']) * 0.3048, int(r['balls_in_play']), int(r['balls_in_play']) - int(r['balls_landed'])) for r in g if int(r['balls_in_play']) > 0]
def model(T, D, start, route):
    dt = max(T - PF - start, 0.0); typ = run(dt); sp = run(dt, V + SPREAD) - typ
    sigma = math.sqrt(GLOVE ** 2 + sp ** 2 + (route * dt) ** 2)
    stand = phi((REACH + typ - D) / sigma)
    return stand + DIVE_P * (phi((REACH + DIVE + typ - D) / sigma) - stand)
def ll(start, route, lo=0.0, hi=99.0):
    s = 0.0
    for T, D, n, c in rows:
        if not lo <= T < hi: continue
        p = min(max(model(T, D, start, route), 1e-6), 1 - 1e-6)
        s += c * math.log(p) + (n - c) * math.log(1 - p)
    return s
print('old model (start 0, no route spread): log-likelihood %.0f' % ll(0.0, 0.0))
best = max((ll(d, k), d, k) for d in [0.40 + 0.02 * i for i in range(16)] for k in [0.70 + 0.05 * i for i in range(9)])
print('fit: log-likelihood %.0f, start %.2f s, route %.2f m/s' % best)
for lo, hi in ((3.0, 3.6), (3.6, 4.2), (4.2, 4.8), (4.8, 5.4), (5.4, 6.0), (6.0, 7.6)):
    b = max((ll(d, k, lo, hi), d, k) for d in [0.05 * i for i in range(17)] for k in [0.3 + 0.1 * i for i in range(14)])
    print('  opportunity %.1f-%.1f s alone: start %.2f s, route %.2f m/s' % (lo, hi, b[1], b[2]))
