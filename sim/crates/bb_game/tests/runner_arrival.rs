//! Coming into second or third (issue #119, agent-models §6.2 "Coming into a base") and
//! sliding home (issue #135, §6.2 "Sliding home"): across
//! whole games, no runner arriving forward at second or third on a ball in play may go from a
//! run to standing between two samples of his track. He brakes onto the bag on his feet, or he
//! slides, and a slide is recorded and marked on the timeline. Plays are found by what happens
//! in them: every such arrival in the games scanned is checked, and none found is a failure.

use bb_game::game::{Game, PitchStep};
use bb_game::live::{RunnerDive, RunnerSlide, SLIDE_REACH_M, SLIDE_UP_S};
use bb_rules::Input;
use bb_schema::tl::{MarkerKind, PlayTimeline};

const H: f64 = 19.397_3; // 27.432 / sqrt(2)
const SECOND: (f64, f64) = (0.0, 2.0 * H);
const THIRD: (f64, f64) = (-H, H);
const HOME: (f64, f64) = (0.0, 0.0);

/// The slowest run he slides from (`SLIDE_MIN_MPS` in `live.rs`), m/s.
const RUN_MPS: f64 = 5.0;
/// Track samples are 0.1 s apart: a sliding runner whose take-off falls between two samples
/// shows up to this much before his recorded start.
const SAMPLE_S: f64 = 0.1;
/// One tick of the live play (`DT` in `live.rs`), s.
const TICK_S: f64 = 1.0 / 60.0;
/// The farthest past the bag that still counts as a turn, m: the turn's 3 m and a step.
const TURN_FAR_M: f64 = 4.0;
/// The farthest past the bag that a man who stops there is recorded, m: head first, as far as
/// the farthest man measured (§6.2, "Past the base"). A turn goes farther.
const PAST_M: f64 = 1.6;
/// He slides on for this long after his path has stopped on the bag, s.
const SLIDES_ON_S: f64 = 0.5;

fn dist(p: (f64, f64), b: (f64, f64)) -> f64 {
    (p.0 - b.0).hypot(p.1 - b.1)
}

/// How a runner came to rest on second or third from the base before it.
#[derive(Debug, PartialEq)]
enum Arrival {
    /// On his feet, having slowed before the bag.
    Standing,
    /// A recorded slide covers the stop.
    Slid,
    /// From a run to rest between two samples with no slide: the fault of issue #119.
    Dead { t: f64, from_mps: f64 },
}

/// Has a man coming in to `base` stopped with his body on it, or as far past it as men go who
/// keep it with a foot or a hand?
fn at_base(p: (f64, f64), base: u8, bag: (f64, f64)) -> bool {
    let into = if base == 2 { (-1.0, 1.0) } else { (-1.0, -1.0) };
    let d = (p.0 - bag.0, p.1 - bag.1);
    let past = (d.0 * into.0 + d.1 * into.1) / 2f64.sqrt();
    let aside = (d.0 * into.1 - d.1 * into.0) / 2f64.sqrt();
    aside.abs() < 0.05 && (-0.02..PAST_M + 0.02).contains(&past)
}

/// Every forward arrival at second or third in one runner's live track that ends at rest at
/// the bag: `(base, how)`.
fn arrivals(
    agent: u16,
    track: &[(f64, f64, f64)],
    slides: &[RunnerSlide],
    dives: &[RunnerDive],
) -> Vec<(u8, Arrival)> {
    let mut found = Vec::new();
    for w in track.windows(3) {
        let (dt1, dt2) = (w[1].0 - w[0].0, w[2].0 - w[1].0);
        if dt1 < 0.05 || dt2 < 0.05 {
            continue;
        }
        let (p0, p1, p2) = ((w[0].1, w[0].2), (w[1].1, w[1].2), (w[2].1, w[2].2));
        let v_in = dist(p0, p1) / dt1;
        let v_after = dist(p1, p2) / dt2;
        // He arrives on the bag in this step and is at rest on it over the next.
        for (base, bag) in [(2u8, SECOND), (3u8, THIRD)] {
            if !at_base(p1, base, bag) || v_after > 0.05 || at_base(p0, base, bag) && v_in < 0.05 {
                continue;
            }
            // Forward: from the first-base side into second, from the second-base side into
            // third. A return comes from the other side.
            // He can be past the line of it already, still slowing down the way he came.
            let way = (p1.0 - p0.0, p1.1 - p0.1);
            let into = if base == 2 {
                way.1 - way.0
            } else {
                -way.0 - way.1
            } / 2f64.sqrt();
            let forward =
                if base == 2 { p0.0 > 0.0 } else { p0.1 > H } || into > 0.9 * dist(p0, p1);
            if !forward {
                continue;
            }
            // A dive back to a base he had rounded ends on it from the far side, and is not
            // this arrival; a recorded dive at this moment is another model's stop.
            if dives.iter().any(|d| {
                d.agent == agent
                    && d.base == base
                    && d.t_leave <= w[1].0
                    && w[1].0 <= d.t_end + SAMPLE_S
            }) {
                continue;
            }
            let slid = slides.iter().any(|s| {
                s.agent == agent
                    && s.base == base
                    && s.t_leave - SAMPLE_S <= w[1].0
                    && w[1].0 <= s.t_end + SLIDES_ON_S + SAMPLE_S
            });
            let how = if slid {
                Arrival::Slid
            } else if v_in >= RUN_MPS {
                Arrival::Dead {
                    t: w[1].0,
                    from_mps: v_in,
                }
            } else {
                Arrival::Standing
            };
            found.push((base, how));
        }
    }
    found
}

/// The turns past second or third in one runner's live track: how far past the bag he stopped.
/// He runs over the bag forward without resting on it, goes more than `PAST_M` and no more than
/// `TURN_FAR_M` past it, and comes back to rest on it.
fn turns(track: &[(f64, f64, f64)]) -> Vec<f64> {
    let mut found = Vec::new();
    for bag in [SECOND, THIRD] {
        // Past second is toward third (x < 0); past third is toward home (y < H).
        let past = |p: (f64, f64)| {
            if bag == SECOND {
                p.0 < -0.3
            } else {
                p.1 < H - 0.3
            }
        };
        let mut i = 1;
        while i < track.len() {
            let (p0, p1) = ((track[i - 1].1, track[i - 1].2), (track[i].1, track[i].2));
            i += 1;
            // Over the bag at a run in this step (it is 0.1 s, so within a metre of it).
            if past(p0) || !past(p1) || dist(p0, bag) > 1.5 || dist(p0, p1) < 0.2 {
                continue;
            }
            let mut far = 0.0f64;
            for &(_, x, y) in &track[i - 1..] {
                far = far.max(dist((x, y), bag));
                if far > TURN_FAR_M {
                    break;
                }
                if dist((x, y), bag) < 0.02 {
                    if far > PAST_M + 0.05 {
                        found.push(far);
                    }
                    break;
                }
            }
        }
    }
    found
}

/// The record of one slide is whole and agrees with the facts and the track.
fn check_slide(label: &str, s: &PitchStep, sl: &RunnerSlide) {
    let bag = match sl.base {
        2 => SECOND,
        3 => THIRD,
        4 => HOME,
        b => panic!("{label}: slide into base {b}"),
    };
    let from = (sl.from.x, sl.from.y);
    // He leaves his feet a few steps short: within 0.42 s of running at any speed he has.
    // (A runner who was easing in and hurries for a late throw may drop in at the bag.)
    assert!(
        dist(from, bag) > 0.05 && dist(from, bag) < 5.0,
        "{label}: left his feet {:.2} m from the bag",
        dist(from, bag)
    );
    assert!(
        sl.t_end.is_finite() && sl.t_end > sl.t_leave,
        "{label}: slide never ended ({sl:?})"
    );
    assert!(
        (sl.t_up - (sl.t_end + SLIDE_UP_S)).abs() < 1e-9,
        "{label}: up at {} after ending at {}",
        sl.t_up,
        sl.t_end
    );
    if sl.t_touch.is_finite() {
        // His foot is there before his body, and the rules were told of the touch then.
        assert!(
            sl.t_leave <= sl.t_touch && sl.t_touch <= sl.t_end + 1e-9,
            "{label}: touch out of order ({sl:?})"
        );
        let told = s.facts.iter().any(|f| matches!(f, Input::BaseTouched { t, agent, base, .. } if *agent == sl.agent && *base == sl.base && (*t - sl.t_touch).abs() < 1e-9));
        assert!(
            told,
            "{label}: no BaseTouched fact for the slide's touch ({sl:?})"
        );
        // Sliding, he is slower than running: the slide takes longer than a run at his
        // take-off speed over the same ground, but not by a step. (Times are whole ticks, and he
        // moves in the tick he leaves his feet: dropping in at the bag, his foot is on it then.)
        let run_s = (dist(from, bag) - SLIDE_REACH_M) / 12.0;
        assert!(
            sl.t_touch - sl.t_leave + TICK_S > run_s,
            "{label}: slide touched too soon ({sl:?})"
        );
        assert!(
            sl.t_touch - sl.t_leave < 1.0,
            "{label}: slide took {:.2} s to touch",
            sl.t_touch - sl.t_leave
        );
        // A bag stops him. Nothing does at home: he comes to rest past the plate, on the line
        // from third, a few metres at the most.
        if sl.base == 4 {
            let (x, y) = (sl.at_end.x, sl.at_end.y);
            assert!(
                x > 0.0 && (x + y).abs() < 1e-6 && x.hypot(y) < 6.0,
                "{label}: at rest at ({x:.2}, {y:.2}) after sliding home"
            );
        }
    }
}

#[test]
fn runners_brake_or_slide_into_second_and_third() {
    let (mut standing, mut slid, mut slides, mut marked, mut touched) =
        (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut dead: Vec<String> = Vec::new();
    let mut turned: Vec<f64> = Vec::new();
    let mut home = 0usize;
    for seed in 0..40u64 {
        let mut g = Game::new(seed, true);
        while let Some(s) = g.step_pitch() {
            if s.batted.is_none() {
                continue;
            }
            let label = format!("seed {seed} play {}", s.play);
            for (agent, tr) in &s.viz.actors {
                if agent & 0x80 != 0 {
                    continue;
                }
                let pts: Vec<(f64, f64, f64)> = tr.iter().map(|&(t, p)| (t, p.x, p.y)).collect();
                turned.extend(turns(&pts));
                for (base, how) in arrivals(*agent, &pts, &s.viz.runner_slides, &s.viz.runner_dives)
                {
                    match how {
                        Arrival::Standing => standing += 1,
                        Arrival::Slid => slid += 1,
                        Arrival::Dead { t, from_mps } => dead.push(format!("{label} runner {agent:#x} at base {base}, t={t:.2}: {from_mps:.1} m/s to rest in one sample")),
                    }
                }
            }
            if s.viz.runner_slides.is_empty() {
                continue;
            }
            let bytes = bb_game::timeline::encode(&s, &g.st, &g.rosters);
            let tl = flatbuffers::root::<PlayTimeline>(&bytes).unwrap();
            for sl in &s.viz.runner_slides {
                slides += 1;
                touched += usize::from(sl.t_touch.is_finite());
                home += usize::from(sl.base == 4);
                check_slide(&label, &s, sl);
                let has_marker = tl.markers().unwrap().iter().any(|m| {
                    m.kind() == MarkerKind::SlideStart
                        && m.agent() == sl.agent
                        && m.base() == sl.base
                        && (m.t() as f64 - sl.t_leave).abs() < 1e-3
                });
                assert!(has_marker, "{label}: no SlideStart marker for {sl:?}");
                marked += 1;
            }
        }
    }
    assert!(
        dead.is_empty(),
        "{} runners stopped dead on second or third from a run:\n{}",
        dead.len(),
        dead.join("\n")
    );
    // And with room he rounds the bag a few steps and comes back (agent-models §6.2).
    assert!(
        turned.len() >= 20,
        "only {} turns past second or third",
        turned.len()
    );
    // Both ways of coming in must have been seen, or the scan checked nothing.
    assert!(standing >= 20, "only {standing} standing arrivals found");
    assert!(
        slid >= 20 && slides >= slid,
        "only {slid} sliding arrivals found ({slides} slides)"
    );
    assert!(home >= 3, "only {home} slides home found");
    assert!(
        touched >= 20 && marked == slides,
        "{touched} slides touched the bag, {marked} of {slides} marked"
    );
}
