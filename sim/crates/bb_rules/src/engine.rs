//! The rules step function (rules-spec §4–§7).

use crate::state::*;

/// Base distance along a foul line, m [S] (90 ft).
const BASE_DIST: f64 = 27.432;
/// A fair fly deflected out of the field in fair territory from nearer home than this is two
/// bases, not a home run: 250 ft (OBR 5.05(a)(9)), m.
const DEFLECTED_HR_MIN_M: f64 = 76.2;
/// Baseball radius, m (physics-spec §2).
const BALL_R: f64 = 0.036888;

/// Signed distance from the nearer foul line, positive into fair territory.
fn line_dist(x: f64, y: f64) -> f64 {
    (y - x.abs()) / core::f64::consts::SQRT_2
}

/// A ball touching the ground is fair if its contact point (under the center, on flat
/// ground) is on fair ground; the foul lines are fair territory, so the boundary is the
/// lines' outer edge (2026 OBR "Fair Ball" clarification; rules-spec §5.2).
fn fair_ground(x: f64, y: f64) -> bool {
    line_dist(x, y) >= 0.0
}

/// A ball in the air is over fair territory if any part of it is (rules-spec §5.2).
fn fair_air(x: f64, y: f64) -> bool {
    line_dist(x, y) >= -BALL_R
}

/// Distance along the nearer foul line from home (for "beyond first or third base").
fn along_line(x: f64, y: f64) -> f64 {
    (y + x.abs()) / core::f64::consts::SQRT_2
}

fn fact_time(input: &Input) -> Option<f64> {
    match *input {
        Input::StartGame => None,
        Input::PitchDelivered { t }
        | Input::PitchCrossed { t, .. }
        | Input::SwingMeasured { t, .. }
        | Input::BuntOffered { t }
        | Input::BatContact { t }
        | Input::InfieldFlyJudged { t }
        | Input::BallTouched { t, .. }
        | Input::BallPassedBase { t, .. }
        | Input::BallSettled { t, .. }
        | Input::PlayTimeout { t }
        | Input::GloveSecured { t, .. }
        | Input::BallReleasedFromGlove { t, .. }
        | Input::BaseTouched { t, .. }
        | Input::BaseLeft { t, .. }
        | Input::PitchGotAway { t, .. }
        | Input::TagContact { t, .. }
        | Input::PlayEndCheck { t } => Some(t),
    }
}

/// Apply one input (a fact, command, or position sample); returns the events it produced.
/// Inputs that do not fit the current state are ignored with a `RulesWarning` (the
/// orchestrator sent something out of order).
pub fn step<'a>(st: &mut RulesState, fact: impl Into<Fact<'a>>) -> Vec<Event> {
    let fact = fact.into();
    let fielding = 1 - st.half.batting();
    let pitch = matches!(fact, Fact::Input(Input::PitchDelivered { .. })) && st.status == Status::InProgress;
    let ev = match fact {
        Fact::Input(i) => step_input(st, i),
        Fact::Position(p) => step_position(st, p),
    };
    // The pitcher's three-batter obligation follows the plate appearances and half-innings
    // (rules-spec §9.3).
    if let Some(l) = st.lineups.as_mut() {
        l.observe(fielding, pitch, &ev);
    }
    ev
}

/// Ground position of a base (1-3; 0 and 4 are home) in the sim frame.
fn base_xy(b: Base) -> (f64, f64) {
    let d = BASE_DIST / core::f64::consts::SQRT_2;
    match b {
        1 => (d, d),
        2 => (0.0, 2.0 * d),
        3 => (-d, d),
        _ => (0.0, 0.0),
    }
}

/// Progress along the base path, in bases (0 = home, 1 = first, ..., 4 = home again), of a
/// runner at ground point (x, y) whose last touched base is `at`: the nearest point on the
/// two base lines that meet at `at` (rules-spec §5.5).
fn path_progress(at: Base, x: f64, y: f64) -> f64 {
    let mut best = (f64::INFINITY, at as f64);
    for k in at.saturating_sub(1)..=at.min(3) {
        let (ax, ay) = base_xy(k);
        let (bx, by) = base_xy(k + 1);
        let (ux, uy) = (bx - ax, by - ay);
        // Not clamped below: a runner beyond a base on the far side from the next one (the
        // lead runner "beyond third base toward left field", OBR 5.09(b)(9) comment) is short
        // of it.
        let u = (((x - ax) * ux + (y - ay) * uy) / (ux * ux + uy * uy)).min(1.0);
        let (dx, dy) = (x - ax - u * ux, y - ay - u * uy);
        let d2 = dx * dx + dy * dy;
        if d2 < best.0 {
            best = (d2, k as f64 + u);
        }
    }
    best.1
}

/// A position sample (rules-spec §2 `RunnerPosition`): judges the overrun of first and
/// passing between bases (§5.5).
fn step_position(st: &mut RulesState, p: &RunnerPosition) -> Vec<Event> {
    let mut ev = Vec::new();
    if st.status == Status::Final {
        return ev;
    }
    let (attempt_m, margin) = (st.options.overrun_attempt_m, st.options.pass_margin_m / BASE_DIST);
    let PlayState::Live(lp) = &mut st.play else { return ev };
    if p.t + 1e-9 < lp.last_t {
        ev.push(Event::RulesWarning { code: "time_reversed" });
    }
    lp.last_t = lp.last_t.max(p.t);
    lp.sampled = true;
    let Some(i) = lp.runners.iter().position(|r| r.runner == p.runner && on_paths(lp, r)) else { return ev };
    let r = &mut lp.runners[i];
    if lp.award.is_none()
        && r.start_base == 0
        && r.at == 1
        && r.last_base == 1
        && r.on_base.is_none()
        && r.overrun != Overrun::Ended
    {
        if line_dist(p.x, p.y) > attempt_m {
            // Into fair territory toward second: an attempt; the protection is gone for good.
            r.overrun = Overrun::Ended;
        } else if r.overrun == Overrun::NotSeen && p.x > 0.0 && along_line(p.x, p.y) > BASE_DIST {
            r.overrun = Overrun::Protected;
        }
    }
    // A runner touching a base is at that base, wherever his center is within it; so is a
    // protected overrunning batter-runner, who is entitled to first (OBR 5.09(b)(4)).
    let s = match r.on_base {
        Some(b) => b as f64,
        None if r.overrun == Overrun::Protected => 1.0,
        None => path_progress(r.at, p.x, p.y),
    };
    r.sample_prev = r.sample;
    r.sample = Some((p.t, s));
    // Compare with every runner whose position is known at this instant: standing on a base,
    // or sampled at the same time. Every pass is an out: one at a time in runner order,
    // re-reading the play after each, until none remain, the sampled runner is out, or the
    // inning ends (one retreat can leave several followers ahead of him).
    while let PlayState::Live(lp) = &st.play {
        if lp.runners[i].out {
            break;
        }
        let Some((fol, pre)) = pass_at_sample(lp, i, p.t, s, margin) else { break };
        let base = (lp.runners[fol].at + 1).min(4);
        passing_out(st, p.t, fol, pre, base, &mut ev);
    }
    ev
}

/// The first pass (passer, passed), in runner order, between runner `i`, sampled at `t` with
/// path progress `s`, and a runner whose position is known at `t` (rules-spec §5.5).
fn pass_at_sample(lp: &LivePlay, i: usize, t: f64, s: f64, margin: f64) -> Option<(usize, usize)> {
    for (j, o) in lp.runners.iter().enumerate() {
        if j == i || !on_paths(lp, o) {
            continue;
        }
        let so = match (o.on_base, o.sample) {
            (Some(b), _) => b as f64,
            (None, Some((ts, so))) if (ts - t).abs() < 1e-9 => so,
            _ => continue,
        };
        let (fol, s_fol, pre, s_pre) = if lp.runners[i].start_base < o.start_base { (i, s, j, so) } else { (j, so, i, s) };
        if s_fol - s_pre > margin {
            return Some((fol, pre));
        }
    }
    None
}

/// A runner whose home touch is pending but who owes a retouch of his time-of-pitch base on a
/// caught fly (rules-spec §5.3): he is going back (or is liable to the appeal), so he is still
/// on the base paths, though his pending run stands until he retouches.
fn returning(r: &RunnerState) -> bool {
    r.scored_at.is_some() && r.retouch_required && !r.retouched
}

/// A runner who left before the first touch of a deflected fly, touched home before the catch,
/// and has touched an earlier base on the way back while the ball is still uncaught and ungrounded
/// (rules-spec §5.3, §5.5). Checking `r.at < 4` keeps a runner who touched home and left toward
/// the dugout off the base paths unless he actually touches an earlier base.
fn returning_pre_catch(lp: &LivePlay, r: &RunnerState) -> bool {
    !lp.grounded
        && !lp.caught
        && r.scored_at.is_some()
        && r.early_leave == EarlyLeave::OffAtFirstTouch
        && lp.first_touch.is_some()
        && r.at < 4
}

/// A runner who can pass or be passed (rules-spec §5.5): not out, and not home, unless he is
/// returning from a pending home touch (after a catch, or back on an earlier base before the
/// catch on a deflected fly).
fn on_paths(lp: &LivePlay, r: &RunnerState) -> bool {
    !r.out && (r.scored_at.is_none() || returning(r) || returning_pre_catch(lp, r))
}

/// A pass counts once the batted ball is fair or caught; while it is in doubt the pass is held
/// (an uncaught foul ball is dead, and nothing the runners did meanwhile counts) (rules-spec
/// §5.5).
fn passing_judged(lp: &LivePlay) -> bool {
    lp.caught || lp.fair == FairFoul::Fair
}

/// Passing judged at a base touch (rules-spec §5.5): runner `i` is exactly on base `b`; every
/// other live runner is short of the base after the one he touched last and past the one
/// before it. Returns (passer, passed): the toucher if he passed a preceding runner, else the
/// first following runner (in runner order) he has fallen behind.
fn passed_on_touch(lp: &LivePlay, i: usize, b: Base) -> Option<(usize, usize)> {
    let si = lp.runners[i].start_base;
    let others = || lp.runners.iter().enumerate().filter(|&(j, o)| j != i && on_paths(lp, o));
    // A preceding runner `o` is behind base `o.at + 1`, so behind `b` when b > o.at.
    if let Some((j, _)) = others().find(|(_, o)| si < o.start_base && b > o.at) {
        return Some((i, j));
    }
    // A following runner `o` is past base `o.at - 1 >= b`.
    others().find(|(_, o)| si > o.start_base && o.at > b).map(|(j, _)| (j, i))
}

/// Judge every pass that `agent`'s touch of `base` establishes (rules-spec §5.5): one at a
/// time in runner order, re-reading the play after each out, until none remain, the toucher
/// himself is out, or the inning ends. One retreat can leave several followers ahead of him.
fn judge_touch_passes(st: &mut RulesState, t: f64, agent: AgentId, base: Base, ev: &mut Vec<Event>) {
    loop {
        let PlayState::Live(lp) = &st.play else { return };
        let Some(i) = lp.runners.iter().position(|x| x.runner == agent && !x.out) else { return };
        let Some((fol, pre)) = passed_on_touch(lp, i, base) else { return };
        let hb = if fol == i { base } else { (lp.runners[fol].at + 1).min(4) };
        passing_out(st, t, fol, pre, hb, ev);
    }
}

/// Record a passing out: the following runner `fol` passed the preceding runner `pre`. While
/// the batted ball is in doubt the pass is held, with its time, and the passer leaves the play
/// at once; it is judged when the ball is ruled (`judge_pending_passes`).
fn passing_out(st: &mut RulesState, t: f64, fol: usize, pre: usize, base: Base, ev: &mut Vec<Event>) {
    let PlayState::Live(lp) = &mut st.play else { return };
    let (f, p) = (lp.runners[fol].runner, lp.runners[pre].runner);
    if !passing_judged(lp) {
        let r = &mut lp.runners[fol];
        r.out = true;
        r.on_base = None;
        lp.pending_passes.push(PendingPass { t, runner: f, passed: p, base });
        return;
    }
    ev.push(Event::RunnerPassed { runner: f, passed: p });
    record_out(st, t, f, base, OutKind::Tag, ev);
}

/// The batted ball is now fair or caught: every pass held while it was in doubt stands, each
/// recorded at its own time and in order, until none remain or the inning ends (rules-spec
/// §5.5, §6.4).
fn judge_pending_passes(st: &mut RulesState, ev: &mut Vec<Event>) {
    let PlayState::Live(lp) = &mut st.play else { return };
    let passes = core::mem::take(&mut lp.pending_passes);
    for pp in passes {
        if !matches!(st.play, PlayState::Live(_)) {
            return;
        }
        ev.push(Event::RunnerPassed { runner: pp.runner, passed: pp.passed });
        retire(st, pp.t, pp.runner, pp.base, OutKind::Tag, ev);
    }
}

fn step_input(st: &mut RulesState, input: &Input) -> Vec<Event> {
    let mut ev = Vec::new();
    if st.status == Status::Final {
        if !matches!(input, Input::PlayEndCheck { .. } | Input::PlayTimeout { .. }) {
            ev.push(Event::RulesWarning { code: "game_over" });
        }
        return ev;
    }
    // Facts within a live play must not go backward in time (rules-spec §1.2).
    if let (PlayState::Live(lp), Some(t)) = (&mut st.play, fact_time(input)) {
        if t + 1e-9 < lp.last_t {
            ev.push(Event::RulesWarning { code: "time_reversed" });
        }
        lp.last_t = lp.last_t.max(t);
    }
    // While a dead-ball award trot is open, only runner touches/exits, play-end settlement, and
    // timeout are acted on; ball facts, tags, and holding-ball touches are ignored (OBR
    // 5.06(b)(4); passing stays active per OBR 5.09(b)(9)).
    if matches!(&st.play, PlayState::Live(lp) if lp.award.is_some()) {
        match *input {
            Input::BaseTouched {
                t,
                agent,
                base,
                holding_ball: false,
            } => {
                base_touched(st, t, agent, base, false, &mut ev);
            }
            Input::BaseLeft { t, agent, base } => {
                if let PlayState::Live(lp) = &mut st.play
                    && let Some(r) = lp.runners.iter_mut().find(|r| r.runner == agent && !r.out)
                {
                    if r.on_base == Some(base) {
                        r.on_base = None;
                    }
                    if base == r.start_base && r.left_start_at.is_none() {
                        r.left_start_at = Some(t);
                    }
                }
            }
            Input::PlayEndCheck { .. } => end_play(st, &mut ev),
            Input::PlayTimeout { .. } => {
                ev.push(Event::RulesWarning {
                    code: "play_timeout",
                });
                end_play(st, &mut ev);
            }
            Input::PitchDelivered { .. } => {
                ev.push(Event::RulesWarning {
                    code: "pitch_while_live",
                });
            }
            Input::StartGame => {
                ev.push(Event::RulesWarning {
                    code: "already_started",
                });
            }
            _ => {}
        }
        return ev;
    }
    match *input {
        Input::StartGame => {
            if st.status != Status::Pregame {
                ev.push(Event::RulesWarning { code: "already_started" });
                return ev;
            }
            st.status = Status::InProgress;
            ev.push(Event::GameStarted);
            start_half(st, &mut ev);
        }
        Input::PitchDelivered { .. } => {
            if st.play != PlayState::Dead || st.status != Status::InProgress {
                ev.push(Event::RulesWarning { code: "pitch_while_live" });
                return ev;
            }
            st.play = PlayState::Pitch(PitchState::default());
        }
        Input::PitchCrossed { in_zone, bounced, .. } => {
            if let PlayState::Pitch(p) = &mut st.play {
                p.in_zone = Some(in_zone);
                p.bounced = bounced;
            }
        }
        Input::BuntOffered { .. } => {
            if let PlayState::Pitch(p) = &mut st.play {
                p.bunt = true;
            }
        }
        Input::SwingMeasured { swung, .. } => {
            let PlayState::Pitch(mut p) = st.play else { return ev };
            if p.contact {
                return ev;
            }
            p.swung = Some(swung);
            judge_pitch(st, p, &mut ev);
        }
        Input::BallTouched { what: Touch::Batter, .. } => {
            let PlayState::Pitch(mut p) = st.play else { return ev };
            if p.contact {
                return ev;
            }
            p.hit_body = true;
            if p.swung.is_some() {
                judge_pitch(st, p, &mut ev);
            } else {
                // Wait for the swing measurement: a swing beats an HBP award (§4.4).
                st.play = PlayState::Pitch(p);
            }
        }
        Input::BatContact { .. } => {
            let PlayState::Pitch(p) = st.play else {
                return ev;
            };
            st.play = PlayState::Live(LivePlay {
                bunt: p.bunt,
                ..new_live_play(st)
            });
        }
        Input::InfieldFlyJudged { t } => infield_fly_judged(st, t, &mut ev),
        Input::BallTouched { t, what } => live_touch(st, t, what, &mut ev),
        Input::BallPassedBase { fair, .. } => {
            if let PlayState::Live(lp) = &mut st.play {
                if lp.fair == FairFoul::Pending {
                    let fair = lp.touched_fair.unwrap_or(fair);
                    decide(st, fair, &mut ev);
                }
            }
        }
        Input::BallSettled { x, y, .. } => {
            if let PlayState::Live(lp) = &st.play {
                if lp.fair == FairFoul::Pending {
                    let fair = lp.touched_fair.unwrap_or_else(|| fair_ground(x, y));
                    decide(st, fair, &mut ev);
                }
            }
        }
        Input::GloveSecured { t, fielder, x, y } => glove(st, t, fielder, x, y, &mut ev),
        Input::BallReleasedFromGlove { t, kind, infielder, .. } => {
            // Record the runners' legal bases when the throw leaves for any subsequent
            // out-of-play award (rules-spec §7.2).
            if let (ReleaseKind::Throw, PlayState::Live(lp)) = (kind, &mut st.play) {
                // Each runner's base at the release, as the rules hold it: one who owes a retouch
                // after a catch holds his own base until he has retouched it (rules-spec §5.3);
                // one who has legally touched home has scored; anyone else is at the base he
                // last touched, including on the way back.
                let legal = |r: &RunnerState| if r.retouch_required && !r.retouched { r.start_base } else if r.scored_at.is_some() { 4 } else { r.at };
                let advanced = lp.runners.iter().filter(|r| !r.out).all(|r| legal(r) > r.start_base);
                let first_play = lp.throws == 0 && lp.outs.is_empty() && !lp.tried;
                let from_pitch = infielder && first_play && !advanced;
                // From the time of the pitch a runner counts from his base then, but a run
                // already legally scored stands.
                let from = lp.runners.iter().map(|r| (r.runner, if from_pitch && legal(r) < 4 { r.start_base } else { legal(r) })).collect();
                lp.throws = lp.throws.saturating_add(1);
                lp.throw = Some(ThrowAward { t, from_pitch, from });
            }
        }
        Input::BaseTouched {
            agent,
            base,
            holding_ball,
            ..
        } if matches!(st.play, PlayState::Steal(_)) => {
            steal_touch(st, agent, base, holding_ball, &mut ev)
        }
        Input::TagContact { runner, holding_ball: true, .. } if matches!(st.play, PlayState::Steal(_)) => steal_tag(st, runner, &mut ev),
        Input::PlayEndCheck { .. } if matches!(st.play, PlayState::Steal(_)) => {
            // Anyone still running is taken to have gone back to the base he left; an unresolved
            // uncaught third strike batter is out at first.
            let batter = if let PlayState::Steal(sp) = &mut st.play {
                sp.runners = [None; 3];
                sp.batter_runner.take()
            } else {
                None
            };
            if let Some(b) = batter {
                st.outs += 1;
                ev.push(Event::RunnerOut {
                    runner: b,
                    base: 1,
                    kind: OutKind::Strikeout,
                });
            }
            steal_settle(st, &mut ev);
        }
        Input::BaseTouched { t, agent, base, holding_ball } => base_touched(st, t, agent, base, holding_ball, &mut ev),
        Input::BaseLeft { agent, base, .. } if matches!(st.play, PlayState::Pitch(_)) => {
            // A runner leaving his base for the next one with the pitch: a steal attempt, or
            // going with the pitch (rules-spec §8).
            if let PlayState::Pitch(p) = &mut st.play {
                if (1..=3).contains(&base) && st.bases[base as usize - 1] == Some(agent) {
                    p.left[base as usize - 1] = true;
                    p.on_loose[base as usize - 1] = p.loose.is_some();
                }
            }
        }
        Input::PitchGotAway { kind, .. } => {
            if let PlayState::Pitch(p) = &mut st.play {
                p.loose = Some(kind);
            }
        }
        Input::BaseLeft { t, agent, base } => {
            if let PlayState::Live(lp) = &mut st.play {
                let sampled = lp.sampled;
                if let Some(r) = lp.runners.iter_mut().find(|r| r.runner == agent && !r.out) {
                    if r.on_base == Some(base) {
                        r.on_base = None;
                    }
                    // The batter-runner leaving first after his first touch of it: with samples in
                    // the play he is protected from now until a sample shows an attempt toward
                    // second, so a tag before his next sample is judged like one after it
                    // (rules-spec §5.5; OBR 5.09(b)(4) exception).
                    if sampled && base == 1 && r.start_base == 0 && r.at == 1 && r.last_base == 1 && r.overrun == Overrun::NotSeen {
                        r.overrun = Overrun::Protected;
                    }
                    if base == r.start_base && r.left_start_at.is_none() {
                        r.left_start_at = Some(t);
                    }
                }
            }
        }
        Input::TagContact { t, runner, holding_ball, .. } => {
            if !holding_ball {
                return ev;
            }
            let PlayState::Live(lp) = &st.play else { return ev };
            let Some(r) = lp.runners.iter().find(|r| r.runner == runner && !r.out) else { return ev };
            // A runner who owes a retouch is liable to the appeal even while on another base
            // (rules-spec §5.6).
            if lp.caught && r.retouch_required && !r.retouched {
                let b = r.start_base;
                record_out(st, t, runner, b, OutKind::Appeal, &mut ev);
                return ev;
            }
            // A runner who missed a base is liable to appeal when tagged on another base or after
            // touching home (rules-spec §5.6; OBR 5.09(c)(2)). Off-base tags stay `OutKind::Tag`.
            if (lp.caught || lp.fair == FairFoul::Fair)
                && (r.on_base.is_some() || r.scored_at.is_some())
                && let Some(missed) = first_missed_base(r)
            {
                record_out(st, t, runner, missed, OutKind::Appeal, &mut ev);
                return ev;
            }
            if r.scored_at.is_some() {
                return ev;
            }
            if let Some(b) = r.on_base {
                // A runner still forced onward has lost his right to the base he stands on,
                // alone on it or not: a tag retires him by force (rules-spec §5.4, §5.5; OBR
                // 5.09(b)(6)).
                if r.forced_to == Some(b + 1) {
                    record_out(st, t, runner, b + 1, OutKind::Force, &mut ev);
                    return ev;
                }
                // Two runners touching one base (rules-spec §5.5; OBR 5.06(a)(2), 5.06(b)(2)):
                // the preceding runner is entitled to it unless the following runner is forced
                // there (and then the preceding one was retired by force just above); the other
                // one is out when tagged.
                let Some(o) = lp.runners.iter().find(|o| o.runner != runner && !o.out && o.scored_at.is_none() && o.on_base == Some(b)) else {
                    // Safe on his base: a try for an out all the same.
                    if let PlayState::Live(lp) = &mut st.play {
                        lp.tried = true;
                    }
                    return ev;
                };
                let (pre, fol) = if r.start_base > o.start_base { (r, o) } else { (o, r) };
                let entitled = if fol.forced_to == Some(b) { fol.runner } else { pre.runner };
                if entitled != runner {
                    record_out(st, t, runner, b, OutKind::Tag, &mut ev);
                }
                return ev;
            }
            if r.overrun == Overrun::Protected {
                // Overran first and is coming straight back (OBR 5.09(b)(4) exception).
                return ev;
            }
            // The base the play is made at: the one he is heading for. Samples tell a runner
            // going back (his path progress falling) from one going on; with none he is going on.
            let going_back = r.at >= 1 && matches!((r.sample_prev, r.sample), (Some((_, a)), Some((_, b))) if b < a - 1e-9);
            // Back past a base he had touched, he is on the leg before it: caught there on his way
            // forward again, he is out at that base and not at the next one.
            let behind = r.sample.filter(|&(_, s)| s < r.at as f64 - 0.02).map_or(r.at, |(_, s)| s.floor() as Base);
            let base = if going_back { behind } else { behind + 1 };
            // A tag on a runner still forced to that base is a force out for run counting
            // (rules-spec §5.4, §6.4).
            let kind = if r.forced_to == Some(base) && r.at < base { OutKind::Force } else { OutKind::Tag };
            record_out(st, t, runner, base, kind, &mut ev);
        }
        Input::PlayEndCheck { .. } => end_play(st, &mut ev),
        Input::PlayTimeout { t } => play_timeout(st, t, &mut ev),
    }
    // A winning run that touched home while the ball could still be caught or go foul was
    // held back by `try_walk_off`; once the ball is down fair (or caught), judge it again.
    if matches!(input, Input::BallTouched { .. } | Input::BallPassedBase { .. } | Input::BallSettled { .. } | Input::GloveSecured { .. }) {
        try_walk_off(st, &mut ev);
    }
    ev
}

/// OBR 5.09(b)(4), TAG: the glove with a secure ball must reach the runner
/// before his hand reaches the bag. A throw over does not consume a pitch.
pub fn pickoff(st: &mut RulesState, runner: AgentId, base: Base, touch: f64, tag: Option<f64>) -> Vec<Event> {
    if st.status != Status::InProgress || st.play != PlayState::Dead
        || !(1..=3).contains(&base) || st.bases[base as usize - 1] != Some(runner) {
        return vec![Event::RulesWarning { code: "invalid_pickoff" }];
    }
    let fielding = 1 - st.half.batting();
    let out = tag.is_some_and(|t| t < touch);
    let mut ev = vec![Event::Pickoff { runner, base, out }];
    if out {
        st.bases[base as usize - 1] = None;
        st.outs += 1;
        ev.push(Event::RunnerOut { runner, base, kind: OutKind::Tag });
        if st.outs == 3 { end_half(st, None, &mut ev); }
    }
    if let Some(l) = st.lineups.as_mut() { l.observe(fielding, false, &ev); }
    ev
}

/// The defense's manager signals an intentional walk: the batter takes first with no pitch
/// thrown and forced runners move up (OBR 5.05(b)(1), rules-spec §4.4). It ends the plate
/// appearance at any count, so it counts for the three-batter minimum.
pub fn intentional_walk(st: &mut RulesState) -> Vec<Event> {
    if st.status != Status::InProgress || st.play != PlayState::Dead {
        return vec![Event::RulesWarning {
            code: "invalid_intentional_walk",
        }];
    }
    let fielding = 1 - st.half.batting();
    let mut ev = Vec::new();
    award_first(st, AdvanceCause::Walk, &mut ev);
    end_pa(st, PaResult::IntentionalWalk, &mut ev);
    if let Some(l) = st.lineups.as_mut() {
        // No pitch, but the pitcher faced a batter: a new inning's obligation starts here too.
        l.observe(fielding, true, &ev);
    }
    ev
}

/// A throw directly out of the park with no batted ball. From the
/// rubber, one base (OBR 5.06(b)(4)(H)). From the catcher, two at
/// release (G). The attempted base is a steal, the extra an error
/// (OBR 9.07(b), 9.12(a)(6),(b),(d)(1)). No runner has arrived at
/// his target at release on these plays.
pub fn running_overthrow(st: &mut RulesState) -> Vec<Event> {
    after_wild_throw(st, None)
}

/// A throw with no batted ball gets away from the base but stays in play: `moves` are the
/// runners who go on because of it, with the base each one reaches. A steal under way is
/// complete, and each extra base is an error (OBR 9.07(b), 9.12(a)(6), (d)(1)).
pub fn loose_throw(st: &mut RulesState, moves: &[(AgentId, Base)]) -> Vec<Event> {
    after_wild_throw(st, Some(moves))
}

fn after_wild_throw(st: &mut RulesState, moves: Option<&[(AgentId, Base)]>) -> Vec<Event> {
    let mut ev = Vec::new();
    if st.status != Status::InProgress { return ev; }
    let attempt = match st.play {
        // The race to first on an uncaught third strike is settled on its own.
        PlayState::Steal(sp) if moves.is_none() || sp.batter_runner.is_none() => Some(sp),
        PlayState::Dead => None,
        _ => return vec![Event::RulesWarning { code: "unexpected_overthrow" }],
    };
    let fielding = 1 - st.half.batting();
    if moves.is_none() {
        ev.push(Event::BallDead {
            reason: DeadBall::OutOfPlay,
        });
    }
    let pending_runs = attempt.map(|sp| sp.runs_pending).unwrap_or_default();
    let uncaught_batter = attempt.and_then(|sp| sp.batter_runner);
    for i in (0..3).rev() {
        let Some(runner) = st.bases[i].take() else { continue };
        let mut from = i as Base + 1;
        // On ball four first has been awarded, but the batter is still
        // on his way there when the catcher releases (5.06(b)(4)(G)).
        let stealing = attempt.is_some_and(|sp| sp.runners[i] == Some(runner));
        let to = match (moves, attempt) {
            (Some(moves), _) => moves
                .iter()
                .find(|m| m.0 == runner)
                .map_or(from + stealing as Base, |m| m.1.min(4)),
            (None, Some(sp)) if sp.pa_over && uncaught_batter.is_none() && runner == st.batter => 2,
            (None, Some(_)) => (from + 2).min(4),
            (None, None) => from + 1,
        };
        if stealing {
            let cause = attempt.map_or(AdvanceCause::Steal, |sp| {
                StealPlay {
                    fielders_choice: false,
                    ..sp
                }
                .cause(i)
            });
            ev.push(Event::RunnerAdvanced {
                runner,
                from,
                to: from + 1,
                cause,
            });
            from += 1;
        }
        if to > from {
            ev.push(Event::RunnerAdvanced { runner, from, to, cause: AdvanceCause::Error });
        }
        if to == 4 { score_run(st, runner, &mut ev); }
        else { st.bases[to as usize - 1] = Some(runner); }
    }
    if let Some(batter) = uncaught_batter {
        ev.push(Event::RunnerAdvanced {
            runner: batter,
            from: 0,
            to: 1,
            cause: AdvanceCause::OnPlay,
        });
        ev.push(Event::RunnerAdvanced {
            runner: batter,
            from: 1,
            to: 2,
            cause: AdvanceCause::Error,
        });
        st.bases[1] = Some(batter);
    }
    // A run that waited for the out at first is the man from third's.
    let cause = attempt.map_or(AdvanceCause::Steal, |sp| sp.cause(2));
    for runner in pending_runs.into_iter().flatten() {
        ev.push(Event::RunnerAdvanced {
            runner,
            from: 3,
            to: 4,
            cause,
        });
        score_run(st, runner, &mut ev);
    }
    st.play = PlayState::Dead;
    if st.walk_off { finish(st, true, &mut ev); }
    else if attempt.is_some_and(|sp| sp.pa_over) { start_pa(st, &mut ev); }
    if let Some(l) = st.lineups.as_mut() { l.observe(fielding, false, &ev); }
    ev
}

/// Judge a pitch that was not put in play (rules-spec §4.4).
fn judge_pitch(st: &mut RulesState, p: PitchState, ev: &mut Vec<Event>) {
    st.play = PlayState::Dead;
    let swung = p.swung == Some(true);
    let miss = if p.bunt {
        PitchCall::MissedBunt
    } else {
        PitchCall::SwingingStrike
    };
    let call = if p.hit_body {
        if swung {
            miss
        } else if p.in_zone == Some(true) {
            PitchCall::CalledStrike
        } else {
            PitchCall::HitByPitch
        }
    } else if swung {
        miss
    } else if p.in_zone == Some(true) && !p.bounced {
        PitchCall::CalledStrike
    } else {
        PitchCall::Ball
    };
    // Runners who left with the pitch keep running unless the ball is dead (a foul: back to
    // their bases, rules-spec §7.3) or the call awards them the base (ball four or a hit batter
    // forcing them on): the ball is live in the catcher's hands (§8).
    let award = call == PitchCall::HitByPitch || (call == PitchCall::Ball && st.balls >= 3);
    let mut sp = StealPlay {
        loose: p.loose,
        on_loose: p.on_loose,
        ..Default::default()
    };
    for i in 0..3 {
        let forced = st.bases[..=i].iter().all(|b| b.is_some());
        if p.left[i] && !p.hit_body && call != PitchCall::Foul && !(award && forced) {
            sp.runners[i] = st.bases[i];
        }
    }
    let uncaught_third = !p.hit_body
        && (p.bounced || p.loose.is_some())
        && matches!(
            call,
            PitchCall::SwingingStrike | PitchCall::MissedBunt | PitchCall::CalledStrike
        )
        && st.strikes == 2
        && (st.bases[0].is_none() || st.outs >= 2);
    if uncaught_third {
        sp.batter_runner = Some(st.batter);
        sp.pa_over = true;
        st.play = PlayState::Steal(sp);
        st.strikes += 1;
        ev.push(Event::PitchResult {
            call,
            balls: st.balls,
            strikes: st.strikes,
        });
        let side = st.half.batting();
        ev.push(Event::PlateAppearanceEnded {
            batter: st.batter,
            result: PaResult::Strikeout,
        });
        st.next_up[side] = (st.next_up[side] + 1) % 9;
        st.balls = 0;
        st.strikes = 0;
        return;
    }
    if sp.runners.iter().any(|r| r.is_some()) {
        st.play = PlayState::Steal(sp);
    }
    apply_call(st, call, ev);
}

/// A runner or fielder touching a base during a steal or uncaught third strike (rules-spec §4.4, §8).
fn steal_touch(
    st: &mut RulesState,
    agent: AgentId,
    base: Base,
    holding_ball: bool,
    ev: &mut Vec<Event>,
) {
    let PlayState::Steal(sp) = &mut st.play else {
        return;
    };
    if holding_ball {
        if base != 1 {
            return;
        }
        if let Some(batter) = sp.batter_runner.take() {
            st.outs += 1;
            ev.push(Event::RunnerOut {
                runner: batter,
                base: 1,
                kind: OutKind::Strikeout,
            });
            steal_settle(st, ev);
        }
        return;
    }
    if base == 1 && sp.batter_runner == Some(agent) {
        sp.batter_runner = None;
        let cause = sp.batter_cause();
        let forced1 = st.bases[0].is_some();
        let forced2 = forced1 && st.bases[1].is_some();
        let forced3 = forced2 && st.bases[2].is_some();
        let mut forced_score = None;
        if forced3 {
            let r = st.bases[2].take().unwrap();
            sp.runners[2] = None;
            ev.push(Event::RunnerAdvanced {
                runner: r,
                from: 3,
                to: 4,
                cause,
            });
            forced_score = Some(r);
        }
        if forced2 {
            let r = st.bases[1].take().unwrap();
            sp.runners[1] = None;
            st.bases[2] = Some(r);
            ev.push(Event::RunnerAdvanced {
                runner: r,
                from: 2,
                to: 3,
                cause,
            });
        }
        if forced1 {
            let r = st.bases[0].take().unwrap();
            sp.runners[0] = None;
            st.bases[1] = Some(r);
            ev.push(Event::RunnerAdvanced {
                runner: r,
                from: 1,
                to: 2,
                cause,
            });
        }
        st.bases[0] = Some(agent);
        ev.push(Event::RunnerAdvanced {
            runner: agent,
            from: 0,
            to: 1,
            cause,
        });
        if let Some(r) = forced_score {
            score_run(st, r, ev);
        }
        steal_settle(st, ev);
        return;
    }
    let Some(i) = sp.runners.iter().position(|r| *r == Some(agent)) else { return };
    let from = i as Base + 1;
    if base == from {
        sp.runners[i] = None;
    } else if base == from + 1 && (base == 4 || st.bases[base as usize - 1].is_none() || st.bases[base as usize - 1] == sp.runners.get(base as usize - 1).copied().flatten()) {
        // The base ahead is open (or its runner is stealing too and has not yet arrived; the
        // orchestrator sends the lead runner's touch first).
        sp.runners[i] = None;
        st.bases[i] = None;
        let cause = sp.cause(i);
        if base == 4 && sp.batter_runner.is_some() {
            if let Some(slot) = sp.runs_pending.iter_mut().find(|s| s.is_none()) {
                *slot = Some(agent);
            }
        } else {
            ev.push(Event::RunnerAdvanced {
                runner: agent,
                from,
                to: base,
                cause,
            });
            if base == 4 {
                score_run(st, agent, ev);
            } else {
                st.bases[base as usize - 1] = Some(agent);
            }
        }
    } else {
        return;
    }
    steal_settle(st, ev);
}

/// A stealing runner or uncaught third strike batter tagged off his base (rules-spec §4.4, §8).
fn steal_tag(st: &mut RulesState, runner: AgentId, ev: &mut Vec<Event>) {
    let PlayState::Steal(sp) = &mut st.play else { return };
    if sp.batter_runner == Some(runner) {
        sp.batter_runner = None;
        st.outs += 1;
        ev.push(Event::RunnerOut {
            runner,
            base: 1,
            kind: OutKind::Strikeout,
        });
        steal_settle(st, ev);
        return;
    }
    let Some(i) = sp.runners.iter().position(|r| *r == Some(runner)) else { return };
    sp.runners[i] = None;
    // The lead runner's contest is settled first. OBR 9.07(d).
    sp.fielders_choice = true;
    st.bases[i] = None;
    st.outs += 1;
    ev.push(Event::RunnerOut { runner, base: i as Base + 2, kind: OutKind::Tag });
    steal_settle(st, ev);
}

/// After each steal or uncaught third strike fact: once no runner is still running, or the
/// inning is over, the ball is dead and the game goes on.
fn steal_settle(st: &mut RulesState, ev: &mut Vec<Event>) {
    let PlayState::Steal(sp) = st.play else { return };
    if sp.batter_runner.is_none() && st.outs < 3 && sp.runs_pending.iter().any(|r| r.is_some()) {
        let cause = sp.cause(2);
        let pending = if let PlayState::Steal(active) = &mut st.play {
            std::mem::take(&mut active.runs_pending)
        } else {
            [None; 3]
        };
        for runner in pending.into_iter().flatten() {
            ev.push(Event::RunnerAdvanced {
                runner,
                from: 3,
                to: 4,
                cause,
            });
            score_run(st, runner, ev);
        }
    }
    let PlayState::Steal(sp) = st.play else {
        return;
    };
    if st.outs < 3 && (sp.batter_runner.is_some() || sp.runners.iter().any(|r| r.is_some())) {
        return;
    }
    st.play = PlayState::Dead;
    if st.walk_off {
        finish(st, true, ev);
    } else if st.outs >= 3 {
        let lob = st.bases.iter().filter(|b| b.is_some()).count() as u8
            + sp.runs_pending.iter().filter(|r| r.is_some()).count() as u8;
        end_half(st, Some(lob), ev);
    } else if sp.pa_over {
        start_pa(st, ev);
    }
}

fn start_half(st: &mut RulesState, ev: &mut Vec<Event>) {
    st.outs = 0;
    st.bases = [None; 3];
    st.runs_by_inning[st.half.batting()].push(0);
    if st.inning == RulesState::LIVENESS_INNING && st.half == Half::Top {
        ev.push(Event::RulesWarning { code: "liveness_inning_30" });
    }
    ev.push(Event::HalfInningStarted { inning: st.inning, half: st.half });
    start_pa(st, ev);
}

fn start_pa(st: &mut RulesState, ev: &mut Vec<Event>) {
    let side = st.half.batting();
    st.batter = st.lineup[side][st.next_up[side]];
    st.balls = 0;
    st.strikes = 0;
    ev.push(Event::PlateAppearanceStarted { batter: st.batter });
}

/// Complete a plate appearance; then the game ends (walk-off), the half ends, or the next
/// batter comes up — exactly one of these.
fn end_pa(st: &mut RulesState, result: PaResult, ev: &mut Vec<Event>) {
    end_pa_lob(st, result, None, ev);
}

/// `end_pa`, with the left-on-base count of a third out made during a live play (counted from
/// runner identities, since two runners can share a base: rules-spec §6.4). `None` counts the
/// occupied bases.
fn end_pa_lob(st: &mut RulesState, result: PaResult, lob: Option<u8>, ev: &mut Vec<Event>) {
    ev.push(Event::PlateAppearanceEnded { batter: st.batter, result });
    let side = st.half.batting();
    st.next_up[side] = (st.next_up[side] + 1) % 9;
    st.balls = 0;
    st.strikes = 0;
    // Runners still stealing on the pitch that ended it: the ball is live, and what follows
    // waits for them (`steal_settle`), unless the game or the inning is over already.
    if let PlayState::Steal(sp) = &mut st.play {
        if !st.walk_off && st.outs < 3 {
            sp.pa_over = true;
            return;
        }
        st.play = PlayState::Dead;
    }
    if st.walk_off {
        finish(st, true, ev);
    } else if st.outs >= 3 {
        end_half(st, lob, ev);
    } else {
        start_pa(st, ev);
    }
}

fn end_half(st: &mut RulesState, lob: Option<u8>, ev: &mut Vec<Event>) {
    let side = st.half.batting();
    let runs = *st.runs_by_inning[side].last().unwrap_or(&0);
    let lob = lob.unwrap_or_else(|| st.bases.iter().filter(|b| b.is_some()).count() as u8);
    ev.push(Event::HalfInningEnded { runs, left_on_base: lob });
    st.bases = [None; 3];
    let [away, home] = st.score();
    let last = st.inning >= st.options.innings;
    let over = match st.half {
        Half::Top => last && home > away,
        Half::Bottom => last && home != away,
    };
    if over {
        finish(st, false, ev);
        return;
    }
    match st.half {
        Half::Top => st.half = Half::Bottom,
        Half::Bottom => {
            st.half = Half::Top;
            st.inning = st.inning.saturating_add(1);
        }
    }
    start_half(st, ev);
}

fn finish(st: &mut RulesState, walk_off: bool, ev: &mut Vec<Event>) {
    st.status = Status::Final;
    st.play = PlayState::Dead;
    let [away, home] = st.score();
    ev.push(Event::GameEnded { away, home, innings: st.inning, walk_off });
}

/// Count a run now. In the bottom of the last inning or later, the run that gives the home
/// team the lead sets `walk_off`; later runs on the play do not count (rules-spec §4.1),
/// except on a home run (handled by its caller).
fn score_run(st: &mut RulesState, runner: AgentId, ev: &mut Vec<Event>) {
    if st.walk_off {
        return;
    }
    let side = st.half.batting();
    let cell = st.runs_by_inning[side].last_mut().unwrap();
    *cell = cell.saturating_add(1);
    ev.push(Event::RunScored { runner });
    let [away, home] = st.score();
    if st.half == Half::Bottom && st.inning >= st.options.innings && home > away {
        st.walk_off = true;
    }
}

/// Pitch result and count transition (rules-spec §4.4).
fn apply_call(st: &mut RulesState, call: PitchCall, ev: &mut Vec<Event>) {
    match call {
        PitchCall::Ball => st.balls += 1,
        PitchCall::CalledStrike
        | PitchCall::SwingingStrike
        | PitchCall::MissedBunt
        | PitchCall::FoulBunt => st.strikes += 1,
        PitchCall::Foul => {
            if st.strikes < 2 {
                st.strikes += 1
            }
        }
        PitchCall::InPlay | PitchCall::HitByPitch => {}
    }
    ev.push(Event::PitchResult { call, balls: st.balls, strikes: st.strikes });
    if call == PitchCall::HitByPitch {
        award_first(st, AdvanceCause::HitByPitch, ev);
        end_pa(st, PaResult::HitByPitch, ev);
    } else if st.balls >= 4 {
        award_first(st, AdvanceCause::Walk, ev);
        end_pa(st, PaResult::Walk, ev);
    } else if st.strikes >= 3 {
        // A third strike ends the plate appearance with a strikeout.
        st.outs += 1;
        ev.push(Event::RunnerOut { runner: st.batter, base: 0, kind: OutKind::Strikeout });
        end_pa(st, PaResult::Strikeout, ev);
    }
}

/// Batter to first; runners advance one base only if forced (rules-spec §7.1). The award is
/// completed in full before any walk-off ends the game.
fn award_first(st: &mut RulesState, cause: AdvanceCause, ev: &mut Vec<Event>) {
    let forced1 = st.bases[0].is_some();
    let forced2 = forced1 && st.bases[1].is_some();
    let forced3 = forced2 && st.bases[2].is_some();
    if forced3 {
        let r = st.bases[2].take().unwrap();
        ev.push(Event::RunnerAdvanced { runner: r, from: 3, to: 4, cause });
        score_run(st, r, ev);
    }
    if forced2 {
        let r = st.bases[1].take().unwrap();
        ev.push(Event::RunnerAdvanced { runner: r, from: 2, to: 3, cause });
        st.bases[2] = Some(r);
    }
    if forced1 {
        let r = st.bases[0].take().unwrap();
        ev.push(Event::RunnerAdvanced { runner: r, from: 1, to: 2, cause });
        st.bases[1] = Some(r);
    }
    ev.push(Event::RunnerAdvanced { runner: st.batter, from: 0, to: 1, cause });
    st.bases[0] = Some(st.batter);
}

fn new_live_play(st: &RulesState) -> LivePlay {
    let mut runners = vec![RunnerState {
        runner: st.batter,
        start_base: 0,
        last_base: 0,
        at: 0,
        on_base: None,
        forced_to: Some(1),
        forced_at_start: true,
        missed_bases: 0,
        retouch_required: false,
        early_leave: EarlyLeave::None,
        left_start_at: None,
        retouched: false,
        out: false,
        scored_at: None,
        overrun: Overrun::NotSeen,
        sample: None,
        sample_prev: None,
    }];
    let occ = st.bases.map(|b| b.is_some());
    for (i, r) in st.bases.iter().enumerate() {
        if let Some(r) = r {
            let base = (i + 1) as Base;
            // Forced iff every base behind it is occupied (rules-spec §5.4).
            let forced = occ[..i].iter().all(|&o| o);
            runners.push(RunnerState {
                runner: *r,
                start_base: base,
                last_base: base,
                at: base,
                on_base: Some(base),
                forced_to: forced.then_some(base + 1),
                forced_at_start: forced,
                missed_bases: 0,
                retouch_required: false,
                early_leave: EarlyLeave::None,
                left_start_at: None,
                retouched: false,
                out: false,
                scored_at: None,
                overrun: Overrun::NotSeen,
                sample: None,
        sample_prev: None,
            });
        }
    }
    LivePlay {
        bunt: false,
        fair: FairFoul::Pending,
        grounded: false,
        first_touch: None,
        touched_fair: None,
        touched_short: false,
        caught: false,
        infield_fly: None,
        runners,
        outs: Vec::new(),
        runs_pending: Vec::new(),
        last_t: 0.0,
        pending_passes: Vec::new(),
        sampled: false,
        throws: 0,
        tried: false,
        throw: None,
        award: None,
    }
}

/// Decide fair/foul for a pending batted ball (rules-spec §5.2).
fn decide(st: &mut RulesState, fair: bool, ev: &mut Vec<Event>) {
    let PlayState::Live(lp) = &mut st.play else { return };
    if lp.fair != FairFoul::Pending {
        return;
    }
    ev.push(Event::FairFoulDecided { fair });
    if fair {
        lp.fair = FairFoul::Fair;
        apply_call(st, PitchCall::InPlay, ev);
        infield_fly_out(st, ev);
        judge_pending_passes(st, ev);
    } else {
        lp.fair = FairFoul::Foul;
        if lp.caught {
            // A caught foul fly: the batter is already out; the play continues for tag-ups.
            return;
        }
        // Uncaught foul: dead ball, runners return (rules-spec §7.4).
        let call = if lp.bunt {
            PitchCall::FoulBunt
        } else {
            PitchCall::Foul
        };
        st.play = PlayState::Dead;
        apply_call(st, call, ev);
    }
}

/// Whether the bases and the outs can make a fly an infield fly (OBR Definitions): runners on
/// first and second, or the bases full, and fewer than two out.
pub fn infield_fly_situation(st: &RulesState) -> bool {
    st.outs < 2 && st.bases[0].is_some() && st.bases[1].is_some()
}

/// An umpire's judgment that an infielder can catch this fly with ordinary effort.
fn infield_fly_judged(st: &mut RulesState, t: f64, ev: &mut Vec<Event>) {
    let situation = infield_fly_situation(st);
    let PlayState::Live(lp) = &mut st.play else {
        return;
    };
    if situation
        && !lp.bunt
        && lp.fair == FairFoul::Pending
        && !lp.grounded
        && lp.infield_fly.is_none()
    {
        lp.infield_fly = Some(t);
        ev.push(Event::InfieldFly { t });
    }
}

/// On a fair infield fly the batter was out from the call, caught or not, so a pass of his since
/// then is no ruling (rules-spec §5.9).
fn drop_passes_after_call(lp: &mut LivePlay, batter: AgentId) {
    if let (FairFoul::Fair, Some(called)) = (lp.fair, lp.infield_fly) {
        let held = lp.pending_passes.len();
        lp.pending_passes
            .retain(|p| p.runner != batter || p.t < called);
        if lp.pending_passes.len() < held {
            // The held pass had taken him off the play: his out is still to be recorded.
            for r in lp.runners.iter_mut().filter(|r| r.runner == batter) {
                r.out = false;
            }
        }
    }
}

/// An infield fly has come down fair and nobody caught it: the batter is out all the same, and
/// nobody is forced any more (rules-spec §5.9).
fn infield_fly_out(st: &mut RulesState, ev: &mut Vec<Event>) {
    let batter = st.batter;
    let PlayState::Live(lp) = &mut st.play else {
        return;
    };
    if lp.infield_fly.is_none() || lp.caught {
        return;
    }
    drop_passes_after_call(lp, batter);
    if lp.pending_passes.iter().any(|p| p.runner == batter) {
        // He had passed a runner before the call: that is his out.
        return;
    }
    let t = lp.last_t;
    retire(st, t, batter, 0, OutKind::InfieldFly, ev);
}

fn live_touch(st: &mut RulesState, t: f64, what: Touch, ev: &mut Vec<Event>) {
    let PlayState::Live(lp) = &mut st.play else { return };
    match what {
        Touch::Ground { x, y } => {
            lp.grounded = true;
            // (A fly a fielder touched in the air was fair or foul there, wherever it lands.)
            if let (FairFoul::Pending, Some(fair)) = (lp.fair, lp.touched_fair) {
                decide(st, fair, ev);
            } else if lp.fair == FairFoul::Pending && along_line(x, y) > BASE_DIST {
                decide(st, fair_ground(x, y), ev);
            }
        }
        Touch::Wall { x, y } => {
            lp.grounded = true;
            if lp.fair == FairFoul::Pending {
                let fair = lp.touched_fair.unwrap_or_else(|| fair_air(x, y));
                decide(st, fair, ev);
            }
        }
        Touch::Fielder { x, y, on_ground } => {
            if !lp.grounded && !lp.caught && lp.first_touch.is_none() {
                // First in-flight touch of a fly ball: runners may leave from this moment and
                // anyone already off his base must retouch if the fly is caught (OBR 5.09(b)(5)).
                lp.first_touch = Some(t);
                for r in lp.runners.iter_mut() {
                    if r.start_base > 0 && !r.out && r.on_base != Some(r.start_base) {
                        r.early_leave = EarlyLeave::OffAtFirstTouch;
                    }
                }
            }
            if lp.fair == FairFoul::Pending {
                // (A bounding ball taken between hops is in the air: any part of it over
                // fair ground makes it fair.)
                let fair = if on_ground { fair_ground(x, y) } else { fair_air(x, y) };
                if lp.grounded {
                    // A fielder touching a pending ground ball decides fair/foul there.
                    decide(st, fair, ev);
                } else if lp.touched_fair.is_none() {
                    // A fly off a glove: fair or foul by where it was touched. Nothing is
                    // called yet: it can still be caught before it comes down.
                    lp.touched_fair = Some(fair);
                    lp.touched_short = x * x + y * y < DEFLECTED_HR_MIN_M * DEFLECTED_HR_MIN_M;
                }
            }
        }
        Touch::FoulPole => {
            // The pole is fair; only a ball that has not touched anything is a home run.
            if lp.grounded {
                if lp.fair == FairFoul::Pending {
                    decide(st, true, ev);
                }
            } else if lp.touched_fair == Some(false) {
                // A fly touched over foul ground and knocked onto the pole: a foul ball.
                lp.grounded = true;
                decide(st, false, ev);
            } else if lp.touched_short {
                // Deflected onto the pole from inside 250 ft: two bases (OBR 5.05(a)(9)).
                decide(st, true, ev);
                ground_rule_double(st, ev);
            } else {
                lp.fair = FairFoul::Fair;
                home_run(st, ev);
            }
        }
        Touch::OutOfPlay { .. } if lp.throw.is_some() => throw_out_of_play(st, ev),
        // A caught fly that leaves the field without a throw (the fielder carried it out):
        // one base each (Gemini play-area review P1-4: it was ruled a home run).
        Touch::OutOfPlay { .. } if lp.caught => catch_carried_out(st, ev),
        Touch::OutOfPlay { x, y, in_flight, .. } => {
            let fair = match lp.fair {
                FairFoul::Fair => true,
                FairFoul::Foul => false,
                FairFoul::Pending => lp.touched_fair.unwrap_or_else(|| if in_flight { fair_air(x, y) } else { fair_ground(x, y) }),
            };
            if !fair {
                ev.push(Event::BallDead { reason: DeadBall::OutOfPlay });
                if lp.fair == FairFoul::Pending {
                    decide(st, false, ev);
                } else {
                    st.play = PlayState::Dead;
                }
            } else if in_flight && !lp.grounded && !lp.touched_short && ((lp.fair == FairFoul::Pending && lp.touched_fair.is_none()) || fair_air(x, y)) {
                home_run(st, ev);
            } else {
                // Includes a fair fly that a fielder deflected out over foul ground: two
                // bases (rules-spec §7.2; OBR 5.05(a)(8)).
                if lp.fair == FairFoul::Pending {
                    decide(st, true, ev);
                }
                ground_rule_double(st, ev);
            }
        }
        Touch::Batter => {}
    }
}

fn finish_or_defer_award(st: &mut RulesState, award: AwardPlay, ev: &mut Vec<Event>) {
    if st.options.defer_award_settlement {
        if let PlayState::Live(lp) = &mut st.play {
            lp.fair = FairFoul::Fair;
            for r in &mut lp.runners {
                if r.overrun == Overrun::Protected {
                    r.overrun = Overrun::Ended;
                }
            }
            lp.award = Some(award);
        }
        return;
    }
    settle_award(st, &award, ev);
}

fn settle_award(st: &mut RulesState, award: &AwardPlay, ev: &mut Vec<Event>) {
    let PlayState::Live(lp) = st.play.clone() else {
        return;
    };
    st.play = PlayState::Dead;
    st.bases = [None; 3];
    let alive = |id: AgentId| lp.runners.iter().any(|r| r.runner == id && !r.out);
    if award.kind == AwardKind::HomeRun {
        // Every runner not put out scores exactly once, including any who already touched home
        // (pending); then the batter. A home run is the exception to the walk-off "only the
        // needed runs" rule (rules-spec §4.1).
        let side = st.half.batting();
        for target in &award.targets {
            if !alive(target.runner) {
                continue;
            }
            ev.push(Event::RunnerAdvanced {
                runner: target.runner,
                from: target.from_start,
                to: 4,
                cause: AdvanceCause::Award,
            });
            let cell = st.runs_by_inning[side].last_mut().unwrap();
            *cell = cell.saturating_add(1);
            ev.push(Event::RunScored {
                runner: target.runner,
            });
        }
        let [away, home] = st.score();
        if st.half == Half::Bottom && st.inning >= st.options.innings && home > away {
            st.walk_off = true;
        }
    } else {
        for (i, target) in award.targets.iter().enumerate() {
            if !alive(target.runner) {
                continue;
            }
            // A walk-off: the game ended with the winning run; nobody behind him is awarded
            // anything more (rules-spec §4.1; the batter's credit is the scorer's, OBR 9.06(f)).
            if st.walk_off {
                forced_one_base(st, &lp, &award.targets[..i], ev);
                break;
            }
            if !target.skip_same_base || target.to != target.from_start {
                ev.push(Event::RunnerAdvanced {
                    runner: target.runner,
                    from: target.from_start,
                    to: target.to,
                    cause: target.cause,
                });
            }
            if target.to == 4 {
                score_run(st, target.runner, ev);
            } else if target.to >= 1 {
                st.bases[(target.to - 1) as usize] = Some(target.runner);
            }
        }
    }
    end_pa(st, award.kind.pa_result(), ev);
}

/// A walk-off award with the bases loaded: the batter and the runners he forces must still take
/// the next base before the game is over (rules-spec §7.2; OBR 5.08(b)). `placed` have their
/// award already: with a run needed to tie, the man from second has scored too.
fn forced_one_base(
    st: &mut RulesState,
    lp: &LivePlay,
    placed: &[AwardTarget],
    ev: &mut Vec<Event>,
) {
    let started = |b: Base| lp.runners.iter().find(|r| r.start_base == b);
    if (0..=3).any(|b| started(b).is_none()) {
        return;
    }
    for from in (0..3).rev() {
        let Some(r) = started(from).filter(|r| !r.out) else {
            continue;
        };
        if placed.iter().any(|target| target.runner == r.runner) {
            continue;
        }
        ev.push(Event::RunnerAdvanced {
            runner: r.runner,
            from,
            to: from + 1,
            cause: AdvanceCause::Award,
        });
        st.bases[from as usize] = Some(r.runner);
    }
}

fn home_run(st: &mut RulesState, ev: &mut Vec<Event>) {
    let PlayState::Live(_) = st.play else { return };
    ev.push(Event::FairFoulDecided { fair: true });
    ev.push(Event::PitchResult { call: PitchCall::InPlay, balls: st.balls, strikes: st.strikes });
    ev.push(Event::BallDead { reason: DeadBall::HomeRun });
    // Judge any pending pass made before the ball left the park (rules-spec §5.5).
    judge_pending_passes(st, ev);
    let PlayState::Live(lp) = &st.play else {
        return;
    };
    let mut order: Vec<&RunnerState> = lp.runners.iter().filter(|r| !r.out).collect();
    order.sort_by_key(|r| (r.scored_at.is_none(), core::cmp::Reverse(r.start_base)));
    let targets = order
        .into_iter()
        .map(|r| AwardTarget {
            runner: r.runner,
            from_start: r.start_base,
            to: 4,
            cause: AdvanceCause::Award,
            skip_same_base: false,
        })
        .collect();
    finish_or_defer_award(
        st,
        AwardPlay {
            kind: AwardKind::HomeRun,
            targets,
        },
        ev,
    );
}

fn ground_rule_double(st: &mut RulesState, ev: &mut Vec<Event>) {
    let PlayState::Live(lp) = &st.play else {
        return;
    };
    ev.push(Event::BallDead {
        reason: DeadBall::GroundRuleDouble,
    });
    // Two bases from the time of the pitch (rules-spec §7.2).
    let mut order: Vec<&RunnerState> = lp.runners.iter().filter(|r| !r.out).collect();
    order.sort_by_key(|r| core::cmp::Reverse(r.start_base));
    let targets = order
        .into_iter()
        .map(|r| AwardTarget {
            runner: r.runner,
            from_start: r.start_base,
            to: (r.start_base + 2).min(4),
            cause: AdvanceCause::Award,
            skip_same_base: false,
        })
        .collect();
    finish_or_defer_award(
        st,
        AwardPlay {
            kind: AwardKind::GroundRuleDouble,
            targets,
        },
        ev,
    );
}

/// Build ordered award targets for non-blocking `n`-base dead-ball awards (throw out of play,
/// catch carried out of play; rules-spec §7.2).
fn ordered_award_targets(
    lp: &LivePlay,
    bases: Base,
    from_of: impl Fn(&RunnerState) -> Base,
) -> Vec<AwardTarget> {
    let mut order: Vec<(&RunnerState, Base)> = lp
        .runners
        .iter()
        .filter(|r| !r.out)
        .map(|r| (r, from_of(r)))
        .collect();
    // Lead runner first (ties: the runner who started ahead).
    order.sort_by_key(|&(r, b)| (core::cmp::Reverse(b), core::cmp::Reverse(r.start_base)));
    let mut ahead: Option<Base> = None;
    let mut targets = Vec::with_capacity(order.len());
    for (r, from) in order {
        let mut to = (from + bases).min(4);
        if let Some(a) = ahead
            && a < 4
        {
            to = to.min(a - 1).max(from);
        }
        ahead = Some(to);
        // A runner who had legally scored before the throw/carry scored on the play.
        let cause = if from == 4 {
            AdvanceCause::OnPlay
        } else {
            AdvanceCause::Award
        };
        targets.push(AwardTarget {
            runner: r.runner,
            from_start: r.start_base,
            to,
            cause,
            skip_same_base: true,
        });
    }
    targets
}

/// A thrown ball left the playing field (rules-spec §7.2): two bases from the time of the pitch
/// or of the throw, as fixed at the release; lead runner first, and a following runner never
/// reaches the base awarded to the runner ahead of him unless that runner scores.
fn throw_out_of_play(st: &mut RulesState, ev: &mut Vec<Event>) {
    let PlayState::Live(lp) = st.play.clone() else { return };
    let Some(award) = lp.throw.clone() else { return };
    ev.push(Event::BallDead { reason: DeadBall::OutOfPlay });
    if lp.fair == FairFoul::Pending {
        // Not reachable from the sim (a throw follows a fielder securing the ball, which rules
        // on the ball); a harness that sends one gets a fair ball.
        ev.push(Event::RulesWarning { code: "throw_while_pending" });
        ev.push(Event::FairFoulDecided { fair: true });
        apply_call(st, PitchCall::InPlay, ev);
        if st.options.defer_award_settlement {
            if let PlayState::Live(live) = &mut st.play {
                live.fair = FairFoul::Fair;
            }
            judge_pending_passes(st, ev);
        }
    }
    let PlayState::Live(lp) = &st.play else {
        return;
    };
    let targets = ordered_award_targets(lp, 2, |r| {
        award
            .from
            .iter()
            .find(|(id, _)| *id == r.runner)
            .map(|&(_, b)| b)
            .unwrap_or(r.at)
    });
    finish_or_defer_award(
        st,
        AwardPlay {
            kind: AwardKind::ThrowOutOfPlay,
            targets,
        },
        ev,
    );
}

/// A caught fly, fair or foul, left the field with no throw: the fielder carried it out of
/// play. The ball is dead and each runner gets one base from the base he holds (one who owes
/// a retouch holds his own base), lead runner first, none passing the runner ahead [S: OBR
/// 5.06(b)(3)(C)]. The batter is already out.
fn catch_carried_out(st: &mut RulesState, ev: &mut Vec<Event>) {
    let PlayState::Live(lp) = &st.play else {
        return;
    };
    ev.push(Event::BallDead {
        reason: DeadBall::OutOfPlay,
    });
    let targets = ordered_award_targets(lp, 1, |r| {
        if r.retouch_required && !r.retouched {
            r.start_base
        } else if r.scored_at.is_some() {
            4
        } else {
            r.at
        }
    });
    finish_or_defer_award(
        st,
        AwardPlay {
            kind: AwardKind::CatchCarriedOut,
            targets,
        },
        ev,
    );
}

fn glove(st: &mut RulesState, t: f64, fielder: AgentId, x: f64, y: f64, ev: &mut Vec<Event>) {
    let PlayState::Live(lp) = &mut st.play else { return };
    // Secured: the ball is no longer a thrown ball (rules-spec §7.2).
    lp.throw = None;
    if !lp.grounded && !lp.caught {
        // Catch: the batter is out whether the fly is fair or foul (rules-spec §5.3).
        lp.caught = true;
        let deflected = lp.first_touch.is_some();
        if !deflected {
            lp.first_touch = Some(t);
        }
        let mut cancelled = Vec::new();
        for r in lp.runners.iter_mut() {
            r.forced_to = None;
            // Runners who left their base before the first touch must retouch it.
            if r.start_base > 0 && !r.out {
                if deflected {
                    if r.early_leave == EarlyLeave::OffAtFirstTouch {
                        r.retouch_required = true;
                    } else if r.early_leave == EarlyLeave::RetouchedBeforeCatch
                        && r.scored_at.is_some()
                    {
                        // Returned to retouch after the deflection and did not re-touch home yet:
                        // cancel the pending run just as on a post-catch retouch (rules-spec §5.3).
                        r.scored_at = None;
                        r.last_base = 3;
                        cancelled.push(r.runner);
                    }
                } else if r.on_base != Some(r.start_base) {
                    r.retouch_required = true;
                }
            }
        }
        if !cancelled.is_empty() {
            lp.runs_pending.retain(|(_, id)| !cancelled.contains(id));
        }
        ev.push(Event::Catch { fielder });
        if lp.fair == FairFoul::Pending {
            // (Off another glove first, it is fair or foul by where that glove touched it.)
            lp.fair = if lp.touched_fair.unwrap_or_else(|| fair_air(x, y)) { FairFoul::Fair } else { FairFoul::Foul };
            ev.push(Event::FairFoulDecided { fair: lp.fair == FairFoul::Fair });
            ev.push(Event::PitchResult { call: PitchCall::InPlay, balls: st.balls, strikes: st.strikes });
        }
        let b = st.batter;
        drop_passes_after_call(lp, b);
        // Passes made while the fly was in the air came first (rules-spec §5.5).
        judge_pending_passes(st, ev);
        record_out(st, t, b, 0, OutKind::FlyOut, ev);
    } else if lp.fair == FairFoul::Pending {
        // A fielder touching a pending ground ball decides fair/foul there.
        decide(st, fair_ground(x, y), ev);
    }
}

fn has_missed(r: &RunnerState, base: Base) -> bool {
    (1..=4).contains(&base) && (r.missed_bases & (1 << base)) != 0
}

fn first_missed_base(r: &RunnerState) -> Option<Base> {
    (1..=4).find(|&b| (r.missed_bases & (1 << b)) != 0)
}

fn base_touched(st: &mut RulesState, t: f64, agent: AgentId, base: Base, holding_ball: bool, ev: &mut Vec<Event>) {
    let PlayState::Live(lp) = &mut st.play else { return };
    if lp.fair == FairFoul::Foul && !lp.caught {
        return;
    }
    if holding_ball {
        // Force out: the forced runner is not on the base and has not passed it, which
        // includes a runner who reached it and retreated (rules-spec §5.4; OBR 5.09(b)(6)).
        if lp.fair == FairFoul::Fair && !lp.caught {
            if let Some(r) = lp.runners.iter().find(|r| !r.out && r.forced_to == Some(base) && r.at < base && r.on_base != Some(base)) {
                let id = r.runner;
                record_out(st, t, id, base, OutKind::Force, ev);
                return;
            }
        }
        // Appeal on leaving early on a caught fly (rules-spec §5.6).
        if lp.caught {
            if let Some(r) = lp.runners.iter().find(|r| !r.out && r.retouch_required && !r.retouched && r.start_base == base) {
                let id = r.runner;
                record_out(st, t, id, base, OutKind::Appeal, ev);
                return;
            }
        }
        // Appeal on a missed base (rules-spec §5.6; OBR 5.09(c)(2)).
        if (lp.caught || lp.fair == FairFoul::Fair)
            && let Some(r) = lp.runners.iter().find(|r| !r.out && has_missed(r, base))
        {
            let id = r.runner;
            record_out(st, t, id, base, OutKind::Appeal, ev);
            return;
        }
        // Too late for the force there: a try for an out all the same.
        lp.tried |= !lp.caught
            && lp
                .runners
                .iter()
                .any(|r| !r.out && r.forced_to == Some(base));
        return;
    }
    let first_touch = lp.first_touch;
    let retouch_before_catch_window = !lp.grounded && !lp.caught;
    let Some(start_base) = lp
        .runners
        .iter()
        .find(|r| r.runner == agent && !r.out)
        .map(|r| r.start_base)
    else {
        return;
    };
    // OBR 5.09(c)(2): once a following runner has touched home, a runner who already touched home
    // may no longer return to touch a missed base.
    let following_scored = lp
        .runners
        .iter()
        .any(|o| !o.out && o.runner != agent && o.start_base < start_base && o.scored_at.is_some());
    let Some(r) = lp.runners.iter_mut().find(|r| r.runner == agent && !r.out) else { return };
    let retouch = base == r.start_base && r.retouch_required && !r.retouched && first_touch.map(|ft| t >= ft).unwrap_or(false);
    let returning_before_catch = retouch_before_catch_window
        && r.early_leave == EarlyLeave::OffAtFirstTouch
        && first_touch.is_some_and(|ft| t >= ft);
    let retouch_pending = returning_before_catch && base == r.start_base;
    if r.scored_at.is_some() {
        if retouch_pending {
            // Keep the pending run until a catch actually happens; if the fly drops, it stands.
            r.early_leave = EarlyLeave::RetouchedBeforeCatch;
            r.at = base;
            r.on_base = Some(base);
            judge_touch_passes(st, t, agent, base, ev);
            return;
        }
        if retouch_before_catch_window
            && r.early_leave == EarlyLeave::RetouchedBeforeCatch
            && base == 4
        {
            // Retouched his base after the deflection and re-touched home before the catch.
            r.early_leave = EarlyLeave::None;
            r.scored_at = Some(t);
            if let Some(p) = lp.runs_pending.iter_mut().find(|(_, id)| *id == agent) {
                p.0 = t;
            }
            return;
        }
        if !retouch {
            let mut cleared_missed = false;
            if has_missed(r, base) && base < 4 && !following_scored {
                r.missed_bases &= !(1 << base);
                cleared_missed = r.missed_bases == 0;
            }
            // On his way back to retouch (rules-spec §5.3), after the catch or on a deflected fly
            // before it, he is at this base now and can pass or be passed (§5.5); his pending run
            // stands until he retouches on a caught fly.
            if (returning(r) || returning_before_catch) && base < 4 {
                r.at = base;
                r.on_base = Some(base);
                judge_touch_passes(st, t, agent, base, ev);
            }
            if cleared_missed {
                try_walk_off(st, ev);
            }
            return;
        }
        // Cancel the pending run when a runner who touched home before the catch returns
        // to retouch (rules-spec §5.3). His next touch of home is the next base in order.
        r.scored_at = None;
        r.last_base = 3;
        lp.runs_pending.retain(|(_, id)| *id != agent);
    }
    if retouch {
        r.retouched = true;
        r.at = base;
        r.on_base = Some(base);
        // A runner going back can leave following runners ahead of him (OBR 5.09(b)(9)
        // comment: passing by the lead runner's actions).
        judge_touch_passes(st, t, agent, base, ev);
        return;
    }
    if retouch_pending {
        r.early_leave = EarlyLeave::RetouchedBeforeCatch;
    }
    let i = lp.runners.iter().position(|x| x.runner == agent && !x.out).unwrap();
    if let Some((fol, pre)) = passed_on_touch(lp, i, base)
        && fol == i
    {
        // Reaching a base a preceding runner has not reached means passing him on the way: out
        // before the touch counts.
        passing_out(st, t, i, pre, base, ev);
        return;
    }
    // His touch counts. A preceding runner falling back behind following ones retires each of
    // them (OBR 5.09(b)(9) comment), judged after his touch so he stands on the base he
    // reached if one of those outs ends the inning.
    let r = &mut lp.runners[i];
    if r.start_base == 0 && base == 1 && r.last_base >= 1 {
        // The batter-runner back on first: any overrun protection is over.
        r.overrun = Overrun::Ended;
    }
    let mut cleared_missed = false;
    let mut satisfied_force = false;
    if base > r.last_base {
        // Record any skipped bases for appeal liability while letting play proceed (§5.6).
        for skipped in (r.last_base + 1)..base {
            if (1..=4).contains(&skipped) {
                r.missed_bases |= 1 << skipped;
            }
        }
        satisfied_force = r.forced_to.is_some_and(|b| r.at < b && base >= b);
        r.last_base = base;
        r.at = base;
        r.on_base = Some(base);
        if base == 4 {
            // A pending run: it counts at settlement or a time play, unless this runner is
            // retired on appeal first (rules-spec §5.6, §6.4).
            if r.early_leave == EarlyLeave::RetouchedBeforeCatch {
                // This home touch happened after a legal pre-catch retouch, so the catch must not
                // cancel it.
                r.early_leave = EarlyLeave::None;
            }
            r.scored_at = Some(t);
            r.on_base = None;
            let id = r.runner;
            let may_score = lp
                .award
                .as_ref()
                .is_none_or(|a| a.targets.iter().any(|x| x.runner == id && x.to == 4));
            if may_score {
                lp.runs_pending.push((t, id));
            }
            // Nobody can be ahead of a runner at home; hold walk-off until settlement on an award.
            if lp.award.is_none() {
                try_walk_off(st, ev);
            }
            return;
        }
    } else {
        // Returning to an earlier base (or re-touching): clear a missed base if he corrects it.
        if has_missed(r, base) {
            r.missed_bases &= !(1 << base);
            cleared_missed = r.missed_bases == 0;
        }
        r.at = base;
        r.on_base = Some(base);
    }
    judge_touch_passes(st, t, agent, base, ev);
    if cleared_missed || satisfied_force {
        try_walk_off(st, ev);
    }
}

/// End the game at the winning home touch when that run can no longer be cancelled
/// (rules-spec §4.1): nobody can still be forced out for a third out, the batter is not
/// retirable before first for a third out, and no retouch is owed.
fn try_walk_off(st: &mut RulesState, ev: &mut Vec<Event>) {
    if !(st.half == Half::Bottom && st.inning >= st.options.innings) {
        return;
    }
    let PlayState::Live(lp) = &st.play else { return };
    if lp.award.is_some() {
        return;
    }
    let [away, home] = st.score();
    let pending = lp.runs_pending.len() as u16;
    if home + pending <= away {
        return;
    }
    // Not while the batted ball is unresolved: a catch would oblige every runner who has
    // left to retouch (a home touch before it is no run yet, rules-spec §5.3), and a ball
    // that goes foul sends everyone back (runner-return review #1).
    if !lp.caught && !(lp.grounded && lp.fair == FairFoul::Fair) {
        return;
    }
    let outs_left = 3 - st.outs.min(3);
    let open_force = lp.runners.iter().any(|r| !r.out && r.scored_at.is_none() && r.forced_to.map(|b| r.at < b).unwrap_or(false));
    let owes_retouch = lp.runners.iter().any(|r| !r.out && r.retouch_required && !r.retouched);
    let has_missed = lp.runners.iter().any(|r| !r.out && r.missed_bases != 0);
    // With two or more outs to spare, no single play can make the third out before this run.
    let irrevocable = !owes_retouch && !has_missed && (outs_left >= 3 || !open_force);
    if !irrevocable {
        return;
    }
    let mut runs = lp.runs_pending.clone();
    runs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let lp_runners = lp.runners.clone();
    for (_, r) in runs {
        let from = lp_runners.iter().find(|x| x.runner == r).map(|x| x.start_base).unwrap_or(0);
        ev.push(Event::RunnerAdvanced { runner: r, from, to: 4, cause: AdvanceCause::OnPlay });
        score_run(st, r, ev);
        // The game ends with the winning run: later pending touches did not complete and are
        // not reported as advances (rules-spec §4.1; OBR 5.08(b)). Those runners are left on base.
        if st.walk_off {
            break;
        }
    }
    st.play = PlayState::Dead;
    end_pa(st, PaResult::BattedBall, ev);
}

fn record_out(st: &mut RulesState, t: f64, runner: AgentId, base: Base, kind: OutKind, ev: &mut Vec<Event>) {
    let PlayState::Live(lp) = &st.play else { return };
    if lp.runners.iter().any(|r| r.runner == runner && !r.out) {
        retire(st, t, runner, base, kind, ev);
    }
}

/// Put `runner` out at time `t`. Unlike `record_out` it also takes a runner already off the
/// play awaiting a held pass (`judge_pending_passes`).
fn retire(st: &mut RulesState, t: f64, runner: AgentId, base: Base, kind: OutKind, ev: &mut Vec<Event>) {
    let PlayState::Live(lp) = &mut st.play else { return };
    let Some(idx) = lp.runners.iter().position(|r| r.runner == runner) else { return };
    let start = lp.runners[idx].start_base;
    let forced_at_start = lp.runners[idx].forced_at_start;
    lp.runners[idx].out = true;
    lp.runners[idx].on_base = None;
    lp.runners[idx].scored_at = None;
    // An out runner's earlier home touch no longer counts.
    lp.runs_pending.retain(|(_, r)| *r != runner);
    lp.outs.push((t, runner, kind));
    ev.push(Event::RunnerOut { runner, base, kind });
    // Force removal: runners ahead of an out runner lose their force (rules-spec §5.4).
    for r in lp.runners.iter_mut() {
        if r.start_base > start {
            r.forced_to = None;
        }
    }
    st.outs += 1;
    if st.outs >= 3 {
        third_out(st, t, start, base, forced_at_start, kind, ev);
    }
}

/// Third out: decide which runs count (rules-spec §6.4), end the play and the half.
fn third_out(
    st: &mut RulesState,
    t: f64,
    start: Base,
    base: Base,
    forced_at_start: bool,
    kind: OutKind,
    ev: &mut Vec<Event>,
) {
    let PlayState::Live(lp) = st.play.clone() else { return };
    let batter_before_first = start == 0 && lp.runners.iter().find(|r| r.start_base == 0).map(|r| r.last_base == 0).unwrap_or(false);
    let missed_forced_appeal = kind == OutKind::Appeal
        && ((start == 0 && base == 1) || (forced_at_start && base == start + 1));
    // No run scores on a third out that is a force, the batter-runner before first, a caught fly
    // (the batter is retired before reaching first), or an appeal on the batter at first or on a
    // forced runner at his forced base (OBR 5.08(a)).
    let no_runs = kind == OutKind::Force
        || matches!(kind, OutKind::FlyOut | OutKind::InfieldFly)
        || batter_before_first
        || missed_forced_appeal;
    st.play = PlayState::Dead;
    let mut credited: Vec<AgentId> = Vec::new();
    if !no_runs {
        // Time play: runs whose home touch was delivered before this out count, including
        // equal timestamps (input order is the tie-break, rules-spec §1.2).
        // A preceding runner retired on appeal for the third out takes the runs of the
        // runners following him with him (OBR 5.09(d)); runners ahead of him keep theirs.
        let following = |id: AgentId| kind == OutKind::Appeal && lp.runners.iter().any(|x| x.runner == id && x.start_base < start);
        let mut runs: Vec<(f64, AgentId)> = lp.runs_pending.iter().cloned().filter(|(ts, id)| *ts <= t && !following(*id)).collect();
        runs.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, r) in runs {
            if !st.walk_off {
                credited.push(r);
            }
            score_run(st, r, ev);
        }
    }
    // Left on base (OBR 9.02(g), rules-spec §4.1): every runner on this play who reached base (the
    // batter-runner included) and neither scored nor was put out, counted once by identity,
    // wherever he is: on a base (two runners sharing one are both counted, OBR 5.06(a)(2)),
    // between bases, or home with a run that did not count.
    st.bases = [None; 3];
    let mut lob = 0u8;
    for r in &lp.runners {
        // "Put out" means an out recorded through the third out (`lp.outs`); `r.out` is also the
        // removal flag of a held pass whose out is ignored after the third (rules-spec §6.3).
        if lp.outs.iter().any(|o| o.1 == r.runner) || credited.contains(&r.runner) {
            continue;
        }
        lob += 1;
        // The one-slot-per-base `bases` keeps the later runner standing on a base, for the record.
        if (1..=3).contains(&r.at) && r.scored_at.is_none() && (r.on_base == Some(r.at) || r.overrun == Overrun::Protected) {
            st.bases[(r.at - 1) as usize] = Some(r.runner);
        }
    }
    let pa_result = lp
        .award
        .as_ref()
        .map_or(PaResult::BattedBall, |a| a.kind.pa_result());
    end_pa_lob(st, pa_result, Some(lob), ev);
}

/// The play has settled (rules-spec §5.8 item 3): count runs, place runners, next batter.
fn end_play(st: &mut RulesState, ev: &mut Vec<Event>) {
    let PlayState::Live(lp) = st.play.clone() else { return };
    if let Some(award) = lp.award {
        settle_award(st, &award, ev);
        return;
    }
    if lp.fair == FairFoul::Pending {
        ev.push(Event::RulesWarning { code: "settle_while_pending" });
        return;
    }
    if lp.runners.iter().any(|r| !r.out && r.scored_at.is_none() && r.on_base.is_none()) {
        // Someone is between bases: the play is not settled; the orchestrator keeps going.
        ev.push(Event::RulesWarning { code: "runner_between_bases" });
        return;
    }
    close_play(st, &lp, ev);
}

/// Place runners where they stand, count pending runs, and complete the PA.
fn close_play(st: &mut RulesState, lp: &LivePlay, ev: &mut Vec<Event>) {
    st.play = PlayState::Dead;
    let mut runs = lp.runs_pending.clone();
    runs.sort_by(|a, b| a.0.total_cmp(&b.0));
    st.bases = [None; 3];
    for r in &lp.runners {
        if !r.out && r.scored_at.is_none() && (1..=3).contains(&r.at) {
            let slot = &mut st.bases[(r.at - 1) as usize];
            if slot.is_some() {
                ev.push(Event::RulesWarning { code: "two_runners_on_base" });
            }
            *slot = Some(r.runner);
            if r.at != r.start_base {
                ev.push(Event::RunnerAdvanced { runner: r.runner, from: r.start_base, to: r.at, cause: AdvanceCause::OnPlay });
            }
        }
    }
    for (_, r) in runs {
        let from = lp.runners.iter().find(|x| x.runner == r).map(|x| x.start_base).unwrap_or(0);
        ev.push(Event::RunnerAdvanced { runner: r, from, to: 4, cause: AdvanceCause::OnPlay });
        score_run(st, r, ev);
    }
    end_pa(st, PaResult::BattedBall, ev);
}

/// Play timeout (rules-spec §5.8 item 4): a liveness failure in the orchestrator. Runners go
/// back to the last base touched; a batter-runner who never reached first is placed there
/// with forced runners advancing, and the whole thing is reported.
fn play_timeout(st: &mut RulesState, _t: f64, ev: &mut Vec<Event>) {
    let PlayState::Live(lp) = &mut st.play else { return };
    ev.push(Event::RulesWarning { code: "play_timeout" });
    if lp.fair == FairFoul::Pending && lp.touched_fair == Some(false) {
        // A fly a fielder touched over foul ground and nobody caught: a foul ball.
        decide(st, false, ev);
        return;
    }
    if lp.fair == FairFoul::Pending {
        lp.fair = FairFoul::Fair;
        ev.push(Event::FairFoulDecided { fair: true });
        ev.push(Event::PitchResult { call: PitchCall::InPlay, balls: st.balls, strikes: st.strikes });
        infield_fly_out(st, ev);
        judge_pending_passes(st, ev);
    }
    let PlayState::Live(mut lp) = st.play.clone() else { return };
    // Resolve occupancy from the batter outward: anyone at base 0 goes to first, pushing
    // forced runners along.
    let mut order: Vec<usize> = (0..lp.runners.len()).collect();
    order.sort_by_key(|&i| lp.runners[i].at);
    let mut taken = [false; 4];
    for &i in order.iter().rev() {
        let r = &mut lp.runners[i];
        if r.out || r.scored_at.is_some() {
            continue;
        }
        let mut b = r.at.max(1);
        while b <= 3 && taken[b as usize] {
            b += 1;
        }
        if b > 3 {
            r.scored_at = Some(lp.last_t);
            lp.runs_pending.push((lp.last_t, r.runner));
        } else {
            taken[b as usize] = true;
            r.at = b;
        }
    }
    let lp2 = lp.clone();
    close_play(st, &lp2, ev);
}

#[cfg(test)]
mod walk_off_tests {
    use super::*;
    use crate::state::{Half, Input, Status};

    fn walk_off_state(outs: u8, bases: [Option<AgentId>; 3]) -> RulesState {
        let mut st = RulesState::default_fixture();
        st.inning = 9;
        st.half = Half::Bottom;
        st.outs = outs;
        st.runs_by_inning = [vec![3], vec![3]];
        st.bases = bases;
        st.next_up[1] = 3; // H.4 (slot 4)
        st.batter = 0x104;
        st.status = Status::InProgress;
        st
    }

    fn hit_fair_single(st: &mut RulesState) {
        step(st, &Input::PitchDelivered { t: 0.0 });
        step(st, &Input::BatContact { t: 0.42 });
        step(
            st,
            &Input::BallTouched {
                t: 1.4,
                what: Touch::Ground { x: 15.0, y: 58.0 },
            },
        );
    }

    #[test]
    fn bases_loaded_one_out_walk_off_waits_for_last_forced_runner_then_ends_immediately() {
        let mut st = walk_off_state(1, [Some(0x101), Some(0x102), Some(0x103)]);
        hit_fair_single(&mut st);
        // Winning runner touches home while forces at 1st, 2nd, and 3rd remain open.
        let ev = step(
            &mut st,
            &Input::BaseTouched {
                t: 2.3,
                agent: 0x103,
                base: 4,
                holding_ball: false,
            },
        );
        assert_eq!(st.status, Status::InProgress);
        assert!(!ev.iter().any(|e| matches!(e, Event::GameEnded { .. })));

        // Batter touches 1st (still open forces at 2nd and 3rd).
        let ev = step(
            &mut st,
            &Input::BaseTouched {
                t: 3.1,
                agent: 0x104,
                base: 1,
                holding_ball: false,
            },
        );
        assert_eq!(st.status, Status::InProgress);
        assert!(!ev.iter().any(|e| matches!(e, Event::GameEnded { .. })));

        // Runner from 1st touches 2nd (still open force at 3rd).
        let ev = step(
            &mut st,
            &Input::BaseTouched {
                t: 3.4,
                agent: 0x101,
                base: 2,
                holding_ball: false,
            },
        );
        assert_eq!(st.status, Status::InProgress);
        assert!(!ev.iter().any(|e| matches!(e, Event::GameEnded { .. })));

        // Runner from 2nd touches 3rd: last open force cleared -> game ends at once.
        let ev = step(
            &mut st,
            &Input::BaseTouched {
                t: 3.8,
                agent: 0x102,
                base: 3,
                holding_ball: false,
            },
        );
        assert_eq!(st.status, Status::Final);
        assert!(ev.iter().any(|e| matches!(
            e,
            Event::GameEnded {
                away: 3,
                home: 4,
                walk_off: true,
                innings: 9,
            }
        )));
    }

    #[test]
    fn forced_runner_skipping_a_base_still_holds_walk_off_until_corrected() {
        let mut st = walk_off_state(1, [Some(0x101), Some(0x102), Some(0x103)]);
        hit_fair_single(&mut st);
        step(
            &mut st,
            &Input::BaseTouched {
                t: 2.3,
                agent: 0x103,
                base: 4,
                holding_ball: false,
            },
        );
        // Batter reaches 1st; runner from 2nd reaches 3rd; runner from 1st skips 2nd and touches 3rd.
        step(
            &mut st,
            &Input::BaseTouched {
                t: 3.0,
                agent: 0x104,
                base: 1,
                holding_ball: false,
            },
        );
        step(
            &mut st,
            &Input::BaseTouched {
                t: 3.3,
                agent: 0x102,
                base: 3,
                holding_ball: false,
            },
        );
        let ev = step(
            &mut st,
            &Input::BaseTouched {
                t: 3.6,
                agent: 0x101,
                base: 3,
                holding_ball: false,
            },
        );
        assert_eq!(
            st.status,
            Status::InProgress,
            "walk-off must wait while runner 0x101 still owes missed 2nd base"
        );
        assert!(!ev.iter().any(|e| matches!(e, Event::GameEnded { .. })));

        // Returning to touch 2nd clears the missed base and ends the game immediately.
        let ev = step(
            &mut st,
            &Input::BaseTouched {
                t: 4.1,
                agent: 0x101,
                base: 2,
                holding_ball: false,
            },
        );
        assert_eq!(st.status, Status::Final);
        assert!(ev.iter().any(|e| matches!(
            e,
            Event::GameEnded {
                away: 3,
                home: 4,
                walk_off: true,
                innings: 9,
            }
        )));
    }
}
