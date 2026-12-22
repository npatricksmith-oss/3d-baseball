import * as T from 'three'

// Each club's city, drawn beyond its park as a low-poly silhouette. The
// tables come from docs/research/city-skylines, in bb_league CLUBS order
// (club 0..29 = park id). They are composed views, not surveys: the notes
// already shorten real distances, and overlapping towers are spread out and
// outlying landmarks brought toward the middle of the view. Each city's
// "As built" note says what was moved.
//
// Row: shape, bearing (degrees from straight out to centre, + to right
// field), distance (km), width, depth, height (m), finish, detail, name.
// The detail names a shape the common outline alone can't convey.

// 0  Boston
const BOS = [
  ['LowBlock', 0, 0.9, 700, 100, 25, 'Brick', '', 'Back Bay roofline'],
  ['Slab', 0, 1.47, 50, 20, 241, 'GlassBlue', '', 'John Hancock Tower'],
  ['TowerSpire', 3.8, 1.55, 45, 45, 228, 'Stone', 'Mast', 'Prudential Tower'],
  ['Cylinder', 9, 1.65, 40, 40, 226, 'GlassBlue', '', 'One Dalton'],
  ['Box', -9, 3, 45, 40, 209, 'GlassBlue', '', 'Millennium Tower'],
  ['Stepped', -7, 3.1, 60, 50, 211, 'GlassBlue', '', 'Winthrop Center'],
  ['Box', 1.7, 3.2, 45, 40, 206, 'GlassBlue', '', 'South Station Tower'],
  ['Slab', -2, 3.3, 40, 30, 187, 'Concrete', '', 'Federal Reserve Bank'],
  ['Cylinder', -5, 3.5, 50, 50, 183, 'Stone', '', 'One International Place'],
  ['Pyramid', -3.6, 3.5, 40, 40, 164, 'Stone', '', 'Two International Place'],
  ['TowerSpire', -11, 3.6, 25, 25, 151, 'Stone', 'Clock', 'Custom House Tower'],
  ['CableStayedBridge', -22, 2.32, 430, 30, 82, 'GlassDark', 'Zakim', 'Zakim Bridge'],
  ['Pyramid', -29, 3.9, 10, 10, 85, 'Stone', 'Obelisk', 'Bunker Hill Monument'],
  ['Water', -55, 0.8, 3000, 400, 0, 'GlassBlue', '', 'Charles River'],
  ['Water', -10, 4, 3000, 300, 0, 'GlassBlue', '', 'Boston Harbor'],
]

// 1  New York
const NYS = [
  ['TowerSpire', 1, 2.2, 55, 40, 381, 'Stone', 'Empire', 'Empire State Building'],
  ['TowerSpire', -5, 1.9, 35, 35, 320, 'Steel', 'Chrysler', 'Chrysler Building'],
  ['TowerSpire', -1.6, 2.12, 50, 40, 427, 'GlassBlue', '', 'One Vanderbilt'],
  ['Slab', -8, 1.9, 60, 50, 246, 'Stone', '', 'MetLife Building'],
  ['Slab', -11, 1.6, 50, 50, 279, 'Steel', 'Wedge', 'Citigroup Center'],
  ['Box', 4, 2.1, 28, 28, 426, 'Concrete', '', '432 Park Avenue'],
  ['Stepped', 7, 2.1, 18, 30, 435, 'GlassBlue', '', '111 West 57th Street'],
  ['Box', 10, 2.25, 30, 30, 472, 'GlassBlue', '', 'Central Park Tower'],
  ['TowerSpire', 13, 2, 55, 55, 366, 'GlassBlue', '', 'Bank of America Tower'],
  ['Slab', 16, 2.4, 60, 40, 390, 'GlassBlue', '', '30 Hudson Yards'],
  ['TowerSpire', -14, 4, 60, 60, 541, 'GlassBlue', 'Trade', 'One World Trade Center'],
  ['ArchBridge', -26, 2, 1100, 20, 60, 'Steel', 'Truss', 'Queensboro Bridge'],
  ['Ridge', 22, 0.9, 1000, 300, 20, 'GlassGreen', '', 'Central Park'],
  ['Water', -28, 0.8, 1500, 300, 0, 'GlassBlue', '', 'East River'],
  ['Water', 47, 3.5, 2000, 400, 0, 'GlassBlue', '', 'Hudson River'],
]

// 2  Toronto
const TOR = [
  ['Needle', 4, 2.49, 48, 30, 553, 'Concrete', 'CN', 'CN Tower'],
  ['Dome', 5, 1.6, 220, 220, 86, 'Concrete', '', 'Rogers Centre'],
  ['LowBlock', 2, 2.4, 200, 60, 30, 'Stone', '', 'Union Station roofline'],
  ['Box', -5, 2.5, 70, 50, 298, 'White', '', 'First Canadian Place'],
  ['Stepped', -7.6, 2.55, 65, 55, 275, 'Stone', '', 'Scotia Plaza'],
  ['TowerSpire', -2, 2.5, 60, 60, 261, 'GlassDark', '', 'TD Canada Trust Tower'],
  ['Box', -10, 2.7, 55, 45, 239, 'Steel', '', 'Commerce Court West'],
  ['Box', 10, 2.6, 60, 40, 243, 'GlassBlue', '', 'CIBC Square'],
  ['Box', 13, 2.8, 45, 45, 352, 'GlassBlue', '', 'Pinnacle One Yonge (SkyTower)'],
  ['Box', -17, 3.2, 45, 45, 272, 'GlassBlue', '', 'Aura'],
  ['Box', -25, 4, 35, 35, 257, 'GlassBlue', '', 'One Bloor'],
  ['LowBlock', 42, 3.3, 3000, 400, 10, 'GlassGreen', '', 'Toronto Islands'],
  ['Water', 57, 0.8, 1450, 800, 0, 'GlassBlue', '', 'Lake Ontario'],
]

// 3  Baltimore
const BAL = [
  ['LowBlock', -13, 1, 200, 80, 30, 'Brick', '', 'Domino Sugars refinery'],
  ['Ridge', -19, 2.2, 300, 100, 30, 'GlassGreen', '', 'Federal Hill'],
  ['TowerSpire', -8, 1.93, 27, 20, 88, 'Brick', 'Clock', 'Bromo-Seltzer Tower'],
  ['Box', -5, 2.7, 45, 35, 152, 'GlassBlue', '', '414 Light Street'],
  ['Box', 0, 2.5, 55, 40, 161, 'Concrete', '', '100 Light Street'],
  ['Box', 2, 2.9, 45, 40, 128, 'GlassDark', '', '100 East Pratt Street'],
  ['Stepped', 5, 3.1, 40, 40, 155, 'Stone', '', 'Bank of America Building'],
  ['Box', 7, 3.15, 50, 40, 150, 'GlassBlue', 'Beacon', 'Schaefer Building'],
  ['TowerSpire', 9, 2.95, 45, 40, 138, 'Stone', '', 'Commerce Place'],
  ['Cylinder', -2, 2.6, 50, 50, 124, 'GlassDark', 'Pentagon', 'Baltimore World Trade Center'],
  ['Box', 12, 2, 50, 40, 131, 'GlassBlue', '', 'Marriott Waterfront'],
  ['Box', 15, 1.9, 50, 40, 107, 'GlassBlue', '', 'Legg Mason Tower'],
  ['Water', 0, 0.8, 2500, 700, 0, 'GlassBlue', '', 'Inner Harbor and Northwest Harbor'],
  ['Stack', -14, 1, 13, 13, 56, 'Brick', '', 'Refinery'],
]

// 4  Tampa
const TAM = [
  ['TowerSpire', -15, 1.84, 100, 40, 40, 'Steel', 'Minarets', 'Plant Hall (Univ. of Tampa)'],
  ['Water', -11, 2.5, 150, 300, 0, 'GlassBlue', '', 'Hillsborough River'],
  ['Cylinder', -8, 2.42, 45, 38, 138, 'Concrete', '', 'Rivergate Tower'],
  ['Box', -5, 3.2, 50, 35, 140, 'GlassDark', '', 'Park Tower'],
  ['Box', -1, 2.9, 50, 40, 176, 'GlassBlue', '', 'Bank of America Plaza'],
  ['Stepped', 2, 3.1, 45, 40, 164, 'GlassBlue', '', 'One Tampa City Center'],
  ['Stepped', -3, 2.65, 45, 45, 176, 'Stone', '', '100 North Tampa'],
  ['Box', 4, 3.5, 35, 35, 140, 'GlassBlue', '', 'Element'],
  ['Box', 9, 2.9, 45, 40, 160, 'GlassBlue', '', 'Truist Place'],
  ['LowBlock', 0, 2.2, 220, 80, 30, 'Concrete', '', 'Tampa Convention Center'],
  ['Stadium', 17, 2.25, 140, 140, 35, 'Concrete', '', 'Channelside arena'],
  ['LowBlock', 5, 2, 300, 100, 40, 'GlassBlue', '', 'Harbour Island towers'],
  ['Water', 29, 0.9, 2400, 700, 0, 'GlassBlue', '', 'Hillsborough Bay and Port of Tampa'],
  ['LowBlock', -22, 0.8, 144, 12, 34, 'GlassDark', 'Palms', 'Palm row'],
]

// 5  Chicago
const CHS = [
  ['Stepped', 0, 2.2, 70, 70, 442, 'GlassDark', 'Willis', 'Willis Tower'],
  ['TowerSpire', -3, 2.05, 40, 40, 293, 'White', '', '311 South Wacker'],
  ['Pyramid', 7, 2.1, 40, 40, 184, 'Stone', '', 'Chicago Board of Trade'],
  ['Cylinder', -7, 2.5, 105, 60, 179, 'Concrete', 'Corncobs', 'Marina City'],
  ['TowerSpire', 10, 3.15, 55, 45, 423, 'GlassBlue', 'Setbacks', 'Trump International'],
  ['TowerSpire', 5, 4, 70, 50, 344, 'GlassDark', 'Hancock', '875 North Michigan (Hancock Center)'],
  ['TowerSpire', 13, 3, 40, 40, 303, 'White', '', 'Two Prudential Plaza'],
  ['Slab', 16, 3, 55, 55, 346, 'White', '', 'Aon Center'],
  ['TowerSpire', 19, 3.4, 50, 50, 365, 'GlassGreen', 'Facets', 'St. Regis Chicago (Vista Tower)'],
  ['Cylinder', 22, 3.6, 60, 60, 197, 'GlassDark', '', 'Lake Point Tower'],
  ['Stack', -22, 1, 12, 12, 70, 'Brick', '', 'Chimneys'],
  ['Stack', -19, 0.8, 10, 10, 55, 'Brick', '', 'Chimney, shorter'],
  ['LowBlock', 0, 0.8, 600, 100, 25, 'Brick', '', 'Rail yard and warehouses'],
  ['Water', 51, 3.3, 3850, 1000, 0, 'GlassBlue', '', 'Lake Michigan'],
  ['Water', 0, 1, 490, 60, 0, 'GlassBlue', '', 'South-Branch'],
]

// 6  Cleveland
const CLE = [
  ['Pyramid', -2, 1.9, 55, 55, 288.7, 'Stone', '', 'Key Tower'],
  ['Stepped', -6, 1.75, 45, 45, 215.8, 'Stone', 'Cupola', 'Terminal Tower'],
  ['Stepped', 2, 1.85, 50, 50, 200.6, 'GlassDark', '', '200 Public Square'],
  ['Box', -13, 2.3, 50, 40, 187.8, 'GlassBlue', '', 'Sherwin-Williams HQ'],
  ['Slab', 9, 2.1, 70, 25, 161.2, 'Concrete', '', 'Erieview Tower'],
  ['Box', 15, 2.1, 45, 45, 137.2, 'GlassBlue', 'Wedge', 'One Cleveland Center'],
  ['Box', 5, 1.95, 45, 45, 135.9, 'Stone', '', 'Fifth Third Center'],
  ['Slab', 4, 2.2, 70, 35, 128, 'Concrete', '', 'Justice Center'],
  ['Box', -17, 2.1, 40, 40, 131.1, 'Stone', '', 'Federal Courthouse'],
  ['Box', 18, 2.4, 45, 40, 125, 'GlassDark', '', 'PNC Center'],
  ['ArchBridge', -34, 1.7, 450, 25, 30, 'Stone', '', 'Hope Memorial Bridge'],
  ['ArchBridge', -24, 2.3, 500, 25, 60, 'Steel', '', 'Detroit-Superior Bridge'],
  ['Stadium', -9, 2.6, 300, 250, 50, 'Concrete', '', 'Lakefront football stadium'],
  ['LowBlock', -39, 1, 400, 150, 25, 'Brick', '', 'Flats warehouses'],
  ['Water', 5, 3.4, 3000, 600, 1, 'GlassBlue', '', 'Lake Erie'],
]

// 7  Detroit
const DET = [
  ['Cylinder', -21, 1.32, 57, 57, 221.5, 'GlassDark', '', 'Renaissance Center Hotel'],
  ['Cylinder', -21, 1.41, 168, 45, 155, 'GlassDark', 'Satellites', 'RenCen Towers 100-400'],
  ['Stepped', -6, 1.55, 50, 50, 207.3, 'GlassBlue', '', "Hudson's Tower"],
  ['TowerSpire', -11, 1.5, 45, 45, 188.7, 'Stone', 'Pinnacles', 'Ally Detroit Center'],
  ['Stepped', -13.5, 1.6, 40, 40, 173.3, 'Stone', 'Beacon', 'Penobscot Building'],
  ['Stepped', -16, 1.7, 40, 40, 151, 'Brick', '', 'Guardian Building'],
  ['Stepped', -2.5, 1.7, 40, 35, 140.4, 'Stone', '', 'Book Tower'],
  ['Box', -8.5, 1.7, 40, 40, 138.7, 'GlassDark', '', '150 West Jefferson'],
  ['Stepped', 26, 3.9, 60, 40, 135.5, 'Copper', '', 'Fisher Building'],
  ['SuspensionBridge', -29, 3.7, 560, 20, 118, 'Steel', '', 'Ambassador Bridge'],
  ['LowBlock', -40, 1.7, 500, 100, 70, 'GlassBlue', '', 'Windsor skyline (Canada)'],
  ['Stadium', 4, 1.45, 250, 200, 45, 'Concrete', '', 'Ford Field area stadiums'],
  ['Water', -54, 1, 2500, 400, 1, 'GlassBlue', '', 'Detroit River'],
]

// 8  Kansas City
const KC = [
  ['TowerSpire', 10, 2, 45, 45, 189.9, 'Stone', 'Cupola', 'One Kansas City Place'],
  ['Box', 12.5, 2.1, 45, 45, 180.1, 'GlassDark', '', 'Town Pavilion'],
  ['Stack', 0, 2.1, 225, 12, 100, 'Concrete', 'Bartle', 'Bartle Hall pylons'],
  ['Stepped', 5, 2.1, 40, 40, 146.6, 'Stone', 'Beacon', 'Power and Light Building'],
  ['TowerSpire', 18, 2.4, 35, 35, 138.3, 'Stone', 'TwinSpire', '909 Walnut'],
  ['Stepped', 21, 2, 40, 40, 135, 'Stone', '', 'Kansas City City Hall'],
  ['Box', 14.5, 2.05, 40, 40, 129.5, 'GlassBlue', '', '1201 Walnut'],
  ['Slab', 16, 2.4, 50, 25, 124.1, 'GlassDark', '', 'Commerce Tower'],
  ['Box', 24, 2, 35, 35, 115.5, 'Brick', '', 'Oak Tower'],
  ['Box', -21, 1.95, 45, 45, 153.6, 'Concrete', '', 'Sheraton Crown Center'],
  ['LowBlock', -18, 1.4, 150, 60, 40, 'Stone', '', 'Union Station'],
  ['TowerSpire', -24, 1.4, 30, 30, 66, 'Stone', 'Obelisk', 'Liberty Memorial tower'],
  ['Water', 20, 3.9, 3000, 300, 1, 'GlassBlue', '', 'Missouri River'],
  ['Ridge', -27, 3.8, 1500, 100, 60, 'Sand', '', 'Kansas-side bluffs'],
]

// 9  Minneapolis
const MIN = [
  ['Stepped', 3, 2, 55, 55, 241.4, 'GlassBlue', 'Facets', 'IDS Center'],
  ['Stepped', -5, 2.2, 45, 45, 236.5, 'GlassBlue', 'Halo', 'Capella Tower'],
  ['Stepped', -2.7, 2.2, 50, 50, 236.3, 'Stone', '', 'Wells Fargo Center'],
  ['Box', 0, 2.1, 40, 40, 203.6, 'GlassDark', '', '33 South Sixth'],
  ['Box', 9, 2.3, 40, 40, 177.2, 'GlassBlue', '', 'Two22'],
  ['Box', -7.4, 2.2, 45, 45, 171, 'GlassDark', '', 'US Bank Plaza'],
  ['Pyramid', 6, 2.2, 30, 30, 136.2, 'Stone', '', 'Foshay Tower'],
  ['Box', 13, 2.25, 40, 40, 149.9, 'GlassGreen', '', 'Target Plaza South'],
  ['Box', -13.5, 2.8, 40, 40, 166.7, 'GlassBlue', '', 'Eleven on the River'],
  ['Stack', -18, 2.45, 85, 40, 55, 'Brick', 'Silos', 'Mill City silos'],
  ['ArchBridge', -26, 2.35, 590, 9, 18, 'Stone', 'Viaduct', 'Stone Arch Bridge'],
  ['LowBlock', 15, 0.9, 500, 80, 30, 'Brick', '', 'Warehouse blocks of the North Loop'],
  ['Water', -47, 1.3, 1200, 150, 1, 'GlassBlue', '', 'Mississippi River'],
  ['LowBlock', -2, 1.6, 420, 80, 28, 'Brick', '', 'North-Loop'],
]

// 10  Anaheim
const ANA = [
  ['Mountain', -15, 1.15, 120, 120, 45, 'White', 'Snow', 'Matterhorn'],
  ['Dome', -8, 1.3, 90, 90, 36, 'White', '', 'Space Mountain'],
  ['TowerSpire', -11, 1, 40, 40, 23, 'Stone', 'Minarets', 'Sleeping Beauty Castle'],
  ['Box', 6, 1, 40, 40, 56, 'Stone', '', 'California Adventure tower'],
  ['LowBlock', 13, 1.5, 250, 100, 25, 'Stone', '', 'Anaheim Convention Center'],
  ['LowBlock', 0, 2.5, 500, 150, 60, 'GlassBlue', '', 'Platinum Triangle blocks'],
  ['Dome', -3, 2.8, 150, 120, 40, 'Concrete', '', 'Honda Center'],
  ['Stack', 1, 1.9, 42, 20, 70, 'Steel', 'BigA', 'Angel Stadium Big A'],
  ['Ridge', -20, 3.5, 2500, 500, 150, 'Sand', '', 'Anaheim Hills foothills'],
  ['Ridge', 0, 7.4, 8500, 800, 900, 'Sand', '', 'Santa Ana Mountains'],
  ['Mountain', 8, 9, 2900, 600, 1690, 'Sand', '', 'Santiago Peak'],
  ['Mountain', 2, 9, 2900, 600, 1630, 'Sand', '', 'Modjeska Peak'],
]

// 11  Houston
const HOU = [
  ['Box', 8, 2, 45, 45, 305.4, 'Stone', 'Pentagon', 'JPMorgan Chase Tower'],
  ['Box', -1, 2.3, 45, 45, 302.4, 'GlassGreen', 'Facets', 'Wells Fargo Plaza'],
  ['Stepped', 3, 2.3, 68, 45, 237.8, 'Stone', 'Dutch', 'TC Energy Center'],
  ['Pyramid', -6, 2.7, 51, 40, 232.3, 'Stone', 'Terraces', 'Heritage Plaza'],
  ['Box', -3, 2.4, 45, 45, 230.4, 'GlassDark', '', 'Enterprise Plaza'],
  ['Slab', -9, 2, 40, 35, 230.1, 'GlassBlue', '', '609 Main at Texas'],
  ['Box', -13, 2.3, 40, 40, 225.9, 'GlassBlue', '', 'CenterPoint Energy Plaza'],
  ['Box', 11, 2, 40, 40, 224, 'GlassBlue', '', 'Texas Tower'],
  ['Box', -16, 2.6, 40, 40, 223.1, 'GlassDark', '', '1600 Smith'],
  ['TowerSpire', -22, 4, 45, 45, 274.6, 'GlassDark', '', 'Williams Tower'],
  ['LowBlock', 0, 1.2, 600, 30, 15, 'Concrete', '', 'I-45 and US-59 elevated freeways'],
  ['Water', 35, 1.6, 800, 100, 1, 'GlassBlue', '', 'Buffalo Bayou'],
  ['Dome', -38, 3.7, 220, 220, 63, 'White', '', 'Astrodome'],
]

// 12  Dallas
const DAL = [
  ['Box', -2, 2.6, 55, 55, 281, 'GlassBlue', '', 'Bank of America Plaza'],
  ['TowerSpire', -5, 2.8, 50, 50, 270, 'GlassDark', '', 'Renaissance Tower'],
  ['Box', -8, 3.3, 45, 45, 240, 'GlassDark', '', 'Comerica Bank Tower'],
  ['Slab', -21, 3.5, 70, 28, 225, 'GlassDark', 'Keyhole', 'Chase Tower'],
  ['Stepped', -15, 2.8, 55, 55, 220, 'GlassGreen', 'Wedge', 'Fountain Place'],
  ['Box', -18, 3.2, 40, 40, 209, 'Stone', '', 'Trammell Crow Center'],
  ['Box', -10, 3.4, 40, 40, 200, 'GlassDark', '', '1700 Pacific'],
  ['Box', -12, 3.2, 40, 40, 197, 'GlassDark', '', 'Santander Tower'],
  ['Stepped', -6.5, 3.1, 40, 40, 192, 'GlassBlue', '', 'Energy Plaza'],
  ['Needle', 8, 2.2, 41, 20, 171, 'Steel', 'Globe', 'Reunion Tower'],
  ['CableStayedBridge', -10, 1.38, 368, 25, 122, 'White', 'Hunt', 'Margaret Hunt Hill Bridge'],
  ['Ridge', 0, 1.4, 900, 60, 8, 'Concrete', '', 'Trinity River levee'],
  ['LowBlock', 3, 2.3, 400, 80, 35, 'Brick', '', 'West End low block'],
  ['Water', 0, 1.5, 2900, 80, 0, 'GlassBlue', '', 'Trinity River'],
]

// 13  Seattle
const SEA = [
  ['Stepped', 6, 1.6, 55, 55, 286, 'GlassDark', 'Setbacks', 'Columbia Center'],
  ['Pyramid', 3, 1.35, 25, 25, 142, 'White', '', 'Smith Tower'],
  ['Box', -5, 2, 30, 30, 157, 'Concrete', 'Pedestal', 'Rainier Tower'],
  ['Slab', -8, 2.1, 40, 30, 258, 'GlassBlue', '', 'Rainier Square Tower'],
  ['Box', -11, 2, 45, 45, 235, 'GlassBlue', '', '1201 Third Avenue'],
  ['Box', 0, 2.1, 40, 40, 230, 'Stone', '', 'Two Union Square'],
  ['Box', 11, 1.7, 45, 40, 220, 'GlassBlue', '', 'Seattle Municipal Tower'],
  ['Box', -2, 1.8, 45, 45, 190, 'Steel', '', 'Safeco Plaza (1001 4th)'],
  ['Needle', -20, 2.12, 52, 40, 184, 'Steel', 'Saucer', 'Space Needle'],
  ['Cylinder', -25, 1.9, 50, 10, 53, 'White', 'Wheel', 'Seattle Great Wheel'],
  ['Stadium', 17, 1.63, 200, 200, 40, 'Concrete', '', 'Lumen Field'],
  ['Crane', -29, 1.4, 190, 10, 70, 'RedSteel', '', 'Harbor Island cranes'],
  ['Ridge', -78, 4, 2500, 200, 450, 'Stone', 'Snow', 'Olympic Mountains'],
  ['Ridge', 20, 3, 2000, 300, 70, 'GlassGreen', '', 'First Hill / Capitol Hill'],
  ['Water', -54, 1, 1360, 1200, 0, 'GlassBlue', '', 'Elliott Bay'],
  ['Mountain', 24, 4, 2350, 700, 515, 'White', 'Snow', 'Rainier'],
]

// 14  Oakland
const OAK = [
  ['Stepped', 3, 1.2, 45, 45, 98, 'White', 'Cupola', 'Oakland City Hall'],
  ['Box', 7, 0.95, 40, 40, 110, 'GlassDark', '', '1111 Broadway'],
  ['TowerSpire', 12, 1.05, 18, 18, 94, 'Copper', 'Clock', 'Tribune Tower'],
  ['Box', 15, 1.4, 35, 35, 114, 'GlassBlue', '', '17th and Broadway'],
  ['Box', 9, 1.7, 40, 40, 120, 'GlassBlue', '', '1900 Broadway'],
  ['Box', 18, 1.15, 40, 40, 123, 'GlassBlue', '', 'Atlas'],
  ['Slab', 22, 2, 50, 25, 123, 'GlassBlue', '', 'Ordway Building'],
  ['Slab', 25, 1.32, 55, 30, 119, 'White', '', 'Kaiser Center'],
  ['Box', 27, 1.75, 38, 38, 113, 'Stone', '', 'Lake Merritt Plaza'],
  ['LowBlock', -4, 0.9, 300, 100, 20, 'Brick', '', 'Old Oakland low block'],
  ['SuspensionBridge', -31, 3.2, 730, 30, 160, 'Steel', 'EastSpan', 'Bay Bridge east span'],
  ['Crane', -16, 1.2, 185, 10, 90, 'RedSteel', '', 'Port cranes'],
  ['Ridge', 34, 4, 3000, 400, 350, 'Sand', '', 'Oakland Hills'],
  ['Water', 33, 2.3, 1200, 600, 0, 'GlassBlue', '', 'Lake Merritt'],
  ['Water', -52, 0.8, 1500, 600, 0, 'GlassBlue', '', 'San Francisco Bay'],
]

// 15  Philadelphia
const PHI = [
  ['Box', -13, 3.4, 40, 40, 339, 'GlassBlue', 'Offset', 'Comcast Technology Center'],
  ['Slab', -10, 3.3, 45, 45, 297, 'GlassBlue', '', 'Comcast Center'],
  ['TowerSpire', -6, 3.1, 55, 55, 288, 'GlassBlue', 'Chrysler', 'One Liberty Place'],
  ['Stepped', -3, 3, 55, 55, 258, 'GlassBlue', 'Gables', 'Two Liberty Place'],
  ['Box', -16, 3.2, 50, 50, 241, 'Stone', '', 'BNY Mellon Center'],
  ['Box', -8, 3.4, 45, 45, 225, 'GlassBlue', '', 'Three Logan Square'],
  ['Box', -28, 3.4, 45, 45, 222, 'GlassBlue', '', 'FMC Tower (Cira Centre South)'],
  ['Box', -19, 3.35, 95, 40, 174, 'Stone', '', 'Commerce Square'],
  ['TowerSpire', 5, 2.29, 130, 130, 167, 'Stone', 'Clock', 'City Hall'],
  ['Box', 0, 2.9, 35, 35, 188, 'GlassBlue', '', 'W Philadelphia'],
  ['SuspensionBridge', 25, 2.96, 700, 25, 117, 'GlassDark', '', 'Benjamin Franklin Bridge'],
  ['Water', 41, 2.3, 2300, 400, 0, 'GlassBlue', '', 'Delaware River'],
  ['LowBlock', -32, 1, 500, 100, 20, 'Brick', '', 'Rowhouse low blocks'],
]

// 16  New York
const NYE = [
  ['TowerSpire', -12, 3.8, 65, 65, 541, 'GlassBlue', 'Trade', 'One World Trade Center'],
  ['Slab', -9, 3.6, 50, 40, 329, 'GlassDark', '', 'Three World Trade Center'],
  ['TowerSpire', -6, 3.15, 35, 35, 283, 'Stone', 'Patina', '40 Wall Street'],
  ['TowerSpire', -4, 3.75, 40, 40, 241, 'Stone', 'Patina', 'Woolworth Building'],
  ['TowerSpire', -2, 3.1, 35, 35, 290, 'Stone', '', '70 Pine Street'],
  ['Box', 0, 3.65, 40, 40, 265, 'Steel', '', '8 Spruce Street'],
  ['TowerSpire', 3, 3.9, 110, 60, 180, 'Stone', '', 'Municipal Building'],
  ['SuspensionBridge', 12, 2.16, 460, 25, 85, 'Stone', 'Brooklyn', 'Brooklyn Bridge'],
  ['SuspensionBridge', 22, 3.2, 451, 30, 102, 'Steel', '', 'Manhattan Bridge'],
  ['SuspensionBridge', 31, 4, 490, 30, 102, 'Steel', '', 'Williamsburg Bridge'],
  ['Needle', -36, 2.35, 31, 15, 93, 'Copper', 'Liberty', 'Statue of Liberty'],
  ['LowBlock', -18, 1.2, 600, 150, 20, 'Concrete', '', 'Governors Island'],
  ['Water', -20, 0.8, 3000, 1200, 0, 'GlassBlue', '', 'New York Upper Bay'],
]

// 17  Atlanta
const ATL = [
  ['TowerSpire', -12, 2.4, 50, 50, 312, 'GlassDark', 'Gilt', 'Bank of America Plaza'],
  ['Box', -18, 2.45, 50, 50, 264, 'Stone', '', 'Truist Plaza'],
  ['TowerSpire', -7, 3.95, 45, 45, 250, 'Stone', '', 'One Atlantic Center'],
  ['TowerSpire', -21, 1.95, 45, 45, 235, 'Stone', 'TwinSpire', '191 Peachtree Tower'],
  ['Box', -9, 3.8, 40, 40, 228, 'GlassBlue', '', '1072 West Peachtree'],
  ['Cylinder', -26, 2.05, 70, 70, 220, 'GlassDark', '', 'Westin Peachtree Plaza'],
  ['Box', -23, 2.3, 45, 45, 213, 'Stone', '', 'Georgia-Pacific Tower'],
  ['Box', -4, 4, 40, 40, 211, 'GlassBlue', '', 'Promenade II'],
  ['Box', -15, 2.9, 40, 40, 206, 'Stone', '', 'Tower Square'],
  ['Box', -2, 3.9, 40, 40, 200, 'GlassBlue', '', '1180 Peachtree'],
  ['Dome', -32, 1.45, 105, 80, 75, 'Copper', 'Gilt', 'Georgia State Capitol'],
  ['Stadium', -37, 2.35, 300, 300, 85, 'White', '', 'Mercedes-Benz Stadium'],
  ['Mountain', 32, 4, 1800, 600, 251, 'Stone', '', 'Stone Mountain'],
  ['Ridge', 0, 1.5, 3000, 100, 25, 'GlassGreen', '', 'Tree canopy'],
  ['LowBlock', -5, 0.9, 400, 80, 30, 'Brick', '', 'Railyard low blocks'],
]

// 18  Washington
const WAS = [
  ['Pyramid', -17, 2.34, 19, 17, 169, 'White', 'Obelisk', 'Washington Monument'],
  ['Dome', 9, 1.57, 95, 100, 88, 'White', 'Capitol', 'US Capitol dome'],
  ['LowBlock', 9, 1.68, 230, 60, 30, 'Concrete', '', 'Capitol wings'],
  ['TowerSpire', -3, 2.8, 30, 30, 96, 'Stone', 'Clock', 'Old Post Office tower'],
  ['LowBlock', 22, 1.7, 170, 60, 35, 'Stone', '', 'Library of Congress block'],
  ['LowBlock', -2, 2.6, 220, 80, 40, 'Stone', '', 'Federal Triangle block'],
  ['Dome', -23, 2.6, 50, 50, 30, 'White', '', 'Jefferson Memorial'],
  ['Box', -27, 3.6, 60, 35, 30, 'White', '', 'Lincoln Memorial'],
  ['TowerSpire', -7, 4, 40, 120, 92, 'Stone', 'Pinnacles', 'Washington National Cathedral'],
  ['Slab', -20, 3.8, 150, 60, 30, 'White', '', 'Kennedy Center'],
  ['Box', -30, 4, 40, 40, 120, 'GlassDark', '', 'Rosslyn tower cluster'],
  ['Dome', 30, 4, 60, 80, 100, 'Stone', '', 'Basilica of the National Shrine'],
  ['Ridge', -29, 4, 800, 80, 60, 'Concrete', '', 'Arlington bluff'],
  ['LowBlock', 37, 1.2, 300, 80, 25, 'Brick', '', 'Capitol Hill rowhouse filler'],
  ['Water', -55, 0.8, 770, 120, 0, 'GlassBlue', '', 'Anacostia'],
  ['Water', -38, 3.8, 700, 200, 0, 'GlassBlue', '', 'Potomac'],
]

// 19  Miami
const MIA = [
  ['TowerSpire', 19, 2.3, 45, 40, 265, 'GlassBlue', '', 'Panorama Tower'],
  ['Stepped', -3, 2.9, 40, 40, 250, 'GlassBlue', 'Sail', 'Aston Martin Residences'],
  ['Box', 9, 2.6, 45, 40, 240, 'GlassBlue', '', 'Four Seasons Hotel Miami'],
  ['Box', -11, 2.7, 55, 40, 233, 'GlassDark', '', 'Southeast Financial Center'],
  ['Box', 13, 2.4, 50, 45, 221, 'GlassBlue', '', '830 Brickell'],
  ['Stepped', -7, 2.6, 45, 40, 190, 'Concrete', 'Rounded', 'Miami Tower'],
  ['TowerSpire', -27, 3, 40, 40, 216, 'White', '', 'One Thousand Museum'],
  ['Box', -31, 3.1, 40, 40, 214, 'GlassBlue', '', 'Marquis Miami'],
  ['TowerSpire', -21, 2.8, 25, 25, 78, 'Sand', 'Cupola', 'Freedom Tower'],
  ['LowBlock', 14, 2.3, 600, 100, 100, 'GlassBlue', '', 'Brickell mid-rise fill'],
  ['LowBlock', -12, 2.5, 500, 100, 90, 'Concrete', '', 'Downtown mid-rise fill'],
  ['Water', 15, 3.3, 9200, 420, 0, 'GlassBlue', '', 'Biscayne Bay'],
  ['Crane', 2, 4, 240, 10, 60, 'RedSteel', '', 'Port Miami cranes'],
  ['LowBlock', 28, 4, 800, 20, 25, 'Concrete', '', 'Rickenbacker Causeway bridge'],
  ['LowBlock', -21, 4, 800, 60, 80, 'Concrete', '', 'Miami Beach condo strip'],
  ['LowBlock', -17, 0.8, 144, 12, 34, 'GlassDark', 'Palms', 'Palm row'],
]

// 20  Chicago
const CHG = [
  ['Stepped', 8, 3.7, 69, 69, 442, 'GlassDark', 'Willis', 'Willis Tower'],
  ['TowerSpire', -21, 1.96, 80, 50, 344, 'GlassDark', 'Hancock', '875 N Michigan (Hancock Center)'],
  ['TowerSpire', -6, 2.6, 55, 55, 423, 'GlassBlue', 'Setbacks', 'Trump International Hotel & Tower'],
  ['Slab', -16, 3.1, 60, 60, 346, 'White', '', 'Aon Center'],
  ['Stepped', -13, 2.9, 45, 45, 363, 'GlassBlue', 'Facets', 'St. Regis Chicago (Vista Tower)'],
  ['TowerSpire', -10, 3.2, 40, 40, 303, 'White', '', 'Two Prudential Plaza'],
  ['Stepped', -8, 3.1, 50, 50, 183, 'Stone', '', 'One Prudential Plaza'],
  ['TowerSpire', -17.8, 1.5, 12, 12, 47, 'Stone', '', 'Water Tower'],
  ['Cylinder', -32, 2.7, 50, 50, 197, 'GlassDark', '', 'Lake Point Tower'],
  ['LowBlock', -27, 2, 400, 80, 130, 'Concrete', '', 'Streeterville lakeshore fill'],
  ['LowBlock', -36, 3.1, 1010, 100, 15, 'Concrete', '', 'Navy Pier'],
  ['Cylinder', -36, 3.1, 60, 5, 60, 'Steel', 'Wheel', 'Navy Pier Centennial Wheel'],
  ['LowBlock', 3, 3.4, 800, 100, 150, 'Stone', '', 'Loop mid-rise fill'],
  ['TowerSpire', 11, 3.85, 40, 40, 293, 'White', '', '311 S Wacker'],
  ['Water', -61, 0.8, 950, 680, 0, 'GlassBlue', '', 'Lake Michigan'],
  ['LowBlock', 38, 3.5, 800, 100, 60, 'Brick', '', 'West-side low skyline'],
]

// 21  Cincinnati
const CIN = [
  ['TowerSpire', 11, 2, 45, 45, 203, 'GlassBlue', 'Tiara', 'Great American Tower'],
  ['Stepped', 0, 2.1, 45, 45, 175, 'Stone', 'Beacon', 'Carew Tower'],
  ['TowerSpire', -3, 2, 30, 30, 151, 'Stone', '', 'Fourth and Vine Tower'],
  ['Box', 6, 1.95, 40, 40, 143, 'GlassDark', '', 'Scripps Center'],
  ['Box', 3, 2.05, 45, 40, 129, 'GlassDark', '', 'Fifth Third Center'],
  ['TowerSpire', 8, 2.2, 30, 25, 110, 'Stone', '', 'Procter & Gamble Towers'],
  ['LowBlock', -6, 2, 350, 80, 60, 'Concrete', '', 'Convention centre and downtown fill'],
  ['SuspensionBridge', 11, 1.05, 320, 12, 70, 'Stone', 'Roebling', 'Roebling Suspension Bridge'],
  ['ArchBridge', 35, 1.7, 810, 6, 22, 'Steel', 'Truss', 'Purple People Bridge'],
  ['ArchBridge', -29, 1.7, 530, 30, 30, 'Steel', 'Truss', 'Brent Spence Bridge'],
  ['Stadium', 18, 1.6, 220, 220, 30, 'Concrete', '', 'Riverfront ballpark'],
  ['Ridge', 29, 3.5, 800, 400, 80, 'Sand', '', 'Mount Adams hill'],
  ['Ridge', 0, 4, 3000, 600, 100, 'Concrete', '', 'Cincinnati hills (Clifton basin rim)'],
  ['Water', 0, 0.8, 2600, 520, 0, 'GlassGreen', '', 'Ohio River'],
]

// 22  Pittsburgh
const PIT = [
  ['Box', -24, 1.82, 65, 65, 256, 'Steel', 'Iron', 'U.S. Steel Tower'],
  ['Box', -21, 2.1, 50, 50, 221, 'Stone', '', 'BNY Mellon Center'],
  ['TowerSpire', -7, 1.47, 55, 55, 194, 'GlassBlue', 'Pinnacles', 'One PPG Place'],
  ['Box', -11, 1.5, 45, 40, 188, 'GlassBlue', 'Wedge', 'Fifth Avenue Place'],
  ['Box', -18, 1.8, 50, 50, 188, 'GlassDark', '', 'One Oxford Centre'],
  ['Pyramid', -29, 2, 40, 40, 177, 'Stone', '', 'Gulf Tower'],
  ['Pyramid', -26, 1.9, 28, 28, 145, 'Stone', 'Patina', 'Koppers Tower'],
  ['Box', -14, 1.6, 40, 35, 166, 'GlassGreen', '', 'Tower at PNC Plaza'],
  ['TowerSpire', -38, 4, 40, 40, 163, 'Stone', '', 'Cathedral of Learning'],
  ['SuspensionBridge', -12, 0.8, 124, 10, 40, 'Sand', 'Gold', 'Roberto Clemente Bridge (6th St)'],
  ['SuspensionBridge', -23.5, 0.9, 132, 10, 40, 'Sand', 'Gold', 'Andy Warhol Bridge (7th St)'],
  ['SuspensionBridge', -34.5, 1, 140, 10, 40, 'Sand', 'Gold', 'Rachel Carson Bridge (9th St)'],
  ['ArchBridge', 28, 1, 200, 20, 25, 'Steel', '', 'Fort Duquesne Bridge'],
  ['Needle', 22, 1.2, 20, 20, 46, 'White', 'Fountain', 'Point State Park fountain'],
  ['Ridge', 22, 2.8, 2800, 400, 130, 'Sand', '', 'Mt Washington'],
  ['Water', -8, 0.8, 1900, 420, 0, 'GlassBlue', '', 'Allegheny'],
  ['Water', 48, 1.2, 980, 300, 0, 'GlassBlue', '', 'Ohio'],
]

// 23  St. Louis
const STL = [
  ['Arch', 4, 1.85, 192, 20, 192, 'Steel', '', 'Gateway Arch'],
  ['TowerSpire', -4, 2.3, 40, 40, 181, 'Stone', 'Patina', 'One Metropolitan Square'],
  ['Box', -18, 2.4, 45, 40, 179, 'GlassDark', '', '909 Chestnut Street'],
  ['Box', -22, 2.2, 90, 60, 173, 'Stone', '', 'Thomas F. Eagleton US Courthouse'],
  ['TowerSpire', -13, 2.7, 45, 40, 180, 'Stone', '', 'One US Bank Plaza'],
  ['Box', -15, 2.5, 40, 40, 122, 'Stone', '', 'Laclede Gas Building'],
  ['Stepped', -25, 2.3, 40, 40, 140, 'Stone', '', 'Southwestern Bell Building'],
  ['Pyramid', -28, 2.4, 50, 50, 117, 'Stone', '', 'Civil Courts Building'],
  ['Dome', -8, 2.2, 60, 60, 59, 'Stone', 'Patina', 'Old Courthouse'],
  ['ArchBridge', 11, 2.9, 520, 15, 30, 'Steel', '', 'Eads Bridge'],
  ['CableStayedBridge', -5, 4, 500, 25, 133, 'White', '', 'Stan Musial Veterans Memorial Bridge'],
  ['ArchBridge', 30, 1.3, 660, 30, 25, 'Concrete', '', 'Poplar Street Bridge'],
  ['Water', 50, 1.2, 1680, 500, 0, 'Sand', '', 'Mississippi River'],
  ['LowBlock', -32, 2.5, 600, 100, 60, 'Brick', '', 'Downtown fill'],
]

// 24  Milwaukee
const MIL = [
  ['Box', 2, 3.3, 50, 50, 183, 'GlassDark', 'Braced', 'U.S. Bank Center'],
  ['Box', 4, 3.5, 45, 40, 169, 'GlassBlue', '', 'Northwestern Mutual Tower and Commons'],
  ['Pyramid', -1, 3.4, 35, 35, 106, 'GlassBlue', '', 'Northwestern Mutual North Tower'],
  ['TowerSpire', -6, 3.4, 38, 38, 167, 'Stone', '', '100 East Wisconsin'],
  ['Box', -9, 3.6, 40, 40, 130, 'GlassBlue', '', 'Associated Bank River Center'],
  ['TowerSpire', -4, 3.7, 25, 25, 108, 'Brick', 'Clock', 'Milwaukee City Hall'],
  ['TowerSpire', -13, 3.7, 30, 30, 85, 'Stone', '', 'Wisconsin Tower'],
  ['Slab', 6, 3.12, 55, 25, 164, 'GlassBlue', '', 'The Couture'],
  ['Arch', 12, 1.72, 112, 30, 30, 'White', 'Wings', 'Milwaukee Art Museum (Quadracci Pavilion)'],
  ['ArchBridge', -6, 1.35, 490, 25, 37, 'Steel', 'Hoan', 'Hoan Bridge'],
  ['Box', -24, 1.6, 18, 18, 85, 'Stone', 'Clock', 'Allen-Bradley Clock Tower'],
  ['Dome', -28, 1.48, 40, 60, 65, 'Copper', '', 'Basilica of St. Josaphat'],
  ['Water', 57, 1, 1660, 1500, 0, 'GlassBlue', '', 'Lake Michigan'],
  ['Water', -3, 1.4, 560, 180, 0, 'GlassBlue', '', 'Harbour'],
]

// 25  Los Angeles
const LA = [
  ['TowerSpire', -2, 2.68, 55, 45, 335, 'GlassDark', 'Sail', 'Wilshire Grand Center'],
  ['Stepped', -9, 2.8, 61, 55, 310, 'Concrete', 'Library', 'U.S. Bank Tower'],
  ['Box', -6, 3.1, 50, 50, 262, 'GlassDark', '', 'Aon Center'],
  ['Box', -17, 2.7, 40, 40, 229, 'GlassDark', '', 'Two California Plaza'],
  ['Box', -14, 2.9, 45, 45, 228, 'GlassBlue', '', 'Gas Company Tower'],
  ['Box', -20, 2.6, 45, 45, 226, 'GlassDark', '', 'Wells Fargo Tower'],
  ['Box', -11, 2.8, 45, 45, 224, 'GlassBlue', '', 'Bank of America Plaza'],
  ['Box', -4, 3.4, 45, 45, 221, 'GlassDark', '', '777 Tower'],
  ['Pyramid', -26, 2.2, 35, 35, 138, 'White', 'Terraces', 'Los Angeles City Hall'],
  ['LowBlock', -36, 2.1, 100, 30, 40, 'Sand', 'Clock', 'Union Station and clock tower'],
  ['LowBlock', -14, 2.2, 100, 60, 45, 'Steel', '', 'Walt Disney Concert Hall'],
  ['Ridge', -12, 8, 10000, 1500, 450, 'Sand', '', 'Palos Verdes hills'],
  ['Ridge', 32, 5.2, 4000, 1000, 380, 'Sand', '', 'Hollywood Hills (Mt Lee)'],
  ['LowBlock', -10, 1.4, 990, 120, 32, 'Sand', '', 'Bunker-Hill'],
  ['LowBlock', 9, 0.8, 144, 12, 34, 'GlassDark', 'Palms', 'Palm row'],
]

// 26  Arizona
const ARI = [
  ['Box', 3, 2.3, 50, 40, 147, 'GlassDark', 'Stem', 'Chase Tower'],
  ['Box', -3, 2.2, 45, 40, 124, 'GlassBlue', '', 'U.S. Bank Center'],
  ['Box', 6, 2.1, 40, 40, 117, 'GlassDark', '', 'Alliance Bank Tower'],
  ['Box', -6, 2.4, 40, 40, 116, 'GlassBlue', '', '44 Monroe'],
  ['Box', -10, 2.1, 40, 40, 112, 'Stone', '', 'Phoenix City Hall'],
  ['Box', 0, 2.2, 45, 40, 113, 'GlassBlue', '', 'Two Renaissance Square'],
  ['Box', 9, 3.6, 40, 40, 114, 'GlassDark', '', 'BMO Tower'],
  ['Box', 11, 3.9, 40, 40, 121, 'GlassBlue', '', 'U-Haul Tower'],
  ['Stadium', 19, 1.9, 200, 200, 60, 'Steel', '', 'Chase Field'],
  ['Mountain', 15, 3.85, 1750, 2000, 360, 'Sand', '', 'Piestewa Peak'],
  ['Mountain', 27, 4, 1800, 2000, 410, 'Sand', 'Camel', 'Camelback Mountain'],
  ['Ridge', 40, 3.5, 1500, 500, 80, 'RedSteel', '', 'Papago Buttes'],
  ['Ridge', -5, 4, 5000, 1500, 250, 'Sand', '', 'North Mountain and Shaw Butte'],
  ['Ridge', -45, 7, 8000, 1500, 700, 'Sand', '', 'White Tank Mountains'],
  ['LowBlock', -19, 0.8, 144, 12, 34, 'GlassDark', 'Palms', 'Palm row'],
]

// 27  Denver
const DEN = [
  ['Box', -10, 1.9, 45, 45, 218, 'Stone', '', 'Republic Plaza'],
  ['Stepped', 9, 1.9, 45, 40, 216, 'Brick', '', '1801 California Street'],
  ['Cylinder', -6, 1.96, 45, 45, 213, 'Stone', 'Cash', 'Wells Fargo Center (the cash register)'],
  ['TowerSpire', 5, 2.6, 35, 35, 195, 'GlassBlue', '', 'Four Seasons Hotel Denver'],
  ['Box', 13, 2.4, 40, 40, 184, 'GlassBlue', '', '1144 Fifteenth'],
  ['Stepped', 16, 1.6, 40, 40, 166, 'GlassBlue', '', '1999 Broadway'],
  ['Box', -3, 2.1, 40, 40, 159, 'GlassDark', '', '707 17th Street'],
  ['Box', 0, 2.3, 45, 40, 149, 'GlassBlue', '', 'Hyatt Regency / Colorado Convention Center'],
  ['Box', 2, 2.5, 30, 30, 147, 'GlassDark', '', 'Spire'],
  ['Dome', -23, 1.9, 50, 40, 55, 'Stone', 'Gilt', 'Colorado State Capitol'],
  ['LowBlock', 23, 2.8, 120, 40, 30, 'Brick', 'Clock', 'Union Station'],
  ['Stadium', 7, 3.9, 250, 250, 55, 'Concrete', '', 'Empower Field at Mile High'],
  ['Mountain', -1, 11.6, 8000, 2500, 2700, 'White', 'Snow', 'Mount Blue Sky (Mount Evans)'],
  ['Ridge', 5, 10.5, 33000, 2000, 1800, 'Steel', 'Snow', 'Front Range'],
  ['Mountain', 33, 11.6, 6800, 2000, 2700, 'White', 'Snow', 'Longs Peak'],
]

// 28  San Diego
const SD = [
  ['Pyramid', 4, 2.05, 45, 45, 152, 'Stone', '', 'One America Plaza'],
  ['Stepped', 18, 2.1, 40, 40, 152, 'Stone', '', 'Symphony Towers'],
  ['Stepped', -15, 2.5, 76, 40, 151, 'GlassBlue', 'Twins', 'Manchester Grand Hyatt'],
  ['Box', -19, 2.1, 92, 35, 146, 'GlassBlue', 'Twins', 'Pinnacle on the Park I and II'],
  ['Box', 1, 2.6, 35, 35, 145, 'GlassBlue', '', 'Electra'],
  ['Box', -2, 2.7, 35, 35, 140, 'GlassBlue', '', 'Pacific Gate'],
  ['Box', -10, 2.1, 35, 35, 139, 'GlassBlue', '', 'Pinnacle Marina Tower'],
  ['Stepped', 8, 2.4, 40, 40, 137, 'GlassGreen', 'Emerald', 'Emerald Plaza'],
  ['Slab', -6, 1.63, 250, 40, 55, 'GlassDark', 'Carrier', 'USS Midway'],
  ['LowBlock', -27, 2, 250, 60, 30, 'White', '', 'San Diego Convention Center'],
  ['ArchBridge', -33, 2.5, 1100, 20, 61, 'Concrete', '', 'Coronado Bridge'],
  ['LowBlock', -41, 3.6, 3000, 600, 15, 'Sand', '', 'Coronado Island'],
  ['Ridge', -15, 4, 6000, 800, 129, 'Sand', '', 'Point Loma ridge'],
  ['Water', -25, 2.4, 3000, 1200, 0, 'GlassBlue', '', 'San Diego Bay'],
]

// 29  San Francisco
const SF = [
  ['Cylinder', 11, 1.6, 45, 45, 326, 'GlassBlue', 'Rounded', 'Salesforce Tower'],
  ['Pyramid', 4, 2.3, 53, 53, 260, 'White', 'Transamerica', 'Transamerica Pyramid'],
  ['TowerSpire', 15, 1.5, 35, 35, 247, 'GlassBlue', '', '181 Fremont'],
  ['Stepped', -2, 2.1, 50, 50, 237, 'RedSteel', '', '555 California Street'],
  ['Box', 7, 2, 45, 40, 212, 'GlassDark', '', '345 California Center'],
  ['Box', 18, 1.6, 40, 40, 197, 'GlassBlue', '', 'Millennium Tower'],
  ['Box', 22, 1.4, 40, 40, 195, 'GlassBlue', '', 'One Rincon Hill'],
  ['TowerSpire', 25, 2.1, 100, 40, 75, 'Stone', 'Clock', 'Ferry Building'],
  ['Cylinder', -10, 3.2, 12, 12, 64, 'White', 'Coit', 'Coit Tower'],
  ['Mountain', -10, 3.2, 600, 500, 85, 'Sand', '', 'Telegraph Hill'],
  ['Ridge', -12, 3.4, 1800, 600, 100, 'Sand', '', 'Nob Hill and Russian Hill'],
  ['SuspensionBridge', 32, 3, 815, 25, 160, 'GlassDark', 'WestSpan', 'Bay Bridge (west span)'],
  ['Mountain', 41, 4, 1200, 800, 110, 'Sand', '', 'Yerba Buena Island'],
  ['Ridge', -24, 4, 1800, 800, 280, 'Sand', 'TwinPeaks', 'Twin Peaks and Mount Sutro'],
  ['Needle', -26, 4, 52, 30, 298, 'RedSteel', 'Sutro', 'Sutro Tower'],
  ['Water', 55, 0.8, 1120, 1500, 0, 'GlassBlue', '', 'San Francisco Bay'],
]

const CITIES = [
  BOS, NYS, TOR, BAL, TAM,
  CHS, CLE, DET, KC, MIN,
  ANA, HOU, DAL, SEA, OAK,
  PHI, NYE, ATL, WAS, MIA,
  CHG, CIN, PIT, STL, MIL,
  LA, ARI, DEN, SD, SF,
]

export const skylineCities = CITIES.length

// The score box covers the top-left corner of the picture. Seen from
// behind home, these cities' main groups stood far enough left that tall
// towers or peaks went behind it, so the whole view turns to the right
// by this many degrees, keeping every left-to-right relation.
const TURN = new Map([
  [TOR, 3], [DET, 9], [PHI, 6], [ATL, 10], [MIA, 8], [CHG, 10], [PIT, 8], [STL, 4], [LA, 3], [DEN, 6], [SF, 8],
])

export function cityElements(club) {
  const turn = TURN.get(CITIES[club]) ?? 0
  return CITIES[club]?.map(([shape, bearing, km, width, depth, height, finish, detail, name]) =>
    ({ shape, bearing: bearing + turn, km, width, depth, height, finish, detail, name }))
}

// Inks are display (sRGB) values, multiplied and blended there before the
// conversion to the renderer's linear vertex colours.
const HAZE = [0.38, 0.53, 0.69],
  BRASS = [0.85, 0.47, 0.1],
  VERDIGRIS = [0.11, 0.34, 0.31]
const PALETTE = {
  GlassBlue: [0.105, 0.21, 0.32],
  GlassGreen: [0.085, 0.235, 0.245],
  GlassDark: [0.035, 0.061, 0.093],
  Stone: [0.345, 0.295, 0.246],
  Brick: [0.255, 0.123, 0.088],
  Steel: [0.198, 0.254, 0.314],
  White: [0.55, 0.56, 0.54],
  Copper: VERDIGRIS,
  Concrete: [0.24, 0.25, 0.26],
  Sand: [0.43, 0.315, 0.197],
  RedSteel: [0.38, 0.103, 0.06],
}
const scale = (c, k) => c.map((v) => v * k)
const lerp = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t)
const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v))
const linear = (c) => {
  const v = clamp(c, 0, 1)
  return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4
}

function stream(seed) {
  let s = seed >>> 0
  const next = () => {
    s = (s + 0x6d2b79f5) >>> 0
    let t = Math.imul(s ^ (s >>> 15), 1 | s)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
  return { range: (a, b) => a + (b - a) * next(), int: (a, b) => a + Math.floor(next() * (b - a + 1)) }
}

// One unlit, two-sided mesh. Each facet keeps a constant colour, so even
// the backlit sides of the towers stay legible. Metres from home plate,
// in the sim's frame: x to the right, y out to centre field, z up.
class CityMesh {
  positions = []
  colors = []
  // Surface coordinates in window bays or street lamp spacings. The
  // third component selects unlit (0), offices (1), deck lamps (2),
  // street fronts (3) or softly illuminated bridge steel (4).
  lights = []
  parts = []
  vertex(p, c, grid, u, v) {
    if (grid) this.lights.push(grid.x + u * grid.width, grid.y + v * grid.height, grid.kind)
    else this.lights.push(0, 0, 0)
    this.positions.push(...p)
    this.colors.push(linear(c[0]), linear(c[1]), linear(c[2]))
  }
  quad(a, b, c, d, ink, grid) {
    const same = (p, q) => Math.abs(p[0] - q[0]) + Math.abs(p[1] - q[1]) + Math.abs(p[2] - q[2]) < 1e-4
    if (!same(a, b) && !same(b, c)) {
      this.vertex(a, ink, grid, 0, 0)
      this.vertex(b, ink, grid, 1, 0)
      this.vertex(c, ink, grid, 1, 1)
    }
    if (!same(c, d) && !same(d, a)) {
      this.vertex(a, ink, grid, 0, 0)
      this.vertex(c, ink, grid, 1, 1)
      this.vertex(d, ink, grid, 0, 1)
    }
  }
}

// Draw in fractions of a landmark's size: X = -0.5..0.5 across, Z = foot to
// crown, Y = depth. Each feature moves outside the park's tree ring and
// scales with the move, so it keeps its size in the view. Wide features
// bend around the viewer so their feet follow the horizon.
const SHORE = 0.088
const ON_RIVER = new Set(['Gold', 'Brooklyn', 'Roebling', 'Hoan', 'Carrier'])

class Model {
  constructor(out, e, seed) {
    this.out = out
    this.e = e
    this.style = e.detail
    this.paint = PALETTE[e.finish]
    this.random = stream(seed)
    this.lamps = stream(seed + 931)
    this.street = e.shape === 'LowBlock' && e.finish !== 'GlassGreen' && this.style !== 'Palms'
    this.offices = HIGH_RISES.has(e.shape) && this.style !== 'Obelisk'
    const land = e.shape === 'Mountain' || e.shape === 'Ridge'
    const water = e.shape === 'Water'
    const distance = e.km * 1000
    // The foreground crossings and carrier sit in front of the far bank.
    const onRiver = ON_RIVER.has(this.style)
    this.range = onRiver ? 2100 : 1450 + distance
    const ratio = this.range / distance
    const low = e.shape === 'LowBlock' || e.shape === 'Stadium'
    const emphasis = land || water ? 1 : low ? 1.05 : 1.32
    this.w = e.width * emphasis * ratio
    this.h = e.height * emphasis * ratio
    this.d = e.depth * ratio
    this.base = SHORE
    if (land || water) this.w = 2 * this.range * Math.atan((0.5 * e.width) / distance)
    if (this.style === 'Coit') this.base += 0.023
    if (this.style === 'Sutro') this.base += 0.057
    if (onRiver) this.base -= 0.013
    // The far bank crests highest in right field. Let the large open water
    // bands clear it while keeping the smaller inlets low.
    if (water && e.bearing > 40 && e.depth >= 1000) this.base += 0.014
    if (this.style === 'Iron') this.paint = [0.12, 0.075, 0.065]
    if (this.style === 'Gold' || this.style === 'Hoan') this.paint = BRASS
    const mist = clamp(0.054 * e.km + (land ? 0.17 : 0), 0.04, 0.58)
    this.paint = lerp(this.paint, HAZE, mist)
  }

  p(x, z, y = 0) {
    const a = (this.e.bearing * Math.PI) / 180 + (x * this.w) / this.range
    const r = this.range + y * this.d
    return [r * Math.sin(a), r * Math.cos(a), this.base * r + this.h * z]
  }

  // Cables, trusses and masts. Thickness is a fraction of height, with a
  // minimum angular stroke so the thinnest stays show from the plate.
  line(x, z, u, v, thick, c, y = -0.1, grid) {
    const nx = (v - z) * this.h,
      ny = (x - u) * this.w
    const length = Math.hypot(nx, ny)
    const k = length ? (0.5 * Math.max(thick * this.h, this.range * 0.00135)) / length : 0
    const a = (nx * k) / this.w,
      b = (ny * k) / this.h
    if (!grid && this.e.shape.endsWith('Bridge')) grid = { kind: 4, x: 0, y: 0, width: 0, height: 0 }
    this.out.quad(this.p(x - a, z - b, y), this.p(x + a, z + b, y), this.p(u + a, v + b, y), this.p(u - a, v - b, y), c, grid)
  }

  // A rectangular or polygonal storey with independently sized bottom and top.
  tier(x, bottom, top, foot, roof, c, sides = 4, y = 0) {
    const corner = (i, z, size) => {
      const a = (2 * Math.PI * i) / sides + (sides === 4 ? 0.39 : 0)
      const r = (sides === 4 ? 0.54 : 0.5) * size
      return this.p(x + r * Math.cos(a), z, y + r * Math.sin(a))
    }
    for (let i = 0; i < sides; i++) {
      const shade = 1 - 0.27 * Math.cos((2 * Math.PI * (i + 0.5)) / sides + 0.4)
      const a = corner(i, top, roof),
        b = corner(i + 1, top, roof)
      const left = corner(i, bottom, foot), right = corner(i + 1, bottom, foot)
      // Group distant windows into lit offices so they remain visible
      // from the plate. Skip roofs, spires and non-building features.
      let windows
      if (foot === roof && (this.offices || this.street)) {
        const span = Math.hypot(left[0] - right[0], left[1] - right[1])
        const height = this.h * (top - bottom)
        if (height > this.range * .003) {
          const street = this.street && bottom <= 0
          windows = {
            kind: street ? 3 : 1, x: this.lamps.int(0, 200), y: street ? 0 : this.lamps.int(0, 200),
            width: Math.max(1, Math.round(span / (this.range * .0048))),
            height: Math.max(1, Math.round(height / (this.range * .004))),
          }
        }
      }
      this.out.quad(left, right, b, a, scale(c, shade), windows)
      if (roof > 0 && i > 0 && i < sides - 1) this.out.quad(corner(0, top, roof), a, b, b, scale(c, 1.18))
    }
  }

  block(x, bottom, top, size, c, y = 0) {
    this.tier(x, bottom, top, size, size, c, 4, y)
  }

  shoreline() {
    // Shallow bands of colour slope toward the far bank. Keep rivers thin.
    const blue = this.e.finish === 'Sand' ? [0.28, 0.26, 0.21] : [0.105, 0.295, 0.39]
    this.h = this.range * clamp(this.e.depth * 0.00005, 0.012, 0.033)
    this.d = Math.max(50, this.d * 0.15)
    for (let i = 0; i < 48; i++) {
      const a = i / 48 - 0.5,
        b = (i + 1) / 48 - 0.5
      const left = Math.min(1, (0.5 - Math.abs(a)) * 15)
      const right = Math.min(1, (0.5 - Math.abs(b)) * 15)
      this.out.quad(this.p(a, -left, -left), this.p(b, -right, -right), this.p(b, 0), this.p(a, 0), blue)
      if (left === 1 && right === 1) {
        const t = this.random.range(0.12, 0.92)
        const end = a + this.random.range(0.003, 0.019)
        this.out.quad(
          this.p(a, -t, -t - 0.03),
          this.p(end, -t, -t - 0.03),
          this.p(end, -t + 0.045, -t - 0.03),
          this.p(a, -t + 0.045, -t - 0.03),
          scale(blue, 1.45),
        )
      }
    }
  }

  terrain() {
    const peak = this.e.shape === 'Mountain'
    const n = peak ? 24 : 54
    const style = this.style
    if (this.e.finish === 'Sand' && this.e.height <= 350 && style !== 'Camel' && this.w / this.range < 1)
      this.paint = [0.144, 0.234, 0.216]
    if (style === 'Snow') this.paint = peak ? [0.29, 0.4, 0.52] : [0.205, 0.31, 0.42]
    const profile = (x) => {
      const u = Math.abs(2 * x)
      if (style === 'TwinPeaks') return 0.95 - 1.45 * Math.abs(u - 0.32)
      if (style === 'Camel')
        return Math.max(1 - 1.6 * Math.abs(x * 2 + 0.24), 0.74 - 3 * Math.abs(x * 2 - 0.57))
      if (peak) return 1 - u
      return Math.min(1, (1 - u) * 5) * (0.77 + 0.105 * Math.sin(32 * x) + 0.085 * Math.cos(17 * x))
    }
    let last = 0,
      lastRock = 0,
      previousFoot = this.p(-0.5, -0.12)
    for (let i = 1; i <= n; i++) {
      const a = (i - 1) / n - 0.5,
        b = i / n - 0.5
      const top = Math.max(0, profile(b) + this.random.range(-0.06, 0.06))
      const ice = Math.min(top, this.random.range(0.49, 0.73))
      // Each fold fans from an irregular point on the lower slope. Rock and
      // snow share vertices so no second surface can flicker.
      const rock = style === 'Snow' ? ice : top
      const l = this.p(a, lastRock),
        r = this.p(b, rock)
      const drift = this.random.range(-0.44, 0.44) / n
      const foot = this.p(b + drift, -0.12)
      const shade = top > last ? 1.06 : 0.88
      const fold = this.p(a + (0.52 + this.random.range(-0.35, 0.35)) / n, 0.32 * (rock + lastRock))
      this.out.quad(l, r, fold, fold, scale(this.paint, shade))
      this.out.quad(l, fold, previousFoot, previousFoot, scale(this.paint, this.random.range(0.91, 1.12)))
      this.out.quad(fold, r, foot, foot, scale(this.paint, this.random.range(0.8, 1.01)))
      this.out.quad(previousFoot, foot, fold, fold, scale(this.paint, 0.9))
      previousFoot = foot
      if (style === 'Snow' && (ice < top || lastRock < last))
        this.out.quad(this.p(a, last), this.p(b, top), r, l, scale(HAZE, top > last ? 1.82 : 1.35))
      last = top
      lastRock = rock
    }
  }

  bridge() {
    const { style, paint } = this
    const shape = this.e.shape
    const cable = scale(paint, 0.84)
    const road = style === 'Hoan' ? 0.26 : shape === 'ArchBridge' ? 0.68 : 0.28
    // The deck runs along the second coordinate of a line quad.
    this.line(-0.5, road, 0.5, road, 0.08, paint, -0.1, {
      kind: 2, x: 0, y: 0, width: 1, height: Math.round(this.w / (this.range * .009)),
    })
    if (style === 'WestSpan' || style === 'Truss') this.line(-0.5, road - 0.1, 0.5, road - 0.1, 0.052, cable)
    if (shape === 'ArchBridge') {
      const count = style === 'Viaduct' ? 21 : style === 'Hoan' ? 1 : 3
      const rise = (t) => {
        const curve = 4 * t * (1 - t)
        if (style === 'Hoan') return road + curve * 0.74
        return style === 'Truss' ? 0.58 + curve * 0.42 : 0.09 + curve * 0.56
      }
      for (let k = 0; k < count; k++) {
        const x = -0.5 + k / count
        this.line(x, 0, x, road, 0.19, cable)
        for (let i = 0; i < 12; i++) {
          const a = i / 12,
            b = (i + 1) / 12
          this.line(x + a / count, rise(a), x + b / count, rise(b), 0.115, paint)
          if (i % 2 === 0) this.line(x + a / count, road, x + b / count, rise(b), 0.07, cable)
        }
      }
      return
    }
    if (style === 'Hunt') {
      for (let i = -12; i < 12; i++) {
        const a = (Math.PI * i) / 24,
          b = (Math.PI * (i + 1)) / 24
        this.line(0.205 * Math.sin(a), Math.cos(a), 0.205 * Math.sin(b), Math.cos(b), 0.038, paint)
        this.line(0.205 * Math.sin(a), Math.cos(a), i * 0.039, road, 0.007, cable)
      }
      return
    }
    const towers = style === 'EastSpan' ? 1 : 2
    for (let k = 0; k < towers; k++) {
      const x = towers === 1 ? 0 : k * 0.52 - 0.26
      if (style === 'Brooklyn' || style === 'Roebling') {
        // Masonry piers with open pointed arches through the towers.
        for (let i = -1; i <= 1; i++) {
          this.line(x + 0.04 * i, 0, x + 0.04 * i, 0.96, 0.077, paint)
          if (i !== 0) {
            this.line(x + 0.04 * i, 0.68, x + 0.02 * i, 0.85, 0.062, paint)
            this.line(x, 0.68, x + 0.02 * i, 0.85, 0.062, paint)
          }
        }
        this.line(x - 0.052, 0.92, x + 0.052, 0.92, 0.16, paint)
      } else {
        this.line(x, style === 'Zakim' ? 0.53 : 0, x, 1, 0.068, paint)
        if (style === 'Zakim') for (const s of [-1, 1]) this.line(x, 0.6, x + s * 0.043, 0, 0.052, paint)
        this.line(x - 0.021, 0.91, x + 0.021, 0.91, 0.06, paint)
      }
      if (shape === 'CableStayedBridge' || style === 'Brooklyn')
        for (let i = -7; i <= 7; i++) this.line(x, 0.87 - 0.022 * Math.abs(i), x + 0.033 * i, road, 0.009, cable)
    }
    if (shape !== 'SuspensionBridge') return
    const cableZ = (x) => {
      const u = Math.abs(x)
      if (towers === 1) return 0.951 - 1.3 * u
      return u < 0.26 ? 0.4 + 8.1 * u * u : 0.95 - (u - 0.26) * 2.61
    }
    for (let i = -24; i < 24; i++) {
      const a = i / 48,
        b = (i + 1) / 48
      this.line(a, cableZ(a), b, cableZ(b), 0.029, paint)
      if (i % 2 === 0) this.line(a, road, a, cableZ(a), 0.009, cable)
    }
  }

  industrial() {
    const { style, paint, random } = this
    const shape = this.e.shape
    if (style === 'Palms') {
      // A handful of leaning trunks and pointed fronds along the near shore.
      for (let i = -2; i <= 2; i++) {
        const x = i * 0.22 + random.range(-0.05, 0.05)
        const z = random.range(0.62, 0.91)
        this.line(x + 0.015, 0, x, z, 0.042, paint)
        for (let j = -3; j <= 3; j++) {
          const a = j * 0.66
          const u = x + 0.056 * Math.sin(a)
          const v = z + 0.22 * Math.cos(a)
          const tip = this.p(u, v - 0.12)
          this.out.quad(this.p(x, z), this.p(0.58 * u + 0.42 * x, z + 0.095), tip, tip, paint)
        }
      }
    } else if (style === 'BigA') {
      for (const s of [-1, 1]) this.line(0.45 * s, 0, 0, 1, 0.12, PALETTE.RedSteel)
      this.line(-0.28, 0.39, 0.28, 0.39, 0.1, PALETTE.RedSteel)
      this.line(-0.26, 0.83, 0.26, 0.83, 0.045, BRASS)
    } else if (style === 'Bartle' || style === 'Silos') {
      const count = style === 'Bartle' ? 4 : 7
      this.block(0, 0, 0.27, 1, paint)
      for (let i = 0; i < count; i++) {
        const x = (i + 0.5) / count - 0.5
        if (style === 'Bartle') {
          this.line(x, 0.18, x, 0.9, 0.068, paint)
          this.tier(x, 0.86, 1, 0.11, 0.025 * (i + 1), scale(paint, 0.67), 6)
          for (const s of [-1, 1]) this.line(x, 0.77, x + s * 0.11, 0.26, 0.014, paint)
        } else this.tier(x, 0, 0.97, 0.144, 0.144, paint, 8)
      }
    } else if (shape === 'Stack') {
      this.tier(0, 0, 1, 1, 0.65, paint, 8)
      this.tier(0, 0.78, 0.87, 0.78, 0.75, PALETTE.White, 8)
    } else if (shape === 'Crane') {
      for (let i = -1; i <= 1; i++) {
        const x = i * 0.33
        for (const s of [-1, 1]) {
          this.line(x + s * 0.08, 0, x + s * 0.045, 0.56, 0.048, paint)
          this.line(x + s * 0.14, 0.64, x, 0.97, 0.016, paint)
        }
        this.line(x, 0.45, x, 0.99, 0.05, paint)
        this.line(x - 0.2, 0.69, x + 0.14, 0.56, 0.052, paint)
      }
    } else if (shape === 'Stadium') {
      this.tier(0, 0, 0.86, 0.74, 1, paint, 16)
      this.tier(0, 0.86, 1, 1, 0.92, scale(paint, 1.4), 16)
      this.tier(0, 0.99, 1.02, 0.75, 0.75, scale(paint, 0.52), 16)
    } else {
      const count = clamp(Math.round(this.e.width / 35), 4, 34)
      for (let i = 0; i < count; i++) {
        const x = (i + 0.5) / count - 0.5
        const roof = random.range(0.38, 1)
        const shade = scale(paint, random.range(0.76, 1.22))
        this.block(x, -0.1, roof, 1.11 / count, shade)
        if (i % 3 === 0) this.block(x, roof, roof + 0.12, 0.38 / count, scale(shade, 0.8))
      }
    }
  }

  landmark() {
    const { style } = this
    const shape = this.e.shape
    let paint = this.paint
    if (style === 'Wings') {
      for (const s of [-1, 1])
        for (let i = 0; i < 8; i++) this.line(0.014 * i * s, 0, 0.06 * i * s, 0.35 + 0.093 * i, 0.04, paint)
    } else if (shape === 'Arch') {
      // A weighted catenary, nearly vertical at the feet.
      const z = (x) => 1 - (Math.cosh(6 * x) - 1) / (Math.cosh(3) - 1)
      for (let i = -24; i < 24; i++) {
        const a = i / 48,
          b = (i + 1) / 48
        const thickness = 0.037 + 0.08 * Math.abs(a)
        this.line(a, z(a), b, z(b), thickness, scale(paint, 0.84))
        this.line(a - 0.008, z(a), b - 0.008, z(b), thickness * 0.52, PALETTE.White, -0.35)
      }
    } else if (style === 'Wheel') {
      for (let i = 0; i < 24; i++) {
        const a = (2 * Math.PI * i) / 24,
          b = (2 * Math.PI * (i + 1)) / 24
        const x = 0.49 * Math.cos(a),
          z = 0.51 + 0.47 * Math.sin(a)
        this.line(x, z, 0.49 * Math.cos(b), 0.51 + 0.47 * Math.sin(b), 0.039, paint)
        if (i % 3 === 0) this.line(0, 0.51, x, z, 0.012, scale(paint, 0.77))
      }
      for (const s of [-1, 1]) this.line(0.21 * s, 0, 0, 0.51, 0.05, paint)
    } else if (shape === 'Dome') {
      // Give the pale Capitol enough contrast against the sky.
      if (style === 'Capitol') paint = [0.285, 0.296, 0.307]
      const roof = style === 'Gilt' ? BRASS : style === 'Patina' ? VERDIGRIS : paint
      const drum = style === 'Capitol' || style === 'Gilt' || style === 'Patina'
      const r = drum ? 0.51 : 1,
        start = drum ? 0.47 : 0.26
      this.block(0, 0, start * 0.74, 1, scale(paint, 0.89))
      this.tier(0, start * 0.74, start, r, r, paint, 12)
      for (let i = 0; i < 5; i++) {
        const a = (Math.PI * i) / 10,
          b = (Math.PI * (i + 1)) / 10,
          rise = drum ? 0.36 : 0.74
        this.tier(0, start + rise * Math.sin(a), start + rise * Math.sin(b), r * Math.cos(a), r * Math.cos(b), roof, 12)
      }
      if (drum) this.tier(0, 0.81, 1, 0.084, 0.035, roof, 6)
      if (style === 'Capitol') {
        this.tier(0, 0.44, 0.49, 0.59, 0.59, scale(paint, 0.67), 12)
        for (let i = -3; i <= 3; i++) this.line(0.063 * i, 0.48, 0.014 * i, 0.82, 0.016, PALETTE.White, -0.3)
      }
    } else if (style === 'Sutro') {
      for (let i = -1; i <= 1; i++) {
        this.line(i * 0.58, 0, i * 0.21, 0.54, 0.026, paint)
        this.line(i * 0.21, 0.54, i * 0.6, 1, 0.019, paint)
      }
      for (const z of [0.34, 0.65, 0.81]) this.line(-0.69, z, 0.69, z, 0.034, PALETTE.White)
    } else if (style === 'Liberty') {
      this.tier(0, 0, 0.44, 1, 0.65, PALETTE.Stone)
      this.block(0, 0.42, 0.48, 0.81, PALETTE.Stone)
      this.tier(0, 0.48, 0.78, 0.62, 0.39, paint)
      this.tier(0, 0.78, 0.88, 0.25, 0.32, paint, 6)
      this.line(-0.12, 0.73, -0.38, 0.96, 0.064, paint)
      this.line(0.2, 0.73, 0.3, 0.62, 0.057, paint)
      for (let i = -2; i <= 2; i++) this.line(0, 0.84, i * 0.15, 0.924 - 0.016 * Math.abs(i), 0.018, paint)
      this.tier(-0.38, 0.94, 1.02, 0.18, 0.035, BRASS, 6)
    } else if (style === 'Fountain') {
      this.tier(0, 0, 0.92, 0.08, 0.21, paint, 6)
      this.tier(0, 0.92, 1, 0.24, 0.01, paint, 6)
      for (const s of [-1, 1]) {
        this.line(0, 0.91, s * 0.26, 0.77, 0.022, paint)
        this.line(s * 0.26, 0.77, s * 0.36, 0.54, 0.013, paint)
      }
    } else if (style === 'Globe') {
      this.tier(0, 0, 0.82, 0.26, 0.26, paint, 8)
      this.line(-0.47, 0.88, 0.47, 0.88, 0.012, PALETTE.White, -0.58)
      for (const s of [-1, 1]) this.line(-0.32, 0.88 - s * 0.081, 0.32, 0.88 + s * 0.081, 0.012, PALETTE.White, -0.59)
      for (let i = -3; i < 3; i++) {
        const a = (Math.PI * i) / 6,
          b = (Math.PI * (i + 1)) / 6
        this.tier(0, 0.88 + 0.12 * Math.sin(a), 0.88 + 0.12 * Math.sin(b), Math.cos(a), Math.cos(b), paint, 10)
      }
    } else if (style === 'Saucer') {
      for (const s of [-1, 0, 1]) {
        this.line(s * 0.32, 0, s * 0.096, 0.48, 0.031, paint)
        this.line(s * 0.096, 0.48, s * 0.31, 0.7, 0.031, paint)
      }
      this.tier(0, 0.69, 0.75, 0.48, 1, paint, 12)
      this.tier(0, 0.75, 0.8, 0.82, 0.91, PALETTE.GlassDark, 12)
      this.tier(0, 0.8, 0.84, 1.08, 0.22, paint, 12)
      this.line(0, 0.84, 0, 1, 0.018, paint)
    } else {
      // A tall concrete needle with its pod and antenna.
      this.tier(0, 0, 0.6, 0.75, 0.29, paint, 6)
      this.tier(0, 0.6, 0.64, 0.32, 1, paint, 10)
      this.tier(0, 0.64, 0.68, 1, 0.89, PALETTE.GlassDark, 10)
      this.tier(0, 0.68, 0.7, 0.94, 0.23, paint, 10)
      this.tier(0, 0.7, 0.83, 0.23, 0.15, paint, 6)
      this.tier(0, 0.79, 0.82, 0.36, 0.33, paint, 8)
      this.line(0, 0.82, 0, 1, 0.009, paint)
    }
  }

  tower() {
    const { style, paint } = this
    const shape = this.e.shape
    const light = scale(paint, 1.3),
      dark = scale(paint, 0.7)
    const cap = style === 'Patina' ? VERDIGRIS : style === 'Gilt' ? BRASS : light
    switch (style) {
      case 'Willis':
        for (let i = 0; i < 3; i++) {
          const x = (i - 1) * 0.33
          this.block(x, 0, i === 0 ? 0.69 : 0.89, 0.35, paint)
          this.block(x, 0, i === 2 ? 0.46 : 0.62, 0.35, light, -0.32)
          if (i) this.line(x, 0.89, x, 1.02, 0.009, PALETTE.White)
        }
        return
      case 'Hancock':
      case 'Braced': {
        const taper = style === 'Hancock' ? 0.49 : 0
        this.tier(0, 0, 1, 1, 1 - taper, paint)
        for (const s of [-1, 1]) {
          if (taper) this.line(0.16 * s, 1, 0.16 * s, 1.19, 0.009, PALETTE.White)
          for (let i = 0; i < 5; i++)
            this.line(0.43 * s * (1 - (taper * i) / 5), i * 0.2, -0.43 * s * (1 - (taper * (i + 1)) / 5), (i + 1) * 0.2,
              0.011, scale(light, 1.4), -0.55)
        }
        return
      }
      case 'Empire':
        this.block(0, 0, 0.27, 1.18, paint)
        this.block(0, 0.27, 0.67, 0.84, paint)
        this.block(0, 0.67, 0.77, 0.68, paint)
        this.block(0, 0.77, 0.83, 0.46, light)
        this.tier(0, 0.83, 0.91, 0.28, 0.12, light, 8)
        this.line(0, 0.91, 0, 1.09, 0.013, light)
        return
      case 'Chrysler':
        this.block(0, 0, 0.62, 1, paint)
        for (let i = 0; i < 5; i++)
          this.tier(0, 0.62 + i * 0.055, 0.675 + i * 0.055, 1.04 - i * 0.18, 0.75 - i * 0.18, PALETTE.White, 8)
        this.line(0, 0.88, 0, 1, 0.012, light)
        return
      case 'Trade':
        this.block(0, 0, 0.12, 1, dark)
        this.tier(0, 0.12, 0.81, 1, 0.59, paint)
        this.out.quad(this.p(-0.49, 0.12, -0.23), this.p(0.1, 0.81, -0.32), this.p(0.29, 0.81, -0.31),
          this.p(0.29, 0.81, -0.31), light)
        this.line(0, 0.81, 0, 1, 0.013, light)
        return
      case 'Transamerica':
        this.tier(0, 0, 1, 1, 0, paint)
        for (const s of [-1, 1]) this.block(s * 0.24, 0.46, 0.69, 0.123, dark)
        return
      case 'Obelisk':
        this.tier(0, 0, 0.9, 1, 0.65, scale(paint, 0.53))
        this.line(-0.36, 0.01, -0.24, 0.9, 0.021, light, -0.54)
        this.tier(0, 0.9, 1, 0.65, 0, light)
        return
      case 'Clock':
      case 'Cupola':
      case 'Beacon': {
        const size = Math.min(1, (this.h * 0.32) / this.w)
        this.block(0, 0, 0.27, 1, paint)
        this.block(0, 0.27, 0.74, size * 0.74, paint)
        this.block(0, 0.67, 0.79, size * 0.86, dark)
        this.tier(0, 0.79, 0.94, size * 0.79, size * 0.21, style === 'Clock' ? VERDIGRIS : cap, 8)
        this.line(0, 0.91, 0, 1, 0.028, style === 'Beacon' ? PALETTE.RedSteel : paint)
        if (style === 'Clock') {
          this.line(0, 0.675, 0, 0.765, 0.105, PALETTE.White, -0.58)
          this.line(0, 0.711, 0, 0.75, 0.012, dark, -0.62)
        }
        return
      }
      case 'Satellites':
      case 'Emerald':
      case 'Corncobs':
      case 'Twins': {
        const count = style === 'Emerald' || style === 'Satellites' ? 4 : 2
        for (let i = 0; i < count; i++) {
          let x = (i + 0.5) / count - 0.5
          if (style === 'Satellites') {
            // Leave a gap for the taller central cylinder.
            x += x < 0 ? -0.19 : 0.19
            this.tier(x, 0, 1, 0.235, 0.235, i % 2 ? light : paint, 10)
            this.tier(x, 0.95, 1, 0.24, 0.24, scale(light, 1.4), 10)
            continue
          }
          const top = style === 'Emerald' ? 1 - i * 0.08 : 1 - i * 0.025
          const sides = style === 'Twins' ? 4 : style === 'Emerald' ? 6 : 10
          this.tier(x, 0, top, 0.94 / count, 0.94 / count, paint, sides, (i % 2) * 0.21)
        }
        return
      }
      case 'Pinnacles':
      case 'TwinSpire':
      case 'Minarets':
        this.block(0, 0, style === 'Minarets' ? 0.37 : 0.8, 1, paint)
        for (let i = -2; i <= 2; i++) {
          if (style === 'TwinSpire' && Math.abs(i) !== 2) continue
          const z = i % 2 === 0 ? 1 : 0.89
          this.block(i * 0.214, 0.31, z - 0.15, 0.14, light)
          this.tier(i * 0.214, z - 0.15, z, 0.18, 0, light, 6)
        }
        return
      case 'Keyhole':
        this.block(0, 0, 0.72, 1, paint)
        for (const s of [-1, 1]) this.block(0.34 * s, 0.72, 0.91, 0.32, paint)
        this.tier(0, 0.91, 1, 1, 0.54, light)
        return
      case 'Wedge':
      case 'Sail':
        this.block(0, 0, 0.73, 1, paint)
        this.out.quad(this.p(-0.5, 0.72), this.p(0.5, 0.72), this.p(0.5, 0.95), this.p(-0.5, 0.75), light)
        if (style === 'Sail') this.line(0.39, 0.77, 0.39, 1.03, 0.012, light)
        return
      case 'Cash':
        this.block(0, 0, 0.74, 1, paint)
        for (let i = 0; i < 10; i++) {
          const a = (i * Math.PI) / 20,
            b = ((i + 1) * Math.PI) / 20
          const x = Math.sin(a) - 0.5,
            u = Math.sin(b) - 0.5
          this.out.quad(this.p(x, 0.73), this.p(u, 0.73), this.p(u, 0.74 + 0.26 * Math.cos(b)),
            this.p(x, 0.74 + 0.26 * Math.cos(a)), paint)
          this.line(x, 0.74 + 0.26 * Math.cos(a), u, 0.74 + 0.26 * Math.cos(b), 0.028, light, -0.51)
        }
        return
      case 'Dutch':
        // A staggered group of steep gables.
        for (let i = -1; i <= 1; i++) {
          const x = i * 0.32,
            z = i === 0 ? 0.86 : 0.71
          this.block(x, 0, z, 0.35, paint)
          this.tier(x, z, z + 0.14, 0.35, 0, light)
        }
        return
      case 'Terraces':
        this.block(0, 0, 0.71, 1, dark)
        for (let i = 0; i < 4; i++) this.block(0, 0.71 + 0.05 * i, 0.76 + 0.05 * i, 0.94 - 0.15 * i, paint)
        this.tier(0, 0.91, 1, 0.48, 0, light)
        return
      case 'Library':
        this.block(0, 0, 0.51, 1, paint)
        this.block(0, 0.51, 0.72, 0.88, paint)
        this.tier(0, 0.72, 0.86, 0.84, 0.84, paint, 10)
        this.tier(0, 0.86, 0.96, 0.7, 0.7, light, 10)
        this.tier(0, 0.96, 1, 0.76, 0.76, dark, 10)
        return
      case 'Rounded':
      case 'Halo': {
        const halo = style === 'Halo'
        this.tier(0, 0, 0.75, 1, 0.94, paint, 12)
        this.tier(0, 0.75, 0.92, 0.94, 0.8, paint, 12)
        this.tier(0, 0.92, 1, halo ? 1.09 : 0.8, halo ? 1.09 : 0.57, light, 12)
        return
      }
      case 'Facets':
        for (let i = 0; i < 3; i++) this.tier(0, i / 3, (i + 1) / 3, 0.77, 1, paint, 6)
        return
      case 'Coit':
        this.tier(0, 0, 0.86, 1, 0.76, paint, 8)
        this.tier(0, 0.86, 1, 1, 1, light, 8)
        return
      case 'Pedestal':
        this.tier(0, 0, 0.24, 0.24, 1, light)
        this.block(0, 0.24, 1, 1, paint)
        return
      case 'Carrier':
        this.tier(0, 0, 0.38, 0.72, 1, paint)
        this.line(-0.51, 0.39, 0.51, 0.39, 0.08, PALETTE.Steel)
        this.block(0.12, 0.38, 0.72, 0.17, paint)
        this.line(0.12, 0.72, 0.12, 1, 0.038, paint)
        return
      case 'Tiara':
        this.block(0, 0, 0.78, 1, paint)
        for (let i = -5; i <= 5; i++) this.line(i * 0.08, 0.78, i * 0.1, 1 - 0.04 * Math.abs(i), 0.019, PALETTE.White)
        return
      case 'Stem':
      case 'Offset':
        this.block(0, 0, 0.87, 1, paint)
        this.block(style === 'Offset' ? -0.35 : 0.12, 0, 1, 0.27, light, -0.37)
        return
      case 'Setbacks': {
        const spire = shape === 'TowerSpire'
        this.block(0, 0, 0.56, 1, paint)
        this.block(0.1, 0.56, 0.75, 0.8, paint)
        this.block(0.17, 0.75, spire ? 0.84 : 1, 0.63, paint)
        if (spire) this.line(0.17, 0.84, 0.17, 1, 0.012, light)
        return
      }
    }
    if (shape === 'Pyramid' || style === 'Gables' || style === 'Gilt' || style === 'Patina') {
      this.block(0, 0, 0.79, 1, paint)
      this.tier(0, 0.79, 1, 0.95, 0, cap)
    } else if (shape === 'TowerSpire') {
      this.block(0, 0, 0.79, 1, paint)
      this.tier(0, 0.79, 0.86, 0.79, style === 'Mast' ? 0.75 : 0.27, dark)
      this.line(0, 0.86, 0, 1, 0.017, light)
    } else if (shape === 'Stepped') {
      this.block(0, 0, 0.67, 1, paint)
      for (let i = 0; i < 3; i++) this.block(0, 0.67 + 0.11 * i, 0.78 + 0.11 * i, 0.82 - 0.18 * i, paint)
    } else {
      const sides = style === 'Pentagon' ? 5 : shape === 'Cylinder' ? 10 : 4
      this.tier(0, 0, 1, 1, 1, paint, sides)
    }
  }

  build() {
    switch (this.e.shape) {
      case 'Water':
        return this.shoreline()
      case 'Ridge':
      case 'Mountain':
        return this.terrain()
      case 'SuspensionBridge':
      case 'ArchBridge':
      case 'CableStayedBridge':
        return this.bridge()
      case 'Arch':
      case 'Dome':
      case 'Needle':
        return this.landmark()
      case 'Stack':
      case 'Crane':
      case 'Stadium':
      case 'LowBlock':
        return this.style === 'Clock' ? this.tower() : this.industrial()
      default:
        return this.style === 'Wheel' ? this.landmark() : this.tower()
    }
  }
}

const HIGH_RISES = new Set(['Box', 'Slab', 'TowerSpire', 'Stepped', 'Cylinder', 'Pyramid'])
const TINTS = ['GlassDark', 'Steel', 'Concrete']

function drawCity(city, club) {
  const seed = stream(812 + club)
  // Record which vertices belong to which feature, for the layout checks.
  const part = (name, kind, draw) => {
    const start = city.positions.length / 3
    draw()
    city.parts.push({ name, kind, start, count: city.positions.length / 3 - start })
  }
  // A low, irregular far bank ties the silhouettes together where the
  // park's own tree line dips. It spans the whole view, side to side.
  part('Far bank', 'bank', () => {
    const bank = new Model(city, { shape: 'Ridge', bearing: 0, km: 6, width: 1, depth: 1, height: 1, finish: 'GlassGreen', detail: '' }, club)
    bank.w = bank.range * Math.PI
    bank.h = bank.range
    let last = -0.06
    for (let i = 0; i < 180; i++) {
      const a = i / 180 - 0.5,
        b = (i + 1) / 180 - 0.5
      const z = seed.range(-0.002, 0.002) - Math.max(0, Math.abs(b) - 0.32) * 0.54
      city.quad(bank.p(a, -0.1), bank.p(b, -0.1), bank.p(b, z), bank.p(a, last), [0.1, 0.19, 0.214])
      last = z
    }
  })
  for (const e of cityElements(club)) {
    if (HIGH_RISES.has(e.shape) && e.height > 95 && e.detail !== 'Obelisk') {
      // Low street fronts in silhouette, and a more distant second row.
      part('Street front by ' + e.name, 'filler', () => {
        const street = {
          shape: 'LowBlock', bearing: e.bearing, km: 0.98, width: 105, depth: 35,
          height: Math.min(33, e.height * 0.16), finish: e.finish === 'GlassBlue' ? 'Steel' : 'Stone', detail: '',
        }
        new Model(city, street, seed.int(1, 65535)).build()
        for (let i = 0; i < 7; i++) {
          const bearing = e.bearing + seed.range(-4.5, 4.5)
          const height = Math.min(210, e.height * 0.78) * seed.range(0.5, 1)
          const km = seed.range(3.4, 4.35)
          const width = seed.range(42, 95)
          const fill = { shape: 'Box', bearing, km, width, depth: 40, height, finish: TINTS[i % 3], detail: '' }
          new Model(city, fill, i).build()
        }
      })
    }
    part(e.name, kindOf(e), () => new Model(city, e, seed.int(1, 65535)).build())
  }
}

// A range or line of hills that spans most of the view is the horizon
// itself, not a landmark: it may run on behind the score box.
export function kindOf(e) {
  if (e.shape === 'Water') return 'water'
  const span = (360 / Math.PI) * Math.atan((0.5 * e.width) / (e.km * 1000))
  if (e.shape === 'Ridge' && span >= 50) return 'horizon'
  return e.shape === 'Ridge' || e.shape === 'Mountain' ? 'land' : 'landmark'
}

// The geometry for a club's city, in sim coordinates around home plate, or
// null for a park without one (Cedar Hollow and older recordings).
export function skylineGeometry(club) {
  if (!Number.isInteger(club) || !CITIES[club]) return null
  const city = new CityMesh()
  drawCity(city, club)
  const geometry = new T.BufferGeometry()
  geometry.setAttribute('position', new T.Float32BufferAttribute(city.positions, 3))
  geometry.setAttribute('color', new T.Float32BufferAttribute(city.colors, 3))
  geometry.setAttribute('cityLight', new T.Float32BufferAttribute(city.lights, 3))
  geometry.userData.parts = city.parts
  return geometry
}

export function skyline(club) {
  const geometry = skylineGeometry(club)
  if (!geometry) return null
  // Stay in the existing single draw call. Use the same fixed pattern
  // on each wall through camera cuts, seeks and changes of time of day.
  const material = new T.ShaderMaterial({
    vertexColors: true, side: T.DoubleSide,
    uniforms: { night: { value: false } },
    vertexShader: `
      attribute vec3 cityLight;
      varying vec3 ink, grid;
      void main() {
        ink = color;
        grid = cityLight;
        gl_Position = projectionMatrix * (modelViewMatrix * vec4(position, 1.));
      }`,
    fragmentShader: `
      uniform bool night;
      varying vec3 ink, grid;
      float occupancy(vec2 cell) {
        vec3 p = fract(cell.xyx * vec3(.1031, .1030, .0973));
        p += dot(p, p.yzx + 33.33);
        return fract((p.x + p.y) * p.z);
      }
      vec3 lights() {
        vec2 d = abs(fract(grid.xy) - .5);
        vec2 pixel = max(fwidth(grid.xy), vec2(.01));
        if (grid.z < .5) return vec3(0.);
        if (grid.z > 3.5) return vec3(.018,.023,.037);
        if (grid.z > 1.5 && grid.z < 2.5) {
          float lamp = 1. - smoothstep(.03, .17 + .25 * pixel.y, d.y);
          return vec3(.72, .42, .16) * (.06 + .86 * lamp);
        }
        if (grid.z > 2.5 && grid.y < 1.) {
          float post = abs(fract(grid.x * .5) - .5);
          float glow = exp(-42. * post * post - 9. * d.y * d.y);
          return vec3(.86,.39,.10) * (.045 + .8 * glow);
        }
        vec2 cell = floor(grid.xy);
        float lit = occupancy(cell);
        vec2 edge = min(pixel * .5, vec2(.38));
        vec2 pane = 1. - smoothstep(vec2(.31,.23) - edge, vec2(.31,.23) + edge, d);
        vec3 light = mix(vec3(.86,.53,.23), vec3(.40,.63,.84), step(.68, occupancy(cell.yx)));
        float amount = (.2 + .54 * lit) * smoothstep(.51,.93,lit) * pane.x * pane.y;
        // Blend to the average light of a block once the windows are
        // smaller than a pixel, avoiding sparkle during camera motion.
        return mix(light * amount, vec3(.033,.026,.019), smoothstep(.45,1.,max(pixel.x,pixel.y)));
      }
      void main() {
        vec3 nightInk = ink * vec3(.028,.041,.071) + vec3(.001,.002,.006);
        gl_FragColor = vec4(night ? nightInk + lights() : ink, 1.);
        #include <colorspace_fragment>
      }`,
  })
  const city = new T.Mesh(geometry, material)
  city.matrixAutoUpdate = false
  return city
}
