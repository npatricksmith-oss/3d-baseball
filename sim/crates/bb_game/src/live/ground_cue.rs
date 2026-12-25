//! Where a ball is, as seen against the field: on the ground, or against the wall it has just
//! come off (agent-models §5.1, the depth of a ball seen on the ground; #142).
use super::*;

/// How square he must see a wall for it to say how far off the ball is (the cosine of his line
/// of sight to the wall's face), at least: along a wall it says little.
const WALL_SQUARE_MIN: f64 = 0.1;

/// Where and when a man last saw the ball against the field (agent-models §5.1, the depth of a
/// ball seen on the ground), with his σ of the angle he sees it at there, rad.
#[derive(Clone, Copy, Debug)]
pub struct GroundCue {
    /// Seconds since then (0 while it rolls or lies still).
    pub since: f64,
    /// Where it was then (level position; its range from him is taken there).
    pub at: Vec3,
    /// How high above a ball on the ground it may have been then, m: a new ball off a glove or
    /// a wall starts up to `GROUND_START_Z_M` up; 0 at a bounce or rolling.
    pub z: f64,
    /// The level way into the field from the wall he saw it against, for a ball in the air off
    /// a wall; `None` when he saw it on the ground.
    pub wall: Option<Vec3>,
    pub decl_sigma: f64,
}

impl GroundCue {
    fn range(&self, from: Vec3) -> f64 {
        m::hypot(self.at.x - from.x, self.at.y - from.y).max(1.0)
    }

    /// The σ of how far off the ball is now along the line of sight of a man at `from`, m. On
    /// the ground: [`ground_range_sigma`], with the height it may have had there (a ball `z` up
    /// at level range d is placed d·z/h too far) in quadrature. Off a wall: his line of sight
    /// meets the wall there, and an error in it moves that point along the wall, more the
    /// flatter he sees it. Both run on since by his velocity read (σ `sv_depth` along his line
    /// of sight).
    pub(super) fn depth_sigma(&self, from: Vec3, radius: f64, sv_depth: f64) -> f64 {
        let d = self.range(from);
        if let Some(inward) = self.wall {
            let to = Vec3::new(self.at.x - from.x, self.at.y - from.y, 0.0);
            let square = (to.dot(inward) / d).abs().max(WALL_SQUARE_MIN);
            return m::hypot(d * self.decl_sigma / square, sv_depth * self.since);
        }
        let h = EYE_H - radius;
        m::hypot(
            ground_range_sigma(d, h, self.decl_sigma, sv_depth, self.since),
            d * self.z / h,
        )
    }

    /// The σ of where it is across that line of sight, m: the same angle, sideways, run on
    /// since by his velocity read (σ `sv` across it).
    pub(super) fn across_sigma(&self, from: Vec3, sv: f64) -> f64 {
        m::hypot(self.range(from) * self.decl_sigma, sv * self.since)
    }
}

impl Sim<'_> {
    /// Where the free ball was last seen against the field, by a man whose σ of that angle is
    /// `decl_sigma`: on the ground ([`Sim::ground_seen`]), or against the wall it came off and
    /// has not touched the ground since. `None` for a ball in the air otherwise.
    pub(super) fn field_cue(&self, decl_sigma: f64) -> Option<GroundCue> {
        if let Some((since, at, z)) = self.ground_seen() {
            return Some(GroundCue {
                since,
                at,
                z,
                wall: None,
                decl_sigma,
            });
        }
        let Ball::Free { path, .. } = &self.ball else {
            return None;
        };
        let &(t, x, y) = path.walls.iter().rfind(|w| w.0 <= self.t + 1e-12)?;
        let inward = self
            .inp
            .field
            .ball_clearance(x, y, self.inp.env.ball.radius)
            .inward;
        Some(GroundCue {
            since: (self.t - t).max(0.0),
            at: Vec3::new(x, y, 0.0),
            z: 0.0,
            wall: Some(inward),
            decl_sigma,
        })
    }
}
