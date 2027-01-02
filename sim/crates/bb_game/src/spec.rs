//! A game between given players (league-spec §10.2 item 1; PLAN D10).
//!
//! A game made from a seed alone draws its own two nines (data-formats §2.4): bat speed, stance,
//! delivery and runner reads vary and the pitcher bats. A league game is made from a [`GameSpec`] instead: each player
//! comes with his whole set of abilities in the game's own physical parameters, and a side may
//! have a designated hitter. The play itself is the same code either way (D3): the spec only
//! says who is on the field.
//!
//! Since M6 a side also brings its bench and its bullpen (with each reliever's role from the
//! club's standing orders), and each pitcher his `Stamina` and the load he carries from earlier
//! days (agent-models §2.5, league-spec §3.3). The AI manager (`crate::manager`) uses them.
//! The home park is supplied alongside the spec. Still outside the spec are standing
//! orders (alignment, tactics).

use crate::game::{Game, GameResult, RunnerSpeeds};
use crate::pa::{ArsenalPitch, Knobs, Matchup, scouting_for_pa, standard_arsenal};
use crate::play::FielderAttrs;
use crate::roster::{Player, Rosters, TeamRoster};
use bb_agents::batter::{Discipline, Perception, Scouting};
use bb_agents::pitcher::PitcherAttrs;
use bb_agents::swing::BatterAttrs;
use bb_physics::ground::Field;
use crate::weather::Conditions;
use bb_rules::{Input, RulesState, step};

/// Seed-only rosters have no individual masses. Use the league-wide mean
/// (calibration-targets §11.1, `bb_league::attr::scale`) without an extra draw.
pub(crate) const AVERAGE_MASS_KG: f64 = 96.0;

/// One player as a game takes him: who he is and everything he can do, in the game's
/// parameters. Every part is his own; the game reads the parts his job in this game needs.
#[derive(Clone, Debug)]
pub struct PlayerSpec {
    /// Identity, hands, the position he plays (1–9, or 10 for the designated hitter) and his
    /// place in the batting order (1–9, or 0 for a pitcher who does not bat).
    pub who: Player,
    /// Body mass in kilograms, the same in every role.
    pub mass_kg: f64,
    /// His swing (`bats` is set by the game: the side he takes against the opposing pitcher).
    pub batter: BatterAttrs,
    /// His eyes and his judgment at the plate.
    pub perception: Perception,
    pub discipline: Discipline,
    /// His arm on the mound and his pitches (an empty arsenal: the standard one).
    pub pitcher: PitcherAttrs,
    pub arsenal: Vec<ArsenalPitch>,
    /// How he fields at the position he plays in this game.
    pub fielder: FielderAttrs,
    /// His top running speed on the bases, m/s, and the time constant of his acceleration, s.
    pub run_speed: f64,
    pub run_tau: f64,
    /// Stretch to release and time to read a move (seconds).
    pub delivery_s: f64,
    pub jump_read_s: f64,
    /// His effort budget on the mound, pitch-equivalents (agent-models §2.5, §10; 0 for a
    /// hitter, who then tires at once if he ever pitches).
    pub stamina: f64,
    /// The load he brings from earlier days (league-spec §3.3): the effort not yet recovered
    /// counts as already spent, and the manager reads his recent work.
    pub load: bb_agents::fatigue::ArmLoad,
}

/// A reliever's job in the bullpen (PLAN §10.1 "bench and bullpen roles"; league-spec §3.1
/// item 5, standing orders).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PenRole {
    /// Finishes close games he leads in the ninth or later.
    Closer,
    /// The seventh and eighth innings of close games.
    Setup,
    /// Any other inning from the sixth.
    Middle,
    /// Several innings when the starter leaves early, and blowouts.
    Long,
    /// A starting pitcher who is not starting today (league-spec §3.3). The manager never
    /// plans around him; he comes in only when the rest of the pen is used up and the man on
    /// the mound is due out in extras, at emergency fatigue or at 120 pitches.
    Spare,
}

/// One side: its nine fielders by position (index = position − 1) and its designated hitter,
/// if it uses one.
#[derive(Clone, Debug)]
pub struct TeamSpec {
    pub name: String,
    pub fielders: [PlayerSpec; 9],
    pub dh: Option<PlayerSpec>,
    /// Position players who start on the bench; `who.position` is the place he usually plays.
    pub bench: Vec<PlayerSpec>,
    /// The relievers who may pitch today, each with his role.
    pub bullpen: Vec<(PlayerSpec, PenRole)>,
    /// Its manager's style. `None`: he makes the common calls only.
    pub manager: Option<crate::style::Style>,
}

impl TeamSpec {
    fn all(&self) -> impl Iterator<Item = &PlayerSpec> {
        self.fielders.iter().chain(self.dh.iter())
    }

    /// The batter in batting slot `slot` (0–8).
    fn batter(&self, slot: usize) -> &PlayerSpec {
        self.all().find(|p| p.who.batting_order as usize == slot + 1).expect("every batting slot is filled")
    }
}

/// Both sides: index 0 away, 1 home.
#[derive(Clone, Debug)]
pub struct GameSpec {
    pub teams: [TeamSpec; 2],
    /// The game's id in its league, for the log header (league-spec §4.5); 0 for a game
    /// that is not a league game. It is not part of the game's seed or digest.
    pub game_id: u32,
}

/// Why a spec cannot be played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecError {
    /// A side's positions or batting slots are not each filled once (`TeamRoster::is_legal`).
    IllegalLineup { side: u8 },
    /// A player appears twice in the game.
    DuplicatePlayer { player_id: u32 },
    /// Body mass must be positive and finite.
    InvalidBodyMass { player_id: u32 },
    /// Speed and acceleration time must be positive, delivery and read times nonnegative. All must be finite.
    InvalidRunningMotion { player_id: u32 },
}

impl GameSpec {
    /// The rosters this spec describes.
    pub fn rosters(&self) -> Rosters {
        let team = |side: usize| {
            let t = &self.teams[side];
            let extra = t.bench.iter().chain(t.bullpen.iter().map(|x| &x.0)).map(|p| Player { batting_order: 0, ..p.who.clone() }).collect();
            TeamRoster { side: side as u8, name: t.name.clone().into(), players: core::array::from_fn(|i| t.fielders[i].who.clone()), dh: t.dh.as_ref().map(|d| d.who.clone()), extra }
        };
        Rosters { teams: [team(0), team(1)] }
    }

    pub fn check(&self) -> Result<(), SpecError> {
        for team in &self.teams {
            for p in team.all().chain(&team.bench).chain(team.bullpen.iter().map(|(p, _)| p)) {
                if !p.mass_kg.is_finite() || p.mass_kg <= 0.0 {
                    return Err(SpecError::InvalidBodyMass {
                        player_id: p.who.player_id,
                    });
                }
                if !p.run_speed.is_finite() || p.run_speed <= 0.0 || !p.run_tau.is_finite() || p.run_tau <= 0.0
                    || !p.delivery_s.is_finite() || p.delivery_s < 0.0
                    || !p.jump_read_s.is_finite() || p.jump_read_s < 0.0
                {
                    return Err(SpecError::InvalidRunningMotion { player_id: p.who.player_id });
                }
            }
        }
        let r = self.rosters();
        for (side, t) in r.teams.iter().enumerate() {
            if !t.is_legal() {
                return Err(SpecError::IllegalLineup { side: side as u8 });
            }
        }
        let mut ids: Vec<u32> = r.teams.iter().flat_map(|t| t.all().chain(t.extra.iter()).map(|p| p.player_id)).collect();
        ids.sort_unstable();
        if let Some(w) = ids.windows(2).find(|w| w[0] == w[1]) {
            return Err(SpecError::DuplicatePlayer { player_id: w[0] });
        }
        Ok(())
    }
}

impl Game {
    /// The game between the players of `spec`, with this seed. Each batter faces the other
    /// side's pitcher with his own abilities; each fielder and runner has his own.
    pub fn from_spec(seed: u64, record: bool, spec: &GameSpec) -> Result<Game, SpecError> {
        Self::from_spec_weather(seed, record, spec, Conditions::default())
    }

    pub fn from_spec_weather(seed: u64, record: bool, spec: &GameSpec, weather: Conditions) -> Result<Game, SpecError> {
        Self::from_spec_park(seed, record, spec, weather, crate::park::REFERENCE)
    }

    /// Replay a league log with no club park. The old turf crossing also
    /// affects projected bounces, even when no actual ball fell through.
    pub fn from_legacy_league(
        seed: u64,
        record: bool,
        spec: &GameSpec,
        weather: Conditions,
    ) -> Result<Game, SpecError> {
        let mut game = Self::from_spec_weather(seed, record, spec, weather)?;
        game.field.legacy_hops = true;
        Ok(game)
    }

    pub fn from_spec_park(
        seed: u64,
        record: bool,
        spec: &GameSpec,
        mut weather: Conditions,
        index: u16,
    ) -> Result<Game, SpecError> {
        let park = crate::park::get(index);
        if park.index != crate::park::REFERENCE {
            weather.elevation_ft = park.elevation_ft;
        }
        spec.check()?;
        let rosters = spec.rosters();
        let mut mus: Vec<Matchup> = Vec::with_capacity(18);
        let mu_ix: [[usize; 9]; 2] = core::array::from_fn(|side| {
            let pit = &spec.teams[1 - side].fielders[0];
            let throws = pit.who.throws;
            let arsenal = if pit.arsenal.is_empty() { standard_arsenal() } else { pit.arsenal.clone() };
            core::array::from_fn(|slot| {
                let b = spec.teams[side].batter(slot);
                let batter = BatterAttrs { bats: b.who.bats.against(throws), ..b.batter.clone() };
                mus.push(Matchup::of(PitcherAttrs { throws, ..pit.pitcher.clone() }, arsenal.clone(), batter, b.perception, b.discipline, Knobs::calibrated_m3()));
                mus.len() - 1
            })
        });
        weather.prepare(park.ball_rh_pct, &mut mus);
        let mut st = RulesState::new(rosters.lineups(), bb_rules::RulesOptions::default());
        st.lineups = Some(Box::new(crate::bench::lineups(&rosters)));
        let log = step(&mut st, &Input::StartGame);
        let sc: Vec<Vec<Scouting>> = (0..2u32).map(|side| (0..9u32).map(|slot| scouting_for_pa(&mus[mu_ix[side as usize][slot as usize]], seed, 9_000_000 + side * 100 + slot).into_owned()).collect()).collect();
        let bs = (0..2).map(|side| (0..9).map(|slot| crate::pa::break_doubt(&mus[mu_ix[side][slot]], &sc[side][slot])).collect()).collect();
        let fattrs = core::array::from_fn(|side| core::array::from_fn(|i| FielderAttrs { throws: spec.teams[side].fielders[i].who.throws, ..spec.teams[side].fielders[i].fielder }));
        let speeds = core::array::from_fn(|side| {
            core::array::from_fn(|slot| {
                let b = spec.teams[side].batter(slot);
                (b.run_speed, b.run_tau)
            })
        });
        let staffs = core::array::from_fn(|side| {
            let t = &spec.teams[side];
            crate::bench::staff(t.fielders.iter().chain(t.dh.iter()).cloned().collect(), &t.bench, &t.bullpen)
        });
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
                seed,
                spec.game_id,
                &rosters,
                weather,
                &park,
            )),
            rosters,
            sc,
            bs,
            fattrs,
            runner_start: Default::default(),
            runner_speed: RunnerSpeeds::Table(speeds),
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
            habits: core::array::from_fn(|side| {
                spec.teams[side]
                    .manager
                    .map_or(crate::style::Habits::COMMON, |m| m.habits())
            }),
            called: false,
            manage: true,
            person: [false; 2],
            signs: Default::default(),
            board: Default::default(),
            pens: Default::default(),
            walks: Vec::new(),
        };
        g.staffs[1].work[0].halves = 1;
        Ok(g)
    }
}

/// Play the whole game of `spec` with no timeline (a headless run, league-spec §10.2 item 4).
pub fn simulate_spec(seed: u64, spec: &GameSpec) -> Result<GameResult, SpecError> {
    let mut g = Game::from_spec(seed, false, spec)?;
    while g.step_pitch().is_some() {}
    Ok(g.finish())
}

/// The spec of the average game: both sides are the seed-only game's rosters (data-formats
/// §2.4) with every player at grade 50 and the pitcher batting. A game from it differs from
/// `Game::with_population(seed, _, &Population::average())` in nothing; a lab and test seam.
pub fn average_spec(seed: u64) -> GameSpec {
    let rosters = Rosters::generate(seed);
    let team = |side: usize| {
        let t = &rosters.teams[side];
        let team = TeamSpec {
            name: t.name.to_string(),
            fielders: core::array::from_fn(|i| {
                let who = t.players[i].clone();
                PlayerSpec {
                    mass_kg: AVERAGE_MASS_KG,
                    batter: BatterAttrs::average_rhb(),
                    perception: Perception::default(),
                    discipline: Discipline::default(),
                    pitcher: PitcherAttrs { throws: who.throws, ..PitcherAttrs::average_rhp() },
                    arsenal: Vec::new(),
                    fielder: FielderAttrs { throws: who.throws, ..FielderAttrs::average(i) },
                    run_speed: bb_agents::running::LEAGUE_TOP_SPEED_MPS,
                    run_tau: bb_agents::running::LEAGUE_TAU_S,
                    delivery_s: crate::running::STRETCH_S,
                    jump_read_s: 0.15,
                    stamina: if i == 0 { bb_agents::fatigue::STAMINA_STARTER } else { 0.0 },
                    load: Default::default(),
                    who,
                }
            }),
            dh: None,
            bench: Vec::new(),
            bullpen: Vec::new(),
            manager: None,
        };
        // The bench and the bullpen of the seed-only game (`crate::bench`), at grade 50.
        let (bench, bullpen) = crate::bench::seed_extras(&rosters, side, |_| BatterAttrs::average_rhb());
        TeamSpec { bench, bullpen, ..team }
    };
    GameSpec { teams: [team(0), team(1)], game_id: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::population::Population;

    fn play(mut g: Game) -> GameResult {
        while g.step_pitch().is_some() {}
        g.finish()
    }

    /// The spec path adds nothing of its own: the average spec plays the very game the
    /// seed-only path plays with an average population, digest for digest (D3: one simulation).
    #[test]
    fn the_average_spec_is_the_seed_only_average_game() {
        for seed in [3u64, 41] {
            let a = simulate_spec(seed, &average_spec(seed)).unwrap();
            let b = play(Game::with_population(seed, false, &Population::average()));
            assert_eq!(a.digest, b.digest, "seed {seed}");
            assert_eq!(a.runs, b.runs);
        }
    }

    /// A designated hitter bats and does not field; the pitcher fields and does not bat. The
    /// log's roster carries all ten, and the box score has the DH's line and the pitcher's name.
    #[test]
    fn a_designated_hitter_bats_for_the_pitcher() {
        let seed = 5;
        let mut spec = average_spec(seed);
        for (side, t) in spec.teams.iter_mut().enumerate() {
            let slot = t.fielders[0].who.batting_order;
            t.fielders[0].who.batting_order = 0;
            let mut dh = t.fielders[2].clone();
            dh.who = Player { player_id: 900 + side as u32, given: "Dee", family: if side == 0 { "Aitch" } else { "Hitter" }, number: 99, position: 10, batting_order: slot, ..dh.who };
            t.dh = Some(dh);
        }
        assert_eq!(spec.check(), Ok(()));
        let g = Game::from_spec(seed, false, &spec).unwrap();
        // The DH's batting id finds him; the pitcher has no batting id.
        let dh_id = g.rosters.teams[0].bat_agent(g.rosters.teams[0].dh.as_ref().unwrap());
        assert_eq!(g.rosters.player(dh_id).unwrap().family, "Aitch");
        assert_eq!(g.rosters.player(0x0000), None);
        assert_eq!(g.rosters.player(0x0081).unwrap().position, 1);
        let r = play(g);
        assert!(r.complete && r.warnings.is_empty());
        let b = bb_stats::box_score(&r.log).unwrap();
        for side in 0..2 {
            // The nine starters, and any pinch hitters or runners after them in their slots.
            assert!(b.batting[side].len() >= 9 && b.batting[side].iter().filter(|l| l.position <= 10).count() >= 9);
            assert!(b.batting[side].iter().all(|l| l.position != 1), "the pitcher has a batting line");
            let dh = b.batting[side].iter().find(|l| l.position == 10).expect("the DH bats");
            assert!(dh.pa >= 3 && dh.player_id == 900 + side as u32);
            // The starter first, then any relievers, each with his name.
            assert!(b.pitching[side][0].starter);
            assert!(b.pitching[side].iter().all(|l| !l.name.is_empty() && l.player_id != 0));
        }
    }

    #[test]
    fn first_base_bodies_follow_substitutes_in_live_play() {
        use bb_observe::{Bats, Hand};
        use bb_rules::subs::Sub;

        let mut seen = 0;
        for seed in 0..8 {
            let mut spec = average_spec(seed);
            let pinch = spec.teams[0].bench.first_mut().unwrap();
            pinch.who.bats = Bats::Right;
            pinch.who.throws = Hand::Left;
            pinch.batter.height = 1.78;
            pinch.mass_kg = 81.0;
            let hitter = Sub::PinchHitter {
                player: pinch.who.player_id,
            };
            let replacement = spec.teams[1].bench.first_mut().unwrap();
            replacement.who.throws = Hand::Right;
            replacement.fielder.height = 1.94;
            replacement.mass_kg = 104.0;
            let first = Sub::Defensive {
                player: replacement.who.player_id,
                position: 3,
                slot: Some(spec.teams[1].fielders[2].who.batting_order - 1),
            };
            let mut game = Game::from_spec(seed, false, &spec)
                .unwrap()
                .without_manager();
            game.substitute(0, &[hitter]).unwrap();
            game.substitute(1, &[first]).unwrap();
            let batter = game.st.batter;
            let defense = &game.rosters.teams[1];
            let first_base = defense.field_agent(&defense.players[2]);
            while game.st.batter == batter {
                let pitch = game.step_pitch().unwrap();
                if pitch.batted.is_some() {
                    let track = pitch.first_base_motion.expect("bodies at contact");
                    assert_eq!(track.runner.id, batter);
                    assert_eq!(
                        track.runner.player_id,
                        Some(spec.teams[0].bench[0].who.player_id)
                    );
                    assert_eq!(
                        track.receiver.player_id,
                        Some(spec.teams[1].bench[0].who.player_id)
                    );
                    assert_eq!(track.runner.throws, Hand::Left);
                    assert_eq!(track.runner.height, 1.78);
                    assert_eq!(track.runner.mass, 81.0);
                    assert_eq!(track.receiver.id, first_base);
                    assert_eq!(track.receiver.throws, Hand::Right);
                    assert_eq!(track.receiver.height, 1.94);
                    assert_eq!(track.receiver.mass, 104.0);
                    seen += 1;
                }
            }
        }
        assert!(seen > 0, "no live contact by a pinch hitter");
    }

    #[test]
    fn invalid_body_mass_is_rejected_even_for_substitutes() {
        let mut spec = average_spec(0);
        for mass in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let sub = spec.teams[1].bench.first_mut().unwrap();
            sub.mass_kg = mass;
            let player_id = sub.who.player_id;
            assert_eq!(spec.check(), Err(SpecError::InvalidBodyMass { player_id }));
        }
    }

    #[test]
    fn invalid_running_motion_is_refused_even_for_substitutes() {
        let mut spec = average_spec(1);
        let player_id = spec.teams[0].fielders[1].who.player_id;
        spec.teams[0].fielders[1].run_speed = 0.0;
        assert_eq!(spec.check(), Err(SpecError::InvalidRunningMotion { player_id }));
        let mut spec = average_spec(1);
        let mut bench = spec.teams[1].fielders[1].clone();
        bench.who.player_id = 9999;
        bench.run_tau = f64::NAN;
        spec.teams[1].bench.push(bench);
        assert_eq!(spec.check(), Err(SpecError::InvalidRunningMotion { player_id: 9999 }));
    }

    #[test]
    fn invalid_delivery_and_jump_times_are_rejected_before_replay() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.01] {
            for delivery in [true, false] {
                let mut spec = average_spec(5);
                let p = &mut spec.teams[1].fielders[0];
                let player_id = p.who.player_id;
                if delivery { p.delivery_s = bad; } else { p.jump_read_s = bad; }
                assert_eq!(spec.check(), Err(SpecError::InvalidRunningMotion { player_id }));
            }
        }
    }

    #[test]
    fn a_bad_lineup_is_refused() {
        let mut spec = average_spec(1);
        spec.teams[1].fielders[3].who.batting_order = spec.teams[1].fielders[4].who.batting_order;
        assert_eq!(spec.check(), Err(SpecError::IllegalLineup { side: 1 }));
        let mut spec = average_spec(1);
        spec.teams[1].fielders[3].who.player_id = spec.teams[0].fielders[3].who.player_id;
        assert_eq!(spec.check(), Err(SpecError::DuplicatePlayer { player_id: 4 }));
        // A pitcher who does not bat needs a designated hitter.
        let mut spec = average_spec(1);
        spec.teams[0].fielders[0].who.batting_order = 0;
        assert_eq!(spec.check(), Err(SpecError::IllegalLineup { side: 0 }));
    }

    /// Each player's own abilities reach the play: a side of fast runners with strong bats
    /// outscores the same side at average over many games, and nothing else differs.
    #[test]
    fn a_better_side_scores_more() {
        let (mut base, mut better) = (0u32, 0u32);
        for seed in 0..12u64 {
            let spec = average_spec(seed);
            base += simulate_spec(seed, &spec).unwrap().runs[0] as u32;
            let mut strong = spec.clone();
            for p in strong.teams[0].fielders.iter_mut() {
                p.batter.bat_speed += 2.5;
                p.perception.sigma_ang *= 0.7;
                p.perception.weber *= 0.7;
                p.run_speed += 0.5;
            }
            better += simulate_spec(seed, &strong).unwrap().runs[0] as u32;
        }
        assert!(better > base + 8, "strong side {better} runs, average side {base}");
    }
}
