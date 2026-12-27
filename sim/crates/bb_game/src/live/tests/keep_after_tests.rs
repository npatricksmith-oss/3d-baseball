//! An infielder keeps after a ball he might get (agent-models §5.3; owner, 2026-12-22, #158).
use super::*;

const SECOND: usize = 3;

/// A second baseman at his spot and a hard grounder to his left that goes by `short` metres
/// past his glove at full stretch, on play `play` (its own reads and glove draws). Found by
/// sliding the ball sideways until its true path goes by at that distance.
fn past_second(play: u32, short: f64) -> Sim<'static> {
    past_second_with(play, short, &[])
}

/// [`past_second`] with these runners on (id, base).
fn past_second_with(play: u32, short: f64, on: &[(AgentId, u8)]) -> Sim<'static> {
    let fx: &'static Fixture = Box::leak(Box::new(fixture(on)));
    let batter = (fx.st.batter, 0);
    let runners = std::iter::once(&batter).chain(on).map(|&(id, base)| {
        let (speed, tau_s) = (8.2, bb_agents::running::LEAGUE_TAU_S);
        RunnerIn {
            id,
            base,
            speed,
            tau_s,
        }
    });
    let mut inp = input(fx, runners.collect());
    inp.fattrs = core::array::from_fn(FielderAttrs::average);
    inp.play = play;
    let inp: &'static LiveInput<'static> = Box::leak(Box::new(inp));
    let st: &'static mut RulesState = Box::leak(Box::new(fx.st.clone()));
    let mut sim = new_sim(inp, st);
    let at = Vec3::new(8.0, 43.0, 0.0);
    // Nobody else is near the ball.
    for i in [0, 2, 4, 5] {
        sim.f[i].pos = Vec3::new(-25.0, 25.0, 0.0);
    }
    sim.f[SECOND].pos = at;
    let (mut lo, mut hi) = (1.0, 20.0);
    for _ in 0..30 {
        let x = 0.5 * (lo + hi);
        loose_ball(
            &mut sim,
            1.5,
            Vec3::new(at.x + x, 22.0, 0.04),
            Vec3::new(0.0, 26.0, 0.0),
        );
        let Ball::Free { path, .. } = &sim.ball else {
            unreachable!()
        };
        if sim
            .pass_by(SECOND, path)
            .expect("the ball goes through the infield")
            .short
            < short
        {
            lo = x;
        } else {
            hi = x;
        }
    }
    sim
}

/// His own decision on it, then a second and a half of play.
fn play_it(sim: &mut Sim) -> bool {
    sim.read(SECOND);
    let d = sim.decide(SECOND);
    let went = d == Decision::Go;
    sim.apply(SECOND, d);
    for _ in 0..90 {
        sim.replan_chasers();
        sim.end_long_shots();
        world_tick(sim);
    }
    went
}

/// Of 30 plays, those on which he went for it at his first read, dove, and got the ball.
fn tally(short: f64) -> (u32, u32, u32) {
    let mut n = (0, 0, 0);
    for play in 0..30 {
        let mut sim = past_second(play, short);
        n.0 += play_it(&mut sim) as u32;
        n.1 += !sim.out.dives.is_empty() as u32;
        n.2 += secured_at(&sim).is_some() as u32;
    }
    n
}

#[test]
fn an_infielder_lays_out_for_a_ball_just_past_his_glove() {
    let (went, dove, got) = tally(0.3);
    eprintln!("0.3 m past: went {went}, dove {dove}, got it {got} of 30");
    assert!(went >= 20 && dove >= 20, "went {went}, dove {dove}");
    assert_eq!(got, 0, "the ball passes out of his reach");
    NO_KEEP_AFTER.with(|c| c.set(true));
    let (_, before, _) = tally(0.3);
    NO_KEEP_AFTER.with(|c| c.set(false));
    assert!(
        before <= dove / 2,
        "without the rule he dove {before} times, with it {dove}"
    );
}

#[test]
fn he_sometimes_gets_a_ball_at_the_end_of_his_reach() {
    // Just inside his dive, but too far for his feet (nearer than this he sometimes stays up).
    let (_, dove, got) = tally(-0.1);
    eprintln!("0.1 m inside: dove {dove}, got it {got} of 30");
    assert!(dove >= 20, "dove {dove}");
    assert!(
        got >= 1 && got < dove,
        "got {got} of {dove}: a chance, not a sure thing"
    );
}

#[test]
fn he_does_not_dive_for_a_hopeless_ball() {
    let (_, dove, _) = tally(5.0);
    assert_eq!(dove, 0);
}

#[test]
fn he_leaves_it_to_an_infielder_who_has_it() {
    let mut left = 0;
    for play in 0..30 {
        let mut sim = past_second(play, 0.3);
        sim.read(SECOND);
        if sim.long_shot(SECOND).is_none() {
            continue;
        }
        // The first baseman stands in the ball's way.
        let pass = sim.long_shot(SECOND).expect("just checked").at;
        sim.f[2].pos = Vec3::new(pass.x, pass.y, 0.0);
        assert!(
            sim.long_shot(SECOND).is_none(),
            "play {play}: he keeps after the first baseman's ball"
        );
        left += 1;
    }
    assert!(left > 0, "no play had him keeping after it");
}

/// Codex review of PR 585: with a force at second he weighs his partner's chance by what he can
/// see of him. When the partner himself knew that he must dive changes nothing for him.
#[test]
fn his_partners_private_dive_clock_does_not_change_his_choice() {
    const SHORT: usize = 5;
    let (mut goes, mut leaves) = (0, 0);
    for play in 0..30 {
        let mut sim = past_second_with(play, 0.3, &[(7, 1)]);
        assert!(sim.force_pending_at_second());
        sim.read(SECOND);
        let belief = sim.f[SECOND].belief.clone().expect("he has read it");
        let pass = sim.pass_by(SECOND, &belief).expect("it goes by him");
        // With less than the lunge's time to go, how long a man has known counts: he is near
        // the ball's line, just short of it, and his partner about as near on the other side.
        sim.t = pass.t - 0.6 * DIVE_LUNGE_S;
        for mine in 10..=40 {
            sim.f[SECOND].pos = Vec3::new(pass.at.x - 0.1 * f64::from(mine), pass.at.y, 0.0);
            for his in 10..=40 {
                sim.f[SHORT].pos = Vec3::new(pass.at.x + 0.1 * f64::from(his), pass.at.y, 0.0);
                let goes_if = |sim: &mut Sim, since: f64| {
                    sim.f[SHORT].must_dive_since = since;
                    sim.long_shot(SECOND).is_some()
                };
                let fresh = goes_if(&mut sim, f64::INFINITY);
                let long_known = goes_if(&mut sim, f64::NEG_INFINITY);
                assert_eq!(fresh, long_known, "play {play}, at {mine} and {his} dm");
                goes += u32::from(fresh);
                leaves += u32::from(!fresh);
            }
        }
    }
    eprintln!("goes {goes}, leaves {leaves}");
    assert!(goes > 0 && leaves > 0, "goes {goes}, leaves {leaves}");
}

/// A hard grounder through either side. Vary the gap to find the reads that put it
/// just beyond dive range and those that put it well beyond even a running chance.
#[test]
fn a_middle_infielder_stays_on_a_close_grounder_until_the_hop() {
    for (i, side) in [(SECOND, 1.0), (5, -1.0)] {
        for force in [false, true] {
            let fx = fixture(if force { &[(7, 1)] } else { &[] });
            let runner = |id, base| RunnerIn {
                id,
                base,
                speed: 8.2,
                tau_s: bb_agents::running::LEAGUE_TAU_S,
            };
            let mut runners = vec![runner(fx.st.batter, 0)];
            if force {
                runners.push(runner(7, 1));
            }
            let mut inp = input(&fx, runners);
            inp.ball.v = Vec3::new(10.0 * side, 39.0, 2.0);
            let mut st = fx.st.clone();
            let mut sim = new_sim(&inp, &mut st);
            sim.t = inp.t_contact + 0.45;
            assert!(sim.ball_still_up());
            assert_eq!(sim.force_pending_at_second(), force);
            for f in &mut sim.f {
                f.pos = Vec3::new(-25.0 * side, 25.0, 0.0);
            }
            let (mut close, mut far) = (0, 0);
            for step in 0..100 {
                let fd = &mut sim.f[i];
                fd.pos = Vec3::new(side * f64::from(step) / 10.0, 45.0, 0.0);
                fd.vel = Vec3::new(side * 2.5, 0.0, 0.0);
                fd.role = Role::Chase;
                fd.read_at = f64::NEG_INFINITY;
                sim.read(i);
                let pred = sim.f[i].belief.as_ref().unwrap();
                let Some(pass) = sim.pass_by(i, pred) else {
                    continue;
                };
                let miss = pass.short / (pass.t - sim.t);
                if (1.3..2.0).contains(&miss) {
                    close += 1;
                    sim.set_chase(i);
                    assert_eq!(sim.f[i].after.is_some(), !force);
                    if !force {
                        assert_eq!(sim.f[i].target, pass.at);
                        assert_eq!(sim.decide(i), Decision::Go);
                        assert!(!sim.commits_to_dive(i));
                        sim.f[i].role = Role::Idle;
                        assert!(sim.long_shot(i).is_none());
                    }
                } else if miss > 3.0 {
                    far += 1;
                    assert!(sim.long_shot(i).is_none());
                }
            }
            assert!(
                close > 0 && far > 0,
                "fielder {i}: {close} close, {far} far"
            );
        }
    }
}
