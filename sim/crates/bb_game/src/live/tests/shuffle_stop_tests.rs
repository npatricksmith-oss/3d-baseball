//! A runner caught in his shuffle by a line drive plants and goes back (agent-models §6.1,
//! "Stopping out of the shuffle"; #490). Only out of a run does he need a runner's braking room.
use super::*;

const RUNNER: AgentId = 0x0007;

fn runners(batter: AgentId, base: u8) -> Vec<RunnerIn> {
    let speed = TYPICAL_RUNNER_SPEED;
    let tau_s = RUNNER_TAU;
    let one = |id, base| RunnerIn {
        id,
        base,
        speed,
        tau_s,
    };
    vec![one(batter, 0), one(RUNNER, base)]
}

/// Sends him back to his base and steps him until he stands on it: how far past his start he
/// drifted, and how long it took.
fn go_back(sim: &mut Sim, base: u8) -> (f64, f64) {
    let bag = f64::from(base) * BASE_L;
    let (from, t0) = (sim.r[1].s, sim.t);
    let r = &mut sim.r[1];
    (r.reading_contact, r.tag_up, r.goal) = (false, true, base);
    let mut farthest = from;
    for _ in 0..400 {
        sim.move_runners();
        sim.t += DT;
        farthest = farthest.max(sim.r[1].s);
        if (sim.r[1].s - bag).abs() < 1e-6 && sim.r[1].v == 0.0 {
            return (farthest - from, sim.t - t0);
        }
    }
    panic!("he never got back to base {base}");
}

#[test]
fn a_runner_plants_out_of_his_shuffle_and_brakes_out_of_a_run() {
    for base in 1..=3 {
        let fx = fixture(&[(RUNNER, base)]);
        let inp = input(&fx, runners(fx.st.batter, base));
        let case = |shuffling: bool| {
            let mut st = fx.st.clone();
            let mut sim = new_sim(&inp, &mut st);
            sim.start_runners();
            // Off third he walks.
            assert!(
                sim.r[1].shuffling && sim.r[1].v > if base == 3 { 1.4 } else { 2.0 },
                "the case itself"
            );
            sim.r[1].shuffling = shuffling;
            let believed = sim.time_back(1, base);
            let (v, (drift, took)) = (sim.r[1].v, go_back(&mut sim, base));
            assert!(
                (believed - took).abs() <= 3.0 * DT,
                "base {base}: he expects {believed:.2} s and takes {took:.2} s"
            );
            assert!(!sim.r[1].shuffling, "he has turned back");
            (v, drift, took)
        };
        let stop = inp.runner_start.shuffle.stop_mps2;
        let (v, planted, quick) = case(true);
        let (_, braked, slow) = case(false);
        for (drift, rate) in [(planted, stop), (braked, BRAKE)] {
            assert!(
                (drift - v * v / (2.0 * rate)).abs() <= v * DT,
                "base {base}: he drifts {drift:.2} m from {v:.1} m/s at {rate} m/s²"
            );
        }
        assert!(
            quick + 0.08 * v < slow,
            "base {base}: {quick:.2} s against {slow:.2} s"
        );
    }
}

#[test]
fn once_he_runs_he_needs_a_runners_braking_room() {
    let fx = fixture(&[(RUNNER, 1)]);
    let inp = input(&fx, runners(fx.st.batter, 1));
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.start_runners();
    // He breaks for a hold well up the line, then has to come back.
    let far = sim.r[1].s + 8.0;
    (sim.r[1].reading_contact, sim.r[1].hold_s) = (false, Some(far));
    sim.move_runners();
    assert!(!sim.r[1].shuffling, "his first quicker step is a run");
    for _ in 0..20 {
        sim.t += DT;
        sim.move_runners();
    }
    sim.r[1].hold_s = None;
    let mut before = sim.r[1].v;
    (sim.r[1].tag_up, sim.r[1].goal) = (true, 1);
    while sim.r[1].direction > 0.0 && sim.r[1].v > 0.0 {
        sim.t += DT;
        sim.move_runners();
        if sim.r[1].direction > 0.0 {
            assert!(before - sim.r[1].v <= BRAKE * DT + 1e-9);
        }
        before = sim.r[1].v;
    }
}

#[test]
fn a_hold_a_step_ahead_is_reached_without_a_run() {
    let fx = fixture(&[(RUNNER, 2)]);
    let inp = input(&fx, runners(fx.st.batter, 2));
    let mut st = fx.st.clone();
    let mut sim = new_sim(&inp, &mut st);
    sim.start_runners();
    let hold = sim.r[1].s + 0.6;
    (sim.r[1].reading_contact, sim.r[1].hold_s) = (false, Some(hold));
    let mut farthest = 0.0f64;
    for _ in 0..60 {
        let v = sim.r[1].v;
        sim.move_runners();
        sim.t += DT;
        assert!(sim.r[1].v <= v + 1e-9, "he only slows");
        farthest = farthest.max(sim.r[1].s);
    }
    assert!((sim.r[1].s - hold).abs() < 1e-6 && farthest <= hold + 1e-6);
}

#[test]
fn wet_dirt_takes_the_same_share_of_either_stop() {
    let fx = fixture(&[(RUNNER, 1)]);
    let inp = input(&fx, runners(fx.st.batter, 1));
    let mut field = *inp.field;
    field.wet = true;
    let wet = LiveInput {
        field: &field,
        ..input(&fx, runners(fx.st.batter, 1))
    };
    let rates = |inp: &LiveInput| {
        let mut st = fx.st.clone();
        let mut sim = new_sim(inp, &mut st);
        sim.start_runners();
        let planted = sim.stop_rate(1);
        sim.r[1].shuffling = false;
        (planted, sim.stop_rate(1))
    };
    let (dry, wet) = (rates(&inp), rates(&wet));
    assert!(wet.0 < dry.0 && wet.1 < dry.1);
    assert!((wet.0 / dry.0 - wet.1 / dry.1).abs() < 1e-9);
}

#[test]
fn a_fielder_expects_a_shuffling_runner_back_when_he_gets_there() {
    let fx = fixture(&[(RUNNER, 1)]);
    let inp = input(&fx, runners(fx.st.batter, 1));
    for shuffling in [true, false] {
        let mut st = fx.st.clone();
        let mut sim = new_sim(&inp, &mut st);
        sim.start_runners();
        sim.r[1].shuffling = shuffling;
        // The catch was called long enough ago that he has seen it.
        sim.t = inp.t_contact + 1.0;
        sim.caught_at = Some(sim.t - 1.0);
        let judged = sim.retouch_eta(1);
        let r = &sim.r[1];
        let own = runner_time_from(r.s - BASE_L, -r.v, r.vmax, r.tau);
        let quicker = own - judged;
        assert_eq!(
            quicker > 0.25,
            shuffling,
            "{judged:.2} s against {own:.2} s"
        );
        assert!(quicker > -1e-9);
    }
}
