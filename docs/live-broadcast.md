# Watching a live game

In a 1440 × 810 window the field now has **755 pixels of height**, up from **632**. The camera, Play and Playback share one bar. The score stays above the field on phones. The same 390 × 844 and 844 × 390 screens keep 682 and 279 pixels of field height respectively.

## Reading the matchup

![Current score box with Batter and Pitcher spelled out and the pitch count under the position](media/live-broadcast/matchup.png)

**Batter** starts with the spot in the order. **1. ROGERS 2B** means Rogers bats first and plays second base. From a batter's second plate appearance on, a **Last AB** line below the batter shows what they did in their previous plate appearance (for example, `Double to left` or `Struck out looking`). The **Pitcher** row puts the pitch count directly below the position. The rows share a left edge for each label, player and detail, even when the pitch count reaches three digits.

## Launcher comparison

These Chromium captures from the Three.js launcher show the initial redesign, before the matchup labels changed. The before and after views use the same opening matchup in fresh disposable leagues. A second game demonstrates a substitution. No personal saves were used. The earlier screen is first in each pair.

### Desktop, before and after

![Earlier two bars with the play list, timeline and duplicate pitcher line, followed by one bar with Playback](media/live-broadcast/desktop.webp)

The leadoff hitter wears number 2. His introductory card identifies his uniform. After the pitch, the score keeps the count, number of pitches, speed and type. Runs and speeds use right-aligned tabular figures.

![The first pitch at the plate with count and pitch details in the score](media/live-broadcast/end.webp)

### Playback and Manager

Playback pauses the game. Choose the play, seek or step, jump to a bookmark, change speed or switch to Fielder. Escape closes the controls while paused. Space resumes. Manager shows the clock, weather and your pitcher’s status, including when your team is batting.

![Expanded Playback including camera, speed, bookmarks, saved plays, flags and reports](media/live-broadcast/tools.webp)

![Manager with recorded weather, clock and pitcher status](media/live-broadcast/manager.webp)

### Pinch hitter

The manager sends David Allen to bat for Angel Suarez. The score now changes from **1. SUAREZ DH** to **1. ALLEN PH** as soon as the order is accepted. The paused scene stays on the original image until Play ball brings in the replacement. The jersey number on the walk-up card is independent of the batting order.

![Starter and accepted substitute, both in the first batting slot](media/live-broadcast/substitution.webp)

### Phone portrait

Before and after, then Playback and Manager.

![Portrait live game before and after](media/live-broadcast/phone.webp)

![Portrait Playback and Manager](media/live-broadcast/phone-tools.webp)

### Phone landscape

Before and after, then Playback and Manager. Scroll vertically for further controls.

![Landscape live game before and after](media/live-broadcast/wide.webp)

![Landscape Playback and Manager](media/live-broadcast/wide-tools.webp)

### At 320 × 568

![Live game, Playback and Manager on a narrow phone](media/live-broadcast/narrow.webp)

## Design decisions

| Reading | Application |
| --- | --- |
| Edward Tufte, [The Visual Display of Quantitative Information](https://www.edwardtufte.com/book/the-visual-display-of-quantitative-information/) | Compare the two scores down one column. Reserve space for velocity so changing a pitch name leaves the numbers in place. |
| [Analytical design and human factors](https://www.edwardtufte.com/notebook/analytical-design-and-human-factors/) | During a pitch, show who is up, who is on base and the count. During a decision, show the conditions and the staff’s workload. |
| [Envisioning Information](https://www.edwardtufte.com/book/envisioning-information/) | Separate watching from inspecting a play. Keep a labelled Playback button and the ordinary camera available throughout. |
| [Chartjunk](https://www.edwardtufte.com/notebook/chartjunk/) | Remove the repeated pitcher line beside Manager. Keep the pitch information in the score and allow actionable bullpen notices to surface. |

## Checking the layout

In Chromium, the left edges of both team labels and both matchup names and the right edges of both score values matched within half a CSS pixel. The controls and score lines in these game states fit at 1440 × 810, 390 × 844, 844 × 390 and 320 × 568. Two more checks at 961 × 541 and 681 × 481 covered the transitions between layouts. The phone’s Play, Playback and Manager buttons each measure 44 CSS pixels high. The sheet scrolls vertically where needed.

## Checking the data

The [recording format](data-formats.md) assigns each offensive player a batting slot on each play. Read the low byte of the recorded batter ID for that play, including when going backward. Reject invalid or fielding IDs. A substitute has a different player ID and can have a different uniform number while keeping the slot. No at-bat counter is necessary.

Manager uses the recorded first pitch and the same time between plays as the change-of-sides banner. The clock ignores the introduction before a pitch and extra animation after a play. Switching the lighting leaves the recorded weather and start time intact.
