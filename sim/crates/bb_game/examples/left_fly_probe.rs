//! Diagnostic: balls to the outfield that every outfielder leaves to the others
//! (`Sim::outfielder_to_reconsider`; agent-models §5.7; issue #144).
//! `-- [first seed] [games] [list|-]`
//!
//! A batted ball in the park counts when, with nobody touching it, it would come to rest beyond
//! `INFIELD_BREAK_R`: *in the air* when it first comes down there too, else *on the ground*. It
//! is *left* when, from `KNOWN_S` after contact (the men have reacted and seen what the others
//! do), it is loose for `LEFT_S` or longer with no outfielder going for it and nobody sure
//! enough to have called it. For those: when an outfielder first went, and what became of it.
use bb_game::live::read_trace::{self, Rec};
use bb_rules::{Event, Input};

/// `INFIELD_BREAK_R` (live.rs), m.
const BREAK_R: f64 = bb_game::play::MAX_INFIELD_DEPTH_M + 5.0;
const KNOWN_S: f64 = 0.6;
const LEFT_S: f64 = 0.2;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let first: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(300);
    let list = a.get(2).is_some_and(|s| s == "list");
    let field = bb_physics::ground::Field::default();
    read_trace::ON.with(|x| x.set(true));
    // [on the ground, in the air] -> balls, left, left and caught; seconds left, all of them
    let mut n = [[0u32; 3]; 2];
    let mut secs = [Vec::new(), Vec::new()];
    for seed in first..first + games {
        let mut g = bb_game::game::Game::new(seed, false);
        loop {
            read_trace::take();
            let Some(step) = g.step_pitch() else { break };
            let recs = read_trace::take();
            read_trace::take_caps();
            let (Some((ev, la, _)), Some(path)) = (step.record.batted, &step.batted) else {
                continue;
            };
            let Some((t_land, x, y)) = path.first_bounce() else {
                continue;
            };
            if path.walls.first().is_some_and(|w| w.0 < t_land)
                || field.ball_clearance(x, y, 0.037).dist < 0.0
            {
                continue;
            }
            let rest = path.at(path.t_end()).0;
            if rest.x.hypot(rest.y) <= BREAK_R {
                continue;
            }
            let air = usize::from(x.hypot(y) > BREAK_R);
            let Some(t_c) = step.facts.iter().find_map(|f| {
                if let Input::BatContact { t } = f {
                    Some(*t)
                } else {
                    None
                }
            }) else {
                continue;
            };
            n[air][0] += 1;
            // Its first loose spell, nine records a tick.
            let ticks: Vec<&[Rec]> = recs.chunks(9).collect();
            let end = ticks
                .windows(2)
                .position(|w| w[1][0].t - w[0][0].t > 0.02)
                .map_or(ticks.len(), |k| k + 1);
            let left = ticks[..end]
                .iter()
                .filter(|c| {
                    c[0].t > t_c + KNOWN_S
                        && !c[6..9].iter().any(|r| r.role == 1)
                        && !c.iter().any(|r| r.role == 1 && r.call >= 2)
                })
                .count() as f64
                / 60.0;
            if left < LEFT_S {
                continue;
            }
            let caught = step
                .rules_events
                .iter()
                .any(|e| matches!(e, Event::Catch { .. }));
            n[air][1] += 1;
            n[air][2] += u32::from(caught);
            secs[air].push(left);
            if list {
                let went = ticks[..end]
                    .iter()
                    .find(|c| c[6..9].iter().any(|r| r.role == 1))
                    .map_or(f64::NAN, |c| c[0].t - t_c);
                let near = ticks[..end].last().unwrap()[6..9]
                    .iter()
                    .map(|r| (r.pos.x - r.ball.x).hypot(r.pos.y - r.ball.y))
                    .fold(f64::INFINITY, f64::min);
                println!(
                    "seed {seed} play {} {} ev {:.0} mph la {:.0} land ({x:.0},{y:.0}) at {:.2} s, rest ({:.0},{:.0}); left {left:.2} s, an outfielder goes at {went:.2} s; loose until {:.2} s, nearest outfielder then {near:.1} m{}",
                    step.play,
                    ["ground", "air"][air],
                    ev * 2.23694,
                    la.to_degrees(),
                    t_land - t_c,
                    rest.x,
                    rest.y,
                    ticks[end - 1][0].t - t_c,
                    if caught { "; caught" } else { "" }
                );
            }
        }
    }
    for (k, name) in [(1, "in the air"), (0, "on the ground")] {
        let v = &mut secs[k];
        v.sort_by(f64::total_cmp);
        let q = |p: f64| {
            if v.is_empty() {
                f64::NAN
            } else {
                v[((v.len() - 1) as f64 * p) as usize]
            }
        };
        println!(
            "{name}: {} balls to the outfield; left {} ({} of them caught), for a median {:.2} s (90%: {:.2})",
            n[k][0],
            n[k][1],
            n[k][2],
            q(0.5),
            q(0.9)
        );
    }
}
