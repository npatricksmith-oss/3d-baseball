//! Where the sun stands over a park (#148, docs/calibration/2026-12-25-lost-in-the-sun.md).
use bb_math::units::DEG;
use bb_math::{Vec3, m};

/// A park's place on the earth and the way it faces.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub lat_deg: f64,
    /// East is positive.
    pub lon_deg: f64,
    /// The hours that its summer clock is ahead of Greenwich.
    pub clock_h: f64,
    /// The way from home plate to centre field, degrees clockwise from north.
    pub faces_deg: f64,
}

/// Below this height the stands keep the sun off the field, degrees [SOURCED: MLB 2021 to 2025:
/// of the balls within 7° of a sun lower than this, as many are caught as of any others].
const OVER_THE_STANDS_DEG: f64 = 10.0;

/// A club park has the place of the city's major-league park and faces the same way (MLB's own
/// venue data, statsapi.mlb.com). The reference park is put in Boston, for its climate, and
/// faces east-northeast, as the Official Baseball Rules (2.01) advise. The clubs' order is
/// `park::get`'s.
#[rustfmt::skip]
pub fn site(park: u16) -> Site {
    let (lat_deg, lon_deg, clock_h, faces_deg) = match park {
        0 => (42.35, -71.10, -4., 45.),   // BOS
        1 => (40.83, -73.93, -4., 75.),   // NYS
        2 => (43.64, -79.39, -4., 345.),  // TOR
        3 => (39.28, -76.62, -4., 31.),   // BAL
        4 => (27.77, -82.65, -4., 359.),  // TAM
        5 => (41.83, -87.63, -5., 127.),  // CHS
        6 => (41.50, -81.69, -4., 0.),    // CLE
        7 => (42.34, -83.05, -4., 150.),  // DET
        8 => (39.05, -94.48, -5., 46.),   // KC
        9 => (44.98, -93.28, -5., 129.),  // MIN
        10 => (33.80, -117.88, -7., 44.), // ANA
        11 => (29.76, -95.36, -5., 343.), // HOU
        12 => (32.75, -97.08, -5., 30.),  // DAL
        13 => (47.59, -122.33, -7., 49.), // SEA
        14 => (37.75, -122.20, -7., 55.), // OAK
        15 => (39.91, -75.17, -4., 9.),   // PHI
        16 => (40.76, -73.85, -4., 13.),  // NYE
        17 => (33.89, -84.47, -4., 145.), // ATL
        18 => (38.87, -77.01, -4., 28.),  // WAS
        19 => (25.78, -80.22, -4., 128.), // MIA
        20 => (41.95, -87.66, -5., 37.),  // CHG
        21 => (39.10, -84.51, -4., 122.), // CIN
        22 => (40.45, -80.01, -4., 116.), // PIT
        23 => (38.62, -90.19, -5., 62.),  // STL
        24 => (43.03, -87.97, -5., 129.), // MIL
        25 => (34.07, -118.24, -7., 26.), // LA
        26 => (33.45, -112.07, -7., 0.),  // ARI
        27 => (39.76, -104.99, -6., 4.),  // DEN
        28 => (32.71, -117.16, -7., 0.),  // SD
        29 => (37.78, -122.39, -7., 85.), // SF
        _ => (42.35, -71.10, -4., 67.5),
    };
    Site { lat_deg, lon_deg, clock_h, faces_deg }
}

/// How high the sun stands and its bearing clockwise from centre field, degrees, `minute` minutes
/// after midnight by the park's clock on day `year_day` of the year (1 = January 1). Good to about
/// half a degree (Cooper's declination and the equation of time as in Duffie & Beckman, Solar
/// Engineering of Thermal Processes, §1.5–1.6).
pub fn height_and_bearing(site: Site, year_day: f64, minute: f64) -> (f64, f64) {
    let b = (year_day - 81.0) * 360.0 / 364.0 * DEG;
    let decl = 23.45 * DEG * m::sin((284.0 + year_day) * 360.0 / 365.0 * DEG);
    let equation_min = 9.87 * m::sin(2.0 * b) - 7.53 * m::cos(b) - 1.5 * m::sin(b);
    let solar_min = minute - 60.0 * site.clock_h + 4.0 * site.lon_deg + equation_min;
    let hour = (solar_min / 4.0 - 180.0) * DEG;
    let lat = site.lat_deg * DEG;
    let up = m::asin(m::sin(lat) * m::sin(decl) + m::cos(lat) * m::cos(decl) * m::cos(hour));
    let east = -m::cos(decl) * m::sin(hour);
    let north = m::sin(decl) * m::cos(lat) - m::cos(decl) * m::sin(lat) * m::cos(hour);
    let bearing = m::atan2(east, north) / DEG - site.faces_deg;
    (up / DEG, bearing.rem_euclid(360.0))
}

/// The unit vector to the sun in the field's axes (x to right field, y to centre, z up), while it
/// stands above the stands.
pub fn toward(site: Site, year_day: f64, minute: f64) -> Option<Vec3> {
    let (up, bearing) = height_and_bearing(site, year_day, minute);
    (up > OVER_THE_STANDS_DEG).then(|| {
        let (up, to) = (up * DEG, bearing * DEG);
        Vec3::new(m::sin(to) * m::cos(up), m::cos(to) * m::cos(up), m::sin(up))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// NOAA's solar calculator method gives these for the places and times of real first pitches
    /// (computed with the Astronomical Almanac's low-precision formula, good to 0.01°).
    #[test]
    fn the_sun_stands_where_the_almanac_puts_it() {
        for (park, day, minute, up, north) in ALMANAC {
            let s = site(park);
            let (h, b) = height_and_bearing(s, day, minute);
            let north_b = (b + s.faces_deg).rem_euclid(360.0);
            assert!(
                (h - up).abs() < 0.7,
                "park {park} day {day}: {h:.2} up, not {up}"
            );
            assert!(
                (north_b - north).abs() < 1.5,
                "park {park} day {day}: bearing {north_b:.2}, not {north}"
            );
        }
    }

    /// Park, day of the year, minute, height, bearing from north.
    const ALMANAC: [(u16, f64, f64, f64, f64); 4] = [
        (0, 100.0, 815.0, 54.19, 201.22),
        (25, 172.0, 960.0, 48.43, 267.76),
        (20, 215.0, 860.0, 59.59, 222.05),
        (13, 270.0, 930.0, 30.59, 224.95),
    ];

    #[test]
    fn a_low_sun_is_behind_the_stands_and_a_night_game_has_none() {
        let s = site(0);
        assert!(toward(s, 172.0, 13.0 * 60.0).is_some());
        assert!(toward(s, 172.0, 22.0 * 60.0).is_none());
        let v = toward(s, 172.0, 16.0 * 60.0).unwrap();
        assert!((v.norm() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn an_afternoon_sun_stands_behind_home_or_the_infield_in_every_park() {
        // Parks are built so that the batter does not look into the afternoon sun.
        for park in 0..crate::park::COUNT {
            let (_, b) = height_and_bearing(site(park), 180.0, 16.0 * 60.0 + 30.0);
            assert!((90.0..345.0).contains(&b), "park {park}: {b:.0}");
        }
    }
}
