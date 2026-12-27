//! The AI manager's common calls (agent-models §7; PLAN §10.4; M6, first version).
//!
//! Both sides are managed by these rules at every decision point (rules-spec §4.2). They are
//! deterministic and read only what a manager can see: the score, inning, outs and bases, his
//! pitcher's pitch count, runs allowed, batters faced and visible tiredness, the three-batter
//! obligation (D17), and his players' abilities and recent work (league-spec §3.3). The rules
//! engine checks every batch (`bb_rules::subs`). A person can take over a side
//! (`crate::orders`): his are the pitching changes and rules 5 and 6. The computer still makes
//! the calls of rules 1 and 4 for him.
//!
//! **In the field**
//! 1. Fill every place left open by a pinch hitter or runner before the side takes the
//!    field, pairing waiting players with open positions by best fit: a reliever into a
//!    pinch hitter's slot if the pitcher was batted for (no DH); otherwise the pinch
//!    player stays in at that position, except that a bench catcher catches.
//! 2. Pull the pitcher (normally between batters, always subject to D17) when:
//!    - **a starter** has thrown [`STARTER_PITCHES`] pitches, is past [`PULL_FATIGUE`], has
//!      allowed [`STARTER_RUNS`] runs, or has faced [`STARTER_BATTERS`] batters (three times
//!      through the order) once past [`TTO_PITCHES`] pitches;
//!    - **a reliever** has finished an inning (a long man or spare starter: [`LONG_PITCHES`] pitches or
//!      [`LONG_HALVES`] innings; a middle reliever goes a second inning before the eighth if
//!      the first took [`SHORT_INNING_PITCHES`] pitches or fewer), is past [`RELIEF_FATIGUE`], or has allowed [`RELIEF_RUNS`]
//!      runs in his outing.
//! 3. The new pitcher by role (bullpen roles from the standing orders): the **closer** to
//!    protect a lead of 1–3 in the ninth or later (or a tie at home); a **setup** man in the
//!    seventh and eighth with the side ahead by 0–3; the **long** man before the sixth;
//!    otherwise a **middle** reliever. Each falls back to the next role; the closer pitches
//!    outside his spot only in extra innings or an emergency. Among one role the freshest arm goes first. A
//!    reliever who has pitched [`MAX_DAYS_IN_ROW`] days in a row, threw [`TIRED_YESTERDAY`]
//!    pitches yesterday, or still carries [`MAX_CARRY`] of his stamina is not used.
//!    In extras, at fatigue 1.2 or at 120 pitches, take any remaining reliever before a
//!    spare starter. At 120 check even during an at-bat, before the next pitch.
//!    A reliever at 100 pitches comes out before a new three-batter obligation.
//! 4. Late defense: from the eighth with a lead of 1–3, at the start of the half, a bench
//!    outfielder who covers clearly more ground replaces the weakest outfielder
//!    ([`DEF_EDGE`]).
//!
//! **At bat** (at the start of a plate appearance)
//! 5. Pinch-hit for a pitcher who bats (no DH) from the seventh, or from the sixth if he is a
//!    reliever, while a reliever is left to replace him; and for any batter from the seventh
//!    in a close game (behind by 3 to ahead by 1) with a bench bat [`PH_EDGE_MPS`] faster.
//!    A catcher is batted for only if a catcher is left on the bench.
//! 6. Pinch-run from the eighth for the runner on second or first who is the tying or
//!    winning run, with a bench runner [`PR_EDGE_MPS`] faster.
//!
//! **In the field, before every pitch**
//! 7. With a runner on third and fewer than two outs the infield, or only the men at the corners,
//!    come in to throw him out at home, as often as big-league infields do (`crate::infield_in`).
//!
//! **A club's own manager** (`crate::style`) moves the numbers of rules 2, 4, 5, 6 and 7 a little
//! and makes one more call. A game that is not between clubs does not have it.
//! 8. Walk a batter on purpose, before his first pitch, with first base open and a runner in
//!    scoring position, when his bat is clearly faster than the next batter's: from the seventh
//!    from three runs behind to one ahead, or with two outs earlier in the game if it is much
//!    faster ([`EARLY_WALK_MPS`]). With none out only in the last inning of a tie.
//!
//! Constants are [E] unless marked: they are a manager's habits, set so the game's starters
//! go about five to six innings and four or five pitchers a side pitch, as in MLB (2024:
//! 5.2 innings and about 86 pitches a start).
//!
//! Not yet: double switches chosen for the batting order, platoon matchups, the other tactics a
//! person has (`crate::tactics`), warm-ups in the bullpen (relievers enter ready) and win
//! expectancy (agent-models §7–§8).

use crate::bench::Job;
use crate::game::Game;
use crate::orders::PlayerView;
use crate::spec::PenRole;
use bb_rules::subs::{PlayerId, Sub};
use bb_rules::{Event, PlayState, Status};

/// A starter is pulled at this many pitches [E] (MLB 2024 starters averaged about 86 a start;
/// 100 is the usual ceiling).
pub const STARTER_PITCHES: u32 = 100;
/// …or when his fatigue (effort over stamina, agent-models §2.5) reaches this [E].
pub const PULL_FATIGUE: f64 = 0.95;
/// …or once he has allowed this many runs [E].
pub const STARTER_RUNS: u32 = 5;
/// …or after this many batters (three times through the order) [E], once past
/// [`TTO_PITCHES`] pitches.
pub const STARTER_BATTERS: u32 = 24;
pub const TTO_PITCHES: u32 = 80;
/// A reliever is pulled past this fatigue [E] or after allowing this many runs [E].
pub const RELIEF_FATIGUE: f64 = 0.85;
pub const RELIEF_RUNS: u32 = 3;
/// A middle reliever who needed no more than this many pitches for his first inning pitches a
/// second one, before the eighth [E].
pub const SHORT_INNING_PITCHES: u32 = 15;
/// A long man goes on until this many pitches or half-innings [E].
pub const LONG_PITCHES: u32 = 40;
pub const LONG_HALVES: u32 = 3;
/// A reliever rests after this many days in a row [E] (league-spec §3.3 allows six straight
/// days as a limit; managers rarely use a reliever a third day running).
pub const MAX_DAYS_IN_ROW: u8 = 3;
/// …or after this many pitches yesterday [E].
pub const TIRED_YESTERDAY: u16 = 30;
/// …or while he still carries this share of his stamina from earlier days [E].
pub const MAX_CARRY: f64 = 0.5;
/// Past this fatigue the manager takes any reliever left, rested or not, in any role [E].
pub const EMERGENCY_FATIGUE: f64 = 1.2;
/// …or past this many pitches [E], whatever his stamina: a pitcher with a big effort budget
/// would otherwise stay in far past the usual ceiling when the rested relievers are gone
/// (long test 2, 2026-12-16: 360 pitches by one reliever on a thin farm pen).
pub const EMERGENCY_PITCHES: u32 = 120;
/// A pinch hitter's `BatSpeed` must beat the batter's by this much, m/s [E] (about one
/// population σ).
pub const PH_EDGE_MPS: f64 = 1.5;
/// A pinch runner's top speed must beat the runner's by this much, m/s [E].
pub const PR_EDGE_MPS: f64 = 0.4;
/// A defensive replacement's range score must beat the fielder's by this much [E]
/// (`range`: top speed m/s less 10 × reaction s).
pub const DEF_EDGE: f64 = 0.3;
/// How much faster still a batter's bat must be for an intentional walk before the seventh,
/// m/s [E] (2024: one in a hundred such plate appearances, against one in ten late in a close
/// game).
pub const EARLY_WALK_MPS: f64 = 2.0;

/// Sub-index of the draw for bringing the infield in (`Purpose::AgentPolicy`).
const INFIELD_IN_SUB: u32 = 498;

/// Make both managers' calls at this decision point. Returns the batter who was walked on
/// purpose, who can be a pinch hitter sent up by the other manager's call.
pub fn manage(g: &mut Game) -> Option<PlayerView> {
    if g.st.status != Status::InProgress || g.st.play != PlayState::Dead || g.st.lineups.is_none() {
        return None;
    }
    let batting = g.st.half.batting();
    let fielding = 1 - batting;
    let pa_start = g.st.balls == 0 && g.st.strikes == 0;
    let batch = defense(g, fielding, pa_start);
    if !batch.is_empty() && g.substitute(fielding, &batch).is_err() {
        g.res.warnings.push("manager_batch_refused");
    }
    if pa_start && !g.person[batting] {
        let batch = offense(g, batting);
        if !batch.is_empty() && g.substitute(batting, &batch).is_err() {
            g.res.warnings.push("manager_batch_refused");
        }
    }
    if g.person[fielding] {
        return None;
    }
    g.board.sides[fielding].field.infield = infield(g, fielding);
    if !pa_start || !wants_walk(g, fielding) || g.cannot_walk(fielding).is_some() {
        return None;
    }
    let walked = g.batter_view();
    g.walk_batter(fielding);
    // First base is taken now, so this happens once.
    manage(g);
    walked
}

/// Rule 8: is this the batter to walk on purpose?
fn wants_walk(g: &Game, side: usize) -> bool {
    let Some(edge) = g.habits[side].walk_edge_mps else {
        return false;
    };
    let batting = 1 - side;
    let (inning, outs, ld) = (g.st.inning, g.st.outs, lead(g, side));
    let [first, second, third] = g.st.bases.map(|b| b.is_some());
    if first || !(second || third) {
        return false;
    }
    let needed = if inning >= 7 && (-3..=1).contains(&ld) {
        if outs == 0 && !(inning >= 9 && side == 0 && ld == 0) {
            return false;
        }
        edge
    } else if (3..7).contains(&inning) && outs == 2 && (-3..=3).contains(&ld) {
        edge + EARLY_WALK_MPS
    } else {
        return false;
    };
    let order = &g.st.lineups.as_ref().expect("lineups").sides[batting].order;
    let up = g.st.next_up[batting];
    let bat = |slot: usize| spec(g, batting, order[slot % 9]).batter.bat_speed;
    bat(up) - bat(up + 1) >= needed
}

/// Rule 7: where the infield stands. One draw for each plate appearance.
fn infield(g: &Game, side: usize) -> crate::tactics::Infield {
    let half = u32::from(g.st.inning) * 2 + g.st.half.batting() as u32;
    let draw = crate::running::choice(g.seed, half, g.st.batter, INFIELD_IN_SUB);
    let (p, kind) = crate::signs::bunt_chance(g, 1 - side);
    if g.st.strikes < 2 && crate::bunt::looked_for(p, kind) {
        return crate::tactics::Infield::Bunt;
    }
    crate::infield_in::call(&g.st, lead(g, side), g.habits[side].infield_in_odds, draw)
}

/// The changes that fill the places pinch players left open. They go before a person's own order
/// in the field: the rules refuse any change by a side whose defense is incomplete. If the
/// pitcher's place is open, `reliever` takes it.
pub(crate) fn fill_open_places(g: &Game, side: usize, reliever: Option<PlayerId>) -> Vec<Sub> {
    let Some(l) = g.st.lineups.as_ref().map(|l| &l.sides[side]) else {
        return Vec::new();
    };
    if g.st.half.batting() == side || l.open_positions().is_empty() {
        return Vec::new();
    }
    defense_with_reliever(g, side, false, reliever)
}

/// What the AI manager would do for a person's `side` at this decision point (the bench coach).
/// Places that are filled in any case are left out.
pub(crate) fn advice(g: &Game, side: usize) -> Vec<Sub> {
    if g.st.status != Status::InProgress || g.st.play != PlayState::Dead {
        return Vec::new();
    }
    let mut coach = g.clone();
    let fills = fill_open_places(g, side, None);
    if !fills.is_empty() && coach.substitute(side, &fills).is_err() {
        return Vec::new();
    }
    coach.person[side] = false;
    let pa_start = g.st.balls == 0 && g.st.strikes == 0;
    if g.st.half.batting() != side {
        defense(&coach, side, pa_start)
    } else if pa_start {
        offense(&coach, side)
    } else {
        Vec::new()
    }
}

/// The lead of `side`, in runs.
pub(crate) fn lead(g: &Game, side: usize) -> i32 {
    let s = g.st.score();
    s[side] as i32 - s[1 - side] as i32
}

/// The first plate appearance of a half-inning: nothing has happened in it yet.
pub(crate) fn at_half_start(g: &Game) -> bool {
    g.st.outs == 0
        && g.st.bases.iter().all(|b| b.is_none())
        && g.log
            .iter()
            .rev()
            .filter(|e| {
                !matches!(
                    e,
                    Event::Substitution { .. } | Event::PlateAppearanceStarted { .. }
                )
            })
            .map(|e| matches!(e, Event::HalfInningStarted { .. } | Event::GameStarted))
            .next()
            .unwrap_or(true)
}

fn spec(g: &Game, side: usize, id: PlayerId) -> &crate::spec::PlayerSpec {
    let s = &g.staffs[side];
    &s.members[s.member(id).expect("a member")].spec
}

/// Bench players (not pitchers) still available.
pub(crate) fn bench(g: &Game, side: usize) -> Vec<PlayerId> {
    let l = &g.st.lineups.as_ref().expect("lineups").sides[side];
    g.staffs[side]
        .members
        .iter()
        .filter(|m| m.job == Job::Bench && l.available.contains(&m.spec.who.player_id))
        .map(|m| m.spec.who.player_id)
        .collect()
}

/// A reliever may pitch today (league-spec §3.3).
fn rested(m: &crate::spec::PlayerSpec) -> bool {
    m.load.days_in_row < MAX_DAYS_IN_ROW
        && m.load.pitches[0] < TIRED_YESTERDAY
        && m.load.residual < MAX_CARRY * m.stamina.max(1.0)
}

/// Relievers available now.
fn pen(g: &Game, side: usize) -> Vec<(PlayerId, PenRole)> {
    let l = &g.st.lineups.as_ref().expect("lineups").sides[side];
    g.staffs[side]
        .members
        .iter()
        .filter_map(|m| match m.job {
            // A spare starter is not part of the pen the manager plans with.
            Job::Pen(r) if r != PenRole::Spare && l.available.contains(&m.spec.who.player_id) && rested(&m.spec) => {
                Some((m.spec.who.player_id, r))
            }
            _ => None,
        })
        .collect()
}

/// The reliever for this spot (rule 3 of the module header).
pub fn choose_reliever(g: &Game, side: usize) -> Option<PlayerId> {
    let inning = g.st.inning;
    let lead = lead(g, side);
    let order: &[PenRole] = if inning >= 9 && ((1..=3).contains(&lead) || (lead == 0 && side == 1))
    {
        &[
            PenRole::Closer,
            PenRole::Setup,
            PenRole::Middle,
            PenRole::Long,
        ]
    } else if inning >= 7 && (0..=3).contains(&lead) {
        &[PenRole::Setup, PenRole::Middle, PenRole::Long]
    } else if inning <= 5 {
        &[PenRole::Long, PenRole::Middle, PenRole::Setup]
    } else {
        &[PenRole::Middle, PenRole::Long, PenRole::Setup]
    };
    let avail = pen(g, side);
    let freshest = |role: PenRole| -> Option<PlayerId> {
        avail
            .iter()
            .filter(|x| x.1 == role)
            .min_by(|a, b| {
                let (sa, sb) = (spec(g, side, a.0), spec(g, side, b.0));
                (sa.load.residual / sa.stamina.max(1.0))
                    .total_cmp(&(sb.load.residual / sb.stamina.max(1.0)))
                    .then(sa.load.recent(3).cmp(&sb.load.recent(3)))
            })
            .map(|x| x.0)
    };
    order
        .iter()
        .find_map(|&r| freshest(r))
        .or_else(|| {
            if inning >= 10 || order[0] == PenRole::Closer {
                freshest(PenRole::Closer)
            } else {
                None
            }
        })
        .or_else(|| {
            let staff = &g.staffs[side];
            let l = &g.st.lineups.as_ref().expect("lineups").sides[side];
            let w = staff.on_mound();
            // Starting another inning renews a reliever's three-batter minimum.
            // Leave room for those batters by changing him before he takes the mound.
            let at_limit = w.pitches >= EMERGENCY_PITCHES
                || (!w.starter && l.ob.reset_pending && w.pitches >= STARTER_PITCHES);
            let emergency = staff.arm.fatigue() >= EMERGENCY_FATIGUE || at_limit;
            if inning < 10 && !emergency {
                return None;
            }
            let remaining = staff.members.iter().filter(|m| {
                matches!(m.job, Job::Pen(_)) && l.available.contains(&m.spec.who.player_id)
            });
            // Keep the last spare for the pitch limit, even if the current arm is tired.
            // An open pitching position always needs filling.
            let reserve_last = !at_limit && !l.open_positions().contains(&1)
                && remaining.clone().take(2).count() == 1;
            let key = |m: &crate::bench::Member| {
                (m.job == Job::Pen(PenRole::Spare), m.spec.load.residual / m.spec.stamina.max(1.0))
            };
            remaining
                .filter(|m| !reserve_last || m.job != Job::Pen(PenRole::Spare))
                .min_by(|a, b| {
                    let (ka, kb) = (key(a), key(b));
                    ka.0.cmp(&kb.0)
                        .then(ka.1.total_cmp(&kb.1))
                        .then(a.spec.who.player_id.cmp(&b.spec.who.player_id))
                })
                .map(|m| m.spec.who.player_id)
        })
}

/// Should `side`'s pitcher come out now (rule 2)?
pub fn should_pull(g: &Game, side: usize) -> bool {
    let staff = &g.staffs[side];
    let w = staff.on_mound();
    let f = staff.arm.fatigue();
    if w.starter {
        let habits = &g.habits[side];
        let more = habits.starter_pitches;
        w.pitches >= STARTER_PITCHES.saturating_add_signed(more)
            || f >= PULL_FATIGUE * (1.0 + f64::from(more) / f64::from(STARTER_PITCHES))
            || w.runs >= habits.starter_runs
            || (w.batters >= STARTER_BATTERS
                && w.pitches >= TTO_PITCHES.saturating_add_signed(more))
    } else {
        // In extras, one-inning turns would burn through the reserve rotation.
        let long = matches!(staff.members[staff.arm.member].job, Job::Pen(PenRole::Long | PenRole::Spare));
        let inning_done = at_half_start(g) && w.halves >= 2;
        let done = if long {
            inning_done && (w.pitches >= LONG_PITCHES || w.halves > LONG_HALVES)
        } else {
            // A middle reliever whose first inning was short goes another before the eighth.
            let middle = staff.members[staff.arm.member].job == Job::Pen(PenRole::Middle);
            let another = middle && w.halves == 2 && w.pitches <= SHORT_INNING_PITCHES && g.st.inning < 8;
            inning_done && !another
        };
        done || f >= RELIEF_FATIGUE || w.runs >= RELIEF_RUNS || w.pitches >= EMERGENCY_PITCHES
    }
}

pub(crate) fn range(f: &crate::play::FielderAttrs) -> f64 {
    f.speed - 10.0 * f.reaction
}

/// Base fit score for putting a player whose usual position is `own` (1–10) at `pos` (1–9).
fn base_position_fit(own: u8, pos: u8) -> i32 {
    if own == pos {
        return 100;
    }
    match (own, pos) {
        // Keep pitchers off everyday positions if any position player can take them.
        (1, _) => -100,
        // Emergency pitching with no reliever: keep non-pitchers equal so the best fielders stay
        // in the field.
        (_, 1) => 0,
        // Catchers: stay behind the plate when possible; otherwise corners before up-the-middle.
        (2, 3) => 65,
        (2, 5) => 55,
        (2, 7 | 9) => 45,
        (2, 4) => 40,
        (2, 6 | 8) => 35,
        // Emergency catching with no bench catcher: infielders/DH ahead of outfielders.
        (_, 2) => match own {
            3..=6 | 10 => 15,
            _ => 10,
        },
        // First basemen.
        (3, 5) => 65,
        (3, 7 | 9) => 50,
        (3, 4) => 40,
        (3, 6) => 30,
        (3, 8) => 20,
        // Second basemen.
        (4, 6) => 85,
        (4, 3) => 75,
        (4, 5) => 70,
        (4, 7 | 9) => 50,
        (4, 8) => 30,
        // Third basemen.
        (5, 3) => 75,
        (5, 4) => 70,
        (5, 6) => 65,
        (5, 7 | 9) => 50,
        (5, 8) => 25,
        // Shortstops.
        (6, 4) => 85,
        (6, 5) => 80,
        (6, 3) => 75,
        (6, 7 | 9) => 50,
        (6, 8) => 35,
        // Left fielders.
        (7, 9) => 80,
        (7, 8) => 70,
        (7, 3) => 55,
        (7, 5) => 35,
        (7, 4) => 30,
        (7, 6) => 15,
        // Center fielders.
        (8, 7 | 9) => 85,
        (8, 3) => 50,
        (8, 4) => 35,
        (8, 5) => 30,
        (8, 6) => 20,
        // Right fielders.
        (9, 7) => 80,
        (9, 8) => 70,
        (9, 3) => 55,
        (9, 5) => 35,
        (9, 4) => 30,
        (9, 6) => 15,
        // Designated hitter (or anything unexpected).
        (_, 3) => 60,
        (_, 7 | 9) => 55,
        (_, 5) => 45,
        (_, 4) => 40,
        (_, 8) => 35,
        (_, 6) => 25,
        _ => 0,
    }
}

/// Fit score for pairing `p` with open position `pos`, accounting for replacements: a reliever
/// replaces whoever takes `1`, and a bench catcher replaces a non-catcher paired with `2`.
fn position_fit(p: &crate::spec::PlayerSpec, pos: u8, reliever: bool, bench_catcher: bool) -> i32 {
    let own = p.who.position;
    if pos == 1 && reliever {
        return 0;
    }
    if pos == 2 && own != 2 && bench_catcher {
        return 0;
    }
    let mut score = base_position_fit(own, pos);
    // Avoid putting a left-handed thrower at C, 2B, 3B, or SS out of position (roster.rs).
    if own != pos && matches!(pos, 2 | 4 | 5 | 6) && p.who.throws == bb_observe::Hand::Left {
        score -= 15;
    }
    score
}

/// Relative defensive range demand used only to break equal position-fit ties.
fn position_demand(pos: u8) -> i64 {
    match pos {
        6 => 6,
        8 => 5,
        4 => 4,
        5 => 3,
        7 | 9 => 2,
        3 => 1,
        _ => 0,
    }
}

/// Quantized range (mm/s equivalent) for deterministic, transitive tie-breaking.
fn range_units(f: &crate::play::FielderAttrs) -> i64 {
    let r = range(f);
    if r.is_finite() {
        (r.clamp(-1e6, 1e6) * 1000.0).round() as i64
    } else {
        0
    }
}

/// Pair `open` positions with `waiting` players to maximize total position fit, then weighted
/// defensive range on ties, then earliest list order (matching `open.iter().zip(&waiting)` when
/// scores are equal). Returns pairs in `open` order.
fn pair_open_positions(
    g: &Game,
    side: usize,
    open: &[u8],
    waiting: &[PlayerId],
    reliever: bool,
    bench_catcher: bool,
) -> Vec<(u8, PlayerId)> {
    let m = open.len();
    let n = waiting.len();
    if m == 0 || n == 0 {
        return Vec::new();
    }
    if m == 1 && n == 1 {
        return vec![(open[0], waiting[0])];
    }
    assert!(m <= 9 && n <= 9, "at most nine positions and batting slots");
    let k = m.min(n);
    let states = 1usize << n;
    let mut dp: Vec<Option<(i32, i64, std::cmp::Reverse<u64>)>> = vec![None; states];
    dp[0] = Some((0, 0, std::cmp::Reverse(0)));
    for (i, &pos) in open.iter().enumerate() {
        let shift = 4 * (m - 1 - i);
        let left = m - i;
        let mut next: Vec<Option<(i32, i64, std::cmp::Reverse<u64>)>> = vec![None; states];
        for (mask, cur) in dp.into_iter().enumerate() {
            let Some((fit, rng, std::cmp::Reverse(assign))) = cur else {
                continue;
            };
            let chosen = mask.count_ones() as usize;
            // Only skip open[i] when there are more open spots than waiting players.
            if chosen + left > k {
                let cand = (fit, rng, std::cmp::Reverse(assign | (0xFu64 << shift)));
                if next[mask].is_none_or(|b| cand > b) {
                    next[mask] = Some(cand);
                }
            }
            if chosen < k {
                for (j, &w) in waiting.iter().enumerate() {
                    if (mask & (1 << j)) != 0 {
                        continue;
                    }
                    let p = spec(g, side, w);
                    let df = position_fit(p, pos, reliever, bench_catcher);
                    let plays = !(pos == 1 && reliever)
                        && !(pos == 2 && p.who.position != 2 && bench_catcher);
                    let dr = if plays {
                        position_demand(pos) * range_units(&p.fielder)
                    } else {
                        0
                    };
                    let cand = (
                        fit + df,
                        rng + dr,
                        std::cmp::Reverse(assign | ((j as u64) << shift)),
                    );
                    let nmask = mask | (1 << j);
                    if next[nmask].is_none_or(|b| cand > b) {
                        next[nmask] = Some(cand);
                    }
                }
            }
        }
        dp = next;
    }
    let (_, _, std::cmp::Reverse(best_assign)) = dp
        .into_iter()
        .enumerate()
        .filter_map(|(mask, s)| (mask.count_ones() as usize == k).then_some(s).flatten())
        .max()
        .expect("a pairing exists");
    let mut pairs = Vec::with_capacity(k);
    for (i, &pos) in open.iter().enumerate() {
        let j = ((best_assign >> (4 * (m - 1 - i))) & 0xF) as usize;
        if j < n {
            pairs.push((pos, waiting[j]));
        }
    }
    pairs
}

/// The calls of the side in the field (rules 1–4).
fn defense(g: &Game, side: usize, pa_start: bool) -> Vec<Sub> {
    defense_with_reliever(g, side, pa_start, None)
}

fn defense_with_reliever(
    g: &Game,
    side: usize,
    pa_start: bool,
    reliever_override: Option<PlayerId>,
) -> Vec<Sub> {
    let l = g.st.lineups.as_ref().expect("lineups").sides[side].clone();
    let mut batch = Vec::new();
    let mut new_pitcher = false;
    // 1. Fill open places by best fit.
    let open = l.open_positions();
    let waiting = l.without_position();
    let reliever = open
        .contains(&1)
        .then(|| {
            reliever_override
                .or_else(|| choose_reliever(g, side))
                .or_else(|| pen(g, side).first().map(|x| x.0))
        })
        .flatten();
    let bench_catcher = open
        .contains(&2)
        .then(|| {
            bench(g, side)
                .into_iter()
                .find(|&b| spec(g, side, b).who.position == 2)
        })
        .flatten();
    for (pos, w) in pair_open_positions(
        g,
        side,
        &open,
        &waiting,
        reliever.is_some(),
        bench_catcher.is_some(),
    ) {
        let slot = l.slot_of(w).map(|s| s as u8);
        if pos == 1 {
            match reliever {
                Some(r) => batch.push(Sub::Defensive {
                    player: r,
                    position: 1,
                    slot,
                }),
                None => batch.push(Sub::Switch {
                    player: w,
                    position: 1,
                }),
            }
            new_pitcher = true;
        } else if pos == 2 && spec(g, side, w).who.position != 2 {
            match bench_catcher {
                Some(c) => batch.push(Sub::Defensive {
                    player: c,
                    position: 2,
                    slot,
                }),
                None => batch.push(Sub::Switch {
                    player: w,
                    position: 2,
                }),
            }
        } else {
            batch.push(Sub::Switch {
                player: w,
                position: pos,
            });
        }
    }
    // 2–3. Only the emergency limit can interrupt a plate appearance.
    if !new_pitcher
        && !g.person[side]
        && (pa_start || g.staffs[side].on_mound().pitches >= EMERGENCY_PITCHES)
        && l.pitcher_removable()
        && should_pull(g, side)
    {
        if let Some(r) = choose_reliever(g, side) {
            batch.push(Sub::PitchingChange { player: r });
        }
    }
    if !pa_start {
        return batch;
    }
    // 4. Late defense in the outfield.
    let ld = lead(g, side);
    let bench_edge = g.habits[side].bench;
    if !g.person[side]
        && g.st.inning >= 8
        && (1..=3).contains(&ld)
        && at_half_start(g)
        && open.is_empty()
    {
        let mut bench = bench(g, side);
        for pos in [7u8, 8, 9] {
            let cur = l.field[pos as usize - 1];
            let Some(slot) = l.slot_of(cur) else { continue };
            let here = range(&spec(g, side, cur).fielder);
            let best = bench
                .iter()
                .copied()
                .filter(|&b| (7..=9).contains(&spec(g, side, b).who.position))
                .max_by(|&a, &b| {
                    range(&spec(g, side, a).fielder)
                        .total_cmp(&range(&spec(g, side, b).fielder))
                        .then(b.cmp(&a))
                });
            let enough = here + DEF_EDGE * bench_edge;
            if let Some(b) = best.filter(|&b| range(&spec(g, side, b).fielder) >= enough) {
                batch.push(Sub::Defensive {
                    player: b,
                    position: pos,
                    slot: Some(slot as u8),
                });
                bench.retain(|&x| x != b);
            }
        }
    }
    batch
}

/// The calls of the side at bat (rules 5–6).
fn offense(g: &Game, side: usize) -> Vec<Sub> {
    let l = &g.st.lineups.as_ref().expect("lineups").sides[side];
    let inning = g.st.inning;
    let ld = lead(g, side);
    let bench_edge = g.habits[side].bench;
    let mut bench = bench(g, side);
    let mut batch = Vec::new();
    let bat = |id: PlayerId| spec(g, side, id).batter.bat_speed;
    let best_bat = |bench: &[PlayerId]| {
        bench
            .iter()
            .copied()
            .max_by(|&a, &b| bat(a).total_cmp(&bat(b)).then(b.cmp(&a)))
    };
    // 5. Pinch hitter.
    let up = l.order[g.st.next_up[side]];
    let is_pitcher = up == l.field[0] && l.dh.is_none();
    if is_pitcher {
        let starter = g.staffs[side].on_mound().starter;
        let relief_left = !pen(g, side).is_empty();
        if relief_left && (inning >= 7 || (!starter && inning >= 6)) {
            if let Some(b) = best_bat(&bench) {
                batch.push(Sub::PinchHitter { player: b });
                bench.retain(|&x| x != b);
            }
        }
    } else if inning >= 7 && (-3..=1).contains(&ld) {
        let catcher = spec(g, side, up).who.position == 2 && l.field[1] == up;
        let backup = bench.iter().any(|&b| spec(g, side, b).who.position == 2);
        if !catcher || backup {
            let pool: Vec<PlayerId> = bench
                .iter()
                .copied()
                .filter(|&b| {
                    !catcher
                        || spec(g, side, b).who.position != 2
                        || bench
                            .iter()
                            .filter(|&&c| spec(g, side, c).who.position == 2)
                            .count()
                            > 1
                })
                .collect();
            let enough = bat(up) + PH_EDGE_MPS * bench_edge;
            if let Some(b) = best_bat(&pool).filter(|&b| bat(b) >= enough) {
                batch.push(Sub::PinchHitter { player: b });
                bench.retain(|&x| x != b);
            }
        }
    }
    // 6. Pinch runner for the tying or winning run.
    if inning >= 8 && (-1..=0).contains(&ld) {
        for base in [2u8, 1] {
            let Some(id) = g.st.bases[base as usize - 1] else {
                continue;
            };
            let Some(slot) = g.st.lineup[side].iter().position(|&a| a == id) else {
                continue;
            };
            let runner = l.order[slot];
            if spec(g, side, runner).who.position == 2 && l.field[1] == runner {
                continue;
            }
            let speed = |id: PlayerId| spec(g, side, id).run_speed;
            let best = bench
                .iter()
                .copied()
                .max_by(|&a, &b| speed(a).total_cmp(&speed(b)).then(b.cmp(&a)));
            let enough = speed(runner) + PR_EDGE_MPS * bench_edge;
            if let Some(b) = best.filter(|&b| speed(b) >= enough) {
                batch.push(Sub::PinchRunner { base, player: b });
                bench.retain(|&x| x != b);
                break;
            }
        }
    }
    batch
}

#[test]
fn emergency_pull_preserves_the_count_mid_at_bat() {
    let mut g = Game::new(9, false);
    g.st.balls = 2;
    g.st.strikes = 1;
    let side = 1 - g.st.half.batting();
    g.st.lineups.as_mut().unwrap().sides[side].ob.met = true;
    g.staffs[side].work.last_mut().unwrap().pitches = EMERGENCY_PITCHES - 1;
    manage(&mut g);
    assert_eq!(g.staffs[side].work.len(), 1);
    g.staffs[side].work.last_mut().unwrap().pitches += 1;
    manage(&mut g);
    assert_eq!(g.staffs[side].work.len(), 2);
    assert_eq!((g.st.balls, g.st.strikes), (2, 1));
}

#[test]
fn extra_innings_keep_the_last_spare_for_an_emergency() {
    let mut g = Game::new(9, false);
    g.st.inning = 10;
    let side = 1 - g.st.half.batting();
    let spare = g.staffs[side].members.iter_mut()
        .find(|m| matches!(m.job, Job::Pen(_))).unwrap();
    spare.job = Job::Pen(PenRole::Spare);
    let id = spare.spec.who.player_id;
    g.st.lineups.as_mut().unwrap().sides[side].available = vec![id];
    assert_eq!(choose_reliever(&g, side), None);
    g.staffs[side].arm.effort = 1.5 * g.staffs[side].arm.stamina;
    assert_eq!(choose_reliever(&g, side), None);
    g.staffs[side].work.last_mut().unwrap().pitches = EMERGENCY_PITCHES;
    assert_eq!(choose_reliever(&g, side), Some(id));

    let w = g.staffs[side].work.last_mut().unwrap();
    w.starter = false;
    w.pitches = STARTER_PITCHES;
    g.st.lineups.as_mut().unwrap().sides[side].ob.reset_pending = true;
    g.staffs[side].arm.effort = 0.0;
    g.st.inning = 9;
    assert_eq!(choose_reliever(&g, side), Some(id));
}

#[cfg(test)]
mod position_fit_tests {
    use super::*;
    use bb_observe::Hand;

    struct Setup {
        g: Game,
        side: usize,
        waiting: Vec<PlayerId>,
        reliever: Option<PlayerId>,
        bench_catcher: Option<PlayerId>,
    }

    /// Build a dead-ball defense state where `open` positions are vacant and `waiting` players
    /// (natural position, throwing hand, top speed) sit in batting order without a position.
    fn setup(
        open: &[u8],
        waiting_specs: &[(u8, Hand, f64)],
        with_reliever: bool,
        with_bench_catcher: bool,
    ) -> Setup {
        assert_eq!(open.len(), waiting_specs.len());
        let mut g = Game::new(9, false);
        let side = 1 - g.st.half.batting();

        // Collect enough bench members (create extra synthetic members only if needed).
        let need_bench = waiting_specs.len() + usize::from(with_bench_catcher);
        while g.staffs[side]
            .members
            .iter()
            .filter(|m| m.job == Job::Bench)
            .count()
            < need_bench
        {
            let mut m = g.staffs[side]
                .members
                .iter()
                .find(|m| m.job == Job::Bench)
                .unwrap()
                .clone();
            m.spec.who.player_id = g.staffs[side]
                .members
                .iter()
                .map(|x| x.spec.who.player_id)
                .max()
                .unwrap()
                + 1;
            g.staffs[side].members.push(m);
        }

        let bench_ids: Vec<PlayerId> = g.staffs[side]
            .members
            .iter()
            .filter(|m| m.job == Job::Bench)
            .map(|m| m.spec.who.player_id)
            .collect();
        let waiting: Vec<PlayerId> = bench_ids[..waiting_specs.len()].to_vec();
        for (&id, &(pos, throws, speed)) in waiting.iter().zip(waiting_specs) {
            let idx = g.staffs[side].member(id).unwrap();
            let sp = &mut g.staffs[side].members[idx].spec;
            sp.who.position = pos;
            sp.who.throws = throws;
            sp.fielder.speed = speed;
            sp.fielder.reaction = 0.20;
            sp.fielder.throws = throws;
        }

        let bench_catcher = with_bench_catcher.then(|| {
            let id = bench_ids[waiting_specs.len()];
            let idx = g.staffs[side].member(id).unwrap();
            let sp = &mut g.staffs[side].members[idx].spec;
            sp.who.position = 2;
            sp.who.throws = Hand::Right;
            id
        });

        let reliever = with_reliever.then(|| {
            let m = g.staffs[side]
                .members
                .iter_mut()
                .find(|m| matches!(m.job, Job::Pen(_)))
                .unwrap();
            m.spec.load = Default::default();
            m.spec.who.player_id
        });

        let mut available = Vec::new();
        if let Some(c) = bench_catcher {
            available.push(c);
        }
        if let Some(r) = reliever {
            available.push(r);
        }

        let l = &mut g.st.lineups.as_mut().unwrap().sides[side];
        l.ob.met = true;
        let mut slots: Vec<usize> = open
            .iter()
            .map(|&pos| {
                let out = l.field[pos as usize - 1];
                l.removed.push(out);
                l.slot_of(out).expect("no DH in seed game")
            })
            .collect();
        slots.sort_unstable();
        for (&slot, &w) in slots.iter().zip(&waiting) {
            l.order[slot] = w;
        }
        l.available = available;

        let mut want_open = open.to_vec();
        want_open.sort_unstable();
        assert_eq!(l.open_positions(), want_open);
        assert_eq!(l.without_position(), waiting);

        Setup {
            g,
            side,
            waiting,
            reliever,
            bench_catcher,
        }
    }

    fn apply_fills(s: &mut Setup, reliever_override: Option<PlayerId>) {
        let batch = fill_open_places(&s.g, s.side, reliever_override);
        let again = fill_open_places(&s.g, s.side, reliever_override);
        assert_eq!(batch, again, "pairing must be deterministic");
        s.g.substitute(s.side, &batch).unwrap();
        let l = &s.g.st.lineups.as_ref().unwrap().sides[s.side];
        assert!(l.complete());
    }

    fn at(s: &Setup, pos: u8) -> PlayerId {
        s.g.st.lineups.as_ref().unwrap().sides[s.side].field[pos as usize - 1]
    }

    #[test]
    fn exact_positions_win_over_list_order() {
        let mut s = setup(
            &[3, 6, 8],
            &[
                (8, Hand::Right, 8.2),
                (3, Hand::Right, 7.9),
                (6, Hand::Right, 7.9),
            ],
            false,
            false,
        );
        apply_fills(&mut s, None);
        assert_eq!(at(&s, 8), s.waiting[0]);
        assert_eq!(at(&s, 3), s.waiting[1]);
        assert_eq!(at(&s, 6), s.waiting[2]);
    }

    #[test]
    fn secondary_group_fit_beats_list_order() {
        // 2B and LF open; RF and SS waiting -> SS plays 2B, RF plays LF.
        let mut s = setup(
            &[4, 7],
            &[(9, Hand::Right, 8.2), (6, Hand::Right, 7.9)],
            false,
            false,
        );
        apply_fills(&mut s, None);
        assert_eq!(at(&s, 4), s.waiting[1]);
        assert_eq!(at(&s, 7), s.waiting[0]);

        // LF and CF open; RF and 3B waiting -> outfielder RF plays CF, 3B plays LF.
        let mut s = setup(
            &[7, 8],
            &[(9, Hand::Right, 8.2), (5, Hand::Right, 7.9)],
            false,
            false,
        );
        apply_fills(&mut s, None);
        assert_eq!(at(&s, 8), s.waiting[0]);
        assert_eq!(at(&s, 7), s.waiting[1]);

        // 1B and 3B open; 2B and RF waiting -> infielder 2B plays 3B, outfielder RF plays 1B.
        let mut s = setup(
            &[3, 5],
            &[(4, Hand::Right, 7.9), (9, Hand::Right, 8.2)],
            false,
            false,
        );
        apply_fills(&mut s, None);
        assert_eq!(at(&s, 5), s.waiting[0]);
        assert_eq!(at(&s, 3), s.waiting[1]);
    }

    #[test]
    fn catcher_is_kept_behind_the_plate_without_burning_bench_catcher() {
        let mut s = setup(
            &[2, 7],
            &[(7, Hand::Right, 8.2), (2, Hand::Right, 7.9)],
            false,
            true,
        );
        apply_fills(&mut s, None);
        assert_eq!(at(&s, 2), s.waiting[1]);
        assert_eq!(at(&s, 7), s.waiting[0]);
        let l = &s.g.st.lineups.as_ref().unwrap().sides[s.side];
        assert!(l.available.contains(&s.bench_catcher.unwrap()));
    }

    #[test]
    fn bench_catcher_replaces_worse_fit_when_no_catcher_waits() {
        let mut s = setup(
            &[2, 7],
            &[(3, Hand::Right, 7.9), (9, Hand::Right, 8.2)],
            false,
            true,
        );
        apply_fills(&mut s, None);
        assert_eq!(at(&s, 2), s.bench_catcher.unwrap());
        assert_eq!(at(&s, 7), s.waiting[1]);
    }

    #[test]
    fn without_bench_catcher_infielder_catches_and_outfielder_stays_in_outfield() {
        let mut s = setup(
            &[2, 7],
            &[(9, Hand::Right, 8.2), (3, Hand::Right, 7.9)],
            false,
            false,
        );
        apply_fills(&mut s, None);
        assert_eq!(at(&s, 2), s.waiting[1]);
        assert_eq!(at(&s, 7), s.waiting[0]);
    }

    #[test]
    fn reliever_replaces_worse_fit_for_open_field_spot() {
        let mut s = setup(
            &[1, 7],
            &[(7, Hand::Right, 8.2), (4, Hand::Right, 7.9)],
            true,
            false,
        );
        let reliever = s.reliever.unwrap();
        let replaced_slot = s.g.st.lineups.as_ref().unwrap().sides[s.side]
            .slot_of(s.waiting[1])
            .unwrap();
        apply_fills(&mut s, None);
        assert_eq!(at(&s, 1), reliever);
        assert_eq!(at(&s, 7), s.waiting[0]);
        assert_eq!(
            s.g.st.lineups.as_ref().unwrap().sides[s.side].slot_of(reliever),
            Some(replaced_slot)
        );
    }

    #[test]
    fn reliever_and_bench_catcher_keep_waiting_catcher_catching() {
        let mut s = setup(
            &[1, 2],
            &[(9, Hand::Right, 8.2), (2, Hand::Right, 7.9)],
            true,
            true,
        );
        let reliever = s.reliever.unwrap();
        apply_fills(&mut s, None);
        assert_eq!(at(&s, 1), reliever);
        assert_eq!(at(&s, 2), s.waiting[1]);
        let l = &s.g.st.lineups.as_ref().unwrap().sides[s.side];
        assert!(l.available.contains(&s.bench_catcher.unwrap()));
    }

    #[test]
    fn manual_reliever_override_is_used_in_fit_pairing() {
        let mut s = setup(
            &[1, 7],
            &[(7, Hand::Right, 8.2), (4, Hand::Right, 7.9)],
            false,
            false,
        );
        let chosen = s.g.staffs[s.side]
            .members
            .iter()
            .find(|m| matches!(m.job, Job::Pen(_)))
            .unwrap()
            .spec
            .who
            .player_id;
        s.g.st.lineups.as_mut().unwrap().sides[s.side]
            .available
            .push(chosen);
        apply_fills(&mut s, Some(chosen));
        assert_eq!(at(&s, 1), chosen);
        assert_eq!(at(&s, 7), s.waiting[0]);
    }

    #[test]
    fn without_reliever_natural_pitcher_takes_the_mound() {
        let mut s = setup(
            &[1, 7],
            &[(7, Hand::Right, 8.2), (1, Hand::Right, 7.9)],
            false,
            false,
        );
        apply_fills(&mut s, None);
        assert_eq!(at(&s, 1), s.waiting[1]);
        assert_eq!(at(&s, 7), s.waiting[0]);
    }

    #[test]
    fn right_handed_thrower_takes_second_over_left_handed_thrower() {
        let mut s = setup(
            &[3, 4],
            &[(7, Hand::Left, 8.2), (7, Hand::Right, 8.2)],
            false,
            false,
        );
        apply_fills(&mut s, None);
        assert_eq!(at(&s, 3), s.waiting[0]);
        assert_eq!(at(&s, 4), s.waiting[1]);
    }

    #[test]
    fn range_breaks_position_fit_ties_for_harder_spot_and_replacement() {
        let mut s = setup(
            &[7, 8],
            &[(9, Hand::Right, 7.8), (9, Hand::Right, 8.6)],
            false,
            false,
        );
        apply_fills(&mut s, None);
        assert_eq!(at(&s, 7), s.waiting[0]);
        assert_eq!(at(&s, 8), s.waiting[1]);

        let mut s = setup(
            &[1, 7],
            &[(9, Hand::Right, 7.8), (9, Hand::Right, 8.6)],
            true,
            false,
        );
        let reliever = s.reliever.unwrap();
        apply_fills(&mut s, None);
        assert_eq!(at(&s, 1), reliever);
        assert_eq!(at(&s, 7), s.waiting[1]);
    }

    #[test]
    fn complete_ties_keep_list_order_and_unequal_slices_pick_best_pairs() {
        let mut s = setup(
            &[4, 7],
            &[(7, Hand::Right, 8.2), (7, Hand::Right, 8.2)],
            false,
            false,
        );
        apply_fills(&mut s, None);
        assert_eq!(at(&s, 4), s.waiting[0]);
        assert_eq!(at(&s, 7), s.waiting[1]);

        let s = setup(
            &[4, 7],
            &[(3, Hand::Right, 7.9), (9, Hand::Right, 8.2)],
            false,
            false,
        );
        assert_eq!(
            pair_open_positions(&s.g, s.side, &[4, 7], &[s.waiting[1]], false, false),
            vec![(7, s.waiting[1])]
        );
        assert_eq!(
            pair_open_positions(&s.g, s.side, &[7], &s.waiting, false, false),
            vec![(7, s.waiting[1])]
        );
    }
}
