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

/// Fabric colours in 24-bit sRGB. The primary doubles as the road shirt.
/// Keep the design with the permanent club id so older saves get it too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uniform {
    pub primary: u32,
    pub accent: u32,
    pub home: u32,
    pub cut: &'static str,
}

impl Team {
    pub fn uniform(&self) -> Uniform {
        CLUBS[self.id as usize].3
    }
}

const fn kit(primary: u32, accent: u32, home: u32, cut: &'static str) -> Uniform {
    Uniform { primary, accent, home, cut }
}

/// The 30 clubs of league-spec §2.1, in id order: Liberty East, Central, West, then Frontier
/// East, Central, West (five each). The rival of each Liberty club is the Frontier club at the
/// same place in the same division.
const CLUBS: [(&str, &str, &str, Uniform); 30] = [
    ("Boston", "Lanterns", "BOS", kit(0x812439, 0xffb339, 0xeae1c9, "piping")),
    ("New York", "Skyliners", "NYS", kit(0x164878, 0x70d5fa, 0xe2eaf1, "pins")),
    ("Toronto", "Northmen", "TOR", kit(0x9f172c, 0x68b7d8, 0xf0efea, "raglan")),
    ("Baltimore", "Stevedores", "BAL", kit(0x154457, 0xf58632, 0xe2e8eb, "bands")),
    ("Tampa", "Pelicans", "TAM", kit(0x007570, 0xffa375, 0xeee6d4, "yoke")),
    ("Chicago", "Smokestacks", "CHS", kit(0x31323c, 0xe14b36, 0xdee1e6, "pins")),
    ("Cleveland", "Ironmen", "CLE", kit(0x702833, 0xaac2cc, 0xece7dd, "yoke")),
    ("Detroit", "Foundry", "DET", kit(0x233e67, 0xff6323, 0xdfe8f0, "raglan")),
    ("Kansas City", "Cattlemen", "KC", kit(0x643824, 0xd7a259, 0xece0c4, "piping")),
    ("Minneapolis", "Loons", "MIN", kit(0x14364d, 0x50d6b7, 0xe6ecea, "bands")),
    ("Anaheim", "Sunbirds", "ANA", kit(0xb43220, 0xffd341, 0xf2e6cf, "yoke")),
    ("Houston", "Wildcatters", "HOU", kit(0x163754, 0xe3b139, 0xece3ce, "piping")),
    ("Dallas", "Wranglers", "DAL", kit(0x255095, 0xc88950, 0xe6ebed, "pins")),
    ("Seattle", "Foghorns", "SEA", kit(0x205960, 0xd3e64e, 0xdce6e6, "bands")),
    ("Oakland", "Redwoods", "OAK", kit(0x174b35, 0xdd7347, 0xeae3cb, "raglan")),
    // Frontier League, each across from his rival.
    ("Philadelphia", "Bellringers", "PHI", kit(0x273e90, 0xedb664, 0xeee7dc, "piping")),
    ("New York", "Empires", "NYE", kit(0x412461, 0xd9af58, 0xeae5ed, "pins")),
    ("Atlanta", "Peachtrees", "ATL", kit(0x145944, 0xffa68d, 0xf3e4d6, "bands")),
    ("Washington", "Marshals", "WAS", kit(0x922238, 0xd3b372, 0xeae7de, "pins")),
    ("Miami", "Flamingos", "MIA", kit(0x00687b, 0xff659e, 0xe7eeee, "raglan")),
    ("Chicago", "Gales", "CHG", kit(0x24649c, 0x9ae3f4, 0xe2edf3, "yoke")),
    ("Cincinnati", "Rivermen", "CIN", kit(0xa42330, 0x66cecb, 0xeeeae1, "bands")),
    ("Pittsburgh", "Forge", "PIT", kit(0x28262a, 0xffb413, 0xeae4d4, "raglan")),
    ("St. Louis", "Gateways", "STL", kit(0x8e2848, 0x82bcee, 0xece7e8, "piping")),
    ("Milwaukee", "Dairymen", "MIL", kit(0x234475, 0xf9d659, 0xf1e6c8, "bands")),
    ("Los Angeles", "Sunsets", "LA", kit(0x683480, 0xff8062, 0xf0e2db, "bands")),
    ("Arizona", "Scorpions", "ARI", kit(0x702e27, 0x39d4bb, 0xeedbc5, "yoke")),
    ("Denver", "Summit", "DEN", kit(0x413889, 0x97d6ec, 0xe8ebf0, "raglan")),
    ("San Diego", "Sailors", "SD", kit(0x102c5b, 0xe8c27c, 0xf0ebda, "pins")),
    ("San Francisco", "Fogcutters", "SF", kit(0x304955, 0xff714b, 0xe0e5e5, "piping")),
];

/// The full-size league of league-spec §2.1.
pub fn default_teams() -> Vec<Team> {
    CLUBS
        .iter()
        .enumerate()
        .map(|(i, (city, nick, abbr, _))| Team { id: i as TeamId, city: city.to_string(), nickname: nick.to_string(), abbr: abbr.to_string(), league: (i / 15) as u8, division: ((i % 15) / 5) as u8, rival: ((i + 15) % 30) as TeamId })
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
    fn each_club_has_its_own_dark_road_shirt_and_light_home_kit() {
        let mut roads = std::collections::HashSet::new();
        let mut homes = std::collections::HashSet::new();
        let brightness = |rgb: u32| {
            (299 * (rgb >> 16) + 587 * ((rgb >> 8) & 255) + 114 * (rgb & 255)) / 1000
        };
        for team in default_teams() {
            let u = team.uniform();
            assert!(roads.insert(u.primary) && homes.insert((u.home, u.cut)));
            assert!(brightness(u.primary) < 100 && brightness(u.home) > 210);
            assert!(brightness(u.accent) > brightness(u.primary) + 40);
            assert!(matches!(u.cut, "pins" | "bands" | "raglan" | "yoke" | "piping"));
        }
    }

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
