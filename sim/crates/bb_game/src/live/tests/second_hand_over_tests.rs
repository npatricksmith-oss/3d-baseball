//! The two middle infielders hand second over when a teammate has the ball (agent-models §5.7,
//! #769; docs/second-base.md).
use super::*;
use bb_observe::Hand;

const B2: usize = 3;
const SS: usize = 5;
const ON_FIRST: AgentId = 7;
const SECOND: u8 = 12;

/// One ground ball near the mound that the pitcher fielded while a middle infielder was going
/// for it and his partner was on his way to second.
struct HandOver {
    /// The man who went for the ball, and his jobs from the catch on, by tick.
    near: usize,
    ticks: Vec<job_trace::Tick>,
    caught: f64,
    reaction: f64,
    /// The base of the first throw.
    threw_to: Option<u8>,
    forced: bool,
}

/// Balls hit near the mound at these speeds with a runner this fast on first: the plays as
/// [`HandOver`] describes, and how many balls the pitcher never had.
fn near_the_mound(mph: &[f64], runner: f64) -> (Vec<HandOver>, usize) {
    let fx = fixture(&[(ON_FIRST, 1)]);
    let man = |id, base, speed| RunnerIn { id, base, speed, tau_s: RUNNER_TAU };
    let men = vec![man(fx.st.batter, 0, TYPICAL_RUNNER_SPEED), man(ON_FIRST, 1, runner)];
    let (mut plays, mut by_him) = (Vec::new(), 0);
    job_trace::ON.set(true);
    let mut play = 0;
    for bats in [Hand::Right, Hand::Left] {
        for &mph in mph {
            for side in [-0.12, -0.08, -0.04, 0.0, 0.04, 0.08, 0.12] {
                play += 1;
                let v = Vec3::new(side, 1.0, -0.1).normalized() * (mph * MPH);
                let inp = LiveInput {
                    ball: BallState { r: Vec3::new(0.0, 0.5, 0.8), v, w: Vec3::ZERO },
                    play,
                    bats,
                    ..input(&fx, men.clone())
                };
                job_trace::take();
                let mut st = fx.st.clone();
                let out = simulate_live(&inp, &mut st);
                let ticks = job_trace::take();
                let Some(&(caught, _)) = out.secured.first().filter(|s| s.1 == inp.fielders[0]) else {
                    by_him += 1;
                    continue;
                };
                let Some(at) = ticks.iter().rfind(|k| k.t < caught) else { continue };
                let Some(near) = [B2, SS].into_iter().find(|&i| at.job[i] == 1 && at.job[8 - i] == SECOND) else { continue };
                plays.push(HandOver {
                    near,
                    caught,
                    reaction: inp.fattrs[near].reaction,
                    threw_to: ticks.iter().find_map(|k| k.throw.map(|x| x.0)),
                    forced: out.events.iter().any(|e| matches!(e, Event::RunnerOut { runner, kind: OutKind::Force, base: 2, .. } if *runner == ON_FIRST)),
                    ticks: ticks.into_iter().filter(|k| k.t >= caught).collect(),
                });
            }
        }
    }
    job_trace::ON.set(false);
    (plays, by_him)
}

/// How far each of the two is from second at a tick.
fn gap(k: &job_trace::Tick, i: usize) -> f64 {
    (k.pos[i] - base_pos(2)).norm()
}

/// The man who went for the ball keeps going until he has had time to see it in the pitcher's
/// glove. Then he takes second if he is the nearer man, and his partner leaves it to him only
/// after that, so one of them is always on his way.
#[test]
fn the_man_who_went_for_the_ball_takes_second_when_he_is_nearer() {
    let (plays, by_him) = near_the_mound(&[45.0, 60.0, 75.0, 90.0], TYPICAL_RUNNER_SPEED);
    assert!(by_him > 0, "every ball was the pitcher's");
    let (mut took, mut left) = (0, 0);
    for p in &plays {
        let far = 8 - p.near;
        let held: Vec<_> = p.ticks.iter().take_while(|k| k.holder == Some(0)).collect();
        for k in &held {
            assert!([p.near, far].iter().any(|&i| k.job[i] == SECOND), "nobody is going to second at {:.2}", k.t);
            if k.t < p.caught + p.reaction - DT {
                assert_ne!(k.job[p.near], SECOND, "he cannot know yet that the pitcher has it");
            }
        }
        let Some(seen) = held.iter().find(|k| k.t >= p.caught + p.reaction + 2.0 * DT) else { continue };
        let nearer = gap(seen, far) - gap(seen, p.near);
        if nearer > 3.0 {
            took += 1;
            assert_eq!(seen.job[p.near], SECOND, "{nearer:.1} m nearer and he does not take it");
        } else if nearer < -3.0 {
            left += 1;
            assert_ne!(seen.job[p.near], SECOND, "{nearer:.1} m farther and he takes it");
        }
    }
    eprintln!("{} plays, {by_him} by him, took {took} left {left} thrown2 {} forced {}", plays.len(), plays.iter().filter(|p| p.threw_to==Some(2)).count(), plays.iter().filter(|p| p.forced).count());
    for p in &plays { eprintln!("near {} caught {:.2} near {:.1} far {:.1} to {:?} forced {}", p.near, p.caught, gap(&p.ticks[0],p.near), gap(&p.ticks[0],8-p.near), p.threw_to, p.forced); }
    assert!(took > 5, "he is the nearer man on only {took}");
}
