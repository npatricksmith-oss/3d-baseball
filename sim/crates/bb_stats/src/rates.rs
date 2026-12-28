//! Rate and advanced statistics, computed from stat lines and a league's own constants
//! (stats-engine-spec §3, §4).
//!
//! Nothing here is stored. A league's constants ([`Constants`]) are computed from that
//! league's totals and its run environment ([`RunEnv`], counted from the game logs): the run
//! expectancy of the 24 base-out states, the run value of each event, the wOBA weights and
//! scale, the FIP constant and the runs a win costs. A league that scores differently from
//! MLB gets its own numbers.
//!
//! Sources: [S] a published definition or method, [E] an estimate (a named number here).

use crate::line::{BUCKETS, BatLine, FldLine, PitLine, read_counts, write_counts};

/// The events that have a run value: an out made at the plate, a walk, a hit batter, the four
/// hits, a stolen base, a caught stealing, an extra base taken and an out on the bases (the
/// last two: `crate::running`). **Append-only** (stored by number).
pub const EVENTS: usize = 11;
pub const EV_OUT: usize = 0;
pub const EV_BB: usize = 1;
pub const EV_HBP: usize = 2;
pub const EV_1B: usize = 3;
pub const EV_2B: usize = 4;
pub const EV_3B: usize = 5;
pub const EV_HR: usize = 6;
pub const EV_SB: usize = 7;
pub const EV_CS: usize = 8;
pub const EV_XB: usize = 9;
pub const EV_OOB: usize = 10;
/// The events of a run environment stored before the last two were counted.
const FIRST_EVENTS: usize = 9;

/// A base-out state: `outs * 8 + bases`, bases bit 0 first base, bit 1 second, bit 2 third.
pub fn state(outs: u32, bases: u8) -> usize {
    (outs.min(2) * 8) as usize + (bases & 7) as usize
}

/// Run expectancy of the 24 base-out states in MLB, 2010 to 2015 [S: Tango, "Run Expectancy
/// Matrix, 2010-2015", tangotiger.com/re24.html]. The start value of a league with few games:
/// scaled to the league's own scoring, then outweighed by the league's own counts.
pub const MLB_RE: [f64; 24] = [
    0.481, 0.859, 1.100, 1.437, 1.350, 1.784, 1.964, 2.292, //
    0.254, 0.509, 0.664, 0.884, 0.950, 1.130, 1.376, 1.541, //
    0.098, 0.224, 0.319, 0.429, 0.353, 0.478, 0.580, 0.752,
];
/// Run values of the events in MLB, runs above an average plate appearance [S: Tango,
/// Lichtman and Dolphin, "The Book" (2007), table of linear weights; FanGraphs library,
/// "Linear Weights"]. Start values, as `MLB_RE`. The last two are made from `MLB_RE` [D]: an
/// extra base is worth 0.21 runs from first to third on a single, 0.40 from second to home and
/// 0.39 from first to home on a double (the mean of the three out counts), weighed by how often
/// MLB took each in 2024; an out on the bases costs 0.41 to 0.89 the same way.
pub const MLB_LW: [f64; EVENTS] = [
    -0.27, 0.31, 0.34, 0.47, 0.77, 1.04, 1.40, 0.20, -0.42, 0.32, -0.65,
];
/// A state's run expectancy counts the league's visits against this many visits of the scaled
/// MLB table [E].
pub const RE_PRIOR_VISITS: f64 = 50.0;
/// An event's run value counts the league's events against this many events at the scaled
/// MLB value [E].
pub const LW_PRIOR_EVENTS: f64 = 100.0;
/// Wins above replacement in a 2,430-game season, and the hitters' share [S: FanGraphs
/// library, "Replacement Level" (the unified level of 2013): 1,000 wins, 57% to position
/// players]. They set the replacement level per plate appearance and per inning.
pub const WAR_PER_GAME: f64 = 1000.0 / 2430.0;
pub const WAR_HITTER_SHARE: f64 = 0.57;
/// Plate appearances of the two sides in an MLB game [S: MLB 2015-2024, about 38 a side].
pub const PA_PER_GAME: f64 = 76.0;
/// Positional adjustment, runs for 1,458 defensive innings [S: FanGraphs library, "Positional
/// Adjustment"]. Index: position 1 to 9 (pitcher 0), 10 the designated hitter.
pub const POSITION_RUNS: [f64; 11] = [0.0, 0.0, 12.5, -12.5, 2.5, 2.5, 7.5, -7.5, 2.5, -7.5, -17.5];
/// Defensive outs of a full season at a position (1,458 innings).
pub const FULL_SEASON_OUTS: f64 = 4374.0;

/// A league's run environment: counts from the logs that the constants are made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunEnv {
    /// Plate appearances that began in each state, and the runs that scored from then to the
    /// end of the half-inning. A half that ended on a walk-off is left out (it was cut short).
    pub re_n: [u32; 24],
    pub re_runs: [u32; 24],
    /// Each event: how many, the runs that scored on them, the state before and the state
    /// after (an event that made the third out has no state after).
    pub ev_n: [u32; EVENTS],
    pub ev_runs: [u32; EVENTS],
    pub ev_start: [[u32; 24]; EVENTS],
    pub ev_end: [[u32; 24]; EVENTS],
}

impl Default for RunEnv {
    fn default() -> Self {
        Self { re_n: [0; 24], re_runs: [0; 24], ev_n: [0; EVENTS], ev_runs: [0; EVENTS], ev_start: [[0; 24]; EVENTS], ev_end: [[0; 24]; EVENTS] }
    }
}

impl RunEnv {
    pub fn add(&mut self, o: &RunEnv) {
        for s in 0..24 {
            self.re_n[s] += o.re_n[s];
            self.re_runs[s] += o.re_runs[s];
        }
        for e in 0..EVENTS {
            self.ev_n[e] += o.ev_n[e];
            self.ev_runs[e] += o.ev_runs[e];
            for s in 0..24 {
                self.ev_start[e][s] += o.ev_start[e][s];
                self.ev_end[e][s] += o.ev_end[e][s];
            }
        }
    }

    /// Take out counts that were added before.
    pub fn take(&mut self, o: &RunEnv) {
        for s in 0..24 {
            self.re_n[s] -= o.re_n[s];
            self.re_runs[s] -= o.re_runs[s];
        }
        for e in 0..EVENTS {
            self.ev_n[e] -= o.ev_n[e];
            self.ev_runs[e] -= o.ev_runs[e];
            for s in 0..24 {
                self.ev_start[e][s] -= o.ev_start[e][s];
                self.ev_end[e][s] -= o.ev_end[e][s];
            }
        }
    }

    /// Count one change of state that was `n` events of a kind (two for a double steal):
    /// `end` is `None` when it made the third out.
    pub fn event(&mut self, e: usize, n: u32, start: usize, end: Option<usize>, runs: u32) {
        self.ev_n[e] += n;
        self.ev_runs[e] += runs;
        self.ev_start[e][start] += 1;
        if let Some(s) = end {
            self.ev_end[e][s] += 1;
        }
    }

    pub fn values(&self) -> Vec<u32> {
        let mut v = Vec::with_capacity(48 + EVENTS * 50);
        v.extend_from_slice(&self.re_n);
        v.extend_from_slice(&self.re_runs);
        // The first events, then those added later: a stored environment with none of the later
        // ones keeps its bytes.
        for events in [0..FIRST_EVENTS, FIRST_EVENTS..EVENTS] {
            if events.start > 0 && self.ev_n[events.clone()].iter().all(|n| *n == 0) {
                break;
            }
            v.extend_from_slice(&self.ev_n[events.clone()]);
            v.extend_from_slice(&self.ev_runs[events.clone()]);
            let (start, end) = (&self.ev_start[events.clone()], &self.ev_end[events]);
            start.iter().chain(end).for_each(|a| v.extend_from_slice(a));
        }
        v
    }

    pub fn from_values(v: &[u32]) -> Self {
        let at = |i: usize| v.get(i).copied().unwrap_or(0);
        // Where the events of `e`'s group begin, how many it has, and `e`'s place in it.
        let group = |e: usize| {
            if e < FIRST_EVENTS {
                (48, FIRST_EVENTS, e)
            } else {
                (
                    48 + 50 * FIRST_EVENTS,
                    EVENTS - FIRST_EVENTS,
                    e - FIRST_EVENTS,
                )
            }
        };
        let count = |e: usize, table: usize| {
            let (base, n, i) = group(e);
            at(base + table * n + i)
        };
        let states = |e: usize, table: usize| {
            let (base, n, i) = group(e);
            core::array::from_fn(|s| at(base + 2 * n + (table * n + i) * 24 + s))
        };
        Self {
            re_n: core::array::from_fn(at),
            re_runs: core::array::from_fn(|i| at(24 + i)),
            ev_n: core::array::from_fn(|e| count(e, 0)),
            ev_runs: core::array::from_fn(|e| count(e, 1)),
            ev_start: core::array::from_fn(|e| states(e, 0)),
            ev_end: core::array::from_fn(|e| states(e, 1)),
        }
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        write_counts(out, &self.values());
    }

    pub fn read(b: &mut &[u8]) -> Option<Self> {
        Some(Self::from_values(&read_counts(b)?))
    }
}

/// A league's constants for one season at one level, computed from the league itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Constants {
    /// League batting and pitching totals the constants were made from.
    pub bat: BatLine,
    pub pit: PitLine,
    pub avg: f64,
    pub obp: f64,
    pub slg: f64,
    /// Runs for each plate appearance and for each out.
    pub r_pa: f64,
    pub r_out: f64,
    /// Runs allowed and earned runs for nine innings.
    pub ra9: f64,
    pub era: f64,
    /// Run expectancy of the 24 states.
    pub re: [f64; 24],
    /// Run value of each event, runs above an average plate appearance.
    pub lw: [f64; EVENTS],
    /// wOBA weights of a walk, a hit batter and the four hits (index as the events; an out
    /// is 0), and the scale that puts league wOBA on league OBP.
    pub woba_w: [f64; EVENTS],
    pub woba_scale: f64,
    pub woba: f64,
    /// FIP constant: league FIP equals league ERA.
    pub fip_c: f64,
    /// Runs a win costs.
    pub rpw: f64,
    /// Runs above an out that a play on a ball in play is worth (the average hit on a ball
    /// in play against an out).
    pub play_runs: f64,
    /// The league's stolen-base runs for each time on first (a hit to first, a walk or a hit
    /// batter): what an average runner adds.
    pub sb_rate: f64,
    /// The league's runs from extra bases taken and outs on the bases, for each chance: what an
    /// average runner adds.
    pub xb_rate: f64,
    /// The park these constants are read in: how many runs score in the games of the player's
    /// club for each run in an average club's (1 is average). It is 1 until the caller sets it.
    pub park: f64,
    /// For each position 1 to 9 and each batted-ball bucket: the share of balls in play on
    /// which the fielder there made the play.
    pub range: [[f64; BUCKETS]; 10],
    /// Replacement level: runs under average for each plate appearance and for each out
    /// pitched.
    pub repl_pa: f64,
    pub repl_out: f64,
    /// League adjustment, runs for each plate appearance [S: FanGraphs library, "WAR for
    /// Position Players", league adjustment]: it makes the league's hitters sum to zero runs
    /// above average after the positional adjustment (the adjustments of a full lineup with a
    /// designated hitter do not sum to zero). 0 until the caller sets it from the league's
    /// players ([`league_adjustment`]).
    pub league_adj_pa: f64,
    /// The outs of these games name who made them ([`CREDITED_SHARE`]), so putouts, assists and
    /// errors count. Games from before the log had that do not.
    pub credited: bool,
}

/// The share of a league's outs that must name who made them for its putouts, assists and errors
/// to count. Games from before the log named him name nobody for most outs. Not every out:
/// the games of 27 and 28 December 2026 named nobody for a bunt that went foul for the third
/// strike (a few outs a season), and one such out must not cost a season its fielding numbers.
pub const CREDITED_SHARE: f64 = 0.999;

fn div(a: f64, b: f64) -> f64 {
    if b > 0.0 { a / b } else { 0.0 }
}

impl Constants {
    /// `fld`: the league's fielding totals by position (index 1 to 9).
    pub fn new(env: &RunEnv, bat: &BatLine, pit: &PitLine, fld: &[FldLine; 10]) -> Constants {
        let pa = bat.pa as f64;
        let outs = pit.outs as f64;
        let runs = bat.r as f64;
        // Run expectancy: the league's counts, started from the MLB table at the league's level.
        let level = div(env.re_runs[0] as f64, env.re_n[0] as f64);
        // (A league with visits but no run yet has no level of its own: the MLB table as it
        // is, not a table of zeros.)
        let scale = if env.re_runs[0] > 0 { level / MLB_RE[0] } else { 1.0 };
        let re: [f64; 24] = core::array::from_fn(|s| (env.re_runs[s] as f64 + RE_PRIOR_VISITS * MLB_RE[s] * scale) / (env.re_n[s] as f64 + RE_PRIOR_VISITS));
        // Run value of an event: runs scored on it plus the change in run expectancy.
        let lw: [f64; EVENTS] = core::array::from_fn(|e| {
            let n = env.ev_n[e] as f64;
            let change: f64 = (0..24).map(|s| (env.ev_end[e][s] as f64 - env.ev_start[e][s] as f64) * re[s]).sum();
            (env.ev_runs[e] as f64 + change + LW_PRIOR_EVENTS * MLB_LW[e] * scale) / (n + LW_PRIOR_EVENTS)
        });
        let mut woba_w = [0.0; EVENTS];
        for e in [EV_BB, EV_HBP, EV_1B, EV_2B, EV_3B, EV_HR] {
            woba_w[e] = lw[e] - lw[EV_OUT];
        }
        let obp = obp(bat);
        let raw = woba_with(bat, &woba_w);
        let woba_scale = if raw > 0.0 { obp / raw } else { 1.0 };
        woba_w.iter_mut().for_each(|w| *w *= woba_scale);
        let ip = outs / 3.0;
        let era = div(9.0 * pit.er as f64, ip);
        let ra9 = div(9.0 * pit.r as f64, ip);
        let fip_c = era - div(fip_core(pit), ip);
        // Runs a win costs [S: Tango's rule, as FanGraphs uses it: 9 x (runs an inning) x 1.5 + 3].
        let rpw = 9.0 * div(pit.r as f64, ip) * 1.5 + 3.0;
        let rpw = if ip > 0.0 { rpw } else { 10.0 };
        // A play on a ball in play: the average hit that stays in the park, against an out.
        let singles = (bat.h - bat.d2 - bat.d3 - bat.hr) as f64;
        let in_park = singles + bat.d2 as f64 + bat.d3 as f64;
        let play_runs = if in_park > 0.0 { (singles * lw[EV_1B] + bat.d2 as f64 * lw[EV_2B] + bat.d3 as f64 * lw[EV_3B]) / in_park - lw[EV_OUT] } else { MLB_LW[EV_1B] - MLB_LW[EV_OUT] };
        let on_first = singles + (bat.bb - bat.ibb.min(bat.bb)) as f64 + bat.hbp as f64;
        let sb_rate = div(bat.sb as f64 * lw[EV_SB] + bat.cs as f64 * lw[EV_CS], on_first);
        let xb_rate = div(running_out(bat, &lw), bat.xb_chances as f64);
        let range = core::array::from_fn(|p| core::array::from_fn(|b| div(fld[p].made[b] as f64, fld[p].opp[b] as f64)));
        // Replacement level [S: FanGraphs]: the league's wins above replacement, shared by
        // playing time. A game has `PA_PER_GAME` plate appearances and 54 outs.
        let repl_pa = WAR_PER_GAME * WAR_HITTER_SHARE / PA_PER_GAME * rpw;
        let putouts = f64::from(fld.iter().map(|f| f.putouts).sum::<u32>());
        let credited = pit.outs > 0 && putouts <= outs && putouts >= CREDITED_SHARE * outs;
        let repl_out = WAR_PER_GAME * (1.0 - WAR_HITTER_SHARE) / 54.0 * rpw;
        Constants {
            bat: *bat,
            pit: *pit,
            avg: avg(bat),
            obp,
            slg: slg(bat),
            r_pa: div(runs, pa),
            r_out: div(runs, outs),
            ra9,
            era,
            re,
            lw,
            woba_w,
            woba_scale,
            woba: obp,
            fip_c,
            rpw,
            play_runs,
            sb_rate,
            xb_rate,
            park: 1.0,
            range,
            repl_pa,
            repl_out,
            league_adj_pa: 0.0,
            credited,
        }
    }
}

// ---- batting ---------------------------------------------------------------------------------

pub fn singles(b: &BatLine) -> u32 {
    b.h - b.d2 - b.d3 - b.hr
}
pub fn total_bases(b: &BatLine) -> u32 {
    b.h + b.d2 + 2 * b.d3 + 3 * b.hr
}
pub fn avg(b: &BatLine) -> f64 {
    div(b.h as f64, b.ab as f64)
}
/// OBR 9.21(f): (H + BB + HBP) / (AB + BB + HBP + SF).
pub fn obp(b: &BatLine) -> f64 {
    div((b.h + b.bb + b.hbp) as f64, (b.ab + b.bb + b.hbp + b.sf) as f64)
}
pub fn slg(b: &BatLine) -> f64 {
    div(total_bases(b) as f64, b.ab as f64)
}
pub fn ops(b: &BatLine) -> f64 {
    obp(b) + slg(b)
}
/// Isolated power: SLG - AVG.
pub fn iso(b: &BatLine) -> f64 {
    slg(b) - avg(b)
}
/// Batting average on balls in play: (H - HR) / (AB - K - HR + SF).
pub fn babip(b: &BatLine) -> f64 {
    div((b.h - b.hr) as f64, (b.ab + b.sf) as f64 - (b.k + b.hr) as f64)
}
pub fn k_pct(b: &BatLine) -> f64 {
    div(b.k as f64, b.pa as f64)
}
pub fn bb_pct(b: &BatLine) -> f64 {
    div(b.bb as f64, b.pa as f64)
}

fn woba_with(b: &BatLine, w: &[f64; EVENTS]) -> f64 {
    let ubb = (b.bb - b.ibb.min(b.bb)) as f64;
    let num = w[EV_BB] * ubb + w[EV_HBP] * b.hbp as f64 + w[EV_1B] * singles(b) as f64 + w[EV_2B] * b.d2 as f64 + w[EV_3B] * b.d3 as f64 + w[EV_HR] * b.hr as f64;
    div(num, woba_pa(b))
}

/// Weighted on-base average [S: Tango, "The Book"; FanGraphs library, "wOBA"]: each way of
/// reaching base weighed by its run value in this league, on the scale of OBP.
pub fn woba(b: &BatLine, c: &Constants) -> f64 {
    woba_with(b, &c.woba_w)
}
/// Batting runs above the league's average hitter: (wOBA - league wOBA) / scale x PA.
pub fn wraa(b: &BatLine, c: &Constants) -> f64 {
    (woba(b, c) - c.woba) / c.woba_scale * b.pa as f64
}
/// Runs created: wRAA plus the league's runs for his plate appearances.
pub fn wrc(b: &BatLine, c: &Constants) -> f64 {
    wraa(b, c) + c.r_pa * b.pa as f64
}
/// wRC+ [S: FanGraphs library, "wRC+"]: his runs created for each plate appearance against
/// the league's, 100 is average, in the park of `c`.
pub fn wrc_plus(b: &BatLine, c: &Constants) -> f64 {
    if b.pa == 0 || c.r_pa <= 0.0 {
        return 0.0;
    }
    100.0 * wrc_park(b, c) / (c.r_pa * b.pa as f64)
}
/// The top of wRC+: his runs created with the park taken out, wRAA + (2 - PF) x lgR/PA x PA.
/// A career's wRC+ is the sum of these over the sum of the league's runs for his plate
/// appearances, season by season.
pub fn wrc_park(b: &BatLine, c: &Constants) -> f64 {
    park_wraa(b, c) + c.r_pa * b.pa as f64
}
/// His batting runs with the park taken out [S: FanGraphs library, "WAR for Position Players":
/// wRAA + (lgR/PA - PF x lgR/PA) x PA].
pub fn park_wraa(b: &BatLine, c: &Constants) -> f64 {
    wraa(b, c) + (1.0 - c.park) * c.r_pa * b.pa as f64
}
/// The plate appearances wOBA is taken over: AB + BB - IBB + SF + HBP.
pub fn woba_pa(b: &BatLine) -> f64 {
    (b.ab + b.bb + b.sf + b.hbp) as f64 - b.ibb.min(b.bb) as f64
}
/// OPS+ [S: Baseball-Reference, "OPS+": 100 x (OBP / *lgOBP + SLG / *lgSLG - 1), the league's
/// OBP and SLG adjusted to the player's park]. The park's one run factor adjusts both [E], so:
/// 100 x ((OBP / lgOBP + SLG / lgSLG) / park factor - 1).
pub fn ops_plus(b: &BatLine, c: &Constants) -> f64 {
    ops_plus_of(obp(b), slg(b), b.pa, c.obp, c.slg, c.park)
}
/// The same from the rates and the league's (a career: the league's weighed by his seasons).
pub fn ops_plus_of(obp: f64, slg: f64, pa: u32, lg_obp: f64, lg_slg: f64, pf: f64) -> f64 {
    if pa == 0 || lg_obp <= 0.0 || lg_slg <= 0.0 || pf <= 0.0 {
        return 0.0;
    }
    100.0 * ((obp / lg_obp + slg / lg_slg) / pf - 1.0)
}
/// Stolen-base runs above the average runner [S: FanGraphs library, "wSB"].
pub fn sb_runs(b: &BatLine, c: &Constants) -> f64 {
    let on_first = (singles(b) + b.bb - b.ibb.min(b.bb) + b.hbp) as f64;
    b.sb as f64 * c.lw[EV_SB] + b.cs as f64 * c.lw[EV_CS] - c.sb_rate * on_first
}
/// The runs of a line's extra bases taken and outs on the bases, not against an average.
fn running_out(b: &BatLine, lw: &[f64; EVENTS]) -> f64 {
    b.xb_taken as f64 * lw[EV_XB] + b.outs_on_bases as f64 * lw[EV_OOB]
}
/// Runs above the average runner from extra bases on hits and outs on the bases, after the
/// pattern of the stolen-base runs (what FanGraphs calls UBR is made from other data).
pub fn extra_base_runs(b: &BatLine, c: &Constants) -> f64 {
    running_out(b, &c.lw) - c.xb_rate * b.xb_chances as f64
}
/// Baserunning runs above the average runner: steals, extra bases and outs on the bases.
pub fn baserunning_runs(b: &BatLine, c: &Constants) -> f64 {
    sb_runs(b, c) + extra_base_runs(b, c)
}
/// Extra bases taken for each hundred chances (Baseball-Reference's XBT%). Not a number
/// without a chance.
pub fn xbt_pct(b: &BatLine) -> f64 {
    100.0 * b.xb_taken as f64 / b.xb_chances as f64
}
pub fn avg_exit_mph(bbe: u32, ev_dms: u32) -> f64 {
    div(ev_dms as f64 / 10.0, bbe as f64) / 0.44704
}

// ---- pitching --------------------------------------------------------------------------------

pub fn innings(p: &PitLine) -> f64 {
    p.outs as f64 / 3.0
}
/// Innings as a box score prints them: 7.1 is seven innings and one out.
pub fn innings_text(outs: u32) -> String {
    format!("{}.{}", outs / 3, outs % 3)
}
/// A number for each inning pitched. A pitcher who got nobody out has no innings: the rate
/// is infinite if he gave anything up (it ranks last where low is best, and prints "inf",
/// as Baseball-Reference shows it), and not a number if he did not (he has no rate).
fn per_inning(x: f64, p: &PitLine) -> f64 {
    if p.outs > 0 {
        x / innings(p)
    } else if x > 0.0 {
        f64::INFINITY
    } else {
        f64::NAN
    }
}
pub fn era(p: &PitLine) -> f64 {
    per_inning(9.0 * p.er as f64, p)
}
pub fn ra9(p: &PitLine) -> f64 {
    per_inning(9.0 * p.r as f64, p)
}
pub fn whip(p: &PitLine) -> f64 {
    per_inning((p.bb + p.h) as f64, p)
}
pub fn per9(x: u32, p: &PitLine) -> f64 {
    per_inning(9.0 * x as f64, p)
}
/// The part of FIP that is the pitcher's own: 13 HR + 3 (BB - IBB + HBP) - 2 K [S: Tango's
/// FIP leaves intentional walks out].
pub fn fip_core(p: &PitLine) -> f64 {
    13.0 * p.hr as f64 + 3.0 * (p.bb - p.ibb.min(p.bb) + p.hbp) as f64 - 2.0 * p.k as f64
}
/// Fielding-independent pitching [S: Tango; FanGraphs library, "FIP"]:
/// (13 HR + 3 (BB - IBB + HBP) - 2 K) / IP + the league's constant. No innings: as [`era`].
pub fn fip(p: &PitLine, c: &Constants) -> f64 {
    if p.outs > 0 {
        fip_core(p) / innings(p) + c.fip_c
    } else if fip_core(p) > 0.0 {
        f64::INFINITY
    } else {
        f64::NAN
    }
}
/// ERA+ [S: Baseball-Reference]: 100 x league ERA x park factor / ERA. A pitcher with innings
/// and no earned run is infinitely better than the league (he ranks first); an infinite ERA
/// gives 0; no innings and no earned run, no number.
pub fn era_plus(p: &PitLine, c: &Constants) -> f64 {
    era_plus_of(era(p), c.era, c.park)
}
/// The same from an ERA and the league's (a career: the league's weighed by his seasons).
pub fn era_plus_of(era: f64, lg_era: f64, pf: f64) -> f64 {
    if era.is_nan() {
        f64::NAN
    } else if era > 0.0 {
        100.0 * lg_era * pf / era
    } else {
        f64::INFINITY
    }
}
/// Runs a pitcher kept off the board by his FIP, against the league's ERA in his park for his
/// outs: (PF x lgERA - FIP) / 27 x outs (the one run factor for FIP too [E]), written so that it needs no innings (a pitcher who got nobody
/// out is charged his home runs and walks all the same).
pub fn fip_runs_saved(p: &PitLine, c: &Constants) -> f64 {
    (c.park * c.era - c.fip_c) / 27.0 * p.outs as f64 - fip_core(p) / 9.0
}
pub fn opp_avg(p: &PitLine) -> f64 {
    div(p.h as f64, p.ab as f64)
}
pub fn opp_babip(p: &PitLine) -> f64 {
    div((p.h - p.hr) as f64, (p.ab + p.sf) as f64 - (p.k + p.hr) as f64)
}
pub fn fastball_mph(p: &PitLine) -> f64 {
    div(p.fbv_dms as f64 / 10.0, p.fbv_n as f64) / 0.44704
}

// ---- fielding --------------------------------------------------------------------------------

/// Putouts and assists for each chance: his putouts, assists and errors (OBR 9.21(d)). Not a
/// number without a chance.
pub fn fielding_pct(f: &FldLine) -> f64 {
    let made = f64::from(f.putouts + f.assists);
    made / (made + f64::from(f.errors))
}
/// The plays an average fielder at `position` makes on the balls this fielder saw.
pub fn expected_plays(f: &FldLine, position: u8, c: &Constants) -> f64 {
    let rates = &c.range[(position as usize).min(9)];
    (0..BUCKETS).map(|b| rates[b] * f.opp[b] as f64).sum()
}
/// Range runs: plays above the average fielder of his position on the same batted balls,
/// each worth the league's runs between a hit in play and an out (a DRS-style number, from
/// who handled each ball first).
pub fn range_runs(f: &FldLine, position: u8, c: &Constants) -> f64 {
    (f.plays as f64 - expected_plays(f, position, c)) * c.play_runs
}

/// What a catcher saved with his arm: the runs of the steals and the caught runners against
/// him. Not against an average catcher: take the mean of the position off.
pub fn steals_against_runs(f: &FldLine, c: &Constants) -> f64 {
    -(f.sb as f64 * c.lw[EV_SB] + f.cs as f64 * c.lw[EV_CS])
}

/// The variance of those range runs from luck alone: each ball in play he saw is one try at
/// the average fielder's chance for its bucket.
pub fn range_luck(f: &FldLine, position: u8, c: &Constants) -> f64 {
    let rates = &c.range[(position as usize).min(9)];
    let plays: f64 = (0..BUCKETS)
        .map(|b| rates[b] * (1.0 - rates[b]) * f.opp[b] as f64)
        .sum();
    plays * c.play_runs * c.play_runs
}

// ---- wins above replacement --------------------------------------------------------------------

/// The parts of a position player's wins above replacement, in runs, and the wins.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WarParts {
    pub batting: f64,
    pub running: f64,
    pub fielding: f64,
    pub position: f64,
    pub league: f64,
    pub replacement: f64,
    pub war: f64,
}

/// A player's positional adjustment in runs: each position's runs for the defensive outs he
/// played there. Games he batted in without fielding count as games at designated hitter.
pub fn position_runs(b: &BatLine, fld: &[(u8, FldLine)]) -> f64 {
    let fielded_games: u32 = fld.iter().map(|(_, f)| f.g).sum();
    let dh_outs = b.g.saturating_sub(fielded_games) as f64 * 27.0;
    fld.iter().map(|(p, f)| POSITION_RUNS[(*p as usize).min(10)] * f.outs as f64 / FULL_SEASON_OUTS).sum::<f64>() + POSITION_RUNS[10] * dh_outs / FULL_SEASON_OUTS
}

/// The league adjustment for each plate appearance, from the league's hitters: the runs that do
/// not sum to zero by themselves (their positional runs, and what their parks took off or
/// added) and their plate appearances.
pub fn league_adjustment(runs: f64, pa: u32) -> f64 {
    -div(runs, pa as f64)
}

/// A position player's wins above replacement [S: the FanGraphs frame: batting, baserunning,
/// fielding, positional and league-adjustment runs, plus the replacement level, over the runs
/// a win costs]. `fld`: his fielding lines by position.
pub fn batter_war(b: &BatLine, fld: &[(u8, FldLine)], c: &Constants) -> WarParts {
    let batting = park_wraa(b, c);
    let running = baserunning_runs(b, c);
    let fielding: f64 = fld.iter().map(|(p, f)| range_runs(f, *p, c)).sum();
    let position = position_runs(b, fld);
    let league = c.league_adj_pa * b.pa as f64;
    let replacement = c.repl_pa * b.pa as f64;
    WarParts { batting, running, fielding, position, league, replacement, war: (batting + running + fielding + position + league + replacement) / c.rpw }
}

/// A pitcher's wins above replacement, from the runs he allowed [S: the Baseball-Reference
/// frame, without its defense term]: the league's runs for his outs in his park, plus the
/// replacement level, less his runs, over the runs a win costs.
pub fn pitcher_war(p: &PitLine, c: &Constants) -> f64 {
    ((c.park * c.r_out + c.repl_out) * p.outs as f64 - p.r as f64) / c.rpw
}

/// The same from his FIP in place of his runs [S: the FanGraphs frame].
pub fn pitcher_fip_war(p: &PitLine, c: &Constants) -> f64 {
    (fip_runs_saved(p, c) + c.repl_out * p.outs as f64) / c.rpw
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A season keeps its putouts, assists and errors when a few outs of many name nobody, and
    /// a season from before the log named him has none to show.
    #[test]
    fn a_few_outs_with_no_putout_do_not_cost_a_season_its_fielding() {
        let credited = |outs: u32, putouts: u32| {
            let pit = PitLine {
                outs,
                ..Default::default()
            };
            let mut fld = [FldLine::default(); 10];
            fld[2].putouts = putouts;
            Constants::new(&RunEnv::default(), &BatLine::default(), &pit, &fld).credited
        };
        // A full season of 30 clubs: 2,430 games.
        let season = 2430 * 54;
        assert!(credited(season, season) && credited(season, season - 20));
        // Before the log named him, only a strikeout and a tag had a man: under half the outs.
        assert!(!credited(season, season / 2) && !credited(season, 0) && !credited(0, 0));
        // More putouts than outs is a fault, and one game is too few to forgive an out.
        assert!(!credited(season, season + 1) && !credited(54, 53));
    }

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    /// A batting line worked by hand: 600 PA, 520 AB, 156 H (30 doubles, 4 triples, 26 home
    /// runs), 65 BB (5 intentional), 5 HBP, 10 SF, 110 K.
    fn hitter() -> BatLine {
        BatLine { g: 150, pa: 600, ab: 520, h: 156, d2: 30, d3: 4, hr: 26, bb: 65, ibb: 5, hbp: 5, sf: 10, k: 110, sb: 12, cs: 4, ..Default::default() }
    }

    #[test]
    fn batting_rates_match_hand_computed_values() {
        let b = hitter();
        assert_eq!(singles(&b), 96);
        assert_eq!(total_bases(&b), 96 + 60 + 12 + 104);
        assert!(close(avg(&b), 0.300, 1e-12));
        // OBP = (156 + 65 + 5) / (520 + 65 + 5 + 10) = 226 / 600.
        assert!(close(obp(&b), 226.0 / 600.0, 1e-12));
        // SLG = 272 / 520.
        assert!(close(slg(&b), 272.0 / 520.0, 1e-12));
        assert!(close(ops(&b), 226.0 / 600.0 + 272.0 / 520.0, 1e-12));
        assert!(close(iso(&b), 116.0 / 520.0, 1e-12));
        // BABIP = (156 - 26) / (520 - 110 - 26 + 10) = 130 / 394.
        assert!(close(babip(&b), 130.0 / 394.0, 1e-12));
        assert!(close(k_pct(&b), 110.0 / 600.0, 1e-12) && close(bb_pct(&b), 65.0 / 600.0, 1e-12));
    }

    /// Constants with round numbers, to check the formulas that use them by hand.
    fn round_constants() -> Constants {
        let mut c = Constants::new(&RunEnv::default(), &BatLine::default(), &PitLine::default(), &[FldLine::default(); 10]);
        c.woba_w = [0.0, 0.70, 0.72, 0.88, 1.25, 1.60, 2.00, 0.0, 0.0, 0.0, 0.0];
        c.woba_scale = 1.20;
        c.woba = 0.320;
        c.obp = 0.320;
        c.slg = 0.400;
        c.r_pa = 0.120;
        c.r_out = 0.170;
        c.era = 4.00;
        c.fip_c = 3.10;
        c.rpw = 10.0;
        c.lw[EV_SB] = 0.20;
        c.lw[EV_CS] = -0.40;
        c.sb_rate = 0.004;
        c.play_runs = 0.75;
        c.repl_pa = 0.030;
        c.repl_out = 0.030;
        c
    }

    #[test]
    fn advanced_batting_matches_hand_computed_values() {
        let (b, c) = (hitter(), round_constants());
        // wOBA = (0.70 x 60 + 0.72 x 5 + 0.88 x 96 + 1.25 x 30 + 1.60 x 4 + 2.00 x 26) / (520 + 65 - 5 + 10 + 5)
        //      = (42 + 3.6 + 84.48 + 37.5 + 6.4 + 52) / 595 = 225.98 / 595.
        let w = 225.98 / 595.0;
        assert!(close(woba(&b, &c), w, 1e-12), "{}", woba(&b, &c));
        // wRAA = (wOBA - 0.320) / 1.20 x 600.
        let raa = (w - 0.320) / 1.20 * 600.0;
        assert!(close(wraa(&b, &c), raa, 1e-9));
        assert!(close(wrc(&b, &c), raa + 72.0, 1e-9));
        // wRC+ in a neutral park = 100 x (wRAA / PA + 0.12) / 0.12.
        assert!(close(
            wrc_plus(&b, &c),
            100.0 * (raa / 600.0 + 0.12) / 0.12,
            1e-9
        ));
        // OPS+ = 100 x (OBP / 0.320 + SLG / 0.400 - 1).
        assert!(close(
            ops_plus(&b, &c),
            100.0 * ((226.0 / 600.0) / 0.320 + (272.0 / 520.0) / 0.400 - 1.0),
            1e-9
        ));
        // A hitter's park (factor 1.05) lowers both. OPS+ divides the league-relative sum by
        // the factor before taking 1 off (Baseball-Reference adjusts the league's OBP and SLG):
        // 100 x ((OBP / 0.320 + SLG / 0.400) / 1.05 - 1), not 100 x (... - 1) / 1.05.
        let hot = Constants {
            park: 1.05,
            ..c.clone()
        };
        let rel = (226.0 / 600.0) / 0.320 + (272.0 / 520.0) / 0.400;
        assert!(close(ops_plus(&b, &hot), 100.0 * (rel / 1.05 - 1.0), 1e-9));
        assert!(!close(ops_plus(&b, &hot), 100.0 * (rel - 1.0) / 1.05, 1.0));
        assert!(ops_plus(&b, &hot) < ops_plus(&b, &c) && wrc_plus(&b, &hot) < wrc_plus(&b, &c));
        // wRC+ in that park = 100 x (wRAA / PA + 0.12 + (0.12 - 1.05 x 0.12)) / 0.12.
        assert!(close(
            wrc_plus(&b, &hot),
            100.0 * (raa / 600.0 + 0.12 + (0.12 - 1.05 * 0.12)) / 0.12,
            1e-9
        ));
        // wSB = 12 x 0.20 - 4 x 0.40 - 0.004 x (96 + 60 + 5) = 2.4 - 1.6 - 0.644.
        assert!(close(sb_runs(&b, &c), 0.156, 1e-9));
    }

    #[test]
    fn pitching_rates_match_hand_computed_values() {
        // 200 innings, 180 hits, 80 runs, 72 earned, 20 home runs, 50 walks, 5 hit batters, 190 strikeouts.
        let p = PitLine { g: 32, gs: 32, outs: 600, bf: 820, ab: 760, h: 180, r: 80, er: 72, hr: 20, bb: 50, hbp: 5, k: 190, sf: 5, ..Default::default() };
        let c = round_constants();
        assert!(close(innings(&p), 200.0, 1e-12));
        assert_eq!(innings_text(22), "7.1");
        assert!(close(era(&p), 3.24, 1e-12) && close(ra9(&p), 3.60, 1e-12));
        assert!(close(whip(&p), 1.15, 1e-12));
        assert!(close(per9(p.k, &p), 8.55, 1e-12) && close(per9(p.bb, &p), 2.25, 1e-12) && close(per9(p.hr, &p), 0.90, 1e-12));
        // FIP = (13 x 20 + 3 x 55 - 2 x 190) / 200 + 3.10 = 45 / 200 + 3.10.
        assert!(close(fip(&p, &c), 3.325, 1e-12));
        // ERA+ = 100 x 4.00 / 3.24.
        assert!(close(era_plus(&p, &c), 400.0 / 3.24, 1e-9));
        assert!(close(opp_avg(&p), 180.0 / 760.0, 1e-12));
        // BABIP against = (180 - 20) / (760 - 190 - 20 + 5).
        assert!(close(opp_babip(&p), 160.0 / 555.0, 1e-12));
        // WAR from runs = ((0.17 + 0.03) x 600 - 80) / 10 = 4.0.
        assert!(close(pitcher_war(&p, &c), 4.0, 1e-9));
        // WAR from FIP = ((4.00 - 3.325) / 27 + 0.03) x 600 / 10 = 3.3.
        assert!(close(pitcher_fip_war(&p, &c), 3.3, 1e-9));
        assert!(close(fip_runs_saved(&p, &c), (4.00 - 3.325) / 27.0 * 600.0, 1e-9));
        // Intentional walks are not the pitcher's doing: 10 of the 50 walks intentional,
        // FIP = (260 + 3 x 45 - 380) / 200 + 3.10.
        let ibb = PitLine { ibb: 10, ..p };
        assert!(close(fip(&ibb, &c), 15.0 / 200.0 + 3.10, 1e-12));
    }

    /// The edges of the pitching rates: no earned run, and no innings.
    #[test]
    fn a_scoreless_pitcher_and_a_pitcher_with_no_innings() {
        let c = round_constants();
        // Seven scoreless innings: ERA 0.00, and ERA+ is above any other pitcher's, not 0.
        let clean = PitLine { g: 1, outs: 21, bf: 24, ab: 23, h: 3, bb: 1, k: 8, ..Default::default() };
        let good = PitLine { g: 1, outs: 21, bf: 26, ab: 24, h: 5, bb: 2, k: 6, r: 1, er: 1, ..Default::default() };
        assert_eq!(era(&clean), 0.0);
        assert!(
            era_plus(&clean, &c) == f64::INFINITY
                && era_plus(&clean, &c) > era_plus(&good, &c)
                && era_plus(&good, &c) > 100.0
        );
        // Three batters, three runs, nobody out: every rate against him is infinite (it sorts
        // after every real ERA), his ERA+ is 0, and his WAR is a finite, negative number.
        let blown = PitLine { g: 1, bf: 3, ab: 2, h: 2, hr: 1, bb: 1, r: 3, er: 3, ..Default::default() };
        for rate in [era(&blown), ra9(&blown), whip(&blown), per9(blown.bb, &blown), fip(&blown, &c)] {
            assert!(rate == f64::INFINITY && rate.total_cmp(&era(&good)).is_gt());
        }
        assert_eq!(era_plus(&blown, &c), 0.0);
        assert!(per9(blown.k, &blown).is_nan());
        // FIP runs: -(13 + 3) / 9; WAR from FIP = that over 10 runs a win.
        assert!(close(pitcher_fip_war(&blown, &c), -16.0 / 9.0 / 10.0, 1e-12) && close(pitcher_war(&blown, &c), -0.3, 1e-12));
        // One batter hit by a pitch and nothing else: no innings and nothing given up that
        // these rates count, so no ERA and no ERA+ (not a perfect 0.00).
        let nothing = PitLine {
            g: 1,
            bf: 1,
            hbp: 1,
            ..Default::default()
        };
        assert!(
            era(&nothing).is_nan()
                && whip(&nothing).is_nan()
                && era_plus(&nothing, &c).is_nan()
                && fip(&nothing, &c) == f64::INFINITY
        );
    }

    /// A league that has played but not scored (the first half-innings of a new league) keeps
    /// the MLB table as its start value: the run expectancies and run values are not zero.
    #[test]
    fn a_league_with_no_run_yet_keeps_the_start_values() {
        let mut env = RunEnv::default();
        env.re_n[0] = 6;
        let c = Constants::new(&env, &BatLine::default(), &PitLine::default(), &[FldLine::default(); 10]);
        assert!(close(c.re[0], 50.0 * MLB_RE[0] / 56.0, 1e-12) && close(c.re[7], MLB_RE[7], 1e-12));
        assert!(close(c.lw[EV_HR], MLB_LW[EV_HR], 1e-12) && c.woba_w[EV_HR] > c.woba_w[EV_1B] && c.woba_w[EV_1B] > 0.0);
    }

    #[test]
    fn war_adds_its_parts() {
        let (b, mut c) = (hitter(), round_constants());
        // A shortstop for 150 games (1,350 innings): average on ground balls up the middle is
        // 60% in bucket 2; he saw 400 and made 250 plays (10 above the 240 expected).
        let mut f = FldLine { g: 150, gs: 150, outs: 4050, bip: 400, plays: 250, ..Default::default() };
        f.opp[2] = 400;
        f.made[2] = 250;
        c.range[6][2] = 0.60;
        assert!(close(expected_plays(&f, 6, &c), 240.0, 1e-9));
        assert!(close(range_runs(&f, 6, &c), 7.5, 1e-9));
        // Luck: 400 tries at 60% vary by 400 x 0.6 x 0.4 = 96 plays squared, 0.75 runs each.
        assert!(close(range_luck(&f, 6, &c), 54.0, 1e-9));
        // A catcher: 30 stolen bases at 0.2 runs and 20 caught at -0.45 are 3 runs saved.
        c.lw[EV_SB] = 0.2;
        c.lw[EV_CS] = -0.45;
        let catcher = FldLine {
            sb: 30,
            cs: 20,
            ..Default::default()
        };
        assert!(close(steals_against_runs(&catcher, &c), 3.0, 1e-9));
        let w = batter_war(&b, &[(6, f)], &c);
        assert!(close(w.fielding, 7.5, 1e-9));
        // Position: +7.5 runs for 4,374 outs at shortstop; he had 4,050.
        assert!(close(w.position, 7.5 * 4050.0 / 4374.0, 1e-9));
        assert!(close(w.replacement, 18.0, 1e-9));
        assert!(close(w.war, (w.batting + w.running + w.fielding + w.position + w.replacement) / 10.0, 1e-12) && w.league == 0.0);
        // The league adjustment: a league whose hitters' positional runs sum to -175 in 60,000
        // plate appearances gives each plate appearance back 175 / 60,000 runs.
        c.league_adj_pa = league_adjustment(-175.0, 60_000);
        let adj = batter_war(&b, &[(6, f)], &c);
        assert!(close(adj.league, 1.75, 1e-9) && close(adj.war - w.war, 0.175, 1e-9));
        // A designated hitter (no fielding line) is charged the DH adjustment for his games.
        let dh = batter_war(&b, &[], &c);
        assert!(close(dh.position, -17.5 * 150.0 * 27.0 / 4374.0, 1e-9) && dh.fielding == 0.0);
    }

    /// The constants of a league made by hand: league wOBA is league OBP, the league's wRAA is
    /// zero, league FIP is league ERA, and an event's value is the runs that scored on it plus
    /// the change in run expectancy.
    #[test]
    fn constants_come_from_the_league() {
        let bat = BatLine { g: 0, pa: 6000, ab: 5350, h: 1400, d2: 280, d3: 30, hr: 170, bb: 520, ibb: 20, hbp: 60, sf: 50, k: 1300, r: 720, sb: 90, cs: 30, ..Default::default() };
        let pit = PitLine { outs: 4200, bf: 6000, ab: 5350, h: 1400, hr: 170, bb: 520, hbp: 60, k: 1300, r: 720, er: 720, ..Default::default() };
        let mut env = RunEnv::default();
        // Every half-inning starts with nobody out and nobody on; 0.5 runs a half.
        env.re_n[0] = 2000;
        env.re_runs[0] = 1000;
        // 100,000 home runs with nobody on and nobody out (far more than the start value):
        // one run each, same state after.
        for _ in 0..1000 {
            env.event(EV_HR, 1, 0, Some(0), 1);
        }
        env.ev_n[EV_HR] *= 100;
        env.ev_runs[EV_HR] *= 100;
        let c = Constants::new(&env, &bat, &pit, &[FldLine::default(); 10]);
        assert!(close(c.lw[EV_HR], 1.0, 0.001), "{}", c.lw[EV_HR]);
        assert!(close(woba(&bat, &c), obp(&bat), 1e-12));
        assert!(wraa(&bat, &c).abs() < 1e-9);
        assert!(close(fip(&pit, &c), era(&pit), 1e-12));
        assert!(close(c.r_pa, 0.12, 1e-12) && close(c.ra9, 9.0 * 720.0 / 1400.0, 1e-12));
        // 9 x (720 / 1400) x 1.5 + 3.
        assert!(close(c.rpw, 9.0 * 720.0 / 1400.0 * 1.5 + 3.0, 1e-12));
        // The run expectancy of the start state is close to the league's 0.5 (2,000 visits
        // against 50 of the start value, which is scaled to the same 0.5).
        assert!(close(c.re[0], 0.5, 1e-9));
        // Replacement: 1,000 wins in 2,430 games, 57% to hitters, 76 plate appearances a game.
        assert!(close(c.repl_pa * 6000.0 / c.rpw, 1000.0 / 2430.0 * 0.57 / 76.0 * 6000.0, 1e-9));
        assert_eq!(RunEnv::from_values(&env.values()), env);
        let mut out = Vec::new();
        env.write(&mut out);
        assert_eq!(RunEnv::read(&mut &out[..]).unwrap(), env);
    }
}
