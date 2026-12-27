//! The pitcher with a ball hit back to him (agent-models §5.6, "The comebacker"; #258;
//! docs/calibration/2026-12-26-pitcher-comebacker.md).
use super::*;

const PLAYS: u32 = 60;

/// A grounder the pitcher fielded and threw to first: lengths in m, times in s from his catch.
struct Comebacker {
    let_go: f64,
    /// How much nearer first he was when he let the ball go.
    nearer: f64,
    /// How far from first he was then.
    from: f64,
    /// How far from the bag the man at first took the throw.
    taken_at: f64,
    /// Whether the throw was underhand.
    toss: bool,
    batter_out: bool,
}

/// Balls hit at `mph` back at the mound, a little to the first-base side, one for each play number, with these runners on base
/// and this many out: those the pitcher took cleanly and threw to first.
fn hit_back_to_the_pitcher(mph: f64, on_base: &[(AgentId, u8)], outs: u8) -> Vec<Comebacker> {
    let mut fx = fixture(on_base);
    fx.st.outs = outs;
    let mut runners = vec![(fx.st.batter, 0)];
    runners.extend(on_base);
    let runners: Vec<_> = runners
        .into_iter()
        .map(|(id, base)| RunnerIn {
            id,
            base,
            speed: TYPICAL_RUNNER_SPEED,
            tau_s: RUNNER_TAU,
        })
        .collect();
    let first = base_pos(1);
    let mut plays = Vec::new();
    for play in 0..PLAYS {
        let v = Vec3::new(0.03, 1.0, -0.1).normalized() * (mph * MPH);
        let inp = LiveInput {
            ball: BallState {
                r: Vec3::new(0.0, 0.5, 0.8),
                v,
                w: Vec3::ZERO,
            },
            play,
            record: true,
            ..input(&fx, runners.clone())
        };
        let mut st = fx.st.clone();
        let out = simulate_live(&inp, &mut st);
        let pitcher = inp.fielders[0];
        let at = |id: AgentId, t: f64| {
            let track = &out.actors.iter().find(|a| a.0 == id).expect("his track").1;
            let i = track.partition_point(|s| s.0 < t).clamp(1, track.len() - 1);
            let (a, b) = (track[i - 1], track[i]);
            a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
        };
        let gap = |p: Vec3| (p.x - first.x).hypot(p.y - first.y);
        let (Some(&(caught, by)), Some(&(let_go, thrower))) =
            (out.secured.first(), out.released.first())
        else {
            continue;
        };
        let taken = out.secured.iter().find(|s| s.0 > let_go);
        let Some(&(taken, man)) = taken.filter(|_| by == pitcher && thrower == pitcher) else {
            continue;
        };
        let hand = out.ball_track.partition_point(|s| s.0 <= let_go);
        if gap(at(man, taken)) > 6.0 {
            continue;
        }
        plays.push(Comebacker {
            let_go: let_go - caught,
            nearer: gap(at(pitcher, caught)) - gap(at(pitcher, let_go)),
            from: gap(at(pitcher, let_go)),
            taken_at: gap(at(man, taken)),
            toss: out.ball_track[hand].1.z < 1.3,
            batter_out: out
                .events
                .iter()
                .any(|e| matches!(e, Event::RunnerOut { base: 1, .. })),
        });
    }
    plays
}

fn share(plays: &[Comebacker], f: impl Fn(&Comebacker) -> bool) -> f64 {
    plays.iter().filter(|p| f(p)).count() as f64 / plays.len() as f64
}

/// Nobody on, a firm ball back to him: he has seconds in hand. Mostly he runs several steps
/// toward first with the ball and tosses it from close in, and now and then he waits where he
/// is. The first baseman is on his bag for it, and the batter is out.
#[test]
fn with_time_in_hand_he_goes_toward_first_and_tosses_it() {
    // (A harder ball gets by him on half the plays since the ground takes less of its speed.)
    let plays = hit_back_to_the_pitcher(64.0, &[], 0);
    assert!(plays.len() > 40, "only {} plays to look at", plays.len());
    let went = share(&plays, |p| p.nearer > 4.0);
    assert!((0.5..0.9).contains(&went), "he goes on {went:.2} of them");
    let near = plays.iter().filter(|p| p.nearer > 4.0).collect::<Vec<_>>();
    let tossed = near.iter().filter(|p| p.toss && p.from < 12.0).count();
    assert!(2 * tossed > near.len(), "{tossed} of {}", near.len());
    assert!(share(&plays, |p| p.let_go > 1.5) > 0.9);
    assert!(share(&plays, |p| p.taken_at < 2.0) > 0.95);
    assert!(share(&plays, |p| p.batter_out) > 0.95);
}

/// It is the same with two out, whoever is on base. With fewer out and another runner on, he
/// gets rid of it: the runner would go on while he held it.
#[test]
fn he_holds_it_only_when_the_batter_is_the_play() {
    let third = [(7, 3)];
    let two_out = hit_back_to_the_pitcher(60.0, &third, 2);
    let one_out = hit_back_to_the_pitcher(60.0, &third, 1);
    assert!(two_out.len() > 40 && one_out.len() > 10);
    assert!(share(&two_out, |p| p.nearer > 4.0) > 0.5);
    assert_eq!(share(&one_out, |p| p.nearer > 4.0), 0.0);
}

/// On a slow roller there is no time to wait: he throws it as soon as he can.
#[test]
fn on_a_slow_roller_he_throws_at_once() {
    let plays = hit_back_to_the_pitcher(28.0, &[], 0);
    assert!(plays.len() > 20, "only {} plays to look at", plays.len());
    for p in &plays {
        assert!(
            p.let_go < 1.4 && p.nearer < 4.0,
            "he held it {:.2} s and went {:.1} m",
            p.let_go,
            p.nearer
        );
    }
}
