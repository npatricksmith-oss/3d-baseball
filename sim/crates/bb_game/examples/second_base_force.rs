//! Force plays at second on ground balls with a runner on first: who fed it, who took it, and
//! what the game knew when it made the call (docs/second-base.md). Read only.
//!
//! `--seed 0 --games 24` chooses exhibitions, the games the viewer exports. `--average` plays the
//! average teams of `sim-cli games` instead. `--rows FILE` writes one JSON object a play,
//! `--show PITCH` prints the facts of one pitch (numbered from 1, as in the viewer), and
//! `--verify` plays every game again with recording and every trace off and compares them.
//!
//! The report stops at the force decision. It feeds nothing back: the traces it reads are
//! thread-local sinks, and the rules facts are replayed on a copy of the rules state.
use bb_game::game::{Game, PitchStep};
use bb_game::live::{choice_trace, job_trace, read_trace};
use bb_game::play::base_pos;
use bb_game::running::Action;
use bb_league::exhibition::exhibition;
use bb_math::Vec3;
use bb_rules::{Event, Input, OutKind, PlayState, RulesState, step};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};

const POS: [&str; 10] = ["?", "P", "C", "1B", "2B", "3B", "SS", "LF", "CF", "RF"];
/// The live play's own numbers, repeated here to read its facts (`live.rs`; they are private):
/// the tick, how near second's centre a holder's body counts as a touch, and the pocket.
const DT: f64 = 1.0 / 60.0;
const BAG_TOUCH_M: f64 = 0.6;
/// A glove error up to this holds the ball, m.
const POCKET_M: f64 = 0.06;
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
    /// Chances by first fielder and two out, and what he did first.
    chances: BTreeMap<(usize, bool, &'static str), u64>,
    rows: Vec<Row>,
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
    let two_out = p.pitch.outs_before == 2;
    // Every throw to second while the runner from first was still forced there. The trace names
    // the base and the man it was for.
    let mut throws = 0;
    let mut did = None;
    for (k, r) in p.ruled.iter().enumerate() {
        let Input::BallReleasedFromGlove { t, fielder: by, .. } = r.fact else {
            continue;
        };
        throws += 1;
        let sent = p
            .ticks
            .iter()
            .find(|x| (x.t - t).abs() < DT / 2.0)
            .and_then(|x| x.throw);
        let Some((base, to, relay, _)) = sent else {
            continue;
        };
        if base == 2 && !relay && r.forced {
            let to = (by & !0x7f) | (to as u16 + 1);
            tally.rows.push(p.attempt(k, by, Some(to), throws));
        }
        did = did.or(Some(match base {
            1 => "throw to first",
            2 if r.forced => "throw to second",
            _ => "other throw",
        }));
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
        did = Some("carry to second");
    }
    let forced = p.ruled[first].forced;
    let did = if forced {
        did.unwrap_or("held it or another base")
    } else {
        "no force left"
    };
    *tally
        .chances
        .entry((pos(fielder), two_out, did))
        .or_default() += 1;
}

/// Whether he got the force at second himself before any throw.
fn own_out(p: &Play<'_>, first: usize, fielder: u16) -> bool {
    let held = |r: &&Ruled| !matches!(r.fact, Input::BallReleasedFromGlove { .. });
    p.ruled[first..].iter().take_while(held).any(|r| {
        matches!(r.fact, Input::BaseTouched { agent, base: 2, holding_ball: true, .. } if agent == fielder)
            && r.events.iter().any(|e| matches!(e, Event::RunnerOut { kind: OutKind::Force, base: 2, .. }))
    })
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
}

fn start(a: &Args, seed: u64, record: bool) -> Result<Game, String> {
    if a.average {
        return Ok(Game::new(seed, record));
    }
    let clubs = exhibition(seed).map_err(|e| format!("exhibition {seed}: {e:?}"))?;
    Game::from_spec(seed, record, &clubs.spec).map_err(|e| format!("game {seed}: {e:?}"))
}

fn play_game(a: &Args, seed: u64) -> Result<Tally, String> {
    let mut g = start(a, seed, true)?;
    let mut plain = if a.verify {
        Some(start(a, seed, false)?)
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
        let (action, choices) = choice_trace::capture(|| g.step_action());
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
        if pitch.record.bunt.is_some() {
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
        for (k, n) in t.chances {
            *all.chances.entry(k).or_default() += n;
        }
        all.rows.extend(t.rows);
        all.shown.extend(t.shown);
    }
    for s in &all.shown {
        println!("{s}");
    }
    if let Some(path) = &a.rows {
        let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
        for r in &all.rows {
            writeln!(file, "{}", r.json)?;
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
    println!("\nFair ground balls with a runner on first, by the man who first had the ball");
    // An outfielder picks the ball up after it is through: a hit, not a chance for the force.
    for ((who, two, did), n) in all.chances.iter().filter(|(k, _)| k.0 <= 6) {
        println!(
            "  {:3} {:9} {did:24} {n:6}",
            POS[*who],
            if *two { "two out" } else { "0-1 out" }
        );
    }
    let mut keys: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
    let back = all.rows.iter().filter(|r| !r.for_out).count();
    println!("\nThrows back to second with no out in mind, left out below: {back}");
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
