//! Picks of the next draft in trades (league-spec §7.4 item 5, L11; issue #325).
//!
//! A club's pick is its turn in one round of the draft that follows the season being played.
//! Only that draft's picks are traded: there is no pick of a later year. The clubs' turns are
//! never stored. Who holds a pick follows from the trades of the season, which the save keeps.
//!
//! **What a pick is worth** ([`crate::trade::Floor::pick_worth`]). The draft class is known
//! (§5.1), so a pick is worth what the public view expects of the prospect who is chosen at
//! that turn, over the seasons of his rookie deal. Until the season is over nobody knows the
//! draft order: a pick then counts as the mean of the turns that its club can still end at.

use crate::attr::ATTR_COUNT;
use crate::offseason::OffConfig;
use crate::player::{Player, PlayerId, TeamId};
use crate::scout::PUBLIC;
use crate::season::{ClubRecord, League};
use std::collections::BTreeMap;
use std::rc::Rc;

/// The most picks a club may hold for one draft. **Build rule [C]:** every drafted player needs
/// a contract until the last cuts.
pub const MOST_PICKS: usize = 10;

/// One pick of the next draft: the turn of club `club` in round `round` (from 0), whoever holds
/// it now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pick {
    pub round: u8,
    pub club: TeamId,
}

impl Pick {
    /// "3-0": the club and the round, as the save and the screens write it.
    pub fn code(self) -> String {
        format!("{}-{}", self.club, self.round)
    }

    pub fn from_code(code: &str) -> Option<Pick> {
        let (club, round) = code.split_once('-')?;
        Some(Pick {
            club: club.parse().ok()?,
            round: round.parse().ok()?,
        })
    }

    /// "1st-round pick".
    pub fn name(self) -> String {
        let end = ["st", "nd", "rd"].get(self.round as usize).unwrap_or(&"th");
        format!("{}{end}-round pick", self.round + 1)
    }
}

/// The next draft as every club knows it.
#[derive(Clone, Debug)]
pub struct DraftSheet {
    /// The prospects who would be chosen, best first, as the public view grades them.
    pub class: Rc<Vec<(Player, [f64; ATTR_COUNT])>>,
    pub rounds: u8,
    /// The picks that are no longer with their own clubs, and who holds them.
    pub moved: BTreeMap<Pick, TeamId>,
    /// The clubs in the order they pick, when the season is over.
    pub order: Option<Vec<TeamId>>,
    /// Each club's share of games won, for the order that is to be expected before that.
    pub pct: Vec<f64>,
}

impl DraftSheet {
    pub fn holder(&self, pick: Pick) -> TeamId {
        self.moved.get(&pick).copied().unwrap_or(pick.club)
    }

    /// The picks that club `t` holds in a league of `clubs` clubs, first round first.
    pub fn held(&self, t: TeamId, clubs: usize) -> Vec<Pick> {
        let all = (0..self.rounds)
            .flat_map(|round| (0..clubs as TeamId).map(move |club| Pick { round, club }));
        all.filter(|p| self.holder(*p) == t).collect()
    }
}

impl League {
    /// The picks of the next draft that a trade moved, and who holds each now.
    pub fn moved_picks(&self) -> BTreeMap<Pick, TeamId> {
        let mut moved = BTreeMap::new();
        for o in self.trades.iter().map(|t| &t.offer) {
            moved.extend(o.a_picks.iter().map(|p| (*p, o.b)));
            moved.extend(o.b_picks.iter().map(|p| (*p, o.a)));
        }
        moved.retain(|p, holder| p.club != *holder);
        moved
    }

    /// The draft class as the public view sees it: the prospects who would be chosen.
    pub(crate) fn public_class(&self) -> Rc<Vec<(Player, [f64; ATTR_COUNT])>> {
        let class = self.prospects();
        let lens = self.class_lens(&class);
        let picks = OffConfig::default().draft_rounds as usize * self.teams.len();
        let board: Vec<PlayerId> = self.draft_board(&lens, PUBLIC);
        let seen = board.into_iter().take(picks).map(|id| {
            let view = lens.view(PUBLIC, id);
            (view.player.clone(), view.grades)
        });
        Rc::new(seen.collect())
    }

    pub fn draft_sheet(&self) -> DraftSheet {
        self.draft_sheet_with(self.public_class())
    }

    /// The same with a class that was read before. It does not change during a season.
    pub(crate) fn draft_sheet_with(
        &self,
        class: Rc<Vec<(Player, [f64; ATTR_COUNT])>>,
    ) -> DraftSheet {
        DraftSheet {
            class,
            rounds: OffConfig::default().draft_rounds as u8,
            moved: self.moved_picks(),
            order: self.season_over().then(|| self.draft_order()),
            pct: self.records.iter().map(ClubRecord::pct).collect(),
        }
    }

    /// The picks club `t` holds in the next draft.
    pub fn picks_of(&self, t: TeamId) -> Vec<Pick> {
        let moved = self.moved_picks();
        let rounds = OffConfig::default().draft_rounds as u8;
        (0..rounds)
            .flat_map(|round| (0..self.teams.len() as TeamId).map(move |club| Pick { round, club }))
            .filter(|p| moved.get(p).unwrap_or(&p.club) == &t)
            .collect()
    }

    /// What one side of a trade gives, in words: "Al Fox, a 2nd-round pick". `giver`
    /// is the club that gives it.
    pub fn goods(&self, giver: TeamId, players: &[PlayerId], picks: &[Pick]) -> String {
        let names = players.iter().map(|id| self.name_of(*id));
        let picks = picks.iter().map(|p| self.pick_name(giver, *p));
        let all: Vec<_> = names.chain(picks).collect();
        if all.is_empty() {
            return "nothing".into();
        }
        all.join(", ")
    }

    /// "a 1st-round pick", or "the 1st-round pick of the Boston Lanterns" for one that club
    /// `holder` got in a trade.
    pub fn pick_name(&self, holder: TeamId, pick: Pick) -> String {
        let article = if pick.club == holder { "a" } else { "the" };
        format!("{article} {}", self.pick_label(holder, pick))
    }

    /// The same with no article, for a list.
    pub fn pick_label(&self, holder: TeamId, pick: Pick) -> String {
        if pick.club == holder {
            return pick.name();
        }
        let club = self.teams.get(pick.club as usize);
        let club = club.map_or("another club".into(), |t| format!("the {}", t.name()));
        format!("{} of {club}", pick.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scout::FogConfig;
    use crate::trade::{Item, Offer, Reject, TradeConfig};

    fn pick(round: u8, club: TeamId) -> Pick {
        Pick { round, club }
    }

    /// Club `a` gives picks to club `b`, for nothing.
    fn gift(a: TeamId, b: TeamId, a_picks: &[Pick]) -> Offer {
        Offer {
            a,
            b,
            a_picks: a_picks.to_vec(),
            ..Offer::default()
        }
    }

    fn league() -> League {
        League::with_fog(5, 8, 14, FogConfig::off()).unwrap()
    }

    #[test]
    fn a_pick_is_written_as_club_and_round() {
        assert_eq!(pick(0, 12).code(), "12-0");
        assert_eq!(Pick::from_code("12-0"), Some(pick(0, 12)));
        for bad in ["", "12", "12-", "-1", "a-1", "1-0-2"] {
            assert_eq!(Pick::from_code(bad), None, "{bad}");
        }
        let names = [0, 1, 2, 3].map(|round| pick(round, 0).name());
        assert_eq!(
            names,
            ["1st-round pick", "2nd-round pick", "3rd-round pick", "4th-round pick"]
        );
    }

    /// Only the holder can trade a pick, each pick once, at most three things a side, and a
    /// club holds at most [`MOST_PICKS`].
    #[test]
    fn a_pick_goes_from_club_to_club() {
        let mut l = league();
        let before = l.digest();
        assert!((0..8).all(|t| l.picks_of(t).len() == 5));
        l.trade(&gift(0, 1, &[pick(0, 0), pick(1, 0)])).unwrap();
        assert_ne!(l.digest(), before);
        assert_eq!((l.picks_of(0).len(), l.picks_of(1).len()), (3, 7));
        assert_eq!(l.goods(0, &[], &[pick(0, 0)]), "a 1st-round pick");
        assert_eq!(
            l.goods(1, &[], &[pick(0, 0)]),
            format!("the 1st-round pick of the {}", l.teams[0].name())
        );
        let no = |l: &League, o: &Offer| l.floor().legal(o);
        for bad in [
            gift(0, 2, &[pick(0, 0)]),
            gift(1, 2, &[pick(0, 0), pick(0, 0)]),
            gift(1, 2, &[pick(5, 1)]),
            gift(1, 2, &[pick(0, 0), pick(1, 0), pick(0, 1), pick(1, 1)]),
        ] {
            assert_eq!(no(&l, &bad), Err(Reject::NotATrade));
        }
        l.trade(&gift(1, 2, &[pick(0, 0)])).unwrap();
        assert_eq!(l.moved_picks()[&pick(0, 0)], 2);
        // Back home, it is his own again.
        l.trade(&gift(2, 0, &[pick(0, 0)])).unwrap();
        assert_eq!(l.moved_picks(), BTreeMap::from([(pick(1, 0), 1)]));

        for t in 2..8 {
            let room = MOST_PICKS - l.picks_of(1).len();
            let more = gift(t, 1, &[pick(3, t), pick(4, t)]);
            let made = l.trade(&more);
            assert_eq!(made.is_ok(), room >= 2);
            if room < 2 {
                assert_eq!(made.unwrap_err(), Reject::NoRosterSpot);
            }
        }
        assert_eq!(l.picks_of(1).len(), MOST_PICKS);
    }

    /// An early pick is worth more than a late one, to every club, and a bad club's pick more
    /// than a good club's. With care for the doubt, a club asks more for its own pick than
    /// another club pays.
    #[test]
    fn an_early_pick_is_worth_more() {
        let l = league();
        let plain = TradeConfig {
            buy_low: 0.0,
            sell_high: 0.0,
            pick_care: 0.0,
            ..l.trade_cfg
        };
        let (even, careful) = (l.floor_of(l.lens(), &plain), l.floor());
        let mut by_turn: Vec<TeamId> = (0..8).collect();
        by_turn.sort_by_key(|t| even.turn(pick(0, *t)));
        for round in 0..5 {
            let worth: Vec<f64> = by_turn
                .iter()
                .map(|t| even.plain_pick(0, pick(round, *t)))
                .collect();
            assert!(worth.is_sorted_by(|a, b| a >= b), "{worth:?}");
            assert!(worth[7] >= 0.0);
            if round > 0 {
                assert!(even.plain_pick(0, pick(round - 1, 0)) >= worth[0]);
            }
        }
        assert!(even.plain_pick(0, pick(0, 0)) > 0.0);
        let own = careful.plain_pick(1, pick(0, 1));
        assert!(own > careful.plain_pick(2, pick(0, 1)));
        assert_eq!(careful.item_worth(3, Item::Pick(pick(0, 1))), careful.pick_worth(3, pick(0, 1)));
    }

    /// The club that holds a pick makes it, at the turn of the club that it came from, and every
    /// club still starts the next season whole and under the cap.
    #[test]
    fn the_holder_makes_the_pick() {
        let mut l = crate::trade::tests::finished_league(5);
        let order = l.draft_order();
        let floor = l.floor();
        assert!((0..8).all(|i| floor.turn(pick(0, order[i])) == Some(i + 1)));
        let (bad, good) = (order[0], order[7]);
        for round in [0, 1, 2] {
            l.trade(&gift(bad, good, &[pick(round, bad)])).unwrap();
        }
        l.trade(&gift(good, order[3], &[pick(4, good)])).unwrap();
        let held: Vec<usize> = (0..8).map(|t| l.picks_of(t).len()).collect();
        let moved = l.moved_picks();
        let rep = l.offseason(&OffConfig::default()).unwrap();
        let expected: Vec<TeamId> = (0..5)
            .flat_map(|round| order.iter().map(move |club| pick(round, *club)))
            .map(|p| *moved.get(&p).unwrap_or(&p.club))
            .collect();
        let drafted: Vec<TeamId> = rep.drafted.iter().map(|x| x.0).collect();
        assert_eq!(drafted, expected);
        for (t, n) in held.iter().enumerate() {
            assert_eq!(drafted.iter().filter(|x| **x as usize == t).count(), *n);
            assert_eq!(l.clubs[t].len(), l.trade_cfg.contracts);
            assert!(l.books.payroll(t as TeamId, &l.clubs[t], l.season) <= l.money.cap);
        }
        assert!(l.moved_picks().is_empty(), "the next draft starts new");
    }
}
