//! The two middle infielders hand second over to each other (agent-models §5.7, #769;
//! docs/second-base.md). On a ground ball near the mound the nearer man goes for the ball, since
//! it can still get by the pitcher, and his partner is sent to second. When a teammate then has
//! the ball, the man who went for it is often the nearer one to the bag. Before, he gave up his
//! run, his partner kept the bag from twice as far away, and nobody was there for the throw.
//! Now the man who gets there first takes it. He decides after he has seen the ball in the
//! glove, from where the two of them are and how they move; never from who will field it.
use super::*;

/// He takes the bag from a partner already on his way there only when he is this much sooner,
/// s [E]: with less between them the swap is not worth the moment when both go.
const SOONER_S: f64 = 0.15;

impl Sim<'_> {
    /// Each tick a teammate holds a ball he fielded in the infield with the force on at second:
    /// a middle infielder with no other job who has had time to see the catch takes second if
    /// his partner, known to be covering it, gets there clearly later. He shows it as any job
    /// (`publish`): the partner and the man with the ball learn of it `CALL_HEARD_S` later. Until
    /// then the partner keeps running to the bag, so it is never left open.
    pub(super) fn nearer_man_takes_second(&mut self) {
        let Some(by) = self.feeder_to_second() else {
            return;
        };
        for (i, partner) in [(3, 5), (5, 3)] {
            let fd = &self.f[i];
            if i == by
                || partner == by
                || !matches!(fd.role, Role::Idle | Role::Backup)
                || self.t < self.secured_at + fd.a.reaction
                || (fd.dove && self.t < fd.ready_at)
                || self.seen(i, partner).0 != Role::Cover(2)
                || self.sooner_there(i, partner, 2) < SOONER_S
            {
                continue;
            }
            go_idle(&mut self.f[i]);
            self.f[i].role = Role::Cover(2);
            self.f[i].target = base_pos(2);
        }
    }

    /// Of the two middle infielders `o` knows to be on their way to second, the one who keeps
    /// it while a teammate holds the ball with the force on there: the man who is there first.
    /// `None` when that does not settle it (then the tables do).
    pub(super) fn keeps_second(&self, o: usize) -> Option<usize> {
        self.feeder_to_second()?;
        if ![3, 5].iter().all(|&i| self.seen(o, i).0 == Role::Cover(2)) {
            return None;
        }
        let d = self.sooner_there(3, 5, 2);
        (d != 0.0).then_some(if d > 0.0 { 3 } else { 5 })
    }

    /// The infielder holding a batted ball he fielded, with the force on at second.
    fn feeder_to_second(&self) -> Option<usize> {
        match self.ball {
            Ball::Held { by } if by < 6 && !self.f[by].catch_received_throw && self.force_pending_at_second() => Some(by),
            _ => None,
        }
    }
}
