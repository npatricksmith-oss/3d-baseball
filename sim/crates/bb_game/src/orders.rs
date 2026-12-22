//! Orders from a person who manages one side (PLAN §10; first version: pitching changes).
//!
//! A person's side keeps the computer manager for every call except the pitching change
//! (`crate::manager`). An order is made at a decision point, before the next pitch, and the
//! rules engine judges it as it judges the computer's (`bb_rules::subs`). What the person sees
//! is what a manager sees: names, roles, pitch counts and tiredness in words, never a number
//! for a hidden ability.

use crate::bench::Job;
use crate::game::Game;
use crate::spec::{PenRole, PlayerSpec};
use bb_agents::fatigue::F0;
use bb_observe::Hand;
use bb_rules::subs::{PlayerId, Sub, SubReject};

/// The pitcher on the mound, as his manager sees him.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoundView {
    pub id: PlayerId,
    pub name: String,
    pub pitches: u32,
    pub batters: u32,
    pub runs: u32,
    pub condition: &'static str,
}

/// A pitcher who can still come in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PenView {
    pub id: PlayerId,
    pub name: String,
    pub throws: &'static str,
    pub role: &'static str,
    pub condition: &'static str,
    pub pitches_yesterday: u16,
}

fn condition(fatigue: f64) -> &'static str {
    // His pitches start to suffer at F0.
    if fatigue < 0.5 * F0 {
        "Fresh"
    } else if fatigue < F0 {
        "Working"
    } else if fatigue < crate::manager::PULL_FATIGUE {
        "Tiring"
    } else {
        "Tired"
    }
}

fn carried(p: &PlayerSpec) -> f64 {
    p.load.residual / p.stamina.max(1.0)
}

/// Why the rules refused a pitching change, for the person.
fn refusal(r: SubReject) -> &'static str {
    match r {
        SubReject::ThreeBatterMinimum => {
            "Your pitcher must stay in. A starter must finish his first batter. A reliever must face three batters or finish the half-inning."
        }
        SubReject::PlayerUnavailable => "That pitcher is not available.",
        SubReject::IllegalNow => "You can change pitchers only between pitches.",
        SubReject::DhRule | SubReject::LineupIncomplete | SubReject::NotTracked => {
            "The rules do not allow that change."
        }
    }
}

impl Game {
    /// A person makes this side's pitching changes from now on.
    pub fn person_manages(&mut self, side: usize) {
        self.person[side] = true;
    }

    pub fn mound_view(&self, side: usize) -> MoundView {
        let staff = &self.staffs[side];
        let work = staff.on_mound();
        MoundView {
            id: work.player_id,
            name: staff.members[staff.arm.member].spec.who.full_name(),
            pitches: work.pitches,
            batters: work.batters,
            runs: work.runs,
            condition: condition(staff.arm.fatigue()),
        }
    }

    /// The pitchers who can still enter, the bullpen first and then the resting starters.
    pub fn pen_view(&self, side: usize) -> Vec<PenView> {
        let Some(lineups) = &self.st.lineups else {
            return Vec::new();
        };
        let mut pen: Vec<_> = self.staffs[side]
            .members
            .iter()
            .filter_map(|m| match m.job {
                Job::Pen(role)
                    if lineups.sides[side]
                        .available
                        .contains(&m.spec.who.player_id) =>
                {
                    Some((role, &m.spec))
                }
                _ => None,
            })
            .collect();
        pen.sort_by_key(|(role, _)| *role == PenRole::Spare);
        pen.into_iter()
            .map(|(role, p)| PenView {
                id: p.who.player_id,
                name: p.who.full_name(),
                throws: if p.who.throws == Hand::Left { "L" } else { "R" },
                role: match role {
                    PenRole::Closer => "Closer",
                    PenRole::Setup => "Setup",
                    PenRole::Middle => "Middle",
                    PenRole::Long => "Long",
                    PenRole::Spare => "Starter",
                },
                condition: condition(carried(p)),
                pitches_yesterday: p.load.pitches[0],
            })
            .collect()
    }

    /// Why the pitcher cannot be changed at this decision point, if he cannot.
    pub fn pitcher_must_stay(&self, side: usize) -> Option<&'static str> {
        let owes = self.st.half.batting() != side
            && self
                .st
                .lineups
                .as_ref()
                .is_some_and(|l| !l.sides[side].pitcher_removable());
        owes.then(|| refusal(SubReject::ThreeBatterMinimum))
    }

    /// Bring in `player` from the bullpen before the next pitch. A repeat of an order that is
    /// already carried out changes nothing.
    pub fn order_pitcher(&mut self, side: usize, player: PlayerId) -> Result<(), &'static str> {
        if self.finished() {
            return Err("The game is over.");
        }
        if self.staffs[side].on_mound().player_id == player {
            return Ok(());
        }
        if !self.pen_view(side).iter().any(|p| p.id == player) {
            return Err(refusal(SubReject::PlayerUnavailable));
        }
        self.substitute(side, &[Sub::PitchingChange { player }])
            .map_err(refusal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Play on until the side in the field is `side` and its pitcher may leave.
    fn until_removable(g: &mut Game, side: usize) {
        while g.st.half.batting() == side || g.pitcher_must_stay(side).is_some() {
            g.step_action().expect("the game goes on");
        }
    }

    #[test]
    fn only_the_person_changes_his_pitcher() {
        let mut computer_changes = 0;
        for seed in 0..4 {
            let mut g = Game::new(seed, false);
            g.person_manages(1);
            while g.step_action().is_some() {}
            assert_eq!(g.staff(1).work.len(), 1, "nobody else took him out");
            computer_changes += g.staff(0).work.len() - 1;
        }
        assert!(computer_changes > 0, "the computer runs the other side");
    }

    #[test]
    fn an_order_obeys_the_rules_and_a_repeat_changes_nothing() {
        let mut g = Game::new(3, false);
        g.person_manages(1);
        let pen = g.pen_view(1);
        assert!(!pen.is_empty() && pen.iter().all(|p| p.condition == "Fresh"));
        // The starter owes his first batter.
        assert!(g.pitcher_must_stay(1).is_some());
        assert!(g.order_pitcher(1, pen[0].id).is_err());
        assert!(
            g.order_pitcher(1, g.pen_view(0)[0].id).is_err(),
            "not our player"
        );
        until_removable(&mut g, 1);
        g.order_pitcher(1, pen[0].id).unwrap();
        assert_eq!(g.mound_view(1).id, pen[0].id);
        assert_eq!(g.mound_view(1).pitches, 0);
        g.order_pitcher(1, pen[0].id).unwrap();
        assert_eq!(g.staff(1).work.len(), 2);
        assert!(!g.pen_view(1).iter().any(|p| p.id == pen[0].id));
        // Now he owes three batters or the rest of the half.
        assert!(g.order_pitcher(1, pen[1].id).is_err());
        while g.step_action().is_some() {}
        assert!(g.res.warnings.is_empty(), "{:?}", g.res.warnings);
    }

    #[test]
    fn the_same_orders_give_the_same_game() {
        let play = || {
            let mut g = Game::new(8, false);
            g.person_manages(1);
            until_removable(&mut g, 1);
            let id = g.pen_view(1)[0].id;
            g.order_pitcher(1, id).unwrap();
            while g.step_action().is_some() {}
            g.finish().digest
        };
        assert_eq!(play(), play());
    }
}
