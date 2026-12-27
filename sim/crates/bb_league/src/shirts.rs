//! The numbers on the players' backs.
//!
//! A player's `number_draw` (1–99) only says where he stands among the men of his position.
//! This module turns it into the number he asks for, so that a club's shirts look like a real
//! club's: middle infielders in single digits, pitchers in the thirties to sixties, few high
//! numbers. The draw is what a save stores, so a league from before this table (2026-12-27)
//! keeps its players' bytes.
//!
//! The tables count MLB's 26-man active rosters of 10 August 2022 to 2026, made by
//! `analysis/league/jersey_numbers.py`. The first entry is number 1. Nobody wears 42, which
//! every major-league club has retired.

use crate::player::PlayerId;
use crate::role::Role;

const PITCHER: [u16; 99] = [
    7, 0, 1, 4, 0, 3, 6, 0, 1, 2, 9, 9, 2, 2, 7, 7, 16, 14, 14, 4, 17, 25, 21, 17, 18, 26, 16, 18,
    30, 24, 30, 35, 25, 28, 35, 30, 28, 36, 32, 33, 36, 0, 44, 30, 48, 41, 41, 45, 37, 52, 39, 59,
    33, 49, 48, 42, 39, 50, 46, 32, 38, 41, 27, 32, 38, 35, 21, 34, 1, 17, 20, 13, 13, 24, 20, 6,
    17, 10, 4, 3, 7, 2, 7, 10, 2, 3, 4, 6, 2, 1, 2, 2, 6, 2, 1, 0, 2, 2, 10,
];
const CATCHER: [u16; 99] = [
    0, 5, 3, 6, 1, 2, 6, 6, 8, 6, 5, 13, 13, 11, 16, 9, 6, 8, 0, 8, 14, 4, 7, 9, 8, 5, 9, 9, 5, 8,
    1, 2, 3, 7, 12, 2, 7, 6, 3, 5, 0, 0, 4, 1, 0, 2, 3, 1, 0, 2, 0, 1, 0, 3, 3, 0, 0, 2, 1, 2, 2,
    0, 1, 1, 2, 2, 0, 1, 0, 3, 0, 0, 0, 0, 2, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0,
    1, 0, 0, 0, 0, 3,
];
const CORNER: [u16; 99] = [
    1, 22, 12, 10, 14, 16, 9, 12, 15, 12, 15, 8, 18, 9, 8, 11, 8, 8, 9, 15, 6, 6, 8, 7, 10, 12, 13,
    25, 11, 7, 7, 8, 7, 2, 1, 5, 2, 0, 6, 4, 13, 0, 1, 4, 1, 5, 5, 5, 0, 1, 0, 0, 3, 0, 2, 0, 0, 0,
    0, 0, 0, 0, 1, 2, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 2, 0, 1, 0, 1, 0, 1, 1, 0, 0, 1, 0, 0, 0,
    1, 0, 1, 0, 2, 0, 0, 0, 1,
];
const MIDDLE: [u16; 99] = [
    18, 45, 15, 16, 24, 14, 35, 10, 16, 9, 17, 17, 8, 9, 9, 7, 7, 6, 10, 8, 0, 3, 3, 1, 12, 9, 11,
    7, 2, 3, 3, 1, 9, 0, 6, 0, 4, 1, 7, 0, 0, 0, 1, 4, 0, 2, 4, 1, 3, 9, 0, 1, 0, 0, 1, 1, 0, 0, 1,
    1, 1, 0, 2, 0, 1, 0, 1, 0, 0, 1, 1, 4, 0, 1, 3, 3, 3, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 1, 0, 0, 0,
];
const OUTFIELD: [u16; 99] = [
    12, 12, 25, 15, 12, 9, 21, 23, 15, 17, 8, 21, 12, 11, 23, 25, 20, 20, 5, 10, 19, 27, 17, 12,
    20, 12, 21, 19, 17, 20, 13, 4, 7, 2, 4, 9, 9, 12, 5, 3, 4, 0, 6, 15, 1, 2, 1, 1, 1, 3, 5, 4, 7,
    2, 4, 6, 2, 3, 1, 4, 2, 1, 0, 1, 4, 3, 2, 1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 1, 0, 1, 0, 1, 0, 0, 0,
    1, 2, 5, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 6,
];

/// Retired by every major-league club, for Jackie Robinson.
const RETIRED: u8 = 42;

/// The number that the man of this role, draw (1–99) and id asks for.
pub fn wants(role: Role, draw: u8, id: PlayerId) -> u8 {
    let table = match role {
        Role::SP | Role::RP => &PITCHER,
        Role::C => &CATCHER,
        Role::B1 | Role::B3 => &CORNER,
        Role::B2 | Role::SS => &MIDDLE,
        Role::LF | Role::CF | Role::RF => &OUTFIELD,
    };
    let men: u64 = table.iter().map(|n| u64::from(*n)).sum();
    // His place in line, from 0 to 1 as 32 bits: the draw picks one of 99 stretches, and his id
    // a place in it (99 draws alone could not reach every number a table has).
    let within = u64::from(id.wrapping_mul(0x9E37_79B9));
    let place = (u64::from(draw.clamp(1, 99) - 1) << 32 | within) / 99;
    let mut ahead = (men * place) >> 32;
    for (number, worn) in (1..).zip(table) {
        match ahead.checked_sub(u64::from(*worn)) {
            Some(rest) => ahead = rest,
            None => return number,
        }
    }
    unreachable!("a place in line is always before the end of the line")
}

/// The number nearest to `want` that is not in `used`, the higher one of two.
pub fn nearest_free(want: u8, used: &[bool; 100]) -> u8 {
    let want = want.clamp(1, 99);
    let free = |n: &u8| (1..=99).contains(n) && *n != RETIRED && !used[*n as usize];
    (0..99)
        .flat_map(|step| [want.saturating_add(step), want.saturating_sub(step)])
        .find(free)
        .expect("a club has fewer men than there are numbers")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Over many players each position wears its table: every number's share is right.
    #[test]
    fn each_position_asks_for_the_numbers_of_real_players() {
        let roles = [
            (Role::RP, &PITCHER),
            (Role::C, &CATCHER),
            (Role::B3, &CORNER),
            (Role::SS, &MIDDLE),
            (Role::CF, &OUTFIELD),
        ];
        for (role, table) in roles {
            let mut asked = [0u32; 100];
            let each = 400;
            for id in 0..99 * each {
                asked[wants(role, (id % 99) as u8 + 1, id) as usize] += 1;
            }
            let men: u32 = table.iter().map(|n| u32::from(*n)).sum();
            for (number, worn) in (1..).zip(table) {
                let got = f64::from(asked[number]) / f64::from(99 * each);
                let real = f64::from(*worn) / f64::from(men);
                assert!(
                    (got - real).abs() < 0.002,
                    "{role:?} number {number}: {got:.4}, real {real:.4}"
                );
            }
            assert_eq!(asked[RETIRED as usize], 0);
        }
    }

    /// A whole club still looks like a real one after the men who ask for a taken number have
    /// moved to another: the share in each stretch of numbers is near the rosters' own.
    #[test]
    fn whole_clubs_wear_real_looking_numbers() {
        let hitters = [
            Role::C,
            Role::C,
            Role::B1,
            Role::B2,
            Role::B3,
            Role::SS,
            Role::SS,
            Role::LF,
            Role::LF,
            Role::CF,
            Role::RF,
            Role::RF,
            Role::B1,
        ];
        let roles = || [Role::RP; 13].into_iter().chain(hitters);
        let real = |low: usize, high: usize| {
            let share = |table: &[u16; 99]| {
                let men: u16 = table.iter().sum();
                f64::from(table[low - 1..high].iter().sum::<u16>()) / f64::from(men)
            };
            // The men above by table.
            (13.0 * share(&PITCHER)
                + 2.0 * share(&CATCHER)
                + 3.0 * share(&CORNER)
                + 3.0 * share(&MIDDLE)
                + 5.0 * share(&OUTFIELD))
                / 26.0
        };
        let clubs = 500;
        let mut worn = [0u32; 100];
        for club in 0..clubs {
            let asks = roles().enumerate().map(|(i, role)| {
                let id = club * 26 + i as u32;
                // Any draw from 1 to 99 as likely as another, as `generate` makes them.
                let draw = (blake3::hash(&id.to_le_bytes()).as_bytes()[0] % 99) + 1;
                (id, wants(role, draw, id))
            });
            let numbers = crate::lineup::numbers(asks);
            let mut of_club: Vec<u8> = numbers.values().copied().collect();
            of_club.sort_unstable();
            of_club.dedup();
            assert_eq!(of_club.len(), 26, "two men of club {club} wear one number");
            assert!(!of_club.contains(&RETIRED));
            of_club.iter().for_each(|n| worn[*n as usize] += 1);
        }
        for (low, high) in [
            (1, 9),
            (10, 19),
            (20, 29),
            (30, 39),
            (40, 49),
            (50, 59),
            (60, 69),
            (70, 99),
        ] {
            let got = f64::from(worn[low..=high].iter().sum::<u32>()) / f64::from(clubs * 26);
            let want = real(low, high);
            println!("{low}-{high}: {got:.3}, real {want:.3}");
            assert!(
                (got - want).abs() < 0.03,
                "{low} to {high}: {got:.3}, real {want:.3}"
            );
        }
    }

    #[test]
    fn a_taken_number_gives_the_nearest_free_one() {
        let mut used = [false; 100];
        assert_eq!(nearest_free(7, &used), 7);
        used[7] = true;
        assert_eq!(nearest_free(7, &used), 8);
        used[8] = true;
        assert_eq!(nearest_free(7, &used), 6);
        assert_eq!(nearest_free(RETIRED, &used), 43);
        used[1] = true;
        assert_eq!(nearest_free(1, &used), 2);
        used[99] = true;
        assert_eq!(nearest_free(99, &used), 98);
        assert_eq!(nearest_free(0, &used), 2);
        assert_eq!(nearest_free(255, &used), 98);
    }
}
