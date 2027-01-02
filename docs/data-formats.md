# Data Formats Specification

**Updated 2026-12-31.** Check the [schemas](../sim/schemas/) for available fields and the [timeline writer](../sim/crates/bb_game/src/timeline.rs) for what a game records. The Three.js viewer consumes [replay JSON](../threejs/README.md#replay-boundaries). Live games take [JSON orders](#61-decision-points-and-timing). The full command envelope remains a design.

**Parent** · [Architecture](../PLAN.md#2-architecture) · **Related** · [Physics](physics-spec.md), [agent models](agent-models.md), [rules](rules-spec.md)

This guide covers the event log, play recordings, manager orders and snapshots. Keep simulation facts separate from player beliefs and from the movement the viewer fills in for older recordings.

Status tags follow the physics spec: **[S]** sourced, **[D]** derived, **[E]** estimate, plus **[C] Choice**: a design decision made here that the owner may revisit without touching any other decision.

---

## 1. Principles

1. **Two outputs, two jobs.** The event log is small, complete, and permanent. Stats come from it (PLAN §4.3). The timeline is large, visual, and optional. Playback, replays, and explanations come from it (D8, D9). No stat may read a timeline.
2. **Same build + seed + command log ⇒ same game.** Every manager command, human or AI, is recorded in the event log at the play where it took effect. Together with the game seed and the build, that log is enough to re-run a game bit for bit (PLAN §4.2). Replays still use stored timelines, because a new build will drift.
3. **SI units, sim frame, everywhere in stored data.** Field names carry units as suffixes (`_m`, `_mps`, `_s`, `_rad`, `_radps`, `_kg`). Imperial units and Savant conventions appear only in exporters (§9) and UI. Each client converts coordinates at the [display boundary](../PLAN.md#5-coordinates-and-units).
4. **Facts, not prose.** Explanations are stored as typed facts with numbers. The client turns them into sentences. This keeps the sim language-agnostic and lets explanation wording change without a schema change.
5. **The world/agent split shows in the data.** Fields that describe what an agent *believed* are grouped under `belief` or `intent` tables and never mixed into physical-fact tables. A reader can always tell a measurement from an opinion.

---

## 2. Identifiers and Time

### 2.1 Identifiers

| ID | Type | Scope | Definition |
| :--- | :--- | :--- | :--- |
| `PlayerId` | u32 | League, permanent | Assigned by the generator. Never reused |
| `TeamId` | u16 | League, permanent | |
| `GameId` | u32 | League, permanent | Schedule order within a season, plus a season prefix: `season × 100 000 + n` |
| `AgentId` | u16 | One game | `side << 8 \| slot`. `side`: 0 away, 1 home, 2 officials. `slot` 0–39 is the roster slot fixed at game start; 0xFF is the team's manager. Officials: slot 0 home-plate umpire, 1–3 base umpires |
| `PlayIndex` | u32 | One game | Increments for every **play**: each pitch, and each non-pitch action that can change game state (pickoff throw, step-off, balk, mound visit, substitution batch). Starts at 0. The simulation still keys pitch draws by pitch number so throw overs leave the pitch sequence intact |
| `PitchNumber` | u32 | One game | Counts pitches only. Stored on pitch events for convenience |
| `EventSeq` | u32 | One game | Strictly increasing across all events in the log |

`AgentId`s are stable for the whole game. A substitute takes a new, previously unused slot, so an `AgentId` never refers to two players. The roster table in `GameStarted` and in each `Substitution` event maps `AgentId → PlayerId`.

**Fielding positions** use the scorer's numbering: P=1, C=2, 1B=3, 2B=4, 3B=5, SS=6, LF=7, CF=8, RF=9, plus DH=10, PH=11, PR=12. **Bases**: 0 home (batter), 1, 2, 3, and 4 = scored.

### 2.2 Time

- **Play time** `t` (seconds) restarts at 0 at the start of each play. For a pitch, `t = 0` is the start of the pitcher's delivery. Release, plate crossing, contact, and every later moment are offsets from that.
- Stored as **f64 in the event log** (exact event times for determinism checks) and **f32 in timelines** (f32 resolves about 4 µs at 30 s, far finer than rendering needs).
- There is no game clock between plays (PLAN §9). Bullpen warm-up uses **elapsed game time**, an f64 total of play durations plus fixed between-play gaps [E: 20 s between pitches, 2 min between half-innings, 30 s per mound visit]. These gaps are rules/game parameters, so warm-up and fatigue never depend on how fast the human watches. *Built 2026-12-24 (`bb_game::bullpen`) with the gaps alone: the time a ball is in play is not counted.*

### 2.3 RNG key layout

PLAN §4.2 requires a keyed, counter-based RNG. The **key layout** is fixed here because changing it changes every game. The generator is Philox4x32-10 (`sim/crates/bb_math/src/rng.rs`).

```
key = (game_seed: u64, play_index: u32, agent_id: u16, purpose: u16, sub_index: u32)
```

`sub_index` separates repeated draws within one play: the observation number for perception, the bounce number for surfaces, the throw number for throws. A runner's advance decisions: decision *n* (from 1) uses 2*n* for its timing error and 2*n* + 1 for its read of a free ball; 1 is the first read at contact. The `purpose` registry is append-only. **Never renumber or reuse a value.**

| Purpose | Value | Used by |
| :--- | :--- | :--- |
| `PitchRelease` | 1 | Pitcher release-angle, speed, spin noise |
| `PitchSelection` | 2 | Sampling from the pitcher's mixed strategy (PLAN §8.4 entropy term) |
| `BatterPerception` | 3 | Batter observation noise |
| `SwingExecution` | 4 | Swing-placement and timing noise |
| `FielderPerception` | 5 | Landing/intercept estimate noise |
| `GlovePlacement` | 6 | Capture error |
| `ThrowExecution` | 7 | Throw direction and speed noise |
| `RunnerPerception` | 8 | Jump reads, arrival-versus-throw estimates. Sub-index 1: the first read at contact; 2n and 2n + 1: decision n's timing error and read of a loose or thrown ball (the advance from the first contact look reuses sub-index 1's observation, so it does not draw from 2n + 1); 2^20 + fielder position index (0–8): his read of that fielder's arm (agent-models §6.4); 2^21 + k: his k-th look (from 0) at a ball still in the air after his first look, while he is going on or holding partway (one count per runner and play; agent-models §6.3, the in-flight relook) |
| `SurfaceBounce` | 9 | Bounce-normal tilt (physics spec §9.3, the only world-side use) |
| `AgentPolicy` | 10 | Other sampled agent decisions (manager AI, tie-breaks). Agent BATTER, sub_index 0: the batter's pre-pitch approach, one uniform per pitch (agent-models §3.5, owner Q100, Q110: take, weigh or sit) |
| `FielderAnticipation` | 11 | A fielder's reads before he reads the ball (agent-models §5.10): sub-index 0, the pitch location before contact; sub-index 1, the bat's angle at contact; sub-index 2, the swing's lead (when the bat started forward against the pitch's arrival) |
| `RosterGeneration` | 12 | Names, uniform numbers and the batting order of a generated game roster (§2.4). Not a world draw: it happens before the first pitch and decides who the players are, never what happens |
| `RosterHands` | 13 | The throwing hand and batting side of a generated player (§2.4). Like `RosterGeneration`, drawn before the first pitch |
| `SwingEffort` | 14 | The swing's effort: its sweet-spot speed relative to the batter's `BatSpeed`, one truncated-normal draw per swing (agent-models §3.6 v2, 2026-11-14) |
| `RosterAbilities` | 15 | A generated player's abilities (§2.4 step 5; owner ruling D19, 2026-11-14). Like `RosterHands`, drawn before the first pitch |
| `FielderLook` | 16 | A fielder's look at a batted ball on its first flight (agent-models §5.1, the tracking read, 2026-11-15): six truncated normals per look (position along, across horizontal, across vertical; then velocity the same), `sub_index` = the look's number |
| `ThirdCoach` | 18 | Third-base read keyed by advised runner and nearest 60 Hz tick in play time. Four truncated normals for ball motion and one for timing. |
| `Weather` | 19 | Season or exhibition weather seed, day, home club, sub-index 0. Gusts use the game seed, play index, agent 0 and sub-index 1. |

**League purposes (256–511; league-spec §4.6).** League draws are not game draws: they happen when a player, a schedule or a park is made, never during a play. A league stream's key reads `(stream_seed, subject, facet, purpose, draw)`: `play_index` holds the subject (a `PlayerId`, a team, a class), `agent_id` the facet of the subject and `sub_index` the draw number. The layout of each stream is in its module header in `sim/crates/bb_league/src`.

| Purpose | Value | Used by |
| :--- | :--- | :--- |
| `PlayerFrame` | 256 | A generated player's role, age, name origin, hands, height, build, arm slot and extension |
| `PlayerAbilities` | 257 | His peak abilities (family and own draws) and his archetype |
| `PlayerBlueprint` | 258 | His gap at 18, bloom and longevity |
| `PlayerIdentity` | 259 | His name, number, traits, arsenal and stance |
| `ScoutError` | 260 | A scout's fixed error on one attribute of one player (league-spec §8) |
| `ScheduleBuild` | 261 | The schedule generator |
| `ParkCreate` | 262 | A generated park |
| `TieBreak` | 263 | Exact ties in standings and draft order |
| `Bootstrap` | 264 | The startup history and the startup draft order |
| `CpuTieBreak` | 265 | Exact ties in a CPU GM's choices |
| `GmPersonality` | 266 | Each CPU club's GM personality (league-spec L28) |
| `Chronicle` | 267 | The made-up hundred years before Season 1 ([league-history](league-history.md)). The subject is the year |
| `ManagerStyle` | 268 | The clubs' field managers (league-spec §7.3 item 5). Facet 0: a club's first style. Facet 1: a man's age, style and name (the subject is his number). Facets 2 and 3: if a club's manager goes in a winter, and if the next one has managed before (the subject is the club, the draw is the season) |
| `DayOff` | 269 | If a regular hitter has the day off (league-spec §3.3 item 6). The subject is the player, the play index is the league day, in the season's stream |
| `ClubTeaching` | 270 | How well each club teaches its young players (league-spec §5.2 item 1.6), one shuffle for the league |

**`derive(parent, child) → u64`** (`bb_math::rng::derive`): one Philox block with key `parent` and counter `[child low 32 bits, child high 32 bits, 0x44455249, 0]`; the result is output word 1 in the high half and word 0 in the low half. `stream_seed = derive(league_seed, 0x4C454147)`, `season_seed = derive(league_seed, season)`, `game_seed = derive(season_seed, game_id)`.

The game seed is `derive(season_seed, game_id)` (PLAN §4.2). Because the RNG is counter-based, **no RNG state is ever saved**. Snapshots (§7) need only the seed and the indices.

### 2.4 Game rosters (owner backlog A2; interim until the league generator, M7)

**Since 2026-12-23** the Three.js exhibitions take their clubs from the league generator (`bb_league::exhibition`). The rosters below remain for `Game::new` and `Game::with_park`: the labs, the paused Unreal client and the viewer's test pool (`three_replay --average-players`).

Every game has a **roster** for each side: who the players are. A roster is identity only. Until the league generator assigns abilities, a generated game draws one, each batter's `BatSpeed` (step 5); every other attribute stays average.

**One team, nine players.** Until substitutions and the designated hitter exist, a side has exactly nine players, one per fielding position 1–9, and the pitcher bats. Each player has:

| Field | Type | Rule |
| :--- | :--- | :--- |
| `player_id` | `PlayerId` | Unique in the game. Without a league, away players are 1–9 and home players 10–18, in position order |
| `given`, `family` | text | From the name pools below. ASCII only for now (C buffers and the client's caption check assume it); diacritics wait for the client's fonts [Proposed] |
| `origin` | name-pool id | Which pool the name came from, kept so that a player's look can match his name later (backlog L2) |
| *nationality* (not stored) | `bb_league::nationality::Nationality` | The generator draws the name pool first to keep every existing league and save unchanged. It then draws the player's country from those that use that pool, so name and country always agree. English → United States, Canada, Australia. Spanish → Dominican Republic, Venezuela, Cuba, Puerto Rico, Mexico, Panama, Colombia. Japanese → Japan. Korean → South Korea. The draw depends only on the league stream seed, player id and pool (`PlayerIdentity`, facet 5). Estimated shares [E] in the module header sum to each pool's weight. Choosing the pool by country and adding per-country pools will wait until the open PRs merge because this changes `roster.rs` and stored `origin` values (append only, starting at 5). The helper `nationality::origin_from_byte` returns `None` for unknown bytes. The Three.js recordings send the country's two-letter code on every actor with a `playerId` (`country`), and the player cards show its name. A retired player's pool is read back from his family name, which is in one pool only. The save decoder in `codec.rs` rejects them, so a future save using a new origin will fail to load until the decoder recognizes it. |
| `number` | 1–99 | Uniform number, unique within the team. Here an even draw; league players and exhibitions wear numbers by position as real men do ([league-spec §4.1](league-spec.md) step 9) |
| `position` | 1–9 | Scorer's numbering (§2.1); every position is filled exactly once per team |
| `batting_order` | 1–9 | Unique within the team; the pitcher bats ninth |
| `throws` | `Hand` (left, right) | The hand he throws with; his glove is on the other. Drawn from his position (below) |
| `bats` | left, right or switch | The side of the plate he bats from. A switch hitter stands on the side opposite the pitcher's throwing hand. Drawn from his throwing hand (below) |

**Two agent ids per player (interim).** The code predates this section and gives a player one id while he bats and runs, and another while he fields: the **batting id** `side << 8 | batting_order` and the **fielding id** `side << 8 | 0x80 | position`. Both are RNG key components, so merging them would change every game. Until then the roster is the only place that knows the two ids are one man, and it resolves either one.

**Bench, bullpen and substitutes (2026-12-15, interim).** The substitution work (rules-spec §9) kept these ids instead of §2.1's roster slots: **a substitute takes over the ids of the batting slot and the position he enters**, and each `Substitution` event (§4.3: `in_player`, `batting_slot`, `position`) says who is behind them from that play on. So an id can name two players in one game, one after the other; readers map an id to a player through the header roster and the `Substitution` events (`bb_stats::box_score` does). The header roster lists the bench and the bullpen after the nine, with `agent_id` and `field_agent_id` 0, batting order 0 and the position each usually plays (1 for a pitcher). A game generated from a seed alone draws each side's extras after both nines (so the nines are unchanged): eight relief pitchers, then a catcher, a second baseman, a third baseman and a center fielder (`roster::EXTRA_POSITIONS`), with the same name, number and hand rules, under the stream ids `side << 8 | 0x40 | k` and player ids `100 + 20 × side + k`. Their `BatSpeed` and stance are drawn like the nine's, under the same stream ids.

**Generation.** With no league, the roster is generated from the game seed alone, so the same seed always gives the same players. All draws use `RosterGeneration` (§2.3; the hands use `RosterHands`) at `play_index` 0, and a draw of an index below *n* is `floor(u · n)` for a uniform `u` in (0, 1). Teams are generated away first, players in position order 1–9.

1. **Name.** Stream `agent_id` = the player's fielding id, `sub_index` = 2*a* for attempt *a* = 0, 1, …. Three draws in order: the pool (by the pool weights), the given name's index in that pool, the family name's index. If an earlier player **in the game** (either team) already has that family name, or an earlier teammate that given name, the attempt is rejected and the next one drawn; so a family name identifies one player in a game, and play-by-play can use it alone.
2. **Number.** Same stream id, `sub_index` = 2*a* + 1, one draw: `1 + floor(u · 99)`. Rejected if a teammate has it.
3. **Batting order.** Stream `agent_id` = the team's manager (`side << 8 | 0xFF`), `sub_index` 0. A Fisher–Yates shuffle of the eight position players, listed catcher to right field (positions 2–9): for *i* = 7 down to 1, swap entries *i* and `floor(u · (i + 1))`. The result bats first to eighth; the pitcher bats ninth. With every player average the order carries no meaning yet; the manager AI sets it from ability later (M6).

4. **Hands (owner backlog A1).** Stream `agent_id` = the player's fielding id, purpose `RosterHands`, `sub_index` 0. Two draws in order. *Throwing hand:* left if `u` is below his position's share of left-handed throwers, `THROWS_LEFT` [E]: pitcher 0.27, first base 0.35, left field 0.25, center field 0.20, right field 0.25, and 0 at catcher, second, third and shortstop (a left-hander there has to turn his body to throw across the infield, so teams do not play one). *Batting side:* from his throwing hand [E]: a right-handed thrower bats left if `u` < 0.24, switch if `u` < 0.38, else right; a left-handed thrower bats left if `u` < 0.88, switch if `u` < 0.92, else right. Together these put 32% of position players on the left side, 13% switch and 55% on the right, so by these tables 45% of position players' turns against a right-handed pitcher are taken from the left side (32.4% left plus 12.7% switch) (MLB: 44% in 2012, 49% in 2026, switch hitters batting left included; switch hitters 14% of plate appearances). The names and numbers of every seed are unchanged by this step, because it has its own purpose.

5. **Bat speed (owner ruling D19, 2026-11-14).** Stream `agent_id` = the player's fielding id, purpose `RosterAbilities`, `sub_index` 0. One standard normal z, truncated at ±3 by rejection (calibration-targets §11.1); each normal is Box–Muller on two uniforms u₁, u₂: `√(−2 ln u₁)·cos(2π u₂)` first, the sine branch for the next. His `BatSpeed` grade is `50 + 10z` and its value `32.0 + 1.25·z` m/s (agent-models §10: μ 32.0, σ_pop 1.25). Every player is drawn, the pitcher too, in position order; the batter in each slot swings at his own `BatSpeed`. Position shifts (calibration-targets §11.2) and the `BatSpeed`–`BatControl` correlation wait for the league generator, which draws the other attributes. Not stored in the event log yet: like the rest of the roster's draws it is a function of the seed. `bb_game::population`; the independent oracle is `analysis/oracle/roster_oracle.py batspeed SEED`.

**What the hands do in a game.** The pitcher of the fielding side throws with his hand (a left-hander is the right-hander's mirror image: release point and spin, agent-models §2.2). The batter stands on his side of the plate, a switch hitter on the side opposite that pitcher's hand; his eyes, swing and body are there, and the fielders read his swing as a left- or right-handed one (agent-models §5.10). A fielder releases his throws from his throwing-arm side (agent-models §5.5). Abilities are still average apart from `BatSpeed` (step 5): two players differ only in their hands and their bat speed.

**A game between given players (league games; `bb_game::spec`, 2026-12-14).** A league game is not generated from its seed: `Game::from_spec(seed, record, &GameSpec)` takes each side's nine fielders and, if it uses one, its **designated hitter** (D10). Each `PlayerSpec` carries the roster fields above and the player's own abilities in the game's physical parameters: swing, eyes, strike judgment, arm and pitches on the mound, fielding at the position he plays, and running speed. The differences from a generated roster:

- `position` 10 is the designated hitter: he bats and does not field. A pitcher whose side has a DH has `batting_order` 0 and no batting id; `player_id` values are the league's.
- A side is legal when positions 1–9 are each filled once, batting places 1–9 are each filled once, and a `batting_order` of 0 appears only on the pitcher of a side with a DH. `Game::from_spec` refuses anything else, and a player listed twice.
- The log header's roster lists all ten players of such a side. Box-score lines carry `player_id`; the pitcher's line is found by position 1, since he may have no batting id.
- A spec with every player at grade 50 and no DH plays the same game, digest for digest, as the seed-only game with an average population (test `the_average_spec_is_the_seed_only_average_game`).
- Not in a spec yet: substitutions, the bench and bullpen, fatigue, the park and standing orders (PLAN M6; league-spec §10.2).

**Name pools [E].** Four pools, each a list of given names and a list of family names, with weights near the make-up of professional baseball: English 0.62, Spanish 0.28, Japanese 0.06, Korean 0.04. No family name appears in two pools. The lists live in `bb_game::roster`; **reordering or editing them changes every generated roster**, so they are append-only in spirit once the owner has seen names he likes. Any full name is a chance pairing of two common names; none is taken from a real player.

**Where the roster goes.**

- `Game` carries it, and the rules state's lineups are built from it.
- **Event log:** the `LogHeader` holds a `GameConfig` whose two `TeamConfig.roster` lists carry every field above (`RosterEntry.agent_id` is the batting id, `field_agent_id` the fielding id). The header is outside the digest (§4.4), so adding rosters changed no stored digest. Statistics read names only from here (PLAN §4.3).
- **Play-by-play:** a line that ends a plate appearance starts with the batter's family name ("Ramirez: Single to left").
- **Timeline:** `PlayTimeline.batter` is the batting id of the batter the pitch was thrown to.
- **C ABI:** `bb_game_roster(game, side, batting_slot)` and `bb_game_player(game, agent_id)` fill a `BbPlayer` (ids, name, number, position, batting order, hands); `BbPlayInfo.batter` gives the batter of a play.

---

## 3. FlatBuffers Conventions

All four formats are FlatBuffers. Schemas live in `sim/schemas/` and are compiled for Rust (sim) and C++ (Unreal client).

| File | Namespace | Root type | `file_identifier` |
| :--- | :--- | :--- | :--- |
| `sim/schemas/common.fbs` | `bb` | (none: shared structs, enums, `ProducerInfo`) | |
| `sim/schemas/events.fbs` | `bb.ev` | `PlayRecord` (and `LogHeader`, `LogFooter`) | `BBEV` (play frames); `BBEH` header and `BBEF` footer frames (§4.1) |
| `sim/schemas/timeline.fbs` | `bb.tl` | `PlayTimeline` | `BBTL` |
| `sim/schemas/commands.fbs` | `bb.cmd` | `CommandEnvelope`, `CommandResult` | `BBCM` |
| `sim/schemas/snapshot.fbs` | `bb.ss` | `SaveState`, `ViewState` | `BBSS` |
| `sim/schemas/config.fbs` | `bb.cfg` | `GameConfig` (rosters, park, rules options, seed) | `BBCF` |

Rules for every schema:
- **Every table field has an explicit `(id: N)`**, so reordering source lines can never change the binary layout.
- **Every enum has explicit values** and starts with `Unknown = 0`.
- **Structs** for fixed small groups: `Vec3d` (3×f64), `Vec3f` (3×f32), `Quatf` (4×f32, x,y,z,w). Event logs use `Vec3d`; timelines use `Vec3f`.
- **No defaults that carry meaning.** A field whose absence and zero differ is a table or uses an explicit `has_` flag.
- **Strings** only for human text (names, park name). Never for keys or types.

Common types (sketch; M0.5 writes the real file):

```fbs
namespace bb;

struct Vec3d { x: double; y: double; z: double; }
struct Vec3f { x: float;  y: float;  z: float;  }
struct Quatf { x: float;  y: float;  z: float;  w: float; }

enum Side : ubyte { Unknown = 0, Away = 1, Home = 2, Officials = 3 }
enum Hand : ubyte { Unknown = 0, Left = 1, Right = 2, Switch = 3 }

table ProducerInfo {
  schema_major: ushort (id: 0);
  schema_minor: ushort (id: 1);
  sim_version: string (id: 2);          // crate semver
  git_commit: string (id: 3);           // "dirty" suffix if uncommitted changes
  physics_params_hash: [ubyte] (id: 4); // BLAKE3 of the canonical parameter set
  rules_version: ushort (id: 5);
  scorer_version: ushort (id: 6);
  belief_tables_hash: [ubyte] (id: 7);  // learned tables in use (PLAN §8.5)
}
```

---

## 4. Event Log

### 4.1 Container

One log per game. A log is a sequence of **size-prefixed** FlatBuffers:

```
LogHeader  PlayRecord(0)  PlayRecord(1)  …  PlayRecord(n)  LogFooter
```

- `LogHeader`: `ProducerInfo`, `GameId`, game seed, and the full `GameConfig` (rosters, lineups, park, rules options). Everything needed to re-run the game except the commands, which are in the plays.
- Club games fill the existing `GameConfig.park.name` and `park_id` (the permanent home club ID, 0–29). A missing or empty name selects Cedar Hollow even when weather and elevation are present. ID zero alone cannot distinguish Boston from an old record. Reference games omit the name and leave the ID at its original default. League saves rebuild the park choice from each log without changing the SQLite schema. Replaying an unnamed league game uses the earlier short-hop detection for both the ball and the fielders’ projections. Newly scheduled games use the home park and corrected detection, even in an older save.
- Schema 0.7 adds the first pitch (`first_pitch_min`, minutes after midnight by the park's clock), the league day and whether the sun is out (`sunny`) to `GameConfig.park`; zero means not known, as in older logs, and such a game has no sun. The replay's `weather` object gets `firstPitchMin` and `sunny`. The saved `cache_game_derived` row is version 2; version 1 still reads.
- Schema 0.6 records game conditions in `GameConfig.park` with mean wind in mph toward a bearing in degrees clockwise from centre, temperature in °F, relative humidity in percent, elevation in metres, density in kg/m³ and a rain flag. A missing park leaves weather unknown in old box scores. League records rebuild from the same header. The client can read `bb_game_weather` before play or the `weather` object from `bb_league_box` after play. Both report elevation in feet.
- `PlayRecord`: `play_index` and an ordered vector of `Event`s for that play. One record per play allows streaming, random access by play, and a per-play hash. Use `PitchStep.log_index` to look up a pitch in `LogView.plays`. A pickoff has its own record and leaves `PitchStep.play` and `PitchReleased.pitch_number` counting pitches only. Read the outs and runners at delivery from `PitchStep.outs_before` and `PitchStep.viz.delivery.runners` because a throw over can change either before the next pitch. The pickoff clip names a throwing error, and who made it, in its summary. Its tracks and base-touch markers include the awarded advances through the last arrival.
- `LogFooter`: final score, the per-play digest list, and the game digest (§4.4).
- **Frame identifiers [C, M0.5]:** header frames use `BBEH`, play frames `BBEV`, footer frames `BBEF`, so a reader never infers a frame's type from its position. A log without a `BBEF` frame is unfinished and is rejected by the finished-log reader. The footer must list exactly one digest per play, in order, with matching `play_index`.
- **Storage:** files use the `.bbev` extension. In a league save (SQLite, M7), each game's log is a row with the whole container as one zstd-compressed blob. Compression is outside the hashed bytes.
- **Size budget [E]:** about 300 bytes per pitch on average, roughly 100 KB per game, roughly 100 MB per 972-game season. A season keeps every event log.

### 4.2 Event envelope

```fbs
namespace bb.ev;

table Event {
  seq: uint (id: 0);         // EventSeq
  t: double (id: 1);         // play time, s
  body_type / body: EventBody (id: 2, 3);  // union
}
```

### 4.3 Event types

Grouped by producer. "Physical" events record what the world did. "Rules" events record what the rules engine decided. "Bookkeeping" events are the scorer's rulings and the manager's commands. The union is append-only (§8).

**Game flow (rules)**

| Event | Key fields |
| :--- | :--- |
| `GameStarted` | roster table (`AgentId → PlayerId`, position, batting order), starting pitchers, park id, rules options |
| `HalfInningStarted` | inning, top/bottom |
| `PlateAppearanceStarted` | batter, pitcher, catcher, base-out state, score, batter height (sets the zone) |
| `PlateAppearanceEnded` | result code (§4.5), outs recorded, runs scored, RBI |
| `HalfInningEnded` | runs, left on base (the engine's own claim of runners left on base, OBR 9.02(g), rules-spec §4.1; **readers recompute** LOB from `RunScored`/`RunnerOut` and do not trust it; logs written before 2026-11-14 carry the old undercount there. The field's meaning is unchanged, only its engine value became correct, so no schema or behavior version moves.) |
| `GameEnded` | final score, innings, reason (regulation, walk-off, extra innings) |

**Pitch (physical, then rules)**

| Event | Key fields |
| :--- | :--- |
| `PitchReleased` | pitcher, `PitchNumber`, pitch type thrown, release `r`/`v`/`ω` (Vec3d, SI), `t_release`. Also the pitcher's **intent**: type, target (x, z) at the plate plane, directive in force |
| `PitchCrossed` | crossing time, position and velocity at the judgment plane (physics spec §10), zone top/bottom used, `in_zone` (geometric), or `bounced_before_plate` with the bounce point |
| `SwingRecorded` | `swung`, `check_swing` and whether it was judged a swing, commit time, swing placement θ actually executed, bat speed, attack angle, and **contact** or **miss**: contact time, offset (vertical, along-axis), u*; on a miss, closest approach. Also `batter_read`: dominant pitch-type hypothesis and its weight at commit (the one belief kept in the log, for perception analytics) |
| `PitchResult` | ball, called strike, swinging strike, foul, foul tip, in play, hit by pitch, hit umpire. New count |

**Ball in play (physical)**

| Event | Key fields |
| :--- | :--- |
| `BattedBall` | exit velocity vector `v′`, spin `ω′`, launch angle, spray angle, projected distance (physics spec §12) |
| `BallContact` | what the ball touched: `Ground` (surface type, point), `Wall` (segment, height), `Pole`, `Base`, `Body` (agent), `Glove` (agent). Point and post-contact velocity |
| `FielderAction` | agent, kind: `Catch`, `Deflection`, `Bobble`, `Pickup`, `Block`, `Miss`. Glove pose error, ball speed at capture |
| `Throw` | thrower, intended receiver and base, release `r`/`v`, transfer time, outcome (caught, short hop, wide, past) |
| `BallDead` | reason (out of play, home run, ground-rule double, time called). Written since 2026-11-14 for balls leaving the playing field: `HomeRun`, `GroundRuleDouble`, or `OutOfPlay` (a foul ball or a throw), before the awards it brings |

**Runners and outs (rules)**

| Event | Key fields |
| :--- | :--- |
| `RunnerAdvanced` | runner, from base, to base, arrival time, cause (hit, walk, steal, error, wild pitch, …) |
| `RunnerOut` | runner, base, kind (force, tag, fly-out, strikeout, …), putout agent, assist agents (on every out since schema minor 8; before that on steals and pickoffs alone) |
| `RunScored` | runner, time, batter credited with the RBI if any |
| `StolenBaseAttempt` | runner, jump time after the pitcher's first move, result. A double steal records both attempts even if the throw goes out of play. |

**Bookkeeping**

| Event | Key fields |
| :--- | :--- |
| `ScorerRuling` | hit kind (1B/2B/3B/HR) or error (agent, kind: fielding/throwing) or fielder's choice, earned/unearned run marks, wild pitch / passed ball, sacrifice. `scorer_version` |
| `ScorerEvidence` | the numbers behind each ruling, such as the counterfactual time margin of an ordinary clean play. Lets a later scorer version re-rule from the log without re-simulating (PLAN §4.3) |
| `ManagerCommandApplied` | the full `Command` (§6) as accepted, the issuing manager, human or AI |
| `Substitution` | out agent, in agent (new slot), new position, batting-order slot; pitching changes included |
| `AlignmentChanged` | team, infield and outfield alignment, each fielder's assigned home position |
| `MoundVisit` | team, visits used |
| `WarmupState` | pitcher, state (cold, warming, ready, overwarmed), pitches thrown in the pen. Emitted on change |
| `PhysicalLoad` | agent, kind (pitch effort, sprint, dive, collision, HBP energy), amount in J or a defined load unit. Feeds fatigue now and injuries later (PLAN §11, D18) |

For each live ball `ScorerEvidence` records the batter and starting runners, the first
handling (including a glove deflection), the first secure possession and its location,
each runner's actual base touches (including the batter's first-base touch when present),
and the origin, target, base and time
of each throw, including whether the defense chose it as an attempted out rather than a
routine return, and the batter's running goal at release. A fielder's attempt to carry
the ball to another base is recorded separately from throws. `has_margin` distinguishes a computed reference margin from absent evidence;
`clean_play_margin_s` is actual first touch minus the arrival of the set grade-50 reference
throw. It is computed after the play from the first secure possession, not used by agents.
No margin is asserted when the batter never touched first or the ball was not secured. A
reference throw that lands short continues through the noise-free bounce model; one that
never reaches the bag has a negative-infinite margin.
Runner outs and their destination bases are recorded by `RunnerOut`.

**Misplays (schema minor 8, 2026-12-25).** `ScorerEvidence.misplays` has a `ScorerMisplay` row for each out that a misplay lost and each base that a runner took because of it: who, which kind, when, the runner and the bases, by how much a clean play from that moment beats him (`clean_margin_s`), and the facts for ordinary effort (`reach_frac`, `ball_speed_mps`, `off_feet`, `in_place`, `in_flight`). `after_out` says that an out had been made on the play already. The rows are facts; the scorer decides what is an error (rules-spec §10.2). A clean play that never loses the race, as with an awarded base, has an infinite margin.

**Bunts (schema minor 9, 2026-12-27).** `ScorerEvidence.bunt` says whether the batter bunted the ball, and what for: `None`, `Sacrifice` or `ForHit`. The scorer needs the reason for a sacrifice (rules-spec §10.4). Older logs have `None`.

*Reading rules (Codex unreviewed-merges review, 2026-11-14):* `ScorerThrow.batter_goal` caps the batter's hit value for any attempted throw at a preceding runner, before or after his first touch (the touch time gates only the fielder's-choice decision); a throw to first with `t_release` after `first_touch_s` never supplies his arrival; a caught foul is a sacrifice fly only by the same fielder rule as a fair fly; the walk-off cap applies to every hit record form but a home run; `RunnerOut` kind `Appeal` denies the hit only for a runner forced by the batter (his start base's lower bases occupied in `runners`).

Added with the scorer review (2026-11-14): every `ScorerThrow` and `ScorerCarry` names the runner it was meant to retire (`runner`; 0 for a routine return or unknown), so the scorer can tell a play on a preceding runner from one on the batter-runner. `has_batter_eta` / `batter_eta_s` give, when the play ended before the batter touched first, when he would have touched it running as he was; `clean_play_margin_s` then uses that arrival. The reference fielder in the margin has the actual fielder's get-up, turn and footwork at the catch and a grade-50 transfer (`LiveOutput.ref_set_s`, not logged on its own). All appended fields; old logs read with them absent (`ScorerEvidence` without `runners` is treated as pre-A12 evidence and rulings from it are `Undetermined`, never outs).

The scorer also reads, from the same play record: `BallDead` with reason `OutOfPlay` (a thrown
ball left the field and bases were awarded; the batter reaches only by that award unless
`first_touch_s` precedes the last throw's `t_release`), `RunnerAdvanced.cause = Award`, and
`PlateAppearanceEnded.result`. `ScorerRuling` is not written yet: rulings are derived on read
(`bb_stats::scorer`, `scorer_version` 11), so a better scorer re-rules old logs. Version 11 charges errors from the misplay rows and leaves unearned runs out by playing the inning again without them; in older logs, which have no rows, only the earned runs of a man who reached on a throw out of play change. Version 9 distinguishes later outs from earlier ones when advances were recorded together or only the batting result records the error. Version 8 checks for a force before a dropped relay at first when deciding RBI credit. Version 7 excludes outs after the error when deciding whether a clean play would have ended the inning, so a later tag on the batter preserves an RBI earned with fewer than two outs. Version 6 withholds an RBI when a missed force would have ended the inning, including after another out on the same play. Version 5 counts the batter left on base when another runner makes the third out before he reaches first, regardless of the saved result. Opening a save rebuilds older cached statistics. Read-only verification also recognizes version 7 and 8 checksums on layout 2 when the logs reproduce all stored rows and the full run environment. The log and save layouts are unchanged.

Version 4 keeps recorded choices supported by safe advances in older logs, checks stored hits against first-base touches and advances on throws or errors, and preserves pitching responsibility across multiple forces.

Version 3 rechecks stored hits against the first play and infield tags and accounts for dropped double-play relays in RBI. Version 2 introduced the requirement for an identified preceding runner for an unsuccessful choice and the putout limits in the OBR 9.06 Comment.

### 4.4 Determinism digest

- `digest_n = BLAKE3(digest_{n−1} ‖ bytes(PlayRecord_n))`, with `digest_{−1}` = 32 zero bytes.
- The **game digest** is the last `digest_n`. The header is excluded, so a build that only changes `git_commit` but not behavior still produces the same digest.
- The per-play list in the footer finds the first divergent play in one comparison pass.
- **M0 exit test:** the same game run twice gives the same game digest. Later, a CI job compares digests across platforms (PLAN §4.2 goal, not guarantee).
- This requires the writer to build buffers deterministically: fixed field-write order and no map iteration. The FlatBuffers Rust builder is deterministic for an identical call sequence.

### 4.5 Plate-appearance result codes

`Single, Double, Triple, HomeRun, Walk, IntentionalWalk, HitByPitch, Strikeout, StrikeoutDroppedThirdReached, GroundOut, FlyOut, LineOut, PopOut, ForceOut, FieldersChoice, DoublePlay, TriplePlay, ReachedOnError, SacrificeBunt, SacrificeFly, CatcherInterference`. Append-only like every enum. Accounting tests (`PA = AB + BB + HBP + SF + SH + CI`) are written against these codes.

### 4.6 Statistics read from the log

Statistics are pure functions of this log (PLAN §4.3). The readers are `bb_stats::box_score` (the official scorer's box score) and `bb_stats::game::game_book` (every player's lines and splits; [stats-engine-spec.md](stats-engine-spec.md)). Three facts of the log's layout that a reader must know:

1. One `PlayRecord` is one pitch: its physical facts first, then the rules events it produced.
2. The next half-inning's `HalfInningStarted` and the next batter's `PlateAppearanceStarted` are written at the end of the record that ended the one before. So the side in the field for a record is the side of the pitcher in its `PitchReleased`, and `PlateAppearanceStarted.pitcher` is not reliable at the start of a half-inning.
3. `PlateAppearanceStarted.base_out`, `runners` and the scores are not written. A reader tracks the bases from `RunnerAdvanced`, `RunnerOut` and `RunScored`; a test holds that tracking equal to `ScorerEvidence.runners` on every ball in play.

**Stored stat lines.** A league save keeps statistics in three cache tables: the player rows, the run environment, and a checksum of the scorer version and each season's rows that is checked when the save is opened (league-spec §9.2; stats-engine-spec §6). A stored line is a count and that many whole numbers, each in LEB128 (7 bits a byte, low bits first). Counters are append-only: a new one goes at the end and a reader gives a missing one 0, as for a table's new field (§8). A row of `cache_stat_line` is a version byte (1), then sections: a tag (1 batting, 2 pitching, 3 fielding), a split number or a position, and a line. The save's layout version did not change for these tables: they are rebuildable from the logs and outside every digest.

---

## 5. PlayTimeline

### 5.1 Purpose and lifetime

One `PlayTimeline` per play, returned by the sim when the client advances (PLAN §2 live loop). It contains everything needed to animate the play, overlay telemetry, and explain it, without calling the sim again.

**Retention:**
- Live game: the director keeps a bounded pitch history in memory for instant replay (`HistoryMax` in `client/Source/BaseballClient/BbDirector.h`).
- Saved (D9, 2026-11-18; extended the same day after the saved-plays review): `client/Source/BaseballClient/BbSavePlay.cpp` writes a `.toml` next to a `.timeline` file holding the recorded `PlayTimeline` (`BBTL`) FlatBuffer bytes, both in `saved-plays/`. The save is taken from the play the last drawn frame showed, copied when the dialog opens, so a handoff to the next pitch cannot change it. During the walk back into place after a play, that play is the one being walked back from. The `.toml` keys:
  - Exhibition plays use `seed`. League plays use `league` (save filename), `season`, `day`, `game_id`, `away_abbr`, `home_abbr`, `away_name` and `home_name`. These identify the game without needing the league file to play it back.
  - Optional `away_uniform` and `home_uniform` strings record `place` and `name` as semicolon-separated key/value pairs. A complete uniform also records `cut`, `primary`, `accent` and `home`. The three colours are six-digit sRGB hex values. If the cut or colours are missing or invalid, the viewer keeps the recorded lettering on the default road or home uniform. Older clips with no uniform fields use the exhibition defaults.
  - `play`, `commit` (the build's short sha, `-dirty` with any uncommitted or untracked change; written by `client/Build/stamp-commit.sh` before every build), `saved`, `comment`;
  - `timeline` (file name) and `timeline_md5` (MD5 of that file, hex; binds the file to this save, so a damaged file or another game's play of the same number is refused);
  - the board before the pitch: `inning`, `half`, `outs`, `count`, `score`, and `bases` (runners on, bit 0 first, bit 1 second, bit 2 third);
  - `board_before` and `board_after`: `"first=<inning of the first column>;away=<runs by inning>;home=<runs by inning>;hits=<away>,<home>"`, the line score and hit totals the park's board shows before the pitch and after the play (the sim's box score through the play before and through the play);
  - `away_1` .. `away_9`, `home_1` .. `home_9` (side and batting order): `"id=;bat=;field=;number=;pos=;bats=;throws=;given=;family="`, the players in those slots on this pitch (`BbPlayer`). With a designated hitter (position 10), `away_0` or `home_0` holds the pitcher. Each pitch carries its own lineup after substitutions. Only the team at bat may have a pinch hitter or runner awaiting a defensive position (`field=65535`). League recordings require all nine defensive positions for the home team in the top half and the away team in the bottom half. Use the half at the start of the pitch, even on the third out.
  - `park`: `"fence=;foul=;backstop=;dugout=;rubber=;dirt=;poles=lx,ly,rx,ry;bases=x,y,x,y,x,y;wall=x,y,top,kind/..."`, the walls and heights as the physics had them (`BbPark`, metres, sim frame, floats written to 9 significant digits).
  `client/run.sh -BbSavedPlay=<path to .toml>` replays the recorded timeline with no re-simulation, using the recorded players and park, so names, numbers, throwing hands and walls are as seen on the saving build. Before it plays, the viewer refuses a file (with a banner and a log line, and never a live game) when: the argument is empty; the TOML cannot be read or lacks `play` or a game identifier (exhibition seed or league details), or a league play lacks its roster or park; the TOML has no `timeline` (a legacy save: the banner names the commit that could show it); the timeline file is missing, does not match `timeline_md5`, is not a readable `BBTL`, holds a summary that is not finite, has a duration outside (0, 120] s, has frames (sampled across the play, ends included) with no actors or a position that is not finite, or is another play than `play`. An older save without `bases`, `board_*`, players or `park` still opens: the runners are taken from who stands near a base at release (within 8 m), the board shows no hit totals (a dash) and an empty line score, and a note on screen says the names and park come from the current build. A legacy `.toml` has a comment line saying it cannot be replayed exactly. Background games keep event logs only.
- Size budget [E]: about 5 KB per pitch without a ball in play and 50–100 KB per ball in play. About 3–7 MB per fully stored game before zstd.

**Three.js replay JSON.** The exporter writes `park.id` (0–29 or 255 for Cedar Hollow), `name`, and `wallColor` (24-bit sRGB). Each `fence[i]` point in metres has a corresponding `heights[i]` wall top in metres. The legacy `height` is the tallest point. The viewer uses it for the entire wall when an older replay lacks `heights`. The game supplies `elevationFt`. Clockwise from the right pole to the left, `foulWalls` gives each panel's `from` and `to` points and `height` in metres. A zero-height panel is a dugout opening with a separate `roof` height. Earlier replays without this list use the old backdrop. See [club parks](park-visuals.md#30-parks).

A pitch that was hit has `pitch.exitSpeed` (m/s) and `pitch.launchAngle` (rad) as the ball left the bat (since 2026-12-26). The ball's own knots are 1/30 s apart in live play, so a ball beaten into the ground has bounced before its next knot and its first recorded speed is too low. Older recordings do not have the two fields, and the viewer then uses that speed.

Each play's `pitch.box` is the box score as it stands after that play (since 2026-12-23): `line` has the fields of `lineScore`, and `teams` (away, home) has each club's `batters` in batting order with substitutes, its `pitchers` in order of appearance and the men left on base (`lob`). `outs` is a pitcher's outs, three to an inning. A league game or practice game also has `seasonStats`: the `season` number and, for each of the two `teams`, its record (`w`, `l`, `rs`, `ra`), `batting` and `pitching` totals, and a line for each man in `batters` and `pitchers`. These are the regular season before this game, from the league's statistics engine. A rate with no value yet is `null`.

Each play keeps the existing `ball` samples `[time, position, velocity]`. Its optional
`ballSpin` list holds one `[start, end, [wx, wy, wz]]` per known flight. Times are
seconds on the play clock, from `start` inclusive to `end` exclusive. The vector is
the angular velocity at the start of that flight in simulation axes, in radians
per second. At contact or on a hop, use the new vector immediately.

The exporter reads `BallSegment.spin_radps`. When the timeline combines a live
hit and the fielders' throws into one track without spin, it uses the simulated
hit's individual flights through the first catch or deflection. A gap, an empty
list or an older replay without `ballSpin` means spin is unknown. Never carry
the previous vector into a roll, a glove or an unmeasured throw.

**Kept highlights** (since 2026-12-24, D9). `~/3D Baseball Saved Games/Highlights/` has two files for each
game. `<date time> <first 12 of the SHA-256>.replay.json.gz` is a replay JSON as above with only some of the
plays. Each highlight and the plays immediately before and after it stay in game order, unchanged.
Gaps in pitch numbers (`index`) tell the viewer to skip pitch counts. A pickoff keeps its null `index`,
whether it is a highlight or beside one. Each entry in `highlights` gives the play's `at` (place in `plays`),
`inning`, `top`, `text`, `tag` (why it was chosen) and `score` after it. `codes`, `names` and `title`
name the game. The `.json` file beside it is the list entry: `title`, `about`, `saved_at`, `count`, `kept`
(held for good), `sha256` of the unpacked recording, `size` of the packed file and `game_commit`. The launcher
keeps the newest 30 games that are not `kept` (`KEEP_GAMES` in `bin/threejs_highlights.py`).

**Saved plays in the Three.js viewer** (since 2026-12-24). `threejs/saved-play.js` makes a replay JSON with one
play from a `.toml` and its `.timeline` (the first part of this section), with the same refusals. It has two fields
of its own. `saved` holds `about`, `note`, `when`, `commit` and, for a save without a park or players, a `warning`.
`pitch.boards` is `board_before` and `board_after`, each with `runs` by inning and `hits` (away, home); innings before
the first column are `null`. The timeline does not say how an out was made. The viewer works it out from the
rules: a man is forced when everyone behind him has to run, and any other out on a base is a tag.

**One play kept by the launcher** (since 2026-12-24, D9). `~/3D Baseball Saved Games/Play archives/<name>/replay.json`
is a replay JSON with the play and the one after it, which shows how the first one ends. **Flag play** writes one for
a league or practice game. It keeps `seed`, `park`, `kits`, `day`, `matchup`, `codes`,
`names`, `batting`, `inSeason`, `game_commit` and `saved` (as above), so it needs no
other file. `thrown` is how many pitches the pitcher had thrown before each of the plays. A practice game has
`practice: true` and no `day`. The substitutes are in `pitch.box` and the men on the field in `actors`. `play.json` beside it has the
comment, the moment, the camera and the SHA-256 of the recording. The record in `Play reports/` names the folder
(`play_archive`). For part of that day a **Save play** button wrote one too, for any game. Such a record has no
`issue_body`, so it is never sent to GitHub. It opens like the others.

### 5.2 Structure

```fbs
namespace bb.tl;

table PlayTimeline {
  producer: bb.ProducerInfo (id: 0);
  game_id: uint (id: 1);
  play_index: uint (id: 2);
  duration_s: float (id: 3);
  ball: BallTrack (id: 4);
  bat: BatTrack (id: 5);               // absent if no swing
  actors: [ActorTrack] (id: 6);        // every agent that moved
  markers: [Marker] (id: 7);           // discrete moments
  beliefs: Beliefs (id: 8);            // agent belief snapshots (§5.5)
  facts: [ExplanationFact] (id: 9);    // §5.6
  telemetry: Telemetry (id: 10);       // Statcast-style numbers for overlays
  view_after: bb.ss.ViewState (id: 11);// scoreboard state after the play (§7.2)
}
```

### 5.3 Tracks

**Optional Three.js first-base evidence.** [Exporting an exhibition](play-inspector.md#inspect-an-actual-game) with `--physical-first-base` adds [`physicalFirst`](../sim/crates/bb_game/examples/three_replay/physical.rs) v1 to eligible plays in replay JSON. This leaves binary timelines and saves unchanged. Absence, incomplete evidence or an unsupported version means reconstructed playback. Retain the original ruling.

**Optional Three.js outfield evidence.** Exporting with `--physical-outfield SETTINGS` (`default` for the mode as tested) adds [`physicalOutfield`](../sim/crates/bb_game/examples/three_replay/physical.rs) v1 to each play where an outfielder's own body chased a fly. Binary timelines and saves are unchanged. `origin` is first base in world coordinates, as for first-base evidence, and positions are metres from it in field axes. `tick` is the live tick in seconds: the viewer joins two frames only when they are one tick apart. Each entry of `men` has the actor `id`, `height`, `armScale`, `throws`, 13 collision `capsules`, and the measured times `engaged` (from, to), `bendSeen` (time, direction), `reachFrom`, `hit` (exact time inside the tick, kind, point), `control` (exact time: `hit` plus the glove's closing time), `missed` (time, gap in metres), `handedBack` (time, reason) and `until`. `until` is when his measured figure ends: at `control` for a catch by his own glove; 0.75 s after a rim strike or a miss, but not later than the next time a fielder has the ball; at the hand-back for a chase that the ordinary model took back. `frames` has one entry for every live tick from 0.25 s before he is engaged through the first tick at or after `until`: time, 14 joints, both feet, root, velocity, the ball as Rust had it (in his pocket from the contact), `sees` (false while the sun hides the ball from him), and the glove's pocket centre, normal and depth, or `null` when Rust measured no glove pose. A tick for which Rust solved no pose is `{t, missing: true, ball, …}` with no joints. The viewer draws these frames in place of its own figure for that man ([`outfield-play.js`](../threejs/outfield-play.js)), shows a glove only where Rust measured one, draws the ball from the same frames and the exact `hit` and `control` instants, and draws nothing measured across a `missing` tick or a tick that is not in the file. The play's ordinary `ball` track also keeps a sample at each `hit` and `control` instant.

- Positions are metres relative to `origin` (first in world coordinates) in field axes, +Z up. Times are double-precision seconds on the pitch clock. `pitch` is zero based. `geometry` is a versioned snapshot. The receiver and runner have actor and roster IDs, height, mass, arm scale, throwing side and 13 ordered collision capsule names and radii.
- `frames` includes live ticks (`tick: true`), exact events and adjacent probes. Joint order is throwing-side ankle, knee, hip, opposite ankle, knee, hip, throwing shoulder, elbow, wrist, opposite shoulder, elbow, wrist, neck and head. Each foot has sole centre, forward direction, load, support and bag gap. The ball, glove centre, face normal, possession, pocket state and Rust distances share that clock. Interpolate joint positions and the unnormalised face vector linearly and use the shortest turn for each shoe.
- `flight` contains [time, position, velocity, angular velocity] knots for the released throw and loose ball. Use Hermite interpolation between distinct times. Equal times preserve the incoming and outgoing sides of an impact. Rolls use sampled positions and velocities. Optional `hop` gives the first bounce time if the receiver kept playing the short hop. Both velocities at this time and the event sample must be present. `hit` records the first contact with a player or glove. `events` indexes exact samples, including the boundaries of shoe contact. `control`, `receiverTouch`, `runnerTouch`, `tag`, `missed`, `recovery` and `nextRelease` may be absent or null. Pickups retain the ordinary transfer approximation. Return to ordinary playback at the next release or end of evidence. `call` is display-only.
- A measured out can be followed by more Rust frames while the runner slows past first. These retain the pitch clock and geometry v1. **Runner shoe on** is a geometric contact. Only `runnerTouch` records the runner reaching first in the live race. An older recording can end at the out. Never add a stride or a touch to fill the gap.

**Ball track: Hermite knots, not frames.** The sim already represents flight as cubic Hermite segments between integrator steps (physics spec §5.3). The track stores those knots, so the client reconstructs the exact physical path at any render rate.

```fbs
struct BallKnot { t: float; r: bb.Vec3f; v: bb.Vec3f; }   // 28 bytes
table BallSegment {                 // one ballistic or rolling phase
  mode: BallMode (id: 0);           // Flight, Rolling, Held, Rest
  holder: ushort (id: 1);           // AgentId when Held (ball moves with that glove/hand)
  knots: [BallKnot] (id: 2);
  spin_radps: bb.Vec3f (id: 3);     // at segment start (for visual spin)
}
table BallTrack { segments: [BallSegment] (id: 0); }
```

- A new segment starts at every discontinuity: release, contact, bounce, catch, throw.
- **Knot thinning [C]:** the recorder drops interior knots while the Hermite reconstruction stays within **1 mm** of the full-resolution path. Event knots are never dropped.
- In `Held` segments the ball follows the holder's hand. Knots are still stored, so the client never has to infer it.

**Bat track:** sampled pose every **2 ms** over the swing [E], plus one exact sample at contact (or closest approach). On a bunt the samples run from the start of the turn until the bat is back in front of his chest, and until it is home in his stance when he stays in the box. The replay file has `pitch.bunt`: `hit` (for a hit), `turns`, `contact`, `back` (when he pulls the bat back, or null) and `home` (start and end of the way home), in seconds after the release.

*(Owner, 2026-12-20: the bat's finish goes with the hitter.)* A hitter starts for first 0.2 s after contact (`BATTER_START`), before the follow-through ends. After a bunt he goes sooner (agent-models §3.9). From then on each bat sample is the swing's own pose moved by as far as his root track has gone from his spot in the box at that instant, read on a straight line between the track's knots as a client reads it. The bat's direction is unchanged. This is presentation only: contact is over before he moves.

*(M4, 2026-11-12, owner watch: "the batting outcome is already settled" before the pitch.)* Every pitch's track opens at t = 0 with the same stance sample (bat upright at the back shoulder), swing or take, because a client holds the first sample until the next one, and a swing's first sample (bat laid back) gave the decision away before the release. A swing leaves the stance at most `LOAD_S` = 0.05 s [E] before it starts and never before the batter's decision (`PitchRecord::t_decide`, his commit tick). The executed swing can start less than his latency after the decision (timing noise and the in-flight aim adjustment move it), and then the load is shorter (Codex batter-presentation review #1). A `SwingStart` marker marks the swing's start. Built samples are every 5 ms, not 2.

**Awarded bases** (walk, hit batter, home run, ball out of play): the runners' root tracks hold still until they go, then jog at 6 m/s; on a home run they trot at 4.8 m/s (`HR_TROT_MPS`, presentation only: 109.7 m in about 23 s, a typical major-league home-run trot; A16, 2026-11-14); on a walk or a hit batter they go at an easy 3.5 m/s (`AWARD_TROT_MPS` [E], presentation only; owner, 2026-12-20: 6 m/s from the first step read as a sprint), along the base paths through every base still ahead of them to home, and the play's `duration_s` lasts until the last of them scores. On a walk or a hit batter they go at the umpire's call (the pitch's end, when the catcher has it, plus `T_signal` = 0.2 s, rules-spec §1.3) plus `AWARD_REACTION_S` = 0.4 s [E]; on a home run or a ball out of play, 0.4 s after the play ends. Every such jog ends standing on the base, and a man who is standing when the ball goes dead starts from standing: the speed rises to the pace and falls from it at `JOG_ACCEL` = 3 m/s² [E]. A man the dead ball finds running faster than `RUNNING_MPS` = 1 m/s [E] within 60° of the way he is about to go (the hitter on a home run, a runner when a throw goes out of play) does not wait or stop: his jog begins where his live track ends, at the speed he has, and comes to the pace at `JOG_ACCEL`; if he is too close to his base to stop at that rate he brakes as hard as the distance asks. A man on such a jog stays `TROT_BEHIND_M` = 3 m [E] behind the man ahead of him along the base path (`trot_behind`), because he is out if he passes him, also on a home run (OBR 5.09(b)(9)): the hitter is at a run when his home run leaves, and a runner who was tagging up starts from rest. A live track that closes with a knot less than 0.05 s after its last full step loses that knot first, because it sits on or just past the step before and would show as a hitch. A man off the base path (a hitter in his box, a runner rounding a base) angles onto it ahead of him, joining it twice as far along as he stands from it, or four times if he is running, and never beyond the next base, which he has to touch. The track has a knot where he joins the path and on every base he passes, so a straight line between knots does not cut a corner. Root tracks interpolate linearly, so without the hold knot they drifted toward the base path from the release. A root knot at the same spot as a neighbour (the start or end of a hold) has zero velocity, and so the stationary facing, so it does not turn toward where he goes next.

**When a client may show results** (`bb_timeline_info`): a complete timeline carries the future (telemetry, summary, view after the play), so the client must gate it. `contact_s` is the play time of contact (−1 if none): show contact measurements only from then on. `call_s` is when the result may be shown: on a pitch not hit, the umpire's call (pitch end + `T_signal`); on contact, the end of the play.

```fbs
struct BatSample { t: float; knob: bb.Vec3f; rot: bb.Quatf; }   // bat axis = rot × (+X local)
table BatTrack { agent: ushort (id: 0); model_id: ushort (id: 1); samples: [BatSample] (id: 2); }
```

Bat geometry (`model_id`) comes from the config's bat table, so the client draws the same profile the physics used.

**Actor tracks.** The [schema](../sim/schemas/timeline.fbs) has fields for the player ID, root, glove and body capsules. The current [actor track writer](../sim/crates/bb_game/src/timeline/running.rs) sets only the ID and root. Each root sample contains time, position, velocity and a heading estimated from travel. The heading is zero at speeds up to 0.5 m/s. The optional body field stores lists of capsules and contains no joint rotations.

**Needed for physical replay.** For each action migrated to the [Rust player model](../PLAN.md#14-roadmap), preserve the player's dimensions and enough timed motion to recover the joints, equipment and contact points that decided the play. Check both the Rust recording and its browser export. A view with the score hidden should show the same reach and the same miss. Version any additions and keep older recordings readable without rerunning the game.

### 5.4 Markers

Markers give the time of an event for playback, cameras and audio. Use them to find the moment to inspect. A catch marker cannot tell us how far a hand reached or where a cleat was.

`DeliveryStart, Release, PlateCross, SwingStart, CheckSwingBrake, Contact, Bounce, WallHit, FirstStep, Dive, Catch, Transfer, ThrowRelease, BaseTouch, SlideStart, Tag, RunScores, BallDead, UmpireCall, DiveUp`

```fbs
table Marker { t: float (id: 0); kind: MarkerKind (id: 1); agent: ushort (id: 2); base: ubyte (id: 3); p: bb.Vec3f (id: 4); margin_s: float (id: 5); }
```

`Dive` and `DiveUp` (emitted since 2026-11-13) bracket a fielder's dive: `Dive` when he leaves his feet (`agent`, `p` where he left them), `DiveUp` when he is back on them, the get-up time later (`p` where his body landed: the sim carries him there over the 0.3 s lunge, agent-models §5.3). A play that ends during a dive (the deciding fact can come on the dive's own tick) lasts until the diver is up: his track finishes the lunge and holds at the landing point, and `duration_s` covers the `DiveUp`. This is presentation only. The FFI reports a dive under way in `BbFrame.dives` (`since_s`, `up_in_s`, `dir`), pairing each `Dive` with the fielder's first `DiveUp` strictly after it, so a client can lay the figure out and get it up on the sim's times. At most `BB_MAX_DIVES` (4) are reported at once; any more are left out.

A runner's dive back to a bag (emitted since 2026-11-23, owner's Q39 (a); agent-models §6.4, "Diving back") has these markers, each with the runner as `agent` and the bag as `base` (1–3):
- `Dive`: he leaves his feet; `p` is where his touching hand is then (`DIVE_REACH_M` ahead of his path point).
- `BaseTouch`: his hand touches the bag; `p` is the bag's point on his path. Only if it gets there: a runner put out in the air (a tag on his laid-out body, or an appeal), or still gliding when the play ends, has no `BaseTouch` (review P2-2, 2026-11-23). `BaseTouch` is emitted for nothing else.
- `DiveUp`: he is up, `DIVE_BACK_UP_S` (1.0 s) after his glide ended; `p` is where his hand was at that end (the bag's point if he touched).

A runner's dive back to his base on a ball in play is in the Three.js replay JSON as an entry of the play's `divesBack` list, which is left out when nobody dived (issue #204): `runner`, `base`, `leave` (he leaves his feet), `end` (his body stops), `up`, `touch` (his hand on the bag; `null` if he was put out first), and `from` and `to` (the path of his reaching hand). A dive back on a pickoff stays in the play's `dive`.

A runner's slide into second, third or home on a ball in play (emitted since 2026-12-21, issue #119, and at home since 2026-12-24, issue #135; agent-models §6.2, "Coming into a base" and "Sliding home") has a `SlideStart` marker: the runner as `agent`, the base as `base` (2, 3, or 4 for home), `t` when he leaves his feet and `p` where his body is then. Until then `SlideStart` marked only a steal's slide. The full record (touch, end and when he is up) is `PlayViz::runner_slides`. The Three.js replay JSON gives each as an entry of the play's `slides` list: `runner`, `base`, `start`, `at` (the touch; `null` if he was put out or the play ended first), `end` (his path stopped), `up` and `headFirst` (he goes in head first; agent-models §6.2, "Past the base"). A slide into second or third that touched the bag also has `spot`, the bag; his track can go on past it after `end` and come back. A slide home that reached the plate also has `to`, the point past the plate where he stops.

A play that ends while he is down lasts until he is up, and his track holds there. The FFI reports the dive in `BbFrame.dives` like a fielder's, with `base` set (0 for a fielder) and:
- `end_in_s`: the seconds until his glide ends (negative after it).
- `touched`: 1 if it ended with his hand on the bag.
- `hand_from` and `hand_to`: the `Dive` and `DiveUp` points.

`dir` runs from `hand_from` to `hand_to`. For the constant-speed glide, the recorded hand position interpolates along that line at `since_s / (since_s + end_in_s)` and ends at `hand_to`. Use this sample to check the reaching hand. If the body cannot reproduce it, report the gap. Keep the wrist attached to the arm and preserve the original touch record. The distance at take-off is whatever he had when he first moved toward the bag within `DIVE_BACK_M`, at most 1.8 m from the hand to the bag along his path. It is less after a late call or a decision made close to the bag: the reviewer counted 17 of 829 take-offs inside 2.0 m (path point to bag), the nearest 0.59 m. *Correction (review P3-2):* this paragraph said 1.8 m at every take-off. All of these fields are 0 for a fielder.

The C ABI has a version since then: `BB_ABI_VERSION` (2) in `bb_ffi.h` and `bb_abi_version()` in the library. The client refuses a library whose version differs from the one it was compiled with, or one without the function (review P3-5).

`FirstBaseCall` (marker 21, schema 0.5) records the first baseman's “I got it” wave to the pitcher. `t` is the decision time in play seconds, `agent` identifies the first baseman, `base` is 1 and `p` is his position. Unreal uses `bb_timeline_first_base_call` to read the caller and time. He lifts his mitt toward the pitcher as the ball goes to his bare hand, then lowers it on the run. The Three.js export carries it as `firstBaseCall` (`at`, `id`); there the ball stays in his glove and he holds his free arm out level with the palm to the pitcher (`threejs/wave-off.js`). The pitcher's response is already in his actor track. Older timelines have no such marker and return 0.

`BallDead` (emitted since 2026-11-14, A10) is the moment the ball was dead after leaving the playing field (physics-spec §9.5; rules-spec §5.8). Over the fence that is as it clears; a throw over a wall, as it crosses (nobody catches a throw in the seats); a batted ball over a foul-territory wall or into a dugout, when it comes down in the seats or the dugout, because until then a fielder at the rail may reach over for it (rules-spec §5.3). `t` and `p` are not the same instant for a batted ball over a foul-territory wall or into a dugout: `t` is when it came down in the seats (the end of the ball track), `p` where it crossed the wall plane earlier (Gemini play-area recheck P3-1); for a home run, a ground-rule double and a throw over a wall they coincide. `p` is where it crossed the boundary: the ball's centre, height included (since the Gemini play-area review P2-2, 2026-11-14; it was the ground point under it). `base` is the reason, in the event log's `DeadBallReason` numbering: 1 out of play (a throw), 2 home run, 3 ground-rule double; plus, for presentation only (2026-11-16, owner's saved play seed 3647 play 62), 4 an uncaught foul ball out of play, which the event log records as 1. `agent` is 0. The ball track ends at that time and the play is over, so a client can cut back to the field from a ball in the seats or a dugout. The one exception (2026-12-06, owner's saved play seed 29344 play 9) is a home run over the outfield fence (not one over the low wall beside a pole, whose track already ends down in the seats): the track has one more flight segment, from the marker's `t` and `p` on to where the ball comes down at the field's level beyond the fence (`bb_physics::ground::beyond_the_fence`, physics-spec §9.5), so a client can stay on a home run ball. It is in recorded plays only and no play reads it; a timeline saved before that date has no such segment. Only balls leaving the field get the marker for now, home runs included; other dead balls (an uncaught foul on the field, a hit batter) do not. `bb_timeline_info` copies it into `BbPlayInfo.dead_s` (−1 if the ball never left), `dead_at` and `dead_reason` (0 if it never left; `sim/crates/bb_ffi/include/bb_ffi.h`). The client stops following the ball at `dead_s` on reasons 1, 3 and 4 and returns to the broadcast view, and after reason 4 goes straight to the next pitch with no walk back; on a home run (reason 2) it stays on the ball for 2.5 s after `dead_s` (`HrLingerS`; at once if the track has no flight beyond the fence), then cuts to a view from beyond center field for the trot (A16, docs/unreal-spike.md).

`UmpireCall` (added 2026-11-12) is the umpire signalling an out, at the time he signals it (rules-spec §1.3): `agent` is the runner retired, `base` where (0: the batter at the plate, a caught fly or a strikeout; 4 home), `p` the runner's position, `margin_s` how close the play was (s; 0 bang-bang, `FLT_MAX` for a routine catch). One per out, so a client can advance the outs on the scoreboard as each is called. The play's `duration_s` covers the last call. `bb_timeline_info` copies them into `BbPlayInfo.calls` (`sim/crates/bb_ffi/include/bb_ffi.h`).

### 5.5 Agent belief snapshots

These make causal explanations possible (PLAN §10.3). They are **beliefs**, stored apart from physical tracks (principle 5). Each agent model in `agent-models.md` must emit the matching snapshot.

| Snapshot | When | Contents |
| :--- | :--- | :--- |
| `BatterBelief` | Every observation step (~10 ms) from release to commit, plus one at commit | Per pitch-type hypothesis k: weight `π_k`, predicted plate (x, z, t) mean, 3×3 covariance (6 floats). At commit: aim point (the dominant mode), P(strike), the swing/take decision value, directive in force |
| `BatterAdjust` | Commit to cutoff | Updated aim point and the executed placement θ (shows "he adjusted, but not enough") |
| `PitcherIntent` | Before release | Chosen type and target, the top alternatives with believed values, the pitcher's model of the batter's prior (`PitchCraft` output) |
| `FielderRead` | 20–50 Hz re-plan steps, from reaction to capture or give-up | Estimated landing/intercept point and σ, planned route target, assigned role (primary, backup, cover, cutoff) |
| `ThrowDecision` | At transfer | Chosen target, believed P(out) per option |
| `RunnerDecision` | Recorded third-base advice and choice | At `t` the sign is available and the runner decides. Both `coach_signal` and final `option` use 1 for stop, 2 for go and 0 for absent. `margin_s` is the runner’s noisy lead over the tag before advice. Older timelines can omit beliefs. The first-base coach's sign (since 2026-12-26) is a row after those, with `coach_signal` 3 for round the bag or 4 for go for second and `option` 0. The batter-runner's own choice at first follows it as a row with `coach_signal` 0. |
| `ManagerNote` | Between plays | AI manager's believed win probability and the reason for a move (for the human's opponent) |

Storage: the full `BatterBelief` series is about 40 steps × up to 6 hypotheses × 40 bytes ≈ 10 KB. Acceptable for watched plays. Background games never build timelines, so belief recording costs nothing there. **The recorder is a no-op unless a timeline is requested**, and recording must never change sim behavior (tested by digest equality with recording on and off).

### 5.6 Explanation facts

Typed facts computed by the sim at the end of the play from the snapshots and the physical record. The client picks and words them (PLAN §10.3).

| Fact | Fields | Example wording (client side) |
| :--- | :--- | :--- |
| `PitchRead` | believed type, its weight at commit, actual type | "Read fastball (78% at commit)" |
| `SwingMiss` | vertical miss of the swing plane at the ball, cm; timing error, ms | "The slider broke 11 cm under his swing plane" |
| `ContactQuality` | offset from sweet spot, cm; exit velocity; launch angle; contact class | "Topped to short, 71 mph" |
| `FirstStep` | fielder, first-step direction (in/out/lateral), initial read error, m | "First step was in; the depth read was 9 m short" |
| `RouteCost` | fielder, time lost versus an ideal route, s | "cost about 0.4 s" |
| `ReachMiss` | fielder, distance from glove reach to ball, m | "landed 1.2 m past his reach" |
| `ThrowRace` | runner arrival time, ball arrival time, margin | "Safe by 0.08 s" |
| `DirectiveEffect` | directive in force and the decision it changed | "Taking: let a hittable 2-0 fastball go" |

Each fact carries an importance score [E]. The client shows the top one or two.

### 5.7 Telemetry block

Per-play Statcast-style numbers for overlays, all in SI (the timeline copy is a convenience; the event log's `BattedBall.projected_distance_m` is still written as 0, so the projected distance is in the timeline only for now): release speed, plate speed, spin rate, spin efficiency, spin vector, induced vertical and horizontal break (internal full-flight definition, physics spec §12), plate location, exit velocity, launch and spray angle, contact offset, bat speed, attack angle, projected distance (filled since 2026-11-14, A16: the world's own flight of the batted ball from contact, unobstructed, to field level, physics spec §12; `BbPlayInfo.projected_distance_m`, 0 without contact), hang time, apex, sprint speeds, throw speeds, route efficiency. Conversion to mph/ft/rpm and to Savant conventions (§9) happens in the client's display layer.

---

## 6. Manager Commands

### 6.1 Decision points and timing

- The sim stops at a **decision point** before every play. The client (or AI manager) may submit commands; the sim applies them in submission order, then resolves the next play.
- Commands submitted **while a timeline plays** queue for the next decision point (PLAN §2).
- Each command carries `expected_play_index`. A command whose index does not match the current decision point is rejected as stale. This prevents a command typed during a replay from landing on the wrong pitch.
- Some commands are **only legal at certain decision points** (a pitching change between batters, a pinch runner when the runner is on base). The rules engine validates them (`rules-spec.md`, including the three-batter minimum, D17).

**Built so far (2026-12-22): pitching changes, pinch players, defensive changes, intentional walks, steal signs, tactics, bullpen warm-ups, mound visits and time with the computer as manager, in a practice game and in a league game (2026-12-24).** The full command envelope below is still a design. `three_league practice <file> <opponent> <home|away> <seed>` keeps one game open and speaks one line of JSON for each order. Each order carries `at`, the number of actions played, which does the work of `expected_play_index`:

| Order | Answer |
| :--- | :--- |
| `{"do":"next","at":n}` | Plays one action and returns `play` and `state`. A repeat of the last order returns the same play. |
| `{"do":"pitcher","at":n,"player":id}` | Changes the pitcher. This and the orders below return `state`, or `error` with the reason. |
| `{"do":"hitter","at":n,"player":id}` | Sends a pinch hitter up for the batter. |
| `{"do":"runner","at":n,"base":1,"player":id}` | Sends a pinch runner in at that base. |
| `{"do":"walk","at":n,"batter":id}` | Walks the batter on purpose. It names him, so a repeat never walks the next one. Refused with the bases full. |
| `{"do":"sign","at":n,"sign":"steal"}` | Sets the steal sign: `free`, `steal`, `hitrun` (hit and run) or `hold`. |
| `{"do":"tactic","at":n,"about":"infield","tell":"in"}` | Tells the players what to try (table below). |
| `{"do":"throw","at":n,"base":1}` | The pitcher throws to that base before he pitches. `0` takes the order back. |
| `{"do":"warm","at":n,"player":id}` | A reliever starts to throw in the bullpen. `sit` in place of `warm` stops him. Two can throw at a time. |
| `{"do":"visit","at":n}` | A mound visit. It gives the bullpen 30 s and does nothing for the pitcher. |
| `{"do":"fielder","at":n,"player":id,"position":7}` | Brings a bench player in at a position from 2 to 9. |
| `{"do":"switch","at":n,"player":id,"position":9}` | Moves a fielder to a position. The man there takes his place. |
| `{"do":"auto","at":n,"until":"inning"}` | Lets the computer manage: for this `inning`, to the `end`, or `off`. Other orders are refused in that time. |

| `about` | `tell` | Lasts |
| :--- | :--- | :--- |
| `pitching` | `normal`, `attack` (throw strikes), `around` (pitch around him) | until the plate appearance ends |
| `batting` | `normal`, `take`, `patient`, `protect` | until the plate appearance ends; `take` is for one pitch |
| `infield` | `normal`, `in`, `corners`, `lines`, `shift` | until the half-inning ends |
| `outfield` | `normal`, `shallow`, `deep` | until the half-inning ends |
| `running` | `normal`, `careful`, `bold` | until it changes |

An order may also carry `"takeBack":true`, with `at` one less than the actions played. It then takes the newest action back, because that pitch has not left the pitcher's hand on screen, and applies before it. The next `next` plays that pitch again. A refused order leaves the pitch as it was. The opening answer has `before`, the state before the first pitch, for this use.

`state` holds only what a manager can see: `at`, `over`, `fielding`, `pitcher`, `stays` (why he must stay in, if he must), `pen` (each man with `throwing`, and `wait`, the pitches of the game until he is ready, 0 when he is), `theirPen` (the hands, `L` or `R`, of the other club's relievers who are `warming` or `ready`), `visits` (mound visits left), `noVisit` (why not now, if not), `batter`, `runners`, `bench`, `sign`, `noSteal` and `noWalk` (why not, if not), `tactics` (the word now in force for each `about` above), `throwTo` (the base of an ordered throw, or 0), `throws` (each base with a runner, and in `no` why the pitcher cannot throw there), `field` (positions 2 to 9, each with `at`), `auto`, `advice` (what the computer would do) and `stops`. Each stop has a `key` and a `text`, and the viewer stops once for each key. An intentional walk is a log record of its own with no pitch, like a throw over. When a computer manager gives one, the `pitch` of the next play holds `walked`, the batter's name, and the viewer says so in its caption. The browser reaches this process through the launcher's `POST /league` actions `practice` and `end` and the orders above. A practice game writes nothing to the league file.

**A league game** (league-spec §9.7) takes the same orders. `three_league manage <file> <game> <window>` begins My club's next game or goes on with it. Its opening also has `earlier`, the states before the plays that have been played, and its `recording` holds all of those plays. After each action and each order the program writes the orders so far to the save, before it answers. `window` is any new name: the save takes writes only from the last window that opened the game. If the simulator plays the game in another way than the one it began with, the only answer is `{"changed":true}`. `finish <file> <game>` plays the game again from the saved orders, with the computer as manager from there if it is not over, plays the day's other games and saves the day. `abandon <file> <game>` forgets the game. The league view has `live` while a game waits: `game`, `inning`, `top`, `score`, `over` and `changed`.

### 6.2 Envelope and result

```fbs
namespace bb.cmd;

table CommandEnvelope {
  issuer: ushort (id: 0);              // manager AgentId
  is_ai: bool (id: 1);
  expected_play_index: uint (id: 2);
  client_seq: uint (id: 3);            // echoed back for UI matching
  command_type / command: Command (id: 4, 5);   // union
}

table CommandResult {
  client_seq: uint (id: 0);
  status: Status (id: 1);              // Accepted, Rejected
  reason: RejectReason (id: 2);        // Stale, IllegalNow, ThreeBatterMinimum,
                                       // PlayerUnavailable, DhRule, NotYourTeam, Malformed, …
  detail: string (id: 3);              // debug text, never parsed
}
```

### 6.3 Command catalog

Each directive has a **scope**: `NextPitch`, `PlateAppearance`, or `UntilChanged`. Every command maps to a PLAN §10.1 lever and adjusts **agent policies only**.

| Group | Command | Parameters |
| :--- | :--- | :--- |
| Pitching | `PitchingDirective` | mode: Normal, AttackZone, WorkEdges, PitchAround, InduceGrounder; scope |
| | `IntentionalWalk` | (none; awards first base under current rules) |
| | `PickoffOrStepOff` | base, kind: Pickoff, StepOff, VaryHold |
| | `MoundVisit` | (none) |
| Batting | `BattingDirective` | mode: Normal, Take, Patient, Ambush (+ pitch type and zone region), Protect, Elevate; scope |
| | `Bunt` | kind: Sacrifice, ForHit, SafetySqueeze, SuicideSqueeze |
| | `HitAndRun` | runner(s) |
| Running | `Steal` | runner, kind: Straight, Delayed |
| | `RunningAggressiveness` | team setting, base-coach send threshold [0–1] |
| Defense | `InfieldAlignment` | Normal, CornersIn, AllIn, DoublePlayDepth, GuardLines, or `Custom` per-fielder (x, y) |
| | `OutfieldAlignment` | Shallow, Normal, Deep, NoDoubles, ShadeLeft, ShadeRight, or `Custom` |
| Personnel | `Substitution` | out agent, in player, position, batting slot (pinch hitter, pinch runner, defensive replacement, double switch as one batch) |
| | `PitchingChange` | out pitcher, in pitcher |
| | `BullpenWarmup` | pitcher, action: Start, Stop |
| Control | `DelegateToAi` | scope: None, UntilHalfInningEnd, UntilGameEnd, PlayersOnly. Lets the AI manager run the team while the human skips ahead (PLAN §10.2) [C] |

Pacing belongs to presentation, and every pacing mode runs the same simulation. In the Three.js viewer (`threejs/pacing.js`) a skip is the orders of §6.1 one after another: `auto` to the `end`, `next` until the half-inning is there, then `auto` `off`. The stop conditions of §6.4 are still a design.

### 6.4 C ABI shape (informative)

The spectator ABI in [bb_ffi.h](../sim/crates/bb_ffi/include/bb_ffi.h) creates a seeded game with `bb_game_create`, returns one FlatBuffers pitch timeline per `bb_game_advance`, exposes its summary and frame samples via `bb_timeline_info` and `bb_timeline_sample`, and frees it via `bb_blob_free`. Unreal calls advance on its thread pool (`client/Source/BaseballClient/BbDirector.cpp`).

The manager and save API design extends the spectator ABI:

| Call | Purpose |
| :--- | :--- |
| `bb_game_create(config_blob) → handle` | New game from `GameConfig` |
| `bb_game_load(savestate_blob) → handle` | Resume from `SaveState` |
| `bb_game_submit(handle, command_blob) → result_blob` | Validate and queue one command |
| `bb_game_advance(handle, stop_condition, want_timeline) → job` | Resolve plays on a worker thread until the stop condition (next play, next ball in play or high-leverage play, end of half-inning, inning N, game end) |
| `bb_job_poll(job) → status`, `bb_job_take(job) → timeline_blobs + view_state` | Non-blocking for the game thread (PLAN §3.4) |
| `bb_game_save(handle) → savestate_blob` | Only at a decision point |
| `bb_blob_free(blob)` | Rust owns every blob it returns |

**Added 2026-11-15:** `bb_game_park(game, &BbPark)` returns the park the game is played in, as the physics has it (boundary pieces with kind and height, poles, bases, rubber, dirt radius), for the client to draw (park-visuals §6). Read-only.

`bb_game_pitch_count(game, side)` reads the current pitcher's workload through the latest advance for the visitors (0) or home club (1). It returns −1 for a missing game or invalid side. The count remains available beyond the eight pitching lines per club in `BbBoxScore`. For playback, read it before the next advance and keep it with the timeline. The fielding club is opposite the batter's club even on the last out of a half-inning. This optional function leaves the ABI 2 layouts unchanged.

**Built in `bb_ffi` (as of 2026-11-14), beyond the sketch above.** `bb_game_box_score(game, through_plays, &BbBoxScore)` (A12) fills a plain struct (`sim/crates/bb_ffi/include/bb_ffi.h`, append-only) with the box score of the game so far: for each side, the batting lines in order (name, number, position, PA, AB, R, H, 2B, 3B, HR, RBI, BB, K, HBP, SF, SH), the team totals with runners left on base and any unruled batted balls, and the linescore with runs and hits by inning (`first_inning`, `n_batted`; a game past 30 innings keeps the last 30); `is_final` is set once the log holds `GameEnded`. It is a **pure function of the event log**: the library closes a copy of the log it has written (`bb_game::Game::log_through`, `bb_schema::LogWriter::snapshot`: the plays asked for, a footer carrying their digests, the game's own log untouched) and reads it with `bb_stats::box_score`, the same scorer a finished log gets. `through_plays` is the number of pitches to include (`BbPlayInfo.play_index` is the number before that pitch; `UINT32_MAX` is all so far), so a client that runs a pitch behind the sim shows only what it has shown. It costs a pass over the log, so a client asks when the box is shown, not every frame. The sim keeps no extra state for it and no statistic is counted during play.

---

## 7. Game-State Snapshots

### 7.1 `SaveState` (resume)

A complete, sim-internal state at a **decision point**. It is opaque to the client.

- `ProducerInfo`, `GameConfig`, `game_seed`, next `PlayIndex`, `PitchNumber`, `EventSeq`, elapsed game time
- Rules state: inning, half, outs, count, bases (runner `AgentId`s), score, lineups and batting order position, used players, DH status, the current reliever's batters-faced count (D17), mound visits used, pending queued commands
- Agent state: each pitcher's fatigue and pitch count, bullpen warm-up states, each batter's **adaptation memory** for the opposing pitchers (PLAN §8.6), standing manager settings and directives with their scopes, AI manager internal state
- Accumulated `PhysicalLoad` totals per agent
- Learned belief tables are referenced **by hash**, not embedded. Loading with a different table set is an error unless the caller overrides it

There is no RNG state (§2.3). **Required test:** play N plays, save, load, continue; the game digest must equal an uninterrupted run with the same commands. This test catches any state left out of `SaveState`.

Version policy: a save from a different **major** schema version is not loadable. A different sim build may load a save, but determinism against the original run is not promised (D9).

### 7.2 `ViewState` (client display)

What the client needs to draw the scoreboard and HUD **without** reading sim internals. Returned after every play and embedded in each `PlayTimeline`.

- Score by inning, hits, errors; inning, half, outs, count; runners on base; current batter and pitcher; due-up list
- Each team's lineup with positions and the fielders' current standing positions (x, y)
- Per player, **displayed values only**: pitch count, a fatigue indicator band, warm-up state, today's line
- The human's standing directives and alignment, and which commands are legal right now (so the HUD can grey out illegal options)

`ViewState` deliberately contains only what a real manager could know or see. It never exposes hidden attributes or exact fatigue numbers (D1's spirit carried to the UI; scouting uncertainty later).

---

## 8. Versioning

| Change | Version bump | Requirement |
| :--- | :--- | :--- |
| Add a field to the end of a table (new `id`) | minor | Old readers ignore it; new readers handle its absence |
| Add a union member or enum value (appended) | minor | Readers skip unknown union members and treat unknown enum values as `Unknown`; stats code warns once |
| Deprecate a field | minor | Mark `(deprecated)`; never reuse its `id` |
| Remove, reorder, retype, or rename the meaning of a field | **major** | Needs a migration tool or an archived reader |
| Change the **meaning or unit** of a field, even if bytes are identical | **major** | Same |
| Change the RNG key layout or a `purpose` value | **major** | And every stored digest is invalidated |

- `schema_major.schema_minor` is one number pair shared by all six schema files [C]. It is simpler than tracking each file separately and the files evolve together.
- Readers check the `file_identifier` and reject a newer major version with a clear error.
- **Compatibility gate:** keep a sample per format and released minor version so CI can exercise them with the current reader.
- `rules_version`, `scorer_version`, and `physics_params_hash` are separate from schema versions. They identify *behavior*, so they are what tells a reader whether two logs are comparable.

---

## 9. Spin Axis and Savant Mapping

The sim stores spin only as the vector **ω** in the world frame (physics spec §1.3). Spin axis, tilt, and Savant-style movement are **derived for display and export** and never stored as primary data.

### 9.1 Definitions

At release, with release velocity unit vector **v̂**:
- Transverse spin **ω⊥** = **ω** − (**ω**·**v̂**)**v̂**. Gyro spin = **ω**·**v̂**. Spin efficiency = |**ω⊥**| / |**ω**| (physics spec §12).
- **Magnus direction** **m̂** = normalize(**ω⊥** × **v̂**). This is the direction the spin pushes the ball.
- Project **m̂** onto the X–Z plane (the plane the catcher looks through): (m_x, m_z).

### 9.2 Savant `spin_axis` (degrees, 0–360)

Savant's convention: **180° is pure backspin and 0° is pure topspin** [S: Baseball Savant glossary]. A right-handed pitcher's four-seam fastball typically reads about 200–230° [S, used as the check below].

```
spin_axis_deg = (180 + atan2(−m_x, m_z) in degrees) mod 360
```

Checks, for a pitch traveling −Y:
- Pure backspin, **ω** ∥ −X: **m̂** = +Z → (m_x, m_z) = (0, 1) → **180°**.
- Pure topspin (12–6 curveball), **ω** ∥ +X: **m̂** = −Z → **0°**.
- Right-handed pitcher's four-seamer, with backspin plus arm-side run toward third base (−X): **m̂** ≈ (−0.5, 0.87) → **210°**. That matches the typical range.
- A left-handed pitcher's mirror image: (+0.5, 0.87) → **150°**.

### 9.3 Tilt (clock face)

Tilt is the clock-hand direction of **m̂** **as seen from behind the pitcher** (the pitcher's perspective), with 12:00 = pure backspin. A right-handed four-seamer is about 1:00; a left-handed one about 11:00. [E: this is the common public usage and agrees with §9.2; R8, [#338](https://github.com/npatricksmith-oss/3d-baseball/issues/338), tracks the real-sample check.]

```
tilt_hours = ((spin_axis_deg − 180) / 30) mod 12      # 0 is shown as 12
display    = h:mm, rounded to 15 minutes
```

From the catcher’s view the clock is mirrored (a right-hander’s fastball would read 11:00). The telemetry in physics-spec §12 uses the pitcher’s view.

Spin-axis and tilt cases are checked by `sim/crates/bb_physics/tests/oracle_flight.rs`; `sim/crates/bb_physics/src/spin.rs` tests the axis and efficiency round trip.

Our derivation uses the Magnus direction from spin, as Savant’s spin-based axis does. Savant also publishes an observed (movement-inferred) axis. With seam-shifted wake deferred, the sim's two axes are identical, so differences in real data are expected and are not a bug.

### 9.4 Savant-compatible export

`sim-cli export --savant` writes a CSV for comparison with public data. The column names are Savant's; the conversions happen only here.

| Savant column | From sim | Conversion |
| :--- | :--- | :--- |
| `release_speed` | \|v\| at release | m/s → mph |
| `release_pos_x`, `release_pos_z` | release r.x, r.z | m → ft (Savant uses catcher's perspective, same X sign as the sim) |
| `release_extension` | 18.44 m − release r.y | m → ft |
| `release_spin_rate` | \|ω\| | rad/s → rpm |
| `spin_axis` | §9.2 | degrees |
| `pfx_x`, `pfx_z` | Savant-window movement (physics spec §12, M1 variant) | m → ft; catcher's perspective, so a right-hander's arm-side run is **negative** `pfx_x` |
| `plate_x`, `plate_z` | crossing point at the **middle** of the plate (Savant changed this in 2026 to align with ABS; earlier seasons used the front edge) | m → ft |
| `sz_top`, `sz_bot` | zone bounds | m → ft |
| `vx0, vy0, vz0, ax, ay, az` | constant-acceleration fit to the trajectory, evaluated at y = 50 ft | SI → ft, ft/s, ft/s² [S: Kagan & Nathan 2017 frame] |
| `launch_speed`, `launch_angle` | exit velocity, launch angle | mph, degrees |
| `hit_distance_sc` | projected distance | ft. Both are projections, but Statcast's projection method differs from our unobstructed flight, so compare distributions, not single balls |
| `p_throws`, `stand`, `pitch_type`, `balls`, `strikes`, `outs_when_up`, `inning` | log | Savant codes; pitch types map from the arsenal (FF, SI, SL, CU, CH, FC, ST, SV, FS, KC) |

`plate_x` is evaluated at the plate's midpoint plane, which matches both Statcast from 2026 on and the strike call (physics spec §10). For comparisons with pre-2026 Savant data, use the front-edge crossing, which is also in the log.

---
