//! Force plays at second on ground balls with a runner on first: who fed it, who took it, and
//! what the game knew when it made the call (docs/second-base.md). Read only.
//!
//! `--seed 0 --games 24` chooses exhibitions, the games the viewer exports. `--average` plays the
//! average teams of `sim-cli games` instead. `--rows FILE` writes one JSON object a play,
//! `--chances FILE` writes one for each ground ball an infielder fielded, with a throw to second or
//! not. `--show PITCH` prints the facts of one pitch (numbered from 1, as in the viewer), and
//! `--verify` plays every game again with recording and every trace off and compares them.
//!
//! The report stops at the force decision. It feeds nothing back: the traces it reads are
//! thread-local sinks, and the rules facts are replayed on a copy of the rules state.
mod chances;

use bb_game::game::{Game, PitchStep, runner_speed_mps};
use bb_game::live::{choice_trace, job_trace, read_trace, runner_trace};
use bb_game::play::base_pos;
use bb_game::running::Action;
use bb_game::spec::GameSpec;
use bb_league::exhibition::exhibition;
use bb_math::Vec3;
use bb_rules::{Event, Input, OutKind, PlayState, RulesState, step};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};

use chances::{Act, BAG_TOUCH_M, Basis, DT, Hold, Played, Replay, Settled, View, Why};

const POS: [&str; 10] = ["?", "P", "C", "1B", "2B", "3B", "SS", "LF", "CF", "RF"];
/// A glove error up to this holds the ball, m (`live.rs`; private there, so repeated).
const POCKET_M: f64 = 0.06;
/// From base to base along the path, m (90 ft).
const BASE_M: f64 = 27.432;
/// Half the side of the bag, m (18 in.; the same bag as docs/first-base.md).
const BAG_HALF_M: f64 = 0.2286;

fn pos(id: u16) -> usize {
    (id & 0x7f).min(9) as usize
}

fn flat(a: Vec3, b: Vec3) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// From a point on the ground to the nearest edge of second (0 inside it), m.
fn edge_gap(p: Vec3) -> f64 {
    let d = p - base_pos(2);
    let r = core::f64::consts::FRAC_1_SQRT_2;
    let out = |x: f64| (x.abs() - BAG_HALF_M).max(0.0);
    out((d.x + d.y) * r).hypot(out((d.x - d.y) * r))
}

/// A rules fact with what the rules made of it.
struct Ruled {
    t: f64,
    fact: Input,
    events: Vec<Event>,
    /// The runner from first was still forced to second after this fact.
    forced: bool,
}

/// Every fact of the pitch, judged again on a copy of the rules state before it. The force is
/// read from that state, so it is the rules' own, not inferred from the result.
fn replay(before: &RulesState, pitch: &PitchStep) -> (Vec<Ruled>, Option<u16>, bool) {
    let mut st = before.clone();
    let mut runner = None;
    let mut all = Vec::new();
    let mut ruled = Vec::new();
    for fact in &pitch.facts {
        let events = step(&mut st, fact);
        all.extend(events.iter().cloned());
        let from_first = match &st.play {
            PlayState::Live(lp) => lp.runners.iter().find(|r| r.start_base == 1),
            _ => None,
        };
        runner = runner.or(from_first.map(|r| r.runner));
        ruled.push(Ruled {
            t: time(fact).unwrap_or(0.0),
            fact: fact.clone(),
            events,
            forced: from_first.is_some_and(|r| !r.out && r.forced_to == Some(2) && r.at < 2),
        });
    }
    // The live play also samples each runner's path for the rules, which `facts` leaves out. The
    // samples say which base a tagged runner was heading for, so a tag's base is not compared.
    let outs = |e: &[Event]| -> Vec<(u16, OutKind, Option<u8>)> {
        e.iter()
            .filter_map(|e| match *e {
                Event::RunnerOut {
                    runner,
                    kind: OutKind::Tag,
                    ..
                } => Some((runner, OutKind::Tag, None)),
                Event::RunnerOut { runner, kind, base } => Some((runner, kind, Some(base))),
                _ => None,
            })
            .collect()
    };
    let same = outs(&all) == outs(&pitch.rules_events);
    (ruled, runner, same)
}

fn time(f: &Input) -> Option<f64> {
    match *f {
        Input::BatContact { t }
        | Input::BallTouched { t, .. }
        | Input::GloveSecured { t, .. }
        | Input::BallReleasedFromGlove { t, .. }
        | Input::BaseTouched { t, .. }
        | Input::BaseLeft { t, .. }
        | Input::TagContact { t, .. }
        | Input::PlayEndCheck { t } => Some(t),
        _ => None,
    }
}

/// What came of one try for the force, by the facts the rules were given.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum End {
    /// He had the ball with his body already at the bag, and the out came on that tick.
    OutOnCatch,
    /// He took it away from the bag and got there in time.
    OutAfterReturn,
    /// He had it at the bag, but the runner was there first.
    LateFeed,
    /// He had it before the runner was there, away from the bag, and did not get back in time.
    OffBag,
    /// He had it after the runner was there, away from the bag.
    LateAndOffBag,
    /// His glove did not hold it.
    NotHeld,
    /// It got by with no try of his glove.
    NoTry,
    /// He had it away from the bag and tagged the runner.
    TagOut,
    /// He had it away from the bag and threw to another base with the force still on.
    ThrewOn,
    /// Out some other way: after a miss, or after somebody else picked the ball up.
    OtherOut,
    /// The play ended, or the force went away, before any of these.
    Other,
}

struct Row {
    seed: u64,
    key: String,
    end: End,
    two_out: bool,
    /// Nobody else was on base.
    first_only: bool,
    /// The thrower had an out at second in mind. Without that it is a throw back to the infield.
    for_out: bool,
    /// He was within the touch circle at some time after the release and out of it at control.
    came_off: bool,
    /// The second try at the same force: after a miss, a pickup and a throw.
    again: bool,
    json: Value,
    /// Numbers for the medians.
    n: BTreeMap<&'static str, f64>,
}

#[derive(Default)]
struct Tally {
    games: u64,
    pitches: u64,
    bunts: u64,
    /// Every ground ball that an infielder fielded with a runner on first.
    chances: Vec<Chance>,
    rows: Vec<Row>,
    /// Throws to second with no force left: the runner was out already, or was there already.
    no_force: [u64; 2],
    replay_differs: u64,
    shown: Vec<String>,
}

fn fact_row(t: Option<f64>, basis: &str, from: &str) -> Value {
    json!({"t": t, "basis": if t.is_some() { basis } else { "unknown" }, "from": from})
}

struct Play<'a> {
    seed: u64,
    st: &'a RulesState,
    pitch: &'a PitchStep,
    ruled: &'a [Ruled],
    runner: u16,
    ticks: &'a [job_trace::Tick],
    caps: &'a [read_trace::Cap],
    choices: &'a [choice_trace::Choice],
    runs: &'a [runner_trace::Tick],
    /// The top speed the game gave the runner from first. `None` for a substitute.
    top_mps: Option<f64>,
    names: &'a dyn Fn(u16) -> String,
}

impl Play<'_> {
    /// Where fielder `i` was when the facts of time `t` were made. A tick is recorded after
    /// everybody has moved, so that is the tick before.
    fn at(&self, i: usize, t: f64) -> Option<Vec3> {
        let k = self.ticks.partition_point(|x| x.t < t - DT / 2.0);
        self.ticks.get(k.checked_sub(1)?).map(|x| x.pos[i])
    }

    /// One try for the force: the feed released at `t0` to `receiver`, or (`None`) the man who
    /// fielded the ball at `t0` and ran it to second himself. `f0` is that fact's index.
    fn attempt(&self, f0: usize, thrower: u16, receiver: Option<u16>, ordinal: usize) -> Row {
        let (bag, t0) = (base_pos(2), self.ruled[f0].t);
        let man = receiver.unwrap_or(thrower);
        let i = pos(man) - 1;
        let contact = self.fact_time(|f| matches!(f, Input::BatContact { .. }));
        let rest = &self.ruled[f0 + 1..];
        // The try ends at the next throw.
        let stop = rest
            .iter()
            .position(|r| matches!(r.fact, Input::BallReleasedFromGlove { .. }))
            .unwrap_or(rest.len());
        let rest = &rest[..stop];
        let secured = rest.iter().find_map(|r| match r.fact {
            Input::GloveSecured { t, fielder, x, y } => Some((t, fielder, Vec3::new(x, y, 0.0))),
            _ => None,
        });
        let control = match receiver {
            Some(_) => secured.filter(|s| s.1 == man),
            None => self.at(i, t0).map(|p| (t0, man, p)),
        };
        let is_out = |r: &&Ruled| {
            r.events
                .iter()
                .any(|e| matches!(e, Event::RunnerOut { runner, .. } if *runner == self.runner))
        };
        let out = rest.iter().find(is_out);
        let forced_out = out.is_some_and(|r| {
            r.events.iter().any(|e| {
                matches!(e, Event::RunnerOut { runner, kind: OutKind::Force, base: 2 } if *runner == self.runner)
            })
        });
        let tagged = out
            .is_some_and(|r| matches!(r.fact, Input::TagContact { fielder, .. } if fielder == man));
        let touch = rest.iter().find_map(|r| match r.fact {
            Input::BaseTouched {
                t,
                agent,
                base: 2,
                holding_ball: true,
            } if agent == man => Some(t),
            _ => None,
        });
        let next_throw = self.ruled[f0 + 1..]
            .get(stop)
            .map_or(f64::INFINITY, |r| r.t);
        let safe = self.ruled.iter().find_map(|r| match r.fact {
            Input::BaseTouched {
                t,
                agent,
                base: 2,
                holding_ball: false,
            } if agent == self.runner => Some(t),
            _ => None,
        });
        let attempt_end = rest.last().map_or(t0, |r| r.t);
        let tries: Vec<_> = self
            .caps
            .iter()
            .filter(|c| receiver.is_some() && c.i == i && c.t > t0 && c.t <= attempt_end + DT)
            .collect();
        let d_control = control.and_then(|c| self.at(i, c.0)).map(|p| flat(p, bag));
        // His glove missed the feed and he picked it up later: not a catch, late or not.
        let missed = tries
            .iter()
            .any(|c| c.d > POCKET_M && control.is_none_or(|k| c.t < k.0 - DT / 2.0));
        // When his body came within the touch circle and left it, from the release on. A tick is
        // recorded after everybody has moved, so the facts use its places one tick later.
        let there = self.at(i, t0).is_some_and(|p| flat(p, bag) < BAG_TOUCH_M);
        let (mut enter, mut leave) = (None, None);
        let until = control.map_or(attempt_end, |c| c.0);
        for w in self
            .ticks
            .windows(2)
            .filter(|w| w[0].t > t0 - 1.5 * DT && w[1].t < until - DT / 2.0)
        {
            let near = |k: usize| flat(w[k].pos[i], bag) < BAG_TOUCH_M;
            if near(1) && !near(0) {
                enter = Some(w[1].t + DT);
            }
            if near(0) && !near(1) {
                leave = Some(w[1].t + DT);
            }
        }
        let came_off = receiver.is_some()
            && !missed
            && (there || enter.is_some())
            && d_control.is_some_and(|d| d >= BAG_TOUCH_M);
        let near = d_control.is_some_and(|d| d < BAG_TOUCH_M);
        // The touch that made the out. After a tag he can still step on the bag.
        let made_out = touch.filter(|t| forced_out && !tagged && out.is_some_and(|r| r.t == *t));
        let end = match (control, made_out) {
            _ if missed && out.is_some() => End::OtherOut,
            _ if missed => End::NotHeld,
            (Some(c), Some(t)) if receiver.is_some() && t - c.0 < DT / 2.0 => End::OutOnCatch,
            (Some(_), Some(_)) => End::OutAfterReturn,
            (Some(_), _) if tagged => End::TagOut,
            _ if out.is_some() => End::OtherOut,
            (Some(c), None) => match safe {
                Some(s) if near && s <= c.0 + DT / 2.0 => End::LateFeed,
                Some(s) if s <= c.0 + DT / 2.0 => End::LateAndOffBag,
                Some(s) if !near && s < next_throw => End::OffBag,
                _ if !near && next_throw.is_finite() => End::ThrewOn,
                _ => End::Other,
            },
            _ if secured.is_some_and(|s| s.1 != man) || safe.is_some() => End::NoTry,
            _ => End::Other,
        };
        // The ball's flight, as recorded (every second tick): its nearest pass by the bag.
        let flight = self
            .pitch
            .viz
            .batted
            .iter()
            .filter(|b| b[0] >= t0 && b[0] <= until);
        let pass = flight
            .map(|b| (b[0], flat(Vec3::new(b[1], b[2], 0.0), bag), b[3]))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let call = self.pitch.calls.iter().find(|c| c.runner == self.runner);
        let call = call.filter(|_| out.is_some());
        let choice = self.choices.iter().rev().find(|c| {
            c.holder == thrower && c.base == 2 && c.t <= t0.max(touch.unwrap_or(t0)) + DT
        });
        let plan = choice.and_then(|c| c.options.get(c.selected_option?));
        let fielded = self.ruled[..=f0].iter().rev().find_map(|r| match r.fact {
            Input::GloveSecured { t, fielder, .. } if fielder == thrower => Some(t),
            _ => None,
        });
        let taken = tries
            .iter()
            .find(|c| control.is_some_and(|k| (c.t - k.0).abs() < DT / 2.0));
        let first_try = tries.first();
        // The force as he took it: after that fact, before a touch on the same tick.
        let took =
            |r: &&Ruled| matches!(r.fact, Input::GloveSecured { fielder, .. } if fielder == man);
        let forced_then = match receiver {
            Some(_) => rest.iter().find(took).is_some_and(|r| r.forced),
            None => self.ruled[f0].forced,
        };
        // The world's own extrapolation for a runner who was called out: his distance at his
        // top speed. He never gets there in the simulation.
        let would = call.map(|c| c.t_out + c.margin_s);
        let arrival = safe.or(would);
        let key = match receiver {
            Some(r) => format!("{} to {}", POS[pos(thrower)], POS[pos(r)]),
            None => format!("{} alone", POS[pos(thrower)]),
        };
        let mut nums = BTreeMap::new();
        let mut put = |k, v: Option<f64>| {
            if let Some(v) = v {
                nums.insert(k, v);
            }
        };
        let c0 = contact.unwrap_or(0.0);
        put("fielded", fielded.map(|t| t - c0));
        put("release", receiver.map(|_| t0 - c0));
        put(
            "flight",
            control.filter(|_| receiver.is_some()).map(|c| c.0 - t0),
        );
        put("control", control.map(|c| c.0 - c0));
        put("runner", arrival.map(|t| t - c0));
        put("runner out", call.map(|c| (c.at - bag).norm()));
        put("margin", call.map(|c| c.margin_s));
        put(
            "bag at release",
            receiver.and_then(|_| self.at(i, t0)).map(|p| flat(p, bag)),
        );
        put("bag at control", d_control);
        put("return", made_out.zip(control).map(|(t, c)| t - c.0));
        put(
            "edge at touch",
            made_out.and_then(|t| self.at(i, t)).map(edge_gap),
        );
        put("ball to body", taken.map(|c| c.horiz));
        put("ball to bag", taken.map(|c| flat(c.ball, bag)));
        put("ball height", taken.map(|c| c.z));
        put("speed at control", taken.map(|c| c.vel.norm()));
        put("plan ball", plan.map(|o| o.ball_at - c0));
        put("plan runner", plan.map(|o| o.runner_at - c0));
        put("plan chance", plan.and_then(|o| o.p_out));
        put(
            "feed length",
            receiver
                .and_then(|_| self.at(pos(thrower) - 1, t0))
                .map(|p| flat(p, bag)),
        );
        let round = |x: f64| (x * 1e4).round() / 1e4;
        let point = |p: Vec3| json!([round(p.x), round(p.y), round(p.z)]);
        let believed = plan.map(|o| json!({"expectsBall": o.ball_at, "expectsRunner": o.runner_at, "expectsCover": o.receiver_at, "chance": o.p_out.map(round), "basis": "estimated by the player", "from": "choice_trace"}));
        let json = json!({
            "seed": self.seed, "pitch": self.pitch.play + 1,
            "inning": self.st.inning, "half": format!("{:?}", self.st.half),
            "outs": self.pitch.outs_before,
            "runnersOn": (1..=3).filter(|b| self.st.bases[b - 1].is_some()).collect::<Vec<usize>>(),
            "feedFromM": nums.get("feed length").copied().map(round), "feed": key, "throwOfPlay": receiver.map(|_| ordinal),
            "forTheOut": receiver.is_none() || plan.is_some_and(|o| o.p_out.is_some()),
            "end": format!("{end:?}"), "cameOffBag": came_off,
            "fielder": (self.names)(thrower), "cover": (self.names)(man),
            "runner": (self.names)(self.runner), "contact": contact,
            "fielded": fact_row(fielded, "approximated", "GloveSecured: a drawn glove error under 6 cm"),
            "released": fact_row(receiver.map(|_| t0), "approximated", "set-up clock; the ball starts at a formula point, not from a hand"),
            "forceAtRelease": {"active": self.ruled[f0].forced, "basis": "rules", "from": "replayed rules state"},
            "forceAtControl": control.map(|_| json!({"active": forced_then, "basis": "rules", "from": "replayed rules state after the fact"})),
            "ballNearestBag": pass.map(|p| json!({"t": p.0, "m": round(p.1), "z": round(p.2), "basis": "measured", "from": "simulated flight, sampled every 1/30 s; a catch can end it before the bag"})),
            "gloveTry": first_try.map(|c| json!({"t": c.t, "errorM": round(c.d), "bodyToBallM": round(c.horiz), "ball": point(c.ball), "ballVelocity": point(c.ball_v), "body": point(c.pos), "held": c.d <= POCKET_M, "basis": "approximated", "from": "body centre and a random glove error; no hand or glove"})),
            "control": fact_row(control.map(|c| c.0), "approximated", "the same tick as the glove try; no closing time"),
            "bodyToBagAtControlM": d_control.map(round),
            "bodyInCircleAtRelease": there,
            "bodyEnteredCircle": fact_row(enter, "approximated", "body centre comes within 0.6 m after the release, ball not yet held; the rules never hear of it"),
            "bodyLeftCircle": fact_row(leave, "approximated", "body centre beyond 0.6 m"),
            "heldTouch": fact_row(touch, "approximated", "BaseTouched: body centre within 0.6 m with the ball"),
            "edgeGapAtTouchM": touch.and_then(|t| self.at(i, t)).map(|p| round(edge_gap(p))),
            "shoeOnBag": {"t": null, "basis": "unknown", "from": "no feet in the live play"},
            "shoeLeftBag": {"t": null, "basis": "unknown", "from": "no feet in the live play"},
            "runnerArrived": fact_row(safe, "approximated", "BaseTouched: path position, plus 0.4 m for a sliding foot"),
            "runnerWouldArrive": fact_row(would, "approximated", "OutCall: distance left at top speed; he is not simulated past the out"),
            "runnerLeftToRunM": call.map(|c| round((c.at - bag).norm())),
            "thrower": believed,
            "call": if tagged { "out on a tag" } else if forced_out { "out" } else if out.is_some() { "out another way" } else if safe.is_some() { "safe" } else { "no call" },
        });
        Row {
            seed: self.seed,
            key,
            end,
            two_out: self.pitch.outs_before == 2,
            for_out: receiver.is_none() || plan.is_some_and(|o| o.p_out.is_some()),
            first_only: self.st.bases[1].is_none() && self.st.bases[2].is_none(),
            came_off,
            again: ordinal > 1,
            json,
            n: nums,
        }
    }

    /// The base of the throw let go at `t`, the man it was for, and whether he was a relay man.
    fn sent(&self, t: f64) -> Option<(u8, usize, bool)> {
        let tick = self.ticks.iter().find(|x| (x.t - t).abs() < DT / 2.0)?;
        tick.throw.map(|(base, to, relay, _)| (base, to, relay))
    }

    fn fact_time(&self, f: impl Fn(&Input) -> bool) -> Option<f64> {
        self.ruled.iter().find(|r| f(&r.fact)).map(|r| r.t)
    }
}

fn read_play(p: &Play<'_>, tally: &mut Tally) {
    let first = p
        .ruled
        .iter()
        .position(|r| matches!(r.fact, Input::GloveSecured { .. }));
    let Some(first) = first else { return };
    let Input::GloveSecured { fielder, .. } = p.ruled[first].fact else {
        return;
    };
    // Every throw to second while the runner from first was still forced there. The trace names
    // the base and the man it was for.
    let mut throws = 0;
    for (k, r) in p.ruled.iter().enumerate() {
        let Input::BallReleasedFromGlove { t, fielder: by, .. } = r.fact else {
            continue;
        };
        throws += 1;
        if let Some((2, to, false)) = p.sent(t)
            && r.forced
        {
            let to = (by & !0x7f) | (to as u16 + 1);
            tally.rows.push(p.attempt(k, by, Some(to), throws));
        } else if matches!(p.sent(t), Some((2, _, false))) {
            let out = p.ruled[..k].iter().any(|r| {
                let of =
                    |e: &Event| matches!(e, Event::RunnerOut { runner, .. } if *runner == p.runner);
                r.events.iter().any(of)
            });
            tally.no_force[usize::from(!out)] += 1;
        }
    }
    // The man who fielded it ran it to second himself: by his choice, or he was there already.
    // A run that he gave up to throw is counted by the throw, so these rows give no success rate.
    let chose = p
        .choices
        .iter()
        .any(|c| c.holder == fielder && c.action == "carry" && c.base == 2);
    let touched = p.ruled[first..].iter().any(|r| {
        matches!(r.fact, Input::BaseTouched { agent, base: 2, holding_ball: true, .. } if agent == fielder)
    });
    if throws == 0 && p.ruled[first].forced && (chose || touched) || own_out(p, first, fielder) {
        tally.rows.push(p.attempt(first, fielder, None, 0));
    }
}

/// Whether he got the force at second himself before any throw.
fn own_out(p: &Play<'_>, first: usize, fielder: u16) -> bool {
    let held = |r: &&Ruled| !matches!(r.fact, Input::BallReleasedFromGlove { .. });
    p.ruled[first..].iter().take_while(held).any(|r| {
        matches!(r.fact, Input::BaseTouched { agent, base: 2, holding_ball: true, .. } if agent == fielder)
            && r.events.iter().any(|e| matches!(e, Event::RunnerOut { kind: OutKind::Force, base: 2, .. }))
    })
}

/// One ground ball that an infielder fielded with a runner on first (#769's chance).
#[derive(Clone, Copy)]
struct Plan {
    chance: Option<f64>,
    wait: Option<f64>,
}

impl Plan {
    fn of(o: &choice_trace::OptionEstimate) -> Plan {
        Plan {
            chance: o.p_out,
            wait: chances::wait_for_cover(o),
        }
    }
}

struct Chance {
    /// Who fielded it (1 to 6), and the outs.
    who: usize,
    outs: u8,
    first_only: bool,
    bunt: bool,
    /// What became of the runner, by the rules: `out_force`, `out_other`, `adv` or `held`.
    result: &'static str,
    act: Act,
    gave_up: bool,
    view: View,
    /// The covering man stood farther from second than the other middle infielder at contact.
    far_man: Option<bool>,
    /// He let the ball go for another base.
    elsewhere: bool,
    /// The middle infielder who stood nearer second had gone for the ball by the gather.
    near_chased: Option<bool>,
    /// When he had the ball, after contact, s, and his own numbers for the throw on two clocks.
    /// The cutoffs use these. The JSON is rounded for display.
    gather: f64,
    commits: Option<Plan>,
    lets_go: Option<Plan>,
    /// He let the ball go later than the row of his commitment.
    waited: bool,
    /// The live choice played again on each row of his table, and on the row of his commitment.
    played: Vec<Played>,
    committed: Option<Replay>,
    json: Value,
}

fn chance(p: &Play<'_>, bunt: bool) -> Option<Chance> {
    let first = p
        .ruled
        .iter()
        .position(|r| matches!(r.fact, Input::GloveSecured { .. }))?;
    let Input::GloveSecured { fielder, t, .. } = p.ruled[first].fact else {
        return None;
    };
    let who = pos(fielder);
    if who > 6 {
        return None;
    }
    let c0 = p.fact_time(|f| matches!(f, Input::BatContact { .. }))?;
    let bag = base_pos(2);
    // His own possession ends when he lets the ball go.
    let rest = &p.ruled[first..];
    let stop = rest
        .iter()
        .position(|r| matches!(r.fact, Input::BallReleasedFromGlove { .. }));
    let own = &rest[..stop.unwrap_or(rest.len())];
    let out_by_him = |base: u8, runner: Option<u16>| {
        own.iter().any(|r| {
            matches!(r.fact, Input::BaseTouched { agent, base: b, holding_ball: true, .. } if agent == fielder && b == base)
                && r.events.iter().any(|e| matches!(e, Event::RunnerOut { runner: x, .. } if runner.is_none_or(|y| y == *x)))
        })
    };
    let tagged = own.iter().find_map(|r| {
        let out = r
            .events
            .iter()
            .any(|e| matches!(e, Event::RunnerOut { .. }));
        match r.fact {
            Input::TagContact {
                t,
                fielder: f,
                runner,
                ..
            } if f == fielder && runner == p.runner && out => Some(t),
            _ => None,
        }
    });
    let other_out = own
        .iter()
        .flat_map(|r| &r.events)
        .any(|e| matches!(e, Event::RunnerOut { runner, .. } if *runner != p.runner));
    let arrived = p.ruled.iter().find_map(|r| match r.fact {
        Input::BaseTouched {
            t,
            agent,
            base: 2,
            holding_ball: false,
        } if agent == p.runner => Some(t),
        _ => None,
    });
    let out = p.ruled.iter().find_map(|r| {
        let his = |e: &Event| matches!(e, Event::RunnerOut { runner, .. } if *runner == p.runner);
        r.events.iter().any(his).then_some(r.t)
    });
    let force_over = arrived.into_iter().chain(out).reduce(f64::min);
    let released = stop.map(|k| rest[k].t);
    let hold = Hold {
        holder: fielder,
        runner: p.runner,
        gather: t,
        forced: p.ruled[first].forced,
        own_second: out_by_him(2, Some(p.runner)),
        tagged,
        own_first: out_by_him(1, None),
        sent: released.map(|t| (t, p.sent(t).map_or(0, |s| s.0))),
        other_out,
        force_over,
        second_taken: p.st.bases[1].is_some(),
        choices: p.choices,
    };
    let d = chances::decide(&hold);
    let played = chances::played(&hold);
    let sent_to = hold.sent.map(|s| s.1);
    let mut result = "held";
    for e in &p.pitch.rules_events {
        match *e {
            Event::RunnerAdvanced { runner, to, .. } if runner == p.runner && to > 1 => {
                result = "adv"
            }
            Event::RunScored { runner } if runner == p.runner => result = "adv",
            Event::RunnerOut { runner, kind, .. } if runner == p.runner => {
                result = if kind == OutKind::Force {
                    "out_force"
                } else {
                    "out_other"
                };
                break;
            }
            _ => {}
        }
    }
    let until = force_over.unwrap_or(f64::INFINITY);
    let round = |x: f64| (x * 1e3).round() / 1e3;
    let since = |t: f64| round(t - c0);
    let call = p.pitch.calls.iter().find(|c| c.runner == p.runner);
    let run = |t: f64| {
        let k = p.runs.iter().filter(|x| x.runner == p.runner);
        k.min_by(|a, b| (a.t - t).abs().total_cmp(&(b.t - t).abs()))
            .map(|x| json!({"toSecondM": round(2.0 * BASE_M - x.s), "mps": round(x.signed_mps)}))
    };
    // The umpire's margin is the distance left over the runner's own top speed, a fixed number.
    // Here it is against the time a runner who got there needed. `atPeak` uses the best speed
    // that he was seen to reach instead.
    let five_out = arrived.and_then(|end| {
        let of = || p.runs.iter().filter(|x| x.runner == p.runner && x.t <= end);
        let best = of().map(|x| x.signed_mps).fold(0.0, f64::max);
        let x = of().find(|x| 2.0 * BASE_M - x.s <= 5.0 && x.t >= c0)?;
        Some(json!({"left": round(end - x.t), "atTop": p.top_mps.map(|v| round((2.0 * BASE_M - x.s) / v)), "atPeak": round((2.0 * BASE_M - x.s) / best)}))
    });
    let middle = chances::middle_men(p.ticks, t, until);
    let option = |o: &choice_trace::OptionEstimate| {
        json!({
            "kind": o.kind, "base": o.base, "runner": since(o.runner_at), "out": since(o.ball_at),
            "ball": o.direct_at.map(since), "coverReady": o.receiver_at.map(since),
            "waitForCover": o.force.then(|| chances::wait_for_cover(o)).flatten().map(round),
            "cover": o.receiver.map(pos), "chance": o.p_out.map(round), "value": o.value.map(round),
            "secondOut": o.second_out_p.map(round), "basis": "estimated by the player",
        })
    };
    // The man the throw for this force would go to, in his own table. With no such throw there
    // is none.
    let man = d.throw.and_then(|o| o.receiver).map(|id| pos(id) - 1);
    let cover = man.and_then(|i| chances::cover(p.ticks, i, until));
    let far_man = man.and_then(|i| chances::farther_man(p.ticks, i));
    let batted = p.pitch.record.batted;
    let fd = p.at(who - 1, t);
    let covering = cover.map(|c| json!({
            "who": man.map(|i| POS[i + 1]), "farther": far_man, "fromM": round(c.from_m), "job": c.job_at.map(since),
            "moved": c.moved_at.map(since), "canTake": c.reach_at.map(since), "atBag": c.touch_at.map(since),
            "chasedFirst": c.chased, "route": c.route.map(round), "bestMps": round(c.best_mps),
            "basis": "approximated: his body centre each tick",
        }));
    let both = middle.as_ref().map(|m| m.iter().map(|x| {
            let c = chances::cover(p.ticks, x.i, until);
            json!({
                "who": POS[x.i + 1], "startM": round(x.start_m), "gatherM": x.gather_m.map(round),
                "chasedByGather": x.chased, "jobs": x.jobs.iter().map(|j| json!([since(j.0), job_name(j.1)])).collect::<Vec<_>>(),
                "hadSecond": x.jobs.last().is_some_and(|j| j.1 == 12),
                "canTake": c.as_ref().and_then(|c| c.reach_at).map(since), "atBag": c.as_ref().and_then(|c| c.touch_at).map(since),
            })
        }).collect::<Vec<_>>());
    let at_release = d.release.map(|c| json!({
            "tableAt": since(c.t), "throwSecond": d.release_throw.map(option),
            "runner": c.options.iter().find(|o| o.runner == p.runner && o.base == 2).map(|o| since(o.runner_at)),
        }));
    let json = json!({
        "seed": p.seed, "pitch": p.pitch.play + 1, "inning": p.st.inning,
        "half": format!("{:?}", p.st.half), "outs": p.pitch.outs_before,
        "runnersOn": (1..=3).filter(|b| p.st.bases[b - 1].is_some()).collect::<Vec<usize>>(),
        "bunt": bunt, "who": POS[who], "fielder": (p.names)(fielder),
        "exitMph": batted.map(|b| round(b.0 / 0.44704)), "launchDeg": batted.map(|b| round(b.1.to_degrees())),
        "contact": c0, "gather": since(t), "gatherToSecondM": fd.map(|x| round(flat(x, bag))),
        "release": released.map(since), "act": format!("{:?}", d.act), "gaveUpCarry": d.gave_up,
        "view": format!("{:?}", d.view), "tableAt": d.at.map(|c| since(c.t)),
        "second": d.second.map(option), "throwSecond": d.throw.map(option), "taken": d.taken.map(option),
        "sentTo": sent_to, "atRelease": at_release,
        "middle": both,
        "runnerAtContact": run(c0), "runnerAtGather": run(t),
        "runnerAtTable": d.at.and_then(|c| run(c.t)),
        "runnerArrived": arrived.map(since), "fiveOut": five_out,
        "runnerWouldArrive": call.filter(|c| c.base == 2).map(|c| since(c.t_out + c.margin_s)),
        "outAt": call.map(|c| since(c.t_out)),
        "cover": covering,
        "result": result,
    });
    Some(Chance {
        who,
        outs: p.pitch.outs_before,
        first_only: p.st.bases[1].is_none() && p.st.bases[2].is_none(),
        bunt,
        result,
        act: d.act,
        gave_up: d.gave_up,
        view: d.view,
        far_man,
        elsewhere: chances::sent_elsewhere(hold.sent),
        near_chased: middle.map(|m| m[0].chased),
        gather: t - c0,
        commits: d.throw.map(Plan::of),
        lets_go: d.release_throw.map(Plan::of),
        waited: d
            .at
            .zip(d.release)
            .is_some_and(|(a, b)| b.t - a.t > DT / 2.0),
        committed: d
            .at
            .and_then(|c| played.iter().find(|e| e.t == c.t).map(|e| e.replay)),
        played,
        json,
    })
}

/// The job codes of `job_trace`, in words.
fn job_name(job: u8) -> String {
    match job {
        0 => "none".into(),
        1 => "the ball".into(),
        b @ 10..20 => format!("base {}", b - 10),
        b @ 20..30 => format!("relay to {}", b - 20),
        _ => "backup".into(),
    }
}

fn show(p: &Play<'_>) -> String {
    let bag = base_pos(2);
    let c0 = p
        .fact_time(|f| matches!(f, Input::BatContact { .. }))
        .unwrap_or(0.0);
    let mut s = format!(
        "Seed {} · {:?} {} · Pitch {} · {} out · times from contact ({c0:.3} s on the pitch clock)\n",
        p.seed,
        p.st.half,
        p.st.inning,
        p.pitch.play + 1,
        p.pitch.outs_before
    );
    for r in p.ruled.iter().filter(|r| r.t >= c0) {
        s += &format!("{:7.3}  forced {:5}  {:?}", r.t - c0, r.forced, r.fact);
        if let Input::GloveSecured { fielder, .. }
        | Input::BaseTouched {
            agent: fielder,
            holding_ball: true,
            ..
        } = r.fact
            && let Some(at) = p.at(pos(fielder) - 1, r.t)
        {
            s += &format!(
                "  [{} body {:.2} m from second, {:.2} m from its edge]",
                POS[pos(fielder)],
                flat(at, bag),
                edge_gap(at)
            );
        }
        for e in &r.events {
            s += &format!("\n           -> {e:?}");
        }
        s.push('\n');
    }
    for c in p.caps.iter().filter(|c| c.thrown) {
        s += &format!(
            "glove try {:7.3}  {}  error {:.3} m (holds to 0.060)  ball {:.2} m from his body, {:.2} m high, {:.2} m from second; body {:.2} m from second at {:.1} m/s\n",
            c.t - c0,
            POS[c.i + 1],
            c.d,
            c.horiz,
            c.z,
            flat(c.ball, bag),
            flat(c.pos, bag),
            c.vel.norm()
        );
    }
    for c in &p.pitch.calls {
        s += &format!(
            "call at {:.3}: {} out at base {}, margin {:.3} s\n",
            c.t_out - c0,
            (p.names)(c.runner),
            c.base,
            c.margin_s
        );
    }
    s
}

#[derive(Clone, Default)]
struct Args {
    seed: u64,
    games: u64,
    average: bool,
    verify: bool,
    show: Option<u32>,
    rows: Option<String>,
    chances: Option<String>,
}

fn start(seed: u64, record: bool, spec: Option<&GameSpec>) -> Result<Game, String> {
    match spec {
        None => Ok(Game::new(seed, record)),
        Some(spec) => {
            Game::from_spec(seed, record, spec).map_err(|e| format!("game {seed}: {e:?}"))
        }
    }
}

/// The fixed top speed that the live play gives a runner (`RunnerIn::speed`), by batting slot.
fn top_speed(g: &Game, spec: Option<&GameSpec>, id: u16) -> Option<f64> {
    let Some(spec) = spec else {
        return Some(runner_speed_mps(id));
    };
    let (side, slot) = (usize::from(id >> 8), usize::from(id & 0xFF));
    let team = spec.teams.get(side)?;
    let starter = team
        .fielders
        .iter()
        .chain(&team.dh)
        .find(|p| usize::from(p.who.batting_order) == slot)?;
    let now = g.rosters.player(id)?;
    (starter.who.full_name() == now.full_name()).then_some(starter.run_speed)
}

fn play_game(a: &Args, seed: u64) -> Result<Tally, String> {
    let spec = if a.average {
        None
    } else {
        let clubs = exhibition(seed).map_err(|e| format!("exhibition {seed}: {e:?}"))?;
        Some(clubs.spec)
    };
    let mut g = start(seed, true, spec.as_ref())?;
    let mut plain = if a.verify {
        Some(start(seed, false, spec.as_ref())?)
    } else {
        None
    };
    let mut tally = Tally {
        games: 1,
        ..Tally::default()
    };
    loop {
        // The managers' calls come before the pitch and are made once. Asking for them here
        // gives the rules state the pitch starts from.
        g.managers_call();
        let before = g.st.clone();
        read_trace::ON.set(true);
        job_trace::ON.set(true);
        let ((action, choices), runs) =
            runner_trace::capture(|| choice_trace::capture(|| g.step_action()));
        read_trace::ON.set(false);
        job_trace::ON.set(false);
        read_trace::take();
        let (ticks, caps) = (job_trace::take(), read_trace::take_caps());
        let pitch = match action {
            None => break,
            Some(Action::Pitch(p)) => p,
            Some(Action::ThrowOver(_)) => continue,
        };
        tally.pitches += 1;
        if let Some(plain) = &mut plain {
            let other = plain.step_pitch().ok_or("the plain game is shorter")?;
            if other.facts != pitch.facts
                || other.rules_events != pitch.rules_events
                || other.calls != pitch.calls
            {
                return Err(format!(
                    "watching changed seed {seed} pitch {}",
                    pitch.play + 1
                ));
            }
        }
        let (ruled, runner, same) = replay(&before, &pitch);
        tally.replay_differs += u64::from(!same);
        let names = |id: u16| {
            let name = g
                .rosters
                .player(id)
                .map_or_else(|| format!("{id:#06x}"), |p| p.full_name());
            if id & 0x80 == 0 {
                name
            } else {
                format!("{} {name}", POS[pos(id)])
            }
        };
        let p = Play {
            seed,
            st: &before,
            pitch: &pitch,
            ruled: &ruled,
            runner: runner.unwrap_or(0),
            ticks: &ticks,
            caps: &caps,
            choices: &choices,
            runs: &runs,
            top_mps: runner.and_then(|id| top_speed(&g, spec.as_ref(), id)),
            names: &names,
        };
        if a.show == Some(pitch.play + 1) {
            tally.shown.push(show(&p));
        }
        let ground = pitch.record.batted.is_some_and(|b| b.1.to_degrees() < 10.0);
        let has = |e: fn(&Event) -> bool| pitch.rules_events.iter().any(e);
        let fair = has(|e| matches!(e, Event::FairFoulDecided { fair: true }));
        let caught = has(|e| matches!(e, Event::Catch { .. }));
        if runner.is_none() || !ground || !fair || caught {
            continue;
        }
        let bunt = pitch.record.bunt.is_some();
        tally.chances.extend(chance(&p, bunt));
        if bunt {
            tally.bunts += 1;
            continue;
        }
        read_play(&p, &mut tally);
    }
    let game = g.finish();
    if let Some(mut plain) = plain {
        // A throw over can end the game, with no pitch after it.
        if plain.step_pitch().is_some() {
            return Err(format!("the plain game of seed {seed} is longer"));
        }
        let plain = plain.finish();
        if game.log != plain.log || game.digest != plain.digest || game.runs != plain.runs {
            return Err(format!("watching changed the log of seed {seed}"));
        }
    }
    Ok(tally)
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut a = Args {
        games: 1,
        ..Args::default()
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag.as_str() {
            "--seed" => a.seed = value()?.parse()?,
            "--games" => a.games = value()?.parse()?,
            "--show" => a.show = Some(value()?.parse()?),
            "--rows" => a.rows = Some(value()?),
            "--chances" => a.chances = Some(value()?),
            "--average" => a.average = true,
            "--verify" => a.verify = true,
            _ => return Err(format!("unknown argument {flag}").into()),
        }
    }
    // One game a thread at a time. Every trace is thread-local, so the games do not meet, and
    // the results are joined in seed order.
    let next = AtomicU64::new(0);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut done: BTreeMap<u64, Tally> = BTreeMap::new();
    std::thread::scope(|s| -> Result<(), String> {
        let work = || -> Result<Vec<(u64, Tally)>, String> {
            let mut mine = Vec::new();
            loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= a.games {
                    return Ok(mine);
                }
                mine.push((a.seed + k, play_game(&a, a.seed + k)?));
            }
        };
        let running: Vec<_> = (0..workers).map(|_| s.spawn(work)).collect();
        for w in running {
            done.extend(w.join().expect("a worker stopped")?);
        }
        Ok(())
    })?;
    let mut all = Tally::default();
    for (_, t) in done {
        all.games += t.games;
        all.pitches += t.pitches;
        all.bunts += t.bunts;
        all.replay_differs += t.replay_differs;
        for k in 0..2 {
            all.no_force[k] += t.no_force[k];
        }
        all.chances.extend(t.chances);
        all.rows.extend(t.rows);
        all.shown.extend(t.shown);
    }
    for s in &all.shown {
        println!("{s}");
    }
    let rows = all.rows.iter().map(|r| &r.json).collect::<Vec<_>>();
    let chances = all.chances.iter().map(|c| &c.json).collect::<Vec<_>>();
    for (path, lines) in [(&a.rows, rows), (&a.chances, chances)] {
        let Some(path) = path else { continue };
        let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
        for line in lines {
            writeln!(file, "{line}")?;
        }
        file.flush()?;
    }
    if a.show.is_none() {
        summary(&a, &all);
    }
    Ok(())
}

fn summary(a: &Args, all: &Tally) {
    println!(
        "{} {} games from seed {}, {} pitches. Bunts left out: {}. Plays whose outs differ when their facts are judged again: {}.",
        all.games,
        if a.average {
            "average-team"
        } else {
            "exhibition"
        },
        a.seed,
        all.pitches,
        all.bunts,
        all.replay_differs
    );
    println!(
        "Played again with recording and traces off: {}",
        if a.verify {
            "every fact, event, call, log and digest is the same"
        } else {
            "not checked (--verify)"
        }
    );
    chance_tables(&all.chances);
    let mut keys: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
    let back = all.rows.iter().filter(|r| !r.for_out).count();
    println!("\nThrows back to second with no out in mind, left out below: {back}");
    println!(
        "Throws to second with no force left, no tries for it: the runner from first was out {}, was past the force {}",
        all.no_force[0], all.no_force[1]
    );
    for r in all.rows.iter().filter(|r| r.for_out) {
        keys.entry(&r.key).or_default().push(r);
    }
    let main = ["SS to 2B", "2B to SS", "SS alone", "2B alone"];
    let order = main
        .iter()
        .copied()
        .chain(keys.keys().copied().filter(|k| !main.contains(k)));
    for key in order {
        let Some(rows) = keys.get(key) else { continue };
        let games: std::collections::BTreeSet<u64> = rows.iter().map(|r| r.seed).collect();
        let two = rows.iter().filter(|r| r.two_out).count();
        println!(
            "\n{key}: {} tries in {} games ({two} with two out, {} with nobody else on, {} both, {} after an earlier throw)",
            rows.len(),
            games.len(),
            rows.iter().filter(|r| r.first_only).count(),
            rows.iter().filter(|r| r.first_only && r.two_out).count(),
            rows.iter().filter(|r| r.again).count()
        );
        let mut ends: BTreeMap<End, (u64, u64)> = BTreeMap::new();
        for r in rows {
            let e = ends.entry(r.end).or_default();
            e.0 += 1;
            e.1 += u64::from(r.came_off);
        }
        for (e, (n, off)) in ends {
            println!(
                "  {:15} {n:6}  {:5.1}%   came off the bag {off}",
                format!("{e:?}"),
                100.0 * n as f64 / rows.len() as f64
            );
        }
        if !main.contains(&key) {
            continue;
        }
        let names: std::collections::BTreeSet<&str> =
            rows.iter().flat_map(|r| r.n.keys().copied()).collect();
        for name in names {
            let mut v: Vec<f64> = rows
                .iter()
                .filter_map(|r| r.n.get(name).copied())
                .filter(|x| x.is_finite())
                .collect();
            v.sort_by(f64::total_cmp);
            let q = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
            if !v.is_empty() {
                println!(
                    "    {name:18} n {:5}  min {:7.3}  10% {:7.3}  50% {:7.3}  90% {:7.3}  max {:7.3}",
                    v.len(),
                    q(0.0),
                    q(0.1),
                    q(0.5),
                    q(0.9),
                    q(1.0)
                );
            }
        }
    }
}

/// A share in per cent, with its count.
fn share(k: usize, n: usize) -> String {
    format!("{k:5} ({:5.1}%)", 100.0 * k as f64 / n.max(1) as f64)
}

/// The smallest, 10%, middle, 90% and largest value.
fn spread(mut v: Vec<f64>) -> String {
    v.sort_by(f64::total_cmp);
    if v.is_empty() {
        return "none".into();
    }
    let q = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
    format!(
        "n {:5}  min {:6.2}  10% {:6.2}  50% {:6.2}  90% {:6.2}  max {:6.2}",
        v.len(),
        q(0.0),
        q(0.1),
        q(0.5),
        q(0.9),
        q(1.0)
    )
}

fn count<K: Ord>(of: &[&Chance], key: impl Fn(&Chance) -> K) -> BTreeMap<K, usize> {
    let mut m = BTreeMap::new();
    for c in of {
        *m.entry(key(c)).or_default() += 1;
    }
    m
}

fn chance_tables(all: &[Chance]) {
    println!("\nGround balls an infielder fielded with a runner on first (#769)");
    let results = ["out_force", "out_other", "adv", "held"];
    println!(
        "  {:34} {:>5}   {}",
        "",
        "n",
        results.map(|r| format!("{r:>14}")).join(" ")
    );
    let line = |name: &str, of: &[&Chance]| {
        let by = count(of, |c| c.result);
        let cells = results.map(|r| share(by.get(r).copied().unwrap_or(0), of.len()));
        println!("  {name:34} {:5}   {}", of.len(), cells.join(" "));
    };
    type Keep = fn(&Chance) -> bool;
    let groups: [(&str, Keep); 7] = [
        ("0-1 out, bunts in", |c| c.outs < 2),
        ("0-1 out", |c| c.outs < 2 && !c.bunt),
        ("2 out", |c| c.outs == 2 && !c.bunt),
        ("first only, 0 out", |c| {
            c.first_only && c.outs == 0 && !c.bunt
        }),
        ("first only, 1 out", |c| {
            c.first_only && c.outs == 1 && !c.bunt
        }),
        ("first only, 2 out", |c| {
            c.first_only && c.outs == 2 && !c.bunt
        }),
        ("others on too, 0-1 out", |c| {
            !c.first_only && c.outs < 2 && !c.bunt
        }),
    ];
    let pick = |keep: &dyn Fn(&Chance) -> bool| all.iter().filter(|c| keep(c)).collect::<Vec<_>>();
    for (name, keep) in groups {
        line(name, &pick(&keep));
    }
    for (who, name) in POS.iter().enumerate().take(7).skip(1) {
        line(
            &format!("0-1 out, fielded by {name}"),
            &pick(&|c| c.outs < 2 && !c.bunt && c.who == who),
        );
    }
    for (name, keep) in groups.into_iter().skip(1) {
        let of = pick(&keep);
        println!("\n{name}: what he did, and what his table said of second when he committed");
        for (act, n) in count(&of, |c| c.act) {
            let these: Vec<&Chance> = of.iter().copied().filter(|c| c.act == act).collect();
            let views = count(&these, |c| c.view)
                .into_iter()
                .map(|(v, n)| format!("{} {n}", view_name(v)))
                .collect::<Vec<_>>();
            println!(
                "  {:16} {}   {}",
                format!("{act:?}"),
                share(n, of.len()),
                views.join(", ")
            );
        }
        if name == "2 out" {
            let n = |r: Replay| of.iter().filter(|c| c.committed == Some(r)).count();
            for (b, to) in [(1, "first"), (2, "second")] {
                println!(
                    "  sent to {to} by the two-out choice and not by the values: {} with a row that names it, {} inferred",
                    n(Replay::Same(Basis::Recorded(b))),
                    n(Replay::Same(Basis::Inferred(b)))
                );
            }
            println!(
                "  the trace cannot say if the two-out choice did it: {}",
                n(Replay::Unknown)
            );
        }
        let gave = of.iter().filter(|c| c.gave_up).count();
        println!("  set off for second with the ball and gave it up: {gave}");
    }
    let early = pick(&|c| c.outs < 2 && !c.bunt);
    let num = |c: &Chance, a: &str, b: &str| c.json[a][b].as_f64();
    let of = early.iter().filter(|c| c.commits.is_some());
    let waits: Vec<f64> = of.clone().filter_map(|c| c.commits?.wait).collect();
    println!(
        "\n0-1 out, a throw to second in his table at the commitment, taken or not: {} of {}. The ball would still get there before the cover man can take it: {}; by {}",
        of.clone().count(),
        early.len(),
        share(waits.iter().filter(|w| **w > 0.02).count(), waits.len()),
        spread(waits.into_iter().filter(|w| *w > 0.02).collect())
    );
    let ran = of.filter(|c| matches!(c.act, Act::CarrySecond | Act::CarrySecondLate));
    println!("  of these he ran there himself: {}", ran.count());
    println!("(he holds the ball for a late cover man, so most of the wait is over by then)");
    println!(
        "\n0-1 out, who covers second: the middle infielder who stood nearer to it when the trace starts, or the other"
    );
    for who in [1, 3, 5] {
        for far in [false, true] {
            let of: Vec<&Chance> = early
                .iter()
                .copied()
                .filter(|c| c.who == who && c.far_man == Some(far))
                .collect();
            let man = if far { "farther" } else { "nearer" };
            line(&format!("fielded by {}, the {man} man", POS[who]), &of);
            let could = of
                .iter()
                .filter_map(|c| num(c, "cover", "canTake"))
                .collect();
            println!("    he can take a throw {}", spread(could));
        }
    }
    near_and_far(&early, &line);
    for (name, keep) in [("any outs", 3), ("0-1 out", 2)] {
        let of = pick(&|c| !c.bunt && c.outs < keep);
        timing(name, &of, &line);
    }
    replays(all);
}

/// Whether the live choice, worked out from the trace, takes the play that he took.
fn replays(all: &[Chance]) {
    let mut rows: BTreeMap<Replay, usize> = BTreeMap::new();
    let mut decided = [0; 3];
    for x in all.iter().flat_map(|c| &c.played) {
        *rows.entry(x.replay).or_default() += 1;
        if let Some((Settled::Recorded(b), rule)) = x.decided {
            decided[match rule {
                Some(Some(r)) if r == b => 0,
                Some(_) => 1,
                None => 2,
            }] += 1;
        }
    }
    println!("\nThe live choice played again on every row of these tables: {rows:?}");
    println!(
        "Rows that name a two-out choice. The rule, worked out without that name, gives the same base on {}, another on {}, and the trace cannot say on {}",
        decided[0], decided[1], decided[2]
    );
}

/// Balls that the pitcher got after the nearer middle infielder had gone for them: by who ended
/// with second.
fn near_and_far(early: &[&Chance], line: &dyn Fn(&str, &[&Chance])) {
    println!(
        "\n0-1 out, fielded by the pitcher, and the nearer middle infielder had gone for the ball: by the man the throw would go to"
    );
    for (name, first_only) in [
        ("all", false),
        ("first only, ball in hand before 1.1 s", true),
    ] {
        println!("  {name}");
        for far in [false, true] {
            let of: Vec<&Chance> = early
                .iter()
                .copied()
                .filter(|c| c.who == 1 && c.near_chased == Some(true) && c.far_man == Some(far))
                .filter(|c| !first_only || c.first_only && c.gather < 1.1)
                .collect();
            line(
                if far {
                    "  the farther man"
                } else {
                    "  the nearer man"
                },
                &of,
            );
            let man = usize::from(far);
            let of_middle = |k: usize, name: &str| {
                let all = of.iter().filter_map(|c| c.json["middle"][k][name].as_f64());
                spread(all.collect())
            };
            let of_it = |f: &dyn Fn(&Chance) -> Option<f64>| {
                spread(of.iter().filter_map(|c| f(c)).collect())
            };
            println!(
                "    nearer man at the start, m    {}",
                of_middle(0, "startM")
            );
            println!(
                "    farther man at the start, m   {}",
                of_middle(1, "startM")
            );
            println!(
                "    nearer man at the gather, m   {}",
                of_middle(0, "gatherM")
            );
            println!(
                "    farther man at the gather, m  {}",
                of_middle(1, "gatherM")
            );
            println!(
                "    gather, s                     {}",
                of_it(&|c| c.json["gather"].as_f64())
            );
            println!(
                "    he could take a throw at, s   {}",
                of_middle(man, "canTake")
            );
            let caution = View::Rejected(Why::PitcherCaution);
            println!(
                "    the pitcher's caution said no {}; he had the job at second at the end {}",
                of.iter().filter(|c| c.view == caution).count(),
                of.iter()
                    .filter(|c| c.json["middle"][man]["hadSecond"] == true)
                    .count()
            );
        }
    }
}

/// His estimates on two clocks against what happened, for throws that he let go for second.
fn timing(name: &str, of: &[&Chance], line: &dyn Fn(&str, &[&Chance])) {
    let threw: Vec<&Chance> = of
        .iter()
        .copied()
        .filter(|c| c.act == Act::ThrowSecond)
        .collect();
    type Table = fn(&Chance) -> &Value;
    type Raw = fn(&Chance) -> Option<Plan>;
    let clocks: [(&str, Table, Raw); 2] = [
        (
            "when he committed",
            |c| &c.json["throwSecond"],
            |c| c.commits,
        ),
        (
            "when he let go",
            |c| &c.json["atRelease"]["throwSecond"],
            |c| c.lets_go,
        ),
    ];
    println!(
        "\nThrows to second, {name}, no bunts: {}. He had committed before the tick of the release on {}",
        threw.len(),
        threw.iter().filter(|c| c.waited).count()
    );
    for (clock, table, raw) in clocks {
        println!(
            "  His estimates {clock} ({} tables)",
            threw.iter().filter(|c| raw(c).is_some()).count()
        );
        let bins = [0.0, 0.3, 0.8, 0.95, 0.99, 1.01];
        for w in bins.windows(2) {
            let of: Vec<&Chance> = threw
                .iter()
                .copied()
                .filter(|c| {
                    let p = raw(c).and_then(|o| o.chance);
                    p.is_some_and(|p| p >= w[0] && p < w[1])
                })
                .collect();
            line(
                &format!("  chance {:.2} to {:.2}", w[0], w[1].min(1.0)),
                &of,
            );
        }
        let miss = |a: fn(&Chance) -> Option<f64>, k: &str, less: f64| {
            let one = |c: &&Chance| Some(a(c)? - (table(c)[k].as_f64()? - less));
            spread(threw.iter().filter_map(one).collect())
        };
        println!(
            "    the out at second less his estimate (without its {} s)  {}",
            chances::OUT_MARGIN_S,
            miss(
                |c| (c.result == "out_force").then(|| c.json["outAt"].as_f64())?,
                "out",
                chances::OUT_MARGIN_S
            )
        );
        println!(
            "    the runner at second, safe, less his estimate          {}",
            miss(|c| c.json["runnerArrived"].as_f64(), "runner", 0.0)
        );
    }
    let gone = of
        .iter()
        .filter(|c| c.elsewhere && c.json["atRelease"].is_object());
    let other = gone.filter_map(|c| {
        Some(c.json["runnerArrived"].as_f64()? - c.json["atRelease"]["runner"].as_f64()?)
    });
    println!(
        "  Throws that he let go for another base: the runner at second, safe, less his estimate when he let go  {}",
        spread(other.collect())
    );
    for (what, k) in [
        ("the fixed top speed of the umpire's margin", "atTop"),
        ("the best speed he was seen to reach", "atPeak"),
    ] {
        let d = threw.iter().filter_map(|c| {
            Some(c.json["fiveOut"]["left"].as_f64()? - c.json["fiveOut"][k].as_f64()?)
        });
        println!(
            "  A runner safe after a throw there, 5 m out: the time he took less the distance over {what}  {}",
            spread(d.collect())
        );
    }
}

fn view_name(v: View) -> String {
    match v {
        View::Chose => "chose second".into(),
        View::Rejected(Why::NoChance) => "rejected, no more than a 30% chance".into(),
        View::Rejected(Why::WorthLess) => "rejected, another play worth more".into(),
        View::Rejected(Why::NearTie) => "rejected, a near tie".into(),
        View::Rejected(Why::TwoOutInferred) => {
            "rejected, the routine out at first (inferred)".into()
        }
        View::Rejected(Why::KeptCarry) => "rejected, he kept his run to another bag".into(),
        View::Rejected(Why::Unexplained) => "rejected, the trace does not say why".into(),
        View::Rejected(Why::TwoOutRoutine) => "rejected, the routine out at first".into(),
        View::Rejected(Why::PitcherCaution) => "rejected, a pitcher under 0.7 s in hand".into(),
        View::ForceOver => "the force was over by then".into(),
        View::NotWeighed => "not in the table when he committed".into(),
        View::NoRecord => "no record".into(),
    }
}
