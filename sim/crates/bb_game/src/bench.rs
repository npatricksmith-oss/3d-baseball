//! The bench, the bullpen and the pitcher's arm during a game (rules-spec §9; agent-models
//! §2.5; PLAN M6).
//!
//! Each side keeps every player who may play today ([`Member`]): the starting nine (and DH),
//! the bench and the bullpen. A substitution batch is judged by the rules engine
//! (`bb_rules::subs`); once it is accepted the game puts the new players where the play reads
//! them: the matchup of each batting slot whose batter or opposing pitcher changed (rebuilt
//! from the old one, so lab settings carry over, with a fresh scouting draw), the fielder at
//! each changed position, the runner's speed, and the roster the client reads names from.
//!
//! The pitcher on the mound tires as he throws ([`Arm`], agent-models §2.5): each pitch adds
//! its effort, the half-inning break gives some back, and his effort over his `Stamina` sets
//! how much his release noise grows and his arm speed and spin fall on the next pitch. He
//! starts with the load he carried in from earlier days. The game reports each pitcher's work
//! ([`PitcherWork`]) so the league can carry it to the next day.

use crate::game::Game;
use crate::pa::{break_doubt, scouting_for_pa, standard_arsenal};
use crate::play::FielderAttrs;
use crate::roster::{Player, Rosters};
use crate::spec::{AVERAGE_MASS_KG, PenRole, PlayerSpec};
use bb_agents::batter::{Discipline, Perception};
use bb_agents::fatigue::{F0, R_INNING, STAMINA_RELIEVER, STAMINA_STARTER, Tired, X_MAX, effort};
use bb_agents::pitcher::PitcherAttrs;
use bb_agents::swing::BatterAttrs;
use bb_rules::subs::{Lineups, SideLineup, Sub, SubReject};
use bb_rules::{Event, PlayState};

/// What a player is here for today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    /// Today's starting pitcher.
    Starter,
    /// In the starting batting order (and field).
    Lineup,
    /// A position player on the bench.
    Bench,
    /// A reliever and his role.
    Pen(PenRole),
}

#[derive(Clone, Debug)]
pub struct Member {
    pub spec: PlayerSpec,
    pub job: Job,
}

/// The pitcher on the mound and his work so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arm {
    /// His index in the side's members.
    pub member: usize,
    /// Effort counted against his stamina: the load carried in, this game's pitches, less
    /// the half-inning breaks (pitch-equivalents).
    pub effort: f64,
    pub stamina: f64,
    /// His fresh fastball speed, m/s (a pitch's effort is measured against it).
    pub v_max: f64,
    /// Pitches he still lacks to be warm (`crate::bullpen`).
    pub cold: f64,
}

impl Arm {
    fn of(member: usize, m: &PlayerSpec) -> Arm {
        Arm {
            member,
            effort: m.load.residual,
            stamina: m.stamina.max(1.0),
            v_max: m.pitcher.arm_speed,
            cold: 0.0,
        }
    }

    /// His fatigue: effort over stamina (agent-models §2.5 `f`).
    pub fn fatigue(&self) -> f64 {
        self.effort / self.stamina
    }

    /// What tiredness does to his next pitch. A cold arm is as far from its best as a worn-out
    /// one [E], and gets nearer with each pitch.
    pub fn tired(&self) -> Tired {
        let cold = cold_as_tired(self.cold);
        let fatigue = self.fatigue();
        Tired::at(if self.cold > 0.0 {
            fatigue.max(cold)
        } else {
            fatigue
        })
    }
}

/// The fatigue that a pitcher who lacks this many warm-up pitches throws like [E].
pub(crate) fn cold_as_tired(lacks: f64) -> f64 {
    F0 + X_MAX * lacks / f64::from(crate::bullpen::READY_PITCHES)
}

/// One pitcher's work in one game: what the manager watches and what the league's load
/// record takes (league-spec §3.3).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PitcherWork {
    pub player_id: u32,
    pub starter: bool,
    pub pitches: u32,
    /// This game's effort, pitch-equivalents.
    pub effort: f64,
    /// Outs made while he pitched.
    pub outs: u32,
    /// Plate appearances completed while he pitched.
    pub batters: u32,
    /// Runs that scored while he pitched (whoever let the runner on; the official charge is
    /// the scorer's, `bb_stats`).
    pub runs: u32,
    /// The inning he entered, and the half-innings he has begun on the mound.
    pub entered_inning: u8,
    pub halves: u32,
    /// Warm-up pitches he still lacked when he came in (`crate::bullpen`).
    pub entered_cold: f64,
}

/// One side's players and its pitcher's state.
#[derive(Clone, Debug)]
pub struct Staff {
    pub members: Vec<Member>,
    pub arm: Arm,
    /// Every pitcher who has pitched, in order (the last is on the mound).
    pub work: Vec<PitcherWork>,
    /// How many times each batting slot's matchup has been rebuilt (its scouting draw).
    pub(crate) ver: [u32; 9],
}

impl Staff {
    pub fn member(&self, player_id: u32) -> Option<usize> {
        self.members
            .iter()
            .position(|m| m.spec.who.player_id == player_id)
    }

    /// Look up a player by the id in the current batting order or defense.
    pub(crate) fn spec(&self, player_id: u32) -> &PlayerSpec {
        &self.members[self.member(player_id).expect("a player in the lineup")].spec
    }

    /// The current pitcher's work this game.
    pub fn on_mound(&self) -> &PitcherWork {
        self.work.last().expect("a side always has a pitcher")
    }
}

/// Starting relievers' roles in a game made from a seed alone, in the order of
/// `roster::EXTRA_POSITIONS`' pitchers [C]: a closer, two setup men, four middle relievers and a
/// long man.
pub const SEED_PEN: [PenRole; 8] = [
    PenRole::Closer,
    PenRole::Setup,
    PenRole::Setup,
    PenRole::Middle,
    PenRole::Middle,
    PenRole::Middle,
    PenRole::Middle,
    PenRole::Long,
];
/// The long man's effort budget in a seed-only game [E]: a reliever who can go two or three
/// innings (agent-models §10 gives only 30 ± 6 for relievers).
pub const SEED_LONG_STAMINA: f64 = 45.0;

/// The bench and bullpen of a game made from a seed alone, at grade 50 except the batters'
/// `BatSpeed` and stance, which `batter` gives (from the population, by the player's index
/// among the extras).
pub fn seed_extras(
    rosters: &Rosters,
    side: usize,
    batter: impl Fn(usize) -> BatterAttrs,
) -> (Vec<PlayerSpec>, Vec<(PlayerSpec, PenRole)>) {
    let (mut bench, mut pen) = (Vec::new(), Vec::new());
    for (k, who) in rosters.teams[side].extra.iter().enumerate() {
        let pos = who.position as usize - 1;
        let pitcher = who.position == 1;
        let spec = PlayerSpec {
            mass_kg: AVERAGE_MASS_KG,
            batter: batter(k),
            perception: Perception::default(),
            discipline: Discipline::default(),
            pitcher: PitcherAttrs {
                throws: who.throws,
                ..PitcherAttrs::average_rhp()
            },
            arsenal: Vec::new(),
            fielder: FielderAttrs {
                throws: who.throws,
                ..FielderAttrs::average(pos)
            },
            run_speed: bb_agents::running::LEAGUE_TOP_SPEED_MPS,
            run_tau: bb_agents::running::LEAGUE_TAU_S,
            delivery_s: crate::running::STRETCH_S,
            jump_read_s: 0.15,
            stamina: 0.0,
            load: Default::default(),
            who: who.clone(),
        };
        if pitcher {
            let role = SEED_PEN[pen.len().min(SEED_PEN.len() - 1)];
            let stamina = if role == PenRole::Long {
                SEED_LONG_STAMINA
            } else {
                STAMINA_RELIEVER
            };
            pen.push((PlayerSpec { stamina, ..spec }, role));
        } else {
            bench.push(spec);
        }
    }
    (bench, pen)
}

/// The rules engine's lineups for these rosters and members (rules-spec §9.1).
pub(crate) fn lineups(rosters: &Rosters) -> Lineups {
    let side = |s: usize| {
        let t = &rosters.teams[s];
        SideLineup::new(
            t.batting_order().map(|p| p.player_id),
            core::array::from_fn(|i| t.players[i].player_id),
            t.dh.as_ref().map(|d| d.player_id),
            t.extra.iter().map(|p| p.player_id).collect(),
        )
    };
    Lineups {
        sides: [side(0), side(1)],
    }
}

/// A side's members: the nine (and DH) from `nine` (by position, the DH last), then the bench
/// and the bullpen.
pub(crate) fn staff(
    nine: Vec<PlayerSpec>,
    bench: &[PlayerSpec],
    pen: &[(PlayerSpec, PenRole)],
) -> Staff {
    let mut members: Vec<Member> = nine
        .into_iter()
        .map(|spec| Member {
            job: if spec.who.position == 1 {
                Job::Starter
            } else {
                Job::Lineup
            },
            spec,
        })
        .collect();
    members.extend(bench.iter().map(|spec| Member {
        spec: spec.clone(),
        job: Job::Bench,
    }));
    members.extend(pen.iter().map(|(spec, role)| Member {
        spec: spec.clone(),
        job: Job::Pen(*role),
    }));
    let p = members
        .iter()
        .position(|m| m.job == Job::Starter)
        .expect("a pitcher");
    let starter = &members[p].spec;
    let work = vec![PitcherWork {
        player_id: starter.who.player_id,
        starter: true,
        entered_inning: 1,
        ..Default::default()
    }];
    let arm = Arm::of(p, starter);
    Staff {
        members,
        arm,
        work,
        ver: [0; 9],
    }
}

/// The nine of a seed-only game as specs (grade 50; their swings are the ones the game's
/// matchups were built with).
pub(crate) fn seed_nine(
    rosters: &Rosters,
    side: usize,
    batters: &[BatterAttrs; 9],
    fattrs: &[FielderAttrs; 9],
) -> Vec<PlayerSpec> {
    let t = &rosters.teams[side];
    t.players
        .iter()
        .enumerate()
        .map(|(i, who)| PlayerSpec {
            mass_kg: AVERAGE_MASS_KG,
            batter: batters[who.batting_order.max(1) as usize - 1].clone(),
            perception: Perception::default(),
            discipline: Discipline::default(),
            pitcher: PitcherAttrs {
                throws: who.throws,
                ..PitcherAttrs::average_rhp()
            },
            arsenal: Vec::new(),
            fielder: fattrs[i],
            run_speed: bb_agents::running::LEAGUE_TOP_SPEED_MPS,
            run_tau: bb_agents::running::LEAGUE_TAU_S,
            delivery_s: crate::running::STRETCH_S,
            jump_read_s: 0.15,
            stamina: if i == 0 { STAMINA_STARTER } else { 0.0 },
            load: Default::default(),
            who: who.clone(),
        })
        .collect()
}

impl Game {
    /// The same game with no AI managers: nobody is substituted unless a caller asks
    /// ([`Game::substitute`]); pitchers still tire.
    pub fn without_manager(mut self) -> Game {
        self.manage = false;
        self
    }

    /// One side's players and its pitcher's state (0 away, 1 home).
    pub fn staff(&self, side: usize) -> &Staff {
        &self.staffs[side]
    }

    /// Apply a substitution batch for `side` at this decision point (rules-spec §9.2). The
    /// rules engine judges it; once accepted, the new players take their places in the play
    /// and the `Substitution` events go into the log with the next pitch.
    pub fn substitute(&mut self, side: usize, batch: &[Sub]) -> Result<(), SubReject> {
        if self.st.play != PlayState::Dead {
            return Err(SubReject::IllegalNow);
        }
        let events = bb_rules::subs::substitute(&mut self.st, side, batch)?;
        let mut slots = [[false; 9]; 2];
        for e in &events {
            let Event::Substitution {
                in_player,
                position,
                slot,
                ..
            } = *e
            else {
                continue;
            };
            let m = self.staffs[side]
                .member(in_player)
                .expect("the rules accepted only our players");
            let spec = &self.staffs[side].members[m].spec;
            if slot > 0 {
                slots[side][slot as usize - 1] = true;
                if let crate::game::RunnerSpeeds::Table(t) = &mut self.runner_speed {
                    t[side][slot as usize - 1] = (spec.run_speed, spec.run_tau);
                }
            }
            if (1..=9).contains(&position) {
                self.fattrs[side][position as usize - 1] = FielderAttrs {
                    throws: spec.who.throws,
                    ..spec.fielder
                };
            }
            if position == 1 {
                // A new pitcher: every batter of the other side faces him.
                slots[1 - side] = [true; 9];
                self.staffs[side].arm = Arm::of(m, spec);
                let fielding = side != self.st.half.batting();
                let work = PitcherWork {
                    player_id: in_player,
                    entered_inning: self.st.inning,
                    halves: fielding as u32,
                    ..Default::default()
                };
                self.staffs[side].work.push(work);
            }
        }
        for (bside, row) in slots.iter().enumerate() {
            for (slot, &changed) in row.iter().enumerate() {
                if changed {
                    self.rebuild_matchup(bside, slot);
                }
            }
        }
        self.sync_roster(side);
        self.res.substitutions += events.len() as u32;
        self.pending_rules.extend(events.iter().cloned());
        self.log.extend(events);
        Ok(())
    }

    /// [`Game::substitute`] in a managed game: a new pitcher starts as warm as he is.
    pub(crate) fn substitute_from_pen(
        &mut self,
        side: usize,
        batch: &[Sub],
    ) -> Result<(), SubReject> {
        let before = self.staffs[side].work.len();
        self.substitute(side, batch)?;
        if self.staffs[side].work.len() > before {
            self.enter_from_pen(side, self.staffs[side].on_mound().player_id);
        }
        Ok(())
    }

    /// The matchup of `bside`'s batting slot `slot` for the batter in it now against the other
    /// side's pitcher now, rebuilt from the old one (its knobs, template and model error carry
    /// over) with a fresh scouting draw.
    fn rebuild_matchup(&mut self, bside: usize, slot: usize) {
        let l = self.st.lineups.as_ref().expect("a game tracks lineups");
        let (bat_id, pit_id) = (l.sides[bside].order[slot], l.sides[1 - bside].field[0]);
        let bat = self.staffs[bside].spec(bat_id);
        let pit = self.staffs[1 - bside].spec(pit_id);
        let throws = pit.who.throws;
        let ix = self.mu_ix[bside][slot];
        let mut mu = self.mus[ix].clone();
        mu.pitcher = PitcherAttrs {
            throws,
            ..pit.pitcher.clone()
        };
        mu.arsenal = if pit.arsenal.is_empty() {
            standard_arsenal()
        } else {
            pit.arsenal.clone()
        };
        mu.batter = BatterAttrs {
            bats: bat.who.bats.against(throws),
            ..bat.batter.clone()
        };
        mu.perception = bat.perception;
        mu.discipline = bat.discipline;
        // Scout a new matchup in the mean wind, independent of the previous pitch's gust.
        mu.env.wind = self.res.weather.wind();
        mu.refresh_for_game();
        self.staffs[bside].ver[slot] += 1;
        let ver = self.staffs[bside].ver[slot];
        let sc = scouting_for_pa(
            &mu,
            self.seed,
            9_000_000 + bside as u32 * 100 + slot as u32 + 10_000 * ver,
        )
        .into_owned();
        self.bs[bside][slot] = break_doubt(&mu, &sc);
        self.sc[bside][slot] = sc;
        self.mus[ix] = mu;
    }

    /// The roster the client reads (names by agent id) after a batch: each position's player,
    /// the DH, and everyone else among the extras.
    fn sync_roster(&mut self, side: usize) {
        let l = &self
            .st
            .lineups
            .as_ref()
            .expect("a game tracks lineups")
            .sides[side];
        let staff = &self.staffs[side];
        let who = |id: u32, position: u8| -> Player {
            let m = &staff.spec(id).who;
            Player {
                position,
                batting_order: l.slot_of(id).map_or(0, |s| s as u8 + 1),
                ..m.clone()
            }
        };
        let t = &mut self.rosters.teams[side];
        t.players = core::array::from_fn(|i| who(l.field[i], i as u8 + 1));
        t.dh = l.dh.map(|d| who(d, 10));
        t.extra = staff
            .members
            .iter()
            .filter(|m| {
                !l.field.contains(&m.spec.who.player_id) && l.dh != Some(m.spec.who.player_id)
            })
            .map(|m| {
                let id = m.spec.who.player_id;
                let slot = if l.removed.contains(&id) {
                    0
                } else {
                    l.slot_of(id).map_or(0, |s| s as u8 + 1)
                };
                Player {
                    batting_order: slot,
                    ..m.spec.who.clone()
                }
            })
            .collect();
    }

    /// After a pitch by `fside`'s pitcher: his effort and his line, from the rules events.
    pub(crate) fn pitcher_worked(&mut self, fside: usize, v_rel: f64, events: &[Event]) {
        let staff = &mut self.staffs[fside];
        let e = effort(v_rel, staff.arm.v_max);
        staff.arm.effort += e;
        staff.arm.cold = (staff.arm.cold - 1.0).max(0.0);
        let w = staff.work.last_mut().expect("a pitcher");
        w.pitches += 1;
        w.effort += e;
        self.credit_events(fside, events);
    }

    pub(crate) fn credit_events(&mut self, fside: usize, events: &[Event]) {
        let staff = &mut self.staffs[fside];
        let w = staff.work.last_mut().expect("a pitcher");
        for ev in events {
            match ev {
                // Count in order. On a throw out of play the award resets
                // the count immediately, even with the same batter up.
                Event::Pickoff { .. } => self.disengagements += 1,
                Event::RunnerAdvanced { .. } => self.disengagements = 0,
                Event::RunnerOut { .. } => w.outs += 1,
                Event::RunScored { .. } => w.runs += 1,
                Event::PlateAppearanceEnded { .. } => {
                    self.disengagements = 0;
                    w.batters += 1;
                }
                Event::HalfInningEnded { .. } => {
                    self.disengagements = 0;
                    staff.arm.effort = (staff.arm.effort - R_INNING * staff.arm.stamina).max(0.0)
                }
                _ => {}
            }
        }
        for ev in events {
            if let Event::HalfInningStarted { half, .. } = ev {
                self.staffs[1 - half.batting()]
                    .work
                    .last_mut()
                    .expect("a pitcher")
                    .halves += 1;
            }
        }
    }
}
