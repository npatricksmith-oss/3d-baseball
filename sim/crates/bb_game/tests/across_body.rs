//! Throwing across the body in whole games (observations "Fielding and throwing" B;
//! agent-models §5.5): the penalty is in the games, and the games stay deterministic.
use bb_game::game::simulate_game;

// Same seed, same game (digest and log), run to run and thread to thread, with the penalty in.
#[test]
fn games_with_the_across_penalty_replay_from_the_seed() {
    for seed in [3u64, 17] {
        let a = simulate_game(seed);
        let b = std::thread::spawn(move || simulate_game(seed)).join().unwrap();
        assert_eq!((a.digest, &a.log), (b.digest, &b.log));
    }
}

// It is small: a defense of average fielders still makes about the outs MLB's makes. The band is
// fixed, 0.06 either side of ours (0.737, 2026-12-25). MLB 2024: 0.702 outs per ball in play, or
// 0.734 without home runs (statsapi.mlb.com season totals: 129,349 outs, 41,197 of them
// strikeouts and 961 caught stealing, on 124,203 balls in play with 5,453 home runs).
#[test]
fn the_penalty_does_not_move_outs_per_ball_in_play_out_of_its_band() {
    let (mut bip, mut outs) = (0.0, 0.0);
    for seed in 0..24 {
        for b in simulate_game(seed).bip_detail {
            bip += 1.0;
            outs += b.outs as f64;
        }
    }
    let r = outs / bip;
    assert!((0.68..0.80).contains(&r), "outs per ball in play {r:.3}");
}
