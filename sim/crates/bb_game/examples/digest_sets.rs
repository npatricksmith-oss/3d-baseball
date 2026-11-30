//! Print the event-log digest of every game in the standard run's two seed sets, one line per
//! game, for a before/after comparison: `digest_sets > out.txt`, diff the two files. The sets
//! are the CLI's `games --n 300 --seed 0` and `--seed 1000` (real seeds `seed * 1_000_003 + i`).
//! Optional argument: games per set (default 300).
fn main() {
    let n: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(300);
    let threads = 8u64;
    for set in [0u64, 1000] {
        let base = set * 1_000_003;
        let mut lines: Vec<(u64, String)> = std::thread::scope(|sc| {
            let handles: Vec<_> = (0..threads)
                .map(|t| {
                    sc.spawn(move || {
                        let mut out = Vec::new();
                        let mut i = t;
                        while i < n {
                            let g = bb_game::game::simulate_game(base + i);
                            let hex: String = g.digest.iter().map(|b| format!("{b:02x}")).collect();
                            out.push((i, format!("set {set} game {i} seed {} {hex}", base + i)));
                            i += threads;
                        }
                        out
                    })
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        lines.sort();
        for (_, l) in lines {
            println!("{l}");
        }
    }
}
