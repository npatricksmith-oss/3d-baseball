"""Spec checks of the swing oracle itself (agent-models §3.6 v3, PLAN D23)."""
import math
import unittest

try:
    from . import swing_oracle as so
except ImportError:
    import swing_oracle as so

H, U = 1.85, 34 * 0.0254 - 0.15


class SwingOracle(unittest.TestCase):
    def test_speed_is_bat_speed_at_every_aim(self):
        full = dict(so.TEMPLATE, reach_gain=1.0)
        for aim in [(-0.22, 0.35, 0.75), (0.0, 0.35, 0.75), (0.22, 0.35, 0.75), (0.0, 0.35, 0.55)]:
            for tpl in (so.TEMPLATE, full):
                p = so.Plan(aim, 0.4, 1, H, U, 32.0, tpl=tpl)
                self.assertAlmostEqual(so.norm(p.velocity(0.4, U)), 32.0, places=6)
                # The aim is always on the bat's line at contact (step 7: C keeps its lateral
                # position, so only the station changes) ...
                d = so.sub(aim, p.point(0.4, U))
                self.assertLess(so.norm(so.sub(d, so.scale(p.a_c, so.dot(d, p.a_c)))), 1e-12)
            # ... and with full reach adjustment the sweet spot meets it.
            self.assertLess(so.norm(so.sub(so.Plan(aim, 0.4, 1, H, U, 32.0, tpl=full).point(0.4, U), aim)), 1e-12)

    def test_partial_reach_jams_inside_and_reaches_outside(self):
        # Step 7 with g = 0.6: the ball at the aim meets the bat (1 - g) of the way between the
        # sweet spot and where a middle-middle hand radius would put it. Inside pitches meet
        # the bat inboard of the sweet spot (jammed), outside ones toward the tip.
        full = dict(so.TEMPLATE, reach_gain=1.0)
        mid_z = (0.27 + 0.5 * (0.535 - 0.27)) * H
        ref = so.Plan((0.0, 0.35, mid_z), 0.4, 1, H, U, 32.0, tpl=full).rho
        for x, sign in [(-0.15, -1), (0.0, 0), (0.15, 1)]:
            aim = (x, 0.35, mid_z)
            need = so.Plan(aim, 0.4, 1, H, U, 32.0, tpl=full).rho
            p = so.Plan(aim, 0.4, 1, H, U, 32.0)
            station = so.dot(so.sub(aim, p.point(0.4, U)), p.a_c)  # + toward the tip
            self.assertAlmostEqual(station, 0.4 * (need - ref), places=12)
            if sign:
                self.assertEqual(math.copysign(1, station), sign)
                self.assertGreater(abs(station), 0.02)

    def test_start_is_t_swing_before_contact(self):
        for t_sw in (0.13, 0.15):
            p = so.Plan((0.0, 0.35, 0.75), 0.4, 1, H, U, 32.0, t_swing=t_sw)
            self.assertAlmostEqual(p.t_start(), 0.4 - t_sw, places=12)
            self.assertAlmostEqual(p.hand_rate(p.t_start()) / p.hand_rate(0.4 + p.tau_h), 0.1, places=9)

    def test_mirror(self):
        r = so.Plan((0.1, 0.33, 0.8), 0.4, 1, H, U, 32.0)
        l = so.Plan((-0.1, 0.33, 0.8), 0.4, -1, H, U, 32.0)
        for t in (0.3, 0.38, 0.42):
            a, b = r.point(t, U), l.point(t, U)
            self.assertAlmostEqual(a[0], -b[0], places=12)
            self.assertAlmostEqual(a[1], b[1], places=12)

    def test_swing_length_full_3d_arc_and_outside_longer(self):
        # Full 150 ms 3D Fortenbaugh launch -> contact arc (~10.4 ft; docs/research/swing/9-step0-data.md §3
        # notes 10.0-10.6 ft from launch while Savant's 7.2-7.3 ft tracking-start instant is undefined;
        # owner ruled 2026-11-29, PLAN D23: keep full 3D launch arc). Outside must travel farther than
        # inside by 0.2-1.0 ft (Statcast sourced gap: 7.45 vs 7.13 ft = +0.32 ft).
        p_mid = so.Plan((0.0, 0.44, 0.745), 0.4, 1, H, U, 32.0)
        len_ft = p_mid.swing_length(0.4) / 0.3048
        self.assertGreater(len_ft, 9.5)
        self.assertLess(len_ft, 11.2)
        p_in = so.Plan((-0.18, 0.44, 0.745), 0.4, 1, H, U, 32.0)
        p_out = so.Plan((0.18, 0.44, 0.745), 0.4, 1, H, U, 32.0)
        gap_ft = (p_out.swing_length(0.4) - p_in.swing_length(0.4)) / 0.3048
        self.assertGreater(gap_ft, 0.2)
        self.assertLess(gap_ft, 1.0)


if __name__ == '__main__':
    unittest.main()
