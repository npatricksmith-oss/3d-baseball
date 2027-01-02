//! Runs an AI-vs-AI game pitch by pitch. The plate-appearance engine resolves the pitch,
//! the live-ball simulator handles contact, and the rules engine judges each fact.
//! Each side uses one pitcher and a fixed batting order.

use bb_agents::batter::Scouting;
use bb_agents::running::OnThePitch;
use bb_observe::PitchType;
use bb_physics::ground::Field;
use crate::weather::Conditions;
use bb_rules::{Event, Input, PaResult, RulesState, Status, step};

use crate::pa::{Knobs, Matchup, scouting_for_pa, simulate_pitch_called};
use crate::play::{FielderAttrs, RunnerIn};
use crate::population::Population;
use crate::roster::Rosters;

/// Noise-free flight time for a set reference throw. When the ball cannot reach first
/// in the air, continue the same maximal-elevation throw through the world's bounce and
/// roll physics, with zero bounce-normal noise. Infinity means it never reaches the bag.
pub(crate) fn reference_throw_time(
    env: &bb_physics::FlightEnv,
    field: &Field,
    origin: bb_math::Vec3,
    target: bb_math::Vec3,
    speed: f64,
) -> f64 {
    use bb_math::{Vec3, m};
    use bb_physics::throw::{THROW_MAX_ELEV, fly_throw, solve_throw, throw_frame, throw_state};
    let delta = Vec3::new(target.x - origin.x, target.y - origin.y, 0.0);
    let distance = m::hypot(delta.x, delta.y);
    if distance < crate::live::REACH { return 0.0; }
    if let Some(solution) = solve_throw(&throw_frame(env, delta), origin.z, 1.3, distance, speed) { return solution.t_flight; }
    let start = throw_state(origin, delta.normalized(), speed, THROW_MAX_ELEV);
    let flight = fly_throw(env, start, 0.0, 30.0);
    let last = flight.last();
    let mut state = last.s;
    state.r.z = state.r.z.max(env.ball.radius);
    let path = bb_physics::ground::batted_path(env, field, state, last.t, |_, _| (0.0, 0.0));
    // A set receiver can reach a ball within a metre of the bag. Sample at 10 ms,
    // well below the 0.15 s scorer threshold; all time is post-release.
    let mut t = last.t;
    while t <= path.t_end() {
        let (p, _) = path.at(t);
        if m::hypot(p.x - target.x, p.y - target.y) <= crate::live::REACH && p.z <= crate::live::CATCH_MAX_Z { return t; }
        t += bb_physics::throw::THROW_DT;
    }
    f64::INFINITY
}

/// Game summary for reports and tests.
#[derive(Clone, Debug, Default)]
pub struct GameResult {
    /// Players losing purchase on a hard cut, counted once per player per play.
    pub fielder_slips: u32,
    pub runner_slips: u32,
    pub weather: Conditions,
    pub linescore: [Vec<u8>; 2],
    pub runs: [u16; 2],
    pub innings: u8,
    pub pitches: u32,
    pub pa: u32,
    pub k: u32,
    pub bb: u32,
    pub hbp: u32,
    pub hr: u32,
    /// Batted-ball PAs where the batter reached first safely, including a later out while stretching.
    pub reached_bip: u32,
    pub bip: u32,
    pub walk_off: bool,
    pub warnings: Vec<&'static str>,
    pub events: Vec<Event>,
    /// The game's event log (data-formats §4) and its digest (§4.4).
    pub log: Vec<u8>,
    pub digest: [u8; 32],
    /// Visualization record, filled only when requested.
    pub viz: Vec<PlayViz>,
    /// False if the game hit the operational inning budget before ending.
    pub complete: bool,
    /// Every ball in play, in order.
    pub bip_detail: Vec<BipDetail>,
    /// Pitches called foul (caught foul flies are outs, not fouls).
    pub fouls: u32,
    /// Foul flies caught for an out.
    pub foul_outs: u32,
    /// Balls that left the playing field (a lab diagnostic for the play area, A10).
    pub out_of_play: OutOfPlayTally,
    /// Every throw from the rubber, including safe returns.
    pub pickoffs: Vec<crate::running::Pickoff>,
    /// Every steal race the catcher threw on (rules-spec §8), with the outs before the pitch
    /// (a lab record, `steal::race`).
    pub steals: Vec<(u8, crate::steal::StealRace)>,
    /// Each side's pitchers in the order they pitched, with their work (agent-models §2.5;
    /// the league's load record takes it, league-spec §3.3).
    pub pitchers: [Vec<crate::bench::PitcherWork>; 2],
    /// Substitutions made (one per player who entered or moved).
    pub substitutions: u32,
}

/// Balls that left the playing field, by what they were (a lab diagnostic: read from the
/// play's facts, not the event log).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OutOfPlayTally {
    /// A batted ball ruled foul.
    pub foul: u32,
    /// A fair fly out of the park (home run).
    pub home_run: u32,
    /// A fair batted ball that left after touching the ground, a wall, or a fielder.
    pub fair_bounced: u32,
    /// A ball that left after a throw in the same play.
    pub thrown: u32,
}

/// One ball in play and what the defense did with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BipDetail {
    pub exit_speed_mps: f64,
    pub launch_rad: f64,
    pub spray_rad: f64,
    /// The batter was not put out on the play.
    pub batter_safe: bool,
    /// The batter reached first base safely (he may have been put out later, stretching).
    pub reached_first: bool,
    /// Both rulings come from the scorer. Awards and unresolved plays are neither.
    pub hit: bool,
    pub fc: bool,
    /// Outs recorded on the play (any runner).
    pub outs: u8,
}

impl BipDetail {
    /// The defense played on another runner, successfully or otherwise (OBR 9.05).
    pub fn fielders_choice(&self) -> bool {
        self.fc
    }
}

impl GameResult {
    fn record_bip(
        &mut self,
        (exit_speed_mps, launch_rad, spray_rad): (f64, f64, f64),
        batter: u16,
        events: &[Event],
        facts: &[Input],
        outcome: bb_stats::scorer::Outcome,
    ) {
        use bb_stats::scorer::Outcome;
        let batter_safe = !events
            .iter()
            .any(|e| matches!(e, Event::RunnerOut { runner, .. } if *runner == batter));
        let outs = events
            .iter()
            .filter(|e| matches!(e, Event::RunnerOut { .. }))
            .count() as u8;
        let hit = matches!(outcome, Outcome::Hit(_));
        let fc = outcome == Outcome::FieldersChoice;
        let reached_first = reached_first(batter, events, facts);
        self.reached_bip += u32::from(reached_first);
        self.bip_detail.push(BipDetail {
            exit_speed_mps,
            launch_rad,
            spray_rad,
            batter_safe,
            reached_first,
            hit,
            fc,
            outs,
        });
    }
}

/// Legacy estimate for diagnostic comparisons, from the play's facts and
/// rules events. Returns `(reached_first, hit)`. Official statistics use `ScorerEvidence`
/// and the scorer in `bb_stats` (rules-spec §10).
///
/// - The batter **reached first** if he touched it (or was awarded it) without having been
///   put out on the way: not on a fly out, a force, or a tag short of the bag. A batter
///   tagged out after touching first (stretching a hit) did reach. A batter still short of
///   first when the third out was made elsewhere did not.
/// - It is a **hit** unless another runner was forced out (OBR 9.05(b)(1)), or the batted
///   ball was first fielded by the pitcher, catcher, or an infielder and another runner was
///   put out (9.05(b)(3); the "advancing one base or returning" qualifier and the failed
///   choices of 9.05(b)(4) are not judged). A runner thrown out on a ball first fielded by an
///   outfielder is an out on the bases, and the hit stands.
pub fn classify_bip(batter: bb_rules::AgentId, events: &[Event], facts: &[Input]) -> (bool, bool) {
    use bb_rules::OutKind;
    let reached_first = reached_first(batter, events, facts);
    let outs = || {
        events.iter().filter_map(|e| {
            if let Event::RunnerOut { runner, kind, .. } = e {
                Some((*runner, *kind))
            } else {
                None
            }
        })
    };
    // Fielding positions are the low seven bits of a fielder's id: 1–6 are the infield.
    let infield_handled = facts.iter().find_map(|f| if let Input::GloveSecured { fielder, .. } = f { Some(fielder & 0x7F) } else { None }).is_some_and(|pos| pos <= 6);
    let taken_instead = outs().filter(|(r, _)| *r != batter).any(|(_, kind)| kind == OutKind::Force || infield_handled);
    (reached_first, reached_first && !taken_instead)
}

/// Physical arrival for the lab and captions, independent of hit or choice credit.
pub fn reached_first(batter: bb_rules::AgentId, events: &[Event], facts: &[Input]) -> bool {
    use bb_rules::OutKind;
    let touched_first = facts.iter().any(|f| matches!(f, Input::BaseTouched { agent, base: 1, holding_ball: false, .. } if *agent == batter));
    let awarded = events.iter().any(|e| matches!(e, Event::RunnerAdvanced { runner, cause: bb_rules::AdvanceCause::Award, .. } if *runner == batter));
    let retired = events.iter().any(|e| match e {
        Event::RunnerPassed { runner, .. }
        | Event::RunnerOut {
            runner,
            kind:
                OutKind::FlyOut
                | OutKind::InfieldFly
                | OutKind::Force
                | OutKind::Strikeout
                | OutKind::Appeal,
            ..
        } => *runner == batter,
        _ => false,
    });
    (touched_first || awarded) && !retired
}

impl PlayViz {
    /// The ball in the catcher's hand: from the pitch, or after he ran it down.
    fn catcher_has(
        &mut self,
        loose: Option<&crate::loose_pitch::LoosePitch>,
        t_plate: f64,
        at_plate: bb_math::Vec3,
        catcher: u16,
    ) {
        let Some(l) = loose else {
            self.batted
                .push([t_plate, at_plate.x, at_plate.y, at_plate.z]);
            self.secured.push((t_plate, catcher));
            return;
        };
        if self.batted.is_empty() {
            self.batted
                .extend(l.ball.iter().map(|(t, p)| [*t, p.x, p.y, p.z]));
            self.secured.push((l.t_got, catcher));
        }
    }
}

/// One pitch's paths for visualization: samples are (t, x, y, z) in play time.
#[derive(Clone, Debug, Default)]
pub struct PlayViz {
    pub delivery: crate::running::Delivery,
    pub contests: Vec<crate::running::Contest>,
    /// The pitch got away from the catcher.
    pub loose: Option<crate::loose_pitch::LoosePitch>,
    pub first_base_call: Option<(f64, u16, bb_math::Vec3)>,
    pub home_decisions: Vec<crate::live::HomeDecision>,
    pub first_sign: Option<crate::live::FirstSign>,
    pub pivot_slide: Option<crate::live::PivotSlide>,
    pub play: u32,
    pub label: String,
    pub pitch: Vec<[f64; 4]>,
    pub batted: Vec<[f64; 4]>,
    /// A ball over the outfield fence: its flight on from there to where it comes down, for
    /// the picture only (the ball is dead as it clears).
    pub beyond: Option<bb_physics::Trajectory>,
    /// Live-ball actor tracks (agent id, samples). Existing runners start at pitch release.
    pub actors: Vec<(u16, Vec<(f64, bb_math::Vec3)>)>,
    /// Where everyone stands at release: nine fielders, runners at their primary leads,
    /// the batter in his box.
    pub standing: Vec<(u16, bb_math::Vec3)>,
    /// Possession during a live ball: when each fielder secured the ball, and each throw's release.
    pub secured: Vec<(f64, u16)>,
    pub released: Vec<(f64, u16)>,
    /// For each release: how hurried it was (0 set, 1 as early as he could) and whether he
    /// was off balance (agent-models §5.5).
    pub hurry: Vec<(f64, bool)>,
    /// Dives (t, fielder, where he left his feet, where his body lands); he is up
    /// [`crate::live::DIVE_GETUP_S`] later.
    pub dives: Vec<(f64, u16, bb_math::Vec3, bb_math::Vec3)>,
    /// Runners' dives back to a bag (agent-models §6.4, "Diving back").
    pub runner_dives: Vec<crate::live::RunnerDive>,
    /// Every try at a ground ball with the bare hand (t, fielder; agent-models §5.4).
    pub bare_hands: Vec<(f64, u16)>,
    /// Every throw made in a jump (t, fielder; agent-models §5.5).
    pub jump_throws: Vec<(f64, u16)>,
    /// Every throw (t, fielder, the kind he chose, its speed as a share of his full throw's;
    /// agent-models §5.5).
    pub throw_kinds: Vec<(f64, u16, crate::live::ThrowKind, f64)>,
    /// The fielder who lost the ball in the sun, and when. Also set in games with no recording.
    pub lost_in_sun: Option<(f64, u16)>,
    /// Runners' slides into the base ahead (agent-models §6.2, "Coming into a base").
    pub runner_slides: Vec<crate::live::RunnerSlide>,
    /// The batter's physical attributes and stance style for this pitch (PLAN D23),
    /// so the timeline exports his own static stance and pre-swing load.
    pub batter_attrs: Option<bb_agents::swing::BatterAttrs>,
}

/// Everything one pitch produced, for timelines and visualization.
#[derive(Clone, Debug)]
pub struct PitchStep {
    /// Both players on a live batted ball. The recorded samples are optional.
    pub first_base_motion: Option<Box<crate::live::first_base_motion::Track>>,
    /// The outfielders' bodies on a live batted ball, with the physical outfield on.
    pub outfield_fly: Option<Box<crate::live::outfield_fly::Track>>,
    /// Zero-based pitch number, excluding throws over.
    pub play: u32,
    /// Record in LogView::plays, including any intervening throws over.
    pub log_index: usize,
    /// Outs at delivery, after any pickoffs. Bases are in viz.delivery.runners.
    pub outs_before: u8,
    /// The batter the pitch was thrown to (his batting id, data-formats §2.4).
    pub batter: u16,
    pub record: crate::pa::PitchRecord,
    /// The pitch's flight (to contact, the ground, or past the catcher).
    pub pitch_flight: bb_physics::Trajectory,
    /// The batted ball's full path, if there was contact.
    pub batted: Option<bb_physics::ground::BallPath>,
    pub rules_events: Vec<Event>,
    /// Scorer's ruling for a completed plate appearance, with or without presentation.
    pub scorer_ruling: Option<bb_stats::scorer::PlayRuling>,
    /// Who made each out and error of a live play, for the caption (only when recording).
    pub credits: Option<crate::credits::PlayCredits>,
    /// Every fact sent to the rules engine for this pitch.
    pub facts: Vec<Input>,
    /// Every out on this pitch, in time order, as the umpire calls it.
    pub calls: Vec<crate::umpire::OutCall>,
    pub viz: PlayViz,
}

/// A runner's top speed, m/s: today every player runs at the league's (agent-models §6.1).
pub fn runner_speed_mps(_id: bb_rules::AgentId) -> f64 {
    bb_agents::running::LEAGUE_TOP_SPEED_MPS
}

/// Where a game's runners get their speed: one function for all (a seed-only game, labs), or
/// each player's own values by batting slot (a game built from player specs, `crate::spec`).
// One a game, read in place: the table is not worth a box.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Copy, Debug)]
pub(crate) enum RunnerSpeeds {
    Of(fn(bb_rules::AgentId) -> f64),
    /// `[side][batting slot − 1]`: (top speed m/s, acceleration time constant s).
    Table([[(f64, f64); 9]; 2]),
}

impl RunnerSpeeds {
    fn own(&self, id: bb_rules::AgentId) -> Option<(f64, f64)> {
        let RunnerSpeeds::Table(t) = self else { return None };
        let (side, slot) = ((id >> 8) as usize, (id & 0xFF) as usize);
        (side < 2 && (1..=9).contains(&slot)).then(|| t[side][slot - 1])
    }

    pub(crate) fn speed(&self, id: bb_rules::AgentId) -> f64 {
        match self {
            RunnerSpeeds::Of(f) => f(id),
            RunnerSpeeds::Table(_) => self.own(id).map_or(bb_agents::running::LEAGUE_TOP_SPEED_MPS, |x| x.0),
        }
    }

    pub(crate) fn tau(&self, id: bb_rules::AgentId) -> f64 {
        self.own(id).map_or(bb_agents::running::LEAGUE_TAU_S, |x| x.1)
    }
}

/// A game that advances one pitch at a time (the engine behind `simulate_game` and the
/// client API, data-formats §6.4).
#[derive(Clone)]
pub struct Game {
    /// One matchup per batting slot (each batter has his own `BatSpeed`, D19).
    pub(crate) mus: Vec<Matchup>,
    /// The matchup of each batting slot, `[batting side][slot]`, as an index into `mus`.
    pub(crate) mu_ix: [[usize; 9]; 2],
    /// Who the players are (data-formats §2.4). The game takes their hands from it when it is
    /// built; no play reads it after that.
    pub rosters: Rosters,
    pub(crate) park_index: u16,
    pub(crate) field: Field,
    pub st: RulesState,
    pub(crate) res: GameResult,
    pub(crate) log: Vec<Event>,
    pub(crate) writer: bb_schema::log::LogWriter,
    pub(crate) pending_rules: Vec<Event>,
    pub(crate) sc: Vec<Vec<Scouting>>,
    /// The batter's doubt about each pitch's movement, per batting slot (indexed as `sc`).
    pub(crate) bs: Vec<Vec<Vec<bb_agents::batter::BreakDoubt>>>,
    /// Each side's fielders, `[side][position − 1]`.
    pub(crate) fattrs: [[FielderAttrs; 9]; 2],
    pub(crate) runner_start: crate::live::RunnerStartParams,
    /// Each runner's top speed and acceleration time constant: the one source for his lead
    /// choice and his `RunnerIn`.
    pub(crate) runner_speed: RunnerSpeeds,
    pub(crate) advance: bb_agents::running::AdvanceParams,
    /// Consecutive looks before this pitch, for lead adjustments and keyed noise.
    pub(crate) checks: u32,
    /// Throws over since the last advance or start of this plate appearance.
    pub(crate) disengagements: u8,
    /// What the runner on each base has seen of the pitcher from there.
    pub(crate) watch: [crate::running::Watch; 3],
    pub(crate) play: u32,
    pub(crate) prev: Option<PitchType>,
    pub(crate) last_v: Option<f64>,
    pub(crate) last_batter: u16,
    pub(crate) seed: u64,
    pub(crate) record: bool,
    pub(crate) physical_first_base: bool,
    /// The physical outfield's settings; `None` with the mode off.
    pub(crate) outfield_fly: Option<crate::live::outfield_fly::Config>,
    /// Each side's players and its pitcher's arm (`crate::bench`).
    pub(crate) staffs: [crate::bench::Staff; 2],
    /// How each side's computer manager does things (`crate::style`).
    pub(crate) habits: [crate::style::Habits; 2],
    /// The managers have made their calls for the next pitch.
    pub(crate) called: bool,
    /// The AI managers make the common calls for both sides (`crate::manager`).
    pub(crate) manage: bool,
    /// Sides a person manages (`crate::orders`).
    pub(crate) person: [bool; 2],
    /// The steal sign each person's runners have (`crate::orders`).
    pub(crate) signs: [crate::orders::StealSign; 2],
    /// What each side's players were told to do (`crate::tactics`).
    pub(crate) board: crate::tactics::Board,
    /// Each side's bullpen (`crate::bullpen`).
    pub(crate) pens: [crate::bullpen::Bullpen; 2],
    /// The pitch each intentional walk came before. A walk is a log record of its own.
    pub(crate) walks: Vec<u32>,
}

impl Game {
    pub fn new(seed: u64, record: bool) -> Game {
        Self::with_population(seed, record, &Population::default())
    }

    /// A game whose batters' abilities are drawn from `pop` (data-formats §2.4 step 5).
    pub fn with_population(seed: u64, record: bool, pop: &Population) -> Game {
        Self::with_weather(seed, record, pop, Conditions::default())
    }

    pub fn with_weather(seed: u64, record: bool, pop: &Population, weather: Conditions) -> Game {
        Self::with_park(seed, record, pop, weather, crate::park::REFERENCE)
    }

    pub fn with_park(
        seed: u64,
        record: bool,
        pop: &Population,
        mut weather: Conditions,
        index: u16,
    ) -> Game {
        let park = crate::park::get(index);
        if park.index != crate::park::REFERENCE {
            weather.elevation_ft = park.elevation_ft;
        }
        let rosters = Rosters::generate(seed);
        // Each batter faces the other side's pitcher from his own side of the plate (a
        // switch hitter from the side opposite the pitcher's hand), with his own `BatSpeed`
        // (D19). Delivery and runner reads vary separately below.
        let mut hands: Vec<Matchup> = Vec::new();
        let mut mus: Vec<Matchup> = Vec::new();
        let mu_ix: [[usize; 9]; 2] = core::array::from_fn(|side| {
            let throws = rosters.pitcher_throws(1 - side);
            let team = &rosters.teams[side];
            team.batting_order().map(|p| {
                let bats = p.bats.against(throws);
                let h = hands.iter().position(|m| m.pitcher.throws == throws && m.batter.bats == bats).unwrap_or_else(|| {
                    let mut mu = Matchup::for_hands(throws, bats);
                    mu.knobs = Knobs::calibrated_m3();
                    hands.push(mu);
                    hands.len() - 1
                });
                let mut mu = hands[h].clone();
                let fa = team.field_agent(p);
                mu.batter.bat_speed = pop.bat_speed(seed, fa);
                mu.batter.stance = pop.stance_style(seed, fa);
                mus.push(mu);
                mus.len() - 1
            })
        });
        weather.prepare(park.ball_rh_pct, &mut mus);
        let mut st = RulesState::new(rosters.lineups(), bb_rules::RulesOptions::default());
        st.lineups = Some(Box::new(crate::bench::lineups(&rosters)));
        let log = step(&mut st, &Input::StartGame);
        // Scouting per batting slot, built once per game (model error per batter–pitcher pair).
        let sc: Vec<Vec<Scouting>> = (0..2u32).map(|side| (0..9u32).map(|slot| scouting_for_pa(&mus[mu_ix[side as usize][slot as usize]], seed, 9_000_000 + side * 100 + slot).into_owned()).collect()).collect();
        let bs = (0..2).map(|side| (0..9).map(|slot| crate::pa::break_doubt(&mus[mu_ix[side][slot]], &sc[side][slot])).collect()).collect();
        let fattrs = core::array::from_fn(|side| core::array::from_fn(|i| FielderAttrs { throws: rosters.teams[side].players[i].throws, ..FielderAttrs::average(i) }));
        // Each side's players: the nine with the swings drawn above, then the bench (their
        // `BatSpeed` and stance drawn the same way, under ids no starter uses) and the bullpen.
        let mut staffs: [crate::bench::Staff; 2] = core::array::from_fn(|side| {
            let batters: [bb_agents::swing::BatterAttrs; 9] = core::array::from_fn(|slot| mus[mu_ix[side][slot]].batter.clone());
            let (bench, pen) = crate::bench::seed_extras(&rosters, side, |k| {
                let agent = ((side as u16) << 8) | 0x40 | k as u16;
                bb_agents::swing::BatterAttrs { bat_speed: pop.bat_speed(seed, agent), stance: pop.stance_style(seed, agent), ..bb_agents::swing::BatterAttrs::average_rhb() }
            });
            crate::bench::staff(crate::bench::seed_nine(&rosters, side, &batters, &fattrs[side]), &bench, &pen)
        });
        if pop.vary_delivery {
            use bb_agents::attributes::ratio_from_grade;
            for staff in &mut staffs {
                for m in &mut staff.members {
                    let id = m.spec.who.player_id as u16;
                    let grade = |sub| 50.0 + 10.0 * crate::running::noise(seed, 0, id, bb_math::Purpose::RosterAbilities, sub).clamp(-3.0, 3.0);
                    m.spec.delivery_s = ratio_from_grade(grade(22), crate::running::STRETCH_S, 1.06);
                    m.spec.jump_read_s = ratio_from_grade(grade(23), 0.15, 1.12);
                }
            }
        }
        let mut g = Game {
            park_index: park.index,
            field: Field {
                wet: weather.rain,
                ..park.field
            },
            res: GameResult {
                weather,
                complete: true,
                ..Default::default()
            },
            pending_rules: log.clone(),
            log,
            writer: bb_schema::log::LogWriter::new(&crate::eventlog::header_with_park(
                seed, 0, &rosters, weather, &park,
            )),
            rosters,
            sc,
            bs,
            fattrs,
            runner_start: Default::default(),
            runner_speed: RunnerSpeeds::Of(runner_speed_mps),
            advance: Default::default(),
            checks: 0,
            disengagements: 0,
            watch: Default::default(),
            play: 0,
            physical_first_base: false,
            outfield_fly: None,
            prev: None,
            last_v: None,
            last_batter: 0,
            seed,
            record,
            st,
            mus,
            mu_ix,
            staffs,
            habits: [crate::style::Habits::COMMON; 2],
            called: false,
            manage: true,
            person: [false; 2],
            signs: Default::default(),
            board: Default::default(),
            pens: Default::default(),
            walks: Vec::new(),
        };
        g.staffs[1].work[0].halves = 1;
        g
    }

    /// The same game with every batting slot's matchup changed by `f` (labs and
    /// counterfactuals: a template parameter, a knob).
    pub fn map_matchups(mut self, f: impl Fn(&mut Matchup)) -> Game {
        self.mus.iter_mut().for_each(f);
        self
    }

    /// A batting slot's `BatSpeed`, m/s (`side` 0 away, 1 home; `slot` 0–8 in batting order).
    pub fn bat_speed(&self, side: usize, slot: usize) -> f64 {
        self.mus[self.mu_ix[side][slot]].batter.bat_speed
    }

    /// Choose physical first-base races for this entire game. The launcher
    /// and existing saved-game path keep their current rules until they
    /// carry the full contact timeline. Recording is independent.
    pub fn with_physical_first_base(mut self) -> Game {
        assert_eq!(
            self.play, 0,
            "choose first-base rules before the first pitch"
        );
        self.physical_first_base = true;
        self
    }

    /// Choose the physical outfield for this entire game: an outfielder
    /// under an open fly ball plays it with his own body
    /// ([`crate::live::outfield_fly`]). Off unless chosen. Recording is independent.
    pub fn with_physical_outfield(self) -> Game {
        self.with_outfield_fly(Default::default())
    }

    /// [`Self::with_physical_outfield`] with chosen parts on, for measurement.
    pub fn with_outfield_fly(mut self, config: crate::live::outfield_fly::Config) -> Game {
        assert_eq!(self.play, 0, "choose the outfield before the first pitch");
        self.outfield_fly = Some(config);
        self
    }

    /// The same game with these fielders on both sides (labs; agent-models §10 grades).
    pub fn with_fielders(mut self, fattrs: [FielderAttrs; 9]) -> Game {
        // Each man keeps his own throwing hand.
        self.fattrs = core::array::from_fn(|side| core::array::from_fn(|i| FielderAttrs { throws: self.rosters.teams[side].players[i].throws, ..fattrs[i] }));
        self
    }

    /// Run the same matchup with alternate secondary leads (calibration).
    pub fn with_runner_start(mut self, params: crate::live::RunnerStartParams) -> Game {
        self.runner_start = params;
        self
    }

    /// Give the runners other top speeds (a lab and test seam; agent-models §6.1 names the speed
    /// as the seam for per-player values). The lead each chooses and the speed he runs with
    /// come from this one function.
    pub fn with_runner_speed(mut self, speed: fn(bb_rules::AgentId) -> f64) -> Game {
        self.runner_speed = RunnerSpeeds::Of(speed);
        self
    }

    /// Run the same matchup with alternate advance cautions (calibration).
    pub fn with_advance(mut self, params: bb_agents::running::AdvanceParams) -> Game {
        self.advance = params;
        self
    }

    /// How sure of a race the runners at bat want to be: their manager's own style, unless a
    /// person manages them.
    pub(crate) fn bold_or_careful(&self) -> bb_agents::running::AdvanceParams {
        let side = self.st.half.batting();
        if self.person[side] {
            self.advance
        } else {
            self.habits[side].advance(self.advance)
        }
    }

    pub fn finished(&self) -> bool {
        self.st.status != Status::InProgress || self.st.inning > MAX_INNINGS
    }

    /// Advance one pitch (and the play it starts). Returns `None` once the game is over.
    pub fn step_pitch(&mut self) -> Option<PitchStep> {
        loop {
            if let crate::running::Action::Pitch(p) = self.step_action()? { return Some(p); }
        }
    }

    /// One record, including a throw over that may itself end the game.
    pub fn step_action(&mut self) -> Option<crate::running::Action> {
        let before = (self.st.inning, self.st.half);
        let action = self.act();
        self.called = false;
        let action = action?;
        self.pass_time(before);
        Some(action)
    }

    /// The decision point before the next pitch: the managers' calls (rules-spec §4.2). They
    /// are made once. [`Game::step_action`] makes them too, so only a viewer that shows the game
    /// as it stands before the pitch needs this: an intentional walk brings up the next batter.
    /// Returns the batter who was walked.
    pub fn managers_call(&mut self) -> Option<crate::orders::PlayerView> {
        if !self.manage || std::mem::replace(&mut self.called, true) {
            return None;
        }
        let walked = crate::manager::manage(self);
        crate::signs::give(self);
        walked
    }

    fn act(&mut self) -> Option<crate::running::Action> {
        if self.st.status != Status::InProgress {
            return None;
        }
        if self.st.inning > MAX_INNINGS {
            // Operational budget, not a baseball rule: the result is marked incomplete.
            self.res.complete = false;
            return None;
        }
        self.managers_call();
        if bb_rules::subs::ready(&self.st).is_err() {
            self.res.warnings.push("lineup_incomplete");
        }
        let plan = self.plan();
        if let Some(p) = self.check_runner(&plan) {
            self.expire_tactics(false);
            return Some(crate::running::Action::ThrowOver(p));
        }
        self.checks = 0;
        for base in 1..=3 {
            self.watched(base, 1.0);
        }
        let tired = self.staffs[1 - self.st.half.batting()].arm.tired();
        let (call, field_call) = (self.pitch_call(), self.field_call());
        let advance = self.board.sides[self.st.half.batting()]
            .running
            .advance(self.bold_or_careful());
        let (st, seed, play, record) = (&mut self.st, self.seed, self.play, self.record);
        let side = st.half.batting();
        let slot = st.next_up[side];
        let mu = &mut self.mus[self.mu_ix[side][slot]];
        let weather = self.res.weather;
        let runner_tau = |id| self.runner_speed.tau(id) * weather.start_factor();
        mu.env.wind = weather.wind_for_play(seed, play);
        let batter = st.batter;
        let outs_before = st.outs as u32;
        if st.batter != self.last_batter {
            self.prev = None;
            self.last_v = None;
            self.last_batter = st.batter;
        }
        let count = bb_observe::Count {
            balls: st.balls,
            strikes: st.strikes,
        };
        let rec = simulate_pitch_called(
            mu,
            &self.sc[side][slot],
            count,
            seed,
            play,
            &self.bs[side][slot],
            self.prev,
            self.last_v,
            tired,
            call,
        );
        self.prev = Some(rec.read);
        self.last_v = Some(rec.perceived_speed);
        self.res.pitches += 1;
        let mut viz = PlayViz { play, delivery: plan.delivery, ..Default::default() };
        let pitch_flight = bb_world::pitch::pitch_flight(&mu.env, rec.release);
        // Each runner's primary lead, chosen before the pitch from what he knows (agent-models
        // §6.1), once: the live play, if there is one, starts from these same leads (never a
        // second choice made after contact), so what a runner does up to contact cannot depend
        // on the ball. His speed comes from `runner_speed`, the same source `RunnerIn` uses.
        let bases_before = st.bases;
        let (shuffle, leads, going, steal_go) = (plan.shuffle, plan.leads, plan.going, plan.starts);
        let primary = |base: u8| {
            crate::live::primary_s(base, leads[base as usize]) + plan.extra_lead_m[base as usize]
        };
        // A pitch that nobody hits can get away from the catcher, and the runners read it.
        let t_plate = rec.t_plate.unwrap_or_else(|| pitch_flight.last().t);
        let (mut going, mut steal_go) = (going, steal_go);
        let mut on_loose = [false; 3];
        let loose = if bases_before.iter().any(|r| r.is_some()) || st.strikes == 2 {
            use crate::pa::Call;
            matches!(
                rec.call,
                Call::Ball | Call::CalledStrike | Call::SwingingStrike
            )
            .then(|| {
                let home = crate::play::after_the_pitch(crate::play::positions_called(
                    mu.batter.bats,
                    plan.delivery.plays_for_first(),
                    bases_before[1].is_some(),
                    st.outs,
                    field_call,
                ));
                let catch = crate::loose_pitch::Receiving {
                    env: &mu.env,
                    field: &self.field,
                    seed,
                    play,
                    catcher: ((1 - side as u16) << 8) | 0x82,
                    attrs: weather.fielder(self.fattrs[1 - side][1]),
                    pos: home[1],
                };
                let loose = catch.gets_away(rec.release, 0.0, &Default::default())?;
                let walk = rec.call == Call::Ball && st.balls >= 3;
                // The lead runner first: the man behind him needs his base.
                for i in (0..3).rev() {
                    let Some(id) = bases_before[i] else { continue };
                    let base = i as u8 + 1;
                    let awarded = walk && bases_before[..=i].iter().all(|b| b.is_some());
                    let ahead =
                        i == 2 || bases_before[i + 1].is_none() || going[i + 2] == OnThePitch::Go;
                    if awarded || !ahead || going[i + 1] == OnThePitch::Go {
                        continue;
                    }
                    let read = crate::loose_pitch::LooseReadParams::default();
                    let runner = crate::loose_pitch::Reader {
                        id,
                        from: base,
                        primary_s: primary(base),
                        shuffle: &shuffle.off(base),
                        v_max: self.runner_speed.speed(id),
                        tau: runner_tau(id),
                    };
                    if runner.goes(&catch, &loose, home[0], &read) {
                        going[i + 1] = OnThePitch::Go;
                        steal_go[i + 1] = loose.t_loose + read.react_s;
                        on_loose[i] = true;
                    }
                }
                Some(loose)
            })
            .flatten()
        } else {
            None
        };
        let shuffle_of = |base: u8| bb_agents::running::ShuffleParams {
            steal_go_s: steal_go[base as usize],
            ..shuffle.off(base)
        };
        if record {
            let fside = 1 - side as u16;
            let home = crate::play::positions_called(
                mu.batter.bats,
                plan.delivery.plays_for_first(),
                st.bases[1].is_some(),
                st.outs,
                field_call,
            );
            viz.standing
                .extend((0..9).map(|i| ((fside << 8) | 0x80 | (i as u16 + 1), home[i])));
            // The runners at their primary leads, where each stands until his first shuffle step.
            viz.standing.extend(st.bases.iter().enumerate().filter_map(|(i, r)| {
                let base = i as u8 + 1;
                r.map(|id| (id, crate::live::runner_path_pos(base, primary(base))))
            }));
            // The batter stands where his swing pivots (agent-models §3.6).
            let pivot = mu.template.pivot(&mu.batter);
            viz.standing.push((st.batter, bb_math::Vec3::new(pivot.x, pivot.y, 0.0)));
            viz.batter_attrs = Some(mu.batter.clone());
        }
        if record {
            let t_end = match (&loose, rec.contact_state) {
                (Some(l), _) => l.ball[0].0,
                (None, Some(c)) => c.0,
                (None, None) => pitch_flight.last().t,
            };
            let mut t = 0.0;
            while t <= t_end && viz.pitch.len() < crate::live::MAX_TRACK_SAMPLES {
                let (p, _) = pitch_flight.at(t);
                viz.pitch.push([t, p.x, p.y, p.z]);
                t += 0.01;
            }
        }
        let charge = crate::bunt::charge(rec.bunt.as_ref(), &plan.covers);
        let mut facts = vec![Input::PitchDelivered { t: 0.0 }];
        if rec.bunt.is_some_and(|b| b.offered()) {
            facts.push(Input::BuntOffered { t: rec.t_decide });
        }
        // A runner going with the pitch leaves his base for the next one with the pitcher's
        // first move: a steal attempt (rules-spec §8).
        for (i, r) in bases_before.iter().enumerate() {
            if let Some(id) = *r {
                if going[i + 1] == OnThePitch::Go && !on_loose[i] {
                    facts.push(Input::BaseLeft { t: steal_go[i + 1], agent: id, base: i as u8 + 1 });
                }
            }
        }
        // Facts carry real times (Codex M4 review #22). A pitch hit before the plate never
        // crossed it.
        let t_contact = rec.contact_state.map(|c| c.0);
        if t_contact.map(|tc| tc > t_plate).unwrap_or(true) {
            facts.push(Input::PitchCrossed { t: t_plate, in_zone: rec.in_zone, bounced: rec.bounced });
        }
        if let Some(l) = &loose {
            facts.push(Input::PitchGotAway {
                t: l.t_loose,
                kind: l.charged(),
            });
            for (i, r) in bases_before.iter().enumerate() {
                if let Some(id) = r.filter(|_| on_loose[i]) {
                    facts.push(Input::BaseLeft {
                        t: steal_go[i + 1],
                        agent: id,
                        base: i as u8 + 1,
                    });
                }
            }
        }
        let mut batted = None;
        let mut first_base_motion = None;
        let mut outfield_fly = None;
        let mut scorer_evidence = None;
        if rec.hit_batter {
            facts.push(Input::BallTouched { t: t_plate, what: bb_rules::Touch::Batter });
            facts.push(Input::SwingMeasured { t: t_plate + 0.03, swung: rec.swung });
        } else if rec.contact_state.is_none() {
            facts.push(Input::SwingMeasured { t: t_plate + 0.03, swung: rec.swung });
        } else if let Some((t_c, _)) = rec.contact_state {
            facts.push(Input::BatContact { t: t_c });
        }
        let mut calls = Vec::new();
        for f in &facts {
            let ev = step(st, f);
            // An out on the pitch (a strikeout): the umpire calls it with the pitch.
            for e in &ev {
                if let Event::RunnerOut { runner, base, .. } = e {
                    let pivot = mu.template.pivot(&mu.batter);
                    let t_out = fact_t(f).unwrap_or(t_plate);
                    calls.push(crate::umpire::OutCall { t_out, runner: *runner, base: *base, margin_s: 0.0, at: bb_math::Vec3::new(pivot.x, pivot.y, 0.0) });
                }
            }
            self.pending_rules.extend(ev.iter().cloned());
            self.log.extend(ev);
            if st.status == Status::Final {
                break;
            }
        }
        // A pitch not put in play with a runner still running for the next base (strike three
        // on a runner going with the pitch): the catcher throws (agent-models §4, rules-spec §8).

        let mut onward = Vec::new();
        if let bb_rules::PlayState::Steal(sp) = st.play {
            let fside = 1 - side;
            let home = crate::play::after_the_pitch(crate::play::positions_called(
                mu.batter.bats,
                plan.delivery.plays_for_first(),
                bases_before[1].is_some(),
                outs_before as u8,
                field_call,
            ));
            let fid = |pos: usize| ((fside as u16) << 8) | 0x80 | (pos as u16 + 1);
            // Where and when the catcher has the ball, and how long he needs to throw it.
            let mut catcher_at = home[1];
            let mut t_ball = t_plate;
            let mut recovery = crate::steal::recovery_s(pitch_flight.at(t_plate).0, rec.bounced);
            if let Some(l) = &loose {
                (catcher_at, t_ball, recovery) = (l.at, l.t_got, crate::loose_pitch::BEND_S);
            }
            let others = |cover: usize| -> Vec<crate::loose::Chaser> {
                (0..9)
                    .filter(|&i| i != cover)
                    .map(|i| crate::loose::Chaser {
                        id: fid(i),
                        spot: home[i],
                        from: t_ball,
                        attrs: weather.fielder(self.fattrs[fside][i]),
                    })
                    .collect()
            };
            let mut batter_threw = false;
            if let Some(batter_id) = sp.batter_runner {
                let pivot = mu.template.pivot(&mu.batter);
                let batter_box = bb_math::Vec3::new(pivot.x, pivot.y, 0.0);
                let race = crate::steal::uncaught_third_race(&crate::steal::UncaughtStrikeInput {
                    env: &mu.env,
                    field: &self.field,
                    seed,
                    play,
                    catcher: fid(1),
                    catcher_attrs: weather.fielder(self.fattrs[fside][1]),
                    catcher_pos: catcher_at,
                    first: fid(2),
                    others: &others(2),
                    first_attrs: weather.fielder(self.fattrs[fside][2]),
                    first_pos: home[2],
                    batter_box,
                    v_max: self.runner_speed.speed(batter_id),
                    tau: runner_tau(batter_id),
                    recovery_s: if loose.is_some() {
                        recovery
                    } else {
                        crate::steal::recovery_s(pitch_flight.at(t_plate).0, true)
                    },
                    t_plate,
                    t_ball,
                    may_hold: loose.is_some(),
                });
                batter_threw = !race.held;
                viz.contests.push(crate::running::Contest {
                    runner: batter_id,
                    base: 1,
                    thrower: if race.held { 0 } else { fid(1) },
                    cover: if race.held { 0 } else { fid(2) },
                    t_start: race.t_go,
                    jump_s: race.t_go - plan.delivery.commit,
                    transfer_s: race.exchange_s,
                    t_release: race.t_release,
                    t_touch: race.t_touch,
                    t_tag: race.t_out,
                    wild: !race.t_out.is_finite() && !race.held,
                    out_of_play: race.out_of_play,
                    good_throw_out: race.clean_out < race.t_touch,
                    picked_up: race.loose.as_ref().map(|l| (l.by, l.t)),
                    uncaught_third: true,
                    ball: race.ball.clone(),
                    ..Default::default()
                });
                if race.out_of_play {
                    let ev = bb_rules::running_overthrow(st);
                    self.pending_rules.extend(ev.iter().cloned());
                    self.log.extend(ev);
                } else {
                    let f = if race.safe {
                        Input::BaseTouched {
                            t: race.t_touch,
                            agent: batter_id,
                            base: 1,
                            holding_ball: false,
                        }
                    } else {
                        Input::BaseTouched {
                            t: race.t_out,
                            agent: fid(2),
                            base: 1,
                            holding_ball: true,
                        }
                    };
                    let ev = step(st, &f);
                    for e in &ev {
                        if let Event::RunnerOut { runner, base, .. } = e {
                            calls.push(crate::umpire::OutCall {
                                t_out: race.t_out,
                                runner: *runner,
                                base: *base,
                                margin_s: race.t_touch - race.t_out,
                                at: crate::play::base_pos(1),
                            });
                        }
                    }
                    self.pending_rules.extend(ev.iter().cloned());
                    self.log.extend(ev);
                    facts.push(f);
                }
                if record {
                    viz.catcher_has(loose.as_ref(), t_plate, pitch_flight.at(t_plate).0, fid(1));
                    viz.batted
                        .extend(race.ball.iter().map(|(t, p)| [*t, p.x, p.y, p.z]));
                    if !race.held {
                        viz.released.push((race.t_release, fid(1)));
                    }
                    if race.t_out.is_finite() {
                        viz.secured.push((race.t_receive, fid(2)));
                    }
                    if let Some(l) = race.loose {
                        viz.secured.push((l.t, l.by));
                        if l.by != fid(2) {
                            viz.actors.push((l.by, l.track));
                        }
                    }
                    viz.actors.push((fid(2), race.cover_track));
                    viz.actors.push((batter_id, race.batter_track));
                }
            }
            // The lead runner first: the catcher throws at him (a double steal's trail runner
            // is not thrown at, nor is a runner stealing while the catcher throws to first on
            // an uncaught third strike).
            let lead = (0..3).rev().find(|&i| sp.runners[i].is_some());
            // With a man on third the catcher may keep the ball. He knows his own exchange and
            // arm, and sees the runner's jump.
            let keeps = bases_before[2].is_some()
                && sp.runners[0].is_some_and(|id| {
                    let read = bb_agents::running::StealParams::default();
                    let catcher = weather.fielder(self.fattrs[fside][1]);
                    let exchange = read.exchange_s * catcher.transfer
                        / bb_agents::throwing::INFIELD_SET_TRANSFER_50_S;
                    let flight = read.throw_flight_s * read.arm_mph
                        / bb_math::units::mps_to_mph(catcher.arm);
                    let tag = t_ball + recovery + exchange + flight + read.tag_s;
                    let touch = crate::steal::touch_time(
                        1,
                        primary(1),
                        &shuffle_of(1),
                        self.runner_speed.speed(id),
                        runner_tau(id),
                        false,
                    );
                    !crate::steal::throws_with_third_taken(touch - tag, outs_before as u8)
                });
            for i in (0..3).rev() {
                let Some(id) = sp.runners[i] else { continue };
                let from = i as u8 + 1;
                // Nobody has a chance at a runner who is this far ahead of the ball.
                let read = loose.as_ref().map(|l| {
                    let catch = crate::loose_pitch::Receiving {
                        env: &mu.env,
                        field: &self.field,
                        seed,
                        play,
                        catcher: fid(1),
                        attrs: weather.fielder(self.fattrs[fside][1]),
                        pos: home[1],
                    };
                    let runner = crate::loose_pitch::Reader {
                        id,
                        from,
                        primary_s: primary(from),
                        shuffle: &shuffle_of(from),
                        v_max: self.runner_speed.speed(id),
                        tau: runner_tau(id),
                    };
                    let go = steal_go[from as usize];
                    let p = Default::default();
                    let far =
                        runner.margin(&catch, l, home[0], go, &p) > crate::loose_pitch::FAR_AHEAD_S;
                    (
                        far,
                        runner
                            .catcher_keeps(&catch, l, home[0], &p)
                            .then(|| l.own_tag(&catch.attrs)),
                    )
                });
                let (far_ahead, own_tag) = read.unwrap_or_default();
                if batter_threw
                    || Some(i) != lead
                    || (from >= 3 && loose.is_none())
                    || plan.indifferent
                    || keeps
                    || far_ahead
                {
                    // The cover man still runs to the bag for the throw that does not come.
                    if record
                        && keeps
                        && !batter_threw
                        && let Some(run) = plan.covers.get(i).copied().flatten()
                    {
                        let man = weather.fielder(self.fattrs[fside][run.index]);
                        viz.actors.push((
                            fid(run.index),
                            run.motion(home[run.index], man, f64::INFINITY).0,
                        ));
                    }
                    let sh = shuffle_of(from);
                    let t = crate::steal::touch_time(from, primary(from), &sh, self.runner_speed.speed(id), runner_tau(id), false);
                    if let bb_rules::PlayState::Steal(active) = &mut st.play {
                        active.fielders_choice |= plan.indifferent;
                        let f = Input::BaseTouched { t, agent: id, base: from + 1, holding_ball: false };
                        let ev = step(st, &f);
                        facts.push(f);
                        self.pending_rules.extend(ev.iter().cloned());
                        self.log.extend(ev);
                    } else if !viz
                        .contests
                        .iter()
                        .any(|c| c.out_of_play || !c.onward.is_empty())
                    {
                        break;
                    }
                    // A dead throw settled both runners already. Still record the
                    // trailing attempt, without sending a second touch to the rules.
                    viz.contests.push(crate::running::Contest {
                        runner: id,
                        base: from + 1,
                        t_start: sh.steal_go_s,
                        jump_s: sh.steal_go_s - plan.delivery.commit,
                        t_touch: t,
                        t_tag: f64::INFINITY,
                        choice: plan.indifferent && !on_loose[i],
                        loose: on_loose[i],
                        ..Default::default()
                    });
                    continue;
                }
                // The catcher runs back to home plate with the ball and tags him himself.
                if let Some(t_tag) = own_tag {
                    let sh = shuffle_of(from);
                    let t_touch = crate::steal::touch_time(
                        from,
                        primary(from),
                        &sh,
                        self.runner_speed.speed(id),
                        runner_tau(id),
                        false,
                    );
                    let f = if t_touch <= t_tag {
                        Input::BaseTouched {
                            t: t_touch,
                            agent: id,
                            base: 4,
                            holding_ball: false,
                        }
                    } else {
                        Input::TagContact {
                            t: t_tag,
                            fielder: fid(1),
                            runner: id,
                            holding_ball: true,
                        }
                    };
                    let ev = step(st, &f);
                    if t_tag < t_touch {
                        calls.push(crate::umpire::OutCall {
                            t_out: t_tag,
                            runner: id,
                            base: 4,
                            margin_s: t_touch - t_tag,
                            at: crate::play::base_pos(4),
                        });
                    }
                    facts.push(f);
                    self.pending_rules.extend(ev.iter().cloned());
                    self.log.extend(ev);
                    viz.contests.push(crate::running::Contest {
                        runner: id,
                        base: 4,
                        cover: fid(1),
                        t_start: sh.steal_go_s,
                        jump_s: sh.steal_go_s - plan.delivery.commit,
                        t_touch,
                        t_tag,
                        loose: on_loose[i],
                        ..Default::default()
                    });
                    continue;
                }
                // On a ball that got away the infielders go when they see it, and the pitcher
                // covers home.
                let run = plan
                    .covers
                    .get(i)
                    .copied()
                    .flatten()
                    .unwrap_or(crate::steal::CoverRun {
                        index: [crate::steal::second_base_cover(mu.batter.bats), 4, 0][i],
                        base: from + 1,
                        go: loose.as_ref().map_or(t_plate, |l| l.t_loose)
                            + crate::play::IF_REACTION_S,
                    });
                let cover = run.index;
                let race = crate::steal::race_on_pitch(
                    &crate::steal::StealInput {
                        env: &mu.env,
                        seed,
                        play,
                        catcher: fid(1),
                        catcher_attrs: weather.fielder(self.fattrs[fside][1]),
                        catcher_pos: catcher_at,
                        cover: fid(cover),
                        cover_attrs: weather.fielder(self.fattrs[fside][cover]),
                        cover_pos: home[cover],
                        runner: id,
                        from,
                        primary_s: primary(from),
                        v_max: self.runner_speed.speed(id),
                        tau: runner_tau(id),
                        shuffle: shuffle_of(from),
                        t_catch: t_ball,
                        // Only a late break can be accelerated by seeing the catch.
                        t_cover_go: run.go.min(t_ball + crate::play::IF_REACTION_S),
                        others: &others(cover),
                    },
                    recovery,
                    &self.field,
                );
                // The throw got away: who goes on. The batter who walked on the pitch stays at first.
                let gone = race.loose.as_ref().map_or_else(Vec::new, |ball| {
                    let men: Vec<_> = (0..3)
                        .filter_map(|j| {
                            let r = st.bases[j]?;
                            let b = j as u8 + 1;
                            let (speed, tau) = (self.runner_speed.speed(r), runner_tau(r));
                            let steals = sp.runners[j] == Some(r);
                            let ready = if steals {
                                crate::loose::GET_UP_S
                                    + if j == i {
                                        race.t_touch
                                    } else {
                                        crate::steal::touch_time(
                                            b,
                                            primary(b),
                                            &shuffle_of(b),
                                            speed,
                                            tau,
                                            false,
                                        )
                                    }
                            } else if bases_before[j] == Some(r) {
                                0.0
                            } else {
                                f64::INFINITY
                            };
                            let lead = if steals {
                                0.0
                            } else {
                                primary(b) - b as f64 * crate::loose::BASE_L
                            };
                            Some(crate::loose::OnBase {
                                id: r,
                                base: b + steals as u8,
                                lead,
                                ready,
                                speed,
                                tau,
                            })
                        })
                        .collect();
                    crate::loose::onward(ball, &men)
                });
                viz.contests.push(crate::running::Contest {
                    picked_up: race.loose.as_ref().map(|l| (l.by, l.t)),
                    onward: gone.iter().map(crate::loose::Onward::reached).collect(),
                    runner: id, base: from + 1, thrower: fid(1), cover: fid(cover),
                    t_start: race.t_break, jump_s: race.t_break - plan.delivery.commit, transfer_s: race.exchange_s, t_release: race.t_release, t_touch: race.t_touch, t_tag: race.t_tag,
                    wild: !race.t_tag.is_finite(), out_of_play: race.out_of_play, ball: race.ball.clone(),
                    head_first: race.head_first,
                    loose: on_loose[i],
                    ..Default::default()
                });
                if race.out_of_play {
                    let ev = bb_rules::running_overthrow(st);
                    self.pending_rules.extend(ev.iter().cloned());
                    self.log.extend(ev);
                }
                if !gone.is_empty() {
                    let ev = bb_rules::loose_throw(st, &crate::loose::moves(&gone));
                    self.pending_rules.extend(ev.iter().cloned());
                    self.log.extend(ev);
                }
                let settled = race.out_of_play || !gone.is_empty();
                onward = gone;
                for f in race.facts(fid(cover)).into_iter().filter(|_| !settled) {
                    let ev = step(st, &f);
                    for e in &ev {
                        if let Event::RunnerOut { runner, base, .. } = e {
                            calls.push(crate::umpire::OutCall { t_out: race.t_tag, runner: *runner, base: *base, margin_s: race.t_touch - race.t_tag, at: crate::play::base_pos(from + 1) });
                        }
                    }
                    self.pending_rules.extend(ev.iter().cloned());
                    self.log.extend(ev);
                    facts.push(f);
                }
                if record {
                    viz.catcher_has(loose.as_ref(), t_plate, pitch_flight.at(t_plate).0, fid(1));
                    viz.batted.extend(race.ball.iter().map(|(t, p)| [*t, p.x, p.y, p.z]));
                    viz.released.push((race.t_release, fid(1)));
                    if race.t_tag.is_finite() { viz.secured.push((race.t_receive, fid(cover))); }
                    if let Some(l) = &race.loose {
                        viz.secured.push((l.t, l.by));
                        if l.by != fid(cover) {
                            viz.actors.push((l.by, l.track.clone()));
                        }
                    }
                    viz.actors.push((fid(cover), race.cover_track.clone()));
                }
                if !on_loose[i] {
                    self.res.steals.push((outs_before as u8, race));
                }
            }
            if matches!(st.play, bb_rules::PlayState::Steal(_)) {
                let ev = step(st, &Input::PlayEndCheck { t: t_ball + 5.0 });
                self.pending_rules.extend(ev.iter().cloned());
                self.log.extend(ev);
            }
        }
        if let (Some((t_c, ball)), bb_rules::PlayState::Live(_)) = (rec.contact_state, &st.play) {
            // Runners: batter plus those on base (ids from the rules state).
            let mut runners = vec![RunnerIn { id: st.batter, base: 0, speed: self.runner_speed.speed(st.batter), tau_s: runner_tau(st.batter) }];
            for (i, r) in st.bases.iter().enumerate() {
                if let Some(r) = r {
                    runners.push(RunnerIn { id: *r, base: (i + 1) as u8, speed: self.runner_speed.speed(*r), tau_s: runner_tau(*r) });
                }
            }
            let scorer_runners = runners.clone();
            let fside = 1 - side as u16;
            let fielders: [u16; 9] = core::array::from_fn(|i| (fside << 8) | 0x80 | (i as u16 + 1));
            // What the fielders can see of the swing: the bat's horizontal angle at the instant
            // of contact, from the executed swing (world truth; each fielder reads it with his
            // own error inside the play, agent-models §5.10). Never the ball's launch.
            let at_contact = |bat: &dyn bb_physics::contact::BatPose| {
                let a = bat.at(t_c).axis;
                bb_math::m::atan2(a.x, a.y)
            };
            let bat_yaw = match (&rec.swing, &rec.bunt) {
                (Some(s), _) => Some(at_contact(s)),
                (None, Some(b)) => Some(at_contact(b)),
                (None, None) => None,
            };
            // And the swing's lead: how long before the pitch reached the plate the bat started
            // forward (world truth, read with each fielder's error, agent-models §5.10).
            let swing_lead = rec.swing.map(|s| t_plate - s.t_start());
            // Resolve player ids at contact. A pinch hitter keeps the batting
            // slot's agent id and a replacement at first keeps the position's.
            let lineups = &st.lineups.as_ref().expect("a game tracks lineups").sides;
            let hitter = self.staffs[side].spec(lineups[side].order[slot]);
            let first = self.staffs[1 - side].spec(lineups[1 - side].field[2]);
            let live = crate::live::LiveInput {
                env: &mu.env,
                field: &self.field,
                ball,
                t_contact: t_c,
                runners,
                fielders,
                fattrs: self.fattrs[fside as usize].map(|a| weather.fielder(a)),
                bodies: crate::live::LiveBodies {
                    runner_player: Some(hitter.who.player_id),
                    fielder_player: Some(first.who.player_id),
                    runner_height: mu.batter.height,
                    runner_mass: hitter.mass_kg,
                    fielder_mass: first.mass_kg,
                    runner_throws: hitter.who.throws,
                },
                batter_box: {
                    let p = mu.template.pivot(&mu.batter);
                    bb_math::Vec3::new(p.x, p.y, 0.0)
                },
                bats: mu.batter.bats,
                pitch_x: rec.plate.map(|p| p.x).or(Some(ball.r.x)),
                bat_yaw,
                swing_lead,
                seed,
                play,
                record,
                runner_start: crate::live::RunnerStartParams {
                    covers: plan.covers,
                    charge,
                    bunt: rec.bunt.map(|b| b.kind),
                    hold_first: Some(plan.delivery.hold_first),
                    sizes: Some(leads),
                    extra_lead_m: plan.extra_lead_m,
                    shuffle,
                    going: Some(going),
                    steal_go: Some(steal_go),
                    field: field_call,
                },
                tag_up: Default::default(),
                advance,
                of_home: None,
                sun: weather.sun(self.park_index, play),
            };
            let before = live.sun.is_some().then(|| st.clone());
            let physical = crate::live::Physical {
                first_base: self.physical_first_base,
                outfield: self.outfield_fly,
            };
            let out = crate::live::simulate_game_play(&live, st, physical);
            // "Lost in the sun" compares the play with the same play in shade.
            // With the physical outfield on, the shaded play keeps the same
            // players, so that the sun is all that differs.
            viz.lost_in_sun = before.and_then(|b| match self.outfield_fly {
                Some(_) => crate::live::lost_in_sun_with(&live, &b, &out, physical),
                None => crate::live::lost_in_sun(&live, &b, &out),
            });
            self.res.fielder_slips += out.fielder_slips;
            self.res.runner_slips += out.runner_slips;
            let first_touch = out.facts.iter().find_map(|f| match f {
                Input::BaseTouched { t, agent, base: 1, holding_ball: false } if *agent == batter => Some(*t),
                _ => None,
            });
            let secured = out.facts.iter().find_map(|f| match f {
                Input::GloveSecured { t, fielder, x, y } => Some((*t, *fielder, bb_math::Vec3::new(*x, *y, 0.0))),
                _ => None,
            });
            // The clean play is scorer evidence only. It cannot influence the live simulation.
            // The batter's arrival is his actual touch or, when the play ended first (a throw out
            // of play, a walk-off), when he would have touched, running as he was.
            let margin = first_touch.or(out.batter_first_eta).zip(secured).and_then(
                |(arrival, (t, fielder, at))| {
                    let pos = (fielder & 0x7f).checked_sub(1)? as usize;
                    if pos >= 9 {
                        return None;
                    }
                    let avg = FielderAttrs::average(pos);
                    let target = crate::play::base_pos(1);
                    let origin = crate::live::throw_release_point(
                        at,
                        target,
                        self.fattrs[fside as usize][pos].throws,
                        avg.release_z(pos, true),
                    );
                    let flight =
                        reference_throw_time(&mu.env, &self.field, origin, target, avg.arm);
                    // The reference fielder is set as the actual one was at the catch (the get-up
                    // after a dive, transfer, turn, footwork) with a grade-50 transfer.
                    let mut ref_at = t + out.ref_set_s.unwrap_or(avg.transfer) + flight;
                    if pos == 2 {
                        // A first baseman takes the bag himself if that is quicker than a flip to
                        // the man covering it.
                        let d = bb_math::m::hypot(target.x - at.x, target.y - at.y);
                        ref_at = ref_at.min(t + crate::play::run_time(d, avg.speed, avg.tau_a));
                    }
                    Some(arrival - ref_at)
                },
            );
            let touches = out.facts.iter().filter_map(|f| match f { Input::BaseTouched { t, agent, base, holding_ball: false } => Some((*agent, *base, *t)), _ => None }).collect();
            let book = crate::scorekeeping::Scorekeeper {
                env: &mu.env,
                field: &self.field,
                fielders: &self.fattrs[fside as usize],
                runners: &scorer_runners,
                out: &out,
            };
            scorer_evidence = Some(crate::eventlog::ScorerPlayEvidence {
                credits: book.credits(),
                misplays: book.misplays(),
                batter, runners: scorer_runners, first_touch, first_handling: out.first_handling,
                secured, margin, throws: out.scorer_throws.clone(), carries: out.scorer_carries.clone(), touches, batter_eta: if first_touch.is_none() { out.batter_first_eta } else { None },
                bunt: rec.bunt.map(|b| b.kind),
            });
            if record {
                // Every other tick, and always the last one (after any run past a bag) and
                // each tick a glove took the ball (where the glove met it: a man stretched out
                // from a bag takes it 2 m from his chest, and the client reads that point).
                // Keep the exact contact on a deflection or pocket entry.
                let impact = out
                    .first_base_motion
                    .as_ref()
                    .and_then(|track| track.race?.hit)
                    .map(|hit| hit.t);
                // The same for an outfielder's glove: where the ball met it
                // and where it had control.
                let gloves: Vec<f64> = out
                    .outfield_fly
                    .iter()
                    .flat_map(|track| &track.men)
                    .flat_map(|man| [man.evidence.hit.map(|hit| hit.t), man.evidence.control])
                    .flatten()
                    .collect();
                let n = out.ball_track.len();
                for (i, (t, p)) in out.ball_track.iter().enumerate() {
                    if i % 2 == 0
                        || i + 1 == n
                        || impact == Some(*t)
                        || gloves.contains(t)
                        || out.secured.iter().any(|s| s.0 == *t)
                    {
                        viz.batted.push([*t, p.x, p.y, p.z]);
                    }
                }
                viz.beyond = out.beyond.clone();
                viz.actors = out.actors.clone();
                viz.first_base_call = out.first_base_call;
                viz.home_decisions = out.home_decisions.clone();
                viz.first_sign = out.first_coach.sign;
                viz.pivot_slide = out.pivot_slide;
                viz.secured = out.secured.clone();
                viz.released = out.released.clone();
                viz.hurry = out.hurry.clone();
                viz.dives = out.dives.clone();
                viz.runner_dives = out.runner_dives.clone();
                viz.bare_hands = out.bare_hands.clone();
                viz.jump_throws = out.jump_throws.clone();
                viz.throw_kinds = out.throw_kinds.clone();
                viz.runner_slides = out.runner_slides.clone();
            }
            // Balls out of play, by what they were (lab diagnostic).
            for f in &out.facts {
                if let Input::BallTouched { t, what: bb_rules::Touch::OutOfPlay { .. } } = *f {
                    let tally = &mut self.res.out_of_play;
                    if out.released.iter().any(|&(tr, _)| tr <= t) {
                        tally.thrown += 1;
                    } else if out.events.iter().any(|e| matches!(e, Event::PlateAppearanceEnded { result: PaResult::HomeRun, .. })) {
                        tally.home_run += 1;
                    } else if out.events.iter().any(|e| matches!(e, Event::FairFoulDecided { fair: false })) {
                        tally.foul += 1;
                    } else {
                        tally.fair_bounced += 1;
                    }
                }
            }
            calls.extend(out.calls.iter().copied());
            self.pending_rules.extend(out.events.iter().cloned());
            self.log.extend(out.events);
            facts.extend(out.facts);
            first_base_motion = out.first_base_motion;
            outfield_fly = out.outfield_fly;
            batted = Some(out.path);
        }
        if record && viz.batted.is_empty() && loose.is_some() {
            let catcher = ((1 - side as u16) << 8) | 0x82;
            viz.catcher_has(loose.as_ref(), t_plate, bb_math::Vec3::ZERO, catcher);
        }
        if let Some(l) = loose.filter(|_| record) {
            // With a man on third the pitcher runs in to cover home plate, in front of it if no
            // throw comes to him there.
            let pitcher = ((1 - side as u16) << 8) | 0x81;
            if bases_before[2].is_some() && !viz.actors.iter().any(|a| a.0 == pitcher) {
                let man = weather.fielder(self.fattrs[1 - side][0]);
                let go = l.t_loose + crate::play::IF_REACTION_S;
                let spot = viz.standing[0].1;
                viz.actors.push((
                    pitcher,
                    crate::loose_pitch::pitcher_comes_in(spot, &man, go),
                ));
            }
            let mut track = l.track.clone();
            // He goes back to home plate with it for his own tag.
            if let Some(c) = viz
                .contests
                .iter()
                .find(|c| c.base == 4 && c.thrower == 0 && c.t_tag.is_finite())
            {
                let t = c.t_tag.min(c.t_touch.max(l.t_got + 0.1));
                track.push((l.t_got + 0.15, l.at));
                track.push((t.max(l.t_got + 0.2), l.at * (0.5 / l.at.norm().max(0.5))));
            }
            viz.actors.push((((1 - side as u16) << 8) | 0x82, track));
            viz.loose = Some(l);
        }
        if record && batted.is_none() {
            // Even a dead pitch or an uncontested advance has the same initial break.
            for run in plan.covers.into_iter().chain(charge).flatten() {
                let id = crate::running::fid(1 - side, run.index);
                if viz.actors.iter().any(|a| a.0 == id) { continue; }
                let spot = viz.standing[run.index].1;
                let attrs = weather.fielder(self.fattrs[1 - side][run.index]);
                let end = t_contact.unwrap_or(t_plate) + attrs.reaction;
                if run.go < end {
                    viz.actors.push((id, run.motion(spot, attrs, end).0));
                }
            }
            // No live play: each runner shuffled as on every pitch, saw the pitch go by
            // untouched (or the ball dead) and stops; he walks back to his lead unless the
            // call awards him a base (agent-models §6.1, "After the pitch").
            let t_seen = t_contact.unwrap_or(t_plate) + shuffle.take_react_s;
            for (i, r) in bases_before.iter().enumerate() {
                let Some(id) = *r else { continue };
                let base = i as u8 + 1;
                let awarded = self.pending_rules.iter().any(|e| matches!(e, Event::RunnerAdvanced { runner, cause: bb_rules::AdvanceCause::Walk | bb_rules::AdvanceCause::HitByPitch, .. } if *runner == id));
                let on = onward.iter().find(|o| o.runner == id);
                if let Some(c) = viz.contests.iter().find(|r| r.runner == id) {
                    let mut track = crate::steal::slide_track(
                        c,
                        primary(base),
                        &shuffle_of(base),
                        self.runner_speed.speed(id),
                        runner_tau(id),
                        // One who sees the ball get away is up and gone.
                        on.map_or_else(|| crate::live::past_base::head_first_past_m(seed, play, id), |_| 0.0),
                    );
                    if let Some(on) = on {
                        on.extend(&mut track);
                    }
                    viz.actors.push((id, track));
                    continue;
                }
                // An uncaught third strike can force him ahead when the batter reaches
                // first. The rules settle that touch without a separate steal contest.
                // Show the advance instead of walking him back to his old lead.
                if on.is_none()
                    && viz.contests.iter().any(|c| c.uncaught_third)
                    && self.pending_rules.iter().any(|e| {
                        matches!(
                            e,
                            Event::RunnerAdvanced {
                                runner,
                                from,
                                to,
                                cause: bb_rules::AdvanceCause::WildPitch
                                    | bb_rules::AdvanceCause::PassedBall
                                    | bb_rules::AdvanceCause::OnPlay,
                            } if *runner == id && *from == base && *to == base + 1
                        )
                    })
                {
                    let mut sh = shuffle_of(base);
                    if going[base as usize] != OnThePitch::Go {
                        sh.steal_go_s = t_seen;
                    }
                    let speed = self.runner_speed.speed(id);
                    let tau = runner_tau(id);
                    let advance = crate::running::Contest {
                        runner: id,
                        base: base + 1,
                        t_touch: crate::steal::touch_time(
                            base,
                            primary(base),
                            &sh,
                            speed,
                            tau,
                            false,
                        ),
                        t_tag: f64::INFINITY,
                        ..Default::default()
                    };
                    let track =
                        crate::steal::slide_track(&advance, primary(base), &sh, speed, tau, 0.0);
                    viz.actors.push((id, track));
                    continue;
                }
                let mut track = crate::live::take_track(
                    base,
                    primary(base),
                    &shuffle_of(base),
                    going[base as usize],
                    self.runner_speed.speed(id),
                    runner_tau(id),
                    t_seen,
                    !awarded,
                    &self.field,
                );
                if let Some(on) = on {
                    on.extend(&mut track);
                }
                viz.actors.push((id, track));
            }
        }
        if matches!(st.play, bb_rules::PlayState::Live(_)) {
            // The play did not settle from its facts: a liveness failure, reported to the rules
            // engine as a timeout rather than repaired here (rules-spec §1.1, §5.8).
            if std::env::var("BB_DEBUG").is_ok() && self.res.warnings.iter().filter(|w| **w == "unsettled_play").count() < 2 {
                eprintln!("--- unsettled play {play}: facts");
                for f in &facts {
                    eprintln!("  {f:?}");
                }
                eprintln!("  state: {:?}", st.play);
            }
            self.res.warnings.push("unsettled_play");
            let t_end = facts.iter().filter_map(fact_t).fold(0.0, f64::max) + 1.0;
            let ev = step(st, &Input::PlayTimeout { t: t_end });
            self.log.extend(ev.iter().cloned());
            self.pending_rules.extend(ev);
        }
        let pitcher = ((1 - side as u16) << 8) | 0x81;
        let log_index = play as usize + self.res.pickoffs.len() + self.walks.len();
        crate::eventlog::write_action(
            &mut self.writer,
            log_index as u32,
            play,
            pitcher,
            Some(&rec),
            &self.pending_rules,
            scorer_evidence.as_ref(),
            &viz.contests,
        );
        let scorer_ruling = if self
            .pending_rules
            .iter()
            .any(|e| matches!(e, Event::PlateAppearanceEnded { .. }))
        {
            self.writer.latest_play().and_then(|p| {
                bb_stats::scorer::score_play(
                    p,
                    outs_before,
                    bb_stats::scorer::DEFAULT_CHOICE_MARGIN_S,
                )
            })
        } else {
            None
        };
        let credits = scorer_evidence.as_ref().filter(|_| record).and_then(|e| {
            let play = self.writer.latest_play()?;
            Some(crate::credits::PlayCredits::read(play, &e.credits))
        });
        if record {
            let who = if side == 0 { "Away" } else { "Home" };
            let name = self
                .rosters
                .player(batter)
                .map(|p| format!(" {} {}", p.position_code(), p.family))
                .unwrap_or_default();
            let mut lbl = format!(
                "{} {}{} {} #{}{}: {} {:.0} mph",
                play,
                if st.half == bb_rules::Half::Top {
                    "T"
                } else {
                    "B"
                },
                st.inning,
                who,
                slot + 1,
                name,
                rec.ty.code(),
                bb_math::units::mps_to_mph(rec.release.v.norm())
            );
            if let Some((ev_, la, spray)) = rec.batted {
                lbl += &format!(
                    " -> EV {:.0} mph, LA {:.0}°, spray {:.0}°",
                    bb_math::units::mps_to_mph(ev_),
                    la.to_degrees(),
                    spray.to_degrees()
                );
            } else {
                lbl += &format!(" -> {:?}", rec.call);
            }
            if self.pending_rules.iter().any(|e| {
                matches!(
                    e,
                    Event::PlateAppearanceEnded {
                        result: PaResult::BattedBall,
                        ..
                    }
                )
            }) {
                let call = crate::describe::describe_scored(
                    rec.call,
                    rec.batted.map(|b| b.1.to_degrees()),
                    &self.pending_rules,
                    &facts,
                    None,
                    scorer_ruling,
                );
                lbl += &format!(" | PA: {call}");
            } else {
                for e in &self.pending_rules {
                    match e {
                        Event::PlateAppearanceEnded { result, .. } => {
                            lbl += &format!(" | PA: {result:?}")
                        }
                        Event::RunScored { .. } => lbl += " | run scores",
                        Event::RunnerOut { kind, .. } => lbl += &format!(" | out ({kind:?})"),
                        _ => {}
                    }
                }
            }
            viz.label = lbl;
            self.res.viz.push(viz.clone());
        }
        let rules_events = std::mem::take(&mut self.pending_rules);
        self.pitcher_worked(1 - side, rec.release.v.norm(), &rules_events);
        if let Some((ev_, la, spray)) = rec.batted {
            if let Some(Event::PlateAppearanceEnded {
                batter,
                result: PaResult::BattedBall,
            }) = rules_events
                .iter()
                .find(|e| matches!(e, Event::PlateAppearanceEnded { .. }))
            {
                let outcome = scorer_ruling
                    .expect("a completed PA has a scorer ruling")
                    .outcome;
                self.res
                    .record_bip((ev_, la, spray), *batter, &rules_events, &facts, outcome);
            }
        }
        self.play += 1;
        self.sign_used(side);
        self.expire_tactics(true);
        Some(crate::running::Action::Pitch(PitchStep {
            first_base_motion,
            outfield_fly,
            play,
            log_index,
            outs_before: outs_before as u8,
            batter,
            record: rec,
            pitch_flight,
            batted,
            rules_events,
            scorer_ruling,
            credits,
            facts,
            calls,
            viz,
        }))
    }

    /// Game-time conditions, with mean wind before individual gusts.
    pub fn weather(&self) -> Conditions {
        self.res.weather
    }

    pub fn park_index(&self) -> u16 {
        self.park_index
    }

    /// The park this game is played in: the one the physics resolves every batted ball and
    /// throw against (read-only; for clients that draw it, park-visuals §2).
    pub fn field(&self) -> &Field {
        &self.field
    }

    /// What each runner will do if the pitcher commits on this look.
    /// A throw over can change the plan before the next pitch.
    pub fn pitch_moves(&self) -> [bb_agents::running::OnThePitch; 4] {
        self.plan().going
    }

    /// The event log through the first `plays` pitches (all so far if fewer), closed with a
    /// footer, without ending the game. A reader (`bb_stats::box_score`) takes it like a
    /// finished log; the game's own log and digest chain are untouched. The footer's score is
    /// the score now, which is only the score at `plays` when that is all of them.
    /// At the final pitch count, include any throws that ended the game before
    /// another pitch could be delivered.
    pub fn log_through(&self, plays: u32) -> Vec<u8> {
        self.pitch_snapshot(plays, self.st.status == Status::Final && plays == self.play)
    }

    /// Include throws over before this delivery, but never the pitch itself.
    pub fn log_before_pitch(&self, pitch: u32) -> Vec<u8> {
        self.pitch_snapshot(pitch, true)
    }

    fn pitch_snapshot(&self, plays: u32, include_trailing_throws: bool) -> Vec<u8> {
        let s = self.st.score();
        let throws = self.res.pickoffs.iter()
            .filter(|p| p.before_pitch < plays || (include_trailing_throws && p.before_pitch == plays))
            .count();
        let walks = self
            .walks
            .iter()
            .filter(|&&p| p < plays || (include_trailing_throws && p == plays))
            .count();
        self.writer.snapshot(
            plays as usize + throws + walks,
            s[0].min(255) as u8,
            s[1].min(255) as u8,
        )
    }

    /// The digest of the game's log so far (data-formats §4.4). Two games with the same one have
    /// played the same pitches.
    pub fn digest(&self) -> [u8; 32] {
        self.writer.digest()
    }

    /// Close the log and tally the result from the rules events (PLAN §4.3).
    pub fn finish(self) -> GameResult {
        let mut res = self.res;
        for e in &self.log {
            match e {
                Event::PlateAppearanceEnded { result, .. } => {
                    res.pa += 1;
                    match result {
                        PaResult::Strikeout => res.k += 1,
                        PaResult::Walk | PaResult::IntentionalWalk => res.bb += 1,
                        PaResult::HitByPitch => res.hbp += 1,
                        PaResult::HomeRun => res.hr += 1,
                        PaResult::BattedBall => res.bip += 1,
                    }
                }
                Event::GameEnded { walk_off, .. } => res.walk_off = *walk_off,
                Event::PitchResult {
                    call: bb_rules::PitchCall::Foul | bb_rules::PitchCall::FoulBunt,
                    ..
                } => res.fouls += 1,
                Event::RulesWarning { code } => res.warnings.push(code),
                _ => {}
            }
        }
        res.foul_outs = self.log.windows(2).filter(|w| matches!(w[0], Event::Catch { .. }) && matches!(w[1], Event::FairFoulDecided { fair: false })).count() as u32;
        res.linescore = self.st.runs_by_inning.clone();
        res.runs = self.st.score();
        let (bytes, digest) = self.writer.finish(res.runs[0].min(255) as u8, res.runs[1].min(255) as u8);
        res.log = bytes;
        res.digest = digest;
        res.innings = self.st.inning;
        res.events = self.log;
        res.pitchers = self.staffs.map(|s| s.work);
        res
    }
}

/// Operational budget: a game still going after this many innings stops and is reported
/// incomplete (the rules engine itself warns at inning 30 and would continue).
pub const MAX_INNINGS: u8 = 99;

fn fact_t(f: &Input) -> Option<f64> {
    match *f {
        Input::PitchDelivered { t }
        | Input::PitchCrossed { t, .. }
        | Input::SwingMeasured { t, .. }
        | Input::PitchGotAway { t, .. }
        | Input::BuntOffered { t }
        | Input::BatContact { t }
        | Input::InfieldFlyJudged { t }
        | Input::BallTouched { t, .. }
        | Input::BallPassedBase { t, .. }
        | Input::BallSettled { t, .. }
        | Input::PlayTimeout { t }
        | Input::GloveSecured { t, .. }
        | Input::BallReleasedFromGlove { t, .. }
        | Input::BaseTouched { t, .. }
        | Input::BaseLeft { t, .. }
        | Input::TagContact { t, .. }
        | Input::PlayEndCheck { t } => Some(t),
        Input::StartGame => None,
    }
}

/// Simulate one game with average players on both sides.
pub fn simulate_game(seed: u64) -> GameResult {
    simulate_game_with(seed, false)
}

/// [`simulate_game`], optionally recording paths for visualization (recording never changes
/// the simulation: data-formats §5.5).
pub fn simulate_game_with(seed: u64, record: bool) -> GameResult {
    let mut g = Game::new(seed, record);
    while g.step_pitch().is_some() {}
    g.finish()
}

/// [`simulate_game`] with these fielders on both sides.
pub fn simulate_game_fielders(seed: u64, fattrs: [FielderAttrs; 9]) -> GameResult {
    let mut g = Game::new(seed, false).with_fielders(fattrs);
    while g.step_pitch().is_some() {}
    g.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bb_rules::OutKind;

    #[test]
    fn reference_throw_uses_physical_travel_time() {
        let env = bb_physics::FlightEnv::default_env();
        let field = Field::default();
        let first = crate::play::base_pos(1);
        let short = bb_math::Vec3::new(first.x, first.y + 20.0, 1.8);
        let t = reference_throw_time(&env, &field, short, first, 36.0);
        // A 36 m/s throw needs at least 0.56 s in vacuum for 20 m; drag and
        // ordinary launch angles keep it well below 1.2 s at this distance.
        assert!((0.55..1.2).contains(&t), "flight time {t}");
    }

    const BATTER: u16 = 2;
    const R3: u16 = 5;
    const SHORTSTOP: u16 = 0x0186;
    const CENTER: u16 = 0x0188;
    // Agent-models §3.4: no swing starts before the batter has decided on it. Seed 11 has a
    // swing (play 227) whose plan and execution noise put its start 7 ms before the commit;
    // it now starts at the commit.
    #[test]
    fn no_swing_starts_before_the_batter_decides() {
        let mut swings = 0;
        // Seed 11 first (the case above), then seed 12, so the count of swings checked does not
        // hang on one game's swing rate.
        for seed in [11, 12] {
            let mut g = Game::new(seed, false);
            while let Some(step) = g.step_pitch() {
                if let Some(s) = &step.record.swing {
                    swings += 1;
                    assert!(s.t_start() >= step.record.t_decide, "seed {seed} play {}: swing starts at {:.4}, decision at {:.4}", step.play, s.t_start(), step.record.t_decide);
                }
            }
        }
        assert!(swings > 150, "{swings} swings");
    }

    fn touch(t: f64, agent: u16, base: u8) -> Input {
        Input::BaseTouched { t, agent, base, holding_ball: false }
    }
    fn fielded(t: f64, fielder: u16) -> Input {
        Input::GloveSecured { t, fielder, x: 0.0, y: 40.0 }
    }
    fn out(runner: u16, base: u8, kind: OutKind) -> Event {
        Event::RunnerOut { runner, base, kind }
    }

    #[test]
    fn lab_counts_first_even_after_a_force_and_a_tag_stretching() {
        let mut result = GameResult::default();
        let events = [out(1, 2, OutKind::Force), out(BATTER, 2, OutKind::Tag)];
        let facts = [touch(4.1, BATTER, 1)];
        result.record_bip(
            (35.0, 0.0, 0.0),
            BATTER,
            &events,
            &facts,
            bb_stats::scorer::Outcome::Out,
        );
        assert_eq!(result.reached_bip, 1);
        let detail = result.bip_detail[0];
        assert!(detail.reached_first && !detail.batter_safe && !detail.hit && !detail.fc);
    }

    /// Keep the historical comparison in bb_stats/examples/scorer_audit reproducible.
    /// The official scorer tests exercise the cases this estimate cannot distinguish.
    #[test]
    fn legacy_hit_estimate_for_the_scorer_audit() {
        // Clean single to center.
        assert_eq!(classify_bip(BATTER, &[], &[touch(4.3, BATTER, 1), fielded(4.6, CENTER)]), (true, true));
        // Single to center, batter thrown out stretching to second: a hit, out on the bases
        // (day review #4, seed 0 play 37).
        assert_eq!(classify_bip(BATTER, &[out(BATTER, 2, OutKind::Tag)], &[touch(5.01, BATTER, 1), fielded(5.04, CENTER)]), (true, true));
        // Single to right, runner thrown out at home, before or after the batter reaches
        // first: a hit either way (day review #4, seed 2 play 209).
        assert_eq!(classify_bip(BATTER, &[out(R3, 4, OutKind::Tag)], &[touch(5.05, BATTER, 1), fielded(5.58, CENTER)]), (true, true));
        assert_eq!(classify_bip(BATTER, &[out(R3, 4, OutKind::Tag)], &[fielded(3.0, CENTER), touch(5.05, BATTER, 1)]), (true, true));
        // Grounder to short, runner forced at second, batter beats the relay: fielder's choice.
        assert_eq!(classify_bip(BATTER, &[out(R3, 2, OutKind::Force)], &[fielded(1.2, SHORTSTOP), touch(4.4, BATTER, 1)]), (true, false));
        // Single to center but the runner from first is forced at second: no hit (9.05(b)(1)).
        assert_eq!(classify_bip(BATTER, &[out(R3, 2, OutKind::Force)], &[touch(4.4, BATTER, 1), fielded(4.5, CENTER)]), (true, false));
        // An infielder fields it and a runner is tagged out advancing, even after the batter
        // has reached first: fielder's choice (9.05(b)(3); day-fixes review #4, seed 6 play 112).
        assert_eq!(classify_bip(BATTER, &[out(R3, 3, OutKind::Tag)], &[fielded(0.96, SHORTSTOP), touch(5.01, BATTER, 1)]), (true, false));
        // Ground out at first; fly out (even if the batter crossed first before the catch);
        // batter tagged on the line.
        assert_eq!(classify_bip(BATTER, &[out(BATTER, 1, OutKind::Force)], &[fielded(1.2, SHORTSTOP)]), (false, false));
        assert_eq!(classify_bip(BATTER, &[out(BATTER, 0, OutKind::FlyOut)], &[touch(4.4, BATTER, 1), fielded(5.0, CENTER)]), (false, false));
        assert_eq!(classify_bip(BATTER, &[out(BATTER, 1, OutKind::Tag)], &[fielded(1.2, SHORTSTOP)]), (false, false));
        // Out for passing a preceding runner after touching first: not a hit (5.09(b)(9), 9.05(a)(1)).
        assert_eq!(classify_bip(BATTER, &[Event::RunnerPassed { runner: BATTER, passed: R3 }, out(BATTER, 2, OutKind::Tag)], &[touch(4.4, BATTER, 1), fielded(5.0, CENTER)]), (false, false));
        // Third out made on another runner before the batter got to first: he did not reach
        // (day-fixes review #4, seed 0 play 7).
        assert_eq!(classify_bip(BATTER, &[out(R3, 2, OutKind::Force)], &[fielded(1.2, SHORTSTOP)]), (false, false));
    }
}
