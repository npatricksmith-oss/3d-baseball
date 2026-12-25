//! The scouting fog (league-spec §8, L10; build step B7).
//!
//! What a radar gun or a stopwatch measures, every club sees exactly. Every other attribute
//! is a grade with a range, and a player's potential is always a range. A club's reading is
//!
//! `center = truth + u · half-width`, with `u` fixed in [-0.9, 0.9]
//!
//! by the stream `ScoutError`, keyed by (club, player, attribute). So the truth is always
//! inside the range, the same question always gets the same answer, and the center slides
//! toward the truth as the range narrows. The range narrows with playing time and never
//! widens while a player stays where he is. Nothing here is stored: a report is derived from
//! the true record, the keyed error and the player's playing time (§8 item 8).
//!
//! **Fair play (§7.2).** The general managers' code (`gm`, `trade`) gets players only as
//! [`View`]s from a [`Lens`]; a source-scan test fails if it names a true attribute or calls
//! the truth-only lineup/active helpers. Automatic lineups, the active 26, farm lineups,
//! split re-ranking, and the startup draft also read club scouting views when fog is on.

use crate::attr::{ATTR_COUNT, Attr};
use crate::bootstrap::Person;
use crate::develop::{CLIMB_START_AGE, climb_end_and_hold};
use crate::player::{Player, PlayerId, TeamId};
use crate::stream::rng;
use crate::value::ValueModel;
use bb_math::Purpose;
use std::collections::BTreeMap;

/// The public view (§8 item 6): it sets the asking prices.
pub const PUBLIC: TeamId = 0xFFFF;

/// Scouting-quality difficulty presets (§7.2 item 2). Scaling uncertainty half-widths keeps
/// every range honest (`u_max` unchanged) and preserves the 40% own-organization sharpness.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Difficulty {
    Easy = 0,
    #[default]
    Normal = 1,
    Hard = 2,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];

    pub fn name(self) -> &'static str {
        ["Easy", "Normal", "Hard"][self as usize]
    }

    /// Multiplier on scouting half-widths: smaller means sharper scouting.
    pub fn scouting_scale(self) -> f64 {
        match self {
            Difficulty::Easy => 0.5,
            Difficulty::Normal => 1.0,
            Difficulty::Hard => 1.5,
        }
    }

    /// The league fog configuration for this difficulty level.
    pub fn fog(self) -> FogConfig {
        FogConfig::for_difficulty(self)
    }
}

/// The fog's numbers [E] (§8 items 2 to 4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogConfig {
    /// §8 item 7: off, every club sees the truth.
    pub on: bool,
    /// Half-widths in grade points: a prospect, a farm player with a full farm season, a
    /// big-leaguer with a full season, a veteran of `veteran_seasons` full seasons.
    pub prospect: f64,
    pub farm: f64,
    pub big: f64,
    pub veteran: f64,
    pub veteran_seasons: f64,
    /// A club's own organization is 40% sharper: its half-width times this.
    pub own: f64,
    /// The center is at most this share of the half-width from the truth.
    pub u_max: f64,
    /// Potential: the half-width at 18 and at the attribute's public peak age.
    pub potential_young: f64,
    pub potential_peak: f64,
    /// A full season of playing time: plate appearances and outs pitched for each game of
    /// the club's schedule (the batting-title and ERA-title standards).
    pub pa_per_game: f64,
    pub outs_per_game: f64,
}

impl Default for FogConfig {
    fn default() -> Self {
        Self { on: true, prospect: 10.0, farm: 7.0, big: 4.0, veteran: 3.0, veteran_seasons: 3.0, own: 0.6, u_max: 0.9, potential_young: 15.0, potential_peak: 3.0, pa_per_game: 3.1, outs_per_game: 3.0 }
    }
}

/// A player's playing time so far, in thousandths of a full season at each level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Exposure {
    pub farm: u32,
    pub big: u32,
}

impl Exposure {
    pub fn plus(self, o: Exposure) -> Exposure {
        Exposure { farm: self.farm + o.farm, big: self.big + o.big }
    }
}

impl FogConfig {
    /// Every number but `on`, named, for a save (as `f64` bits in an integer column).
    pub fn numbers(&self) -> [(&'static str, f64); 11] {
        [("fog_prospect", self.prospect), ("fog_farm", self.farm), ("fog_big", self.big), ("fog_veteran", self.veteran), ("fog_veteran_seasons", self.veteran_seasons), ("fog_own", self.own), ("fog_u_max", self.u_max), ("fog_potential_young", self.potential_young), ("fog_potential_peak", self.potential_peak), ("fog_pa_per_game", self.pa_per_game), ("fog_outs_per_game", self.outs_per_game)]
    }

    /// The config a save holds: `get` gives a number by its name; one a save does not have
    /// (a save made before they were stored) is the default's.
    pub fn from_numbers(on: bool, get: &dyn Fn(&str) -> Option<f64>) -> FogConfig {
        let d = FogConfig::default();
        let n = |key: &str, default: f64| get(key).unwrap_or(default);
        FogConfig {
            on,
            prospect: n("fog_prospect", d.prospect),
            farm: n("fog_farm", d.farm),
            big: n("fog_big", d.big),
            veteran: n("fog_veteran", d.veteran),
            veteran_seasons: n("fog_veteran_seasons", d.veteran_seasons),
            own: n("fog_own", d.own),
            u_max: n("fog_u_max", d.u_max),
            potential_young: n("fog_potential_young", d.potential_young),
            potential_peak: n("fog_potential_peak", d.potential_peak),
            pa_per_game: n("fog_pa_per_game", d.pa_per_game),
            outs_per_game: n("fog_outs_per_game", d.outs_per_game),
        }
    }

    pub fn off() -> Self {
        Self { on: false, ..Self::default() }
    }

    /// Scale every uncertainty half-width by `scale` (clamped at 0 for non-negative finite
    /// values; `NaN` leaves the config unchanged).
    pub fn scaled(self, scale: f64) -> Self {
        let k = if scale.is_nan() { 1.0 } else { scale.max(0.0) };
        Self {
            prospect: self.prospect * k,
            farm: self.farm * k,
            big: self.big * k,
            veteran: self.veteran * k,
            potential_young: self.potential_young * k,
            potential_peak: self.potential_peak * k,
            ..self
        }
    }

    /// The default fog configuration adjusted for `difficulty` (§7.2 item 2).
    pub fn for_difficulty(difficulty: Difficulty) -> Self {
        Self::default().scaled(difficulty.scouting_scale())
    }

    /// The half-width of a current grade for a club that is not the player's own (§8 item
    /// 2). It only falls as playing time grows.
    pub fn half(&self, e: Exposure) -> f64 {
        let farm = (e.farm as f64 / 1000.0).min(1.0);
        let big = e.big as f64 / 1000.0;
        let at_farm = self.prospect - (self.prospect - self.farm) * farm;
        if big < 1.0 { at_farm - (at_farm - self.big) * big } else { self.big - (self.big - self.veteran) * ((big - 1.0) / (self.veteran_seasons - 1.0).max(1e-9)).min(1.0) }
    }

    /// One season's playing time at one level, in thousandths of a full season (at most
    /// 1,000), for a club that plays `club_games` games.
    pub fn share(&self, pa: u32, outs: u32, club_games: u32) -> u32 {
        if club_games == 0 {
            return 0;
        }
        let g = club_games as f64;
        ((pa as f64 / (self.pa_per_game * g)).max(outs as f64 / (self.outs_per_game * g)).min(1.0) * 1000.0).round() as u32
    }

    /// The half-width of a potential grade at `age` (§8 item 3).
    pub fn potential_half(&self, attr: Attr, age: i32) -> f64 {
        let Some((end, _)) = climb_end_and_hold(attr) else { return self.potential_peak };
        let done = ((age as f64 - CLIMB_START_AGE) / (end - CLIMB_START_AGE).max(1e-9)).clamp(0.0, 1.0);
        self.potential_young - (self.potential_young - self.potential_peak) * done
    }
}

/// Playing time for the players of a new league, who have no stats (league-spec §5.6).
/// **Build rule [C]:** a player has had one professional season for each season since his
/// draft class. The first counts as a full farm season. On an opening-day active roster,
/// each season after the second counts as a full big-league season.
pub fn startup_exposure(people: &BTreeMap<PlayerId, Person>, active: &[Vec<PlayerId>], season: i32) -> BTreeMap<PlayerId, Exposure> {
    let big: std::collections::BTreeSet<PlayerId> = active.iter().flatten().copied().collect();
    people
        .values()
        .map(|p| {
            let years = (season - p.player.class_season).max(0) as u32;
            (p.player.id, Exposure { farm: 1000 * years.min(1), big: if big.contains(&p.player.id) { 1000 * years.saturating_sub(2) } else { 0 } })
        })
        .collect()
}

/// One grade as a club's scouts give it: "55 (50-60)".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub center: f64,
    pub half: f64,
}

impl Reading {
    pub fn low(self) -> f64 {
        self.center - self.half
    }

    pub fn high(self) -> f64 {
        self.center + self.half
    }

    /// As shown on a screen: "55 (50-60)", or "55" for an exact value.
    pub fn show(self) -> String {
        if self.half == 0.0 { format!("{:.0}", self.center) } else { format!("{:.0} ({:.0}-{:.0})", self.center, self.low(), self.high()) }
    }
}

/// A player as one club sees him: his public facts and his grades in that club's readings.
#[derive(Clone, Debug)]
pub struct View<'a> {
    pub player: &'a Player,
    /// The centers of the club's readings (the truth for a measurable).
    pub grades: [f64; ATTR_COUNT],
    /// The low ends of the readings.
    pub low: [f64; ATTR_COUNT],
    /// How far a reading's center can be from the truth, as a share of its half-width (§8
    /// item 4); 0 with the fog off. With `grades - low` it says how unsure the club is of
    /// him, which is how far it goes by his statistics (stats-engine-spec §8.2).
    pub u_max: f64,
}

impl View<'_> {
    /// His Value as this club reads him.
    pub fn value(&self, model: &ValueModel) -> f64 {
        model.value(self.player.role, &self.grades, self.player.arsenal.len()) + model.stat_adjust(self)
    }
}

/// The clubs' eyes: it holds the truth and gives out readings.
#[derive(Clone, Debug)]
pub struct Lens<'a> {
    people: &'a BTreeMap<PlayerId, Person>,
    exposure: BTreeMap<PlayerId, Exposure>,
    /// Each rostered player's organization.
    org: BTreeMap<PlayerId, TeamId>,
    stream_seed: u64,
    cfg: FogConfig,
    season: i32,
}

impl<'a> Lens<'a> {
    /// `exposure`: each player's playing time to this moment (a player not in it has none).
    pub fn new(people: &'a BTreeMap<PlayerId, Person>, clubs: &[Vec<PlayerId>], exposure: BTreeMap<PlayerId, Exposure>, stream_seed: u64, cfg: FogConfig, season: i32) -> Self {
        let org = clubs.iter().enumerate().flat_map(|(t, c)| c.iter().map(move |id| (*id, t as TeamId))).collect();
        Self { people, exposure, org, stream_seed, cfg, season }
    }

    /// The fog off: every reading is the truth.
    pub fn truth(people: &'a BTreeMap<PlayerId, Person>, season: i32) -> Self {
        Self { people, exposure: BTreeMap::new(), org: BTreeMap::new(), stream_seed: 0, cfg: FogConfig::off(), season }
    }

    pub fn with_fog(mut self) -> Self {
        self.cfg.on = true;
        self
    }

    pub fn season(&self) -> i32 {
        self.season
    }

    pub fn has(&self, id: PlayerId) -> bool {
        self.people.contains_key(&id)
    }

    /// A player's public facts (name, role, age, hands, pitches, draft class).
    pub fn player(&self, id: PlayerId) -> &'a Player {
        &self.people[&id].player
    }

    pub fn players(&self) -> impl Iterator<Item = &'a Player> + '_ {
        self.people.values().map(|p| &p.player)
    }

    /// The club's fixed error for one reading, in [-u_max, u_max] (§8 items 4 and 5).
    fn u(&self, team: TeamId, id: PlayerId, draw: u32) -> f64 {
        (2.0 * rng(self.stream_seed, Purpose::ScoutError, id, team, draw).uniform() - 1.0) * self.cfg.u_max
    }

    /// The half-width of club `team`'s reading of a current grade of this player.
    pub fn half(&self, team: TeamId, id: PlayerId, attr: Attr) -> f64 {
        if !self.cfg.on || attr.measurable() {
            return 0.0;
        }
        if team == PUBLIC {
            return self.cfg.big;
        }
        let h = self.cfg.half(self.exposure.get(&id).copied().unwrap_or_default());
        if self.org.get(&id) == Some(&team) { h * self.cfg.own } else { h }
    }

    /// Club `team`'s reading of one current grade.
    pub fn reading(&self, team: TeamId, id: PlayerId, attr: Attr) -> Reading {
        let p = &self.people[&id];
        let truth = p.attrs.grade(attr, p.player.role);
        let half = if attr.applies(p.player.role) { self.half(team, id, attr) } else { 0.0 };
        Reading { center: if half == 0.0 { truth } else { truth + self.u(team, id, attr.index() as u32) * half }, half }
    }

    /// Club `team`'s reading of one peak grade: always a range with the fog on (§8 item 3),
    /// for a measurable too.
    pub fn potential(&self, team: TeamId, id: PlayerId, attr: Attr) -> Reading {
        let p = &self.people[&id];
        let truth = p.blueprint.peak.grade(attr, p.player.role);
        if !self.cfg.on || !attr.applies(p.player.role) {
            return Reading { center: truth, half: 0.0 };
        }
        let half = self.cfg.potential_half(attr, p.player.age(self.season)) * if self.org.get(&id) == Some(&team) { self.cfg.own } else { 1.0 };
        Reading { center: truth + self.u(team, id, 64 + attr.index() as u32) * half, half }
    }

    /// The player as club `team` sees him.
    pub fn view(&self, team: TeamId, id: PlayerId) -> View<'a> {
        let p = &self.people[&id];
        let mut grades = p.attrs.grades(p.player.role);
        let mut low = grades;
        if self.cfg.on {
            for a in Attr::ALL {
                let r = self.reading(team, id, a);
                grades[a.index()] = r.center;
                low[a.index()] = r.low();
            }
        }
        View { player: &p.player, grades, low, u_max: if self.cfg.on { self.cfg.u_max } else { 0.0 } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::{BootConfig, startup};
    use crate::develop::DevConfig;
    use crate::generate::GenConfig;
    use crate::stream::Seeds;

    fn people() -> (BTreeMap<PlayerId, Person>, Vec<Vec<PlayerId>>, u64) {
        let seeds = Seeds::new(5);
        let s = startup(&seeds, 4, 1, &BootConfig::for_teams(4), &GenConfig::default(), &DevConfig::default(), &ValueModel::first());
        let clubs = s.clubs.iter().map(|c| c.iter().map(|p| p.player).collect()).collect();
        (s.people, clubs, seeds.stream())
    }

    /// §8 items 1, 2 and 4 and the B7 test: the truth is inside every range; a measurable is
    /// exact; the widths are those of item 2; the own club is 40% sharper; the public view
    /// has the big-league width.
    #[test]
    fn the_truth_is_inside_every_range() {
        let (people, clubs, seed) = people();
        let cfg = FogConfig::default();
        // Playing time: none, a farm season, a big-league season, a veteran.
        let levels = [Exposure::default(), Exposure { farm: 1000, big: 0 }, Exposure { farm: 1000, big: 1000 }, Exposure { farm: 1000, big: 3000 }];
        assert_eq!(levels.map(|e| cfg.half(e)), [10.0, 7.0, 4.0, 3.0]);
        let exposure: BTreeMap<PlayerId, Exposure> = people.keys().enumerate().map(|(i, id)| (*id, levels[i % 4])).collect();
        let lens = Lens::new(&people, &clubs, exposure.clone(), seed, cfg, 1);
        let (mut n, mut off_center) = (0, 0);
        for (id, p) in &people {
            for team in [0, 1, 2, 3, PUBLIC] {
                let own = clubs.get(team as usize).is_some_and(|c| c.contains(id));
                for a in Attr::ALL {
                    let (r, truth) = (lens.reading(team, *id, a), p.attrs.grade(a, p.player.role));
                    assert!(r.low() <= truth && truth <= r.high(), "{a:?}: {truth} outside {r:?}");
                    if a.measurable() || !a.applies(p.player.role) {
                        assert_eq!((r.center, r.half), (truth, 0.0));
                        continue;
                    }
                    let want = if team == PUBLIC { 4.0 } else { cfg.half(exposure[id]) * if own { 0.6 } else { 1.0 } };
                    assert!((r.half - want).abs() < 1e-12);
                    assert!((r.center - truth).abs() <= 0.9 * r.half + 1e-12);
                    n += 1;
                    off_center += ((r.center - truth).abs() > 0.3 * r.half) as u32;
                    // Potential is a range for every attribute.
                    let (q, peak) = (lens.potential(team, *id, a), p.blueprint.peak.grade(a, p.player.role));
                    assert!(q.half >= 3.0 * if own { 0.6 } else { 1.0 } - 1e-12 && q.low() <= peak && peak <= q.high());
                }
                assert!(lens.potential(team, *id, Attr::BatSpeed).half > 0.0);
                let v = lens.view(team, *id);
                assert_eq!(v.grades[Attr::Speed.index()], p.attrs.grade(Attr::Speed, p.player.role));
                assert!(v.low.iter().zip(&v.grades).all(|(l, g)| l <= g));
            }
        }
        // The errors are spread over the range (u is uniform: two thirds are beyond 0.3 of it).
        assert!((off_center as f64 / n as f64 - 0.667).abs() < 0.02, "{off_center} of {n}");
    }

    /// §7.2 item 1: the general managers' code gets players only as scouting views. The
    /// build fails if `gm`, `trade` or `moves` names a type or a field that holds a true attribute,
    /// or makes a lens with the fog off. (Comments and the modules' own tests are skipped.)
    #[test]
    fn general_manager_code_names_no_true_attribute() {
        let ident = |c: char| c.is_alphanumeric() || c == '_';
        let names = |line: &str, word: &str| {
            line.match_indices(word).any(|(i, _)| {
                let before = line[..i].chars().next_back().is_some_and(ident) && !word.starts_with('.');
                let after = line[i + word.len()..].chars().next().is_some_and(ident);
                !before && !after
            })
        };
        assert!(
            names("let p: &Person = x;", "Person")
                && !names("Personality::Balanced", "Person")
                && names("p.attrs.get(a)", ".attrs")
                && !names("p.attrs_of", ".attrs")
        );
        for (file, source) in [
            ("gm.rs", include_str!("gm.rs")),
            ("trade.rs", include_str!("trade.rs")),
            ("moves.rs", include_str!("moves.rs")),
        ] {
            let code = source.split("#[cfg(test)]").next().unwrap();
            for (n, line) in code.lines().enumerate() {
                let line = line.split("//").next().unwrap();
                for banned in [
                    "Person",
                    "Attrs",
                    "Blueprint",
                    ".attrs",
                    ".blueprint",
                    "bootstrap",
                    "truth",
                    "auto_lineup_of",
                    "auto_active",
                    "farm_lineups",
                ] {
                    assert!(
                        !names(line, banned),
                        "{file}:{}: general-manager code names `{banned}`",
                        n + 1
                    );
                }
            }
        }
    }

    /// §8 items 4, 5 and 7: the same question gets the same answer; two clubs differ; more
    /// playing time narrows the range and moves the center toward the truth, never away;
    /// with the fog off every reading is the truth.
    #[test]
    fn a_report_is_fixed_and_only_playing_time_changes_it() {
        let (people, clubs, seed) = people();
        let cfg = FogConfig::default();
        let id = clubs[0][0];
        let truth = people[&id].attrs.grade(Attr::Command, people[&id].player.role);
        let at = |e: Exposure, team: TeamId| Lens::new(&people, &clubs, [(id, e)].into(), seed, cfg, 1).reading(team, id, Attr::Command);
        let none = Exposure::default();
        assert_eq!(at(none, 1), at(none, 1));
        assert_ne!(at(none, 1).center, at(none, 2).center);
        assert_ne!(at(none, 1).center, Lens::new(&people, &clubs, BTreeMap::new(), seed + 1, cfg, 1).reading(1, id, Attr::Command).center);
        let mut last = at(none, 1);
        for step in 1..=40u32 {
            let e = Exposure { farm: (step * 100).min(1000), big: step.saturating_sub(10) * 100 };
            let r = at(e, 1);
            assert!(r.half <= last.half && (r.center - truth).abs() <= (last.center - truth).abs() + 1e-12);
            assert_eq!((r.center - truth).signum(), (last.center - truth).signum());
            last = r;
        }
        assert_eq!(last.half, 3.0);
        // A season's playing time: the standards of a full season.
        assert_eq!((cfg.share(502, 0, 162), cfg.share(251, 0, 162), cfg.share(0, 486, 162), cfg.share(900, 0, 162), cfg.share(10, 0, 0)), (1000, 500, 1000, 1000, 0));
        // The fog off.
        let clear = Lens::new(&people, &clubs, BTreeMap::new(), seed, FogConfig::off(), 1);
        for a in Attr::ALL {
            let role = people[&id].player.role;
            assert_eq!(clear.reading(3, id, a), Reading { center: people[&id].attrs.grade(a, role), half: 0.0 });
            assert_eq!(clear.potential(3, id, a).half, 0.0);
        }
        assert_eq!(clear.view(3, id).grades, people[&id].attrs.grades(people[&id].player.role));
        assert_eq!(Lens::truth(&people, 1).view(PUBLIC, id).grades, clear.view(3, id).grades);
        assert_eq!(Reading { center: 55.2, half: 5.0 }.show(), "55 (50-60)");
    }

    /// §7.2 item 2: difficulty presets scale scouting half-widths monotonically while keeping
    /// the truth inside every range and preserving `own` sharpness and `u_max`.
    #[test]
    fn difficulty_scales_scouting_uncertainty_monotonically() {
        assert_eq!(Difficulty::default(), Difficulty::Normal);
        assert_eq!(Difficulty::Normal.fog(), FogConfig::default());
        assert_eq!(
            FogConfig::from_numbers(true, &|_| None),
            FogConfig::default()
        );
        assert_eq!(FogConfig::from_numbers(false, &|_| None), FogConfig::off());

        let (people, clubs, seed) = people();
        let levels = [
            Exposure::default(),
            Exposure { farm: 1000, big: 0 },
            Exposure {
                farm: 1000,
                big: 1000,
            },
            Exposure {
                farm: 1000,
                big: 3000,
            },
        ];
        let exposure: BTreeMap<PlayerId, Exposure> = people
            .keys()
            .enumerate()
            .map(|(i, id)| (*id, levels[i % 4]))
            .collect();
        let zero = FogConfig::default().scaled(0.0);
        let lenses: Vec<Lens> = Difficulty::ALL
            .iter()
            .map(|d| Lens::new(&people, &clubs, exposure.clone(), seed, d.fog(), 1))
            .collect();
        let zero_lens = Lens::new(&people, &clubs, exposure.clone(), seed, zero, 1);

        assert_eq!(FogConfig::default().scaled(-2.0), zero);
        assert_eq!(FogConfig::default().scaled(f64::NAN), FogConfig::default());
        for d in Difficulty::ALL {
            let cfg = d.fog();
            assert!(cfg.on);
            assert_eq!(
                (cfg.own, cfg.u_max),
                (FogConfig::default().own, FogConfig::default().u_max)
            );
        }
        assert!(Difficulty::Easy.name() != Difficulty::Hard.name());

        for (id, p) in &people {
            for a in Attr::ALL {
                let truth = p.attrs.grade(a, p.player.role);
                let peak = p.blueprint.peak.grade(a, p.player.role);
                assert_eq!(
                    zero_lens.reading(1, *id, a),
                    Reading {
                        center: truth,
                        half: 0.0
                    }
                );
                assert_eq!(
                    zero_lens.potential(1, *id, a),
                    Reading {
                        center: peak,
                        half: 0.0
                    }
                );
                if !a.applies(p.player.role) {
                    continue;
                }
                let r: Vec<Reading> = lenses.iter().map(|l| l.reading(1, *id, a)).collect();
                let q: Vec<Reading> = lenses.iter().map(|l| l.potential(1, *id, a)).collect();
                for x in &r {
                    assert!(x.low() <= truth && truth <= x.high());
                }
                for x in &q {
                    assert!(x.low() <= peak && peak <= x.high());
                }
                if !a.measurable() {
                    assert!(
                        r[0].half < r[1].half && r[1].half < r[2].half,
                        "{a:?}: {r:?}"
                    );
                } else {
                    assert!(r.iter().all(|x| x.half == 0.0 && x.center == truth));
                }
                assert!(
                    q[0].half < q[1].half && q[1].half < q[2].half,
                    "{a:?} potential: {q:?}"
                );
            }
        }
    }
}
