//! Diagnostic (#131): runners caught off their base by a catch, what each believed about the
//! throw racing him back, and what the ball then did. `-- [games] [set]` as `doubled_off_probe`.
//! `D seed play base after_catch touched`: a dive back to a base. `A seed play runner`: a runner
//! doubled off, also one who was out before he had to choose. And one line per runner who
//! chose: `T seed play outs base catcher x y dist_m off_m back_mps ball_s self_s
//! dives | touch_s got_s by carried out dove`. Positions are 1-9; times are s from the catch.
//! `ball_s` and `self_s`: when he believed the ball and he himself could be at his base;
//! `touch_s`: when he touched it; `got_s`, `by`: when a fielder first had the ball on it, and
//! who; `carried`: he was the man who made the catch, without a throw; `out`: doubled off;
//! `dove`: he left his feet. NaN and 0 mean it did not happen.
use bb_game::live::runner_trace::{capture, take_retouch_looks};
use bb_rules::{Event, Input, OutKind};

fn game(seed: u64, lines: &mut Vec<String>) {
    let pos = |f: u16| (f & 0x7f) as u8;
    let fattrs: [bb_game::play::FielderAttrs; 9] =
        core::array::from_fn(bb_game::play::FielderAttrs::average);
    let mut g = bb_game::game::Game::new(seed, true).with_fielders(fattrs);
    loop {
        let outs = g.st.outs;
        let ((step, looks), _) = capture(|| {
            let step = g.step_pitch();
            (step, take_retouch_looks())
        });
        let Some(step) = step else { break };
        for d in &step.viz.runner_dives {
            let after_catch = looks.iter().any(|l| l.runner == d.agent);
            lines.push(format!(
                "D {seed} {} {} {} {}",
                step.play,
                d.base,
                u8::from(after_catch),
                u8::from(d.touched)
            ));
        }
        for e in &step.rules_events {
            if let Event::RunnerOut {
                runner,
                kind: OutKind::Appeal,
                ..
            } = e
            {
                lines.push(format!("A {seed} {} {runner}", step.play));
            }
        }
        let Some((x, y, catcher, ts)) = step.facts.iter().find_map(|f| match f {
            Input::GloveSecured { t, fielder, x, y } => Some((*x, *y, pos(*fielder), *t)),
            _ => None,
        }) else {
            continue;
        };
        for l in looks {
            let touch = |fielder: bool| {
                step.facts.iter().find_map(|f| match f {
                    Input::BaseTouched {
                        t,
                        agent,
                        base,
                        holding_ball,
                    } if *t >= ts
                        && *base == l.base
                        && (if fielder {
                            *holding_ball && *agent != l.runner
                        } else {
                            *agent == l.runner
                        }) =>
                    {
                        Some((*t, pos(*agent)))
                    }
                    _ => None,
                })
            };
            let (got, his) = (touch(true), touch(false));
            let thrown = step.facts.iter().any(|f| matches!(f, Input::BallReleasedFromGlove { t, .. } if *t >= ts && got.is_some_and(|g| *t <= g.0)));
            let out = step.rules_events.iter().any(|e| matches!(e, Event::RunnerOut { runner, kind: OutKind::Appeal, .. } if *runner == l.runner));
            let dove = step
                .viz
                .runner_dives
                .iter()
                .any(|d| d.agent == l.runner && d.base == l.base);
            let bag = bb_game::play::base_pos(l.base);
            let since = |e: Option<(f64, u8)>| e.map_or(f64::NAN, |e| e.0 - ts);
            lines.push(format!(
                "T {seed} {} {outs} {} {catcher} {x:.1} {y:.1} {:.1} {:.2} {:.2} {:.2} {:.2} {} | {:.2} {:.2} {} {} {} {}",
                step.play, l.base, (x - bag.x).hypot(y - bag.y), l.off_m, l.back_mps, l.t_ball - ts, l.t_self - ts, u8::from(l.dives),
                since(his), since(got), got.map_or(0, |g| g.1), u8::from(got.is_some() && !thrown), u8::from(out), u8::from(dove)
            ));
        }
    }
}

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|s| s.parse().ok())
        .collect();
    let (games, set) = (
        a.first().copied().unwrap_or(300),
        a.get(1).copied().unwrap_or(0),
    );
    let hs: Vec<_> = (0..4u64)
        .map(|k| {
            std::thread::spawn(move || {
                let mut lines = Vec::new();
                for i in (k..games).step_by(4) {
                    game(set * 1_000_003 + i, &mut lines);
                }
                lines
            })
        })
        .collect();
    for h in hs {
        for l in h.join().unwrap() {
            println!("{l}");
        }
    }
}
