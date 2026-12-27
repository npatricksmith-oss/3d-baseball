//! Set and delivery, through the runners' first steps. Times relative to pitch release.
//! Rules source: docs/research/obr-2026-steals-pickoffs-extracts.md.
use crate::{
    game::Game,
    live, loose,
    play::{base_pos, positions_called, run_time},
    steal,
};
use bb_agents::running::{self as run, LeadSize, OnThePitch, ShuffleParams, StealParams};
use bb_math::{KeyedRng, Purpose, RngKey, Vec3};

pub const STRETCH_S: f64 = 1.10;
pub const LEAD_PACE: f64 = 2.1;
/// From a pitcher's first step to his release with empty bases. Median of nine who stepped
/// back or to the side before the leg lift, in 2026 MLB clips (range 1.7 to 2.7 s;
/// threejs/MOTION-REFERENCES.md). It moves no runner: with men on he pitches from the stretch.
pub const WINDUP_S: f64 = 2.25;
const AVERAGE_READ_S: f64 = 0.15;
pub(crate) const FREE_DISENGAGEMENTS: u8 = 2;
/// Step and release with the glove shoulder already aligned [E].
const PICKOFF_STEP_S: f64 = 0.57;
/// Expected time in flight on the coordinated pickoff play [E].
const PICKOFF_FLIGHT_S: f64 = 0.42;

#[derive(Clone, Copy, Debug, Default)]
pub struct Delivery {
    /// Full stop after the stretch (OBR 5.07(a)(2)). None for the windup.
    pub set: Option<f64>,
    /// First motion committing the pitcher to the plate.
    pub commit: f64,
    /// The first baseman holds the runner on first at the bag: second is open for him to steal
    /// (agent-models §5.9).
    pub hold_first: bool,
    pub runners: [Option<u16>; 3],
}

impl Delivery {
    /// Whether the infield plays for the runner on first: held, or with second occupied too
    /// (nobody holds him, but the double play is on). Not on defensive indifference.
    pub fn plays_for_first(&self) -> bool {
        self.hold_first || (self.runners[0].is_some() && self.runners[1].is_some())
    }
}

pub(crate) struct Plan {
    pub delivery: Delivery,
    pub covers: [Option<steal::CoverRun>; 2],
    pub leads: [LeadSize; 4],
    /// Ground past those leads, taken because the pitcher has used throws, m.
    pub extra_lead_m: [f64; 4],
    /// The pitcher throws to first on this look only to hold the runner.
    pub hold_throw: bool,
    pub going: [OnThePitch; 4],
    pub starts: [f64; 4],
    pub shuffle: ShuffleParams,
    pub indifferent: bool,
    pub lean: [f64; 4],
    pub lead_start: [f64; 4],
}

pub(crate) fn noise(seed: u64, play: u32, id: u16, purpose: Purpose, sub: u32) -> f64 {
    KeyedRng::new(RngKey {
        game_seed: seed,
        play_index: play,
        agent_id: id,
        purpose,
        sub_index: sub,
    })
    .truncated_normal(bb_agents::motor::TRUNC_SIGMA)
}
/// A draw from 0 to 1 for a choice a person of the game makes.
pub(crate) fn choice(seed: u64, play: u32, id: u16, sub: u32) -> f64 {
    KeyedRng::new(RngKey {
        game_seed: seed,
        play_index: play,
        agent_id: id,
        purpose: Purpose::AgentPolicy,
        sub_index: sub,
    })
    .uniform()
}
pub(crate) fn fid(side: usize, pos: usize) -> u16 {
    ((side as u16) << 8) | 0x80 | (pos as u16 + 1)
}

impl Plan {
    /// How far off his base a runner stands, m.
    pub fn lead_m(&self, base: u8) -> f64 {
        run::primary_lead_m(base, self.leads[base as usize]) + self.extra_lead_m[base as usize]
    }
}

/// What the runner on a base has seen of this pitcher from there.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Watch {
    runner: Option<u16>,
    /// Which man is on the mound, in his staff's order.
    pitcher: usize,
    /// Pitches, a throw over to his base counted as `StealParams::throw_looks`.
    looks: f64,
}

/// Sub-index of the pitcher's draw for a throw to hold the runner (`Purpose::AgentPolicy`),
/// plus the looks before this one.
const HOLD_THROW_SUB: u32 = 500;

/// Sub-index of the pitcher's draw for looking a runner on second back (`Purpose::AgentPolicy`).
const WALKING_LEAD_SUB: u32 = 499;

impl Game {
    /// The runner on `base` has seen `looks` more from there.
    pub(crate) fn watched(&mut self, base: usize, looks: f64) {
        let before = self.looks(base);
        self.watch[base - 1] = Watch {
            runner: self.st.bases[base - 1],
            pitcher: self.staffs[1 - self.st.half.batting()].arm.member,
            looks: before + looks,
        };
    }

    fn looks(&self, base: usize) -> f64 {
        let w = self.watch[base - 1];
        let same = w.runner == self.st.bases[base - 1]
            && w.pitcher == self.staffs[1 - self.st.half.batting()].arm.member;
        if same { w.looks } else { 0.0 }
    }

    fn jump_read_s(&self, id: u16) -> f64 {
        let staff = &self.staffs[self.st.half.batting()];
        self.rosters.player(id)
            .and_then(|p| staff.member(p.player_id))
            .map_or(AVERAGE_READ_S, |i| staff.members[i].spec.jump_read_s)
    }

    pub(crate) fn plan(&self) -> Plan {
        let st = &self.st;
        let side = st.half.batting();
        let field = 1 - side;
        let pitcher = fid(field, 0);
        let staff = &self.staffs[field];
        let arm = &staff.members[staff.arm.member].spec;
        let bats = self.mus[self.mu_ix[side][st.next_up[side]]].batter.bats;
        let score = st.score();
        let margin = score[side] as i32 - score[field] as i32;
        let mask = st.bases.iter().enumerate().fold(0, |m, (i, b)| m | ((b.is_some() as u8) << i));
        // Defensive policy [C], rules-spec §10.4: no hold, throw or cover.
        let indifferent = margin <= -3 && st.inning >= 9 && mask == 1 && self.checks == 0;
        let mut sh = self.runner_start.shuffle;
        let sp = StealParams::default();
        // Against a known speed threat shorten the leg lift toward a slide
        // step [E]. The runner expects this response to his speed and sees
        // the actual lift only after deciding whether to go.
        let fastest = st.bases[..2]
            .iter()
            .flatten()
            .map(|&id| self.runner_speed.speed(id))
            .fold(0.0, f64::max);
        let quick = (0.24 * (fastest - run::LEAGUE_TOP_SPEED_MPS)).clamp(0.0, 0.18);
        let stretch = arm.delivery_s - quick;
        let mut starts = live::steal_starts(st, self.seed, self.play);
        let commit = if mask == 0 {
            -WINDUP_S
        } else {
            (starts[0] + STRETCH_S - stretch).clamp(-1.45, -0.65)
        };
        // The shuffle waits for a readable leg lift. A runner going all
        // out keys on the very first motion. Neither can precede commitment.
        sh.commit_s = (-commit - 0.26).max(0.25);
        // A runner on second whom he does not look back takes a walking lead. That is on a
        // pitch he takes his time with: the runner first gets to his usual lead.
        let forgets =
            choice(self.seed, self.play, pitcher, WALKING_LEAD_SUB) < run::WALKING_LEAD_CHANCE;
        if forgets {
            sh.walk_mps2 = run::WALKING_LEAD_MPS2;
        }
        let hold = (3.1
            + 0.38
                * noise(
                    self.seed,
                    self.play,
                    pitcher,
                    Purpose::AgentPolicy,
                    10 + self.checks,
                ))
        .max(2.6);
        let hold = if forgets && mask & 2 != 0 {
            hold.max(3.7)
        } else {
            hold
        };
        let delivery = Delivery {
            runners: st.bases,
            set: (mask != 0).then_some(commit - hold),
            commit,
            hold_first: mask & 3 == 1 && !indifferent,
        };
        let mut leads = [LeadSize::Normal; 4];
        let mut extra_lead_m = [0.0; 4];
        let mut hold_throw = false;
        let mut going = [OnThePitch::Shuffle; 4];
        let mut lean = [0.0; 4];
        let mut margins = [f64::NEG_INFINITY; 4];
        let home = positions_called(
            bats,
            delivery.plays_for_first(),
            mask & 2 != 0,
            st.outs,
            self.field_call(),
        );
        let catcher = self.res.weather.fielder(self.fattrs[field][1]);
        let cover = steal::second_base_cover(bats);
        let mut delay = false;
        for (i, r) in st.bases.iter().enumerate() {
            let Some(id) = *r else { continue };
            let k = i + 1;
            let base = k as u8;
            let speed = self.runner_speed.speed(id);
            let tau = self.runner_speed.tau(id) * self.res.weather.start_factor();
            let jump = self.jump_read_s(id);
            let read_scale = jump / AVERAGE_READ_S;
            let aggression = noise(self.seed, 0, id, Purpose::RosterAbilities, 21);
            let belief = (STRETCH_S - stretch) / 0.08;
            let situation = run::LeadSituation {
                base,
                outs: st.outs,
                held: k == 1 && delivery.hold_first,
                inning: st.inning,
                margin,
                runners_ahead: st.bases[k..].iter().flatten().count() as u8,
                speed_mps: speed,
                pickoff_belief: belief,
            };
            leads[k] = self
                .runner_start
                .sizes
                .map_or_else(|| run::lead_with_intent(&situation, aggression), |s| s[k]);
            let used = self.disengagements.min(FREE_DISENGAGEMENTS);
            if situation.held {
                extra_lead_m[k] = run::LEAD_AFTER_THROWS_M[used as usize];
            }
            let lead = run::primary_lead_m(base, leads[k]) + extra_lead_m[k];
            if situation.held {
                let chance = run::HoldThrowParams::default().chance(speed, lead, used, st.balls);
                hold_throw =
                    choice(self.seed, self.play, pitcher, HOLD_THROW_SUB + self.checks) < chance;
            }
            // Final step's residual outward velocity [E]. A runner leaning
            // toward the next bag must brake it away on a throw behind him.
            lean[k] =
                (0.12 * aggression + 0.24 * noise(self.seed, self.play, id, Purpose::RunnerPerception, 100 + self.checks)).max(0.0);
            // His timing of this pitcher's first move, late or early of his usual (s).
            let timing = starts[k] - starts[0];
            starts[k] = commit + (sp.read_delay_s(jump) + timing * read_scale).max(0.0);
            if run::on_the_pitch(st.outs, st.balls, st.strikes, st.bases[..k].iter().all(Option::is_some)) == OnThePitch::Go {
                going[k] = OnThePitch::Go;
                continue;
            }
            // With third taken only a man on first alone behind it can go.
            if k == 3 || (mask & 4 != 0 && mask != 5) {
                continue;
            }
            // How sure of his start he feels on this pitch. Little of it is true: he cannot
            // know the pitch's location or the throw at all.
            let feel = noise(self.seed, self.play, id, Purpose::RunnerPerception, 401);
            let felt = -sp.feel_truth * timing * sp.feel_sigma_s / sp.jump_sigma_s
                + sp.feel_sigma_s * (1.0 - sp.feel_truth * sp.feel_truth).sqrt() * feel;
            let looks = self.looks(k);
            // A runner anticipates half of the slide step [E], but
            // hedges toward the usual lift. He cannot see this pitch's draw.
            let read = bb_observe::BatteryRead {
                delivery_s: arm.delivery_s - 0.5 * quick,
                exchange_s: sp.exchange_s * catcher.transfer / bb_agents::throwing::INFIELD_SET_TRANSFER_50_S,
                arm_mph: bb_math::units::mps_to_mph(catcher.arm) + live::steal_arm_misread(st, self.seed, id),
            };
            let (walked, moving) = sh.off(base).walk();
            let expected =
                sp.window_s(read, base, jump) - sp.run_from(lead + walked, moving, speed, tau);
            let mut adv = sp.caution(self.bold_or_careful(), aggression);
            if situation.held {
                adv.caution_z -= sp.throw_used_z * used as f64;
            }
            let full = st.balls == 3 && st.strikes == 2;
            let count = bb_observe::Count {
                balls: st.balls,
                strikes: st.strikes,
            };
            let hold = run::run_expectancy(mask, st.outs);
            let double = mask == 3 && k == 2 && margins[1] > 0.0;
            let safe = run::run_expectancy(if double { 6 } else { (mask & !(1 << i)) | (1 << k) }, st.outs);
            let out = run::run_expectancy(if double { 2 } else { mask & !(1 << i) }, st.outs + 1);
            let values = run::AdvanceValues { hold, safe, out }.weighted(run::run_weight(st.inning, margin));
            margins[k] = expected;
            if k == 1 && mask == 3 {
                continue;
            }
            // With the count full he runs for the ball in play as well, and does not wait.
            let goes = if full && mask == 1 {
                adv.goes(expected + felt + sp.full_count_credit_s, &values)
            } else {
                let pitch = run::StealPitch {
                    margin_s: expected,
                    felt_s: felt,
                    looks,
                    thrown: if mask == 5 {
                        sp.thrown_third_taken[(st.outs as usize).min(2)]
                    } else {
                        1.0
                    },
                    again: if moving > 0.0 {
                        run::WALKING_LEAD_CHANCE
                    } else {
                        1.0
                    },
                };
                sp.picks_this_pitch(&adv, &pitch, &values, st.outs, count)
            };
            if goes {
                going[k] = OnThePitch::Go;
            }
            if k == 1 && mask == 1 && !full {
                let f = self.fattrs[field][cover];
                let cover_time = run_time((home[cover] - base_pos(2)).norm(), f.speed, f.tau_a);
                // Wait through the shuffle if nobody is holding him, or
                // the infielder cannot beat a late break even on a clean throw.
                delay = indifferent
                    || (going[k] == OnThePitch::Shuffle
                        && adv.goes(
                            cover_time + f.reaction + sp.tag_s - sp.run_s(lead + sh.off(1).at(sh.delayed_go_s).0, speed, tau),
                            &values,
                        ));
            }
        }
        self.obey_sign(mask, &mut going, &mut delay);
        if delay {
            going[1] = OnThePitch::Go;
            starts[1] = sh.delayed_go_s;
        }
        // A trailing runner goes only with the lead runner, when he can
        // also survive a throw to second.
        if mask == 3 && going[2] == OnThePitch::Go && margins[1] > 0.0 {
            going[1] = OnThePitch::Go;
        }
        let lead_start = [delivery.set.unwrap_or(commit) + 0.12; 4];
        // React to the runner's break, before the pitch outcome is known.
        let covers = [1, 2].map(|from| {
            (!indifferent && going[from] == OnThePitch::Go).then_some(steal::CoverRun {
                index: if from == 1 { cover } else { 4 },
                base: from as u8 + 1,
                go: starts[from] + 0.55 + crate::play::IF_REACTION_S,
            })
        });
        Plan {
            covers,
            delivery,
            leads,
            extra_lead_m,
            hold_throw: hold_throw && !indifferent,
            going,
            starts,
            shuffle: sh,
            indifferent,
            lean,
            lead_start,
        }
    }
}

// A runner contest carried in addition to the normal pitch events.
// A throw from the mound occupies its own record and has no PitchReleased.
#[derive(Clone, Debug, Default)]
pub struct Contest {
    pub runner: u16,
    pub base: u8,
    pub thrower: u16,
    pub cover: u16,
    pub t_start: f64,
    pub jump_s: f64,
    pub transfer_s: f64,
    pub t_release: f64,
    pub t_touch: f64,
    pub t_tag: f64,
    pub out_of_play: bool,
    pub good_throw_out: bool,
    pub choice: bool,
    pub pickoff: bool,
    pub uncaught_third: bool,
    /// He went on a pitch that got away: a wild pitch or a passed ball, not a steal.
    pub loose: bool,
    pub wild: bool,
    /// The throw got away and stayed in play: who picked it up, and when.
    pub picked_up: Option<(u16, f64)>,
    /// The runners who took bases more on it: who, to which base, and when he got there.
    pub onward: Vec<(u16, u8, f64)>,
    /// He slides in head first (a steal only, `steal::StealRace::head_first`).
    pub head_first: bool,
    pub ball: Vec<(f64, Vec3)>,
}

impl Contest {
    /// OBR 9.07(b), 9.12(a)(1,5,6),(b),(d)(1,2). A wild throw after a runner who steals costs an
    /// error only when somebody takes a base more on it. On a pickoff, and on the throw to first
    /// after an uncaught third strike, it does too when a good throw would have been an out.
    pub fn throwing_error(&self) -> bool {
        self.out_of_play
            || !self.onward.is_empty()
            || ((self.pickoff || self.uncaught_third) && self.wild && self.good_throw_out)
    }
}

/// A base stealer who has been safe for longer than this is not tagged any more, s [E]: the
/// umpire has called him, and the man at the bag, who had to pick the ball up first, only holds it.
const LATE_TAG_S: f64 = 0.6;

impl Contest {
    /// The man at the bag puts the tag on him, in time or not. On an easy throw to hold a
    /// runner he always does. At first after an uncaught third strike the ball at the bag is
    /// enough: no tag.
    pub fn tagged(&self) -> bool {
        !self.uncaught_third
            && self.t_tag.is_finite()
            && (self.pickoff || self.t_tag <= self.t_touch + LATE_TAG_S)
    }
}

#[derive(Clone, Debug)]
pub struct Pickoff {
    pub before_pitch: u32,
    pub batter: u16,
    pub contest: Contest,
    /// Runner and bases awarded by the rules on a dead throw.
    pub awards: Vec<(u16, u8, u8)>,
    pub viz: crate::game::PlayViz,
    pub out: bool,
}

impl Pickoff {
    /// When a runner who dived back is on his feet again. An easy throw to hold him comes well
    /// after his hand: he stays down on the bag until the tag, and only then gets up.
    pub fn back_up_at(&self, dive: &live::RunnerDive) -> f64 {
        let tag = self.contest.t_tag;
        if tag.is_finite() {
            dive.t_end.max(tag) + live::DIVE_BACK_UP_S
        } else {
            dive.t_up
        }
    }
}

pub enum Action {
    Pitch(crate::game::PitchStep),
    ThrowOver(Pickoff),
}

// Pitcher's estimate [E], in metres. A moving runner continues through the
// read and must brake before reversing. A usual lead tells him nothing: he
// looks for one that is longer, by a little more off second and third, where
// the infielder's approach gives the runner more warning.
fn exposure(base: u8, lead: f64, velocity: f64, early: bool) -> f64 {
    let beyond = match base {
        1 => 1.24,
        2 => 1.45,
        _ => 1.38,
    };
    let alert = run::PRIMARY_LEAD_M[(base as usize).min(3)] + beyond;
    lead + velocity.max(0.0) * 0.55 + if early { 1.4 } else { 0.0 } - alert
}

/// Holding the runner happens before the pitch. Place the first baseman on
/// the infield/home-side corner of the bag so the runner's stance on first
/// and lead lane toward second stay clear. After commitment he releases to
/// the existing batted-ball alignment.
pub fn hold_spot() -> Vec3 {
    base_pos(1) + Vec3::new(-0.55, -0.60, 0.0)
}

impl Game {
    pub(crate) fn check_runner(&mut self, plan: &Plan) -> Option<Pickoff> {
        // A throw his manager told him to make. It is made once.
        let told = self.board.throw_to.take();
        let set = plan.delivery.set?;
        // Decline a third throw rather than risk a balk on a safe return.
        if plan.indifferent || self.disengagements >= FREE_DISENGAGEMENTS {
            return None;
        }
        let side = self.st.half.batting();
        let field = 1 - side;
        let pitcher = fid(field, 0);
        let weather = self.res.weather;
        let pa = weather.fielder(self.fattrs[field][0]);
        let mound = Vec3::new(0.0, 18.288, 0.0);
        let step_s = PICKOFF_STEP_S * pa.transfer / bb_agents::throwing::INFIELD_SET_TRANSFER_50_S;
        let mut best = 0.0;
        let mut target = None;
        for (i, r) in self.st.bases.iter().enumerate() {
            let Some(id) = *r else { continue };
            let base = (i + 1) as u8;
            // Nobody is at first to take a throw unless the first baseman holds the runner.
            if base == 1 && !plan.delivery.hold_first {
                continue;
            }
            let lead = plan.lead_m(base);
            let early = plan.lead_start[i + 1] < set;
            // An early departure draws attention even if he has already
            // settled. Only his remaining outward speed costs braking time.
            let lean = plan.lean[i + 1];
            let seen = lead
                + 0.20
                    * noise(
                        self.seed,
                        self.play,
                        pitcher,
                        Purpose::FielderPerception,
                        200 + 4 * self.checks + i as u32,
                    );
            let target_dir = base_pos(base) - mound;
            let flight = target_dir.norm() / pa.arm;
            let move_s = step_s + bb_agents::throwing::TURN_S
                + bb_agents::throwing::turn_extra_s(-mound, target_dir, pa.throws);
            let risk = exposure(base, seen, lean, early) + (1.11 - move_s - flight) * 4.0;
            // He sees a chance for an out, or, seeing none, throws to first to hold the runner.
            let hold = plan.hold_throw && base == 1 && target.is_none();
            if told.is_some_and(|b| b == base) || (told.is_none() && (risk > best || hold)) {
                best = risk.max(0.0);
                target = Some((base, id, lead, lean, move_s));
            }
        }
        let (base, id, lead, lean, move_s) = target?;
        let bag = base_pos(base);
        let bats = self.mus[self.mu_ix[side][self.st.next_up[side]]]
            .batter
            .bats;
        let mut home = positions_called(
            bats,
            plan.delivery.plays_for_first(),
            self.st.bases[1].is_some(),
            self.st.outs,
            self.field_call(),
        );
        if plan.delivery.hold_first {
            home[2] = hold_spot();
        }
        let pos = match base {
            1 => 2,
            2 => {
                if (home[3] - bag).norm() < (home[5] - bag).norm() {
                    3
                } else {
                    5
                }
            }
            _ => 4,
        };
        let cover = fid(field, pos);
        let ca = weather.fielder(self.fattrs[field][pos]);
        // Break on the sign and the planned step and turn. A release
        // error can leave the cover late, but cannot change his start.
        let run = run_time((bag - home[pos]).norm(), ca.speed, ca.tau_a);
        let go = (move_s + PICKOFF_FLIGHT_S - run).min(0.0);
        let mut env = weather.flight();
        env.wind = weather.wind_for_play(self.seed, self.play);
        let mut rng = KeyedRng::new(RngKey {
            game_seed: self.seed,
            play_index: self.play,
            agent_id: pitcher,
            purpose: Purpose::ThrowExecution,
            sub_index: 300 + self.checks,
        });
        // OBR 5.07(d), 6.02(a)(3): step directly to the occupied bag
        // before releasing. Clock zero is the start of the step.
        let plant = home[0] + (bag - home[0]).normalized() * 0.65;
        let release = (move_s + 0.025 * rng.truncated_normal(bb_agents::motor::TRUNC_SIGMA)).max(0.4);
        let others: Vec<loose::Chaser> = (0..9)
            .filter(|&i| i != pos)
            .map(|i| loose::Chaser {
                id: fid(field, i),
                spot: if i == 0 { plant } else { home[i] },
                from: 0.0,
                attrs: weather.fielder(self.fattrs[field][i]),
            })
            .collect();
        let tr = steal::base_throw(
            &steal::BaseThrow {
                env: &env,
                field: &self.field,
                origin: plant,
                thrower: pa,
                // On his feet, not up from a ground ball.
                release_z: pa.release_z(0, false),
                bag,
                approach: base_pos(base + 1),
                cover: loose::Chaser {
                    id: cover,
                    spot: home[pos],
                    from: go,
                    attrs: ca,
                },
                others: &others,
                t_release: release,
                aim_z: steal::STEAL_THROW_Z,
                tag_floor_s: Some(steal::TAG_FLOOR_S),
            },
            &mut rng,
        );
        let speed = self.runner_speed.speed(id);
        let tau = self.runner_speed.tau(id) * weather.start_factor();
        let brake = live::runner_brake(&self.field);
        // A creeping cover is an earlier warning than a holder already there.
        let react = (self.jump_read_s(id) - (-go * 0.12).clamp(0.0, 0.09)
            + 0.045 * noise(self.seed, self.play, id, Purpose::RunnerPerception, 300 + self.checks))
        .max(0.08);
        let path = |rem| live::runner_path_pos(base, 27.432 * base as f64 + rem);
        let mut track = vec![(0.0, path(lead)), (react, path(lead + lean * react))];
        let (mut rem, mut v, mut glide, mut t) = (lead + lean * react, -lean, None, react);
        let mut leave = None;
        // A return from a lead takes about a second. Bound the work even
        // for a stalled lab runner. No play has been committed yet.
        const MAX_RETURN_TICKS: usize = (5.0 / live::DT) as usize;
        for tick in 0..=MAX_RETURN_TICKS {
            if tick == MAX_RETURN_TICKS {
                self.res.warnings.push("pickoff_return_timeout");
                return None;
            }
            let (dist, speed, g, touched) = live::dive_tick(rem, v, glide, speed, tau, brake);
            if glide.is_none() && g.is_some() {
                leave = Some((t, path(rem - live::DIVE_REACH_M)));
            }
            if touched {
                // The hand crosses during this constant-speed glide. Compare
                // it with the throw on the same continuous clock.
                t += (rem - live::DIVE_REACH_M).max(0.0) / speed;
                glide = g;
                track.push((t, path(live::DIVE_REACH_M)));
                break;
            }
            (rem, v, glide) = (dist, speed, g);
            t += live::DT;
            track.push((t, path(rem)));
        }
        self.watched(base as usize, StealParams::default().throw_looks);
        let batter = self.st.batter;
        let tag = tr.t_tag.max(t - ca.throw_choice.tag_reach_m / glide.unwrap_or(speed));
        let mut ev = bb_rules::pickoff(&mut self.st, id, base, t, tag.is_finite().then_some(tag));
        if tr.out_of_play {
            ev.extend(bb_rules::running_overthrow(&mut self.st));
        }
        let mut onward = Vec::new();
        if let Some(ball) = &tr.loose {
            let men: Vec<_> = (0..3)
                .filter_map(|i| {
                    let (b, r) = (i as u8 + 1, self.st.bases[i]?);
                    let caught_off = b == base;
                    Some(loose::OnBase {
                        id: r,
                        base: b,
                        lead: if caught_off { 0.0 } else { plan.lead_m(b) },
                        ready: if caught_off {
                            t + live::DIVE_BACK_UP_S
                        } else {
                            0.0
                        },
                        speed: self.runner_speed.speed(r),
                        tau: self.runner_speed.tau(r) * weather.start_factor(),
                    })
                })
                .collect();
            onward = loose::onward(ball, &men);
            if !onward.is_empty() {
                ev.extend(bb_rules::loose_throw(&mut self.st, &loose::moves(&onward)));
            }
        }
        let out = matches!(ev.first(), Some(bb_rules::Event::Pickoff { out: true, .. }));
        let wild = !tr.t_tag.is_finite();
        let contest = Contest {
            runner: id,
            base,
            thrower: pitcher,
            cover,
            t_start: 0.0,
            t_release: release,
            t_touch: t,
            t_tag: tag,
            pickoff: true,
            wild,
            out_of_play: tr.out_of_play,
            good_throw_out: tr.clean_tag < t,
            picked_up: tr.loose.as_ref().map(|l| (l.by, l.t)),
            onward: onward.iter().map(loose::Onward::reached).collect(),
            ball: tr.ball,
            ..Default::default()
        };
        let mut viz = crate::game::PlayViz {
            play: self.play,
            delivery: Delivery {
                set: Some(set - plan.delivery.commit),
                commit: 0.0,
                ..plan.delivery
            },
            ..Default::default()
        };
        if self.record {
            for (i, r) in plan.delivery.runners.iter().enumerate() {
                if let Some(a) = r {
                    viz.standing.push((
                        *a,
                        live::runner_path_pos(
                            (i + 1) as u8,
                            live::primary_s((i + 1) as u8, plan.leads[i + 1])
                                + plan.extra_lead_m[i + 1],
                        ),
                    ));
                }
            }
            let pivot = self.mus[self.mu_ix[side][self.st.next_up[side]]]
                .template
                .pivot(&self.mus[self.mu_ix[side][self.st.next_up[side]]].batter);
            viz.standing.push((batter, Vec3::new(pivot.x, pivot.y, 0.0)));
            viz.standing.extend((0..9).map(|i| (fid(field, i), home[i])));
            viz.actors.push((cover, tr.cover_track));
            let mut step = vec![(0.0, home[0]), (0.32, plant), (release, plant)];
            match tr.loose {
                Some(l) if l.by == pitcher => step.extend(l.track),
                Some(l) if l.by != cover => viz.actors.push((l.by, l.track)),
                _ => {}
            }
            viz.actors.push((pitcher, step));
            // The dive ends at the tag on an out. Keep the unimpeded
            // arrival time in the contest for review of the margin.
            let end = tag.min(t);
            // Clip the body along its own segment, even on an early tag.
            // Only the dive marker follows the reaching hand.
            if out {
                let i = track.partition_point(|&(at, _)| at < end);
                let (t0, p0) = track[i - 1];
                let (t1, p1) = track[i];
                track.truncate(i);
                track.push((end, p0 + (p1 - p0) * ((end - t0) / (t1 - t0))));
            }
            for go in &onward {
                if go.runner == id {
                    go.extend(&mut track);
                } else if let Some(&(_, spot)) = viz.standing.iter().find(|s| s.0 == go.runner) {
                    let mut run = vec![(0.0, spot)];
                    go.extend(&mut run);
                    viz.actors.push((go.runner, run));
                }
            }
            viz.actors.push((id, track));
            if let Some((t_leave, hand_leave)) = leave.filter(|&(at, _)| at <= end) {
                viz.runner_dives.push(live::RunnerDive {
                    agent: id,
                    base,
                    t_leave,
                    hand_leave,
                    t_end: end,
                    hand_end: path((t - end) * glide.unwrap_or(speed)),
                    touched: !out,
                    t_up: end + live::DIVE_BACK_UP_S,
                });
            }
        }
        self.pending_rules.extend(ev.iter().cloned());
        self.log.extend(ev);
        let events = std::mem::take(&mut self.pending_rules);
        self.credit_events(field, &events);
        let pick = Pickoff {
            before_pitch: self.play,
            batter,
            contest,
            awards: events.iter().filter_map(|e| match *e {
                bb_rules::Event::RunnerAdvanced { runner, from, to, cause: bb_rules::AdvanceCause::Error } => Some((runner, from, to)),
                _ => None,
            }).collect(),
            viz,
            out,
        };
        crate::eventlog::write_action(
            &mut self.writer,
            self.play + (self.res.pickoffs.len() + self.walks.len()) as u32,
            self.play,
            pitcher,
            None,
            &events,
            None,
            std::slice::from_ref(&pick.contest),
        );
        self.res.pickoffs.push(pick.clone());
        self.checks = if out { 0 } else { self.checks + 1 };
        Some(pick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bb_schema::tl::{MarkerKind, PlayTimeline};

    #[test]
    fn wild_steal_throw_without_an_extra_base_is_no_error() {
        let c = Contest {
            wild: true,
            good_throw_out: true,
            ..Default::default()
        };
        assert!(!c.throwing_error());
    }

    #[test]
    fn wild_pickoff_is_an_error_only_if_it_costs_an_out_or_base() {
        let mut c = Contest {
            pickoff: true,
            wild: true,
            ..Default::default()
        };
        assert!(!c.throwing_error());
        c.good_throw_out = true;
        assert!(c.throwing_error());
        c.good_throw_out = false;
        c.out_of_play = true;
        assert!(c.throwing_error());
    }

    #[test]
    fn one_error_for_a_wild_throw_even_when_both_runners_gain_extra_bases() {
        use bb_rules::{AdvanceCause, Event};
        let mut g = on_first();
        let mut contests = vec![];
        for (runner, from) in [(3, 2), (2, 1)] {
            let mut c = Contest {
                runner,
                base: from + 1,
                t_touch: 2.5,
                t_tag: f64::INFINITY,
                ..Default::default()
            };
            if from == 2 {
                c.thrower = 0x182;
                c.cover = 0x185;
                c.ball = vec![(0.9, base_pos(4)), (1.8, base_pos(3))];
                c.wild = true;
                c.out_of_play = true;
            }
            contests.push(c);
            g.pending_rules.push(Event::RunnerAdvanced {
                runner,
                from,
                to: from + 1,
                cause: AdvanceCause::Steal,
            });
            g.pending_rules.push(Event::RunnerAdvanced {
                runner,
                from: from + 1,
                to: from + 2,
                cause: AdvanceCause::Error,
            });
        }
        crate::eventlog::write_action(&mut g.writer, 0, 0, 0x181, None, &g.pending_rules, None, &contests);
        let bytes = g.log_through(1);
        let b = bb_stats::box_score(&bytes).unwrap();
        assert_eq!((b.teams[0].sb, b.teams[0].cs, b.teams[1].errors), (2, 0, 1));
        let book = bb_stats::game::game_book(&bytes).unwrap();
        assert_eq!(book.sides[1].fielders.iter().map(|f| f.line.errors).sum::<u32>(), 1);
    }

    #[test]
    fn a_throwing_error_awarding_home_counts_the_run_only_once_and_unearned() {
        use bb_rules::{PlayState, StealPlay};
        for pickoff in [true, false] {
            let mut g = on_first();
            let pitch = (!pickoff).then(|| Game::new(5, false).step_pitch().unwrap().record);
            let mut c = Contest {
                runner: 2,
                base: if pickoff { 1 } else { 3 },
                thrower: if pickoff { 0x181 } else { 0x182 },
                cover: if pickoff { 0x183 } else { 0x185 },
                pickoff,
                wild: true,
                out_of_play: true,
                ball: vec![(0.9, base_pos(4)), (1.8, base_pos(1))],
                ..Default::default()
            };
            if pickoff {
                // The error on the throw to first scores a different runner.
                g.st.bases[2] = Some(3);
                g.pending_rules.extend(bb_rules::pickoff(&mut g.st, 2, 1, 1.3, None));
            } else {
                g.st.bases.swap(0, 1);
                g.st.play = PlayState::Steal(StealPlay { runners: g.st.bases, ..Default::default() });
                c.ball[1].1 = base_pos(3);
            }
            g.pending_rules.extend(bb_rules::running_overthrow(&mut g.st));
            crate::eventlog::write_action(&mut g.writer, 0, 0, 0x181, pitch.as_ref(), &g.pending_rules, None, &[c]);
            let log = g.log_through(1);
            let b = bb_stats::box_score(&log).unwrap();
            let book = bb_stats::game::game_book(&log).unwrap();
            assert_eq!((b.teams[0].runs, b.teams[1].errors, b.teams[0].sb), (1, 1, (!pickoff) as u32));
            let p = &b.pitching[1][0];
            assert_eq!((p.r, p.er), (1, 0));
            let lines = &book.sides[1].pitchers[0].lines;
            assert_eq!(lines[0].r, 1);
            assert!(lines.iter().all(|l| l.er == 0));
        }
    }

    fn on_first() -> Game {
        let mut g = Game::new(5, true);
        g.st.bases[0] = Some(g.st.lineup[0][1]);
        g
    }

    #[test]
    fn exact_pitch_count_includes_a_game_ending_pickoff() {
        // Look for a runner on first with two outs and the defense ahead.
        // Have him break early to invite a throw before the next pitch.
        for seed in 0..32 {
            let mut game = Game::new(seed, false);
            game.st.options.innings = 2;
            while game.step_pitch().is_some() && !game.finished() {
                let side = game.st.half.batting();
                let score = game.st.score();
                if game.st.inning < game.st.options.innings
                    || game.st.outs != 2
                    || game.st.bases[0].is_none()
                    || score[side] >= score[1 - side]
                {
                    continue;
                }
                let mut plan = game.plan();
                plan.leads[1] = LeadSize::Big;
                plan.lead_start[1] = plan.delivery.set.unwrap() - 0.1;
                plan.lean[1] = LEAD_PACE;
                let pitches = game.play;
                let earlier = game.log_through(pitches - 1);
                let before = bb_stats::box_score(&game.log_through(pitches)).unwrap();
                let Some(pick) = game.check_runner(&plan) else { continue };
                if !game.finished() {
                    assert_ne!(game.log_through(pitches), game.log_before_pitch(pitches));
                    continue;
                }
                if !pick.out { continue; }
                assert_eq!(game.log_through(pitches - 1), earlier);
                let log = game.log_through(pitches);
                let b = bb_stats::box_score(&log).unwrap();
                assert_eq!(before.final_score, None);
                assert_eq!(b.final_score, Some((score[0].into(), score[1].into())));
                assert_eq!(b.teams[side].pickoffs, before.teams[side].pickoffs + 1);
                assert!(bb_stats::game::game_book(&log).unwrap().finished);
                assert_eq!(b.teams.iter().map(|t| t.pitches_seen).sum::<u32>(), pitches);
                assert_eq!(log, game.finish().log);
                return;
            }
        }
        panic!("no game ended on a pickoff");
    }

    #[test]
    fn hand_beats_tag_between_return_ticks() {
        // Test diving pickoffs whose hand touches between 20 ms ticks: shifting
        // tag_apply_s across t_touch flips out -> safe without moving ball or t_touch.
        let run = |play: u32, delta_tag_s: f64| {
            let mut g = on_first();
            g.play = play;
            g.fattrs[1][2].tag_apply_s += delta_tag_s;
            let mut p = g.plan();
            p.leads[1] = LeadSize::Big;
            p.lead_start[1] = p.delivery.set.unwrap() - 0.1;
            p.lean[1] = 2.0;
            g.check_runner(&p)
        };
        let mut checked = 0;
        for play in 0..40u32 {
            let (Some(p1), Some(p2)) = (run(play, 1.0), run(play, 2.0)) else {
                continue;
            };
            let slope = p2.contest.t_tag - p1.contest.t_tag;
            if p1.contest.base != 1
                || !p1.contest.t_touch.is_finite()
                || !p1.contest.t_tag.is_finite()
                || p1.viz.runner_dives.is_empty()
                || slope <= 0.1
            {
                continue;
            }
            let exact = 1.0 - (p1.contest.t_tag - p1.contest.t_touch) / slope;
            if exact < -0.2 {
                continue;
            }
            let quick = run(play, exact - 0.004 / slope).unwrap();
            let pick = run(play, exact + 0.008 / slope).unwrap();
            if quick.contest.t_tag >= quick.contest.t_touch {
                continue;
            }
            assert!(quick.out && quick.contest.t_tag < quick.contest.t_touch);
            assert_eq!(quick.contest.ball, pick.contest.ball);
            assert_eq!(quick.contest.t_touch, pick.contest.t_touch);
            assert!(!pick.out && pick.contest.t_touch < pick.contest.t_tag);
            checked += 1;
            if checked >= 5 {
                break;
            }
        }
        assert!(
            checked > 0,
            "no diving pickoffs found to test sub-tick tag resolution"
        );
    }

    #[test]
    fn pickoff_body_glides_through_the_last_partial_tick() {
        let mut checked = 0;
        for seed in 0..32u64 {
            let mut game = Game::new(seed, true);
            while let Some(act) = game.step_action() {
                let Action::ThrowOver(pick) = act else {
                    continue;
                };
                let Some(d) = pick.viz.runner_dives.first() else {
                    continue;
                };
                // After a throw that got away he is up again and running.
                if pick.contest.onward.iter().any(|o| o.0 == d.agent) {
                    continue;
                }
                let track = &pick.viz.actors.iter().find(|a| a.0 == d.agent).unwrap().1;
                let &(end, body) = track.last().unwrap();
                assert_eq!(end, d.t_end);
                let bag = base_pos(d.base);
                let along = (base_pos(d.base + 1) - bag).normalized();
                let body_along = (body - bag).dot(along);
                let hand_along = (d.hand_end - bag).dot(along);
                let want_body = live::runner_path_pos(d.base, 27.432 * d.base as f64 + body_along);
                assert!((body - want_body).norm() < 1e-8);
                assert!((body_along - hand_along - live::DIVE_REACH_M).abs() < 1e-8);
                for pair in track.windows(2).filter(|w| w[0].0 >= d.t_leave) {
                    let speed = (pair[1].1 - pair[0].1).dot(along).abs() / (pair[1].0 - pair[0].0);
                    // Third base is in fair ground and his lead is not: there his path is a
                    // little longer than the line from base to base.
                    let room = if d.base == 3 { 0.01 } else { 1e-8 };
                    assert!((speed - 4.0).abs() < room, "{speed} m/s");
                }
                checked += 1;
            }
        }
        assert!(checked > 0, "no diving pickoffs found across sampled seeds");
    }

    #[test]
    fn coordinated_cover_breaks_before_the_pitchers_execution_error() {
        let race = |play| {
            let mut g = on_first();
            g.play = play;
            g.st.bases.swap(0, 1);
            for i in [3, 5] {
                g.fattrs[1][i].speed = 5.0;
            }
            let mut p = g.plan();
            p.leads[2] = LeadSize::Big;
            p.lead_start[2] = p.delivery.set.unwrap() - 0.1;
            p.lean[2] = LEAD_PACE;
            let pick = g.check_runner(&p).unwrap();
            let track = &pick.viz.actors.iter().find(|a| a.0 == pick.contest.cover).unwrap().1;
            (track[0].0, pick.contest.t_release)
        };
        let (go, release) = race(0);
        let (other_go, other_release) = race(1);
        assert!(go < 0.0 && release != other_release);
        assert_eq!(go, other_go);
    }

    #[test]
    fn replay_sampling_is_bounded_even_without_roster_validation() {
        for start in [f64::NAN, f64::NEG_INFINITY, -1e30] {
            let sh = ShuffleParams { steal_go_s: start, ..Default::default() };
            let track = live::shuffle_track(1, 30.0, &sh, OnThePitch::Go, 8.0, 0.5, 0.4);
            assert!(track.len() <= live::MAX_TRACK_SAMPLES + 1);
            assert!(track.iter().all(|k| k.0.is_finite()));
        }
        let sh = ShuffleParams { return_mps: 1e-30, ..Default::default() };
        let track = live::take_track(1, 30.0, &sh, OnThePitch::Go, 8.0, 0.5, 0.5, true, &Default::default());
        assert!(track.len() < 3 * live::MAX_TRACK_SAMPLES);
    }

    fn assert_finishes_at(clip: &PlayTimeline, runner: u16, base: u8) {
        let track = clip.actors().unwrap().iter().find(|a| a.agent() == runner).unwrap().root().unwrap();
        let last = track.get(track.len() - 1);
        let p = last.p();
        assert!((Vec3::new(p.x() as f64, p.y() as f64, p.z() as f64) - base_pos(base)).norm() < 1e-4);
        assert!(last.t() <= clip.duration_s());
    }

    #[test]
    fn double_steal_overthrow_records_both_attempts_and_the_trailing_slide() {
        let mut g = Game::new(1, true).with_runner_speed(|_| 11.0);
        g.st.bases = [Some(2), Some(3), None];
        g.fattrs[1][1].arm = 25.0;
        g.fattrs[1][1].arm_sigma = 0.35;
        g.field.foul_clear_m = 2.0;
        let step = g.step_pitch().unwrap();
        assert!(step.viz.contests.iter().any(|c| c.out_of_play && c.base == 3));
        assert_eq!(g.st.bases, [None, None, Some(2)]);
        assert_eq!(step.viz.contests.len(), 2);
        let bytes = crate::timeline::encode(&step, &g.st, &g.rosters);
        let clip = flatbuffers::root::<PlayTimeline>(&bytes).unwrap();
        assert!(clip.markers().unwrap().iter().any(|m| m.kind() == MarkerKind::BaseTouch && m.agent() == 2 && m.base() == 2));
        assert_finishes_at(&clip, 2, 3);
        let log = g.log_through(u32::MAX);
        let parsed = bb_schema::log::read(&log).unwrap();
        let attempts: Vec<_> = parsed.plays[step.log_index].events().unwrap().iter()
            .filter_map(|e| e.body_as_stolen_base_attempt()).collect();
        assert_eq!(attempts.len(), 2);
        assert!(attempts.iter().all(|a| a.success()));
        assert_eq!(bb_stats::box_score(&log).unwrap().teams[0].sb, 2);
    }

    #[test]
    fn wild_pickoff_clip_shows_both_awards_and_the_error() {
        let mut g = Game::new(4, true);
        g.st.bases = [Some(2), None, Some(3)];
        g.fattrs[1][0].arm_sigma = 0.35;
        g.field.foul_clear_m = 2.0;
        let mut plan = g.plan();
        plan.leads[1] = LeadSize::Big;
        plan.lead_start[1] = plan.delivery.set.unwrap() - 0.1;
        plan.lean[1] = LEAD_PACE;
        let pick = g.check_runner(&plan).unwrap();
        assert!(pick.contest.out_of_play);
        let bytes = crate::timeline::encode_pickoff(&pick, &g.st, &g.rosters);
        let clip = flatbuffers::root::<PlayTimeline>(&bytes).unwrap();
        assert!(clip.summary().unwrap().contains("Throwing error"));
        assert_finishes_at(&clip, 2, 2);
        assert_finishes_at(&clip, 3, 4);
        assert_eq!(g.st.score()[0], 1);
    }

    /// A loose throw in play: the error, the runner's extra base, and a clip in which he is there.
    #[test]
    fn a_loose_throw_on_a_steal_or_a_pickoff_gives_a_base_and_the_clip_shows_it() {
        use bb_rules::{AdvanceCause, Event};
        let (mut steals, mut pickoffs) = (0, 0);
        for seed in 0..60 {
            let mut g = Game::new(seed, true).with_runner_speed(|_| 9.5);
            g.st.bases = [Some(2), None, None];
            g.fattrs[1][0].arm_sigma = 0.12;
            g.fattrs[1][1].arm_sigma = 0.08;
            for _ in 0..8 {
                let Some(action) = g.step_action() else { break };
                let (contest, events, clip) = match &action {
                    Action::Pitch(s) => {
                        let Some(c) = s.viz.contests.first() else {
                            continue;
                        };
                        (
                            c.clone(),
                            s.rules_events.clone(),
                            crate::timeline::encode(s, &g.st, &g.rosters),
                        )
                    }
                    Action::ThrowOver(p) => (
                        p.contest.clone(),
                        vec![],
                        crate::timeline::encode_pickoff(p, &g.st, &g.rosters),
                    ),
                };
                let Some(&(runner, base, t)) = contest.onward.first() else {
                    continue;
                };
                assert!(contest.throwing_error() && contest.wild && !contest.out_of_play);
                let (_, picked) = contest.picked_up.unwrap();
                assert!(picked > contest.t_release && t > contest.t_touch);
                let clip = flatbuffers::root::<PlayTimeline>(&clip).unwrap();
                assert_finishes_at(&clip, runner, base);
                let marks = clip.markers().unwrap();
                assert!(marks.iter().any(|m| m.kind() == MarkerKind::BaseTouch
                    && m.agent() == runner
                    && m.base() == base));
                assert!(
                    clip.summary()
                        .unwrap()
                        .to_lowercase()
                        .contains("throwing error")
                );
                if contest.pickoff {
                    pickoffs += 1;
                } else {
                    assert!(events.iter().any(|e| matches!(e, Event::RunnerAdvanced { runner: r, cause: AdvanceCause::Error, .. } if *r == runner)));
                    steals += 1;
                }
                break;
            }
        }
        assert!(
            steals > 2 && pickoffs > 2,
            "{steals} steals, {pickoffs} pickoffs"
        );
    }

    #[test]
    fn set_lead_commit_read_in_order() {
        let mut g = on_first();
        let mut p = g.plan();
        let set = p.delivery.set.unwrap();
        assert!(p.delivery.hold_first && set < p.lead_start[1]);
        assert!(p.lead_start[1] + run::primary_lead_m(1, p.leads[1]) / LEAD_PACE < p.delivery.commit);
        assert!(p.starts[1] >= p.delivery.commit);
        assert!(p.delivery.commit > -WINDUP_S);
        p.leads[1] = LeadSize::Normal;
        p.lean[1] = 0.0;
        p.hold_throw = false;
        assert!(g.check_runner(&p).is_none());
        g.st.bases = [None; 3];
        assert_eq!(g.plan().delivery.set, None);
        assert_eq!(g.plan().delivery.commit, -WINDUP_S);
    }

    #[test]
    fn stalled_pickoff_return_abandons_the_throw_without_changing_the_game() {
        let mut g = on_first().with_runner_speed(|_| 0.0);
        let mut p = g.plan();
        p.leads[1] = LeadSize::Big;
        p.lead_start[1] = p.delivery.set.unwrap() - 0.1;
        p.lean[1] = LEAD_PACE;
        assert!(g.check_runner(&p).is_none());
        assert_eq!(g.res.warnings, ["pickoff_return_timeout"]);
        assert_eq!(g.st.bases, p.delivery.runners);
        assert!(g.res.pickoffs.is_empty());
        assert_eq!((g.disengagements, g.st.outs), (0, 0));
    }

    #[test]
    fn early_departure_costs_time_to_brake_and_dive_back() {
        let mut g = on_first();
        let mut p = g.plan();
        p.leads[1] = LeadSize::Big;
        p.lead_start[1] = p.delivery.set.unwrap() - 0.1;
        p.lean[1] = LEAD_PACE;
        let pick = g.check_runner(&p).unwrap();
        assert!(pick.out && pick.contest.t_tag < pick.contest.t_touch);
        assert_eq!(g.play, 0);
        let bytes = crate::timeline::encode_pickoff(&pick, &g.st, &g.rosters);
        let clip = flatbuffers::root::<PlayTimeline>(&bytes).unwrap();
        let marks = clip.markers().unwrap();
        for k in [
            MarkerKind::DeliveryStart,
            MarkerKind::FirstStep,
            MarkerKind::Dive,
            MarkerKind::ThrowRelease,
            MarkerKind::Catch,
            MarkerKind::Tag,
        ] {
            assert!(marks.iter().any(|m| m.kind() == k), "{k:?}");
        }
        let log = g.log_through(u32::MAX);
        let b = bb_stats::box_score(&log).unwrap();
        assert_eq!((b.teams[0].pickoffs, b.teams[0].cs), (1, 0));
        let line = &b.pitching[1][0];
        assert_eq!((line.pickoffs, line.cs, line.pitches, line.outs), (1, 0, 0, 1));
        let book = bb_stats::game::game_book(&log).unwrap();
        let defense = &book.sides[1];
        assert_eq!(defense.fielders.iter().map(|f| f.line.assists).sum::<u32>(), 1);
        assert_eq!(defense.fielders.iter().map(|f| f.line.putouts).sum::<u32>(), 1);
        assert_eq!(defense.pitchers[0].lines[0].pitches, 0);
    }

    #[test]
    fn same_throw_beats_an_overextended_dive_but_not_a_settled_runner() {
        for base in 1..=3 {
            let run = |size, early, lean| {
                let mut g = on_first();
                g.st.bases.swap(0, base - 1);
                g.fattrs[1][0].throws = if base == 3 { bb_observe::Hand::Left } else { bb_observe::Hand::Right };
                let mut p = g.plan();
                p.leads[base] = size;
                p.lean[base] = lean;
                if early {
                    p.lead_start[base] = p.delivery.set.unwrap() - 0.1;
                }
                let pick = g.check_runner(&p)?;
                assert_eq!(g.staff(1).on_mound().pitches, 0);
                assert_eq!(pick.contest.base as usize, base);
                let c = &pick.contest;
                let receive = c.ball.last().unwrap().0;
                assert!(c.t_release < receive && receive < c.t_tag && c.t_tag.is_finite());
                assert_eq!(pick.out, c.t_tag < c.t_touch);
                let bytes = crate::timeline::encode_pickoff(&pick, &g.st, &g.rosters);
                let tl = flatbuffers::root::<PlayTimeline>(&bytes).unwrap();
                assert!(tl.telemetry().is_none());
                for k in [MarkerKind::ThrowRelease, MarkerKind::Catch, MarkerKind::Tag] {
                    assert!(tl.markers().unwrap().iter().any(|m| m.kind() == k));
                }
                Some(pick)
            };
            assert!(run(LeadSize::Normal, false, 0.0).is_none());
            let back = run(LeadSize::Big, true, 0.0).unwrap();
            let late = run(LeadSize::Big, true, 2.6).unwrap();
            assert_eq!(back.contest.ball, late.contest.ball);
            assert!(!back.out && late.out, "base {base}");
            assert!(back.viz.runner_dives[0].touched && !late.viz.runner_dives[0].touched);
            // He gets up after the tag, however late it is, and the clip lasts until he is up.
            let mut held = back.clone();
            held.contest.t_tag += 1.5;
            for pick in [&back, &late, &held] {
                let up = pick.back_up_at(&pick.viz.runner_dives[0]);
                assert!(
                    (up - pick.contest.t_tag.max(pick.viz.runner_dives[0].t_end)
                        - live::DIVE_BACK_UP_S)
                        .abs()
                        < 1e-9
                );
                let g = on_first();
                let bytes = crate::timeline::encode_pickoff(pick, &g.st, &g.rosters);
                let clip = flatbuffers::root::<PlayTimeline>(&bytes).unwrap();
                assert!(clip.duration_s() as f64 >= up - 1e-3, "base {base}");
                let marked = clip
                    .markers()
                    .unwrap()
                    .iter()
                    .find(|m| m.kind() == MarkerKind::DiveUp);
                assert!(
                    (marked.unwrap().t() as f64 - up).abs() < 1e-3,
                    "base {base}"
                );
            }
        }
    }

    #[test]
    fn turn_depends_on_throwing_hand_and_dive_on_the_runners_read() {
        use bb_observe::Hand::{Left, Right};
        let race = |hand, read| {
            let mut g = on_first();
            g.fattrs[1][0].throws = hand;
            let id = g.st.bases[0].unwrap();
            let i = g.staffs[0].member(g.rosters.player(id).unwrap().player_id).unwrap();
            g.staffs[0].members[i].spec.jump_read_s = read;
            let mut p = g.plan();
            p.leads[1] = LeadSize::Big;
            p.lead_start[1] = p.delivery.set.unwrap() - 0.1;
            p.lean[1] = 1.0;
            g.check_runner(&p).unwrap().contest
        };
        let quick = race(Right, 0.12);
        let slow = race(Right, 0.24);
        let turn = race(Left, 0.12);
        assert_eq!(quick.ball, slow.ball);
        assert!(slow.t_touch > quick.t_touch);
        assert_eq!(quick.t_touch, turn.t_touch);
        assert!(turn.t_release > quick.t_release);
    }

    #[test]
    fn two_disengagements_span_pitches_until_an_advance_or_new_batter() {
        use bb_rules::{Event, Input, PaResult, PlayState, StealPlay};
        let mut g = on_first();
        g.fattrs[1][0].throws = bb_observe::Hand::Right;
        let mut p = g.plan();
        p.leads[1] = LeadSize::Big;
        p.lead_start[1] = p.delivery.set.unwrap() - 0.1;
        p.lean[1] = 0.0;
        assert!(!g.check_runner(&p).unwrap().out);
        let pitch = g.step_pitch().unwrap();
        assert_eq!(pitch.play, 0);
        assert_eq!(g.disengagements, 1);
        assert!(!g.check_runner(&p).unwrap().out);
        assert!(g.check_runner(&p).is_none());
        let id = g.st.bases[0].unwrap();
        g.st.play = PlayState::Steal(StealPlay { runners: g.st.bases, ..Default::default() });
        let events = bb_rules::step(&mut g.st, &Input::BaseTouched { t: 2.5, agent: id, base: 2, holding_ball: false });
        g.credit_events(1, &events);
        assert_eq!(g.st.bases, [None, Some(id), None]);
        assert_eq!(g.disengagements, 0);
        let mut p = g.plan();
        p.leads[2] = LeadSize::Big;
        p.lead_start[2] = p.delivery.set.unwrap() - 0.1;
        p.lean[2] = 1.0;
        assert!(g.check_runner(&p).is_some());
        assert_eq!(g.disengagements, 1);
        g.credit_events(1, &[Event::PlateAppearanceEnded { batter: g.st.batter, result: PaResult::Strikeout }]);
        assert_eq!(g.disengagements, 0);
    }

    #[test]
    fn overthrow_award_resets_even_the_second_disengagement() {
        let mut g = on_first();
        let runner = g.st.bases[0].unwrap();
        g.disengagements = 1;
        let mut events = bb_rules::pickoff(&mut g.st, runner, 1, 1.0, None);
        events.extend(bb_rules::running_overthrow(&mut g.st));
        g.credit_events(1, &events);
        assert_eq!(g.st.bases, [None, Some(runner), None]);
        assert_eq!(g.disengagements, 0);
    }

    #[test]
    fn cover_the_occupied_bag_only() {
        for base in 1..=3 {
            let mut g = on_first();
            g.st.bases.swap(0, base - 1);
            let mut p = g.plan();
            p.leads[base] = LeadSize::Big;
            // Draw a throw even when the pitcher must turn across his body.
            p.lead_start[base] = p.delivery.set.unwrap() - 0.1;
            p.lean[base] = 2.8;
            let c = g.check_runner(&p).unwrap().contest;
            assert_eq!(c.base as usize, base);
            assert!(match base {
                1 => c.cover == 0x183,
                2 => [0x184, 0x186].contains(&c.cover),
                _ => c.cover == 0x185,
            });
            assert!(c.ball.len() > 20 && c.t_release > 0.3);
        }
    }

    #[test]
    fn a_throw_to_hold_him_shows_him_the_move_and_gives_him_ground() {
        let mut g = on_first();
        let mut p = g.plan();
        p.leads[1] = LeadSize::Normal;
        p.lean[1] = 0.0;
        p.hold_throw = true;
        let before = g.plan();
        let pick = g.check_runner(&p).expect("a throw to hold him");
        assert_eq!((pick.contest.base, g.disengagements, g.play), (1, 1, 0));
        assert!(!pick.out, "a settled runner gets back");
        assert_eq!(g.looks(1), StealParams::default().throw_looks);
        let after = g.plan();
        assert_eq!(after.leads, before.leads);
        assert!((after.lead_m(1) - before.lead_m(1) - run::LEAD_AFTER_THROWS_M[1]).abs() < 1e-12);
        // Two throws used: no more only to hold him, and he is farther off.
        g.disengagements = FREE_DISENGAGEMENTS;
        let last = g.plan();
        assert!(!last.hold_throw && last.lead_m(1) > after.lead_m(1));
        // Another runner, or another pitcher, starts again from nothing.
        g.st.bases[0] = Some(g.st.lineup[0][2]);
        assert_eq!(g.looks(1), 0.0);
    }

    // #886: with a race that is good but not sure he goes sooner or later, seldom at once.
    #[test]
    fn he_does_not_run_on_the_first_pitch_he_sees() {
        let mut first = 0;
        let mut later = 0;
        let start = on_first().with_runner_speed(|_| run::LEAGUE_TOP_SPEED_MPS + 0.4);
        for play in 0..400 {
            let mut g = start.clone();
            g.play = play;
            first += (g.plan().going[1] == OnThePitch::Go) as u32;
            g.watched(1, 6.0);
            later += (g.plan().going[1] == OnThePitch::Go) as u32;
        }
        assert!(
            first < later && later > 0 && later < 200,
            "at once {first}, after six pitches {later} of 400"
        );
    }

    #[test]
    fn a_runner_who_reads_the_pitcher_at_once_still_runs() {
        let went = (0..400).filter(|&play| {
            let mut g = on_first().with_runner_speed(|_| run::LEAGUE_TOP_SPEED_MPS + 0.4);
            let id = g.st.bases[0].unwrap();
            let i = g.staffs[0]
                .member(g.rosters.player(id).unwrap().player_id)
                .unwrap();
            g.staffs[0].members[i].spec.jump_read_s = 0.0;
            g.play = play;
            g.watched(1, 6.0);
            g.plan().going[1] == OnThePitch::Go
        });
        assert!(went.count() > 0, "a read time of zero must not stop him");
    }

    #[test]
    fn with_a_man_on_third_the_runner_goes_and_the_catcher_may_keep_the_ball() {
        use bb_rules::{AdvanceCause, Event};
        let (mut kept, mut thrown) = (0, 0);
        let mut start = on_first();
        start.person_manages(0);
        for play in 0..400 {
            let mut g = start.clone();
            g.play = play;
            let (runner, third) = (g.st.bases[0].unwrap(), g.st.lineup[0][3]);
            g.st.bases[2] = Some(third);
            g.st.outs = 2;
            g.order_sign(0, crate::orders::StealSign::Steal).unwrap();
            let Some(Action::Pitch(step)) = g.step_action() else {
                continue;
            };
            let Some(c) = step.viz.contests.iter().find(|c| c.runner == runner) else {
                continue;
            };
            // On a wild pitch he has nothing to keep.
            if step
                .facts
                .iter()
                .any(|f| matches!(f, bb_rules::Input::PitchGotAway { .. }))
            {
                continue;
            }
            if c.ball.is_empty() {
                kept += 1;
                assert!(step.rules_events.iter().any(|e| matches!(*e, Event::RunnerAdvanced { runner: r, to: 2, cause: AdvanceCause::Steal, .. } if r == runner)));
                assert_eq!(g.st.bases, [None, Some(runner), Some(third)]);
                assert!(
                    step.viz
                        .actors
                        .iter()
                        .any(|a| [fid(1, 3), fid(1, 5)].contains(&a.0)),
                    "a man covers second"
                );
            } else {
                thrown += 1;
            }
        }
        assert!(kept > 20 && thrown > 5, "kept {kept}, thrown {thrown}");
    }

    #[test]
    fn the_pitcher_seldom_forgets_the_runner_on_second() {
        let mut walks = 0;
        let mut goes = [0; 2];
        let mut g = on_first();
        g.st.bases.swap(0, 1);
        g.st.outs = 1;
        g.watched(2, 6.0);
        for play in 0..2000 {
            g.play = play;
            let p = g.plan();
            let walk = p.shuffle.off(2).walk().1 > 0.0;
            walks += walk as u32;
            goes[walk as usize] += (p.going[2] == OnThePitch::Go) as u32;
        }
        let share = walks as f64 / 2000.0;
        assert!((share - run::WALKING_LEAD_CHANCE).abs() < 0.02, "{share}");
        // Steals of third come from the walking lead, not from a standing start.
        assert!(goes[1] > 5 * goes[0], "{goes:?}");
    }

    #[test]
    fn delayed_steal_when_the_middle_infield_cannot_cover() {
        let mut g = on_first().with_runner_speed(|_| 7.5);
        assert_eq!(g.plan().going[1], OnThePitch::Shuffle);
        for i in [3, 5] {
            g.fattrs[1][i].speed = 2.0;
        }
        let p = g.plan();
        assert_eq!(p.going[1], OnThePitch::Go);
        assert_eq!(p.starts[1], p.shuffle.delayed_go_s);
        assert!(!p.indifferent);
    }

    #[test]
    fn no_hold_or_throw_with_three_run_cushion_in_ninth() {
        let mut g = on_first();
        g.st.inning = 9;
        g.st.runs_by_inning[1] = vec![3];
        let p = g.plan();
        assert!(p.indifferent && !p.delivery.hold_first && p.starts[1] > 0.0);
        assert!(g.check_runner(&p).is_none());
        g.checks = 1;
        assert!(!g.plan().indifferent);
    }

    #[test]
    fn indifferent_infield_starts_live_play_where_it_stood_before_contact() {
        let mut g = on_first();
        g.st.inning = 9;
        g.st.runs_by_inning[1] = vec![3];
        // Try successive pitch draws in the same situation until contact.
        for play in 0..100 {
            g.play = play;
            let before = g.st.clone();
            let step = g.step_pitch().unwrap();
            assert!(!step.viz.delivery.hold_first);
            if step.batted.is_some() {
                for pos in 2..=5 {
                    let id = fid(1, pos);
                    let start = step.viz.standing.iter().find(|p| p.0 == id).unwrap().1;
                    let track = &step.viz.actors.iter().find(|p| p.0 == id).unwrap().1;
                    assert!((track[0].1 - start).norm() < 0.1, "fielder {id} jumped at contact");
                }
                return;
            }
            g.st = before;
        }
        panic!("no contact");
    }

    #[test]
    fn fast_pair_can_go_together_but_not_into_occupied_third() {
        let mut g = on_first().with_runner_speed(|_| 11.0);
        g.st.bases[1] = Some(3);
        g.fattrs[1][1].arm = 25.0;
        assert_eq!(g.plan().going[1..=2], [OnThePitch::Go; 2]);
        g.st.bases[2] = Some(4);
        assert_eq!(g.plan().going[1..], [OnThePitch::Shuffle; 3]);
        (g.st.outs, g.st.balls, g.st.strikes) = (2, 3, 2);
        assert_eq!(g.plan().going[1..], [OnThePitch::Go; 3]);
    }

    #[test]
    fn fast_runner_discounts_the_time_saved_by_his_legs_for_a_slide_step() {
        // Hold the lead and the runner's read fixed. Find the slowest
        // stretch he will pass up, to within one hundredth of a second.
        let threshold = |speed: fn(u16) -> f64| {
            let mut g = on_first().with_runner_speed(speed);
            g.runner_start.sizes = Some([LeadSize::Normal; 4]);
            // He has seen enough of the pitcher.
            g.watched(1, 100.0);
            let i = g.staffs[1].arm.member;
            for cs in 70..=200 {
                let delivery = cs as f64 / 100.0;
                g.staffs[1].members[i].spec.delivery_s = delivery;
                if g.plan().going[1] == OnThePitch::Go {
                    return delivery;
                }
            }
            panic!("never attempted a steal");
        };
        let average = threshold(|_| run::LEAGUE_TOP_SPEED_MPS);
        let fast = threshold(|_| run::LEAGUE_TOP_SPEED_MPS + 0.6);
        let time = |v| StealParams::default().run_s(3.1, v, run::LEAGUE_TAU_S);
        let gain = time(run::LEAGUE_TOP_SPEED_MPS) - time(run::LEAGUE_TOP_SPEED_MPS + 0.6);
        // He'll run on a quicker pitcher, but allows for half of the
        // 0.144 s the pitcher can save against this speed threat.
        assert!(fast < average);
        assert!((0.07..=0.13).contains(&(gain - (average - fast))));
    }

    #[test]
    fn time_to_plate_and_catcher_transfer_change_the_read() {
        let mut g = on_first();
        let i = g.staffs[1].arm.member;
        g.staffs[1].members[i].spec.delivery_s = 0.7;
        assert_eq!(g.plan().going[1], OnThePitch::Shuffle);
        g.staffs[1].members[i].spec.delivery_s = 1.45;
        g.fattrs[1][1].transfer *= 1.6;
        assert_eq!(g.plan().going[1], OnThePitch::Go);
        g.fattrs[1][1].transfer *= 0.25;
        assert_eq!(g.plan().going[1], OnThePitch::Shuffle);
    }
}
