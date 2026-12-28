//! What the official scorer needs from a live play (rules-spec §10; issue #331): who made each
//! out, and what each misplay cost. Worked out after the play from its facts. Nothing here
//! feeds back into the game, and nothing here rules on an error: the scorer does that from the
//! log (`bb_stats::scorer`).

use bb_math::{Vec3, m};
use bb_rules::{AdvanceCause, AgentId, Event, Input, OutKind, ReleaseKind};
use bb_schema::ev;
use flatbuffers::{FlatBufferBuilder, WIPOffset};

use crate::live::{LiveOutput, RunnerGoals, ScorerMuffFact, ScorerThrowFact};
use crate::play::{FielderAttrs, RunnerIn, base_pos, run_time, tag_extra_at};

/// A throw taken this far or farther from its target was not a good throw, m [E]: about an
/// arm's length, what a man at a bag covers without leaving it.
const GOOD_THROW_M: f64 = 1.0;
/// A throw that nobody had within this distance of its target got away, m [E]: farther than a
/// man on his way to it reaches ([`GOOD_THROW_M`] and a full stretch).
const GOT_AWAY_M: f64 = 2.5;

/// Who made an out (OBR 9.09, 9.10).
#[derive(Clone, Debug, PartialEq)]
pub struct OutCredit {
    pub runner: AgentId,
    pub t: f64,
    pub putout: AgentId,
    /// In the order they handled the ball, each once.
    pub assists: Vec<AgentId>,
}

/// One row of `ScorerMisplay` (events.fbs has each field's meaning).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Misplay {
    pub fielder: AgentId,
    pub kind: ev::ErrorKind,
    pub t: f64,
    pub runner: AgentId,
    pub from: u8,
    pub base: u8,
    pub lost_out: bool,
    pub margin_s: f64,
    pub reach_frac: f64,
    pub speed: f64,
    pub off_feet: bool,
    pub in_place: bool,
    pub in_flight: bool,
    pub after_out: bool,
}

impl Misplay {
    pub(crate) fn write<'a>(
        &self,
        fbb: &mut FlatBufferBuilder<'a>,
    ) -> WIPOffset<ev::ScorerMisplay<'a>> {
        ev::ScorerMisplay::create(
            fbb,
            &ev::ScorerMisplayArgs {
                fielder: self.fielder,
                kind: self.kind,
                t: self.t,
                runner: self.runner,
                from_base: self.from,
                base: self.base,
                lost_out: self.lost_out,
                clean_margin_s: self.margin_s,
                reach_frac: self.reach_frac,
                ball_speed_mps: self.speed,
                off_feet: self.off_feet,
                in_place: self.in_place,
                in_flight: self.in_flight,
                after_out: self.after_out,
            },
        )
    }
}

/// A clean play from the moment of a misplay: who has the ball, where and when.
#[derive(Clone, Copy)]
struct Clean {
    t: f64,
    at: Vec3,
    /// Zero-based position of the man who has it.
    pos: usize,
    /// His catch to release, s.
    transfer: f64,
}

pub struct Scorekeeper<'a> {
    pub env: &'a bb_physics::FlightEnv,
    pub field: &'a bb_physics::ground::Field,
    pub fielders: &'a [FielderAttrs; 9],
    pub runners: &'a [RunnerIn],
    pub out: &'a LiveOutput,
}

fn position(agent: AgentId) -> usize {
    ((agent & 0x7f) as usize).clamp(1, 9) - 1
}

fn apart(a: Vec3, b: Vec3) -> f64 {
    m::hypot(a.x - b.x, a.y - b.y)
}

impl Scorekeeper<'_> {
    /// The putout and the assists of every out. The putout is the man with the ball when the out
    /// is made: he caught it, touched the base or made the tag. An assist goes to each man who
    /// threw the ball, or slowed or turned it with his glove, since the out before
    /// (9.10(a)(1)); a man who only knocks down a ball he then picks up has helped nobody.
    pub fn credits(&self) -> Vec<OutCredit> {
        enum Handling {
            Deflected,
            Secured,
            Threw,
        }
        let mut handled: Vec<(f64, AgentId, Handling)> = Vec::new();
        handled.extend(
            self.out
                .scorer_muffs
                .iter()
                .filter(|x| x.touched)
                .map(|x| (x.t, x.fielder, Handling::Deflected)),
        );
        handled.extend(
            self.out
                .secured
                .iter()
                .map(|&(t, id)| (t, id, Handling::Secured)),
        );
        handled.extend(self.out.facts.iter().filter_map(|f| match *f {
            Input::BallReleasedFromGlove {
                t,
                fielder,
                kind: ReleaseKind::Throw,
                ..
            } => Some((t, fielder, Handling::Threw)),
            _ => None,
        }));
        handled.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut next = 0;
        let mut holder = 0;
        let mut helped: Vec<AgentId> = Vec::new();
        let mut deflected: Vec<AgentId> = Vec::new();
        let mut credits = Vec::new();
        for (k, call) in self.out.calls.iter().enumerate() {
            // A throw let go at the very moment of the out belongs to the next play.
            while let Some((t, id, how)) = handled.get(next)
                && (*t < call.t_out || (*t == call.t_out && !matches!(how, Handling::Threw)))
            {
                match how {
                    Handling::Deflected => deflected.push(*id),
                    Handling::Secured => {
                        holder = *id;
                        deflected.retain(|d| d != id);
                        helped.append(&mut deflected);
                    }
                    Handling::Threw => helped.push(*id),
                }
                next += 1;
            }
            // A bunt that goes foul for the third strike: the catcher has the putout, whoever
            // went for the ball (9.09(b)(2)).
            if self.struck_out(call.runner) {
                helped.clear();
                deflected.clear();
                credits.push(OutCredit {
                    runner: call.runner,
                    t: call.t_out,
                    putout: self.catcher(k),
                    assists: Vec::new(),
                });
                continue;
            }
            let putout = if holder != 0 {
                holder
            } else {
                self.nearest(k, call.at)
            };
            // An infield fly nobody caught: the man who could have caught it has the putout, and
            // there is no assist (9.09(b)(1)).
            if self.infield_fly_out(call.runner) {
                let tried = self.out.scorer_muffs.first().map(|m| m.fielder);
                let down = self.out.path.at(call.t_out).0;
                helped.clear();
                deflected.clear();
                credits.push(OutCredit {
                    runner: call.runner,
                    t: call.t_out,
                    putout: tried.unwrap_or_else(|| self.nearest(k, down)),
                    assists: Vec::new(),
                });
                continue;
            }
            let mut assists: Vec<AgentId> = Vec::new();
            for id in helped.drain(..) {
                if !assists.contains(&id) {
                    assists.push(id);
                }
            }
            credits.push(OutCredit {
                runner: call.runner,
                t: call.t_out,
                putout,
                assists,
            });
        }
        credits
    }

    fn infield_fly_out(&self, runner: AgentId) -> bool {
        self.out.events.iter().any(|e| {
            matches!(e, Event::RunnerOut { runner: r, kind: OutKind::InfieldFly, .. } if *r == runner)
        })
    }

    fn struck_out(&self, runner: AgentId) -> bool {
        self.out.events.iter().any(|e| {
            matches!(e, Event::RunnerOut { runner: r, kind: OutKind::Strikeout, .. } if *r == runner)
        })
    }

    /// The catcher when out number `k` of the play was made (fielders are in position order).
    fn catcher(&self, k: usize) -> AgentId {
        let men = self.out.fielders_at_calls.get(k);
        men.and_then(|men| men.get(1)).map_or(0, |man| man.0)
    }

    /// An out with the ball in nobody's hands (a runner who passes another): the man nearest to
    /// `at` when out number `k` of the play was made has the putout. From where the fielders
    /// stood at that moment and not from their tracks, which only a recorded play keeps: the
    /// log names the same man whether the play is recorded or not.
    pub(crate) fn nearest(&self, k: usize, at: Vec3) -> AgentId {
        self.out
            .fielders_at_calls
            .get(k)
            .into_iter()
            .flatten()
            .map(|&(id, spot)| (id, apart(spot, at)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0, |x| x.0)
    }

    /// Every misplay with what a clean play would have done instead.
    pub fn misplays(&self) -> Vec<Misplay> {
        let mut rows = Vec::new();
        for muff in &self.out.scorer_muffs {
            match self.last_throw(muff.t) {
                Some(throw) => self.muffed_throw(muff, throw, &mut rows),
                None => self.muffed_ball(muff, &mut rows),
            }
        }
        for (k, throw) in self.out.scorer_throws.iter().enumerate() {
            self.wild_throw(k, throw, &mut rows);
        }
        rows.sort_by(|a, b| a.t.total_cmp(&b.t));
        rows
    }

    /// The throw in progress at `t`: let go before it, and not yet held by anyone.
    fn last_throw(&self, t: f64) -> Option<&ScorerThrowFact> {
        let throw = self.out.scorer_throws.iter().rev().find(|x| x.t < t)?;
        let held = self.out.secured.iter().any(|s| s.0 > throw.t && s.0 < t);
        (!held).then_some(throw)
    }

    fn out_at(&self, runner: AgentId) -> Option<&crate::umpire::OutCall> {
        self.out.calls.iter().find(|c| c.runner == runner)
    }

    fn an_out_before(&self, t: f64) -> bool {
        self.out.calls.iter().any(|c| c.t_out <= t)
    }

    /// Every base behind him was occupied when the ball was hit: he had to go. Nobody has to on an
    /// infield fly.
    fn forced(&self, r: &RunnerIn) -> bool {
        let called = |e: &Event| matches!(e, Event::InfieldFly { .. });
        if r.base > 0 && self.out.events.iter().any(called) {
            return false;
        }
        (0..r.base).all(|b| self.runners.iter().any(|x| x.base == b))
    }

    /// When he touched `base` after `t`. The batter's arrival at first, had the play not ended
    /// before he was there, is the estimate of the play itself.
    fn arrival(&self, runner: AgentId, base: u8, t: f64) -> Option<f64> {
        let touch = self.out.facts.iter().find_map(|f| match *f {
            Input::BaseTouched {
                t: at,
                agent,
                base: b,
                holding_ball: false,
            } if agent == runner && b == base && at > t => Some(at),
            _ => None,
        });
        let batter = self
            .runners
            .iter()
            .any(|r| r.id == runner && r.base == 0 && base == 1);
        touch.or(self.out.batter_first_eta.filter(|eta| batter && *eta > t))
    }

    /// How long a throw of an average arm at `pos` takes from `from` to `base`, s.
    fn flight(&self, pos: usize, from: Vec3, base: u8) -> f64 {
        let (target, average) = (base_pos(base), FielderAttrs::average(pos));
        let origin = crate::live::throw_release_point(
            from,
            target,
            self.fielders[pos].throws,
            average.release_z(pos, true),
        );
        crate::game::reference_throw_time(self.env, self.field, origin, target, average.arm)
    }

    /// When a clean play has the ball at `base`, by a throw or on foot, and the tag on if it
    /// needs one.
    fn ball_there(&self, clean: Clean, base: u8, tag: bool) -> f64 {
        let who = FielderAttrs::average(clean.pos);
        let ground = Vec3::new(clean.at.x, clean.at.y, 0.0);
        let throw = clean.transfer + self.flight(clean.pos, ground, base);
        let run = run_time(apart(ground, base_pos(base)), who.speed, who.tau_a);
        // Only a man at the bag's own corner takes it himself (as the reference play at first).
        let own = matches!((clean.pos, base), (2, 1) | (3 | 5, 2) | (4, 3) | (1, 4));
        let there = clean.t + if own { throw.min(run) } else { throw };
        let hands = if tag {
            who.tag_apply_s + tag_extra_at(base)
        } else {
            0.0
        };
        there + hands
    }

    /// The bases runners took past where they were going at the misplay, against a clean play
    /// from `clean`. A base the rules awarded for a ball out of play has no race: infinite.
    fn taken(&self, base: Misplay, goals: &RunnerGoals, clean: Clean, rows: &mut Vec<Misplay>) {
        for &(runner, goal) in goals.iter().filter(|g| g.0 != 0) {
            let reached = self.out.events.iter().filter_map(|e| match *e {
                Event::RunnerAdvanced {
                    runner: r,
                    to,
                    cause,
                    ..
                } if r == runner => Some((to, cause)),
                _ => None,
            });
            let Some((to, cause)) = reached.max_by_key(|x| x.0) else {
                continue;
            };
            let next = goal + 1;
            if goal >= 4 || to < next || self.out_at(runner).is_some() {
                continue;
            }
            let margin_s = match self.arrival(runner, next, base.t) {
                Some(t) => t - self.ball_there(clean, next, true),
                None if cause == AdvanceCause::Award => f64::INFINITY,
                None => continue,
            };
            rows.push(Misplay {
                runner,
                from: goal,
                base: next,
                lost_out: false,
                margin_s,
                ..base
            });
        }
    }

    /// A batted ball that a glove did not hold.
    fn muffed_ball(&self, muff: &ScorerMuffFact, rows: &mut Vec<Misplay>) {
        let pos = position(muff.fielder);
        let clean = Clean {
            t: muff.t,
            at: muff.at,
            pos,
            transfer: FielderAttrs::average(pos).transfer,
        };
        let base = self.row(muff, ev::ErrorKind::Fielding);
        let batter = self.runners.iter().find(|r| r.base == 0);
        let force_after = self.out.calls.iter().any(|c| {
            c.t_out > muff.t
                && self
                    .runners
                    .iter()
                    .any(|r| r.id == c.runner && self.forced(r) && c.base == r.base + 1)
        });
        if force_after {
            // OBR 9.12(d)(4): no error when he still gets a force.
        } else if muff.in_flight {
            // A catch retires the batter, fair or foul. Somebody else may still have made it.
            if let Some(b) = batter.filter(|b| self.out_at(b.id).is_none()) {
                rows.push(Misplay {
                    runner: b.id,
                    lost_out: true,
                    margin_s: f64::INFINITY,
                    ..base
                });
            }
        } else {
            // The batter at first, then the men who had to go.
            let mut forced: Vec<&RunnerIn> =
                self.runners.iter().filter(|r| self.forced(r)).collect();
            forced.sort_by_key(|r| r.base);
            for r in forced {
                let to = r.base + 1;
                if self.out_at(r.id).is_some() {
                    continue;
                }
                let Some(arrival) = self.arrival(r.id, to, muff.t) else {
                    continue;
                };
                rows.push(Misplay {
                    runner: r.id,
                    base: to,
                    lost_out: true,
                    margin_s: arrival - self.ball_there(clean, to, false),
                    ..base
                });
            }
        }
        self.taken(base, &muff.goals, clean, rows);
    }

    fn row(&self, muff: &ScorerMuffFact, kind: ev::ErrorKind) -> Misplay {
        Misplay {
            fielder: muff.fielder,
            kind,
            t: muff.t,
            runner: 0,
            from: 0,
            base: 0,
            lost_out: false,
            margin_s: f64::NEG_INFINITY,
            reach_frac: muff.reach_frac,
            speed: muff.speed,
            off_feet: muff.off_feet,
            in_place: muff.in_place,
            in_flight: muff.in_flight,
            after_out: self.an_out_before(muff.t),
        }
    }

    /// The man `throw` was a play on, if he was safe: when he was at the base, and whether he
    /// needed a tag.
    fn missed_man(&self, throw: &ScorerThrowFact) -> Option<(AgentId, f64, bool)> {
        let r = self.runners.iter().find(|r| r.id == throw.runner)?;
        if !throw.attempted_out || self.out_at(r.id).is_some() {
            return None;
        }
        let force = self.forced(r) && throw.base == r.base + 1;
        let arrival = self
            .arrival(r.id, throw.base, throw.t)
            // The ball went out of play before he got there: he was still on his way.
            .or(self.awarded(r.id).then_some(f64::INFINITY))?;
        Some((r.id, arrival, !force))
    }

    fn awarded(&self, runner: AgentId) -> bool {
        self.out.events.iter().any(|e| {
            matches!(e, Event::RunnerAdvanced { runner: r, cause: AdvanceCause::Award, .. } if *r == runner)
        })
    }

    /// A throw that the man it came to did not hold. Off the ground it was the thrower's
    /// (`wild_throw`).
    fn muffed_throw(
        &self,
        muff: &ScorerMuffFact,
        throw: &ScorerThrowFact,
        rows: &mut Vec<Misplay>,
    ) {
        if !muff.throw_in_air || !self.good(muff) {
            return;
        }
        let base = self.row(muff, ev::ErrorKind::Catching);
        let pos = position(muff.fielder);
        if let Some((runner, arrival, tag)) = self.missed_man(throw)
            && apart(muff.at, base_pos(throw.base)) <= GOT_AWAY_M
        {
            let who = FielderAttrs::average(pos);
            let hands = if tag {
                who.tag_apply_s + tag_extra_at(throw.base)
            } else {
                0.0
            };
            rows.push(Misplay {
                runner,
                base: throw.base,
                lost_out: true,
                margin_s: arrival - (muff.t + hands),
                ..base
            });
        }
        let clean = Clean {
            t: muff.t,
            at: muff.at,
            pos,
            transfer: FielderAttrs::average(pos).transfer_quick,
        };
        self.taken(base, &muff.goals, clean, rows);
    }

    /// A throw the man it came to should have held.
    fn good(&self, muff: &ScorerMuffFact) -> bool {
        !muff.off_feet && muff.reach_frac <= 1.0
    }

    /// Throw `k`, if it was not good enough: nobody had it near its target, it came on a hop and
    /// was not held, or it took the man off the base.
    fn wild_throw(&self, k: usize, throw: &ScorerThrowFact, rows: &mut Vec<Misplay>) {
        let end = self
            .out
            .scorer_throws
            .get(k + 1)
            .map_or(f64::INFINITY, |x| x.t);
        let caught = self.out.facts.iter().find_map(|f| match *f {
            Input::GloveSecured { t, fielder, x, y } if t > throw.t && t <= end => {
                Some((t, fielder, Vec3::new(x, y, 0.0)))
            }
            _ => None,
        });
        let before = |t: f64| t > throw.t && caught.is_none_or(|c| t < c.0);
        let mut muffs = self
            .out
            .scorer_muffs
            .iter()
            .filter(|x| before(x.t) && x.t <= end)
            .peekable();
        if muffs.peek().is_some_and(|x| x.throw_in_air && self.good(x)) {
            return; // the receiver's own misplay
        }
        let muffed = muffs.peek().is_some();
        let target = Vec3::new(throw.target.x, throw.target.y, 0.0);
        let off = caught.map_or(f64::INFINITY, |c| apart(c.2, target));
        // Taken on its way, short of the target: cut off, as he meant or by a teammate.
        let cut = caught.is_some_and(|c| {
            let line = target - throw.origin;
            let len = m::hypot(line.x, line.y).max(1e-9);
            let d = c.2 - throw.origin;
            let along = (d.x * line.x + d.y * line.y) / len;
            let side = ((d.x * line.y - d.y * line.x) / len).abs();
            along < len - GOT_AWAY_M && side <= GOT_AWAY_M
        });
        if cut && !muffed {
            return;
        }
        let got_away = muffed || off > GOT_AWAY_M;
        if !got_away && off <= GOOD_THROW_M {
            return;
        }
        let pos = position(throw.thrower);
        let who = FielderAttrs::average(pos);
        let there = throw.t
            + crate::game::reference_throw_time(
                self.env,
                self.field,
                throw.origin,
                throw.target,
                throw.speed,
            );
        let base = Misplay {
            fielder: throw.thrower,
            kind: ev::ErrorKind::Throwing,
            t: throw.t,
            runner: 0,
            from: 0,
            base: 0,
            lost_out: false,
            margin_s: f64::NEG_INFINITY,
            reach_frac: 0.0,
            speed: 0.0,
            off_feet: false,
            in_place: true,
            in_flight: false,
            after_out: self.an_out_before(throw.t),
        };
        // Nobody can say that a better throw from the outfield would have been an out: of the 225
        // errors on outfielders' throws in MLB in 2023 and 2024, 224 were for bases taken.
        if pos < 6
            && let Some((runner, arrival, tag)) = self.missed_man(throw)
        {
            let hands = if tag {
                who.tag_apply_s + tag_extra_at(throw.base)
            } else {
                0.0
            };
            rows.push(Misplay {
                runner,
                base: throw.base,
                lost_out: true,
                margin_s: arrival - (there + hands),
                ..base
            });
        }
        if got_away {
            // The man it was meant for would have had it at the target.
            let clean = Clean {
                t: there,
                at: target,
                pos,
                transfer: who.transfer_quick,
            };
            self.taken(base, &throw.goals, clean, rows);
        }
    }
}
