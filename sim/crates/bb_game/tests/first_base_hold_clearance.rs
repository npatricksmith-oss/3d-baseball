//! Verify the holding first baseman stays on the infield/home side of first
//! base and clear of the runner while holding him on and releasing for the pitch.
use bb_game::{
    game::Game,
    play::base_pos,
    running::{Action, LEAD_PACE},
    timeline,
};
use bb_math::Vec3;
use bb_schema::tl::PlayTimeline;

const MIN_HOLD_CLEARANCE_M: f64 = 0.78;
const MIN_RELEASE_CLEARANCE_M: f64 = 1.05;
const MIN_INFIELD_HOLD_OFFSET_M: f64 = 0.70;
const MAX_LEAD_INFIELD_OFFSET_M: f64 = -0.50;
const CLOSE_LEAD_MAX_M: f64 = 2.4;

fn sample_track(root: flatbuffers::Vector<'_, bb_schema::tl::RootKnot>, t: f32) -> Vec3 {
    let n = root.len();
    assert!(n > 0, "actor track must have at least one knot");
    if t <= root.get(0).t() {
        let p = root.get(0).p();
        return Vec3::new(p.x() as f64, p.y() as f64, p.z() as f64);
    }
    for i in 1..n {
        let k1 = root.get(i);
        if t <= k1.t() {
            let k0 = root.get(i - 1);
            let dt = (k1.t() - k0.t()).max(1e-6);
            let u = ((t - k0.t()) / dt) as f64;
            let p0 = k0.p();
            let p1 = k1.p();
            let a = Vec3::new(p0.x() as f64, p0.y() as f64, p0.z() as f64);
            let b = Vec3::new(p1.x() as f64, p1.y() as f64, p1.z() as f64);
            return a + (b - a) * u;
        }
    }
    let p = root.get(n - 1).p();
    Vec3::new(p.x() as f64, p.y() as f64, p.z() as f64)
}

fn horiz_dist(a: Vec3, b: Vec3) -> f64 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    (dx * dx + dy * dy).sqrt()
}

#[test]
fn holding_first_baseman_clears_runner_and_lead_lane() {
    let bag = base_pos(1);
    let along_2b = Vec3::new(-1.0, 1.0, 0.0).normalized();
    let infield = Vec3::new(-1.0, -1.0, 0.0).normalized();

    let mut held_pitches = 0usize;
    let mut held_pickoffs = 0usize;
    let mut rhb_close_leads = 0usize;
    let mut lhb_close_leads = 0usize;
    let mut min_hold_gap = f64::INFINITY;
    let mut min_release_gap = f64::INFINITY;
    let mut min_release_infield = f64::INFINITY;
    let mut max_lead_infield = f64::NEG_INFINITY;

    for seed in 0..30u64 {
        let mut game = Game::new(seed, true);
        while let Some(action) = game.step_action() {
            match action {
                Action::ThrowOver(pick) => {
                    let d = pick.viz.delivery;
                    if !d.hold_first || pick.contest.base != 1 {
                        continue;
                    }
                    let (Some(set), Some(r1)) = (d.set, d.runners[0]) else {
                        continue;
                    };
                    held_pickoffs += 1;

                    let bytes = timeline::encode_pickoff(&pick, &game.st, &game.rosters);
                    let clip = flatbuffers::root::<PlayTimeline>(&bytes).unwrap();
                    let actors = clip.actors().unwrap();
                    let r_track = actors
                        .iter()
                        .find(|a| a.agent() == r1)
                        .unwrap()
                        .root()
                        .unwrap();
                    let f_track = actors
                        .iter()
                        .find(|a| a.agent() & 0xff == 0x83)
                        .unwrap()
                        .root()
                        .unwrap();

                    let f_set = sample_track(f_track, set as f32);
                    let rel = f_set - bag;
                    assert!(
                        rel.dot(infield) >= MIN_INFIELD_HOLD_OFFSET_M,
                        "pickoff hold infield offset {:.3} m < {MIN_INFIELD_HOLD_OFFSET_M} m",
                        rel.dot(infield)
                    );
                    assert!(
                        rel.dot(along_2b) <= 0.0,
                        "pickoff hold must sit on home side of 1B bag, got along={:.3} m",
                        rel.dot(along_2b)
                    );

                    let gap = horiz_dist(sample_track(r_track, set as f32), f_set);
                    assert!(
                        gap >= MIN_HOLD_CLEARANCE_M,
                        "pickoff initial gap {:.3} m < {MIN_HOLD_CLEARANCE_M} m",
                        gap
                    );
                    min_hold_gap = min_hold_gap.min(gap);
                }
                Action::Pitch(step) => {
                    let d = step.viz.delivery;
                    if !d.hold_first {
                        continue;
                    }
                    let (Some(set), Some(r1)) = (d.set, d.runners[0]) else {
                        continue;
                    };
                    held_pitches += 1;

                    let bytes = timeline::encode(&step, &game.st, &game.rosters);
                    let clip = flatbuffers::root::<PlayTimeline>(&bytes).unwrap();
                    let actors = clip.actors().unwrap();
                    let r_track = actors
                        .iter()
                        .find(|a| a.agent() == r1)
                        .unwrap()
                        .root()
                        .unwrap();
                    let f_track = actors
                        .iter()
                        .find(|a| a.agent() & 0xff == 0x83)
                        .unwrap()
                        .root()
                        .unwrap();

                    let f_set = sample_track(f_track, set as f32);
                    let rel_set = f_set - bag;
                    assert!(
                        rel_set.dot(infield) >= MIN_INFIELD_HOLD_OFFSET_M,
                        "hold infield offset {:.3} m < {MIN_INFIELD_HOLD_OFFSET_M} m",
                        rel_set.dot(infield)
                    );
                    assert!(
                        rel_set.dot(along_2b) <= 0.0,
                        "hold must sit on home side of 1B bag, got along={:.3} m",
                        rel_set.dot(along_2b)
                    );

                    let lead_pos = step.viz.standing.iter().find(|x| x.0 == r1).unwrap().1;
                    let lead_rel = lead_pos - bag;
                    let lead_infield = lead_rel.dot(infield);
                    assert!(
                        lead_infield <= MAX_LEAD_INFIELD_OFFSET_M,
                        "primary lead infield offset {lead_infield:.3} m > {MAX_LEAD_INFIELD_OFFSET_M} m (must lead behind baseline)"
                    );
                    max_lead_infield = max_lead_infield.max(lead_infield);

                    if lead_rel.dot(along_2b) <= CLOSE_LEAD_MAX_M {
                        let f_rel = sample_track(f_track, 0.0) - bag;
                        // Distinguish RHB vs LHB Savant DP 1B depth (RHB in ~0.692 m, LHB in ~0.401 m).
                        if f_rel.dot(infield) < 0.55 {
                            lhb_close_leads += 1;
                        } else {
                            rhb_close_leads += 1;
                        }
                    }

                    let mut times: Vec<f32> = Vec::new();
                    let mut t = set as f32;
                    while t < 0.25 {
                        times.push(t);
                        t += 0.02;
                    }
                    times.push(d.commit as f32);
                    times.push(0.0);
                    times.push(0.018);
                    times.push(0.25);
                    for i in 0..r_track.len() {
                        let kt = r_track.get(i).t();
                        if kt >= set as f32 && kt <= 0.25 {
                            times.push(kt);
                        }
                    }
                    for i in 0..f_track.len() {
                        let kt = f_track.get(i).t();
                        if kt >= set as f32 && kt <= 0.25 {
                            times.push(kt);
                        }
                    }
                    times.sort_by(f32::total_cmp);
                    times.dedup_by(|a, b| (*a - *b).abs() < 1e-6);

                    let lead_start = (set + 0.12) as f32;
                    let lead_end = (set + 0.12 + (lead_pos - bag).norm() / LEAD_PACE) as f32;

                    for &ts in &times {
                        let fp = sample_track(f_track, ts);
                        let rp = sample_track(r_track, ts);
                        let infield_off = (fp - bag).dot(infield);
                        if ts <= 0.0 {
                            assert!(
                                infield_off > 0.0,
                                "1B crossed onto foul side of 1B-2B line at t={ts:.3} (in={infield_off:.3} m)"
                            );
                            min_release_infield = min_release_infield.min(infield_off);
                        }

                        if ts <= d.commit as f32 {
                            let gap = horiz_dist(rp, fp);
                            assert!(
                                gap >= MIN_HOLD_CLEARANCE_M,
                                "held runner gap {gap:.3} m < {MIN_HOLD_CLEARANCE_M} m at t={ts:.3}"
                            );
                            min_hold_gap = min_hold_gap.min(gap);
                        } else if ts >= lead_end {
                            // After the runner reaches his primary lead and 1B releases to his
                            // Savant DP spot, keep clean separation through early pitch flight.
                            let gap = horiz_dist(rp, fp);
                            assert!(
                                gap >= MIN_RELEASE_CLEARANCE_M,
                                "post-release runner-1B gap {gap:.3} m < {MIN_RELEASE_CLEARANCE_M} m at t={ts:.3}"
                            );
                            min_release_gap = min_release_gap.min(gap);
                        }
                    }

                    // Distance must grow monotonically as the runner leaves the bag for his primary lead.
                    let mut prev_gap = horiz_dist(
                        sample_track(r_track, lead_start),
                        sample_track(f_track, lead_start),
                    );
                    let steps = 20;
                    for s in 1..=steps {
                        let ts = lead_start + (lead_end - lead_start) * (s as f32 / steps as f32);
                        if ts > d.commit as f32 {
                            break;
                        }
                        let gap = horiz_dist(sample_track(r_track, ts), sample_track(f_track, ts));
                        assert!(
                            gap + 1e-5 >= prev_gap,
                            "runner-1B gap shrank during primary lead walk: {prev_gap:.4} -> {gap:.4} at t={ts:.3}"
                        );
                        prev_gap = gap;
                    }
                }
            }
        }
    }

    assert!(
        held_pitches > 0,
        "expected at least one held-runner pitch across scanned games"
    );
    assert!(
        held_pickoffs > 0,
        "expected at least one held-runner pickoff throw to first"
    );
    assert!(
        rhb_close_leads > 0,
        "expected at least one held RHB close lead across scanned games"
    );
    assert!(
        lhb_close_leads > 0,
        "expected at least one held LHB close lead across scanned games"
    );
    assert!(min_hold_gap >= MIN_HOLD_CLEARANCE_M);
    assert!(min_release_gap >= MIN_RELEASE_CLEARANCE_M);
    assert!(min_release_infield > 0.0);
    assert!(max_lead_infield <= MAX_LEAD_INFIELD_OFFSET_M);
    println!(
        "checked held_pitches={held_pitches}, held_pickoffs={held_pickoffs}, rhb_close={rhb_close_leads}, lhb_close={lhb_close_leads}, min_hold_gap={min_hold_gap:.3} m, min_release_gap={min_release_gap:.3} m, min_release_infield={min_release_infield:.3} m, max_lead_infield={max_lead_infield:.3} m"
    );
}
