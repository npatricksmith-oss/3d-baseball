//! Diagnostic: the mean primary lead and lead at the release by base, over every pitch with a
//! runner on, for comparison with Statcast's lead distances (Savant basestealing leaderboard).
//! `-- [games] [set]`. Batter's hand taken as right; runner speed the league's.
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let games = a.first().copied().unwrap_or(100);
    let set = a.get(1).copied().unwrap_or(0);
    let sh = bb_agents::running::ShuffleParams::default();
    let at_release = sh.at(0.0).0;
    let mut sum = [0.0f64; 4];
    let mut n = [0u64; 4];
    for i in 0..games {
        let mut g = bb_game::game::Game::new(set * 1_000_003 + i, false);
        loop {
            let st = g.st.clone();
            let sizes = bb_game::live::lead_sizes(&st, bb_observe::Hand::Right, |_| bb_agents::running::LEAGUE_TOP_SPEED_MPS);
            for b in 1..=3u8 {
                if st.bases[b as usize - 1].is_some() {
                    sum[b as usize] += bb_agents::running::primary_lead_m(b, sizes[b as usize]);
                    n[b as usize] += 1;
                }
            }
            if g.step_pitch().is_none() {
                break;
            }
        }
    }
    let ft = 0.3048;
    for b in 1..=3 {
        let p = sum[b] / n[b] as f64;
        println!("base {b}: pitches {} primary {:.2} m ({:.2} ft), at release {:.2} m ({:.2} ft)", n[b], p, p / ft, p + at_release, (p + at_release) / ft);
    }
}
