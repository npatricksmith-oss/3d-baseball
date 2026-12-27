//! Standing orders (league-spec §3.1 item 5, §3.4 job 1). Both batting orders
//! share the field, DH and rotation. `Save::edit_lineup` can edit either order independently.
//!
//! The automatic rule:
//! 1. At each of the eight field positions the starter is the club's best hitter of that
//!    role by Value; if the club has none of that role, the best hitter left.
//! 2. The designated hitter is the best bat left (ValueModel::batting).
//! 3. Rank those nine separately against each throwing hand by projected batting runs.
//!    On a roster rebuild include that level's splits. The opposing starter picks
//!    the order once, even when a reliever later throws with the other hand.
//! 4. The rotation is the club's five best starting pitchers by Value, best first; the
//!    starter of the club's game number `n` (from 0) is rotation place `n mod 5`.
//!
//! A game also takes the club's **bench and bullpen** (PLAN M6; league-spec §3.1 item 5,
//! §10.2 item 2): the hitters at the level who are not in the lineup, and its pitchers outside
//! the rotation, each with a role from the automatic standing orders [C, first version]: the
//! best reliever by Value closes, the next two set up, the one with the most `Stamina` of the
//! rest is the long man, and the others pitch the middle innings. A manager can set the rotation
//! and the roles himself (`Save::set_pitching`). Today's starter and the rest
//! of the rotation do not relieve, except as `Spare`s the manager takes only when the pen is
//! used up. The AI manager (`bb_game::manager`) makes the calls.

use crate::attr::ATTR_COUNT;
use crate::bootstrap::Person;
use crate::game_spec::player_spec;
use crate::player::{PlayerId, TeamId};
use crate::role::Role;
use crate::scout::{Lens, View};
use crate::value::ValueModel;
use bb_game::spec::{PenRole, TeamSpec};
use bb_observe::{Bats, Hand};
use std::collections::BTreeMap;

pub const ROTATION: usize = 5;

/// A club's standing lineup: everything but today's starting pitcher.
#[derive(Clone, Debug, PartialEq)]
pub struct Lineup {
    /// The fielders at positions 2–9 (index 0 is the catcher).
    pub field: [PlayerId; 8],
    pub dh: PlayerId,
    /// First to ninth against a right-handed starter (also the default roster display).
    pub order: [PlayerId; 9],
    /// The same nine against a left-handed starter.
    pub vs_left: [PlayerId; 9],
    /// The starting pitchers in turn.
    pub rotation: Vec<PlayerId>,
    /// Each reliever's role, as the manager set it. Empty: the automatic roles.
    pub roles: BTreeMap<PlayerId, PenRole>,
    /// Each player's uniform number on this club.
    pub numbers: BTreeMap<PlayerId, u8>,
}

/// One player as the chooser sees him: his role and his grades (truth, or a scouted view).
pub struct Seen<'a> {
    pub id: PlayerId,
    pub role: Role,
    pub bats: Bats,
    pub grades: &'a [f64; ATTR_COUNT],
    pub pitches: usize,
    /// The uniform number he asks for.
    pub number: u8,
}

/// Uniform numbers for a club, in the order given: each player gets the number he asks for,
/// or the nearest free one ([`crate::shirts`]).
pub fn numbers(asks: impl Iterator<Item = (PlayerId, u8)>) -> BTreeMap<PlayerId, u8> {
    let mut used = [false; 100];
    let mut out = BTreeMap::new();
    for (id, ask) in asks {
        let n = crate::shirts::nearest_free(ask, &used);
        used[n as usize] = true;
        out.insert(id, n);
    }
    out
}

/// Opposite minus same side in runs/PA, measured on the sim's own non-switch
/// hitters (metrics-ledger, 2026-12-17). Only a ranking estimate, never a change
/// to the player or the pitch. Center the gap on the neutral batting grade.
fn matchup_bat(bat: f64, bats: Bats, hand: Hand) -> f64 {
    // Seed 42, 30 clubs, 20 games each. Convert wOBA to runs just as wRAA does.
    const GAP: f64 = (0.308673 - 0.290005) / 1.390717;
    let half = GAP * crate::statbook::EvidenceConfig::default().full_pa / 2.0;
    if bats.against(hand) == hand { bat - half } else { bat + half }
}

fn ranked(nine: [PlayerId; 9], score: impl Fn(PlayerId) -> f64) -> [PlayerId; 9] {
    let mut values = nine.map(|id| (id, score(id)));
    values.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    values.map(|(id, _)| id)
}

/// A player for the automatic choice: what he is worth in the field or on the mound, and with
/// the bat alone.
#[derive(Clone, Copy)]
pub(crate) struct Rated {
    pub id: PlayerId,
    pub role: Role,
    pub value: f64,
    pub bat: f64,
}

impl Rated {
    pub fn new(s: &Seen, model: &ValueModel) -> Rated {
        Rated {
            id: s.id,
            role: s.role,
            value: model.value(s.role, s.grades, s.pitches),
            bat: model.batting(s.grades),
        }
    }
}

/// The places in the field, in the order of [`Lineup::field`].
pub(crate) const FIELD: [Role; 8] = [
    Role::C,
    Role::B1,
    Role::B2,
    Role::B3,
    Role::SS,
    Role::LF,
    Role::CF,
    Role::RF,
];

/// Who plays where: the eight in the field, the DH and the starters, best first.
pub(crate) struct Jobs {
    pub field: [PlayerId; 8],
    pub dh: PlayerId,
    pub rotation: Vec<PlayerId>,
}

/// The players of the automatic lineup (the rule is in the module header). Ties go to the
/// lower player id. `None`: the club cannot field nine hitters and one starter.
pub(crate) fn auto_jobs(club: &[Rated]) -> Option<Jobs> {
    let best = |pool: &[Rated], score: fn(&Rated) -> f64| -> Option<PlayerId> {
        pool.iter().max_by(|a, b| score(a).total_cmp(&score(b)).then(b.id.cmp(&a.id))).map(|s| s.id)
    };
    let value = |s: &Rated| s.value;
    let bat = |s: &Rated| s.bat;
    // The rotation: the best starters, then the best other pitchers if there are fewer than
    // five starters (a farm club).
    let by_value =
        |v: &mut Vec<Rated>| v.sort_by(|a, b| b.value.total_cmp(&a.value).then(a.id.cmp(&b.id)));
    let mut starters: Vec<Rated> = club
        .iter()
        .copied()
        .filter(|s| s.role == Role::SP)
        .collect();
    by_value(&mut starters);
    starters.truncate(ROTATION);
    let mut spare: Vec<Rated> = club
        .iter()
        .copied()
        .filter(|s| s.role.is_pitcher() && !starters.iter().any(|x| x.id == s.id))
        .collect();
    by_value(&mut spare);
    while starters.len() < ROTATION && !spare.is_empty() {
        starters.push(spare.remove(0));
    }
    if starters.is_empty() {
        return None;
    }
    let mut hitters: Vec<Rated> = club
        .iter()
        .copied()
        .filter(|s| !s.role.is_pitcher())
        .collect();
    let mut field = [0; 8];
    let mut open = Vec::new();
    for (i, role) in FIELD.iter().enumerate() {
        let of_role: Vec<Rated> = hitters
            .iter()
            .copied()
            .filter(|s| s.role == *role)
            .collect();
        match best(&of_role, value) {
            Some(id) => {
                field[i] = id;
                hitters.retain(|s| s.id != id);
            }
            None => open.push(i),
        }
    }
    // A place nobody of that role can take goes to the best hitter left; a club short of
    // hitters (a farm club can have eight) uses the best bat among its spare pitchers
    // (league-spec §3.1 item 4: anyone plays anywhere).
    let mut next = |score: fn(&Rated) -> f64| -> Option<PlayerId> {
        let id = best(&hitters, score).or_else(|| best(&spare, bat))?;
        hitters.retain(|s| s.id != id);
        spare.retain(|s| s.id != id);
        Some(id)
    };
    for i in open {
        field[i] = next(value)?;
    }
    let dh = next(bat)?;
    Some(Jobs {
        field,
        dh,
        rotation: starters.iter().map(|s| s.id).collect(),
    })
}

/// The automatic lineup of a club: its players ([`auto_jobs`]), the batting order against
/// each hand and the shirt numbers.
pub fn auto_lineup(club: &[Seen], model: &ValueModel) -> Option<Lineup> {
    let rated: Vec<Rated> = club.iter().map(|s| Rated::new(s, model)).collect();
    let Jobs {
        field,
        dh,
        rotation,
    } = auto_jobs(&rated)?;
    let nine = core::array::from_fn(|i| if i == 8 { dh } else { field[i] });
    let order = |hand| {
        ranked(nine, |id| {
            let i = club
                .iter()
                .position(|s| s.id == id)
                .expect("selected hitter");
            matchup_bat(rated[i].bat, club[i].bats, hand)
        })
    };
    Some(Lineup {
        field,
        dh,
        order: order(Hand::Right),
        vs_left: order(Hand::Left),
        rotation,
        roles: BTreeMap::new(),
        numbers: numbers(club.iter().map(|s| (s.id, s.number))),
    })
}

/// The automatic lineup of a club as club `team`'s scouts see its players. With the fog off
/// this matches [`auto_lineup_of`] identically.
pub fn auto_lineup_seen(
    lens: &Lens,
    team: TeamId,
    club: &[PlayerId],
    model: &ValueModel,
) -> Option<Lineup> {
    let views: Vec<View<'_>> = club.iter().map(|id| lens.view(team, *id)).collect();
    let seen: Vec<Seen> = views
        .iter()
        .map(|v| Seen {
            id: v.player.id,
            role: v.player.role,
            bats: v.player.bats,
            grades: &v.grades,
            pitches: v.player.arsenal.len(),
            number: v.player.wants_number(),
        })
        .collect();
    auto_lineup(&seen, model)
}

/// The automatic lineup of a club from its players' truth (tests and labs).
pub fn auto_lineup_of(
    people: &BTreeMap<PlayerId, Person>,
    club: &[PlayerId],
    model: &ValueModel,
) -> Option<Lineup> {
    auto_lineup_seen(&Lens::truth(people, 0), 0, club, model)
}

/// Players on the active roster on a game day (league-spec §3.1 item 1), and how many of
/// them are pitchers in the automatic choice [C] (the rule allows 11 to 15 of each kind).
pub const ACTIVE: usize = 26;
pub const ACTIVE_PITCHERS: usize = 13;
/// To this age a player's growth depends on his playing time (league-spec §5.2 item 4).
pub const GROWING_AGE: i32 = 25;

/// The automatic active roster of a club as club `team`'s scouts see its players (league-spec
/// §5.6 item 6, §8). With the fog off this matches [`auto_active`] identically.
pub fn auto_active_seen(
    lens: &Lens,
    team: TeamId,
    club: &[PlayerId],
    lineup: &Lineup,
    model: &ValueModel,
    season: i32,
) -> Vec<PlayerId> {
    let mut active: Vec<PlayerId> = lineup
        .field
        .iter()
        .copied()
        .chain([lineup.dh])
        .chain(lineup.rotation.iter().copied())
        .collect();
    let values: BTreeMap<PlayerId, f64> = club
        .iter()
        .copied()
        .map(|id| {
            let v = lens.view(team, id);
            (
                id,
                model.value(v.player.role, &v.grades, v.player.arsenal.len()),
            )
        })
        .collect();
    let role = |id: &PlayerId| lens.player(*id).role;
    let growing = |id: &PlayerId| lens.player(*id).age(season) <= GROWING_AGE;
    let best_first = |ids: &mut Vec<PlayerId>| {
        ids.sort_by(|a, b| {
            growing(a)
                .cmp(&growing(b))
                .then(values[b].total_cmp(&values[a]))
                .then(a.cmp(b))
        })
    };
    let catchers = |a: &[PlayerId]| a.iter().filter(|id| role(id) == Role::C).count();
    if catchers(&active) < 2 {
        let mut spare: Vec<PlayerId> = club
            .iter()
            .copied()
            .filter(|id| role(id) == Role::C && !active.contains(id))
            .collect();
        best_first(&mut spare);
        active.extend(spare.first());
    }
    for pitchers in [true, false] {
        let want = if pitchers {
            ACTIVE_PITCHERS
        } else {
            ACTIVE - ACTIVE_PITCHERS
        };
        let have = active
            .iter()
            .filter(|id| role(id).is_pitcher() == pitchers)
            .count();
        let mut rest: Vec<PlayerId> = club
            .iter()
            .copied()
            .filter(|id| role(id).is_pitcher() == pitchers && !active.contains(id))
            .collect();
        best_first(&mut rest);
        active.extend(rest.into_iter().take(want.saturating_sub(have)));
    }
    active.sort_unstable();
    active
}

/// The automatic active roster of a club from its players' truth (league-spec §5.6 item 6:
/// "its best by Value within the shape"): the nine of the lineup and the rotation; a second
/// catcher; then the best pitchers and the best hitters left, to 13 of each. The rest of the
/// club is its farm. Returned in id order.
///
/// Places that do not play go to older players first [C]: a player of [`GROWING_AGE`] or
/// younger who is not in the lineup or the rotation is taken last, so he plays on the farm
/// and grows (league-spec §5.2 item 4). `season` gives the ages.
pub fn auto_active(
    people: &BTreeMap<PlayerId, Person>,
    club: &[PlayerId],
    lineup: &Lineup,
    model: &ValueModel,
    season: i32,
) -> Vec<PlayerId> {
    auto_active_seen(&Lens::truth(people, season), 0, club, lineup, model, season)
}

/// The batting order `order` for the nine players of `nine`: who is in both keeps his place,
/// and the new men take the open ones.
fn same_places(order: [PlayerId; 9], nine: [PlayerId; 9]) -> [PlayerId; 9] {
    let mut new = nine.into_iter().filter(|id| !order.contains(id));
    order.map(|id| {
        if nine.contains(&id) {
            id
        } else {
            new.next().expect("as many came as went")
        }
    })
}

impl crate::season::League {
    /// [`League::swap_levels`](crate::season::League::swap_levels), but the club's standing
    /// orders stay as its manager left them: the man called up takes the place of the man sent
    /// down. The farm club's orders are made again.
    pub fn call_up(
        &mut self,
        club: TeamId,
        up: PlayerId,
        down: PlayerId,
    ) -> Result<(), crate::farm::MoveError> {
        let before = self.lineups.get(club as usize).cloned();
        self.swap_levels(club, up, down)?;
        let line = &mut self.lineups[club as usize];
        if let Some(before) = before {
            *line = before.after_call_up(&self.people, up, down, line.clone());
        }
        Ok(())
    }

    /// Give a club the automatic orders of its active roster: the lineups, the rotation and the
    /// bullpen roles. `false`: there is no such club, or it cannot field a side.
    pub fn automatic_orders(&mut self, club: TeamId) -> bool {
        let c = club as usize;
        let model = ValueModel::first();
        let line = self
            .active
            .get(c)
            .and_then(|active| auto_lineup_seen(&self.lens(), club, active, &model));
        let Some(line) = line else { return false };
        self.lineups[c] = line;
        // Its farm club's orders are not the manager's to set, and stay as they are.
        let farm = self.farm.lineups[c].clone();
        self.rank_with_splits(std::iter::once(c), &model);
        self.farm.lineups[c] = farm;
        true
    }

    /// The orders that the computer would give the club now ([`League::automatic_orders`]). The
    /// standing orders stay.
    fn computer_orders(&mut self, club: TeamId) -> Option<Lineup> {
        let c = club as usize;
        let farm = self.farm.lineups[c].clone();
        let own = self.lineups[c].clone();
        let able = self.automatic_orders(club);
        self.farm.lineups[c] = farm;
        let auto = std::mem::replace(&mut self.lineups[c], own);
        able.then_some(auto)
    }

    /// A call-up by the assistant of the club's manager: what the manager set himself stays, and
    /// the computer sets the rest again. If the nine, the rotation or the bullpen are his own,
    /// it is his [`League::call_up`]. If only the batting orders are, they stay, and a new man
    /// bats in the place of the man he follows.
    pub(crate) fn assistant_call_up(
        &mut self,
        club: TeamId,
        up: PlayerId,
        down: PlayerId,
    ) -> Result<(), crate::farm::MoveError> {
        let own = self.lineups[club as usize].clone();
        let auto = self.computer_orders(club).filter(|auto| {
            own.roles.is_empty()
                && (&own.field, own.dh, &own.rotation) == (&auto.field, auto.dh, &auto.rotation)
        });
        let Some(auto) = auto else {
            return self.call_up(club, up, down);
        };
        self.swap_levels(club, up, down)?;
        if (own.order, own.vs_left) != (auto.order, auto.vs_left) {
            let line = &mut self.lineups[club as usize];
            line.order = same_places(own.order, line.order);
            line.vs_left = same_places(own.vs_left, line.vs_left);
        }
        Ok(())
    }

    /// Only for freshly rebuilt clubs. Never overwrite a standing order between
    /// games or on reload. Compute the league weights just once per level.
    pub(crate) fn rank_with_splits(&mut self, clubs: impl Iterator<Item = usize> + Clone, model: &ValueModel) {
        self.rank_with_splits_for(clubs, model, true);
    }

    /// Rank standing orders using each club's scouting view blended with level splits.
    /// Pass `include_played = false` during the offseason after `self.exposure` already
    /// incorporates the finished season's playing time.
    pub(crate) fn rank_with_splits_for(
        &mut self,
        clubs: impl Iterator<Item = usize> + Clone,
        model: &ValueModel,
        include_played: bool,
    ) {
        use crate::statbook::Level;
        let mut exposure = self.exposure.clone();
        if include_played {
            for (id, e) in self.played() {
                let x = exposure.entry(id).or_default();
                *x = x.plus(e);
            }
        }
        let lens = Lens::new(
            &self.people,
            &self.clubs,
            exposure,
            self.seeds.stream(),
            self.fog,
            self.season,
        );
        for (level, lines) in [
            (Level::Big, &mut self.lineups),
            (Level::Farm, &mut self.farm.lineups),
        ] {
            let book = &self.book.now[level as usize];
            if book.games == 0 { continue; }
            let constants = book.constants();
            for t in clubs.clone() {
                let line = &mut lines[t];
                let nine = line.order;
                let order = |hand| {
                    ranked(nine, |id| {
                        let v = lens.view(t as TeamId, id);
                        let bat = model.batting(&v.grades);
                        book.projected_bat(
                            id,
                            hand,
                            matchup_bat(bat, v.player.bats, hand),
                            &constants,
                        )
                    })
                };
                line.order = order(Hand::Right);
                line.vs_left = order(Hand::Left);
            }
        }
    }
}

impl Lineup {
    pub fn order_against(&self, hand: Hand) -> &[PlayerId; 9] {
        match hand {
            Hand::Right => &self.order,
            Hand::Left => &self.vs_left,
        }
    }

    /// The starting pitcher of the club's game number `n` (from 0).
    pub fn starter(&self, n: usize) -> PlayerId {
        self.rotation[n % self.rotation.len()]
    }

    /// The starter of game number `n`, skipping ahead in the rotation past any pitcher
    /// `rested` refuses (he pitched in the last few days: a trade or a re-ranked rotation can
    /// put the man who started yesterday in turn again). If nobody is rested, the one in turn.
    pub fn starter_rested(&self, n: usize, rested: impl Fn(PlayerId) -> bool) -> PlayerId {
        let len = self.rotation.len();
        (0..len).map(|k| self.rotation[(n + k) % len]).find(|id| rested(*id)).unwrap_or_else(|| self.starter(n))
    }

    /// The relievers among `players` (the club's at this level), best first, each with his role:
    /// the manager's, or the automatic one (the rule is in the module header).
    pub fn bullpen(
        &self,
        people: &BTreeMap<PlayerId, Person>,
        players: &[PlayerId],
    ) -> Vec<(PlayerId, PenRole)> {
        use crate::attr::Attr::Stamina;
        let model = ValueModel::first();
        let relieves = |id: &PlayerId| {
            people[id].player.role.is_pitcher()
                && !self.rotation.contains(id)
                && !self.order.contains(id)
        };
        let mut pen: Vec<PlayerId> = players.iter().copied().filter(relieves).collect();
        let value = |id: &PlayerId| people[id].value(&model);
        pen.sort_by(|a, b| value(b).total_cmp(&value(a)).then(a.cmp(b)));
        let stamina = |id: &PlayerId| people[id].attrs.get(Stamina);
        let long = pen
            .iter()
            .skip(3)
            .copied()
            .max_by(|a, b| stamina(a).total_cmp(&stamina(b)).then(b.cmp(a)));
        let automatic = |k: usize, id: PlayerId| match k {
            0 => PenRole::Closer,
            1 | 2 => PenRole::Setup,
            _ if Some(id) == long => PenRole::Long,
            _ => PenRole::Middle,
        };
        let role = |k, id| match self.roles.get(&id) {
            Some(role) => *role,
            None if self.roles.is_empty() => automatic(k, id),
            None => PenRole::Middle,
        };
        pen.iter()
            .enumerate()
            .map(|(k, id)| (*id, role(k, *id)))
            .collect()
    }

    /// Two pitchers change places: a turn in the rotation or a role in the bullpen.
    pub fn swap_pitchers(&mut self, a: PlayerId, b: PlayerId) {
        for id in &mut self.rotation {
            if *id == a {
                *id = b;
            } else if *id == b {
                *id = a;
            }
        }
        let (of_a, of_b) = (self.roles.remove(&a), self.roles.remove(&b));
        self.roles.extend(of_a.map(|role| (b, role)));
        self.roles.extend(of_b.map(|role| (a, role)));
    }

    /// These orders after `up` came up from the farm for `down`. Two hitters or two pitchers
    /// change places. A pitcher for a hitter, or the other way round, leaves the rest as it
    /// was. What `down` leaves with no one to fill comes from `auto`, the automatic orders
    /// of the new active roster: the nine, the rotation with the roles, or the roles alone when
    /// the closer has gone.
    pub(crate) fn after_call_up(
        mut self,
        people: &BTreeMap<PlayerId, Person>,
        up: PlayerId,
        down: PlayerId,
        auto: Lineup,
    ) -> Lineup {
        let pitcher = |id: PlayerId| people[&id].player.role.is_pitcher();
        if pitcher(up) && pitcher(down) {
            self.swap_pitchers(up, down);
        } else if pitcher(up) == pitcher(down) {
            let nine = self.field.iter_mut().chain([&mut self.dh]);
            let orders = self.order.iter_mut().chain(&mut self.vs_left);
            for id in nine.chain(orders).filter(|id| **id == down) {
                *id = up;
            }
        } else if self.order.contains(&down) {
            self.field = auto.field;
            self.dh = auto.dh;
            self.order = auto.order;
            self.vs_left = auto.vs_left;
        } else if self.rotation.contains(&down) {
            self.rotation = auto.rotation;
            self.roles.clear();
        } else if self.roles.remove(&down) == Some(PenRole::Closer) {
            self.roles.clear();
        }
        let relieves = pitcher(up) && !self.rotation.contains(&up);
        if relieves && !self.roles.is_empty() {
            self.roles.entry(up).or_insert(PenRole::Middle);
        }
        // Everyone keeps his number, and the new man takes a free one.
        self.numbers.remove(&down);
        let mut used = [false; 100];
        self.numbers.values().for_each(|n| used[*n as usize] = true);
        let wants = people[&up].player.wants_number();
        self.numbers.insert(up, crate::shirts::nearest_free(wants, &used));
        self
    }

    /// This club's side with its bench and bullpen from `players` (its players at this
    /// level), every pitcher carrying `load` (league-spec §3.3). The rule is in the module
    /// header.
    pub fn team_spec_full(&self, name: &str, people: &BTreeMap<PlayerId, Person>, starter: PlayerId, facing: Hand, players: &[PlayerId], load: &dyn Fn(PlayerId) -> bb_agents::fatigue::ArmLoad) -> TeamSpec {
        let mut t = self.team_spec(name, people, starter, facing);
        t.fielders[0].load = load(starter);
        let in_lineup = |id: &PlayerId| self.field.contains(id) || *id == self.dh || *id == starter;
        let mut ids: Vec<PlayerId> = players.iter().copied().filter(|id| !in_lineup(id) && people.contains_key(id)).collect();
        ids.sort_unstable();
        // Uniform numbers: the club's, or a free one for a player the lineup has none for.
        let mut used = [false; 100];
        for p in t.fielders.iter().chain(&t.dh) {
            used[p.who.number as usize] = true;
        }
        let mut number = |id: PlayerId| {
            // His own as it is, also one that no new man can get (a 42 from before `shirts`).
            let his = self.numbers.get(&id).copied();
            let n = his.filter(|n| !used[*n as usize]).unwrap_or_else(|| {
                let wants = his.unwrap_or_else(|| people[&id].player.wants_number());
                crate::shirts::nearest_free(wants, &used)
            });
            used[n as usize] = true;
            n
        };
        for id in ids.iter().copied().filter(|id| !people[id].player.role.is_pitcher()) {
            let p = &people[&id];
            t.bench.push(player_spec(p, p.player.role.position(), 0, number(id)));
        }
        let model = ValueModel::first();
        for (id, role) in self.bullpen(people, &ids) {
            let mut s = player_spec(&people[&id], 1, 0, number(id));
            s.load = load(id);
            t.bullpen.push((s, role));
        }
        // The rest of the rotation: spares, used only when the pen is gone (a farm club has
        // eight pitchers, so a pen of three, and a long game used to leave one reliever
        // pitching 19 outs).
        let mut spares: Vec<PlayerId> = ids.iter().copied().filter(|id| people[id].player.role.is_pitcher() && self.rotation.contains(id)).collect();
        spares.sort_by(|a, b| people[b].value(&model).total_cmp(&people[a].value(&model)).then(a.cmp(b)));
        for id in spares {
            let mut s = player_spec(&people[&id], 1, 0, number(id));
            s.load = load(id);
            t.bullpen.push((s, PenRole::Spare));
        }
        t
    }

    /// This club's side of a game, with `starter` on the mound and no bench or bullpen. The
    /// players' truth goes to the game (league-spec §10.1 item 5).
    pub fn team_spec(&self, name: &str, people: &BTreeMap<PlayerId, Person>, starter: PlayerId, facing: Hand) -> TeamSpec {
        let order = self.order_against(facing);
        let slot = |id: PlayerId| order.iter().position(|x| *x == id).map_or(0, |i| i as u8 + 1);
        let num = |id: PlayerId| self.numbers.get(&id).copied().unwrap_or(1);
        let spec = |id: PlayerId, position: u8| player_spec(&people[&id], position, slot(id), num(id));
        TeamSpec {
            name: name.to_string(),
            fielders: core::array::from_fn(|i| {
                if i == 0 {
                    spec(starter, 1)
                } else {
                    spec(self.field[i - 1], i as u8 + 1)
                }
            }),
            dh: Some(spec(self.dh, 10)),
            bench: Vec::new(),
            bullpen: Vec::new(),
            manager: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::{BootConfig, startup};
    use crate::develop::DevConfig;
    use crate::generate::GenConfig;
    use crate::stream::Seeds;
    use bb_game::spec::GameSpec;

    #[test]
    fn opposite_side_moves_up_and_equal_bats_keep_id_order() {
        let grades = [50.0; ATTR_COUNT];
        let roles = [Role::SP, Role::C, Role::B1, Role::B2, Role::B3, Role::SS, Role::LF, Role::CF, Role::RF, Role::RF];
        let club: Vec<_> = roles.into_iter().enumerate().rev().map(|(i, role)| Seen {
            id: i as PlayerId, role, grades: &grades, pitches: 2, number: i as u8,
            bats: match i { 1 => Bats::Left, 2 => Bats::Switch, _ => Bats::Right },
        }).collect();
        let line = auto_lineup(&club, &ValueModel::first()).unwrap();
        assert_eq!(line.order, [1, 2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!(line.vs_left, [2, 3, 4, 5, 6, 7, 8, 9, 1]);
    }

    /// Whatever two men change levels, the orders stay whole and legal, and every man who is
    /// not part of the move keeps his place while there is someone to fill the empty one.
    #[test]
    fn a_call_up_keeps_the_managers_orders() {
        use crate::season::League;
        // A club whose farm can spare a man of either kind.
        let spare = |l: &League| {
            let farm = l.farm_players(0);
            let arms = farm
                .iter()
                .filter(|id| l.people[*id].player.role.is_pitcher())
                .count();
            arms > 8 && farm.len() - arms > 8
        };
        let mut leagues = (4..).map(|seed| League::new(seed, 2, 3).unwrap());
        let mut l = leagues.find(spare).unwrap();
        let line = &mut l.lineups[0];
        line.order.reverse();
        line.rotation.reverse();
        let pen = line.bullpen(&l.people, &l.active[0]);
        l.lineups[0].roles = pen.iter().rev().map(|x| x.0).zip(pen.iter().map(|x| x.1)).collect();
        let before = l.lineups[0].clone();
        let pitcher = |l: &League, id: PlayerId| l.people[&id].player.role.is_pitcher();
        let farm = l.farm_players(0);
        let (mut kept, mut filled) = (0, 0);
        for down in l.active[0].clone() {
            for hitter in [false, true] {
                let up = *farm.iter().find(|id| pitcher(&l, **id) != hitter).unwrap();
                let mut next = l.clone();
                next.call_up(0, up, down).unwrap();
                let now = &next.lineups[0];
                let staff = now.bullpen(&next.people, &next.active[0]);
                let closers = staff.iter().filter(|x| x.1 == PenRole::Closer).count();
                assert_eq!((now.rotation.len(), closers), (ROTATION, 1));
                let mut nine: Vec<_> = now.field.iter().copied().chain([now.dh]).collect();
                nine.sort_unstable();
                nine.dedup();
                assert!(nine.len() == 9 && nine.iter().all(|id| !pitcher(&next, *id)));
                for mut order in [now.order, now.vs_left] {
                    order.sort_unstable();
                    assert_eq!(order, nine.as_slice());
                }
                let roles = now.roles.keys();
                let named = nine.iter().chain(&now.rotation).chain(roles);
                assert!(named.clone().all(|id| next.active[0].contains(id)));
                assert!(!now.numbers.contains_key(&down) && now.numbers.contains_key(&up));
                let mut worn: Vec<_> = now.numbers.values().collect();
                worn.sort_unstable();
                worn.dedup();
                assert_eq!(worn.len(), ACTIVE);
                let swap = |ids: &[PlayerId]| -> Vec<PlayerId> {
                    ids.iter().map(|id| if *id == down { up } else { *id }).collect()
                };
                if pitcher(&l, down) == !hitter {
                    kept += 1;
                    assert_eq!(now.order, swap(&before.order).as_slice());
                    assert_eq!(now.vs_left, swap(&before.vs_left).as_slice());
                    assert_eq!(now.rotation, swap(&before.rotation));
                    assert_eq!(now.roles.get(&up), before.roles.get(&down));
                } else {
                    filled += 1;
                    if !before.order.contains(&down) {
                        assert_eq!(now.order, before.order);
                    }
                    if !before.rotation.contains(&down) {
                        assert_eq!(now.rotation, before.rotation);
                    }
                }
            }
        }
        assert_eq!((kept, filled), (ACTIVE, ACTIVE));
        assert!(l.automatic_orders(0) && l.lineups[0].roles.is_empty());
        assert_ne!(l.lineups[0], before);
        assert!(!l.automatic_orders(2));
    }

    #[test]
    fn numbers_are_unique_and_keep_the_ask_when_free() {
        let n = numbers([(1, 7), (2, 7), (3, 99), (4, 99), (5, 0)].into_iter());
        assert_eq!(n[&1], 7);
        assert_eq!(n[&2], 8);
        assert_eq!(n[&3], 99);
        assert_eq!(n[&4], 98);
        assert_eq!(n[&5], 1);
    }

    /// Every startup club gets a legal lineup that a game accepts: nine hitters at their own
    /// positions, a DH, five starters, the best bat against each hand first.
    #[test]
    fn every_startup_club_fields_a_legal_side() {
        let teams = 6;
        let model = ValueModel::first();
        let s = startup(&Seeds::new(4), teams, 1, &BootConfig::for_teams(teams), &GenConfig::default(), &DevConfig::default(), &model);
        let mut sides = Vec::new();
        for (t, club) in s.clubs.iter().enumerate() {
            let ids: Vec<PlayerId> = club.iter().map(|p| p.player).collect();
            let l = auto_lineup_of(&s.people, &ids, &model).expect("a full club has a lineup");
            assert_eq!(l.rotation.len(), ROTATION);
            for (id, role) in l.field.iter().zip(FIELD) {
                let there = s.people[id].player.role == role;
                let nobody = ids.iter().all(|id| s.people[id].player.role != role);
                assert!(there || nobody, "club {t}: a fielder out of position");
            }
            assert!(!s.people[&l.dh].player.role.is_pitcher());
            for hand in [Hand::Right, Hand::Left] {
                let bat = |id: &PlayerId| {
                    let p = &s.people[id];
                    matchup_bat(model.batting(&p.attrs.grades(p.player.role)), p.player.bats, hand)
                };
                let order = l.order_against(hand);
                assert!(order.windows(2).all(|w| bat(&w[0]) >= bat(&w[1])));
                assert!(l.field.iter().chain([&l.dh]).all(|id| order.contains(id)));
            }
            assert_eq!(l.starter(0), l.starter(ROTATION));
            assert_ne!(l.starter(0), l.starter(1));
            let active = auto_active(&s.people, &ids, &l, &model, 1);
            assert_eq!(active.len(), ACTIVE);
            assert_eq!(active.iter().filter(|id| s.people[*id].player.role.is_pitcher()).count(), ACTIVE_PITCHERS);
            assert!(active.iter().filter(|id| s.people[*id].player.role == Role::C).count() >= 2);
            assert!(l.field.iter().chain([&l.dh]).chain(&l.rotation).all(|id| active.contains(id)));
            // The farm can field a game: at least eight of each kind (§3.1 item 2).
            let farm: Vec<&PlayerId> = ids.iter().filter(|id| !active.contains(id)).collect();
            assert_eq!(farm.len(), 20);
            assert!(farm.iter().filter(|id| s.people[**id].player.role.is_pitcher()).count() >= 8);
            assert!(farm.iter().filter(|id| !s.people[**id].player.role.is_pitcher()).count() >= 8);
            sides.push(l.team_spec(&format!("Club {t}"), &s.people, l.starter(t), Hand::Right));
        }
        let spec = GameSpec { teams: [sides[0].clone(), sides[1].clone()], game_id: 0 };
        assert_eq!(spec.check(), Ok(()));
    }

    /// A 42 from before [`crate::shirts`] stays on the man who has it, on the bench too, until
    /// the whole league gets new numbers: a game that waits must begin again as it was.
    #[test]
    fn an_old_number_stays_as_it_is() {
        let l = crate::season::League::new(5, 2, 6).unwrap();
        let active = &l.active[0];
        let mut line = l.lineups[0].clone();
        let starts = |id: &PlayerId| line.order.contains(id) || line.rotation.contains(id);
        let spare: Vec<PlayerId> = active.iter().copied().filter(|id| !starts(id)).collect();
        assert!(spare.len() > 5);
        for man in spare {
            let own = line.numbers.insert(man, 42).unwrap();
            let starter = line.starter(0);
            let load = |_| Default::default();
            let side = line.team_spec_full("Club", &l.people, starter, Hand::Right, active, &load);
            let men = side.bench.iter().chain(side.bullpen.iter().map(|(p, _)| p));
            let men = men.chain(&side.fielders).chain(&side.dh);
            let worn: BTreeMap<_, _> = men.map(|p| (p.who.player_id, p.who.number)).collect();
            assert!(worn.len() >= ACTIVE);
            assert!(worn.iter().all(|(id, n)| line.numbers[id] == *n));
            // Another man's call-up does not take it from him.
            let (up, down) = (l.farm.lineups[0].order[0], line.order[0]);
            let auto = line.clone();
            let after = line.clone().after_call_up(&l.people, up, down, auto);
            assert_eq!(after.numbers[&man], 42);
            line.numbers.insert(man, own);
        }
    }

    /// League-spec §3.1 item 4 (GitHub issue 11, test 4): a farm club with eight hitters has
    /// nobody left to bat for the pitcher, so its best-hitting spare pitcher is the DH. A
    /// real game between two such clubs plays to the end, and he gets his plate appearances.
    #[test]
    fn a_short_farm_club_plays_a_real_game_with_a_pitcher_as_dh() {
        let model = ValueModel::first();
        let s = startup(&Seeds::new(9), 2, 1, &BootConfig::for_teams(2), &GenConfig::default(), &DevConfig::default(), &model);
        let mut sides = Vec::new();
        let mut dhs = Vec::new();
        for (t, club) in s.clubs.iter().enumerate() {
            let pitcher = |id: &PlayerId| s.people[id].player.role.is_pitcher();
            let ids: Vec<PlayerId> = club.iter().map(|p| p.player).collect();
            // Eight hitters and twelve pitchers: the smallest farm club of hitters.
            let short: Vec<PlayerId> = ids.iter().copied().filter(|id| !pitcher(id)).take(8).chain(ids.iter().copied().filter(pitcher).take(12)).collect();
            let l = auto_lineup_of(&s.people, &short, &model).expect("eight hitters and twelve pitchers field a side");
            assert!(l.field.iter().all(|id| !pitcher(id)));
            assert!(pitcher(&l.dh) && !l.rotation.contains(&l.dh), "club {t}: the DH is {:?}", s.people[&l.dh].player.role);
            assert!(l.order.contains(&l.dh));
            dhs.push(l.dh);
            sides.push(l.team_spec(&format!("Club {t} farm"), &s.people, l.starter(0), Hand::Left));
        }
        let spec = GameSpec { teams: [sides[0].clone(), sides[1].clone()], game_id: 150_000 };
        let r = bb_game::spec::simulate_spec(77, &spec).expect("a legal side");
        assert!(r.complete && r.runs[0] != r.runs[1]);
        let b = bb_stats::box_score(&r.log).unwrap();
        for (side, dh) in dhs.iter().enumerate() {
            let line = b.batting[side].iter().find(|x| x.player_id == *dh).expect("the DH is in the box score");
            assert!(line.pa >= 2, "the DH came to bat {} times", line.pa);
        }
        assert_eq!(bb_schema::log::read(&r.log).unwrap().header.game_id(), 150_000);
    }

    /// A thin pen no longer leaves one arm pitching the whole game (long test 2, 2026-12-16:
    /// farm clubs have eight pitchers, a pen of three, and one reliever threw 361 pitches).
    /// The rest of the rotation comes in as spares when the pen is gone, never earlier.
    #[test]
    fn the_rest_of_the_rotation_relieves_when_the_pen_is_gone() {
        use bb_game::spec::PenRole;
        let model = ValueModel::first();
        let s = startup(&Seeds::new(9), 2, 1, &BootConfig::for_teams(2), &GenConfig::default(), &DevConfig::default(), &model);
        let mut sides = Vec::new();
        let mut spare_ids = Vec::new();
        for club in &s.clubs {
            let pitcher = |id: &PlayerId| s.people[id].player.role.is_pitcher();
            let ids: Vec<PlayerId> = club.iter().map(|p| p.player).collect();
            let farm: Vec<PlayerId> = ids.iter().copied().filter(|id| !pitcher(id)).take(9).chain(ids.iter().copied().filter(pitcher).take(8)).collect();
            let l = auto_lineup_of(&s.people, &farm, &model).expect("a farm side");
            let starter = l.starter(0);
            let mut t = l.team_spec_full("farm", &s.people, starter, Hand::Right, &farm, &|_| Default::default());
            // Eight pitchers: a starter, three in the pen, four spares from the rotation.
            assert_eq!(t.bullpen.iter().filter(|(_, r)| *r != PenRole::Spare).count(), 3);
            let spares: Vec<u32> = t.bullpen.iter().filter(|(_, r)| *r == PenRole::Spare).map(|(p, _)| p.who.player_id).collect();
            assert_eq!(spares.len(), 4);
            assert!(spares.iter().all(|id| l.rotation.contains(id) && *id != starter));
            // The pen is used up: only spares are left to relieve.
            t.bullpen.retain(|(_, r)| *r == PenRole::Spare);
            spare_ids.push(spares);
            sides.push(t);
        }
        let spec = GameSpec { teams: [sides[0].clone(), sides[1].clone()], game_id: 150_001 };
        assert_eq!(spec.check(), Ok(()));
        let (mut spared, mut most) = (0, 0);
        for seed in 0..6u64 {
            let r = bb_game::spec::simulate_spec(seed, &spec).expect("a legal game");
            assert!(r.complete, "seed {seed}");
            let b = bb_stats::box_score(&r.log).unwrap();
            for side in 0..2 {
                for line in &b.pitching[side] {
                    most = most.max(line.pitches);
                    spared += usize::from(spare_ids[side].contains(&line.player_id));
                }
            }
        }
        // The starter is pulled at 120 pitches (`EMERGENCY_PITCHES`) at the latest, and
        // a spare takes over.
        assert!(spared > 0, "no spare ever relieved");
        assert!(most <= bb_game::manager::EMERGENCY_PITCHES, "one pitcher threw {most} pitches");
    }

    /// A spare comes after the pen, never before: with the pen's last arm tired (not rested, but
    /// still available) a spare relieves only once he has pitched.
    #[test]
    fn a_spare_pitches_only_after_the_tired_pen_has() {
        use bb_game::spec::PenRole;
        let model = ValueModel::first();
        let s = startup(&Seeds::new(9), 2, 1, &BootConfig::for_teams(2), &GenConfig::default(), &DevConfig::default(), &model);
        let mut sides = Vec::new();
        for club in &s.clubs {
            let pitcher = |id: &PlayerId| s.people[id].player.role.is_pitcher();
            let ids: Vec<PlayerId> = club.iter().map(|p| p.player).collect();
            let farm: Vec<PlayerId> = ids.iter().copied().filter(|id| !pitcher(id)).take(9).chain(ids.iter().copied().filter(pitcher).take(8)).collect();
            let l = auto_lineup_of(&s.people, &farm, &model).expect("a farm side");
            let mut t = l.team_spec_full("farm", &s.people, l.starter(0), Hand::Left, &farm, &|_| Default::default());
            // Force two emergency decisions without relying on a game going to extras.
            // The starter and the lone remaining regular reliever are both spent.
            let mut kept = false;
            t.bullpen.retain(|(_, role)| {
                if *role == PenRole::Spare || kept {
                    return *role == PenRole::Spare;
                }
                kept = true;
                true
            });
            let (reliever, role) = &mut t.bullpen[0];
            assert_ne!(*role, PenRole::Spare);
            for pitcher in [&mut t.fielders[0], reliever] {
                pitcher.load.residual = bb_game::manager::EMERGENCY_FATIGUE * pitcher.stamina;
            }
            sides.push(t);
        }
        let spec = GameSpec { teams: sides.try_into().unwrap(), game_id: 150_002 };
        let r = bb_game::spec::simulate_spec(0, &spec).expect("a legal game");
        assert!(r.complete);
        let b = bb_stats::box_score(&r.log).unwrap();
        for (team, lines) in spec.teams.iter().zip(&b.pitching) {
            assert!(lines.len() >= 3, "neither the tired arm nor the starter can finish alone");
            assert_eq!(lines[1].player_id, team.bullpen[0].0.who.player_id);
            assert!(team.bullpen.iter().any(|(p, role)| {
                *role == PenRole::Spare && p.who.player_id == lines[2].player_id
            }));
            assert!(lines.iter().all(|p| p.pitches <= bb_game::manager::EMERGENCY_PITCHES));
        }
    }

    #[test]
    fn scouted_lineup_active_and_splits_follow_lens_and_match_truth_with_fog_off() {
        use crate::scout::{FogConfig, startup_exposure};
        let model = ValueModel::first();
        let seeds = Seeds::new(17);
        let teams = 6;
        let s = startup(
            &seeds,
            teams,
            1,
            &BootConfig::for_teams(teams),
            &GenConfig::default(),
            &DevConfig::default(),
            &model,
        );
        let clubs: Vec<Vec<PlayerId>> = s
            .clubs
            .iter()
            .map(|c| c.iter().map(|p| p.player).collect())
            .collect();
        let clear = Lens::new(
            &s.people,
            &clubs,
            BTreeMap::new(),
            seeds.stream(),
            FogConfig::off(),
            1,
        );
        let zero = Lens::new(
            &s.people,
            &clubs,
            BTreeMap::new(),
            seeds.stream(),
            FogConfig::default().scaled(0.0),
            1,
        );
        for (t, ids) in clubs.iter().enumerate() {
            let truth_l = auto_lineup_of(&s.people, ids, &model).unwrap();
            assert_eq!(
                auto_lineup_seen(&clear, t as TeamId, ids, &model).unwrap(),
                truth_l
            );
            assert_eq!(
                auto_lineup_seen(&zero, t as TeamId, ids, &model).unwrap(),
                truth_l
            );
            let truth_a = auto_active(&s.people, ids, &truth_l, &model, 1);
            assert_eq!(
                auto_active_seen(&clear, t as TeamId, ids, &truth_l, &model, 1),
                truth_a
            );
            assert_eq!(
                auto_active_seen(&zero, t as TeamId, ids, &truth_l, &model, 1),
                truth_a
            );
        }

        // With fog on, clubs make choices from their own scouting views and can disagree.
        let exposure = startup_exposure(&s.people, &[], 1);
        let foggy = Lens::new(
            &s.people,
            &clubs,
            exposure,
            seeds.stream(),
            FogConfig::default(),
            1,
        );
        let (mut lineup_diffs, mut active_diffs, mut club_disagree) = (0, 0, 0);
        for (t, ids) in clubs.iter().enumerate() {
            let truth_l = auto_lineup_of(&s.people, ids, &model).unwrap();
            let seen_l = auto_lineup_seen(&foggy, t as TeamId, ids, &model).unwrap();
            let other_team = ((t + 1) % teams as usize) as TeamId;
            let other_l = auto_lineup_seen(&foggy, other_team, ids, &model).unwrap();
            // Batting order must be sorted strictly by scouted batting grades, not truth.
            for hand in [Hand::Right, Hand::Left] {
                let bat = |id: &PlayerId| {
                    let v = foggy.view(t as TeamId, *id);
                    matchup_bat(model.batting(&v.grades), v.player.bats, hand)
                };
                assert!(
                    seen_l
                        .order_against(hand)
                        .windows(2)
                        .all(|w| bat(&w[0]) >= bat(&w[1]))
                );
            }
            if seen_l != truth_l {
                lineup_diffs += 1;
            }
            if seen_l != other_l {
                club_disagree += 1;
            }
            let seen_a = auto_active_seen(&foggy, t as TeamId, ids, &seen_l, &model, 1);
            let truth_a = auto_active(&s.people, ids, &seen_l, &model, 1);
            assert_eq!(seen_a.len(), ACTIVE);
            if seen_a != truth_a {
                active_diffs += 1;
            }
        }
        assert!(lineup_diffs > 0, "fog did not change any automatic lineup");
        assert!(
            club_disagree > 0,
            "two clubs agreed on every scouted lineup"
        );
        assert!(active_diffs > 0, "fog did not change any active 26");

        // Split re-ranking reads scouted batting grades, matching the club's Lens.
        let mut league = crate::season::League::new(17, 4, 6).unwrap();
        league.book.now[crate::statbook::Level::Big as usize].games = 1;
        let expected_lens = league.lens();
        let nine = league.lineups[0].order;
        let book = &league.book.now[crate::statbook::Level::Big as usize];
        let constants = book.constants();
        let want_order = |hand| {
            ranked(nine, |id| {
                let v = expected_lens.view(0, id);
                book.projected_bat(
                    id,
                    hand,
                    matchup_bat(model.batting(&v.grades), v.player.bats, hand),
                    &constants,
                )
            })
        };
        let (want_r, want_l) = (want_order(Hand::Right), want_order(Hand::Left));
        league.rank_with_splits(std::iter::once(0), &model);
        assert_eq!(league.lineups[0].order, want_r);
        assert_eq!(league.lineups[0].vs_left, want_l);
    }
}
