"""Where a professional hitter's hands and bat are in the swing.

Fortenbaugh (2011), "The biomechanics of the baseball swing", University of Miami, Appendix E, has
graphs of the joint angles and the bat angles of 33 professional hitters, but no hand path. This
script reads the curves off the graphs and puts two arms on one bat: from the turn and lean of the
trunk and the angles of both shoulders and elbows it finds the place of the two wrists that fits
the bat best.

    python3 -I analysis/swing/fortenbaugh_hands.py <the dissertation as a PDF>

Needs pdfimages (poppler), numpy, scipy and Pillow. Prints, for each time before contact, the
middle of the two wrists from the middle of the shoulders (toward the plate, toward the pitcher,
up; m), how badly the two arms fit (m), the elbow bends and the bat's angles as in agent-models
§3.6 (azimuth 0 = straight across the plate, -180 = back over the batter's own side), then the
way of the sweet spot round the shoulders. Results: docs/calibration/2026-12-26-hand-path.md.
"""
import subprocess
import sys
import tempfile
from math import cos, radians, sin
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.optimize import least_squares

PAGES = (234, 249)
# Graph: (number of its picture on those pages, bottom and top of its scale in degrees).
GRAPHS = dict(turn=(13, -90, 180), flex=(16, -90, 90), side=(17, -90, 90),
              rear_raise=(20, 0, 180), lead_raise=(21, 0, 180), rear_across=(22, -120, 120), lead_across=(23, -120, 120),
              rear_elbow=(26, 0, 180), lead_elbow=(27, 0, 180), bat_elev=(28, -90, 90), bat_azim=(29, -270, 270))
# Each graph runs from 1000 ms before contact to 200 ms after it.
T0, T1 = -1000.0, 200.0
# Body lengths as shares of stature (Winter): upper arm, forearm, half the shoulders; and the way
# from one wrist to the other along the bat, m.
HEIGHT, UPPER, FORE, HALF_SHOULDERS, BETWEEN = 1.85, 0.172, 0.150, 0.105, 0.09
# From the middle of the hands to the sweet spot, m.
TO_SWEET_SPOT = 0.62


def curve(path, lo, hi):
    """Times and values of the coloured line in one graph."""
    im = np.asarray(Image.open(path).convert('RGB')).astype(int)
    r, g, b = im[..., 0], im[..., 1], im[..., 2]
    orange = (r > 230) & (abs(g - 150) < 16) & (abs(b - 70) < 22)
    green = (r < 25) & (abs(g - 176) < 16) & (abs(b - 80) < 20)
    tint = ((r - b > 12) | (g - r > 12)) & (r + g + b > 500)
    rows, cols = np.where(tint.mean(1) > 0.6)[0], np.where(tint.mean(0) > 0.6)[0]
    y0, y1, x0, x1 = rows[0], rows[-1], cols[0], cols[-1]
    # An orange line on a green ground, or the other way round. The event lines have the ground's hue.
    ground = im[y0 + 5:y1 - 5, x0 + 5:x1 - 5]
    line = orange if np.median(ground[..., 1] - ground[..., 0]) > 0 else green
    t, v = [], []
    for c in range(x0, x1 + 1):
        k = np.where(line[y0:y1, c])[0]
        if 0 < len(k) <= 120:
            t.append(T0 + (T1 - T0) * (c - x0) / (x1 - x0))
            v.append(hi - (hi - lo) * k.mean() / (y1 - y0))
    return np.array(t), np.array(v)


def read(pdf):
    with tempfile.TemporaryDirectory() as d:
        subprocess.run(['pdfimages', '-png', '-f', str(PAGES[0]), '-l', str(PAGES[1]), str(pdf), f'{d}/e'], check=True)
        return {k: curve(Path(d) / f'e-{n:03d}.png', lo, hi) for k, (n, lo, hi) in GRAPHS.items()}


def bat_axis(at, t):
    el, az = radians(at('bat_elev', t)), radians(at('bat_azim', t))
    return np.array([cos(el) * cos(az), cos(el) * sin(az), sin(el)])


def solve(at, t, guess, side_sign):
    """The forearms' two free angles, the middle of the wrists and the misfit. `side_sign`: which
    way the graph counts the trunk's side bend; the text does not say, so both are tried."""
    turn, flex, side = radians(at('turn', t)), radians(at('flex', t)), side_sign * radians(at('side', t))
    lead, front, up = np.array([-sin(turn), cos(turn), 0]), np.array([cos(turn), sin(turn), 0]), np.array([0, 0, 1.0])
    front, up = front * cos(flex) - up * sin(flex), up * cos(flex) + front * sin(flex)
    lead, up = lead * cos(side) + up * sin(side), up * cos(side) - lead * sin(side)
    arms = []
    for s, name in ((1, 'lead'), (-1, 'rear')):
        raised, across, bend = (radians(at(f'{name}_{k}', t)) for k in ('raise', 'across', 'elbow'))
        across += radians(90)
        u = -(lead * sin(raised) * cos(across) - front * sin(raised) * sin(across) + up * cos(raised))
        n = np.cross(u, [0.3, 0.2, 0.93])
        n /= np.linalg.norm(n)
        arms.append((lead * s * HALF_SHOULDERS * HEIGHT + UPPER * HEIGHT * u, u, n, np.cross(u, n), bend))

    def wrist(arm, a):
        elbow, u, n, m, bend = arm
        return elbow + FORE * HEIGHT * (u * cos(bend) + (n * cos(a) + m * sin(a)) * sin(bend))

    bat = bat_axis(at, t)
    fit = least_squares(lambda x: wrist(arms[1], x[1]) - wrist(arms[0], x[0]) - BETWEEN * bat, guess)
    return fit.x, (wrist(arms[0], fit.x[0]) + wrist(arms[1], fit.x[1])) / 2, (2 * fit.cost) ** 0.5


def main(pdf):
    curves = read(pdf)
    at = lambda k, t: float(np.interp(t, *curves[k]))
    print('Check with the text: lead elbow 72, 69, 62, 57 at -170, -93, -50, 0:',
          [round(at('lead_elbow', t)) for t in (-170, -93, -50, 0)])
    times = list(range(-170, 1, 10))
    for sign in (1, -1):
        # Best start of all, 60 ms before contact, then step by step from there both ways.
        starts = [solve(at, -60, [a, b], sign) for a in np.arange(0, 6.3, 0.5) for b in np.arange(0, 6.3, 0.5)]
        first = min(starts, key=lambda s: s[2])[0]
        out = {}
        for way in (range(-60, -171, -10), range(-60, 1, 10)):
            x = first
            for t in way:
                x, hands, misfit = solve(at, t, x, sign)
                out[t] = hands, misfit
        print(f'\nside bend counted {"+" if sign > 0 else "-"}\n    t  plate pitcher    up  misfit  lead rear elbow  bat azim elev')
        for t in times:
            h, e = out[t]
            print(f'{t:5d} {h[0]:6.2f} {h[1]:7.2f} {h[2]:5.2f} {e:7.3f} {at("lead_elbow", t):6.0f} {at("rear_elbow", t):6.0f}'
                  f' {at("bat_azim", t):9.0f} {at("bat_elev", t):4.0f}')
        spots = np.array([out[t][0] + TO_SWEET_SPOT * bat_axis(at, t) for t in times])
        way = np.linalg.norm(np.diff(spots[2:], axis=0), axis=1)
        print(f'sweet spot, last 150 ms, shoulders still: {way.sum():.2f} m = {way.sum() / 0.3048:.1f} ft')


if __name__ == '__main__':
    main(sys.argv[1])
