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
//!    field: a reliever into a pinch hitter's slot if the pitcher was batted for (no DH);
//!    otherwise the pinch player stays in at that position, except that a bench catcher
//!    catches.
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
//! Constants are [E] unless marked: they are a manager's habits, set so the game's starters
//! go about five to six innings and four or five pitchers a side pitch, as in MLB (2024:
//! 5.2 innings and about 86 pitches a start).
//!
//! Not yet: double switches chosen for the batting order, the computer's own intentional walks and other tactics,
//! platoon matchups, warm-ups in the bullpen (relievers enter ready), personalities, and win
//! expectancy (agent-models §7–§8).

use crate::bench::Job;
use crate::game::Game;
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

/// Make both managers' calls at this decision point.
pub fn manage(g: &mut Game) {
    if g.st.status != Status::InProgress || g.st.play != PlayState::Dead || g.st.lineups.is_none() {
        return;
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
    let mut batch = defense(g, side, false);
    if let Some(player) = reliever {
        for sub in &mut batch {
            let slot = match *sub {
                Sub::Defensive {
                    position: 1, slot, ..
                } => slot,
                Sub::Switch {
                    player: out,
                    position: 1,
                } => l.slot_of(out).map(|s| s as u8),
                _ => continue,
            };
            *sub = Sub::Defensive {
                player,
                position: 1,
                slot,
            };
        }
    }
    batch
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
fn lead(g: &Game, side: usize) -> i32 {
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
fn bench(g: &Game, side: usize) -> Vec<PlayerId> {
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
        w.pitches >= STARTER_PITCHES
            || f >= PULL_FATIGUE
            || w.runs >= STARTER_RUNS
            || (w.batters >= STARTER_BATTERS && w.pitches >= TTO_PITCHES)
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

/// The calls of the side in the field (rules 1–4).
fn defense(g: &Game, side: usize, pa_start: bool) -> Vec<Sub> {
    let l = g.st.lineups.as_ref().expect("lineups").sides[side].clone();
    let mut batch = Vec::new();
    let mut new_pitcher = false;
    // 1. Fill open places.
    let open = l.open_positions();
    let waiting = l.without_position();
    for (&pos, &w) in open.iter().zip(&waiting) {
        let slot = l.slot_of(w).map(|s| s as u8);
        if pos == 1 {
            match choose_reliever(g, side).or_else(|| pen(g, side).first().map(|x| x.0)) {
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
        } else {
            let catcher = (pos == 2 && spec(g, side, w).who.position != 2)
                .then(|| {
                    bench(g, side)
                        .into_iter()
                        .find(|&b| spec(g, side, b).who.position == 2)
                })
                .flatten();
            match catcher {
                Some(c) => batch.push(Sub::Defensive {
                    player: c,
                    position: 2,
                    slot,
                }),
                None => batch.push(Sub::Switch {
                    player: w,
                    position: pos,
                }),
            }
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
            if let Some(b) = best.filter(|&b| range(&spec(g, side, b).fielder) >= here + DEF_EDGE) {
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
            if let Some(b) = best_bat(&pool).filter(|&b| bat(b) >= bat(up) + PH_EDGE_MPS) {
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
            if let Some(b) = best.filter(|&b| speed(b) >= speed(runner) + PR_EDGE_MPS) {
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
