# City skylines for the 30 home parks

Research notes for the skyline drawn behind each club's ballpark (owner's request, 2026-12-17: each park shows a stylized, low-poly silhouette of the club's real home city). One file per club, named by its abbreviation (`CLUBS` in `sim/crates/bb_league/src/teams.rs`; club id 0..29 in that order). [METHOD.md](METHOD.md) is the brief the notes were written to.

How to read a file: **Viewpoint** says where the fictional park stands and which way centre field faces; **Elements** is a table of shapes with a bearing (0 = straight over centre field, negative = left, positive = right), a distance compressed into 0.8 to 4 km (the order and the left-to-right arrangement are real, the distances are not), a footprint and a real height in metres; **Ground and horizon** covers hills, mountains and water; **Park character** has the suggested fictional park name, colours and ideas for the park itself.

Limits (be honest about them): the main tower heights come from Wikipedia's lists of tallest buildings; shapes, bridges, hills and arrangement are from general knowledge, and rows marked "est." are estimates. These are for a stylized silhouette, not a survey. Nothing here is copied from photos or 3D models, and none of it is used as an image source. Where a file is wrong, the "As built" note at the bottom of the file (added by the skyline job) says what the game actually draws.

New York and Chicago have two clubs each; each takes a different view so the two parks do not look alike: NYS Midtown from the north, NYE Lower Manhattan and the bridges from Brooklyn; CHS the Loop from the south, CHG the lakefront from the north.

| Id | Club | File |
|---|---|---|
| 0 | Boston Lanterns | BOS.md |
| 1 | New York Skyliners | NYS.md |
| 2 | Toronto Northmen | TOR.md |
| 3 | Baltimore Stevedores | BAL.md |
| 4 | Tampa Pelicans | TAM.md |
| 5 | Chicago Smokestacks | CHS.md |
| 6 | Cleveland Ironmen | CLE.md |
| 7 | Detroit Foundry | DET.md |
| 8 | Kansas City Cattlemen | KC.md |
| 9 | Minneapolis Loons | MIN.md |
| 10 | Anaheim Sunbirds | ANA.md |
| 11 | Houston Wildcatters | HOU.md |
| 12 | Dallas Wranglers | DAL.md |
| 13 | Seattle Foghorns | SEA.md |
| 14 | Oakland Redwoods | OAK.md |
| 15 | Philadelphia Bellringers | PHI.md |
| 16 | New York Empires | NYE.md |
| 17 | Atlanta Peachtrees | ATL.md |
| 18 | Washington Marshals | WAS.md |
| 19 | Miami Flamingos | MIA.md |
| 20 | Chicago Gales | CHG.md |
| 21 | Cincinnati Rivermen | CIN.md |
| 22 | Pittsburgh Forge | PIT.md |
| 23 | St. Louis Gateways | STL.md |
| 24 | Milwaukee Dairymen | MIL.md |
| 25 | Los Angeles Sunsets | LA.md |
| 26 | Arizona Scorpions (Phoenix) | ARI.md |
| 27 | Denver Summit | DEN.md |
| 28 | San Diego Sailors | SD.md |
| 29 | San Francisco Fogcutters | SF.md |
