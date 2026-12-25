//! Diagnostic (runner from first on doubles, #136, 2026-12-25): one CSV row per fair ball in
//! play (hit 0 = no hit; home runs left out): the batted ball (m/s, degrees), the batter's side, where and when it first came down, first touched a wall and
//! was first picked up (times from contact), by whom, his start spot, the first throw, when the
//! batter and the runner from first touched each base, where they ended, and the ball's state
//! off the bat (for `mlb_bip_replay`).
//! `-- [games] [first seed]`; four threads.
use bb_game::{game::Game, play::FielderAttrs};
use bb_physics::ground::Segment;
use bb_rules::{Event, Input, Touch};
use bb_stats::scorer::Outcome;
fn end_base(ev: &[Event], id: u16) -> i32 {
    let mut b = -1;
    for e in ev {
        match *e {
            Event::RunScored { runner } if runner == id => b = 4,
            Event::RunnerAdvanced { runner, to, .. } if runner == id => b = b.max(to as i32),
            Event::RunnerOut { runner, .. } if runner == id => return 0,
            _ => {}
        }
    }
    b
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u64 = a.get(1).map_or(300, |x| x.parse().unwrap());
    let first: u64 = a.get(2).map_or(0, |x| x.parse().unwrap());
    let rows: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..4u64)
            .map(|k| {
                s.spawn(move || {
                    let mut out = Vec::new();
                    for seed in (first..first + n).filter(|x| x % 4 == k) {
                        let mut g = Game::new(seed, true)
                            .with_fielders(core::array::from_fn(FielderAttrs::average));
                        loop {
                            let (bases, outs) = (g.st.bases, g.st.outs);
                            let Some(st) = g.step_pitch() else { break };
                            if !st.rules_events.iter().any(|e| matches!(e, Event::FairFoulDecided { fair: true })) {
                                continue;
                            }
                            let h = match st.scorer_ruling.map(|r| r.outcome) {
                                Some(Outcome::Hit(4)) => continue,
                                Some(Outcome::Hit(h)) => h,
                                _ => 0,
                            };
                            let Some((ev, la, spray)) = st.record.batted else { continue };
                            let f = &st.facts;
                            let nan = f64::NAN;
                            let t_c = f.iter().find_map(|x| match *x { Input::BatContact { t } => Some(t), _ => None }).unwrap_or(0.0);
                            let down = f.iter().find_map(|x| match *x { Input::BallTouched { t, what: Touch::Ground { .. } } => Some(t - t_c), _ => None }).unwrap_or(nan);
                            let wall = f.iter().find_map(|x| match *x { Input::BallTouched { t, what: Touch::Wall { .. } } => Some(t - t_c), _ => None }).unwrap_or(nan);
                            let (land_x, land_y) = st.batted.as_ref().and_then(|p| p.bounces.first().map(|&(_, x, y)| (x, y))).unwrap_or((nan, nan));
                            let sec = f.iter().find_map(|x| match *x { Input::GloveSecured { t, fielder, x, y } => Some((t - t_c, fielder, x, y)), _ => None });
                            let (ts, who, sx, sy) = sec.unwrap_or((nan, 0, nan, nan));
                            let start = st.viz.actors.iter().find(|(id, _)| *id == who).and_then(|(_, tr)| tr.iter().min_by(|a, b| (a.0 - t_c).abs().total_cmp(&(b.0 - t_c).abs())).map(|p| p.1));
                            let (px, py) = start.map_or((nan, nan), |p| (p.x, p.y));
                            let rel = f.iter().find_map(|x| match *x { Input::BallReleasedFromGlove { t, .. } => Some(t - t_c), _ => None }).unwrap_or(nan);
                            let home = f.iter().filter_map(|x| match *x { Input::GloveSecured { t, x, y, .. } if x.hypot(y) < 3.0 => Some(t - t_c), _ => None }).next().unwrap_or(nan);
                            let touch = |id: u16, b: u8| f.iter().find_map(|x| match *x { Input::BaseTouched { t, agent, base, .. } if agent == id && base == b => Some(t - t_c), _ => None }).unwrap_or(nan);
                            let r1 = bases[0];
                            let (e1, r2t, r3t, r4t) = r1.map_or((-2, nan, nan, nan), |id| (end_base(&st.rules_events, id), touch(id, 2), touch(id, 3), touch(id, 4)));
                            let Some(Segment::Flight { tr, .. }) = st.batted.as_ref().and_then(|p| p.segments.first()) else { continue };
                            let b0 = tr.first().s;
                            let left = st.viz.actors.iter().find(|(id, _)| *id == st.batter).and_then(|(_, tr)| tr.first()).is_some_and(|p| p.1.x > 0.0);
                            out.push(format!(
                                "{seed},{},{h},{outs},{}{}{},{ev:.1},{:.1},{:.1},{down:.2},{land_x:.1},{land_y:.1},{wall:.2},{ts:.2},{who},{sx:.1},{sy:.1},{px:.1},{py:.1},{rel:.2},{home:.2},{:.2},{:.2},{},{r2t:.2},{r3t:.2},{r4t:.2},{e1},{},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.3},{:.3},{:.3}",
                                st.play, bases[0].is_some() as u8, bases[1].is_some() as u8, bases[2].is_some() as u8,
                                la.to_degrees(), spray.to_degrees(), touch(st.batter, 1), touch(st.batter, 2), end_base(&st.rules_events, st.batter),
                                if left { 'L' } else { 'R' }, b0.r.x, b0.r.y, b0.r.z, b0.v.x, b0.v.y, b0.v.z, b0.w.x, b0.w.y, b0.w.z
                            ));
                        }
                    }
                    out
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!(
        "seed,play,hit,outs,bases,ev,la,spray,down,land_x,land_y,wall,pick,who,pick_x,pick_y,start_x,start_y,rel,ball_home,b_1b,b_2b,b_end,r1_2b,r1_3b,r1_home,r1_end,stand,rx,ry,rz,vx,vy,vz,wx,wy,wz"
    );
    for r in rows {
        println!("{r}");
    }
}
