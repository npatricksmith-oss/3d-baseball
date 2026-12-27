//! Orders from a person who manages one side (PLAN §10): pitching changes, pinch hitters and
//! runners, fielders, intentional walks and steal signs. What he tells his players to try is in
//! `crate::tactics`. He can also let the computer manage.
//!
//! The computer manager still fills open positions for him (`crate::manager`). An order is made
//! at a decision point, before the next pitch, and the rules engine judges it as it judges the computer's (`bb_rules::subs`). What the person sees
//! is what a manager sees: names, roles, pitch counts and tiredness in words, never a number
//! for a hidden ability.

use crate::bench::Job;
use crate::game::Game;
use crate::roster::POSITION_CODE;
use crate::spec::{PenRole, PlayerSpec};
use bb_agents::fatigue::F0;
use bb_agents::running::{LEAGUE_TOP_SPEED_MPS, OnThePitch};
use bb_observe::Hand;
use bb_rules::subs::{PlayerId, SideLineup, Sub, SubReject};
use bb_rules::{AgentId, Event, PlayState};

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
    pub warmth: crate::bullpen::Warmth,
}

/// The sign a manager gives his runners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StealSign {
    /// The runners decide.
    #[default]
    Free,
    /// Go on the next pitch. A throw over does not use it up.
    Steal,
    /// Go on the next pitch, while the batter swings at whatever comes.
    HitAndRun,
    /// Do not try to steal, until the sign changes. A runner still goes with a full-count pitch
    /// when he must run on any batted ball.
    Hold,
}

/// A hitter or runner as his manager sees him: words, never a hidden number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerView {
    pub id: PlayerId,
    pub name: String,
    pub bats: &'static str,
    pub position: &'static str,
    pub bat: &'static str,
    pub speed: &'static str,
    /// How much ground he covers for his own position.
    pub glove: &'static str,
}

/// Three words for an ability around the league average.
fn word(value: f64, average: f64, edge: f64, words: [&'static str; 3]) -> &'static str {
    if value >= average + edge {
        words[0]
    } else if value <= average - edge {
        words[2]
    } else {
        words[1]
    }
}

/// The league average `BatSpeed`, m/s (`BatterAttrs::default`).
const AVERAGE_BAT_MPS: f64 = 32.0;

fn view(p: &PlayerSpec) -> PlayerView {
    PlayerView {
        id: p.who.player_id,
        name: p.who.full_name(),
        bats: match p.who.bats {
            bb_observe::Bats::Left => "L",
            bb_observe::Bats::Right => "R",
            bb_observe::Bats::Switch => "S",
        },
        position: p.who.position_code(),
        bat: word(
            p.batter.bat_speed,
            AVERAGE_BAT_MPS,
            0.5 * crate::manager::PH_EDGE_MPS,
            ["Quick bat", "Average bat", "Slow bat"],
        ),
        speed: word(
            p.run_speed,
            LEAGUE_TOP_SPEED_MPS,
            0.5 * crate::manager::PR_EDGE_MPS,
            ["Fast", "Average speed", "Slow"],
        ),
        glove: {
            use crate::manager::range;
            // A designated hitter is compared with an outfielder.
            let own = (p.who.position as usize).clamp(1, 9) - 1;
            word(
                range(&p.fielder),
                range(&crate::play::FielderAttrs::average(own)),
                0.5 * crate::manager::DEF_EDGE,
                ["Good range", "Average range", "Poor range"],
            )
        },
    }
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

/// How a pitcher feels before he throws a pitch today, in words.
pub fn morning_condition(p: &PlayerSpec) -> &'static str {
    condition(carried(p))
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
        SubReject::IllegalNow => "You can make changes only between pitches.",
        SubReject::DhRule | SubReject::LineupIncomplete | SubReject::NotTracked => {
            "The rules do not allow that change."
        }
    }
}

impl Game {
    /// A person manages this side from now on.
    pub fn person_manages(&mut self, side: usize) {
        if !std::mem::replace(&mut self.person[side], true) {
            self.take_over_pen(side);
            // The computer's signs were for one pitch.
            self.signs[side] = StealSign::Free;
            self.board.sides[side] = Default::default();
        }
    }

    /// The computer manages this side from now on. A person can take over again.
    pub fn computer_manages(&mut self, side: usize) {
        self.person[side] = false;
        self.signs[side] = StealSign::Free;
        self.board.sides[side] = Default::default();
        self.board.throw_to = None;
        self.pens[side].empty();
    }

    /// Nothing has happened yet in this half-inning.
    pub fn at_half_start(&self) -> bool {
        crate::manager::at_half_start(self)
    }

    /// The runs `side` leads by.
    pub fn lead(&self, side: usize) -> i32 {
        let s = self.st.score();
        s[side] as i32 - s[1 - side] as i32
    }

    /// What the bench coach would do now for `side`, in words.
    pub fn advice(&self, side: usize) -> Option<String> {
        let name = |id| self.player(side, id).map(|p| p.who.full_name());
        let wait = |id| self.warmth(side, id).wait;
        let change = crate::manager::advice(self, side).iter().find_map(|sub| {
            Some(match *sub {
                Sub::PitchingChange { player } => {
                    // The computer picks as if every reliever were ready.
                    let pen = self.pen_view(side);
                    let ready = pen.iter().find(|p| p.warmth.wait == 0).map(|p| p.id);
                    let throwing = pen.iter().find(|p| p.warmth.throwing).map(|p| p.id);
                    let best = if wait(player) == 0 {
                        Some(player)
                    } else {
                        ready
                    };
                    match (best, throwing) {
                        (Some(id), _) => format!("Bring in {}.", name(id)?),
                        (None, Some(id)) => format!("Bring in {} when he is ready.", name(id)?),
                        (None, None) => {
                            format!(
                                "Your pitcher should come out. Have {} warm up.",
                                name(player)?
                            )
                        }
                    }
                }
                Sub::PinchHitter { player } => {
                    format!(
                        "Let {} bat for {}.",
                        name(player)?,
                        self.batter_view()?.name
                    )
                }
                Sub::PinchRunner { base, player } => format!(
                    "Let {} run for {}.",
                    name(player)?,
                    self.runner_on(base)?.who.full_name()
                ),
                Sub::Defensive {
                    player, position, ..
                } => format!(
                    "Put {} in at {}.",
                    name(player)?,
                    POSITION_CODE[position as usize - 1]
                ),
                Sub::Switch { .. } => return None,
            })
        });
        change.or_else(|| {
            let id = self.time_to_warm_up(side)?;
            Some(format!("Have {} start to warm up.", name(id)?))
        })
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
            condition: if staff.arm.cold > 0.0 {
                "Not loose yet"
            } else {
                condition(staff.arm.fatigue())
            },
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
                warmth: self.warmth(side, p.who.player_id),
            })
            .collect()
    }

    /// Why the pitcher cannot be changed at this decision point, if he cannot.
    pub fn pitcher_must_stay(&self, side: usize) -> Option<&'static str> {
        let owes = self.st.half.batting() != side
            && !self.mound_open(side)
            && self
                .st
                .lineups
                .as_ref()
                .is_some_and(|l| !l.sides[side].pitcher_removable());
        owes.then(|| refusal(SubReject::ThreeBatterMinimum))
    }

    /// A pinch hitter batted for the pitcher, and `side` is now in the field without one.
    fn mound_open(&self, side: usize) -> bool {
        self.st.half.batting() != side
            && self
                .st
                .lineups
                .as_ref()
                .is_some_and(|l| l.sides[side].open_positions().contains(&1))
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
        let mut batch = crate::manager::fill_open_places(self, side, Some(player));
        if !self.mound_open(side) {
            batch.push(Sub::PitchingChange { player });
        }
        self.substitute(side, &batch).map_err(refusal)?;
        self.enter_from_pen(side, player);
        Ok(())
    }

    /// The defense `side` takes the field with: open places as the computer would fill them.
    fn defense_of(&self, side: usize) -> Option<SideLineup> {
        if self.st.half.batting() == side {
            return None;
        }
        let fills = crate::manager::fill_open_places(self, side, None);
        bb_rules::subs::check(&self.st, side, &fills)
            .ok()
            .map(|(lineup, _)| lineup)
    }

    /// The fielders of `side` at positions 2 to 9, while it is in the field.
    pub fn field_view(&self, side: usize) -> Vec<(u8, PlayerView)> {
        let Some(l) = self.defense_of(side) else {
            return Vec::new();
        };
        (2..=9)
            .filter_map(|pos| Some((pos, view(self.player(side, l.field[pos as usize - 1])?))))
            .collect()
    }

    fn order_field(
        &mut self,
        side: usize,
        position: u8,
        order: impl FnOnce(&SideLineup) -> Result<Vec<Sub>, &'static str>,
    ) -> Result<(), &'static str> {
        if self.finished() {
            return Err("The game is over.");
        }
        if self.st.half.batting() == side {
            return Err("Your club is at bat.");
        }
        if !(2..=9).contains(&position) {
            return Err("That is not a fielder's position.");
        }
        let l = self
            .defense_of(side)
            .ok_or(refusal(SubReject::LineupIncomplete))?;
        let subs = order(&l)?;
        if subs.is_empty() {
            return Ok(());
        }
        let mut batch = crate::manager::fill_open_places(self, side, None);
        batch.extend(subs);
        self.substitute(side, &batch).map_err(refusal)
    }

    /// Put `player` from the bench in at `position`. He takes the batting place of the man who
    /// leaves. A repeat changes nothing.
    pub fn order_fielder(
        &mut self,
        side: usize,
        player: PlayerId,
        position: u8,
    ) -> Result<(), &'static str> {
        let free = self.bench_view(side).iter().any(|p| p.id == player);
        self.order_field(side, position, |l| {
            let out = l.field[position as usize - 1];
            if out == player {
                return Ok(Vec::new());
            }
            if !free || l.in_game().any(|p| p == player) {
                return Err("That player is not available.");
            }
            Ok(vec![Sub::Defensive {
                player,
                position,
                slot: l.slot_of(out).map(|s| s as u8),
            }])
        })
    }

    /// Move `player`, who is in the field, to `position`. The man there takes his place. A
    /// repeat changes nothing.
    pub fn order_switch(
        &mut self,
        side: usize,
        player: PlayerId,
        position: u8,
    ) -> Result<(), &'static str> {
        self.order_field(side, position, |l| {
            let out = l.field[position as usize - 1];
            if out == player {
                return Ok(Vec::new());
            }
            let from = l
                .position_of(player)
                .filter(|&p| p != 1)
                .ok_or("That player is not one of your fielders.")?;
            Ok(vec![
                Sub::Switch { player, position },
                Sub::Switch {
                    player: out,
                    position: from,
                },
            ])
        })
    }

    fn player(&self, side: usize, id: PlayerId) -> Option<&PlayerSpec> {
        let staff = &self.staffs[side];
        staff.member(id).map(|m| &staff.members[m].spec)
    }

    /// The player at bat.
    pub fn batter_view(&self) -> Option<PlayerView> {
        let side = self.st.half.batting();
        let l = self.st.lineups.as_ref()?;
        self.player(side, l.sides[side].order[self.st.next_up[side]])
            .map(view)
    }

    /// The runners, with their bases, first base first.
    pub fn runners_view(&self) -> Vec<(u8, PlayerView)> {
        (1..=3)
            .filter_map(|base| Some((base, view(self.runner_on(base)?))))
            .collect()
    }

    fn runner_on(&self, base: u8) -> Option<&PlayerSpec> {
        let side = self.st.half.batting();
        let agent: AgentId = (*self.st.bases.get(base.checked_sub(1)? as usize)?)?;
        let slot = self.st.lineup[side].iter().position(|&a| a == agent)?;
        self.player(side, self.st.lineups.as_ref()?.sides[side].order[slot])
    }

    /// The bench players who can still enter.
    pub fn bench_view(&self, side: usize) -> Vec<PlayerView> {
        let Some(l) = &self.st.lineups else {
            return Vec::new();
        };
        // The computer may be about to send one of them in to fill an open place.
        let field = self.defense_of(side);
        let entering = |id| field.as_ref().is_some_and(|f| f.in_game().any(|p| p == id));
        self.staffs[side]
            .members
            .iter()
            .filter(|m| {
                let id = m.spec.who.player_id;
                m.job == Job::Bench && l.sides[side].available.contains(&id) && !entering(id)
            })
            .map(|m| view(&m.spec))
            .collect()
    }

    fn bench_player(&self, side: usize, player: PlayerId) -> Result<(), &'static str> {
        if self.finished() {
            Err("The game is over.")
        } else if self.st.half.batting() != side {
            Err("Your club is in the field.")
        } else if !self.bench_view(side).iter().any(|p| p.id == player) {
            Err("That player is not available.")
        } else {
            Ok(())
        }
    }

    /// Send `player` up to bat for the man at bat. A repeat changes nothing.
    pub fn order_hitter(&mut self, side: usize, player: PlayerId) -> Result<(), &'static str> {
        if self.st.half.batting() == side && self.batter_view().is_some_and(|b| b.id == player) {
            return Ok(());
        }
        self.bench_player(side, player)?;
        self.substitute(side, &[Sub::PinchHitter { player }])
            .map_err(refusal)
    }

    /// Send `player` in to run for the man on `base`. A repeat changes nothing.
    pub fn order_runner(
        &mut self,
        side: usize,
        base: u8,
        player: PlayerId,
    ) -> Result<(), &'static str> {
        let on = self.runner_on(base).map(|p| p.who.player_id);
        if self.st.half.batting() == side && on == Some(player) {
            return Ok(());
        }
        self.bench_player(side, player)?;
        if on.is_none() {
            return Err("No runner is on that base.");
        }
        self.substitute(side, &[Sub::PinchRunner { base, player }])
            .map_err(refusal)
    }

    /// Why `side` cannot walk the batter on purpose now, if it cannot.
    pub fn cannot_walk(&self, side: usize) -> Option<&'static str> {
        if self.finished() {
            Some("The game is over.")
        } else if self.st.half.batting() == side {
            Some("Your club is at bat.")
        } else if self.st.play != PlayState::Dead {
            Some("You can order a walk only between pitches.")
        } else if self.st.bases.iter().all(Option::is_some) {
            // The rules allow it. A run (or a walk-off) with no play to show is not built.
            Some("You cannot walk a batter on purpose with the bases full.")
        } else {
            None
        }
    }

    /// Walk `batter` on purpose. No pitch is thrown. The order names the batter, so a repeat
    /// never walks the next one too.
    pub fn order_walk(&mut self, side: usize, batter: PlayerId) -> Result<(), &'static str> {
        if let Some(why) = self.cannot_walk(side) {
            return Err(why);
        }
        if self.batter_view().is_none_or(|b| b.id != batter) {
            return Err("That batter is no longer up.");
        }
        let batch = crate::manager::fill_open_places(self, side, None);
        if !batch.is_empty() {
            self.substitute(side, &batch).map_err(refusal)?;
        }
        self.walk_batter(side);
        Ok(())
    }

    /// `side` walks the batter who is up on purpose.
    pub(crate) fn walk_batter(&mut self, side: usize) {
        let ev = bb_rules::intentional_walk(&mut self.st);
        self.pending_rules.extend(ev.iter().cloned());
        self.log.extend(ev);
        let events: Vec<Event> = std::mem::take(&mut self.pending_rules);
        self.credit_events(side, &events);
        crate::eventlog::write_action(
            &mut self.writer,
            self.play + (self.res.pickoffs.len() + self.walks.len()) as u32,
            self.play,
            ((side as u16) << 8) | 0x81,
            None,
            &events,
            None,
            &[],
        );
        self.walks.push(self.play);
        self.checks = 0;
        self.expire_tactics(false);
    }

    pub fn steal_sign(&self, side: usize) -> StealSign {
        self.signs[side]
    }

    /// Why nobody can steal on the next pitch, if nobody can.
    pub fn cannot_steal(&self, side: usize) -> Option<&'static str> {
        let [first, second, third] = self.st.bases.map(|b| b.is_some());
        if self.finished() {
            Some("The game is over.")
        } else if self.st.half.batting() != side {
            Some("Your club is in the field.")
        } else if third && (second || !first) {
            Some("Your runner on third would have to steal home, and your runners do not try that.")
        } else if !first && !second {
            Some("No runner is on base.")
        } else {
            None
        }
    }

    pub fn order_sign(&mut self, side: usize, sign: StealSign) -> Result<(), &'static str> {
        if matches!(sign, StealSign::Steal | StealSign::HitAndRun)
            && let Some(why) = self.cannot_steal(side)
        {
            return Err(why);
        }
        self.signs[side] = sign;
        Ok(())
    }

    /// Apply the batting side's sign to what the runners chose for themselves. `mask` has a bit
    /// for each occupied base.
    pub(crate) fn obey_sign(&self, mask: u8, going: &mut [OnThePitch; 4], delay: &mut bool) {
        let st = &self.st;
        match self.signs[st.half.batting()] {
            StealSign::Free => {}
            // Every runner on first or second goes. With both on it is a double steal.
            // With a man on third the runner on first goes alone.
            StealSign::Steal | StealSign::HitAndRun if mask & 4 == 0 || mask == 5 => {
                *delay = false;
                for (k, go) in going.iter_mut().enumerate().take(3).skip(1) {
                    if mask & (1 << (k - 1)) != 0 {
                        *go = OnThePitch::Go;
                    }
                }
            }
            StealSign::Steal | StealSign::HitAndRun => {}
            StealSign::Hold => {
                *delay = false;
                for (k, go) in going.iter_mut().enumerate().skip(1) {
                    let forced = st.bases[..k].iter().all(Option::is_some);
                    *go = bb_agents::running::on_the_pitch(st.outs, st.balls, st.strikes, forced);
                }
            }
        }
    }

    /// A pitch was thrown to `side`: its steal sign is used up.
    pub(crate) fn sign_used(&mut self, side: usize) {
        if matches!(self.signs[side], StealSign::Steal | StealSign::HitAndRun) {
            self.signs[side] = StealSign::Free;
        }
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

    /// Play whole games with a person on `side` and call `act` at every moment that is `ready`.
    /// Returns each finished game with its number of such moments; at least one must exist.
    fn at_every(
        side: usize,
        ready: impl Fn(&Game) -> bool,
        act: impl FnMut(&mut Game),
    ) -> Vec<(crate::game::GameResult, u32)> {
        at_every_in(6, side, ready, act)
    }

    /// [`at_every`] over the first `seeds` games, for a rarer moment.
    fn at_every_in(
        seeds: u64,
        side: usize,
        ready: impl Fn(&Game) -> bool,
        mut act: impl FnMut(&mut Game),
    ) -> Vec<(crate::game::GameResult, u32)> {
        let games: Vec<_> = (0..seeds)
            .map(|seed| {
                let mut g = Game::new(seed, true);
                g.person_manages(side);
                let mut moments = 0;
                while !g.finished() {
                    if ready(&g) {
                        act(&mut g);
                        moments += 1;
                    }
                    g.step_action();
                }
                assert!(g.res.warnings.is_empty(), "{:?}", g.res.warnings);
                (g.finish(), moments)
            })
            .collect();
        assert!(games.iter().any(|(_, n)| *n > 0), "no such moment");
        games
    }

    #[test]
    fn a_pinch_hitter_and_a_pinch_runner_enter_once() {
        let ready = |g: &Game| {
            g.st.half.batting() == 0
                && g.runners_view().len() == 1
                && g.st.bases[0].is_some()
                && g.bench_view(0).len() >= 3
        };
        at_every(0, ready, |g| {
            let bench = g.bench_view(0);
            let (hitter, runner) = (bench[0].id, bench[1].id);
            for _ in 0..2 {
                g.order_hitter(0, hitter).unwrap();
                g.order_runner(0, 1, runner).unwrap();
            }
            assert_eq!(g.batter_view().unwrap().id, hitter);
            assert_eq!(g.runners_view()[0].1.id, runner);
            assert_eq!(g.bench_view(0).len(), bench.len() - 2);
            assert!(g.order_hitter(0, runner).is_err(), "he is on base");
            assert!(g.order_runner(0, 3, bench[2].id).is_err(), "nobody there");
            assert!(g.order_hitter(1, bench[2].id).is_err(), "not at bat");
        });
    }

    #[test]
    fn a_pitching_change_works_right_after_a_pinch_hitter_leaves_a_place_open() {
        // This game has no DH, so the open place may be the pitcher's own.
        let open = |g: &Game| {
            let l = &g.st.lineups.as_ref().unwrap().sides[0];
            g.st.half.batting() == 1
                && !l.open_positions().is_empty()
                && g.pitcher_must_stay(0).is_none()
        };
        let hits = |g: &Game| {
            g.st.half.batting() == 0
                && (g.st.outs, g.st.balls, g.st.strikes) == (2, 0, 0)
                && g.bench_view(0).len() > 1
                && g.pen_view(0).len() > 1
        };
        let (mut mound, mut other) = (0, 0);
        // (One place in nine is the pitcher's: enough games that some of them are.)
        at_every_in(
            30,
            0,
            |g| open(g) || hits(g),
            |g| {
                if hits(g) {
                    let id = g.bench_view(0)[0].id;
                    g.order_hitter(0, id).unwrap();
                    return;
                }
                if g.mound_open(0) {
                    mound += 1;
                } else {
                    other += 1;
                }
                // Not the one the computer would take.
                let id = g.pen_view(0).last().unwrap().id;
                g.order_pitcher(0, id).unwrap();
                assert_eq!(g.mound_view(0).id, id);
                assert!(g.pitcher_must_stay(0).is_some(), "he owes three batters");
            },
        );
        assert!(mound > 0 && other > 0, "{mound} {other}");
    }

    #[test]
    fn an_intentional_walk_reaches_the_box_score_and_the_book() {
        let ready =
            |g: &Game| g.st.half.batting() == 0 && g.st.balls == 1 && g.st.bases == [None; 3];
        let games = at_every(1, ready, |g| {
            let batter = g.batter_view().unwrap();
            let (pitches, faced) = (g.mound_view(1).pitches, g.mound_view(1).batters);
            g.order_walk(1, batter.id).unwrap();
            assert!(g.order_walk(1, batter.id).is_err(), "a repeat walks nobody");
            assert_eq!(g.runners_view()[0].1.id, batter.id);
            assert_ne!(g.batter_view().unwrap().id, batter.id);
            assert_eq!((g.st.balls, g.st.strikes), (0, 0));
            let mound = g.mound_view(1);
            assert_eq!((mound.pitches, mound.batters), (pitches, faced + 1));
            // The records so far, the walk included, are in the log at once.
            bb_stats::box_score(&g.log_through(u32::MAX)).unwrap();
        });
        for (r, walks) in games {
            let b = bb_stats::box_score(&r.log).unwrap();
            assert_eq!(b.teams[0].bb + b.teams[1].bb, r.bb);
            assert_eq!(
                b.teams[0].bb,
                b.pitching[1].iter().map(|p| p.bb).sum::<u32>()
            );
            let book = bb_stats::game::game_book(&r.log).unwrap();
            let drawn = |side: usize| -> u32 {
                let batters = &book.sides[side].batters;
                batters.iter().map(|x| x.lines[0].ibb).sum()
            };
            let charged = |side: usize| -> u32 {
                let pitchers = &book.sides[side].pitchers;
                pitchers.iter().map(|x| x.lines[0].ibb).sum()
            };
            assert_eq!((drawn(0), drawn(1)), (walks, 0));
            assert_eq!((charged(0), charged(1)), (0, walks));
            // The same men have them in both.
            for (side, lines) in b.batting.iter().enumerate() {
                for l in lines {
                    let batters = &book.sides[side].batters;
                    let x = batters
                        .iter()
                        .find(|x| x.who.player_id == l.player_id)
                        .unwrap();
                    assert_eq!((x.lines[0].pa, x.lines[0].bb), (l.pa, l.bb), "{}", l.name);
                }
            }
        }
    }

    #[test]
    fn a_new_pitcher_can_walk_his_first_batter_and_full_bases_refuse() {
        let ready = |g: &Game| {
            g.st.half.batting() == 0
                && g.pitcher_must_stay(1).is_none()
                && g.st.bases == [None; 3]
                && !g.pen_view(1).is_empty()
        };
        let games = at_every(1, ready, |g| {
            let reliever = g.pen_view(1)[0].id;
            g.order_pitcher(1, reliever).unwrap();
            for _ in 0..3 {
                assert!(g.pitcher_must_stay(1).is_some(), "he owes three batters");
                let up = g.batter_view().unwrap().id;
                g.order_walk(1, up).unwrap();
            }
            assert!(g.pitcher_must_stay(1).is_none(), "he has faced three");
            let up = g.batter_view().unwrap().id;
            assert!(g.order_walk(1, up).is_err());
        });
        for (r, relievers) in games {
            let book = bb_stats::game::game_book(&r.log).unwrap();
            let walked: Vec<_> = book.sides[1]
                .pitchers
                .iter()
                .map(|p| (p.who.player_id, p.lines[0].ibb))
                .filter(|(_, ibb)| *ibb > 0)
                .collect();
            assert_eq!(walked.len() as u32, relievers);
            let b = bb_stats::box_score(&r.log).unwrap();
            for (id, ibb) in walked {
                assert_eq!(ibb, 3);
                let p = b.pitching[1].iter().find(|p| p.player_id == id).unwrap();
                assert!(p.bb >= 3);
            }
        }
    }

    #[test]
    fn runners_obey_the_steal_sign() {
        let ready = |g: &Game| {
            g.st.half.batting() == 0
                && g.cannot_steal(0).is_none()
                && g.st.outs < 2
                && g.st.balls < 3
        };
        let mut used = 0;
        at_every(0, ready, |g| {
            g.order_sign(0, StealSign::Steal).unwrap();
            let going = g.plan().going;
            for (go, runner) in going[1..].iter().zip(&g.st.bases[..2]) {
                assert_eq!(*go == OnThePitch::Go, runner.is_some());
            }
            assert_eq!(going[3], OnThePitch::Shuffle, "nobody steals home");
            g.order_sign(0, StealSign::Hold).unwrap();
            assert!(g.plan().going.iter().all(|m| *m != OnThePitch::Go));
            assert!(g.order_sign(1, StealSign::Steal).is_err(), "in the field");
            g.order_sign(0, StealSign::Steal).unwrap();
            // A throw over may come first, and may end the chance.
            if matches!(g.step_action(), Some(crate::running::Action::Pitch(_))) {
                assert_eq!(g.steal_sign(0), StealSign::Free, "one pitch uses it up");
                used += 1;
            } else {
                assert_eq!(g.steal_sign(0), StealSign::Steal, "no pitch, still on");
            }
        });
        assert!(used > 0);
    }

    #[test]
    fn fielders_change_places_and_leave_for_bench_players() {
        let ready = |g: &Game| g.st.half.batting() == 1 && g.bench_view(0).len() > 1;
        let hits = |g: &Game| {
            g.st.half.batting() == 0
                && (g.st.outs, g.st.balls, g.st.strikes) == (2, 0, 0)
                && g.bench_view(0).len() > 2
                && g.batter_view().is_some_and(|b| b.id != g.mound_view(0).id)
        };
        let (mut replaced, mut after_a_hitter) = (0, 0);
        at_every(
            0,
            |g| ready(g) || hits(g),
            |g| {
                if hits(g) {
                    let id = g.bench_view(0)[0].id;
                    return g.order_hitter(0, id).unwrap();
                }
                let open = &g.st.lineups.as_ref().unwrap().sides[0].open_positions();
                if open.contains(&1) {
                    return; // He needs a new pitcher first.
                }
                let at = |g: &Game, pos: u8| g.field_view(0)[pos as usize - 2].1.id;
                let (left, right) = (at(g, 7), at(g, 9));
                for _ in 0..2 {
                    g.order_switch(0, left, 9).unwrap();
                    assert_eq!((at(g, 7), at(g, 9)), (right, left));
                }
                let new = g.bench_view(0)[0].id;
                for _ in 0..2 {
                    g.order_fielder(0, new, 7).unwrap();
                    assert_eq!((at(g, 7), at(g, 9)), (new, left));
                }
                assert!(!g.bench_view(0).iter().any(|p| p.id == new));
                assert!(g.order_fielder(0, right, 7).is_err(), "he has left");
                assert!(g.order_switch(0, right, 7).is_err(), "he has left");
                assert!(g.order_switch(0, left, 1).is_err(), "not the mound");
                assert!(g.order_fielder(1, new, 7).is_err(), "at bat");
                replaced += 1;
                after_a_hitter += usize::from(!open.is_empty());
            },
        );
        assert!(replaced > 0 && after_a_hitter > 0);
    }

    #[test]
    fn the_coach_says_what_the_computer_then_does() {
        let mut heard = 0;
        for seed in 0..4 {
            let mut g = Game::new(seed, false);
            g.person_manages(1);
            while !g.finished() {
                // A call to warm up comes before the computer does anything (`crate::bullpen`).
                let advice = g.advice(1).filter(|a| !a.contains("start to warm up"));
                if let Some(advice) = advice {
                    heard += 1;
                    let mut other = g.clone();
                    other.computer_manages(1);
                    let subs = other.log.len();
                    other.step_action();
                    let names: Vec<_> = other.log[subs..]
                        .iter()
                        .filter_map(|e| match e {
                            Event::Substitution {
                                side: 1, in_player, ..
                            } => Some(other.player(1, *in_player)?.who.full_name()),
                            _ => None,
                        })
                        .collect();
                    assert!(names.iter().any(|n| advice.contains(n)), "{advice}");
                }
                g.step_action();
            }
        }
        assert!(heard > 0);
    }

    #[test]
    fn a_runner_told_to_hold_never_steals() {
        for seed in 0..4 {
            let mut g = Game::new(seed, false);
            g.person_manages(0);
            g.order_sign(0, StealSign::Hold).unwrap();
            loop {
                let mine = g.st.half.batting() == 0;
                if mine && (g.st.balls, g.st.strikes) != (3, 2) {
                    assert!(g.plan().going.iter().all(|m| *m != OnThePitch::Go));
                }
                if g.step_action().is_none() {
                    break;
                }
            }
        }
    }
}
