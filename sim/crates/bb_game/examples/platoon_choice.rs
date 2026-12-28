//! Replay the first qualifying decision per close game with and without a pinch hitter.
//! Both hitters have average attributes. Their hands and the game's actual bench matter.
//! cargo run --release -p bb_game --example platoon_choice -- 60
use bb_game::{game::Game, running::Action, spec::average_spec};
use bb_observe::Hand;

// Follow this plate appearance only, including throws over and a possible third out.
fn result(mut game: Game) -> (String, i32) {
    let side = game.st.half.batting();
    let lead = game.lead(side);
    let pitcher = game.mound_view(1 - side).id;
    let hitter = game.batter_view().unwrap().id;
    // Hold both managers' choices fixed until the batter is done.
    game.person_manages(side);
    game.person_manages(1 - side);
    while !game.finished() && game.st.half.batting() == side {
        assert_eq!(game.mound_view(1 - side).id, pitcher);
        assert_eq!(game.batter_view().unwrap().id, hitter);
        if let Some(Action::Pitch(p)) = game.step_action()
            && let Some(r) = p.scorer_ruling
        {
            return (format!("{:?}", r.outcome), game.lead(side) - lead);
        }
    }
    ("NoPA".into(), game.lead(side) - lead)
}

fn main() {
    let games = std::env::args()
        .nth(1)
        .map_or(60, |n| n.parse::<u64>().unwrap());
    println!("game,inning,side,lead,outs,runners,throws,keep,runs_keep,change,runs_change");
    for seed in 0..games {
        let spec = average_spec(seed);
        let mut game = Game::from_spec(seed, false, &spec).unwrap();
        while !game.finished() {
            let side = game.st.half.batting();
            if game.st.inning >= 7
                && (-1..=0).contains(&game.lead(side))
                && game.st.balls == 0
                && game.st.strikes == 0
                && game.managers_call().is_none()
                && !game.finished()
            {
                let team = &spec.teams[1 - side];
                let pitcher = game.mound_view(1 - side).id;
                let throws = team
                    .fielders
                    .iter()
                    .chain(team.bullpen.iter().map(|(p, _)| p))
                    .find(|p| p.who.player_id == pitcher)
                    .unwrap()
                    .who
                    .throws;
                let (same, other) = if throws == Hand::Left {
                    ("L", "R")
                } else {
                    ("R", "L")
                };
                let batter = game.batter_view().unwrap();
                if batter.bats == same
                    && !matches!(batter.position, "C" | "P")
                    && let Some(sub) = game
                        .bench_view(side)
                        .iter()
                        .find(|p| p.bats == other && p.position != "C")
                {
                    let mut changed = game.clone();
                    changed.order_hitter(side, sub.id).unwrap();
                    let (a, ra) = result(game.clone());
                    let (b, rb) = result(changed);
                    let runners: u8 = game
                        .runners_view()
                        .iter()
                        .map(|(base, _)| 1 << (base - 1))
                        .sum();
                    println!(
                        "{seed},{},{side},{},{},{runners},{same},{a},{ra},{b},{rb}",
                        game.st.inning,
                        game.lead(side),
                        game.st.outs
                    );
                    break;
                }
            }
            if game.step_action().is_none() {
                break;
            }
        }
    }
}
