# Park visuals: field and stadium

**Status:** plan agreed with the owner 2026-11-15 (twelve questions, answers in §1). **Step 1 (park export and field surface) is built** (§6), **step 2 (light and materials)** (§7), **step 3 (walls and field furniture)** (§8), **step 4 (the seating bowl)** (§9), **step 5 (scoreboard, signs, backdrop)** (§10) and **step 6 (the crowd)** (§11): the plan is complete. This is the first part of the graphics stage; the players ([player-visuals.md](player-visuals.md)) and the game graphics ([hud.md](hud.md)) have their own plans.

**Why now:** Codex's weekly limit is nearly used, so the physics and behaviour work, which needs outside reviews, pauses. The owner moved the looks forward from the polish milestone (PLAN D13, revised the same day). This stage runs without Codex reviews.

## 1. Decisions (owner, 2026-11-15)

| # | Question | Ruling |
|---|---|---|
| Q1 | Look | **Clean stylized.** Crisp shapes, good lighting, simple readable materials; a tidy architectural model of a ballpark. Not broadcast realism, not toy-like. |
| Q2 | How the art is made | **All in code.** Meshes generated in C++; textures and materials built at startup or by a script. No binary assets committed, no Git LFS. |
| Q3 | Where the shape comes from | **The sim describes the park.** One park description from the sim; the client builds every visual from it. The reference park and 30 club parks (see “30 parks” below). |
| Q4 | Size | **Small park, one deck.** Minor-league size: one seating deck, a pressbox behind home, berm or bleachers in the outfield, light towers, a scoreboard, trees and sky beyond. |
| Q5 | Time of day | **Three.js Day and Night.** One sun and diffuse sky by day. Six illuminated banks at night, with two casting shadows. Cloud drift follows replay time. |
| Q6 | Crowd | **Simple seated figures.** Thousands of instanced low-detail figures in varied colours, no animation yet. |
| Q7 | Playing surface | **Full groundskeeping.** One generated field mesh: true mound height, mown stripes, infield dirt with cut-outs, warning track, chalk lines and boxes, on-deck circles, raised bases and rubber. No 3D grass blades. |
| Q8 | Identity | **Fictional park, live board.** Distance markers, invented sponsor signs, a batter's eye, an outfield scoreboard showing the real line score from the sim, a backdrop of trees and hills. No real brands or team names. |
| Q9 | Sim changes | **One read-only export allowed.** A `bb_ffi` call returning the park from `bb_physics::ground::Field`, tested against what the physics uses, digests unchanged, one line in the metrics ledger under "No effect on games". No Codex review. Nothing else in the sim changes in this stage. |
| Q10 | Order | **Field, light, walls, stands** (§3). |
| Q11 | Who builds | **The lead, step by step,** in short sessions. No workers. |
| Q12 | Sign-off | **Show each step.** Before/after screenshots from the fixed camera spots (§4) after each merge. The owner comments when he likes; changes fold into the next step. Work does not wait. |

## 2. Approach

- **Park geometry.** `bb_game_park` exports the boundary, wall heights, openings, poles, bases, rubber and dirt radius. `ABbPark::Build` uses it for the field and stands. The drawn mound and detailed surface layout are still client geometry (Q13 and Q14 in §6).
- **Generated meshes.** `ABbPark::BuildSurface` triangulates the drawing's ground. Seats and crowd figures use instanced meshes.

- **Materials.** The engine's shape material takes only a flat colour. Stripes, chalk, signs and per-instance crowd colours need a few base materials (vertex colour, a texture parameter, per-instance colour). **Settled in step 1:** the base materials are put together in C++ at start-up (a `UMaterial` with its expressions, compiled by the editor build the client runs in), and nothing is saved. No engine material offers a lit texture parameter, and a script that writes assets would add a build step for no gain. The cost: this needs the editor's material compiler, so a packaged build will need the same code run once at cook time to save the materials. Until then a build without it falls back to flat grass. The repository stays text-only. Textures (stripes, chalk, numbers, signs) are drawn in code at startup.
- **Budget.** 14 GiB RAM, a Radeon RX 6650-class GPU. No starter content, no photo-scanned assets. The check after every step includes frame time and memory in the headless run.

## 3. Steps

The six built steps are field and park export (§6), lighting (§7), walls and field furniture (§8), seating (§9), scoreboard and backdrop (§10), and crowd (§11). Presentation follow-ups are in [GitHub Issues](https://github.com/npatricksmith-oss/3d-baseball/issues).

## 4. Checking the look

- `client/run.sh 7 -RenderOffscreen -BbShots=6` already saves PNGs to the generated Shots folder. `-BbParkShots` uses fixed **park camera spots** that do not depend on the play: behind home (broadcast), centre field looking in, high first-base side, upper stands behind third, a low mound close-up, an overhead plan view, and a scoreboard close-up. The same spots are used before and after every step.
- The overhead view is also the correctness check: the drawn fence, lines and bases must sit on the sim's coordinates.
- The ball must stay easy to see against the grass, the dirt, the wall and the crowd from the broadcast camera. A step that makes it harder to follow is not done.

## 5. Records

- PLAN D13 is revised by the owner's ruling of 2026-11-15.
- Sim rule for this stage: only the read-only park export (Q9). Its ledger line goes under "No effect on games".
- No Codex reviews in this stage (owner). The rest of the workflow holds: small commits, the task list updated at the end of each session, a `/clear` point after each merged step.

## 6. Step 1 as built (2026-11-15)

**Sim.** `bb_game_park(game, &BbPark)` in `bb_ffi` (`sim/crates/bb_ffi/include/bb_ffi.h`): the boundary of the playing field as a closed loop of 75 straight pieces, each with its kind (fence, backstop, side wall, stands closing to a pole, dugout opening) and the height of its top; the foul poles, the three bases, the rubber, the dirt radius, and the four heights. It is filled from the game's own `Field` (`Game::field()`, a new read-only accessor). The test `the_exported_park_is_the_one_the_physics_uses` asks the physics about every piece: both ends lie on the boundary, a step to the field side is inside by that step and a step the other way is outside, the nearest wall there is the kind and height exported, the fence's chords stay within 3 cm of the curve, the loop turns once clockwise, and reading the park leaves the game's log unchanged. No game logic changed.

**Client.** `client/Source/BaseballClient/BbPark.cpp` holds everything that stands still; `BbDirector` keeps the play. Walls, poles, dugouts and stands are built from the exported pieces.

- **Ground.** One generated mesh (`UProceduralMeshComponent`): the infield in 0.25 m cells, the rest in 2 m cells. Its colours are two pictures painted in code at start-up (4096² each, with their smaller copies): the whole park at 3.7 cm a texel and the infield at 1.4 cm. Painting and meshing take about 1 s.
- **Groundskeeping** follows the Official Baseball Rules' diagram, laid out on the sim's bases and rubber: infield skin to the 95-ft arc from the rubber, grass infield with a 3-ft base path and 13-ft cuts at home and the bases, the mound's 18-ft circle, foul lines in fair ground, batter's and catcher's boxes, the runner's lane, coaches' boxes, on-deck circles, the plate, 18-in bases in their corners, the rubber. The park's own choices, as named constants: a 15-ft warning track under the fence and 10 ft along the foul-ground walls, and the mowing (owner, 2026-11-15): the infield grass one shade, and everything outside the infield square in plain 15-ft stripes running from home toward centre field, one centred on the line through the plate and second base.
- **Camera spots:** `client/run.sh 7 -RenderOffscreen -BbParkShots` saves `park_1_home`, `park_2_center`, `park_3_first_high`, `park_4_third_stands`, `park_5_mound` `park_6_plan` and `park_7_board` to the generated Shots folder and quits. The spots are placed from the park's own size.
- **Cost:** 272 frames a second in the unattended run against 277 before; 2.6 GB of memory against 2.4.

**Two things the drawing has that the physics does not.** The owner ruled on both on 2026-11-15 (Q13 and Q14, below); neither is read back by the game until that work is done.

1. **The mound's height.** The sim's ground is level. The drawn mound is the rules' mound: 10 in high, level round the rubber, falling an inch a foot toward the plate. Players are stood on the drawn ground, and a ball on the ground there is drawn on top of it rather than under it. A ball in the air is exactly where the sim has it.
2. **The shape of the infield dirt.** The sim's dirt is a disc 95 ft round home plate: it has dirt where a real park has infield grass, and grass where a real infielder stands at short or second. The drawing is the real layout, so a grounder there bounces by the sim's surface, not the one it is drawn on. The difference between the two surfaces is small (restitution 0.50 against 0.45, rolling 0.22 against 0.28).

**Rulings (owner, 2026-11-15).** Both wait for the physics work and its reviews; nothing in the sim changes in this stage (Q9).

- **Q13, the mound:** a drawing for now. The physics gets the mound's height (bounces and fielders' footing) with the fielding work, since it changes comebackers and needs a review.
- **Q14, the dirt:** the physics takes the drawn layout (skin, infield grass, warning track) when reviews return, with a ledger row and a review.

## 7. Step 2 as built (2026-11-15)

Client only; nothing in the sim changed.

**One place for the look: `client/Source/BaseballClient/BbLook.h`.** Every colour of anything that stands still, the sun, the sky's fill, the shadows and the grade are named constants there. `client/Source/BaseballClient/BbPark.cpp` names no colour of its own any more.

- **Palette.** Grass (two mowing shades), dirt, warning track, chalk, the land outside; and, each with a colour and how matt it is: bases and rubber, wall padding, painted steel, foul poles, seats, concrete, roofs, dugout floors. **Proposed (the lead's choice, the owner has not ruled):** wall padding is dark green (it was navy) so the white ball shows against it, and the seats are a muted blue.
- **Materials.** A second material built in code at start-up beside the ground's: paint, with a colour and a roughness (the engine's shape material has only a colour). Steel and seats take a slight sheen; ground, concrete and chalk are matt.
- **Sun.** Mid-afternoon: 42° above the horizon (it was 55°), over the third-base side and a little toward the outfield, slightly warm. Shadows fall toward first base, about as long as a player is tall, and both the camera behind home and the one in centre field see lit faces. The template map's own sun and sky are now set to these values rather than left as they came.
- **Sky.** The sky's fill is about twice what it was, with green light coming back up off the grass, so faces turned from the sun are shaded, not black.
- **Shadows.** Four cascades reaching 320 m at 4096 texels (three at 2048 before). The seating blocks now cast shadows; in the afternoon the third-base stands shade their own foul ground and the left-field track.
- **Picture.** One unbound post-process component on the park, so every camera gets the same: fixed exposure (−0.75 stops; the director's camera no longer sets its own), ambient occlusion (0.6, 90 cm), saturation ×1.07, contrast ×1.05, low bloom, a slight vignette.
- **The land** now runs to the horizon (the dark band under the sky in step 1's pictures was the edge of it).


## 8. Step 3 as built (2026-11-15)

Client only; nothing in the sim changed. Everything is placed by rule from the exported park, so another park would get the same furniture in its own places. The measures are named constants at the top of `client/Source/BaseballClient/BbPark.cpp`; the colours are in `client/Source/BaseballClient/BbLook.h`.

- **Walls.** Every wall's face toward the field is now exactly on the sim's boundary, with its thickness behind (before, the walls were centred on the line, so a ball at the wall sank 15 cm into the padding).
- **Outfield wall.** Padding, with a yellow line along the top at the sim's height: over it is a home run.
  What stands beyond it is not in the sim. `FBbGround::BeyondFence` gives the height of its top at a point (walk, bank, benches, batter's eye, bullpen and its wall), from the same dimensions the shapes are built with; the director uses it to stop a home run ball where it comes down (2026-12-06).
- **Distance figures,** in feet, white block figures painted in code: at each line (the pole's distance, 330), in each alley (the fence's distance where the figure stands, 381) and at centre (400).
- **Foul poles** carry a screen on the fair side: a ladder of rungs from above the fence to the top.
- **Batter's eye.** A dark matt wall 11 m high behind the fence, 8° either side of dead centre.
- **Bullpens.** One behind the fence in each alley, from 8° to 22° off centre, 7 m deep: grass, two mounds and two plates 60 ft 6 in apart along the fence, a bench, a padded wall round it. A park whose fence has no room there gets none.
- **Dugouts.** The sim has the opening in the stands' wall and a roof 4 ft above the field (a ball under it goes in), so the dugout is sunk: three steps down along the whole opening to a floor 0.9 m below the field, walls, a bench against the rear wall, the roof with its top where the sim has it, posts under its front edge, and a concrete lip along the field's edge. The ground mesh is open over the pit, and the drawn ground's height has the steps, so a player walking off goes down them and under the roof.
- **Backstop.** The low padded wall, posts every 7 m or so, a top rail, a cable half-way up, and the net: a see-through unlit sheet (a third material built in code) that greys a little what is behind it.
- **Placeholder stands** stay (step 4 replaces them), but leave the batter's eye and the pens clear.


## 9. Step 4 as built (2026-11-15)

Client only; nothing in the sim changed. The placeholder blocks are gone. Everything follows the exported boundary by rule; the measures are named constants above `BuildStands` in `client/Source/BaseballClient/BbPark.cpp`, the colours in `client/Source/BaseballClient/BbLook.h`.

- **How it is made.** A cross-section (distance behind the wall, height) is carried along each piece of the boundary into one generated mesh; where two pieces meet at a corner both end on the line that halves it, so rows turn the corner without a gap. Seats, steps, posts, benches and lamps are instanced shapes. The same now holds for step 3's walls and furniture (they were an actor each).
- **The deck.** 18 rows behind every wall of foul ground, pole to pole: 0.84 m deep, 0.36 m up each, the wall's top a parapet in front of the first row. 7,038 seats (a bottom and a back each), in sections of about 9 m between aisles with a half step on every row, and an aisle at every corner. Behind the top row a concourse, a rail, and the back wall down to the land.
- **Over the dugouts** the first five rows are left out: the dugout's roof is there, and the seats start behind it, as the sim has it (a ball over the roof goes into the seats).
- **Roof.** A slab over the concourse and the last six rows, higher at the front, on posts at the aisles. It stops where the stands close in to the poles, so the seats down the lines are open.
- **Pressbox.** On the roof behind home: a room with a band of glass toward the field, and its building behind the concourse.
- **Beyond the fence.** Left field: a grass bank with a path along its top. Right field: ten rows of benches. Both leave the batter's eye and the pens clear.
- **Light towers.** Six, unlit: 32 m poles behind the stands at 32°, 78° and 125° either side of centre field, each with a rack of lamps turned to the middle of the field.
- **The third-base camera spot moved** into the seats, half-way up the deck (a light tower and the roof now stand where it was). The other five are unchanged.

**The lead's choices, for the owner to overrule if he likes:** the bank in left and the benches in right (it could be either on both sides); the roof stopping short of the poles; seats one colour.


## 10. Step 5 as built (2026-11-15)

Client only; nothing in the sim changed. Everything is placed by rule from the exported park; the measures are named constants in `client/Source/BaseballClient/BbPark.cpp`, the colours, the park's name and the sponsors' names in `client/Source/BaseballClient/BbLook.h`.

- **Letters.** `client/Source/BaseballClient/BbText.h`: a canvas of pixels painted in code, with block capitals, figures and a few marks from a five-by-seven dot alphabet. No font or picture is loaded from a file. Pictures need no longer be square, and one can be painted over again (`FillTexture`).
- **The scoreboard.** Behind the right-centre bullpen (15° off centre field), turned to the infield: a dark case 17 m by 9 m on two steel legs, its foot 7.5 m up, clear of the batter's eye. Its face is a picture of lamps that give their own light (a fourth material built in code, unlit), so it reads though the afternoon sun is behind it. It shows the park's name, **the line score from the sim's box score** (nine innings, the last nine in extra innings; runs and hits), a lamp beside the side at bat, and the count and the outs as lamps (three balls, two strikes, two outs). The director reads the box score once a pitch, through the pitches whose result is known, and gives the board the same inning, count and outs as the text line at the top of the screen; the picture is repainted only when something on it has changed.
- **The park's name: Cedar Hollow Park** (invented; a constant in `client/Source/BaseballClient/BbLook.h`).
- **Sponsors' signs.** Ten invented names (none a real firm's), each a dark ground with pale block capitals inside a line. They run along the fence wherever it carries no distance figure, clear of the batter's eye: each at least 7.5 m long over as many pieces of the fence as that takes, bending with it, a plain piece of padding between one and the next, 0.3 m of padding above and below. About ten signs in this park.
- **Flags.** Two on the scoreboard and a court of three poles at the same bearing in left-centre, behind the pen: plain fields with a pale band. They stand stiff toward one bearing; the sim has no wind.
- **Trees.** About 650 in 110 clumps, broadleaf (a ball on a trunk, three greens) and conifer (a cone), from 32 m outside the field's boundary (behind the stands and what stands with them) out to 150 m. The same wood every time (a fixed seed in `client/Source/BaseballClient/BbLook.h`; this is the client's decoration, not the sim's randomness).
- **Hills.** Two rings round the park, 650 m and 1,150 m out, the far one higher, paler and bluer; each ridge's height wanders with the bearing.
- **A seventh camera spot,** `park_7_board`: the scoreboard from the outfield grass in front of it. The other six are unchanged.

**The lead's choices, for the owner to overrule if he likes:** the park's name and the sponsors' names; the board in right-centre and the flags in left-centre; the board's layout (no errors column, no pitch speed, no batter's name); the inning now being batted shows its runs so far (0 at first) rather than a blank.


## 11. Step 6 as built (2026-11-15)

Client only; nothing in the sim changed. The measures are named constants above `BuildStands` in `client/Source/BaseballClient/BbPark.cpp`; the attendance, the seed and the clothes' colours are in `client/Source/BaseballClient/BbLook.h`.

- **Attendance is one number: 6,200** (`BbLook::Attendance`), in 8,114 places: the 7,038 seats, a place every 0.55 m along the benches beyond right field, and places scattered over the grass bank beyond left.
- **Who sits where.** Each place has a weight for how sought-after it is: a seat counts for more in the low rows (the top row 0.45 of the first) and near the plate (falling to 0.4 far down the lines); a bench place 0.55, a place on the bank 0.4. The places are filled by weighted draw without replacement until the attendance is reached, so exactly that many figures are drawn and the empty seats are mostly high and far. The same crowd every time (a fixed seed; this is the client's decoration, not the sim's randomness).
- **A figure** is five boxes: shins, thighs, a body, a head, and hair or a cap. Fourteen shirt colours, four skins, seven heads (four hair, three caps), three trousers; each figure is a little taller or shorter and turned a few degrees. On the bank the legs lie down the slope. All are instanced: 31,000 boxes in 28 more batches.
- **No animation, no shadows cast** (as the seats).
- The seat the third-base camera spot sits in, and those within 1.7 m, stay empty.

**The lead's choices, for the owner to overrule if he likes:** the attendance (about three quarters full); one pale shirt colour in fourteen, the rest mid or dark; no home-team colours in the crowd.

## 30 parks

Each club plays at its own park. The permanent league ID selects a field in `sim/crates/bb_game/src/park.rs`. The [city notes](research/city-skylines/) supplied the starting names, colours and local details. Kansas City’s fountains inspired Fountain Bluff Park, leaving Stockyards Field to the Chicago Smokestacks. Chicago’s Gales play at Gale Harbor and Toronto keeps Lakeshore Yard. Cleveland and Dallas also have distinct names. Dimensions are estimates [E]. All parks remain open to the existing seeded weather. Surface speed is unchanged. See the [park factors](calibration/2026-12-20-club-parks.md) for scoring comparisons. Denver has had [normal walls](calibration/2026-12-26-denver-walls.md) since 2026-12-26.

[Draft #84](https://github.com/npatricksmith-oss/3d-baseball/pull/84) brought the earlier park catalogue to the current league and Three.js. The Three.js export uses the same field as the game. From `threejs/`, run `npm run export -- 1 --park 0 --inning 1`, then `npx vite`. Pick another ID from the table or omit `--park` for Cedar Hollow (255). The command selects the park for an exhibition with the usual generated players. Launcher exhibitions use Cedar Hollow. Scheduled games in the League Hub use the home field, including when you watch from the visiting club. The exporter is shared with exhibitions. The C ABI stays at version 2.

For a bearing of `a` degrees from centre, the fence distance and height each follow `centre + (pole − centre) × (a / 45)²` on that side. The exporter samples both at 385 points from left pole to right pole. The Three.js viewer joins the points in the club's wall colour with a yellow band ending at the top. Replays with only a single height keep a level fence. The backstop, side walls, dugout openings and tapers follow the simulated field too. The screen extends to the recorded height above the padded backdrop. The generic seats sit behind the boundary, with a six-metre setback from each corner in the direction away from the rubber. Earlier recordings without foul walls retain the fixed backdrop and seating. Trees and surrounding scenery remain generic.

The simulator also accepts `sim-cli game --park 27` for a calm day at Denver's elevation. Add `--weather-seed` with a seed for local weather. A weather seed alone still uses Boston weather at Cedar Hollow.

All measurements below are in feet. Distances and wall tops run from the left pole through centre to the right pole. The last pair gives the depth behind home and the distance from a foul line to its side wall. The side walls start to close in toward the poles 100 ft down each line.

| ID | Home club | Park | Distance L/C/R | Wall L/C/R | Back/side | Elevation |
|---:|:---|:---|:---:|:---:|:---:|---:|
| 0 | Boston Lanterns | Charles Bend Park | 322/391/335 | 29/9/8 | 46/40 | 45 |
| 1 | New York Skyliners | Harlem Yard Park | 332/398/322 | 14/10/8 | 48/41 | 35 |
| 2 | Toronto Northmen | Lakeshore Yard | 333/401/330 | 10/9/10 | 58/49 | 250 |
| 3 | Baltimore Stevedores | Patapsco Yard | 334/394/323 | 10/9/11 | 53/46 | 30 |
| 4 | Tampa Pelicans | Garrison Channel Park | 328/398/332 | 8/8/8 | 64/51 | 15 |
| 5 | Chicago Smokestacks | Stockyards Field | 335/402/328 | 11/10/9 | 59/52 | 595 |
| 6 | Cleveland Ironmen | Cuyahoga Yards | 329/396/322 | 17/9/8 | 51/43 | 650 |
| 7 | Detroit Foundry | Ironworks Field | 341/412/325 | 10/10/12 | 65/53 | 600 |
| 8 | Kansas City Cattlemen | Fountain Bluff Park | 340/416/339 | 14/12/14 | 70/56 | 900 |
| 9 | Minneapolis Loons | Northgate Field | 333/399/327 | 9/10/9 | 57/47 | 830 |
| 10 | Anaheim Sunbirds | Sunbird Field | 336/407/333 | 9/9/11 | 66/54 | 155 |
| 11 | Houston Wildcatters | Gusher Park | 322/409/334 | 13/9/9 | 55/45 | 50 |
| 12 | Dallas Wranglers | Trinity Range Field | 335/404/336 | 9/9/9 | 61/52 | 450 |
| 13 | Seattle Foghorns | Foghorn Field | 331/405/331 | 10/9/10 | 63/51 | 40 |
| 14 | Oakland Redwoods | Estuary Field | 339/411/338 | 9/9/9 | 80/65 | 15 |
| 15 | Philadelphia Bellringers | Liberty Row Park | 324/390/330 | 12/8/9 | 49/41 | 35 |
| 16 | New York Empires | Bridgeview Park | 335/392/322 | 19/9/8 | 47/42 | 35 |
| 17 | Atlanta Peachtrees | Peachtree Yards | 330/405/332 | 10/10/9 | 55/48 | 1,050 |
| 18 | Washington Marshals | Marshals Landing Park | 330/394/332 | 9/8/9 | 72/58 | 25 |
| 19 | Miami Flamingos | Biscayne Palms Park | 332/400/329 | 8/8/8 | 60/51 | 10 |
| 20 | Chicago Gales | Gale Harbor Park | 332/401/334 | 13/12/13 | 60/50 | 595 |
| 21 | Cincinnati Rivermen | Riverbend Ballpark | 322/400/327 | 10/11/14 | 54/47 | 500 |
| 22 | Pittsburgh Forge | Three Rivers Yard | 340/397/323 | 9/9/20 | 61/49 | 735 |
| 23 | St. Louis Gateways | Gateway Brickyard Park | 328/395/331 | 8/8/9 | 70/57 | 465 |
| 24 | Milwaukee Dairymen | Kinnickinnic Yard Park | 330/403/335 | 10/9/11 | 62/50 | 620 |
| 25 | Los Angeles Sunsets | Bunker Rim Park | 338/410/337 | 9/10/9 | 75/60 | 275 |
| 26 | Arizona Scorpions | Saguaro Yard | 340/418/341 | 11/10/12 | 69/55 | 1,100 |
| 27 | Denver Summit | Platte Terrace Field | 341/425/341 | 13/12/14 | 78/64 | 5,280 |
| 28 | San Diego Sailors | Embarcadero Yard | 336/408/339 | 8/8/8 | 74/61 | 60 |
| 29 | San Francisco Fogcutters | China Basin Yard | 336/413/330 | 9/10/23 | 69/54 | 20 |

## City skylines

**Three.js viewer (2026-12-20, #272).** Every club's park shows that club's city beyond the outfield, chosen automatically from the park number in the replay (club 0–29). Exhibitions with `--park` get it; Cedar Hollow (255) and older recordings keep the plain sky. League Hub games and loaded replays rebuild the stadium and skyline from the recording. The three distance signs show feet to the poles and center field. `threejs/skyline.js` is a port of the Unreal builder described below, with the same 30 tables, shapes, scale and colours, and one unlit mesh of about 2,600 triangles per city. The city stands 1.5 to 13 km out, past the park's 500 m depth range, so the viewer draws it first through a long lens that matches the camera and then draws the park over it. It casts no shadows and needs no per-frame work.

**Kept clear of the score box.** From behind home at eye level (the Game view during the pitch until 2026-12-21; the test keeps that view fixed as the live Action camera adapts to the window) the score box covers the top-left corner of the picture. On the owner's 1280-wide laptop page it hides anything left of about 25° and higher than about 10° above the horizon, and less near the left edge. To keep every tower, bridge, monument and single peak clear of it, eleven cities turn to the right as a whole (Toronto 3°, Detroit 9°, Philadelphia 6°, Atlanta 10°, Miami 8°, Chicago Gales 10°, Pittsburgh 8°, St. Louis 4°, Los Angeles 3°, Denver 6°, San Francisco 8°), keeping every left-to-right relation, and a few single items move (each city's "As built" note says which). Long mountain ranges and hill lines that span most of the view, such as Denver's Front Range, are the horizon rather than landmarks and may pass behind the box. `threejs/skyline.test.js` checks all 30 cities at six page sizes (the laptop maximised and full screen, the 3440 × 1440 screen maximised and half width, 1920 × 1080 and 1366 × 768) reading the box's place and size from `style.css`, and with the hitter in either box. On smaller pages, such as 1024 × 768, some towers still go behind the box.

**Unreal (paused).** The skyline is a preview on the existing field. For Seattle, run `client/run.sh 7 -RenderOffscreen -BbParkShots -BbSkylineClub=13`. Substitute the [club number](research/city-skylines/README.md) from 0 through 29. Only `-BbSkylineClub` selects this scenery. Leave it out to keep Cedar Hollow's original trees and hills alone.

**Views.** In `client/Saved/Shots`, `park_8_skyline` looks out from 8 m behind home with an 80° horizontal view. For a skyline preview, `park_1_home` uses the usual seat 30 m behind home with a wider 86° view aimed at the centre fence. The original 60° lens has only about 4° above the horizon. The centre-field spot, `park_2_center`, looks **in** toward home, so the city should be behind that camera. Live play keeps its own camera settings.

**Placement.** The marked line in `ABbPark::Build` calls `BbSkyline::Build(World, Owner, ClubId, Frame)`. Once the park knows the home team, pass its permanent club number in place of `PreviewClub()`. The frame holds home in Unreal centimetres and a horizontal direction. Today's export puts the rear point of home at the origin and gives the direction through second base. A bearing of zero looks straight out to centre, positive to right field.

**Scale.** These are composed views of each city. The [research notes](research/city-skylines/README.md) already shorten real distances. The tables in `BbSkyline.cpp` spread overlapping towers and bring outlying landmarks toward the centre of the shot. Each city's “As built” note explains the main choices. For example, Seattle includes Rainier even though the park faces away from the mountain.

The builder adds 1,450 m to the table distance to clear both hill rings and scales the dimensions in proportion. The far bank rises 88 m per kilometre of range to show above the trees. Main landmarks get another 1.32× in width and height, low blocks and bowls 1.05×, terrain and water 1×. A 250 m tower at 2 km thus spans about 9° vertically. Very thin cables have a minimum stroke. Water follows the shore in a narrow band, and mountains stand in layers with their own profiles and snow lines.

**Cost.** The park owns one transient static mesh with one material section. The editor client builds its unlit material from vertex colours. Facets get light and dark shades and a cooler blue tint with distance. There are no image files, shadow passes, collision or per-frame updates for the skyline. As with the other generated materials, a packaged game would need material preparation at cook time. The launch log records the club number and triangle count under `BB_SKYLINE`.

## Three.js field shading (#206)

The Three.js viewer (`threejs/field.js`, `threejs/dirt.js`) renders the playing surface and walls with procedural `MeshStandardMaterial` surfaces instead of flat `MeshLambertMaterial` fills, with no image assets committed:

- **Turf and mowing grain.** `turfTextures(p)` pairs a 2048×2048 `SRGBColorSpace` albedo map with 1024×1024 linear (`NoColorSpace`) roughness and bump maps covering the 200 m × 200 m playing surface, plus a seamless 512×512 periodic `groundGrainTexture()` `aoMap` (anisotropy 4, mipmapped). Alternate mowing stripes vary both colour and directional roughness (0.75 vs 0.96) so light catches the mowed lanes across Broadcast and Game views. Cut-turf shadow rims are clipped to grass edges only so dirt-to-dirt transitions stay clean.
- **Infield skin in foul ground.** `skinOutline(p)` gives the skin's outer edge. A 3-ft strip of dirt runs outside each foul line from behind home, past first and third base, out to the 95-ft arc, and the arc crosses the foul line to meet it, as in a major league park (owner note, 2026-12-21). Before, the foul side of the line past each bag was grass and the arc stopped at the chalk. The 3 ft measures the distance from the foul line to the outside stripe in the Official Baseball Rules diagram (Appendix 1). OBR 2.01 lets each club choose its grass lines. The simulation still counts that strip past the bags as grass. Only a ball that passes the bag fair and then rolls foul touches it, and grass and dirt bounce almost the same (see "The shape of the infield dirt" above).
- **Infield skin, warning track, and wear patches.** The broad infield skin adds concentric drag-rake arcs, damp/dry clay roughness variation, worn basepaths, and infielder ready-position wear. The warning track uses crushed-cinder texture and curved roller lanes. `dirtMaps(kind, radius, rubber)` generates pixel-aligned albedo, bump, and roughness maps for the home, mound, and base cutouts, fading smoothly back to the shared `clay` colour and `clayRoughness` (0.87) at the rim.
- **Chalk, home plate, bases, and rubber.** `markings(poles, base)` draws [three-sided coaches’ boxes](https://www.mlb.com/news/base-coach-box-set-for-2026-season) open toward the dugouts. Only the first-base side gets an extra stripe from halfway to the bag. The [modern lane](https://www.mlb.com/news/mlb-rule-changes-for-2024) includes the dirt on the fair side too. These lines are visual only. Geometry sets the chalk width independently of texture resolution, with shading from the matte powdery `chalkTextures()` map bundle (roughness 0.89–1.0). A thin beveled rubber home plate cap (`homePlateGeometry`) sits flush over the plate footprint. Base bags keep `baseGeometry()` intact and add a pebbled, stitched `baseTextures()` bundle; the pitcher's rubber shares the molded `rubberGrainTexture()` bump.
- **Outfield wall and backstop.** `fenceGeometry` keeps its exact vertex count, ordering, normals, ruling yellow top band height, and club `wallColor`, adding arc-length UVs and two contiguous material groups (padded vinyl wall and rubberized yellow top rail cap). `wallPadTextures()` adds cushioned vertical/horizontal panel seams, bevel normals, subtle vinyl grain, and matte-vs-satin roughness. The fence casts and receives shadows. Backstop brick and dark padded panels add matching bump and roughness maps, with no emblem on the pads, because it would show behind the bat, while leaving the translucent netting screen unlit.
- **Still open on #206.** Player cloth, skin, and leather shading are tracked separately from this park/field pass.


### Three.js pitching mound

The [2026 official rules, Appendix 3](https://www.baseball.ca/uploads/files/2026%20Rules/2026%20MLB%20Official%20Rules%20-%20EN.pdf#page=172)
set the 18-foot circle, 10-inch rise, 5-foot by 34-inch table and six-foot
run at one inch per foot toward home. The shoulders blend into the circular
edge. The rubber measures 24 by 6 inches. Each cleat and its contact shadow
follow the local grade. Check the throwing hand at release with the feet
on that slope. A saved trajectory that crosses the dirt before its first
recorded bounce is a discrepancy to report. Preserve the recorded flight.

### Live outfield board in Three.js

The board in right-center and the corner display use the same score.
Outs follow umpire signals. Runs, hits and the last result wait for the
end of the play or a later call. A seek restores the totals from completed
pitches. Between official half-inning totals the viewer reads hits from the
recorded scoring caption. Missing earlier hit totals display a dash.
Highlight reels without pitch records show only the park name on the board.

### Three.js spectators (December 2026)

Attendance varies by game and park. A layer of spectators in the seating
sections stands and raises arms as the play develops. Others walk along
the concourse. The replay clock drives movement, so a pause freezes it
and a rewind restores the same reaction. Contact, deep drives, calls
and runs draw a response. A close late game amplifies decisive calls.
The same reaction controls the [crowd sound](sound.md).

Field boxes add spectators with a separate random sequence for each park.
An occupied field box leaves the original crowd in place. The upper rows
keep their usual attendance, and everyone between the foul poles keeps
the same seat, shirt, shading and timing. Along the foul lines the upper
rows move back to make room. The viewer groups the chairs and people
into short sections so each camera can skip sections outside its view.
The stairs and net each share one mesh across both foul lines. Each camera
checks the individual wall sections before drawing either mesh, so a
tight pitch or runner view can skip both without hiding a visible end.

### Three.js foul ground and center field (December 2026)

Four raked rows now start at the low wall along both lines and turn
behind the dugout roofs. A dirt strip follows the pads out to each pole.
Aisle steps, seats, seated spectators, a camera platform at the end of
each bench and the side nets share that section. The [paired photographs
and design notes](research/dugout-frontages.md) explain the different rails,
stair returns, masonry, seat pitch and colors in each club's park.

The straight canopy covers the rear 1.25 m of the 3.2 m pit. Players sit
on a long wooden bench or use the padded rail in front of it. Two separate
flights of steps rise through gaps in that rail. Incoming fielders with
longer runs get first choice of departure times. Starts on each flight
are at least 1.1 seconds apart, and the two flights can run together.
The recorded roof height
and field edge stay fixed. Crossing the front still takes the ball out of
play even at the stairs. During the animation after a foul recording ends,
a descending ball in the open strip drops out of sight below the lip.
The nets sit behind the field boundary. Cameras look through the backs
of the screens without a grid across the play.

The dark center-field screen rises 11 m and follows the fence. The stands
recede behind both 7 m deep bullpens. Each has two lanes with a practice
mound and plate 60 ft 6 in apart, grass, a padded edge and a bench.
A gate 1.5 m wide in the fence below each bullpen, near its center-field
end, opens for a new pitcher (`threejs/pen-gate.js`). It has no effect on
the ball.
These fixtures sit outside the playing boundary. The flags stand behind
the left bullpen and follow recorded wind. Irregular tree crowns and
distant hills darken when the stadium lights come on.

### Night contrast (December 2026)

The six banks shine more brightly on the playing field and have a soft
glow around the lamps. Two opposing banks still cast shadows. Beyond
the seating rim, unlit ground covers the grass that extends outside the
park. Hills and trees become silhouettes, and the sky, clouds and
skyline darken. Switching back to Day restores the daytime materials.

At night, the two banks that cast shadows supply a larger share of the
light, with a slightly sharper shadow edge. The four other banks still
fill the shadows. Each club's skyline shows warm street and bridge lamps,
lit trusses where there are bridges, and a mix of lit and dark offices.
These patterns stay fixed to the buildings when the camera moves or the
replay jumps. They share the city's existing mesh and add no lights to
the field. Hills and water stay dark. Cedar Hollow and recordings without
a city keep their rural horizon.
