# In-game interface study • #1030

## References and decisions

| Public reference | What to bring into this game |
| --- | --- |
| [BGSTR • MLB inserts](https://www.bgstr.com/work/mlb-insert-package) | The early lower third, pitch insert and final score examples use different amounts of space. Keep score, inning and count in stable positions as the names and pitch details change. Reuse our local condensed lettering for the numbers and section headings. |
| [Gameday • Gray TV](https://www.gamedaycreative.tv/work/graytvbaseball) | The innings and player sequences use very strong home identity. Give both fictional clubs equal space, with stripes in their own colors. Keep texture and wipes out of the controls. |
| [PlayStation gallery](https://www.playstation.com/en-us/games/mlb-the-show/) and [Franchise manual](https://mlb26.manual.theshow.com/en/franchise-1.html) | The gallery puts the park first. Separate entering a game from longer-term staff and roster work. Put the consequences of a choice next to the action. |
| [OOTP screens](https://wiki.ootpdevelopments.com/index.php?title=OOTP_Baseball:Screens_and_Menus) and [roster](https://wiki.ootpdevelopments.com/index.php?title=OOTP_Baseball:Screens_and_Menus/Team_Menu/Organization/Roster) | Group destinations by club or league. Keep names directly actionable, show condition in words and keep filters and sorting close to the data. |
| [NN/g game usability](https://www.nngroup.com/articles/usability-heuristics-applied-video-games/) | Show current selections, explain unavailable decisions and preserve shortcuts alongside visible controls. |
| [Game Accessibility Guidelines](https://gameaccessibilityguidelines.com/basic/) and [WCAG 2.2](https://www.w3.org/TR/wcag/) | Aim for 44 CSS pixel primary touch targets, 4.5 to 1 regular text contrast, visible focus and room for controls at 320 CSS pixels. Let wide data tables scroll locally. |

## Two arrangements considered

| | A • Corner score and side navigation | B • Top line and horizontal navigation |
| --- | --- | --- |
| Game | Two stacked scores with count, bases and outs at upper left. One camera row, playback below the field. | Scores and both player lines across the whole top. Field has no corner overlay. Cameras join playback below. |
| Manager | Right-side decision sheet, actions by situation. Keep Play ball pinned. | Full-width takeover below the field, with a second strip for settings and delegating. |
| Team and League | Grouped left navigation beside wide tables. A compact destination picker on phones. | Two rows of section tabs above the tables, with previous and next buttons on phones. |

## Launcher workflow map

| From | Common path | Other controls and state to keep |
| --- | --- | --- |
| Exhibition or scheduled game | Camera, play or pause (Space), seek or frame arrows, Ctrl+arrows for adjacent plays, batter jumps, speed, pitch or skip | Current event and cues, close play, sound, lights, zone, fielder, Tracking (S), Broadcast • 3 Panel, ratings or stats, highlights, saved plays, flags and reports. More pauses on phones. |
| Managed league game or practice | Manager (T) opens between plays. Choose tactics, bench or bullpen while batting. On defense choose pitchers, fielders or tactics. Play ball resumes. | Warm-ups, bench coach, automatic stops, signs, visits, substitutions and delegating. Show the reason for a disabled order. Practice is disposable. A scheduled game saves each pitch. |
| My club | Pick and confirm a club, then review the roster, open a player, set both orders and rotation or bullpen | Farm moves, scouting, draft board, staff, contracts and trades. Preserve confirmations, saved choices and unsaved draft warnings. |
| League | Choose or create a save, choose a club, manage or watch the next game. Back to Hub returns to the saved day. Go on in 3D resumes. Back to game restores the exhibition. | Standings, calendar, results, box scores, leaders and CSV, news, history, practice, play ahead, off-season choices, copies and restore points. |

## Baseline

Captured from the launcher at `682f658e`, using new temporary leagues with no prior history. The test clubs have a scheduled opening game. The away club starts at bat and the home club starts in the field.

- League puts 13 to 14 destinations on one line. Even at 1366 × 768 the last destination sits off the edge. At 844 × 390 the heading and tabs leave 169 px for the Hub, so the game action starts below the fold.
- My club leads with a form for changing clubs, then repeats the Hub. At 320 × 568 the first screen of Roster contains a transaction form with no roster rows visible. Keep the actions but let someone inspect their players first.
- In the 1366 × 768 managed game the top bar uses 118 px and the bottom uses 200 px. Only 450 px remain for the park. The Manager button overlaps the walk-up card on both desktop and phone.
- At 844 × 390 the pinned Manager footer leaves room to read just the first part of the batting signs. On defense one must scroll past the pitcher and restrictions to even find the tabs. Disabled steals explain themselves only on hover.

**Choice A.** Retain the corner location familiar from the existing score, remove its repeated logo and give the space to the numbers. The field can grow vertically without taking another row for the score. At phone sizes keep a separate score row above the picture, as in B, so runners and framing remain intact. Use a single rail for the 13–14 league destinations on desktop. Its grouped list can open from one button on phones, with more height for decisions and no need to swipe across unseen destinations. A second bank of tabs would cost extra height precisely where the landscape captures show the least room.
