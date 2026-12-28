//! Development and aging (league-spec §5.2, §5.3; L9): a closed-form step with no randomness,
//! run once a year at offseason step O1. A player's career is his blueprint; his playing time
//! decides how much of each year's climb he gets while he is young.

use crate::attr::{ATTR_COUNT, AgeFamily, Attr, Attrs, grade_of, value_of};
use crate::player::{Blueprint, TeamId};
use crate::role::Role;
use crate::stream::{rng, shuffle};
use bb_math::Purpose;

/// The age a player's climb starts from (§4.2: the gap is measured at 18).
pub const CLIMB_START_AGE: f64 = 18.0;

/// The age an attribute's climb ends (A) and the years it is then held (H) [E, estimates, not
/// sourced measurements] (§5.3). Foot speed peaks earlier and bat speed later than the body
/// family's 25.
pub fn climb_end_and_hold(attr: Attr) -> Option<(f64, f64)> {
    use Attr::*;
    Some(match attr.age_family()? {
        AgeFamily::Body => match attr {
            Speed | Acceleration | Agility => (24.0, 3.0),
            BatSpeed => (26.0, 3.0),
            _ => (25.0, 3.0),
        },
        AgeFamily::Skill => (27.0, 4.0),
        AgeFamily::Mind => (31.0, 0.0),
        AgeFamily::Seeing => (26.0, 5.0),
    })
}

/// Climb progress r(x) = clamp((x − b − 18) / (A − 18), 0, 1) (§5.2 item 1.1).
pub fn climb_progress(attr: Attr, age: f64, bloom: f64) -> f64 {
    match climb_end_and_hold(attr) {
        Some((a, _)) => ((age - bloom - CLIMB_START_AGE) / (a - CLIMB_START_AGE)).clamp(0.0, 1.0),
        None => 1.0,
    }
}

/// The family's yearly decline d_f at Bloom-shifted age `e`, grade points [E] (§5.3): nothing
/// until the hold ends; body 1 a year to 31, 2 to 35, 3 after; skill and seeing 1; mind none.
pub fn yearly_decline(attr: Attr, e: f64) -> f64 {
    let Some((a, h)) = climb_end_and_hold(attr) else { return 0.0 };
    if e <= a + h {
        return 0.0;
    }
    match attr.age_family() {
        Some(AgeFamily::Body) => {
            if e <= 31.0 {
                1.0
            } else if e <= 35.0 {
                2.0
            } else {
                3.0
            }
        }
        Some(AgeFamily::Skill) | Some(AgeFamily::Seeing) => 1.0,
        _ => 0.0,
    }
}

/// The public aging curve (league-spec §7.1 item 4): the grade a typical player who has
/// `grade` at `age` has at `at_age`. It uses the family's mean gap and climb with no Bloom
/// and Longevity 1, never the player's own blueprint, so a GM may use it on a scouting view.
/// `gap_mean` is indexed by aging family (body, skill, mind, seeing).
pub fn public_projection(attr: Attr, grade: f64, age: i32, at_age: i32, gap_mean: &[f64; 4]) -> f64 {
    let Some(family) = attr.age_family() else { return grade };
    let gap = gap_mean[family as usize];
    let mut g = grade;
    for y in age..at_age {
        let x = y as f64;
        g += gap * (climb_progress(attr, x + 1.0, 0.0) - climb_progress(attr, x, 0.0)) - yearly_decline(attr, x + 1.0);
    }
    g
}

/// The playing-time rule (§5.2 item 1.4; L27: floor 60%).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DevConfig {
    /// A young player who did not play still gets this share of the year's climb [E].
    pub share_floor: f64,
    /// Playing time counts through this age; above it he gets all of the climb.
    pub share_age_max: i32,
    /// How much better the best clubs teach than an average one: their young players climb this
    /// much more of the way, and those of the worst clubs this much less [E] (#966). 0: every
    /// club is average.
    pub club_spread: f64,
    /// The owner's club, which is average.
    pub my_club: Option<TeamId>,
    /// The part of the year's climb that a player's club gets out of him (1: an average club).
    pub climb: f64,
}

impl Default for DevConfig {
    fn default() -> Self {
        Self {
            share_floor: 0.6,
            share_age_max: 25,
            club_spread: CLUB_SPREAD,
            my_club: None,
            climb: 1.0,
        }
    }
}

/// [`DevConfig::club_spread`] of a new league. Set to MLB's clubs with equal payrolls
/// (docs/calibration/2026-12-26-clubs-apart.md, section 9).
pub const CLUB_SPREAD: f64 = 0.15;
/// The best clubs' level; the worst have its negative.
const BEST: i32 = 2;

/// How well each club teaches its young players, from -2 to 2, with as many clubs at each level
/// as at any other. Drawn from the league's seed (stream `ClubTeaching`), so it never changes.
pub fn teaching(stream_seed: u64, teams: u16) -> Vec<i32> {
    let (n, levels) = (i32::from(teams), 2 * BEST + 1);
    let mut all: Vec<i32> = (0..n)
        .map(|i| (2 * i + 1) * levels / (2 * n) - BEST)
        .collect();
    shuffle(
        &mut rng(stream_seed, Purpose::ClubTeaching, 0, 0, 0),
        &mut all,
    );
    all
}

impl DevConfig {
    /// How well club `team` teaches, from -2 to 2. `clubs` is [`teaching`].
    pub fn level(&self, clubs: &[i32], team: TeamId) -> i32 {
        if self.club_spread == 0.0 || self.my_club == Some(team) {
            0
        } else {
            clubs[usize::from(team)]
        }
    }

    /// These numbers for a player of club `team` (none: a free agent, who learns as at an
    /// average club).
    pub fn at(&self, clubs: &[i32], team: Option<TeamId>) -> DevConfig {
        let level = team.map_or(0, |t| self.level(clubs, t));
        DevConfig {
            climb: 1.0 + self.club_spread * f64::from(level) / f64::from(BEST),
            ..*self
        }
    }

    /// The multiplier m on the year's climb for a player of `age` with playing-time `share`.
    pub fn climb_multiplier(&self, age: i32, share: f64) -> f64 {
        let played = if age <= self.share_age_max {
            self.share_floor + (1.0 - self.share_floor) * share.clamp(0.0, 1.0)
        } else {
            1.0
        };
        played * self.climb
    }
}

/// What one winter did to one player (§5.2), as it is kept and shown: "Command +4".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Growth {
    /// The club he played the season for (none: a free agent).
    pub team: Option<TeamId>,
    /// His playing-time share of the season, in thousandths.
    pub share: u16,
    /// Each attribute that changed, in hundredths of a grade point.
    pub changes: Vec<(Attr, i16)>,
}

impl Growth {
    /// From the changes [`develop`] gives.
    pub fn new(team: Option<TeamId>, share: f64, changes: &[(Attr, f64)]) -> Self {
        let changes = changes
            .iter()
            .map(|(a, d)| (*a, (d * 100.0).round() as i16))
            .filter(|(_, d)| *d != 0)
            .collect();
        Self {
            team,
            share: (share.clamp(0.0, 1.0) * 1000.0).round() as u16,
            changes,
        }
    }
}

/// One year of development (§5.2): `age` is his age in the season just played, `share` his
/// playing time in it (0 to 1). Changes `attrs` and returns the change of each aged attribute
/// in grade points, for the report ("ArmSpeed +2, Command +4"). A value held at a physical
/// limit reports the change he really made.
///
/// new (grade points) = old + up × m − down, with up = G × (r(x + 1) − r(x)) and
/// down = d_f(x + 1 − b) × Lon. The shortfall of a benched young player is never made up.
pub fn develop(role: Role, bp: &Blueprint, attrs: &mut Attrs, age: i32, share: f64, cfg: &DevConfig) -> Vec<(Attr, f64)> {
    let x = age as f64;
    let mult = cfg.climb_multiplier(age, share);
    let mut report = Vec::new();
    for attr in Attr::ALL {
        if attr.age_family().is_none() || !attr.applies(role) {
            continue;
        }
        let up = bp.gap[attr.index()] * (climb_progress(attr, x + 1.0, bp.bloom) - climb_progress(attr, x, bp.bloom));
        let down = yearly_decline(attr, x + 1.0 - bp.bloom) * bp.longevity;
        let delta = up * mult - down;
        if delta != 0.0 {
            // A grade point is the same physical step for every position (§4.3), `ArmStrength`
            // too: its position means differ, its scale does not.
            let was = grade_of(attr, role, attrs.get(attr));
            attrs.set(attr, value_of(attr, role, was + delta));
            report.push((attr, grade_of(attr, role, attrs.get(attr)) - was));
        }
    }
    report
}

/// His attributes at age `age` on the schedule alone: P − G × (1 − r(age)) − the decline
/// accumulated to that age (§5.2 item 1.5). At his draft age this is his first stored value,
/// exactly; later it is what a regular (share 1 every year) has.
pub fn scheduled(role: Role, bp: &Blueprint, age: i32) -> Attrs {
    let mut out = bp.peak;
    for attr in Attr::ALL {
        if attr.age_family().is_none() || !attr.applies(role) {
            continue;
        }
        let behind = bp.gap[attr.index()] * (1.0 - climb_progress(attr, age as f64, bp.bloom));
        let lost: f64 = (CLIMB_START_AGE as i32..age).map(|x| yearly_decline(attr, x as f64 + 1.0 - bp.bloom) * bp.longevity).sum();
        let g = grade_of(attr, role, bp.peak.get(attr)) - behind - lost;
        out.set(attr, value_of(attr, role, g));
    }
    out
}

/// The change in every attribute's grade over one year, by index (0 where none): a helper for
/// reports and tests.
pub fn report_by_index(report: &[(Attr, f64)]) -> [f64; ATTR_COUNT] {
    let mut out = [0.0; ATTR_COUNT];
    for (a, d) in report {
        out[a.index()] = *d;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::{GenConfig, generate};
    use crate::names::NameSet;

    fn sample(id: u32) -> (Role, Blueprint) {
        let g = generate(77, id, 1, &GenConfig::default(), &mut NameSet::new());
        (g.player.role, g.blueprint)
    }

    /// A regular (share 1 every year) reaches his peak exactly and the step-by-step career
    /// equals the closed form at every age.
    #[test]
    fn a_regular_reaches_his_peak_and_matches_the_closed_form() {
        let cfg = DevConfig::default();
        for id in 1..=200 {
            let (role, bp) = sample(id);
            let mut a = scheduled(role, &bp, 18);
            let mut best = [f64::NEG_INFINITY; ATTR_COUNT];
            for age in 18..42 {
                for attr in Attr::ALL {
                    if attr.age_family().is_some() && attr.applies(role) {
                        best[attr.index()] = best[attr.index()].max(a.grade(attr, role));
                    }
                }
                let want = scheduled(role, &bp, age);
                for attr in Attr::ALL {
                    if attr.applies(role) {
                        assert!((a.grade(attr, role) - want.grade(attr, role)).abs() < 1e-6, "id {id} age {age} {}", attr.name());
                    }
                }
                develop(role, &bp, &mut a, age, 1.0, &cfg);
            }
            for attr in Attr::ALL {
                if attr.age_family().is_some() && attr.applies(role) {
                    let peak = bp.peak.grade(attr, role);
                    // The peak is reached unless his decline starts before his climb ends
                    // (a late bloomer with fast-aging legs); never passed.
                    assert!(best[attr.index()] <= peak + 1e-6, "id {id} {}", attr.name());
                    if attr.age_family() == Some(AgeFamily::Mind) {
                        assert!((best[attr.index()] - peak).abs() < 1e-6, "id {id} {}", attr.name());
                    }
                }
            }
        }
    }

    /// agent-models §10 (GitHub issue 11, item 1): no generated player has a value outside
    /// its physical limits at 18, in his career or far into his decline, whether he plays or
    /// sits. A share stays in 0 to 1; a speed, a length, a count or a rate is never below 0.
    #[test]
    fn no_value_leaves_its_physical_limits_at_any_age() {
        use crate::attr::limits;
        let cfg = DevConfig::default();
        let (mut young_at_limit, mut old_at_limit) = (0, 0);
        for id in 1..=3000 {
            let (role, bp) = sample(id);
            for share in [1.0, 0.0] {
                let mut a = scheduled(role, &bp, 18);
                for age in 18..=45 {
                    for attr in Attr::ALL {
                        if !attr.applies(role) || attr.gen_family().is_none() {
                            continue;
                        }
                        let v = a.get(attr);
                        assert!(v.is_finite() && v >= 0.0, "id {id} age {age} {}: {v}", attr.name());
                        if let Some((lo, hi)) = limits(attr, role) {
                            assert!((lo..=hi).contains(&v), "id {id} age {age} {}: {v}", attr.name());
                            young_at_limit += (age == 18 && v == lo) as u32;
                            old_at_limit += (age >= 38 && v == lo) as u32;
                        }
                    }
                    // The stored first value is the schedule's, and it is inside the limits too.
                    if age == 18 {
                        assert_eq!(a, scheduled(role, &bp, 18));
                    }
                    develop(role, &bp, &mut a, age, share, &cfg);
                }
            }
        }
        // The sample holds the cases of the issue: players at a limit at 18 and after 38.
        assert!(young_at_limit > 0 && old_at_limit > 0, "{young_at_limit} at a limit at 18, {old_at_limit} after 38");
    }

    /// The playing-time rule (§5.2): a young player who sat gets 60% of the climb, the
    /// shortfall stays for good, and decline ignores playing time.
    #[test]
    fn a_benched_prospect_grows_less_and_never_catches_up() {
        let cfg = DevConfig::default();
        let (role, bp) = (1..500).map(sample).find(|(r, b)| !r.is_pitcher() && b.bloom.abs() < 0.3).unwrap();
        let (mut regular, mut benched) = (scheduled(role, &bp, 18), scheduled(role, &bp, 18));
        for age in 18..=25 {
            develop(role, &bp, &mut regular, age, 1.0, &cfg);
            develop(role, &bp, &mut benched, age, 0.0, &cfg);
        }
        let attr = Attr::BatSpeed;
        let (r0, b0) = (regular.grade(attr, role), benched.grade(attr, role));
        let climbed = r0 - scheduled(role, &bp, 18).grade(attr, role);
        assert!(climbed > 3.0);
        assert!(((r0 - b0) - 0.4 * climbed).abs() < 1e-6, "benched lost {} of {climbed}", r0 - b0);
        // From 26 on both get the same change: the gap stays.
        for age in 26..38 {
            develop(role, &bp, &mut regular, age, 1.0, &cfg);
            develop(role, &bp, &mut benched, age, 0.0, &cfg);
        }
        assert!(((regular.grade(attr, role) - benched.grade(attr, role)) - (r0 - b0)).abs() < 1e-6);
        // And the decline came: he is below his best.
        assert!(regular.grade(attr, role) < r0 - 5.0);
        // Half playing time gives 80% of the climb.
        assert!((cfg.climb_multiplier(20, 0.5) - 0.8).abs() < 1e-12 && cfg.climb_multiplier(26, 0.0) == 1.0);
    }

    /// §5.2 item 1.6: some clubs teach better than others (#966). As many clubs are good at it
    /// as bad, the owner's club and a free agent are average, and with a spread of 0 all are.
    #[test]
    fn young_players_climb_more_at_a_club_that_teaches_well() {
        let clubs = teaching(5, 30);
        assert_eq!(clubs, teaching(5, 30));
        assert_ne!(clubs, teaching(6, 30));
        for level in -2..=2 {
            assert_eq!(clubs.iter().filter(|x| **x == level).count(), 6);
        }
        for teams in 2..30 {
            assert_eq!(teaching(1, teams).iter().sum::<i32>(), 0, "{teams} clubs");
        }
        let cfg = DevConfig {
            club_spread: 0.2,
            ..DevConfig::default()
        };
        let team = |level| clubs.iter().position(|x| *x == level).unwrap() as TeamId;
        let climb = |cfg: DevConfig, team| cfg.at(&clubs, team).climb_multiplier(26, 1.0);
        for (level, want) in [(2, 1.2), (1, 1.1), (0, 1.0), (-1, 0.9), (-2, 0.8)] {
            assert!((climb(cfg, Some(team(level))) - want).abs() < 1e-12);
        }
        assert_eq!(climb(cfg, None), 1.0);
        assert_eq!(
            climb(
                DevConfig {
                    my_club: Some(team(2)),
                    ..cfg
                },
                Some(team(2))
            ),
            1.0
        );
        assert_eq!(
            climb(
                DevConfig {
                    club_spread: 0.0,
                    ..cfg
                },
                Some(team(2))
            ),
            1.0
        );

        let (role, bp) = (1..500)
            .map(sample)
            .find(|(r, b)| !r.is_pitcher() && b.bloom.abs() < 0.3)
            .unwrap();
        let at = |level| {
            let mut a = scheduled(role, &bp, 18);
            (18..=26).for_each(|age| {
                drop(develop(
                    role,
                    &bp,
                    &mut a,
                    age,
                    1.0,
                    &cfg.at(&clubs, Some(team(level))),
                ))
            });
            a.grade(Attr::BatSpeed, role)
        };
        assert!(at(2) > at(0) && at(0) > at(-2));
    }

    /// §5.3: "for a pitcher about a quarter mph a year, then a half".
    #[test]
    fn a_pitchers_fastball_fades_a_quarter_then_a_half_mph_a_year() {
        let mph_per_point = 1.1 / 10.0 / 0.44704;
        assert!((yearly_decline(Attr::ArmSpeed, 30.0) * mph_per_point - 0.25).abs() < 0.01);
        assert!((yearly_decline(Attr::ArmSpeed, 33.0) * mph_per_point - 0.49).abs() < 0.01);
        assert_eq!(yearly_decline(Attr::ArmSpeed, 28.0), 0.0);
        assert_eq!(yearly_decline(Attr::Discipline, 40.0), 0.0);
        assert_eq!(yearly_decline(Attr::Command, 31.0), 0.0);
        assert_eq!(yearly_decline(Attr::Command, 32.0), 1.0);
        assert_eq!(yearly_decline(Attr::Height, 40.0), 0.0);
    }

    /// Bloom shifts the whole career; an early bloomer has closed part of his gap at 18.
    #[test]
    fn bloom_shifts_the_climb() {
        assert_eq!(climb_progress(Attr::Command, 18.0, 0.0), 0.0);
        assert_eq!(climb_progress(Attr::Command, 27.0, 0.0), 1.0);
        assert!((climb_progress(Attr::Command, 18.0, -1.8) - 0.2).abs() < 1e-12);
        assert_eq!(climb_progress(Attr::Command, 19.0, 2.0), 0.0);
        assert!((climb_progress(Attr::Command, 29.0, 2.0) - 1.0).abs() < 1e-12);
    }
}
