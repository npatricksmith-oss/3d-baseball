//! Permanent club IDs in bb_league::teams order. Dimensions in feet [E].
//! Names and palettes adapted from docs/research/city-skylines.
use bb_math::units::FT;
use bb_physics::ball::STORED_RH_PCT;
use bb_physics::ground::Field;

pub const REFERENCE: u16 = 255;
pub const COUNT: u16 = 30;

#[derive(Clone, Copy, Debug)]
pub struct Park {
    pub index: u16,
    pub name: &'static str,
    pub scoreboard: &'static str,
    pub elevation_ft: i16,
    /// Relative humidity of the room where the club keeps its baseballs, %.
    pub ball_rh_pct: f64,
    /// Wall, seats and accent, 24-bit sRGB.
    pub colors: [u32; 3],
    pub field: Field,
}

/// Unknown IDs retain the old neutral field and elevation.
pub fn get(index: u16) -> Park {
    // Club, name, board, palette, elevation, LF/CF/RF, wall tops, backstop/side.
    let (name, scoreboard, colors, elevation_ft, distances, tops, foul) = match index {
        0 => (
            "Charles Bend Park",
            "CHARLES BEND",
            [0x1f5a3a, 0x2f4f8a, 0xf2c84b],
            45,
            [322, 391, 335],
            [29., 9., 8.],
            [46, 40],
        ), // BOS
        1 => (
            "Harlem Yard Park",
            "HARLEM YARD",
            [0x1c2b4a, 0x3a6ea5, 0xe8e8e8],
            35,
            [332, 398, 322],
            [14., 10., 8.],
            [48, 41],
        ), // NYS
        2 => (
            "Lakeshore Yard",
            "LAKESHORE",
            [0x0b2a52, 0xc8102e, 0xf5f5f5],
            250,
            [333, 401, 330],
            [10., 9., 10.],
            [58, 49],
        ), // TOR
        3 => (
            "Patapsco Yard",
            "PATAPSCO",
            [0x3a2c2a, 0xf26b21, 0x111111],
            30,
            [334, 394, 323],
            [10., 9., 11.],
            [53, 46],
        ), // BAL
        4 => (
            "Garrison Channel Park",
            "GARRISON",
            [0x00505c, 0xff8a3d, 0xffd24a],
            15,
            [328, 398, 332],
            [8., 8., 8.],
            [64, 51],
        ), // TAM
        5 => (
            "Stockyards Field",
            "STOCKYARDS",
            [0x2a2a2a, 0xb3282d, 0xd9d9d9],
            595,
            [335, 402, 328],
            [11., 10., 9.],
            [59, 52],
        ), // CHS
        6 => (
            "Cuyahoga Yards",
            "CUYAHOGA",
            [0x1f3a2e, 0xc8452d, 0xe0a526],
            650,
            [329, 396, 322],
            [17., 9., 8.],
            [51, 43],
        ), // CLE
        7 => (
            "Ironworks Field",
            "IRONWORKS",
            [0x2a3f5f, 0xb8601c, 0xd9d4c7],
            600,
            [341, 412, 325],
            [10., 10., 12.],
            [65, 53],
        ), // DET
        8 => (
            "Fountain Bluff Park",
            "FOUNTAIN BLUFF",
            [0x0e2a5c, 0x6f9fd8, 0xe8e4d6],
            900,
            [340, 416, 339],
            [14., 12., 14.],
            [70, 56],
        ), // KC
        9 => (
            "Northgate Field",
            "NORTHGATE",
            [0x1d3f63, 0x3a7d5e, 0xd3dce3],
            830,
            [333, 399, 327],
            [9., 10., 9.],
            [57, 47],
        ), // MIN
        10 => (
            "Sunbird Field",
            "SUNBIRD",
            [0x7a1f2b, 0xd6b25e, 0xe8e4d6],
            155,
            [336, 407, 333],
            [9., 9., 11.],
            [66, 54],
        ), // ANA
        11 => (
            "Gusher Park",
            "GUSHER",
            [0x14304f, 0xe07a20, 0xf2e8cf],
            50,
            [322, 409, 334],
            [13., 9., 9.],
            [55, 45],
        ), // HOU
        12 => (
            "Trinity Range Field",
            "TRINITY",
            [0x1f3a2a, 0xb5342a, 0xe6c068],
            450,
            [335, 404, 336],
            [9., 9., 9.],
            [61, 52],
        ), // DAL
        13 => (
            "Foghorn Field",
            "FOGHORN",
            [0x14304a, 0x2f6b8a, 0x7ac47a],
            40,
            [331, 405, 331],
            [10., 9., 10.],
            [63, 51],
        ), // SEA
        14 => (
            "Estuary Field",
            "ESTUARY",
            [0x20402c, 0xc8a14a, 0xe0812b],
            15,
            [339, 411, 338],
            [9., 9., 9.],
            [80, 65],
        ), // OAK
        15 => (
            "Liberty Row Park",
            "LIBERTY ROW",
            [0x2a3d6b, 0x8a1f2d, 0xd9b24c],
            35,
            [324, 390, 330],
            [12., 8., 9.],
            [49, 41],
        ), // PHI
        16 => (
            "Bridgeview Park",
            "BRIDGEVIEW",
            [0x1b2a4a, 0x2e4a7a, 0xf2a900],
            35,
            [335, 392, 322],
            [19., 9., 8.],
            [47, 42],
        ), // NYE
        17 => (
            "Peachtree Yards",
            "PEACHTREE",
            [0x0e3b2c, 0xc0392b, 0xf4a261],
            1050,
            [330, 405, 332],
            [10., 10., 9.],
            [55, 48],
        ), // ATL
        18 => (
            "Marshals Landing Park",
            "MARSHALS",
            [0x1f3a5f, 0xb3262d, 0xf2f0e6],
            25,
            [330, 394, 332],
            [9., 8., 9.],
            [72, 58],
        ), // WAS
        19 => (
            "Biscayne Palms Park",
            "BISCAYNE PALMS",
            [0x0b8f8c, 0xff5fa2, 0xffd24d],
            10,
            [332, 400, 329],
            [8., 8., 8.],
            [60, 51],
        ), // MIA
        20 => (
            "Gale Harbor Park",
            "GALE HARBOR",
            [0x1b2a4a, 0x3b8ed0, 0xe8eef4],
            595,
            [332, 401, 334],
            [13., 12., 13.],
            [60, 50],
        ), // CHG
        21 => (
            "Riverbend Ballpark",
            "RIVERBEND",
            [0x8b1a1a, 0x20365c, 0xe5e1d4],
            500,
            [322, 400, 327],
            [10., 11., 14.],
            [54, 47],
        ), // CIN
        22 => (
            "Three Rivers Yard",
            "THREE RIVERS",
            [0x2c2c2c, 0xf0b400, 0x8a1c1c],
            735,
            [340, 397, 323],
            [9., 9., 20.],
            [61, 49],
        ), // PIT
        23 => (
            "Gateway Brickyard Park",
            "GATEWAY",
            [0x8a2a1c, 0x12315b, 0xc9c9c9],
            465,
            [328, 395, 331],
            [8., 8., 9.],
            [70, 57],
        ), // STL
        24 => (
            "Kinnickinnic Yard Park",
            "KINNICKINNIC",
            [0x14315a, 0xd8a21b, 0xf2efe4],
            620,
            [330, 403, 335],
            [10., 9., 11.],
            [62, 50],
        ), // MIL
        25 => (
            "Bunker Rim Park",
            "BUNKER RIM",
            [0x2b4a7a, 0xf2b134, 0xfffaf0],
            275,
            [338, 410, 337],
            [9., 10., 9.],
            [75, 60],
        ), // LA
        26 => (
            "Saguaro Yard",
            "SAGUARO",
            [0x6f2d1f, 0xc97b32, 0xefe0b8],
            1100,
            [340, 418, 341],
            [11., 10., 12.],
            [69, 55],
        ), // ARI
        27 => (
            "Platte Terrace Field",
            "PLATTE TERRACE",
            [0x1f3a2e, 0x6b4a8f, 0xd9d9d9],
            5280,
            [341, 425, 341],
            [13., 12., 14.],
            [78, 64],
        ), // DEN
        28 => (
            "Embarcadero Yard",
            "EMBARCADERO",
            [0x123b5e, 0xd1b280, 0xe6552f],
            60,
            [336, 408, 339],
            [8., 8., 8.],
            [74, 61],
        ), // SD
        29 => (
            "China Basin Yard",
            "CHINA BASIN",
            [0x3a3f47, 0xe8552b, 0xf0ede6],
            20,
            [336, 413, 330],
            [9., 10., 23.],
            [69, 54],
        ), // SF
        _ => {
            return Park {
                index: REFERENCE,
                name: "Cedar Hollow Park",
                scoreboard: "CEDAR HOLLOW",
                colors: [0x163d43, 0x3c5d84, 0xf2c84b],
                elevation_ft: 15,
                ball_rh_pct: STORED_RH_PCT,
                field: Field::default(),
            };
        }
    };
    let metres = |feet: i32| f64::from(feet) * FT;
    let [fence_lf, fence_cf, fence_rf] = distances.map(metres);
    let [backstop_m, foul_clear_m] = foul.map(metres);
    let field = Field {
        fence_lf,
        fence_cf,
        fence_rf,
        backstop_m,
        foul_clear_m,
        fence_heights: tops.map(|h| h * FT),
        ..Field::default()
    };
    Park {
        index,
        name,
        scoreboard,
        colors,
        elevation_ft,
        // The Rockies' room is at 65%, the only exception to MLB's standard [S] (San Francisco
        // Chronicle, 2022-05-15).
        ball_rh_pct: if index == 27 { 65.0 } else { STORED_RH_PCT },
        field,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_denver_keeps_its_baseballs_in_damper_air() {
        let ball = |index| {
            let g = crate::game::Game::with_park(
                1,
                false,
                &Default::default(),
                Default::default(),
                index,
            );
            let mu = &g.mus[0];
            (mu.env.ball.mass, mu.bat.contact.e_ref)
        };
        let usual = ball(REFERENCE);
        for index in (0..COUNT).filter(|&i| i != 27) {
            assert_eq!(ball(index), usual);
        }
        let (mass, cor) = ball(27);
        assert!((mass / usual.0 - 1.004_75).abs() < 1e-9);
        assert!((cor / usual.1 - 0.980_65).abs() < 1e-4);
    }

    #[test]
    fn club_parks_fit_and_are_distinct() {
        assert_eq!(get(REFERENCE).field, Field::default());
        for index in 0..COUNT {
            let p = get(index);
            assert_eq!(p.index, index);
            assert!(p.name.is_ascii() && (1..32).contains(&p.name.len()));
            assert!((1..=14).contains(&p.scoreboard.len()));
            assert!(
                p.scoreboard
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b == b' ')
            );
            assert!(p.colors.iter().all(|&rgb| rgb <= 0xffffff));
            assert!((0..=5280).contains(&p.elevation_ft));
            let f = p.field;
            for other in (0..index).chain([REFERENCE]) {
                let q = get(other);
                assert_ne!(p.name, q.name);
                assert_ne!(p.scoreboard, q.scoreboard);
                assert_ne!(f, q.field);
            }
            assert!((117.0..=130.0).contains(&f.fence_cf));
            assert!(f.fence_heights.iter().all(|h| (2.4..=9.0).contains(h)));
            assert!((45.0 * FT..=80.0 * FT).contains(&f.backstop_m));
            assert!((40.0 * FT..=65.0 * FT).contains(&f.foul_clear_m));
            let root = std::f64::consts::SQRT_2;
            // The backstop has positive width and meets each side behind home.
            assert!(f.foul_clear_m < root * f.backstop_m && f.backstop_m < root * f.foul_clear_m);
            assert!(
                0.0 < f.dugout_from_m
                    && f.dugout_from_m < f.dugout_to_m
                    && f.dugout_to_m < f.foul_taper_m
            );
            for (sign, distance) in [(-1., f.fence_lf), (1., f.fence_rf)] {
                assert!((98.0..=104.0).contains(&distance));
                assert!(distance - f.foul_taper_m > f.foul_clear_m);
                let y = distance / root;
                assert!(f.ball_clearance(sign * y, y, 0.).dist.abs() < 1e-9);
                assert!(f.ball_clearance(sign * (y - 0.1), y - 0.1, 0.).dist > 0.);
            }
        }
    }
}

#[cfg(test)]
mod denver;
