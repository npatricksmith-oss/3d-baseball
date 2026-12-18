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

// It is small: a defense of average fielders still makes about the outs it did (a fixed band
// that the unpenalised build, 0.797 outs per ball in play over 1,000 seeds, sits inside).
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
    assert!((0.74..0.86).contains(&r), "outs per ball in play {r:.3}");
}
