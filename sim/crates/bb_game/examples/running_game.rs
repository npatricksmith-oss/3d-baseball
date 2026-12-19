//! cargo run --release -p bb_game --example running_game -- 100 0 [varied]
//! The second argument is the first actual game seed.
use bb_game::{game::Game, spec::average_spec};
use bb_math::{KeyedRng, Purpose, RngKey};

fn main() {
    let a: Vec<_> = std::env::args().collect();
    let n: u64 = a[1].parse().unwrap();
    let start: u64 = a[2].parse().unwrap();
    let varied = a.get(3).is_some_and(|v| v == "varied");
    let all: Vec<_> = std::thread::scope(|s| {
        let h: Vec<_> = (0..4)
            .map(|i| {
                s.spawn(move || {
                    let mut games = vec![];
                    for seed in start + n * i / 4..start + n * (i + 1) / 4 {
                        let mut g = if varied {
                            let mut spec = average_spec(seed);
                            for team in &mut spec.teams {
                                for p in &mut team.fielders {
                                    let mut r = KeyedRng::new(RngKey {
                                        game_seed: seed,
                                        play_index: 0,
                                        agent_id: p.who.player_id as u16,
                                        purpose: Purpose::RosterAbilities,
                                        sub_index: 51,
                                    });
                                    p.run_speed += 0.45 * r.truncated_normal(3.0);
                                    p.run_tau *= 1.0 + 0.08 * r.truncated_normal(3.0);
                                    p.delivery_s += 0.065 * r.truncated_normal(3.0);
                                }
                            }
                            Game::from_spec(seed, false, &spec).unwrap()
                        } else {
                            Game::new(seed, false)
                        };
                        while g.step_pitch().is_some() {}
                        let game = g.finish();
                        let b = bb_stats::box_score(&game.log).unwrap();
                        let book = bb_stats::game::game_book(&game.log).unwrap();
                        for side in 0..2 {
                            let bat = book.sides[side].batting_total();
                            let t = &b.teams[side];
                            assert_eq!((bat.sb, bat.cs, bat.pickoffs), (t.sb, t.cs, t.pickoffs), "seed {seed}");
                        }
                        let sb = b.teams.iter().map(|t| t.sb).sum::<u32>();
                        let cs = b.teams.iter().map(|t| t.cs).sum::<u32>();
                        let po = b.teams.iter().map(|t| t.pickoffs).sum::<u32>();
                        assert_eq!(po as usize, game.pickoffs.iter().filter(|p| p.out).count());
                        for p in game.pickoffs.iter().filter(|p| p.out) {
                            println!(
                                "picked off seed {seed} before {} base {} tag {:.3} touch {:.3}",
                                p.before_pitch, p.contest.base, p.contest.t_tag, p.contest.t_touch
                            );
                        }
                        let mut seconds = 0;
                        let (mut pop, mut leg) = (0.0, 0.0);
                        for (_, r) in &game.steals {
                            if r.from == 1 {
                                pop += r.pop_s;
                                leg += r.t_touch - r.t_break;
                                seconds += 1;
                            }
                        }
                        games.push((sb, cs, po, game.pickoffs.len(), seconds, pop, leg, game.steals.len()));
                    }
                    games
                })
            })
            .collect();
        h.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let (mut sb, mut cs, mut po, mut checks, mut throws, mut seconds, mut pop, mut leg) = (0, 0, 0, 0, 0, 0, 0.0, 0.0);
    for (s, c, p, q, k, x, y, t) in all {
        sb += s;
        cs += c;
        po += p;
        checks += q;
        seconds += k;
        pop += x;
        leg += y;
        throws += t;
    }
    println!(
        "{n} games {start} varied={varied} SB {sb} CS {cs} attempts/game {:.3} success {:.1}% pickoffs {po}/{checks} per game {:.3} throws to 3B {} throws to 2B {seconds} mean pop {:.3} mean break to 2B {:.3}",
        (sb + cs) as f64 / n as f64,
        100.0 * sb as f64 / (sb + cs) as f64,
        po as f64 / n as f64,
        throws - seconds,
        pop / seconds as f64,
        leg / seconds as f64
    );
}
