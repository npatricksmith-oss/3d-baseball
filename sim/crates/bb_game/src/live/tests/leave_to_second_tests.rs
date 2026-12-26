//! The first baseman leaves a ground ball that the second baseman can field in time, and goes to
//! first (agent-models §5.7, `second_baseman_has_it`; #152, saved play 3647/19).
use super::*;

const FIRST: usize = 2;
const SECOND: usize = 3;

/// A ground ball off the bat at `pace` m/s that passes `share` of the way from the second
/// baseman (0) to the first baseman (1), at the first baseman's first look, which has no error.
/// `then` sees the play before he decides.
fn grounder<T>(share: f64, pace: f64, then: impl Fn(&mut Sim) -> T) -> T {
    let fx = fixture(&[]);
    let runner = RunnerIn {
        id: fx.st.batter,
        base: 0,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    let mut inp = input(&fx, vec![runner]);
    let mut st = fx.st.clone();
    let through = {
        let sim = new_sim(&inp, &mut st);
        sim.f[SECOND].pos + (sim.f[FIRST].pos - sim.f[SECOND].pos) * share
    };
    let dir = Vec3::new(through.x, through.y, 0.0).normalized();
    inp.ball = BallState {
        r: Vec3::new(0.0, 0.5, 0.5),
        v: Vec3::new(dir.x * pace, dir.y * pace, 0.5),
        w: Vec3::ZERO,
    };
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    for f in sim.f.iter_mut() {
        f.err = [0.0; 4];
    }
    sim.t = inp.t_contact + 0.3;
    then(&mut sim)
}

/// What he does at his first look: his job.
fn his_job(sim: &mut Sim) -> Role {
    sim.first_read_alone(FIRST);
    sim.f[FIRST].role
}

/// The second baseman is known to be doing `job` on this ball.
fn second_baseman_on(sim: &mut Sim, job: Role) {
    sim.ball_since = sim.t - CALL_HEARD_S - DT;
    known_doing(sim, SECOND, job);
}

/// Balls into the hole that both men get to, (share, pace): the second baseman in time to throw
/// the batter out.
const BETWEEN: [(f64, f64); 5] = [
    (0.3, 22.0),
    (0.4, 22.0),
    (0.5, 22.0),
    (0.5, 24.0),
    (0.6, 24.0),
];

#[test]
fn he_leaves_the_second_basemans_ball_and_goes_to_first() {
    for (share, pace) in BETWEEN {
        let job = grounder(share, pace, his_job);
        assert_eq!(job, Role::Cover(1), "{pace} m/s, {share} of the way over");
    }
}

#[test]
fn he_goes_for_it_when_the_second_baseman_is_busy_or_has_left_it() {
    for (share, pace) in BETWEEN {
        for job in [Role::Relay(4), Role::Cover(1), Role::Idle] {
            let his = grounder(share, pace, |sim| {
                second_baseman_on(sim, job);
                his_job(sim)
            });
            assert_eq!(
                his,
                Role::Chase,
                "{pace} m/s, {share} over, second baseman {job:?}"
            );
        }
        // Covering second he is still free to take it.
        let his = grounder(share, pace, |sim| {
            second_baseman_on(sim, Role::Cover(2));
            sim.f[SECOND].shown.last_mut().unwrap().at = sim.ball_since - DT;
            his_job(sim)
        });
        assert_eq!(his, Role::Cover(1), "{pace} m/s, {share} over");
    }
}

#[test]
fn he_goes_for_it_when_the_throw_from_second_would_be_late() {
    for (share, pace) in BETWEEN {
        let job = grounder(share, pace, |sim| {
            sim.r[0].s = 15.0;
            sim.r[0].v = TYPICAL_RUNNER_SPEED;
            his_job(sim)
        });
        assert_eq!(
            job,
            Role::Chase,
            "{pace} m/s, {share} over, the batter past halfway"
        );
    }
    // A slow ball between them: by the time the second baseman has it, it is late.
    assert_eq!(grounder(0.4, 18.0, his_job), Role::Chase);
}

#[test]
fn he_fields_a_ball_hit_to_him() {
    for pace in [22.0, 24.0, 27.0, 32.0] {
        for share in [0.8, 0.9, 1.0] {
            assert_eq!(
                grounder(share, pace, his_job),
                Role::Chase,
                "{pace} m/s, {share} over"
            );
        }
    }
    // Also when the second baseman stands right behind him. The ball is hard, so that he does not
    // come in for it: he meets one at 32 m/s 3.3 m in front of his spot, this one 2.7 m.
    let job = grounder(1.0, 34.0, |sim| {
        sim.f[SECOND].pos = sim.f[FIRST].pos + Vec3::new(0.0, 2.0, 0.0);
        his_job(sim)
    });
    assert_eq!(job, Role::Chase, "a ball a step from him is his");
}
