//! A middle infielder with no base to cover goes with the play (agent-models §5.7, "Behind the
//! ball"; #160, #698; docs/calibration/2026-12-26-behind-the-ball.md).
//!
//! On a ground ball to the first baseman the shortstop covers second and the pitcher first, and
//! on a ball back to the pitcher one middle infielder covers second. The other used to stand and
//! watch. Now he runs to the ball's line behind the man who will field it, so that he has it if it
//! gets by, and once it is fielded he pulls up without hurry. On a pop-up he goes near the man
//! under it, and on a ball to the outfield he goes out toward it until he has a job there.
use super::*;

/// Behind a ball that the pitcher or the catcher fields he keeps this far beyond second base
/// from home, m [E]: on the infield grass he would stand in the way of a throw to second.
const PAST_SECOND_M: f64 = 5.0;
/// On a ball to the outfield he keeps this far to his own side of the line from it to second, m
/// [E]: the throw in goes along that line to the man on the bag.
const BESIDE_LINE_M: f64 = 3.0;

impl Sim<'_> {
    /// Whether fielder `i` is behind the ball: his job is the ball's line, not a base's throw.
    pub(super) fn is_behind_ball(&self, i: usize) -> bool {
        let fd = &self.f[i];
        (i == 3 || i == 5) && fd.role == Role::Backup && fd.backs.is_none() && fd.peel.is_none()
    }

    /// Whether infielder `i` is free for a job he works out himself.
    pub(super) fn free_to_help(&self, i: usize) -> bool {
        self.f[i].role == Role::Idle || self.is_behind_ball(i)
    }

    /// Each tick, a middle infielder with no other job goes with a batted ball (`with_the_ball`),
    /// his spot worked out again at each read he takes of it. Nobody else is moved.
    pub(super) fn back_up_the_ball(&mut self) {
        if self.ball_gen > 0 || !matches!(self.ball, Ball::Free { .. }) {
            return;
        }
        for i in [3, 5] {
            let fd = &self.f[i];
            if !self.free_to_help(i) || (fd.role == Role::Backup && fd.read_at < self.t) {
                continue;
            }
            // No job since his last read: the spot he had stands (a call deals the jobs again).
            let spot = match fd.behind {
                Some((read, spot)) if read == fd.read_at => spot,
                _ => self.with_the_ball(i),
            };
            self.f[i].behind = Some((self.f[i].read_at, spot));
            if let Some(spot) = spot {
                self.f[i].role = Role::Backup;
                self.f[i].backs = None;
                self.f[i].target = spot;
            } else if self.f[i].role == Role::Backup {
                go_idle(&mut self.f[i]);
            }
        }
    }

    /// Where middle infielder `o` goes with a loose batted ball, by his own read of it: under a
    /// pop-up near the man who takes it (`near_pop_up`), behind the man who fields a ground ball
    /// (`behind_ball_spot`), else out toward a ball to the outfield (`toward_outfield`).
    fn with_the_ball(&self, o: usize) -> Option<Vec3> {
        let fd = &self.f[o];
        let pred = fd
            .belief
            .as_ref()
            .filter(|_| fd.read_ball == self.ball_gen)?;
        let flat = |p: Vec3| Vec3::new(p.x, p.y, 0.0);
        if self.ball_still_up() {
            let (_, x, y) = pred.first_bounce().filter(|b| b.0 > self.t)?;
            let land = Vec3::new(x, y, 0.0);
            return Some(if land.norm() <= INFIELD_BREAK_R {
                Self::near_pop_up(flat(fd.pos), land)
            } else {
                Self::toward_outfield(flat(fd.pos), land)
            });
        }
        self.behind_ball_spot(o, pred).or_else(|| {
            let (end, _) = pred.at(pred.t_end());
            (flat(end).norm() > INFIELD_BREAK_R)
                .then(|| Self::toward_outfield(flat(fd.pos), self.through_point().1))
        })
    }

    /// Near a pop-up that comes down at `land`: `PEEL_BACKUP_M` short of it on his side, out of the
    /// way of the man under it, and never nearer home than the bases are.
    pub(super) fn near_pop_up(from: Vec3, land: Vec3) -> Vec3 {
        let way = land - from;
        let d = (way.norm() - PEEL_BACKUP_M).max(0.0);
        if d <= 0.0 {
            return from;
        }
        let u = way.normalized();
        let along = from.dot(u);
        // How far on his way he comes within `BASE_L` of home, if he does.
        let root = along * along - from.dot(from) + BASE_L * BASE_L;
        let bases = if along < 0.0 && root > 0.0 {
            (-along - m::sqrt(root)).max(0.0)
        } else {
            f64::INFINITY
        };
        from + u * d.min(bases)
    }

    /// Out toward a ball that is to be fielded in the outfield at `at`: as far from second as the
    /// cutoff man stands, a little to his own side of the line of the throw to second.
    pub(super) fn toward_outfield(from: Vec3, at: Vec3) -> Vec3 {
        let spot = Self::relay_spot(at, 2, false);
        let line = (at - base_pos(2)).normalized();
        let side = Vec3::new(-line.y, line.x, 0.0);
        let mine = if (from - spot).dot(side) < 0.0 {
            -1.0
        } else {
            1.0
        };
        spot + side * (mine * BESIDE_LINE_M)
    }

    /// Where middle infielder `o` backs up a ground ball, from his own read of it and what he sees
    /// of the others. The man who fields it is the infielder he knows to be going for it, else the
    /// one who by his estimate (`seen_intercept`) has it first in the infield; the ball must not
    /// have gone by him. The spot is on the ball's line, where `o` meets the ball if nobody touches
    /// it, but at least `PEEL_BACKUP_M` behind that man, on the infield dirt, and behind second if
    /// that man is the pitcher or the catcher. `None` if nobody is to field it in the infield.
    fn behind_ball_spot(&self, o: usize, pred: &BallPath) -> Option<Vec3> {
        let fd = &self.f[o];
        let ahead = || (0..6).filter(|&j| j != o && !self.ball_gone_by(j, REACH));
        let going = |j: usize| self.known(j).0;
        let anyone = !ahead().any(going);
        let (t, p, by) = ahead()
            .filter(|&j| anyone || going(j))
            .map(|j| {
                let (t, p) = self.seen_intercept(j, pred);
                (t, p, j)
            })
            .filter(|(_, p, _)| m::hypot(p.x, p.y) <= INFIELD_BREAK_R)
            .min_by(|a, c| a.0.total_cmp(&c.0))?;
        // The way the ball comes to that man; from home if it has stopped.
        let (_, v) = pred.at(t);
        let line = Vec3::new(v.x, v.y, 0.0);
        let line = if line.norm() < 0.5 { p } else { line };
        if line.norm() < 0.5 {
            return None;
        }
        let u = line.normalized();
        // How far past him the line is `r` from home.
        let along = p.dot(u);
        let to = |r: f64| m::sqrt((along * along - p.dot(p) + r * r).max(0.0)) - along;
        let least = if by < 2 {
            to(base_pos(2).norm() + PAST_SECOND_M)
        } else {
            0.0
        };
        let own = Vec3::new(fd.int_pt.x - p.x, fd.int_pt.y - p.y, 0.0).dot(u);
        let past = own.min(to(INFIELD_R)).max(least).max(PEEL_BACKUP_M);
        Some(p + u * past)
    }
}
