//! The labels of the second-base report (`examples/second_base_force`, docs/second-base.md): what
//! the man with the ball did about the runner forced to second, and whether he weighed it.
#[path = "../examples/second_base_force/chances.rs"]
mod chances;

use bb_game::game::Game;
use bb_game::live::choice_trace::{self, Choice, OptionEstimate};
use bb_game::live::job_trace::{self, Tick};
use bb_game::play::base_pos;
use bb_game::running::Action;
use bb_math::Vec3;
use bb_rules::{Event, Input, PlayState, step};
use chances::{
    Act, BAG_TOUCH_M, Basis, DT, Force, Hold, OUT_MARGIN_S, RECEIVE_REACH_M, Replay, Settled, View,
    Why,
};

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

const fn force(t: f64, on: bool, runner_moved: bool) -> Force {
    Force {
        t,
        on,
        runner_moved,
    }
}

/// The force is on for the whole play, or from the start until a fact at 2.5 or 2.7 s.
const ON: &[Force] = &[force(0.0, true, false)];
const UNTIL_2_5: &[Force] = &[force(0.0, true, false), force(2.5, false, false)];
const UNTIL_2_7: &[Force] = &[force(0.0, true, false), force(2.7, false, false)];

fn hold(choices: &[Choice], sent: Option<(f64, u8)>) -> Hold<'_> {
    Hold {
        holder: choices.first().map_or(SHORTSTOP, |c| c.holder),
        runner: RUNNER,
        gather: GATHER,
        forced: true,
        force: ON,
        own_second: false,
        tagged: None,
        own_first: false,
        other_out: false,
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
    h.force = UNTIL_2_7;
    assert_eq!(chances::decide(&h).act, Act::ThrowSecondAfter);
    let mut h = hold(&[], None);
    h.other_out = true;
    assert_eq!(chances::decide(&h).act, Act::OtherOut);
}

/// He tags the batter out and then throws. The runner from first is forced no more, so the throw
/// is not for that force, whatever its base, and his table has no throw for it.
#[test]
fn a_batter_put_out_first_ends_the_force() {
    for (base, act) in [(3, Act::OtherBase), (2, Act::ThrowSecondAfter)] {
        let mut o = play(base, "throw", 0.98, 0.3);
        (o.force, o.receiver) = (false, Some(0x84));
        let c = [row("throw", base, 2.8, vec![o])];
        let mut h = hold(&c, Some((2.8, base)));
        (h.force, h.other_out) = (UNTIL_2_5, true);
        let d = chances::decide(&h);
        assert_eq!(d.act, act);
        assert!(d.throw.is_none() && d.release_throw.is_none());
        if base != 2 {
            assert_eq!(d.view, View::ForceOver);
        }
    }
    // A run to second after that is to tag the runner. It is no run for the force.
    let mut o = play(2, "carry", 0.9, 0.3);
    o.force = false;
    let c = [row("carry", 2, 2.8, vec![o])];
    let mut h = hold(&c, None);
    (h.force, h.other_out) = (UNTIL_2_5, true);
    assert_eq!(chances::decide(&h).act, Act::OtherOut);
}

/// He gets the ball with a foot at a bag and makes the out on the same tick. The force was on when
/// he got the ball, so it was his to make. It was not gone.
#[test]
fn an_out_on_the_tick_of_the_gather_is_his_own() {
    let facts = [
        force(0.0, true, false),
        force(GATHER, true, false),
        force(GATHER, false, false),
    ];
    for (second, act) in [(true, Act::CarrySecond), (false, Act::CarryFirst)] {
        let mut h = hold(&[], None);
        (h.force, h.own_second, h.own_first) = (&facts, second, !second);
        assert_eq!(chances::decide(&h).act, act);
    }
}

/// Facts of one tick count in their order. The man with the ball tags, then chooses and throws,
/// and the runners move last.
#[test]
fn the_force_follows_the_order_of_the_facts() {
    let at = 2.5;
    let tagged = [force(0.0, true, false), force(at, false, false)];
    let arrived = [force(0.0, true, false), force(at, false, true)];
    for (facts, same_tick) in [(tagged, false), (arrived, true)] {
        assert!(chances::force_on(&facts, at - DT));
        assert_eq!(chances::force_on(&facts, at), same_tick);
        assert!(!chances::force_on(&facts, at + DT));
        assert_eq!(chances::force_end(&facts), Some(at));
        // A throw to second on that tick is a try for the force only if the force is still on.
        let c = [row("throw", 2, at, vec![play(2, "throw", 0.99, 0.5)])];
        let mut h = hold(&c, Some((at, 2)));
        h.force = &facts;
        let act = if same_tick {
            Act::ThrowSecond
        } else {
            Act::ThrowSecondAfter
        };
        assert_eq!(chances::decide(&h).act, act);
    }
    // After the runner moved, a later fact of that tick does not change what he knew before.
    let both = [arrived[0], arrived[1], force(at, false, false)];
    assert!(chances::force_on(&both, at));
    // It never was on, or it never ended.
    assert_eq!(chances::force_end(&[force(0.0, false, false)]), None);
    assert_eq!(chances::force_end(ON), None);
    assert!(!chances::force_on(&[], at));
}

/// “Before 1.1 s” is fewer than 66 ticks, whatever the clock said at contact.
#[test]
fn a_quick_gather_is_counted_in_ticks() {
    let mut under = 0;
    for contact in [
        0.0,
        0.4,
        0.455_894_531_063_628,
        0.468_543_246_863_252_66,
        0.5,
    ] {
        // The live play adds one tick at a time.
        let after = |ticks: u32| (0..ticks).fold(contact, |t, _| t + DT) - contact;
        assert!(chances::quick_gather(after(65)), "{contact}");
        assert!(!chances::quick_gather(after(66)), "{contact}");
        assert!(!chances::quick_gather(after(67)), "{contact}");
        under += u32::from(after(66) < 1.1);
    }
    assert!(under > 0, "no contact time here puts 66 ticks under 1.1 s");
}

/// The force as the rules give it, in real games: it ends at the first of these facts, and not at
/// another one. The runner gets to second, he is out, the batter is out, or the play is over. And
/// a tag on the batter by the man who fielded the ball ends it on that fact.
#[test]
fn the_rules_end_the_force() {
    let (mut by_batter, mut by_runner, mut tags) = (0, 0, 0);
    for seed in 0..3 {
        let mut g = Game::new(seed, false);
        loop {
            g.managers_call();
            let mut st = g.st.clone();
            // A throw over can change the runners, so each action starts from its own state.
            let pitch = match g.step_action() {
                Some(Action::Pitch(pitch)) => pitch,
                Some(Action::ThrowOver(_)) => continue,
                None => break,
            };
            let mut all: Vec<Force> = Vec::new();
            let (mut ended, mut secured) = (None, false);
            for fact in &pitch.facts {
                let was = all.last().is_some_and(|x| x.on);
                let events = step(&mut st, fact);
                let t = all.len() as f64;
                all.push(Force::after(&st, fact, t));
                let PlayState::Live(lp) = &st.play else {
                    ended = ended.or(was.then_some(t));
                    continue;
                };
                let id = |base| lp.runners.iter().find(|r| r.start_base == base);
                let (Some(batter), Some(runner)) = (id(0), id(1)) else {
                    continue;
                };
                let (batter, runner) = (batter.runner, runner.runner);
                let out = |who: u16| {
                    let his =
                        |e: &Event| matches!(e, Event::RunnerOut { runner, .. } if *runner == who);
                    events.iter().any(his)
                };
                let there = matches!(*fact, Input::BaseTouched { agent, base: 2, holding_ball: false, .. } if agent == runner);
                if was && ended.is_none() && (out(batter) || out(runner) || there) {
                    ended = Some(t);
                    by_batter += u32::from(out(batter));
                    by_runner += u32::from(!out(batter));
                }
                // The same play, if the man who has just fielded it tags the batter next.
                if let Input::GloveSecured {
                    t: now, fielder, ..
                } = *fact
                    && !secured
                {
                    secured = true;
                    if !all.last().is_some_and(|x| x.on) {
                        continue;
                    }
                    let mut st = st.clone();
                    let tag = Input::TagContact {
                        t: now + 0.25,
                        fielder,
                        runner: batter,
                        holding_ball: true,
                    };
                    let events = step(&mut st, &tag);
                    assert!(events.iter().any(
                        |e| matches!(e, Event::RunnerOut { runner, .. } if *runner == batter)
                    ));
                    let facts = [force(now, true, false), Force::after(&st, &tag, now + 0.25)];
                    assert_eq!(chances::force_end(&facts), Some(now + 0.25));
                    assert!(!chances::force_on(&facts, now + 0.25));
                    tags += 1;
                }
            }
            assert_eq!(
                chances::force_end(&all),
                ended,
                "seed {seed}, pitch {}",
                pitch.play + 1
            );
        }
    }
    assert!(
        by_batter > 0 && by_runner > 0 && tags > 0,
        "{by_batter} {by_runner} {tags}"
    );
}

/// After a tag on the runner he can still throw to first. That table is not about second.
#[test]
fn a_tag_is_read_from_the_table_before_it() {
    let late = [row("throw", 1, 3.4, vec![play(1, "throw", 0.9, 0.3)])];
    let mut h = hold(&late, Some((3.4, 1)));
    h.tagged = Some(2.5);
    assert_eq!(label(&h), (Act::TagRunner, View::NoRecord, false));
}

/// He sets off for second with the ball and tags the runner on the way. He did not pass it up.
#[test]
fn a_tag_on_the_way_to_second_is_no_rejection() {
    let options = vec![
        play(2, "carry", 0.9, 0.3),
        play(2, "throw", 0.7, 0.1),
        play(1, "throw", 0.5, 0.05),
    ];
    let run = [row("carry", 2, 2.1, options)];
    let mut h = hold(&run, Some((3.4, 1)));
    h.tagged = Some(2.9);
    assert_eq!(label(&h), (Act::TagRunner, View::Chose, false));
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
    h.force = UNTIL_2_5;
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
fn the_pitchers_caution_turns_down_a_likely_out() {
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
    let unknown = View::Rejected(Why::Unexplained);
    assert_eq!(view(PITCHER, 1, false, 0.69, 0.8), caution);
    assert_eq!(view(PITCHER, 1, false, 0.71, 0.8), unknown);
    assert_eq!(view(PITCHER, 1, true, 0.69, 0.8), unknown);
    assert_eq!(view(SHORTSTOP, 1, false, 0.69, 0.8), unknown);
    for who in [PITCHER, SHORTSTOP] {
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

/// He can run there or throw there. The run he makes does not hide the throw he could make.
#[test]
fn a_throw_he_did_not_take_is_still_counted() {
    let mut throw = play(2, "throw", 0.9, 0.3);
    (throw.receiver, throw.receiver_at) = (Some(0x84), throw.direct_at.map(|t| t + 0.4));
    let options = vec![play(2, "carry", 0.99, 0.5), throw];
    let run = [row("carry", 2, 2.1, options.clone())];
    let first = [row("throw", 1, 2.1, {
        let mut o = options;
        o.push(play(1, "throw", 0.99, 1.0));
        o
    })];
    let mut ran = hold(&run, None);
    ran.own_second = true;
    for (h, took, view) in [
        (ran, "carry", View::Chose),
        // A near tie with a run to second goes to the run, so the copy of the rule cannot say
        // why he threw to first.
        (
            hold(&first, Some((2.1, 1))),
            "throw",
            View::Rejected(Why::Unexplained),
        ),
    ] {
        let d = chances::decide(&h);
        assert_eq!(d.view, view);
        assert_eq!(d.taken.map(|o| o.kind), Some(took));
        assert_eq!(d.second.map(|o| o.kind), Some("carry"));
        let o = d.throw.expect("the throw is in the table");
        assert_eq!(o.receiver, Some(0x84));
        assert!((chances::wait_for_cover(o).unwrap() - 0.4).abs() < 1e-9);
    }
    // With only the run in his table there is no throw to count.
    let only = [row("carry", 2, 2.1, vec![play(2, "carry", 0.99, 0.5)])];
    assert!(chances::decide(&hold(&only, None)).throw.is_none());
}

/// With two out he can settle on second, wait for his feet or for the cover man, and throw later.
#[test]
fn the_commitment_and_the_release_are_two_clocks() {
    let both = |hand| vec![play(2, "throw", 0.99, hand), play(1, "throw", 0.9, 0.3)];
    let mut c = [
        row("decide", 2, 2.1, both(1.0)),
        row("throw", 2, 2.6, both(0.8)),
    ];
    for c in &mut c {
        c.outs = 2;
    }
    let d = chances::decide(&hold(&c, Some((2.6, 2))));
    assert_eq!((d.act, d.view), (Act::ThrowSecond, View::Chose));
    assert_eq!(d.at.map(|c| c.t), Some(2.1));
    assert_eq!(d.release.map(|c| c.t), Some(2.6));
    assert_eq!(d.throw.map(|o| o.ball_at), Some(2.5));
    assert_eq!(d.release_throw.map(|o| o.ball_at), Some(2.7));
    // No row on the tick of the release: that clock is unknown, not the commitment.
    let d = chances::decide(&hold(&c[..1], Some((2.6, 2))));
    assert!(d.throw.is_some() && d.release.is_none() && d.release_throw.is_none());
}

#[test]
fn only_a_release_to_another_base_is_a_throw_elsewhere() {
    for base in [1, 3, 4] {
        assert!(chances::sent_elsewhere(Some((2.8, base))));
    }
    // Second, a throw with no base on record, and a run with no throw at all.
    for sent in [Some((2.8, 2)), Some((2.8, 0)), None] {
        assert!(!chances::sent_elsewhere(sent));
    }
}

fn replays(h: &Hold<'_>) -> Vec<Replay> {
    chances::played(h).into_iter().map(|e| e.replay).collect()
}

const SAME: Replay = Replay::Same(Basis::Table);
const DIFFERS: Replay = Replay::Differs(Basis::Table);

fn worth(mut o: OptionEstimate, weight: f64, value: f64) -> OptionEstimate {
    (o.weight, o.value) = (Some(weight), Some(value));
    o
}

/// The live rule (`holder::pick`) measures the band of near ties from the best play, as a share
/// of that play's weight. These are the inputs of its own test.
#[test]
fn a_near_tie_is_measured_as_the_live_rule_does() {
    let view = |second: OptionEstimate, others: Vec<OptionEstimate>, base: u8, kind: &str| {
        let options: Vec<_> = core::iter::once(second).chain(others).collect();
        let mut c = row("throw", base, 2.8, options);
        c.selected_option = (c.options.iter()).position(|o| o.base == base && o.kind == kind);
        let c = [c];
        let h = hold(&c, Some((2.8, base)));
        (chances::decide(&h).view, replays(&h))
    };
    // 0.015 behind is outside 0.02 times a weight of 0.5.
    let first = worth(play(1, "throw", 0.99, 0.5), 0.5, 0.5);
    let run = worth(play(2, "carry", 0.97, 0.9), 0.5, 0.485);
    let (why, same) = view(run, vec![first.clone()], 1, "throw");
    assert_eq!(why, View::Rejected(Why::WorthLess));
    assert_eq!(same, [SAME]);
    // 0.005 behind is inside it, and the time in hand decides.
    let throw = worth(play(2, "throw", 0.99, 0.4), 0.5, 0.495);
    let (why, _) = view(throw, vec![first], 1, "throw");
    assert_eq!(why, View::Rejected(Why::NearTie));
    // The band is from the best of all, not from the play he took: second is 0.015 behind first
    // and 0.03 behind third, so it is out.
    let others = vec![
        worth(play(1, "throw", 0.99, 0.5), 1.0, 0.985),
        worth(play(3, "throw", 0.99, 0.6), 1.0, 1.0),
    ];
    let second = worth(play(2, "throw", 0.97, 0.9), 1.0, 0.97);
    let (why, _) = view(second, others, 1, "throw");
    assert_eq!(why, View::Rejected(Why::WorthLess));
}

/// The other filters of the live choice. Where none of them gives the play he took, the report
/// does not name a reason.
#[test]
fn a_reason_is_named_only_if_that_rule_gives_the_play_he_took() {
    // On his way to first with the ball, he keeps going for a small gain at second.
    let options = |second: f64| {
        vec![
            worth(play(1, "carry", 0.9, 0.5), 1.0, 0.9),
            worth(play(2, "throw", 0.99, 0.5), 1.0, second),
        ]
    };
    let view = |second: f64, before: bool, to: f64| {
        let mut set_off = row("carry", 1, 2.1, options(0.5));
        set_off.until = to;
        let c = [set_off, row("carry", 1, 2.5, options(second))];
        let h = hold(if before { &c } else { &c[1..] }, None);
        let d = chances::decide(&h);
        (d.act, d.view, replays(&h).last().copied())
    };
    let run = |why, by| (Act::CarryFirst, View::Rejected(why), Some(by));
    let kept = run(Why::KeptCarry, SAME);
    let unknown = run(Why::Unexplained, DIFFERS);
    assert_eq!(view(0.98, true, 2.5 - DT), kept);
    // Too much to gain, or no run before this row.
    assert_eq!(view(1.05, true, 2.5 - DT), unknown);
    assert_eq!(view(0.98, false, 2.5 - DT), unknown);
    // With a gap after the run the trace does not say if he was still on his way.
    let gap = run(Why::Unexplained, Replay::Unknown);
    assert_eq!(view(0.98, true, 2.3), gap);

    // The pitcher's caution needs another play to take instead, and it is about a throw.
    let why = |second: OptionEstimate, first: OptionEstimate| {
        let mut c = [row("throw", 1, 2.8, vec![second, first])];
        c[0].holder = PITCHER;
        chances::decide(&hold(&c, Some((2.8, 1)))).view
    };
    let throw = play(2, "throw", 0.99, 0.5);
    let first = play(1, "throw", 0.8, 0.5);
    let caution = View::Rejected(Why::PitcherCaution);
    let unknown = View::Rejected(Why::Unexplained);
    assert_eq!(why(throw.clone(), first.clone()), caution);
    assert_eq!(why(throw, play(1, "throw", 0.2, 0.0)), unknown);
    assert_eq!(why(play(2, "carry", 0.99, 0.5), first.clone()), unknown);
}

/// A table with two out: the throw to second, and the throw to first `first` s ahead of the
/// batter. Both are too far for a soft toss.
fn two_out(action: &'static str, base: u8, t: f64, second: f64, first: f64) -> Choice {
    let mut options = vec![
        play(2, "throw", 0.99, second),
        worth(play(1, "throw", 0.8, first), 1.0, 0.64),
    ];
    for o in &mut options {
        o.distance = 30.0;
    }
    let mut c = row(action, base, t, options);
    c.outs = 2;
    c
}

/// The two-out choice is worked out before looking at the play he took, and carried forward.
#[test]
fn the_two_out_choice_comes_from_the_trace_and_not_from_the_play() {
    let seen = |c: &[Choice]| {
        let sent = c.last().map(|c| (c.t, c.base));
        let h = hold(c, sent);
        (chances::decide(&h).view, replays(&h))
    };
    let unknown = View::Rejected(Why::Unexplained);
    // First is worth less and he throws there. A row that names the choice explains it, also on
    // a later row where first is no longer routine.
    let named = |later| {
        [
            two_out("decide", 1, 2.1, 0.5, 0.3),
            two_out("throw", 1, 2.8, 0.5, later),
        ]
    };
    let first = Replay::Same(Basis::Recorded(1));
    let routine = View::Rejected(Why::TwoOutRoutine);
    assert_eq!(seen(&named(0.3)), (routine, vec![first, first]));
    assert_eq!(seen(&named(0.24)), (routine, vec![first, first]));
    // With no such row he settled nothing: neither at 0.24 s, where the rule cannot, nor above
    // it, where the game would have written one. Both functions say so.
    for hand in [0.24, 0.26] {
        let c = [two_out("throw", 1, 2.8, 0.5, hand)];
        assert_eq!(seen(&c), (unknown, vec![DIFFERS]), "{hand}");
    }
    // Neither force is routine, and he throws to second against the values: no credit.
    let mut c = [two_out("throw", 2, 2.8, 0.1, 0.2)];
    for (o, value) in c[0].options.iter_mut().zip([0.5, 0.9]) {
        o.value = Some(value);
    }
    assert_eq!(seen(&c).1, [DIFFERS]);
    // A pitcher can settle while he holds the ball, and no row says so.
    let mut c = [two_out("throw", 1, 2.8, 0.5, 0.3)];
    c[0].holder = PITCHER;
    assert_eq!(seen(&c), (unknown, vec![Replay::Unknown]));
    // Where the values alone give the play, no choice is needed or named.
    let c = [two_out("throw", 2, 2.8, 0.5, 0.3)];
    assert_eq!(seen(&c).1, [SAME]);
    // A row of another kind, such as a man who only holds the ball, settles nothing.
    let [named, throw] = named(0.3);
    let held = Choice {
        selected_option: None,
        ..two_out("hold", 0, 2.0, 0.5, 0.3)
    };
    assert_eq!(seen(&[held, named, throw]), (routine, vec![first, first]));
    // With a row that names second, a throw to first is not explained.
    let c = [
        two_out("decide", 2, 2.1, 0.5, 0.3),
        two_out("throw", 1, 2.8, 0.5, 0.3),
    ];
    assert_eq!(seen(&c).1, [SAME, DIFFERS]);
}

/// The rule itself: first if it is routine, unless second is routine and half a second sooner.
#[test]
fn the_open_two_out_choice_is_the_live_rule() {
    let open =
        |second: f64, first: f64| chances::open_choice(&two_out("decide", 1, 2.1, second, first));
    assert_eq!(open(0.5, 0.24), Some(None));
    assert_eq!(open(0.24, 0.3), Some(Some(1)));
    assert_eq!(open(0.79, 0.3), Some(Some(1)));
    assert_eq!(open(0.81, 0.3), Some(Some(2)));
    let mut c = two_out("decide", 1, 2.1, 0.81, 0.3);
    // One of the two is no play, or there are fewer outs: no such choice.
    c.options[0].p_out = Some(0.3);
    assert_eq!(chances::open_choice(&c), Some(None));
    let mut c = two_out("decide", 1, 2.1, 0.81, 0.3);
    c.outs = 1;
    assert_eq!(chances::open_choice(&c), Some(None));
    // In range of a soft toss its cost is not in the trace. It can only bring that out nearer.
    let near = |base: u8, second: f64| {
        let mut c = two_out("decide", 1, 2.1, second, 0.3);
        for o in c.options.iter_mut().filter(|o| o.base == base) {
            o.distance = 8.0;
        }
        chances::open_choice(&c)
    };
    assert_eq!(near(2, 0.81), Some(Some(2)));
    assert_eq!(near(2, 0.79), None);
    assert_eq!(near(1, 0.79), Some(Some(1)));
    assert_eq!(near(1, 0.81), None);
}

/// Setting off with the ball settles the choice too, and the game writes no row that names it.
#[test]
fn a_choice_settled_on_the_run_is_inferred() {
    let run = |base: u8, hand: [f64; 2]| {
        let mut c = two_out("carry", base, 2.1, hand[0], hand[1]);
        c.options[usize::from(base == 1)].kind = "carry";
        c.selected_option = Some(usize::from(base == 1));
        c
    };
    let replay = |c: &[Choice]| replays(&hold(c, None));
    // He runs to first, and second is worth more.
    let c = [run(1, [0.5, 0.3])];
    assert_eq!(replay(&c), [Replay::Same(Basis::Inferred(1))]);
    let h = hold(&c, None);
    let d = chances::decide(&h);
    assert_eq!(d.view, View::Rejected(Why::TwoOutInferred));
    // First is not routine: the rule settles nothing, and the run is not explained.
    assert_eq!(replay(&[run(1, [0.5, 0.24])]), [DIFFERS]);
    // He settled nothing then, so a later table does not change that.
    let mut throw = two_out("throw", 1, 2.8, 0.5, 0.3);
    throw.holder = SHORTSTOP;
    let c = [run(2, [0.5, 0.24]), throw];
    assert_eq!(chances::settled(&[&c[0], &c[1]], &c[1]), Settled::No);
}

fn standing(t: f64) -> Tick {
    Tick {
        t,
        job: [0; 9],
        pos: [Vec3::default(); 9],
        vel: [Vec3::default(); 9],
        target: [base_pos(2); 9],
        backs: [0; 9],
        holder: None,
        throw: None,
    }
}

/// A place is recorded after the step and used on the next tick. A man who gets to the bag on
/// the tick that ends the force was not there in time.
#[test]
fn a_place_counts_from_the_tick_that_can_use_it() {
    let bag = base_pos(2);
    let ticks: Vec<Tick> = [0.64, 0.59, 0.5]
        .iter()
        .enumerate()
        .map(|(k, m)| {
            let mut x = standing(1.0 + k as f64 * DT);
            x.pos[3] = Vec3::new(bag.x + m, bag.y, 0.0);
            x.job[3] = 12;
            x
        })
        .collect();
    let at = |until: f64| chances::cover(&ticks, 3, until).unwrap();
    // He is inside 0.6 m after the step of the second tick. The third one can use that.
    assert_eq!(at(1.0 + DT).touch_at, None);
    assert_eq!(at(1.0 + 2.0 * DT).touch_at, Some(1.0 + DT + DT));
    // In reach of a throw from the first record, so usable on the second tick. The job is not
    // a place: its time is the tick he was given it.
    assert_eq!(at(1.0).reach_at, None);
    assert_eq!(at(1.0 + DT).reach_at, Some(1.0 + DT));
    assert_eq!(at(1.0).job_at, Some(1.0));
}

#[test]
fn both_middle_infielders_are_followed() {
    let bag = base_pos(2);
    let ticks: Vec<Tick> = (0..60)
        .map(|k| {
            let t = f64::from(k) * DT;
            let mut x = standing(t);
            x.pos[3] = Vec3::new(bag.x + 8.0 - 2.0 * t, bag.y, 0.0);
            x.pos[5] = Vec3::new(bag.x - 13.0, bag.y, 0.0);
            // The second baseman goes for the ball and takes second when it is in hand. The
            // shortstop has second until then.
            (x.job[3], x.job[5]) = if t < 0.5 { (1, 12) } else { (12, 30) };
            x
        })
        .collect();
    let [near, far] = chances::middle_men(&ticks, 0.5, 2.0).unwrap();
    assert_eq!((near.i, far.i), (3, 5));
    assert!((near.start_m - 8.0).abs() < 1e-9 && (far.start_m - 13.0).abs() < 1e-9);
    // The place that the play could use at the gather is the one of the tick before.
    assert!((near.gather_m.unwrap() - (7.0 + 2.0 * DT)).abs() < 1e-9);
    assert!(near.chased && !far.chased);
    let codes = |m: &chances::MiddleMan| m.jobs.iter().map(|j| j.1).collect::<Vec<_>>();
    assert_eq!((codes(&near), codes(&far)), (vec![1, 12], vec![12, 30]));
    // A man who goes for a loose ball after the gather had not gone for this one.
    let [near, _] = chances::middle_men(&ticks, 0.0, 2.0).unwrap();
    assert!(!near.chased);
    // What comes after the force is over is not followed.
    let [near, _] = chances::middle_men(&ticks, 0.5, 0.4).unwrap();
    assert_eq!(codes(&near), [1]);
}

#[test]
fn the_way_of_the_cover_man() {
    // 10 m from second, still for half a second, then straight to it at 5 m/s.
    let (bag, still, mps, from) = (base_pos(2), 0.5, 5.0, 10.0);
    let ticks: Vec<Tick> = (0..240)
        .map(|k| {
            let t = f64::from(k) / 60.0;
            let gone = ((t - still).max(0.0) * mps).min(from);
            let mut x = standing(t);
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
    near(c.reach_at, still + (from - RECEIVE_REACH_M) / mps + DT);
    near(c.touch_at, still + (from - BAG_TOUCH_M) / mps + DT);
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

/// The trace only watches. In real games every throw that it records has one label, whose base
/// is the one he threw to. And the copy of the live choice takes the play that the game took.
#[test]
fn watching_the_choices_changes_no_game_and_every_throw_has_its_label() {
    let (mut throws, mut named) = ([0; 2], 0);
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
                    second_taken: c.runners.iter().any(|r| r.start == 2),
                    holder: c.holder,
                    gather: c.possession,
                    runner: o.runner,
                    choices: &rows,
                    ..hold(&[], Some((c.t, o.base)))
                };
                let same = replays(&h);
                let differs = |r: &Replay| matches!(r, Replay::Differs(_));
                assert!(!same.is_empty() && !same.iter().any(differs), "{same:?}");
                for x in chances::played(&h) {
                    assert!(rows.iter().any(|r| r.t == x.t));
                    // Where the rule can be worked out, it gives the base that the row names.
                    if let Some((Settled::Recorded(b), Some(rule))) = x.decided {
                        assert_eq!(rule, Some(b));
                        named += 1;
                    }
                }
                let d = chances::decide(&h);
                assert_eq!(d.release.map(|r| r.t), Some(c.t));
                let second = o.base == 2;
                assert!(!second || d.throw.is_some() && d.release_throw.is_some());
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
    assert!(named > 0, "no row names a two-out choice");
}
