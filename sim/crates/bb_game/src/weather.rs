//! Game-time weather. Wind blows toward the given bearing, clockwise from centre.
use bb_math::rng::{KeyedRng, Purpose, RngKey};
use bb_math::units::{DEG, MPH};
use bb_math::{Vec3, m};
use bb_physics::FlightEnv;
use bb_physics::atmosphere::{Weather, air_density};
use bb_physics::ball::{STORED_RH_PCT, stored_cor_share};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Conditions {
    pub wind_mph: u8,
    pub toward_deg: u16,
    pub temp_f: i16,
    pub humidity_pct: u8,
    pub elevation_ft: i16,
    pub rain: bool,
    /// First pitch, minutes after midnight by the park's clock. 0: not known.
    pub first_pitch_min: u16,
    /// The league day (1 = April 1). 0: not known.
    pub league_day: u16,
    /// The sun is out: no cloud before it.
    pub sunny: bool,
}

/// January 1 is day 1 of the year, and league day 1 is April 1.
const DAYS_BEFORE_APRIL: f64 = 90.0;
/// How long a pitch takes with everything between it and the next, minutes: a nine-inning game
/// of 2024 took 2 h 36 min [SOURCED: AP, 2024-10-01], for about 292 pitches [E].
const PITCH_MIN: f64 = 156.0 / 292.0;
/// The share of games that start before 5 PM, Monday to Sunday (9,888 MLB games, 2022 to 2025).
const DAY_SHARE: [f64; 7] = [0.13, 0.05, 0.39, 0.48, 0.07, 0.50, 0.94];
/// Opening day is a Thursday, as MLB's usually is [C].
const OPENING_WEEKDAY: u16 = 3;
/// First pitches, minutes after midnight, with their shares (MLB, parks without a roof).
const DAY_STARTS: [(u16, f64); 4] = [
    (12 * 60 + 10, 0.12),
    (13 * 60 + 10, 0.67),
    (14 * 60 + 10, 0.03),
    (16 * 60 + 5, 0.18),
];
const NIGHT_STARTS: [(u16, f64); 4] = [
    (18 * 60 + 10, 0.12),
    (18 * 60 + 40, 0.31),
    (19 * 60 + 5, 0.52),
    (19 * 60 + 40, 0.05),
];
/// Of the dry day games in parks without a roof, the share that MLB's own game report calls
/// sunny, clear or partly cloudy.
const SUNNY_SHARE: f64 = 0.73;

impl Default for Conditions {
    fn default() -> Self {
        Self {
            wind_mph: 0,
            toward_deg: 0,
            temp_f: 70,
            humidity_pct: 50,
            elevation_ft: 15,
            rain: false,
            first_pitch_min: 0,
            league_day: 0,
            sunny: false,
        }
    }
}

impl Conditions {
    pub fn flight(self) -> FlightEnv {
        let weather = Weather {
            temp_f: self.temp_f.into(),
            rh_pct: self.humidity_pct.into(),
            elev_ft: self.elevation_ft.into(),
            ..Default::default()
        };
        FlightEnv {
            wind: self.wind(),
            ..FlightEnv::new(air_density(&weather))
        }
    }

    pub(crate) fn wind(self) -> Vec3 {
        let angle = self.toward_deg as f64 * DEG;
        Vec3::new(m::sin(angle), m::cos(angle), 0.0) * (self.wind_mph as f64 * MPH)
    }

    /// One gust per pitch through the end of the play, around the recorded mean [E].
    pub(crate) fn wind_for_play(self, seed: u64, play: u32) -> Vec3 {
        if self.wind_mph == 0 {
            return Vec3::ZERO;
        }
        let mut rng = KeyedRng::new(RngKey {
            game_seed: seed,
            play_index: play,
            agent_id: 0,
            purpose: Purpose::Weather,
            sub_index: 1,
        });
        self.wind() * (1.0 + 0.10 * rng.truncated_normal(2.5))
    }

    /// The way to the sun as pitch `play` of a game in `park` is thrown, while it shines on the
    /// field. `None` at night, under cloud, or when the time is not known.
    pub fn sun(self, park: u16, play: u32) -> Option<Vec3> {
        if !self.sunny || self.rain || self.first_pitch_min == 0 {
            return None;
        }
        let minute = self.first_pitch_min as f64 + play as f64 * PITCH_MIN;
        crate::sun::toward(
            crate::sun::site(park),
            DAYS_BEFORE_APRIL + self.league_day as f64,
            minute,
        )
    }

    /// Approximate outdoor climates [E]. Day 1 is opening day in early spring.
    pub fn seeded(seed: u64, park: u16, day: u16) -> Self {
        let mut rng = KeyedRng::new(RngKey {
            game_seed: seed,
            play_index: day.into(),
            agent_id: park,
            purpose: Purpose::Weather,
            sub_index: 0,
        });
        let elevation_ft = crate::park::get(park).elevation_ft;
        // Spring and midsummer game temperatures, typical humidity, fraction in light rain.
        let (spring, summer, humidity, wet) = match park {
            4 | 19 => (76., 86., 74., 0.16),
            11 | 12 | 17 => (67., 89., 63., 0.10),
            10 | 25 | 28 => (63., 76., 55., 0.02),
            14 | 29 => (57., 66., 70., 0.03),
            13 => (51., 72., 68., 0.10),
            26 => (77., 100., 26., 0.02),
            27 => (51., 81., 38., 0.06),
            0 | 2 | 5..=7 | 9 | 20 | 24 => (47., 77., 60., 0.10),
            _ => (55., 83., 60., 0.09),
        };
        // Map the seasonal cosine from opening day (0) to high summer (1).
        let heat = (m::cos((day as f64 - 110.) * 360. * DEG / 365.) + 0.30) / 1.30;
        let rain = rng.uniform() < wet;
        let temp = spring + (summer - spring) * heat - if rain { 5. } else { 0. };
        let breeze = if matches!(park, 5 | 20 | 29) { 10. } else { 7. };
        let mut c = Self {
            elevation_ft,
            rain,
            temp_f: rng.gauss(temp, 6.).round().clamp(38., 108.) as i16,
            humidity_pct: rng
                .gauss(if rain { 92. } else { humidity }, if rain { 4. } else { 12. })
                .round()
                .clamp(10., 100.) as u8,
            wind_mph: rng.gauss(breeze, 4.).round().clamp(0., 24.) as u8,
            toward_deg: (rng.uniform() * 360.) as u16,
            league_day: day,
            ..Self::default()
        };
        let weekday = (day + 6 + OPENING_WEEKDAY) % 7;
        let starts = if rng.uniform() < DAY_SHARE[weekday as usize] {
            DAY_STARTS
        } else {
            NIGHT_STARTS
        };
        let mut u = rng.uniform();
        c.first_pitch_min = starts
            .iter()
            .find(|s| {
                u -= s.1;
                u < 0.0
            })
            .unwrap_or(&starts[3])
            .0;
        c.sunny = rng.uniform() < SUNNY_SHARE && !rain;
        c
    }

    /// The air of the day, and the club's baseballs, stored at `ball_rh_pct`.
    pub(crate) fn prepare(self, ball_rh_pct: f64, matchups: &mut [crate::pa::Matchup]) {
        if self == Self::default() && ball_rh_pct == STORED_RH_PCT {
            return;
        }
        let mut env = self.flight();
        env.ball = env.ball.stored_at(ball_rh_pct);
        for mu in matchups {
            mu.env = env;
            mu.bat.contact.e_ref *= stored_cor_share(ball_rh_pct);
            // Wet seams widen the release angle distribution [E].
            if self.rain {
                mu.knobs.command *= 1.10;
            }
            mu.refresh_for_game();
        }
    }

    pub(crate) fn start_factor(self) -> f64 {
        if self.rain { 1.08 } else { 1.0 }
    }

    pub(crate) fn fielder(self, mut a: crate::play::FielderAttrs) -> crate::play::FielderAttrs {
        if self.rain {
            a.tau_a *= self.start_factor();
            a.arm_sigma *= 1.15;
        }
        a
    }
}
