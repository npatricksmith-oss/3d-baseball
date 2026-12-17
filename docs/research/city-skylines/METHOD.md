# Skyline research brief (shared by five researchers)

Context: a fictional baseball game (3d-baseball). Each of 30 fictional clubs plays in its own fictional ballpark. Behind the outfield fence of each park we draw a stylized, low-poly silhouette of the club's home city's REAL skyline, built from simple shapes in code. We need good research notes so the shapes, heights and arrangement are roughly right and the city is recognisable. Do NOT copy photos, textures or 3D models; we only need facts (names, heights, shapes, where things are relative to each other).

Your job: for each city assigned to you, research from public sources (Wikipedia, CTBUH/Emporis lists, city/tourism pages, Google Maps knowledge, encyclopedic text). Use WebSearch/WebFetch. Verify heights with real numbers (metres; give feet in the note if the source uses feet). Write ONE markdown file per city to /var/home/rocky/.local/state/rocky/work/2026-12-17-bb-club-parks-city/research/<ABBR>.md (ABBR given below), in exactly this format:

```
# <City> - <Club nickname> (<ABBR>)
Elevation of the city centre: <feet> ft.  Climate in one line: <...>
Sources: <3-6 URLs actually read>

## Viewpoint
One short paragraph: choose a plausible spot for a fictional ballpark in this city (a neighbourhood, e.g. "on the waterfront south of downtown") and which way centre field faces, so that the best-known part of the skyline stands behind the outfield. Say what real direction the viewer looks (e.g. looking north). All bearings below are measured from that view: 0 = straight over centre field, negative = to the left (third-base side), positive = to the right (first-base side), range -90..+90.

## Elements
| name | shape | bearing_deg | distance_km | width_m | depth_m | height_m | colour | note |
|---|---|---|---|---|---|---|---|---|
(10 to 16 rows. Distance is from home plate; compress real distances into 0.8 to 4.0 km but keep the real ORDER (what is nearer / farther) and the real left-to-right arrangement. Heights are real heights in metres.)

## Ground and horizon
Hills, ridges, mountains, coast, rivers, lakes, bay, parks that shape the horizon: where (bearing), how high above the city (m), how far (km), whether snow-capped etc. Water bands: bearing span, near distance.

## Recognisable detail
3-6 bullet points: what makes this skyline recognisable at a glance in silhouette (e.g. spire on top, stepped crown, tall thin needle, hole in the building) and which landmark to make tallest.

## Park character
Two or three lines of physically sensible ideas for the ballpark itself that fit this city: wall heights/odd shapes in a field squeezed by streets, wind off water, cold/hot/humid weather, dome or no, roof, roof colour. Fictional park NAME suggestion (not a real stadium's name, not a real sponsor), and 3 colours as hex (wall, seats, accent) to suit the club.
```

Shape vocabulary (use only these in the `shape` column; add a parenthetical in `note` for details):
box (plain rectangular tower), stepped (setbacks/tiers), slab (wide thin slab), tower_spire (box or stepped tower with a needle or spire on top), pyramid (pyramid or pyramid-topped), cylinder (round tower), dome, arch, needle (thin shaft with a disc or bulb, like a space needle), stack (chimney or smokestack), crane, suspension_bridge (two towers, deck, cables), arch_bridge, cable_stayed_bridge, ridge (long hill or mountain range, width is its span), mountain (single peak), water (flat band), stadium (low bowl), low_block (cluster of low buildings).
Colours: glass_blue, glass_green, glass_dark, stone, brick, steel, white, copper, concrete, sand, red_steel.

Rules (for ridge and mountain rows, height is the apparent height above the city, not the summit altitude): recognisability first - include the 3-5 most iconic towers, the major bridges, the hills and the water that frame the real skyline. Real arrangement matters more than exact distances. Two clubs share some cities (New York, Chicago): use the different viewpoint stated below so the two parks do not look the same. Be efficient: roughly 3-6 searches/fetches per city is plenty. If a number can't be verified, give your best estimate and say "est." in the note. Do not write anything outside the research folder. When finished, reply with ONE line: the files written and any city you could not research well.
