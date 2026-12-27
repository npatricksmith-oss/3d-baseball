//! What each pitcher's pitches did, by pitch type, from one game's log (stats-engine-spec
//! §3.5): how many, the release speed and spin, the movement and the misses.
//!
//! **Movement** is what the spin did to the ball: where it passed the front of the plate, less
//! where the same release with no spin would have passed [S: MLB Statcast glossary, "Induced
//! Vertical Break": movement against a pitch thrown at the same velocity with no spin]. Both
//! flights are flown again here from the release in the log, through the game's own air.

use std::collections::BTreeMap;

use bb_math::units::{DEG, MPH, radps_to_rpm};
use bb_math::{Vec3, m};
use bb_physics::flight::{Crossing, fly};
use bb_physics::zone::Y_JUDGE;
use bb_physics::{BallState, FlightEnv};
use bb_schema::ev::{self, EventBody};
use bb_schema::log::{self, LogError};

/// The step of the flights here, s. Ten times the game's, and the plate crossing moves by less
/// than a millimetre.
const STEP_S: f64 = 0.02;

/// Totals of one pitcher's pitches of one type. Whole numbers that only add, so the order of
/// the games cannot change them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PitchSum {
    pub n: u32,
    pub swings: u32,
    pub whiffs: u32,
    /// Release speeds, mm/s, and spins, rpm.
    pub speed_mmps: i64,
    pub spin_rpm: i64,
    /// Pitches that reached the plate, and their movement in micrometres: up, and toward the
    /// pitcher's arm side.
    pub tracked: u32,
    pub rise_um: i64,
    pub run_um: i64,
}

impl PitchSum {
    pub fn add(&mut self, o: &PitchSum) {
        self.n += o.n;
        self.swings += o.swings;
        self.whiffs += o.whiffs;
        self.speed_mmps += o.speed_mmps;
        self.spin_rpm += o.spin_rpm;
        self.tracked += o.tracked;
        self.rise_um += o.rise_um;
        self.run_um += o.run_um;
    }
}

/// By pitcher (league id) and pitch type (`bb_schema::PitchType`).
pub type PitchBook = BTreeMap<(u32, u8), PitchSum>;

/// The short name of a pitch type, as Baseball Savant writes it.
pub fn pitch_code(ty: u8) -> &'static str {
    [
        "", "FF", "SI", "FC", "SL", "ST", "SV", "CU", "KC", "CH", "FS",
    ]
    .get(ty as usize)
    .copied()
    .unwrap_or("")
}

/// Where a release passes the front of the plate, if it gets there.
fn crossing(env: &FlightEnv, r: Vec3, v: Vec3, w: Vec3) -> Option<Vec3> {
    let path = fly(
        env,
        BallState { r, v, w },
        0.0,
        STEP_S,
        &[Crossing::YBelow(Y_JUDGE)],
        2.0,
    );
    path.stop.map(|_| path.last().s.r)
}

/// The air of the game: its density and mean wind. (The gust of each pitch is not in the log.)
fn air(header: ev::LogHeader<'_>) -> FlightEnv {
    let Some(park) = header
        .config()
        .and_then(|c| c.park())
        .filter(|p| p.air_density_kgm3() > 0.0)
    else {
        return FlightEnv::default_env();
    };
    let toward = f64::from(park.wind_toward_deg()) * DEG;
    let wind = Vec3::new(m::sin(toward), m::cos(toward), 0.0) * (f64::from(park.wind_mph()) * MPH);
    FlightEnv {
        wind,
        ..FlightEnv::new(park.air_density_kgm3())
    }
}

/// Every pitch of a game, summed by pitcher and type.
pub fn pitches(bytes: &[u8]) -> Result<PitchBook, LogError> {
    let view = log::read(bytes)?;
    let env = air(view.header);
    // Who throws left-handed, and who is on each mound now (away, home).
    let mut lefty: BTreeMap<u32, bool> = BTreeMap::new();
    let mut mound = [0u32; 2];
    if let Some(config) = view.header.config() {
        for (side, team) in [config.away(), config.home()].into_iter().enumerate() {
            for e in team.and_then(|t| t.roster()).iter().flatten() {
                lefty.insert(e.player_id(), e.throws() == bb_schema::Hand::Left);
                if e.position().0 == 1 && (e.agent_id() != 0 || e.field_agent_id() != 0) {
                    mound[side] = e.player_id();
                }
            }
        }
    }
    let mut book = PitchBook::new();
    for play in &view.plays {
        let Some(events) = play.events() else {
            continue;
        };
        // A change comes before the pitch of its record.
        for s in events.iter().filter_map(|e| e.body_as_substitution()) {
            if s.position().0 == 1 {
                mound[(s.in_agent() >> 8) as usize & 1] = s.in_player();
            }
        }
        let Some(release) = events.iter().find_map(|e| e.body_as_pitch_released()) else {
            continue;
        };
        let (Some(r), Some(v), Some(w)) = (release.r(), release.v(), release.w()) else {
            continue;
        };
        let [r, v, w] = [r, v, w].map(|a| Vec3::new(a.x(), a.y(), a.z()));
        let pitcher = mound[(release.pitcher() >> 8) as usize & 1];
        let sum = book.entry((pitcher, release.pitch_type().0)).or_default();
        sum.n += 1;
        sum.speed_mmps += (v.norm() * 1e3).round() as i64;
        sum.spin_rpm += radps_to_rpm(w.norm()).round() as i64;
        for e in events.iter() {
            match e.body_type() {
                EventBody::SwingRecorded => {
                    sum.swings += u32::from(e.body_as_swing_recorded().unwrap().swung())
                }
                EventBody::PitchResult => {
                    sum.whiffs += u32::from(matches!(
                        e.body_as_pitch_result().unwrap().outcome(),
                        ev::PitchOutcome::SwingingStrike | ev::PitchOutcome::MissedBunt
                    ))
                }
                _ => {}
            }
        }
        if let (Some(spun), Some(still)) =
            (crossing(&env, r, v, w), crossing(&env, r, v, Vec3::ZERO))
        {
            let moved = spun - still;
            // +X is the pitcher's left.
            let arm_side = if lefty.get(&pitcher).copied().unwrap_or(false) {
                1.0
            } else {
                -1.0
            };
            sum.tracked += 1;
            sum.rise_um += (moved.z * 1e6).round() as i64;
            sum.run_um += (moved.x * arm_side * 1e6).round() as i64;
        }
    }
    Ok(book)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bb_physics::flight::DT_PITCH;

    /// A fastball, a sweeper and a slow curve from a right-hander's hand.
    fn releases() -> [(Vec3, Vec3, Vec3); 3] {
        let r = Vec3::new(-0.6, 16.6, 1.8);
        [
            (
                r,
                Vec3::new(1.2, -42.0, -1.6),
                Vec3::new(-220.0, 10.0, 90.0),
            ),
            (
                r,
                Vec3::new(1.6, -37.0, 0.2),
                Vec3::new(40.0, 120.0, -230.0),
            ),
            (
                r,
                Vec3::new(1.0, -34.0, 1.2),
                Vec3::new(260.0, 40.0, -120.0),
            ),
        ]
    }

    #[test]
    fn a_long_step_finds_the_same_crossing_as_the_games() {
        let env = FlightEnv::default_env();
        for (r, v, w) in releases() {
            let start = BallState { r, v, w };
            let game = fly(
                &env,
                start,
                0.0,
                DT_PITCH,
                &[Crossing::YBelow(Y_JUDGE)],
                2.0,
            );
            let here = crossing(&env, r, v, w).unwrap();
            assert!(
                (here - game.last().s.r).norm() < 1e-3,
                "{here:?} {:?}",
                game.last().s.r
            );
        }
    }

    #[test]
    fn backspin_lifts_and_a_mirrored_pitch_moves_the_other_way() {
        let env = FlightEnv::default_env();
        let moved =
            |r, v, w| crossing(&env, r, v, w).unwrap() - crossing(&env, r, v, Vec3::ZERO).unwrap();
        let [(r, v, w), _, (_, slow, over)] = releases();
        assert!(moved(r, v, w).z > 0.2);
        assert!(moved(r, slow, over).z < -0.1);
        // A mirror turns x of a path around, and y and z of a spin.
        let mirror = |a: Vec3| Vec3::new(-a.x, a.y, a.z);
        let (right, left) = (moved(r, v, w), moved(mirror(r), mirror(v), -mirror(w)));
        assert!((mirror(right) - left).norm() < 1e-9, "{right:?} {left:?}");
    }

    #[test]
    fn a_pitch_that_never_gets_there_has_no_crossing() {
        let (r, ..) = releases()[0];
        assert_eq!(
            crossing(
                &FlightEnv::default_env(),
                r,
                Vec3::new(0.0, 30.0, 0.0),
                Vec3::ZERO
            ),
            None
        );
    }
}
