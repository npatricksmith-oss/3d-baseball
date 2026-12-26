"""Oracle for the v3 3D swing kinematics (PLAN D23, agent-models §3.6, 2026-11-29).

What this checks independently of the Rust implementation (the numerics): the hitting-zone hand
and bat angles are integrated numerically (adaptive Simpson) from the rate bumps, rotations use
Rodrigues' formula, and sweet-spot velocities are central finite differences of 3D positions
across launch -> slot -> contact -> extension -> follow-through. A wrong integral, rotation,
sign, or analytic derivative (the Rust analytic speeds are compared with these finite
differences to 1e-6) shows up here. Standard library only.

What it does NOT check: the design numbers. The stance, launch, finish and extension values
(`BASE_STANCE`, `follow_*`), the way out and down through the slot (0.36 and 0.12 m, 12 and 15 degrees, the u^4(1-u)^3 bell) and
the post-contact waypoint blends are the Rust numbers and formulas written out again from
agent-models §3.6 (as updated 2026-11-30), not derived from a source of their own: this file
cannot say whether 0.36 m or 33 degrees is right (they are one clip's look, docs/research/swing/
13-betts-clip-stance.md). `BASE_STANCE` has launch and finish values only; the stance pose of
the pre-swing load is not covered here, only by `stance_and_load_bat_clears_neck_and_head` in
swing.rs. The golden file (golden/swing.json) was produced by running this Python, not by
copying Rust output; change a design number in Rust and here together, from the spec.
"""
import math

DEG = math.pi / 180.0

TEMPLATE = dict(
    t_swing=0.150, w_h=0.055, w_b=0.055, tau_b=0.008, q=0.32, lag_c=0.0,
    rho_min_frac=0.15, rho_max_frac=0.46, center_x=-1.10,
    pivot_x=-0.92, pivot_y=-0.05,
    beta0=32.0 * DEG, beta_h=-9.9 * DEG, beta_x=11.0 * DEG,
    alpha0=8.0 * DEG, alpha_h=-8.7 * DEG,
    psi0=0.0, psi_x=16.6 * DEG,
    zone_bottom_frac=0.27, zone_top_frac=0.535,
    reach_gain=0.6,
    launch_join_s=-0.020,
    follow_start_s=0.022,
    follow_mid_s=0.125,
    follow_mid_elev=33.0 * DEG,
    follow_mid_rate_frac=0.42,
    launch_speed_budget=0.72,
    brake_s=0.040,
)

BASE_STANCE = dict(
    launch_knob_x=0.25, launch_knob_y=-0.27, launch_knob_z_frac=0.73,
    launch_elev=50.0 * DEG, launch_azim=-214.0 * DEG,
    finish_knob_x=-0.15, finish_knob_y=0.24, finish_knob_z_frac=0.81,
    finish_elev=-10.0 * DEG, finish_azim=235.0 * DEG,
    follow_s=0.34,
)
START_WIDTHS = math.sqrt(2.0 * math.log(10.0))


def add(a, b): return tuple(x + y for x, y in zip(a, b))
def sub(a, b): return tuple(x - y for x, y in zip(a, b))
def scale(a, s): return tuple(x * s for x in a)
def dot(a, b): return sum(x * y for x, y in zip(a, b))
def norm(a): return math.sqrt(dot(a, a))
def unit(a): return scale(a, 1.0 / norm(a))
def cross(a, b): return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def rotate(v, k, ang):
    """Rodrigues: rotate v about unit axis k by ang (right-hand rule)."""
    c, s = math.cos(ang), math.sin(ang)
    return add(add(scale(v, c), scale(cross(k, v), s)), scale(k, dot(k, v) * (1.0 - c)))


def simpson(f, a, b, tol=1e-13, depth=40):
    def rec(a, b, fa, fm, fb, whole, tol, d):
        m = 0.5 * (a + b)
        lm, rm = 0.5 * (a + m), 0.5 * (m + b)
        flm, frm = f(lm), f(rm)
        left = (m - a) / 6.0 * (fa + 4 * flm + fm)
        right = (b - m) / 6.0 * (fm + 4 * frm + fb)
        if d <= 0 or abs(left + right - whole) <= 15 * tol:
            return left + right + (left + right - whole) / 15.0
        return rec(a, m, fa, flm, fm, left, tol / 2, d - 1) + rec(m, b, fm, frm, fb, right, tol / 2, d - 1)
    if a == b:
        return 0.0
    fa, fb, fm = f(a), f(b), f(0.5 * (a + b))
    return rec(a, b, fa, fm, fb, (b - a) / 6.0 * (fa + 4 * fm + fb), tol, depth)


def smooth5(u):
    u = min(max(u, 0.0), 1.0)
    return u ** 3 * (10.0 - 15.0 * u + 6.0 * u * u)


def early_decay(u):
    u = min(max(u, 0.0), 1.0)
    om = 1.0 - u
    return om * om * om * (1.0 + 3.0 * u)


def hermite3(u, p0, v0, p1, v1):
    u = min(max(u, 0.0), 1.0)
    u2, u3 = u * u, u * u * u
    return (2.0 * u3 - 3.0 * u2 + 1.0) * p0 + (u3 - 2.0 * u2 + u) * v0 + (-2.0 * u3 + 3.0 * u2) * p1 + (u3 - u2) * v1


def hermite3_vec(u, p0, v0, p1, v1):
    return tuple(hermite3(u, p0[i], v0[i], p1[i], v1[i]) for i in range(3))


def sph_axis(az, el, side):
    ce, se = math.cos(el), math.sin(el)
    return (side * ce * math.cos(az), ce * math.sin(az), se)


def axis_to_az_el(a, side):
    return math.atan2(a[1], side * a[0]), math.asin(min(max(a[2], -1.0), 1.0))


class Plan:
    """The 3D continuous v3 swing of one planned aim point."""

    def __init__(self, aim, t_c, side, height, u_ss, bat_speed, t_swing=None, tpl=TEMPLATE, stance=None, alpha=None):
        if stance is None:
            stance = BASE_STANCE
        T = tpl if t_swing is None else dict(tpl, t_swing=t_swing)
        self.side, self.height, self.u_ss, self.t_c = side, height, u_ss, t_c
        self.t_swing = T['t_swing']
        s = self.t_swing / 0.150
        self.w_h, self.w_b, self.tau_b = T['w_h'] * s, T['w_b'] * s, T['tau_b'] * s
        self.tau_h = START_WIDTHS * self.w_h - self.t_swing
        self.q = T['q']
        bottom, top = T['zone_bottom_frac'] * height, T['zone_top_frac'] * height
        h = (aim[2] - bottom) / (top - bottom)
        x_in = -side * aim[0]
        beta = T['beta0'] + T['beta_h'] * (h - 0.5) + T['beta_x'] * x_in
        if alpha is None:
            alpha = T['alpha0'] + T['alpha_h'] * (h - 0.5)
        psi = T['psi0'] + T['psi_x'] * x_in
        if abs(alpha) >= beta:
            beta = abs(alpha) + DEG
        hh = (-side * math.sin(psi), math.cos(psi), 0.0)
        z = (0.0, 0.0, 1.0)
        v_hat = add(scale(hh, math.cos(alpha)), scale(z, math.sin(alpha)))
        p_hat = cross(z, hh)
        ck = -math.tan(alpha) / math.tan(beta)
        sk = -side * math.sqrt(1.0 - ck * ck)
        nu = add(scale(z, math.cos(beta)), scale(add(scale(hh, ck), scale(p_hat, sk)), math.sin(beta)))
        self.n = scale(nu, side)
        self.a_c = unit(cross(v_hat, self.n))
        self.az_c, _ = axis_to_az_el(self.a_c, side)
        x_c = side * T['center_x']
        self.e_c = rotate(self.a_c, self.n, -T['lag_c'])
        rho = (aim[0] - x_c - u_ss * self.a_c[0]) / self.e_c[0]
        self.rho_raw = rho
        g = T['reach_gain']
        if g != 1.0:
            ref = Plan((0.0, aim[1], bottom + 0.5 * (top - bottom)), t_c, side, height, u_ss, bat_speed,
                       tpl=dict(T, reach_gain=1.0), stance=stance)
            self.rho_ref = ref.rho_raw
            rho = rho - (1.0 - g) * (rho - self.rho_ref)
        rho = min(max(rho, T['rho_min_frac'] * height), T['rho_max_frac'] * height)
        self.rho = rho
        c = sub(sub(aim, scale(self.e_c, rho)), scale(self.a_c, u_ss))
        shift = (x_c - c[0]) / self.a_c[0]
        self.center = add(c, scale(self.a_c, shift))
        unit_v = add(scale(cross(self.n, self.e_c), rho * self.q), scale(cross(self.n, self.a_c), u_ss))
        self.k = bat_speed / norm(unit_v)
        self.alpha, self.beta, self.psi, self.v_hat = alpha, beta, psi, v_hat

        # 3D Launch & Follow-Through
        self.t_join_pre = T['launch_join_s'] * s
        self.t_ext_start = T['follow_start_s'] * s
        self.follow_s = max(stance['follow_s'], self.t_ext_start + 0.12)
        self.t_ext_mid = min(max(T['follow_mid_s'], self.t_ext_start + 0.04), self.follow_s - 0.06)
        pivot_spot = (side * T['pivot_x'], T['pivot_y'], 0.0)
        k_p0, _, az_p0, el_p0, _, _ = self._planar(t_c - self.t_swing)
        k_l_raw = (pivot_spot[0] + side * stance['launch_knob_x'], pivot_spot[1] + stance['launch_knob_y'], stance['launch_knob_z_frac'] * height)
        d_az = stance['launch_azim'] - az_p0
        d_el = stance['launch_elev'] - el_p0
        d_k = sub(k_l_raw, k_p0)
        t_blend = max(self.t_swing + self.t_join_pre, 0.02)
        v_az = (16.0 / 9.0) * abs(d_az) * u_ss / t_blend
        v_el = 1.875 * abs(d_el) * u_ss / t_blend
        v_k = (16.0 / 9.0) * norm(d_k) / t_blend
        v_launch = math.hypot(v_az + v_k, v_el)
        launch_scale = min(1.0, (T['launch_speed_budget'] * bat_speed) / max(v_launch, 1e-6))
        self.az_l = az_p0 + d_az * launch_scale
        self.el_l = el_p0 + d_el * launch_scale
        self.knob_l = add(k_p0, scale(d_k, launch_scale))
        self.knob_f = (pivot_spot[0] + side * stance['finish_knob_x'], pivot_spot[1] + stance['finish_knob_y'], stance['finish_knob_z_frac'] * height)
        self.az_f, self.el_f = stance['finish_azim'], stance['finish_elev']
        self.t_brake = None
        self.brake_s = T['brake_s']

        self.k_e, self.vk_e, self.az_e, self.el_e, self.daz_e, self.del_e = self._planar(t_c + self.t_ext_start)
        self.el_mid = T['follow_mid_elev']
        dt2 = max(self.follow_s - self.t_ext_mid, 0.01)
        self.az_mid = min(max(self.az_e + 95.0 * DEG, min(self.az_f - 40.0 * DEG, 185.0 * DEG)), self.az_f - 0.15)
        self.daz_mid = min(T['follow_mid_rate_frac'] * self.daz_e, 2.8 * max(self.az_f - self.az_mid, 0.0) / dt2)
        self.del_mid = 0.0
        self.k_mid = (
            0.10 * self.k_e[0] + 0.90 * self.knob_f[0],
            self.knob_f[1],
            0.20 * self.k_e[2] + 0.80 * self.knob_f[2] + 0.04,
        )
        self.vk_mid = scale(sub(self.knob_f, self.k_e), 0.40 / (self.follow_s - self.t_ext_start))

    def hand_rate(self, t):
        tau = t - self.t_c
        return self.k * self.q * math.exp(-0.5 * ((tau - self.tau_h) / self.w_h) ** 2) / math.exp(-0.5 * (self.tau_h / self.w_h) ** 2)

    def bat_rate(self, t):
        tau = t - self.t_c
        return self.k * math.exp(-0.5 * ((tau - self.tau_b) / self.w_b) ** 2) / math.exp(-0.5 * (self.tau_b / self.w_b) ** 2)

    def angles(self, t):
        return simpson(self.hand_rate, self.t_c, t), simpson(self.bat_rate, self.t_c, t)

    def _planar(self, t):
        tau = t - self.t_c
        dphi, dth = self.angles(t)
        e = rotate(self.e_c, self.n, dphi)
        a = rotate(self.a_c, self.n, dth)
        knob = add(self.center, scale(e, self.rho))
        vk = scale(cross(self.n, e), self.rho * self.hand_rate(t))
        da = scale(cross(self.n, a), self.bat_rate(t))
        az, el = axis_to_az_el(a, self.side)
        while az - self.az_c > math.pi: az -= 2.0 * math.pi
        while az - self.az_c < -math.pi: az += 2.0 * math.pi
        if tau < 0.0 and az > self.az_c + 0.5: az -= 2.0 * math.pi
        if tau > 0.0 and az < self.az_c - 0.5: az += 2.0 * math.pi
        ce, se = math.cos(el), math.sin(el)
        ca, sa = math.cos(az), math.sin(az)
        e_az = (-self.side * sa, ca, 0.0)
        e_el = (-self.side * se * ca, -se * sa, ce)
        return knob, vk, az, el, dot(da, e_az) / max(ce, 1e-6), dot(da, e_el)

    def _brake_time(self, t):
        if self.t_brake is not None and t > self.t_brake:
            s = min(t - self.t_brake, self.brake_s)
            return self.t_brake + s - s * s / (2.0 * self.brake_s)
        return t

    def knob_axis(self, t):
        t_eff = self._brake_time(t)
        tau = t_eff - self.t_c
        if tau <= -self.t_swing:
            return self.knob_l, sph_axis(self.az_l, self.el_l, self.side)
        if tau <= self.t_ext_start:
            kp, _, azp, elp, _, _ = self._planar(t_eff)
            if tau < self.t_join_pre:
                span = self.t_join_pre + self.t_swing
                u = (tau + self.t_swing) / span
                w = early_decay(u)
                w_el = 1.0 - smooth5(u)
                om = 1.0 - u
                bell = 823543.0 / 6912.0 * u**4 * om**3
                slot = (0.36 * self.side * bell, 0.0, -0.12 * bell)
                knob = add(add(scale(kp, 1.0 - w), scale(self.knob_l, w)), slot)
                az = (1.0 - w) * azp + w * self.az_l - 12.0 * DEG * bell
                el = (1.0 - w_el) * elp + w_el * self.el_l + 15.0 * DEG * bell
                return knob, sph_axis(az, el, self.side)
            return kp, sph_axis(azp, elp, self.side)
        if tau <= self.t_ext_mid:
            dt1 = self.t_ext_mid - self.t_ext_start
            u = (tau - self.t_ext_start) / dt1
            knob = hermite3_vec(u, self.k_e, scale(self.vk_e, dt1), self.k_mid, scale(self.vk_mid, dt1))
            az = hermite3(u, self.az_e, self.daz_e * dt1, self.az_mid, self.daz_mid * dt1)
            el = hermite3(u, self.el_e, self.del_e * dt1, self.el_mid, self.del_mid * dt1)
            return knob, sph_axis(az, el, self.side)
        if tau <= self.follow_s:
            dt2 = self.follow_s - self.t_ext_mid
            u = (tau - self.t_ext_mid) / dt2
            knob = hermite3_vec(u, self.k_mid, scale(self.vk_mid, dt2), self.knob_f, (0.0, 0.0, 0.0))
            az = hermite3(u, self.az_mid, self.daz_mid * dt2, self.az_f, 0.0)
            el = hermite3(u, self.el_mid, self.del_mid * dt2, self.el_f, 0.0)
            return knob, sph_axis(az, el, self.side)
        return self.knob_f, sph_axis(self.az_f, self.el_f, self.side)

    def point(self, t, u):
        k, a = self.knob_axis(t)
        return add(k, scale(a, u))

    def velocity(self, t, u, dt=1e-6):
        return scale(sub(self.point(t + dt, u), self.point(t - dt, u)), 0.5 / dt)

    def t_start(self):
        return self.t_c + self.tau_h - START_WIDTHS * self.w_h

    def swing_length(self, t_end, window=0.150, n=600):
        pts = [self.point(t_end - window + window * i / n, self.u_ss) for i in range(n + 1)]
        return sum(norm(sub(pts[i + 1], pts[i])) for i in range(n))


def golden_cases():
    """Fixture cases for sim/crates/bb_agents/tests/swing_oracle.rs (golden/swing.json)."""
    H, u_ss = 1.85, 34 * 0.0254 - 0.15
    upright_compact = dict(
        BASE_STANCE,
        launch_knob_x=0.10, launch_knob_y=-0.02, launch_knob_z_frac=0.78,
        launch_elev=62.0 * DEG, launch_azim=-236.0 * DEG,
        finish_azim=205.0 * DEG,
    )
    cases = []
    specs = [
        ('rhb_middle', (0.0, 0.44, 0.745), 1, 32.0, 0.150, None, None, None),
        ('rhb_inside_low', (-0.20, 0.465, 0.56), 1, 32.0, 0.150, None, None, None),
        ('rhb_outside_high', (0.22, 0.4125, 0.93), 1, 32.0, 0.150, None, None, None),
        ('rhb_out_of_reach', (0.55, 0.37, 0.75), 1, 32.0, 0.150, None, None, None),
        ('lhb_middle_quick', (0.05, 0.434, 0.70), -1, 32.0, 0.130, None, None, None),
        ('rhb_steep_uppercut', (0.0, 0.44, 0.80), 1, 32.0, 0.150, 20.0 * DEG, None, None),
        ('rhb_slow_upright_low', (0.22, 0.4125, 0.52), 1, 26.8, 0.150, None, upright_compact, None),
        ('rhb_fast_compact_finish', (0.0, 0.44, 0.745), 1, 38.0, 0.174, None, upright_compact, None),
        ('rhb_check_swing_brake', (0.0, 0.44, 0.745), 1, 32.0, 0.150, None, None, 0.34),
    ]
    for name, aim, side, speed, t_sw, alpha, stance, t_brake in specs:
        p = Plan(aim, 0.40, side, H, u_ss, speed, t_swing=t_sw, alpha=alpha, stance=stance)
        p.t_brake = t_brake
        if t_brake is not None:
            times = [0.255, 0.31, 0.335, 0.345, 0.36, 0.375, 0.39]
        else:
            times = [0.40 - t_sw + 0.005, 0.31, 0.36, 0.39, 0.40, 0.41, 0.46, 0.54, 0.64, 0.735]
        samples = []
        for t in times:
            k, a = p.knob_axis(t)
            samples.append(dict(t=t, knob=list(k), axis=list(a), sweet_spot_velocity=list(p.velocity(t, u_ss))))
        rec = dict(name=name, aim=list(aim), bats='R' if side == 1 else 'L', height=H, u_ss=u_ss,
                   bat_speed=speed, t_swing=t_sw, t_c=0.40, attack_angle=p.alpha,
                   rho=p.rho, center=list(p.center), n=list(p.n), axis_c=list(p.a_c),
                   t_start=p.t_start(), swing_length_150ms=p.swing_length(0.40), samples=samples)
        if stance is not None:
            rec['stance'] = dict(stance)
        if t_brake is not None:
            rec['t_brake'] = t_brake
        cases.append(rec)
    return cases


if __name__ == '__main__':
    import json
    from pathlib import Path
    out = Path(__file__).resolve().parent / 'golden' / 'swing.json'
    out.write_text(json.dumps(golden_cases(), indent=2) + '\n')
    print('wrote', out)
