//! Rules state, inputs (facts), and events (rules-spec §2–§3).

/// Agent ids follow data-formats §2.1: `side << 8 | slot`.
pub type AgentId = u16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Half {
    Top,
    Bottom,
}

impl Half {
    /// Index of the batting team: 0 away (top), 1 home (bottom).
    pub fn batting(self) -> usize {
        match self {
            Half::Top => 0,
            Half::Bottom => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pregame,
    InProgress,
    Final,
}

/// Bases are numbered 1–3; 4 is home (scored).
pub type Base = u8;

/// A runner during a live play (rules-spec §5.1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunnerState {
    pub runner: AgentId,
    /// Base occupied at the time of the pitch (0 = the batter).
    pub start_base: Base,
    /// Highest base reached so far (bases must be touched in order).
    pub last_base: Base,
    /// The base the runner most recently touched (moves backward on a retreat).
    pub at: Base,
    /// Base the runner is currently touching, if any.
    pub on_base: Option<Base>,
    /// Base the runner is forced to, while the force stands.
    pub forced_to: Option<Base>,
    /// Whether this runner was forced at the start of the play (batter: true). Kept even after
    /// `forced_to` changes so a third-out missed-base appeal at `start_base + 1` refuses runs
    /// per OBR 5.08(a).
    pub forced_at_start: bool,
    /// Bitmask of bases `1..=4` skipped in order and not yet corrected (`1 << base`; §5.6).
    pub missed_bases: u8,
    /// Must retouch `start_base` after the first touch of a caught fly.
    pub retouch_required: bool,
    /// Whether this runner was off `start_base` at an earlier in-flight deflection.
    pub early_leave: EarlyLeave,
    pub left_start_at: Option<f64>,
    pub retouched: bool,
    pub out: bool,
    pub scored_at: Option<f64>,
    /// The batter-runner's overrun of first base (rules-spec §5.5; OBR 5.09(b)(4)).
    pub overrun: Overrun,
    /// Latest `RunnerPosition` sample: (time, path progress in bases, rules-spec §5.5).
    pub sample: Option<(f64, f64)>,
    /// The sample before the latest one: with it a tag tells a runner going back from one
    /// going on (the base the out is made at, §4.3 event contract).
    pub sample_prev: Option<(f64, f64)>,
}

/// Retouch state captured at an in-flight fielder deflection before the ball is secured
/// (rules-spec §5.3, OBR 5.09(b)(5)). Only enforced if the fly is subsequently caught.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EarlyLeave {
    /// On his time-of-pitch base at the first touch (or no deflection yet).
    #[default]
    None,
    /// Off his time-of-pitch base at the first in-flight fielder touch, not yet retouched.
    OffAtFirstTouch,
    /// Retouched his time-of-pitch base after the first touch, before the catch.
    /// If he had already touched home (pending run), the catch cancels that run.
    RetouchedBeforeCatch,
}

/// The batter-runner's protection after overrunning or oversliding first base (rules-spec
/// §5.5, OBR 5.09(b)(4) exception).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Overrun {
    /// No overrun seen (yet).
    #[default]
    NotSeen,
    /// Past first base down the line after touching it, not yet back: not liable to a tag.
    Protected,
    /// Back on first, or made an attempt toward second: an ordinary runner from now on.
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FairFoul {
    Pending,
    Fair,
    Foul,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayState {
    Dead,
    /// A pitch is in flight / being judged.
    Pitch(PitchState),
    /// A batted ball is live.
    Live(LivePlay),
    /// A pitch not put in play, with runners who left their bases on it still running for the
    /// next one (a steal, or going with the pitch): the ball is live in the catcher's hands
    /// (rules-spec §8).
    Steal(StealPlay),
}

/// Runners stealing on a pitch that was not put in play (rules-spec §8): each is safe when he
/// touches the base ahead (`BaseTouched`), out when tagged off a base by a fielder holding the
/// ball (`TagContact`), and stays when he touches the base he left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StealPlay {
    /// The runner from each base (index = base − 1) still running.
    pub runners: [Option<AgentId>; 3],
    /// The pitch ended the plate appearance (a strikeout or walk); the next one starts when the steal
    /// is settled, unless the inning ends first.
    pub pa_over: bool,
    /// OBR 9.07(d,g): a failed double steal or an undefended advance.
    pub fielders_choice: bool,
    /// Uncaught third strike (OBR 5.05(a)(2)): the batter is alive running to first base.
    pub batter_runner: Option<AgentId>,
    /// Runners who touched home while an uncaught third strike was pending at first
    /// (OBR 5.08(a): no run counts if the batter-runner is retired for the third out at first).
    pub runs_pending: [Option<AgentId>; 3],
    /// The pitch got away from the catcher.
    pub loose: Option<Loose>,
    /// The runner from each base went only when it did: he advances on a wild pitch or a passed
    /// ball, not on a stolen base (OBR 9.07(a), 9.13).
    pub on_loose: [bool; 3],
}

impl StealPlay {
    /// The cause to write for an advance of the runner from base `i + 1`.
    pub fn cause(&self, i: usize) -> AdvanceCause {
        match self.loose {
            Some(Loose::WildPitch) if self.on_loose[i] => AdvanceCause::WildPitch,
            Some(Loose::PassedBall) if self.on_loose[i] => AdvanceCause::PassedBall,
            _ if self.fielders_choice => AdvanceCause::FieldersChoice,
            _ => AdvanceCause::Steal,
        }
    }

    /// The cause to write when the batter is safe at first on an uncaught third strike, and
    /// for the runners he forces: the pitch that got away put him there (OBR 9.13).
    pub fn batter_cause(&self) -> AdvanceCause {
        match self.loose {
            Some(Loose::WildPitch) => AdvanceCause::WildPitch,
            Some(Loose::PassedBall) => AdvanceCause::PassedBall,
            None => AdvanceCause::OnPlay,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PitchState {
    pub in_zone: Option<bool>,
    pub bounced: bool,
    pub swung: Option<bool>,
    pub contact: bool,
    /// He offered to bunt it (`BuntOffered`).
    pub bunt: bool,
    /// The pitch touched the batter; judged once the swing measurement is in (§4.4).
    pub hit_body: bool,
    /// The runner on each base (index = base − 1) left it for the next one with the pitch
    /// (`BaseLeft` while the pitch is being judged; rules-spec §8).
    pub left: [bool; 3],
    /// The pitch got away from the catcher (`PitchGotAway`), and by whose fault.
    pub loose: Option<Loose>,
    /// The runner on each base left it only after that.
    pub on_loose: [bool; 3],
}

/// Who is charged with a pitch that got away and let a runner advance (OBR 9.13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loose {
    WildPitch,
    PassedBall,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LivePlay {
    /// The ball was bunted.
    pub bunt: bool,
    pub fair: FairFoul,
    /// The ball has touched the ground or an object (so no catch is possible).
    pub grounded: bool,
    /// First fielder touch time of a fly that was then caught (retouch reference).
    pub first_touch: Option<f64>,
    /// A fly a fielder touched in flight and did not hold: whether it was on or over fair
    /// ground at that touch. It is fair or foul by that, wherever it goes next (OBR "Fair
    /// Ball", "Foul Ball"); a foul one can still be caught while it stays in the air.
    pub touched_fair: Option<bool>,
    /// Whether that touch was less than 250 ft from home plate (OBR 5.05(a)(9): a fair fly so
    /// deflected out of the field in fair territory is two bases, not a home run).
    pub touched_short: bool,
    pub caught: bool,
    /// When an umpire called an infield fly on this ball (rules-spec §5.9): the batter is out
    /// as soon as it is fair, caught or not.
    pub infield_fly: Option<f64>,
    pub runners: Vec<RunnerState>,
    /// Outs recorded on this play: (time, runner, kind).
    pub outs: Vec<(f64, AgentId, OutKind)>,
    pub runs_pending: Vec<(f64, AgentId)>,
    /// Latest fact time seen in this play (facts must not go backward).
    pub last_t: f64,
    /// Passes made while the batted ball was in doubt, in fact order (rules-spec §5.5). The
    /// passer is already off the play (`out`); the out is recorded, at the pass's own time, once
    /// the ball is fair or caught, and dropped with the play on an uncaught foul.
    pub pending_passes: Vec<PendingPass>,
    /// A `RunnerPosition` sample has arrived in this play: the orchestrator is sampling, so
    /// positions can be waited for (rules-spec §5.5 overrun of first).
    pub sampled: bool,
    /// Throws made so far in this play.
    pub throws: u8,
    /// A fielder with the ball tried for an out and the runner was safe: a tag that found him on
    /// his base, or a touch of the base he was forced to after he got there. A play too, so the
    /// throw after it is not the first play (rules-spec §7.2).
    pub tried: bool,
    /// The ball is a thrown ball: released by a throw and not secured since (rules-spec §7.2).
    pub throw: Option<ThrowAward>,
    /// Active dead-ball award awaiting runner trot completion (`PlayEndCheck`) when
    /// `RulesOptions::defer_award_settlement` is set (rules-spec §5.5, §7.2).
    pub award: Option<AwardPlay>,
}

/// Fixed award destinations for surviving runners during a dead-ball trot (rules-spec §7.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AwardPlay {
    pub kind: AwardKind,
    /// Ordered award plan (lead runner first), computed when the ball became dead.
    pub targets: Vec<AwardTarget>,
}

/// Which dead-ball award is open during a runner trot (rules-spec §7.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwardKind {
    HomeRun,
    GroundRuleDouble,
    ThrowOutOfPlay,
    CatchCarriedOut,
}

impl AwardKind {
    pub(crate) fn pa_result(self) -> PaResult {
        match self {
            AwardKind::HomeRun => PaResult::HomeRun,
            AwardKind::GroundRuleDouble
            | AwardKind::ThrowOutOfPlay
            | AwardKind::CatchCarriedOut => PaResult::BattedBall,
        }
    }
}

/// One runner's fixed base award computed when the ball became dead (rules-spec §7.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AwardTarget {
    pub runner: AgentId,
    pub from_start: Base,
    /// Awarded base (1–4; 4 = home).
    pub to: Base,
    pub cause: AdvanceCause,
    /// Emit `RunnerAdvanced` only when `to != from_start` (used by throw/carried-catch awards).
    pub skip_same_base: bool,
}

/// What a thrown ball out of play would award, fixed at the throw's release (rules-spec §7.2).
#[derive(Clone, Debug, PartialEq)]
pub struct ThrowAward {
    pub t: f64,
    /// Two bases from the time of the pitch (an infielder's first play), else of the throw.
    pub from_pitch: bool,
    /// Each runner's base to count two from (4: he had already touched home).
    pub from: Vec<(AgentId, Base)>,
}

/// A pass made while the batted ball was in doubt (rules-spec §5.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingPass {
    pub t: f64,
    pub runner: AgentId,
    pub passed: AgentId,
    /// The base the passer was heading for (the out's `base`).
    pub base: Base,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutKind {
    Strikeout,
    FlyOut,
    /// The batter, on an infield fly nobody caught (rules-spec §5.9; OBR 5.09(a)(5)). One that is
    /// caught is an ordinary `FlyOut`.
    InfieldFly,
    Force,
    Tag,
    Appeal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PitchCall {
    Ball,
    CalledStrike,
    SwingingStrike,
    Foul,
    /// A bunt that went foul: a strike at any count (OBR 5.09(a)(4)).
    FoulBunt,
    /// A bunt offer that missed the ball.
    MissedBunt,
    InPlay,
    HitByPitch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaResult {
    Walk,
    /// First base awarded on the manager's signal, with no pitches (OBR 5.05(b)(1)).
    IntentionalWalk,
    HitByPitch,
    Strikeout,
    /// The batter reached or was retired on a batted ball; the scorer classifies it later.
    BattedBall,
    HomeRun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdvanceCause {
    Walk,
    HitByPitch,
    Award,
    OnPlay,
    /// A stolen base: he reached the next base on a pitch not put in play (rules-spec §8).
    Steal,
    FieldersChoice,
    Error,
    /// He went on a pitch that got away from the catcher (OBR 9.13).
    WildPitch,
    PassedBall,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A return to the original bag, never an attempt at the next one.
    Pickoff { runner: AgentId, base: Base, out: bool },
    GameStarted,
    HalfInningStarted { inning: u8, half: Half },
    PlateAppearanceStarted { batter: AgentId },
    PitchResult { call: PitchCall, balls: u8, strikes: u8 },
    FairFoulDecided { fair: bool },
    /// An umpire called an infield fly at `t` (rules-spec §5.9). It counts only if the ball is
    /// fair.
    InfieldFly {
        t: f64,
    },
    Catch { fielder: AgentId },
    RunnerAdvanced { runner: AgentId, from: Base, to: Base, cause: AdvanceCause },
    RunnerOut { runner: AgentId, base: Base, kind: OutKind },
    RunScored { runner: AgentId },
    PlateAppearanceEnded { batter: AgentId, result: PaResult },
    HalfInningEnded { runs: u8, left_on_base: u8 },
    GameEnded { away: u16, home: u16, innings: u8, walk_off: bool },
    /// `runner` passed the preceding runner `passed` and is out (OBR 5.09(b)(9)); the
    /// `RunnerOut` that follows carries `OutKind::Tag`, the same time play for run counting
    /// (rules-spec §5.5, §6.4).
    RunnerPassed { runner: AgentId, passed: AgentId },
    /// The ball left the playing field and is dead; the awards it brings follow (rules-spec
    /// §5.8, §7.2).
    BallDead { reason: DeadBall },
    RulesWarning { code: &'static str },
    /// A substitution (rules-spec §9, data-formats §4.3 `Substitution`): `in_player` takes
    /// batting slot `slot` (1–9; 0 none) and position `position` (1–9, 10 DH, 11 PH, 12 PR) for
    /// `side`, and the ids of that slot and position are his from now on (`crate::subs`).
    Substitution { side: u8, out_player: u32, in_player: u32, position: u8, slot: u8, pitching_change: bool },
}

/// Why the ball became dead (rules-spec §5.8; data-formats §4.3 `BallDead`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadBall {
    HomeRun,
    GroundRuleDouble,
    /// Out of play otherwise: a foul ball, or a throw.
    OutOfPlay,
}

/// How a fielder let go of the ball (rules-spec §2 `BallReleasedFromGlove`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseKind {
    Throw,
    Drop,
    Knocked,
}

/// Where a ball touched (rules-spec §2 `BallTouched`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    /// Ground at (x, y), m.
    Ground { x: f64, y: f64 },
    /// Out of the playing field: over the fence in flight (`in_flight`) or after bouncing.
    /// `x`, `y`, `z` where it crossed the boundary (m); `z` is for presentation (the rules
    /// judge fair or foul from `x`, `y`).
    OutOfPlay { x: f64, y: f64, z: f64, in_flight: bool },
    /// The batter's body (pitch only, before bat contact).
    Batter,
    FoulPole,
    /// The outfield wall below its top (a catch is no longer possible, rules-spec §5.3).
    Wall { x: f64, y: f64 },
    /// A fielder's glove or body with the ball at (x, y), m: a pending ball is fair or foul by
    /// this place (rules-spec §5.2). `on_ground`: the ball was on the ground at the touch
    /// (judged by its point of contact; in the air, by any part of it, between hops too).
    Fielder { x: f64, y: f64, on_ground: bool },
}

/// Rules inputs: facts from the world and harness pseudo-facts (rules-spec §2).
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    StartGame,
    PitchDelivered { t: f64 },
    PitchCrossed { t: f64, in_zone: bool, bounced: bool },
    /// End of swing: whether it counts as a swing (rules-spec §4.5 yaw judgment, or contact).
    SwingMeasured { t: f64, swung: bool },
    /// The batter holds the bat in the way of the pitch to bunt it (rules-spec §4.4). It comes
    /// before `BatContact` or `SwingMeasured`; a bat pulled back in time is no bunt.
    BuntOffered {
        t: f64,
    },
    BatContact {
        t: f64,
    },
    /// An umpire judges that an infielder can catch this fly with ordinary effort (rules-spec
    /// §5.9). Ignored unless the bases and the outs make it an infield fly.
    InfieldFlyJudged {
        t: f64,
    },
    BallTouched { t: f64, what: Touch },
    /// The ball passed 1B or 3B on or near the ground, on the fair or foul side.
    BallPassedBase { t: f64, fair: bool },
    BallSettled { t: f64, x: f64, y: f64 },
    /// The orchestrator could not settle the play in time (rules-spec §5.8 item 4).
    PlayTimeout { t: f64 },
    /// A fielder secured the ball at (x, y) (rules-spec §5.3).
    GloveSecured { t: f64, fielder: AgentId, x: f64, y: f64 },
    /// A fielder let go of the ball; `infielder`: he plays P, C, 1B, 2B, 3B or SS (rules-spec
    /// §2, §7.2: the thrown-ball award).
    BallReleasedFromGlove { t: f64, fielder: AgentId, kind: ReleaseKind, infielder: bool },
    BaseTouched { t: f64, agent: AgentId, base: Base, holding_ball: bool },
    BaseLeft { t: f64, agent: AgentId, base: Base },
    /// The pitch got away from the catcher. It comes before `SwingMeasured`, and before the
    /// `BaseLeft` of each runner who goes on it.
    PitchGotAway {
        t: f64,
        kind: Loose,
    },
    TagContact {
        t: f64,
        fielder: AgentId,
        runner: AgentId,
        holding_ball: bool,
    },
    /// Harness/orchestrator pseudo-fact: the play has settled (rules-spec §5.8 item 3).
    PlayEndCheck { t: f64 },
}

/// A sampled runner position (rules-spec §2 `RunnerPosition`, about 30 Hz while a play is
/// live): the runner's ground point in the sim frame, m. It is a stream rather than a
/// discrete fact, so it is its own type; `step` takes it like any `Input`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunnerPosition {
    pub t: f64,
    pub runner: AgentId,
    pub x: f64,
    pub y: f64,
}

/// Anything `step` accepts: a discrete fact or command (`Input`) or a position sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fact<'a> {
    Input(&'a Input),
    Position(&'a RunnerPosition),
}

impl<'a> From<&'a Input> for Fact<'a> {
    fn from(i: &'a Input) -> Self {
        Fact::Input(i)
    }
}

impl<'a> From<&'a RunnerPosition> for Fact<'a> {
    fn from(p: &'a RunnerPosition) -> Self {
        Fact::Position(p)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RulesOptions {
    pub innings: u8,
    /// An overrunning batter-runner more than this far into fair territory (m, from the
    /// first-base line) has made an attempt toward second (rules-spec §5.5) [E].
    pub overrun_attempt_m: f64,
    /// A following runner whose path position exceeds a preceding runner's by more than this
    /// (m) has passed him (rules-spec §5.5) [E].
    pub pass_margin_m: f64,
    /// Keep the play open after a dead-ball award (`home_run`, `ground_rule_double`,
    /// `throw_out_of_play`, `catch_carried_out`) so sequential `BaseTouched`, `BaseLeft`, and
    /// `RunnerPosition` facts during the trot are judged for passing until `PlayEndCheck`
    /// settles the award (rules-spec §5.5, §7.2). Defaults to `false` so callers that stop at
    /// `BallTouched { OutOfPlay }` settle immediately.
    pub defer_award_settlement: bool,
}

impl Default for RulesOptions {
    fn default() -> Self {
        Self {
            innings: 9,
            overrun_attempt_m: 1.5,
            pass_margin_m: 0.5,
            defer_award_settlement: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RulesState {
    pub options: RulesOptions,
    pub status: Status,
    pub inning: u8,
    pub half: Half,
    /// Runs by inning for [away, home].
    pub runs_by_inning: [Vec<u8>; 2],
    pub outs: u8,
    pub balls: u8,
    pub strikes: u8,
    /// Runner on 1B, 2B, 3B.
    pub bases: [Option<AgentId>; 3],
    pub lineup: [[AgentId; 9]; 2],
    pub next_up: [usize; 2],
    pub batter: AgentId,
    pub play: PlayState,
    /// A winning run has scored in the bottom of the last inning or later; the game ends as
    /// soon as the current plate appearance is complete.
    pub walk_off: bool,
    /// Who is in each side's lineup, by player, for substitutions (rules-spec §9); `None` in a
    /// game that makes none (the scenario corpus).
    pub lineups: Option<Box<crate::subs::Lineups>>,
}

impl RulesState {
    pub fn new(lineup: [[AgentId; 9]; 2], options: RulesOptions) -> Self {
        Self {
            options,
            status: Status::Pregame,
            inning: 1,
            half: Half::Top,
            runs_by_inning: [Vec::new(), Vec::new()],
            outs: 0,
            balls: 0,
            strikes: 0,
            bases: [None; 3],
            lineup,
            next_up: [0, 0],
            batter: lineup[0][0],
            play: PlayState::Dead,
            walk_off: false,
            lineups: None,
        }
    }

    /// The default 9-v-9 fixture: away slots 1–9 are agents 0x0001–0x0009, home 0x0101–0x0109.
    pub fn default_fixture() -> Self {
        let a: [AgentId; 9] = core::array::from_fn(|i| (i + 1) as AgentId);
        let h: [AgentId; 9] = core::array::from_fn(|i| 0x0100 | (i + 1) as AgentId);
        Self::new([a, h], RulesOptions::default())
    }

    /// Innings at which the liveness warning fires (rules-spec §4.1); play continues.
    pub const LIVENESS_INNING: u8 = 30;

    pub fn score(&self) -> [u16; 2] {
        [0, 1].map(|s| self.runs_by_inning[s].iter().map(|&r| r as u16).sum())
    }
}
