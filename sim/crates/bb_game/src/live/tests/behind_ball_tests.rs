//! A middle infielder with no base to cover goes with the play (agent-models §5.7, "Behind the
//! ball"; #160, #698; docs/calibration/2026-12-26-behind-the-ball.md).
use super::*;

const PITCHER: usize = 0;
const FIRST: usize = 2;
const SECOND: usize = 3;
const SHORT: usize = 5;

fn flat(p: Vec3) -> Vec3 {
    Vec3::new(p.x, p.y, 0.0)
}

/// Where `at` is from `from` for a ball that goes the way `u`: how far past, and how far aside.
fn past_and_aside(at: Vec3, from: Vec3, u: Vec3) -> (f64, f64) {
    let d = flat(at - from);
    let past = d.dot(u);
    (past, (d - u * past).norm())
}

/// A ground ball off the bat straight at fielder `to` at `pace` m/s, half a second on. He is known
/// to go for it and `cover` to cover second; middle infielder `free` has read it and has no job.
fn grounder<T>(to: usize, pace: f64, cover: usize, free: usize, then: impl Fn(&mut Sim) -> T) -> T {
    let fx = fixture(&[]);
    let mut inp = input(&fx, vec![]);
    let mut st = fx.st.clone();
    let at = flat(new_sim(&inp, &mut st).f[to].pos).normalized();
    inp.ball = BallState {
        r: Vec3::new(0.0, 0.5, 0.5),
        v: at * pace + Vec3::new(0.0, 0.0, 0.5),
        w: Vec3::ZERO,
    };
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    for f in sim.f.iter_mut() {
        f.err = [0.0; 4];
    }
    sim.t = inp.t_contact + 0.5;
    sim.first_read_alone(free);
    sim.ball_since = sim.t - CALL_HEARD_S - DT;
    known_doing(&mut sim, to, Role::Chase);
    known_doing(&mut sim, cover, Role::Cover(2));
    go_idle(&mut sim.f[free]);
    then(&mut sim)
}

#[test]
fn he_goes_behind_the_man_who_fields_a_ground_ball() {
    // The first baseman's ball, and the shortstop's friend at third.
    for (to, cover, free) in [(FIRST, SHORT, SECOND), (4, SECOND, SHORT)] {
        for pace in [22.0, 27.0, 32.0] {
            grounder(to, pace, cover, free, |sim| {
                sim.back_up_the_ball();
                let (him, man) = (&sim.f[free], flat(sim.f[to].pos));
                assert_eq!(him.role, Role::Backup, "{pace} m/s to {to}");
                let (past, aside) = past_and_aside(him.target, man, man.normalized());
                // The man comes in for it, so the spot may be nearer his start than 5 m.
                assert!(past > 1.0, "{pace} m/s to {to}: {past:.1} m behind him");
                assert!(aside < 1.0, "{pace} m/s to {to}: {aside:.1} m off the line");
                assert!(him.target.norm() <= INFIELD_R + PEEL_BACKUP_M);
                assert_eq!(sim.f[cover].target, base_pos(2), "the other is on second");
            });
        }
    }
}

#[test]
fn behind_the_pitchers_ball_he_keeps_out_of_the_way_of_the_throw_to_second() {
    for (cover, free) in [(SHORT, SECOND), (SECOND, SHORT)] {
        grounder(PITCHER, 24.0, cover, free, |sim| {
            sim.back_up_the_ball();
            let him = &sim.f[free];
            assert_eq!(him.role, Role::Backup);
            assert!(
                him.target.norm() > base_pos(2).norm() + 4.9,
                "{:?}",
                him.target
            );
        });
    }
}

/// He takes only a job nobody gave him: a man on a base, a relay man or a man on the ball stays
/// what he is, and so does everybody else.
#[test]
fn a_man_with_a_job_keeps_it() {
    for job in [Role::Cover(1), Role::Cover(2), Role::Relay(4), Role::Chase] {
        grounder(FIRST, 27.0, SHORT, SECOND, |sim| {
            known_doing(sim, SECOND, job);
            let before: Vec<_> = sim.f.iter().map(|f| (f.role, f.target)).collect();
            sim.back_up_the_ball();
            let after: Vec<_> = sim.f.iter().map(|f| (f.role, f.target)).collect();
            assert_eq!(before, after, "{job:?}");
        });
    }
}

/// Once somebody has the ball he is not needed there, and he pulls up without hurry.
#[test]
fn he_pulls_up_when_the_ball_is_fielded() {
    grounder(FIRST, 27.0, SHORT, SECOND, |sim| {
        sim.back_up_the_ball();
        assert_ne!(sim.time_in_hand(SECOND), Some(f64::INFINITY), "still loose");
        sim.ball = Ball::Held { by: FIRST };
        assert_eq!(sim.time_in_hand(SECOND), Some(f64::INFINITY));
        let spot = sim.f[SECOND].target;
        sim.back_up_the_ball();
        assert_eq!(
            sim.f[SECOND].target, spot,
            "no new spot for a ball in a glove"
        );
    });
}

#[test]
fn near_a_pop_up_he_leaves_the_man_under_it_room() {
    let from = Vec3::new(-10.0, 43.0, 0.0);
    for land in [
        Vec3::new(20.0, 30.0, 0.0),
        Vec3::new(-25.0, 30.0, 0.0),
        Vec3::new(3.0, 18.0, 0.0),
        Vec3::new(0.0, 5.0, 0.0),
        Vec3::new(30.0, 10.0, 0.0),
        from,
    ] {
        let spot = Sim::near_pop_up(from, land);
        assert!(
            spot.norm() > BASE_L - 1e-6,
            "{land:?}: {spot:?} inside the bases"
        );
        let room = (spot - land).norm();
        assert!(
            room > PEEL_BACKUP_M - 1e-6 || spot == from,
            "{land:?}: {room:.1} m"
        );
        assert!(
            room <= (from - land).norm() + 1e-9,
            "{land:?}: he goes away from it"
        );
    }
}

#[test]
fn on_a_ball_to_the_outfield_he_leaves_the_throw_to_second_free() {
    for at in [
        Vec3::new(-40.0, 70.0, 0.0),
        Vec3::new(0.0, 95.0, 0.0),
        Vec3::new(45.0, 65.0, 0.0),
    ] {
        let line = (at - base_pos(2)).normalized();
        for from in [Vec3::new(-10.0, 43.0, 0.0), Vec3::new(10.0, 43.0, 0.0)] {
            let spot = Sim::toward_outfield(from, at);
            let (out, aside) = past_and_aside(spot, base_pos(2), line);
            assert!(out > 0.0, "{at:?}: {spot:?} is not out toward the ball");
            assert!(
                (aside - 3.0).abs() < 1e-6,
                "{at:?}: {aside:.2} m from the throw"
            );
        }
    }
}

/// In games: on ground balls that an infielder fields, the second baseman and the shortstop have a
/// job when he has the ball; and on those to the first baseman the second baseman, if he covers no
/// base, is behind him near the ball's line.
#[test]
fn in_games_the_middle_infielders_are_not_left_standing() {
    let (mut men, mut idle, mut behind, mut to_first) = (0, 0, 0, 0);
    let mut seed = 0;
    while to_first < 15 {
        assert!(
            seed < 40,
            "{to_first} balls to the first baseman in 40 games"
        );
        let mut g = crate::game::Game::new(seed, false);
        seed += 1;
        job_trace::ON.set(true);
        loop {
            job_trace::take();
            let Some(step) = g.step_pitch() else { break };
            let ticks = job_trace::take();
            let Some(path) = step.batted.as_ref() else {
                continue;
            };
            let Some((t, by)) = step.facts.iter().find_map(|f| match *f {
                Input::GloveSecured { t, fielder, .. } => Some((t, (fielder & 0x7f) as usize - 1)),
                _ => None,
            }) else {
                continue;
            };
            let down = path.first_bounce().filter(|b| b.0 < t);
            let near = down.is_some_and(|(_, x, y)| m::hypot(x, y) < INFIELD_BREAK_R);
            let Some(w) = ticks.iter().take_while(|w| w.t < t).last() else {
                continue;
            };
            if !near || by > 5 || flat(w.pos[by]).norm() > INFIELD_BREAK_R {
                continue;
            }
            for i in [SECOND, SHORT] {
                men += 1;
                idle += i32::from(w.job[i] == 0);
            }
            if by == FIRST && w.job[SECOND] == 30 {
                to_first += 1;
                let (_, v) = path.at(t);
                let u = flat(v).normalized();
                let (past, aside) = past_and_aside(w.target[SECOND], w.pos[FIRST], u);
                behind += i32::from(past > 2.0 && aside < 2.0);
            }
        }
        job_trace::ON.set(false);
    }
    assert!(
        idle * 20 <= men,
        "{idle} of {men} middle infielders stood with no job"
    );
    assert!(
        behind * 5 >= to_first * 4,
        "{behind} of {to_first} behind the first baseman"
    );
}
