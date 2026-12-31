# Physics Specification

**Updated 2026-12-31.** [D28](../PLAN.md#0-purpose) sets the goal for contact. A player's motion carries the bat, glove and held ball. After release, use the ball's free flight until an actual collision. See the [implementation map](../PLAN.md#2-architecture) for the current release, swing and reach models.

**Parent:** [PLAN.md](../PLAN.md) §6 and §13

This document defines the **world physics**: the parts of the simulation that decide what physically happens. Agent perception and decision models are in [agent-models.md](agent-models.md). Rules judgments that use this geometry (fair/foul, strike/ball) are in the rules spec.

**Parameter status tags** (used throughout):
- **[S] Sourced:** taken from a published source (§16).
- **[D] Derived:** computed from sourced values or from this spec's own formulas.
- **[E] Estimate:** a placeholder that must be calibrated or verified. Every [E] value is a named, configurable parameter, never a literal in code.

**D1 reminder:** physics never rolls for outcomes. The *only* randomness inside world physics is bounce-surface normal perturbation (§9.3). All other noise (release error, swing error, glove error) is applied by agents to their *motor commands* before the world receives them.

---

## 1. Units, Frames, Sign Conventions

### 1.1 Units
SI everywhere inside the sim: m, kg, s, rad, rad/s, N, kg/m³. Imperial units (mph, ft, in, rpm, oz) appear only in config files that label them explicitly, in UI, and in reports.

| Conversion | Value |
| :--- | :--- |
| 1 mph | 0.44704 m/s |
| 1 ft | 0.3048 m |
| 1 in | 0.0254 m |
| 1 rpm | π/30 rad/s ≈ 0.104720 rad/s |
| 1 oz | 0.028349523 kg |

### 1.2 World frame (right-handed; same axes as Statcast/Trajectory Calculator)
- **Origin:** the rear point (apex) of home plate, at ground level.
- **+Y:** from home plate toward the pitcher's rubber and center field.
- **+Z:** vertically up.
- **+X:** toward the first-base side (the catcher's right, the pitcher's left).
- Gravity: **g** = (0, 0, −9.80665) m/s² [S].

The client conversion is defined once in the client (PLAN.md §5). The sim never knows about it.

### 1.3 Spin sign convention (high bug risk)
Spin is an angular velocity vector **ω** (rad/s), right-hand rule. The surface velocity of a point at offset **r** from the ball's center is **ω** × **r**.

| Situation | Spin vector | Check |
| :--- | :--- | :--- |
| Batted ball moving **+Y** with **backspin** | **ω** ∥ **+X** | top of ball moves −Y (backward); Magnus **ω** × **v** points +Z (lift) |
| Pitch moving **−Y** with **backspin** (four-seam "rise") | **ω** ∥ **−X** | Magnus points +Z |
| Pitch moving −Y with **topspin** (curveball) | **ω** ∥ **+X** | Magnus points −Z |

A unit test must encode this table. During this spec's cross-check, a sign error here shortened a 406 ft fly ball to 270 ft, an easy bug to miss without the test.

---

## 2. Baseball Properties

| Quantity | Default | Allowed range | Status |
| :--- | :--- | :--- | :--- |
| Mass m, stored at 57% humidity | 0.14529 kg (5.125 oz) | 0.1417–0.1488 kg (5–5¼ oz) | [S] Official Baseball Rules |
| Circumference | 0.231775 m (9.125 in) | 9–9¼ in | [S] |
| Radius R | 0.036888 m | | [D] |
| Cross-section A = πR² | 4.2748 × 10⁻³ m² | | [D] |
| Moment of inertia I_b = α m R² | α = 0.4 | 0.35–0.42 | [E] uniform-sphere value (as used by Kensrud et al.); one collegiate ball measured 0.378, see [contact measurements](research/ball-contact-measurements.md) |

Pass 1's R = 0.0366 m is replaced by 0.036888 m.

**Storage** *(added 2026-12-26)*. A club that keeps its balls in damper air has heavier balls that bounce less [S] (Nathan et al. 2011): COR ∝ 0.574 − 0.122 RH, mass +3.8% from 33% to 97% RH. `Park::ball_rh_pct` is 57 everywhere (MLB's standard) but 65 in Denver; e_ref (§8.2) and m follow it ([note](calibration/2026-12-26-damp-baseballs-in-denver.md)).

---

## 3. Atmosphere

Air density in kg/m³ comes from temperature, pressure, humidity, and elevation. This is the formula used by Nathan's Trajectory Calculator, as reproduced in the open-source `pybbda` port [S, via third-party port; verify against Nathan's current spreadsheet]:

```
Tc      = temperature in °C
P_mmHg  = barometric pressure in mmHg (sea-level-referenced reading)
SVP     = 4.5841 · exp( (18.687 − Tc/234.5) · Tc / (257.14 + Tc) )     # saturation vapor pressure, mmHg
ρ       = 1.2929 · (273 / (Tc + 273)) · ( P_mmHg · exp(−β · elev_m) − 0.3783 · RH% · SVP / 100 ) / 760
β       = 1.217e-4 per m
```

- **Calculator default environment:** 70 °F, 29.92 inHg, 50% RH, 15 ft elevation → **ρ = 1.1938 kg/m³** [D].
- League games use the home park and season day. The 30 outdoor profiles in `bb_game::weather` use approximate elevations, regional temperatures peaking around day 110, humidity, light rain and wind [E]. The farm uses its parent park. Pressure stays at 29.92 inHg. Conditions stay fixed except for gusts.
- League games also have a first pitch and a sky (2026-12-25, #148). Day games come by weekday as in MLB 2022 to 2025 (Sunday 94%, Tuesday 5%, 38% in all; opening day is a Thursday), at MLB's usual starting times. Of the dry games 73% have the sun out. A pitch takes 32 s with all that comes between. The sun's place follows from the park, the day and the minute (`bb_game::sun`); it only matters to fielders' eyes (agent-models §5.1, "Lost in the sun").
- Wind points **toward** 0° at centre, 90° at right, 180° at home and 270° at left. One gust per pitch scales the mean speed by 1 + 0.10 times a normal draw truncated at ±2.5 [E]. Pitches, batted balls and throws share that air until the play ends. Throwers judge the wind along and across the line to the receiver, including when aiming through a cutoff man. Fielders compare the direct throw with both legs of a relay using the wind along each route. The cutoff man judges the destination from the projected first hop and allows for the bounce and roll on the current surface. On wet grass the thrower also allows for a moving relay man sliding past his spot under braking.
- Exhibitions default to the calculator in calm, dry weather. From `sim/`, try `cargo run --release -p bb_cli --no-default-features -- game --seed 5 --weather-seed 10 --park 27 --day 110` for Denver. The Rust entry point `Game::with_weather` also accepts fixed conditions.

**Carry check.** A fly to centre at 98.5 mph, 28°, 2,200 rpm backspin, starting 3 ft up, carries 400 ft in the default air. Changing one input at a time gives 431 ft with 10 mph out, 362 ft with 10 mph in, 407 ft at 95 °F and 425 ft at 5,280 ft. These are steady-wind distances to ground contact with no fence. Run `cargo test -p bb_game --test weather -- --include-ignored --nocapture` for this check and a four-way comparison using game seeds 1–16.

**Seeded games.** Each row uses the same 16 exhibition seeds. Temperature, humidity and altitude stay fixed at the calculator defaults to isolate wet surfaces and grip. Wind varies around the listed mean. These are small samples and include changes in pitches, contact and game length.

| Conditions | Plate appearances | HR | HR per 100 PA | Walks | Mean pitch miss | Fielder slips | Runner slips |
|---|---:|---:|---:|---:|---:|---:|---:|
| Dry, 10 mph in | 1,236 | 8 | 0.65 | 149 | 17.74 cm | 0 | 0 |
| Dry, calm | 1,180 | 31 | 2.63 | 121 | 17.87 cm | 0 | 0 |
| Dry, 10 mph out | 1,269 | 69 | 5.44 | 128 | 18.10 cm | 0 | 0 |
| Wet, calm | 1,363 | 41 | 3.01 | 177 | 19.67 cm | 85 | 14 |

The pitch miss is distance from the target on pitches with a plate crossing. A slip is a brief slide during a cut. The scorer does not yet award official errors. One wet, calm plate appearance ended in a base award on a throw out of play. None did in the three dry conditions.

**Light rain [E].** A wet grip widens release angle scatter by 10% for pitches and 15% for throws. On dirt and grass, sliding friction falls by 22% and 30%, bounce restitution falls by 10%, and rolling resistance rises by 12% and 30%. A low ball can skid through its first hop and then slow faster once rolling.

Players take 8% longer to build speed (acceleration time constant). Braking drops from 4.75 to 4.25 m/s². Runners use that same limit to judge how far they can lead off on a possible catch and to reverse direction before diving back. Fielders share traction between braking and turning. Runners slow for bends according to radius and available grip. Slip counts measure lost purchase on hard cuts, once per player per play. They include no scoring decisions. These estimates cover playable rain, with no pooling, delays or changing roof state.


---

## 4. Flight Model

### 4.1 State
`(r, v, ω)`: position, velocity, spin. Spin changes only through decay (§4.4) and through impulses (§8, §9).

### 4.2 Forces
With air velocity **w** (zero in v1), relative velocity **u** = **v** − **w**, u = |**u**|, **û** = **u**/u:

```
k        = ρ A / (2 m)
ω⊥       = ω − (ω·û) û                    # transverse spin; the gyro component produces no Magnus force
S        = R |ω⊥| / u                     # spin factor
C_D      = cd0 + cdspin · (|ω| in rpm / 1000)
C_L      = cl2 · S / (cl0 + cl1 · S)
a_drag   = −k · C_D · u · u
a_magnus = k · C_L · u² · (ω⊥ × û) / |ω⊥ × û|      (zero if |ω⊥| = 0)
a        = g + a_drag + a_magnus
```

| Coefficient | Default | Status |
| :--- | :--- | :--- |
| cd0 | 0.3008 | [S] Trajectory Calculator defaults, via the `pybbda` port; verify |
| cdspin | 0.0292 (per 1000 rpm) | [S] same |
| cl0 | 0.583 | [S] same |
| cl1 | 2.333 | [S] same |
| cl2 | 1.120 | [S] same |

Notes:
- Whether the C_D spin term should use total spin |ω| or transverse spin |ω⊥| is **open**. The calculator applies it to total spin, and v1 follows the calculator.
- Seam-shifted wake effects (movement not explained by Magnus force, which matters for sinkers and some changeups) are **deferred** (PLAN §14). The model above explains movement entirely through Magnus force.

### 4.3 Drag crisis and low-speed behavior
The coefficients above are fitted to game-speed balls. Very slow balls (dribblers, bunts after a bounce, short throws) get drag from the same formula. That is acceptable because drag barely matters at those speeds. No special case.

### 4.4 Spin decay
Following Nathan, "The Spin Decay of a Baseball", which scales from golf-ball data [S]:

```
dω/dt = −(u / (τ₁₀₀ · 44.704 m/s)) · ω         # decay rate proportional to airspeed
```

- **τ₁₀₀** is the 1/e decay time at 100 mph. Nathan estimates **20–25 s** for a baseball [S]. Default **τ₁₀₀ = 22 s**.
- Golden tests use τ₁₀₀ = ∞ (no decay) to match the calculator's default.
- Nathan's paper and this spec's cross-check both find that decay changes a 100 mph fly ball's carry by **less than 1 ft**. Pass 1's "15–25% over 5 s" figure is superseded.

---

## 5. Numerical Integration

### 5.1 Integrator
Classic **RK4** on the full state `(r, v, ω)`, with spin decay (§4.4) integrated as part of the ODE. *(Changed in M1, 2026-10-31: the earlier draft held spin constant within a step and decayed it once at the step end. That split scheme drifted 0.7 mm over a 5.6 s fly ball against the oracle; the full-state form agrees with the oracle to ~3e-8 m at production step sizes and costs nothing measurable.)*

### 5.2 Step size
Cross-check result: on a 100 mph / 30° / 2500 rpm fly ball, RK4 at Δt = 10 ms and Δt = 1 ms agree to **0.0001 ft** in carry. A fixed 1 ms step everywhere (Pass 1) is unnecessary.

| Phase | Default Δt | Note |
| :--- | :--- | :--- |
| Pitch flight | 2 ms | ~200 steps per pitch |
| Batted ball / throw flight | 5 ms | |
| Bat-ball contact window | see §7 | Sampled from interpolated ball motion, not integrated more finely |

**M1 result:** confirmed. A3 gives |Δcarry| < 1e-6 ft between 10 ms and 1 ms, and the Rust sim at these steps matches the independent oracle (Δt = 0.1 ms) to ~3e-8 m on all 21 flight fixtures.

### 5.3 Dense output and event detection
Between steps, ball position is a **cubic Hermite interpolant** built from (r, v) at both step ends. All events are found on this interpolant, then refined by bisection to 1 µs:
- Plate-plane crossing (strike zone, §10)
- Ground contact (§9), wall/pole/base contact (§9)
- Glove contact along the hand's path (D28 goal). [Current fielding](agent-models.md#54-capture) uses reach and placement estimates. An interception prediction alone cannot establish possession.
- Bat contact (§7)

An event discards the rest of the step. The state is rebuilt exactly at the event time by re-integrating a partial step from the step start.

### 5.4 Determinism
All transcendental functions go through the `libm` crate. No fused multiply-add (`mul_add`) or platform SIMD intrinsics in physics code. Iteration order is always fixed (PLAN §4.2).

---

## 6. Bat Model

### 6.1 Geometry
The bat is a solid of revolution around its long axis. `u` is the distance from the knob end (m), `L` is total length, and `R_bat(u)` is the profile radius. The profile is piecewise: knob → handle → taper → barrel → end cap (rounded with radius = barrel radius; a cupped end is an option).

**Default 34-inch wood bat** [E, a plausible profile; tune in M2]:

| Segment | u (in) | Diameter (in) |
| :--- | :--- | :--- |
| Knob | 0 – 0.5 | 1.35 |
| Knob → handle | 0.5 – 1.0 | 1.35 → 0.93, linear |
| Handle | 1.0 – 11 | 0.93 |
| Taper | 11 – 22 | 0.93 → 2.50 with shape exponent 1.6: d = 0.93 + 1.57·((u−11)/11)^1.6 |
| Barrel | 22 – 34 | 2.50 |

Rules limits [S]: maximum diameter 2.61 in; maximum length 42 in.

### 6.2 Mass properties
Mass properties are **computed by integrating the profile** with wood density ρ_w, not entered by hand. This keeps geometry and inertia consistent for every bat in the league:

```
M      = ∫ ρ_w π R(u)² du
u_cm   = (1/M) ∫ u dm
I_cm   = ∫ (u − u_cm)² dm  +  ∫ ¼ R(u)² dm      # transverse
I_ax   = ∫ ½ R(u)² dm                            # about the long axis
```

Cross-check values for the default profile with ρ_w = 660 kg/m³ [D]:

| Quantity | Value |
| :--- | :--- |
| M | 0.965 kg (34.0 oz). Slightly heavy for a 34-in MLB bat (typically ~31–32 oz). Tune by density, profile, or cupped end. |
| u_cm | 23.5 in (0.597 m) from knob |
| I_cm (transverse) | 0.0382 kg·m² |
| I_ax | 3.96 × 10⁻⁴ kg·m² |
| MOI about the 6-in point | 0.229 kg·m² (≈ 12,500 oz·in²) |

**Validation bands for any generated bat** [E; verify against published wood-bat data]: M 0.85–0.95 kg; MOI about the 6-in point 0.18–0.24 kg·m².

### 6.3 Bat pose
The [current swing model](agent-models.md#36-swing-model) supplies the bat's world pose `T_bat(t) = (p_knob(t), q(t))` as a function of time. Under D28, derive this pose from the actual grip and motion the batter can sustain. The collision calculation needs the same quantities either way.

- axis unit vector **â**(t), center of mass **c**(t) = **p**_knob + u_cm·**â**
- linear velocity **V**(t) of the center of mass, angular velocity **Ω**(t)
- the velocity of any bat point **p**: **V** + **Ω** × (**p** − **c**)

For a rigid bat, **V** = **K̇** + **Ω** × (u_cm·**â**). Here **K̇** is the velocity of the knob and **Ω** is the full angular velocity of the bat in 3D. Both the moving hands and the turn of the barrel contribute to impact speed.

**Free-bat approximation** [S]. Ignore the hands' influence on the impulse during the roughly 1 ms collision. This approximation ends with the impact. The grip must still carry the bat into the follow-through until the batter lets go.

---

## 7. Bat-Ball Contact Detection

1. **Window:** from the swing plan's nominal contact time t̂, check [t̂ − 25 ms, t̂ + 25 ms]. Skip if the swing never brings the bat within 0.5 m of the ball's path (cheap reject).
2. **Signed gap:** for time t, let **b**(t) be the ball center from §5.3's interpolant. Project it onto the bat axis to get u(t), clamped to [0, L]. The gap is:
   `d(t) = |b − (p_knob + u·â)| − R_bat(u) − R`
   This is exact for a cylinder and close for gentle tapers. At the end cap, use distance to the cap sphere.
3. **Sample** d(t) every **0.1 ms** (≤ 500 evaluations). At the first sign change from + to −, **bisect** to 1 µs → contact time t*, contact station u*.
4. **Contact normal n̂**, pointing from the bat into the ball: the radial direction from the axis point to the ball center, tilted by the taper slope R′(u*):
   `n̂ = normalize( radial − R′(u*) · â )`
5. **Contact point** on the ball: **r**_b = −R·n̂ relative to the ball center. On the bat: **r**_B = (**b** − R·n̂) − **c**.
6. **Miss:** no sign change in the window. Record the **closest approach** (minimum d, time, and u) for telemetry and play explanations.
7. **Second contact:** after the impulse (§8), if the bodies are still approaching at the contact point, apply one more impulse (at most 2 in total). This handles grazing foul tips.

---

## 8. Collision Impulse Solver

One **instantaneous rigid-body impulse model with normal and tangential restitution and a Coulomb friction limit**. It is used for bat-ball contact and, with an immovable second body, for ground, wall, base, and pole contacts.

### 8.1 Formulation
Body 1 is the ball (m, I_b, contact offset **r**₁ = **r**_b). Body 2 is the bat (M, world inverse inertia I₂⁻¹ built from I_cm, I_ax, and **â**, offset **r**₂ = **r**_B). For immovable surfaces, body 2's inverse mass and inertia are 0.

```
contact-point velocities:  c₁ = v + ω × r₁ ;  c₂ = V + Ω × r₂
relative velocity:         c  = c₁ − c₂ ;  c_n = c·n̂ ;  c_t = c − c_n n̂
approaching iff            c_n < 0

[x]× = skew-symmetric cross-product matrix of x
K = (1/m + 1/M)·𝟙  −  [r₁]× I₁⁻¹ [r₁]×  −  [r₂]× I₂⁻¹ [r₂]×     # Δc = K·J for impulse J on ball (−J on bat)
```

**Targets:** c_n′ = −e_n·c_n and c_t′ = −e_t·c_t.

**Algorithm:**
1. **Sticking solution:** J* = K⁻¹ (c′ − c), with c′ = −e_n c_n n̂ − e_t c_t.
2. If |J*_t| ≤ μ · (J*·n̂), accept J = J*.
3. **Otherwise sliding:** t̂ = c_t / |c_t|, J = j (n̂ − μ t̂), with `j = −(1 + e_n) c_n / ( n̂ᵀ K (n̂ − μ t̂) )`.
4. **Apply:** v += J/m; ω += I₁⁻¹ (r₁ × J); V −= J/M; Ω −= I₂⁻¹ (r₂ × J).
5. **Guard:** total kinetic energy must not increase. If it does (possible with some e_t > 0 geometries), retry with e_t = 0 and log the case. If the e_t = 0 solution still gains energy (possible through normal–tangential coupling in K; found by the M1 code review), apply a **frictionless normal impulse** `J = −(1 + e_n) c_n / (n̂ᵀK n̂) · n̂`, which cannot gain energy for e_n ≤ 1, and flag it. *(Added 2026-10-31.)*

**Analytic checks** (these become test cases):
- Head-on normal impact on the bat's axis-normal line, ball with no spin. The model reduces to 1/M_eff = 1/M + b²/I_cm (b = distance from the bat's center of mass) and the classic collision efficiency `q = (e_n − r)/(1 + r)`, r = m/M_eff, with outgoing ball speed `q·v_pitch + (1 + q)·v_bat`.
- Gripping-regime oblique impact on a stationary ball: reproduces the Kensrud–Nathan–Smith relations [S], e.g. ω = (1 + e_x)·v_bat·sinψ / (R(1 + r_x)(1 + α)).

### 8.2 Bat-ball parameters

| Parameter | Default | Status / note |
| :--- | :--- | :--- |
| e_n(u*, c_n) | `e_peak(c_n) · f(u*)` | Normal COR: profile × speed dependence |
| f(u) | 1 at the sweet spot u_ss; quadratic falloff to f_tip = 0.75 at u = L and f_taper = **0.27** at the taper start (22 in), never below f_handle = 0.35 (so the floor holds over the last ~0.4 in before the taper and in the handle) | Models vibrational energy loss off the sweet spot (the rigid M_eff of §8.1 is right only there). **Inboard side [S, derived], 2026-11-15:** Nathan 2000 ("Dynamics of the baseball-bat collision", Am. J. Phys. 68, 979, §III C, Fig. 10: 84 cm wood bat swung about a point 9 cm from the knob, 90 mph pitch, 160 mph impact speed) finds the exit speed equal to the rigid-bat value only over 68–74 cm from the knob, peaked at 71–72 cm, and **25% below the rigid value at 60 cm, 11.5 cm (4.5 in) inboard of the peak**. f_taper is set so the default bat, swung the same way, gives that ratio (0.75) 4.5 in inboard of its own peak, and stays ≥ 0.97 within ±1.2 in of it (the 68–74 cm band). The former 0.55 gave 0.84, a barrel that forgave jammed contact. *Tip side [E]:* the same paper says only that the exit speed "drops off rapidly" beyond 80 cm (3.3 in outboard of the peak), with no number; f_tip is unchanged (0.75 gives 0.89 of the rigid value 1 in from the tip). Test: `f_profile_matches_nathan_2000` |
| u_ss | L − 0.15 m (about 6 in from the tip) | [E] Statcast also defines bat speed 6 in from the tip |
| e_peak | **Set so q = 0.215 at u_ss** for the default bat at |c_n| = v_ref = 70 m/s (game-speed closing, ~150–165 mph): e_ref = q(1 + r) + r = **0.460** with r = m/M_eff = 0.2015. Sourced range q 0.21–0.23 (e_ref 0.454–0.478). *Owner, 2026-11-15 (Q6); was q = 0.20, e_ref 0.442.* | [S] lab q of MLB-type 34-in wood bats 0.214 and 0.227 (BBCOR 0.490 and 0.494 at 29 in, ~110 mph; Nathan, Smith, Faber & Russell 2010, arXiv:1009.2549, Table I) and 0.228 (best MLB wood bat of 1999, NCAA BESR white paper 2004); the game-speed value allows an unmeasured fall of 0–0.02 with speed; the real Statcast p90 squared-up ratio implies a ceiling near 0.215 (docs/calibration/2026-11-15-collision-efficiency-sources.md §2–§3, §5); e derived [D] |
| Speed dependence | e_peak(c_n) = e_ref − s_e·(|c_n| − v_ref), s_e = 0.001 per m/s, v_ref = 70 m/s | [E] COR falls with impact speed (sign [S]; Nathan 2000 finds the bat's effective COR "only weakly dependent" on speed). Lab check: at 29 in and a 110 mph ball on a bat at rest (|c_n| 49 m/s) the model gives e_n = 0.478 against the measured 0.489 (SD 0.009, 54 impacts; arXiv:1009.2549), within the band 0.469–0.509 the A8 lab test holds; e_ref 0.442 gave 0.460 |
| e_t(c_n) (tangential restitution, e_x in KNS) | 0.405 at |c_n| ≤ 34 m/s, falling linearly to 0 at |c_n| = 65 m/s, 0 above | Speed-dependent (§8.2.1; owner, 2026-11-14, PLAN D20 Option A). Tee value [S] KNS 2017; game value [S] from Statcast's batted spin; the shape between them is [E] with no source |
| μ (ball-bat friction, at game speed) | 0.22 | [S, derived] §8.2.2: from the exit speed of Statcast's high fouls. *Was 0.50, a value KNS and earlier work assumed; until 2026-12-26* |

#### 8.2.1 Tangential restitution against impact speed *(added 2026-11-14, PLAN D20)*

e_t is a function of the same normal approach speed |c_n| that sets e_n (§8.1, the contact-point relative velocity along n̂ at the first impulse; a second impulse reuses both values):

```
e_t(|c_n|) = e_t_lab                                                 for |c_n| ≤ v_t_lab
           = e_t_lab + (e_t_game − e_t_lab)·(|c_n| − v_t_lab)/(v_t_game − v_t_lab)   between
           = e_t_game                                                for |c_n| ≥ v_t_game
```

| Parameter | Default | Status / source |
| :--- | :--- | :--- |
| e_t_lab | 0.405 | [S] Kensrud, Nathan & Smith 2017 (KNS), ⟨e_x⟩ = 0.405 ± 0.010 over all bats with baseballs (wood alone 0.464 ± 0.014), from a ball at rest on a tee struck at 63–88 mph at the impact point, normalized to 77 mph |
| v_t_lab | 34 m/s | [E] anchored on KNS's normalized speed: 77 mph is 34.4 m/s, and across the barrel at offset ψ the normal speed is 34.4·cos ψ, at most 34.3 m/s for KNS's ψ ≥ 5° |
| e_t_game | 0.0 | [S, derived] Statcast/Trackman batted spin. With e_t = 0 the model gives backspin about 2,300 rpm at 25–30° launch over the middle of the field and sidespin about −73 rpm per degree of adjusted spray, against Nathan 2020's Fig. 4 (about 2,300) and Fig. 2 (about −65, Sonnet's reading −80 ± 30%). With 0.40 it gives 4,250 and −110. Trackman measures total spin and infers the axis, so both components are derived. Nathan's own 3D collision model, with KNS-like parameters, gives 4,000–5,000 rpm at 25–30° (Fig. 5), the same excess |
| v_t_game | 65 m/s | [E] anchored on the game contact that produces a 25–30° fly ball: an average four-seamer and bat speed met about 3 cm under the ball's center has |c_n| ≈ 64 m/s (head-on, 70 m/s) |

- **The shape between the anchors has no source.** No measurement of e_x exists between KNS's 34 m/s and game speeds. Linear in |c_n| is the simplest form through the two observations; it is an assumption, not a finding. KNS normalized their data to 77 mph and published no speed trend; their raw speed range (28–39 m/s) reaches into the ramp, where the law gives 0.34 at 39 m/s.
- **Why the speed, and why downward.** Cross & Nathan 2006 measured e_x 0.16 at 4 m/s and KNS 0.405 at 34 m/s, so e_x rose with speed at low speeds. Nothing measured says it falls at game speed; the only evidence is Statcast's spin, read through this model. The law therefore anchors two physical observations of one quantity (calibration-targets §2.2) and does not claim a mechanism.
- **What it moves.** Less spin at game speed, so less energy goes into rotation: oblique contacts leave faster (about +1.8 mph mean exit speed in games at e_t 0) and fly balls carry differently. Head-on contacts (A7, A8) are unchanged: they have no tangential velocity.
- **What it does not move.** The direction of the ball relative to the swing's path (spray against launch angle) barely changes with e_t ([collision note §7.1](calibration/2026-11-14-collision-sloped-barrel.md#71-like-with-like-the-pa-models-contact-by-sonnets-launch-bands)). The direction gap is tracked in [#167](https://github.com/npatricksmith-oss/3d-baseball/issues/167).

#### 8.2.2 Friction at game speed *(added 2026-12-26, #166)*

A ball that only clips the bat slides past it. The friction decides how much speed it loses, so the exit speed of high fouls measures μ. With μ = 0.50 the sim's fouls launched at 50° and more left at a median of 67 mph; Statcast's leave at 76 mph. With 0.22 the five quantiles (p10 to p90) agree within about 1 mph ([note](calibration/2026-12-26-thin-tips-slide.md)).

- **What the laboratories say.** Nobody has measured sliding friction between ball and bat at game speed. [Cross & Nathan 2006](https://arxiv.org/abs/physics/0605040) give a lower bound of 0.50, but at 4 m/s, and warn against using their results at game speed. [KNS 2017](https://arxiv.org/abs/1610.03464) give a lower bound of 0.15 at 63–88 mph, and state that their results do not depend on the 0.50 they assume. A value of 0.22 is inside that bound.
- **What stays the same.** Every contact KNS measured still grips: with the lab e_t a ball at rest slides only past 38° round the barrel, and they went to 30°. In games (e_t 0) it slides past about 48°. Below that nothing changes, so square contact, exit speed and backspin of liners and flies, and tests A7 to A10a stay.
- **What it moves.** Tips go back faster and farther, and more of the very high balls go foul.
- **One number for every speed [E].** Friction probably falls from 0.5 at 4 m/s to this value; no data give the shape. Every swing and bunt meets a pitch, so the slip is always fast.

**Collision-efficiency cross-check** [D] (default bat, 85 mph pitch at the plate, 75 mph bat at the contact point):

| Impact u (from knob) | M_eff | r | e_n needed for q = 0.20 | for q = 0.215 |
| :--- | :--- | :--- | :--- | :--- |
| 26 in | 0.877 kg | 0.166 | 0.399 | 0.417 |
| 28 in | 0.728 kg | 0.200 | 0.440 | 0.458 |
| 30 in | 0.573 kg | 0.253 | 0.504 | 0.522 |

At q = 0.215 the sanity anchor gives **≈ 109.4 mph exit velocity** (107 at the former q = 0.20). With e_ref 0.460 the defaults give q = 0.214 at this 160 mph closing speed (A8). Off-sweet-spot impacts lose q quickly: near the tip (32.5 in, e = 0.40) the model gives q ≈ 0.04, about 81 mph. That matches the expected "end of the bat" weak contact.

### 8.3 Scale of contact sensitivity
For offset D between the ball's center and the bat axis (perpendicular to the swing direction), the normal tilts by asin(D / (R + R_bat)). With R + R_bat ≈ 0.0687 m for a 2.5-in barrel, that is **≈ 0.83° per mm** near center. Launch angle also depends on the bat's attack angle, the pitch's descent angle, and friction. **M2 deliverable:** the measured map from (vertical offset, horizontal offset, timing) to (exit velocity, launch angle, spray angle, spin), used to size swing-noise parameters in `agent-models.md`.

### 8.4 Bunts
*(Built 2026-12-27, #899; [note](calibration/2026-12-27-bunts.md).)* A bunt uses the same solver with nothing changed. The bat moves slowly, so the ball leaves slowly: a bat that stands still sends a pitch met squarely off at about 20 mph. Big leaguers' bunts leave at 34 mph (median of 291, Statcast 2025), so the barrel goes toward the ball at 3.6 m/s when they meet (agent-models §3.9). A softer grip was planned as a multiplier on e_n. It is not needed, and it is not built.

---

## 9. Ground, Field Objects, and Bounces

### 9.1 Surfaces
The ground is a **height function** h(x, y): zero everywhere except the pitcher's mound (§11). The surface type at (x, y) comes from 2D region polygons. Each surface defines:

| Surface | e_n at reference speed | μ | e_t | Rolling resistance μ_r | Roughness σ_n | Status |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Infield grass | 0.45 | 0.45 | 0.0 | 0.10 | 0.57° | [E] all |
| Infield dirt | 0.50 | 0.55 | 0.0 | 0.22 | 1.5° | [E] |
| Outfield grass | 0.45 | 0.45 | 0.0 | 0.10 | 0.57° | [E] |
| Warning track | 0.50 | 0.55 | 0.0 | 0.22 | 1.5° | [E] dirt proxy for the track |
| Artificial turf (park option) | 0.55 | 0.40 | 0.0 | 0.06 | 0.3° | [E] |

The implemented surfaces are grass and dirt. Grass resistance changed from 0.28 to 0.10 on December 13. Dirt stays at 0.22. Artificial turf remains a proposal. The air's drag on a rolling ball and the ploughing loss changed on December 25 and December 27 (§9.2). See [measurements and limits](research/ball-contact-measurements.md) for bounce pace, roll, inertia and wood bat impact location and speed.

**Reference layout (2026-12-04, OBR conformity).** Where the dirt and grass lie follows OBR 2.01 and its Appendix 1 (Diagrams 1 and 3), as `bb_physics::ground::Field::surface_at`: dirt in the 26-ft circle about home plate, the 18-ft mound circle centered 59 ft from the rear point of home, a 13-ft circle about each base, the base paths (6 ft wide, centered on the base lines) and, in fair ground, the skin between the inner grass and the outer grass line, which is a 95-ft radius about the center of the pitcher's plate (60.75 ft from home; OBR 2.01(a), the one mandatory grass line). The inner grass stands 3 ft inside the base lines (Diagram 1) and 2 ft inside the line from home to first (OBR 2.01(b): 18 to 24 inches). The skin extends three feet into foul ground through the outer arc, with semicircular grass cutouts at first and third. The warning track extends 4.5 m from the fence, including round ends at the poles. It uses dirt coefficients pending separate measurements. The rest is grass. So a ball hit straight at center crosses dirt to 13 ft, grass, the mound (50 to 68 ft), grass, then the skin from 114 ft (the cut about second) to 155.75 ft. *Until then the dirt was a 95-ft circle about home and the whole diamond was dirt.* The rolling law changes where the ball crosses an edge (§9.2).

e_n decreases with impact speed: e_n(c_n) = e_ref / (1 + k_s·|c_n|) [E form]. **The values in this table are unsourced placeholders, but since 2026-12-02 the first-bounce pace of the two implemented surfaces is fitted to field measurements through the ploughing loss of §9.2.** *(M4 skeleton, 2026-10-31: the implementation uses rolling resistance μ_r = 0.22 on dirt and 0.28 on grass, because the values above let a 25 m/s grounder roll ~250 m; 0.22/0.28 gives ~110 m. R4 replaces both with measured values.)* *(2026-12-13: grass μ_r 0.28 → 0.10 [E, range 0.05–0.15], refitted with the air's drag on a rolling ball: no baseball measurement at game speed exists; slow-roll turf data (soccer ball on natural pitches 0.45–1.5 m/s², Baker 1990, ASTM STP 1073; golf ball on a 10-ft green about 0.06 g) and the one rolling-dominated MLB video ball fit 0.05–0.15. A 25 m/s roll on open grass goes about 87 m since 2026-12-27 (136 m, then 107 m, before; more air drag, §9.2). [First-to-third note §16](calibration/2026-12-03-first-to-third-by-spray.md).)* M5 calibrates them against observed behavior: ground-ball speeds reaching infielders, the hop height of typical grounders, roll-out distances of outfield singles. Literature on ball bounce from Cross would make good starting points if it can be found.

### 9.2 Bounce and roll
- A **bounce** is §8's solver against an immovable ground with normal n̂ (perturbed per §9.3).
- **Ploughing loss (added 2026-12-02, Q88; a new form since 2026-12-27, [note](calibration/2026-12-27-quick-ground-ball.md)).** The ball digs into the turf or the soil and must climb out of the dent, which a rigid contact does not have. After the rigid-body impulse, the ball loses p·|c_n| of its speed along the ground (|c_n| the incoming normal speed; p by surface [E], no unit), and its spin loses the same fraction, so a ball that left the bounce rolling still rolls. p is fitted so that a spinless ball at 40.2 m/s striking at 0.44 rad (25°) leaves with the measured speed ratio ("COR", speed after ÷ speed before) of the **major-league fields**: 0.539 on skinned infields (mean of 4 fields) and 0.430 on natural turf (mean of 2 fields) in Brosnan & McNitt's 2005 survey ([Penn State turfgrass report](https://plantscience.psu.edu/research/centers/turf/research/annual-reports/2005/brosnan3.pdf/@@download/file/brosnan3.pdf), Tables 1 and 9; method: the Pennbounce apparatus). This gives p = 0.29 (`PLOUGH_DIRT`) and 0.57 (`PLOUGH_GRASS`).
  - **Why not a share of the ball's own speed.** Until 2026-12-27 the bounce kept 1 − p·|c_n| of the speed, fitted to the same two numbers. At the survey's 40 m/s the two forms are the same. A slow ball lost almost nothing: MLB balls chopped down before the plate go on over the infield grass at 5 to 6 m/s, and ours went at 8.
  - **Checks, not fitted.** *Angle:* at 0.61 rad (35°) the model returns 0.765 of its 0.44 rad pace, pooled, against a measured 0.443 ÷ 0.539 = 0.822 (Brosnan, McNitt and Schlossberg 2007, *J. Testing and Evaluation* 35(6), [Table 3](https://plantscience.psu.edu/research/centers/ssrc/documents/pennbounce.pdf/@@download/file/pennbounce.pdf)); the old form gave 0.813, so this check is worse. *Speed:* the same paper's Table 4 (one field, 6 shots a cell) gives pace at 40.2 m/s over pace at 31.0 m/s: turf 0.881, skinned infield 1.104, mean 0.99. The model has 0.99 on both (the old form 0.863 and 0.935).
  - **Uncertainties.** Only four and two major-league fields were surveyed, in one year. The one with synthetic turf (0.518) is left out. If the outbound light screens were set at 25°, the pace at 25° is read a little low.
- **When the ball digs in (2026-12-27, same note).** On turf and raked soil nothing is lost up to a downward speed of 4 m/s, the loss counts in full from 5 m/s, and it grows in a straight line between them (`SOFT_DIGS_AT` [E, fitted to the times of 24 ground balls to infielders and 20 to outfielders on MLB video]). The clay of the 26-ft circle about home plate is packed, and about 65% of ground balls strike there first: it takes p = 0.22 (`PLOUGH_CLAY` [E, fitted to nine balls chopped down before the plate]), from 10 m/s and in full from 20 m/s (`CLAY_DIGS_AT` [E, fitted to the 24]). **The survey stands.** Its balls came down at 13 to 23 m/s on the raked skin and on turf. It did not measure flat bounces, slow balls or the clay at home; there the clips decide.
- **Rolling mode:** if the post-bounce vertical speed is below `ROLL_VZ` 0.6 m/s [E], switch to rolling (after a slide, below). The ball is constrained to the surface and rolls without slipping, with deceleration μ_r·g (+ drag·v) along the velocity, plus the air's drag (below). Spin is locked to rolling (ω = n̂ × v / R, the no-slip condition). Roll and skid heights and vertical velocity follow the mound. Horizontal resistance still uses a level-ground approximation. The bounce uses the local surface normal, including on the slope. The six-foot front slope drops one inch per foot from the ten-inch table, with shoulders blended to the circular edge as in the viewer. Replays of pre-park league logs retain the old flat layout. *(Until 2026-12-09 this line said |c_n| < 0.25 m/s or an apex below 1 cm, and slope components; the code had neither.)*
- **Skid to roll (added 2026-12-09).** A ball switched to rolling that still slips at the contact point first slides: Coulomb friction μ·g of the surface it lands on (the bounce's μ, §9.1) slows it while the slip falls at (1 + 1/k)·μ·g, k = I/(m·r²) = 0.4, so it starts to roll at v − slip/(1 + 1/k) (a spinless ball at 5/7 of its speed; textbook rigid-body result). Before, the ball kept its full speed and its spin was set to rolling, which adds energy. Only the slip along the path is used (the sideways part, from sidespin, is dropped as before); a ball with more topspin than rolling needs starts rolling at once; the slide keeps the friction of the surface it starts on; a slide that would leave the field is skipped and the roll handles the wall. **Players do not foresee the slide of a batted or loose ball** (`believed_path`): the slip cannot be seen, so a fielder's own prediction rolls the ball on at the speed he sees, as before the slide was built, and his next looks correct it (agent-models §5.1; review measure: during a slide his 0.5-s-ahead prediction is 0.25 m ahead of the ball, inside his read's scatter). *Since 2026-12-25* a fielder who has a track of the ball does expect the slide, for as long as the spin he believes in gives (agent-models §5.1, *The slide before the roll*). **A thrown ball's hop is foreseen**, with the typical throw spin (`receiver_read`, `project_runner_throw`), and the throw-time tables, learned from the world's throws, include it. **In games** (Opus review 2026-12-09, P2-1; 100 games, 5,811 batted roll switches): 63% slide; forward slip median 0.1, 90th percentile 14.4, largest 37.3 m/s; slide time 90th percentile 0.87 s, largest 2.1 s; speed lost 90th percentile 4.1 m/s. Balls set loose (throws on the ground, balls off a glove): 70% slide, 90th percentile slip 10.7 m/s. Hard grounders that switch within 20 m of home slip most (90th percentile 19 m/s). **The bounce μ is now also the sliding friction, and it is unsourced** ([E], §9.1): the end speed does not depend on it, but the slide's length and time do (slip / (3.5·μ·g)); the effect of μ ×0.7 and ×1.3 on games is in [first-to-third note §14](calibration/2026-12-03-first-to-third-by-spray.md). **Known gaps:** sideways slip (16% of switches above 1 m/s, 7% above 3 m/s, largest 9.3 m/s) is dropped, so a slide that would bend a grounder by up to about 2.7 m/s sideways does not (dropped before this change too); no rolling resistance acts during the slide (μ_r was set at M4 for a ball with no slide, so whether it should add to μ·g is open; either way the error makes grounders early, the same direction as the open gap). Effect: a 100 mph straight-in grounder at −3° reaches 250 ft 0.09 s later; first to third on singles unchanged within noise ([first-to-third note §13](calibration/2026-12-03-first-to-third-by-spray.md)).
- **Air drag on a rolling or sliding ball (added 2026-12-10).** The air acts on a ball on the ground as in flight: until then the roll and the slide had none, so a grounder rolling at 28 m/s slowed at 0.28·g = 2.7 m/s² where the air alone takes another 4.4 m/s² (6.2 m/s² while it slides). A rolling ball slows at μ_r·g + drag·v + `roll_air`·v², `roll_air` = ρ·A·C_D / (2·m·(1 + k)), k = I/(m·r²) = 0.4: the drag acts through the center and the ground's friction must also slow the spin to keep the ball rolling, so the ball slows at F/(m + I/r²). A sliding ball slows at μ·g + `slide_air`·v² (the same without the 1 + k: friction is fixed while it slips) and its spin speeds up at μ·g/k as before, so the slip ends sooner and the ball rolls on at less than 5/7 of its speed. C_D = `ROLL_CD` 1.0 [E, the value measured for a sphere on a plane, below] since 2026-12-27; 0.7 from 2026-12-25, 0.45 before. In free air, the flight model's own law (C_D = 0.3008 + 0.0292 per 1,000 rpm, §4.2) with a rolling ball's spin (ω = v/r) gives 0.41 at 15 m/s and 0.52 at 28 m/s, 0.45 at 20 m/s; a smooth sphere below the drag crisis has 0.44–0.52 (Achenbach 1972; Kim, Choi, Park & Yoo 2014, *J. Fluid Mech.* 754 R2). **But a sphere that rolls on a plane has more drag than one in free air:** the only measurements (Carty 1957; Houdroge et al. 2023; Nanayakkara, Zhao, Terrington, Thompson & Hourigan 2024, *J. Fluid Mech.* 984 A13, §4) give C_D ≈ 1 for 10³ < Re < 10⁴, against about 0.4 for a free sphere at the same Re, from the plane's effect on the wake. A rolling baseball is at Re 0.7–1.7 × 10⁵, where there are no data (a drag crisis could lower it). So the honest range is 0.3–1.0 [E], and the one body of data points up, not down (Opus review 2026-12-10, P2-3). The 0.7 was midway between the two and fitted MLB's 2024 hits ([note](calibration/2026-12-25-ball-on-the-ground.md) §3), but with bounces that took too much from the ball. With the law above, 1.0 fits them. **Range and gaps:** the flight law's spin term is fitted to about 3,000 rpm and a rolling ball spins at 4,000–7,000 rpm; the ground's effect on the flow, the Magnus force of the rolling spin (down, onto the ground) and any speed-dependent loss in the grass blades are not modelled; C_D is held constant over the roll (closed form, `roll_at`). Fielders know the law (`roll_path`, the track's `roll_to`). Effect: a 100 mph straight-in grounder at −3° reaches 250 ft 0.54 s later (2.77 → 3.31 s, with C_D 0.45); first to third on singles unchanged within noise ([first-to-third note §15](calibration/2026-12-03-first-to-third-by-spray.md)).
- **Rest:** speed < 0.05 m/s means the ball is at rest.
- **Surface transitions** while rolling (dirt to grass) switch parameters at the region boundary (built 2026-12-04, `roll_from`: each edge found by sampling the path, then bisection).
- **Rolling drag** (built 2026-12-03, off). A rolling ball slows at μ_r·g + c·v, c = `DRAG_GRASS` on grass and 0 on dirt [E], now 0: a fit of c to MLB outfielders' video pickup times failed, because it slows soft grounders and hardly moves hard ones ([first-to-third note §7, §11](calibration/2026-12-03-first-to-third-by-spray.md)). Kept as a named parameter for a future source.

### 9.3 Bad hops: the one source of physics randomness
At each bounce, the surface normal is tilted by a random angle drawn from a 2D Gaussian with σ_n (by surface; it scales with field condition, which a park or weather parameter can widen). Drawn from the keyed RNG `(gameSeed, playIndex, bounceIndex, "surface")`. This is the **only** stochastic element of world physics, and it is a physical one: a surface imperfection.

### 9.4 Field objects

The body and glove rows describe the target geometry. The [single torso capsule](agent-models.md#37-body-and-hit-by-pitch-evasion) and [first-base reach model](agent-models.md#58-first-base) illustrate the current differences.

| Object | Geometry | Contact | Notes |
| :--- | :--- | :--- | :--- |
| Outfield wall segments | Vertical rectangles along a polyline with per-segment height; **top edge as a horizontal cylinder** (radius 5 cm [E]) | §8 against immovable; padding e_n 0.35 [E], μ 0.5 [E] (built 2026-12-08, `ground::wall_contact`; no public measure of MLB wall padding was found, so both stay unsourced; the top-edge cylinder is not built: the fence is its curve in plan, §9.5) | The top-edge cylinder produces "off the top of the wall" bounces. A segment's material (padding, brick, ivy, chain-link) sets its parameters per park, giving emergent park character |
| Foul poles | Vertical cylinders on the foul lines | Rules: contact = home run | Radius per park config |
| Bases | 18 in × 18 in boxes [S], 3 in high [E]; the plate and rubber are flush or near-flush | §8 | "Ball hits the bag" bounces emerge |
| Backstop, foul-territory walls, dugouts | Vertical walls along the playing-field boundary (§9.5) | A wall below its top: carom like the outfield wall (stands-wall padding e_n 0.35 [E]). Over its top, or into a dugout: out of play | Geometry and the reference park's values in §9.5 |
| Batter, catcher, umpire bodies | Capsules attached to the joints in the executed Rust pose | Report actual contact to the rules. Ball damping e_n 0.2 [E]. | Player intent can guide motion but cannot supply a contact. |
| Gloves | [Pocket and rim geometry](agent-models.md#54-capture) at the moving hand | A rim impact can deflect the ball with glove e_n ≈ 0.15 [E]. A clean miss applies no impulse. | Flies, grounders and throws |

### 9.5 The playing-field boundary (added 2026-11-14, A10)

The playing field is the region the ball and the players stay inside. Its boundary is the outfield fence (§9.4, `fence_at(θ)` through the line and center distances) plus, in foul territory, the **backstop** behind home and a **foul-territory wall** (the front of the stands) along each foul line. A ball that crosses the boundary above the wall top there, or crosses it at a dugout, has **left the playing field** (rules-spec §2 `BallTouched{OutOfPlay}`); below the top it caroms. Before this section the fence's line distance simply continued around into foul ground, so foul territory reached 330 ft from home in every direction and a foul pop could be chased 100 m from the plate.

A ball leaving the turf can land again before the first interior sample of a flight step. At exactly one ball radius above the surface, upward velocity establishes that the ball is clear immediately after launch. If the first sample is already back at or below ground contact, bisect that first interval for the return. This applies both to the live ball and to a fielder’s coarser projection. It keeps a low glove deflection from passing through the turf. Only a replay of a league log from before named parks retains the earlier sampling rule so the original game can be reconstructed.

**Geometry** (reference park; every value a park parameter). Coordinates along and off a foul line: for the first-base side (x ≥ 0), s = (x + y)/√2 is the distance along the line from the rear apex of home, c = (x − y)/√2 the distance off it into foul ground (c > 0 is foul). The third-base side mirrors it (x → −x). The playing field is the intersection of:

| Boundary piece | Inside when | Reference value | Status / source |
| :--- | :--- | :--- | :--- |
| Outfield fence | ρ ≤ fence_at(θ) (ρ = horizontal distance from home) | 330 / 400 / 330 ft, 8 ft high | existing (§9.4) |
| Backstop | y ≥ −B | **B = 60 ft** (18.29 m) | [S] OBR 2.01 recommends 60 ft or more from home to the backstop |
| Side wall (each side) | c ≤ C | **C = 50 ft** (15.24 m) | [E] OBR 2.01 recommends 60 ft from the base lines to the nearest fence or stand; most major-league parks have less (below) |
| Taper to the foul pole | c ≤ C·(s_pole − s)/(s_pole − s_T) | **s_T = 100 ft** (30.48 m) along the line; s_pole = the fence's line distance | [E] the stands close in to meet the fence at the pole, as in most parks |

All four are half-planes or (the fence) a star-shaped curve, so "inside" is the minimum of four signed distances being ≥ 0, and the wall a ball meets is the one whose signed distance is the smallest. **The walls bound foul territory only:** fair ground is bounded by the fence alone. With the reference values the taper's line runs outside the fence beyond the pole anyway, but a steeper taper would cut into fair ground there, so a point fair of the foul line is never outside the taper (its distance is the larger of the two). For a ball or a body the radius comes off the taper's distance first and the fair-ground rule applies after: a ball or body whose centre is on fair ground never touches a foul-territory wall (fixed 2026-11-14 after the Gemini play-area review P1-1: in the other order the taper reached 3.7 cm into fair ground for a ball and 0.3 m for a fielder). *(Added 2026-11-14 after an experiment with the walls moved out of reach cut fair ground and raised HR/PA to 7%.)*

With these values the backstop runs between x = ±3.26 m (the side walls meet it there, at 45°), and the foul territory inside the walls, behind home included, is **≈ 23,900 sq ft** (2,220 m²). That matches the major-league average of about 23,300 sq ft [S: Beyond the Box Score, 2019, "Marco Estrada and the Oakland Athletics' foul pop-ups"; the Oakland Coliseum, the largest, about 40,700]. OBR's 60 ft side clearance with the same taper would give about 31,800 sq ft, an Oakland-sized park, so the reference park uses 50 ft. **Geometry test (from this table, not the code):** the shoelace area of the polygon (pole, home, pole, taper start, backstop corner, backstop corner, taper start) is 23,885 sq ft ± 1.

**Heights and openings** [E], by where the wall is:

| Part | Height | Why |
| :--- | :--- | :--- |
| Backstop screen: the backstop and the side walls behind home (s < 0 on either side) | **9.0 m** (≈ 30 ft) | A backstop is a low wall under a tall net that the ball rebounds from; a pop-up that clears the net is in the seats |
| Dugouts: the side wall for **s from 20 ft to 80 ft** (6.10–24.38 m) | **0** (an opening), under a roof **4 ft** up [E] | The dugout is sunk below field level; any ball that reaches its front, rolling or in the air, has left the field. Under the roof it goes into the dugout (down to its floor); over the roof it goes into the seats on the roof (down to the roof's height). Both are out of play; only where it comes down differs (roof added 2026-11-14, Gemini play-area review P2-1). Placement, length and roof height are unsourced placeholders |
| Foul-territory wall elsewhere | **4 ft** (1.22 m) | The front wall of the stands along the lines; a fielder can reach over it for a catch (rules-spec §5.3: his feet must be in the field) |

Protective netting above the side walls is not modeled (deferred): a ball that would strike it goes into the seats here.

**Beyond the outfield fence** nothing is modeled, and a ball is dead as it clears (rules-spec §5.8). For the picture only, a recorded play flies a ball that left over the fence on from there with the same flight model until its center is down to R above the field's level (`beyond_the_fence`; 0.1–1.4 s and 2–22 m further in 206 home runs, median 0.4 s). Checked against the swing's projected distance, which is the same ball flown from contact with no park (within 5 cm; `bb_game/tests/home_run_trot.rs`). The timeline carries it for a home run only (data-formats, `BallDead`).

**Contact.** A ball meets a backstop, side or taper wall when its **center** comes within the ball radius R of the wall plane (the outfield fence skeleton still uses the center on its curve; that 3.7 cm is left as is so the outfield stays unchanged). Below the top (center height < wall height + R), the wall is §8's immovable body with the normal of the plane, solved as for the outfield wall (§9.4): restitution e_n = 0.35 [E] (the stands wall, the same padding value as the outfield wall) and friction μ = 0.5 [E] act on the ball's velocity and spin. At or above the top, or at a dugout, the ball has left the field. A ball **rolling** into a wall meets it at its own rolling law's speed, rolling without slipping, and caroms by the same solver: the padding sends part of it back, its forward roll lifts it up the wall a little, and along the wall it keeps most of its speed (built 2026-12-08, [wall-balls note](calibration/2026-12-08-wall-balls.md); *until then* the wall was frictionless with spin halved, and a rolling ball stopped dead at the wall, its roll given an even extra slowing that brought it to rest there, so it crawled the whole way and met the wall about 0.8 s late). A ball that meets a wall again within `WALL_HOLD_S` = 0.05 s [E] of its last carom is held there: its level velocity and spin are set to zero and it drops to the ground at the wall (*since 2026-12-09*, Opus wall-balls review P2-1: along the curved fence the solver handled sustained contact as up to 40 caroms 3 ms apart and the path ended still moving). The hard caroms of rolling balls (25% of rolling balls reach the wall at 17 m/s or more) depend on the missing warning track (§9.1, placeholder) and on how fast balls roll on the grass (§9.2); a ball rolling at 20-35 m/s into the left-field taper can climb it and go over (stress probe only, none in games). Rolling into a dugout it leaves the field.

**The field is convex** (half-planes, the fence's curve, and the taper joined to fair ground at the pole, which is on the fence), so a ball rolling in a straight line that starts and stops inside never leaves it: the roll is checked where it would stop (tested). **A ball that starts outside** the field (knocked off a glove reaching over a wall) is out of play at once. A ball out in flight is fair or foul by whether any part of it is over fair territory where it left (rules-spec §5.2).

**Throws** fly inside the same boundary: a thrown ball that reaches a wall in the air caroms or leaves the field by the same rules, and one that reaches the ground continues with the bounce model (§9.2) inside the boundary.

**Players** stay inside it: a fielder's body center stays at least its radius (0.3 m, the body radius used for dives) inside every wall. A fielder who runs at a wall stops at it, losing the velocity component into it; one at the wall can still reach above its top for a catch (the wall leap height applies within 3 m of any wall, as at the outfield fence). **Reach over a wall:** the glove gets at most `REACH` − body radius = 1.0 − 0.3 = **0.7 m** past a wall's plane (his body stops 0.3 m inside it), standing, stretching or diving, for plans and captures alike (agent-models §5.3, `OVER_WALL_REACH_M`). **Speed at a wall:** a fielder's speed toward the nearest wall is capped at √(v_c² + 2·a·d), d his body's clearance, a = 4.75 m/s² (the measured maximal deceleration of team-sport athletes, 4.2–5.0 m/s²; Harper et al. 2020 [S]) and v_c = 2.0 m/s [E, unsourced: no public measurement of speed at wall contact; owner's choice, 2026-11-15].

---

## 10. Plate Crossing and Strike Zone

Per D11, using the ABS-style 2D zone:
- **Judgment plane:** y = y_mid = **0.2159 m**, the midpoint of the plate's 17-in depth (front edge at y = 0.4318 m) [S: the ABS zone is judged at plate midpoint].
- **Horizontal extent:** |x| ≤ 0.2159 m (17-in plate width) [S].
- **Vertical extent:** z_bot = 0.27·H, z_top = 0.535·H, where H is the batter's standing height [S: 2026 ABS uses 27% and 53.5% of height, measured without shoes].
- **Strike** if the ball's cross-section circle (radius R), centered where the ball center crosses y_mid, **overlaps the rectangle**. That is a circle-rectangle overlap test: rounded corners. [Choice. Treat "any part of the ball" as the rule; verify the exact ABS edge rule if it matters.]
- The crossing time comes from §5.3 event detection.
- A pitch that bounces before the plane is judged by the same geometry using the post-bounce trajectory. Rules decide whether a bounced pitch can be a strike (it cannot in standard rules).

---

## 11. Field Geometry (fixed elements)

All values [S] from the Official Baseball Rules unless marked. Exact base coordinates live in the field config file, derived from these:

| Element | Value |
| :--- | :--- |
| Home plate | 17 in wide front edge; 8.5 in sides; two 12-in edges meeting at the rear apex (origin) |
| Foul lines | From origin along ±45° from +Y |
| Base paths | 90 ft (27.432 m) from the rear apex of home to the outer corner of 1B/3B along the foul lines; 2B center 127 ft 3⅜ in from the apex |
| Bases | 18 in square (since 2023) |
| Pitching rubber | 24 × 6 in; front edge 60 ft 6 in (18.440 m) from the rear apex |
| Mound | 18 ft diameter; center 59 ft from the rear apex; rubber 10 in above home-plate level; slope 1 in per ft over 6 ft, starting 6 in in front of the rubber; flat table around the rubber |
| Batter's boxes | 4 × 6 ft, 6 in from the plate edge |
| Fences, foul territory, wall heights, park elevation | Per-park parameters (PLAN §11) |

---

## 12. Derived Telemetry (definitions)

Every metric is computed from the event log and timeline (PLAN §4.3). Definitions are fixed here so stats stay comparable across versions.

| Metric | Definition |
| :--- | :--- |
| Release speed | |v| at release |
| Plate speed | |v| at the plate-plane crossing |
| Spin rate, spin efficiency | |ω|; |ω⊥| / |ω| at release |
| Spin axis | Direction of the Magnus force from ω⊥ at release, as a clock-face tilt **from the pitcher's perspective** (12:00 = pure backspin) and as Savant's 0–360° `spin_axis`. Exact formulas and checks: [data-formats.md §9](data-formats.md) |
| **Movement (internal definition)** | Displacement at the plate plane between the actual trajectory and a **no-Magnus twin** (same release state, drag and gravity only), over the **full flight**. Components: induced vertical break (z) and horizontal break (x). **Not identical** to Savant's pfx metrics, which use a 40-ft window. `movement_40ft` in `sim/crates/bb_physics/src/pitch.rs` computes the 40-ft variant |
| Exit velocity | |v′| immediately after the bat impulse |
| Launch angle | Elevation of v′ above horizontal |
| Spray angle | Azimuth of v′ in the XY-plane from +Y; positive toward +X (first-base side) |
| Contact offset | Signed distance from the ball center to the bat axis at t*, decomposed into vertical-ish (in the plane of â and z) and along-axis (u* − u_ss) |
| Bat speed | Speed of the bat point at u_ss at t* (or at closest approach if missed). Matches Statcast's "sweet spot 6 in from the head" definition |
| Attack angle | Elevation of the sweet-spot velocity at t* |
| Projected distance | Horizontal distance from the origin to where the ball would reach z = 0 with no obstruction |
| Hang time | Contact → first ground or obstruction contact, or catch |
| Apex | Maximum z of the flight |

---

## 13. Randomness Inventory (physics-side)

| Source | Lives in | Notes |
| :--- | :--- | :--- |
| Bounce-normal perturbation | World physics (§9.3) | The only one |
| Pitch release error, swing execution error, glove placement error, throw error | Agents, applied to motor commands **before** the world acts | Specified in `agent-models.md` |
| Perceptual noise | Agents | Same |

Any new randomness in world physics requires a PLAN.md decision-log entry.

---

## 14. Validation (Tier A)

### 14.1 Oracle strategy
An **independent Python reference implementation** (`analysis/oracle/`, written in M1) implements §2–§5 and §8 directly from this document. Rust golden tests compare against oracle-generated tables over a grid of inputs. The oracle in turn is checked against published cases (below). Nathan's actual Trajectory Calculator spreadsheet should be obtained and used to cross-validate the `pybbda`-sourced coefficients.

### 14.2 Golden and analytic tests

| ID | Test | Expected | Source |
| :--- | :--- | :--- | :--- |
| A1 | Batted ball: 100 mph, 30°, 2500 rpm pure backspin, z₀ = 3 ft, calculator default atmosphere, no spin decay | Carry **406 ft ± 3**, flight **5.6 s ± 0.1** | [S] Nathan spin-decay paper. Cross-check: 407.7 ft / 5.62 s, apex 97 ft, with y₀ = 2 ft |
| A2 | Same with τ₁₀₀ = 20 s | Within 1 ft of A1 | [S] same paper (cross-check: +0.1 ft) |
| A3 | Step-size convergence for A1, Δt = 10 ms vs 1 ms | Δcarry < 0.01 ft | [D] cross-check: 0.0001 ft |
| A4 | Vacuum (ρ = 0) | Matches analytic projectile motion to 1e-9 relative | Analytic |
| A5 | Spin sign table §1.3 | Magnus directions as listed | Analytic |
| A6 | Mirror symmetry: sidespin ±, x₀ ± | Mirrored trajectories | Analytic |
| A7 | Head-on bat impact, no spin | Outgoing speed = q·v_pitch + (1+q)·v_bat with q = (e−r)/(1+r) to 1e-9 | Analytic (§8.1) |
| A8 | Default bat and **default parameters** at u_ss, game speeds (85 mph plate speed, 75 mph bat, head-on) | q within the sourced 0.21–0.23, and 0.215 ± 0.002 at |c_n| = v_ref; EV 107.5–111 mph. Lab cross-check: e_n at 29 in for a 110 mph ball on a bat at rest within 0.02 of the measured 0.489 | [S] arXiv:1009.2549 Table I and §8.2's sources (2026-11-15; was q = 0.20 ± 0.01, EV 105–109) |
| A9 | Gripping oblique impact on a stationary ball | Spin and tangential speed match the KNS formulas (§8.1) | [S] KNS 2017 |
| A10 | Spin vs undercut sweep | Backspin rises with undercut, topspin with overcut; magnitudes within published ranges | [S] Nathan et al. batted-ball spin work (pull exact values in M2) |
| A10a | Tee: level default bat, 77 mph at b = 6.8 in past the center of mass, ball at rest, offset ψ 5–30° | Spin about the bat's axis equals KNS Eq. (8) with e_t_lab at the across-barrel relative speed (ψ 10–30°, normal speed below v_t_lab); fitted total spin per degree of launch θ 179 ± 18 rpm/° | [S] KNS 2017 Eq. (8), Fig. 3 |
| A10b | Game: average RHP four-seamer at the middle, on time, met under the ball to launch 25–30°, exit speed 90+ | Backspin 2,300 ± 600 rpm | [S, derived] Nathan 2020 Fig. 4 |
| A10c | Same contacts swept over timing ±15 ms and 1.5–4.5 cm under | Sidespin −65 ± 30 rpm per degree of adjusted spray (+ = opposite field) | [S, derived] Nathan 2020 Fig. 2 |
| A10d | Same sweep | Sidespin zero at −10 ± 5° of adjusted spray | [S] Nathan 2020 Fig. 2. **Report only** (the direction gap described in §8.2.1) |
| A14 | e_t(|c_n|) law | Oracle values at low speed, mid-ramp and game speed; collisions resolved with the law's e_t match the oracle, both as bodies and through the production contact resolution from §7 contact states (a sloped, rotating bat on the barrel and on the taper among them, e_n held at the fixture value); a wrong ramp (34–60 m/s) applied at contact fails | §8.2.1 |
| A11 | Energy guard | No collision increases total kinetic energy | Physical |
| A12 | Bat mass properties of default profile | Match §6.2 values; inside validation bands | [D] |
| A13 | Ball at rest on flat ground; rolling deceleration | Exactly μ_r·g; stops at the predicted distance | Analytic |

### 14.3 Plausibility bands (not goldens; flag if outside)
Cross-check values with this spec's model, 54 ft release distance, full-flight movement:

| Pitch | Flight time | Plate speed | Full-flight induced vertical movement |
| :--- | :--- | :--- | :--- |
| Four-seam 95 mph, 2300 rpm pure backspin | 0.397 s | 86.0 mph | +19.9 in |
| Same, 90% spin efficiency | 0.397 s | 86.0 mph | +18.8 in |
| Curveball 80 mph, 2600 rpm pure topspin | 0.475 s | 73.2 mph | −23.5 in |
| Changeup 85 mph, 1700 rpm backspin | 0.443 s | 77.5 mph | +17.9 in |

These use the internal full-flight definition (§12) and idealized pure spin axes. Real pitches have tilted axes and lower efficiency, so Savant-style numbers will be smaller. M1 compares Savant-definition outputs against public league-average ranges as a sanity check. Large disagreement means a model or definition error.

Additional batted-ball cross-check points (same model, calculator atmosphere):

| Exit velocity / launch angle / backspin | Carry | Hang time | Apex |
| :--- | :--- | :--- | :--- |
| 100 mph / 28° / 2200 rpm | 410 ft | 5.37 s | 88 ft |
| 105 mph / 28° / 2400 rpm | 433 ft | 5.67 s | 97 ft |
| 95 mph / 15° / 1500 rpm | 319 ft | 3.27 s | 31 ft |
| 90 mph / 45° / 3500 rpm | 308 ft | 6.13 s | 129 ft |

---

## 15. Parameter Summary (all configurable)

| Group | Parameters | Lives in |
| :--- | :--- | :--- |
| Ball | m, R, α | `physics.toml` |
| Air | Game density and park-relative wind (§3) | Park config |
| Aero | cd0, cdspin, cl0, cl1, cl2, τ₁₀₀ | `physics.toml` |
| Integration | Δt per phase, event tolerance | `physics.toml` |
| Bat | Profile table, ρ_w, cup option; per-player bat selection | Equipment config |
| Bat-ball | f(u) profile, u_ss, e_ref, v_ref, s_e, e_t_lab, v_t_lab, e_t_game, v_t_game, μ, second-contact limit | `physics.toml` |
| Surfaces | e_ref, k_s, μ, e_t, μ_r, σ_n per surface | Park config (with defaults) |
| Field objects | Wall segments (height, material), poles, bases, backstop | Park config |
| Zone | 0.27 / 0.535 height fractions, plane depth | League rules config |

---

## 16. References

- D. Kagan and A. M. Nathan, "Statcast and the Baseball Trajectory Calculator," *The Physics Teacher* 55, 134 (2017). Coordinate frame and calculator usage. https://physics.csuchico.edu/baseball/Pubs/Statcast.pdf
- A. M. Nathan, "The Spin Decay of a Baseball." Spin-decay model, τ ≈ 20–25 s at 100 mph, golden case A1. https://baseball.physics.illinois.edu/spindown-rev1.pdf
- A. M. Nathan, Trajectory Calculator. https://baseball.physics.illinois.edu/trajectory-calculator-new3D.html
- `pybbda` trajectory module, a third-party port of the calculator. Coefficient defaults and air-density formula. https://pybbda.readthedocs.io/en/latest/modules/analysis/trajectories.html
- J. Kensrud, A. M. Nathan, L. Smith, "Oblique Collisions of Baseballs and Softballs with a Bat," *Am. J. Phys.* (2017). e_x, μ, gripping relations. https://arxiv.org/abs/1610.03464
- R. Cross and A. M. Nathan, "Scattering of a Baseball by a Bat," *Am. J. Phys.* 74, 896 (2006). https://arxiv.org/abs/physics/0605040
- A. M. Nathan, "Why Does a Fly Ball Carry Better to Centerfield?" (preprint, 2020). Statcast backspin by launch angle (Fig. 4), sidespin against spray (Fig. 2), his 3D collision model (Fig. 5). https://baseball.physics.illinois.edu/carry-v2.pdf
- A. M. Nathan, "The effect of spin on the flight of a baseball," *Am. J. Phys.* 76, 119 (2008).
- A. M. Nathan, Physics of Baseball site (bat COR, collision efficiency q, aerodynamics). https://baseball.physics.illinois.edu/
- MLB, 2026 ABS challenge-system zone definition (27% / 53.5% of height, measured at plate midpoint). https://www.mlb.com/amp/news/ball-strike-challenge-system-2026.html
- Official Baseball Rules (field, ball, and bat specifications).
