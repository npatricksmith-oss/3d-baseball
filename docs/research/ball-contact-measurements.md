# What the measurements support

December 22, 2026 · [Physics specification](../physics-spec.md) §§2, 8.2, 9 · [#343](https://github.com/npatricksmith-oss/3d-baseball/issues/343)

A ground ball loses speed at impact, while skidding and while rolling.
A timing gate across all three phases cannot tell us how much speed it
lost in any one of them. Keep the measured bounce targets and treat the
rolling coefficients as estimates.

## Ball inertia

In [Brody’s pendulum experiment, page 2](https://physlab.org/wp-content/uploads/2016/03/Moment2.pdf#page=2),
one collegiate baseball gave I/(mR²) = 0.378. The article is about tennis
balls but explicitly identifies the baseball sample. The value is 5.5%
below the uniform sphere used in the game. [Nathan’s flight model](https://baseball.physics.illinois.edu/spindown.pdf#page=1)
also uses 0.4. That convention keeps the current spin and skid checks
comparable. For a ball starting without spin the ideal speed fraction
after sliding is 1/(1 + α), or 0.726 at 0.378 versus 0.714 at 0.4.
One ball supplies a sensitivity check. A change to the default would need
measurements on multiple current game balls.

## Wood bat contact location and speed

[Nathan and colleagues, methods and table 2](https://baseball.physics.illinois.edu/ComparativeBatStudy.pdf)
report two distinct tests. In the cage the wood group averaged 0.452
(standard error 0.005) for normal restitution and 0.193 (0.004) for
collision efficiency over the accepted impacts 8.9–19.1 cm from the tip.
Pitch speed was 20–29 m/s. Closing speed also includes the moving bat.
The stationary bat test at about 60.8 m/s covered only 10–15 cm from the
wood bat’s tip before breakage. To compare a station with the simulation,
subtract that distance from bat length. For a 34-inch bat the laboratory
window spans 0.714–0.764 m from the knob.

The model peaks at 0.460 at 70 m/s and 15 cm from the tip. Using its
estimated speed slope of 0.001 per m/s gives about 0.469 at 60.8 m/s
at that station. Averaging the cage impacts mixes speeds and locations.
Do not use the cage average as a second point in a speed fit. The
quadratic fall toward the handle and tip and the numerical speed slope
remain estimates. The aluminum scans cannot fill those gaps for wood.

## Dirt and turf

The [Penn State field survey, tables 1 and 9](https://plantscience.psu.edu/research/centers/turf/research/annual-reports/2005/brosnan3.pdf/%40%40download/file/brosnan3.pdf)
measured the ratio of outgoing to incoming **speed** at 90 mph and 25°.
The game’s first-bounce checks use the survey’s major-league fields: 0.539
for skinned infields and 0.430 for grass. Until December 25 they used the
mean of every field, 0.562 and 0.479 ([note](../calibration/2026-12-25-ball-on-the-ground.md)). The incoming normal speed is only about 17.0 m/s. Using the
full speed ratio as the normal restitution would count tangential loss
twice. The [apparatus study, table 3](https://plantscience.psu.edu/research/centers/ssrc/documents/brosnan-2005.pdf/%40%40download/file/brosnan-2005.pdf#page=5)
also tested 70 and 90 mph. The two means share a significance group.
See the [speed comparison](../calibration/2026-12-07-dirt-pace-speed.md)
for the limits on extrapolation.

| Surface | Fitted loss per m/s of normal speed | Rolling resistance | Deceleration without air |
| --- | ---: | ---: | ---: |
| Natural grass | 0.0218 | 0.10 | 0.98 m/s² |
| Skinned dirt | 0.0114 | 0.22 | 2.16 m/s² |

The [K-State timing comparison](../calibration/2026-12-03-first-to-third-by-spray.md#4-an-independent-check-on-the-grass-k-states-ground-ball-trial)
covers 30.5 m of travel on fescue, including launch and hops. The original
comparison predates the current grass resistance. The [December grounder study](../calibration/2026-12-14-ground-ball-hits.md)
provides game context. I found no direct, comparable game-speed roll-only
measurement for both surfaces. To estimate either coefficient from tracked
positions, isolate a level interval after slip ends and before a surface
change. Fit speed loss against distance after subtracting air drag.
Without drag the estimate is (v₀² − v₁²)/(2gΔs). Report the mowing height,
moisture, surface and speed interval with each fit. The warning track
still needs its own measurements.
