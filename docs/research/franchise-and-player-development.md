# Franchise Mode & Player Development: Research Outline

**Date:** 2026-12-08
**Scope:** Manager / front-office franchise modes and organizational player development across baseball games and management sims. **Single-player career modes (e.g., Road to the Show, Power Pros Success/My Life, ProSpi Star Player) are explicitly out of scope** — per [PLAN.md](../../PLAN.md), the human is the manager, live game management is primary (D12), and league/season play is secondary.

---

## 1. Landscape Overview

| Game / Sim | Career Wrapper | Potential Model | Core Development Drivers | Scouting / Fog of War | Offseason & Roster Rules | Primary Documentation |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **OOTP Baseball** | Unemployed / minor-league manager → MLB GM ladder, or single-club GM/Manager/Both; owner goals & firing | Dynamic ceiling + **TCR** (hidden ratings & ceilings drift randomly) | Age, playing time, minor-league challenge fit, Dev Budget, coaches, **Dev Focus sliders**, **Dev Lab** | Head Scout ratings + 4-way budget split; *Tools* vs. *Ability* bias; SISA/OSA baseline | Full MLB: service time, arb/Super Two, FA, 3 option years, 40-man, Rule 5, Draft, IFA | [OOTP Wiki](https://wiki.ootpdevelopments.com), [OOTP Manuals](https://manuals.ootpdevelopments.com) |
| **ZenGM Baseball** | Single-club GM (with owner firing/mood); browser-based multi-decade sim | **Output, not input:** `pot` = 75th percentile of simulated career arcs | Preseason annual tick from current ratings, age, and **coaching budget rank** (playing time has no effect) | Rating display "fuzz" shrunk by **scouting budget rank** | Preseason → Season → Playoffs → Draft → Re-signing (Mood Traits) → Free Agency; luxury tax/cap | [ZenGM Manual](https://baseball.zengm.com/manual/), [GitHub Repo](https://github.com/zengm-games/zengm) |
| **Baseball Mogul** | Single-club GM or Manager mode | Parametric aging curves (*Peak Start*, *Peak End*, *Career Longevity*) | Organizational **Farm System** expense budget + minor-league promotion timing | **Scouting** expense budget (underfunding obscures ratings, forcing reliance on stats) | Draft, contracts, arbitration, free agency, trading block; cash-flow/debt lockouts | [Sports Mogul Portal / Help Files](https://www.sportsmogul.com) |
| **Hardball Dynasty** | Multiplayer online fictional dynasty | Hidden ceilings + **"Diamond in the Rough"** late-bloomer flag | Training budgets (physical traits), coaches, age-to-minor-league level matching | Scouting variance; projections frequently missed | Draft, international FA, multi-tier minors, contracts | WhatIfSports docs/community |
| **Super Mega Baseball (3 & 4)** | Single-club Franchise (up to 50 seasons tracked in SMB4); Shuffle Draft | No hidden ceiling; direct stat upgrades + age regression | Unused salary cap → Dev Funds → randomized, time-limited **PDOs**; **Team Chemistry** scales traits | Fully visible ratings & grades (F to S) | Hard salary cap; **Manager Moments** → Loyalty & Re-Sign Interest (RSI) → FA auction | In-game *How To Play*; [EA Hub](https://www.ea.com/games/super-mega-baseball) |
| **MLB The Show Franchise** | Single-club GM/Manager; Custom Game Entry auto-sim | Dynamic **A–F** letter grades | Performance + potential + coaching staff + in-season/offseason training | Regional scouts (*Discovery* vs. *Evaluation*); 20–80 scale reveals | Stepped winter: Options/Excl. FA → Staff → Arb/Tender → 40-man/Rule 5 → Open FA; Trade Hub | [The Show News](https://theshow.com/news/), [Franchise Wrap-Up](https://theshow.com/news/weekly-curtain-call-franchise-wrap-up/) |
| **Football Manager** *(benchmark)* | Full coach/manager career ladder, reputation, interviews, firing | Fixed hidden **PA (1–200)** ceiling (predictable if developed well) | Granular weekly training, individual role focus, facilities, match minutes, veteran mentoring | Star ratings relative to squad + scout reports + attribute masking | Transfers, loans, youth academies, release clauses, contracts | Sports Interactive in-game docs |

*Historical-replay footnote:* Niche replay sims sit on a separate spectrum—**PureSim Baseball** adds algorithmic aging curves and a generated league newspaper (PSPN), **Digital Diamond Baseball** applies volatile year-end aging to player libraries, and **Diamond Mind Baseball** uses static historical cards with no native development engine.

---

## 2. Out of the Park Baseball (OOTP) Mechanics

**Official references:**
* Live Wiki (OOTP 25+): https://wiki.ootpdevelopments.com
* Online Manuals: https://manuals.ootpdevelopments.com

### 2.1 Roles & Career Structure
* **Playable Roles:** **General Manager** (roster, trades, drafts, extensions, finances, personnel), **Field Manager** (lineups, rotations, in-game tactics), **Both** (default), or **Commissioner**.
* **Career Ladder:** Players can start unemployed or as a minor-league manager (controlling only game tactics/lineups for an affiliate while an AI GM handles transactions), build reputation, and get hired upward.
* **Owner Expectations & Firing:** Owners set explicit performance and financial goals (playoffs, farm rebuild, payroll cap, profit). Missing expectations erodes job security until termination.

### 2.2 Player Development Engine
* **Current vs. Dynamic Potential:** Every skill carries a current rating and a potential ceiling (displayed on 20–80 or 1–20 scales). Both can move organically during a season or offseason.
* **Talent Change Randomness (TCR):** Global setting (default `100`) controlling the bounds of stochastic shifts to a player's hidden true talents. Raising TCR increases busts and late-round breakouts; lowering it makes development closely track initial projections.
* **Player Development Budget:** Set in preseason (scalable up to 3× league baseline). Directly improves the speed and probability of prospect progression.
* **Playing Time & Minor-League "Challenge" Fit:**
  * Full affiliation pyramid: **Rookie → Short-Season A → A → AA → AAA**.
  * Minor leaguers need regular game reps; benching stalls progress. (MLB and reserve-roster players still receive baseline development ticks.)
  * **Challenge matching:** Promoting a prospect too early to a level where they fail damages growth; leaving them dominating a low level wastes peak development years.
* **Hands-On Controls (OOTP 25–27):**
  * **Development Focus Sliders:** Per-player zero-sum sliders reallocating finite daily practice time across specific batting, pitching, or defensive skills (useful to patch a weak tool or slow veteran decline).
  * **Development Lab (Practice Facility):** Limited offseason/in-season slots assigning players to targeted programs (e.g., adding a pitch, velocity/stuff, command, power, infield/outfield/catcher defense). Configurable lab size, difficulty, and improvement magnitude, with **mid-program checkpoints** so a GM can pull a player out of a "critical failure" trajectory.
* **Pitcher-Specific Rules:**
  * **Three-Pitch Threshold:** Starting pitchers effectively need at least three viable offerings to stick in a rotation rather than converting to relievers.
  * **Workload / Abuse:** High pitch counts, short rest, and excessive innings increase injury proneness and can permanently clip development.
* **Personality & Aging:**
  * Hidden traits (*Work Ethic*, *Intelligence*) stabilize growth and resist aging "lumps" (sudden drops).
  * Physical tools (speed, range, arm, fastball velocity) peak in the mid-20s and decay first; mental/craft ratings (eye, control, power) peak later and linger.

### 2.3 Coaching & Personnel
* **Org Chart:** Parent club staffs **GM, Manager, Bench Coach, Hitting Coach, Pitching Coach, Scouting Director, and Trainer**; each minor-league affiliate staffs **Manager, Hitting Coach, and Pitching Coach**.
* **Coach Ratings & Synergy:** *Teach Hitting*, *Teach Pitching*, *Player Development*, *Influence Mechanics*, *Handles Aging*, *Handles Crisis*, plus preference profiles (*Favors Rookies* vs. *Veterans*, *Power* vs. *Contact*) and personality styles (*Friendly* vs. *Hard-Ass*).
* **Minor-League Meta:** Stacking elite development/mechanics coaches in the **lowest minors** (Rookie / A) pays off most because prospects spend their highest-elasticity years there.

### 2.4 Scouting & Fog of War
* **Two Layers:** **SISA / OSA** provides an unbiased baseline across the league; your **Scouting Director** provides private reports whose accuracy depends on director ratings, player familiarity (own org and older players are sharper; draftees and international amateurs are fuzzier), and a 4-way **Scouting Budget** (*Major League*, *Minor League*, *Amateur*, *International*).
* **Bias & Refresh:** Scouts lean toward **Tools** (raw physical ceiling) or **Ability** (current performance/stats). Reports refresh automatically on key calendar dates (Spring Training, Opening Day, offseason) and on manual request.

### 2.5 Finances & MLB Roster Rules
* **Finances:** Total budget balances MLB payroll, scouting, player development, and cash reserves.
* **Service Time & Contracts:** 172 MLB days = 1 service year; **Arbitration** at ~3 years (plus *Super Two* qualifiers) with tender/non-tender deadlines and final-offer hearings; **Free Agency** at 6 years.
* **Options & Rule 5:** 3 minor-league option years per 40-man player. Players unsigned to the 40-man roster after 4–5 pro seasons (depending on signing age) enter the **Rule 5 Draft**; selected players must stay on the acquiring club's active MLB roster all season or be offered back via waivers.

---

## 3. ZenGM Baseball Mechanics

**Official references:**
* Manual: https://baseball.zengm.com/manual/
* Customization Guide: https://baseball.zengm.com/manual/customization/
* Worker Console (scripting): https://baseball.zengm.com/manual/customization/worker-console/
* FAQ: https://baseball.zengm.com/manual/faq/
* Launch Post: https://zengm.com/blog/2022/06/baseball (game: https://zengm.com/baseball)
* Open-Source Codebase (TypeScript): https://github.com/zengm-games/zengm (core player progression lives under `src/worker/core/player/`)

### 3.1 Season Phase Loop
A clean, linear state machine running entirely client-side (Web Workers + IndexedDB):
1. **Preseason:** Annual player development & aging tick ("progs").
2. **Regular Season:** Supports MLB-style 3- and 4-game series schedules.
3. **Playoffs**
4. **Pre-Draft & Draft**
5. **Re-Signing Phase:** Negotiate with own expiring contracts first.
6. **Free Agency**

### 3.2 Player Development & The "75th-Percentile Potential" Model
* **Potential (`pot`) Does Not Cause Growth:** Unlike FM or OOTP, `pot` is **not** an input ceiling. ZenGM computes `pot` by simulating multiple future career trajectories from the player's current ratings and age, then reporting the **75th percentile** overall outcome. Roughly 25% of players exceed their listed `pot`, and most fall short.
* **What Actually Drives Growth:** The preseason update depends on **current ratings**, **age**, **team Coaching expense rank**, and stochastic variance. **Playing time does not accelerate development.**
* **Split Aging Curves:** Ratings update by category so athletic traits decline earlier and more predictably than skill-based traits.
* **Historical Determinism:** Optional **Real Player Development Determinism (RPDD)** blends simulated randomness with historical trajectories for real-player leagues.

### 3.3 Scouting "Fuzz" & Relative Expense Ranks
* **Fuzz:** Displayed player ratings are noisy observations of true hidden ratings.
* **Expense-Rank Economy:** The **Team Finances** screen manages four infrastructure sliders—**Scouting**, **Coaching**, **Health**, and **Facilities**—whose mechanical effect scales by your **spending rank relative to the rest of the league**:
  * *Scouting rank* shrinks display fuzz.
  * *Coaching rank* shifts preseason progression distributions.
  * *Health rank* reduces injury duration/frequency.
  * *Facilities rank* influences player mood and free-agent appeal.
* **Revenue & Cap:** Ticket prices trade revenue per fan against attendance/hype; optional salary cap / luxury tax penalties constrain payroll.

### 3.4 Contracts & Player Mood Traits
* Every player carries a subset of four **Mood Traits**—**Fame (F)**, **Loyalty (L)**, **Money (\$)**, and **Winning (W)**—which weight how much they care about market size, team record, facilities, and roster stability when deciding whether to negotiate and what salary to demand.

---

## 4. Other Franchise-Mode Reference Models

### 4.1 Baseball Mogul
* **Documentation:** Online Help Files via https://www.sportsmogul.com (covers GM Mode, Manager Mode, Budget/Expenses, Off-Season, Contract Negotiations & Arbitration, Amateur Draft, Scouting Reports).
* **Key Mechanics:**
  * Clean macro budget loop: Revenues (Tickets, Concessions, Broadcast, Stadium building) vs. three **Expenses** buckets (**Scouting**, **Farm System**, **Medical Staff**). Falling into debt locks signings and payroll-increasing trades.
  * Explicit parametric aging curves (**Peak Start**, **Peak End**, **Career Longevity**).
  * Surplus minor-league prospects act as trade currency to finance MLB holes.

### 4.2 Super Mega Baseball (SMB3 & SMB4)
* **Documentation:** In-game *How To Play* manual; https://www.ea.com/games/super-mega-baseball; EA's SMB4 Franchise Deep Dive video & Steam Community guides.
* **Key Mechanics (lightweight arcade-franchise blueprint):**
  * **Cap-to-Development Loop:** Hard salary cap; unused payroll generates **Player Development Funds** spent on randomized, expiring **Player Development Opportunities (PDOs)** (stat bumps, trait adds/removals, secondary positions).
  * **Team Chemistry (SMB4):** 5 archetypes (*Spirited*, *Crafty*, *Disciplined*, *Competitive*, *Scholarly*) with roster-count thresholds (≤2, 3–5, 6+) that scale trait strength—turning roster building into a synergy puzzle rather than pure best-player-available.
  * **Loyalty & Manager Moments:** Periodic situational prompts (*Manager Moments*) shift player **Loyalty** and **Re-Sign Interest (RSI)** heading into the retirement → re-signing → open free-agency auction offseason.
  * **Setup & Longevity:** Configurable season lengths (16–162 games), Shuffle Draft, 22-man rosters, 50 seasons of saved history.

### 4.3 MLB The Show Franchise
* **Documentation:** https://theshow.com/news/, [Franchise Wrap-Up](https://theshow.com/news/weekly-curtain-call-franchise-wrap-up/), annual San Diego Studio *Feature Premiere* streams, and the [Operation Sports MLB The Show 25 Franchise Deep Dive thread](https://forums.operationsports.com/forums/mlb-the-show/1025555-mlb-the-show-25-deep-dive-franchise-front-office-experience.html).
* **Key Mechanics:**
  * **Scouting & Mid-Season Draft:** Regional scouts with *Discovery* vs. *Evaluation* ratings reveal 20–80 scales ahead of the draft; post-draft signing manages a bonus pool and signability.
  * **Progression & Regression:** Dynamic A–F Potential + on-field performance + coaching staff. *(Cautionary note from players: aggressive age nerfs on physical ratings can crater displayed OVR even when hitting ratings still produce.)*
  * **Modern UX & AI Features:** Stepped offseason (Options/Exclusive FA → Staff → Arbitration/Tender → 40-man/Rule 5 → Open FA); rebuilt **Trade Hub** with CPU counter-offers, rumors, market-size checks, and 4-for-4 trades; analytical lineups with openers/bullpen games; **Custom Game Entry** (auto-sim until user-defined game/leverage triggers).

---

## 5. Design Implications for This Game

Mapping the best patterns from OOTP, ZenGM, and the broader field onto [PLAN.md](../../PLAN.md)'s invariants:

### 5.1 Evolving Physical & Mental Parameters (Not Outcome Ratings)
Instead of mutating abstract *Contact / Power / Stuff* ratings, multi-season development directly evolves the concrete attributes in [PLAN.md §7](../../PLAN.md#7-player-attributes-physical-and-mental):
* **Early-peaking physical attributes (~24–26 peak, steeper decline):** `BatSpeed`, `QuickHands`, `ArmSpeed`, `SpinCapacity`, `Speed`, `Acceleration`, `Agility`, `ArmStrength`, `Stamina`, `Recovery`.
* **Later-peaking craft & cognitive attributes (~27–31 peak, slower decline):** `Vision`, `SpinRecognition`, `Discipline`, `PitchCraft`, `ReadSkill`, `JumpRead`, `BaserunningIQ`, `FieldingIQ`, `Composure`, `Adaptation`, plus execution-noise tightness (`Command`, `BatControl`, `Timing`, `ArmAccuracy`, `Hands`) and repertoire (`Arsenal[]`).
* **Emergent careers:** A hard-throwing starter losing 3 mph of `ArmSpeed` at age 31 while gaining `PitchCraft`, tighter `Command` σ, or a new off-speed pitch in `Arsenal[]` naturally becomes a finesse veteran—without scripting role conversions.

### 5.2 Choosing a Potential Architecture
Three clean options emerge from the research:
1. **Hidden Biological Ceiling (FM-like):** Each generated player has hidden per-attribute physiological ceilings and maturation rates. Training/usage approaches the ceiling deterministically (with physiological noise only). *Most faithful to D1 (no outcome rolls) and D18's hidden-attribute injury sketch.*
2. **Drifting Ceiling / TCR (OOTP-like):** Hidden ceilings themselves can shift between seasons based on mechanical breakthroughs or setbacks. *Higher surprise, harder to keep strictly D1-pure unless framed as discrete mechanical/biomechanical adjustments.*
3. **Forecast-Only Potential (ZenGM-like):** No ceiling variable at all—development is a Markov transition over `(current attributes, age, training focus)`, and displayed "Potential" is simply a scout's 75th-percentile projection of future states. *Elegant, eliminates arbitrary hard caps, naturally allows late bloomers.*

### 5.3 Respecting D1 (No Outcome Rolls) & D18 (Physical Injuries)
* **Injuries & Attrition:** Already sketched in [PLAN.md §11](../../PLAN.md#11-league-and-season-secondary) as hidden `tissue_tolerance` crossed by cumulative physical load (pitch counts, high-effort pitches, sprint/collision loads, HBP impact). Extending this to career mode: crossing tolerance causes an absence and permanently trims the affected physical ceiling (`ArmSpeed`, `Speed`, `Agility`) or raises susceptibility—matching OOTP/HBD injury cascades without an injury dice roll.
* **Scouting Fog of War + Observed Telemetry:** Because every pitch and batted ball is simulated and logged (D9, §4.3), **observable physical outputs** (fastball velocity, spin rate, exit velocity, sprint speed, pop time) can be measured directly from game telemetry as sample size grows, while **latent internal parameters** (noise σ, `Discipline`, `PitchCraft`, future maturation/ceilings) remain obscured by scouting uncertainty.

### 5.4 Respecting D3 (No Quick-Sim) for Farm Systems
* Under [PLAN.md §13.4](../../PLAN.md#134-performance-budget), one full-physics game targets ≤200 ms on one core (~15 s for a 12-team, 162-game season on 16 threads).
* A full 5-tier OOTP minor-league pyramid (Rookie through AAA) would multiply simulated games by **5–6×** if every affiliate game ran full physics.
* **Practical alternatives under D3:**
  * A **single developmental tier** (e.g., 1 AAA/reserve affiliate per club, or a shorter 60–80 game dev schedule), paired with
  * An **offseason / in-season Development Lab & Focus system** (modeled on OOTP 25+'s zero-sum focus sliders + targeted programs like pitch-design or swing-mechanics work), where the manager's decisions directly shape which physical/mental parameters get trained.

### 5.5 Open Design Decisions (for M7 / Career Spec)
1. **Career Wrapper:** Single-club franchise only, or manager career ladder (reputation, owner goals, firing, job offers)?
2. **Control Scope:** Field Manager + GM combined, or optional Field-Manager-only mode (delegating trades/draft/contracts to an AI GM)?
3. **Potential Model:** Hidden biological ceiling (Option 1), OOTP-style volatile ceiling (Option 2), or ZenGM-style forecast-only `pot` (Option 3)?
4. **Farm-System Topology:** Single dev affiliate + offseason lab vs. multi-tier minors (given D3 compute budget)?
5. **Financial & Roster Complexity:** Lightweight cap/budget ranks (ZenGM / Baseball Mogul / SMB) vs. full MLB service-time / arbitration / 40-man / Rule 5 rules (OOTP / The Show)?
6. **Population Equilibrium:** How draft/rookie generation, aging decay, and retirement balance over 20+ seasons so league-wide pitch velocity, bat speed, and Tier B envelopes stay stable.
