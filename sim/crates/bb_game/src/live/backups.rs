//! Who goes where to back up a ball hit to the outfield (agent-models §5.7, "Backups"; #939;
//! docs/calibration/2026-12-26-backups-on-hits.md).
//!
//! `Sim::backup_job` deals the jobs while the ball is loose. Here are the spots that belong to a
//! hit, and what the men do once it has been fielded: the outfielders come in behind the bases,
//! and the first baseman goes with a batter who runs for second.
use super::*;

/// How far behind a base an outfielder backs up a throw, m: 50 to 60 ft (Pro Baseball Insider,
/// "Outfield backing up plays").
const OF_BACKUP_M: f64 = 17.0;
/// The two men behind a center fielder leave this much room to the ball's line, m [E].
const BESIDE_M: f64 = 8.0;
/// Behind a batter who goes for second, with somebody else behind the bag: this far short of
/// it, m [E].
const TRAIL_M: f64 = 8.0;
/// How often a man looks again at a loose ball near him, s [E]: about a reaction time.
const LOOK_AGAIN_S: f64 = 0.2;
/// How near him the ball is then, m [E].
const NEAR_BALL_M: f64 = 12.0;
/// He takes it from a man who is going for it only if he has it this much sooner, s [E].
const SOONER_S: f64 = 0.3;

/// Where fielder `i` backs up a throw from `from` to `base`: on its line, an outfielder deeper.
pub(super) fn backup_spot_of(i: usize, from: Vec3, base: u8) -> Vec3 {
    let b = base_pos(base);
    if i < 6 {
        return backup_spot(from, base);
    }
    b + (backup_spot(from, base) - b) * (OF_BACKUP_M / BACKUP_M)
}

/// Where outfielder `i` waits once a hit has been fielded: behind the base in front of him, for a
/// throw from the middle of the infield. Third for the left fielder, second for the others.
pub(super) fn behind_his_base(i: usize) -> Vec3 {
    let middle = base_pos(2) * 0.5;
    backup_spot_of(i, middle, if i == 6 { 3 } else { 2 })
}

impl Sim<'_> {
    /// Behind the man who fields a hit at `from`: where outfielder `o` meets the ball, by his own
    /// latest read, if nobody touches it; at least 8 m past that man on the ball's line, and no
    /// shallower than he plays now. `beside`: on his own side of the line, not on it.
    pub(super) fn behind_the_hit(&self, o: usize, from: Vec3, beside: bool) -> Vec3 {
        let fd = &self.f[o];
        let depth = m::hypot(from.x, from.y);
        let u = Vec3::new(from.x, from.y, 0.0).normalized();
        let near = (depth + BEHIND_FIELDER_M).max(m::hypot(fd.pos.x, fd.pos.y) * 0.85);
        let read = fd.belief.is_some() && fd.read_ball == self.ball_gen && fd.t_int.is_finite();
        let meets = Vec3::new(fd.int_pt.x, fd.int_pt.y, 0.0);
        let spot = if read && meets.dot(u) > near {
            meets
        } else {
            u * near
        };
        if !beside {
            return spot;
        }
        let side = Vec3::new(u.y, -u.x, 0.0);
        spot + side
            * if fd.pos.dot(side) < 0.0 {
                -BESIDE_M
            } else {
                BESIDE_M
            }
    }

    /// Once an outfielder has fielded the ball nobody is needed behind him. Each outfielder with
    /// no other job comes in behind the base in front of him (`behind_his_base`) from when he has
    /// seen it fielded, while a runner is left on the bases.
    pub(super) fn outfielders_come_in(&mut self) {
        let holds = match self.ball {
            Ball::Held { by } => by,
            Ball::Thrown { receiver, .. } => receiver,
            Ball::Free { .. } => return,
        };
        let of_id = |id: AgentId| (6..9).any(|i| self.f[i].id == id);
        let Some(fielded) = self.out.secured.iter().find(|s| of_id(s.1)).map(|s| s.0) else {
            return;
        };
        if self.r.iter().all(|r| r.out || r.scored) {
            return;
        }
        for i in 6..9 {
            let fd = &mut self.f[i];
            let free = match fd.role {
                Role::Idle => true,
                Role::Backup => fd.backs.is_none(),
                _ => false,
            };
            if i == holds || !free || self.t < fielded + fd.a.reaction {
                continue;
            }
            fd.role = Role::Backup;
            fd.peel = None;
            fd.target = behind_his_base(i);
        }
    }

    /// The left fielder has come in behind third on a ball to right, and the throw goes to second:
    /// a visible fact, and third is not the play now. The line of that throw goes on past second
    /// to third, so he runs the shortest way into it, no nearer second than an outfielder stands.
    /// He goes also when another man is behind second, who is nearer to it.
    pub(super) fn left_fielder_leaves_third(&mut self, from: Vec3, base: u8) {
        let fd = &mut self.f[6];
        let behind_third = fd.role == Role::Backup && matches!(fd.backs, None | Some(3));
        if base != 2 || from.x <= 0.0 || m::hypot(from.x, from.y) <= INFIELD_R || !behind_third {
            return;
        }
        let second = base_pos(2);
        let line = Vec3::new(second.x - from.x, second.y - from.y, 0.0).normalized();
        let past = (fd.pos - second).dot(line).max(OF_BACKUP_M);
        fd.target = second + line * past;
        fd.backs = Some(2);
        fd.peel = None;
    }

    /// A ball that has been handled is loose again: a throw that got by its man, or one he
    /// dropped. Each man decided once whether to go, and a man who thought that the man at the
    /// base would have it stayed out. He sees that it is still loose. So a man who is not on
    /// another base looks again every [`LOOK_AGAIN_S`] while the ball is near him, and goes when
    /// by his own read he has it [`SOONER_S`] before every teammate known to be going for it.
    /// The man he beats stops by the common order (`Sim::ahead_of`) and takes the open base.
    pub(super) fn near_men_look_again(&mut self) {
        if !matches!(self.ball, Ball::Free { .. })
            || self.out.first_handling.is_none()
            || self.hop.is_some()
            || self.t < self.ball_since + LOOK_AGAIN_S
        {
            return;
        }
        let ball = self.ball_at(self.t).0;
        for i in 0..9 {
            let fd = &self.f[i];
            let free = matches!(fd.role, Role::Idle | Role::Backup | Role::Cover(2));
            let near = m::hypot(ball.x - fd.pos.x, ball.y - fd.pos.y) < NEAR_BALL_M;
            if !free || !near || self.t < fd.read_at + LOOK_AGAIN_S || self.has_given_way(i) {
                continue;
            }
            self.read(i);
            let Some(pred) = self.f[i].belief.as_ref() else {
                continue;
            };
            let mine = self.f[i].t_int + SOONER_S;
            let going = |j: usize| j != i && matches!(self.known(j), (true, _, true));
            let first = (0..9)
                .filter(|&j| going(j))
                .all(|j| mine < self.has_it_at(j, pred));
            // Nobody known to be going: the staff's own rule for that (`fallback_chaser`).
            if first && (0..9).any(going) {
                self.apply(i, Decision::Go);
            }
        }
    }

    /// When teammate `j` can put a hand on the ball, as a man who reads it as `pred` judges it. To a
    /// ball that lies still `Sim::seen_intercept` counts the run until `j` stands on it, and a man
    /// who runs at it a little off the line first goes past it and comes back: 3 s for 2.7 m. Two
    /// outfielders took such a ball from each other for 35 s (game 1000003099, play 54).
    fn has_it_at(&self, j: usize, pred: &BallPath) -> f64 {
        let t_end = pred.t_end();
        let rest = pred.at(t_end).0;
        let at_rest = (self.t + self.eta(j, Vec3::new(rest.x, rest.y, 0.0))).max(t_end);
        self.seen_intercept(j, pred).0.min(at_rest)
    }

    /// A batter who has hit the ball to the outfield and is plainly on his way to second leaves
    /// nobody to hold at first. The first baseman goes with him, inside the base path, and gets
    /// behind second on the line of the throw there; with the pitcher known to be behind second
    /// he stays short of the bag. First is still his: he goes back as soon as the batter turns.
    pub(super) fn first_baseman_trails(&mut self) {
        if self.f[2].role != Role::Cover(1) {
            return;
        }
        let first = base_pos(1);
        let spot = self.trail_spot();
        let fd = &mut self.f[2];
        match spot {
            Some(p) => {
                fd.target = p;
                fd.trails = true;
            }
            None if fd.trails => {
                fd.target = first;
                fd.trails = false;
            }
            None => {}
        }
    }

    fn trail_spot(&self) -> Option<Vec3> {
        let from = match self.ball {
            Ball::Held { by } if by != 2 => self.f[by].pos,
            Ball::Free { .. } => self.fielding_point()?,
            // The throw is on its way: he keeps to the line he has.
            Ball::Thrown {
                receiver, to_base, ..
            } if receiver != 2 && to_base != 1 => {
                return self.f[2].trails.then_some(self.f[2].target);
            }
            _ => return None,
        };
        // A hit, not a ball in the infield or one that was caught.
        self.first_down_pt()?;
        if m::hypot(from.x, from.y) <= INFIELD_R {
            return self.f[2].trails.then_some(self.f[2].target);
        }
        let params = self.f[2].a.throw_choice;
        let batter = self
            .r
            .iter()
            .find(|r| r.start == 0 && !r.out && !r.scored)?;
        let past = batter.s > 1.25 * BASE_L && batter.rundown.is_none();
        let on = visible_target(batter, params).is_some_and(|b| b >= 2)
            || batter.s >= 2.0 * BASE_L - 1e-6;
        if !past || !on {
            return None;
        }
        if self.seen(2, 0) == (Role::Backup, Some(2)) {
            return Some(path_pos(2.0 * BASE_L - TRAIL_M));
        }
        Some(backup_spot(from, 2))
    }
}
