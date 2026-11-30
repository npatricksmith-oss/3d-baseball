//! Diagnosis: every throw/carry/return commitment the holders made on the given plays, with
//! each holder's option table (`live::choice_trace`). `-- <seed> <play> [<play>...]`
use bb_game::live::choice_trace::capture;
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let seed = a[0];
    let plays: Vec<u32> = a[1..].iter().map(|&p| p as u32).collect();
    let mut g = bb_game::game::Game::new(seed, true);
    loop {
        let (step, ch) = capture(|| g.step_pitch());
        let Some(step) = step else { break };
        if !plays.contains(&step.play) { continue; }
        println!("=== play {}", step.play);
        for c in ch {
            println!("t {:.3}..{:.3} holder {} from ({:.1},{:.1}) action {} base {} through {} sel {:?}", c.t, c.until, c.holder, c.from.x, c.from.y, c.action, c.base, c.through, c.selected_option);
            for r in &c.runners { println!("   runner {} start {} s {:.1} v {:.1} goal(seen) {} intended {} out {} scored {}", r.id, r.start, r.s, r.speed, r.goal, r.intended_goal, r.out, r.scored); }
            for o in &c.options { println!("   opt {:?}", o); }
        }
    }
}
