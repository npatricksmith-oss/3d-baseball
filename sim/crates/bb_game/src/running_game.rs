//! Decisions before release. Nothing here reads the pitch result.
use crate::{
    game::Game,
    live,
    play::{base_pos, home_positions_for},
    steal,
};
use bb_agents::running::{
    self as run, AdvanceValues, LeadSize, OnThePitch, StealParams, run_expectancy,
};
use bb_math::{Purpose, Vec3};
use bb_rules::AgentId;

#[derive(Debug, Clone, Default)]
pub struct Delivery {
    /// Release is zero. Empty bases have no set.
    pub set: Option<f64>,
    pub first_move: f64,
    pub leads: Vec<(AgentId, u8)>,
}

pub(crate) struct Plan {
    pub delivery: Delivery,
    pub leads: [LeadSize; 4],
    pub going: [OnThePitch; 4],
    pub starts: [f64; 4],
}

fn field_id(side: usize, pos: usize) -> u16 {
    ((side as u16) << 8) | 0x80 | (pos as u16 + 1)
}

impl Game {
    fn read_time(&self, id: u16) -> f64 {
        let s = &self.staffs[self.st.half.batting()];
        self.rosters
            .player(id)
            .and_then(|p| s.member(p.player_id))
            .map_or(0.15, |i| s.members[i].spec.jump_read_s)
    }

    fn normal(&self, id: u16, sub: u32) -> f64 {
        live::rng(self.seed, self.play, id, Purpose::AgentPolicy, sub)
            .truncated_normal(bb_agents::motor::TRUNC_SIGMA)
    }

    fn boldness(&self, id: u16) -> f64 {
        // Persistent style, one spread per grade step, independent of the jump.
        live::rng(self.seed, u32::MAX, id, Purpose::RosterAbilities, 28).truncated_normal(3.0)
    }

    pub(crate) fn plan(&self) -> Plan {
        let st = &self.st;
        let side = st.half.batting();
        let bats = self.mus[self.mu_ix[side][st.next_up[side]]].batter.bats;
        let staff = &self.staffs[1 - side];
        let pitcher = field_id(1 - side, 0);
        let mean = staff.members[staff.arm.member]
            .spec
            .delivery_s
            .clamp(0.75, 1.5);
        let battery = self.fattrs[1 - side];
        let catcher = battery[1];
        let mut sp = StealParams::default();
        sp.exchange_s *= catcher.transfer / bb_agents::throwing::INFIELD_SET_TRANSFER_50_S;
        let runners: Vec<_> = st
            .bases
            .iter()
            .enumerate()
            .filter_map(|(i, r)| r.map(|id| (id, i as u8 + 1)))
            .collect();
        let stretch = !runners.is_empty();
        let first_move = if stretch {
            -mean - sp.delivery_sigma_s * self.normal(pitcher, live::DELIVERY_SUB)
        } else {
            -2.30
        };
        let hold = 3.3 + 0.32 * self.normal(pitcher, 30);
        let set = stretch.then_some(first_move - hold);
        let after_throw = self
            .res
            .pickoffs
            .last()
            .filter(|p| p.play + 1 == self.play && p.safe);
        let leads = self.runner_start.sizes.unwrap_or_else(|| {
            live::leads_against(
                st,
                bats,
                |id| self.runner_speed.speed(id),
                |id| {
                    let respect = if after_throw.is_some_and(|p| p.runner == id) {
                        2.0
                    } else {
                        0.0
                    };
                    respect + (0.98 - mean) / 0.10 - self.boldness(id)
                },
            )
        });
        let mut starts = [first_move; 4];
        let mut going = [OnThePitch::Shuffle; 4];
        let score = st.score();
        let diff = score[side] as i32 - score[1 - side] as i32;
        let bases = runners
            .iter()
            .fold(0u8, |b, (_, base)| b | (1 << (base - 1)));
        for &(id, base) in runners.iter().rev() {
            let i = base as usize;
            let read = self.read_time(id);
            // Anticipating the lift saves up to a tenth, never breaks before it.
            let delay = (read - 0.10).max(0.0);
            starts[i] += (delay + sp.jump_sigma_s * self.normal(id, live::JUMP_SUB)).max(0.0);
            if st.balls == 3
                && st.strikes == 2
                && st.outs == 2
                && st.bases[..i].iter().all(Option::is_some)
            {
                going[i] = OnThePitch::Go;
                continue;
            }
            if base == 3 || st.bases[2].is_some() || st.balls == 3 && st.strikes < 2 {
                continue;
            }
            let tandem = base == 1 && st.bases[1].is_some();
            if tandem && going[2] != OnThePitch::Go {
                continue;
            }
            let lead = run::primary_lead_m(base, leads[i]);
            let legs = sp.run_s(lead, self.runner_speed.speed(id), self.runner_speed.tau(id));
            let mut belief = sp;
            if base == 2 {
                belief.throw_flight_s *= 1.0 / core::f64::consts::SQRT_2;
            }
            let arm = catcher.arm / 0.44704 + live::steal_arm_misread(st, self.seed, id);
            let ball = belief.ball_s(delay - mean, arm - sp.arm_mph);
            let rest = bases & !(1 << (i - 1));
            let values = AdvanceValues {
                hold: run_expectancy(bases, st.outs),
                safe: run_expectancy(rest | (1 << i), st.outs),
                out: run_expectancy(rest, st.outs + 1),
            }
            .weighted(run::run_weight(st.inning, diff));
            // With two strikes, protect against the ground-ball double play.
            // In tandem the catcher has one throw and the trail man reads the break.
            let mut adv = self.advance;
            adv.caution_z = 0.30 - 0.25 * self.boldness(id);
            if st.strikes == 2 && st.outs < 2 && base == 1 {
                adv.caution_z -= 0.4;
            }
            if tandem {
                if legs < ball + 0.45 {
                    going[i] = OnThePitch::Go;
                    starts[i] = starts[i].max(starts[2] + read);
                }
            } else if adv.goes(ball - legs, &values) {
                going[i] = OnThePitch::Go;
                // Against a slow battery, sell the shuffle before breaking.
                if base == 1 && st.strikes == 2 && adv.goes(ball - legs - 0.30, &values) {
                    starts[i] += 0.30;
                }
            }
        }
        Plan {
            delivery: Delivery {
                set,
                first_move,
                leads: runners,
            },
            leads,
            going,
            starts,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Pickoff {
    pub play: u32,
    pub pa: u32,
    pub runner: u16,
    pub base: u8,
    pub pitcher: u16,
    pub cover: u16,
    pub safe: bool,
    pub race: steal::StealRace,
    pub dive: live::RunnerDive,
    pub track: Vec<(f64, Vec3)>,
    pub standing: Vec<(u16, Vec3)>,
    pub set: f64,
    pub batter: u16,
}

/// A measured lead, including a runner who stepped out before the set.
/// The automatic runners wait for the set. A scenario may supply one
/// already moving, with the same measurement error and dive physics.
#[derive(Clone, Copy)]
pub struct LeadRead {
    pub runner: AgentId,
    pub distance_m: f64,
    pub outward_mps: f64,
    pub early: bool,
}

fn threat(base: u8, distance: f64, outward: f64, early: bool) -> f64 {
    // Project through the turn and the runner's reaction, with an extra
    // step exposed if he is moving before the set.
    distance + 0.55 * outward + if early { 1.5 } else { 0.0 } - run::PRIMARY_LEAD_M[base as usize]
}

impl Game {
    /// A separate play, with no pitch, swing or change to the count.
    pub fn step_pickoff(&mut self) -> Option<Pickoff> {
        self.throw_over(None)
    }

    pub fn throw_over(&mut self, observed: Option<LeadRead>) -> Option<Pickoff> {
        if self.finished()
            || self.st.bases.iter().all(Option::is_none)
            || self
                .res
                .pickoffs
                .last()
                .is_some_and(|p| p.play + 1 == self.play)
        {
            return None;
        }
        // Do not risk the automatic advance on a third disengagement.
        let used = self
            .res
            .pickoffs
            .iter()
            .rev()
            .take_while(|p| p.pa == self.res.pa_index)
            .count();
        if used >= 2 {
            return None;
        }
        let plan = self.plan();
        let side = self.st.half.batting();
        let fs = 1 - side;
        let pitcher = field_id(fs, 0);
        let mut choice = None;
        let mut best = 1.12;
        for &(id, base) in &plan.delivery.leads {
            let lead = run::primary_lead_m(base, plan.leads[base as usize]);
            // A runner creeping into his next step shows outward motion.
            let lean = (0.20 * self.boldness(id) + 0.30 * self.normal(id, 31)).max(0.0);
            let (lead, lean, early) = if let Some(x) = observed.filter(|x| x.runner == id) {
                if !x.distance_m.is_finite() || !x.outward_mps.is_finite() {
                    return None;
                }
                (
                    x.distance_m.clamp(0.0, 27.432),
                    x.outward_mps.clamp(0.0, self.runner_speed.speed(id)),
                    x.early,
                )
            } else {
                (lead, lean, false)
            };
            let seen = lead + 0.12 * self.normal(pitcher, 32 + base as u32);
            let value = threat(base, seen, lean, early);
            if value > best {
                best = value;
                choice = Some((id, base, lead, lean));
            }
        }
        let (runner, base, lead, lean) = choice?;
        let mu = &self.mus[self.mu_ix[side][self.st.next_up[side]]];
        let mut home = home_positions_for(
            mu.batter.bats,
            self.st.bases[0].is_some(),
            self.st.bases[1].is_some(),
            self.st.outs,
        );
        let pos = match base {
            1 => 2,
            2 => steal::second_base_cover(mu.batter.bats),
            _ => 4,
        };
        let cover = field_id(fs, pos);
        let weather = self.res.weather;
        let arm = weather.fielder(self.fattrs[fs][0]);
        let inf = weather.fielder(self.fattrs[fs][pos]);
        let bag = base_pos(base);
        if self.st.bases[0].is_some() {
            home[2] = base_pos(1);
        }
        let mut standing: Vec<_> = home
            .iter()
            .enumerate()
            .map(|(i, p)| (field_id(fs, i), *p))
            .collect();
        for &(id, b) in &plan.delivery.leads {
            standing.push((id, base_pos(b)));
        }
        let pivot = mu.template.pivot(&mu.batter);
        standing.push((self.st.batter, Vec3::new(pivot.x, pivot.y, 0.0)));
        // The middle or corner man breaks on a sign during the hold.
        let cover_go = -crate::play::run_time((home[pos] - bag).norm(), inf.speed, inf.tau_a);
        let set = plan.delivery.set.unwrap().min(cover_go - 0.2);
        let speed = self.runner_speed.speed(runner);
        let tau = self.runner_speed.tau(runner) * weather.start_factor();
        // A corner or middle infielder breaking to the bag tips the
        // runner off as he comes into reach. The first baseman is already there.
        let warning = (-cover_go).min(0.18);
        let react = (self.read_time(runner) + 0.04 * self.normal(runner, 33)).max(0.05) - warning;
        let origin = base as f64 * 27.432;
        let at = |d| live::runner_path_pos(base, origin + d);
        let mut track = vec![(set, bag), (-0.3, at((lead - 0.3 * lean).max(0.0)))];
        let (mut t, mut rem, mut v, mut glide) = (react, lead + lean * react, -lean, None);
        let mut leave = None;
        let brake = live::runner_brake(&self.field);
        loop {
            track.push((t, at(rem)));
            let (next, nv, gl, touch) = live::dive_tick(rem, v, glide, speed, tau, brake);
            if glide.is_none() && gl.is_some() {
                leave = Some((t, at(rem - live::DIVE_REACH_M)));
            }
            (rem, v, glide) = (next, nv, gl);
            t += live::DT;
            if touch {
                break;
            }
        }
        let mut env = mu.env;
        env.wind = weather.wind_for_play(self.seed, self.play);
        let turn = (arm.transfer_quick
            + bb_agents::throwing::TURN_S
            + bb_agents::throwing::turn_extra_s(-home[0], bag - home[0], arm.throws)
            + 0.035 * self.normal(pitcher, 37))
        .max(0.3);
        let race = steal::throw_to(
            &steal::StealInput {
                env: &env,
                seed: self.seed,
                play: self.play,
                catcher: pitcher,
                catcher_attrs: arm,
                catcher_pos: home[0],
                cover,
                cover_attrs: inf,
                cover_pos: home[pos],
                runner,
                from: base,
                primary_s: origin + lead,
                v_max: speed,
                tau,
                shuffle: run::ShuffleParams {
                    steal_go_s: react,
                    ..Default::default()
                },
                t_catch: 0.0,
                t_cover_go: cover_go,
            },
            base,
            t,
            true,
            turn,
            0.0,
        );
        let batter = self.st.batter;
        let events = bb_rules::pickoff(&mut self.st, runner, base, t, race.t_tag);
        let safe = events.is_empty();
        let end = t.min(race.t_tag);
        track.retain(|k| k.0 < end);
        let (t_leave, hand_leave) = leave.unwrap_or((end, bag));
        let hand_end = if safe { bag } else { track.last().unwrap().1 };
        let dive = live::RunnerDive {
            agent: runner,
            base,
            t_leave,
            hand_leave,
            t_end: end,
            hand_end,
            touched: safe,
            t_up: end + live::DIVE_BACK_UP_S,
        };
        track.push((end, hand_end));
        let p = Pickoff {
            play: self.play,
            pa: self.res.pa_index,
            runner,
            base,
            pitcher,
            cover,
            safe,
            race,
            dive,
            track,
            standing,
            set,
            batter,
        };
        self.log.extend(events.iter().cloned());
        self.res.pa_index += events
            .iter()
            .filter(|e| matches!(e, bb_rules::Event::PlateAppearanceStarted { .. }))
            .count() as u32;
        self.pending_rules.extend(events);
        let rules = std::mem::take(&mut self.pending_rules);
        crate::eventlog::write_pickoff(&mut self.writer, &p, &rules);
        self.pitcher_worked(fs, None, &rules);
        self.res.pickoffs.push(p.clone());
        self.play += 1;
        Some(p)
    }
}
