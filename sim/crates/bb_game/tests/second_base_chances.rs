//! The labels of the second-base report (`examples/second_base_force`, docs/second-base.md): what
//! the man with the ball did about the runner forced to second, and whether he weighed it.
#[path = "../examples/second_base_force/chances.rs"]
mod chances;

use bb_game::game::Game;
use bb_game::live::choice_trace::{self, Choice, OptionEstimate};
use bb_game::live::job_trace::{self, Tick};
use bb_game::play::base_pos;
use bb_math::Vec3;
use chances::{Act, BAG_TOUCH_M, Hold, OUT_MARGIN_S, RECEIVE_REACH_M, View, Why};

const SHORTSTOP: u16 = 0x86;
const PITCHER: u16 = 0x81;
const RUNNER: u16 = 3;
const BATTER: u16 = 4;
const GATHER: f64 = 2.0;

/// A play on the runner at a base: his arrival at 3.5 s, and the ball `hand` seconds sooner.
fn play(base: u8, kind: &'static str, p: f64, hand: f64) -> OptionEstimate {
    let ball_at = 3.5 - hand;
    OptionEstimate {
        runner: if base == 1 { BATTER } else { RUNNER },
        base,
        kind,
        force: true,
        runner_at: 3.5,
        ball_at,
        direct_at: (kind == "throw").then_some(ball_at - OUT_MARGIN_S),
        via_at: None,
        set_at: None,
        receiver: None,
        receiver_at: None,
        p_out: Some(p),
        weight: Some(1.0),
        value: Some(p * p),
        through: false,
        distance: 20.0,
        second_out_p: None,
        second_ball_at: None,
    }
}

fn row(action: &'static str, base: u8, t: f64, options: Vec<OptionEstimate>) -> Choice {
    let kind = if action == "carry" { "carry" } else { "throw" };
    Choice {
        play: 0,
        t,
        until: t,
        ticks: 1,
        holder: SHORTSTOP,
        possession: GATHER,
        from: Vec3::default(),
        outs: 0,
        inning: 1,
        batting: 0,
        score: [0, 0],
        action,
        base,
        through: false,
        runners: Vec::new(),
        selected_option: options
            .iter()
            .position(|o| o.base == base && o.kind == kind),
        options,
    }
}

fn hold(choices: &[Choice], sent: Option<(f64, u8)>) -> Hold<'_> {
    Hold {
        holder: choices.first().map_or(SHORTSTOP, |c| c.holder),
        runner: RUNNER,
        gather: GATHER,
        forced: true,
        own_second: false,
        tagged: None,
        own_first: false,
        other_out: false,
        force_over: None,
        sent,
        second_taken: false,
        choices,
    }
}

fn label(h: &Hold<'_>) -> (Act, View, bool) {
    let d = chances::decide(h);
    (d.act, d.view, d.gave_up)
}

#[test]
fn what_he_did_with_the_ball() {
    let second = [row("throw", 2, 2.8, vec![play(2, "throw", 0.99, 0.5)])];
    let first = [row("throw", 1, 2.8, vec![play(1, "throw", 0.99, 0.5)])];
    let third = [row("throw", 3, 2.8, vec![play(3, "throw", 0.99, 0.5)])];
    let run = [row("carry", 2, 2.1, vec![play(2, "carry", 0.99, 0.5)])];
    let acts = [
        (hold(&second, Some((2.8, 2))), Act::ThrowSecond),
        (hold(&first, Some((2.8, 1))), Act::ThrowFirst),
        (hold(&third, Some((2.8, 3))), Act::OtherBase),
        (hold(&[], None), Act::Held),
        (hold(&run, None), Act::CarrySecondLate),
    ];
    for (h, act) in acts {
        assert_eq!(chances::decide(&h).act, act);
    }
    // The rules' facts come before what the trace says he meant.
    type Change = fn(&mut Hold<'_>);
    let facts: [(Change, Act); 4] = [
        (|h| h.own_second = true, Act::CarrySecond),
        (|h| h.tagged = Some(2.5), Act::TagRunner),
        (|h| h.own_first = true, Act::CarryFirst),
        (|h| h.forced = false, Act::ForceGone),
    ];
    for (change, act) in facts {
        let mut h = hold(&run, Some((2.8, 1)));
        change(&mut h);
        assert_eq!(chances::decide(&h).act, act);
    }
    // A throw to second when the force is over is no try for it. An out on another man is no hold.
    let mut h = hold(&second, Some((2.8, 2)));
    h.force_over = Some(2.7);
    assert_eq!(chances::decide(&h).act, Act::ThrowSecondAfter);
    let mut h = hold(&[], None);
    h.other_out = true;
    assert_eq!(chances::decide(&h).act, Act::OtherOut);
}

/// After a tag on the runner he can still throw to first. That table is not about second.
#[test]
fn a_tag_is_read_from_the_table_before_it() {
    let late = [row("throw", 1, 3.4, vec![play(1, "throw", 0.9, 0.3)])];
    let mut h = hold(&late, Some((3.4, 1)));
    h.tagged = Some(2.5);
    assert_eq!(label(&h), (Act::TagRunner, View::NoRecord, false));
}

#[test]
fn a_play_he_rejected_is_not_one_he_never_weighed() {
    let first = play(1, "throw", 0.99, 0.6);
    let went_first = |second: Option<OptionEstimate>| {
        let options = second.into_iter().chain([first.clone()]).collect();
        vec![row("throw", 1, 2.8, options)]
    };
    let view = |c: &[Choice]| chances::decide(&hold(c, Some((2.8, 1)))).view;
    let c = went_first(Some(play(2, "throw", 0.3, 0.0)));
    assert_eq!(view(&c), View::Rejected(Why::NoChance));
    let c = went_first(Some(play(2, "throw", 0.7, 0.1)));
    assert_eq!(view(&c), View::Rejected(Why::WorthLess));
    let h = hold(&c, Some((2.8, 1)));
    let d = chances::decide(&h);
    let base = |o: Option<&OptionEstimate>| o.map(|o| o.base);
    assert_eq!((base(d.second), base(d.taken)), (Some(2), Some(1)));
    // His table is there and second is not in it; or only a tag play there is.
    let none = went_first(None);
    assert_eq!(view(&none), View::NotWeighed);
    let mut h = hold(&none, Some((2.8, 1)));
    h.force_over = Some(2.5);
    assert_eq!(chances::decide(&h).view, View::ForceOver);
    let mut tag = play(2, "throw", 0.9, 0.3);
    tag.force = false;
    assert_eq!(view(&went_first(Some(tag))), View::NotWeighed);
    // No table at all, or only another man's, another possession's or a later one.
    assert_eq!(view(&[]), View::NoRecord);
    let other: [fn(&mut Choice); 3] = [|c| c.holder += 1, |c| c.possession += 1.0, |c| c.t = 3.0];
    for change in other {
        let mut c = went_first(Some(play(2, "throw", 0.7, 0.1)));
        change(&mut c[0]);
        let mut h = hold(&c, Some((2.8, 1)));
        h.holder = SHORTSTOP;
        assert_eq!(chances::decide(&h).view, View::NoRecord);
    }
}

/// A rule is the reason only where second was worth more: by value it would have won.
#[test]
fn the_two_rules_that_turn_down_a_likely_out() {
    let view = |holder: u16, outs: u8, second_taken: bool, hand: f64, first: f64| {
        let options = vec![play(2, "throw", 0.99, hand), play(1, "throw", first, 0.6)];
        let mut c = row("throw", 1, 2.8, options);
        (c.holder, c.outs) = (holder, outs);
        let c = [c];
        let mut h = hold(&c, Some((2.8, 1)));
        h.second_taken = second_taken;
        chances::decide(&h).view
    };
    let caution = View::Rejected(Why::PitcherCaution);
    let routine = View::Rejected(Why::TwoOutRoutine);
    let unknown = View::Rejected(Why::Unexplained);
    assert_eq!(view(PITCHER, 1, false, 0.69, 0.8), caution);
    assert_eq!(view(PITCHER, 1, false, 0.71, 0.8), unknown);
    assert_eq!(view(PITCHER, 1, true, 0.69, 0.8), unknown);
    assert_eq!(view(SHORTSTOP, 1, false, 0.69, 0.8), unknown);
    for who in [PITCHER, SHORTSTOP] {
        assert_eq!(view(who, 2, false, 0.5, 0.8), routine);
        // As good as first: the time in hand decides, and no rule has to.
        for outs in [1, 2] {
            let tie = View::Rejected(Why::NearTie);
            assert_eq!(view(who, outs, false, 0.5, 0.99), tie);
        }
    }
    // First was worth more.
    let options = vec![play(2, "throw", 0.8, 0.3), play(1, "throw", 0.99, 0.6)];
    let mut c = [row("throw", 1, 2.8, options)];
    c[0].holder = PITCHER;
    let worth = View::Rejected(Why::WorthLess);
    assert_eq!(chances::decide(&hold(&c, Some((2.8, 1)))).view, worth);
}

#[test]
fn a_run_he_gave_up_is_counted_with_the_throw() {
    let both = || vec![play(2, "carry", 0.9, 0.3), play(1, "throw", 0.99, 0.6)];
    let c = [row("carry", 2, 2.1, both()), row("throw", 1, 2.8, both())];
    let first = hold(&c, Some((2.8, 1)));
    let why = View::Rejected(Why::WorthLess);
    assert_eq!(label(&first), (Act::ThrowFirst, why, true));
    assert_eq!(
        label(&hold(&c, Some((2.8, 2)))),
        (Act::ThrowSecond, View::Chose, true)
    );
    // He went all the way, so he gave nothing up. The table is the one he set off by.
    let mut h = hold(&c[..1], None);
    h.own_second = true;
    assert_eq!(label(&h), (Act::CarrySecond, View::Chose, false));
    assert_eq!(chances::decide(&h).at.map(|c| c.t), Some(2.1));
}

#[test]
fn the_wait_for_the_cover_man_is_the_time_after_the_ball() {
    let mut o = play(2, "throw", 0.99, 0.5);
    assert_eq!(chances::wait_for_cover(&o), None);
    let ball = o.direct_at.unwrap();
    o.receiver_at = Some(ball - 0.3);
    assert_eq!(chances::wait_for_cover(&o), Some(0.0));
    o.receiver_at = Some(ball + 0.4);
    assert!((chances::wait_for_cover(&o).unwrap() - 0.4).abs() < 1e-9);
    // A throw through another man is timed by that way.
    (o.through, o.via_at) = (true, Some(ball + 0.3));
    assert!((chances::wait_for_cover(&o).unwrap() - 0.1).abs() < 1e-9);
}

#[test]
fn the_way_of_the_cover_man() {
    // 10 m from second, still for half a second, then straight to it at 5 m/s.
    let (bag, still, mps, from) = (base_pos(2), 0.5, 5.0, 10.0);
    let ticks: Vec<Tick> = (0..240)
        .map(|k| {
            let t = f64::from(k) / 60.0;
            let gone = ((t - still).max(0.0) * mps).min(from);
            let mut x = Tick {
                t,
                job: [0; 9],
                pos: [Vec3::default(); 9],
                vel: [Vec3::default(); 9],
                target: [bag; 9],
                backs: [0; 9],
                holder: None,
                throw: None,
            };
            x.pos[3] = Vec3::new(bag.x + from - gone, bag.y, 0.0);
            x.vel[3] = Vec3::new(if t >= still && gone < from { -mps } else { 0.0 }, 0.0, 0.0);
            x.job[3] = if t < 0.2 { 0 } else { 12 };
            x
        })
        .collect();
    let c = chances::cover(&ticks, 3, 4.0).unwrap();
    let near = |a: Option<f64>, b: f64| assert!((a.unwrap() - b).abs() < 0.02, "{a:?} for {b}");
    near(c.job_at, 0.2);
    near(c.moved_at, still);
    near(c.reach_at, still + (from - RECEIVE_REACH_M) / mps);
    near(c.touch_at, still + (from - BAG_TOUCH_M) / mps);
    near(c.route, 1.0);
    assert!(!c.chased && (c.from_m - from).abs() < 1e-9 && (c.best_mps - mps).abs() < 1e-9);
    // Only what happened by the end of the window counts.
    assert_eq!(chances::cover(&ticks, 3, 1.0).unwrap().reach_at, None);
    // The shortstop starts nearer: his place in this trace is 2 m from the bag.
    let mut ticks = ticks;
    ticks[0].pos[5] = Vec3::new(bag.x - 2.0, bag.y, 0.0);
    assert_eq!(chances::farther_man(&ticks, 3), Some(true));
    assert_eq!(chances::farther_man(&ticks, 5), Some(false));
    assert_eq!(chances::farther_man(&ticks, 0), None);
}

/// The trace only watches. And in real games every throw that it records has one label, whose
/// base is the one he threw to.
#[test]
fn watching_the_choices_changes_no_game_and_every_throw_has_its_label() {
    let mut throws = [0; 2];
    for seed in 0..3 {
        let (mut plain, mut seen) = (Game::new(seed, false), Game::new(seed, false));
        loop {
            job_trace::ON.set(true);
            let (a, rows) = choice_trace::capture(|| seen.step_pitch());
            job_trace::ON.set(false);
            let ticks = job_trace::take();
            let b = plain.step_pitch();
            let (Some(a), Some(b)) = (a, b) else { break };
            assert!(a.facts == b.facts && a.rules_events == b.rules_events);
            for c in rows.iter().filter(|c| c.action == "throw") {
                let chosen = c.selected_option.map(|k| &c.options[k]);
                let Some(o) = chosen.filter(|o| o.force && matches!(o.base, 1 | 2)) else {
                    continue;
                };
                let h = Hold {
                    holder: c.holder,
                    gather: c.possession,
                    runner: o.runner,
                    choices: &rows,
                    ..hold(&[], Some((c.t, o.base)))
                };
                let d = chances::decide(&h);
                let second = o.base == 2;
                if let Some(id) = o.receiver.filter(|_| second) {
                    let i = usize::from(id & 0x7f) - 1;
                    let middle = matches!(i, 3 | 5);
                    assert_eq!(chances::farther_man(&ticks, i).is_some(), middle);
                }
                assert_eq!(
                    d.act,
                    if second {
                        Act::ThrowSecond
                    } else {
                        Act::ThrowFirst
                    }
                );
                assert_eq!(d.view == View::Chose, second);
                throws[usize::from(second)] += 1;
            }
        }
        assert_eq!(seen.finish().digest, plain.finish().digest);
    }
    assert!(
        throws.iter().all(|n| *n > 0),
        "throws to first and second: {throws:?}"
    );
}
