//! Scorer rulings checked against the text and examples of OBR Rule 9 (the comment in each
//! test names the clause). Each play is built by hand as a serialized play record, so no
//! number here comes from the scorer or the simulation.
//!
//! Review: docs/reviews/2026-11-14-gemini-scorer-review.md. Cases for its findings P1-1 to
//! P1-6 and P2-3 (the rest are in `scorer_cases.rs`, `accounting.rs` and `hand_scored.rs`).
use bb_schema::ev::{self, EventBody};
use bb_stats::scorer::{score_play, Outcome, PlayRuling};
use flatbuffers::{FlatBufferBuilder, UnionWIPOffset, WIPOffset};

const B: u16 = 10; // the batter
const R1: u16 = 11;
const R2: u16 = 12;
const R3: u16 = 13;

#[derive(Clone)]
enum Body {
    Out(u16, u8, ev::OutKind),
    Adv(u16, u8, u8, ev::AdvanceCause),
    Run(u16),
    Dead(ev::DeadBallReason),
    WalkOff,
    CaughtFoul,
    Error(u16),
    RelayError(u16, ev::ErrorKind),
}

#[derive(Clone)]
struct Play {
    result: ev::PaResult,
    /// Evidence is written (an A12 log). False: a log from before it existed.
    evidence: bool,
    /// Runners on at the pitch, batter at base 0.
    runners: Vec<(u16, u8)>,
    first_touch: Option<f64>,
    handler: Option<u16>,
    secured: Option<(u16, f64)>, // fielder, distance from home (m) straight up the middle
    margin: Option<f64>,
    eta: Option<f64>,
    /// (base, release time, attempted out, runner it was meant for)
    throws: Vec<(u8, f64, bool, u16)>,
    carries: Vec<(u8, u16)>,
    touches: Vec<(u16, u8, f64)>,
    /// The batter's running goal logged on every throw.
    goal: u8,
    body: Vec<Body>,
}

impl Play {
    /// A batted ball in play, batter alone on, nobody handled it yet.
    fn bip() -> Self {
        Play { result: ev::PaResult::Unknown, evidence: true, runners: vec![(B, 0)], first_touch: None, handler: None, secured: None, margin: None, eta: None, throws: vec![], carries: vec![], touches: vec![], goal: 0, body: vec![] }
    }
    fn on(mut self, runners: &[(u16, u8)]) -> Self {
        self.runners.extend_from_slice(runners);
        self
    }
    fn touch(mut self, t: f64) -> Self {
        self.first_touch = Some(t);
        self.touches.push((B, 1, t));
        self
    }
    fn handled(mut self, fielder: u16, at_m: f64) -> Self {
        self.handler = Some(fielder);
        self.secured = Some((fielder, at_m));
        self
    }
    fn margin(mut self, m: f64) -> Self {
        self.margin = Some(m);
        self
    }
    fn out(mut self, r: u16, base: u8, k: ev::OutKind) -> Self {
        self.body.push(Body::Out(r, base, k));
        self
    }
    fn adv(mut self, r: u16, from: u8, to: u8, c: ev::AdvanceCause) -> Self {
        self.body.push(Body::Adv(r, from, to, c));
        self
    }
    fn run(mut self, r: u16) -> Self {
        self.body.push(Body::Run(r));
        self
    }
    fn dead(mut self, d: ev::DeadBallReason) -> Self {
        self.body.push(Body::Dead(d));
        self
    }
    fn throw(mut self, base: u8, t: f64, attempted: bool, runner: u16) -> Self {
        self.throws.push((base, t, attempted, runner));
        self
    }
    fn goal(mut self, g: u8) -> Self {
        self.goal = g;
        self
    }
    fn bytes(&self) -> Vec<u8> {
        let mut f = FlatBufferBuilder::new();
        let mut bodies: Vec<(EventBody, WIPOffset<UnionWIPOffset>)> = Vec::new();
        if self.evidence {
            let runners: Vec<_> = self.runners.iter().map(|&(agent, base)| ev::RunnerOnBase::create(&mut f, &ev::RunnerOnBaseArgs { agent, base })).collect();
            let runners = f.create_vector(&runners);
            let throws: Vec<_> = self.throws.iter().map(|&(base, t, attempted_out, runner)| ev::ScorerThrow::create(&mut f, &ev::ScorerThrowArgs { base, t_release: t, attempted_out, runner, batter_goal: self.goal, ..Default::default() })).collect();
            let throws = f.create_vector(&throws);
            let carries: Vec<_> = self.carries.iter().map(|&(base, runner)| ev::ScorerCarry::create(&mut f, &ev::ScorerCarryArgs { base, runner, ..Default::default() })).collect();
            let carries = f.create_vector(&carries);
            let touches: Vec<_> = self.touches.iter().map(|&(runner, base, t)| ev::ScorerTouch::create(&mut f, &ev::ScorerTouchArgs { runner, base, t })).collect();
            let touches = f.create_vector(&touches);
            let at = self.secured.map(|(_, d)| bb_schema::vec3d([0.0, d, 0.0]));
            let e = ev::ScorerEvidence::create(
                &mut f,
                &ev::ScorerEvidenceArgs {
                    batter: B,
                    runners: Some(runners),
                    has_first_touch: self.first_touch.is_some(),
                    first_touch_s: self.first_touch.unwrap_or_default(),
                    has_handling: self.handler.is_some(),
                    first_handler: self.handler.unwrap_or_default(),
                    has_secured: self.secured.is_some(),
                    reference_fielder: self.secured.map(|s| s.0).unwrap_or_default(),
                    secured_at: at.as_ref(),
                    has_margin: self.margin.is_some(),
                    clean_play_margin_s: self.margin.unwrap_or_default(),
                    has_batter_eta: self.eta.is_some(),
                    batter_eta_s: self.eta.unwrap_or_default(),
                    throws: Some(throws),
                    carries: Some(carries),
                    touches: Some(touches),
                    ..Default::default()
                },
            );
            bodies.push((EventBody::ScorerEvidence, e.as_union_value()));
        }
        let mut walk_off = false;
        for b in &self.body {
            match *b {
                Body::Out(runner, base, kind) => bodies.push((EventBody::RunnerOut, ev::RunnerOut::create(&mut f, &ev::RunnerOutArgs { runner, base, kind, ..Default::default() }).as_union_value())),
                Body::Adv(runner, from, to, cause) => bodies.push((EventBody::RunnerAdvanced, ev::RunnerAdvanced::create(&mut f, &ev::RunnerAdvancedArgs { runner, from_base: from, to_base: to, cause, ..Default::default() }).as_union_value())),
                Body::Run(runner) => bodies.push((EventBody::RunScored, ev::RunScored::create(&mut f, &ev::RunScoredArgs { runner, ..Default::default() }).as_union_value())),
                Body::Dead(reason) => bodies.push((EventBody::BallDead, ev::BallDead::create(&mut f, &ev::BallDeadArgs { reason }).as_union_value())),
                Body::WalkOff => walk_off = true,
                Body::RelayError(runner, error_kind) => bodies.push((
                    EventBody::ScorerRuling,
                    ev::ScorerRuling::create(
                        &mut f,
                        &ev::ScorerRulingArgs {
                            kind: ev::RulingKind::Error,
                            runner,
                            error_kind,
                            error_agent: 0x183,
                            ..Default::default()
                        },
                    )
                    .as_union_value(),
                )),
                Body::Error(runner) => bodies.push((
                    EventBody::ScorerRuling,
                    ev::ScorerRuling::create(
                        &mut f,
                        &ev::ScorerRulingArgs {
                            kind: ev::RulingKind::Error,
                            runner,
                            ..Default::default()
                        },
                    )
                    .as_union_value(),
                )),
                Body::CaughtFoul => bodies.push((
                    EventBody::BattedBallRuling,
                    ev::BattedBallRuling::create(
                        &mut f,
                        &ev::BattedBallRulingArgs {
                            fair_foul: ev::FairFoul::Foul,
                            caught: true,
                            ..Default::default()
                        },
                    )
                    .as_union_value(),
                )),
            }
        }
        bodies.push((EventBody::PlateAppearanceEnded, ev::PlateAppearanceEnded::create(&mut f, &ev::PlateAppearanceEndedArgs { batter: B, result: self.result, ..Default::default() }).as_union_value()));
        if walk_off {
            bodies.push((EventBody::GameEnded, ev::GameEnded::create(&mut f, &ev::GameEndedArgs { reason: ev::GameEndReason::WalkOff, ..Default::default() }).as_union_value()));
        }
        let es: Vec<_> = bodies.into_iter().enumerate().map(|(i, (ty, b))| ev::Event::create(&mut f, &ev::EventArgs { seq: i as u32, body_type: ty, body: Some(b), ..Default::default() })).collect();
        let es = f.create_vector(&es);
        let p = ev::PlayRecord::create(&mut f, &ev::PlayRecordArgs { play_index: 1, events: Some(es) });
        f.finish(p, None);
        f.finished_data().to_vec()
    }
    fn judge(&self, outs_before: u32) -> PlayRuling {
        let bytes = self.bytes();
        score_play(flatbuffers::root::<ev::PlayRecord>(&bytes).unwrap(), outs_before, 0.15).unwrap()
    }
}

use ev::AdvanceCause as Cause;
use ev::OutKind as Kind;

// ---- P1-1: RBI and OBR 9.04 --------------------------------------------------------------

// 9.08(d): a sacrifice fly is scored when a runner scores after a caught fly with fewer than
// two out; 9.04(a)(1) credits the batter an RBI for it. A second out made on the bases (here
// the runner from first tagged out trying for second) does not take it away: 9.04(b)(1)
// withholds the RBI only for a force or reverse-force double play.
#[test]
fn sacrifice_fly_with_a_second_out_on_the_bases_keeps_the_rbi() {
    let p = Play::bip().on(&[(R1, 1), (R3, 3)]).handled(0x188, 75.0)
        .out(B, 0, Kind::FlyOut).run(R3).out(R1, 2, Kind::Tag);
    let r = p.judge(0);
    assert_eq!((r.outcome, r.sacrifice_fly, r.rbi), (Outcome::Out, true, 1));
    assert!(!r.ground_double_play);
}

// 9.04(a)(1): a run that scores on a safe hit is an RBI; 9.04(b)(1) makes no exception for
// runners put out on the bases afterwards.
#[test]
fn a_hit_that_scores_a_run_keeps_the_rbi_when_two_are_put_out_on_the_bases() {
    let p = Play::bip().on(&[(R2, 2), (R3, 3)]).handled(0x187, 70.0).touch(4.5).margin(-0.6)
        .run(R3).out(R2, 4, Kind::Tag).out(B, 2, Kind::Tag);
    let r = p.judge(0);
    assert_eq!((r.outcome, r.rbi), (Outcome::Hit(1), 1));
}

// 9.04(b)(1): no RBI when the batter grounds into a force double play.
#[test]
fn a_force_double_play_takes_the_rbi_away() {
    let p = Play::bip().on(&[(R1, 1), (R2, 2), (R3, 3)]).handled(0x186, 25.0)
        .run(R3).out(R2, 3, Kind::Force).out(B, 1, Kind::Force);
    // Bases loaded: R3 forced home too; the run scores before the two forces are made.
    assert_eq!(p.judge(0).rbi, 0);
    // The same ruling is the statistics' GIDP (`bb_stats::game` counts this field).
    assert!(p.judge(0).ground_double_play);
}

// 9.04(b)(1): nor for a reverse-force double play: the first baseman steps on first (the batter
// is out), then tags R1, who was forced until the batter was put out.
#[test]
fn a_reverse_force_double_play_takes_the_rbi_away() {
    let p = Play::bip().on(&[(R1, 1), (R3, 3)]).handled(0x183, 27.0)
        .run(R3).out(B, 1, Kind::Force).out(R1, 2, Kind::Tag);
    assert_eq!(p.judge(0).rbi, 0);
    assert!(p.judge(0).ground_double_play);
}

// 9.04(b)(1) comment: a second out on a runner who was not forced (R2 caught off third with no
// one on first) is no force double play: the run that scored on the ground out is an RBI.
#[test]
fn a_ground_out_with_a_second_out_on_an_unforced_runner_keeps_the_rbi() {
    let p = Play::bip().on(&[(R2, 2), (R3, 3)]).handled(0x185, 25.0)
        .run(R3).out(B, 1, Kind::Force).out(R2, 3, Kind::Tag);
    assert_eq!(p.judge(0).rbi, 1);
    // Two outs, one of them a force, and still no GIDP: the second runner was not forced.
    // (The statistics once counted this one with a looser test of their own.)
    assert!(!p.judge(0).ground_double_play);
}

// ---- P1-2: a throw out of play (OBR 5.06(b)(3)(D), 9.04(a), 9.08(d)) --------------------

// A runner who had touched home before the throw went out of play scored on the play; the
// engine writes his RunScored after BallDead, but the run is his and the batter's RBI. The
// runner from second, who scores only because bases were awarded, is not an RBI (9.04(a):
// "unaided by an error"; 9.12: the award follows a wild throw).
#[test]
fn runs_scored_before_a_throw_went_out_of_play_are_still_rbi() {
    let mut p = Play::bip().on(&[(R2, 2), (R3, 3)]).handled(0x186, 25.0).touch(4.4).margin(-0.5)
        .throw(1, 3.2, true, B)
        .dead(ev::DeadBallReason::OutOfPlay)
        .adv(R3, 3, 4, Cause::Award).run(R3).adv(R2, 2, 4, Cause::Award).run(R2);
    p.touches.push((R3, 4, 2.9)); // R3 crossed the plate before the throw
    let r = p.judge(0);
    assert_eq!(r.outcome, Outcome::Hit(1));
    assert_eq!(r.rbi, 1, "R3's run (touched home at 2.9 s) counts, R2's (an award) does not");
}

// 9.08(d): a sacrifice fly needs a run scored without the help of an error. A runner who
// scores only because a throw went out of play is no sacrifice fly and no RBI.
#[test]
fn a_run_given_by_an_errant_throw_is_not_a_sacrifice_fly() {
    let p = Play::bip().on(&[(R2, 2)]).handled(0x188, 75.0)
        .out(B, 0, Kind::FlyOut).throw(3, 6.0, true, R2).dead(ev::DeadBallReason::OutOfPlay)
        .adv(R2, 2, 4, Cause::Award).run(R2);
    let r = p.judge(0);
    assert_eq!((r.sacrifice_fly, r.rbi), (false, 0));
}

// 9.04(a)(1): a run that would have scored on the hit anyway is an RBI even if a wild throw
// also awarded it. Runner on third, single: third + one base = home.
#[test]
fn a_run_the_hit_would_have_scored_is_an_rbi_even_when_the_award_scores_it() {
    let p = Play::bip().on(&[(R3, 3)]).handled(0x187, 70.0).touch(4.5).margin(-0.6)
        .throw(2, 5.0, true, B).dead(ev::DeadBallReason::OutOfPlay)
        .adv(R3, 3, 4, Cause::Award).run(R3);
    let r = p.judge(0);
    assert_eq!((r.outcome, r.rbi), (Outcome::Hit(1), 1));
}

// ---- P1-3: a wild throw to first on a hit (9.05(a)(1), 9.12(a)(1)) --------------------

// 9.05(a)(1): a batter who reaches first on a fair ball he would have reached anyway is credited
// with a hit, even if the fielder's throw then goes wild. The reference throw to first would
// have been 0.35 s late: an infield hit; the wild throw is the fielder's error (not ruled yet)
// and gives the batter nothing in the hit's value.
#[test]
fn an_infield_hit_followed_by_a_wild_throw_is_still_a_hit() {
    let p = Play::bip().handled(0x186, 25.0).margin(-0.35)
        .throw(1, 3.1, true, B).dead(ev::DeadBallReason::OutOfPlay).adv(B, 0, 2, Cause::Award);
    assert_eq!(p.judge(0).outcome, Outcome::Hit(1), "the batter beat the ordinary throw");
    // The same, with his touch of first logged before the ball went dead.
    assert_eq!(p.clone().touch(4.2).judge(0).outcome, Outcome::Hit(1));
}

// 9.12(a)(1): had the ordinary throw retired him (it would have been 0.30 s early), the bases
// come from the thrower's error: he reaches on an error, no hit.
#[test]
fn a_wild_throw_that_beat_a_play_the_batter_would_have_lost_is_no_hit() {
    let p = Play::bip().handled(0x186, 25.0).margin(0.30)
        .throw(1, 3.1, true, B).dead(ev::DeadBallReason::OutOfPlay).adv(B, 0, 2, Cause::Award);
    assert_eq!(p.judge(0).outcome, Outcome::ReachedOnThrowAward);
}

// ---- P1-4: walk-off hits (9.06(f)) ----------------------------------------------------------

// The game ends when the winning run scores, before the batter has touched first, with none
// out. He is not charged an out: the safe hit that drove in the winning run is his, at least a
// single. The scorer reads where he was running (batter_eta).
#[test]
fn a_walk_off_single_before_the_batter_reaches_first_is_a_hit() {
    let mut p = Play::bip().on(&[(R3, 3)]).handled(0x187, 70.0).margin(-0.5).run(R3);
    p.body.push(Body::WalkOff);
    p.eta = Some(4.4);
    let r = p.judge(0);
    assert_eq!((r.outcome, r.rbi), (Outcome::Hit(1), 1));
}

// 9.06(f): a walk-off hit is worth only as many bases as the runner who scores the winning run
// advances, and only if the batter runs that far. R2 scores (two bases): a batter who reached
// third (he touched all three) is credited with a double.
#[test]
fn a_walk_off_hit_is_worth_the_winning_runners_bases() {
    let mut p = Play::bip().on(&[(R2, 2)]).handled(0x188, 85.0).margin(-1.0)
        .touch(4.0).run(R2);
    p.touches.push((B, 2, 5.4));
    p.touches.push((B, 3, 6.8));
    p.body.push(Body::WalkOff);
    assert_eq!(p.judge(1).outcome, Outcome::Hit(2));
    // And the same for the runner from third: one base, a single.
    let mut q = Play::bip().on(&[(R3, 3)]).handled(0x188, 85.0).margin(-1.0).touch(4.0).run(R3);
    q.touches.push((B, 2, 5.4));
    q.body.push(Body::WalkOff);
    assert_eq!(q.judge(1).outcome, Outcome::Hit(1));
}

// 9.06(g): a home run in the last half-inning counts in full (every runner and the batter).
#[test]
fn a_walk_off_home_run_counts_in_full() {
    let mut p = Play::bip().on(&[(R2, 2)]).run(R2).run(B);
    p.result = ev::PaResult::HomeRun;
    p.body.push(Body::WalkOff);
    let r = p.judge(0);
    assert_eq!((r.outcome, r.rbi), (Outcome::Hit(4), 2));
}

// ---- P1-5: putouts of preceding runners (9.05(b)(2)) ----------------------------------------

// 9.05(b)(2): no hit when a runner is called out for failing to touch the first base to which he
// is advancing, whoever handled the ball (here an outfielder).
#[test]
fn an_appeal_out_at_the_next_base_denies_the_hit() {
    let p = Play::bip().on(&[(R1, 1)]).handled(0x188, 70.0).touch(4.5).margin(-0.4)
        .out(R1, 2, Kind::Appeal);
    assert_eq!(p.judge(0).outcome, Outcome::FieldersChoice);
}

// 9.05(b)(3): an infielder's putout of a runner advancing one base is no hit (existing case,
// here with the runner's two-base try, which is: a hit) ----
#[test]
fn a_runner_thrown_out_going_for_two_bases_by_an_infielder_does_not_cost_the_hit() {
    let p = Play::bip().on(&[(R1, 1)]).handled(0x186, 25.0).touch(4.5).margin(-0.4)
        .out(R1, 3, Kind::Tag);
    assert_eq!(p.judge(0).outcome, Outcome::Hit(1));
}

// ---- P1-6: whom the defense played on ---------------------------------------------------------

// 9.05(a)(6) needs a preceding runner. A throw to second meant for the batter-runner himself,
// bases empty, is no fielder's choice.
#[test]
fn a_play_on_the_batter_runner_is_not_a_fielders_choice() {
    let p = Play::bip().handled(0x187, 60.0).touch(4.5).margin(0.20)
        .throw(2, 5.2, true, B);
    assert_eq!(p.judge(0).outcome, Outcome::Hit(1));
}

// The same for a carry at the batter-runner.
#[test]
fn a_carry_at_the_batter_runner_is_not_a_fielders_choice() {
    let mut p = Play::bip().handled(0x187, 60.0).touch(4.5).margin(0.20);
    p.carries.push((2, B));
    assert_eq!(p.judge(0).outcome, Outcome::Hit(1));
}

// A throw at a preceding runner only after the batter has touched first (he was safe on his own
// legs: no choice was made over him).
#[test]
fn a_throw_at_a_runner_after_the_batter_was_safe_at_first_is_not_a_choice() {
    let p = Play::bip().on(&[(R2, 2)]).handled(0x186, 25.0).touch(4.5).margin(0.30)
        .throw(3, 5.0, true, R2);
    assert_eq!(p.judge(0).outcome, Outcome::Hit(1));
}

// ... and one made while the batter was still running, which the ordinary throw to first would
// have beaten by more than 0.15 s, is the choice 9.05(a)(6) describes.
#[test]
fn a_throw_at_a_preceding_runner_over_a_batter_who_would_have_been_out_is_a_choice() {
    let p = Play::bip().on(&[(R2, 2)]).handled(0x186, 25.0).touch(4.5).margin(0.30)
        .throw(3, 3.0, true, R2);
    assert_eq!(p.judge(0).outcome, Outcome::FieldersChoice);
}

// 9.06(b): a throw at the batter-runner at second does not cap his triple.
#[test]
fn a_throw_at_the_batter_runner_does_not_cap_his_triple() {
    let mut p = Play::bip().handled(0x188, 95.0).touch(4.6).margin(-1.0)
        .throw(2, 5.3, true, B);
    p.touches.push((B, 2, 6.8));
    p.touches.push((B, 3, 8.4));
    assert_eq!(p.judge(0).outcome, Outcome::Hit(3));
}

// ---- P2-3 and 9.08(d): logs from before the evidence ----------------------------------------

// A fly out with a run in a log that has no evidence: whether it was a sacrifice fly cannot be
// told, so the scorer says so instead of charging an at-bat.
#[test]
fn an_old_log_fly_out_with_a_run_is_not_ruled_an_at_bat() {
    let mut p = Play::bip().on(&[(R3, 3)]).out(B, 0, Kind::FlyOut).run(R3);
    p.evidence = false;
    assert_eq!(p.judge(0).outcome, Outcome::Undetermined);
}

#[test]
fn a_tag_while_stretching_preserves_hit_credit_in_old_logs() {
    for (result, bases) in [
        (ev::PaResult::Single, 1),
        (ev::PaResult::Double, 2),
        (ev::PaResult::Triple, 3),
    ] {
        let mut p = Play::bip().out(B, bases + 1, Kind::Tag);
        p.result = result;
        // Modern log explicitly says first was never reached.
        assert_eq!(p.judge(0).outcome, Outcome::Out);
        p.runners.clear();
        for has_table in [true, false] {
            p.evidence = has_table;
            p.result = result;
            assert_eq!(p.judge(0).outcome, Outcome::Hit(bases));
            p.result = ev::PaResult::Unknown;
            assert_eq!(p.judge(0).outcome, Outcome::Undetermined);
        }
    }
}

// Evidence written with the first four fields only (no runner list): `has_first_touch` reads as
// false, which must not read as "the batter never reached first".
#[test]
fn an_early_evidence_table_does_not_turn_hits_into_outs() {
    let mut p = Play::bip();
    p.runners.clear();
    let r = p.judge(0);
    assert_eq!(r.outcome, Outcome::Undetermined);
}

// ---- 9.08(d): who handled the ball ------------------------------------------------------------

// "handled by an outfielder or an infielder running in the outfield": an outfielder who takes a
// shallow fly in on the grass has a sacrifice fly; a second baseman who catches one in the
// infield does not.
#[test]
fn a_shallow_fly_caught_by_an_outfielder_is_a_sacrifice_fly_one_by_an_infielder_is_not() {
    let by_of = Play::bip().on(&[(R3, 3)]).handled(0x188, 30.0).out(B, 0, Kind::FlyOut).run(R3);
    assert!(by_of.judge(0).sacrifice_fly);
    let by_if = Play::bip().on(&[(R3, 3)]).handled(0x184, 30.0).out(B, 0, Kind::FlyOut).run(R3);
    assert!(!by_if.judge(0).sacrifice_fly);
    // An infielder who runs out and takes it in the outfield: sacrifice fly again.
    let running_out = Play::bip().on(&[(R3, 3)]).handled(0x184, 60.0).out(B, 0, Kind::FlyOut).run(R3);
    assert!(running_out.judge(0).sacrifice_fly);
}

// ---- Codex unreviewed-merges review (2026-11-14), scorer findings -------------------------

// P1-1, 9.06(b): "when a batter-runner, having reached first safely, takes an extra base on a
// throw to another base he is credited with a single" (the rule's example: a single to right,
// the throw goes to third on a runner and the batter takes second). He touched first at 4.0 s;
// the throw at R1 left at 5.0 s with his goal still first.
#[test]
fn a_batter_safe_at_first_who_takes_second_on_a_throw_at_another_runner_has_a_single() {
    let mut p = Play::bip().on(&[(R1, 1)]).handled(0x189, 80.0).touch(4.0).margin(-1.0).goal(1)
        .throw(3, 5.0, true, R1).adv(R1, 1, 3, Cause::Hit);
    p.touches.push((B, 2, 7.0));
    p.body.push(Body::Adv(B, 0, 2, Cause::Hit));
    assert_eq!(p.judge(0).outcome, Outcome::Hit(1));
    p.result = ev::PaResult::Double;
    assert_eq!(p.judge(0).outcome, Outcome::Hit(1));
}

// ... but a double he was already running out when the throw left stands: his goal at release
// was second.
#[test]
fn a_double_already_in_progress_when_the_throw_left_is_still_a_double() {
    let mut p = Play::bip().on(&[(R1, 1)]).handled(0x189, 95.0).touch(4.0).margin(-1.0).goal(2)
        .throw(3, 5.0, true, R1);
    p.touches.push((B, 2, 6.6));
    assert_eq!(p.judge(0).outcome, Outcome::Hit(2));
    p.result = ev::PaResult::Double;
    assert_eq!(p.judge(0).outcome, Outcome::Hit(2));
}

// P1-2, 9.05(a)(1)/9.12(a)(1): a hit earned before a later throw to first goes out of play
// stays a hit; the award is no part of its value. A return throw at 6.0 s after he touched
// first at 4.0 s (an ordinary throw would have been 0.30 s early at the time of the play).
#[test]
fn a_return_throw_out_of_play_after_the_batter_was_safe_at_first_does_not_erase_the_hit() {
    let p = Play::bip().handled(0x186, 25.0).margin(0.30).touch(4.0)
        .throw(1, 6.0, false, B).dead(ev::DeadBallReason::OutOfPlay).adv(B, 0, 2, Cause::Award);
    assert_eq!(p.judge(0).outcome, Outcome::Hit(1));
}

// The desperation throw leaves before he touches first: that one is the thrower's, still.
#[test]
fn a_desperation_throw_out_of_play_before_first_still_gives_no_hit() {
    let p = Play::bip().handled(0x186, 25.0).margin(0.30).touch(4.2)
        .throw(1, 3.1, true, B).dead(ev::DeadBallReason::OutOfPlay).adv(B, 0, 2, Cause::Award);
    assert_eq!(p.judge(0).outcome, Outcome::ReachedOnThrowAward);
}

// P1-3, 9.08(d): the outfielder / infielder-in-the-outfield condition holds in foul territory
// too. A catcher's foul catch with a runner tagging and scoring is an ordinary out and an RBI,
// no sacrifice fly; an outfielder's foul catch is one.
#[test]
fn a_foul_caught_by_the_catcher_is_not_a_sacrifice_fly() {
    let mut c = Play::bip().on(&[(R3, 3)]).handled(0x182, 10.0).out(B, 0, Kind::FlyOut).run(R3);
    c.body.push(Body::CaughtFoul);
    let r = c.judge(0);
    assert!(!r.sacrifice_fly);
    assert_eq!(r.rbi, 1);
    let mut f = Play::bip().on(&[(R3, 3)]).handled(0x184, 30.0).out(B, 0, Kind::FlyOut).run(R3);
    f.body.push(Body::CaughtFoul);
    assert!(!f.judge(0).sacrifice_fly, "an infielder in the infield");
    let mut o = Play::bip().on(&[(R3, 3)]).handled(0x189, 80.0).out(B, 0, Kind::FlyOut).run(R3);
    o.body.push(Body::CaughtFoul);
    assert!(o.judge(0).sacrifice_fly);
}

// P2-1, 9.06(f): the walk-off limit applies whatever form the hit arrives in: a ground-rule
// double award, a record already ruled a double, a triple. The winning runner from third
// advanced one base.
#[test]
fn the_walk_off_cap_covers_every_form_of_hit_record() {
    let mut award = Play::bip().on(&[(R3, 3)]).run(R3).adv(B, 0, 2, Cause::Award);
    award.body.push(Body::WalkOff);
    assert_eq!(award.judge(0).outcome, Outcome::Hit(1));
    for result in [ev::PaResult::Double, ev::PaResult::Triple] {
        let mut p = Play::bip().on(&[(R3, 3)]).run(R3);
        p.result = result;
        p.body.push(Body::WalkOff);
        assert_eq!(p.judge(0).outcome, Outcome::Hit(1), "{result:?}");
    }
    // From second, two bases: a recorded triple is a double; a recorded double stands.
    let mut t = Play::bip().on(&[(R2, 2)]).run(R2);
    t.result = ev::PaResult::Triple;
    t.body.push(Body::WalkOff);
    assert_eq!(t.judge(0).outcome, Outcome::Hit(2));
}

// P2-2, 9.05(b)(2): the appeal denies the hit only for a runner forced to advance by the batter
// becoming a runner. R2 alone is not forced (first was empty).
#[test]
fn an_appeal_out_of_an_unforced_runner_does_not_deny_the_hit() {
    let p = Play::bip().on(&[(R2, 2)]).handled(0x188, 70.0).touch(4.5).margin(-0.4)
        .out(R2, 3, Kind::Appeal);
    assert_eq!(p.judge(0).outcome, Outcome::Hit(1));
    // R1 and R2: R2 is forced (first is occupied by R1) and the appeal at third denies it.
    let q = Play::bip().on(&[(R1, 1), (R2, 2)]).handled(0x188, 70.0).touch(4.5).margin(-0.4)
        .out(R2, 3, Kind::Appeal);
    assert_eq!(q.judge(0).outcome, Outcome::FieldersChoice);
}

// A destination is not a target. Even a large margin cannot turn a routine
// return, a missing runner, or a second play after trying first into a choice.
#[test]
fn a_failed_choice_needs_a_real_initial_play_on_a_runner_ahead() {
    let base = Play::bip().handled(0x186, 25.0).touch(4.5).margin(0.6);
    assert_eq!(
        base.clone().throw(2, 2.0, true, 0).judge(0).outcome,
        Outcome::Hit(1)
    );
    let p = base.on(&[(R1, 1)]);
    for hit in [
        p.clone(),
        p.clone().throw(2, 2.0, true, 0),
        p.clone().throw(2, 2.0, false, R1),
        p.clone().throw(2, 2.0, true, R2),
        p.clone().throw(1, 2.0, true, B).throw(2, 3.5, true, R1),
    ] {
        assert_eq!(hit.judge(0).outcome, Outcome::Hit(1));
    }
    let mut carry = p.clone();
    carry.carries.push((2, 0));
    assert_eq!(carry.judge(0).outcome, Outcome::Hit(1));
    let mut carry = p;
    carry.carries.push((2, R1));
    assert_eq!(carry.judge(0).outcome, Outcome::FieldersChoice);
}

// 9.05(b)(1): a force denies the hit even for a ball through the infield.
// The runner's out and the batter's safe arrival are two distinct facts.
#[test]
fn a_force_never_gives_a_hit_and_a_choice_requires_a_safe_batter() {
    let p = Play::bip()
        .on(&[(R1, 1)])
        .handled(0x189, 62.0)
        .margin(-1.0)
        .out(R1, 2, Kind::Force);
    assert_eq!(p.judge(2).outcome, Outcome::Out);
    assert_eq!(
        p.clone().out(B, 1, Kind::Force).judge(0).outcome,
        Outcome::Out
    );
    let mut safe = p.touch(4.2);
    for result in [
        ev::PaResult::Unknown,
        ev::PaResult::Single,
        ev::PaResult::ForceOut,
    ] {
        safe.result = result;
        assert_eq!(safe.judge(0).outcome, Outcome::FieldersChoice);
    }
    safe.result = ev::PaResult::FieldersChoice;
    assert_eq!(safe.out(B, 2, Kind::Tag).judge(0).outcome, Outcome::Out);
}

#[test]
fn a_force_followed_by_a_relay_out_of_play_can_award_the_batter_first() {
    let p = Play::bip()
        .on(&[(R1, 1)])
        .margin(0.4)
        .throw(2, 2.0, true, R1)
        .out(R1, 2, Kind::Force)
        .throw(1, 3.1, true, B)
        .dead(ev::DeadBallReason::OutOfPlay);
    assert_eq!(
        p.clone().adv(B, 0, 2, Cause::Award).judge(0).outcome,
        Outcome::ReachedOnThrowAward
    );
    assert_eq!(
        p.touch(3.0).adv(B, 0, 3, Cause::Award).judge(0).outcome,
        Outcome::FieldersChoice
    );
}

#[test]
fn a_batter_appeal_limits_hit_credit_to_bases_legally_touched_before_the_miss() {
    let mut p = Play::bip().touch(4.0);
    p.touches.push((B, 3, 10.0));
    assert_eq!(
        p.clone().out(B, 2, Kind::Appeal).judge(0).outcome,
        Outcome::Hit(1)
    );
    assert_eq!(
        p.clone().out(B, 3, Kind::Appeal).judge(0).outcome,
        Outcome::Hit(1)
    );
    p.touches = vec![(B, 1, 4.0), (B, 2, 7.0)];
    p.result = ev::PaResult::Double;
    assert_eq!(
        p.clone().out(B, 3, Kind::Appeal).judge(0).outcome,
        Outcome::Hit(2)
    );
    p.evidence = false;
    assert_eq!(
        p.clone().out(B, 3, Kind::Appeal).judge(0).outcome,
        Outcome::Hit(2)
    );
    assert_eq!(p.out(B, 1, Kind::Appeal).judge(0).outcome, Outcome::Out);
}

#[test]
fn prelabelled_choice_cannot_override_batter_out_hit_or_error() {
    let mut p = Play::bip().handled(0x185, 25.0).margin(0.4);
    p.result = ev::PaResult::FieldersChoice;
    assert_eq!(
        p.clone().out(B, 1, Kind::Force).judge(0).outcome,
        Outcome::Out
    );
    assert_eq!(p.clone().touch(4.0).judge(0).outcome, Outcome::Hit(1));
    let mut choice = p.on(&[(R1, 1)]).touch(4.0).throw(2, 2.0, true, R1);
    assert_eq!(choice.judge(0).outcome, Outcome::FieldersChoice);
    assert_eq!(choice.judge(0).choice_base, Some(2));
    assert_eq!(
        choice.clone().adv(B, 0, 1, Cause::Error).judge(0).outcome,
        Outcome::ReachedOnError
    );
    assert_eq!(
        choice
            .clone()
            .margin(-0.4)
            .adv(R1, 1, 2, Cause::Error)
            .judge(0)
            .outcome,
        Outcome::ReachedOnError
    );
    let mut ruled = choice.clone();
    ruled.body.push(Body::Error(B));
    assert_eq!(ruled.judge(0).outcome, Outcome::ReachedOnError);
    choice.result = ev::PaResult::ReachedOnError;
    assert_eq!(choice.judge(0).outcome, Outcome::ReachedOnError);
}

#[test]
fn only_a_one_base_infield_tag_costs_the_batter_his_hit() {
    let p = Play::bip()
        .on(&[(R2, 2)])
        .handled(0x185, 25.0)
        .touch(4.0)
        .margin(-0.5);
    assert_eq!(
        p.clone().out(R2, 2, Kind::Tag).judge(0).outcome,
        Outcome::FieldersChoice
    );
    assert_eq!(
        p.clone().out(R2, 3, Kind::Tag).judge(0).outcome,
        Outcome::FieldersChoice
    );
    for k in [Kind::Appeal, Kind::Passing, Kind::RunnerHitByBattedBall] {
        assert_eq!(p.clone().out(R2, 3, k).judge(0).outcome, Outcome::Hit(1));
    }
    let mut deflected = p.out(R2, 3, Kind::Tag);
    deflected.secured = Some((0x187, 60.0));
    assert_eq!(deflected.judge(0).outcome, Outcome::Hit(1));
}

// 9.06(b): the batter has already earned a single. A later extra base on
// someone else's play changes neither the single nor the choice count.
#[test]
fn extra_bases_on_a_throw_or_error_are_not_part_of_the_hit() {
    for cause in [Cause::OnThrow, Cause::Error] {
        let mut p = Play::bip()
            .on(&[(R2, 2)])
            .handled(0x187, 65.0)
            .touch(4.0)
            .adv(B, 0, 1, Cause::Hit)
            .adv(B, 1, 2, cause);
        p.touches.push((B, 2, 7.0));
        assert_eq!(p.judge(0).outcome, Outcome::Hit(1));
        p.result = ev::PaResult::Double;
        assert_eq!(p.judge(0).outcome, Outcome::Hit(1));
    }
}

#[test]
fn putout_at_home_limits_the_hit_to_a_double_even_if_an_error_saves_the_runner() {
    let p = Play::bip()
        .on(&[(R2, 2)])
        .handled(0x189, 95.0)
        .touch(4.1)
        .margin(-1.0)
        .goal(3)
        .throw(4, 4.5, true, R2)
        .adv(B, 0, 3, Cause::Hit);
    assert_eq!(
        p.clone().out(R2, 4, Kind::Tag).judge(0).outcome,
        Outcome::Hit(2)
    );
    assert_eq!(
        p.clone().adv(R2, 3, 4, Cause::Error).judge(0).outcome,
        Outcome::Hit(2)
    );
    assert_eq!(p.judge(0).outcome, Outcome::Hit(3));
}

#[test]
fn interference_is_not_a_choice_and_depends_on_the_play_at_first() {
    let p = Play::bip()
        .on(&[(R2, 2)])
        .handled(0x186, 25.0)
        .touch(4.0)
        .out(R2, 3, Kind::Interference);
    assert_eq!(p.clone().margin(-0.3).judge(0).outcome, Outcome::Hit(1));
    assert_eq!(p.margin(0.5).judge(0).outcome, Outcome::Out);
}

#[test]
fn a_recorded_safe_advance_preserves_a_pre_evidence_choice() {
    let mut p = Play::bip().out(R1, 2, Kind::Force);
    p.evidence = false;
    p.result = ev::PaResult::FieldersChoice;
    assert_eq!(p.judge(2).outcome, Outcome::Out);
    let safe = p.adv(B, 0, 1, Cause::FieldersChoice);
    assert_eq!(safe.judge(0).outcome, Outcome::FieldersChoice);
    assert_eq!(safe.out(B, 2, Kind::Tag).judge(0).outcome, Outcome::Out);
}

#[test]
fn an_old_log_keeps_a_recorded_choice_when_the_play_at_third_failed() {
    let mut p =
        Play::bip()
            .adv(R2, 2, 3, Cause::FieldersChoice)
            .adv(B, 0, 1, Cause::FieldersChoice);
    p.runners.clear();
    for has_table in [false, true] {
        p.evidence = has_table;
        p.result = ev::PaResult::Unknown;
        assert_eq!(p.judge(0).outcome, Outcome::Undetermined);
        p.result = ev::PaResult::FieldersChoice;
        assert_eq!(p.judge(0).outcome, Outcome::FieldersChoice);
        assert_eq!(
            p.clone().out(B, 2, Kind::Tag).judge(0).outcome,
            Outcome::Out
        );
    }
}

#[test]
fn a_third_out_before_first_denies_even_a_recorded_hit_or_choice() {
    let mut p = Play::bip()
        .on(&[(R2, 2)])
        .handled(0x185, 25.0)
        .out(R2, 3, Kind::Tag);
    for result in [
        ev::PaResult::Unknown,
        ev::PaResult::Single,
        ev::PaResult::FieldersChoice,
    ] {
        p.result = result;
        assert_eq!(p.judge(2).outcome, Outcome::Out);
        assert_eq!(
            p.clone().touch(4.0).judge(2).outcome,
            Outcome::FieldersChoice
        );
    }
}

// OBR 9.06 comment, example (1). Even a recorded double is only a single
// when the batter took second on the right fielder's throw to third.
#[test]
fn a_stored_double_is_limited_by_the_throw_to_third() {
    let mut p = Play::bip()
        .on(&[(R1, 1)])
        .handled(0x189, 80.0)
        .touch(4.0)
        .throw(3, 5.0, true, R1)
        .goal(1)
        .adv(R1, 1, 3, Cause::Hit)
        .adv(B, 0, 1, Cause::Hit)
        .adv(B, 1, 2, Cause::OnThrow);
    p.touches.push((B, 2, 7.0));
    assert_eq!(p.judge(0).outcome, Outcome::Hit(1));
    p.result = ev::PaResult::Double;
    assert_eq!(p.judge(0).outcome, Outcome::Hit(1));
    p.evidence = false;
    assert_eq!(p.judge(0).outcome, Outcome::Hit(1));
}

#[test]
fn an_error_saving_a_runner_at_home_does_not_drive_him_in() {
    let p = Play::bip()
        .on(&[(R2, 2)])
        .handled(0x189, 95.0)
        .touch(4.1)
        .goal(3)
        .throw(4, 4.5, true, R2)
        .adv(B, 0, 3, Cause::Hit)
        .adv(R2, 3, 4, Cause::Error)
        .run(R2);
    let ruling = p.judge(2);
    assert_eq!(ruling.outcome, Outcome::Hit(2));
    assert_eq!(ruling.rbi, 0);
    // The runner from third scored unaided on the very same hit.
    assert_eq!(p.on(&[(R3, 3)]).run(R3).judge(2).rbi, 1);
    // 9.04(a)(3): a runner on third would ordinarily score on this hit before two outs.
    let third = Play::bip()
        .on(&[(R3, 3)])
        .handled(0x189, 95.0)
        .touch(4.1)
        .adv(B, 0, 2, Cause::Hit)
        .adv(R3, 3, 4, Cause::Error)
        .run(R3);
    assert_eq!(third.judge(1).rbi, 1);
    assert_eq!(third.judge(2).rbi, 0);
    assert_eq!(third.throw(4, 3.0, true, R3).judge(1).rbi, 0);
    let mut ruled = Play::bip().on(&[(R2, 2)]).touch(4.1).run(R2);
    ruled.body.push(Body::Error(R2));
    assert_eq!(ruled.judge(2).rbi, 0);
}

// 9.05(a)(6), (b)(4): judge the initial attempt at home, even on a saved hit.
#[test]
fn a_later_tag_does_not_undo_a_failed_choice_at_home() {
    let mut play = Play::bip()
        .on(&[(R1, 1), (R3, 3)])
        .handled(0x186, 25.0)
        .throw(4, 2.0, true, R3)
        .run(R3)
        .touch(4.2)
        .margin(0.5)
        .throw(3, 5.0, true, R1)
        .out(R1, 3, Kind::Tag);
    for result in [ev::PaResult::Unknown, ev::PaResult::Single] {
        play.result = result;
        let r = play.judge(0);
        assert_eq!(
            (r.outcome, r.choice_base, r.rbi),
            (Outcome::FieldersChoice, Some(4), 1)
        );
        assert_eq!(play.clone().margin(0.1).judge(0).outcome, Outcome::Hit(1));
    }
}

#[test]
fn a_saved_hit_cannot_override_a_failed_choice_even_when_everyone_is_safe() {
    let mut p = Play::bip()
        .on(&[(R2, 2)])
        .touch(4.0)
        .margin(0.4)
        .throw(3, 2.0, true, R2);
    p.result = ev::PaResult::Double;
    assert_eq!(p.judge(0).outcome, Outcome::FieldersChoice);
    assert_eq!(p.margin(-0.1).judge(0).outcome, Outcome::Hit(2));
}

// 9.05(b)(3) includes a return to the original base.
#[test]
fn a_saved_hit_cannot_override_a_one_base_infield_tag() {
    let mut p = Play::bip()
        .on(&[(R2, 2)])
        .handled(0x185, 25.0)
        .touch(4.0)
        .margin(-0.4);
    for result in [
        ev::PaResult::Single,
        ev::PaResult::Double,
        ev::PaResult::Triple,
    ] {
        p.result = result;
        for base in [2, 3] {
            assert_eq!(
                p.clone().out(R2, base, Kind::Tag).judge(0).outcome,
                Outcome::FieldersChoice
            );
        }
    }
}

// A successful extra-base play is not an unsuccessful choice.
#[test]
fn a_throw_that_gets_its_target_at_third_preserves_the_single() {
    let p = Play::bip()
        .on(&[(R1, 1)])
        .handled(0x186, 25.0)
        .throw(3, 2.0, true, R1)
        .touch(4.0)
        .margin(0.5)
        .out(R1, 3, Kind::Tag);
    assert_eq!(p.judge(0).outcome, Outcome::Hit(1));
}

// 9.04(b)(2) applies only to a muff that cost the defense the second out.
#[test]
fn a_muffed_relay_to_first_denies_the_rbi_without_recording_a_double_play() {
    let p = Play::bip()
        .on(&[(R1, 1), (R3, 3)])
        .handled(0x186, 25.0)
        .throw(2, 2.0, true, R1)
        .out(R1, 2, Kind::Force)
        .throw(1, 3.0, true, B)
        .touch(4.0)
        .run(R3);
    assert_eq!(p.judge(0).rbi, 1);
    let mut wild = p.clone();
    wild.body.push(Body::RelayError(B, ev::ErrorKind::Throwing));
    assert_eq!(wild.judge(0).rbi, 1);
    let mut later = p.clone().adv(B, 1, 2, Cause::Error);
    later
        .body
        .push(Body::RelayError(B, ev::ErrorKind::Catching));
    assert_eq!(later.judge(0).rbi, 1);
    let mut late = p.clone();
    late.throws[1].1 = 5.0;
    late.body.push(Body::RelayError(B, ev::ErrorKind::Catching));
    assert_eq!(late.judge(0).rbi, 1);
    let mut unnamed = p.clone().adv(B, 0, 1, Cause::Error);
    unnamed
        .body
        .push(Body::RelayError(0, ev::ErrorKind::Catching));
    assert_eq!(unnamed.judge(0).rbi, 0);
    let mut muff = p.adv(B, 0, 1, Cause::Error);
    muff.body.push(Body::RelayError(B, ev::ErrorKind::Catching));
    let r = muff.judge(0);
    assert_eq!((r.rbi, r.ground_double_play), (0, false));
}

// 9.04(b)(2): judge the double-play opportunity when the relay is dropped.
#[test]
fn a_later_tag_cannot_restore_the_rbi_after_a_muffed_relay() {
    let play = Play::bip()
        .on(&[(R1, 1), (R3, 3)])
        .handled(0x186, 25.0)
        .throw(2, 2.0, true, R1)
        .out(R1, 2, Kind::Force)
        .throw(1, 3.0, true, B)
        .touch(4.0)
        .adv(B, 0, 1, Cause::Error)
        .run(R3);
    for runner in [B, 0] {
        let mut muff = play.clone();
        muff.body
            .push(Body::RelayError(runner, ev::ErrorKind::Catching));
        for finish in [muff.clone(), muff.out(B, 2, Kind::Tag)] {
            let ruling = finish.judge(0);
            assert_eq!((ruling.rbi, ruling.ground_double_play), (0, false));
        }
    }
}

#[test]
fn a_force_after_a_drop_at_first_does_not_make_it_a_muffed_relay() {
    let mut play = Play::bip()
        .on(&[(R1, 1), (R3, 3)])
        .handled(0x186, 25.0)
        .throw(1, 2.0, true, B)
        .touch(4.0)
        .adv(B, 0, 1, Cause::Error)
        .run(R3)
        .throw(2, 4.1, true, R1)
        .out(R1, 2, Kind::Force);
    play.body.push(Body::RelayError(B, ev::ErrorKind::Catching));
    let ruling = play.judge(0);
    assert_eq!((ruling.rbi, ruling.ground_double_play), (1, false));
}

#[test]
fn an_extra_base_tag_after_a_groundout_is_no_reverse_force() {
    let p = Play::bip()
        .on(&[(R1, 1), (R3, 3)])
        .handled(0x183, 27.0)
        .out(B, 1, Kind::Force)
        .run(R3)
        .out(R1, 3, Kind::Tag);
    let r = p.judge(0);
    assert_eq!((r.rbi, r.ground_double_play), (1, false));
}

#[test]
fn a_two_out_error_at_first_prevents_rbi_even_without_an_error_on_the_scoring_runner() {
    let p = Play::bip()
        .on(&[(R3, 3)])
        .handled(0x186, 25.0)
        .throw(1, 2.0, true, B)
        .adv(B, 0, 1, Cause::Error)
        .run(R3);
    assert_eq!(p.judge(1).rbi, 1);
    assert_eq!(p.judge(2).rbi, 0);
}

// 9.04(a)(3): a clean throw would have retired the batter for out two.
// A later tag cannot make that same batter the hypothetical third out.
#[test]
fn a_tag_after_a_throwing_error_does_not_erase_the_rbi() {
    let play = Play::bip()
        .on(&[(R3, 3)])
        .handled(0x186, 25.0)
        .run(R3)
        .throw(1, 3.0, true, B)
        .touch(4.1);
    let mut ruled = play.clone();
    ruled
        .body
        .push(Body::RelayError(B, ev::ErrorKind::Throwing));
    let mut labelled = play.clone();
    labelled.result = ev::PaResult::ReachedOnError;
    for reach in [play.adv(B, 0, 1, Cause::Error), ruled, labelled] {
        assert_eq!(reach.judge(1).rbi, 1);
        assert_eq!(reach.judge(2).rbi, 0);
        let tagged = reach.out(B, 2, Kind::Tag).judge(1);
        assert_eq!(
            (tagged.outcome, tagged.rbi, tagged.ground_double_play),
            (Outcome::ReachedOnError, 1, false)
        );
    }
}

#[test]
fn only_outs_before_a_missed_force_can_make_it_the_third_out() {
    let play = Play::bip()
        .on(&[(R1, 1), (R2, 2), (R3, 3)])
        .handled(0x186, 25.0)
        .run(R3)
        .throw(2, 2.0, true, R1)
        .adv(R1, 1, 2, Cause::Error)
        .touch(4.1);
    assert_eq!(play.judge(2).rbi, 0);
    // A different runner makes the second out after the missed force.
    assert_eq!(play.out(R2, 4, Kind::Tag).judge(1).rbi, 1);
}

#[test]
fn a_dropped_force_after_another_force_can_cost_the_third_out() {
    let play = Play::bip()
        .on(&[(R1, 1), (R2, 2), (R3, 3)])
        .handled(0x185, 25.0)
        .out(R2, 3, Kind::Force)
        .throw(2, 2.0, true, R1)
        .touch(4.1)
        .run(R3);
    assert_eq!(play.judge(1).rbi, 1);
    let mut dropped = play.adv(R1, 1, 2, Cause::Error);
    dropped
        .body
        .push(Body::RelayError(R1, ev::ErrorKind::Catching));
    assert_eq!(dropped.judge(0).rbi, 1);
    let ruling = dropped.judge(1);
    assert_eq!((ruling.rbi, ruling.ground_double_play), (0, false));
}

#[test]
fn an_error_that_costs_the_third_out_on_a_force_erases_rbi() {
    let p = Play::bip()
        .on(&[(R1, 1), (R3, 3)])
        .handled(0x186, 25.0)
        .throw(2, 2.0, true, R1)
        .adv(R1, 1, 2, Cause::Error)
        .touch(4.1)
        .run(R3);
    assert_eq!(p.judge(1).rbi, 1);
    assert_eq!(p.judge(2).rbi, 0);
}

#[test]
fn a_tag_on_the_same_runner_at_another_base_does_not_fix_a_late_throw() {
    let p = Play::bip()
        .on(&[(R1, 1)])
        .handled(0x186, 25.0)
        .margin(0.4)
        .throw(2, 2.0, true, R1)
        .touch(4.0)
        .out(R1, 3, Kind::Tag);
    assert_eq!(p.judge(0).outcome, Outcome::FieldersChoice);
}

#[test]
fn a_later_tag_cannot_restore_the_rbi_on_a_muffed_double_play() {
    let mut play = Play::bip()
        .on(&[(R1, 1), (R2, 2), (R3, 3)])
        .handled(0x186, 25.0)
        .throw(2, 2.0, true, R1)
        .out(R1, 2, Kind::Force)
        .run(R3)
        .adv(R2, 2, 3, Cause::Force)
        .throw(1, 3.0, true, B)
        .touch(4.0)
        .adv(B, 0, 1, Cause::Error);
    play.body.push(Body::RelayError(B, ev::ErrorKind::Catching));
    for p in [
        play.clone(),
        play.clone().out(B, 2, Kind::Tag),
        play.out(R2, 4, Kind::Tag),
    ] {
        let r = p.judge(0);
        assert_eq!((r.rbi, r.ground_double_play), (0, false));
    }
}

#[test]
fn a_reach_on_error_label_alone_does_not_turn_a_later_tag_into_a_prior_out() {
    let mut p = Play::bip()
        .on(&[(R2, 2), (R3, 3)])
        .handled(0x186, 25.0)
        .run(R3)
        .throw(1, 3.0, true, B)
        .touch(4.1);
    p.result = ev::PaResult::ReachedOnError;
    for play in [p.clone(), p.adv(B, 0, 1, Cause::Error)] {
        let later = play
            .adv(R2, 2, 3, Cause::OnThrow)
            .throw(4, 4.8, true, R2)
            .out(R2, 4, Kind::Tag);
        assert_eq!(later.judge(1).rbi, 1);
        assert_eq!(later.judge(2).rbi, 0);
    }
    // The tag at third really did precede the throw to first.
    let mut earlier = Play::bip()
        .on(&[(R2, 2), (R3, 3)])
        .handled(0x185, 25.0)
        .run(R3)
        .throw(3, 1.8, true, R2)
        .out(R2, 3, Kind::Tag)
        .throw(1, 3.0, true, B)
        .touch(4.1);
    earlier.result = ev::PaResult::ReachedOnError;
    assert_eq!(earlier.judge(1).rbi, 0);
}

#[test]
fn timed_outs_after_an_error_do_not_count_even_if_advances_were_logged_last() {
    let mut p = Play::bip()
        .on(&[(R1, 1), (R3, 3)])
        .handled(0x186, 25.0)
        .run(R3)
        .throw(1, 2.0, true, B)
        .touch(4.1)
        .throw(2, 4.8, true, R1)
        .out(R1, 2, Kind::Force);
    p.result = ev::PaResult::ReachedOnError;
    assert_eq!(p.judge(1).rbi, 1);
    assert_eq!(p.adv(B, 0, 1, Cause::Error).judge(1).rbi, 1);

    let mut tag = Play::bip()
        .on(&[(R2, 2), (R3, 3)])
        .handled(0x186, 25.0)
        .run(R3)
        .throw(4, 1.8, true, R2)
        .throw(1, 3.0, true, B)
        .touch(4.1)
        .throw(4, 4.8, true, R2)
        .out(R2, 4, Kind::Tag);
    tag.result = ev::PaResult::ReachedOnError;
    assert_eq!(tag.judge(1).rbi, 1);
    assert_eq!(tag.adv(B, 0, 1, Cause::Error).judge(1).rbi, 1);
}
