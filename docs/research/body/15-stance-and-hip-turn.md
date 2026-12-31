# Body research 15: where major leaguers' feet are, and how far a hip turns by its own muscles (2026-11-26, worker body-3d, session 11)

For [archived PLAN D42](https://github.com/npatricksmith-oss/3d-baseball/blob/cf55450cc1f58fb874faef32eda344b56f163d87/PLAN.md#L66) and [archived body-motion §4.13](https://github.com/npatricksmith-oss/3d-baseball/blob/cf55450cc1f58fb874faef32eda344b56f163d87/docs/body-motion.md#L2048) rungs 3 and 4: the front foot's place and angle are to come from practice or MLB stance data and not from the lab study [4]; the hips are to use their active range of turn. This note reports what sources measured. It argues for no number.

**Reading status:** **FT** full text read; **TAB** a table or data file of an open page read; **AB** abstract only; **2nd** quoted by another source; **mine** computed from a source's data. The pages were read on 2026-11-26 by a search worker under those rules; I recomputed the Statcast column averages from its downloaded files myself (they agree to the last digit). Driveline's OpenBiomechanics data is not used here (licence).

## A. MLB's stance data (Statcast)

**Source:** Baseball Savant, "Batting Stance Leaderboard", `baseballsavant.mlb.com/visuals/batting-stance` (seasons 2023–2026, with a CSV download); M. Petriello, MLB.com, 2025-03-24, "Most extreme and interesting batting stances" (**FT**).

**What is published as columns** (inches and degrees; qualified hitters; **TAB**):

| Quantity | Definition, in the page's words | 2026, all hitter-sides (n = 231): mean, SD, 10th–90th percentile (**mine**) | 2025 (n = 253) |
| :-- | :-- | :-- | :-- |
| depth in the box | "how far behind the front of the plate the batter stands" (his centre of mass, "the midpoint of their hips") | 27.9, 3.6, 23.9–31.7 in | 27.9, 3.8 |
| distance off the plate | "how far off the 'inside' edge of the plate the batter stands" | 27.2, 2.7, 24.1–30.5 in | 27.6, 2.6 |
| distance between the feet | "the distance between each batter's feet in his stance" (which points of the feet is not said) | 30.1, 5.7, 22.9–37.4 in (76 cm; 58–95) | 29.6, 5.8 |
| stance angle | "how open or closed his feet are to the pitcher"; negative is open | −11.9°, 12.5, −29.7 to +1.3 (median −9.9) | −12.1, 12.1 |
| the intercept point | where the bat is nearest the ball, toward the pitcher from his centre of mass; from the plate's front | 31.1, 3.7 in; 3.2, 4.6 in | |

- **When:** MLB.com: "each data point is the batter's center of mass, taken one second before pitch release". So the columns are the stance before the stride, not the feet at foot plant or at contact. Right- and left-handed hitters differ by under 1.2 in and 1°.
- **The stride is not published as a column.** MLB.com describes it ("distance between original front foot … and where that foot goes by the time the bat makes it to the intercept point") and prints no figure.

**What the page's own drawing data hold** (the search worker's reading of the per-hitter foot points embedded in the page, at three instants: in the stance, at pitch release, at the bat's intercept; **mine, and flagged**: the units, feet, and the frame are inferred, checked only by the stance separation rebuilt from them, which comes out 1.5 in above the published column; the points look like a model foot of constant length; they are averages of each hitter's swings). 2025, n = 253; 2026 the same within 2 in and 3°:

| At the bat's intercept (about contact) | Mean ± SD | 10th–90th percentile |
| :-- | :-- | :-- |
| the feet apart, centre to centre | 42.1 ± 3.2 in (107 cm) | 37.8–46.1 in (96–117 cm) |
| toe to toe; heel to heel | 44.9 ± 3.4 in (114 cm); 39.4 ± 3.1 in (100 cm) | |
| the front foot's travel from the stance | 17.5 ± 7.1 in: 15.8 toward the pitcher, 5.5 toward the plate | 8.9–27.6 in |
| the line between the feet (+ closed) | +0.9 ± 5.1° | |
| the front foot's direction, heel to toe: 0 = square to the plate, + = turned toward the pitcher | +41.4 ± 9.7° (2026: +43.8 ± 10.2) | 29.6–55.8° (2026: 31.4–58.4) |
| the same in the stance; at release | +6.8 ± 12.9°; +8.8 ± 11.4° | |
| the back foot's direction in the stance; at intercept | −4.5 ± 8.7°; +1.2 ± 14.1° | |

- **Checked by me** (2026's points, 231 hitter-sides; the script is [archived `statcast_feet.py`](https://github.com/npatricksmith-oss/3d-baseball/blob/cf55450cc1f58fb874faef32eda344b56f163d87/analysis/research/body/statcast_feet.py), committed after session 11's review, with the page's address and the date read; `--check` returns the figures the body stands on from the copy read that day): the stance separation rebuilt from the points follows the published column hitter by hitter (correlation 0.986; 3.5 cm more), so the points are in feet. At the intercept: the feet's centres 106.8 ± 7.9 cm apart (10th–90th percentile 96.7–116.7); **the ankle joints, taken a quarter of the foot's length ahead of the heel as the body model places them, 102.6 ± 7.9 cm apart along the line to the pitcher (92.3–112.6)**, the lead one 1 ± 10 cm across that line; the front foot turned 43.8 ± 10.2° toward the pitcher from square.
- **Where the ball is met relative to the hips** (the same script; added after session 11's review, P1-1). The published "intercept against the batter" column, 79.0 ± 9.4 cm (31.1 in), is from the hips *in the stance* (one second before release) to the intercept; PLAN D28/D29's 0.71 + 0.07 = 0.78 m is this figure. In the stance the hips are 33.7 ± 4.6 cm ahead of the rear ankle, 0.46 ± 0.10 of the way to the lead ankle. From the stance to the intercept the rear ankle travels 10.4 ± 6.1 cm toward the pitcher and the lead ankle 37.1 ± 16.7 cm. **The hips' place at the intercept is not in the data.** *If* they keep their stance share of the way between the ankles, the ball is 55.2 cm ahead of them at the intercept (10th–90th percentile 39–68); *if* they travel as the ankles' midpoint does, 55.2 cm (42–67); if they do not travel, 79.0. These are assumptions of mine, labelled as that; a hitter's weight goes forward into contact, which would make the figure smaller.
- **Not in the data at all:** the feet at foot plant. At release the front foot is often in the air. A front foot can turn open between foot plant and contact, so the intercept's 41–44° is an upper reading of the angle at foot plant.

## B. Foot plant measured directly

| Source | Subjects, method | Stride length | Direction | Front foot's angle | Read |
| :-- | :-- | :-- | :-- | :-- | :-- |
| Welch, Banks, Cook & Draovitch, JOSPT 1995;22:193 | 7 right-handed professionals (6 minor league, 1 major), off a tee, 6 cameras at 200 Hz | 85 ± 12 cm, "the distance between the right and left toe at foot down"; 380 ± 75% of hip width | 12 ± 3° closed (the toe-to-toe line against the line to the rubber) | 67° closed at the forefoot's first touch (text); **61 ± 11° closed at foot down** (Table 4), from the line to the pitcher: 29° turned toward the pitcher from square | **FT** (OCR) |
| Sinclair et al. (ISBS) | 27 junior players (15.9 y), tee | 0.37 ± 0.05 m between the feet's mid-points | | | **FT**; not adults |
| Dowling & Fleisig 2016; Escamilla 2009 (two papers); Katsumata 2007 | | not reached beyond abstracts; no stride figure in them | | | **AB** |

- **Beside them, what the body stands on now** ([4]'s, flagged): 0.42 of height between the ankle joints (77 cm at 1.84 m), the lead foot 11 cm toward the plate (8° closed) and turned 30° toward the pitcher from square (60° closed).
- **Major leaguers in games stand much wider at contact than either study off a tee or the lab study:** 107 cm between the feet's centres (96–117) against 77 cm between the ankles here. The measures are not the same points of the foot (toe to toe is about 7 cm more than centre to centre in Statcast's own points) and the instants differ, but the gap is 30 cm.

## C. How far a hip turns by its own muscles

The body's hips now end at Roaas & Andersson 1982's passive means, measured prone with the hip straight (turning in 32.6 ± 8.2°, out 33.6 ± 6.8°; 105 men; **FT**, their Table 1). Session 10's review (P2-3) and §4.12 said "an active range gives about 11° more", from Boone & Azen 1979's 44.4° and 44.2°.

| Source | Subjects | How | Turning in | Turning out | Read |
| :-- | :-- | :-- | :-- | :-- | :-- |
| Boone & Azen, JBJS 1979;61:756 | 56 men of 20–54 | active; **seated, the hip bent 90°** (so say Roaas & Andersson: "Boone & Azen measured with the subjects sitting, i.e. the hip was flexed in their study"; Simoneau 1998; a NASA report) | 44.4 ± 4.3° | 44.2 ± 4.8° | **2nd** (Roaas's Table 1; the paper itself **AB**) |
| Simoneau et al., JOSPT 1998;28:158 | 21 college men, 18–27 | active, goniometer, the same men both ways | **prone (hip straight): 32 ± 9°**; seated: 30 ± 7° | **prone: 44 ± 7°**; seated: 35 ± 8° | **FT** (OCR), Table 3 |
| Ellenbecker et al., AJSM 2007;35:1371 | 101 professional pitchers; 64 elite male tennis players | active, prone, the hip straight, pelvis strapped | 23 ± 8°; 27 ± 10° | 35 ± 9°; 37 ± 9° | **FT** |
| Roach & Miles, Phys Ther 1991;71:656 | white men of 25–39 | active, seated | 34° | 33° | **2nd**, and a garbled full text |
| Gulgin et al. 2019 | 91 adults of 18–35, both sexes | active, standing with weight on the leg | 21–23 ± 10° | 39–42 ± 10° | **FT** |
| Sauers et al., AJSM 2014;42:430 (passive, for contrast) | 49 professional position players | passive, seated | 37–38 ± 5° | 32–34 ± 5° | **FT** |
| Robb et al., AJSM 2010;38:2487 (passive) | 19 professional pitchers | passive, prone | 51 ± 9° (the back leg), 31 ± 6° | 44 ± 9°, 36 ± 6° | **FT** |

**What this says, and it is not what the review or §4.12 assumed:**

- **Boone & Azen's 44° is a seated figure, the hip bent to a right angle.** A hitter's front hip at contact is close to straight. With the hip straight, no source read gives men an active turn *in* above 32° (Simoneau's college men, 32 ± 9°), and the two athlete samples give less (23° and 27°). The front hip's limiting turn in a swing is the turn in.
- **The turn *out* with the hip straight is larger by the hip's own muscles than the body now has:** 44 ± 7° (Simoneau) against 33.6°; athletes 35–37°.
- So "the active range" does not give the front hip 11° more. On Simoneau's men (the one sample measured both seated and prone, active) it gives the turn in 32° (now 32.6°: no change) and the turn out 44° (now 33.6°: 10° more). On the 101 professional pitchers it would take 10° *away* from the turn in.

## Not found

The front foot's place and angle at foot plant for major leaguers (Statcast has the stance and the intercept only); Dowling & Fleisig's and Escamilla's stride tables; Boone & Azen's own text and its younger group's hip figures; an active hip range for position players.
