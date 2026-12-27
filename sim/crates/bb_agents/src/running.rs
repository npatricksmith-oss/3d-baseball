//! Runners' starts (agent-models §6.4): parameters only; the live simulator runs the legs
//! and the runner's decision from the same start model (`bb_game::live`).

/// League-average runner's top speed, m/s: Statcast's 27.0 ft/s sprint speed is 8.23 m/s
/// (8.2 is 26.9 ft/s). The game initializes runners to this speed, and fielders use it
/// for runners they do not know.
pub const LEAGUE_TOP_SPEED_MPS: f64 = 8.2;
/// League-average time constant of a runner's acceleration, s [E]: v = v_max(1 − e^(−t/τ)).
/// Set so the league-average runner covers a standing 90 ft in 4.10 s, the owner's target
/// (Q1, 2026-11-14). The published figure is a 4.03 s mean for runners on third in
/// sacrifice-fly situations, who are faster than average; how much slower the average
/// runner is has no verified source (docs/calibration/2026-11-15-runner-acceleration.md §2).
/// The game initializes each runner's `RunnerIn::tau_s` to this value.
pub const LEAGUE_TAU_S: f64 = 0.76;

/// Fraction of full drive acceleration available from a standing start [E]:
/// a runner starts slower out of the box or off a bag (~3.5 m/s² instead of an
/// instantaneous >10 m/s² jump) and builds momentum as his stride opens.
pub const START_ACCEL_FRAC: f64 = 0.20;
/// Fraction of top speed at which the runner reaches full drive acceleration [E].
pub const START_RAMP_FRAC: f64 = 0.60;
/// Internal time-constant scale pairing the momentum ramp with `LEAGUE_TAU_S` [E]:
/// keeps the league-average standing 90 ft run at 4.10 s (8.2 m/s, τ = 0.76 s)
/// while cutting initial acceleration to roughly a third of the old curve.
pub const START_TAU_SCALE: f64 = 0.62;

/// Instantaneous forward acceleration (m/s²) of a runner moving at `v` toward `v_max`
/// with time constant `tau`: `dv/dt = ((v_max − v) / (tau · START_TAU_SCALE)) · ramp(v/v_max)`,
/// where `ramp` rises linearly from `START_ACCEL_FRAC` at rest to 1 at `START_RAMP_FRAC`.
pub fn accel_rate(v: f64, v_max: f64, tau: f64) -> f64 {
    if v_max <= 0.0 || tau <= 0.0 || v >= v_max {
        return 0.0;
    }
    let te = tau * START_TAU_SCALE;
    let w = (v / v_max).clamp(0.0, 1.0);
    let ramp = START_ACCEL_FRAC + (1.0 - START_ACCEL_FRAC) * (w / START_RAMP_FRAC).min(1.0);
    ((v_max - v) / te) * ramp
}

/// Closed-form `(distance_m, final_speed_mps)` over duration `dt >= 0` for a runner
/// accelerating from `v0 >= 0` toward `v_max` under [`accel_rate`].
pub fn accel_motion(dt: f64, v0: f64, v_max: f64, tau: f64) -> (f64, f64) {
    if v_max <= 0.0 {
        return (0.0, 0.0);
    }
    let v0 = v0.clamp(0.0, v_max);
    if dt <= 0.0 {
        return (0.0, v0);
    }
    if v0 >= v_max || tau <= 0.0 {
        return (v_max * dt, v_max);
    }
    let te = tau * START_TAU_SCALE;
    let w0 = v0 / v_max;
    let c0 = START_ACCEL_FRAC;
    let a = START_RAMP_FRAC;
    if w0 >= a {
        let e = bb_math::m::exp(-dt / te);
        let v1 = v_max - (v_max - v0) * e;
        let d = v_max * dt - (v_max - v0) * te * (1.0 - e);
        return (d, v1);
    }
    let k = (1.0 - c0) / a;
    let r = c0 + k;
    let s_of = |w: f64| bb_math::m::ln((c0 + k * w) / (c0 * (1.0 - w))) / r;
    let d_of = |s: f64| {
        let ex = bb_math::m::exp(r * s);
        bb_math::m::ln((k + c0 * ex) / (k + c0)) / k - (c0 / k) * s
    };
    let s0 = s_of(w0);
    let s_a = s_of(a);
    let s1 = s0 + dt / te;
    if s1 <= s_a {
        let ex1 = bb_math::m::exp(r * s1);
        let v1 = v_max * c0 * (ex1 - 1.0) / (k + c0 * ex1);
        let d = v_max * te * (d_of(s1) - d_of(s0));
        (d, v1)
    } else {
        let d_ramp = v_max * te * (d_of(s_a) - d_of(s0));
        let du = s1 - s_a;
        let e = bb_math::m::exp(-du);
        let v1 = v_max * (1.0 - (1.0 - a) * e);
        let d_exp = v_max * te * (du - (1.0 - a) * (1.0 - e));
        (d_ramp + d_exp, v1)
    }
}

/// Distance covered over duration `dt >= 0` from speed `v0 >= 0` under [`accel_rate`].
pub fn accel_dist(dt: f64, v0: f64, v_max: f64, tau: f64) -> f64 {
    accel_motion(dt, v0, v_max, tau).0
}

/// Speed reached after duration `dt >= 0` from speed `v0 >= 0` under [`accel_rate`].
pub fn accel_speed(dt: f64, v0: f64, v_max: f64, tau: f64) -> f64 {
    accel_motion(dt, v0, v_max, tau).1
}

/// Time to cover distance `d >= 0` from speed `v0 >= 0` under [`accel_rate`].
pub fn accel_time(d: f64, v0: f64, v_max: f64, tau: f64) -> f64 {
    if d <= 0.0 || v_max <= 0.0 {
        return 0.0;
    }
    let v0 = v0.clamp(0.0, v_max);
    let mut lo = 0.0;
    let mut hi = d / v_max + 2.0 * tau.max(0.0) + 1.0;
    while accel_dist(hi, v0, v_max, tau) < d {
        hi *= 2.0;
    }
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if accel_dist(mid, v0, v_max, tau) < d {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// A runner who has tagged up: set on his bag, watching the catch, leaving on it
/// (agent-models §6.4; values from docs/calibration/2026-11-14-tag-ups.md).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TagUpParams {
    /// From the catch to his first step, s [E]: 0. He is watching the ball arrive and the
    /// rolling-start technique is built to cut his reaction to about nothing (note §1); the
    /// Statcast tag-up clock starts at the catch.
    pub react_s: f64,
    /// His set start's time constant as a multiple of his own τ [E]: 1, his ordinary start.
    /// A rolling start's gain has no published measurement, so it is set to nothing (note
    /// §1, §7); a measured gain would lower this.
    pub tau_gain: f64,
    /// His belief of how long a fielder who has the ball at the base needs to put the tag
    /// on him, s [E]: the quoted 0.25 s (the fielder's actual time is
    /// `FielderAttrs::tag_apply_s`).
    pub typical_tag_s: f64,
}

impl Default for TagUpParams {
    fn default() -> Self {
        Self { react_s: 0.0, tau_gain: 1.0, typical_tag_s: 0.25 }
    }
}

// ---------------------------------------------------------------------------------------------
// The advance decision by run value (agent-models §6.3; sources, arithmetic and the owner's
// rulings Q2, Q8, Q9 in docs/calibration/2026-11-15-runner-decision-model.md).
// ---------------------------------------------------------------------------------------------

/// Run expectancy to the end of the half-inning, by the bases occupied (bit 0 first, bit 1
/// second, bit 2 third) and the outs: the 2021–24 major-league average, first eight innings
/// (Clemens, FanGraphs, 29 May 2025; note §1.5). A belief table every runner holds
/// (agent-models §8, `RE`); the world never reads it.
pub const RUN_EXPECTANCY: [[f64; 3]; 8] = [
    [0.50, 0.27, 0.10], // none
    [0.90, 0.54, 0.23], // 1--
    [1.14, 0.71, 0.33], // -2-
    [1.51, 0.94, 0.46], // 12-
    [1.37, 0.98, 0.38], // --3
    [1.82, 1.19, 0.51], // 1-3
    [2.04, 1.41, 0.57], // -23
    [2.38, 1.63, 0.82], // 123
];

/// Expected runs from here to the end of the half-inning; nothing with three out.
pub fn run_expectancy(bases: u8, outs: u8) -> f64 {
    if outs >= 3 { 0.0 } else { RUN_EXPECTANCY[(bases & 7) as usize][outs as usize] }
}

/// What a runner weighs: the value (runs) of staying, of going and being safe, and of going
/// and being out. Runs already home on the play are in all three or in none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdvanceValues {
    pub hold: f64,
    pub safe: f64,
    pub out: f64,
}

impl AdvanceValues {
    /// The chance of being safe at which going and staying are worth the same:
    /// (hold − out) / (safe − out). Above 1 (or with nothing to gain) he should never go.
    pub fn break_even(&self) -> f64 {
        let gain = self.safe - self.hold;
        let cost = self.hold - self.out;
        if gain <= 0.0 {
            return f64::INFINITY;
        }
        if cost <= 0.0 {
            return 0.0;
        }
        cost / (gain + cost)
    }

    /// The same with the gain worth `w` times as much (`run_weight`): the scoreboard changes
    /// what the extra base is worth against the out.
    pub fn weighted(&self, w: f64) -> Self {
        Self { safe: self.hold + w * (self.safe - self.hold), ..*self }
    }

    /// The same for a steal on this count (`STEAL_BY_COUNT`).
    pub fn on_count(&self, count: bb_observe::Count) -> Self {
        let (gain, loss) =
            STEAL_BY_COUNT[(count.balls as usize).min(3)][(count.strikes as usize).min(2)];
        Self {
            hold: self.hold,
            safe: self.hold + gain * (self.safe - self.hold),
            out: self.hold - loss * (self.hold - self.out),
        }
    }
}

/// What the steal gains and what the out costs on each count against the average count, `[balls]
/// [strikes]` [SOURCED]: runs to the end of the inning in every major-league game of 2021–24,
/// with the runner on first, on second, and out (`analysis/retrosheet/steal_count_values.py`).
/// An out costs most with the count in the hitter's favor; an extra base is worth less when
/// the pitcher may walk or strike out the hitter on the next pitch.
pub const STEAL_BY_COUNT: [[(f64, f64); 3]; 4] = [
    [(1.07, 1.01), (1.10, 0.94), (0.95, 0.83)],
    [(1.05, 1.07), (1.01, 0.99), (0.88, 0.87)],
    [(1.02, 1.21), (1.04, 1.07), (0.74, 0.97)],
    [(0.82, 1.41), (1.00, 1.27), (0.53, 1.14)],
];

/// The chance that a runner on first who stays has another pitch to go on from there,
/// `[balls][strikes][outs]` [SOURCED, as `STEAL_BY_COUNT`].
pub const ANOTHER_PITCH: [[[f64; 3]; 3]; 4] = [
    [
        [0.900, 0.905, 0.867],
        [0.848, 0.854, 0.805],
        [0.842, 0.850, 0.627],
    ],
    [
        [0.874, 0.877, 0.823],
        [0.834, 0.841, 0.789],
        [0.828, 0.832, 0.578],
    ],
    [
        [0.876, 0.876, 0.824],
        [0.840, 0.840, 0.763],
        [0.804, 0.807, 0.551],
    ],
    [
        [0.634, 0.625, 0.599],
        [0.570, 0.551, 0.476],
        [0.568, 0.580, 0.118],
    ],
];
/// The same on all counts together, by outs.
pub const ANOTHER_PITCH_ANY: [f64; 3] = [0.842, 0.846, 0.759];

/// What the extra base is worth against the out, by the scoreboard [E]: 1 is the run table's
/// own trade. `margin` is the batting team's runs less the fielding team's before the play.
///
/// Shape from Silver's marginal win value of a run after the top of the seventh (Baseball
/// Prospectus, 4 May 2005; note §1.5): 24.1% tied or one behind, 11.9% up one or down two,
/// 6.6% up two or down three, 3.6%, 1.9%. The weight is the next run's value over the mean
/// of the two after it: tied 24.1 / 9.3 = 2.6, one behind 24.1 / 18.0 = 1.3, two behind
/// 11.9 / 24.1 = 0.5, three or more behind about 0.4 (a team far behind needs the big
/// inning: do not risk the out); ahead it is left at the run table's trade but for a
/// one-run lead (11.9 / 5.1 = 2.3, taken as 1.5: the insurance run). Early innings count
/// the scoreboard for nothing, the middle innings for half (in the exponent); Silver's
/// first-run-over-second ratio is 1.09 in the first and 3.64 in the eighth. Estimates until
/// the learned win-expectancy table exists (owner's Q9 (a); agent-models §8).
pub fn run_weight(inning: u8, margin: i32) -> f64 {
    let late = match margin {
        i32::MIN..=-3 => RUN_WEIGHT_FAR_BEHIND,
        -2 => RUN_WEIGHT_TWO_BEHIND,
        -1 => RUN_WEIGHT_ONE_BEHIND,
        0 => RUN_WEIGHT_TIED,
        1 => RUN_WEIGHT_ONE_AHEAD,
        _ => 1.0,
    };
    match inning {
        0..=3 => 1.0,
        4..=6 => bb_math::m::sqrt(late),
        _ => late,
    }
}
pub const RUN_WEIGHT_FAR_BEHIND: f64 = 0.4;
pub const RUN_WEIGHT_TWO_BEHIND: f64 = 0.5;
pub const RUN_WEIGHT_ONE_BEHIND: f64 = 1.3;
pub const RUN_WEIGHT_TIED: f64 = 2.6;
pub const RUN_WEIGHT_ONE_AHEAD: f64 = 1.5;

/// How a runner turns his read of a race into a decision (agent-models §6.3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdvanceParams {
    /// The spread he believes his read of a race has, s [E]: his timing read (0.15 s, the
    /// noise his reads actually carry), the fielder's execution (a bobble, a throw off
    /// line) and his own legs, taken together. P̂(safe) = Φ(margin / σ).
    pub sigma_race_s: f64,
    /// Caution: how many of those spreads of cushion he wants beyond the break-even [E].
    /// Major-league runners are safe 94–97% of the time they go, at every number of outs,
    /// though the run table's break-evens run from 34% to 94% (note §1.5): they are more
    /// careful than the table. Provisional: 1.0 puts outs on the bases at the league's 0.27
    /// a team-game; the fit to the league's attempt and success rates (owner's Q8 (c)) waits
    /// for the race itself to be right (note §9). A team's and a runner's aggressiveness
    /// lower it, timidity raises it.
    pub caution_z: f64,
    /// Caution for the send home with two out [E] (agent-models §6.3, the third-base coach's
    /// two-out send; owner's Q38 (a)): with two out the coach decides before the pitch to
    /// send the runner home and holds him only when he is clearly beaten (Guilliams,
    /// decision-model note §1.6). It replaces `caution_z` when the runner who started the play
    /// on second decides on home with two out on the board as he sees them. −0.2, fitted to
    /// Retrosheet 2024's two-out sends from second on outfield singles at the corners: 92.1%
    /// sent, 3.9% of those sent put out (left 91.3% and 5.6%, right 92.9% and 2.2%; center
    /// 96.2%, which the sim already matched; `docs/calibration/2026-11-23-two-out-send.md`).
    /// Below zero: he goes on a race he believes slightly lost, as the coach's "send unless
    /// clearly beaten" does. An outcome fit: values from about 0.1 to −0.3 fit within noise.
    /// His read at third of a charging outfielder's throw was then about 0.2 s hopeful (Q38
    /// review P2-1, P3-3). With that read corrected (#130), values from −0.2 to −0.8 give the
    /// same sends within noise, so it stays.
    pub send_two_out_z: f64,
    /// Caution of a runner who started on first deciding on third [E, fitted] (agent-models
    /// §6.3, "First to third"; Nathan, 2026-12-23: a little bolder). He takes this look before
    /// he slides or brakes into second, not on the bag (§6.2, "Coming into a base", #463), so
    /// he commits about 0.4 s earlier. `caution_z` was set when he decided on the bag. With it
    /// first to third on a single fell 28% to 25%. 0.5 gives the 28% back in 600 games, and
    /// about 9 in 10 of the runners it adds are safe, better than the run table's break-even
    /// with none or one out (76%, 74%). At 0.0 and -0.5 the runners added are safe less often
    /// (82%, 74%) (`docs/calibration/2026-12-23-first-to-third-caution.md`). Fitted again to the
    /// same 28% once he saw that a charging outfielder throws from nearer and harder (#130):
    /// -0.25, 8 in 10 of the runners it adds safe
    /// (`docs/calibration/2026-12-24-charging-throw-read.md` §5).
    pub first_to_third_z: f64,
}

impl Default for AdvanceParams {
    fn default() -> Self {
        Self {
            sigma_race_s: 0.20,
            caution_z: 1.0,
            send_two_out_z: -0.2,
            first_to_third_z: -0.25,
        }
    }
}

impl AdvanceParams {
    /// The parameters for a runner who started the play on base `start` deciding to go on to
    /// base `next` (4: home) with `outs` on the board as he sees them: the two-out send's
    /// caution in place of `caution_z` for the runner from second going home, and
    /// `first_to_third_z` for the runner from first going to third.
    pub fn for_decision(&self, start: u8, next: u8, outs: u8) -> Self {
        match (start, next) {
            (2, 4) if outs >= 2 => Self {
                caution_z: self.send_two_out_z,
                ..*self
            },
            (1, 3) => Self {
                caution_z: self.first_to_third_z,
                ..*self
            },
            _ => *self,
        }
    }

    /// His belief that he is safe with `margin_s` in hand (the ball's believed arrival, tag
    /// included, less his own).
    pub fn p_safe(&self, margin_s: f64) -> f64 {
        phi(margin_s / self.sigma_race_s)
    }

    /// Whether he goes on, standing on a base: `chooses_on` with the way back certain.
    pub fn goes(&self, margin_s: f64, values: &AdvanceValues) -> bool {
        self.chooses_on(margin_s, f64::INFINITY, values)
    }

    /// Whether he takes the base ahead rather than the one behind (the one he stands on, or
    /// the one he left: then `back_margin_s` is his margin getting back to it). Each chance
    /// of being safe is judged with his cushion taken off, and the better expected value
    /// wins; standing on a base this is "his cautious chance beats the break-even". The
    /// cushion is in spreads of the race, not in probability, so a sure thing is always
    /// taken when it gains anything and a break-even near 1 does not become "never".
    pub fn chooses_on(&self, on_margin_s: f64, back_margin_s: f64, values: &AdvanceValues) -> bool {
        self.chooses_between(on_margin_s, back_margin_s, values, self.caution_z, self.caution_z)
    }

    /// [`AdvanceParams::chooses_on`] with its own caution for each way: the two-out send's
    /// for the way home, the general one for the way back to third (review 2026-11-23, P3-1:
    /// the coach's send makes going home look better, not the return).
    pub fn chooses_between(&self, on_margin_s: f64, back_margin_s: f64, values: &AdvanceValues, caution_on: f64, caution_back: f64) -> bool {
        let p_on = phi(on_margin_s / self.sigma_race_s - caution_on);
        let p_back = if back_margin_s == f64::INFINITY { 1.0 } else { phi(back_margin_s / self.sigma_race_s - caution_back) };
        p_on * values.safe + (1.0 - p_on) * values.out > p_back * values.hold + (1.0 - p_back) * values.out
    }
}

/// The standard normal distribution function.
pub fn phi(z: f64) -> f64 {
    0.5 * (1.0 + bb_math::m::erf(z / core::f64::consts::SQRT_2))
}

// ---------------------------------------------------------------------------------------------
// Leads on every pitch (agent-models §6.1, 2026-11-30): the primary lead chosen before the
// pitch, the shuffle during it. A runner decides both from what he knows before the pitch and
// what he sees of the delivery; nothing here knows whether the pitch will be hit.
// ---------------------------------------------------------------------------------------------

/// The size of a runner's primary lead (agent-models §6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeadSize {
    Close,
    Normal,
    Big,
}

/// What a runner does on this pitch beyond his lead (agent-models §6.1, "Going on the
/// pitch"): the shuffle, or a run for the next base from his first step. The steal adds a
/// choice to go with fewer than two out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnThePitch {
    Shuffle,
    Go,
}

/// With two outs, a runner forced by a walk loses nothing by going
/// on a full count. Other sends need a favorable race.
pub fn on_the_pitch(outs: u8, balls: u8, strikes: u8, forced: bool) -> OnThePitch {
    if forced && outs == 2 && balls == 3 && strikes == 2 { OnThePitch::Go } else { OnThePitch::Shuffle }
}

/// What a runner on first believes of a steal of second, before the pitch (agent-models §6.1,
/// "The steal"). He judges the race as he judges any other (§6.3, the pinned model): his own
/// run he knows well; the battery's side he takes from typical values, with the catcher's arm
/// misread; he goes when his chance, one spread of doubt taken off, beats the run table's
/// break-even (`AdvanceParams::goes`). Every value here is a belief; the race itself is
/// `bb_game::steal::race`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StealParams {
    /// The pitch's flight from the release to the catcher's glove he expects, s [E]: a
    /// typical fastball's (about 0.43 s at 93 mph; the sim's own pitches, `steal` tests). With
    /// his start at the pitcher's first move (`ShuffleParams::steal_go_s`) this is the
    /// pitcher's time to the plate as he reckons it.
    pub pitch_flight_s: f64,
    /// The catcher's exchange he expects, s [S]: Statcast's league mean, 0.64 s
    /// (`bb_game::steal::CATCHER_EXCHANGE_50_S`).
    pub exchange_s: f64,
    /// The throw's flight to second he expects, s [S]: Statcast's league mean, 1.27 s at the
    /// league's 79.7 mph arm (Catcher Throwing, 2026).
    pub throw_flight_s: f64,
    /// The league's catcher arm, mph [S] (Statcast, 79.7 mph).
    pub arm_mph: f64,
    /// σ of his misread of this catcher's arm, mph [E]: the pinned model's 2.5 mph misread of
    /// a fielder's arm (`docs/calibration/2026-12-01` runner decision; memory "pinned
    /// topics"). Drawn once a game for each runner.
    pub arm_misread_mph: f64,
    /// The cover man's catch-to-tag he expects, s [E]: what it is on a typical steal throw
    /// in the sim's own race, 0.42 s (the glove's sweep from the catch to the tag point, a pick
    /// on throws in the dirt and a step on throws beyond his tag reach, `steal::TAG_SWEEP_S_PER_M`;
    /// `examples/steal_race_table`; 0.32 s before the sweep, 2026-12-13). A runner knows
    /// the typical outcome of the race he has run many times, not its parts; with the quoted
    /// 0.25 s alone his margin was 0.06 s short of the race's own (`examples/steal_chance`).
    pub tag_s: f64,
    /// What his slide costs him against running through the bag, s [S]: Ficklin, Dapena &
    /// Brunfeldt 2016 (head-first +0.05 s, feet-first +0.12 s) at Sports Info Solutions' 2024
    /// mix into second (30% head-first): 0.10 s.
    pub slide_s: f64,
    /// His foot is on the bag this far short of its centre, m (the live play's 0.3 m).
    pub on_bag_m: f64,
    /// σ of the pitcher's time from his first move to the release, from pitch to pitch, s
    /// [S, weak]: Thorburn (Baseball Prospectus, "Raising Aces: Police and Thieves", 2014)
    /// times stretch deliveries, leg lift to foot strike, by stopwatch from video: one
    /// pitcher's pitches fall within a 0.05 s range (1.00–1.05, 0.85–0.90, 0.60–0.65 s), the
    /// stopwatch's error included; pitchers who mix a slide step and a lift spread 0.10–0.20 s.
    /// An average pitcher's σ is taken as half the common range, 0.025 s. Pitchers' own mean
    /// times differ far more (0.60–1.05 s) but that is player variety (ratings, later).
    pub delivery_sigma_s: f64,
    /// σ of the runner's start against the pitcher's first move, from pitch to pitch, s
    /// [E, fitted to Statcast]: so that the sim's steal attempts spread in the ground the
    /// runner gains by the catch as MLB's do. Statcast Catcher Throwing, 2023–26, 9,114
    /// attempts: the runner's distance from second at the catch varies by 3.04 ft; his lead
    /// (about 1.5 ft) and his speed (1.07 ft/s, about 0.9 ft) taken out, his timing leaves
    /// about 2.5 ft, which 0.09 s gives (with the delivery spread and the pitches' own
    /// flight times; note `docs/calibration/2026-12-13-runner-jump.md`).
    pub jump_sigma_s: f64,
    /// How much of his read time he can save by anticipating the lift [E].
    pub anticipation_s: f64,
    /// Caution saved for a known route and per spread of aggression [E].
    pub fixed_route_z: f64,
    pub aggression_z: f64,
    /// How sure of his start he feels changes from pitch to pitch: he has the pitcher's rhythm
    /// or he has not. σ of that feeling, s, and how far it is true (its correlation with the
    /// start he then gets) [E, fitted to big-league attempts and their safe share by the
    /// pitches seen and the throws over, note 2026-12-26-picking-his-pitch].
    pub feel_sigma_s: f64,
    pub feel_truth: f64,
    /// Caution of a man who has just reached the base and has not seen this pitcher from
    /// there, in spreads of doubt; half of it is gone after `unread_half` pitches. A throw
    /// over shows him the move itself: it counts as `throw_looks` pitches [E, fitted as above].
    pub unread_z: f64,
    pub unread_half: f64,
    pub throw_looks: f64,
    /// Caution saved for each throw the pitcher has used, in spreads of doubt [E, fitted as
    /// above]: a third that gets no out is a balk (OBR 6.02(a)).
    pub throw_used_z: f64,
    /// How often he expects the catcher to throw to second with a man on third, by outs [E,
    /// fitted to big-league attempts, note 2026-12-26-steals-with-a-man-on-third].
    pub thrown_third_taken: [f64; 3],
    /// Credit for a forced walk or avoiding the double play on 3–2 [E].
    pub full_count_credit_s: f64,
}

impl Default for StealParams {
    fn default() -> Self {
        Self {
            pitch_flight_s: 0.43,
            exchange_s: 0.64,
            throw_flight_s: 1.27,
            arm_mph: 79.7,
            arm_misread_mph: 2.5,
            tag_s: 0.42,
            slide_s: 0.10,
            on_bag_m: 0.3,
            delivery_sigma_s: 0.025,
            jump_sigma_s: 0.09,
            anticipation_s: 0.11,
            fixed_route_z: 0.44,
            aggression_z: 0.15,
            feel_sigma_s: 0.12,
            feel_truth: 0.25,
            unread_z: 1.0,
            unread_half: 3.0,
            throw_looks: 3.0,
            throw_used_z: 0.05,
            thrown_third_taken: [0.75, 0.55, 0.2],
            full_count_credit_s: 0.075,
        }
    }
}

/// Base path, m (90 ft).
const BASE_PATH_M: f64 = 27.432;

/// A steal as the runner sees it before one pitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StealPitch {
    /// The race as he knows it on any pitch, s.
    pub margin_s: f64,
    /// How much better this pitch feels, s (`StealParams::feel_sigma_s`).
    pub felt_s: f64,
    /// What he has seen of the pitcher from here, pitches.
    pub looks: f64,
    /// How likely he thinks it that the catcher throws at all.
    pub thrown: f64,
    /// How often a later pitch gives him the same start (`WALKING_LEAD_CHANCE`).
    pub again: f64,
}

impl StealParams {
    pub fn caution(&self, advance: AdvanceParams, aggression: f64) -> AdvanceParams {
        AdvanceParams {
            caution_z: advance.caution_z - self.fixed_route_z - self.aggression_z * aggression,
            ..advance
        }
    }

    /// Caution, in spreads of doubt, for what he does not know of this pitcher after `looks`
    /// pitches from his base.
    pub fn unread(&self, looks: f64) -> f64 {
        self.unread_z * self.unread_half / (self.unread_half + looks)
    }

    /// Whether he goes on this pitch, or waits for a better one (agent-models §6.1, "He picks
    /// his pitch"). He goes when going now is worth more than staying, and more than the
    /// chance to go later, which he has only if there is a later pitch.
    pub fn picks_this_pitch(
        &self,
        adv: &AdvanceParams,
        pitch: &StealPitch,
        values: &AdvanceValues,
        outs: u8,
        count: bb_observe::Count,
    ) -> bool {
        let worth = |felt: f64, looks: f64, v: &AdvanceValues| {
            let p = phi((pitch.margin_s + felt) / adv.sigma_race_s
                - adv.caution_z
                - self.unread(looks));
            let out = pitch.thrown * (1.0 - p);
            (1.0 - out) * v.safe + out * v.out - v.hold
        };
        let now = worth(pitch.felt_s, pitch.looks, &values.on_count(count));
        if now <= 0.0 {
            return false;
        }
        let later = |wait: f64| {
            let (mut sum, mut all) = (0.0, 0.0);
            for i in -6..=6 {
                let z = 0.4 * i as f64;
                let w = bb_math::m::exp(-0.5 * z * z);
                sum += w * worth(z * self.feel_sigma_s, pitch.looks + 1.0, values).max(wait);
                all += w;
            }
            pitch.again * sum / all + (1.0 - pitch.again) * wait
        };
        let outs = (outs as usize).min(2);
        let mut wait = 0.0;
        for _ in 0..24 {
            wait = ANOTHER_PITCH_ANY[outs] * later(wait);
        }
        now > ANOTHER_PITCH[(count.balls as usize).min(3)][(count.strikes as usize).min(2)][outs]
            * later(wait)
    }

    /// Time between commitment and the runner's intended first step.
    pub fn read_delay_s(&self, jump_read_s: f64) -> f64 {
        (jump_read_s - self.anticipation_s).max(0.0)
    }

    /// Estimate the tag window from the first step. Third is a side of
    /// the diamond, second a diagonal. Neither throw has happened yet.
    pub fn window_s(&self, battery: bb_observe::BatteryRead, from: u8, jump_read_s: f64) -> f64 {
        let read = Self {
            exchange_s: battery.exchange_s,
            throw_flight_s: self.throw_flight_s * if from == 2 { core::f64::consts::FRAC_1_SQRT_2 } else { 1.0 },
            ..*self
        };
        read.ball_s(self.read_delay_s(jump_read_s) - battery.delivery_s, battery.arm_mph - self.arm_mph)
    }

    /// His time from his first step to his foot on second, s: from his primary lead `lead_m`
    /// off first, his ordinary start (`ShuffleParams::go_at`, top speed `v_max`, time constant
    /// `tau`), and his slide. He knows his own legs.
    pub fn run_s(&self, lead_m: f64, v_max: f64, tau: f64) -> f64 {
        self.run_from(lead_m, 0.0, v_max, tau)
    }

    /// The same for a man already moving at `v0` when he breaks (`ShuffleParams::walk`).
    pub fn run_from(&self, lead_m: f64, v0: f64, v_max: f64, tau: f64) -> f64 {
        accel_time(BASE_PATH_M - lead_m - self.on_bag_m, v0, v_max, tau) + self.slide_s
    }

    /// The ball's time from his first step to the tag at second as he believes it, s: the
    /// pitcher's time from his first move to the plate (`-go_s`, the start he times, plus the
    /// pitch's flight), the catcher's exchange and throw (the throw's flight scaled by the arm
    /// as he misreads it, `arm_err_mph`), and the tag.
    pub fn ball_s(&self, go_s: f64, arm_err_mph: f64) -> f64 {
        let arm = (self.arm_mph + arm_err_mph).max(50.0);
        -go_s + self.pitch_flight_s + self.exchange_s + self.throw_flight_s * self.arm_mph / arm + self.tag_s
    }

    /// His believed margin, s (positive: he believes he beats the tag).
    pub fn margin_s(&self, go_s: f64, lead_m: f64, v_max: f64, tau: f64, arm_err_mph: f64) -> f64 {
        self.ball_s(go_s, arm_err_mph) - self.run_s(lead_m, v_max, tau)
    }
}

/// What a steal of second is worth to a runner on first (bases `bases`, bit 0 first, with
/// `outs`): staying, safe at second, out (agent-models §6.3's run table). Runners on second
/// or third do not move.
pub fn steal_values(bases: u8, outs: u8) -> AdvanceValues {
    let rest = bases & !1;
    AdvanceValues { hold: run_expectancy(bases, outs), safe: run_expectancy(rest | 2, outs), out: run_expectancy(rest, outs + 1) }
}

/// Whether the runner on first steals second on this pitch (agent-models §6.1, "The steal"):
/// second and third open,
/// his believed margin `margin_s` (`StealParams::margin_s`), the run table's
/// values weighted by the scoreboard (`run_weight`), and his caution (`AdvanceParams::goes`:
/// he goes when his chance, one spread of doubt taken off, beats the break-even).
pub fn steals(margin_s: f64, bases: u8, outs: u8, inning: u8, score_margin: i32, adv: &AdvanceParams) -> bool {
    if bases & 1 == 0 || bases & 6 != 0 || outs >= 3 {
        return false;
    }
    adv.goes(margin_s, &steal_values(bases, outs).weighted(run_weight(inning, score_margin)))
}

/// What a runner knows before the pitch when he takes his lead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeadSituation {
    /// His base, 1–3.
    pub base: u8,
    pub outs: u8,
    /// Someone is at his bag to take a pickoff throw (he can see the first baseman's spot).
    pub held: bool,
    pub inning: u8,
    /// His team's runs less the other team's.
    pub margin: i32,
    /// Runners on base ahead of him.
    pub runners_ahead: u8,
    /// His own top speed, m/s (he knows it).
    pub speed_mps: f64,
    /// What he believes of this pitcher's pickoff move, in spreads of the league's moves
    /// (0: average).
    pub pickoff_belief: f64,
}

/// A first baseman farther than this from the bag is not holding the runner, m [E].
pub const HELD_WITHIN_M: f64 = 4.0;
/// From this inning on the tying or go-ahead run is careful, [E].
pub const LATE_INNING: u8 = 8;
/// A runner this much below the league's top speed is slow, m/s [E].
pub const SLOW_RUNNER_MPS: f64 = 0.6;
/// A pickoff move believed this many spreads better than the league's holds him close [E].
pub const STRONG_HOLD: f64 = 1.0;
/// Normal primary leads, base-path distance from the bag, m; index = base (agent-models §6.1).
/// First and second [SOURCED]: with the runner's own choices around them (`choose_lead`) the
/// average is Statcast's for runners who stay, 2023–2026: 10.28 and 13.21 ft
/// (`analysis/statcast/runner_leads.py`; note 2026-12-23-runner-leads). Third [SOURCED]: no
/// tracking figure is published, so 17 men were measured on MLB film (2024): 11.5 ft off the
/// bag at the pitcher's first move (note 2026-12-26-leads-off-third).
pub const PRIMARY_LEAD_M: [f64; 4] = [0.0, 3.1, 3.85, 3.6];
/// How hard the runner on each base pushes off into his shuffle, m/s²; index = base. First and
/// second [fitted]: Statcast's average gain from the primary lead to the release for runners who
/// stay, 3.22 ft off first and 3.89 ft off second (source as above). Third [E]: an easy step into
/// his walk (`WALK_OFF_THIRD_MPS`).
pub const SHUFFLE_ACCEL_MPS2: [f64; 4] = [0.0, 5.0, 6.2, 2.9];
/// A man on third walks down the line with the pitch, he does not shuffle: m/s [SOURCED: the same
/// 17 men, from 11.5 ft at the first move to 14.4 ft at the release and 15.8 ft as the pitch
/// arrives; note 2026-12-26-leads-off-third].
pub const WALK_OFF_THIRD_MPS: f64 = 1.5;
/// How much farther a big lead is than a normal one, m [E].
pub const BIG_LEAD_EXTRA_M: f64 = 0.6;
/// How much farther off first he goes once the pitcher has used one throw over, and two, m
/// [fitted to tracking data]: the pitcher may not throw a third time without an out (OBR
/// 6.02(a)). Mean leads of 9.5, 10.3 and 11.0 ft in 2023 (arXiv 2601.15608); the rest of the
/// difference is that fast runners, with the big leads, draw the throws.
pub const LEAD_AFTER_THROWS_M: [f64; 3] = [0.0, 0.13, 0.22];
/// How much shorter a close lead is than a normal one, m [E].
pub const CLOSE_LEAD_SHORT_M: f64 = 1.0;

/// The runner's choice of primary lead (agent-models §6.1): one step bigger for two out and
/// for a runner on first nobody holds, one step smaller for the tying or go-ahead run late
/// with fewer than two out, for a slow runner and for a pickoff move he respects. A rule, no
/// draw.
pub fn choose_lead(s: &LeadSituation) -> LeadSize {
    lead_with_intent(s, 0.0)
}

/// A positive grade in standard deviations means more willing to risk a throw.
pub fn lead_with_intent(s: &LeadSituation, aggression: f64) -> LeadSize {
    let mut steps = 0i32;
    if s.outs >= 2 {
        steps += 1;
    }
    if s.base == 1 && !s.held {
        steps += 1;
    }
    let his_run = s.margin + s.runners_ahead as i32 + 1;
    if s.inning >= LATE_INNING && s.outs < 2 && (his_run == 0 || his_run == 1) {
        steps -= 1;
    }
    if s.speed_mps < LEAGUE_TOP_SPEED_MPS - SLOW_RUNNER_MPS {
        steps -= 1;
    }
    if aggression > 0.8 || s.speed_mps > LEAGUE_TOP_SPEED_MPS + SLOW_RUNNER_MPS {
        steps += 1;
    } else if aggression < -1.2 {
        steps -= 1;
    }
    if s.pickoff_belief > STRONG_HOLD {
        steps -= s.pickoff_belief.floor() as i32;
    }
    match steps {
        i32::MIN..=-1 => LeadSize::Close,
        0 => LeadSize::Normal,
        _ => LeadSize::Big,
    }
}

/// The primary lead's distance off the bag along his route, m.
pub fn primary_lead_m(base: u8, size: LeadSize) -> f64 {
    let normal = PRIMARY_LEAD_M[(base as usize).min(3)];
    match size {
        LeadSize::Close => normal - CLOSE_LEAD_SHORT_M,
        LeadSize::Normal => normal,
        LeadSize::Big => normal + BIG_LEAD_EXTRA_M,
    }
}

/// How often the pitcher throws to first only to hold the runner, for each look at him
/// (agent-models §2.6) [SOURCED slopes, fitted level]: a logistic rule in the runner's speed,
/// his lead, the throws used and the count. Speed: big-league throws before a pitch, 2023–24,
/// by the runner's sprint speed (1.2% at 25 ft/s to 18% at 30;
/// `analysis/retrosheet/throws_by_speed.py`). The
/// other slopes are Table 1 of arXiv 2601.15608 (tracking data, 2022–23).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoldThrowParams {
    /// Log odds for a league-average runner with a normal lead at 0 balls.
    pub base: f64,
    /// Per m/s of the runner's top speed over the league's.
    pub per_mps: f64,
    /// Per m of lead over the normal one.
    pub per_lead_m: f64,
    /// Once a throw has been used.
    pub used: f64,
    /// With two or more balls: he works on the hitter.
    pub behind: f64,
}

impl Default for HoldThrowParams {
    fn default() -> Self {
        Self {
            base: -2.95,
            per_mps: 1.8,
            per_lead_m: 0.72,
            used: -0.68,
            behind: -0.38,
        }
    }
}

impl HoldThrowParams {
    /// The chance of a throw on this look. A third throw is never made for this.
    pub fn chance(&self, speed_mps: f64, lead_m: f64, throws: u8, balls: u8) -> f64 {
        if throws >= 2 {
            return 0.0;
        }
        let x = self.base
            + self.per_mps * (speed_mps - LEAGUE_TOP_SPEED_MPS)
            + self.per_lead_m * (lead_m - PRIMARY_LEAD_M[1])
            + if throws == 1 { self.used } else { 0.0 }
            + if balls >= 2 { self.behind } else { 0.0 };
        1.0 / (1.0 + bb_math::m::exp(-x))
    }
}

/// The shuffle and what follows a pitch that is not hit (agent-models §6.1). Times are from
/// the pitch's release.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShuffleParams {
    /// The pitcher is committed to the plate this long before the release, s [E] (the top of
    /// his leg lift in the drawn delivery). **Dependency:** the client's `BbPose.cpp` leg-lift
    /// key sits at the same −0.84 s. Animation follows the sim (PLAN D4), so when the delivery
    /// is redrawn (windup, stretch) this value leads and the key is moved to match it.
    pub commit_s: f64,
    /// From the commit to the runner's first shuffle step, s [E].
    pub jump_s: f64,
    /// How hard he pushes off into the shuffle, m/s²: his base's (`SHUFFLE_ACCEL_MPS2`, set by
    /// `off`).
    pub accel_mps2: f64,
    /// A delayed steal breaks out of the shuffle this long after the release, s [E]: as a
    /// typical pitch reaches the plate.
    pub delayed_go_s: f64,
    /// The shuffle's speed from then on, m/s [E] (the Q27 contact speed).
    pub speed_mps: f64,
    /// From the pitch reaching the plate untouched to his braking, s [E].
    pub take_react_s: f64,
    /// His walk back to his primary lead after a pitch that is not hit, m/s [E].
    pub return_mps: f64,
    /// Going with the pitch (a steal), his first step, s from the release [E, fitted]:
    /// −1.10 s, the drawn delivery's first move (the set ends at −1.10 s, the leg lift begins by
    /// −1.02 s): a base stealer times the pitcher's first move and goes with it. With his
    /// primary lead (10.2 ft) and his ordinary start (τ 0.76 s) at a stealer's speed (28.5
    /// ft/s), this puts him 64.9 ft from second at the release and 54.8 ft at the plate (0.43
    /// s later), against Statcast's 64.55 and 54.67 ft for 2026 stolen-base attempts
    /// (Catcher Throwing leaderboard, `analysis/statcast/catcher_throwing.py`; fitted to the
    /// first, the second a check). With the shuffle's start (−0.64 s) he was 9 ft short of
    /// them at the release.
    pub steal_go_s: f64,
    /// How hard he stops out of the shuffle, m/s² [SOURCED]: he plants his lead foot wide and
    /// pushes back. Twelve men side-shuffling at full effort, told to plant and go straight
    /// back, slowed their centre of mass from 1.84 to about 0.05 m/s over 48.7% of a 0.36 s
    /// ground contact (Han, Lee, Park & Park 2026, Korean J. Sport Sci. 37(2):367-376, Table 2
    /// and Fig. 3). An athlete stopping out of a run manages 4.2-5.0 (`throwing::BRAKE_MPS2`).
    pub stop_mps2: f64,
    /// How he builds up a walking lead before he steals, m/s²: only off second, when the
    /// pitcher lets him (`WALKING_LEAD_MPS2`).
    pub walk_mps2: f64,
}

/// The walking lead of a man who steals third, m/s² [fitted to Statcast]: nobody holds him, so
/// he is already walking when the pitcher commits. He is 2.4 ft farther off at the pitcher's
/// first move than runners on second who stay (15.54 and 13.15 ft), and by the release he has
/// gained 15.8 ft where a man who steals second from a standing start has 11.4 (Basestealing
/// Run Value, 2023–26, 1,158 and 6,835 steals; `analysis/statcast/steal_leads.py`). Leaning
/// into a walk of 0.94 m/s over 1.4 s gives him 2.2 ft and 4.5 ft.
pub const WALKING_LEAD_MPS2: f64 = 0.67;
/// How often the pitcher does not look him back, so that he can take it [E, fitted to 0.10
/// steals of third a team-game].
pub const WALKING_LEAD_CHANCE: f64 = 0.20;
/// How long before his break he starts the walking lead, s.
pub const WALKING_LEAD_S: f64 = 1.4;

impl Default for ShuffleParams {
    fn default() -> Self {
        Self {
            commit_s: 0.84,
            jump_s: 0.20,
            accel_mps2: SHUFFLE_ACCEL_MPS2[1],
            delayed_go_s: 0.40,
            speed_mps: 3.0,
            take_react_s: 0.20,
            return_mps: 2.0,
            steal_go_s: -1.10,
            stop_mps2: 10.2,
            walk_mps2: 0.0,
        }
    }
}

impl ShuffleParams {
    /// The shuffle of a runner on `base` (`SHUFFLE_ACCEL_MPS2`), or his walk off third, and his
    /// walking lead before a steal.
    pub fn off(self, base: u8) -> Self {
        Self {
            accel_mps2: SHUFFLE_ACCEL_MPS2[(base as usize).min(3)],
            speed_mps: if base == 3 {
                self.speed_mps.min(WALK_OFF_THIRD_MPS)
            } else {
                self.speed_mps
            },
            walk_mps2: if base == 2 { self.walk_mps2 } else { 0.0 },
            ..self
        }
    }

    /// Ground he has gained at his break, and his speed there, m and m/s.
    pub fn walk(&self) -> (f64, f64) {
        (
            0.5 * self.walk_mps2 * WALKING_LEAD_S * WALKING_LEAD_S,
            self.walk_mps2 * WALKING_LEAD_S,
        )
    }

    /// When his first shuffle step comes, s from the release (negative: before it).
    pub fn t_go(&self) -> f64 {
        -self.commit_s + self.jump_s
    }

    /// Ground gained past the primary lead and speed, `t` s after the release: at rest before
    /// his first step, `accel_mps2` up to `speed_mps`, then on at that speed.
    pub fn at(&self, t: f64) -> (f64, f64) {
        let t0 = self.t_go();
        if t <= t0 {
            return (0.0, 0.0);
        }
        let (a, u) = (self.accel_mps2, t - t0);
        let ramp = self.speed_mps / a;
        if u <= ramp {
            (0.5 * a * u * u, a * u)
        } else {
            (self.speed_mps * (u - 0.5 * ramp), self.speed_mps)
        }
    }

    /// Ground gained past the primary lead and speed, `t` s after the release, for a runner
    /// going with the pitch (`OnThePitch::Go`): at rest before his first step (`steal_go_s`,
    /// the pitcher's first move), then his ordinary start from rest toward the next base,
    /// v = v_max(1 − e^(−u/τ)) (§6.4; the live play's legs).
    pub fn go_at(&self, t: f64, v_max: f64, tau: f64) -> (f64, f64) {
        // A delayed break continues from the secondary lead at shuffle speed.
        if self.steal_go_s >= 0.0 {
            if t <= self.steal_go_s { return self.at(t); }
            let (s, v) = self.at(self.steal_go_s);
            let (gain_s, v1) = accel_motion(t - self.steal_go_s, v, v_max, tau);
            return (s + gain_s, v1);
        }
        let u = t - self.steal_go_s;
        if u <= 0.0 {
            let w = (u + WALKING_LEAD_S).max(0.0);
            return (0.5 * self.walk_mps2 * w * w, self.walk_mps2 * w);
        }
        let (s, v) = self.walk();
        let (gain_s, v1) = accel_motion(u, v, v_max, tau);
        (s + gain_s, v1)
    }

    /// His first step on this pitch, s from the release: the shuffle's, or going, the steal's.
    pub fn first_step(&self, on: OnThePitch) -> f64 {
        match on {
            OnThePitch::Shuffle => self.t_go(),
            OnThePitch::Go if self.steal_go_s >= 0.0 => self.t_go(),
            OnThePitch::Go if self.walk_mps2 > 0.0 => self.steal_go_s - WALKING_LEAD_S,
            OnThePitch::Go => self.steal_go_s,
        }
    }

    /// `at` or `go_at`, by what he does on this pitch.
    pub fn motion(&self, on: OnThePitch, t: f64, v_max: f64, tau: f64) -> (f64, f64) {
        match on {
            OnThePitch::Shuffle => self.at(t),
            OnThePitch::Go => self.go_at(t, v_max, tau),
        }
    }
}

#[cfg(test)]
mod advance_tests {
    use super::*;

    fn re(b: u8, o: u8, runs: f64) -> f64 {
        run_expectancy(b, o) + runs
    }

    // Note §1.5's break-even table (column A), computed there by an independent script from
    // the same run table, and agreeing with the published values it lists (Malter 41.3% and
    // 33.4%, Olszewski 75.1% and 32.5%).
    #[test]
    fn break_evens_of_the_note() {
        let be = |hold, safe, out| AdvanceValues { hold, safe, out }.break_even();
        // First to third on a single: hold 12-, safe 1-3, out leaves the batter on first.
        for (o, want) in [(0u8, 0.758), (1, 0.740), (2, 0.902)] {
            assert!((be(re(0b011, o, 0.0), re(0b101, o, 0.0), re(0b001, o + 1, 0.0)) - want).abs() < 0.0015, "1st to 3rd, {o} out");
        }
        // Second to home on a single: hold 1-3, safe a run and a man on first.
        for (o, want) in [(0u8, 0.941), (1, 0.733), (2, 0.415)] {
            assert!((be(re(0b101, o, 0.0), re(0b001, o, 1.0), re(0b001, o + 1, 0.0)) - want).abs() < 0.0015, "2nd to home, {o} out");
        }
        // First to home on a double.
        for (o, want) in [(0u8, 0.930), (1, 0.783), (2, 0.429)] {
            assert!((be(re(0b110, o, 0.0), re(0b010, o, 1.0), re(0b010, o + 1, 0.0)) - want).abs() < 0.0015, "1st to home, {o} out");
        }
        // Tag from third, alone, o outs before the fly.
        for (o, want) in [(0u8, 0.752), (1, 0.345)] {
            assert!((be(re(0b100, o + 1, 0.0), re(0, o + 1, 1.0), re(0, o + 2, 0.0)) - want).abs() < 0.0015, "tag from third, {o} out");
        }
    }

    #[test]
    fn nothing_to_gain_never_goes_and_nothing_to_lose_always() {
        let p = AdvanceParams::default();
        assert!(!p.goes(10.0, &AdvanceValues { hold: 1.0, safe: 1.0, out: 0.0 }));
        assert!(p.goes(-0.2, &AdvanceValues { hold: 0.5, safe: 1.0, out: 0.5 }));
        // Between bases with no way back, any chance ahead is the better one.
        assert!(p.chooses_on(-0.1, -1.0, &AdvanceValues { hold: 1.0, safe: 1.2, out: 0.3 }));
        assert!(!p.chooses_on(-1.0, -0.1, &AdvanceValues { hold: 1.0, safe: 1.2, out: 0.3 }));
        // A sure thing that gains anything is taken, however dear the out.
        assert!(p.goes(5.0, &AdvanceValues { hold: 1.82, safe: 1.83, out: 0.0 }));
    }

    // The same race is run with two out and not with none (second to home on a single:
    // break-even 41% against 94%), and far behind late it is not run at all.
    #[test]
    fn outs_and_score_move_the_decision() {
        let p = AdvanceParams::default();
        let v = |o: u8| AdvanceValues { hold: run_expectancy(0b101, o), safe: run_expectancy(0b001, o) + 1.0, out: run_expectancy(0b001, o + 1) };
        let margin = 0.25; // seconds in hand, by his read
        assert!(p.goes(margin, &v(2)) && !p.goes(margin, &v(0)));
        // Five behind in the eighth the same two-out race is no longer worth the out.
        assert!(!p.goes(margin, &v(2).weighted(run_weight(8, -5))));
        assert!(v(1).weighted(run_weight(9, 0)).break_even() < v(1).break_even());
        assert!(v(1).weighted(run_weight(8, -4)).break_even() > v(1).break_even());
        assert_eq!(run_weight(2, 0), 1.0);
        assert!(run_weight(5, 0) > 1.0 && run_weight(5, 0) < run_weight(8, 0));
    }

    // Q38 (a): with two out the runner from second is sent home unless clearly beaten. His
    // read of a race 0.15 s behind the ball alone is 0.10 s in hand once the catcher's tag
    // (0.25 s) is counted. The general caution makes that a 31% chance, clearly under the
    // two-out break-even of 41.5% (note §1.5; it wants about 0.16 s in hand, runner-start note
    // §1), so it held him; the two-out send makes it 76% and takes him; with one out
    // (break-even 73%) the same race still holds him. 0.7 s behind the ball alone (−0.45 s with
    // the tag) he is beaten and holds. The loop at the end only documents the scope: first to
    // third, first to home, the batter-runner and second to third keep the general caution.
    #[test]
    fn the_two_out_send_from_second_takes_the_close_race() {
        let p = AdvanceParams::default();
        let v = |o: u8| AdvanceValues { hold: run_expectancy(0b101, o), safe: run_expectancy(0b001, o) + 1.0, out: run_expectancy(0b001, o + 1) };
        let close = 0.25 - 0.15;
        assert!(!p.goes(close, &v(2)), "the general caution holds him");
        assert!(p.for_decision(2, 4, 2).goes(close, &v(2)), "the two-out send takes him");
        assert!(!p.for_decision(2, 4, 1).goes(close, &v(1)), "one out: he holds");
        assert!(!p.for_decision(2, 4, 2).goes(0.25 - 0.7, &v(2)), "clearly beaten: he holds");
        for (start, next) in [(1u8, 4u8), (0, 2), (0, 3), (2, 3)] {
            assert_eq!(p.for_decision(start, next, 2), p, "{start} to {next} keeps the general caution");
        }
    }

    // First to third (agent-models §6.3): with the batter behind him on first, none out, a
    // runner from first goes on a race for third that the general caution would refuse, at
    // any number of outs he is no more careful than it, and he still holds when he believes
    // the race is even or lost.
    #[test]
    fn a_runner_from_first_is_a_little_bolder_going_to_third() {
        let p = AdvanceParams::default();
        for outs in 0..3u8 {
            let v = AdvanceValues {
                hold: run_expectancy(0b011, outs),
                safe: run_expectancy(0b101, outs),
                out: run_expectancy(0b001, outs + 1),
            };
            let least = |q: AdvanceParams| {
                (0..200)
                    .map(|i| i as f64 * 0.01)
                    .find(|&m| q.goes(m, &v))
                    .expect("a sure base is taken")
            };
            let (own, general) = (least(p.for_decision(1, 3, outs)), least(p));
            assert!(own > 0.0, "{outs} out: he holds on an even race");
            assert!(
                (general - own - (p.caution_z - p.first_to_third_z) * p.sigma_race_s).abs() < 0.011,
                "{outs} out: goes with {own} s in hand, the general caution {general} s"
            );
            assert!(own < general, "{outs} out: bolder than the general caution");
        }
    }

    // Review P3-1: between third and home with two out, the send's caution is on the way home
    // only. Worked by hand from the run table (two out: hold 1-3 0.51, safe a run and a man on
    // first 1.23, out 0): home believed 0.2 s short (margin −0.2 s), third 0.1 s in hand.
    // Home: Φ(−1 + 0.2) = 0.212, worth 0.26. Third at the general caution: Φ(0.5 − 1) = 0.309,
    // worth 0.16: he goes on. Had the way back taken the send's −0.2 too, Φ(0.7) = 0.758,
    // worth 0.39: he would have turned back, the send making the return look safer.
    #[test]
    fn the_two_out_send_does_not_make_the_way_back_look_safer() {
        let p = AdvanceParams::default();
        let v = AdvanceValues { hold: run_expectancy(0b101, 2), safe: run_expectancy(0b001, 2) + 1.0, out: 0.0 };
        assert!((v.hold - 0.51).abs() < 1e-9 && (v.safe - 1.23).abs() < 1e-9);
        let z = p.send_two_out_z;
        assert!(p.chooses_between(-0.2, 0.1, &v, z, p.caution_z), "the send on the way home only: he goes on");
        assert!(!p.chooses_between(-0.2, 0.1, &v, z, z), "the send on both ways: he turns back");
        assert!(!p.chooses_on(-0.2, 0.1, &v), "the general caution both ways: he turns back");
    }

    #[test]
    fn phi_values() {
        assert!((phi(0.0) - 0.5).abs() < 1e-12);
        assert!((phi(1.959964) - 0.975).abs() < 1e-6);
        assert!((phi(-1.0) - 0.158655).abs() < 1e-6);
    }
}

#[cfg(test)]
mod lead_tests {
    use super::*;

    // The shuffle is two side-steps timed to the pitch (coaching sources, agent-models §6.1),
    // not a run: he is still until the pitcher has committed and reacted to, never faster than
    // a third of a runner's top speed, continuous in place and speed, and about two steps
    // (1–2.5 m) along by the time a typical pitch reaches the plate.
    #[test]
    fn the_shuffle_is_a_shuffle() {
        for base in 1..=3 {
            is_a_shuffle(ShuffleParams::default().off(base));
        }
    }

    fn is_a_shuffle(sh: ShuffleParams) {
        assert!(sh.speed_mps < LEAGUE_TOP_SPEED_MPS / 2.5);
        assert_eq!(sh.at(-sh.commit_s), (0.0, 0.0));
        assert_eq!(sh.at(-sh.commit_s + 0.1), (0.0, 0.0));
        let (mut s0, mut v0) = sh.at(-1.5);
        let mut t = -1.5;
        while t < 1.0 {
            t += 1e-3;
            let (s, v) = sh.at(t);
            assert!(v <= sh.speed_mps + 1e-12 && v >= v0 - 1e-12, "speed {v} at {t}");
            assert!((s - s0) >= 0.0 && (s - s0) <= sh.speed_mps * 1e-3 + 1e-12, "jump at {t}");
            assert!((v - v0).abs() < 0.01, "speed jumps at {t}");
            (s0, v0) = (s, v);
        }
        let (gain, _) = sh.at(sh.delayed_go_s);
        assert!(gain > 1.0 && gain < 2.5, "{gain} m by the plate");
    }

    // Retrosheet 2024: with two out and a full count the forced runner goes on 80–94% of
    // pitches; at other counts, with fewer out, or unforced, at most a few percent.
    #[test]
    fn a_forced_runner_goes_on_a_full_count_with_two_out() {
        assert_eq!(on_the_pitch(2, 3, 2, true), OnThePitch::Go);
        assert_eq!(on_the_pitch(2, 3, 2, false), OnThePitch::Shuffle);
        assert_eq!(on_the_pitch(2, 2, 2, true), OnThePitch::Shuffle);
        assert_eq!(on_the_pitch(2, 3, 1, true), OnThePitch::Shuffle);
        assert_eq!(on_the_pitch(1, 3, 2, true), OnThePitch::Shuffle);
    }

    // Going, he builds momentum from rest rather than launching at peak acceleration on
    // frame 1: slightly closer to first at pitch release (~67.4 ft) and at the plate
    // (~56.6 ft) than a pure 1 − e^(−t/τ) jump, while reaching second base on the same clock.
    #[test]
    fn going_puts_him_where_base_stealers_are() {
        let sh = ShuffleParams::default();
        let ft = 0.3048;
        let (v, lead) = (28.5 * ft, primary_lead_m(1, LeadSize::Normal));
        let from_second = |t: f64| (90.0 * ft - lead - sh.go_at(t, v, LEAGUE_TAU_S).0) / ft;
        assert!((from_second(0.0) - 67.36).abs() < 1.0, "{:.2} ft at the release", from_second(0.0));
        assert!((from_second(0.43) - 56.6).abs() < 1.0, "{:.2} ft at the plate", from_second(0.43));
    }

    #[test]
    fn momentum_ramp_starts_slower_and_preserves_90ft_time() {
        // Initial acceleration is ~3.5 m/s² (well below the old 10.8 m/s² jump) and rises
        // as the runner gains speed, then tapers toward v_max.
        let a0 = accel_rate(0.0, LEAGUE_TOP_SPEED_MPS, LEAGUE_TAU_S);
        let a_mid = accel_rate(
            0.5 * LEAGUE_TOP_SPEED_MPS,
            LEAGUE_TOP_SPEED_MPS,
            LEAGUE_TAU_S,
        );
        let a_high = accel_rate(
            0.9 * LEAGUE_TOP_SPEED_MPS,
            LEAGUE_TOP_SPEED_MPS,
            LEAGUE_TAU_S,
        );
        assert!(a0 > 2.5 && a0 < 4.5, "initial accel {a0:.2} m/s²");
        assert!(
            a_mid > a0 * 1.5,
            "peak drive {a_mid:.2} should build above start {a0:.2}"
        );
        assert!(
            a_high < a_mid,
            "accel tapers near top speed: {a_high:.2} vs {a_mid:.2}"
        );
        // Standing 90 ft stays calibrated to 4.10 s while the first 0.4 s covers < 0.45 m.
        let t90 = accel_time(BASE_PATH_M, 0.0, LEAGUE_TOP_SPEED_MPS, LEAGUE_TAU_S);
        assert!((t90 - 4.10).abs() < 0.02, "90 ft in {t90:.3} s");
        let (d04, v04) = accel_motion(0.4, 0.0, LEAGUE_TOP_SPEED_MPS, LEAGUE_TAU_S);
        assert!(
            d04 < 0.45 && v04 < 2.4,
            "at 0.4 s: d={d04:.3} m v={v04:.2} m/s"
        );
        // Semigroup consistency: two consecutive steps match a single combined step.
        let (d1, v1) = accel_motion(0.35, 0.0, LEAGUE_TOP_SPEED_MPS, LEAGUE_TAU_S);
        let (d2, v2) = accel_motion(0.85, v1, LEAGUE_TOP_SPEED_MPS, LEAGUE_TAU_S);
        let (dtot, vtot) = accel_motion(1.20, 0.0, LEAGUE_TOP_SPEED_MPS, LEAGUE_TAU_S);
        assert!(
            (d1 + d2 - dtot).abs() < 1e-10,
            "dist split {} vs {}",
            d1 + d2,
            dtot
        );
        assert!((v2 - vtot).abs() < 1e-10, "speed split {v2} vs {vtot}");
        // accel_time inverts accel_dist across initial speeds.
        for &(v0, d) in &[(0.0, 1.5), (0.0, 27.432), (2.5, 12.0), (6.0, 18.0)] {
            let t = accel_time(d, v0, LEAGUE_TOP_SPEED_MPS, LEAGUE_TAU_S);
            assert!((accel_dist(t, v0, LEAGUE_TOP_SPEED_MPS, LEAGUE_TAU_S) - d).abs() < 1e-7);
        }
    }

    #[test]
    fn reading_the_lift_costs_time_in_the_decision_even_before_execution() {
        let sp = StealParams::default();
        let battery = bb_observe::BatteryRead { delivery_s: 1.1, exchange_s: sp.exchange_s, arm_mph: sp.arm_mph };
        assert_eq!(sp.read_delay_s(0.08), 0.0);
        let window = |read| sp.window_s(battery, 1, read);
        assert!((window(0.15) - window(0.25) - 0.10).abs() < 1e-9);
        let adv = sp.caution(AdvanceParams::default(), 0.0);
        let values = steal_values(1, 0);
        let goes = |read| adv.goes(window(read) - sp.run_s(3.7, 8.5, LEAGUE_TAU_S), &values);
        assert!(goes(0.12) && !goes(0.25));
    }

    #[test]
    fn a_steal_is_judged_against_the_run_tables_break_even() {
        // Break-even for a steal of second with first alone: about 72% at none out.
        let v = steal_values(0b001, 0);
        assert!((v.break_even() - 0.724).abs() < 0.01, "{:.3}", v.break_even());
        let sp = StealParams::default();
        let sh = ShuffleParams::default();
        let adv = AdvanceParams::default();
        let m = |ft: f64, size: LeadSize| sp.margin_s(sh.steal_go_s, primary_lead_m(1, size), ft * 0.3048, LEAGUE_TAU_S, 0.0);
        // A league-average runner does not go against an average battery; a 30 ft/s one does.
        assert!(!steals(m(27.0, LeadSize::Big), 0b001, 2, 1, 0, &adv));
        assert!(steals(m(30.0, LeadSize::Big), 0b001, 2, 1, 0, &adv));
        // Never with second or third taken.
        assert!(!steals(m(30.0, LeadSize::Big), 0b011, 2, 1, 0, &adv));
        assert!(!steals(m(30.0, LeadSize::Big), 0b101, 2, 1, 0, &adv));
        // The slide is in his own time.
        assert!((sp.run_s(3.1, 8.2, LEAGUE_TAU_S) - StealParams { slide_s: 0.0, ..sp }.run_s(3.1, 8.2, LEAGUE_TAU_S) - 0.10).abs() < 1e-9);
    }

    #[test]
    fn going_on_the_pitch_is_a_run_from_the_first_step() {
        let sh = ShuffleParams::default();
        assert_eq!(sh.go_at(sh.steal_go_s, LEAGUE_TOP_SPEED_MPS, LEAGUE_TAU_S), (0.0, 0.0));
        let (s, v) = sh.go_at(0.42, LEAGUE_TOP_SPEED_MPS, LEAGUE_TAU_S);
        let (s_sh, v_sh) = sh.at(0.42);
        assert!(s > s_sh + 1.5 && v > 2.0 * v_sh, "going {s:.2} m at {v:.2} m/s; shuffle {s_sh:.2} at {v_sh:.2}");
        assert!(v < LEAGUE_TOP_SPEED_MPS);
    }

    fn situation() -> LeadSituation {
        LeadSituation { base: 1, outs: 0, held: true, inning: 3, margin: 0, runners_ahead: 0, speed_mps: LEAGUE_TOP_SPEED_MPS, pickoff_belief: 0.0 }
    }

    // The owner's examples of what a runner weighs (agent-models §6.1): the outs, whether he
    // is held, the scoreboard late, his speed, the pitcher's move.
    #[test]
    fn the_lead_follows_what_he_knows() {
        let s = situation();
        assert_eq!(choose_lead(&s), LeadSize::Normal);
        assert_eq!(choose_lead(&LeadSituation { outs: 2, ..s }), LeadSize::Big);
        assert_eq!(lead_with_intent(&s, 1.0), LeadSize::Big);
        assert_eq!(lead_with_intent(&s, -1.5), LeadSize::Close);
        assert_eq!(choose_lead(&LeadSituation { held: false, ..s }), LeadSize::Big);
        // Nobody holds a runner on second or third: the normal lead already says so.
        assert_eq!(choose_lead(&LeadSituation { base: 2, held: false, ..s }), LeadSize::Normal);
        // The tying run (one behind, nobody ahead of him) and the go-ahead run late are careful;
        // the same runner in the third, or two behind, is not.
        assert_eq!(choose_lead(&LeadSituation { inning: 9, margin: -1, ..s }), LeadSize::Close);
        assert_eq!(choose_lead(&LeadSituation { inning: 8, margin: 0, ..s }), LeadSize::Close);
        assert_eq!(choose_lead(&LeadSituation { inning: 9, margin: -2, ..s }), LeadSize::Normal);
        assert_eq!(choose_lead(&LeadSituation { inning: 9, margin: -2, runners_ahead: 1, ..s }), LeadSize::Close);
        assert_eq!(choose_lead(&LeadSituation { inning: 9, margin: -1, outs: 2, ..s }), LeadSize::Big);
        assert_eq!(choose_lead(&LeadSituation { speed_mps: 7.4, ..s }), LeadSize::Close);
        assert_eq!(choose_lead(&LeadSituation { pickoff_belief: 1.5, ..s }), LeadSize::Close);
        assert!(primary_lead_m(1, LeadSize::Close) < primary_lead_m(1, LeadSize::Normal));
        assert!(primary_lead_m(1, LeadSize::Normal) < primary_lead_m(1, LeadSize::Big));
    }

    fn picks(
        p: &StealParams,
        margin: f64,
        felt: f64,
        looks: f64,
        outs: u8,
        balls: u8,
        strikes: u8,
    ) -> bool {
        let adv = p.caution(AdvanceParams::default(), 0.0);
        p.picks_this_pitch(
            &adv,
            &StealPitch {
                margin_s: margin,
                felt_s: felt,
                looks,
                thrown: 1.0,
                again: 1.0,
            },
            &steal_values(1, outs),
            outs,
            bb_observe::Count { balls, strikes },
        )
    }

    /// The least he must feel before he goes, s.
    fn needs(margin: f64, looks: f64, outs: u8, balls: u8, strikes: u8) -> f64 {
        let p = StealParams::default();
        (-100..200)
            .map(|i| i as f64 * 0.005)
            .find(|&f| picks(&p, margin, f, looks, outs, balls, strikes))
            .unwrap_or(1.0)
    }

    // #886: a good runner does not go on the first pitch he can; he waits for a pitch he
    // likes, and goes more freely as he learns the pitcher and as the pitches run out.
    #[test]
    fn a_runner_waits_for_his_pitch() {
        let margin = 0.25;
        let now = needs(margin, 6.0, 1, 1, 1);
        let p = StealParams::default();
        let adv = p.caution(AdvanceParams::default(), 0.0);
        let sigma = adv.sigma_race_s;
        // A race he would run if this were his only pitch.
        let (be, z) = (steal_values(1, 1).break_even(), |felt: f64| {
            (margin + felt) / sigma - adv.caution_z - p.unread(6.0)
        });
        assert!(
            phi(z(now - 0.02)) > be,
            "he passes up a pitch worth going on"
        );
        assert!(
            needs(margin, 0.0, 1, 1, 1) > now + 0.02,
            "he has not seen the pitcher yet"
        );
        assert!(
            needs(margin, 6.0, 2, 1, 2) < needs(margin, 6.0, 2, 1, 1),
            "two outs and two strikes: it may be his last chance"
        );
        assert!(
            needs(margin, 6.0, 1, 3, 0) > now,
            "an out hurts most with the hitter ahead"
        );
    }

    #[test]
    fn steal_values_by_count_average_to_the_run_table() {
        let v = steal_values(1, 0);
        for balls in 0..4 {
            for strikes in 0..3 {
                let c = v.on_count(bb_observe::Count { balls, strikes });
                assert!(c.hold == v.hold && c.safe > v.hold && c.out < v.hold);
                assert!(
                    (0.65..0.90).contains(&c.break_even()),
                    "{balls}-{strikes}: {:.3}",
                    c.break_even()
                );
            }
        }
    }

    // Big-league throws to first before a pitch, 2023-24: 6.3% of pitches with a man on first
    // alone; about 1% for the slowest runners and 18% for the fastest.
    #[test]
    fn the_pitcher_throws_over_for_the_man_who_may_run() {
        let h = HoldThrowParams::default();
        let lead = PRIMARY_LEAD_M[1];
        let at = |ft: f64, throws, balls| h.chance(ft * 0.3048, lead, throws, balls);
        assert!((0.03..0.08).contains(&at(27.0, 0, 0)));
        assert!(at(25.0, 0, 0) < 0.03 && at(30.0, 0, 0) > 0.12);
        assert!(at(28.0, 1, 0) < at(28.0, 0, 0) && at(28.0, 0, 2) < at(28.0, 0, 0));
        assert_eq!(at(30.0, 2, 0), 0.0);
        assert!(h.chance(8.5, lead + 0.6, 0, 0) > h.chance(8.5, lead, 0, 0));
    }

    // Runners who stole third, 2023-26: 15.54 ft off second at the pitcher's first move and
    // 31.37 ft at the release; those who stole second, 11.75 and 23.10 ft off first
    // (`analysis/statcast/steal_leads.py`). These are the safe ones only, so the best starts.
    #[test]
    fn a_man_who_steals_third_is_already_walking() {
        let ft = 0.3048;
        let sh = ShuffleParams {
            walk_mps2: WALKING_LEAD_MPS2,
            ..Default::default()
        };
        let (first, second) = (sh.off(1), sh.off(2));
        assert_eq!(first.walk(), (0.0, 0.0));
        let v = 28.5 * ft;
        let at = |sh: &ShuffleParams, base: u8, t: f64| {
            (primary_lead_m(base, LeadSize::Normal) + sh.go_at(t, v, LEAGUE_TAU_S).0) / ft
        };
        assert!((at(&second, 2, second.steal_go_s) - 15.54).abs() < 1.5);
        let gain = |sh: &ShuffleParams| (sh.go_at(0.0, v, LEAGUE_TAU_S).0 - sh.walk().0) / ft;
        assert!(
            (gain(&second) - gain(&first) - 4.5).abs() < 1.5,
            "{:.1} and {:.1} ft",
            gain(&second),
            gain(&first)
        );
        // He never jumps: from his lead, through his break, into the run.
        let t0 = second.first_step(OnThePitch::Go);
        assert_eq!(second.go_at(t0, v, LEAGUE_TAU_S), (0.0, 0.0));
        let mut last = (0.0, 0.0);
        for k in 1..=100 {
            let now = second.go_at(t0 + 0.02 * k as f64, v, LEAGUE_TAU_S);
            assert!(now.0 > last.0 && now.1 > last.1 && now.1 - last.1 < 0.25);
            last = now;
        }
    }

    #[test]
    fn a_catcher_who_may_keep_the_ball_makes_the_runner_bolder() {
        let p = StealParams::default();
        let adv = p.caution(AdvanceParams::default(), 0.0);
        let goes = |margin_s: f64, thrown: f64, again: f64| {
            let pitch = StealPitch {
                margin_s,
                felt_s: 0.0,
                looks: 6.0,
                thrown,
                again,
            };
            p.picks_this_pitch(
                &adv,
                &pitch,
                &steal_values(1, 1),
                1,
                bb_observe::Count {
                    balls: 1,
                    strikes: 1,
                },
            )
        };
        let least = |thrown, again| {
            (0..100)
                .map(|i| i as f64 * 0.01)
                .find(|&m| goes(m, thrown, again))
                .expect("a sure race")
        };
        assert!(least(0.4, 1.0) < least(1.0, 1.0));
        // A start he will seldom have again is not one to wait on.
        assert!(least(1.0, 0.1) < least(1.0, 1.0));
    }

    // Statcast's leads for runners who stay, 2023-2026 (`analysis/statcast/runner_leads.py`):
    // 10.28 ft off first and 13.21 ft off second, and 3.22 and 3.89 ft more at the release. The
    // average runner's choices add about nothing off first and 0.2-0.3 ft off second.
    #[test]
    fn the_leads_off_first_and_second_are_the_tracked_ones() {
        let ft = 0.3048;
        for (base, primary, gain) in [(1, 10.28, 3.22), (2, 13.21, 3.89)] {
            let p = primary_lead_m(base, LeadSize::Normal) / ft;
            assert!((p - primary).abs() < 0.7, "base {base}: primary {p:.2} ft");
            let g = ShuffleParams::default().off(base).at(0.0).0 / ft;
            assert!((g - gain).abs() < 0.35, "base {base}: {g:.2} ft gained by the release");
        }
    }

    // 17 men on MLB film, 2024 (note 2026-12-26-leads-off-third): 11.5 ft off third at the first
    // move, 14.4 ft at the release and 15.8 ft 0.4 s later, at a walk.
    #[test]
    fn the_lead_off_third_is_the_one_on_film() {
        let sh = ShuffleParams::default().off(3);
        for (t, film, near) in [
            (-1.1, 11.5, 0.7),
            (-0.4, 12.5, 1.0),
            (0.0, 14.4, 1.0),
            (0.4, 15.8, 1.0),
        ] {
            let off = (primary_lead_m(3, LeadSize::Normal) + sh.at(t).0) / 0.3048;
            assert!(
                (off - film).abs() < near,
                "{off:.2} ft at {t} s, film {film}"
            );
        }
    }
}
