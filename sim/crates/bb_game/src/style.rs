//! A computer manager's own style (PLAN §10.4; agent-models §7): how soon he changes his
//! starter, how readily he uses his bench, when he walks a batter on purpose, when his infield
//! comes in, how boldly his runners go, and which signs he gives.
//!
//! The habits move the numbers of `crate::manager`'s rules. They never change what a manager may
//! do or can see. How far they move them is set so that clubs differ about as much as the 30
//! big-league clubs of 2024 (`analysis/retrosheet/manager_habits.py`,
//! docs/calibration/2026-12-24-manager-styles.md).

use bb_agents::running::AdvanceParams;

/// What one manager does his own way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Habits {
    /// Pitches more, or fewer, than usual that he gives a starter.
    pub starter_pitches: i32,
    /// Runs after which a starter comes out.
    pub starter_runs: u32,
    /// How much better a bench player must be, as a share of the usual edge.
    pub bench: f64,
    /// How much faster the batter's bat must be than the next batter's, m/s, before he walks him
    /// on purpose in a tight spot late in a game. `None`: he never does.
    pub walk_edge_mps: Option<f64>,
    /// Times the usual odds that his infield comes in for a runner on third (`crate::infield_in`).
    pub infield_in_odds: f64,
    /// Added to his runners' caution, in spreads of their doubt about the race.
    pub caution_z: f64,
    /// He gives signs before each pitch (`crate::signs`).
    pub signs: bool,
    /// How much faster the batter's bat must be than the next batter's, m/s, before he is
    /// pitched around with two out, first base open and a runner in scoring position.
    pub around_edge_mps: Option<f64>,
    /// How many times better than average a hitter must control his bat for a hit and run.
    /// `None`: he never calls one, as most big-league managers today hardly do.
    pub hit_and_run: Option<f64>,
    /// Times the usual odds that a hitter of his bunts (`crate::bunt`).
    pub bunt_odds: f64,
    /// From this inning his outfield plays deep with a lead of one, against the tying run.
    pub deep_from: Option<u8>,
}

impl Habits {
    /// The common calls only, with none of a manager's own: a game that is not between clubs.
    pub const COMMON: Habits = Habits {
        starter_pitches: 0,
        starter_runs: crate::manager::STARTER_RUNS,
        bench: 1.0,
        walk_edge_mps: None,
        infield_in_odds: 1.0,
        caution_z: 0.0,
        signs: false,
        around_edge_mps: None,
        hit_and_run: None,
        bunt_odds: 1.0,
        deep_from: None,
    };

    pub(crate) fn advance(&self, p: AdvanceParams) -> AdvanceParams {
        crate::tactics::more_careful(p, self.caution_z)
    }
}

/// The styles a club's manager can have. **Append-only:** stored in saves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Style {
    #[default]
    Balanced = 0,
    /// He takes his starter out early.
    QuickHook = 1,
    /// He leaves his starter in.
    TrustsStarters = 2,
    /// Pinch hitters, pinch runners and late gloves.
    UsesBench = 3,
    /// Runners take chances.
    BoldRunning = 4,
    /// Relievers before the starter tires, and no free bases.
    ByNumbers = 5,
    /// Starters and regulars stay in, and dangerous hitters are walked.
    OldSchool = 6,
}

impl Style {
    pub const ALL: [Style; 7] = [
        Style::Balanced,
        Style::QuickHook,
        Style::TrustsStarters,
        Style::UsesBench,
        Style::BoldRunning,
        Style::ByNumbers,
        Style::OldSchool,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Style::Balanced => "Balanced",
            Style::QuickHook => "Quick hook",
            Style::TrustsStarters => "Trusts his starters",
            Style::UsesBench => "Uses his bench",
            Style::BoldRunning => "Bold on the bases",
            Style::ByNumbers => "By the numbers",
            Style::OldSchool => "Old school",
        }
    }

    /// The sizes are [E], fitted to the spread between big-league clubs (module header).
    pub fn habits(self) -> Habits {
        let usual = Habits {
            walk_edge_mps: Some(1.5),
            signs: true,
            around_edge_mps: Some(1.8),
            deep_from: Some(9),
            ..Habits::COMMON
        };
        match self {
            Style::Balanced => usual,
            Style::QuickHook => Habits {
                starter_pitches: -12,
                starter_runs: 4,
                ..usual
            },
            Style::TrustsStarters => Habits {
                starter_pitches: 8,
                starter_runs: 6,
                ..usual
            },
            Style::UsesBench => Habits {
                bench: 0.5,
                ..usual
            },
            Style::BoldRunning => Habits {
                caution_z: -0.25,
                hit_and_run: Some(1.6),
                ..usual
            },
            Style::ByNumbers => Habits {
                starter_pitches: -6,
                bench: 0.75,
                walk_edge_mps: None,
                infield_in_odds: 0.4,
                bunt_odds: 0.4,
                around_edge_mps: Some(2.3),
                deep_from: None,
                ..usual
            },
            Style::OldSchool => Habits {
                starter_pitches: 6,
                bench: 1.25,
                walk_edge_mps: Some(1.0),
                infield_in_odds: 2.5,
                bunt_odds: 2.5,
                caution_z: 0.1,
                around_edge_mps: Some(1.3),
                hit_and_run: Some(1.6),
                deep_from: Some(8),
                ..usual
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::manager::should_pull;
    use crate::spec::{average_spec, simulate_spec};
    use crate::tactics::Infield;
    use bb_rules::PaResult;
    use bb_rules::subs::PlayerId;

    /// A game that waits for the first pitch, with these managers.
    fn game(managers: [Option<Style>; 2]) -> Game {
        let mut spec = average_spec(5);
        spec.teams[0].manager = managers[0];
        spec.teams[1].manager = managers[1];
        Game::from_spec(5, false, &spec).unwrap()
    }

    fn bat(g: &mut Game, player: PlayerId, mps: f64) {
        let staff = &mut g.staffs[0];
        let i = staff.member(player).unwrap();
        staff.members[i].spec.batter.bat_speed = mps;
    }

    /// The top of an inning with a dangerous hitter up, runners on these bases, and the home
    /// club ahead by `lead`.
    fn danger(style: Style, inning: u8, outs: u8, on: [bool; 3], lead: i32) -> Game {
        let mut g = game([None, Some(style)]);
        g.st.inning = inning;
        g.st.outs = outs;
        for runs in &mut g.st.runs_by_inning {
            runs.resize(inning as usize, 0);
        }
        g.st.runs_by_inning[usize::from(lead > 0)][0] = lead.unsigned_abs() as u8;
        g.st.bases = [6, 7, 8].map(|slot| Some(g.st.lineup[0][slot]));
        for (base, on) in on.into_iter().enumerate() {
            if !on {
                g.st.bases[base] = None;
            }
        }
        let order = g.st.lineups.as_ref().unwrap().sides[0].order;
        bat(&mut g, order[0], 34.0);
        bat(&mut g, order[1], 30.8);
        g
    }

    #[test]
    fn starters_leave_sooner_or_later() {
        let last = |style: Option<Style>| {
            let mut g = game([None, style]);
            (0..200).find(|&n| {
                g.staffs[1].work[0].pitches = n;
                should_pull(&g, 1)
            })
        };
        let usual = last(None).unwrap();
        assert_eq!(usual, crate::manager::STARTER_PITCHES);
        assert_eq!(last(Some(Style::Balanced)), Some(usual));
        assert!(last(Some(Style::QuickHook)).unwrap() < usual);
        assert!(last(Some(Style::TrustsStarters)).unwrap() > usual);
    }

    #[test]
    fn a_dangerous_hitter_is_walked_once_with_first_base_open() {
        let second = [false, true, false];
        let mut g = danger(Style::Balanced, 8, 1, second, 0);
        let (up, next) = (g.st.lineup[0][0], g.st.lineup[0][1]);
        let batter = g.batter_view();
        assert_eq!(g.managers_call(), batter);
        assert_eq!((g.st.batter, g.st.bases[0]), (next, Some(up)));
        assert_eq!(g.managers_call(), None, "the calls are made once");
        assert_eq!(g.play, 0, "no pitch was thrown");
        let walks = |g: &Game| {
            let walk = |e: &&bb_rules::Event| matches!(e, bb_rules::Event::PlateAppearanceEnded { result, .. } if *result == PaResult::IntentionalWalk);
            g.log.iter().filter(walk).count()
        };
        assert_eq!(walks(&g), 1);
        g.step_action();
        assert_eq!(walks(&g), 1);

        for (style, inning, outs, on, lead) in [
            (Style::ByNumbers, 8, 1, second, 0),
            (Style::Balanced, 8, 1, [true, true, false], 0),
            (Style::Balanced, 8, 1, [false; 3], 0),
            (Style::Balanced, 8, 0, second, 0),
            (Style::Balanced, 8, 1, second, 4),
            (Style::Balanced, 5, 2, second, 0),
        ] {
            let mut g = danger(style, inning, outs, on, lead);
            assert_eq!(g.managers_call(), None, "{style:?} {inning} {outs} {on:?}");
        }
        // Earlier in the game only a manager who likes walks gives this one.
        assert!(
            danger(Style::OldSchool, 5, 2, second, 0)
                .managers_call()
                .is_some()
        );
        // The same hitter, when a person or no club's manager is in the field.
        let mut g = danger(Style::Balanced, 8, 1, second, 0);
        g.person_manages(1);
        assert_eq!(g.managers_call(), None);
        let mut g = danger(Style::Balanced, 8, 1, second, 0);
        g.habits[1] = Habits::COMMON;
        assert_eq!(g.managers_call(), None);
    }

    /// The other manager sends up a pinch hitter who is dangerous himself, and then a runner
    /// for him.
    #[test]
    fn a_pinch_hitter_who_is_walked_is_the_one_named() {
        let mut g = danger(Style::Balanced, 8, 1, [false, true, false], 0);
        let sides = &g.st.lineups.as_ref().unwrap().sides[0];
        let (out, next) = (sides.order[0], sides.order[1]);
        let bench: Vec<_> = crate::manager::bench(&g, 0);
        bat(&mut g, out, 25.0);
        bat(&mut g, next, 25.0);
        for (i, player) in bench.iter().enumerate() {
            bat(&mut g, *player, 34.0);
            let staff = &mut g.staffs[0];
            let m = staff.member(*player).unwrap();
            staff.members[m].spec.run_speed += i as f64;
        }
        let walked = g.managers_call().expect("a walk");
        assert!(bench.contains(&walked.id) && walked.id != out);
    }

    #[test]
    fn the_infield_comes_in_for_a_runner_on_third() {
        // The share of games in which the infield, or its corners, come in for this batter.
        let share = |style, inning, on, lead| {
            let mut g = danger(style, inning, 1, on, lead);
            g.habits[1].walk_edge_mps = None;
            let came = (0..400).filter(|&seed| {
                g.seed = seed;
                crate::manager::manage(&mut g);
                g.tactics(1).field.infield != Infield::Auto
            });
            came.count() as f64 / 400.0
        };
        let third = [false, false, true];
        let usual = share(Style::Balanced, 2, third, 0);
        assert!((0.7..0.9).contains(&usual), "{usual}");
        assert!(share(Style::OldSchool, 2, third, 0) > usual);
        assert!(share(Style::ByNumbers, 2, third, 0) < usual);
        assert_eq!(share(Style::Balanced, 2, third, 4), 0.0);
        assert_eq!(share(Style::Balanced, 2, [false, true, false], 0), 0.0);
        // A person's infield comes in only when he says so.
        let mut g = danger(Style::Balanced, 8, 1, third, 0);
        g.person_manages(1);
        g.managers_call();
        assert_eq!(g.tactics(1).field.infield, Infield::Auto);
    }

    #[test]
    fn only_the_computers_runners_follow_its_manager() {
        let mut g = game([Some(Style::BoldRunning), None]);
        let bold = g.bold_or_careful();
        assert!(bold.caution_z < g.advance.caution_z);
        assert!(bold.first_to_third_z < g.advance.first_to_third_z);
        g.person_manages(0);
        assert_eq!(g.bold_or_careful().caution_z, g.advance.caution_z);
    }

    /// A viewer that asks for the managers' calls before each pitch sees the same game.
    #[test]
    fn asking_for_the_calls_first_changes_nothing() {
        let mut spec = average_spec(11);
        // Bats that differ, so that there is something to call.
        for team in &mut spec.teams {
            team.manager = Some(Style::OldSchool);
            for (i, p) in team.fielders.iter_mut().enumerate() {
                p.batter.bat_speed += if i % 2 == 0 { 2.0 } else { -2.0 };
            }
        }
        let mut calls = 0;
        for seed in 0..40 {
            if seed >= 3 && calls > 0 {
                break;
            }
            let mut g = Game::from_spec(seed, false, &spec).unwrap();
            while !g.finished() {
                let walked = g.managers_call();
                calls += usize::from(walked.is_some());
                let before = (g.st.batter, g.st.bases);
                if let Some(crate::running::Action::Pitch(p)) = g.step_action() {
                    assert_eq!(
                        p.batter, before.0,
                        "the calls were made before the snapshot"
                    );
                    assert!(walked.is_none() || before.1[0].is_some());
                }
            }
            let plain = simulate_spec(seed, &spec).unwrap();
            assert_eq!(g.finish().digest, plain.digest);
        }
        assert!(calls > 0, "nobody was walked");
    }
}
