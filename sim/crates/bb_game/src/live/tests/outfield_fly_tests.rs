//! The physical outfielder under an open fly (Phase 5, #857;
//! docs/calibration/2027-01-02-outfield-fly.md). Every check finds its plays
//! by what happened in them and fails when it finds none.
use super::*;
use crate::live::first_base_contact::{CLOSE_S, Kind};
use crate::live::outfield_fly::{Config, Evidence, Handback, Man};

/// One fly to center and what the center fielder did with it.
struct Fly {
    out: LiveOutput,
    /// When the ball would come down untouched.
    down: f64,
    cf: AgentId,
}

impl Fly {
    fn evidence(&self) -> Evidence {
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
            .evidence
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
}

const PLAIN: Setup = Setup {
    cfg: None,
    record: false,
    reaction: 0.20,
    hands: 0.0165,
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

/// A fly to center (28° up at 35 m/s) that comes down `away` m from the
/// center fielder's spot, on side `side` of eight around him.
fn fly(away: f64, side: u32, setup: Setup) -> Fly {
    let fx = fixture(&[]);
    let launch = 28.0_f64.to_radians();
    let v = Vec3::new(0.0, m::cos(launch), m::sin(launch)) * 35.0;
    let ball = typical_ball(&fx.env, Vec3::new(0.0, 0.5, 1.0), v);
    let batter = RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: 8.2,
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
        catches >= 8 && others >= 8,
        "{catches} catches, {others} others"
    );
}

/// With the mode on, a ball on the ground is the ordinary play: no outfielder's
/// body runs a chase, and every fact is the same.
#[test]
fn a_ground_ball_is_the_ordinary_play() {
    let fx = fixture(&[]);
    let mut seen = 0;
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
        let track = with.outfield_fly.as_ref().unwrap();
        if track.men.iter().any(|m| m.evidence.engaged.is_some()) {
            continue;
        }
        seen += 1;
        assert_eq!(plain.facts, with.facts);
        assert_eq!(plain.secured, with.secured);
        assert!(plain.outfield_fly.is_none());
    }
    assert!(seen >= 8, "{seen} ground balls left to the ordinary model");
}

/// A catch is a ball into the pocket, then a glove that takes [`CLOSE_S`] to
/// close, then control. The touch is a fact before the control.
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
        assert!(control >= hit.t + CLOSE_S - 1e-9 && control <= hit.t + CLOSE_S + 2.0 * DT);
        assert!(f.touched_at(hit.t));
        assert_eq!(f.out.secured.first(), Some(&(control, f.cf)));
        assert_eq!(f.out.first_handling, Some((hit.t, f.cf)));
        assert!(f.caught());
        catches += 1;
    }
    assert!(catches >= 8, "{catches} catches");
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
            assert!(
                f.out
                    .scorer_muffs
                    .iter()
                    .any(|m| m.fielder == f.cf && m.touched)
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
    assert!(poor > sure && poor >= 3, "{poor} against {sure}");
}

/// A ball past a glove he had up for it is not touched, and it comes down.
/// Hands this poor put the glove a whole glove's width off some balls.
#[test]
fn a_ball_past_his_glove_is_not_touched() {
    let mut misses = 0;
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
    assert!(misses >= 2, "{misses} balls went by a raised glove");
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
    assert!(lost >= 2, "{lost} lost");
    assert!(lost > 2 * gained, "{lost} lost, {gained} gained");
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
    assert!(lost >= 1 && lost > gained, "{lost} lost, {gained} gained");
}

/// The fitted loss on his line of sight lasts until he sees the ball's angle
/// bend, and is not applied a second time after that. On the same flies
/// straight in at him and straight back over him he covers most with no
/// loss, least with the loss for the whole chase, and the game's setting
/// lies between.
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
                let track = f.out.outfield_fly.as_ref().unwrap();
                let man = track.men.iter().find(|m| m.id == f.cf).unwrap();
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
    let (until_seen, seen) = covered(Config::default());
    let (whole, _) = covered(Config {
        line_loss: true,
        caution: false,
        ..Config::default()
    });
    eprintln!(
        "straight in and back, m covered: {none:.1} with no loss, {until_seen:.1} with the loss until he sees the bend ({seen} of 6 saw it), {whole:.1} with the loss throughout"
    );
    assert!(seen >= 4, "he saw the bend on {seen} of 6");
    assert!(none > whole + 1.0);
    assert!(until_seen > whole + 0.5 && until_seen <= none + 0.5);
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
    assert!(walls >= 1, "{walls} balls at the wall");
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
            fd.pos = fd.pos + fd.vel * DT;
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
            let want = fielder_step(&mut fd, 10.0, 0.4).1;
            fd.prior_vel = fd.vel;
            fd.vel = man.limited(&fd, want, to_ball, DT);
            let bent = (before.x * fd.vel.y - before.y * fd.vel.x).abs() > 1e-9;
            // In the air his path does not bend.
            assert!(planted || !bent, "a turn in the air");
            if bent && first.is_none() {
                first = Some(tick);
            }
            fd.pos = fd.pos + fd.vel * DT;
            man.gait.advance(DT, fd.pos - origin, fd.vel, heading);
        }
        (down, first.expect("he turned"), fd.pos.y - from.y)
    };
    let runs: Vec<_> = (0..40).map(cut_after).collect();
    let air: Vec<_> = runs.iter().filter(|r| !r.0).collect();
    let ground: Vec<_> = runs.iter().filter(|r| r.0).collect();
    assert!(
        air.len() >= 4 && ground.len() >= 4,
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
    let field: &'static Field = Box::leak(Box::new(inp.field.clone()));
    LiveInput { env, field, ..inp }
}

/// Whole games with the mode on: recording on and off give the same facts,
/// calls, measurements and final digest, pitch by pitch.
#[test]
fn whole_games_are_the_same_with_recording_on_and_off() {
    use crate::game::Game;
    let (mut chases, mut catches, mut others) = (0, 0, 0);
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
        chases >= 30 && catches >= 10 && others >= 5,
        "{chases} chases, {catches} catches, {others} others"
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
    assert!(pitches > 100);
}
