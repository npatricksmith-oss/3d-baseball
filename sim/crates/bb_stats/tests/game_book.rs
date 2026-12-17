//! The statistics engine's game lines against the official scorer's box score, on real game
//! logs (stats-engine-spec §10): the counting statistics must be the same numbers.

use bb_game::game::{Game, simulate_game};
use bb_stats::game::{GameBook, PA_SPLITS, PaSplit, game_book};
use bb_stats::line::{BatLine, PitLine};
use bb_stats::{BoxScore, box_score};

fn games(first: u64, count: u64) -> Vec<Vec<u8>> {
    std::thread::scope(|s| {
        let hs: Vec<_> = (0..4u64).map(|k| s.spawn(move || (0..count).filter(|i| i % 4 == k).map(|i| simulate_game(first + i).log).collect::<Vec<_>>())).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

fn check_against_box(g: &GameBook, b: &BoxScore, what: &str) {
    for side in 0..2 {
        let (book, lines) = (&g.sides[side], &b.batting[side]);
        assert_eq!(book.batters.len(), lines.len(), "{what}");
        for (x, l) in book.batters.iter().zip(lines) {
            let t = &x.lines[0];
            assert_eq!(x.who.player_id, l.player_id, "{what}");
            let mine = [t.pa, t.ab, t.r, t.h, t.d2, t.d3, t.hr, t.rbi, t.bb, t.k, t.hbp, t.sf];
            let theirs = [l.pa, l.ab, l.runs, l.h, l.doubles, l.triples, l.hr, l.rbi, l.bb, l.k, l.hbp, l.sf];
            assert_eq!(mine, theirs, "{what}: side {side}, {} (PA AB R H 2B 3B HR RBI BB K HBP SF)", l.name);
            assert_eq!(t.h - t.d2 - t.d3 - t.hr, l.singles, "{what}");
            // The line's own identities (OBR 9.02(a); rules-spec §11).
            assert_eq!(t.pa, t.ab + t.bb + t.hbp + t.sf + t.sh, "{what}");
            assert_eq!(t.bbe, t.gb + t.ld + t.fb + t.pu, "{what}");
            assert!(t.swings >= t.whiffs && t.pitches >= t.swings && t.zone >= t.zone_swings && t.swings == t.zone_swings + t.chases, "{what}: {t:?}");
            // The splits of one kind add up to the total, for what belongs to a plate appearance.
            let pa_part = |l: &BatLine| [l.pa, l.ab, l.h, l.d2, l.d3, l.hr, l.rbi, l.bb, l.k, l.hbp, l.sf, l.pitches, l.swings, l.bbe, l.ev_dms];
            let sum = |a: PaSplit, c: PaSplit| {
                let (p, q) = (pa_part(&x.lines[a as usize]), pa_part(&x.lines[c as usize]));
                core::array::from_fn::<u32, 15, _>(|i| p[i] + q[i])
            };
            assert_eq!(sum(PaSplit::BasesEmpty, PaSplit::MenOn), pa_part(t), "{what}");
            if x.who.bats != '?' {
                assert_eq!(sum(PaSplit::VsLeft, PaSplit::VsRight), pa_part(t), "{what}");
            }
            for k in 1..PA_SPLITS {
                assert!(x.lines[k].pa <= t.pa && x.lines[k].g == 0 && x.lines[k].r == 0, "{what}");
            }
            assert!(x.lines[PaSplit::ScoringTwoOut as usize].pa <= x.lines[PaSplit::Scoring as usize].pa && x.lines[PaSplit::Loaded as usize].pa <= x.lines[PaSplit::Scoring as usize].pa);
        }
        // The side's batting totals are the box score's team line.
        let (t, team) = (book.batting_total(), &b.teams[side]);
        assert_eq!([t.pa, t.ab, t.r, t.h, t.hr, t.rbi, t.bb, t.k, t.hbp, t.sf, t.pitches], [team.pa, team.ab, team.runs, team.h, team.hr, team.rbi, team.bb, team.k, team.hbp, team.sf, team.pitches_seen], "{what}: side {side} totals");
        assert_eq!(book.runs, team.runs, "{what}");
        // The other side's pitchers faced exactly these batters.
        let p: PitLine = g.sides[1 - side].pitching_total();
        assert_eq!([p.bf, p.ab, p.h, p.d2, p.d3, p.hr, p.r, p.bb, p.k, p.hbp, p.sf, p.pitches], [t.pa, t.ab, t.h, t.d2, t.d3, t.hr, t.r, t.bb, t.k, t.hbp, t.sf, t.pitches], "{what}: side {side} against its pitchers");
        assert_eq!(p.outs, b.outs_by_half.iter().skip(side).step_by(2).sum::<u32>(), "{what}: outs");
        assert_eq!(p.er, p.r, "{what}: every run is earned until the scorer rules errors");
        // A pitcher's splits have their outs and their runs, so a split has an ERA and a WHIP:
        // bases empty and men on add up to the total, and so do the two sides of the plate.
        for x in &g.sides[1 - side].pitchers {
            let part = |a: PaSplit, c: PaSplit| {
                let (p, q) = (&x.lines[a as usize], &x.lines[c as usize]);
                [p.outs + q.outs, p.r + q.r, p.er + q.er, p.bf + q.bf, p.h + q.h, p.bb + q.bb]
            };
            let t = &x.lines[0];
            let total = [t.outs, t.r, t.er, t.bf, t.h, t.bb];
            // Runs charged to a pitcher after he left (an inherited runner) are in his total
            // alone (their plate appearance is the next pitcher's): with relievers, a split's
            // runs are at most the total's. Everything else adds up.
            let one = g.sides[1 - side].pitchers.len() == 1;
            let same = |mine: [u32; 6], what2: &str| {
                for (k, (m, t)) in mine.iter().zip(total).enumerate() {
                    let runs = k == 1 || k == 2;
                    assert!(if runs && !one { *m <= t } else { *m == t }, "{what}: pitching splits by {what2}: {mine:?} against {total:?}");
                }
            };
            same(part(PaSplit::BasesEmpty, PaSplit::MenOn), "bases");
            if g.sides[side].batters.iter().all(|b| b.who.bats != '?') && x.who.throws != '?' {
                same(part(PaSplit::VsLeft, PaSplit::VsRight), "side");
            }
            // (A pitcher who is relieved early, or comes in with men on, can get all his outs with men on.)
            assert!(!one || x.lines[PaSplit::BasesEmpty as usize].outs > 0 || t.outs == 0, "{what}");
        }
        assert_eq!((p.sb, p.cs), (t.sb, t.cs), "{what}");
        assert!(p.strikes <= p.pitches && p.fbv_n <= p.pitches);
        // Pitchers in the box score's order, with the box score's pitch counts.
        let own = &g.sides[side].pitchers;
        assert_eq!(own.len(), b.pitching[side].len(), "{what}");
        for (x, l) in own.iter().zip(&b.pitching[side]) {
            assert_eq!((x.who.player_id, x.lines[0].pitches), (l.player_id, l.pitches), "{what}");
            // The same decisions as the scorer's, and the same batters faced, outs and runs.
            let t = &x.lines[0];
            assert_eq!([t.w, t.l, t.sv, t.hld, t.gs], [(l.decision == 'W') as u32, (l.decision == 'L') as u32, (l.decision == 'S') as u32, l.hold as u32, l.starter as u32], "{what}: decisions of {}", l.name);
            assert_eq!([t.bf, t.outs, t.r, t.bb, t.k, t.h], [l.bf, l.outs, l.r, l.bb, l.k, l.h], "{what}: line of {}", l.name);
        }
        // Fielders: a position has one man in the field at a time, so the lines of one
        // position (a substitute has his own) together have every ball in play and every out
        // of the side. Plays are no more than the outs that were not strikeouts, and the
        // catcher has the steals against the side.
        let f = &g.sides[1 - side].fielders;
        if !f.is_empty() {
            assert!(f.len() >= 9, "{what}");
            assert_eq!(f.iter().filter(|x| x.line.gs == 1).count(), 9, "{what}: nine start");
            let at = |pos: u8| f.iter().filter(move |x| x.who.position == pos);
            let bip = at(1).map(|x| x.line.bip).sum::<u32>();
            for pos in 1..=9 {
                assert_eq!(at(pos).map(|x| x.line.bip).sum::<u32>(), bip, "{what}: position {pos}");
                assert_eq!(at(pos).map(|x| x.line.outs).sum::<u32>(), p.outs, "{what}: position {pos}");
                assert_eq!(at(pos).map(|x| x.line.opp.iter().sum::<u32>()).sum::<u32>(), bip, "{what}");
            }
            assert!(f.iter().all(|x| x.line.made.iter().sum::<u32>() == x.line.plays), "{what}");
            let plays: u32 = f.iter().map(|x| x.line.plays).sum();
            assert!(plays <= p.outs - p.k && bip >= plays, "{what}: {plays} plays, {} outs, {} strikeouts", p.outs, p.k);
            assert_eq!((at(2).map(|x| x.line.sb).sum::<u32>(), at(2).map(|x| x.line.cs).sum::<u32>()), (t.sb, t.cs), "{what}");
        }
    }
    if let Some((a, h)) = b.final_score {
        assert!(g.finished, "{what}");
        assert_eq!((g.sides[0].runs, g.sides[1].runs), (a, h), "{what}");
        // One win and one loss, to pitchers of the right sides; with one pitcher a side he
        // has a complete game.
        let (win, lose) = if a > h { (0, 1) } else { (1, 0) };
        if a != h {
            assert_eq!(g.sides[win].pitching_total().w, 1, "{what}");
            assert_eq!(g.sides[lose].pitching_total().l, 1, "{what}");
            assert_eq!(g.sides[win].pitching_total().l + g.sides[lose].pitching_total().w, 0, "{what}");
        }
        for s in &g.sides {
            if s.pitchers.len() == 1 {
                assert_eq!((s.pitchers[0].lines[0].g, s.pitchers[0].lines[0].gs, s.pitchers[0].lines[0].cg), (1, 1, 1), "{what}");
            }
        }
    }
    assert_eq!(g.innings, b.innings, "{what}");
    assert_eq!(g.base_mismatches, 0, "{what}: the runners this reader tracks are the runners the scorer's evidence lists");
    // The run environment: every plate appearance of a finished half-inning is a visit and
    // an event. A half-inning that a walk-off cut short is left out of both, whole (spec §4),
    // so the two tables are made from the same plate appearances.
    let pa: u32 = b.teams.iter().map(|t| t.pa).sum();
    let visits: u32 = g.env.re_n.iter().sum();
    let events: u32 = g.env.ev_n[..7].iter().sum();
    assert!(visits <= pa && pa - visits <= 12 && events == visits, "{what}: {pa} plate appearances, {visits} visits, {events} events");
    for e in 0..7 {
        assert_eq!(g.env.ev_start[e].iter().sum::<u32>(), g.env.ev_n[e], "{what}");
    }
    let walk_off = b.final_score.is_some() && b.outs_by_half.last().is_some_and(|o| *o < 3);
    assert_eq!(visits == pa, !walk_off || !g.finished, "{what}: only a walk-off leaves plate appearances out");
}

/// The three logs kept as fixtures (written by earlier builds; a log from before the roster
/// carried a fielder's id still reads).
#[test]
fn fixture_logs_match_the_box_score() {
    for name in ["game_3", "game_7", "game_1001"] {
        let bytes = std::fs::read(format!("{}/tests/fixtures/{name}.bblog", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let (g, b) = (game_book(&bytes).unwrap(), box_score(&bytes).unwrap());
        check_against_box(&g, &b, name);
    }
}

/// Sixty fresh games: every counting statistic of the engine equals the official scorer's.
#[test]
fn counting_statistics_match_the_official_scorer() {
    let logs = games(4000, 60);
    let mut steals = 0;
    for (i, log) in logs.iter().enumerate() {
        let (g, b) = (game_book(log).unwrap(), box_score(log).unwrap());
        check_against_box(&g, &b, &format!("game {i}"));
        for side in 0..2 {
            let t = &b.teams[side];
            let bat = g.sides[side].batting_total();
            let pit = g.sides[1 - side].pitching_total();
            assert_eq!((t.sb, t.cs, t.picked_off), (bat.sb, bat.cs, bat.picked_off), "game {i}");
            assert_eq!((t.sb, t.cs, t.picked_off), (pit.sb, pit.cs, pit.pickoffs), "game {i}");
        }
        steals += g.sides.iter().map(|s| s.batting_total().sb + s.batting_total().cs).sum::<u32>();
        // The same log gives the same book.
        assert_eq!(g, game_book(log).unwrap());
    }
    assert!(steals > 0, "sixty games with no steal attempt: the steal counting is not exercised");
}

/// The live view: a game in progress reads like a finished one, pitch by pitch, and its
/// lines grow into the final lines.
#[test]
fn a_game_in_progress_reads_as_it_goes() {
    let mut game = Game::new(4242, false);
    let mut plays = 0u32;
    let mut last_pa = 0;
    while !game.finished() {
        if game.step_pickoff().is_some() {
            plays += 1;
            continue;
        }
        if game.step_pitch().is_none() {
            break;
        }
        plays += 1;
        if plays.is_multiple_of(25) {
            let part = game_book(&game.log_through(plays)).unwrap();
            assert!(!part.finished);
            assert!(part.outs <= 3 && part.bases <= 7 && part.batting <= 1);
            let pa: u32 = part.sides.iter().map(|s| s.batting_total().pa).sum();
            assert!(pa >= last_pa);
            last_pa = pa;
            let pitches: u32 = part.sides.iter().map(|s| s.pitching_total().pitches).sum();
            let log = game.log_through(plays);
            let records = bb_schema::log::read(&log).unwrap();
            let throws = records.plays.iter().filter(|p| p.events().unwrap().iter().any(|e| e.body_as_throw().is_some())).count();
            assert_eq!(pitches + throws as u32, plays);
            assert_eq!(part.sides[0].pitching_total().w + part.sides[1].pitching_total().w, 0, "no decision before the game ends");
        }
    }
    let whole = game.finish();
    let done = game_book(&whole.log).unwrap();
    assert!(done.finished);
    assert_eq!((done.sides[0].runs as u16, done.sides[1].runs as u16), (whole.runs[0], whole.runs[1]));
}
