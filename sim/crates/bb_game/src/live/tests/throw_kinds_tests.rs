//! Which kind of throw a fielder chooses: full, easy, or an underhand toss (agent-models §5.5;
//! docs/calibration/2026-12-27-kinds-of-throw.md).
use super::*;

const SS: usize = 5;

// Half of MLB's feeds to second from 13 m are tosses, all from under 10 m, and few from 18 m:
// one man does not always choose alike.
#[test]
fn a_middle_infielder_tosses_the_short_feeds_and_some_of_the_longer_ones() {
    let fx = fixture(&[(5, 1)]);
    let forced = RunnerIn {
        id: 5,
        base: 1,
        speed: TYPICAL_RUNNER_SPEED,
        tau_s: RUNNER_TAU,
    };
    let mut inp = input(&fx, vec![d24_batter(&fx), forced]);
    let mut tosses = |d: f64| {
        let mut n = 0;
        for play in 0..100 {
            inp.play = play;
            let mut st = fx.st.clone();
            let mut sim = new_sim(&inp, &mut st);
            held_at(&mut sim, SS, base_pos(2) - Vec3::X * d);
            sim.f[SS].set_quick = sim.f[SS].a.transfer_quick;
            sim.f[SS].face = Some(-Vec3::Y);
            n += usize::from(sim.flip_throw(SS, base_pos(2)));
        }
        n
    };
    let made = [tosses(6.0), tosses(13.0), tosses(18.0)];
    assert!(
        made[0] >= 95 && (15..=85).contains(&made[1]) && made[2] <= 25,
        "{made:?}"
    );
}

/// A throw to first at `effort` by fielder `by`, from `at`, whose arm is `arm` m/s: its kind and
/// its share of his full throw, as recorded.
fn recorded(by: usize, arm: f64, at: Vec3, effort: f64) -> (ThrowKind, f64) {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    let mut st = fx.st.clone();
    let mut sim = feed_to_the_pitcher(&inp, &mut st, 13.0, 0.5, 2.5);
    held_at(&mut sim, by, at);
    sim.f[by].a.arm = arm;
    let to = if by == 2 { 0 } else { 2 };
    sim.throw_to(by, base_pos(1), 1, to, false, effort);
    let &(_, id, kind, share) = sim.out.throw_kinds.last().expect("recorded");
    assert_eq!(id, sim.f[by].id);
    (kind, share)
}

// A toss is as fast from a weak arm as from a strong one (Statcast), so it is more of the weak
// one's full throw.
#[test]
fn every_throw_is_recorded_with_its_kind_and_its_share_of_his_arm() {
    let near = base_pos(1) + Vec3::new(-6.0, 8.0, 0.0);
    for arm in [30.0, 40.0] {
        let (kind, share) = recorded(2, arm, near, 1.0);
        assert_eq!(kind, ThrowKind::Flip);
        assert!(
            (FLIP_MPS * 0.6..=FIRM_FLIP_MPS).contains(&(share * arm)),
            "{share:.2}"
        );
    }
    let (kind, share) = recorded(SS, 38.0, Vec3::new(-20.0, 40.0, 0.0), 1.0);
    assert!(kind == ThrowKind::Full && share > 0.8, "{share:.2}");
    let (kind, _) = recorded(0, 36.0, Vec3::new(3.0, 16.0, 0.0), EASY_TO_FIRST);
    assert_eq!(kind, ThrowKind::Easy);
}

// With the batter far from first the pitcher throws the ball there softly; on a close play he
// throws as hard as he can.
#[test]
fn the_pitcher_throws_softly_to_first_with_time_in_hand() {
    let fx = fixture(&[]);
    let inp = input(&fx, vec![d24_batter(&fx)]);
    let share = |eta: f64| {
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        sim.t = 3.0;
        held_at(&mut sim, 0, Vec3::new(2.0, 17.0, 0.0));
        (sim.f[0].up_at, sim.f[0].closes_in) = (1.0, Some(false));
        sim.f[2].pos = base_pos(1);
        known_doing(&mut sim, 2, Role::Cover(1));
        (sim.r[0].s, sim.r[0].v, sim.r[0].goal) = (BASE_L - eta * 8.2, 8.2, 1);
        sim.holder_act();
        sim.out.throw_kinds.last().expect("he throws").3
    };
    let (close, easy) = (share(0.75), share(1.35));
    assert!(close > 0.9, "on a close play {close:.2}");
    assert!(easy < 0.7, "with time in hand {easy:.2}");
}
