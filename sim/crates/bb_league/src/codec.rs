//! Reading back the canonical bytes of [`crate::player::Enc`] (league-spec §9: a save stores
//! each player's truth as the same bytes the digests hash, so a reload is exact to the bit).

use crate::attr::{ATTR_COUNT, Attrs};
use crate::bootstrap::Person;
use crate::player::{Archetype, Blueprint, Pitch, Player, Traits};
use crate::role::Role;
use bb_agents::swing::StanceStyle;
use bb_game::roster::{NAME_POOLS, NameOrigin};
use bb_observe::{Bats, Hand, PitchType};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeError(pub &'static str);

/// A reader over canonical bytes: fixed field order, little-endian, floats by their bits.
pub struct Dec<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Dec<'a> {
    pub fn new(b: &'a [u8]) -> Self {
        Dec { b, at: 0 }
    }
    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        let end = self.at.checked_add(n).filter(|e| *e <= self.b.len()).ok_or(DecodeError("the bytes end early"))?;
        let out = &self.b[self.at..end];
        self.at = end;
        Ok(out)
    }
    pub fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.bytes(1)?[0])
    }
    pub fn u16(&mut self) -> Result<u16, DecodeError> {
        Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))
    }
    pub fn u32(&mut self) -> Result<u32, DecodeError> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }
    pub fn i32(&mut self) -> Result<i32, DecodeError> {
        Ok(i32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }
    pub fn u64(&mut self) -> Result<u64, DecodeError> {
        Ok(u64::from_le_bytes(self.bytes(8)?.try_into().unwrap()))
    }
    pub fn f64(&mut self) -> Result<f64, DecodeError> {
        Ok(f64::from_bits(self.u64()?))
    }
    pub fn str(&mut self) -> Result<&'a str, DecodeError> {
        let n = self.u32()? as usize;
        core::str::from_utf8(self.bytes(n)?).map_err(|_| DecodeError("a name is not text"))
    }
    /// Everything was read.
    pub fn done(&self) -> Result<(), DecodeError> {
        if self.at == self.b.len() { Ok(()) } else { Err(DecodeError("bytes are left over")) }
    }
}

/// A name that is not in the name pools can be this long, in bytes.
pub const MAX_OWN_NAME: usize = 48;
/// The program keeps at most this many different names that are not in the name pools.
pub const MAX_OWN_NAMES: usize = 4096;

/// The program's own copy of a name: the name pools' text when the name is from a pool
/// (every generated name is), else one copy kept for the life of the program. A save that was
/// changed by hand cannot make the program keep text without limit: such a name is kept
/// once, its length has a limit, and so has the count of such names.
pub fn intern(s: &str) -> Result<&'static str, DecodeError> {
    use std::collections::BTreeSet;
    use std::sync::{Mutex, OnceLock};
    for pool in &NAME_POOLS {
        if let Some(x) = pool.given.iter().chain(pool.family.iter()).find(|x| **x == s) {
            return Ok(x);
        }
    }
    static OWN: OnceLock<Mutex<BTreeSet<&'static str>>> = OnceLock::new();
    let mut own = OWN.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if let Some(x) = own.get(s) {
        return Ok(x);
    }
    if s.len() > MAX_OWN_NAME {
        return Err(DecodeError("a name is too long"));
    }
    if own.len() >= MAX_OWN_NAMES {
        return Err(DecodeError("too many names that are not in the name pools"));
    }
    let kept: &'static str = Box::leak(s.to_string().into_boxed_str());
    own.insert(kept);
    Ok(kept)
}

fn hand(c: u8) -> Result<Hand, DecodeError> {
    match c {
        0 => Ok(Hand::Left),
        1 => Ok(Hand::Right),
        _ => Err(DecodeError("a hand code")),
    }
}

fn archetype(c: u8) -> Result<Archetype, DecodeError> {
    use Archetype::*;
    [None, Slugger, ContactHitter, Burner, GloveMan, PowerArm, CommandArm, Sinkerballer].get(c as usize).copied().ok_or(DecodeError("an archetype code"))
}

impl Player {
    pub fn decode(d: &mut Dec) -> Result<Player, DecodeError> {
        let id = d.u32()?;
        let role = *Role::ALL.get(d.u8()? as usize).ok_or(DecodeError("a role code"))?;
        let class_season = d.i32()?;
        let draft_age = d.u8()?;
        let origin = match d.u8()? {
            1 => NameOrigin::English,
            2 => NameOrigin::Spanish,
            3 => NameOrigin::Japanese,
            4 => NameOrigin::Korean,
            _ => return Err(DecodeError("a name-origin code")),
        };
        let given = intern(d.str()?)?;
        let family = intern(d.str()?)?;
        let number_draw = d.u8()?;
        let throws = hand(d.u8()?)?;
        let bats = match d.u8()? {
            0 => Bats::Left,
            1 => Bats::Right,
            2 => Bats::Switch,
            _ => return Err(DecodeError("a batting-side code")),
        };
        let archetype = archetype(d.u8()?)?;
        let traits = Traits(d.u8()?);
        let pitches = d.u8()?;
        let mut arsenal = Vec::with_capacity(pitches as usize);
        for _ in 0..pitches {
            let code = d.u8()?;
            let ty = *PitchType::ALL.iter().find(|t| **t as u8 == code).ok_or(DecodeError("a pitch-type code"))?;
            let mut usage = [0.0; 4];
            for u in usage.iter_mut() {
                *u = d.f64()?;
            }
            arsenal.push(Pitch { ty, usage });
        }
        let mut s = [0.0; 16];
        for v in s.iter_mut() {
            *v = d.f64()?;
        }
        let stance = StanceStyle {
            stance_knob_x: s[0],
            stance_knob_y: s[1],
            stance_knob_z_frac: s[2],
            stance_elev: s[3],
            stance_azim: s[4],
            launch_knob_x: s[5],
            launch_knob_y: s[6],
            launch_knob_z_frac: s[7],
            launch_elev: s[8],
            launch_azim: s[9],
            finish_knob_x: s[10],
            finish_knob_y: s[11],
            finish_knob_z_frac: s[12],
            finish_elev: s[13],
            finish_azim: s[14],
            follow_s: s[15],
        };
        Ok(Player { id, role, class_season, draft_age, origin, given, family, number_draw, throws, bats, archetype, traits, arsenal, stance })
    }
}

impl Attrs {
    pub fn decode(d: &mut Dec) -> Result<Attrs, DecodeError> {
        let mut a = [0.0; ATTR_COUNT];
        for v in a.iter_mut() {
            *v = d.f64()?;
        }
        Ok(Attrs(a))
    }
}

impl Blueprint {
    pub fn decode(d: &mut Dec) -> Result<Blueprint, DecodeError> {
        let peak = Attrs::decode(d)?;
        let mut gap = [0.0; ATTR_COUNT];
        for v in gap.iter_mut() {
            *v = d.f64()?;
        }
        Ok(Blueprint { peak, gap, bloom: d.f64()?, longevity: d.f64()? })
    }
}

impl Person {
    pub fn decode(d: &mut Dec) -> Result<Person, DecodeError> {
        Ok(Person { player: Player::decode(d)?, blueprint: Blueprint::decode(d)?, attrs: Attrs::decode(d)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::{GenConfig, generate};
    use crate::names::NameSet;
    use crate::player::Enc;
    use crate::stream::Seeds;

    /// Every generated player comes back from his bytes exactly.
    #[test]
    fn a_person_round_trips_through_his_bytes() {
        let seeds = Seeds::new(21);
        let mut names = NameSet::default();
        for id in 1..=300 {
            let g = generate(seeds.stream(), id, 1, &GenConfig::default(), &mut names);
            let attrs = crate::develop::scheduled(g.player.role, &g.blueprint, 24);
            let p = Person { player: g.player, blueprint: g.blueprint, attrs };
            let mut e = Enc::new();
            p.encode(&mut e);
            let mut d = Dec::new(&e.0);
            let back = Person::decode(&mut d).unwrap();
            d.done().unwrap();
            assert_eq!(back, p);
            // A cut-off copy is refused, never half read.
            assert!(Person::decode(&mut Dec::new(&e.0[..e.0.len() - 1])).is_err());
        }
        // A name from outside the pools is kept once (the same text both times), and a name
        // that is too long is refused (GitHub issue #11 item 9).
        let (first, again) = (intern("Nobody Has This Name").unwrap(), intern("Nobody Has This Name").unwrap());
        assert_eq!(first, "Nobody Has This Name");
        assert!(std::ptr::eq(first, again));
        assert!(intern(&"x".repeat(MAX_OWN_NAME + 1)).is_err());
    }
}
