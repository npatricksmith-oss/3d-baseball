# Broadcast with three panels

In **Camera**, choose **Broadcast · 3 Panel** under **Experimental**.
The ordinary Broadcast view stays selected at launch.

With nobody aboard, the full-size Broadcast pitch stays on screen. As soon as
a pitch starts with any runner aboard, first base is on the left. A runner
at third gets a matching picture on the right, level with first below the
scoreboard. It stays through his lead and disappears as he heads home.
Second base sits in the foreground of the main picture. The cameras use the
same players and clock, including on pause and backward seeks.

On a narrow screen the bags share a row below the pitch. First fills the row when third is empty. If a panel such
as Tracking needs a corner, its readout takes priority over that inset. Very
small windows keep the pitch alone. The regular Broadcast cuts take the whole
screen for fielding, throws, pickoffs, tags and changes of sides. This keeps
the corners from covering a play or showing a second copy of the same tag.

## Camera comparison

The geometric comparison uses a 1.85 m standing player at the rubber on a
1,280 × 484 playing surface. A crouch or a stride changes the actual height.
Every lens stays 130 m from the plate along the center line. The offset is
toward left field. The last column measures the margin below second base.

| Pitch lens | Offset | Height | Vertical field | Pitcher height | Bag margin |
| --- | ---: | ---: | ---: | ---: | ---: |
| Broadcast | 5.26 m | 11.66 m | 2.09° | 218 px | clipped |
| Same spot, wider | 5.26 m | 11.66 m | 3.74° | 122 px | 46 px |
| **Three panels** | **7.60 m** | **13.10 m** | **3.94°** | **115 px** | **35 px** |
| Higher | 8 m | 14.25 m | 4.25° | 106 px | 40 px |
| Higher and farther left | 12 m | 16 m | 4.60° | 98 px | 41 px |

The chosen angle gives more space between the lead and the mound than just
opening the lens, while keeping the duel larger than either higher trial.
The trade-off is a smaller pitcher, batter and ball than regular Broadcast.
The near clipping plane moves from 100 m to at most 80 m to include the
bag and a shortstop charging in behind it. The lens opens on a narrow screen or a long break
toward third. It uses only the current lead, so it cannot give away a steal.

## Checking a change

Run `node --test broadcast-panels.test.js` from `threejs/` with the viewer
dependencies installed. The test searches exported games by action. It checks
projected joints against the frame and corner boxes, tests for bodies in front
of the runner and checks where the director cuts. These are sampled geometric
checks. They cannot detect every overlap from a hand, a bat or clothing.
Inspect the same pitch in both modes at setup, release and contact in the
launcher, including a narrow screen, and check the cuts through a steal and a
pickoff. Seek back to release and check that all three views return together.
