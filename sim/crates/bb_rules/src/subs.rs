//! Substitutions and lineups (rules-spec §9; PLAN D17, M6).
//!
//! A side's lineup is who bats in each of the nine slots and who plays each of the nine
//! positions, by league player id. A **batch** of substitutions is applied at a decision point
//! (the ball dead, before a pitch) and judged on its end state (rules-spec §9.2). Legality:
//!
//! - a player who has left the game never comes back (OBR 5.10(d));
//! - a pinch hitter bats for the batter due up; a pinch runner takes an occupied base;
//! - the side in the field must end the batch with a complete defense: nine different
//!   players, each in the batting order (or, with the DH, the pitcher not in it);
//! - the DH is never lost (v1 rule [C], rules-spec §9.4): the pitcher may not bat, the DH may not
//!   take a position, and the pitcher may not move to another position;
//! - a starting pitcher faces his first batter to the end; a reliever faces three batters or
//!   finishes the half-inning before he may be removed (OBR 5.10(f), (g); D17). A reliever who
//!   begins a new half-inning (throws its first pitch) owes three batters or that half again
//!   (rules-spec §9.3 [C]). A half-inning's end satisfies any obligation.
//!
//! **Agent ids (interim, data-formats §2.1).** A substitute takes over the ids of the batting
//! slot and the position he enters: the batting id `side << 8 | slot` and the fielding id
//! `side << 8 | 0x80 | position`. So a pinch runner stands on the base under the same id, and
//! the rules engine's bases and batting order need no change. The [`Event::Substitution`]
//! events say which player is behind the ids from that moment.
//!
//! No randomness: every call is a function of the state and the command (D1).

use crate::state::{AgentId, Event, PlayState, RulesState, Status};

/// A league player id (data-formats §2.1).
pub type PlayerId = u32;

/// Position codes (data-formats §2.1).
pub const POS_P: u8 = 1;
pub const POS_DH: u8 = 10;
pub const POS_PH: u8 = 11;
pub const POS_PR: u8 = 12;

/// Why a batch was refused (rules-spec §9.6; data-formats `RejectReason`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubReject {
    /// Not at a decision point, a pinch hitter for the side in the field, a pinch runner
    /// for an empty base.
    IllegalNow,
    /// The pitcher still owes batters (D17), or a starter has not finished his first.
    ThreeBatterMinimum,
    /// Not on the side's bench, or already out of the game.
    PlayerUnavailable,
    /// The batch would lose the designated hitter.
    DhRule,
    /// The batch leaves the side's lineup or defense incomplete.
    LineupIncomplete,
    /// The game is not tracking lineups (built without [`Lineups`]).
    NotTracked,
}

/// One piece of a batch (rules-spec §9.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sub {
    /// Bats for the batter due up (mid-plate-appearance too: the count carries over).
    PinchHitter { player: PlayerId },
    /// Runs for the runner on `base` (1–3) and takes his batting slot.
    PinchRunner { base: u8, player: PlayerId },
    /// A new player takes `position` (1–9) and, if `slot` (0–8) is given, that batting slot.
    /// With the DH a pitcher who enters this way takes no slot.
    Defensive {
        player: PlayerId,
        position: u8,
        slot: Option<u8>,
    },
    /// A player in the game moves to `position`.
    Switch { player: PlayerId, position: u8 },
    /// A new pitcher; without the DH he also takes the old pitcher's batting slot.
    PitchingChange { player: PlayerId },
}

/// What the pitcher on the mound still owes (rules-spec §9.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Obligation {
    pub pitcher: PlayerId,
    /// The game's starting pitcher (owes only his first batter, D17 scope).
    pub starter: bool,
    /// Batters whose plate appearance ended with him on the mound in this stint.
    pub faced: u8,
    /// Batters he must face (1 for a starter, 3 for a reliever).
    pub need: u8,
    /// He may be removed.
    pub met: bool,
    /// A half-inning ended since he last pitched; the next pitch he throws starts a fresh
    /// obligation if he is a reliever.
    pub reset_pending: bool,
}

impl Obligation {
    fn new(pitcher: PlayerId, starter: bool) -> Self {
        Self {
            pitcher,
            starter,
            faced: 0,
            need: if starter { 1 } else { THREE_BATTER_MINIMUM },
            met: false,
            reset_pending: false,
        }
    }
}

/// Batters a reliever must face (OBR 5.10(g); D17).
pub const THREE_BATTER_MINIMUM: u8 = 3;

/// One side's lineup in the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideLineup {
    /// Who bats in each slot.
    pub order: [PlayerId; 9],
    /// Who plays each position (index = position − 1). While the side bats, a place may hold a
    /// player who has left the game (a pinch hitter took his slot); it must be filled before
    /// the side takes the field.
    pub field: [PlayerId; 9],
    /// The designated hitter, if the side uses one.
    pub dh: Option<PlayerId>,
    /// Players on the bench and in the bullpen who have not played.
    pub available: Vec<PlayerId>,
    /// Players who have left the game, in order.
    pub removed: Vec<PlayerId>,
    /// Each player who has played, in order of entry (the starters first).
    pub appeared: Vec<PlayerId>,
    pub ob: Obligation,
}

impl SideLineup {
    /// A side at the start of a game. `dh`: the player in `order` who does not field.
    pub fn new(
        order: [PlayerId; 9],
        field: [PlayerId; 9],
        dh: Option<PlayerId>,
        available: Vec<PlayerId>,
    ) -> Self {
        let mut appeared: Vec<PlayerId> = order.to_vec();
        appeared.extend(field.iter().filter(|p| !order.contains(p)));
        Self {
            order,
            field,
            dh,
            available,
            removed: Vec::new(),
            appeared,
            ob: Obligation::new(field[0], true),
        }
    }

    pub fn pitcher(&self) -> PlayerId {
        self.field[0]
    }

    /// Players in the game now: the batting order, and the pitcher who does not bat.
    pub fn in_game(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.order.iter().copied().chain(
            self.field
                .iter()
                .copied()
                .filter(|p| !self.order.contains(p) && !self.removed.contains(p)),
        )
    }

    pub fn slot_of(&self, p: PlayerId) -> Option<usize> {
        self.order.iter().position(|&x| x == p)
    }

    pub fn position_of(&self, p: PlayerId) -> Option<u8> {
        self.field.iter().position(|&x| x == p).map(|i| i as u8 + 1)
    }

    /// Positions held by a player who has left the game: they must be filled before the side
    /// takes the field.
    pub fn open_positions(&self) -> Vec<u8> {
        (0..9)
            .filter(|&i| self.removed.contains(&self.field[i]))
            .map(|i| i as u8 + 1)
            .collect()
    }

    /// Players in the batting order who play no position and are not the DH (pinch hitters
    /// and runners still to be given a place).
    pub fn without_position(&self) -> Vec<PlayerId> {
        self.order
            .iter()
            .copied()
            .filter(|p| !self.field.contains(p) && Some(*p) != self.dh)
            .collect()
    }

    /// The side can take the field: nine different players in the field, each batting (the
    /// pitcher excepted with the DH), and every batter fielding (the DH excepted).
    pub fn complete(&self) -> bool {
        let distinct = (0..9).all(|i| (0..i).all(|j| self.field[i] != self.field[j]));
        let in_game = self.field.iter().all(|p| !self.removed.contains(p));
        let fits = match self.dh {
            Some(dh) => {
                !self.order.contains(&self.field[0])
                    && !self.field.contains(&dh)
                    && self.order.contains(&dh)
                    && self.field[1..].iter().all(|p| self.order.contains(p))
            }
            None => self.field.iter().all(|p| self.order.contains(p)),
        };
        distinct && in_game && fits
    }

    /// The pitcher may leave the mound now (rules-spec §9.3).
    pub fn pitcher_removable(&self) -> bool {
        self.ob.met
    }
}

/// Both sides' lineups, kept by the rules state (index 0 away, 1 home).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lineups {
    pub sides: [SideLineup; 2],
}

impl Lineups {
    /// Follow the obligations through one step's events (`half` is the half-inning when the
    /// fact arrived; `faces_batter`: the fact was a pitch's delivery or an intentional walk).
    pub(crate) fn observe(&mut self, mut fielding: usize, faces_batter: bool, events: &[Event]) {
        if faces_batter {
            let ob = &mut self.sides[fielding].ob;
            if ob.reset_pending {
                ob.reset_pending = false;
                if !ob.starter {
                    *ob = Obligation {
                        faced: 0,
                        need: THREE_BATTER_MINIMUM,
                        met: false,
                        ..*ob
                    };
                }
            }
        }
        for e in events {
            match e {
                Event::PlateAppearanceEnded { .. } => {
                    let ob = &mut self.sides[fielding].ob;
                    ob.faced = ob.faced.saturating_add(1);
                    if ob.faced >= ob.need {
                        ob.met = true;
                    }
                }
                Event::HalfInningEnded { .. } => {
                    let ob = &mut self.sides[fielding].ob;
                    ob.met = true;
                    ob.reset_pending = true;
                }
                Event::HalfInningStarted { half, .. } => fielding = 1 - half.batting(),
                _ => {}
            }
        }
    }
}

/// The batting slot (0–8) of an agent id in `st`'s batting order.
fn slot_of_agent(st: &RulesState, side: usize, id: AgentId) -> Option<usize> {
    st.lineup[side].iter().position(|&a| a == id)
}

/// Check a batch for `side` against the state, without applying it. Returns the side's
/// lineup after the batch and the events it would log.
pub fn check(
    st: &RulesState,
    side: usize,
    batch: &[Sub],
) -> Result<(SideLineup, Vec<Event>), SubReject> {
    let lineups = st.lineups.as_ref().ok_or(SubReject::NotTracked)?;
    if st.status != Status::InProgress || st.play != PlayState::Dead || side > 1 {
        return Err(SubReject::IllegalNow);
    }
    let batting = st.half.batting();
    let start = &lineups.sides[side];
    let mut end = start.clone();
    let mut events = Vec::new();
    let new_player = |end: &SideLineup, p: PlayerId| -> Result<(), SubReject> {
        if start.available.contains(&p) && !end.in_game().any(|x| x == p) {
            Ok(())
        } else {
            Err(SubReject::PlayerUnavailable)
        }
    };
    for sub in batch {
        match *sub {
            Sub::PinchHitter { player } => {
                if side != batting {
                    return Err(SubReject::IllegalNow);
                }
                new_player(&end, player)?;
                let slot = st.next_up[side];
                let out = end.order[slot];
                let pos = if end.dh == Some(out) {
                    end.dh = Some(player);
                    POS_DH
                } else {
                    POS_PH
                };
                end.order[slot] = player;
                events.push(Event::Substitution {
                    side: side as u8,
                    out_player: out,
                    in_player: player,
                    position: pos,
                    slot: slot as u8 + 1,
                    pitching_change: false,
                });
            }
            Sub::PinchRunner { base, player } => {
                if side != batting || !(1..=3).contains(&base) {
                    return Err(SubReject::IllegalNow);
                }
                let id = st.bases[base as usize - 1].ok_or(SubReject::IllegalNow)?;
                let slot = slot_of_agent(st, side, id).ok_or(SubReject::IllegalNow)?;
                new_player(&end, player)?;
                let out = end.order[slot];
                let pos = if end.dh == Some(out) {
                    end.dh = Some(player);
                    POS_DH
                } else {
                    POS_PR
                };
                end.order[slot] = player;
                events.push(Event::Substitution {
                    side: side as u8,
                    out_player: out,
                    in_player: player,
                    position: pos,
                    slot: slot as u8 + 1,
                    pitching_change: false,
                });
            }
            Sub::Defensive {
                player,
                position,
                slot,
            } => {
                if !(1..=9).contains(&position) || slot.is_some_and(|s| s > 8) {
                    return Err(SubReject::LineupIncomplete);
                }
                new_player(&end, player)?;
                let out = match slot {
                    Some(s) => {
                        let o = end.order[s as usize];
                        if end.dh == Some(o) {
                            return Err(SubReject::DhRule);
                        }
                        end.order[s as usize] = player;
                        o
                    }
                    None => end.field[position as usize - 1],
                };
                end.field[position as usize - 1] = player;
                events.push(Event::Substitution {
                    side: side as u8,
                    out_player: out,
                    in_player: player,
                    position,
                    slot: slot.map_or(0, |s| s + 1),
                    pitching_change: position == POS_P,
                });
            }
            Sub::Switch { player, position } => {
                if !(1..=9).contains(&position) || !end.in_game().any(|x| x == player) {
                    return Err(SubReject::PlayerUnavailable);
                }
                if end.dh == Some(player) {
                    return Err(SubReject::DhRule);
                }
                let out = end.field[position as usize - 1];
                end.field[position as usize - 1] = player;
                let slot = end.slot_of(player).map_or(0, |s| s as u8 + 1);
                events.push(Event::Substitution {
                    side: side as u8,
                    out_player: out,
                    in_player: player,
                    position,
                    slot,
                    pitching_change: position == POS_P,
                });
            }
            Sub::PitchingChange { player } => {
                new_player(&end, player)?;
                let out = end.field[0];
                let slot = if end.dh.is_none() {
                    match end.slot_of(out) {
                        Some(s) => {
                            end.order[s] = player;
                            s as u8 + 1
                        }
                        None => 0,
                    }
                } else {
                    0
                };
                end.field[0] = player;
                events.push(Event::Substitution {
                    side: side as u8,
                    out_player: out,
                    in_player: player,
                    position: POS_P,
                    slot,
                    pitching_change: true,
                });
            }
        }
    }
    // Who left: a batter no longer in the order, or a player who does not bat (the pitcher
    // with the DH) no longer in the field.
    let mut left: Vec<PlayerId> = start
        .order
        .iter()
        .copied()
        .filter(|p| !end.order.contains(p))
        .collect();
    left.extend(start.field.iter().copied().filter(|p| {
        !start.order.contains(p)
            && !start.removed.contains(p)
            && !end.field.contains(p)
            && !end.order.contains(p)
    }));
    let now: Vec<PlayerId> =
        end.order
            .iter()
            .copied()
            .chain(end.field.iter().copied().filter(|p| {
                !end.order.contains(p) && !left.contains(p) && !start.removed.contains(p)
            }))
            .collect();
    // Nine different batters.
    if (0..9).any(|i| (0..i).any(|j| end.order[i] == end.order[j])) {
        return Err(SubReject::LineupIncomplete);
    }
    // The DH is never lost (rules-spec §9.4 v1): the pitcher does not bat, the DH does not
    // field, the pitcher does not move to another position.
    if end.dh.is_some() {
        let old_p = start.field[0];
        if end.order.contains(&end.field[0])
            || end.dh.is_some_and(|d| end.field.contains(&d))
            || end.field[1..].contains(&old_p)
        {
            return Err(SubReject::DhRule);
        }
    }
    // The pitcher's obligation: a change of the man on the mound while his side is in the
    // field (rules-spec §9.3).
    let mound_changed = end.field[0] != start.field[0];
    if mound_changed && side != batting && !start.pitcher_removable() {
        return Err(SubReject::ThreeBatterMinimum);
    }
    // The side in the field must end complete; the side at bat may leave places open (they
    // are filled before it takes the field), but no player may hold two of them.
    let placed: Vec<PlayerId> = end
        .field
        .iter()
        .copied()
        .filter(|p| !left.contains(p) && !start.removed.contains(p))
        .collect();
    if (0..placed.len()).any(|i| (0..i).any(|j| placed[i] == placed[j])) {
        return Err(SubReject::LineupIncomplete);
    }
    for p in &left {
        end.removed.push(*p);
        end.available.retain(|x| x != p);
    }
    for p in &now {
        if !end.appeared.contains(p) {
            end.appeared.push(*p);
            end.available.retain(|x| x != p);
        }
    }
    if side != batting && !end.complete() {
        return Err(SubReject::LineupIncomplete);
    }
    if mound_changed {
        end.ob = Obligation::new(end.field[0], false);
    }
    Ok((end, events))
}

/// Apply a batch for `side` (rules-spec §9.2): checked as a whole, applied whole or not at
/// all. Returns the `Substitution` events to log.
pub fn substitute(
    st: &mut RulesState,
    side: usize,
    batch: &[Sub],
) -> Result<Vec<Event>, SubReject> {
    let (end, events) = check(st, side, batch)?;
    st.lineups.as_mut().expect("checked").sides[side] = end;
    Ok(events)
}

/// The side about to take the field has a complete defense (rules-spec §9.2: until it does,
/// play may not go on, `LineupIncomplete`).
pub fn ready(st: &RulesState) -> Result<(), SubReject> {
    let Some(l) = st.lineups.as_ref() else {
        return Ok(());
    };
    let fielding = 1 - st.half.batting();
    if l.sides[fielding].complete() {
        Ok(())
    } else {
        Err(SubReject::LineupIncomplete)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{Half, Input};
    use crate::step;

    /// Away 1–9 bat, field: pitcher 9 bats ninth (no DH). Home uses a DH: 109 bats ninth and
    /// does not field; pitcher 110. Benches: away 20–29, home 120–129.
    fn game() -> RulesState {
        let mut st = RulesState::default_fixture();
        let away = SideLineup::new(
            core::array::from_fn(|i| i as u32 + 1),
            [9, 2, 3, 4, 5, 6, 7, 8, 1],
            None,
            (20..30).collect(),
        );
        let home = SideLineup::new(
            core::array::from_fn(|i| 101 + i as u32),
            [110, 102, 103, 104, 105, 106, 107, 108, 101],
            Some(109),
            (120..130).collect(),
        );
        st.lineups = Some(Box::new(Lineups {
            sides: [away, home],
        }));
        step(&mut st, &Input::StartGame);
        st
    }

    /// A plate appearance that ends in a strikeout: three pitches, three called strikes.
    fn strikeout(st: &mut RulesState) {
        for _ in 0..3 {
            step(st, &Input::PitchDelivered { t: 0.0 });
            step(
                st,
                &Input::PitchCrossed {
                    t: 0.4,
                    in_zone: true,
                    bounced: false,
                },
            );
            step(
                st,
                &Input::SwingMeasured {
                    t: 0.45,
                    swung: false,
                },
            );
        }
    }

    fn walk(st: &mut RulesState) {
        for _ in 0..4 {
            step(st, &Input::PitchDelivered { t: 0.0 });
            step(
                st,
                &Input::PitchCrossed {
                    t: 0.4,
                    in_zone: false,
                    bounced: false,
                },
            );
            step(
                st,
                &Input::SwingMeasured {
                    t: 0.45,
                    swung: false,
                },
            );
        }
    }

    #[test]
    fn a_starter_faces_his_first_batter_and_a_reliever_three() {
        let mut st = game();
        // Top 1: home pitches. The starter may not leave before his first batter is done.
        assert_eq!(
            substitute(&mut st, 1, &[Sub::PitchingChange { player: 120 }]),
            Err(SubReject::ThreeBatterMinimum)
        );
        strikeout(&mut st);
        let ev = substitute(&mut st, 1, &[Sub::PitchingChange { player: 120 }]).unwrap();
        assert_eq!(
            ev,
            vec![Event::Substitution {
                side: 1,
                out_player: 110,
                in_player: 120,
                position: 1,
                slot: 0,
                pitching_change: true
            }]
        );
        // The reliever owes three batters.
        walk(&mut st);
        assert_eq!(
            substitute(&mut st, 1, &[Sub::PitchingChange { player: 121 }]),
            Err(SubReject::ThreeBatterMinimum)
        );
        walk(&mut st);
        assert_eq!(
            substitute(&mut st, 1, &[Sub::PitchingChange { player: 121 }]),
            Err(SubReject::ThreeBatterMinimum)
        );
        walk(&mut st);
        assert!(substitute(&mut st, 1, &[Sub::PitchingChange { player: 121 }]).is_ok());
        // The removed starter and reliever cannot come back.
        strikeout(&mut st);
        strikeout(&mut st);
        strikeout(&mut st);
        assert_eq!(st.half, Half::Bottom);
        assert_eq!(
            substitute(&mut st, 1, &[Sub::PitchingChange { player: 110 }]),
            Err(SubReject::PlayerUnavailable)
        );
    }

    #[test]
    fn a_reliever_who_opens_a_half_with_an_intentional_walk_owes_two_more_batters() {
        let mut st = game();
        strikeout(&mut st);
        substitute(&mut st, 1, &[Sub::PitchingChange { player: 120 }]).unwrap();
        for _ in 0..5 {
            strikeout(&mut st);
        }
        assert_eq!(st.half, Half::Top);
        let change = [Sub::PitchingChange { player: 121 }];
        assert!(check(&st, 1, &change).is_ok(), "his last half satisfied it");
        crate::intentional_walk(&mut st);
        assert_eq!(
            check(&st, 1, &change).err(),
            Some(SubReject::ThreeBatterMinimum)
        );
        // The walk stays in the count when he then pitches.
        walk(&mut st);
        assert_eq!(
            check(&st, 1, &change).err(),
            Some(SubReject::ThreeBatterMinimum)
        );
        walk(&mut st);
        assert!(check(&st, 1, &change).is_ok());
    }

    #[test]
    fn the_end_of_a_half_inning_satisfies_the_reliever_and_a_new_half_starts_another() {
        let mut st = game();
        strikeout(&mut st);
        substitute(&mut st, 1, &[Sub::PitchingChange { player: 120 }]).unwrap();
        strikeout(&mut st);
        strikeout(&mut st);
        // He faced two; the half ended. He may be removed between innings…
        assert_eq!(st.half, Half::Bottom);
        assert!(check(&st, 1, &[Sub::PitchingChange { player: 121 }]).is_ok());
        // …and once he throws the first pitch of his next half he owes three again.
        strikeout(&mut st);
        strikeout(&mut st);
        strikeout(&mut st);
        assert_eq!(st.half, Half::Top);
        step(&mut st, &Input::PitchDelivered { t: 0.0 });
        step(
            &mut st,
            &Input::PitchCrossed {
                t: 0.4,
                in_zone: true,
                bounced: false,
            },
        );
        step(
            &mut st,
            &Input::SwingMeasured {
                t: 0.45,
                swung: false,
            },
        );
        assert_eq!(
            check(&st, 1, &[Sub::PitchingChange { player: 121 }]).err(),
            Some(SubReject::ThreeBatterMinimum)
        );
    }

    #[test]
    fn pinch_hitters_runners_and_the_dh() {
        let mut st = game();
        // A pinch hitter only for the side at bat, for the batter due up.
        assert_eq!(
            check(&st, 1, &[Sub::PinchHitter { player: 120 }]).err(),
            Some(SubReject::IllegalNow)
        );
        let ev = substitute(&mut st, 0, &[Sub::PinchHitter { player: 20 }]).unwrap();
        assert_eq!(
            ev[0],
            Event::Substitution {
                side: 0,
                out_player: 1,
                in_player: 20,
                position: POS_PH,
                slot: 1,
                pitching_change: false
            }
        );
        walk(&mut st);
        // A pinch runner for him on first, then nobody on second.
        assert_eq!(
            check(
                &st,
                0,
                &[Sub::PinchRunner {
                    base: 2,
                    player: 21
                }]
            )
            .err(),
            Some(SubReject::IllegalNow)
        );
        substitute(
            &mut st,
            0,
            &[Sub::PinchRunner {
                base: 1,
                player: 21,
            }],
        )
        .unwrap();
        assert_eq!(st.lineups.as_ref().unwrap().sides[0].order[0], 21);
        // Player 1, the right fielder, left the game: right field must be filled before the
        // away side takes the field.
        assert_eq!(
            st.lineups.as_ref().unwrap().sides[0].open_positions(),
            vec![9]
        );
        strikeout(&mut st);
        strikeout(&mut st);
        strikeout(&mut st);
        assert_eq!(st.half, Half::Bottom);
        assert_eq!(ready(&st), Err(SubReject::LineupIncomplete));
        // The pinch runner stays in the game in right field.
        substitute(
            &mut st,
            0,
            &[Sub::Switch {
                player: 21,
                position: 9,
            }],
        )
        .unwrap();
        assert_eq!(ready(&st), Ok(()));
        // The home DH: a pinch hitter for him becomes the DH; the DH may not field; the
        // pitcher may not bat.
        assert_eq!(
            check(
                &st,
                1,
                &[Sub::Switch {
                    player: 109,
                    position: 7
                }]
            )
            .err(),
            Some(SubReject::DhRule)
        );
        assert_eq!(
            check(
                &st,
                1,
                &[Sub::Defensive {
                    player: 120,
                    position: 1,
                    slot: Some(0)
                }]
            )
            .err(),
            Some(SubReject::DhRule)
        );
        let home = &st.lineups.as_ref().unwrap().sides[1];
        assert_eq!(home.dh, Some(109));
    }

    #[test]
    fn without_the_dh_a_new_pitcher_takes_the_old_ones_slot_and_a_double_switch_is_one_batch() {
        let mut st = game();
        for _ in 0..3 {
            strikeout(&mut st);
        }
        // Bottom 1: away pitches (player 9, bats ninth; plays position 1).
        strikeout(&mut st);
        let ev = substitute(&mut st, 0, &[Sub::PitchingChange { player: 22 }]).unwrap();
        assert_eq!(
            ev[0],
            Event::Substitution {
                side: 0,
                out_player: 9,
                in_player: 22,
                position: 1,
                slot: 9,
                pitching_change: true
            }
        );
        // A double switch: the next reliever bats in the right fielder's (player 1) slot 1,
        // and a new right fielder bats ninth.
        walk(&mut st);
        walk(&mut st);
        walk(&mut st);
        let ev = substitute(
            &mut st,
            0,
            &[
                Sub::Defensive {
                    player: 23,
                    position: 1,
                    slot: Some(0),
                },
                Sub::Defensive {
                    player: 24,
                    position: 9,
                    slot: Some(8),
                },
            ],
        )
        .unwrap();
        assert_eq!(ev.len(), 2);
        let away = &st.lineups.as_ref().unwrap().sides[0];
        assert!(away.complete());
        assert_eq!(
            (away.order[0], away.order[8], away.field[0], away.field[8]),
            (23, 24, 23, 24)
        );
        assert_eq!(away.removed, vec![9, 1, 22]);
        // Leaving a hole in the field while in the field is refused.
        assert_eq!(
            check(
                &st,
                0,
                &[Sub::Switch {
                    player: 24,
                    position: 7
                }]
            )
            .err(),
            Some(SubReject::LineupIncomplete)
        );
    }
}
