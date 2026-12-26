//! Stat lines: the counting statistics of one player (stats-engine-spec §2). A line is a set
//! of whole-number counters, so lines add exactly in any order and a sum never depends on
//! the order games were merged in (determinism, PLAN §4.2). Every rate and advanced number is
//! computed from lines when it is asked for (`crate::rates`), never stored.
//!
//! **Append-only.** A new counter goes at the end of its line. A stored line is a count and
//! that many numbers ([`write_counts`]); a reader gives a missing counter the value 0, so an
//! older stored line still reads (the rule of data-formats §8 for a table's new field).

/// Exit speed of a hard-hit ball, m/s [S: MLB Statcast, "hard-hit" is 95 mph or more].
pub const HARD_HIT_MPS: f64 = 95.0 * 0.44704;
/// Launch-angle edges of the batted-ball types, degrees [S: MLB Statcast glossary: ground
/// ball under 10, line drive 10 to 25, fly ball 25 to 50, pop-up over 50].
pub const TRAJECTORY_EDGES_DEG: [f64; 3] = [10.0, 25.0, 50.0];
/// Spray bands across fair territory (-45 to +45 degrees), for the range numbers.
pub const SPRAY_BANDS: usize = 5;
/// Batted-ball buckets of a fielder's range line: trajectory (4) x spray band (5).
pub const BUCKETS: usize = 4 * SPRAY_BANDS;

/// Ground ball 0, line drive 1, fly ball 2, pop-up 3.
pub fn trajectory(launch_deg: f64) -> usize {
    TRAJECTORY_EDGES_DEG.iter().filter(|e| launch_deg >= **e).count()
}

/// The range bucket of a batted ball. A ball outside fair territory (a caught foul) counts in
/// the band next to its line.
pub fn bucket(launch_deg: f64, spray_deg: f64) -> usize {
    let band = (((spray_deg + 45.0) / 90.0 * SPRAY_BANDS as f64).floor() as i64).clamp(0, SPRAY_BANDS as i64 - 1) as usize;
    trajectory(launch_deg) * SPRAY_BANDS + band
}

macro_rules! counters {
    ($(#[$m:meta])* pub struct $name:ident { $($(#[$fm:meta])* $f:ident),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct $name { $($(#[$fm])* pub $f: u32),* }
        impl $name {
            /// The counters' names, in stored order.
            pub const FIELDS: &'static [&'static str] = &[$(stringify!($f)),*];
            pub fn add(&mut self, o: &Self) { $(self.$f += o.$f;)* }
            /// The counters in stored order.
            pub fn values(&self) -> Vec<u32> { vec![$(self.$f),*] }
            /// A line from stored counters; a counter the store does not have is 0.
            pub fn from_values(v: &[u32]) -> Self {
                let mut i = v.iter().copied();
                Self { $($f: i.next().unwrap_or(0)),* }
            }
            pub fn is_zero(&self) -> bool { *self == Self::default() }
        }
    };
}

counters! {
    /// A batter's line (OBR 9.02(a)), with his running, his plate discipline and his batted
    /// balls.
    pub struct BatLine {
        /// Games, and games started.
        g, gs,
        pa, ab,
        /// Runs scored.
        r,
        h, d2, d3, hr, rbi,
        bb, ibb,
        /// Strikeouts.
        k,
        hbp, sf, sh,
        /// Grounded into a double play.
        gidp,
        sb, cs,
        /// Reached on a fielder's choice.
        fc,
        /// Pitches seen, and of them: swings, swings that missed, pitches in the zone, swings
        /// at pitches in the zone, swings at pitches out of it, called strikes.
        pitches, swings, whiffs, zone, zone_swings, chases, called,
        /// Balls put in play (fair, or a foul that was caught), by launch angle, and those hit
        /// hard; the sum of their exit speeds in tenths of a metre a second.
        bbe, gb, ld, fb, pu, hard, ev_dms,
        pickoffs,
        /// As a runner on another man's hit ([`crate::running`]): chances for an extra base,
        /// those he took, and the outs he made on the bases.
        xb_chances, xb_taken, outs_on_bases,
    }
}

counters! {
    /// A pitcher's line (OBR 9.02(c)), with what batters did against him.
    pub struct PitLine {
        g, gs,
        /// Complete games, shutouts.
        cg, sho,
        w, l,
        /// Saves and holds: not counted until the game has relief pitchers (PLAN M6).
        sv, hld,
        /// Games finished in relief, quality starts (6 innings or more, 3 earned runs or fewer).
        gf, qs,
        /// Outs recorded: innings pitched is `outs / 3`.
        outs,
        /// Batters faced, and their at-bats.
        bf, ab,
        h, d2, d3, hr,
        /// Runs and earned runs (rules-spec §10.6).
        r, er,
        bb, ibb, k, hbp, sf, sh, gidp,
        /// Stolen bases and caught stealing while he pitched.
        sb, cs,
        /// Pitches; strikes (every pitch but a ball or a hit batter); then as in `BatLine`.
        pitches, strikes, swings, whiffs, zone, zone_swings, chases, called,
        bbe, gb, ld, fb, pu, hard, ev_dms,
        /// Fastballs (four-seam and sinker) and the sum of their release speeds, dm/s.
        fbv_n, fbv_dms,
        pickoffs,
    }
}

/// A fielder's line at one position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FldLine {
    pub g: u32,
    pub gs: u32,
    /// Outs made by his side while he was in the field: defensive innings is `outs / 3`.
    pub outs: u32,
    /// Balls in play while he was in the field (fair, or a foul that was caught; a home run
    /// over the fence is not one).
    pub bip: u32,
    /// Of those, the ones he was the first to handle and on which a runner was put out.
    pub plays: u32,
    /// Of his plays, the ones that were a catch in flight.
    pub fly: u32,
    /// A catcher: stolen bases against him, and runners he caught stealing.
    pub sb: u32,
    pub cs: u32,
    /// OBR 9.09, 9.10 and 9.12. A log from before the game wrote who made each out has them on
    /// steals and pickoffs alone: see [`crate::rates::Constants::credited`].
    pub putouts: u32,
    pub assists: u32,
    pub errors: u32,
    /// `bip` and `plays` by batted-ball bucket ([`bucket`]).
    pub opp: [u32; BUCKETS],
    pub made: [u32; BUCKETS],
}

impl FldLine {
    pub fn add(&mut self, o: &Self) {
        self.g += o.g;
        self.gs += o.gs;
        self.outs += o.outs;
        self.bip += o.bip;
        self.plays += o.plays;
        self.fly += o.fly;
        self.sb += o.sb;
        self.cs += o.cs;
        self.putouts += o.putouts;
        self.assists += o.assists;
        self.errors += o.errors;
        for i in 0..BUCKETS {
            self.opp[i] += o.opp[i];
            self.made[i] += o.made[i];
        }
    }
    pub fn values(&self) -> Vec<u32> {
        let mut v = vec![self.g, self.gs, self.outs, self.bip, self.plays, self.fly, self.sb, self.cs];
        v.extend_from_slice(&self.opp);
        v.extend_from_slice(&self.made);
        v.extend([self.putouts, self.assists, self.errors]);
        v
    }
    pub fn from_values(v: &[u32]) -> Self {
        let at = |i: usize| v.get(i).copied().unwrap_or(0);
        let i = 8 + 2 * BUCKETS;
        Self { putouts: at(i), assists: at(i+1), errors: at(i+2), g: at(0), gs: at(1), outs: at(2), bip: at(3), plays: at(4), fly: at(5), sb: at(6), cs: at(7), opp: core::array::from_fn(|i| at(8 + i)), made: core::array::from_fn(|i| at(8 + BUCKETS + i)) }
    }
    pub fn is_zero(&self) -> bool {
        *self == Self::default()
    }
}

/// Append a whole number in LEB128 (7 bits a byte, low bits first).
pub fn write_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8 & 0x7F) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

/// Read one LEB128 number and move `b` past it. `None`: the bytes end early or the number
/// does not fit 64 bits.
pub fn read_varint(b: &mut &[u8]) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let (first, rest) = b.split_first()?;
        *b = rest;
        v |= ((*first & 0x7F) as u64) << shift;
        if *first & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

/// Store counters: how many, then each.
pub fn write_counts(out: &mut Vec<u8>, v: &[u32]) {
    write_varint(out, v.len() as u64);
    v.iter().for_each(|x| write_varint(out, *x as u64));
}

pub fn read_counts(b: &mut &[u8]) -> Option<Vec<u32>> {
    let n = read_varint(b)?;
    if n > 4096 {
        return None;
    }
    (0..n).map(|_| read_varint(b).and_then(|x| u32::try_from(x).ok())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_add_and_round_trip() {
        let a = BatLine { g: 1, pa: 4, ab: 3, h: 2, hr: 1, bb: 1, ev_dms: 800, ..Default::default() };
        let mut b = a;
        b.add(&a);
        assert_eq!((b.pa, b.h, b.ev_dms), (8, 4, 1600));
        assert_eq!(BatLine::from_values(&a.values()), a);
        // An older store with fewer counters reads with zeros for the new ones.
        assert_eq!(BatLine::from_values(&a.values()[..5]), BatLine { g: 1, pa: 4, ab: 3, ..Default::default() });
        let p = PitLine { g: 1, outs: 27, k: 9, fbv_dms: 4200, ..Default::default() };
        assert_eq!(PitLine::from_values(&p.values()), p);
        let mut f = FldLine { g: 1, bip: 3, plays: 2, ..Default::default() };
        f.opp[7] = 3;
        f.made[7] = 2;
        assert_eq!(FldLine::from_values(&f.values()), f);
        assert_eq!(BatLine::FIELDS.len(), a.values().len());
    }

    #[test]
    fn varints_round_trip() {
        let mut out = Vec::new();
        let v = [0u32, 1, 127, 128, 300, 65_535, u32::MAX];
        write_counts(&mut out, &v);
        let mut b = &out[..];
        assert_eq!(read_counts(&mut b).unwrap(), v);
        assert!(b.is_empty());
        assert!(read_counts(&mut &out[..out.len() - 1]).is_none());
    }

    #[test]
    fn batted_balls_fall_in_their_buckets() {
        assert_eq!([trajectory(-20.0), trajectory(9.9), trajectory(10.0), trajectory(24.0), trajectory(30.0), trajectory(60.0)], [0, 0, 1, 1, 2, 3]);
        assert_eq!(bucket(0.0, -45.0), 0);
        assert_eq!(bucket(0.0, 0.0), 2);
        assert_eq!(bucket(0.0, 44.9), 4);
        // A caught foul counts in the band next to its line.
        assert_eq!(bucket(60.0, -80.0), 15);
        assert_eq!(bucket(60.0, 80.0), 19);
    }
}
