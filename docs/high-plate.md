# High Behind Plate three-panel view

In **Camera**, choose **High Behind Plate** (`high-plate` in saved links and play reports).
**Broadcast** remains the default camera at launch.

## Layout and camera design

**High Behind Plate** arranges the canvas into three synchronized panels separated by
thin `3 px` dark dividers, borrowing the classic tabletop three-panel spatial layout
while using 3D Baseball's own player models, field geometry, typography (`Score Box`),
color palette, and HUD components (`threejs/high-plate.js`):

- **Center panel (primary gameplay view):** A taller, narrower view from high behind
  home plate looking straight out along the home-plate → mound → second-base axis.
  Home plate and both batter's boxes fill the lower foreground, the catcher's helmet
  sits near the bottom edge, the batter (left- or right-handed) is visible full-body
  beside the plate, the pitcher is centered at middle distance, and second base appears
  behind him.
- **Left panel (third-base line):** A coordinated field-context view looking down the
  third-base foul line toward the third-base bag, third baseman, and any runner at
  third. On desktop (`> 960 px` wide and `> 540 px` tall), the existing `#scoreboard`
  score/count block fits cleanly in the upper left and a compact original **Batter**
  card sits in the lower left, leaving the middle band open for the bag and foul line.
- **Right panel (first-base line):** A symmetric field-context view looking down the
  first-base foul line toward the first-base bag, first baseman, and any runner at
  first. On desktop, a compact original **Pitcher** card (name, pitch count, and
  non-spoiler velocity/pitch-type readout) sits in the lower right while leaving the
  upper right clear for **Tracking** (`S`), **Ratings** (`R`), or **Manager** (`T`).

All three panels render on the same WebGL canvas from the same posed players, ball
position, clock, sky dome, and shared infield shadow map, so pausing, scrubbing,
1/16× spin review, and forward/backward seeks stay synchronized.

## Camera coordinates, direction, and FOV

All coordinates are in simulation metres (`+X` right field, `+Y` center field, `+Z` up):

| Panel / phase | Position `(x, y, z)` | Direction / target | Vertical FOV | Clearance |
| --- | --- | --- | --- | --- |
| **Center (pitch)** | `(0, max(-6.8, backY + 1.8), 6.2)` | Straight `+Y`, pitched `-23.0°` downward (bottom ray anchored as narrow windows widen FOV) | `44°` base (`36°–56°` adaptive to keep `±2.35 m` across home plate) | `≥ 4.8 m` in front of closest league backstop (`-14.02 m` at Charles Bend Park); well above plate umpire |
| **Center (batted ball / steal)** | `(0, max(-6.8, backY + 1.8), 6.2 → 11.8)` | Smooth deterministic pan/tilt (`planHighPlate`) following ball, calling fielder, throws, and runners | `22°–56°` adaptive to center panel aspect | Rises vertically inside foul territory; never backs through walls, seats, or netting |
| **Left (3rd-base line)** | `(0, max(-6.8, backY + 1.8), 7.4)` | Aimed down 3B line toward `(-d, d, 0.85)`, gently shifting toward an active runner near 3B without tipping steals | `16°–48°` adaptive to panel aspect and lead | Same behind-home perch as center; coherent perspective and foul-line continuation |
| **Right (1st-base line)** | `(0, max(-6.8, backY + 1.8), 7.4)` | Aimed down 1B line toward `(+d, d, 0.85)`, gently shifting toward an active runner near 1B without tipping steals | `16°–48°` adaptive to panel aspect and lead | Same behind-home perch as center; coherent perspective and foul-line continuation |

### Comparison against existing behind-plate and broadcast pitch views

| View | Camera position | Vertical FOV | Layout | Notes |
| --- | --- | --- | --- | --- |
| **Broadcast** (default) | `(-5.26, 130, 11.66)` CF tower | `2.09°` | Full canvas + optional runner inset | TV pitcher-vs-batter duel; cuts to High Home and base cams on play |
| **Action cam** | `(-0.3 × side, max(-12, backY + 1.6), 4.0)` | `24°–62°` | Full canvas | Lower behind-catcher lens fitting 1B–3B across one wide frame; glides out after contact |
| **High Behind Plate** | `(0, max(-6.8, backY + 1.8), 6.2)` center / `7.4` wings | `44°` center / `16°–48°` wings | 3 panels (`3B \| Plate \| 1B`) with `3 px` dividers | Elevated tabletop plate-to-2B view with live corner-base wings and side-panel score/stat cards |

## Responsive screen adaptations

| Viewport class | Example size | Panel arrangement | Score & stat overlays |
| --- | --- | --- | --- |
| **Desktop / wide landscape** (`> 960 × > 540`) | `1280×720`, `1440×860`, `1920×1080` | Three vertical columns (`~27% \| ~46% \| ~27%`, center capped on ultrawide to stay tall) | Score/count top-left inside 3B panel; Batter card bottom-left; Pitcher card bottom-right; Tracking/Ratings scroll above Pitcher card; Manager drawer hides Pitcher card while open |
| **Phone / compact landscape** (`≥ 560` wide, `≤ 540` tall or `≤ 960` wide) | `844×390`, `768×640` | Three vertical columns (`~25% \| ~50% \| ~25%`) | Compact `#scoreboard` bar above canvas (`mobile.css`); side cards hidden so all three 3D panels stay unobstructed |
| **Phone / tablet portrait** (`< 560` wide or `w < 0.95 h`) | `390×844`, `320×568`, `768×1024` | Tall full-width behind-plate view on top (`~68%` height); 3B (left) and 1B (right) side-by-side below (`~32%` height) | Compact `#scoreboard` bar above canvas (`mobile.css`); zero clipped controls down to `320 px` |
| **Tiny window fallback** (`< 220` wide or `< 180` tall) | `180×140` | Single full-canvas behind-plate view | Standard compact HUD |

## Compatibility with existing controls and views

- **Fielder (`C`)** and **Close play again (`A`)** temporarily take over the full canvas and return to **High Behind Plate** when dismissed.
- **Tracking (`S`)** draws pitch, swing, hit, and fielder-route lines in the 3D scene and docks its telemetry panel inside the upper-right panel on desktop (or below/beside the field on mobile).
- **Strike zone (`Z`)** remains Broadcast-pitch-only. Pitch ball trails stay off during delivery (matching Broadcast and Action cam) and turn on after bat contact and on throws.

## Checking a change

Run `node --test high-plate.test.js camera.test.js` from `threejs/`. The test suite
checks layout geometry across desktop, landscape, portrait (`320 px` included), and tiny
viewports; verifies catcher, home plate, full-body LHB/RHB batter, pitcher, second base,
and corner-bag visibility across tight and deep backstop parks; checks post-contact
seek determinism and continuity; and checks sky-pass rendering and compact stat card
updates.
