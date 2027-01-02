//! A4 regression cases frozen from main 9fdeec1, before any gameplay fix. They
//! replay the contact and public starting situation, not a changed game's prefix.
use bb_game::{
    game::Game,
    live::{
        LiveInput, LiveOutput,
        choice_trace::{Choice, capture},
        simulate_live,
    },
    play::{FielderAttrs, RunnerIn},
};
use bb_math::Vec3;
use bb_observe::Hand;
use bb_physics::{BallState, FlightEnv, ground::Field};
use bb_rules::{Half, Input, PlayState, RulesState, step};
use serde_json::Value;

fn vec3(v: &Value) -> Vec3 {
    Vec3::new(v[0].as_f64().unwrap(), v[1].as_f64().unwrap(), v[2].as_f64().unwrap())
}

/// The outfielders' start before 2026-12-07 (0.35 s after contact; now
/// `bb_game::play::OF_REACTION_S`, fitted to Statcast's Outfielder Jump split,
/// docs/calibration/2026-12-07-outfield-jump.md). Three frozen plays below test the infielders'
/// jobs while an outfielder goes for the ball, and their premise (a runner already past second
/// at the throw, a relay man added for a ball past the outfielders, a throw past the double
/// cut) holds only at the outfielder's old pace: with the quicker start he reaches those balls
/// sooner and the situation they were frozen for no longer arises in that play. Those tests
/// replay with the old start ([`old_of_start`]); what they check is the infielders' jobs, not
/// the outfielder. To be re-frozen from plays of the new games (Opus outfield-jump review
/// P3-4; note §7).
const OLD_OF_REACTION_S: f64 = 0.35;

/// The outfielders' spots before 2026-12-07 (LF 290 ft / -30°, CF 320 ft / 0°, RF 290 ft / +30°,
/// for both batter sides; now Savant's league-average spots, `play::SAVANT_OUTFIELD_RHB` / `_LHB`,
/// docs/calibration/2026-12-07-short-doubles.md). Every play here was frozen with them, so every
/// replay starts the outfielders there ([`old_of_spots`]): with the new spots eight of these plays no longer
/// reach the situation they were frozen for. Most check the infielders' jobs and throws; two
/// (seed 155 play 23, seed 207 play 66) check an outfielder's set-up or catch
/// as frozen from those spots. The review traced three of the eight (seed 23 play 94, seed 11
/// play 203, seed 207 play 66): changed premises or one-tick shifts, no fault hidden by the old
/// spots (docs/reviews/2026-12-08-opus-short-doubles-review.md P3-2).
fn old_of_spots() -> [Vec3; 3] {
    let p = |d_ft: f64, deg: f64| {
        let (d, a) = (d_ft * 0.3048, deg.to_radians());
        Vec3::new(d * bb_math::m::sin(a), d * bb_math::m::cos(a), 0.0)
    };
    [p(290.0, -30.0), p(320.0, 0.0), p(290.0, 30.0)]
}

/// The infielders' start before 2026-12-08 (0.25 s after contact; now
/// `bb_game::play::IF_REACTION_S`, 0.15 s, Kasai et al. 1970,
/// docs/calibration/2026-12-07-infield-start.md §6). With the quicker start, nine tests here no
/// longer get the situation their plays were frozen for: an infielder now gets to balls an
/// outfielder fielded (seed 3 play 63, seed 9 play 9), the first read comes at another tick and
/// so with another reading error (seed 106 play 191: the third baseman's first read has the
/// foul pop 11 m short, and he is too far to lay out when it comes down), or a near tie in who
/// goes for an uncalled ball turns (seed 51001 play 102: the second baseman, not the centre
/// fielder, goes by the shared order at the first hearing, then gives it up). Those tests
/// replay with the old start ([`old_if_start`]); with it each play is the one main played, as
/// the staff's first assignment comes at 0.25 s either way. To be re-frozen from plays of the
/// new games, with the three of [`OLD_OF_REACTION_S`].
const OLD_IF_REACTION_S: f64 = 0.25;

/// The time constant of the infielders', pitcher's and catcher's start before 2026-12-23 (now
/// `bb_game::play::FIELDER_TAU_S`, 1.0 s; docs/calibration/2026-12-23-ground-ball-hits.md). The
/// plays of [`old_if_start`] are from the same old games, so they get both.
const OLD_IF_TAU_S: f64 = 0.7;

thread_local! {
    static OLD_OF_START: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
    static OLD_IF_START: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
}

/// Replays in this scope give the infielders their old start ([`OLD_IF_REACTION_S`],
/// [`OLD_IF_TAU_S`]).
struct OldIfStart;
fn old_if_start() -> OldIfStart {
    OLD_IF_START.with(|c| c.set(true));
    OldIfStart
}
impl Drop for OldIfStart {
    fn drop(&mut self) {
        OLD_IF_START.with(|c| c.set(false));
    }
}

/// Replays in this scope give the outfielders their old start ([`OLD_OF_REACTION_S`]).
struct OldOfStart;
fn old_of_start() -> OldOfStart {
    OLD_OF_START.with(|c| c.set(true));
    OldOfStart
}
impl Drop for OldOfStart {
    fn drop(&mut self) {
        OLD_OF_START.with(|c| c.set(false));
    }
}

fn replay(text: &str) -> (LiveOutput, Vec<Choice>, RulesState) {
    replay_with(text, bb_agents::throwing::ChoiceParams::default())
}

fn replay_with(text: &str, params: bb_agents::throwing::ChoiceParams) -> (LiveOutput, Vec<Choice>, RulesState) {
    let v: Value = serde_json::from_str(text).unwrap();
    let seed = v["seed"].as_u64().unwrap();
    let g = Game::new(seed, false);
    let mut st = g.st.clone();
    st.inning = v["inning"].as_u64().unwrap() as u8;
    st.half = if v["batting"] == 0 { Half::Top } else { Half::Bottom };
    st.outs = v["outs"].as_u64().unwrap() as u8;
    st.balls = v["balls"].as_u64().unwrap() as u8;
    st.strikes = v["strikes"].as_u64().unwrap() as u8;
    st.batter = v["batter"].as_u64().unwrap() as u16;
    st.next_up = core::array::from_fn(|i| v["next_up"][i].as_u64().unwrap() as usize);
    st.bases = core::array::from_fn(|i| v["bases"][i].as_u64().map(|n| n as u16));
    st.runs_by_inning = core::array::from_fn(|i| v["runs_by_inning"][i].as_array().unwrap().iter().map(|n| n.as_u64().unwrap() as u8).collect());
    st.play = PlayState::Dead;
    step(&mut st, &Input::PitchDelivered { t: 0.0 });
    let cross = &v["pitch_crossing"];
    if !cross.is_null() {
        step(&mut st, &Input::PitchCrossed { t: cross["t"].as_f64().unwrap(), in_zone: cross["in_zone"].as_bool().unwrap(), bounced: cross["bounced"].as_bool().unwrap() });
    }
    let tc = v["t_contact"].as_f64().unwrap();
    step(&mut st, &Input::BatContact { t: tc });
    let side = st.half.batting();
    let mut fattrs: [FielderAttrs; 9] = core::array::from_fn(|i| FielderAttrs { throws: g.rosters.teams[1 - side].players[i].throws, throw_choice: params, ..FielderAttrs::average(i) });
    if OLD_OF_START.with(|c| c.get()) {
        for a in &mut fattrs[6..] {
            a.reaction = OLD_OF_REACTION_S;
        }
    }
    if OLD_IF_START.with(|c| c.get()) {
        for a in &mut fattrs[2..6] {
            a.reaction = OLD_IF_REACTION_S;
        }
    }
    if OLD_IF_START.with(|c| c.get()) {
        for a in &mut fattrs[..6] {
            a.tau_a = OLD_IF_TAU_S;
        }
    }
    // Average runners, unless the test asks for others.
    let speed = v["runner_speed"].as_f64().unwrap_or(8.2);
    let mut runners = vec![RunnerIn {
        id: st.batter,
        base: 0,
        speed,
        tau_s: bb_agents::running::LEAGUE_TAU_S,
    }];
    runners.extend(st.bases.iter().enumerate().filter_map(|(i, id)| {
        id.map(|id| RunnerIn {
            id,
            base: i as u8 + 1,
            speed,
            tau_s: bb_agents::running::LEAGUE_TAU_S,
        })
    }));
    let env = FlightEnv::default_env();
    let field = Field::default();
    let inp = LiveInput {
        env: &env,
        field: &field,
        ball: BallState { r: vec3(&v["ball_r"]), v: vec3(&v["ball_v"]), w: vec3(&v["ball_w"]) },
        t_contact: tc,
        runners,
        fielders: core::array::from_fn(|i| ((1 - side) as u16) << 8 | 0x80 | (i as u16 + 1)),
        fattrs,
        bodies: Default::default(),
        batter_box: vec3(&v["batter_box"]),
        bats: if v["bats"] == "R" { Hand::Right } else { Hand::Left },
        pitch_x: v["pitch_x"].as_f64(),
        bat_yaw: v["bat_yaw"].as_f64(),
        swing_lead: v["swing_lead"].as_f64(),
        seed,
        play: v["play"].as_u64().unwrap() as u32,
        record: true,
        runner_start: Default::default(),
        tag_up: Default::default(),
        advance: Default::default(),
        of_home: Some(old_of_spots()),
        sun: None,
    };
    let (out, mut choices) = capture(|| simulate_live(&inp, &mut st));
    // "decide" is the two-out choice as he makes it, for the probes. These read what he did.
    choices.retain(|c| c.action != "decide");
    (out, choices, st)
}

#[test]
fn seed_1_play_64_never_projects_the_stopped_third_base_runner_home() {
    // §5.6 and the evidence note: runner 5 stops at third. Original play made a
    // fictitious home attempt at 3.824 s, p(out)=1. There is no visible home leg.
    let (_, choices, _) = replay(include_str!("fixtures/a4/1-64.json"));
    assert!(!choices.is_empty());
    assert!(choices.iter().all(|c| c.action != "throw" || c.base != 4), "{choices:#?}");
}

/// §5.6: bases loaded, one out, a grounder the first baseman fields near his bag. Carrying it to
/// first takes the force off every other base, so with a sure lead force in hand he throws for
/// that instead (main's proximity shortcut, frozen 9fdeec1, carried it to first and the go-ahead
/// run scored). Two loaded-bases contacts, struck at several speeds and turned either way: every
/// one that gives him both a carry to first and a sure lead force is checked. "Sure" is about
/// two of his timing σ in hand and a read out chance above 0.95 (§5.6 note).
#[test]
fn a_sure_lead_force_beats_a_carry_to_first() {
    let _old_if = old_if_start();
    let (mut weighed, mut home) = (0, 0);
    for text in [
        include_str!("fixtures/a4/23-109.json"),
        include_str!("fixtures/a4/13-140.json"),
    ] {
        for speed in [1.1, 1.2, 1.3, 1.4, 1.5] {
            for turn in [-4.0, -2.0, 0.0, 2.0, 4.0, 6.0, 8.0] {
                let (out, choices, _) = replay(&turned(&harder(text, speed), turn, None));
                let Some(first) = choices.first() else {
                    continue;
                };
                let carry = first
                    .options
                    .iter()
                    .any(|o| o.base == 1 && o.kind == "carry" && o.force);
                let sure = first.options.iter().any(|o| {
                    o.base >= 2
                        && o.force
                        && o.runner_at - o.ball_at >= 0.24
                        && o.p_out.is_some_and(|p| p > 0.95)
                });
                if !carry || !sure {
                    continue;
                }
                weighed += 1;
                let chosen = &first.options[first.selected_option.unwrap()];
                assert!(
                    chosen.force && chosen.base >= 2,
                    "speed {speed}, turn {turn}: {first:#?}"
                );
                if chosen.base == 4 {
                    home += 1;
                    // A force at first is behind the feed home, so he does not ease it however
                    // unlikely he reads that second out (Opus infield-fixes review P2-1: easing
                    // it to 0.85 cost the catcher 0.18 s and the double play). It goes as hard as
                    // an infielder throws over that length (issue #125).
                    let length = first.from.x.hypot(first.from.y);
                    let all = bb_agents::throwing::infield_share(length, 4);
                    let effort = *out.effort.first().unwrap();
                    assert!(
                        effort >= all - 0.02,
                        "speed {speed}, turn {turn}: the feed home at {effort:.3}, not {all:.3}"
                    );
                }
            }
        }
    }
    assert!(weighed > 0, "no sure lead force against a carry to first");
    assert!(home > 0, "no feed home");
}

/// §5.6: tied sixth, runners first and third, one out, a grounder to the second baseman. Two
/// likely outs, second then first, end the inning before the runner from third counts, so he
/// starts the double play instead of going for a lone tag at home. One contact, struck at
/// several angles and speeds in several games: on every ball that he gives a better than even
/// chance of the second out, he throws to second.
#[test]
fn a_likely_double_play_beats_a_lone_tag_at_home() {
    let (mut seen, mut turned_two) = (0, 0);
    for seed in 1..=4 {
        for down in [15.0, 20.0, 25.0, 30.0] {
            let text = steered(include_str!("fixtures/a4/3-140.json"), -down);
            let text = in_game(&text, seed);
            for i in 0..=6 {
                let k = 0.7 + 0.1 * i as f64;
                let (out, choices, _) = replay(&harder(&text, k));
                let Some(c) = choices.first() else {
                    continue;
                };
                let likely = c.options.iter().any(|o| {
                    o.base == 2 && o.kind == "throw" && o.second_out_p.is_some_and(|p| p > 0.5)
                });
                if !likely {
                    continue;
                }
                seen += 1;
                assert_eq!(
                    (c.action, c.base),
                    ("throw", 2),
                    "game {seed}, {down} degrees down at {k:.1} of the speed: {c:#?}"
                );
                turned_two += usize::from(out.calls.iter().map(|c| c.base).eq([2, 1]));
            }
        }
    }
    assert!(seen >= 10, "only {seen} balls gave him a likely double play");
    assert!(
        2 * turned_two > seen,
        "likely double plays: {turned_two} of {seen} turned"
    );
}

#[test]
fn seed_17_play_203_does_not_run_at_third_for_a_runner_who_is_not_moving_toward_it() {
    // Main's third baseman ran a tick toward third, 2.56 m away, for the runner from second,
    // who was already back on second with his arrival speed still live. Nothing visible
    // moves toward third: no option there; take first. (Repinned 2026-11-15: runners now look
    // again and turn round physically, so this play no longer has him back on second; he goes
    // on to third, visibly moving that way, and the carry to third is the right play. What
    // the test keeps is the rule: a base is an option only if its runner is visibly moving
    // toward it.)
    let (_, choices, _) = replay(include_str!("fixtures/a4/17-203.json"));
    let c = &choices[0];
    for o in c.options.iter().filter(|o| o.base == 3) {
        let r = c.runners.iter().find(|r| r.id == o.runner).expect("the runner of the option");
        assert!(r.speed > 0.5, "an option at third for a runner moving at {:.2} m/s: {c:#?}", r.speed);
    }
}

/// Agent-models §5.7, from the owner's saved play (seed 65147 play 10): a ball on the ground
/// went through the right side, the centre and right fielders each read it as the other's and
/// both stayed. Level grounders at that ball's speed and up to a fifth harder, from the middle to
/// the first-base line: every one that no infielder gets is cut off by an outfielder in front of
/// the warning track.
#[test]
fn an_outfielder_takes_every_grounder_through_the_right_side() {
    let level = steered(include_str!("fixtures/a4/65147-10.json"), 0.0);
    let contact = serde_json::from_str::<Value>(&level).unwrap()["t_contact"]
        .as_f64()
        .unwrap();
    let mut through = 0;
    for speed in [1.0, 1.1, 1.2] {
        let struck = harder(&level, speed);
        for half in 0..=20 {
            let turn = f64::from(half) / 2.0;
            let (out, _, _) = replay(&turned(&struck, turn, None));
            let (t, who, x, y) = out
                .facts
                .iter()
                .find_map(|f| match f {
                    Input::GloveSecured { t, fielder, x, y } => Some((*t, *fielder & 0x7F, *x, *y)),
                    _ => None,
                })
                .expect("someone fields it");
            if who < 7 {
                continue;
            }
            through += 1;
            assert!(
                x.hypot(y) < 100.0 && t - contact < 6.0,
                "speed {speed}, turn {turn}: fielder {who} at ({x:.1}, {y:.1}), {t:.2} s"
            );
        }
    }
    assert!(through > 0, "no grounder got through the right side");
}

#[test]
fn seed_65147_play_10_the_right_fielder_reads_the_chopper_on_the_grass_within_a_few_metres() {
    // Agent-models §5.1, the depth of a ball seen on the ground (2026-11-24). The same play: the
    // chopper bounces before the right fielder's first look, so he has no track and reads it by
    // the snapshot read. From its first bounce until it is fielded, his read of where the ball
    // is now, along his level line of sight to it: before, up to 32 m off (the snapshot read's
    // depth σ, 3 × 3.5 m × d/30 m at 77 m, with his fixed draw; 37 m in the saved game); with the
    // ground cue 4.8 m, bound 8 m (±4σ of a 3′ angle below his eyes at 77 m is 13 m). It bounds
    // this play only while its course holds (Opus depth-read review P3-2: with a cue ten times
    // sharper the second baseman knocks the ball down, a new ball, and the play goes another
    // way); the read's own bounds are the unit tests in live.rs.
    let text = include_str!("fixtures/a4/65147-10.json");
    bb_game::live::read_trace::ON.with(|x| x.set(true));
    bb_game::live::read_trace::take();
    let (out, _, _) = replay(text);
    bb_game::live::read_trace::ON.with(|x| x.set(false));
    let recs = bb_game::live::read_trace::take();
    let tb = out.facts.iter().find_map(|f| match f {
        Input::BallTouched { t, what: bb_rules::Touch::Ground { .. } } => Some(*t),
        _ => None,
    }).expect("it bounces");
    let secured = out.facts.iter().find_map(|f| match f {
        Input::GloveSecured { t, .. } => Some(*t),
        _ => None,
    }).expect("someone fields it");
    const RF: usize = 8;
    let mine: Vec<_> = recs.iter().filter(|r| r.i == RF && r.t >= tb && r.t < secured && r.est.is_some()).collect();
    assert!(mine.len() >= 20 && mine.iter().all(|r| r.phase == 0), "{} reads after the bounce, all by the snapshot read", mine.len());
    let worst = mine.iter().map(|r| {
        let u = Vec3::new(r.ball.x - r.pos.x, r.ball.y - r.pos.y, 0.0).normalized();
        let e = r.est.unwrap() - r.ball;
        (Vec3::new(e.x, e.y, 0.0).dot(u).abs(), r.t)
    }).fold((0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a });
    println!("right fielder: {} reads from the bounce at {tb:.2} s, worst {:.1} m off along his line of sight at {:.2} s", mine.len(), worst.0, worst.1);
    assert!(worst.0 < 8.0, "his read {:.1} m off along his line of sight at {:.2} s", worst.0, worst.1);
}

/// The first glove possession and whether the ball had touched the ground or a wall before it.
fn first_secured(out: &LiveOutput) -> (f64, u16, bool) {
    let (t, who) = out.facts.iter().find_map(|f| match f {
        Input::GloveSecured { t, fielder, .. } => Some((*t, *fielder)),
        _ => None,
    }).expect("someone fields it");
    let down = out.facts.iter().any(|f| matches!(f, Input::BallTouched { t: tt, what: bb_rules::Touch::Ground { .. } | bb_rules::Touch::Wall { .. } } if *tt < t));
    (t, who, down)
}

#[test]
fn seed_155_play_23_the_centre_fielder_setting_up_still_catches_the_deep_fly() {
    // Agent-models §5.5, the set-up behind a fly: a deep fly to left-centre, a runner on
    // second, none out. The centre fielder catches it on main; on `8621f54` he went for a spot
    // behind the catch point at full speed, a late re-read put the catch point under him, he
    // ran on past it toward the new spot, could no longer get back, and the left fielder took
    // it on the bounce (approach note §5–§6). The catch comes first: he is set up only while he
    // can be settled on the spot and still come through in time.
    let (out, _, _) = replay(include_str!("fixtures/a4/155-23.json"));
    let (t, who, down) = first_secured(&out);
    assert!(!down && who & 0x7F == 8, "fielder {} secured it at {t:.2} s, after it came down: {down}", who & 0x7F);
}

/// Agent-models §5.5, the set-up behind a fly, and §5.3, going down for one. A sinking liner that
/// comes down in front of the left fielder can look high and deep to him at first. One liner,
/// struck at several speeds and angles and turned over the ground in front of him, in several
/// games: he never goes back for it, and when it comes down within his run he takes it, on the
/// fly or on its first hop (he may miss that one), or lays out for it.
#[test]
fn the_left_fielder_only_comes_in_on_a_sinking_liner_in_front_of_him() {
    let (env, field) = (FlightEnv::default_env(), Field::default());
    let stands = old_of_spots()[0];
    let (mut in_front, mut reached) = (0, 0);
    for (seed, k, la) in (1..=4).flat_map(|s| {
        [1.0, 1.1]
            .map(|k| [20.0, 24.0, 28.0].map(|la| (s, k, la)))
            .concat()
    }) {
        let struck = steered(&harder(include_str!("fixtures/a4/264-109.json"), k), la);
        let struck = in_game(&struck, seed);
        for turn in [-8.0, -5.0, -2.0, 1.0, 4.0] {
            let text = turned(&struck, turn, None);
            let v: Value = serde_json::from_str(&text).unwrap();
            let ball = BallState {
                r: vec3(&v["ball_r"]),
                v: vec3(&v["ball_v"]),
                w: vec3(&v["ball_w"]),
            };
            let path = bb_physics::ground::batted_path(&env, &field, ball, 0.0, |_, _| (0.0, 0.0));
            let (hang, x, y) = path.first_bounce().unwrap();
            let run = Vec3::new(x, y, 0.0) - stands;
            if stands.norm() - x.hypot(y) < 7.0 {
                continue;
            }
            bb_game::live::read_trace::ON.with(|x| x.set(true));
            bb_game::live::read_trace::take();
            bb_game::live::read_trace::take_caps();
            let (out, _, _) = replay(&text);
            bb_game::live::read_trace::ON.with(|x| x.set(false));
            let recs = bb_game::live::read_trace::take();
            // His tries at the ball, held or not: a ball just up off the grass can beat him.
            let tries = bb_game::live::read_trace::take_caps();
            let down = v["t_contact"].as_f64().unwrap() + hang;
            let lf = recs.iter().filter(|r| r.i == 6 && r.t <= down);
            let deepest = lf.map(|r| r.pos.norm()).fold(0.0, f64::max) - stands.norm();
            let (t, who, _) = first_secured(&out);
            let dove = out
                .dives
                .iter()
                .any(|d| d.1 & 0x7F == 7 && d.0 <= down + 0.15);
            let label = format!("game {seed}, {k} of the speed, {la} degrees up, turned {turn}");
            in_front += 1;
            assert!(deepest < 0.3, "{label}: he went back {deepest:.2} m");
            if run.norm() > 14.0 {
                continue;
            }
            reached += 1;
            let took = tries.iter().any(|c| c.i == 6 && c.t - down < 0.25);
            assert!(
                took || dove,
                "{label}: fielder {} has it {:.2} s after it comes down",
                who & 0x7F,
                t - down
            );
        }
    }
    assert!(
        in_front >= 20 && reached >= 20,
        "{in_front} in front of him, {reached} within his run"
    );
}

/// The first glove possession, in seconds after contact, and by whom.
fn first_taken(text: &str) -> (f64, u16, bool) {
    let v: Value = serde_json::from_str(text).unwrap();
    let (out, _, _) = replay(text);
    let (t, who, down) = first_secured(&out);
    (t - v["t_contact"].as_f64().unwrap(), who & 0x7F, down)
}

#[test]
fn seed_1048_play_193_the_pitcher_takes_the_comebacker_in_front_of_him() {
    // Agent-models §5.2, the approach (Opus approach review P2-3): a comebacker, a runner on
    // first, none out. On main the pitcher steps to his left and takes it 0.65 s after contact in front
    // of him. On `af5825d` he backed away toward a deeper point on the ball's path to take it
    // with a better throw, the ball passed him and he picked it up 3.9 s after contact. A ball
    // coming at him is taken in front of him.
    let (t, who, _) = first_taken(include_str!("fixtures/a4/1048-193.json"));
    assert!(who == 1 && t < 1.0, "fielder {who} first took it {t:.2} s after contact");
}

/// Agent-models §5.2, the approach (Opus approach review P2-3): on `af5825d` a second baseman,
/// paced to meet a grounder exactly at a later hop, let it pass 1.1 m from him and picked it up
/// 4.1 s after contact. One grounder with nobody on, struck at several speeds and turned over the
/// ground to his left, in several games: every one that passes within 5 m of where he stands
/// meets a glove on its way through, his or the pitcher's in front of him.
#[test]
fn no_grounder_near_the_second_baseman_gets_by_him() {
    let (mut near, mut his) = (0, 0);
    for seed in 1..=4 {
        for i in 0..=6 {
            // 67 to 125 mph.
            let k = 0.7 + 0.1 * i as f64;
            let struck = harder(include_str!("fixtures/a4/136-13.json"), k);
            let struck = in_game(&struck, seed);
            for turn in [-10.0, -8.0, -6.0, -4.0, -2.0] {
                let text = turned(&struck, turn, None);
                let v: Value = serde_json::from_str(&text).unwrap();
                let (from, way) = (vec3(&v["ball_r"]), vec3(&v["ball_v"]));
                let (out, ticks) = replay_jobs(&text);
                let to_him = ticks[0].pos[3] - from;
                let aside = (to_him.x * way.y - to_him.y * way.x) / way.x.hypot(way.y);
                if aside.abs() > 5.0 {
                    continue;
                }
                near += 1;
                let met = out.facts.iter().find_map(|f| match f {
                    Input::GloveSecured { t, .. } => Some(*t),
                    Input::BallTouched {
                        t,
                        what: bb_rules::Touch::Fielder { .. },
                    } => Some(*t),
                    _ => None,
                });
                let t = met.expect("somebody fields it") - v["t_contact"].as_f64().unwrap();
                assert!(
                    t < 2.6,
                    "game {seed}: passing {aside:.1} m from him at {k:.1} of the speed, first in a glove {t:.2} s after contact"
                );
                his += usize::from(first_secured(&out).1 & 0x7F == 4);
            }
        }
    }
    assert!(near >= 20 && his >= 20, "{near} balls near him, {his} his");
}

#[test]
fn seed_207_play_66_the_left_fielder_catches_the_pop_up() {
    // Agent-models §5.5, the set-up behind a fly (Opus approach review P2-2): a pop-up to
    // shallow left, a runner on third, one out. On `af5825d` the left fielder chose
    // the set-up on his first read, headed for a spot behind a catch point his read had wrong,
    // and came up short; main catches it. He sets up only once his read has settled. (Since
    // spin-state flight tracking, 2026-12-11, the third baseman's cleaner read lets him take
    // the shallow-left pop-up cleanly in the air.)
    let (t, who, down) = first_taken(include_str!("fixtures/a4/207-66.json"));
    assert!(!down && (who == 5 || who == 7), "fielder {who} secured it {t:.2} s after contact, after it came down: {down}");
}

#[test]
fn seed_1042_play_28_the_right_fielder_catches_the_fly() {
    // Agent-models §5.5, the set-up behind a fly (Opus approach review P2-2): a fly to
    // right-centre, a runner on second, none out. On `af5825d` the right fielder
    // drifted deep for the set-up from 1.7 s on an unsettled read and the ball landed 1.3 m from
    // him; main catches it. (Since spin-state flight tracking, 2026-12-11, the centre fielder
    // takes the right-centre fly cleanly in the air.)
    let (t, who, down) = first_taken(include_str!("fixtures/a4/1042-28.json"));
    assert!(!down && (who == 8 || who == 9), "fielder {who} secured it {t:.2} s after contact, after it came down: {down}");
}

/// The ground ball of seed 51001 play 66, the owner's saved play (calibration note
/// 2026-11-20-saved-plays-51001 §1), at 0.8 to 1.6 times its speed, with runners a little slower than
/// average (7.8 m/s: a feed at a measured speed, issue #125, seldom beats average ones by enough):
/// one out, a runner on first,
/// the shortstop fields it drifting away from second with the second baseman running to the bag.
/// The shortstop once believed the second baseman would get there as from a standing start, and
/// took the sure out at first. From the man's visible motion (agent-models §5.5, the receiver's
/// estimate) he sees time in hand at second on the harder balls. On every ball where he sees at
/// least 0.2 s there, he takes the lead runner, and the lead runner is out.
#[test]
fn the_shortstop_takes_the_lead_runner_when_the_moving_second_baseman_has_time() {
    let mut seen = 0;
    for i in 0..=16 {
        let k = 0.8 + 0.05 * i as f64;
        let ball = harder(include_str!("fixtures/a4/51001-66.json"), k);
        let mut v: Value = serde_json::from_str(&ball).unwrap();
        v["runner_speed"] = 7.8.into();
        let (out, choices, _) = replay(&v.to_string());
        let Some(c) = choices.first().filter(|c| c.holder & 0x7f == 6) else {
            continue;
        };
        let second = c.options.iter().find(|o| o.kind == "throw" && o.base == 2);
        if !second.is_some_and(|o| o.runner_at - o.ball_at >= 0.2) {
            continue;
        }
        seen += 1;
        assert_eq!(
            (c.action, c.base),
            ("throw", 2),
            "at {k:.2} of the speed: {c:#?}"
        );
        let calls: Vec<_> = out.calls.iter().map(|c| (c.base, c.margin_s)).collect();
        assert!(
            calls.first().is_some_and(|c| c.0 == 2 && c.1 > 0.0),
            "at {k:.2} of the speed: {calls:?}"
        );
    }
    assert!(seen >= 3, "only {seen} balls gave him time at second");
}

/// Seed 51001 play 168, the owner's saved play (calibration note §1; frozen from main
/// `667762a`): one out, a runner on first, a ground ball to the second baseman 7 m from second,
/// the shortstop covering from 13 m. On main the shortstop braked to a stop on the bag
/// (3.0 s after contact), the feed waited for him, and the pivot had no chance at first. A man
/// covering a force base who is late for the throw crosses it (agent-models §5.3, §5.5, the
/// note's Q-A (b)): a 4-6-3 double play (the note's counterfactual: 0.12–0.18 s at first).
#[test]
fn seed_51001_play_168_the_covering_shortstop_turns_the_double_play() {
    let (out, choices, _) = replay(include_str!("fixtures/a4/51001-168.json"));
    assert_eq!((choices[0].action, choices[0].base), ("throw", 2), "{:#?}", choices[0]);
    let calls: Vec<_> = out.calls.iter().map(|c| (c.base, c.margin_s)).collect();
    assert_eq!(calls.iter().map(|c| c.0).collect::<Vec<_>>(), vec![2, 1], "4-6-3: {calls:?}");
    assert!(calls[1].1 > 0.05, "the batter out at first with a margin: {calls:?}");
}

/// Seed 12 play 105 (Opus dp-cover review P1-1; frozen from the branch at `37bec49`): one out,
/// a runner on first, a comebacker to the pitcher. Until 2026-12-08 he fed second to the second
/// baseman coming across from the first-base side; that feed's timing (held until it reaches
/// the bag `RECEIVE_MARGIN_S` after the man can take it there) is tested in `live.rs`,
/// `a_feed_held_for_a_cover_coming_across_is_taken_by_him`. Since the pitcher's caution at
/// second (owner 2026-12-08, agent-models §5.6, double-plays note §12) he goes to second with
/// 0–1 out only with 0.7 s in hand, and takes the batter at first with less, as MLB pitchers
/// did on about half such balls. Checked over the ball at 0.5 to 1 times its speed, turned up to
/// 3° either way, with average and slower runners: a slower runner leaves him more time at
/// second on the same ball, so the times fill the range on both sides of 0.7 s.
#[test]
fn seed_12_play_105_the_pitcher_with_under_0_7_s_at_second_takes_the_batter() {
    let (mut short, mut enough, mut wild) = (0, 0, 0);
    for i in 0..13 * 4 * 3 {
        let k = 0.5 + 0.04 * f64::from(i % 13);
        let turn = f64::from(i / 13 % 4) * 2.0 - 3.0;
        let comebacker = turned(include_str!("fixtures/a4/12-105.json"), turn, None);
        // Each ball is its own play, so that one wide throw does not come back in many of them.
        let mut ball: Value = serde_json::from_str(&harder(&comebacker, k)).unwrap();
        ball["play"] = (105 + i).into();
        ball["runner_speed"] = [7.6, 7.9, 8.2][i as usize / 52].into();
        let (out, choices, _) = replay(&ball.to_string());
        let Some(first) = choices
            .iter()
            .find(|c| c.holder & 0x7f == 1 && c.action == "throw")
        else {
            continue;
        };
        let Some(second) = first
            .options
            .iter()
            .find(|o| o.base == 2 && o.kind == "throw")
        else {
            continue;
        };
        let m = second.runner_at - second.ball_at;
        let base = if m > 0.25 && m < 0.7 {
            short += 1;
            1
        } else if m > 0.75 {
            enough += 1;
            2
        } else {
            continue;
        };
        assert_eq!(
            first.base, base,
            "at {k:.2} of the speed, {m:.2} s in hand: {first:#?}"
        );
        let calls: Vec<_> = out.calls.iter().map(|c| (c.base, c.margin_s)).collect();
        // A throw gets away now and then: nobody is out and nobody is called.
        if calls.is_empty() {
            wild += 1;
            continue;
        }
        assert!(
            calls[0].0 == base && calls[0].1 > 0.0,
            "at {k:.2} of the speed: {calls:?}"
        );
    }
    assert!(
        wild * 10 <= short + enough,
        "{wild} throws of {} got away",
        short + enough
    );
    assert!(
        short >= 10,
        "{short} balls left him 0.25 to 0.7 s at second"
    );
    assert!(enough >= 10, "{enough} balls left him 0.75 s at second");
}

/// The fixture mirrored across the line from home through second (x → −x): the ball, its spin
/// (an axial vector: ω → (ω_x, −ω_y, −ω_z)), the batter's side and the bat; then the ball's
/// position, velocity and spin turned `turn_deg` about the vertical toward +x. The other side's
/// Savant alignment is close to the mirror image (agent-models §5.9: a left-handed batter's
/// second baseman at 148.2 ft / +19.1°, a right-handed batter's shortstop at 148.3 ft / −18.3°),
/// but the bounces' scatter is not mirrored.
fn mirrored(text: &str, turn_deg: f64) -> String {
    let mut v: Value = serde_json::from_str(text).unwrap();
    let neg = |v: &mut Value, k: usize| v[k] = (-v[k].as_f64().unwrap()).into();
    for k in ["ball_r", "ball_v", "batter_box"] {
        neg(&mut v[k], 0);
    }
    neg(&mut v["ball_w"], 1);
    neg(&mut v["ball_w"], 2);
    for k in ["pitch_x", "bat_yaw"] {
        v[k] = (-v[k].as_f64().unwrap()).into();
    }
    v["bats"] = if v["bats"] == "L" { "R" } else { "L" }.into();
    turned(&v.to_string(), turn_deg, None)
}

/// The fixture's ball (position, velocity, spin) turned `turn_deg` about the vertical toward
/// +x (the first-base side), and, with `on_first`, that batting id on first base.
fn turned(text: &str, turn_deg: f64, on_first: Option<u16>) -> String {
    let mut v: Value = serde_json::from_str(text).unwrap();
    let (s, c) = turn_deg.to_radians().sin_cos();
    for k in ["ball_r", "ball_v", "ball_w"] {
        let a = vec3(&v[k]);
        v[k] = serde_json::json!([a.x * c + a.y * s, -a.x * s + a.y * c, a.z]);
    }
    if let Some(id) = on_first {
        v["bases"][0] = id.into();
    }
    v.to_string()
}

/// The fixture's runner on third put on second. Since 2026-12-27 (#162) nobody lines up for the
/// throw home on a hit with a runner on third: he scores without a play. The plays that need a
/// throw home have their runner on second.
fn third_to_second(text: &str) -> String {
    let mut v: Value = serde_json::from_str(text).unwrap();
    v["bases"][1] = v["bases"][2].take();
    v.to_string()
}

/// The fixture's ball struck `la_deg` from the horizontal at its own speed and direction:
/// re-pins a play the measured ground bounce changed (physics-spec §9.2, 2026-12-02), where a
/// steep chopper now loses much more pace at its first hop.
fn steered(text: &str, la_deg: f64) -> String {
    let mut v: Value = serde_json::from_str(text).unwrap();
    let b = vec3(&v["ball_v"]);
    let (n, h) = (b.norm(), b.x.hypot(b.y));
    let (s, c) = la_deg.to_radians().sin_cos();
    v["ball_v"] = serde_json::json!([b.x / h * n * c, b.y / h * n * c, n * s]);
    v.to_string()
}

/// The fixture's ball `k` times as fast: re-pins a play the measured ground bounce slowed
/// (physics-spec §9.2, 2026-12-02).
fn harder(text: &str, k: f64) -> String {
    let mut v: Value = serde_json::from_str(text).unwrap();
    let b = vec3(&v["ball_v"]) * k;
    v["ball_v"] = serde_json::json!([b.x, b.y, b.z]);
    v.to_string()
}

/// The fixture's ball turned and struck softer and harder in steps, each with what was done to it.
/// A test that needs a situation looks for it in all of these, not in one ball.
fn varied<const T: usize, const P: usize>(text: &str, turns: [f64; T], paces: [f64; P]) -> impl Iterator<Item = (String, String)> + '_ {
    turns.into_iter().flat_map(move |turn| {
        paces.into_iter().map(move |pace| {
            (
                format!("turned {turn}°, {pace} times as hard"),
                turned(&harder(text, pace), turn, None),
            )
        })
    })
}

/// The fixture's contact and situation in another game: other players' hands, reading errors
/// and bobbles.
fn in_game(text: &str, seed: u64) -> String {
    let mut v: Value = serde_json::from_str(text).unwrap();
    v["seed"] = seed.into();
    v.to_string()
}

/// Replays a fixture with the jobs traced: the play and every tick's jobs from the first read.
fn replay_jobs(text: &str) -> (LiveOutput, Vec<bb_game::live::job_trace::Tick>) {
    bb_game::live::job_trace::take();
    bb_game::live::job_trace::ON.with(|x| x.set(true));
    let (out, _, _) = replay(text);
    bb_game::live::job_trace::ON.with(|x| x.set(false));
    (out, bb_game::live::job_trace::take())
}

/// A ground single through the infield, as on the owner's saved play 102 (below): the middle
/// infielder on the ball's side (`out_man`) goes out as the cutoff man for second from the
/// first call and never stands with no job while the ball is loose; his partner covers second
/// from the first call; the outfielder fields it in front of him, so it is not a deep ball and
/// nobody goes out toward third. Checked against the geometry: when the ball is fielded the
/// cutoff man is out from where he started and on the line from the ball to second, between
/// them (within `CUT_LINE_M` = 5 m, agent-models §5.5).
fn check_ground_single_jobs(text: &str, out_man: usize, cover_man: usize, fielder: u16) {
    const SECOND: (f64, f64) = (0.0, 38.795);
    let (out, ticks) = replay_jobs(text);
    let &(t_fielded, by) = out.secured.first().expect("the ball is fielded");
    assert_eq!(by & 0x7f, fielder, "fielded by {by:#x}");
    let first = &ticks[0];
    assert_eq!((first.job[out_man], first.job[cover_man]), (22, 12), "the first call: {:?}", first.job);
    for k in ticks.iter().filter(|k| k.t < t_fielded) {
        assert_eq!((k.job[out_man], k.job[cover_man]), (22, 12), "at {:.2} s, before the ball is fielded: {:?}", k.t, k.job);
        assert!(!k.job.contains(&23), "a relay toward third at {:.2} s: {:?}", k.t, k.job);
    }
    let at = ticks.iter().rev().find(|k| k.t <= t_fielded).unwrap();
    let ball = out.facts.iter().find_map(|f| match *f {
        Input::GloveSecured { x, y, .. } => Some((x, y)),
        _ => None,
    }).unwrap();
    let p = at.pos[out_man];
    let (lx, ly) = (ball.0 - SECOND.0, ball.1 - SECOND.1);
    let len = (lx * lx + ly * ly).sqrt();
    let along = ((p.x - SECOND.0) * lx + (p.y - SECOND.1) * ly) / len;
    let off = ((p.x - SECOND.0) * ly - (p.y - SECOND.1) * lx).abs() / len;
    assert!(off < 5.0 && along > 0.0 && along < len, "the cutoff man at ({:.1}, {:.1}) is off the line from second to the ball at ({:.1}, {:.1}): {off:.1} m off, {along:.1} m along", p.x, p.y, ball.0, ball.1);
    assert!(p.y.hypot(p.x) > ticks[0].pos[out_man].y.hypot(ticks[0].pos[out_man].x), "he went out: from {:?} to {p:?}", ticks[0].pos[out_man]);
}

/// From the owner's saved play 102 of seed 51001 (calibration note 2026-11-20-saved-plays-51001
/// §3; a left-handed batter): none out, bases empty, a hard grounder on the second baseman's
/// side that nobody in the infield can get. On main `904c1ea` the first call gave second to the
/// shortstop and the second baseman nothing, so he stood for 0.75 s; then the deep-ball rule
/// sent the shortstop out toward third and second fell back to the second baseman. Now
/// (agent-models §5.7, a ground ball through the infield) the second baseman goes out as the
/// cutoff for second at the first call and the shortstop covers second. Checked on every such
/// grounder of three speeds that passes second plainly on his side (5 m or more), with no
/// infielder going for it and an outfielder fielding it in front of him.
#[test]
fn clean_grounders_through_the_right_side_send_the_second_baseman_out() {
    const SECOND_M: f64 = 38.795;
    let mut clean = 0;
    for pace in [1.05, 1.10, 1.15] {
        let contact = harder(include_str!("fixtures/a4/51001-102.json"), pace);
        for quarter in -12..=12 {
            let text = turned(&contact, f64::from(quarter) / 4.0, None);
            let (ticks, _, by, out) = loose_jobs(&text);
            let side = out
                .facts
                .iter()
                .find_map(|f| match *f {
                    Input::GloveSecured { x, y, .. } => Some(x / x.hypot(y) * SECOND_M),
                    _ => None,
                })
                .unwrap();
            let chased = ticks.iter().any(|k| k.job[..6].contains(&1));
            if by < 7 || !fielded_in_front(&out) || chased || side < 5.0 {
                continue;
            }
            check_ground_single_jobs(&text, 3, 5, by);
            clean += 1;
        }
    }
    assert!(
        clean > 0,
        "no clean ground single through the second baseman's side"
    );
}

/// Play 102 struck this much harder since the air's drag began to act on a ball on the ground
/// (physics-spec §9.2, 2026-12-10): as struck (98 mph) the slower roll now lets the second
/// baseman reach it, and the play is no longer a single through the infield.
const PLAY_102_HARDER: f64 = 1.10;

/// Grounders through the shortstop's side. The raised mound can turn a clean
/// single into a chase. During a chase his partner still has to cover second.
/// On a clean single check both jobs from the first call, including the cutoff line.
#[test]
fn clean_grounders_through_the_left_side_send_the_shortstop_out() {
    let mut clean = 0;
    // 5% harder than before 2026-12-25, when the grass began to slow a hard ball more.
    for pace in [1.10, 1.15, 1.20] {
        let contact = harder(include_str!("fixtures/a4/51001-102.json"), pace);
        for turn in [4.0, 5.0, 6.0] {
            let text = mirrored(&contact, turn);
            let (ticks, _, by, out) = loose_jobs(&text);
            if by != 8 || !fielded_in_front(&out) {
                continue;
            }
            if ticks.iter().any(|k| k.job[5] == 1) {
                for k in ticks.iter().filter(|k| k.job[5] == 1) {
                    assert_eq!(k.job[3], 12, "second uncovered while the shortstop chases");
                }
                check_no_out_back_out(&text, "shortstop chase", false);
            } else {
                check_ground_single_jobs(&text, 5, 3, 8);
                clean += 1;
            }
        }
    }
    assert!(
        clean > 0,
        "no clean ground single through the shortstop's side"
    );
}

/// Batting id put on first in the variants below (any of the batting side's ids).
const ON_FIRST: u16 = 5;

/// Jobs from the first call until the ball is first secured: (ticks, who secured it).
fn loose_jobs(text: &str) -> (Vec<bb_game::live::job_trace::Tick>, f64, u16, LiveOutput) {
    let (out, ticks) = replay_jobs(text);
    let &(t, by) = out.secured.first().expect("the ball is fielded");
    (ticks.into_iter().filter(|k| k.t < t).collect(), t, by & 0x7f, out)
}

/// Opus mid-infield review P1-1: play 102 turned 4° toward first with a runner on first (none
/// out, double-play depth). The second baseman goes for it and fields it 51 m out. (Turned 3°
/// until 2026-12-01; with the jump at contact leaning on the bat's evidence alone (Q84) the
/// second baseman no longer leans toward the middle at contact, and at 3° the ball gets by him
/// to the centre fielder.) With a
/// runner on first the shortstop holds second for the force until the ball is plainly through
/// (agent-models §5.7): he covers second at every tick from the first call to the catch and is
/// never out on a cutoff. (Before the fix he went out toward third at 1.74 s, came back,
/// went out again at 2.32 s: second empty for 1.45 s with the runner going.)
#[test]
fn runner_on_first_the_shortstop_holds_second_while_the_second_baseman_fields_it() {
    let (ticks, _, by, _) = loose_jobs(&turned(include_str!("fixtures/a4/51001-102.json"), 4.0, Some(ON_FIRST)));
    assert_eq!(by, 4, "the premise: the second baseman fields it");
    assert!(ticks.iter().any(|k| k.job[3] == 1), "the second baseman goes for it");
    for k in &ticks {
        assert_eq!(k.job[5], 12, "at {:.2} s the shortstop is not on second: {:?}", k.t, k.job);
    }
}

/// A comebacker the pitcher fields (play 102 turned 8° toward third, at the mound), with nobody
/// on and with a runner on first: no middle infielder goes out on a cutoff, and second is
/// covered at every tick from the first call to the catch. What it guards: a regression guard
/// only. It passes on the first build too (at this angle the shortstop goes for the ball, so
/// the second baseman stays on second by the tables), and it does not pin the first build's
/// comebacker cutoffs with nobody on, which leaving the pitcher out of the estimate toward
/// second keeps on purpose (agent-models §5.7; Opus re-review P3-3).
/// Re-pinned 2026-12-06 at 0.7 of the ball's speed (94 → 66 mph): since the pitcher's glove
/// starts at his chest after his delivery (agent-models §5.4), a 94 mph ground ball at the
/// mound gets by him, as it gets by MLB pitchers (they field about 3% of 90–100 mph ones).
#[test]
fn a_comebacker_sends_nobody_out_and_leaves_second_covered() {
    for on_first in [None, Some(ON_FIRST)] {
        let (ticks, _, by, _) = loose_jobs(&turned(&harder(include_str!("fixtures/a4/51001-102.json"), 0.7), -8.0, on_first));
        assert_eq!(by, 1, "the premise: the pitcher fields it ({on_first:?})");
        for k in &ticks {
            assert!(!(20..30).contains(&k.job[3]) && !(20..30).contains(&k.job[5]), "a cutoff at {:.2} s ({on_first:?}): {:?}", k.t, k.job);
            assert!(k.job.contains(&12), "second open at {:.2} s ({on_first:?}): {:?}", k.t, k.job);
        }
    }
}

/// No middle infielder goes out on a cutoff, comes off it and goes out again while the ball is
/// loose (Opus mid-infield review P1-1; re-review P2-1, the out-back-out): a cutoff job, then a
/// stretch with no job, a base or a backup, then a cutoff job again. A stretch in which he or his
/// partner went for the ball is a different thing and is not counted: he chased, pulled up and
/// went back on the line; or, his partner going for it, he held second for him (the pair rule,
/// agent-models §5.7), as real players do. With a runner on first, second is never empty
/// for longer than the 0.3 s knowledge lag while one of them is out on a cutoff.
fn check_no_out_back_out(text: &str, label: &str, runner_on_first: bool) {
    let (ticks, ..) = loose_jobs(text);
    for i in [3, 5] {
        let jobs: Vec<u8> = ticks.iter().map(|k| k.job[i]).collect();
        let partner: Vec<u8> = ticks.iter().map(|k| k.job[8 - i]).collect();
        let cut = |j: u8| (20..30).contains(&j);
        let mut was_out = false;
        let mut chased_since = false;
        for (n, &j) in jobs.iter().enumerate() {
            if cut(j) {
                assert!(!(was_out && n > 0 && !cut(jobs[n - 1]) && !chased_since), "{label}: fielder {i} out, back, out again at {:.2} s: {:?}", ticks[n].t, ticks.iter().map(|k| (k.t, k.job[i])).collect::<Vec<_>>());
                was_out = true;
                chased_since = false;
            } else if j == 1 || partner[n] == 1 {
                chased_since = true;
            }
        }
    }
    if runner_on_first {
        // At most a teammate's knowledge lag (`CALL_HEARD_S`, 0.3 s) at a stretch: a partner who
        // starts for the ball as the shortstop leaves is seen 0.3 s later, and the shortstop
        // comes back.
        let mut since: Option<f64> = None;
        for k in &ticks {
            let out = (20..30).contains(&k.job[3]) || (20..30).contains(&k.job[5]);
            if out && !k.job.contains(&12) {
                let t0 = *since.get_or_insert(k.t);
                assert!(k.t - t0 <= 0.31, "{label}: second open with a man on a cutoff from {t0:.2} to {:.2} s: {:?}", k.t, k.job);
            } else {
                since = None;
            }
        }
    }
}

/// Over play 102 turned from 14° toward third to 14° toward first (every degree near the middle,
/// where the first review saw the flicker at +3°), bases empty and a runner on first; and three
/// nobody-on plays frozen from `792c3d1` (Opus re-review P2-1; game seeds 33, 10, 18), on each
/// of which the cutoff man for second went out at the first call, was taken off 0.3 s later when
/// an infielder's chase in front of the ball became known (the third baseman, the pitcher, the
/// first baseman) and went out again: seed 33 play 150 the shortstop out 0.65 s, covering third
/// 0.95 s, out 1.38 s; seed 10 play 52 out 0.68, no job 0.95, out 1.02; seed 18 play 91 the
/// second baseman out 0.65, no job 0.95, out 1.60. With nobody on, once out, only his partner's
/// chase or a catch takes him off (agent-models §5.7). Fails on `792c3d1` (seed 33 play 150).
#[test]
fn the_through_cutoff_does_not_flicker() {
    let base = include_str!("fixtures/a4/51001-102.json");
    let turns = [-14.0, -12.0, -10.0, -8.0, -6.0, -4.0, -3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0];
    for turn in turns {
        for on_first in [None, Some(ON_FIRST)] {
            check_no_out_back_out(&turned(base, turn, on_first), &format!("turn {turn}, {on_first:?}"), on_first.is_some());
        }
    }
    for (label, text) in [("seed 33 play 150", include_str!("fixtures/a4/33-150.json")), ("seed 10 play 52", include_str!("fixtures/a4/10-52.json")), ("seed 18 play 91", include_str!("fixtures/a4/18-91.json"))] {
        check_no_out_back_out(text, label, false);
    }
}


/// The fixture with `bases` (batting ids on first, second, third) in place of its own.
fn with_bases(text: &str, bases: [Option<u16>; 3]) -> String {
    let mut v: Value = serde_json::from_str(text).unwrap();
    for (k, b) in bases.iter().enumerate() {
        v["bases"][k] = b.map_or(Value::Null, |id| id.into());
    }
    v.to_string()
}

/// A ground single through the infield to an outfielder with a runner in scoring position:
/// the standard assignment by the time the outfielder has the ball (agent-models §5.7, "With
/// a runner in scoring position"; the coaching guides' single-to-the-outfield diagrams). The
/// cutoff man for the throw home is the third baseman on a ball to the left fielder and the
/// first baseman on one to the centre or right fielder; with the first baseman cutting, the second baseman covers first,
/// the shortstop second and the third baseman third; with the third baseman cutting, the first
/// baseman covers first, the second baseman second and the shortstop third; the catcher is at
/// home and the pitcher backs up home (he runs to a spot behind the plate). Job codes as the
/// job trace gives them: 1 going for the ball, 10 + b covering base b, 20 + b the cutoff
/// toward base b, 30 a backup. Returns who fielded it (position number).
fn check_risp_single_jobs(text: &str, label: &str) -> u16 {
    let (ticks, _, by, out) = loose_jobs(text);
    assert!(by >= 7, "{label}: the premise, an outfielder fields it (by {by})");
    let down = out.facts.iter().find_map(|f| match *f {
        Input::BallTouched { what: bb_rules::Touch::Ground { x, y }, .. } => Some(x.hypot(y)),
        _ => None,
    });
    assert!(down.is_some_and(|d| d < 47.4), "{label}: the premise, a ground ball (first down {down:?} m)");
    check_risp_arrangement(&ticks, label, by);
    by
}

/// The standard arrangement on a single to an outfielder with a runner in scoring position
/// (`check_risp_single_jobs`), at the last tick before the catch; and second never open for
/// longer than the 0.3 s it takes a teammate to learn of a change (`CALL_HEARD_S`) at a stretch,
/// from the first call to the catch.
fn check_risp_arrangement(ticks: &[bb_game::live::job_trace::Tick], label: &str, by: u16) {
    let at = ticks.last().expect("ticks before the catch");
    // The cutoff man is the one of the two who went out: the left fielder's ball is the third
    // baseman's and a centre or right fielder's the first baseman's, by who was first going
    // for it (the job does not change hands when another outfielder takes the ball over).
    assert!(at.job[2] == 24 || at.job[4] == 24, "{label}: no first or third baseman on the cutoff home at {:.2} s: {:?}", at.t, at.job);
    let expected: [(usize, u8); 6] = if at.job[4] == 24 { [(4, 24), (2, 11), (3, 12), (5, 13), (1, 14), (0, 30)] } else { [(2, 24), (3, 11), (5, 12), (4, 13), (1, 14), (0, 30)] };
    for (i, job) in expected {
        assert_eq!(at.job[i], job, "{label}: fielded by {by}, at {:.2} s fielder {} has job {} (expected {job}): {:?}", at.t, i + 1, at.job[i], at.job);
    }
    assert!(at.target[0].y < 0.0, "{label}: the pitcher's backup spot {:?} is not behind home", at.target[0]);
    let mut since: Option<f64> = None;
    for k in ticks {
        if k.job.contains(&12) {
            since = None;
        } else {
            let t0 = *since.get_or_insert(k.t);
            assert!(k.t - t0 <= 0.31, "{label}: second open from {t0:.2} to {:.2} s: {:?}", k.t, k.job);
        }
    }
}

/// Whether the ball was fielded in front of the outfielder who first secured it: no deeper
/// than where he stood at the pitch (from his recorded track). A ball that got past him is a
/// deep ball, with a middle infielder as the relay man (agent-models §5.7), not this case.
fn fielded_in_front(out: &LiveOutput) -> bool {
    let &(_, by) = out.secured.first().expect("the ball is fielded");
    let start = out.actors.iter().find(|a| a.0 == by).and_then(|a| a.1.first()).map(|s| s.1).expect("his track");
    let at = out.facts.iter().find_map(|f| match *f {
        Input::GloveSecured { x, y, .. } => Some(x.hypot(y)),
        _ => None,
    }).unwrap();
    at <= start.x.hypot(start.y)
}

/// With a runner on second, choppers from the same contact can now
/// glance off the mound toward right. Struck 20% harder since the grass
/// slows a hard ball more (2026-12-25), or the infield stops them. Check every single in front of
/// an outfielder and require coverage of the centre fielder's cutoff.
#[test]
fn choppers_with_a_runner_on_second_get_the_standard_jobs() {
    let _old_if = old_if_start();
    let contact = harder(
        &turned(include_str!("fixtures/a4/9-9.json"), 2.0, None),
        1.20,
    );
    let mut centre = 0;
    for down in 4..=16 {
        let text = steered(&contact, -f64::from(down));
        let (_, _, by, out) = loose_jobs(&text);
        if by < 7 || !fielded_in_front(&out) {
            continue;
        }
        check_risp_single_jobs(&text, &format!("chopper {down} degrees down"));
        if by == 8 {
            centre += 1;
        }
    }
    assert!(centre > 0, "no chopper through to the centre fielder");
}

/// Ground singles to an outfielder with a runner in scoring position: play 102's grounder (frozen
/// bases empty) with a runner on second, turned every degree from 30° toward third to 30° toward
/// first and mirrored, and two game plays frozen from main `312789e`, turned every degree up to
/// 6° either way (seed 65 play 43: none out, a runner on second, a grounder through the right
/// side fielded by the right fielder at (39, 67) m; seed 30 play 35: none out, a runner on third,
/// a grounder through the left side fielded by the left fielder at (−40, 66) m). On every variant
/// an outfielder fields in front of him (one that gets past him is a deep ball, with its own
/// relay man): the standard jobs of `check_risp_single_jobs`; and once everyone can know that no
/// infielder is going for the ball any more (`CALL_HEARD_S` after the last one stopped), neither
/// a middle infielder nor a corner man stands with no job for more than that 0.3 s at a stretch
/// while the ball is loose. (While an infielder is still going for it the others wait on him:
/// TASKS case (b).) (On
/// `312789e` the middle infielder away from the ball had no job from the first call until 0.3 s
/// after the cutoff man was known, 0.6–0.9 s, and the pitcher covered first on balls to the left
/// of centre.)
#[test]
fn a_ground_single_with_a_runner_in_scoring_position_gives_every_infielder_his_job() {
    let _old_if = old_if_start();
    let p102 = with_bases(&harder(include_str!("fixtures/a4/51001-102.json"), PLAY_102_HARDER), [None, Some(ON_FIRST), None]);
    let mut variants: Vec<(String, String)> = Vec::new();
    for turn in -30..=30 {
        variants.push((format!("play 102, turn {turn}"), turned(&p102, f64::from(turn), None)));
        variants.push((format!("play 102 mirrored, turn {turn}"), mirrored(&p102, f64::from(turn))));
    }
    for (name, text) in [("seed 65 play 43", include_str!("fixtures/a4/65-43.json")), ("seed 30 play 35", include_str!("fixtures/a4/30-35.json"))] {
        for turn in -6..=6 {
            variants.push((format!("{name}, turn {turn}"), turned(text, f64::from(turn), None)));
        }
    }
    // (Play 102 mirrored 8% harder as well since the measured ground bounce, physics-spec §9.2,
    // 2026-12-02: as struck, no single to left is fielded in front any more.)
    for turn in -30..=30 {
        variants.push((format!("play 102 mirrored 8% harder, turn {turn}"), mirrored(&harder(&p102, 1.08), f64::from(turn))));
    }
    // (And harder still through the hole between third and short since 2026-12-22, #158: those
    // two now keep after a ball that they might get, and take the slower ones.)
    for harder_by in [1.16, 1.2, 1.24] {
        for quarter in -76..=-66 {
            let turn = f64::from(quarter) / 4.0;
            let label = format!("play 102 mirrored {harder_by} times as hard, turn {turn}");
            variants.push((label, mirrored(&harder(&p102, harder_by), turn)));
        }
    }
    let mut checked = std::collections::BTreeMap::new();
    for (label, text) in &variants {
        let (ticks, _, by, out) = loose_jobs(text);
        let down = out.facts.iter().find_map(|f| match *f {
            Input::BallTouched { what: bb_rules::Touch::Ground { x, y }, .. } => Some(x.hypot(y)),
            _ => None,
        });
        if by < 7 || !down.is_some_and(|d| d < 47.4) || !fielded_in_front(&out) {
            continue;
        }
        *checked.entry(by).or_insert(0) += 1;
        check_risp_single_jobs(text, label);
        // From the moment everyone can know that no infielder is going for the ball any more:
        // the last tick one was, plus `CALL_HEARD_S`.
        let free = ticks.iter().filter(|k| k.job[..6].contains(&1)).map(|k| k.t + 0.3).fold(0.0, f64::max);
        for i in [2, 3, 4, 5] {
            let mut since: Option<f64> = None;
            // (A man on the ground after a dive can take no job until he is up.)
            let down = |t: f64| {
                let his = |d: f64| t >= d && t < d + bb_game::live::DIVE_GETUP_S;
                out.dives.iter().any(|d| usize::from(d.1 & 0x7f) == i + 1 && his(d.0))
            };
            for k in ticks.iter().filter(|k| k.t > free) {
                if k.job[i] == 0 && !down(k.t) {
                    let t0 = *since.get_or_insert(k.t);
                    assert!(k.t - t0 <= 0.31, "{label}: fielder {} with no job from {t0:.2} to {:.2} s: {:?}", i + 1, k.t, ticks.iter().map(|k| (k.t, k.job[i])).collect::<Vec<_>>());
                } else {
                    since = None;
                }
            }
        }
    }
    assert!(checked.len() == 3 && checked.values().sum::<i32>() >= 15, "singles checked by the outfielder who fielded them: {checked:?}");
}

/// Seed 8 play 208 (Opus cutoff-home review P2-1; frozen from `e56ddc5`): one out, a runner on
/// second, a grounder the second baseman goes for that comes off him; he runs it down and fields
/// it 49 m out at 5.25 s. While he is still going for it a real first baseman holds his bag (the
/// play at first is not settled); on `e56ddc5` he went out as the cutoff home at 2.28 s and first
/// stood empty until 4.08 s. First is covered at every tick from the first call to the catch,
/// and the first baseman is never on the cutoff while the second baseman is going for the ball.
#[test]
fn seed_8_play_208_the_first_baseman_holds_first_while_the_second_baseman_runs_the_ball_down() {
    let (ticks, _, by, _) = loose_jobs(include_str!("fixtures/a4/8-208.json"));
    assert_eq!(by, 4, "the premise: the second baseman fields it");
    assert!(ticks.iter().any(|k| k.job[3] == 1), "the premise: the second baseman goes for it");
    for k in &ticks {
        assert!(k.job.contains(&11), "first open at {:.2} s: {:?}", k.t, k.job);
        assert!(!(k.job[3] == 1 && k.job[2] == 24), "the first baseman on the cutoff home at {:.2} s while the second baseman goes for the ball: {:?}", k.t, k.job);
    }
}


/// Opus cutoff-home review P3-3 (relay hand-overs item 6; agent-models §5.7, "Not changed" no
/// longer): seed 12 play 9 (frozen from main `7622093`), two out, runners on first and second, a
/// chopper the shortstop goes for and fields 40 m out, the right fielder coming in as the known
/// lead. On `7622093` the first baseman went out on the cutoff home at 0.95 s by `relay_job`, with
/// no infield gate, and first stood empty until 1.35 s. First is covered at every tick from the
/// first call to the shortstop's pickup, and the first baseman is never on the cutoff while the
/// shortstop is going for the ball. Fails without the change.
#[test]
fn seed_12_play_9_the_first_baseman_holds_first_while_the_shortstop_goes_for_the_chopper() {
    let (ticks, _, by, _) = loose_jobs(include_str!("fixtures/a4/12-9.json"));
    assert_eq!(by, 6, "the premise: the shortstop fields it");
    assert!(
        ticks
            .iter()
            .any(|k| k.job[5] == 1 && k.job[6..].contains(&1)),
        "the premise: the shortstop and an outfielder go for it"
    );
    for k in &ticks {
        assert!(k.job.contains(&11), "first open at {:.2} s: {:?}", k.t, k.job);
        assert!(!(k.job[5] == 1 && k.job[2] == 24), "the first baseman on the cutoff home at {:.2} s while the shortstop goes for the ball: {:?}", k.t, k.job);
    }
}

/// When the batted ball first came down (time, distance from home), if before anyone secured it.
fn first_down(out: &LiveOutput) -> Option<(f64, f64)> {
    out.facts.iter().find_map(|f| match *f {
        Input::BallTouched { t, what: bb_rules::Touch::Ground { x, y } } => Some(Some((t, x.hypot(y)))),
        Input::GloveSecured { .. } => Some(None),
        _ => None,
    })?
}

/// A line drive or blooper that falls in front of an outfielder with a runner in scoring
/// position (agent-models §5.7, "A ball in the air that will come down in front of an
/// outfielder"): the infielders take the single's jobs while it is up. While it is up no middle
/// infielder is out on a relay (it is not a deep ball) for longer than it takes him to know that
/// the corner man has the cutoff (`CALL_HEARD_S`, 0.3 s: he and the corner man can start for it
/// at once when he gives up on the ball), and the corner man is out on the cutoff home before it
/// comes down; at the catch, the standard arrangement (`check_risp_arrangement`);
/// and once everyone can know that no infielder is going for the ball (`CALL_HEARD_S` after the
/// last one stopped, and after the first call), no middle infielder or corner man stands with no
/// job for more than that 0.3 s at a stretch.
fn check_risp_air_single(text: &str, label: &str, down_from: f64, down_to: f64) {
    let (ticks, _, by, out) = loose_jobs(text);
    assert!(by >= 7, "{label}: the premise, an outfielder fields it (by {by})");
    let (t_down, d) = first_down(&out).expect("the premise: it falls in");
    assert!((down_from..down_to).contains(&d), "{label}: the premise, first down at {d:.1} m");
    let mut out_since: Option<f64> = None;
    for k in ticks.iter().filter(|k| k.t < t_down) {
        if [3, 5].iter().any(|&i| (20..30).contains(&k.job[i])) {
            let t0 = *out_since.get_or_insert(k.t);
            assert!(
                k.t - t0 <= 0.31,
                "{label}: a middle infielder on a relay from {t0:.2} to {:.2} s, while it is up: {:?}",
                k.t,
                k.job
            );
        } else {
            out_since = None;
        }
    }
    assert!(ticks.iter().any(|k| k.t < t_down && (k.job[2] == 24 || k.job[4] == 24)), "{label}: no corner man on the cutoff home before it came down at {t_down:.2} s");
    check_risp_arrangement(&ticks, label, by);
    let free = ticks.iter().filter(|k| k.job[..6].contains(&1)).map(|k| k.t + 0.3).fold(ticks[0].t + 0.3, f64::max);
    for i in [2, 3, 4, 5] {
        let mut since: Option<f64> = None;
        for k in ticks.iter().filter(|k| k.t > free) {
            if k.job[i] == 0 {
                let t0 = *since.get_or_insert(k.t);
                assert!(k.t - t0 <= 0.31, "{label}: fielder {} with no job from {t0:.2} to {:.2} s", i + 1, k.t);
            } else {
                since = None;
            }
        }
    }
}

/// Seed 5 play 60 (frozen from main `445ef2c`; TASKS §3 case (a)): second inning, none out, a
/// runner on third, a 105 mph line drive over second that first comes down at 45 m, on the
/// infield dirt behind the bag, at 1.56 s and skips to the centre fielder, who fields it at
/// (14, 92) m. On `445ef2c` nobody acted on a single while it was up: the second baseman had no
/// job at the first call, then went out as a deep ball's relay man toward home (the fielding
/// point was the centre fielder's feet, 92 m out) until it came down, and only then went to
/// first while the first baseman went out on the cutoff home. Fails on `445ef2c` (the second
/// baseman on a relay while it is up). Re-pinned 2026-12-08 at 0.93 of the ball's speed (105 →
/// 98 mph; first down 41 m, the centre fielder takes it 87 m out): since a ball rolling to the
/// wall is no longer slowed from the start of its roll (physics-spec §9.5), at 105 mph the
/// second baseman reads the centre fielder's pickup past `RELAY_DEEP_M` while it is up and goes
/// out as its relay man for 0.3 s, by the deep-ball rule for a ball in the air (it is taken
/// 89 m out); at 0.97 still 0.1 s, at 0.95 and below not. The runner is on second since
/// 2026-12-27 (`third_to_second`).
#[test]
fn seed_5_play_60_a_liner_into_the_dirt_with_a_runner_on_second_gets_the_singles_jobs_while_it_is_up() {
    let text = third_to_second(&harder(include_str!("fixtures/a4/5-60.json"), 0.93));
    check_risp_air_single(&text, "seed 5 play 60", 0.0, 47.4);
}

/// Seed 5 play 149 (frozen from `445ef2c`; case (a), the shallow outfield): fifth inning, two
/// out, runners on first and second, a fly that falls in front of the right fielder at (25, 65)
/// m at 3.59 s; he fields it at (28, 70) m. On `445ef2c` the second baseman had no job for
/// 0.6 s, went out as a deep ball's relay man home for 2 s, then had no job again until 0.3 s
/// after the ball came down, and first stood open while he did. Fails on `445ef2c` (the same).
#[test]
fn seed_5_play_149_a_fly_falling_in_front_of_the_right_fielder_gets_the_singles_jobs_while_it_is_up() {
    let _old_if = old_if_start();
    check_risp_air_single(include_str!("fixtures/a4/5-149.json"), "seed 5 play 149", 47.4, 80.0);
}

/// Seed 0 play 17 (frozen from `445ef2c`; TASKS §3 case (d)): second inning, none out, nobody
/// on, a fly to right that falls in at (34, 52) m at 2.78 s; the right fielder fields it at
/// (45, 62) m. On `445ef2c` the second baseman went out toward third as a deep ball's relay man
/// while it was up and had no job from the moment it came down to the catch: nobody lined up
/// for the throw to second. A single to the outfield with nobody on has the middle infielder on
/// its side out as the cutoff man for second and his partner on second (agent-models §5.7): from
/// the moment it comes down to the catch the second baseman is on the cutoff to second and the
/// shortstop on second, and at the catch the cutoff man is out from where he started and on the
/// line from the ball to second, between them (within `CUT_LINE_M` = 5 m). Fails on `445ef2c`
/// (the second baseman with no job once it is down).
#[test]
fn seed_0_play_17_a_fly_single_with_nobody_on_gets_a_cutoff_man_for_second() {
    const SECOND: (f64, f64) = (0.0, 38.795);
    let (ticks, t_fielded, by, out) = loose_jobs(include_str!("fixtures/a4/0-17.json"));
    assert_eq!(by, 9, "the premise: the right fielder fields it");
    let (t_down, d) = first_down(&out).expect("the premise: it falls in");
    assert!(d > 47.4, "the premise: first down in the outfield, {d:.1} m");
    for k in ticks.iter().filter(|k| k.t >= t_down) {
        assert_eq!((k.job[3], k.job[5]), (22, 12), "at {:.2} s, after it came down at {t_down:.2} s: {:?}", k.t, k.job);
    }
    let at = ticks.last().expect("ticks before the catch");
    let ball = out.facts.iter().find_map(|f| match *f {
        Input::GloveSecured { x, y, .. } => Some((x, y)),
        _ => None,
    }).unwrap();
    let p = at.pos[3];
    let (lx, ly) = (ball.0 - SECOND.0, ball.1 - SECOND.1);
    let len = (lx * lx + ly * ly).sqrt();
    let along = ((p.x - SECOND.0) * lx + (p.y - SECOND.1) * ly) / len;
    let off = ((p.x - SECOND.0) * ly - (p.y - SECOND.1) * lx).abs() / len;
    assert!(off < 5.0 && along > 0.0 && along < len, "at {t_fielded:.2} s the cutoff man at ({:.1}, {:.1}) is off the line from second to the ball at ({:.1}, {:.1}): {off:.1} m off, {along:.1} m along", p.x, p.y, ball.0, ball.1);
    assert!(p.y.hypot(p.x) > ticks[0].pos[3].y.hypot(ticks[0].pos[3].x), "he went out: from {:?} to {p:?}", ticks[0].pos[3]);
}

/// Opus liner-single review P1-1 (agent-models §5.7, "A cutoff man who stays"): a ball in the
/// air with a runner in scoring position that one infielder judges a single while the man he
/// counts out on the cutoff home, reading it otherwise, stays on his bag. Three plays frozen from
/// main `445ef2c`:
/// - seed 61 play 187, two out, a runner on third: a liner to left that first comes down at 82 m;
///   the left fielder fields it at 88 m. On `e16a457` the shortstop judged it a single, counted
///   the third baseman out on the cutoff and covered third with him from 0.70 s to 3.43 s, and
///   nobody was out on the relay until it came down;
/// - seed 21 play 86, one out, a runner on third: a fly to right first down at 77 m, fielded at
///   85.6 m. On `e16a457` the second baseman, out as the relay man, came back at 1.40 s to cover
///   first with the first baseman until it came down;
/// - seed 77 play 114, two out, a runner on third: a fly to right-centre first down at 90 m,
///   fielded at 118 m. On `e16a457` the first and second basemen were both on first from 0.65 s
///   to 3.42 s.
///
/// No bag is held by two men for longer than it takes to know the cutoff man is not going: his
/// infield gate (every infielder known on this ball, `CALL_HEARD_S` after the first call) and
/// `CALL_HEARD_S` to see him stay, 0.6 s from the first call. And from `CALL_HEARD_S` after the
/// outfielder's chase is known (its first tick plus `CALL_HEARD_S`) to the pickup, an infielder
/// is out on a cutoff or relay at every tick. Each fails on `e16a457`.
#[test]
fn a_single_judged_in_the_air_gives_way_to_a_cutoff_man_who_stays() {
    // (Seed 77 play 114 turned 2.5° toward third since the measured ground bounce, physics-spec
    // §9.2, 2026-12-02: as played the right fielder now reaches it first.)
    let p114 = turned(include_str!("fixtures/a4/77-114.json"), -2.5, None);
    for (label, text, by_of) in [
        ("seed 61 play 187", include_str!("fixtures/a4/61-187.json"), 7),
        ("seed 21 play 86", include_str!("fixtures/a4/21-86.json"), 9),
        ("seed 77 play 114 turned −2.5°", p114.as_str(), 8),
    ] {
        let (ticks, _, by, out) = loose_jobs(text);
        assert_eq!(by, by_of, "{label}: the premise, fielded by {by_of} (by {by})");
        assert!(first_down(&out).is_some_and(|(_, d)| d > 47.4), "{label}: the premise, it falls in the outfield");
        for b in 1..=4u8 {
            let mut since: Option<f64> = None;
            for k in &ticks {
                if k.job[..6].iter().filter(|&&j| j == 10 + b).count() >= 2 {
                    let t0 = *since.get_or_insert(k.t);
                    assert!(k.t - t0 <= 0.61, "{label}: base {b} held by two men from {t0:.2} to {:.2} s: {:?}", k.t, k.job);
                } else {
                    since = None;
                }
            }
        }
        let chase = ticks.iter().find(|k| k.job[6..].contains(&1)).expect("an outfielder goes for it").t;
        for k in ticks.iter().filter(|k| k.t >= chase + 0.6 - 1e-6) {
            assert!(k.job[..6].iter().any(|j| (20..30).contains(j)), "{label}: nobody on a cutoff or relay at {:.2} s (the chase known at {:.2} s): {:?}", k.t, chase + 0.3, k.job);
        }
    }
}

/// Liner-single review P2-2 (agent-models §5.7, "Cutoffs and relays"): a single to the outfield
/// with a runner on first only. The standard alignment: the throw on the runner goes to third
/// with the shortstop as the cutoff man, and the first baseman stays at first behind the
/// batter-runner; nobody lines up for a throw home while the runner from first has not rounded
/// third. Two plays frozen from main `7622093`, on each of which the runner from first rounds
/// second before the outfielder throws:
/// - seed 6 play 6, none out: a fly to right that falls in at (36, 52) m; the right fielder fields
///   it at (44, 61) m. On `7622093` the first baseman went out on the cutoff home as the runner
///   passed second and first stood open 0.3 s, until the second baseman saw it;
/// - seed 3 play 63, two out: a grounder up the middle fielded by the centre fielder at
///   (−10, 85) m; the same.
///
/// From the first call to the outfielder's throw: nobody on the cutoff home, the first baseman
/// on first at every tick, and at the pickup the shortstop on the cutoff to third. Both fail on
/// `7622093`.
/// (Since runners round a base on a curve, 2026-12-02: the runner from first is about 0.2 s
/// slower to second, and on both plays the throw now comes before he is past it. Turned 3°
/// toward first (seed 6 play 6) and 2° toward third (seed 3 play 63), the premise holds again.
/// Since the runners' first read moved from 0.5 s to 0.25 s after contact, 2026-12-06, the
/// runner from first holds a moment longer for the catch on seed 6 play 6; turned 9° toward
/// first (8° and less: the throw comes first; 11° and more: nobody fields it), it holds again.
/// Since a runner decides before the bag, 2026-12-09, the runner from first on seed 3 play 63
/// stops at second: he reaches it 0.2 s before the centre fielder fields the ball, and his read
/// of the loose ball now counts the fielder's run toward it, so he no longer goes on. Turned
/// 2–10° either way, an infielder fields it. That play is left out; seed 6 play 6 keeps the rule.)
#[test]
fn a_runner_from_first_passing_second_keeps_the_first_baseman_at_first() {
    let _old_if = old_if_start();
    let _old = old_of_start();
    for (label, text, by_of) in [("seed 6 play 6 turned 9°", turned(include_str!("fixtures/a4/6-6.json"), 9.0, None), 9)] {
        let text = text.as_str();
        let (out, ticks) = replay_jobs(text);
        let &(t_fielded, by) = out.secured.first().expect("the ball is fielded");
        assert_eq!(by & 0x7f, by_of, "{label}: the premise, fielded by {by_of}");
        let &(t_throw, _) = out.released.first().expect("the premise: the outfielder throws");
        // The runner from first (the second runner's track: the batter's comes first) is past
        // second, on his way to third, before the throw.
        let runner = &out.actors[10].1;
        assert!(runner.iter().any(|(t, p)| *t < t_throw && p.x < -1.0), "{label}: the premise, the runner from first rounds second before the throw at {t_throw:.2} s");
        for k in ticks.iter().filter(|k| k.t < t_throw) {
            assert!(!k.job[..6].contains(&24), "{label}: a cutoff home at {:.2} s: {:?}", k.t, k.job);
            assert_eq!(k.job[2], 11, "{label}: the first baseman not on first at {:.2} s: {:?}", k.t, k.job);
        }
        let at = ticks.iter().rev().find(|k| k.t <= t_fielded).expect("a tick at the pickup");
        assert_eq!(at.job[5], 23, "{label}: the shortstop not on the cutoff to third at the pickup, {:.2} s: {:?}", at.t, at.job);
    }
}

/// The same rule with a runner ahead of him who scores (agent-models §5.7, "Cutoffs and relays"):
/// seed 13 play 227 (frozen from main `7622093`), two out, a fly to centre that falls in at 77 m
/// and is fielded at 86 m, a corner man out on the cutoff home from 0.95 s. The lead runner scores
/// before the throw; the runner from first, counted at first, then no longer makes the throw home,
/// but the corner man already out keeps it while a runner is still going. Counting runners at the
/// pitch's base alone (`7413eb8`'s rule), the job went to the shortstop on the cutoff to third as
/// the run scored, 1.7 s before the throw. From his going out to the throw: he stays on the cutoff
/// home and nobody else goes out. The lead runner starts on second since 2026-12-27, not on third
/// (`third_to_second`). He needs longer to score, so the ball is turned and struck harder and
/// softer in steps, and every ball on which he scores before the throw is checked.
#[test]
fn a_corner_man_out_on_the_cutoff_home_keeps_it_when_the_lead_runner_scores() {
    let text = third_to_second(include_str!("fixtures/a4/13-227.json"));
    let turns = [-9.0, -6.0, -3.0, 0.0, 3.0, 6.0, 9.0];
    let paces = [0.96, 1.0, 1.04, 1.08, 1.12, 1.16];
    let kept = varied(&text, turns, paces)
        .filter(|(how, text)| corner_man_keeps_the_cutoff(how, text))
        .count();
    assert!(
        kept >= 3,
        "the lead runner scores before the throw on only {kept} balls"
    );
}

/// The check of [`a_corner_man_out_on_the_cutoff_home_keeps_it_when_the_lead_runner_scores`] on
/// one ball. False when the ball does not give the situation.
fn corner_man_keeps_the_cutoff(label: &str, text: &str) -> bool {
    let (out, ticks) = replay_jobs(text);
    let Some(&(t_throw, by)) = out.released.first() else {
        return false;
    };
    let mut corner = ticks.iter().filter_map(|k| {
        let c = [2, 4].into_iter().find(|&c| k.job[c] == 24)?;
        Some((k.t, c))
    });
    let Some((t_out, c)) = corner.next().filter(|_| by & 0x7f >= 7) else {
        return false;
    };
    // The batter's track comes first, then the runners in base order: first, then second.
    let mut lead = out.actors[11].1.iter();
    if !lead.any(|(t, p)| *t > t_out && *t < t_throw && p.x.hypot(p.y) < 1.0) {
        return false;
    }
    for k in ticks.iter().filter(|k| k.t >= t_out && k.t < t_throw) {
        let job = k.job;
        assert_eq!(
            job[c], 24,
            "{label}: the corner man off the cutoff home at {:.2} s, before the throw at {t_throw:.2} s: {job:?}",
            k.t
        );
        // A middle infielder joining on the double cut home (`24`) is fine; nobody goes out on a
        // cutoff to another base (such as third, `23`, when the lead runner scores).
        let joins = |i: usize| (i == 3 || i == 5) && job[i] == 24;
        assert!(
            (0..6).all(|i| i == c || joins(i) || !(20..30).contains(&job[i])),
            "{label}: another man out on a cutoff at {:.2} s: {job:?}",
            k.t
        );
    }
    true
}

/// Opus liner-single re-review P2-1 (agent-models §5.7, "A deep ball"): a ball in the air with a
/// runner in scoring position that a middle infielder goes out on as the relay man while it is up,
/// and that comes down short of `RELAY_DEEP_M` and is fielded beyond it. A real infield does not
/// change its cutoff man as the outfielder picks the ball up: the man already in line stays there
/// and nobody leaves a base for the line in the last second before the throw. Three plays frozen
/// from main `7622093`:
/// - seed 23 play 94, none out, a runner on second: a fly to right first down at 70 m, fielded at
///   (31, 86) m; on `7622093` the second baseman was the relay man from 0.95 s, and at the pickup
///   (3.78 s) the first baseman left first for the cutoff home, 2.5 s before the throw;
/// - seed 115 play 32, one out, runners on first and second: the same at (30, 77) m, the throw
///   0.8 s after the pickup;
/// - seed 63 play 211, two out, a runner on second: a liner to left first down at 52 m, fielded
///   80.2 m out; the left fielder stepped in to throw, and inside 80 m the shortstop gave way to
///   the third baseman 0.85 s before the throw.
///   (Left out since 2026-12-10; see the test.)
///
/// From the pickup to the outfielder's throw, the middle infielder on the relay home at the pickup
/// keeps it, and nobody else goes out on a cutoff or relay. (Since the double cut, 2026-11-22, the
/// first baseman lines up behind the relay man on these balls when they come down: he may stay out,
/// having gone before the pickup, but nobody leaves a base for a cutoff at it.) Each fails on
/// `7622093`.
#[test]
fn the_relay_man_keeps_the_job_through_the_outfielders_pickup() {
    let _old_if = old_if_start();
    // (Seed 63 play 211 was turned 2° from 2026-12-02, the measured ground bounce. Since the
    // typical spin's refit, 2026-12-10, at every turn from −6° to 6° either an infielder takes
    // the liner or the third baseman is already the relay man at the pickup, so it no longer
    // has the premise and is left out; the other two plays keep it.)
    // Both balls are turned and struck softer and harder, and every ball with the premise is
    // checked: which of them has it moves with every change of the outfielders' reads.
    for (name, text) in [
        ("seed 23 play 94", include_str!("fixtures/a4/23-94.json")),
        ("seed 115 play 32", include_str!("fixtures/a4/115-32.json")),
    ] {
        let turns = [-8.0, -6.0, -4.0, -2.0, 0.0, 2.0, 4.0, 6.0];
        let kept = varied(text, turns, [0.98, 1.02, 1.06, 1.1, 1.14])
            .filter(|(how, text)| relay_keeps_the_job(&format!("{name} {how}"), text))
            .count();
        assert!(
            kept >= 3,
            "{name}: a middle infielder on the relay home at the pickup of only {kept} balls"
        );
    }
}

/// The relay man home at the outfielder's pickup keeps the job until the throw, and nobody
/// else goes out on a cutoff (`the_relay_man_keeps_the_job_through_the_outfielders_pickup`).
/// False when the ball does not give the situation.
fn relay_keeps_the_job(label: &str, text: &str) -> bool {
    let (out, ticks) = replay_jobs(text);
    let Some(&(t_fielded, by)) = out.secured.first() else {
        return false;
    };
    let shallow = first_down(&out).is_some_and(|(_, d)| (47.4..80.0).contains(&d));
    let Some(&(t_throw, _)) = out.released.first().filter(|_| by & 0x7f >= 7 && shallow) else {
        return false;
    };
    let at = ticks.iter().rev().find(|k| k.t < t_fielded - 1e-9);
    let at = at.expect("a tick before the pickup");
    let Some(relay) = [3, 5].into_iter().find(|&i| at.job[i] == 24) else {
        return false;
    };
    // With the lead runner home before the throw the relay is for another base.
    let mut runners = out.actors[10..].iter().flat_map(|a| &a.1);
    if runners.any(|(t, p)| *t < t_throw && p.x.hypot(p.y) < 1.0) {
        return false;
    }
    let double_cut = at.job[2] == 24;
    for k in ticks
        .iter()
        .filter(|k| k.t >= t_fielded - 1e-9 && k.t < t_throw)
    {
        assert_eq!(
            k.job[relay],
            24,
            "{label}: fielder {} off the relay at {:.2} s, after the pickup at {t_fielded:.2} s: {:?}",
            relay + 1,
            k.t,
            k.job
        );
        let others = (0..6).filter(|&i| i != relay && !(i == 2 && double_cut));
        assert!(
            others.into_iter().all(|i| !(20..30).contains(&k.job[i])),
            "{label}: another man out on a cutoff at {:.2} s, after the pickup at {t_fielded:.2} s: {:?}",
            k.t,
            k.job
        );
    }
    true
}

/// Opus liner-single re-review P3-1 (agent-models §5.7, the coverage table with the first baseman
/// cutting): a deep ball with the first baseman out on the cutoff home and the shortstop out as the
/// relay man. Second is the base the batter-runner goes for next, and the second baseman, the one
/// infielder left free, belongs on it, not on first behind nobody. Two plays frozen from main
/// `7622093`:
/// - seed 13 play 224, one out, runners on first and third: a fly to left-centre first down at
///   86 m, fielded by the left fielder at 92 m; on `7622093` second stood open from 1.25 s to
///   2.42 s with the second baseman on first;
/// - seed 93 play 113, one out, a runner on second: a fly over the right fielder's left first down
///   at 82 m, fielded at 118 m (a triple); second open from 2.47 s to 3.39 s.
///
/// Before the first throw, at every tick at which both men have been out without a break for longer
/// than it takes the second baseman to know it and start for the bag (`CALL_HEARD_S`, 0.3 s, and
/// one tick), someone covers second. Fails without the change (seed 13 play 224 at 1.59 s).
#[test]
fn a_deep_ball_with_the_first_baseman_and_shortstop_out_has_second_covered() {
    // (Seed 13 play 224 no longer has both 1B and SS out since spin-state flight tracking,
    // 2026-12-11, as LF's cleaner route takes it without a double cut; seed 93 play 113 keeps the
    // premise.)
    check_base_covered_while_out(include_str!("fixtures/a4/93-113.json"), "seed 93 play 113", [2, 5], 2);
}

/// Before the first throw, at every tick at which the two infielders `men` have both been out on
/// a cutoff or relay without a break for longer than it takes a teammate to know it and start for
/// the bag (`CALL_HEARD_S`, 0.3 s, and one tick), someone covers `base`.
fn check_base_covered_while_out(text: &str, label: &str, men: [usize; 2], base: u8) {
    let (out, ticks) = replay_jobs(text);
    let &(t_throw, _) = out.released.first().expect("the premise: the outfielder throws");
    let checked = base_covered_while_out(&ticks, t_throw, label, men, base);
    assert!(checked > 10, "{label}: the premise, both out for a while before the throw ({checked} ticks)");
}

/// The check of [`check_base_covered_while_out`] on the ticks of a play whose first throw is at
/// `t_throw`. Returns how many ticks it looked at.
fn base_covered_while_out(ticks: &[bb_game::live::job_trace::Tick], t_throw: f64, label: &str, men: [usize; 2], base: u8) -> usize {
    let both = |k: &bb_game::live::job_trace::Tick| men.iter().all(|&i| (20..30).contains(&k.job[i]));
    let mut since = None;
    let mut checked = 0;
    for k in ticks.iter().filter(|k| k.t < t_throw) {
        since = if both(k) { since.or(Some(k.t)) } else { None };
        if let Some(t0) = since.filter(|t0| k.t > t0 + 0.3 + 0.02) {
            checked += 1;
            assert!(k.job.contains(&(10 + base)), "{label}: base {base} open at {:.2} s, both out since {t0:.2} s: {:?}", k.t, k.job);
        }
    }
    checked
}

/// Item 5 of the relay hand-overs job (agent-models §5.7, "The coverage table and the cutoff
/// men"): with the third baseman out on the cutoff home and the shortstop out as the relay man,
/// the pitcher is third's man in the tables worked between calls, and must be in the tables worked
/// at each once-a-second re-call too, or he leaves third at every re-call and comes back 0.3 s
/// later. Two plays frozen from main `7622093`, a runner on third and a ball to left that the left
/// fielder runs down: seed 107 play 40 (two out; the pitcher on third and back behind home three
/// times, third open at 0.95, 1.40 and 2.42 s) and seed 109 play 209 (none out; the shortstop comes
/// back to third at the re-call at 1.42 s, and the pitcher, on third from 1.27 s, went back behind
/// home there, on third again at 1.57 s and back at 1.72 s). Both balls are turned and struck
/// softer and harder in steps, the runner on second since 2026-12-27 (`third_to_second`), and
/// every ball that gives the situation is checked: whenever both men are out third is covered, and a pitcher who covers third does not go back to a job and
/// leave it again (A, B, A, B) before the throw.
#[test]
fn the_pitcher_keeps_third_while_the_third_baseman_and_shortstop_are_out() {
    let _old_if = old_if_start();
    for (name, text) in [
        ("seed 107 play 40", include_str!("fixtures/a4/107-40.json")),
        ("seed 109 play 209", include_str!("fixtures/a4/109-209.json")),
    ] {
        let text = &third_to_second(text);
        let mut kept = 0;
        for turn in [-20.0, -16.0, -12.0, -8.0, -4.0, 0.0, 4.0, 8.0] {
            for pace in [0.92, 0.96, 1.0, 1.04, 1.08, 1.12, 1.16] {
                let label = format!("{name} turned {turn}°, {pace} times as hard");
                let (out, ticks) = replay_jobs(&turned(&harder(text, pace), turn, None));
                let Some(&(t_throw, _)) = out.released.first() else {
                    continue;
                };
                let both_out = base_covered_while_out(&ticks, t_throw, &label, [4, 5], 3);
                let mut seq: Vec<(f64, u8)> = Vec::new();
                for k in ticks.iter().filter(|k| k.t < t_throw) {
                    if seq.last().is_none_or(|l| l.1 != k.job[0]) {
                        seq.push((k.t, k.job[0]));
                    }
                }
                if !seq.iter().any(|s| s.1 == 13) {
                    continue;
                }
                kept += usize::from(both_out > 50);
                for w in seq.windows(4) {
                    assert!(
                        !(w[0].1 == w[2].1 && w[1].1 == w[3].1),
                        "{label}: the pitcher flips between jobs {} and {} from {:.2} s: {seq:?}",
                        w[0].1,
                        w[1].1,
                        w[0].0
                    );
                }
            }
        }
        // Long enough for a once-a-second re-call while both are out.
        assert!(kept > 0, "{name}: no ball has the pitcher on third with both men out for 1 s");
    }
}

/// What must not change (agent-models §5.7: the judgment needs no play for any infielder, and no
/// sure call or catch in time by an outfielder). Regression guards: each passes on `445ef2c` too.
/// - Seed 2 play 117 (frozen from `445ef2c`): none out, a runner on second, a pop-up the third
///   baseman catches 51 m out: nobody goes out on a cutoff while it is up.
/// - Seed 11 play 203 (frozen from `445ef2c`): none out, a runner on third, a ball over the
///   centre fielder that first comes down at 113 m: a deep ball, and a middle infielder is out as
///   its relay man home while it is up, as before; no corner man on the cutoff home.
/// - Every ball that an outfielder catches on the fly, a runner on second and none out: second, the
///   runner's base to tag up at, and third, the base he would go to, are never open for longer
///   than it takes a teammate to know a new call (`CALL_HEARD_S`, 0.3 s, and a few ticks), from
///   the first call to the catch. The balls are the deep fly to left-centre of seed 155 play 23
///   and the sinking liner to left of seed 264 play 109, turned and struck softer and harder.
#[test]
fn a_ball_an_infielder_catches_a_deep_ball_and_a_caught_fly_keep_their_jobs() {
    let (ticks, _, by, out) = loose_jobs(include_str!("fixtures/a4/2-117.json"));
    assert!(by == 5 && first_down(&out).is_none(), "the premise: the third baseman catches it (by {by})");
    for k in &ticks {
        assert!(!k.job[..6].iter().any(|j| (20..30).contains(j)), "seed 2 play 117: a cutoff at {:.2} s: {:?}", k.t, k.job);
    }
    // Re-pinned 2026-12-11 (spin-state flight tracking): steered to 22° launch angle keeps it
    // over CF's head beyond 100 m without clearing the wall.
    let (ticks, _, by, out) = loose_jobs(&steered(include_str!("fixtures/a4/11-203.json"), 22.0));
    let (t_down, d) = first_down(&out).expect("the premise: it falls in");
    assert!(by >= 7 && d > 100.0, "the premise: over the outfielder ({d:.1} m, by {by})");
    assert!(ticks.iter().any(|k| k.t < t_down && (k.job[3] == 24 || k.job[5] == 24)), "seed 11 play 203: no relay man out while it is up");
    for k in ticks.iter().filter(|k| k.t < t_down) {
        assert!(k.job[2] != 24 && k.job[4] != 24, "seed 11 play 203: a corner man on the cutoff home at {:.2} s: {:?}", k.t, k.job);
    }
    for (name, text) in [
        ("seed 155 play 23", include_str!("fixtures/a4/155-23.json")),
        ("seed 264 play 109", include_str!("fixtures/a4/264-109.json")),
    ] {
        let mut caught = 0;
        for turn in [-6.0, -3.0, 0.0, 3.0, 6.0] {
            for pace in [0.92, 0.96, 1.0, 1.04, 1.08, 1.12] {
                let (ticks, _, by, out) = loose_jobs(&turned(&harder(text, pace), turn, None));
                if by < 7 || first_down(&out).is_some() {
                    continue;
                }
                caught += 1;
                for base in [12, 13] {
                    let mut covered = ticks[0].t;
                    for k in &ticks {
                        if k.job.contains(&base) {
                            covered = k.t;
                        }
                        assert!(
                            k.t - covered < 0.36,
                            "{name} turned {turn}°, {pace} times as hard: base {} open from {covered:.2} to {:.2} s: {:?}",
                            base - 10,
                            k.t,
                            k.job
                        );
                    }
                }
            }
        }
        assert!(caught > 0, "{name}: no outfielder catches a ball");
    }
}

/// The double cut (owner Q35 (c), agent-models §5.7): add a man, not trade one. Plays frozen
/// from main `ba40063` (the relay hand-overs note §4 and the Opus relay review P3-3), each a ball
/// that gets past the outfielders with a runner who may score:
/// - seed 23 play 83, two out, runners on first and third: a ball into left-centre first down 61 m
///   out, the left fielder picks it up 92 m out at 4.49 s. The first baseman goes out on the
///   single's cutoff home at 0.95 s; on `ba40063` he came back to first at 4.19 s as the shortstop
///   went out as the relay man, and the second baseman, on first, reached second only later;
/// - seed 97 play 119, two out, runners on first and second: a ball to left first down 74 m out,
///   fielded 102 m out. The third baseman is out on the single's cutoff home and the shortstop on
///   third; on `ba40063`, as the ball got past the left fielder (4.20 s) the shortstop went out as
///   the relay man and nobody had third for 0.3 s;
/// - seed 118 play 162 (dropped 2026-11-23): a grounder through the right side past the right
///   fielder, fielded 114 m out. Since the outfielder's dive at a ground ball weighs a glove on it
///   (agent-models §5.3), the right fielder lays out for it at 3.56 s and knocks it down: it no
///   longer gets past the outfielders, so it is no longer a case of this test. (On `ba40063` the
///   second baseman went out as the relay man at 4.11 s, back at 4.26 s, and out again at 5.29 s.)
/// - seed 36 play 158 (frozen 2026-11-24 from `ef1e83b`, `work/of-ground-dive`, in its place;
///   review P3-4): two out, a runner on first, a liner through the right side first down 21 m out
///   that the centre fielder takes over from the right fielder and fields at 6.41 s. The relay man
///   goes out at 5.86 s and the deep call does not flip back before the throw.
///
/// From the moment the relay man goes out with the ball down (the deep call) to the outfielder's
/// throw: he stays out; the first baseman is out on the cutoff home behind him; nobody else is on a cutoff; at every tick
/// second and third each have a man assigned (no 0.3 s while a teammate learns the job), the third
/// baseman on third. A first baseman out before the call stays out throughout (no trade). From the
/// call on, the spot he runs to is within `CUT_LINE_M` (5 m) of the line from home to the relay
/// man's spot and between them, and at the release he is nearer that line than at the call; on
/// 23/83, out since 0.95 s, he stands on it. (On 97/119 he leaves first at 4.20 s for the left
/// side of the mound and is still 16 m off the line at the release at 6.50 s: the owner's choice of
/// the first baseman on every ball, a long run on a ball to left.) The first two fail on `ba40063`; 36/158 was
/// not checked there.
#[test]
fn a_ball_past_the_outfielders_adds_the_relay_man_and_keeps_the_first_baseman() {
    let _old = old_of_start();
    // (Struck harder since the measured ground bounce, physics-spec §9.2: as played they no
    // longer get far enough past the outfielders for a relay. 5% on 2026-12-02; 10 to 20%
    // since the major-league fields' bounce, 2026-12-25.)
    for (label, text) in [("seed 23 play 83", include_str!("fixtures/a4/23-83.json")), ("seed 97 play 119", include_str!("fixtures/a4/97-119.json")), ("seed 36 play 158", include_str!("fixtures/a4/36-158.json"))] {
        for pace in [1.10, 1.15, 1.20] {
            check_deep_call(
                &format!("{label}, {pace} times as hard"),
                &harder(text, pace),
            );
        }
    }
}

/// The checks of [`a_ball_past_the_outfielders_adds_the_relay_man_and_keeps_the_first_baseman`]
/// on one frozen play.
fn check_deep_call(label: &str, text: &str) {
    let (out, ticks) = replay_jobs(text);
    let &(t_fielded, by) = out.secured.first().expect("the ball is fielded");
    assert!(by & 0x7f >= 7, "{label}: the premise, an outfielder fields it");
    let (t_down, _) = first_down(&out).expect("the premise: it comes down before anyone has it");
    let &(t_throw, _) = out.released.first().expect("the premise: the outfielder throws");
    assert!(t_throw > t_fielded, "{label}: the premise, the outfielder's throw is the first");
    let call = ticks.iter().position(|k| k.t > t_down && (k.job[3] == 24 || k.job[5] == 24)).unwrap_or_else(|| panic!("{label}: no relay man out with the ball down"));
    let relay = if ticks[call].job[3] == 24 { 3 } else { 5 };
    let t_call = ticks[call].t;
    let first_out = ticks.iter().find(|k| k.job[2] == 24).map(|k| k.t);
    for k in ticks.iter().filter(|k| k.t < t_throw) {
        if first_out.is_some_and(|t0| k.t >= t0) && first_out < Some(t_call) {
            assert_eq!(k.job[2], 24, "{label}: the first baseman, out on the cutoff home since {:.2} s, off it at {:.2} s: {:?}", first_out.unwrap(), k.t, k.job);
        }
        if k.t < t_call {
            continue;
        }
        assert_eq!((k.job[relay], k.job[2]), (24, 24), "{label}: at {:.2} s, the relay man (fielder {}) and the first baseman out since {t_call:.2} s: {:?}", k.t, relay + 1, k.job);
        assert!((0..6).all(|i| i == relay || i == 2 || !(20..30).contains(&k.job[i])), "{label}: another man on a cutoff at {:.2} s: {:?}", k.t, k.job);
        assert!(k.job[4] == 13 && k.job.contains(&12), "{label}: third or second without its man at {:.2} s (the call at {t_call:.2} s): {:?}", k.t, k.job);
    }
    // Distance off the line from home to `r`, and how far along it, of point `p`.
    let line = |r: bb_math::Vec3, p: bb_math::Vec3| {
        let len = r.x.hypot(r.y);
        ((p.x * r.y - p.y * r.x).abs() / len, (p.x * r.x + p.y * r.y) / len, len)
    };
    for k in ticks.iter().filter(|k| k.t >= t_call && k.t < t_throw) {
        let (off, along, len) = line(k.target[relay], k.target[2]);
        assert!(off < 5.0 && along > 0.0 && along < len, "{label}: at {:.2} s the first baseman's spot ({:.1}, {:.1}) is not between home and the relay man's spot ({:.1}, {:.1})", k.t, k.target[2].x, k.target[2].y, k.target[relay].x, k.target[relay].y);
    }
    let at = ticks.iter().rev().find(|k| k.t < t_throw).expect("a tick before the throw");
    let (off_then, _, _) = line(ticks[call].target[relay], ticks[call].pos[2]);
    let (off, along, len) = line(at.target[relay], at.pos[2]);
    assert!(off < off_then, "{label}: the first baseman no nearer the line at the release ({off:.1} m) than at the call ({off_then:.1} m)");
    if label == "seed 23 play 83" {
        assert!(off < 5.0 && along > 0.0 && along < len, "{label}: at the release the first baseman at ({:.1}, {:.1}) is not between home and the relay man's spot: {off:.1} m off the line, {along:.1} m along", at.pos[2].x, at.pos[2].y);
    }
}

/// Opus and Codex double-cut reviews P2-1, seed 17 play 103 (frozen from `ba40063`): a ball past
/// the centre fielder with a runner on first and none out; the first baseman is out on the double
/// cut behind the relay man, and the centre fielder throws to second, a throw that goes by them
/// both. A first baseman whose cutoff is passed goes back to his bag at once, first being empty:
/// from the release until the ball is taken at second he covers first, and he is nearer first
/// when it is taken than at the release. (Before the fix he stood with no job until the catch,
/// 2.1 s, and the throw back to first waited for him.)
/// (Since 2026-12-01 that play goes another way: with the fielders' jump at contact leaning on
/// the bat's evidence alone (Q84), the shortstop knocks the grounder down 56 m out; turned
/// toward left it still goes past the centre fielder, but he throws to the relay man for third,
/// the runner from first going there. The premise is now seed 13 play 224 (runners first and
/// third, one out, a fly to centre) turned 3° toward first: the second baseman is the relay
/// man home, the first baseman behind him on the double cut, and the centre fielder throws to
/// second. Main `6206f6f` sent him back to first there too.)
/// (Since the batter-runner's turn at first, 2026-12-01: at 3° the batter-runner is on his
/// turn when the centre fielder throws, and the throw goes to the shortstop cutting for third,
/// where the runner from first is going; turned 4° the premise holds again, as at 2°.)
/// (Since runners round a base on a curve, 2026-12-02: on that play at any turn from −10° to
/// 12° the throw goes to the cutoff for third. The premise is now seed 23 play 94 as played: a
/// runner on second, none out, a fly to right; the first baseman is behind the relay man home
/// and the right fielder throws to second for the batter-runner, past them both.)
#[test]
fn a_throw_that_goes_by_the_double_cut_sends_the_first_baseman_back_to_first() {
    let _old = old_of_start();
    // Turned and struck softer and harder since 2026-12-25 (#147), and every ball with the
    // premise is checked: with one ball, each change of the outfielders' reads moved it.
    let text = include_str!("fixtures/a4/23-94.json");
    let turns = [-8.0, -6.0, -4.0, -2.0, 0.0, 2.0];
    let passed = varied(text, turns, [0.96, 1.0, 1.04, 1.08])
        .filter(|(how, text)| double_cut_passed(how, text))
        .count();
    assert!(
        passed >= 3,
        "a throw to second goes by the double cut on only {passed} balls"
    );
}

/// The play's premise (an outfielder's throw to second past the first baseman out on the
/// double cut, a middle infielder the relay man ahead of him, nobody on first), false without it,
/// and the check: from the release until the catch he is on his way back to first, or first is
/// left to a middle infielder who is nearer to it (one man to a bag, #163).
fn double_cut_passed(label: &str, text: &str) -> bool {
    let (out, ticks) = replay_jobs(text);
    let Some(&(t_throw, by)) = out.released.first() else {
        return false;
    };
    let before = ticks.iter().rev().find(|k| k.t < t_throw);
    let job = before.expect("a tick before the release").job;
    if by & 0x7f < 7 || job[2] != 24 || job.contains(&11) || (job[3] != 24 && job[5] != 24) {
        return false;
    }
    let Some((t_caught, at)) = out.facts.iter().find_map(|f| match *f {
        Input::GloveSecured { t, x, y, .. } if t > t_throw => Some((t, Vec3::new(x, y, 0.0))),
        _ => None,
    }) else {
        return false;
    };
    if (at - bb_game::play::base_pos(2)).norm() >= 5.0 {
        return false;
    }
    let first = bb_game::play::base_pos(1);
    let flight: Vec<_> = ticks.iter().filter(|k| k.t >= t_throw && k.t < t_caught).collect();
    assert!(flight.len() > 10, "{label}: a throw in the air ({} ticks)", flight.len());
    let far = |k: &bb_game::live::job_trace::Tick, i: usize| (k.pos[i] - first).norm();
    for k in &flight {
        let nearer = [3, 5].iter().any(|&i| k.job[i] == 11 && far(k, i) < far(k, 2));
        assert!(
            k.job[2] == 11 || nearer,
            "{label}: at {:.2} s, the throw to second in the air since {t_throw:.2} s, nobody is on his way to first, or a man who is farther from it: {:?}",
            k.t,
            k.job
        );
    }
    if flight.iter().any(|k| k.job[2] != 11) {
        return true;
    }
    let (d0, d1) = ((flight[0].pos[2] - first).norm(), (flight[flight.len() - 1].pos[2] - first).norm());
    assert!(d1 < d0, "{label}: the first baseman {d0:.1} m from first at the release and {d1:.1} m when the ball is taken at second");
    true
}

/// The double cut in real games (agent-models §5.7; owner Q35 (c): "the third baseman stays at
/// third, the other middle infielder covers second"). Seeds 0–13 (0–7 until 2026-12-05, when
/// fewer dropped throws left seven double cuts there; 0–9 until 2026-12-22, when runners braking
/// or sliding into second and third (#119) left seven), every play: at every tick at
/// which the first baseman and a middle infielder are both out on the cutoff home with the ball
/// down (the double cut), the third baseman covers third, the other middle infielder second, the
/// catcher home, and no other infielder is on a cutoff. Third is never left open by it.
#[test]
fn in_real_games_the_double_cut_keeps_third_second_and_home_covered() {
    let mut plays = 0;
    for seed in 0..14 {
        let mut g = Game::new(seed, false);
        bb_game::live::job_trace::take();
        bb_game::live::job_trace::ON.with(|x| x.set(true));
        while let Some(step) = g.step_pitch() {
            let ticks = bb_game::live::job_trace::take();
            let down = step.facts.iter().find_map(|f| match *f {
                Input::BallTouched { t, what: bb_rules::Touch::Ground { .. } | bb_rules::Touch::Wall { .. } } => Some(Some(t)),
                Input::GloveSecured { .. } => Some(None),
                _ => None,
            });
            let Some(Some(t_down)) = down else { continue };
            let mut on = false;
            for k in ticks.iter().filter(|k| k.t > t_down && k.job[2] == 24) {
                let Some(relay) = [3, 5].into_iter().find(|&i| k.job[i] == 24) else { continue };
                on = true;
                assert!(k.job[4] == 13 && k.job[8 - relay] == 12 && k.job[1] == 14, "seed {seed} play {}: the double cut at {:.2} s without third, second or home covered: {:?}", step.play, k.t, k.job);
                assert!([0, 4, 8 - relay].iter().all(|&i| !(20..30).contains(&k.job[i])), "seed {seed} play {}: a third man on a cutoff at {:.2} s: {:?}", step.play, k.t, k.job);
            }
            plays += on as u32;
        }
        bb_game::live::job_trace::ON.with(|x| x.set(false));
    }
    assert!(plays >= 8, "the premise: double cuts in fourteen games ({plays})");
}


/// The last ball toward fielder `pos` (1 the pitcher … 9 right field) that he gets to, as the
/// ball is turned from `yes` degrees (he gets to it) to `no` (he does not), and his dive at it:
/// when he left his feet, and when the ball comes down first. `None` where the premise fails.
/// He gets to a ball that he dives for, or takes on his feet (`in_air`: before it comes down).
fn dive_at_the_edge(text: &str, pos: u16, yes: f64, no: f64, in_air: bool) -> Option<(Option<f64>, f64)> {
    let at = |turn: f64| {
        let (out, _, _) = replay(&turned(text, turn, None));
        let down = out.path.first_bounce().map_or(f64::INFINITY, |b| b.0);
        let dive = out.dives.iter().find(|d| d.1 & 0x7f == pos).map(|d| d.0);
        let taken = out
            .secured
            .first()
            .is_some_and(|s| s.1 & 0x7f == pos && (!in_air || s.0 < down));
        (dive.is_some() || taken).then_some((dive, down))
    };
    let mut last = at(yes)?;
    if at(no).is_some() {
        return None;
    }
    let (mut yes, mut no) = (yes, no);
    while (yes - no).abs() > 0.02 {
        let mid = 0.5 * (yes + no);
        match at(mid) {
            Some(got) => (yes, last) = (mid, got),
            None => no = mid,
        }
    }
    Some(last)
}

/// Second ground-dive review (2026-11-24) P2-1: at the edge of what he can reach, an infielder
/// lays out for a pop-up while it is still in the air. (The short-hop rule had once taken such
/// balls for ground balls, and they dropped.) Pop-ups toward the third baseman of several heights
/// and speeds, each turned until he only just gets to it; the saved contact gives the situation
/// and the spin.
#[test]
fn an_infielder_lays_out_for_a_catchable_pop_up() {
    let contact = include_str!("fixtures/a4/106-191.json");
    let (mut balls, mut dives) = (0, 0);
    for la in [48.0, 52.0, 56.0, 60.0] {
        for k in [0.88, 0.96, 1.04] {
            let ball = harder(&steered(contact, la), k);
            let Some((dive, down)) = dive_at_the_edge(&ball, 5, 14.0, -14.0, true) else {
                continue;
            };
            balls += 1;
            let Some(t) = dive else { continue };
            dives += 1;
            assert!(t < down, "{la}° up, {k} times as hard: dove at {t:.2} s, after it came down at {down:.2} s");
        }
    }
    println!("{dives} dives at {balls} pop-ups");
    assert!(balls >= 8, "the premise: pop-ups at the edge of his reach ({balls})");
    assert!(3 * dives >= balls, "he stayed on his feet: {dives} dives at {balls} pop-ups");
}

/// P2-2 of the same review: at the edge of what he can reach, the pitcher lays out for a chopper
/// up the middle. (The plan's dive point had once jumped to one seconds later, and he stayed up.)
/// Choppers of several angles and speeds, each turned from a step to his first-base side (straight
/// at him the first hop can go over his head) toward first until he only just gets to it; often he
/// still takes it on his feet.
#[test]
fn the_pitcher_lays_out_at_a_chopper_up_the_middle() {
    let contact = include_str!("fixtures/a4/290-242.json");
    let (mut balls, mut dives) = (0, 0);
    for la in [-30.0, -40.0, -50.0, -60.0] {
        for k in [0.6, 0.7, 0.8] {
            let ball = harder(&steered(contact, la), k);
            if let Some((dive, _)) = dive_at_the_edge(&ball, 1, -17.0, 12.0, false) {
                balls += 1;
                dives += dive.is_some() as u32;
            }
        }
    }
    println!("{dives} dives at {balls} choppers");
    assert!(balls >= 8, "the premise: choppers at the edge of his reach ({balls})");
    assert!(4 * dives >= balls, "he stayed on his feet: {dives} dives at {balls} choppers");
}
