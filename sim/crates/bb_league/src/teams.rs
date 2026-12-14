//! The clubs: leagues, divisions and fixed interleague rivals (league-spec §2.1; L1, L15).
//! Cities, nicknames and league names are data and editable; the shape (two leagues of three
//! divisions of five) is what the 162-game schedule is built for ([`crate::schedule`]).

use crate::player::TeamId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Team {
    pub id: TeamId,
    pub city: String,
    pub nickname: String,
    /// Two or three capitals for box scores and standings, unique in the league.
    pub abbr: String,
    /// 0 or 1.
    pub league: u8,
    /// 0 East, 1 Central, 2 West.
    pub division: u8,
    /// His fixed rival in the other league (a full-size league); himself in a small league.
    pub rival: TeamId,
}

impl Team {
    pub fn name(&self) -> String {
        format!("{} {}", self.city, self.nickname)
    }
}

pub const LEAGUE_NAMES: [&str; 2] = ["Liberty League", "Frontier League"];
pub const DIVISION_NAMES: [&str; 3] = ["East", "Central", "West"];

/// The 30 clubs of league-spec §2.1, in id order: Liberty East, Central, West, then Frontier
/// East, Central, West (five each). The rival of each Liberty club is the Frontier club at the
/// same place in the same division.
const CLUBS: [(&str, &str, &str); 30] = [
    ("Boston", "Lanterns", "BOS"),
    ("New York", "Skyliners", "NYS"),
    ("Toronto", "Northmen", "TOR"),
    ("Baltimore", "Stevedores", "BAL"),
    ("Tampa", "Pelicans", "TAM"),
    ("Chicago", "Smokestacks", "CHS"),
    ("Cleveland", "Ironmen", "CLE"),
    ("Detroit", "Foundry", "DET"),
    ("Kansas City", "Cattlemen", "KC"),
    ("Minneapolis", "Loons", "MIN"),
    ("Anaheim", "Sunbirds", "ANA"),
    ("Houston", "Wildcatters", "HOU"),
    ("Dallas", "Wranglers", "DAL"),
    ("Seattle", "Foghorns", "SEA"),
    ("Oakland", "Redwoods", "OAK"),
    // Frontier League, each across from his rival.
    ("Philadelphia", "Bellringers", "PHI"),
    ("New York", "Empires", "NYE"),
    ("Atlanta", "Peachtrees", "ATL"),
    ("Washington", "Marshals", "WAS"),
    ("Miami", "Flamingos", "MIA"),
    ("Chicago", "Gales", "CHG"),
    ("Cincinnati", "Rivermen", "CIN"),
    ("Pittsburgh", "Forge", "PIT"),
    ("St. Louis", "Gateways", "STL"),
    ("Milwaukee", "Dairymen", "MIL"),
    ("Los Angeles", "Sunsets", "LA"),
    ("Arizona", "Scorpions", "ARI"),
    ("Denver", "Summit", "DEN"),
    ("San Diego", "Sailors", "SD"),
    ("San Francisco", "Fogcutters", "SF"),
];

/// The full-size league of league-spec §2.1.
pub fn default_teams() -> Vec<Team> {
    CLUBS
        .iter()
        .enumerate()
        .map(|(i, (city, nick, abbr))| Team { id: i as TeamId, city: city.to_string(), nickname: nick.to_string(), abbr: abbr.to_string(), league: (i / 15) as u8, division: ((i % 15) / 5) as u8, rival: ((i + 15) % 30) as TeamId })
        .collect()
}

/// A small test league (league-spec §2.1 item 1): `n` clubs in one league and one division,
/// the first `n` of the full list, with no rivals.
pub fn small_teams(n: u16) -> Vec<Team> {
    default_teams().into_iter().take(n as usize).map(|t| Team { league: 0, division: 0, rival: t.id, ..t }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_league_is_two_by_three_by_five_with_paired_rivals() {
        let t = default_teams();
        assert_eq!(t.len(), 30);
        for l in 0..2u8 {
            for d in 0..3u8 {
                assert_eq!(t.iter().filter(|x| x.league == l && x.division == d).count(), 5);
            }
        }
        for x in &t {
            let r = &t[x.rival as usize];
            assert_eq!(r.rival, x.id);
            assert_ne!(r.league, x.league);
            assert_eq!(r.division, x.division, "{} and {}", x.name(), r.name());
        }
        let mut abbr: Vec<&str> = t.iter().map(|x| x.abbr.as_str()).collect();
        abbr.sort_unstable();
        abbr.dedup();
        assert_eq!(abbr.len(), 30);
        let mut names: Vec<String> = t.iter().map(|x| x.nickname.clone()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 30);
    }
}
