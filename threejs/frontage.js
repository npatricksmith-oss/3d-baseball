// Permanent club order, matching the replay park IDs. See the paired photos
// and interpretation notes in docs/research/dugout-frontages.md. Dimensions
// here are finishes, inside the non-playing area. The replay owns the wall.
function profile(trim, pad, handrail, seat, guard, bays, well, tread, clay) {
  return { trim, pad, handrail, seat, guard, bays, well, tread, clay }
}

const cedar = profile(0x9daea9, 0x38625e, 0x58676b, 0x406376, 'mesh', 3, 'box', .85, 0x9a5e45)
const clubs = [
  profile(0xb4d0bf, 0x448577, 0x4c7363, 0xb84940, 'pipe', 3, 'slot', .82, 0x967057), // 0 Charles Bend Park
  profile(0x82909c, 0x27334f, 0x394567, 0x465872, 'sill', 4, 'box', .88, 0xa55a43), // 1 Harlem Yard Park
  profile(0xb8c6db, 0x424e8d, 0x1f3761, 0x406090, 'sill', 3, 'box', .88, 0xa04b31), // 2 Lakeshore Yard
  profile(0xb19b80, 0x254f4d, 0x445255, 0x345c4f, 'mesh', 3, 'brick', .82, 0x986146), // 3 Patapsco Yard
  profile(0x8ca7c3, 0x333c62, 0x373957, 0x547aaa, 'sill', 3, 'box', .85, 0xa1432d), // 4 Garrison Channel Park
  profile(0xbbc3c2, 0x255051, 0x89989c, 0x415854, 'mesh', 4, 'slot', .82, 0x916346), // 5 Stockyards Field
  profile(0x69abcf, 0x3e91bc, 0x456978, 0x54929d, 'sill', 4, 'box', .85, 0xa95040), // 6 Cuyahoga Yards
  profile(0x7d92aa, 0x21645e, 0x2a5451, 0x3c6d5e, 'pipe', 3, 'box', .85, 0x92583f), // 7 Ironworks Field
  profile(0x45749e, 0x3b5c53, 0xb6c1bc, 0x516886, 'mesh', 4, 'slot', .88, 0xa85740), // 8 Fountain Bluff Park
  profile(0xb2b2a1, 0x455456, 0x384549, 0x424d50, 'mesh', 3, 'box', .88, 0x885539), // 9 Northgate Field
  profile(0xb53637, 0x196456, 0x366456, 0x587d81, 'mesh', 3, 'box', .85, 0xab5c3a), // 10 Sunbird Field
  profile(0xd2ad77, 0x284b46, 0x1d3e39, 0x416967, 'sill', 4, 'slot', .82, 0x985537), // 11 Gusher Park
  profile(0x98b4a7, 0x346054, 0x344b47, 0x49645d, 'mesh', 3, 'slot', .88, 0xb96540), // 12 Trinity Range Field
  profile(0xb9cbca, 0x235e5c, 0x27434a, 0x296473, 'mesh', 4, 'box', .85, 0x9a6247), // 13 Foghorn Field
  profile(0xdec998, 0x355e4c, 0x3b544a, 0x777e77, 'open', 2, 'box', .88, 0xa86649), // 14 Estuary Field
  profile(0x4861a5, 0x137067, 0x218e81, 0x345296, 'sill', 3, 'box', .82, 0x995238), // 15 Liberty Row Park
  profile(0xa7acb1, 0x55545c, 0x828b90, 0x406482, 'sill', 4, 'slot', .85, 0x90513b), // 16 Bridgeview Park
  profile(0x55616c, 0x253446, 0xb73c44, 0x395350, 'mesh', 4, 'brick', .85, 0x9a5942), // 17 Peachtree Yards
  profile(0x9aa789, 0x21534a, 0x286454, 0x315c8a, 'pipe', 3, 'slot', .88, 0xad5d39), // 18 Marshals Landing Park
  profile(0x6977a8, 0x304878, 0x2e4873, 0x46658f, 'sill', 4, 'box', .88, 0xb35d35), // 19 Biscayne Palms Park
  profile(0xbac29c, 0x2f6153, 0x437348, 0x305954, 'sill', 4, 'slot', .82, 0xa76851), // 20 Gale Harbor Park
  profile(0xd9d6c9, 0x387465, 0xbd3744, 0xb53842, 'mesh', 4, 'slot', .82, 0xa75036), // 21 Riverbend Ballpark
  profile(0xc1a364, 0x1d6557, 0x9badae, 0x3e597e, 'pipe', 3, 'box', .85, 0x965338), // 22 Three Rivers Yard
  profile(0x6e9887, 0x31655e, 0x243f40, 0xb4383a, 'sill', 3, 'brick', .85, 0xa65b46), // 23 Gateway Brickyard Park
  profile(0xc3a663, 0x2a426b, 0x2b4067, 0x417067, 'mesh', 3, 'box', .88, 0x855b42), // 24 Kinnickinnic Yard Park
  profile(0x426da4, 0x76a2cf, 0x628ab7, 0xd7ac5b, 'mesh', 3, 'slot', .88, 0xa36240), // 25 Bunker Rim Park
  profile(0xa63642, 0x344f51, 0x2a4142, 0x315854, 'mesh', 4, 'box', .85, 0xa45f38), // 26 Saguaro Yard
  profile(0x6b6497, 0x416a61, 0x415a55, 0x435b51, 'sill', 3, 'brick', .88, 0x865d4d), // 27 Platte Terrace Field
  profile(0xc6a576, 0x493638, 0x443938, 0x354e67, 'mesh', 2, 'slot', .88, 0x88482f), // 28 Embarcadero Yard
  profile(0x9a7d5c, 0x39695b, 0x598374, 0x325749, 'pipe', 4, 'brick', .85, 0x934c36), // 29 China Basin Yard
]

export function frontage(park) {
  return Number.isInteger(park?.id) ? clubs[park.id] ?? cedar : cedar
}
