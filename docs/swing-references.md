# Swing references: how real hitters swing

**The one page to point an agent at for the batter's swing.** It lists every note we have on real swings and real hitters' bodies, what each is for, and where the source itself is. It covers measured and observed swings only. **The old force-driven swing (muscles driving the body) is not part of it.** That work stays on the branch `archive/swing-and-body-experiments` and must not be built on.

## Rules that come with these sources

- **Every number of the base swing rests on Fortenbaugh 2011 and Welch 1995** (owner, Q41). Other sources are shown beside a chosen value as a check, never as its basis.
- **OpenBiomechanics is cross-check only.** Its data is CC BY-NC-SA 4.0 (non-commercial, share-alike). Never ship its numbers or data in game code or assets, and never commit its raw dataset to git; internal cross-check notes under `docs/research/` are allowed (owner, 2026-11-29, PLAN D21). See [swing/6](research/swing/6-openbiomechanics.md).
- **These are references, not targets** (owner): use them to get the swing in the ballpark of a real big-league swing, not to copy one recording's numbers.
- The downloaded copies (PDFs, video frames, recordings) are gone. Each note gives its source's link to fetch it again.
- Some notes link to files that are only on `archive/swing-and-body-experiments` (the old body-motion and swing-model-v3 specs, the analysis/research/body code, old sim swing code). Read those with `git show archive/swing-and-body-experiments:<path>`.

## Read first

1. **[The basic MLB swing: synthesis of eight sources](research/swing/swing-synthesis.md).** One generalized swing as a timeline from stance to finish (ms before contact, legs, pelvis and trunk, arms and bat, head and weight), the kinematic sequence, where the sources agree and conflict, what all hitters share, and gaps against the game.
2. **[Fortenbaugh 2011](research/swing/4-miami-study.md)**: PhD dissertation, 33 AA pros against live pitching, motion capture and force plates. The main source for timing, sequence, angles and forces. PDF: https://hittingperformancelab.com/wp-content/uploads/2015/01/hitting-baseball-miami-study.pdf
3. **[Welch et al. 1995](research/swing/3-welch-1995.md)**: JOSPT paper, 7 pros off a tee, cameras and force plates. The second main source. PDF: https://www.jospt.org/doi/pdf/10.2519/jospt.1995.22.5.193

## The swing itself

| Note | What it is | Trust |
| :-- | :-- | :-- |
| [swing/6 OpenBiomechanics](research/swing/6-openbiomechanics.md) | Driveline's open data: 677 swings by 98 hitters, machine pitch about 65 mph, motion capture and force plates | check only (licence) |
| [swing/12 A real swing on our figure](research/swing/12-real-swing-on-the-figure.md) | One recorded OpenBiomechanics swing (478_5) drawn on our batter's figure in the viewer, stance to finish, with what it looks like position by position | check only (licence) |
| [swing/7 HitTrax webinar, Jason Ochart](research/swing/7-video-xHktmnRAx1s.md) | A hitting coach quoting Driveline lab averages: load, stride, swing phases | medium |
| [swing/2 OnBase U "Level 1 Hitting"](research/swing/2-sportngin-pdf.md) | Coaching manual: phase definitions and sequence, almost no numbers. https://cdn4.sportngin.com/attachments/document/1b76-2577303/ViewAttachment.pdf | qualitative |
| [swing/5 Driveline "Energy Flow" short](research/swing/5-video-hac-hMcfZYk.md) | 4.5 s motion-capture skeleton swinging | order of events only |
| [swing/8 Hitting Done Right short](research/swing/8-video-KGs4MIRy9Yk.md) | One coach's youth cues | opinion |
| [swing/1 Theia3D promo](research/swing/1-video-4oPeCSbi0m8.md) | Vendor promo, no content | none |

## Major-league data (Statcast)

| Note | What it is |
| :-- | :-- |
| [swing/9 Step-0 data](research/swing/9-step0-data.md) | Numbers read from Fortenbaugh's appendix curves and from Statcast: trunk frame, bat angles, where MLB meets the ball |
| [swing/10 Swing length against bat speed](research/swing/10-swing-length-by-bat-speed.md) | Do slower-bat hitters swing shorter or longer? 2025 Statcast bat tracking |
| [swing/11 Stance depth](research/swing/11-stance-depth.md) | Where MLB batters stand in the box and where they meet the ball |
| [body/15 Stance and hip turn](research/body/15-stance-and-hip-turn.md) | Statcast's stance columns and foot points at contact (ankles 103 cm apart, front foot 44° open), Welch's foot plant, the hip's own turn |
| [swing/launch-position](research/swing/launch-position.md) | Where a real swing starts (the bat 40° up, wrapped toward the pitcher, cocked behind the arms) against the game's old swing |

Statcast pages: https://baseballsavant.mlb.com/leaderboard/bat-tracking, https://baseballsavant.mlb.com/visuals/batting-stance, https://baseballsavant.mlb.com/csv-docs

## Real hitters' bodies: forces, strength, ranges

Measured values for real people and athletes. Useful for keeping a swing physically believable (how far a joint goes, how hard the ground pushes).

| Note | What it gives |
| :-- | :-- |
| [body/2 Hitting kinetics](research/body/2-hitting-kinetics.md) | Ground forces, the hands' force and twist on the bat (Koike 2003's instrumented bat), trunk and hip torque in the swing |
| [body/4 Segment masses](research/body/4-segment-parameters.md) | Mass, centre of mass and inertia of each body part from height and weight (de Leva 1996: https://robotics.unibs.it/Antropometria/deLeva-ParametriDinamiciAntropometria.pdf) |
| [body/13 Joint ranges](research/body/13-joint-ranges.md) | Where each joint's range ends in adult men (CDC norms, 369 pro pitchers) |
| [body/11 Hands on a handle](research/body/11-hands-and-joint-ends.md) | The wrist's range while gripping, measured wrist and forearm angles through baseball and golf swings, grip |
| [body/12 Trunk bending, legs and feet](research/body/12-trunk-bending-and-feet.md) | Hitters' trunk tilt, trunk strength, the ankle, the rear foot in a swing, cleats turning on dirt |
| [body/5 Strength](research/body/5-strength-limits.md), [body/8 Strength at speed](research/body/8-strength-at-speed.md), [body/9 Arm strength](research/body/9-arm-limits.md) | Joint strength in N·m and how it falls with speed; when the arm muscles fire in batting |
| [body/6 Movement variability](research/body/6-movement-variability.md) | How much skilled timing varies swing to swing (a batter's tolerance of about 9 ms) |
| [body/7 Datasets and licences](research/body/7-datasets-and-licences.md) | Which open data could be shipped and which are cross-check only |
| [body/0 Owner's walkthrough](research/body/0-owner-walkthrough.md) | The owner's pitcher-against-batter walkthrough: his picture of a plate appearance, not a measured source |

Left out on purpose: the body notes written for the muscle-driven model (1 model precedents, 3 pitching, 10 smoothed sources, 14 joint damping). They stay in [docs/research/body/](research/body/README.md) if a pitching or modelling question needs them.

## Swing study comparison from November 2026

The original comparison used [Fortenbaugh](research/swing/4-miami-study.md) and [Welch](research/swing/3-welch-1995.md). Times are relative to bat–ball contact. These figures describe the studied swings. Each hitter’s own movement and grip determine the path of his bat under [D28](../PLAN.md#0-purpose).

| Movement | November 2026 build (`93c6cb8`) | Measurements and observations from the studies |
| :--- | :--- | :--- |
| **Hip–shoulder separation** | Peaks ~45–48° | **Small: 18–22°** peaking at **−103 ms**, closing to **~2°** at contact (pelvis **77°**, torso **75°**). |
| **Coil & early hip turn (Q42)** | Pelvis −18°, chest −32°; hips wait for `TurnDeg > 0` | Pelvis **−21°** (−250 ms) and trunk **−22°** (−186 ms) together (**~2° sep at plant**); hips open from **−170 ms** on every pitch, held up on a take. |
| **Stride direction & width** | 44→59 cm, lands 42° open | Lands **closed (~11 cm / 12° closed)**, toe-to-toe **42% of height (~77–85 cm)**, soft toe touch earlier (**−340 ms** scaled to pitch flight); foot opens *after* contact (49→36° by +60 ms). |
| **Pelvis translation** | −3 cm back, +12 cm forward | Drifts **back ~6 cm** in stance/load, then **forward 23 cm total** by contact (7+11+5 cm), rising ~5 cm into contact. |
| **Knee flexion** | Approximate `PelvisZ` drop/rise | Lead knee **36–48°** stance → **~48°** at plant → extends to **15–18°** at contact (peak **11°** at +73 ms); rear knee **45–54°** at contact. |
| **Trunk bend swap** | Fixed plate hinge + small rearward tilt | **~25° forward bend** at plant → swaps to **~20° side-bend toward rear leg + 9° extension** at contact; torso continues **75→135°** by +200 ms (**60° past pelvis** at 95°). |
| **Elbows & extension** | Generic pole interpolation | Both elbows **still bent at contact** (rear **81°**, lead **56°**), extending straight **+50–100 ms** after contact (rear min 37° at +83 ms, lead 42° at +43 ms), then lead elbow re-flexes into wrap. |
