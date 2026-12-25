//! Two whole clubs for a game that belongs to no league (the Three.js viewer's exhibitions).
//!
//! The clubs are a league of two: the same player generator, careers, draft, automatic
//! lineups and bullpens as any league, made from the exhibition's own seed. So its players
//! differ from one another exactly as league players do, and there is one player maker (D3).
//! The clubs are picked by the first Value weights ([`ValueModel::practice`]), so that the seed
//! of a saved play still gives the players it had.
//! Only the startup's last winters are left out ([`BootConfig::winters`]): they set the ages for
//! the seasons that follow, and here no season follows.

use crate::attr::{Attr, Attrs};
use crate::bootstrap::{BootConfig, Person};
use crate::lineup::ROTATION;
use crate::nationality::Nationality;
use crate::player::PlayerId;
use crate::role::Role;
use crate::schedule::ScheduleError;
use crate::scout::FogConfig;
use crate::season::League;
use crate::value::ValueModel;
use bb_game::spec::GameSpec;
use std::collections::BTreeMap;

/// The abilities to show, by the job they serve. **Only abilities a game uses:** an attribute
/// that `game_spec` leaves out (`Blocking`, `Composure`, …) would be a number with no effect.
pub const PITCHING: [Attr; 6] = [
    Attr::ArmSpeed,
    Attr::Command,
    Attr::SpinCapacity,
    Attr::Extension,
    Attr::DeliveryTime,
    Attr::Stamina,
];
pub const BATTING: [Attr; 8] = [
    Attr::BatSpeed,
    Attr::BatControl,
    Attr::Timing,
    Attr::QuickHands,
    Attr::Adjustability,
    Attr::Vision,
    Attr::SpinRecognition,
    Attr::Discipline,
];
pub const RUNNING: [Attr; 3] = [Attr::Speed, Attr::Acceleration, Attr::JumpRead];
pub const FIELDING: [Attr; 8] = [
    Attr::Reaction,
    Attr::Anticipation,
    Attr::ReadSkill,
    Attr::Agility,
    Attr::Hands,
    Attr::ArmStrength,
    Attr::ArmAccuracy,
    Attr::Transfer,
];

/// Both sides of an exhibition and the true record of everyone in it.
pub struct Exhibition {
    /// Away, then home, each with a designated hitter, a bench and a rested bullpen.
    pub spec: GameSpec,
    pub people: BTreeMap<PlayerId, Person>,
    pub countries: BTreeMap<PlayerId, Nationality>,
    /// The season the players' ages are counted in.
    pub season: i32,
}

/// The exhibition of this seed: the same seed always gives the same two clubs. The starters
/// share a place in their rotations, drawn by the seed, so not every game is ace against ace.
pub fn exhibition(seed: u64) -> Result<Exhibition, ScheduleError> {
    let boot = BootConfig {
        winters: 0,
        ..BootConfig::for_teams(2)
    };
    let league =
        League::with_startup(seed, 2, 2, FogConfig::off(), &boot, &ValueModel::practice())?;
    let turn = (seed % ROTATION as u64) as usize;
    let starters = [0, 1].map(|club: usize| league.lineups[club].starter(turn));
    let teams = [0, 1].map(|club: usize| {
        league.lineups[club].team_spec_full(
            ["Away", "Home"][club],
            &league.people,
            starters[club],
            league.people[&starters[1 - club]].player.throws,
            &league.active[club],
            &|_| Default::default(),
        )
    });
    let countries = league
        .people
        .iter()
        .map(|(id, p)| (*id, league.nationality(&p.player)))
        .collect();
    Ok(Exhibition {
        spec: GameSpec { teams, game_id: 0 },
        countries,
        people: league.people,
        season: league.season,
    })
}

/// A grade as it is shown: a whole number from 20 to 80 (agent-models §1.2).
pub fn shown(attrs: &Attrs, attr: Attr, role: Role) -> u8 {
    bb_agents::attributes::display_grade(attrs.grade(attr, role)).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use bb_game::game::Game;
    use std::collections::BTreeSet;

    fn everyone(e: &Exhibition) -> Vec<PlayerId> {
        e.spec
            .rosters()
            .teams
            .iter()
            .flat_map(|t| {
                t.all()
                    .chain(&t.extra)
                    .map(|p| p.player_id)
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn a_seed_gives_two_whole_clubs_and_the_same_ones_again() {
        for seed in [0, 1, 7, 42, u64::MAX] {
            let e = exhibition(seed).unwrap();
            e.spec.check().unwrap();
            let ids = everyone(&e);
            assert_eq!(ids.len(), 52, "two active rosters of 26");
            assert!(ids.iter().all(|id| e.people.contains_key(id)));
            let again = exhibition(seed).unwrap();
            assert_eq!(e.spec.rosters(), again.spec.rosters());
            assert!(ids.iter().all(|id| e.people[id] == again.people[id]));
            assert_ne!(
                e.spec.rosters(),
                exhibition(seed ^ 1).unwrap().spec.rosters()
            );
        }
    }

    /// The point of the module: the men on the field are not all the average player, in any
    /// ability that is shown.
    #[test]
    fn every_ability_shown_differs_from_man_to_man() {
        for seed in 0..4 {
            let e = exhibition(seed).unwrap();
            let ids = everyone(&e);
            for (attrs, pitchers) in [
                (&PITCHING[..], true),
                (&BATTING, false),
                (&RUNNING, false),
                (&FIELDING, false),
            ] {
                for &attr in attrs {
                    let grades: BTreeSet<u8> = ids
                        .iter()
                        .map(|id| &e.people[id])
                        .filter(|p| p.player.role.is_pitcher() == pitchers)
                        .map(|p| shown(&p.attrs, attr, p.player.role))
                        .collect();
                    assert!(
                        grades.len() >= 5,
                        "seed {seed}, {}: {grades:?}",
                        attr.name()
                    );
                    assert!(grades.iter().all(|g| (20..=80).contains(g)));
                }
            }
        }
    }

    #[test]
    fn the_game_plays_with_these_players_and_repeats() {
        let play = |seed| {
            let e = exhibition(seed).unwrap();
            let mut g = Game::from_spec(seed, true, &e.spec).unwrap();
            while !g.finished() && g.step_action().is_some() {}
            let r = g.finish();
            (r.runs, r.pitches)
        };
        for seed in 0..2 {
            assert_eq!(play(seed), play(seed));
        }
    }
}
