//! The physical outfielder under an open fly (Phase 5, #857;
//! docs/calibration/2027-01-02-outfield-fly.md). Every check finds its plays
//! by what happened in them and fails when it finds none.
use super::*;
use crate::live::first_base_contact::{CLOSE_S, Kind};
use crate::live::outfield_fly::{
    Config, Evidence, Handback, LENT_AT_NEW_BALL, Man, ManTrack, NO_POSE_FROM,
};

/// One fly to center and what the center fielder did with it.
struct Fly {
    out: LiveOutput,
    /// When the ball would come down untouched.
    down: f64,
    cf: AgentId,
}

impl Fly {
    fn man(&self) -> &ManTrack {
        let track = self
            .out
            .outfield_fly
            .as_ref()
            .expect("the physical outfield is on");
        track
            .men
            .iter()
            .find(|m| m.id == self.cf)
            .expect("a center fielder")
    }

    fn evidence(&self) -> Evidence {
        self.man().evidence
    }

    /// Where `fact` stands in the order the rules heard the facts.
    fn heard(&self, fact: impl Fn(&Input) -> bool) -> Option<usize> {
        self.out.facts.iter().position(fact)
    }

    /// The center fielder had the ball before it came down.
    fn caught(&self) -> bool {
        self.out
            .secured
            .first()
            .is_some_and(|s| s.0 < self.down && s.1 == self.cf)
    }

    /// A fielder's glove or body touched the ball at `t`.
    fn touched_at(&self, t: f64) -> bool {
        self.out.facts.iter().any(|f| {
            matches!(f, Input::BallTouched { t: at, what: Touch::Fielder { .. } } if (at - t).abs() < 1e-9)
        })
    }
}

/// How he is set up for one fly.
#[derive(Clone, Copy)]
struct Setup {
    cfg: Option<Config>,
    record: bool,
    reaction: f64,
    hands: f64,
    /// How hard the ball is hit, m/s.
    speed: f64,
    /// A unit vector toward the sun, if it is out.
    sun: Option<Vec3>,
    /// The batter's top speed, m/s.
    batter: f64,
}

const PLAIN: Setup = Setup {
    cfg: None,
    record: false,
    reaction: 0.20,
    hands: 0.0165,
    speed: 35.0,
    sun: None,
    batter: 8.2,
};

fn on(cfg: Config) -> Setup {
    Setup {
        cfg: Some(cfg),
        ..PLAIN
    }
}

/// His feet and his glove, with the ordinary read of the ball and no fitted
/// loss on his line of sight.
fn feet_and_glove() -> Config {
    Config {
        caution: false,
        ..Config::default()
    }
}

/// A fly to center (28° up at `setup.speed`) that comes down `away` m from the
/// center fielder's spot, on side `side` of eight around him.
fn fly(away: f64, side: u32, setup: Setup) -> Fly {
    let fx = fixture(&[]);
    let launch = 28.0_f64.to_radians();
    let v = Vec3::new(0.0, m::cos(launch), m::sin(launch)) * setup.speed;
    let ball = typical_ball(&fx.env, Vec3::new(0.0, 0.5, 1.0), v);
    let batter = RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: setup.batter,
        tau_s: bb_agents::running::LEAGUE_TAU_S,
    };
    let mut inp = input(&fx, vec![batter]);
    let path = batted_path(&fx.env, &fx.field, ball, inp.t_contact, |_, _| (0.0, 0.0));
    let (down, x, y) = path.first_bounce().expect("it comes down");
    let turn = f64::from(side) * core::f64::consts::TAU / 8.0;
    let spot = Vec3::new(x, y, 0.0) + Vec3::new(m::cos(turn), m::sin(turn), 0.0) * away;
    inp.fattrs = core::array::from_fn(FielderAttrs::average);
    (inp.fattrs[CF].reaction, inp.fattrs[CF].hands) = (setup.reaction, setup.hands);
    (inp.ball, inp.play, inp.record) = (ball, side, setup.record);
    inp.sun = setup.sun;
    inp.of_home = Some([
        Vec3::new(-45.0, 70.0, 0.0),
        spot,
        Vec3::new(45.0, 70.0, 0.0),
    ]);
    let physical = Physical {
        first_base: false,
        outfield: setup.cfg,
    };
    let out = simulate_live_physical(&inp, &mut fx.st.clone(), physical);
    Fly {
        out,
        down,
        cf: inp.fielders[CF],
    }
}

/// Flies from a step away to past his range, on every side of him.
fn flies(setup: Setup) -> Vec<Fly> {
    let aways = [
        3.0, 8.0, 12.0, 15.0, 17.0, 19.0, 20.0, 21.0, 22.0, 23.0, 24.0, 26.0,
    ];
    aways
        .iter()
        .flat_map(|&away| (0..8).map(move |side| fly(away, side, setup)))
        .collect()
}

/// Recording keeps a history and changes nothing a player or the rules see.
#[test]
fn recording_does_not_change_the_play() {
    let (kept, plain) = (
        flies(Setup {
            record: true,
            ..on(Config::default())
        }),
        flies(on(Config::default())),
    );
    let (mut catches, mut others) = (0, 0);
    for (a, b) in kept.iter().zip(&plain) {
        assert_eq!(a.out.facts, b.out.facts);
        assert_eq!(a.out.secured, b.out.secured);
        assert_eq!(a.out.scorer_muffs.len(), b.out.scorer_muffs.len());
        let (ta, tb) = (
            a.out.outfield_fly.as_ref().unwrap(),
            b.out.outfield_fly.as_ref().unwrap(),
        );
        for (ma, mb) in ta.men.iter().zip(&tb.men) {
            assert_eq!(ma.evidence, mb.evidence);
            assert_eq!((ma.ticks, ma.missing_poses), (mb.ticks, mb.missing_poses));
            assert!(mb.frames.is_empty());
            assert_eq!(ma.frames.len(), ma.ticks);
        }
        if a.evidence().control.is_some() {
            catches += 1;
        } else {
            others += 1;
        }
    }
    assert!(
        catches > 0 && others > 0,
        "{catches} catches, {others} others"
    );
}

/// With the mode on, a ball on the ground is the ordinary play: when no
/// outfielder's body ran a chase, every fact is the same.
#[test]
fn a_ground_ball_is_the_ordinary_play() {
    let fx = fixture(&[]);
    let mut left_alone = 0;
    for k in 0..12 {
        let (launch, aim) = (
            (f64::from(k % 4) * 3.0 - 4.0).to_radians(),
            (f64::from(k) * 7.0 - 38.0).to_radians(),
        );
        let v = Vec3::new(
            m::sin(aim) * m::cos(launch),
            m::cos(aim) * m::cos(launch),
            m::sin(launch),
        ) * 38.0;
        let batter = RunnerIn {
            id: fx.st.batter,
            base: 0,
            speed: 8.2,
            tau_s: bb_agents::running::LEAGUE_TAU_S,
        };
        let mut inp = input(&fx, vec![batter]);
        inp.fattrs = core::array::from_fn(FielderAttrs::average);
        (inp.ball, inp.play) = (typical_ball(&fx.env, Vec3::new(0.0, 0.5, 0.8), v), k);
        let plain = simulate_live(&inp, &mut fx.st.clone());
        let physical = Physical {
            first_base: false,
            outfield: Some(Config::default()),
        };
        let with = simulate_live_physical(&inp, &mut fx.st.clone(), physical);
        assert!(plain.outfield_fly.is_none());
        let track = with.outfield_fly.as_ref().unwrap();
        if track.men.iter().any(|m| m.evidence.engaged.is_some()) {
            continue;
        }
        left_alone += 1;
        assert_eq!(plain.facts, with.facts);
        assert_eq!(plain.secured, with.secured);
    }
    assert!(
        left_alone > 0,
        "no ground ball was left to the ordinary model"
    );
}

/// His body's chase is of a ball in the air. When a ball he chased comes
/// down untouched, nothing more is measured for him: the ball on the
/// ground is the ordinary model's.
#[test]
fn his_chase_ends_when_the_ball_comes_down() {
    let mut given_up = 0;
    for f in flies(Setup {
        record: true,
        ..on(Config::default())
    }) {
        let e = f.evidence();
        let Some((_, last)) = e.engaged else { continue };
        if e.hit.is_some() || f.caught() {
            continue;
        }
        given_up += 1;
        assert!(last <= f.down + DT, "his body chased a ball on the ground");
        assert!(e.control.is_none());
        assert!(e.missed.is_none_or(|(at, _)| at <= f.down + DT));
        let after: Vec<_> = f
            .man()
            .frames
            .iter()
            .filter(|fr| fr.t > f.down + DT)
            .collect();
        assert!(
            after
                .iter()
                .all(|fr| !fr.engaged && fr.glove_normal.is_none())
        );
    }
    assert!(given_up > 0, "every chased fly was touched");
}

/// A catch is a ball into the pocket, then a glove that takes [`CLOSE_S`] to
/// close, then control. The rules hear of each at its own measured time.
#[test]
fn a_catch_is_a_pocket_entry_then_a_closed_glove() {
    let mut catches = 0;
    for f in flies(on(Config::default())) {
        let e = f.evidence();
        let Some(control) = e.control else { continue };
        let hit = e.hit.expect("control follows a contact");
        assert_eq!(hit.kind, Kind::Pocket);
        assert!(
            e.reach_from.is_some_and(|from| from < hit.t),
            "his glove went up first"
        );
        assert!((control - (hit.t + CLOSE_S)).abs() < 1e-12);
        assert!(f.touched_at(hit.t));
        assert_eq!(f.out.secured.first(), Some(&(control, f.cf)));
        assert_eq!(f.out.first_handling, Some((hit.t, f.cf)));
        assert!(f.caught());
        catches += 1;
    }
    assert!(catches > 0, "{catches} catches");
}

/// A runner's base touch is sampled at the end of a tick. A glove meets the
/// ball at its own time inside the tick. When both fall in one tick, the
/// rules hear of the glove first and at its own time: first touch decides
/// when a runner may leave his base.
#[test]
fn the_rules_hear_of_the_glove_before_a_later_base_touch() {
    let (mut catches, mut close) = (0, 0);
    // A fast batter comes to first base as a deep fly comes down: the
    // harder it is hit, the later it comes down, and the faster he is, the
    // sooner he is there.
    for k in 0..540 {
        let setup = Setup {
            speed: 40.5 + 0.06 * f64::from(k % 18),
            batter: 8.3 + 0.02 * f64::from(k / 18),
            ..on(Config::default())
        };
        let f = fly(4.0, 2, setup);
        let e = f.evidence();
        let (Some(hit), Some(control)) = (e.hit, e.control) else {
            continue;
        };
        catches += 1;
        let glove = f
            .heard(|x| {
                matches!(
                    x,
                    Input::BallTouched {
                        what: Touch::Fielder { .. },
                        ..
                    }
                )
            })
            .expect("the rules heard of the touch");
        let held = f
            .heard(|x| matches!(x, Input::GloveSecured { .. }))
            .expect("the rules heard of the control");
        for (i, fact) in f.out.facts.iter().enumerate() {
            let (Input::BaseTouched { t, .. } | Input::BaseLeft { t, .. }) = *fact else {
                continue;
            };
            // A base fact later than the glove is heard after it.
            assert!(
                t < hit.t || i > glove,
                "a base fact at {t} before the touch at {}",
                hit.t
            );
            assert!(
                t < control || i > held,
                "a base fact at {t} before control at {control}"
            );
            close +=
                usize::from((0.0..DT).contains(&(t - hit.t)) || (0.0..DT).contains(&(t - control)));
        }
        // Both glove facts keep their measured times.
        assert!(f.touched_at(hit.t));
        assert_eq!(f.out.secured.first(), Some(&(control, f.cf)));
    }
    eprintln!("{catches} catches, {close} base facts in the tick of a glove fact");
    assert!(
        catches > 0 && close > 0,
        "{catches} catches, {close} base facts in the tick of a glove fact"
    );
}

/// A ball on the rim of his glove is touched, never controlled by that
/// glove, and comes off it live. Poor hands put more balls on the rim.
#[test]
fn a_ball_off_the_rim_stays_live() {
    let rims = |hands: f64| {
        let mut rims = 0;
        for f in flies(Setup {
            hands,
            record: true,
            ..on(feet_and_glove())
        }) {
            let e = f.evidence();
            let Some(hit) = e.hit.filter(|h| h.kind == Kind::Rim) else {
                continue;
            };
            rims += 1;
            assert!(e.control.is_none());
            assert!(f.touched_at(hit.t));
            // The scorer hears of a fly ball he touched and did not hold,
            // at the time it struck the rim.
            assert!(
                f.out
                    .scorer_muffs
                    .iter()
                    .any(|m| m.fielder == f.cf && m.touched && m.in_flight && m.t == hit.t)
            );
            assert!(!f.out.secured.iter().any(|s| s.0 <= hit.t + CLOSE_S));
            // The ball left the rim with the velocity the glove gave it.
            let after: Vec<_> = f
                .out
                .ball_track
                .iter()
                .filter(|p| p.0 > hit.t)
                .take(3)
                .collect();
            assert!(after.len() == 3, "the ball is still in the recording");
            let moved = (after[2].1 - hit.point).norm();
            assert!(moved > 0.01, "it moved on {moved:.3} m");
            assert!(hit.velocity != hit.incoming);
        }
        rims
    };
    let (sure, poor) = (rims(0.0), rims(0.09));
    eprintln!("rim hits: {sure} with sure hands, {poor} with poor hands");
    assert!(poor > sure, "{poor} against {sure}");
}

/// While he doubts the ball's depth his fitted speed losses apply, and they
/// are switched off once he sees the bend. They are his own again before
/// the ordinary model reads any new ball: one off his rim, or one that came
/// out of a glove that did not close.
#[test]
fn a_ball_off_his_glove_finds_his_fitted_speeds_restored() {
    LENT_AT_NEW_BALL.with(|n| n.set(0));
    let mut after_the_bend = 0;
    for hands in [0.05, 0.09, 0.14] {
        for f in flies(Setup {
            hands,
            ..on(Config::default())
        }) {
            let e = f.evidence();
            let rim = e.hit.filter(|h| h.kind == Kind::Rim);
            after_the_bend +=
                usize::from(rim.is_some_and(|h| e.bend_seen.is_some_and(|seen| seen.0 < h.t)));
        }
    }
    assert!(after_the_bend > 0, "no rim strike after he saw the bend");
    assert_eq!(LENT_AT_NEW_BALL.with(core::cell::Cell::get), 0);
}

/// A glove that cannot be shown closed has no control. The ball comes out
/// in the air, live, and the scorer hears of a fly ball touched and lost.
#[test]
fn a_glove_that_never_closes_lets_the_ball_go() {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            NO_POSE_FROM.with(|t| t.set(f64::INFINITY));
        }
    }
    let _reset = Reset;
    let mut let_go = 0;
    for side in 0..8 {
        let setup = Setup {
            record: true,
            ..on(Config::default())
        };
        NO_POSE_FROM.with(|t| t.set(f64::INFINITY));
        let caught = fly(8.0, side, setup);
        let Some(hit) = caught.evidence().hit.filter(|h| h.kind == Kind::Pocket) else {
            continue;
        };
        assert!(caught.evidence().control.is_some());
        // The same fly, with no pose from the tick after the ball went in.
        NO_POSE_FROM.with(|t| t.set(hit.t + DT));
        let f = fly(8.0, side, setup);
        let e = f.evidence();
        assert_eq!(e.hit, Some(hit), "the ball went in as before");
        assert!(e.control.is_none() && f.man().missing_poses > 0);
        assert!(!f.out.secured.iter().any(|s| s.0 <= hit.t + CLOSE_S + DT));
        assert!(
            f.out
                .scorer_muffs
                .iter()
                .any(|m| m.fielder == f.cf && m.touched && m.in_flight)
        );
        // It is a live ball again: it comes to the ground, or somebody
        // takes it later than the glove would have closed.
        let grounded = f.out.facts.iter().any(
            |x| matches!(x, Input::BallTouched { t, what: Touch::Ground { .. } } if *t > hit.t),
        );
        assert!(grounded || f.out.secured.iter().any(|s| s.0 > hit.t + CLOSE_S + DT));
        let_go += 1;
    }
    assert!(let_go > 0, "no pocket entry to take the pose from");
}

/// From pocket entry to control the ball is in the closing glove. The
/// recorder and every man who looks at it see it there, not on the path
/// it would have flown.
#[test]
fn a_ball_in_a_closing_glove_is_seen_in_the_pocket() {
    let mut seen = 0;
    for f in flies(Setup {
        record: true,
        ..on(Config::default())
    }) {
        let e = f.evidence();
        let (Some(hit), Some(control)) = (e.hit, e.control) else {
            continue;
        };
        let origin = f.out.outfield_fly.as_ref().unwrap().origin;
        for frame in f
            .man()
            .frames
            .iter()
            .filter(|fr| fr.t > hit.t && fr.t < control)
        {
            let pocket = origin + frame.pose.expect("a closing glove has a pose").pocket;
            let ball = f
                .out
                .ball_track
                .iter()
                .find(|p| p.0 == frame.t)
                .expect("the recorder has this tick")
                .1;
            // Inside the glove's opening, and slower than the ball came in.
            assert!((ball - pocket).norm() <= crate::body::geometry::RIM);
            assert!(frame.in_pocket);
            assert!((frame.ball + origin - ball).norm() < 1e-9);
            let free = hit.point + hit.incoming * (frame.t - hit.t);
            assert!((free - pocket).norm() > (ball - pocket).norm());
            seen += 1;
        }
    }
    assert!(seen > 0, "no tick between a pocket entry and control");
}

/// A ball past a glove he had up for it is not touched, and it comes down.
/// Hands this poor put the glove a whole glove's width off some balls.
#[test]
fn a_ball_past_his_glove_is_not_touched() {
    let (mut misses, mut within_reach) = (0, 0);
    for f in flies(Setup {
        hands: 0.2,
        ..on(feet_and_glove())
    }) {
        let e = f.evidence();
        let Some((at, gap)) = e.missed else { continue };
        misses += 1;
        assert!(e.hit.is_none() && e.control.is_none());
        assert!(gap > 0.0 && at <= f.down + DT);
        assert!(e.reach_from.is_some_and(|from| from <= at));
        assert!(!f.caught());
        // The scorer hears of a fly ball that went by within his reach as
        // it was then: in the air, at that time, untouched.
        let noted: Vec<_> = f
            .out
            .scorer_muffs
            .iter()
            .filter(|m| m.fielder == f.cf && m.t == at)
            .collect();
        assert!(
            noted
                .iter()
                .all(|m| m.in_flight && !m.touched && m.at.z > 0.0)
        );
        within_reach += noted.len();
        let first_touch = f.out.facts.iter().find_map(|x| match x {
            Input::BallTouched {
                t,
                what: Touch::Fielder { .. },
            } => Some(*t),
            _ => None,
        });
        assert!(
            first_touch.is_none_or(|t| t > f.down - DT),
            "nobody touched it in the air"
        );
    }
    assert!(
        misses > 0 && within_reach > 0,
        "{misses} balls went by a raised glove, {within_reach} within his reach"
    );
}

/// The same flies, the same man, a later start: he loses catches he makes
/// with his ordinary read, and gains none.
#[test]
fn a_late_read_costs_catches_he_otherwise_makes() {
    let (prompt, late) = (
        flies(on(feet_and_glove())),
        flies(Setup {
            reaction: 0.75,
            ..on(feet_and_glove())
        }),
    );
    let lost = prompt
        .iter()
        .zip(&late)
        .filter(|(a, b)| a.caught() && !b.caught())
        .count();
    let gained = prompt
        .iter()
        .zip(&late)
        .filter(|(a, b)| !a.caught() && b.caught())
        .count();
    eprintln!("a late read: {lost} catches lost, {gained} gained");
    assert!(lost > gained, "{lost} lost, {gained} gained");
}

/// His feet cost him balls that the ordinary step (any turn at any instant)
/// reaches.
#[test]
fn his_feet_cost_catches_the_ordinary_step_makes() {
    let ordinary = Config {
        body: false,
        glove: false,
        ..feet_and_glove()
    };
    let feet = Config {
        glove: false,
        ..feet_and_glove()
    };
    let (a, b) = (flies(on(ordinary)), flies(on(feet)));
    let lost = a
        .iter()
        .zip(&b)
        .filter(|(a, b)| a.caught() && !b.caught())
        .count();
    let gained = a
        .iter()
        .zip(&b)
        .filter(|(a, b)| !a.caught() && b.caught())
        .count();
    eprintln!("his feet: {lost} catches lost, {gained} gained");
    assert!(lost > gained, "{lost} lost, {gained} gained");
}

/// The fitted loss on his line of sight lasts until he sees the ball's angle
/// bend, and is not applied a second time after that. On the same flies
/// straight in at him and straight back over him he covers most with no
/// loss and least with the loss for the whole chase. The sooner he sees the
/// bend, the more ground he covers: sharper eyes than the laboratory's
/// figure cover more than the game's setting.
#[test]
fn the_fitted_line_loss_ends_when_he_sees_the_bend() {
    let covered = |cfg: Config| -> (f64, usize) {
        let runs: Vec<_> = [2u32, 6]
            .iter()
            .flat_map(|&side| {
                [15.0, 19.0, 23.0].map(|away| {
                    fly(
                        away,
                        side,
                        Setup {
                            record: true,
                            ..on(cfg)
                        },
                    )
                })
            })
            .map(|f| {
                let man = f.man();
                let upto = f.down.min(man.evidence.hit.map_or(f.down, |h| h.t));
                let run: Vec<_> = man.frames.iter().filter(|fr| fr.t <= upto).collect();
                (
                    (run[run.len() - 1].root - run[0].root).norm(),
                    man.evidence.bend_seen.is_some(),
                )
            })
            .collect();
        (
            runs.iter().map(|r| r.0).sum(),
            runs.iter().filter(|r| r.1).count(),
        )
    };
    let (none, _) = covered(feet_and_glove());
    let (game, seen) = covered(Config::default());
    let (sharp, seen_sharp) = covered(Config {
        weber_pct: 5,
        ..Config::default()
    });
    let (whole, _) = covered(Config {
        line_loss: true,
        caution: false,
        ..Config::default()
    });
    eprintln!(
        "straight in and back, m covered: {none:.1} with no loss, {sharp:.1} with sharp eyes ({seen_sharp} of 6 saw the bend), {game:.1} with the game's eyes ({seen} of 6), {whole:.1} with the loss throughout"
    );
    assert!(seen > 0 && seen_sharp >= seen);
    assert!(none > whole);
    assert!(game >= whole - 0.1 && game <= sharp + 0.1);
    assert!(sharp > whole && sharp <= none + 0.5);
}

/// A ball at the wall goes back to the ordinary model, and that is recorded.
#[test]
fn a_ball_at_the_wall_is_left_to_the_ordinary_model() {
    let fx = fixture(&[]);
    let mut walls = 0;
    for k in 0..10 {
        let launch = 30.0_f64.to_radians();
        let v = Vec3::new(0.0, m::cos(launch), m::sin(launch)) * (41.0 + f64::from(k));
        let batter = RunnerIn {
            id: fx.st.batter,
            base: 0,
            speed: 8.2,
            tau_s: bb_agents::running::LEAGUE_TAU_S,
        };
        let mut inp = input(&fx, vec![batter]);
        inp.fattrs = core::array::from_fn(FielderAttrs::average);
        (inp.ball, inp.play) = (typical_ball(&fx.env, Vec3::new(0.0, 0.5, 1.0), v), k);
        let physical = Physical {
            first_base: false,
            outfield: Some(Config::default()),
        };
        let out = simulate_live_physical(&inp, &mut fx.st.clone(), physical);
        let track = out.outfield_fly.as_ref().unwrap();
        for man in &track.men {
            if matches!(man.evidence.handed_back, Some((_, Handback::Wall))) {
                walls += 1;
                assert!(man.evidence.hit.is_none() && man.evidence.control.is_none());
            }
        }
    }
    assert!(walls > 0, "{walls} balls at the wall");
}

/// A running man in the air has nothing to turn against: the cut he asks for
/// waits for his next shoe on the ground. So the same cut starts at once
/// from a planted shoe and later from the air.
#[test]
fn a_cut_waits_for_a_shoe_on_the_ground() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![]);
    let inp: &'static LiveInput<'static> = Box::leak(Box::new(LiveInput {
        fattrs: core::array::from_fn(FielderAttrs::average),
        ..inp_static(inp)
    }));
    let st: &'static mut RulesState = Box::leak(Box::new(fx.st.clone()));
    let sim = new_sim(inp, st);
    let origin = base_pos(1);
    let heading = Vec3::new(1.0, 0.0, 0.0);
    let to_ball = Vec3::new(0.0, -1.0, 0.0);
    // He runs at a steady 7 m/s. `lead` ticks on, his goal moves 20 m to
    // his left. (Shoe down when he asked, ticks until his path first bent,
    // m to his left half a second on.)
    let cut_after = |lead: usize| -> (bool, usize, f64) {
        let mut fd = sim.f[CF].clone();
        (fd.pos, fd.vel, fd.role) = (Vec3::new(0.0, 80.0, 0.0), heading * 7.0, Role::Chase);
        fd.be_there_by = None;
        let mut man = Man::new(CF, &fd, origin).unwrap();
        for _ in 0..(90 + lead) {
            fd.pos += fd.vel * DT;
            man.gait.advance(DT, fd.pos - origin, fd.vel, heading);
        }
        let stance = man.gait.stance();
        let down = stance.left.planted || stance.right.planted;
        let from = fd.pos;
        fd.target = fd.pos + Vec3::new(20.0, 20.0, 0.0);
        let mut first = None;
        for tick in 1..=30 {
            let before = fd.vel;
            let stance = man.gait.stance();
            let planted = stance.left.planted || stance.right.planted;
            let want = fielder_step(&fd, 10.0, 0.4).1;
            fd.prior_vel = fd.vel;
            fd.vel = man.limited(&fd, want, to_ball, DT);
            let bent = (before.x * fd.vel.y - before.y * fd.vel.x).abs() > 1e-9;
            // In the air his path does not bend.
            assert!(planted || !bent, "a turn in the air");
            if bent && first.is_none() {
                first = Some(tick);
            }
            fd.pos += fd.vel * DT;
            man.gait.advance(DT, fd.pos - origin, fd.vel, heading);
        }
        (down, first.expect("he turned"), fd.pos.y - from.y)
    };
    let runs: Vec<_> = (0..40).map(cut_after).collect();
    let air: Vec<_> = runs.iter().filter(|r| !r.0).collect();
    let ground: Vec<_> = runs.iter().filter(|r| r.0).collect();
    assert!(
        !air.is_empty() && !ground.is_empty(),
        "{} in the air, {} on the ground",
        air.len(),
        ground.len()
    );
    assert!(
        ground.iter().all(|r| r.1 == 1),
        "a planted shoe turns him at once"
    );
    assert!(air.iter().all(|r| r.1 > 1), "in the air the cut waits");
    let (best, worst) = runs.iter().fold((f64::MIN, f64::MAX), |(hi, lo), r| {
        (hi.max(r.2), lo.min(r.2))
    });
    eprintln!(
        "{} asked in the air, {} on a shoe; half a second on he is {worst:.2} to {best:.2} m to his left",
        air.len(),
        ground.len()
    );
    assert!(
        best > worst + 0.05,
        "the plant he is on changes where he gets to"
    );
}

fn inp_static(inp: LiveInput<'_>) -> LiveInput<'static> {
    let env: &'static FlightEnv = Box::leak(Box::new(*inp.env));
    let field: &'static Field = Box::leak(Box::new(*inp.field));
    LiveInput { env, field, ..inp }
}

/// Whole games with the mode on: recording on and off give the same facts,
/// calls, measurements and final digest, pitch by pitch.
#[test]
fn whole_games_are_the_same_with_recording_on_and_off() {
    use crate::game::Game;
    let (mut chases, mut catches, mut others, mut instants) = (0, 0, 0, 0);
    for seed in 0..3 {
        let mut kept = Game::new(seed, true).with_physical_outfield();
        let mut plain = Game::new(seed, false).with_physical_outfield();
        while let Some(a) = kept.step_pitch() {
            let b = plain.step_pitch().expect("the same pitches");
            assert_eq!(a.facts, b.facts);
            assert_eq!(a.calls, b.calls);
            let (x, y) = (a.outfield_fly.as_deref(), b.outfield_fly.as_deref());
            assert_eq!(x.is_some(), y.is_some());
            let (Some(x), Some(y)) = (x, y) else { continue };
            for (mx, my) in x.men.iter().zip(&y.men) {
                assert_eq!(mx.evidence, my.evidence);
                assert_eq!((mx.ticks, mx.missing_poses), (my.ticks, my.missing_poses));
                assert!(my.frames.is_empty());
                // The viewer's ball path keeps the instant the ball met his
                // glove and the instant he had control.
                for t in [mx.evidence.hit.map(|h| h.t), mx.evidence.control] {
                    assert!(t.is_none_or(|t| a.viz.batted.iter().any(|p| p[0] == t)));
                    instants += usize::from(t.is_some());
                }
                if mx.evidence.engaged.is_some() {
                    chases += 1;
                    if mx.evidence.control.is_some() {
                        catches += 1;
                    } else {
                        others += 1;
                    }
                }
            }
        }
        assert!(plain.step_pitch().is_none());
        assert_eq!(kept.finish().digest, plain.finish().digest);
    }
    assert!(
        chases > 0 && catches > 0 && others > 0 && instants > 0,
        "{chases} chases, {catches} catches, {others} others, {instants} glove instants"
    );
}

/// With the mode off nothing is measured and the game is the ordinary game.
#[test]
fn the_mode_is_off_unless_chosen() {
    use crate::game::Game;
    let mut game = Game::new(5, false);
    let mut pitches = 0;
    while let Some(step) = game.step_pitch() {
        assert!(step.outfield_fly.is_none());
        pitches += 1;
    }
    assert!(pitches > 0);
}

/// The sun can hide the ball from him. What he judges and where he sends
/// his glove come only from the ball as he saw it.
#[test]
fn he_cannot_read_a_ball_the_sun_hides() {
    use crate::live::sun_glare::hides;
    const BEND_FROM_S: f64 = 0.4; // the sight delay and the shortest stretch he judges
    let (mut hidden_flies, mut later, mut sooner) = (0, 0, 0);
    let (mut sun_catches, mut shade_catches) = (0, 0);
    for elevation in (8..=44).step_by(4) {
        let up = f64::from(elevation).to_radians();
        let sun = Vec3::new(0.0, -m::cos(up), m::sin(up));
        for (away, side) in [(8.0, 2), (15.0, 2), (8.0, 4), (12.0, 3), (3.0, 6)] {
            let setup = Setup {
                record: true,
                ..on(Config::default())
            };
            let f = fly(
                away,
                side,
                Setup {
                    sun: Some(sun),
                    ..setup
                },
            );
            let man = f.man();
            let origin = f.out.outfield_fly.as_ref().unwrap().origin;
            // The recorded sight agrees with the game's own glare test.
            for frame in &man.frames {
                let eye = origin + frame.root + Vec3::Z * EYE_H;
                let ball = f.out.ball_track.iter().find(|p| p.0 == frame.t).unwrap().1;
                if frame.t < f.down && f.evidence().hit.is_none_or(|h| frame.t < h.t) {
                    assert_eq!(
                        frame.sees,
                        !hides(
                            sun,
                            eye,
                            ball,
                            f.out.outfield_fly.as_ref().unwrap().ball_radius
                        )
                    );
                }
            }
            let blind: Vec<f64> = man
                .frames
                .iter()
                .filter(|fr| !fr.sees && fr.t < f.down)
                .map(|fr| fr.t)
                .collect();
            if blind.is_empty() {
                continue;
            }
            hidden_flies += 1;
            let shade = fly(away, side, setup);
            // He sees the bend only after an unbroken stretch of sight.
            if let Some((seen, _)) = f.evidence().bend_seen {
                assert!(
                    !blind
                        .iter()
                        .any(|&t| t > seen - BEND_FROM_S + 1e-9 && t <= seen - 0.1 + 1e-9),
                    "he judged a bend at {seen} over a stretch the sun hid"
                );
            }
            // Where shade showed him the bend over a stretch the sun hid, the
            // sun showed it to him at another time, or never.
            if let Some((seen, _)) = shade.evidence().bend_seen
                && blind
                    .iter()
                    .any(|&t| t > seen - BEND_FROM_S && t <= seen - 0.1)
            {
                let sunny = f.evidence().bend_seen.map(|b| b.0);
                assert_ne!(sunny, Some(seen));
                later += usize::from(sunny.is_none_or(|t| t > seen));
                sooner += usize::from(sunny.is_some_and(|t| t < seen));
            }
            // Hidden in the last half second, when his glove goes to it.
            if blind.iter().any(|&t| t > f.down - 0.45) {
                sun_catches += usize::from(f.caught());
                shade_catches += usize::from(shade.caught());
            }
        }
    }
    eprintln!(
        "{hidden_flies} flies the sun hid; the bend seen later or never on {later}, sooner on {sooner}; hidden late: {sun_catches} caught in the sun, {shade_catches} in shade"
    );
    assert!(hidden_flies > 0 && later > 0 && later > sooner);
    assert!(sun_catches < shade_catches);
}

/// "Lost in the sun" compares the play with the same play in shade. With
/// the physical outfield on, the shaded play has the same physical players.
#[test]
fn the_play_in_shade_keeps_the_same_players() {
    let fx = fixture(&[]);
    let physical = Physical {
        first_base: false,
        outfield: Some(Config::default()),
    };
    let caught = |o: &LiveOutput| o.events.iter().any(|e| matches!(e, Event::Catch { .. }));
    let (mut dropped, mut called, mut not_called) = (0, 0, 0);
    for k in 0..120u32 {
        let (launch, up) = (
            (26.0 + f64::from(k % 6) * 4.0).to_radians(),
            (14.0 + f64::from(k % 8) * 4.0).to_radians(),
        );
        let v = Vec3::new(0.0, m::cos(launch), m::sin(launch)) * (33.0 + f64::from(k % 5));
        let mut inp = input(&fx, vec![]);
        inp.fattrs = core::array::from_fn(FielderAttrs::average);
        inp.fattrs[CF].hands = 0.03;
        (inp.ball, inp.play) = (typical_ball(&fx.env, Vec3::new(0.0, 0.5, 1.0), v), k);
        inp.sun = Some(Vec3::new(0.0, -m::cos(up), m::sin(up)));
        let out = simulate_live_physical(&inp, &mut fx.st.clone(), physical);
        if caught(&out) || out.sun_in_eyes.is_none() {
            continue;
        }
        dropped += 1;
        let shaded = LiveInput {
            sun: None,
            ..inp.clone()
        };
        let in_shade = caught(&simulate_live_physical(
            &shaded,
            &mut fx.st.clone(),
            physical,
        ));
        let call = lost_in_sun_with(&inp, &fx.st, &out, physical);
        assert_eq!(call.is_some(), in_shade);
        called += usize::from(in_shade);
        not_called += usize::from(!in_shade);
    }
    eprintln!(
        "{dropped} flies down with the sun in his eyes: {called} lost in the sun, {not_called} down in shade too"
    );
    assert!(dropped > 0 && called > 0);
}

/// A fly between two outfielders `left` and `right` m to either side of
/// where it comes down, both `deep` m behind it.
fn between(left: f64, right: f64, deep: f64, play: u32) -> LiveOutput {
    let fx = fixture(&[]);
    let launch = 28.0_f64.to_radians();
    let v = Vec3::new(-0.25, m::cos(launch), m::sin(launch)).normalized() * 35.0;
    let ball = typical_ball(&fx.env, Vec3::new(0.0, 0.5, 1.0), v);
    let mut inp = input(&fx, vec![]);
    let path = batted_path(&fx.env, &fx.field, ball, inp.t_contact, |_, _| (0.0, 0.0));
    let (_, x, y) = path.first_bounce().expect("it comes down");
    inp.fattrs = core::array::from_fn(FielderAttrs::average);
    (inp.ball, inp.play) = (ball, play);
    inp.of_home = Some([
        Vec3::new(x - left, y + deep, 0.0),
        Vec3::new(x + right, y + deep, 0.0),
        Vec3::new(45.0, 70.0, 0.0),
    ]);
    let physical = Physical {
        first_base: false,
        outfield: Some(feet_and_glove()),
    };
    simulate_live_physical(&inp, &mut fx.st.clone(), physical)
}

/// Two outfielders' bodies can chase one fly. One glove at most meets it,
/// and that man is the one the rules and the scorer hear of.
#[test]
fn two_men_under_one_fly_give_one_first_touch() {
    let (mut shared, mut touched) = (0, 0);
    for (k, left) in [0.4, 1.5, 3.0, 6.0, 12.0].into_iter().enumerate() {
        for (j, right) in [0.4, 1.5, 3.0, 6.0, 12.0].into_iter().enumerate() {
            for (d, deep) in [0.0, 2.0, 6.0].into_iter().enumerate() {
                let out = between(left, right, deep, (k * 100 + j * 10 + d) as u32);
                let men = &out.outfield_fly.as_ref().unwrap().men;
                if men.iter().filter(|m| m.evidence.engaged.is_some()).count() < 2 {
                    continue;
                }
                shared += 1;
                let hits: Vec<_> = men.iter().filter(|m| m.evidence.hit.is_some()).collect();
                assert!(hits.len() <= 1, "two gloves met one ball");
                assert!(men.iter().filter(|m| m.evidence.control.is_some()).count() <= 1);
                let Some(man) = hits.first() else { continue };
                touched += 1;
                let hit = man.evidence.hit.unwrap();
                assert_eq!(out.first_handling, Some((hit.t, man.id)));
                let fielder_touches = out
                    .facts
                    .iter()
                    .filter(|x| matches!(x, Input::BallTouched { t, what: Touch::Fielder { .. } } if *t <= hit.t + CLOSE_S))
                    .count();
                assert_eq!(fielder_touches, 1);
            }
        }
    }
    assert!(
        shared > 0 && touched > 0,
        "{shared} flies two bodies chased, {touched} met by a glove"
    );
}

/// When the ordinary model makes the catch for a man whose own body ran the
/// chase, the record says so and says why. No catch is his without either
/// his own glove's control or that note.
#[test]
fn a_catch_is_his_own_gloves_or_is_recorded_as_handed_back() {
    let (mut own, mut handed) = (0, 0);
    for cfg in [Config::default(), feet_and_glove()] {
        for f in flies(on(cfg)) {
            let e = f.evidence();
            if !f.caught() || e.engaged.is_none() {
                continue;
            }
            if let Some(control) = e.control {
                own += 1;
                assert_eq!(f.out.secured.first(), Some(&(control, f.cf)));
            } else {
                handed += 1;
                assert!(e.handed_back.is_some(), "an ordinary catch with no note");
                assert!(e.hit.is_none());
            }
        }
    }
    eprintln!("{own} catches by his own glove, {handed} handed back to the ordinary model");
    assert!(own > 0 && handed > 0 && own > handed);
}
