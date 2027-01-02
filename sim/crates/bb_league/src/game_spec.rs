//! From a league player to the player a game takes (league-spec §10.2 item 1, §4.3).
//!
//! The league stores each attribute in the physical unit of agent-models §10. A game reads its
//! own parameters (`bb_game::spec::PlayerSpec`). Most are the stored value itself. Where the
//! game's grade-50 value differs by position (an infielder's first step, an outfielder's
//! exchange, a glove fitted to muff rates), the player keeps his distance from the §10 anchor
//! and the game's position value is the base: a grade-50 player is the game's average player
//! at that position, exactly, and ten grade points are one §10 step from there.
//!
//! **`Discipline` above grade 50 is capped at honest** (league-spec §4.3 item 2, settled in
//! B0 as recommended; agent-models §10): a batter below 50 blurs his strike judgment and leans
//! to "strike"; a batter at 50 or above is an honest judge (`c_D` 1, `b_D` 0) and gains
//! nothing more. Without the cap a high grade is overconfident and leans to "ball", which is
//! not "more is never worse".
//!
//! **Not used by a game yet** (the game has no mechanism for them; PLAN M6 and later):
//! `Stamina`, `Recovery`, `Blocking`, `BaserunningIQ`,
//! `FieldingIQ`, `PitchCraft`, `Composure`, `Adaptation`, `TissueTolerance`, and a
//! penalty for a position he does not know.

use crate::attr::{Attr, Attrs, Scale, scale, value_of};
use crate::bootstrap::Person;
use crate::generate::arm_anchor_mps;
use crate::role::Role;
use bb_agents::batter::{DISCIPLINE_B50, DISCIPLINE_C50, Discipline, Perception};
use bb_agents::pitcher::{PitchDef, PitcherAttrs};
use bb_agents::running::{LEAGUE_TAU_S, LEAGUE_TOP_SPEED_MPS};
use bb_agents::swing::BatterAttrs;
use bb_agents::throwing::{arm_accuracy, hands_scale};
use bb_game::pa::ArsenalPitch;
use bb_game::play::{FielderAttrs, arm_strength_50_mps};
use bb_game::roster::Player as GamePlayer;
use bb_game::spec::PlayerSpec;
use bb_math::m;

/// `b_D` per 10 grade points below 50 (agent-models §10; `BatterGrades::apply`).
pub const DISCIPLINE_B_PER_10: f64 = 0.25;

fn anchor(a: Attr, role: Role) -> (f64, f64) {
    match scale(a, role) {
        Scale::Linear { mu, sigma } | Scale::Style { mu, sigma } => (mu, sigma),
        Scale::Ratio { v50, rho } => (v50, rho),
    }
}

/// His value on a base that differs from the §10 anchor: a linear attribute keeps its
/// distance from the anchor, a ratio attribute keeps its ratio to it.
fn on_base(attrs: &Attrs, a: Attr, role: Role, base: f64) -> f64 {
    let v = attrs.get(a);
    match scale(a, role) {
        Scale::Linear { mu, .. } | Scale::Style { mu, .. } => base + (v - mu),
        Scale::Ratio { v50, .. } => base * v / v50,
    }
}

/// How much of the §10 step of a contact skill (`Vision`, `Timing`, `Adjustability`,
/// `BatControl`) shows at the plate [S: fitted to how far the qualified hitters of 2023 to 2025
/// truly are apart in strikeouts and misses, Baseball Savant]. The stored value keeps the §10
/// scale, so the grades of a saved league stay as they are.
/// docs/calibration/2026-12-26-hitters-apart.md.
pub const CONTACT_STEP: f64 = 0.7;
/// What a hard swing costs: for each grade of `BatSpeed` above 50 a hitter times, places and
/// corrects his swing like a man with this many grades less, and a slow swing gains as much
/// [S: the same hitters. Ten grades of bat speed (2.8 mph) go with 3.8 points more misses and
/// 2.9 points more strikeouts].
pub const HARD_SWING_COST: f64 = 0.4;

/// A contact skill as it shows at the plate, in the unit of the attribute. A hard swing takes
/// from the skills of the swing itself, not from his eyes.
fn contact(attrs: &Attrs, a: Attr, role: Role) -> f64 {
    let above = |a: Attr| attrs.grade(a, role) - 50.0;
    let cost = if a == Attr::Vision {
        0.0
    } else {
        HARD_SWING_COST * above(Attr::BatSpeed)
    };
    value_of(a, role, 50.0 + CONTACT_STEP * above(a) - cost)
}

/// How the time constant τ of a fielder's speed-up grows with his top speed: with this power of
/// it, so that a fast man's first push is not stronger in full proportion [S: Statcast's running
/// splits, 1,404 player seasons of 2023 to 2025. A man 1 ft/s faster is 0.034 s quicker over the
/// first 30 ft. With τ the same for all, he was 0.047 s quicker]. Outfielders' first 3 s after a
/// fly agree (Savant's Outfielder Jump). docs/calibration/2026-12-26-fielders-speed.md.
pub const FIELDER_START_BY_SPEED: f64 = 0.5;
/// The same for a runner, whose push builds up in another way (`bb_agents::running`) [S: the
/// same splits: 0.017 s quicker over 15 ft, 0.034 s over 30 ft and 0.111 s over 90 ft].
pub const RUNNER_START_BY_SPEED: f64 = 0.3;
/// How much of the §10 step of `Acceleration` (8% of τ for ten grades) shows on the field [S:
/// the same splits. Between players of one top speed, the part of the 30 ft time that comes back
/// the next year has an sd of 0.021 s, which is 3% of τ]. The stored value keeps the §10 scale,
/// so the grades of a saved league stay as they are.
pub const START_BY_ACCELERATION: f64 = 0.4;

/// The time constant of his speed-up, s, from the game's average man's (`base`): longer for a
/// man with a high top speed (`by_speed`), shorter for a quick one.
fn start_tau(attrs: &Attrs, role: Role, base: f64, by_speed: f64) -> f64 {
    let of_50 = |a: Attr| attrs.get(a) / anchor(a, role).0;
    base * m::pow(of_50(Attr::Speed), by_speed)
        * m::pow(of_50(Attr::Acceleration), START_BY_ACCELERATION)
}

/// His strike judgment (the cap is in the module header).
pub fn discipline(attrs: &Attrs, role: Role) -> Discipline {
    let g = attrs.grade(Attr::Discipline, role).min(50.0);
    let (mu, sigma) = anchor(Attr::Discipline, role);
    debug_assert!(mu == DISCIPLINE_C50);
    Discipline { c: mu + sigma * (g - 50.0) / 10.0, b: DISCIPLINE_B50 - DISCIPLINE_B_PER_10 * (g - 50.0) / 10.0 }
}

/// His swing. `bats` is set by the game for each pitcher he faces.
pub fn batter(p: &Person) -> BatterAttrs {
    let a = &p.attrs;
    BatterAttrs {
        bats: bb_observe::Hand::Right,
        height: a.get(Attr::Height),
        bat_speed: a.get(Attr::BatSpeed),
        t_swing: a.get(Attr::QuickHands),
        bat_control: contact(a, Attr::BatControl, p.player.role),
        timing: contact(a, Attr::Timing, p.player.role),
        adjustability: contact(a, Attr::Adjustability, p.player.role),
        stance: p.player.stance,
    }
}

/// His eyes: `Vision` is the angular σ and, in the same ratio, the Weber fraction on time to
/// arrival; `SpinRecognition` is the spin-cue σ and, in the same ratio, its sharpening time.
pub fn perception(attrs: &Attrs, role: Role) -> Perception {
    let d = Perception::default();
    let eyes = contact(attrs, Attr::Vision, role) / anchor(Attr::Vision, role).0;
    Perception {
        sigma_ang: d.sigma_ang * eyes,
        weber: d.weber * eyes,
        sigma_s0: on_base(attrs, Attr::SpinRecognition, role, d.sigma_s0),
        tau_s: on_base(attrs, Attr::SpinRecognition, role, d.tau_s),
        ..d
    }
}

/// His arm on the mound.
pub fn pitcher(p: &Person) -> PitcherAttrs {
    let a = &p.attrs;
    PitcherAttrs {
        throws: p.player.throws,
        height: a.get(Attr::Height),
        arm_speed: a.get(Attr::ArmSpeed),
        spin_capacity: a.get(Attr::SpinCapacity),
        command: a.get(Attr::Command),
        extension: a.get(Attr::Extension),
        arm_slot: a.get(Attr::ArmSlot),
    }
}

/// His pitches as the game takes them (empty for a hitter: the game's standard arsenal).
pub fn arsenal(p: &Person) -> Vec<ArsenalPitch> {
    p.player.arsenal.iter().map(|x| ArsenalPitch { def: PitchDef::template(x.ty), usage: x.usage }).collect()
}

/// How he fields at position `pos` (zero-based: P0 C1 1B2 2B3 3B4 SS5 LF6 CF7 RF8).
pub fn fielder(p: &Person, pos: usize) -> FielderAttrs {
    let (a, role) = (&p.attrs, p.player.role);
    let base = FielderAttrs::average(pos);
    let speed = on_base(a, Attr::Speed, role, base.speed);
    let f = FielderAttrs {
        height: a.get(Attr::Height),
        speed,
        tau_a: start_tau(a, role, base.tau_a, FIELDER_START_BY_SPEED),
        a_lat: on_base(a, Attr::Agility, role, base.a_lat),
        reaction: on_base(a, Attr::Reaction, role, base.reaction),
        // The stored values of these two keep their old, wider scale (so a save's grades stay);
        // on the field men differ by what MLB's errors show.
        hands: base.hands * hands_scale(a.grade(Attr::Hands, role)),
        // His arm is his own at any position: his distance from the mean of the position he
        // was made for, on the game's average arm there.
        arm: arm_strength_50_mps(role.position() as usize - 1) + a.get(Attr::ArmStrength)
            - arm_anchor_mps(role),
        arm_sigma: arm_accuracy(a.grade(Attr::ArmAccuracy, role)),
        transfer: on_base(a, Attr::Transfer, role, base.transfer),
        transfer_quick: on_base(a, Attr::Transfer, role, base.transfer_quick),
        // Straight in and straight back he runs as the ball lets him, not flat out: he loses the
        // same share of his top speed as the average man does, so faster legs help him less
        // there (Savant's catches of 2023 to 2025 by direction;
        // docs/calibration/2026-12-26-fielders-speed.md).
        in_slow: base.in_slow * speed / base.speed,
        back_slow: base.back_slow * speed / base.speed,
        throws: p.player.throws,
        ..base
    };
    f.with_read(a.grade(Attr::ReadSkill, role)).with_anticipation(a.grade(Attr::Anticipation, role))
}

/// His top speed on the bases, m/s, and the time constant of his acceleration, s.
pub fn running(attrs: &Attrs, role: Role) -> (f64, f64) {
    (
        on_base(attrs, Attr::Speed, role, LEAGUE_TOP_SPEED_MPS),
        start_tau(attrs, role, LEAGUE_TAU_S, RUNNER_START_BY_SPEED),
    )
}

/// The whole player for one game: `position` is 1–9, or 10 for the designated hitter;
/// `batting_order` is 1–9, or 0 for a pitcher who does not bat.
pub fn player_spec(p: &Person, position: u8, batting_order: u8, number: u8) -> PlayerSpec {
    let role = p.player.role;
    let pos = if position == 10 { role.position() as usize - 1 } else { position as usize - 1 };
    let (run_speed, run_tau) = running(&p.attrs, role);
    PlayerSpec {
        who: GamePlayer {
            player_id: p.player.id,
            given: p.player.given,
            family: p.player.family,
            origin: p.player.origin,
            number,
            position,
            batting_order,
            bats: p.player.bats,
            throws: p.player.throws,
        },
        mass_kg: p.attrs.get(Attr::Mass),
        batter: batter(p),
        perception: perception(&p.attrs, role),
        discipline: discipline(&p.attrs, role),
        pitcher: pitcher(p),
        arsenal: arsenal(p),
        fielder: fielder(p, pos),
        run_speed,
        run_tau,
        delivery_s: if role.is_pitcher() { on_base(&p.attrs, Attr::DeliveryTime, role, bb_game::running::STRETCH_S) } else { bb_game::running::STRETCH_S },
        jump_read_s: if role.is_pitcher() { 0.15 } else { p.attrs.get(Attr::JumpRead) },
        stamina: if role.is_pitcher() { p.attrs.get(Attr::Stamina) } else { 0.0 },
        load: Default::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::{GenConfig, generate};
    use crate::names::NameSet;
    use crate::stream::Seeds;

    fn someone(role: Role) -> Person {
        let seeds = Seeds::new(9);
        let mut names = NameSet::default();
        let cfg = GenConfig::default();
        let mut id = 1;
        loop {
            let g = generate(seeds.stream(), id, 1, &cfg, &mut names);
            if g.player.role == role {
                let attrs = crate::develop::scheduled(role, &g.blueprint, 27);
                return Person { player: g.player, blueprint: g.blueprint, attrs };
            }
            id += 1;
        }
    }

    fn at_50(mut p: Person) -> Person {
        let role = p.player.role;
        for a in Attr::ALL {
            if a.applies(role) && a != Attr::ArmStrength {
                p.attrs.set(a, value_of(a, role, 50.0));
            }
        }
        p
    }

    #[test]
    fn first_base_bodies_keep_the_league_players_measurements() {
        for role in Role::ALL {
            let p = someone(role);
            let s = player_spec(&p, 3, 1, 7);
            assert_eq!(s.mass_kg, p.attrs.get(Attr::Mass));
            assert_eq!(s.batter.height, p.attrs.get(Attr::Height));
            assert_eq!(s.fielder.height, p.attrs.get(Attr::Height));
            assert_eq!(s.who.throws, p.player.throws);
        }
    }

    /// A grade-50 league player is the game's average player at his position: the league adds
    /// no shift of its own (the seed-only game and the league game share one grade 50).
    #[test]
    fn a_grade_50_player_is_the_games_average_player() {
        for role in Role::ALL {
            let mut p = at_50(someone(role));
            let pos = role.position() as usize - 1;
            let base = FielderAttrs::average(pos);
            p.attrs.set(Attr::ArmStrength, arm_anchor_mps(role));
            let s = player_spec(&p, role.position(), 1, 7);
            let f = s.fielder;
            for (x, y, what) in [
                (f.speed, base.speed, "speed"),
                (f.tau_a, base.tau_a, "tau_a"),
                (f.a_lat, base.a_lat, "a_lat"),
                (f.reaction, base.reaction, "reaction"),
                (f.hands, base.hands, "hands"),
                (f.arm, base.arm, "arm"),
                (f.arm_sigma, base.arm_sigma, "arm_sigma"),
                (f.transfer, base.transfer, "transfer"),
                (f.transfer_quick, base.transfer_quick, "transfer_quick"),
                (f.tau_read, base.tau_read, "tau_read"),
                (f.read_sigma0, base.read_sigma0, "read_sigma0"),
                (f.antic_sigma, base.antic_sigma, "antic_sigma"),
                (f.swing_sigma, base.swing_sigma, "swing_sigma"),
                (f.lead_sigma, base.lead_sigma, "lead_sigma"),
            ] {
                assert!((x - y).abs() < 1e-9 * y.abs().max(1.0), "{role:?} {what}: {x} vs {y}");
            }
            let b = BatterAttrs::average_rhb();
            assert!((s.batter.bat_speed - b.bat_speed).abs() < 1e-12);
            assert!((s.batter.t_swing - b.t_swing).abs() < 1e-12);
            assert!((s.batter.bat_control - b.bat_control).abs() < 1e-12);
            assert!((s.batter.timing - b.timing).abs() < 1e-12);
            assert!((s.batter.adjustability - b.adjustability).abs() < 1e-12);
            let d = Perception::default();
            assert!((s.perception.sigma_ang - d.sigma_ang).abs() < 1e-12 && (s.perception.weber - d.weber).abs() < 1e-12);
            assert!((s.perception.sigma_s0 - d.sigma_s0).abs() < 1e-12 && (s.perception.tau_s - d.tau_s).abs() < 1e-12);
            assert_eq!(s.discipline, Discipline::default());
            let m = PitcherAttrs::average_rhp();
            assert!((s.pitcher.arm_speed - m.arm_speed).abs() < 1e-12 && (s.pitcher.command - m.command).abs() < 1e-12);
            assert!((s.pitcher.spin_capacity - m.spin_capacity).abs() < 1e-12 && (s.pitcher.extension - m.extension).abs() < 1e-12);
            assert!((s.run_speed - LEAGUE_TOP_SPEED_MPS).abs() < 1e-12 && (s.run_tau - LEAGUE_TAU_S).abs() < 1e-12);
        }
    }

    /// MLB infielders at one position differ by about a quarter (one standard deviation, ten
    /// grade points) in fielding errors and a third in throwing errors (#908): a glove or an arm
    /// ten points worse may not be a fifth wilder, as the stored values are.
    #[test]
    fn men_differ_in_hands_and_aim_by_less_than_their_stored_values() {
        let role = Role::SS;
        let with = |a: Attr, g: f64| {
            let mut p = at_50(someone(role));
            p.attrs.set(a, value_of(a, role, g));
            (p.attrs.get(a), player_spec(&p, 6, 1, 7).fielder)
        };
        for a in [Attr::Hands, Attr::ArmAccuracy] {
            let ((stored_40, f40), (stored_60, f60)) = (with(a, 40.0), with(a, 60.0));
            let ratio = if a == Attr::Hands {
                f40.hands / f60.hands
            } else {
                f40.arm_sigma / f60.arm_sigma
            };
            assert!(ratio > 1.05 && ratio < 1.2, "{a:?}: {ratio}");
            assert!(
                (stored_40 / stored_60 - 1.44).abs() < 1e-9,
                "a save keeps its values"
            );
        }
    }

    /// Ten grade points move each game parameter the way that helps the player, and
    /// `Discipline` stops helping at 50 (the cap).
    #[test]
    fn a_higher_grade_is_a_better_game_parameter() {
        let p50 = at_50(someone(Role::CF));
        let role = Role::CF;
        let with = |a: Attr, g: f64| {
            let mut p = p50.clone();
            p.attrs.set(a, value_of(a, role, g));
            player_spec(&p, 8, 1, 7)
        };
        let s0 = player_spec(&p50, 8, 1, 7);
        assert!(with(Attr::Speed, 60.0).fielder.speed > s0.fielder.speed && with(Attr::Speed, 60.0).run_speed > s0.run_speed);
        assert!(with(Attr::Acceleration, 60.0).fielder.tau_a < s0.fielder.tau_a && with(Attr::Acceleration, 60.0).run_tau < s0.run_tau);
        assert!(with(Attr::Agility, 60.0).fielder.a_lat > s0.fielder.a_lat);
        assert!(with(Attr::Reaction, 60.0).fielder.reaction < s0.fielder.reaction);
        assert!(with(Attr::Hands, 60.0).fielder.hands < s0.fielder.hands);
        assert!(with(Attr::ArmAccuracy, 60.0).fielder.arm_sigma < s0.fielder.arm_sigma);
        assert!(with(Attr::Transfer, 60.0).fielder.transfer < s0.fielder.transfer);
        assert!(with(Attr::ReadSkill, 60.0).fielder.read_sigma0 < s0.fielder.read_sigma0);
        assert!(with(Attr::Anticipation, 60.0).fielder.antic_sigma < s0.fielder.antic_sigma);
        assert!(with(Attr::Vision, 60.0).perception.sigma_ang < s0.perception.sigma_ang);
        assert!(with(Attr::Vision, 60.0).perception.weber < s0.perception.weber);
        assert!(with(Attr::SpinRecognition, 60.0).perception.sigma_s0 < s0.perception.sigma_s0);
        // Discipline: below 50 blurs and leans to "strike"; at and above 50 honest.
        let low = with(Attr::Discipline, 40.0).discipline;
        assert!(low.c < 1.0 && low.b > 0.0);
        assert_eq!(with(Attr::Discipline, 70.0).discipline, Discipline::default());
    }

    /// A man who swings harder than another with the same grades times, places and corrects his
    /// swing less well, and one who swings slower better (docs/calibration/2026-12-26-hitters-apart.md).
    /// His eyes, and the average man, are not touched.
    #[test]
    fn a_hard_swing_costs_contact() {
        let role = Role::RF;
        let p50 = at_50(someone(role));
        let man = |grades: &[(Attr, f64)]| {
            let mut p = p50.clone();
            for &(a, g) in grades {
                p.attrs.set(a, value_of(a, role, g));
            }
            player_spec(&p, 9, 1, 7)
        };
        let (slow, plain, hard) = (
            man(&[(Attr::BatSpeed, 35.0)]),
            man(&[]),
            man(&[(Attr::BatSpeed, 65.0)]),
        );
        for (a, b) in [(&slow, &plain), (&plain, &hard)] {
            assert!(a.batter.bat_speed < b.batter.bat_speed);
            assert!(a.batter.timing < b.batter.timing);
            assert!(a.batter.bat_control < b.batter.bat_control);
            assert!(a.batter.adjustability > b.batter.adjustability);
            assert_eq!(a.perception, b.perception);
        }
        // Enough skill buys the hard swing back.
        let skill = 50.0 + 15.0 * HARD_SWING_COST / CONTACT_STEP;
        let both = man(&[
            (Attr::BatSpeed, 65.0),
            (Attr::Timing, skill),
            (Attr::BatControl, skill),
            (Attr::Adjustability, skill),
        ]);
        assert!((both.batter.timing / plain.batter.timing - 1.0).abs() < 1e-9);
        assert!((both.batter.bat_control / plain.batter.bat_control - 1.0).abs() < 1e-9);
        assert!((both.batter.adjustability - plain.batter.adjustability).abs() < 1e-9);
        // The hardest swing with the worst hands still gives a swing the game can play.
        let wild = man(&[(Attr::BatSpeed, 90.0), (Attr::Adjustability, 10.0)]);
        assert!(wild.batter.adjustability >= 0.0);
    }

    /// The §10 step of a contact skill shows in part, for his eyes as for his hands.
    #[test]
    fn a_contact_skill_shows_in_part() {
        let role = Role::B2;
        let p50 = at_50(someone(role));
        for a in [
            Attr::Vision,
            Attr::Timing,
            Attr::BatControl,
            Attr::Adjustability,
        ] {
            let mut p = p50.clone();
            p.attrs
                .set(a, value_of(a, role, 50.0 + 10.0 / CONTACT_STEP));
            let (got, one_step) = (contact(&p.attrs, a, role), value_of(a, role, 60.0));
            assert!(
                (got / one_step - 1.0).abs() < 1e-9,
                "{}: {got} and {one_step}",
                a.name()
            );
        }
    }

    /// Statcast's running splits, 2023 to 2025: how much quicker a man 1 ft/s faster is over the
    /// first 15, 30 and 90 ft, and what ten grades of `Acceleration` are over 30 ft, as a runner
    /// and as a fielder.
    #[test]
    fn quick_and_fast_men_start_as_statcasts_do() {
        let p50 = at_50(someone(Role::CF));
        let man = |a: Attr, v: f64| {
            let mut p = p50.clone();
            p.attrs.set(a, v);
            p
        };
        let runs = |p: &Person, ft: f64| {
            let (top, tau) = running(&p.attrs, Role::CF);
            let (dt, mut t, mut x) = (0.0005, 0.0, 0.0);
            while x < ft * 0.3048 {
                x += dt * bb_agents::running::accel_speed(t, 0.0, top, tau);
                t += dt;
            }
            t
        };
        let fields = |p: &Person, ft: f64| {
            let f = fielder(p, 7);
            bb_game::play::run_time(ft * 0.3048, f.speed, f.tau_a)
        };
        let mu = value_of(Attr::Speed, Role::CF, 50.0);
        let (plain, fast) = (man(Attr::Speed, mu), man(Attr::Speed, mu + 0.3048));
        let of = |g| {
            man(
                Attr::Acceleration,
                value_of(Attr::Acceleration, Role::CF, g),
            )
        };
        let (slack, quick) = (of(40.0), of(60.0));
        let near =
            |x: f64, mlb: f64, off: f64| assert!((x - mlb).abs() < off, "{x:.4} s, MLB {mlb}");
        near(runs(&plain, 15.0) - runs(&fast, 15.0), 0.017, 0.002);
        near(runs(&plain, 30.0) - runs(&fast, 30.0), 0.034, 0.002);
        near(runs(&plain, 90.0) - runs(&fast, 90.0), 0.111, 0.004);
        near(fields(&plain, 30.0) - fields(&fast, 30.0), 0.034, 0.002);
        near(
            0.5 * (runs(&slack, 30.0) - runs(&quick, 30.0)),
            0.021,
            0.002,
        );
        near(
            0.5 * (fields(&slack, 30.0) - fields(&quick, 30.0)),
            0.021,
            0.002,
        );
    }

    /// Savant's Outfielder Jump, 2023 to 2025, 642 seasons: an outfielder with 1 ft/s more
    /// sprint speed covers 0.18 +- 0.06 ft more in the first 1.5 s from the pitch's release and
    /// 0.83 +- 0.05 ft more in the next 1.5 s. Here on a straight run, without the read, which
    /// takes a little off both.
    #[test]
    fn a_faster_outfielder_gains_the_ground_statcast_measures() {
        use bb_game::play::run_dist;
        let ground = |v: f64, t: f64| {
            let mut p = at_50(someone(Role::CF));
            p.attrs.set(Attr::Speed, v);
            let f = player_spec(&p, 8, 1, 7).fielder;
            // The pitch is 0.41 s on its way.
            run_dist(t - 0.41 - f.reaction, f.speed, f.tau_a) / 0.3048
        };
        let mu = value_of(Attr::Speed, Role::CF, 50.0);
        let more = |t: f64| ground(mu + 0.3048, t) - ground(mu, t);
        let (first, second) = (more(1.5), more(3.0) - more(1.5));
        assert!((0.10..0.26).contains(&first), "{first:.2} ft");
        assert!((0.75..1.00).contains(&second), "{second:.2} ft");
    }

    /// Straight in and straight back an outfielder is slowed by the same share of his top
    /// speed, whatever it is.
    #[test]
    fn a_fast_outfielder_loses_the_same_share_in_line_with_the_ball() {
        let of = |g: f64| {
            let mut p = at_50(someone(Role::LF));
            p.attrs.set(Attr::Speed, value_of(Attr::Speed, Role::LF, g));
            player_spec(&p, 7, 1, 7).fielder
        };
        let (slow, fast) = (of(30.0), of(70.0));
        assert!(fast.speed > slow.speed && slow.back_slow > 0.0 && slow.in_slow > 0.0);
        assert!((slow.back_slow / slow.speed - fast.back_slow / fast.speed).abs() < 1e-12);
        assert!((slow.in_slow / slow.speed - fast.in_slow / fast.speed).abs() < 1e-12);
    }
}
