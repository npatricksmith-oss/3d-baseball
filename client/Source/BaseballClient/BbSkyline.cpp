#include "BbSkyline.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "Engine/World.h"
#include "Materials/Material.h"
#include "Materials/MaterialExpressionVertexColor.h"
#include "MeshDescription.h"
#include "StaticMeshAttributes.h"

DEFINE_LOG_CATEGORY_STATIC(LogBbSkyline, Log, All);

namespace BbSkyline
{
namespace
{
	enum EShape
	{
		Box, Stepped, Slab, TowerSpire, Pyramid, Cylinder, Dome, Arch, Needle, Stack, Crane,
		SuspensionBridge, ArchBridge, CableStayedBridge, Ridge, Mountain, Water, Stadium, LowBlock
	};
	enum EFinish { GlassBlue, GlassGreen, GlassDark, Stone, Brick, Steel, White, Copper, Concrete, Sand, RedSteel };
	enum EDetail
	{
		Plain, Bartle, Beacon, BigA, Braced, Brooklyn, CN, Camel, Capitol, Carrier, Cash, Chrysler, Clock,
		Coit, Corncobs, Cupola, Dutch, EastSpan, Emerald, Empire, Facets, Fountain, Gables, Gilt, Globe, Gold,
		Halo, Hancock, Hoan, Hunt, Iron, Keyhole, Liberty, Library, Mast, Minarets, Obelisk, Offset, Palms, Patina,
		Pedestal, Pentagon, Pinnacles, Roebling, Rounded, Sail, Satellites, Saucer, Setbacks, Silos, Snow,
		Stem, Sutro, Terraces, Tiara, Trade, Transamerica, Truss, TwinPeaks, TwinSpire, Twins, Viaduct,
		Wedge, WestSpan, Wheel, Willis, Wings, Zakim
	};

	// docs/research/city-skylines, in bb_league CLUBS order. Dimensions in metres, distance
	// in km. The last column selects details that the common outline alone can't convey.
	struct FElement
	{
		EShape Shape;
		double Bearing, Km, Width, Depth, Height;
		EFinish Finish;
		EDetail Detail = Plain;
	};

	// 0  Boston
	constexpr FElement BOS[] = {
		{ LowBlock, 0, 0.9, 700, 100, 25, Brick }, // Back Bay roofline
		{ Slab, 0, 1.47, 50, 20, 241, GlassBlue }, // John Hancock Tower
		{ TowerSpire, 3.8, 1.55, 45, 45, 228, Stone, Mast }, // Prudential Tower
		{ Cylinder, 9, 1.65, 40, 40, 226, GlassBlue }, // One Dalton
		{ Box, -9, 3.0, 45, 40, 209, GlassBlue }, // Millennium Tower
		{ Stepped, -7, 3.1, 60, 50, 211, GlassBlue }, // Winthrop Center
		{ Box, 1.7, 3.2, 45, 40, 206, GlassBlue }, // South Station Tower
		{ Slab, -2, 3.3, 40, 30, 187, Concrete }, // Federal Reserve Bank
		{ Cylinder, -5, 3.5, 50, 50, 183, Stone }, // One International Place
		{ Pyramid, -3.6, 3.5, 40, 40, 164, Stone }, // Two International Place
		{ TowerSpire, -11, 3.6, 25, 25, 151, Stone, Clock }, // Custom House Tower
		{ CableStayedBridge, -22, 2.32, 430, 30, 82, GlassDark, Zakim }, // Zakim Bridge
		{ Pyramid, -29, 3.9, 10, 10, 85, Stone, Obelisk }, // Bunker Hill Monument
		{ Water, -55, 0.8, 3000, 400, 0, GlassBlue }, // Charles River
		{ Water, -10, 4.0, 3000, 300, 0, GlassBlue }, // Boston Harbor
	};

	// 1  New York
	constexpr FElement NYS[] = {
		{ TowerSpire, 1, 2.2, 55, 40, 381, Stone, Empire }, // Empire State Building
		{ TowerSpire, -5, 1.9, 35, 35, 320, Steel, Chrysler }, // Chrysler Building
		{ TowerSpire, -1.6, 2.12, 50, 40, 427, GlassBlue }, // One Vanderbilt
		{ Slab, -8, 1.9, 60, 50, 246, Stone }, // MetLife Building
		{ Slab, -11, 1.6, 50, 50, 279, Steel, Wedge }, // Citigroup Center
		{ Box, 4, 2.1, 28, 28, 426, Concrete }, // 432 Park Avenue
		{ Stepped, 7, 2.1, 18, 30, 435, GlassBlue }, // 111 West 57th Street
		{ Box, 10, 2.25, 30, 30, 472, GlassBlue }, // Central Park Tower
		{ TowerSpire, 13, 2.0, 55, 55, 366, GlassBlue }, // Bank of America Tower
		{ Slab, 16, 2.4, 60, 40, 390, GlassBlue }, // 30 Hudson Yards
		{ TowerSpire, -14, 4.0, 60, 60, 541, GlassBlue, Trade }, // One World Trade Center
		{ ArchBridge, -26, 2.0, 1100, 20, 60, Steel, Truss }, // Queensboro Bridge
		{ Ridge, 22, 0.9, 1000, 300, 20, GlassGreen }, // Central Park
		{ Water, -28, 0.8, 1500, 300, 0, GlassBlue }, // East River
		{ Water, 47, 3.5, 2000, 400, 0, GlassBlue }, // Hudson River
	};

	// 2  Toronto
	constexpr FElement TOR[] = {
		{ Needle, 4, 2.49, 48, 30, 553, Concrete, CN }, // CN Tower
		{ Dome, 5, 1.6, 220, 220, 86, Concrete }, // Rogers Centre
		{ LowBlock, 2, 2.4, 200, 60, 30, Stone }, // Union Station roofline
		{ Box, -5, 2.5, 70, 50, 298, White }, // First Canadian Place
		{ Stepped, -7.6, 2.55, 65, 55, 275, Stone }, // Scotia Plaza
		{ TowerSpire, -2, 2.5, 60, 60, 261, GlassDark }, // TD Canada Trust Tower
		{ Box, -10, 2.7, 55, 45, 239, Steel }, // Commerce Court West
		{ Box, 10, 2.6, 60, 40, 243, GlassBlue }, // CIBC Square
		{ Box, 13, 2.8, 45, 45, 352, GlassBlue }, // Pinnacle One Yonge (SkyTower)
		{ Box, -17, 3.2, 45, 45, 272, GlassBlue }, // Aura
		{ Box, -25, 4.0, 35, 35, 257, GlassBlue }, // One Bloor
		{ LowBlock, 42, 3.3, 3000, 400, 10, GlassGreen }, // Toronto Islands
		{ Water, 57, 0.8, 1450, 800, 0, GlassBlue }, // Lake Ontario
	};

	// 3  Baltimore
	constexpr FElement BAL[] = {
		{ LowBlock, -13, 1.0, 200, 80, 30, Brick }, // Domino Sugars refinery
		{ Ridge, -19, 2.2, 300, 100, 30, GlassGreen }, // Federal Hill
		{ TowerSpire, -8, 1.93, 27, 20, 88, Brick, Clock }, // Bromo-Seltzer Tower
		{ Box, -5, 2.7, 45, 35, 152, GlassBlue }, // 414 Light Street
		{ Box, 0, 2.5, 55, 40, 161, Concrete }, // 100 Light Street
		{ Box, 2, 2.9, 45, 40, 128, GlassDark }, // 100 East Pratt Street
		{ Stepped, 5, 3.1, 40, 40, 155, Stone }, // Bank of America Building
		{ Box, 7, 3.15, 50, 40, 150, GlassBlue, Beacon }, // Schaefer Building
		{ TowerSpire, 9, 2.95, 45, 40, 138, Stone }, // Commerce Place
		{ Cylinder, -2, 2.6, 50, 50, 124, GlassDark, Pentagon }, // Baltimore World Trade Center
		{ Box, 12, 2.0, 50, 40, 131, GlassBlue }, // Marriott Waterfront
		{ Box, 15, 1.9, 50, 40, 107, GlassBlue }, // Legg Mason Tower
		{ Water, 0, 0.8, 2500, 700, 0, GlassBlue }, // Inner Harbor and Northwest Harbor
		{ Stack, -14, 1, 13, 13, 56, Brick }, // Refinery
	};

	// 4  Tampa
	constexpr FElement TAM[] = {
		{ TowerSpire, -15, 1.84, 100, 40, 40, Steel, Minarets }, // Plant Hall (Univ. of Tampa)
		{ Water, -11, 2.5, 150, 300, 0, GlassBlue }, // Hillsborough River
		{ Cylinder, -8, 2.42, 45, 38, 138, Concrete }, // Rivergate Tower
		{ Box, -5, 3.2, 50, 35, 140, GlassDark }, // Park Tower
		{ Box, -1, 2.9, 50, 40, 176, GlassBlue }, // Bank of America Plaza
		{ Stepped, 2, 3.1, 45, 40, 164, GlassBlue }, // One Tampa City Center
		{ Stepped, -3, 2.65, 45, 45, 176, Stone }, // 100 North Tampa
		{ Box, 4, 3.5, 35, 35, 140, GlassBlue }, // Element
		{ Box, 9, 2.9, 45, 40, 160, GlassBlue }, // Truist Place
		{ LowBlock, 0, 2.2, 220, 80, 30, Concrete }, // Tampa Convention Center
		{ Stadium, 17, 2.25, 140, 140, 35, Concrete }, // Channelside arena
		{ LowBlock, 5, 2.0, 300, 100, 40, GlassBlue }, // Harbour Island towers
		{ Water, 29, 0.9, 2400, 700, 0, GlassBlue }, // Hillsborough Bay and Port of Tampa
		{ LowBlock, -22, .8, 144, 12, 34, GlassDark, Palms }, // Palm row
	};

	// 5  Chicago
	constexpr FElement CHS[] = {
		{ Stepped, 0, 2.2, 70, 70, 442, GlassDark, Willis }, // Willis Tower
		{ TowerSpire, -3, 2.05, 40, 40, 293, White }, // 311 South Wacker
		{ Pyramid, 7, 2.1, 40, 40, 184, Stone }, // Chicago Board of Trade
		{ Cylinder, -7, 2.5, 105, 60, 179, Concrete, Corncobs }, // Marina City
		{ TowerSpire, 10, 3.15, 55, 45, 423, GlassBlue, Setbacks }, // Trump International
		{ TowerSpire, 5, 4.0, 70, 50, 344, GlassDark, Hancock }, // 875 North Michigan (Hancock Center)
		{ TowerSpire, 13, 3.0, 40, 40, 303, White }, // Two Prudential Plaza
		{ Slab, 16, 3.0, 55, 55, 346, White }, // Aon Center
		{ TowerSpire, 19, 3.4, 50, 50, 365, GlassGreen, Facets }, // St. Regis Chicago (Vista Tower)
		{ Cylinder, 22, 3.6, 60, 60, 197, GlassDark }, // Lake Point Tower
		{ Stack, -26, 1.0, 12, 12, 70, Brick }, // Chimneys
		{ Stack, -22, 0.8, 10, 10, 55, Brick }, // Chimney, shorter
		{ LowBlock, 0, 0.8, 600, 100, 25, Brick }, // Rail yard and warehouses
		{ Water, 51, 3.3, 3850, 1000, 0, GlassBlue }, // Lake Michigan
		{ Water, 0, 1, 490, 60, 0, GlassBlue }, // South-Branch
	};

	// 6  Cleveland
	constexpr FElement CLE[] = {
		{ Pyramid, -2, 1.9, 55, 55, 288.7, Stone }, // Key Tower
		{ Stepped, -6, 1.75, 45, 45, 215.8, Stone, Cupola }, // Terminal Tower
		{ Stepped, 2, 1.85, 50, 50, 200.6, GlassDark }, // 200 Public Square
		{ Box, -13, 2.3, 50, 40, 187.8, GlassBlue }, // Sherwin-Williams HQ
		{ Slab, 9, 2.1, 70, 25, 161.2, Concrete }, // Erieview Tower
		{ Box, 15, 2.1, 45, 45, 137.2, GlassBlue, Wedge }, // One Cleveland Center
		{ Box, 5, 1.95, 45, 45, 135.9, Stone }, // Fifth Third Center
		{ Slab, 4, 2.2, 70, 35, 128, Concrete }, // Justice Center
		{ Box, -17, 2.1, 40, 40, 131.1, Stone }, // Federal Courthouse
		{ Box, 18, 2.4, 45, 40, 125, GlassDark }, // PNC Center
		{ ArchBridge, -34, 1.7, 450, 25, 30, Stone }, // Hope Memorial Bridge
		{ ArchBridge, -24, 2.3, 500, 25, 60, Steel }, // Detroit-Superior Bridge
		{ Stadium, -9, 2.6, 300, 250, 50, Concrete }, // Lakefront football stadium
		{ LowBlock, -39, 1.0, 400, 150, 25, Brick }, // Flats warehouses
		{ Water, 5, 3.4, 3000, 600, 1, GlassBlue }, // Lake Erie
	};

	// 7  Detroit
	constexpr FElement DET[] = {
		{ Cylinder, -21, 1.32, 57, 57, 221.5, GlassDark }, // Renaissance Center Hotel
		{ Cylinder, -21, 1.41, 168, 45, 155, GlassDark, Satellites }, // RenCen Towers 100-400
		{ Stepped, -6, 1.55, 50, 50, 207.3, GlassBlue }, // Hudson's Tower
		{ TowerSpire, -11, 1.5, 45, 45, 188.7, Stone, Pinnacles }, // Ally Detroit Center
		{ Stepped, -13.5, 1.6, 40, 40, 173.3, Stone, Beacon }, // Penobscot Building
		{ Stepped, -16, 1.7, 40, 40, 151, Brick }, // Guardian Building
		{ Stepped, -2.5, 1.7, 40, 35, 140.4, Stone }, // Book Tower
		{ Box, -8.5, 1.7, 40, 40, 138.7, GlassDark }, // 150 West Jefferson
		{ Stepped, 26, 3.9, 60, 40, 135.5, Copper }, // Fisher Building
		{ SuspensionBridge, -29, 3.7, 560, 20, 118, Steel }, // Ambassador Bridge
		{ LowBlock, -42, 1.7, 700, 100, 100, GlassBlue }, // Windsor skyline (Canada)
		{ Stadium, 4, 1.45, 250, 200, 45, Concrete }, // Ford Field area stadiums
		{ Water, -54, 1.0, 2500, 400, 1, GlassBlue }, // Detroit River
	};

	// 8  Kansas City
	constexpr FElement KC[] = {
		{ TowerSpire, 10, 2.0, 45, 45, 189.9, Stone, Cupola }, // One Kansas City Place
		{ Box, 12.5, 2.1, 45, 45, 180.1, GlassDark }, // Town Pavilion
		{ Stack, 0, 2.1, 225, 12, 100, Concrete, Bartle }, // Bartle Hall pylons
		{ Stepped, 5, 2.1, 40, 40, 146.6, Stone, Beacon }, // Power and Light Building
		{ TowerSpire, 18, 2.4, 35, 35, 138.3, Stone, TwinSpire }, // 909 Walnut
		{ Stepped, 21, 2.0, 40, 40, 135, Stone }, // Kansas City City Hall
		{ Box, 14.5, 2.05, 40, 40, 129.5, GlassBlue }, // 1201 Walnut
		{ Slab, 16, 2.4, 50, 25, 124.1, GlassDark }, // Commerce Tower
		{ Box, 24, 2.0, 35, 35, 115.5, Brick }, // Oak Tower
		{ Box, -29, 1.95, 45, 45, 153.6, Concrete }, // Sheraton Crown Center
		{ LowBlock, -18, 1.4, 150, 60, 40, Stone }, // Union Station
		{ TowerSpire, -24, 1.4, 30, 30, 66, Stone, Obelisk }, // Liberty Memorial tower
		{ Water, 20, 3.9, 3000, 300, 1, GlassBlue }, // Missouri River
		{ Ridge, -27, 3.8, 1500, 100, 60, Sand }, // Kansas-side bluffs
	};

	// 9  Minneapolis
	constexpr FElement MIN[] = {
		{ Stepped, 3, 2.0, 55, 55, 241.4, GlassBlue, Facets }, // IDS Center
		{ Stepped, -5, 2.2, 45, 45, 236.5, GlassBlue, Halo }, // Capella Tower
		{ Stepped, -2.7, 2.2, 50, 50, 236.3, Stone }, // Wells Fargo Center
		{ Box, 0, 2.1, 40, 40, 203.6, GlassDark }, // 33 South Sixth
		{ Box, 9, 2.3, 40, 40, 177.2, GlassBlue }, // Two22
		{ Box, -7.4, 2.2, 45, 45, 171, GlassDark }, // US Bank Plaza
		{ Pyramid, 6, 2.2, 30, 30, 136.2, Stone }, // Foshay Tower
		{ Box, 13, 2.25, 40, 40, 149.9, GlassGreen }, // Target Plaza South
		{ Box, -13.5, 2.8, 40, 40, 166.7, GlassBlue }, // Eleven on the River
		{ Stack, -18, 2.45, 85, 40, 55, Brick, Silos }, // Mill City silos
		{ ArchBridge, -26, 2.35, 590, 9, 18, Stone, Viaduct }, // Stone Arch Bridge
		{ LowBlock, 15, 0.9, 500, 80, 30, Brick }, // Warehouse blocks of the North Loop
		{ Water, -47, 1.3, 1200, 150, 1, GlassBlue }, // Mississippi River
		{ LowBlock, -2, 1.6, 420, 80, 28, Brick }, // North-Loop
	};

	// 10  Anaheim
	constexpr FElement ANA[] = {
		{ Mountain, -15, 1.15, 120, 120, 45, White, Snow }, // Matterhorn
		{ Dome, -8, 1.3, 90, 90, 36, White }, // Space Mountain
		{ TowerSpire, -11, 1.0, 40, 40, 23, Stone, Minarets }, // Sleeping Beauty Castle
		{ Box, 6, 1.0, 40, 40, 56, Stone }, // California Adventure tower
		{ LowBlock, 13, 1.5, 250, 100, 25, Stone }, // Anaheim Convention Center
		{ LowBlock, 0, 2.5, 500, 150, 60, GlassBlue }, // Platinum Triangle blocks
		{ Dome, -3, 2.8, 150, 120, 40, Concrete }, // Honda Center
		{ Stack, 1, 1.9, 42, 20, 70, Steel, BigA }, // Angel Stadium Big A
		{ Ridge, -20, 3.5, 2500, 500, 150, Sand }, // Anaheim Hills foothills
		{ Ridge, 0, 7.4, 8500, 800, 900, Sand }, // Santa Ana Mountains
		{ Mountain, 8, 9, 2900, 600, 1690, Sand }, // Santiago Peak
		{ Mountain, 2, 9, 2900, 600, 1630, Sand }, // Modjeska Peak
	};

	// 11  Houston
	constexpr FElement HOU[] = {
		{ Box, 8, 2.0, 45, 45, 305.4, Stone, Pentagon }, // JPMorgan Chase Tower
		{ Box, -1, 2.3, 45, 45, 302.4, GlassGreen, Facets }, // Wells Fargo Plaza
		{ Stepped, 3, 2.3, 68, 45, 237.8, Stone, Dutch }, // TC Energy Center
		{ Pyramid, -6, 2.7, 51, 40, 232.3, Stone, Terraces }, // Heritage Plaza
		{ Box, -3, 2.4, 45, 45, 230.4, GlassDark }, // Enterprise Plaza
		{ Slab, -9, 2.0, 40, 35, 230.1, GlassBlue }, // 609 Main at Texas
		{ Box, -13, 2.3, 40, 40, 225.9, GlassBlue }, // CenterPoint Energy Plaza
		{ Box, 11, 2.0, 40, 40, 224, GlassBlue }, // Texas Tower
		{ Box, -16, 2.6, 40, 40, 223.1, GlassDark }, // 1600 Smith
		{ TowerSpire, -26, 4.0, 45, 45, 274.6, GlassDark }, // Williams Tower
		{ LowBlock, 0, 1.2, 600, 30, 15, Concrete }, // I-45 and US-59 elevated freeways
		{ Water, 35, 1.6, 800, 100, 1, GlassBlue }, // Buffalo Bayou
		{ Dome, -38, 3.7, 220, 220, 63, White }, // Astrodome
	};

	// 12  Dallas
	constexpr FElement DAL[] = {
		{ Box, -2, 2.6, 55, 55, 281, GlassBlue }, // Bank of America Plaza
		{ TowerSpire, -5, 2.8, 50, 50, 270, GlassDark }, // Renaissance Tower
		{ Box, -8, 3.3, 45, 45, 240, GlassDark }, // Comerica Bank Tower
		{ Slab, -21, 3.5, 70, 28, 225, GlassDark, Keyhole }, // Chase Tower
		{ Stepped, -15, 2.8, 55, 55, 220, GlassGreen, Wedge }, // Fountain Place
		{ Box, -18, 3.2, 40, 40, 209, Stone }, // Trammell Crow Center
		{ Box, -10, 3.4, 40, 40, 200, GlassDark }, // 1700 Pacific
		{ Box, -12, 3.2, 40, 40, 197, GlassDark }, // Santander Tower
		{ Stepped, -6.5, 3.1, 40, 40, 192, GlassBlue }, // Energy Plaza
		{ Needle, 8, 2.2, 41, 20, 171, Steel, Globe }, // Reunion Tower
		{ CableStayedBridge, -10, 1.38, 368, 25, 122, White, Hunt }, // Margaret Hunt Hill Bridge
		{ Ridge, 0, 1.4, 900, 60, 8, Concrete }, // Trinity River levee
		{ LowBlock, 3, 2.3, 400, 80, 35, Brick }, // West End low block
		{ Water, 0, 1.5, 2900, 80, 0, GlassBlue }, // Trinity River
	};

	// 13  Seattle
	constexpr FElement SEA[] = {
		{ Stepped, 6, 1.6, 55, 55, 286, GlassDark, Setbacks }, // Columbia Center
		{ Pyramid, 3, 1.35, 25, 25, 142, White }, // Smith Tower
		{ Box, -5, 2.0, 30, 30, 157, Concrete, Pedestal }, // Rainier Tower
		{ Slab, -8, 2.1, 40, 30, 258, GlassBlue }, // Rainier Square Tower
		{ Box, -11, 2.0, 45, 45, 235, GlassBlue }, // 1201 Third Avenue
		{ Box, 0, 2.1, 40, 40, 230, Stone }, // Two Union Square
		{ Box, 11, 1.7, 45, 40, 220, GlassBlue }, // Seattle Municipal Tower
		{ Box, -2, 1.8, 45, 45, 190, Steel }, // Safeco Plaza (1001 4th)
		{ Needle, -20, 2.12, 52, 40, 184, Steel, Saucer }, // Space Needle
		{ Cylinder, -25, 1.9, 50, 10, 53, White, Wheel }, // Seattle Great Wheel
		{ Stadium, 17, 1.63, 200, 200, 40, Concrete }, // Lumen Field
		{ Crane, -35, 1.4, 190, 10, 70, RedSteel }, // Harbor Island cranes
		{ Ridge, -49, 4.0, 2500, 200, 450, Stone, Snow }, // Olympic Mountains
		{ Ridge, 20, 3.0, 2000, 300, 70, GlassGreen }, // First Hill / Capitol Hill
		{ Water, -54, 1.0, 1360, 1200, 0, GlassBlue }, // Elliott Bay
		{ Mountain, 24, 4, 2350, 700, 515, White, Snow }, // Rainier
	};

	// 14  Oakland
	constexpr FElement OAK[] = {
		{ Stepped, 3, 1.2, 45, 45, 98, White, Cupola }, // Oakland City Hall
		{ Box, 7, 0.95, 40, 40, 110, GlassDark }, // 1111 Broadway
		{ TowerSpire, 12, 1.05, 18, 18, 94, Copper, Clock }, // Tribune Tower
		{ Box, 15, 1.4, 35, 35, 114, GlassBlue }, // 17th and Broadway
		{ Box, 9, 1.7, 40, 40, 120, GlassBlue }, // 1900 Broadway
		{ Box, 18, 1.15, 40, 40, 123, GlassBlue }, // Atlas
		{ Slab, 22, 2.0, 50, 25, 123, GlassBlue }, // Ordway Building
		{ Slab, 25, 1.32, 55, 30, 119, White }, // Kaiser Center
		{ Box, 27, 1.75, 38, 38, 113, Stone }, // Lake Merritt Plaza
		{ LowBlock, -4, 0.9, 300, 100, 20, Brick }, // Old Oakland low block
		{ SuspensionBridge, -31, 3.2, 730, 30, 160, Steel, EastSpan }, // Bay Bridge east span
		{ Crane, -21, 0.95, 185, 10, 90, RedSteel }, // Port cranes
		{ Ridge, 34, 4.0, 3000, 400, 350, Sand }, // Oakland Hills
		{ Water, 33, 2.3, 1200, 600, 0, GlassBlue }, // Lake Merritt
		{ Water, -52, 0.8, 1500, 600, 0, GlassBlue }, // San Francisco Bay
	};

	// 15  Philadelphia
	constexpr FElement PHI[] = {
		{ Box, -13, 3.4, 40, 40, 339, GlassBlue, Offset }, // Comcast Technology Center
		{ Slab, -10, 3.3, 45, 45, 297, GlassBlue }, // Comcast Center
		{ TowerSpire, -6, 3.1, 55, 55, 288, GlassBlue, Chrysler }, // One Liberty Place
		{ Stepped, -3, 3.0, 55, 55, 258, GlassBlue, Gables }, // Two Liberty Place
		{ Box, -16, 3.2, 50, 50, 241, Stone }, // BNY Mellon Center
		{ Box, -8, 3.4, 45, 45, 225, GlassBlue }, // Three Logan Square
		{ Box, -28, 3.4, 45, 45, 222, GlassBlue }, // FMC Tower (Cira Centre South)
		{ Box, -19, 3.35, 95, 40, 174, Stone }, // Commerce Square
		{ TowerSpire, 5, 2.29, 130, 130, 167, Stone, Clock }, // City Hall
		{ Box, 0, 2.9, 35, 35, 188, GlassBlue }, // W Philadelphia
		{ SuspensionBridge, 25, 2.96, 700, 25, 117, GlassDark }, // Benjamin Franklin Bridge
		{ Water, 41, 2.3, 2300, 400, 0, GlassBlue }, // Delaware River
		{ LowBlock, -32, 1.0, 500, 100, 20, Brick }, // Rowhouse low blocks
	};

	// 16  New York
	constexpr FElement NYE[] = {
		{ TowerSpire, -12, 3.8, 65, 65, 541, GlassBlue, Trade }, // One World Trade Center
		{ Slab, -9, 3.6, 50, 40, 329, GlassDark }, // Three World Trade Center
		{ TowerSpire, -6, 3.15, 35, 35, 283, Stone, Patina }, // 40 Wall Street
		{ TowerSpire, -4, 3.75, 40, 40, 241, Stone, Patina }, // Woolworth Building
		{ TowerSpire, -2, 3.1, 35, 35, 290, Stone }, // 70 Pine Street
		{ Box, 0, 3.65, 40, 40, 265, Steel }, // 8 Spruce Street
		{ TowerSpire, 3, 3.9, 110, 60, 180, Stone }, // Municipal Building
		{ SuspensionBridge, 12, 2.16, 460, 25, 85, Stone, Brooklyn }, // Brooklyn Bridge
		{ SuspensionBridge, 22, 3.2, 451, 30, 102, Steel }, // Manhattan Bridge
		{ SuspensionBridge, 31, 4.0, 490, 30, 102, Steel }, // Williamsburg Bridge
		{ Needle, -36, 2.35, 31, 15, 93, Copper, Liberty }, // Statue of Liberty
		{ LowBlock, -18, 1.2, 600, 150, 20, Concrete }, // Governors Island
		{ Water, -20, 0.8, 3000, 1200, 0, GlassBlue }, // New York Upper Bay
	};

	// 17  Atlanta
	constexpr FElement ATL[] = {
		{ TowerSpire, -12, 2.4, 50, 50, 312, GlassDark, Gilt }, // Bank of America Plaza
		{ Box, -18, 2.45, 50, 50, 264, Stone }, // Truist Plaza
		{ TowerSpire, -7, 3.95, 45, 45, 250, Stone }, // One Atlantic Center
		{ TowerSpire, -21, 1.95, 45, 45, 235, Stone, TwinSpire }, // 191 Peachtree Tower
		{ Box, -9, 3.8, 40, 40, 228, GlassBlue }, // 1072 West Peachtree
		{ Cylinder, -26, 2.05, 70, 70, 220, GlassDark }, // Westin Peachtree Plaza
		{ Box, -23, 2.3, 45, 45, 213, Stone }, // Georgia-Pacific Tower
		{ Box, -4, 4.0, 40, 40, 211, GlassBlue }, // Promenade II
		{ Box, -15, 2.9, 40, 40, 206, Stone }, // Tower Square
		{ Box, -2, 3.9, 40, 40, 200, GlassBlue }, // 1180 Peachtree
		{ Dome, -32, 1.45, 105, 80, 75, Copper, Gilt }, // Georgia State Capitol
		{ Stadium, -37, 2.35, 300, 300, 85, White }, // Mercedes-Benz Stadium
		{ Mountain, 32, 4.0, 1800, 600, 251, Stone }, // Stone Mountain
		{ Ridge, 0, 1.5, 3000, 100, 25, GlassGreen }, // Tree canopy
		{ LowBlock, -5, 0.9, 400, 80, 30, Brick }, // Railyard low blocks
	};

	// 18  Washington
	constexpr FElement WAS[] = {
		{ Pyramid, -17, 2.34, 19, 17, 169, White, Obelisk }, // Washington Monument
		{ Dome, 9, 1.57, 95, 100, 88, White, Capitol }, // US Capitol dome
		{ LowBlock, 9, 1.68, 230, 60, 30, Concrete }, // Capitol wings
		{ TowerSpire, -3, 2.8, 30, 30, 96, Stone, Clock }, // Old Post Office tower
		{ LowBlock, 22, 1.7, 170, 60, 35, Stone }, // Library of Congress block
		{ LowBlock, -2, 2.6, 220, 80, 40, Stone }, // Federal Triangle block
		{ Dome, -23, 2.6, 50, 50, 30, White }, // Jefferson Memorial
		{ Box, -27, 3.6, 60, 35, 30, White }, // Lincoln Memorial
		{ TowerSpire, -7, 4.0, 40, 120, 92, Stone, Pinnacles }, // Washington National Cathedral
		{ Slab, -20, 3.8, 150, 60, 30, White }, // Kennedy Center
		{ Box, -30, 4.0, 40, 40, 120, GlassDark }, // Rosslyn tower cluster
		{ Dome, 30, 4.0, 60, 80, 100, Stone }, // Basilica of the National Shrine
		{ Ridge, -29, 4.0, 800, 80, 60, Concrete }, // Arlington bluff
		{ LowBlock, 37, 1.2, 300, 80, 25, Brick }, // Capitol Hill rowhouse filler
		{ Water, -55, 0.8, 770, 120, 0, GlassBlue }, // Anacostia
		{ Water, -38, 3.8, 700, 200, 0, GlassBlue }, // Potomac
	};

	// 19  Miami
	constexpr FElement MIA[] = {
		{ TowerSpire, 19, 2.3, 45, 40, 265, GlassBlue }, // Panorama Tower
		{ Stepped, -3, 2.9, 40, 40, 250, GlassBlue, Sail }, // Aston Martin Residences
		{ Box, 9, 2.6, 45, 40, 240, GlassBlue }, // Four Seasons Hotel Miami
		{ Box, -11, 2.7, 55, 40, 233, GlassDark }, // Southeast Financial Center
		{ Box, 13, 2.4, 50, 45, 221, GlassBlue }, // 830 Brickell
		{ Stepped, -7, 2.6, 45, 40, 190, Concrete, Rounded }, // Miami Tower
		{ TowerSpire, -27, 3.0, 40, 40, 216, White }, // One Thousand Museum
		{ Box, -31, 3.1, 40, 40, 214, GlassBlue }, // Marquis Miami
		{ TowerSpire, -21, 2.8, 25, 25, 78, Sand, Cupola }, // Freedom Tower
		{ LowBlock, 14, 2.3, 600, 100, 100, GlassBlue }, // Brickell mid-rise fill
		{ LowBlock, -12, 2.5, 500, 100, 90, Concrete }, // Downtown mid-rise fill
		{ Water, 15, 3.3, 9200, 420, 0, GlassBlue }, // Biscayne Bay
		{ Crane, 2, 4.0, 240, 10, 60, RedSteel }, // Port Miami cranes
		{ LowBlock, 28, 4.0, 800, 20, 25, Concrete }, // Rickenbacker Causeway bridge
		{ LowBlock, -21, 4.0, 800, 60, 80, Concrete }, // Miami Beach condo strip
		{ LowBlock, -17, .8, 144, 12, 34, GlassDark, Palms }, // Palm row
	};

	// 20  Chicago
	constexpr FElement CHG[] = {
		{ Stepped, 8, 3.7, 69, 69, 442, GlassDark, Willis }, // Willis Tower
		{ TowerSpire, -21, 1.96, 80, 50, 344, GlassDark, Hancock }, // 875 N Michigan (Hancock Center)
		{ TowerSpire, -6, 2.6, 55, 55, 423, GlassBlue, Setbacks }, // Trump International Hotel & Tower
		{ Slab, -16, 3.1, 60, 60, 346, White }, // Aon Center
		{ Stepped, -13, 2.9, 45, 45, 363, GlassBlue, Facets }, // St. Regis Chicago (Vista Tower)
		{ TowerSpire, -10, 3.2, 40, 40, 303, White }, // Two Prudential Plaza
		{ Stepped, -8, 3.1, 50, 50, 183, Stone }, // One Prudential Plaza
		{ TowerSpire, -17.8, 1.5, 12, 12, 47, Stone }, // Water Tower
		{ Cylinder, -32, 2.7, 50, 50, 197, GlassDark }, // Lake Point Tower
		{ LowBlock, -27, 2.0, 400, 80, 130, Concrete }, // Streeterville lakeshore fill
		{ LowBlock, -36, 3.1, 1010, 100, 15, Concrete }, // Navy Pier
		{ Cylinder, -36, 3.1, 60, 5, 60, Steel, Wheel }, // Navy Pier Centennial Wheel
		{ LowBlock, 3, 3.4, 800, 100, 150, Stone }, // Loop mid-rise fill
		{ TowerSpire, 11, 3.85, 40, 40, 293, White }, // 311 S Wacker
		{ Water, -61, 0.8, 950, 680, 0, GlassBlue }, // Lake Michigan
		{ LowBlock, 38, 3.5, 800, 100, 60, Brick }, // West-side low skyline
	};

	// 21  Cincinnati
	constexpr FElement CIN[] = {
		{ TowerSpire, 11, 2.0, 45, 45, 203, GlassBlue, Tiara }, // Great American Tower
		{ Stepped, 0, 2.1, 45, 45, 175, Stone, Beacon }, // Carew Tower
		{ TowerSpire, -3, 2.0, 30, 30, 151, Stone }, // Fourth and Vine Tower
		{ Box, 6, 1.95, 40, 40, 143, GlassDark }, // Scripps Center
		{ Box, 3, 2.05, 45, 40, 129, GlassDark }, // Fifth Third Center
		{ TowerSpire, 8, 2.2, 30, 25, 110, Stone }, // Procter & Gamble Towers
		{ LowBlock, -6, 2.0, 350, 80, 60, Concrete }, // Convention centre and downtown fill
		{ SuspensionBridge, 11, 1.05, 320, 12, 70, Stone, Roebling }, // Roebling Suspension Bridge
		{ ArchBridge, 35, 1.7, 810, 6, 22, Steel, Truss }, // Purple People Bridge
		{ ArchBridge, -29, 1.7, 530, 30, 30, Steel, Truss }, // Brent Spence Bridge
		{ Stadium, 18, 1.6, 220, 220, 30, Concrete }, // Riverfront ballpark
		{ Ridge, 29, 3.5, 800, 400, 80, Sand }, // Mount Adams hill
		{ Ridge, 0, 4.0, 3000, 600, 100, Concrete }, // Cincinnati hills (Clifton basin rim)
		{ Water, 0, 0.8, 2600, 520, 0, GlassGreen }, // Ohio River
	};

	// 22  Pittsburgh
	constexpr FElement PIT[] = {
		{ Box, -24, 1.82, 65, 65, 256, Steel, Iron }, // U.S. Steel Tower
		{ Box, -21, 2.1, 50, 50, 221, Stone }, // BNY Mellon Center
		{ TowerSpire, -7, 1.47, 55, 55, 194, GlassBlue, Pinnacles }, // One PPG Place
		{ Box, -11, 1.5, 45, 40, 188, GlassBlue, Wedge }, // Fifth Avenue Place
		{ Box, -18, 1.8, 50, 50, 188, GlassDark }, // One Oxford Centre
		{ Pyramid, -29, 2.0, 40, 40, 177, Stone }, // Gulf Tower
		{ Pyramid, -26, 1.9, 28, 28, 145, Stone, Patina }, // Koppers Tower
		{ Box, -14, 1.6, 40, 35, 166, GlassGreen }, // Tower at PNC Plaza
		{ TowerSpire, -38, 4.0, 40, 40, 163, Stone }, // Cathedral of Learning
		{ SuspensionBridge, -12, 0.8, 124, 10, 40, Sand, Gold }, // Roberto Clemente Bridge (6th St)
		{ SuspensionBridge, -23.5, 0.9, 132, 10, 40, Sand, Gold }, // Andy Warhol Bridge (7th St)
		{ SuspensionBridge, -34.5, 1.0, 140, 10, 40, Sand, Gold }, // Rachel Carson Bridge (9th St)
		{ ArchBridge, 28, 1.0, 200, 20, 25, Steel }, // Fort Duquesne Bridge
		{ Needle, 22, 1.2, 20, 20, 46, White, Fountain }, // Point State Park fountain
		{ Ridge, 22, 2.8, 2800, 400, 130, Sand }, // Mt Washington
		{ Water, -8, 0.8, 1900, 420, 0, GlassBlue }, // Allegheny
		{ Water, 48, 1.2, 980, 300, 0, GlassBlue }, // Ohio
	};

	// 23  St. Louis
	constexpr FElement STL[] = {
		{ Arch, 4, 1.85, 192, 20, 192, Steel }, // Gateway Arch
		{ TowerSpire, -4, 2.3, 40, 40, 181, Stone, Patina }, // One Metropolitan Square
		{ Box, -18, 2.4, 45, 40, 179, GlassDark }, // 909 Chestnut Street
		{ Box, -22, 2.2, 90, 60, 173, Stone }, // Thomas F. Eagleton US Courthouse
		{ TowerSpire, -13, 2.7, 45, 40, 180, Stone }, // One US Bank Plaza
		{ Box, -15, 2.5, 40, 40, 122, Stone }, // Laclede Gas Building
		{ Stepped, -25, 2.3, 40, 40, 140, Stone }, // Southwestern Bell Building
		{ Pyramid, -28, 2.4, 50, 50, 117, Stone }, // Civil Courts Building
		{ Dome, -8, 2.2, 60, 60, 59, Stone, Patina }, // Old Courthouse
		{ ArchBridge, 11, 2.9, 520, 15, 30, Steel }, // Eads Bridge
		{ CableStayedBridge, -5, 4.0, 500, 25, 133, White }, // Stan Musial Veterans Memorial Bridge
		{ ArchBridge, 30, 1.3, 660, 30, 25, Concrete }, // Poplar Street Bridge
		{ Water, 50, 1.2, 1680, 500, 0, Sand }, // Mississippi River
		{ LowBlock, -32, 2.5, 600, 100, 60, Brick }, // Downtown fill
	};

	// 24  Milwaukee
	constexpr FElement MIL[] = {
		{ Box, 2, 3.3, 50, 50, 183, GlassDark, Braced }, // U.S. Bank Center
		{ Box, 4, 3.5, 45, 40, 169, GlassBlue }, // Northwestern Mutual Tower and Commons
		{ Pyramid, -1, 3.4, 35, 35, 106, GlassBlue }, // Northwestern Mutual North Tower
		{ TowerSpire, -6, 3.4, 38, 38, 167, Stone }, // 100 East Wisconsin
		{ Box, -9, 3.6, 40, 40, 130, GlassBlue }, // Associated Bank River Center
		{ TowerSpire, -4, 3.7, 25, 25, 108, Brick, Clock }, // Milwaukee City Hall
		{ TowerSpire, -13, 3.7, 30, 30, 85, Stone }, // Wisconsin Tower
		{ Slab, 6, 3.12, 55, 25, 164, GlassBlue }, // The Couture
		{ Arch, 12, 1.72, 112, 30, 30, White, Wings }, // Milwaukee Art Museum (Quadracci Pavilion)
		{ ArchBridge, -6, 1.35, 490, 25, 37, Steel, Hoan }, // Hoan Bridge
		{ Box, -24, 1.6, 18, 18, 85, Stone, Clock }, // Allen-Bradley Clock Tower
		{ Dome, -28, 1.48, 40, 60, 65, Copper }, // Basilica of St. Josaphat
		{ Water, 57, 1.0, 1660, 1500, 0, GlassBlue }, // Lake Michigan
		{ Water, -3, 1.4, 560, 180, 0, GlassBlue }, // Harbour
	};

	// 25  Los Angeles
	constexpr FElement LA[] = {
		{ TowerSpire, -2, 2.68, 55, 45, 335, GlassDark, Sail }, // Wilshire Grand Center
		{ Stepped, -9, 2.8, 61, 55, 310, Concrete, Library }, // U.S. Bank Tower
		{ Box, -6, 3.1, 50, 50, 262, GlassDark }, // Aon Center
		{ Box, -17, 2.7, 40, 40, 229, GlassDark }, // Two California Plaza
		{ Box, -14, 2.9, 45, 45, 228, GlassBlue }, // Gas Company Tower
		{ Box, -20, 2.6, 45, 45, 226, GlassDark }, // Wells Fargo Tower
		{ Box, -11, 2.8, 45, 45, 224, GlassBlue }, // Bank of America Plaza
		{ Box, -4, 3.4, 45, 45, 221, GlassDark }, // 777 Tower
		{ Pyramid, -26, 2.2, 35, 35, 138, White, Terraces }, // Los Angeles City Hall
		{ LowBlock, -36, 2.1, 100, 30, 40, Sand, Clock }, // Union Station and clock tower
		{ LowBlock, -14, 2.2, 100, 60, 45, Steel }, // Walt Disney Concert Hall
		{ Ridge, -12, 8, 10000, 1500, 450, Sand }, // Palos Verdes hills
		{ Ridge, 32, 5.2, 4000, 1000, 380, Sand }, // Hollywood Hills (Mt Lee)
		{ LowBlock, -10, 1.4, 990, 120, 32, Sand }, // Bunker-Hill
		{ LowBlock, 9, .8, 144, 12, 34, GlassDark, Palms }, // Palm row
	};

	// 26  Arizona
	constexpr FElement ARI[] = {
		{ Box, 3, 2.3, 50, 40, 147, GlassDark, Stem }, // Chase Tower
		{ Box, -3, 2.2, 45, 40, 124, GlassBlue }, // U.S. Bank Center
		{ Box, 6, 2.1, 40, 40, 117, GlassDark }, // Alliance Bank Tower
		{ Box, -6, 2.4, 40, 40, 116, GlassBlue }, // 44 Monroe
		{ Box, -10, 2.1, 40, 40, 112, Stone }, // Phoenix City Hall
		{ Box, 0, 2.2, 45, 40, 113, GlassBlue }, // Two Renaissance Square
		{ Box, 9, 3.6, 40, 40, 114, GlassDark }, // BMO Tower
		{ Box, 11, 3.9, 40, 40, 121, GlassBlue }, // U-Haul Tower
		{ Stadium, 19, 1.9, 200, 200, 60, Steel }, // Chase Field
		{ Mountain, 15, 3.85, 1750, 2000, 360, Sand }, // Piestewa Peak
		{ Mountain, 27, 4.0, 1800, 2000, 410, Sand, Camel }, // Camelback Mountain
		{ Ridge, 40, 3.5, 1500, 500, 80, RedSteel }, // Papago Buttes
		{ Ridge, -5, 4.0, 5000, 1500, 250, Sand }, // North Mountain and Shaw Butte
		{ Ridge, -45, 7.0, 8000, 1500, 700, Sand }, // White Tank Mountains
		{ LowBlock, -19, .8, 144, 12, 34, GlassDark, Palms }, // Palm row
	};

	// 27  Denver
	constexpr FElement DEN[] = {
		{ Box, -10, 1.9, 45, 45, 218, Stone }, // Republic Plaza
		{ Stepped, 9, 1.9, 45, 40, 216, Brick }, // 1801 California Street
		{ Cylinder, -6, 1.96, 45, 45, 213, Stone, Cash }, // Wells Fargo Center ("Cash Register")
		{ TowerSpire, 5, 2.6, 35, 35, 195, GlassBlue }, // Four Seasons Hotel Denver
		{ Box, 13, 2.4, 40, 40, 184, GlassBlue }, // 1144 Fifteenth
		{ Stepped, 16, 1.6, 40, 40, 166, GlassBlue }, // 1999 Broadway
		{ Box, -3, 2.1, 40, 40, 159, GlassDark }, // 707 17th Street
		{ Box, 0, 2.3, 45, 40, 149, GlassBlue }, // Hyatt Regency / Colorado Convention Center
		{ Box, 2, 2.5, 30, 30, 147, GlassDark }, // Spire
		{ Dome, -23, 1.9, 50, 40, 55, Stone, Gilt }, // Colorado State Capitol
		{ LowBlock, 23, 2.8, 120, 40, 30, Brick, Clock }, // Union Station
		{ Stadium, 7, 3.9, 250, 250, 55, Concrete }, // Empower Field at Mile High
		{ Mountain, -1, 11.6, 8000, 2500, 2700, White, Snow }, // Mount Blue Sky (Mount Evans)
		{ Ridge, 5, 10.5, 33000, 2000, 1800, Steel, Snow }, // Front Range
		{ Mountain, 33, 11.6, 6800, 2000, 2700, White, Snow }, // Longs Peak
	};

	// 28  San Diego
	constexpr FElement SD[] = {
		{ Pyramid, 4, 2.05, 45, 45, 152, Stone }, // One America Plaza
		{ Stepped, 18, 2.1, 40, 40, 152, Stone }, // Symphony Towers
		{ Stepped, -15, 2.5, 76, 40, 151, GlassBlue, Twins }, // Manchester Grand Hyatt
		{ Box, -23, 2.1, 92, 35, 146, GlassBlue, Twins }, // Pinnacle on the Park I and II
		{ Box, 1, 2.6, 35, 35, 145, GlassBlue }, // Electra
		{ Box, -2, 2.7, 35, 35, 140, GlassBlue }, // Pacific Gate
		{ Box, -10, 2.1, 35, 35, 139, GlassBlue }, // Pinnacle Marina Tower
		{ Stepped, 8, 2.4, 40, 40, 137, GlassGreen, Emerald }, // Emerald Plaza
		{ Slab, -6, 1.63, 250, 40, 55, GlassDark, Carrier }, // USS Midway
		{ LowBlock, -27, 2.0, 250, 60, 30, White }, // San Diego Convention Center
		{ ArchBridge, -33, 2.5, 1100, 20, 61, Concrete }, // Coronado Bridge
		{ LowBlock, -41, 3.6, 3000, 600, 15, Sand }, // Coronado Island
		{ Ridge, -15, 4.0, 6000, 800, 129, Sand }, // Point Loma ridge
		{ Water, -25, 2.4, 3000, 1200, 0, GlassBlue }, // San Diego Bay
	};

	// 29  San Francisco
	constexpr FElement SF[] = {
		{ Cylinder, 11, 1.6, 45, 45, 326, GlassBlue, Rounded }, // Salesforce Tower
		{ Pyramid, 4, 2.3, 53, 53, 260, White, Transamerica }, // Transamerica Pyramid
		{ TowerSpire, 15, 1.5, 35, 35, 247, GlassBlue }, // 181 Fremont
		{ Stepped, -2, 2.1, 50, 50, 237, RedSteel }, // 555 California Street
		{ Box, 7, 2.0, 45, 40, 212, GlassDark }, // 345 California Center
		{ Box, 18, 1.6, 40, 40, 197, GlassBlue }, // Millennium Tower
		{ Box, 22, 1.4, 40, 40, 195, GlassBlue }, // One Rincon Hill
		{ TowerSpire, 25, 2.1, 100, 40, 75, Stone, Clock }, // Ferry Building
		{ Cylinder, -10, 3.2, 12, 12, 64, White, Coit }, // Coit Tower
		{ Mountain, -10, 3.2, 600, 500, 85, Sand }, // Telegraph Hill
		{ Ridge, -12, 3.4, 1800, 600, 100, Sand }, // Nob Hill and Russian Hill
		{ SuspensionBridge, 32, 3.0, 815, 25, 160, GlassDark, WestSpan }, // Bay Bridge (west span)
		{ Mountain, 41, 4.0, 1200, 800, 110, Sand }, // Yerba Buena Island
		{ Ridge, -26, 4.0, 1800, 800, 280, Sand, TwinPeaks }, // Twin Peaks and Mount Sutro
		{ Needle, -29, 4.0, 52, 30, 298, RedSteel, Sutro }, // Sutro Tower
		{ Water, 55, 0.8, 1120, 1500, 0, GlassBlue }, // San Francisco Bay
	};

	const TConstArrayView<FElement> Cities[] = {
		BOS, NYS, TOR, BAL, TAM,
		CHS, CLE, DET, KC, MIN,
		ANA, HOU, DAL, SEA, OAK,
		PHI, NYE, ATL, WAS, MIA,
		CHG, CIN, PIT, STL, MIL,
		LA, ARI, DEN, SD, SF,
	};
	static_assert(UE_ARRAY_COUNT(Cities) == 30);

	using FInk = FLinearColor;
	const FInk Haze(.38f, .53f, .69f), Brass(.85f, .47f, .10f), Verdigris(.11f, .34f, .31f);
	const FInk Palette[] = {
		{.105f,.21f,.32f}, {.085f,.235f,.245f}, {.035f,.061f,.093f}, {.345f,.295f,.246f},
		{.255f,.123f,.088f}, {.198f,.254f,.314f}, {.55f,.56f,.54f}, Verdigris,
		{.24f,.25f,.26f}, {.43f,.315f,.197f}, {.38f,.103f,.06f}
	};

	// One two-sided, unlit section. Give each facet a constant colour, so even the backlit
	// sides of the towers stay legible. All coordinates here are relative to home plate.
	struct FCityMesh
	{
		FMeshDescription Mesh;
		FStaticMeshAttributes Attr{ Mesh };
		FPolygonGroupID Group;
		FCityMesh()
		{
			Attr.Register();
			Group = Mesh.CreatePolygonGroup();
			Attr.GetPolygonGroupMaterialSlotNames()[Group] = TEXT("Skyline");
		}

		FVertexInstanceID Vertex(const FVector& P, FInk C)
		{
			const FVertexID V = Mesh.CreateVertex();
			Attr.GetVertexPositions()[V] = FVector3f(P * 100);
			const FVertexInstanceID I = Mesh.CreateVertexInstance(V);
			// Fast static mesh build encodes these as sRGB bytes. The shader reads the
			// bytes directly, so compensate here for the unlit linear palette.
			const FInk Linear = FInk::FromSRGBColor(C.ToFColor(false));
			Attr.GetVertexInstanceColors()[I] = FVector4f(Linear.R, Linear.G, Linear.B, 1);
			Attr.GetVertexInstanceNormals()[I] = FVector3f(-1, 0, 0);
			Attr.GetVertexInstanceTangents()[I] = FVector3f(0, 1, 0);
			Attr.GetVertexInstanceBinormalSigns()[I] = 1;
			return I;
		}

		void Quad(FVector A, FVector B, FVector C, FVector D, FInk Ink)
		{
			const auto I = Vertex(A, Ink), J = Vertex(C, Ink);
			if (!A.Equals(B) && !B.Equals(C))
			{
				Mesh.CreateTriangle(Group, { I, Vertex(B, Ink), J });
			}
			if (!C.Equals(D) && !D.Equals(A))
			{
				Mesh.CreateTriangle(Group, { I, J, Vertex(D, Ink) });
			}
		}
	};

	// Draw in fractions of a landmark's dimensions. X = -0.5..0.5, Z = foot to crown.
	// Move each layer outside both hill rings and scale its dimensions by the same ratio.
	// Bend wide features around the viewer so their feet follow the horizon.
	constexpr double Shore = .088;
	struct FModel
	{
		FCityMesh& Out;
		FElement E;
		EDetail Style;
		FInk Paint;
		double Range, W, H, D, Base;
		FRandomStream Random;

		FModel(FCityMesh& In, FElement Element, int32 Seed)
		    : Out(In), E(Element), Style(E.Detail), Paint(Palette[E.Finish]), Random(Seed)
		{
			const bool bLand = E.Shape == Mountain || E.Shape == Ridge;
			const bool bWater = E.Shape == Water;
			const double Distance = E.Km * 1000;
			// The foreground crossings and carrier sit in front of the far bank.
			const bool bOnRiver = Style == Gold || Style == Brooklyn || Style == Roebling || Style == Hoan || Style == Carrier;
			Range = bOnRiver ? 2100 : 1450 + Distance;
			const double Scale = Range / Distance;
			const bool bLow = E.Shape == LowBlock || E.Shape == Stadium;
			const double Emphasis = (bLand || bWater) ? 1 : (bLow ? 1.05 : 1.32);
			W = E.Width * Emphasis * Scale;
			H = E.Height * Emphasis * Scale;
			D = E.Depth * Scale;
			Base = Shore;
			if (bLand || bWater)
			{
				W = 2 * Range * FMath::Atan(.5 * E.Width / Distance);
			}
			if (Style == Coit)
			{
				Base += .023;
			}
			if (Style == Sutro)
			{
				Base += .057;
			}
			if (bOnRiver)
			{
				Base -= .013;
			}
			// The far hill crests highest in right field. Let the large open
			// water bands clear it while keeping the smaller inlets low.
			if (bWater && E.Bearing > 40 && E.Depth >= 1000)
			{
				Base += .014;
			}
			if (Style == Iron)
			{
				Paint = FInk(.12f, .075f, .065f);
			}
			if (Style == Gold || Style == Hoan)
			{
				Paint = Brass;
			}
			const float Mist = FMath::Clamp(float(.054 * E.Km + (bLand ? .17 : 0)), .04f, .58f);
			Paint = FMath::Lerp(Paint, Haze, Mist);
		}

		FVector P(double X, double Z, double Y = 0) const
		{
			const double A = FMath::DegreesToRadians(E.Bearing) + X * W / Range;
			const double R = Range + Y * D;
			return FVector(R * FMath::Cos(A), R * FMath::Sin(A), Base * R + H * Z);
		}

		// Cables, trusses and masts. Thickness is a fraction of height with a minimum
		// angular stroke to keep the thinnest stays visible from across the field.
		void Line(double X, double Z, double U, double V, double Thick, FInk C, double Y = -.1)
		{
			const FVector2D N =
			    FVector2D((V - Z) * H, (X - U) * W).GetSafeNormal() * (.5 * FMath::Max(Thick * H, Range * .00135));
			const double A = N.X / W, B = N.Y / H;
			Out.Quad(P(X - A, Z - B, Y), P(X + A, Z + B, Y), P(U + A, V + B, Y), P(U - A, V - B, Y), C);
		}

		// A rectangular or polygonal storey with independently sized bottom and top.
		void Tier(double X, double Bottom, double Top, double Foot, double Roof, FInk C, int32 Sides = 4, double Y = 0)
		{
			auto Corner = [&](int32 I, double Z, double Size) {
				const double A = 2 * PI * I / Sides + (Sides == 4 ? .39 : 0);
				const double R = (Sides == 4 ? .54 : .5) * Size;
				return P(X + R * FMath::Cos(A), Z, Y + R * FMath::Sin(A));
			};
			for (int32 I = 0; I < Sides; ++I)
			{
				const float Shade = 1.f - .27f * FMath::Cos(float(2 * PI * (I + .5) / Sides + .4));
				const FVector A = Corner(I, Top, Roof), B = Corner(I + 1, Top, Roof);
				Out.Quad(Corner(I, Bottom, Foot), Corner(I + 1, Bottom, Foot), B, A, C * Shade);
				if (Roof > 0 && I > 0 && I < Sides - 1)
				{
					const FVector Start = Corner(0, Top, Roof);
					Out.Quad(Start, A, B, B, C * 1.18f);
				}
			}
		}

		void Block(double X, double Bottom, double Top, double Size, FInk C, double Y = 0)
		{
			Tier(X, Bottom, Top, Size, Size, C, 4, Y);
		}

		void Terrain();
		void Shoreline();
		void Bridge();
		void Landmark();
		void Industrial();
		void Tower();
		void Build();
	};

	void FModel::Shoreline()
	{
		// Shallow bands of colour slope toward the far bank. Keep narrow rivers thin.
		const FInk Blue = E.Finish == Sand ? FInk(.28f, .26f, .21f) : FInk(.105f, .295f, .39f);
		H = Range * FMath::Clamp(E.Depth * .00005, .012, .033);
		D = FMath::Max(50., D * .15);
		for (int32 I = 0; I < 48; ++I)
		{
			const double A = I / 48. - .5, B = (I + 1) / 48. - .5;
			const double Left = FMath::Min(1., (.5 - FMath::Abs(A)) * 15);
			const double Right = FMath::Min(1., (.5 - FMath::Abs(B)) * 15);
			Out.Quad(P(A, -Left, -Left), P(B, -Right, -Right), P(B, 0), P(A, 0), Blue);
			if (Left == 1 && Right == 1)
			{
				const double T = Random.FRandRange(.12f, .92f);
				const double End = A + Random.FRandRange(.003f, .019f);
				Out.Quad(P(A, -T, -T - .03), P(End, -T, -T - .03), P(End, -T + .045, -T - .03), P(A, -T + .045, -T - .03),
				         Blue * 1.45f);
			}
		}
	}

	void FModel::Terrain()
	{
		const bool bPeak = E.Shape == Mountain;
		const int32 N = bPeak ? 24 : 54;
		if (E.Finish == Sand && E.Height <= 350 && Style != Camel && W / Range < 1.0)
		{
			Paint = FInk(.144f, .234f, .216f);
		}
		if (Style == Snow)
		{
			Paint = bPeak ? FInk(.29f, .40f, .52f) : FInk(.205f, .31f, .42f);
		}
		auto Profile = [&](double X) {
			const double U = FMath::Abs(2 * X);
			if (Style == TwinPeaks)
			{
				return .95 - 1.45 * FMath::Abs(U - .32);
			}
			if (Style == Camel)
			{
				return FMath::Max(1 - 1.6 * FMath::Abs(X * 2 + .24), .74 - 3 * FMath::Abs(X * 2 - .57));
			}
			if (bPeak)
			{
				return 1 - U;
			}
			return FMath::Min(1., (1 - U) * 5) * (.77 + .105 * FMath::Sin(32 * X) + .085 * FMath::Cos(17 * X));
		};
		double Last = 0, LastRock = 0;
		FVector PreviousFoot = P(-.5, -.12);
		for (int32 I = 1; I <= N; ++I)
		{
			const double A = double(I - 1) / N - .5, B = double(I) / N - .5;
			const double Top = FMath::Max(0., Profile(B) + Random.FRandRange(-.06f, .06f));
			const double Ice = FMath::Min(Top, double(Random.FRandRange(.49f, .73f)));
			// Each fold fans from an irregular point on the lower slope. Join
			// rock and snow at shared vertices so no second surface can flicker.
			const double Rock = Style == Snow ? Ice : Top;
			const FVector L = P(A, LastRock), R = P(B, Rock);
			const double Drift = Random.FRandRange(-.44f, .44f) / N;
			const FVector Foot = P(B + Drift, -.12);
			const float Shade = Top > Last ? 1.06f : .88f;
			const FVector Fold = P(A + (.52 + Random.FRandRange(-.35f, .35f)) / N, .32 * (Rock + LastRock));
			Out.Quad(L, R, Fold, Fold, Paint * Shade);
			Out.Quad(L, Fold, PreviousFoot, PreviousFoot, Paint * Random.FRandRange(.91f, 1.12f));
			Out.Quad(Fold, R, Foot, Foot, Paint * Random.FRandRange(.80f, 1.01f));
			Out.Quad(PreviousFoot, Foot, Fold, Fold, Paint * .90f);
			PreviousFoot = Foot;
			if (Style == Snow && (Ice < Top || LastRock < Last))
			{
				Out.Quad(P(A, Last), P(B, Top), R, L, Haze * (Top > Last ? 1.82f : 1.35f));
			}
			Last = Top;
			LastRock = Rock;
		}
	}

	void FModel::Bridge()
	{
		const FInk Cable = Paint * .84f;
		const double Road = Style == Hoan ? .26 : (E.Shape == ArchBridge ? .68 : .28);
		Line(-.5, Road, .5, Road, .08, Paint);
		if (Style == WestSpan || Style == Truss)
		{
			Line(-.5, Road - .10, .5, Road - .10, .052, Cable);
		}
		if (E.Shape == ArchBridge)
		{
			const int32 Count = Style == Viaduct ? 21 : Style == Hoan ? 1 : 3;
			for (int32 K = 0; K < Count; ++K)
			{
				const double X = -.5 + double(K) / Count;
				Line(X, 0, X, Road, .19, Cable);
				auto Rise = [&](double T) {
					const double Curve = 4 * T * (1 - T);
					if (Style == Hoan)
					{
						return Road + Curve * .74;
					}
					return Style == Truss ? .58 + Curve * .42 : .09 + Curve * .56;
				};
				for (int32 I = 0; I < 12; ++I)
				{
					const double A = I / 12., B = (I + 1) / 12.;
					Line(X + A / Count, Rise(A), X + B / Count, Rise(B), .115, Paint);
					if (I % 2 == 0)
					{
						Line(X + A / Count, Road, X + B / Count, Rise(B), .07, Cable);
					}
				}
			}
			return;
		}
		if (Style == Hunt)
		{
			for (int32 I = -12; I < 12; ++I)
			{
				const double A = PI * I / 24, B = PI * (I + 1) / 24;
				Line(.205 * FMath::Sin(A), FMath::Cos(A), .205 * FMath::Sin(B), FMath::Cos(B), .038, Paint);
				Line(.205 * FMath::Sin(A), FMath::Cos(A), I * .039, Road, .007, Cable);
			}
			return;
		}
		const int32 Towers = Style == EastSpan ? 1 : 2;
		for (int32 K = 0; K < Towers; ++K)
		{
			const double X = Towers == 1 ? 0 : K * .52 - .26;
			if (Style == Brooklyn || Style == Roebling)
			{
				// Masonry piers with open pointed arches through the towers.
				for (int32 I = -1; I <= 1; ++I)
				{
					Line(X + .04 * I, 0, X + .04 * I, .96, .077, Paint);
					if (I != 0)
					{
						Line(X + .04 * I, .68, X + .02 * I, .85, .062, Paint);
						Line(X, .68, X + .02 * I, .85, .062, Paint);
					}
				}
				Line(X - .052, .92, X + .052, .92, .16, Paint);
			}
			else
			{
				Line(X, Style == Zakim ? .53 : 0, X, 1, .068, Paint);
				if (Style == Zakim)
				{
					for (int32 S : { -1, 1 })
					{
						Line(X, .6, X + S * .043, 0, .052, Paint);
					}
				}
				Line(X - .021, .91, X + .021, .91, .06, Paint);
			}
			if (E.Shape == CableStayedBridge || Style == Brooklyn)
			{
				for (int32 I = -7; I <= 7; ++I)
				{
					Line(X, .87 - .022 * FMath::Abs(I), X + .033 * I, Road, .009, Cable);
				}
			}
		}
		if (E.Shape != SuspensionBridge)
		{
			return;
		}
		auto CableZ = [Towers](double X) {
			const double U = FMath::Abs(X);
			return Towers == 1 ? .951 - 1.3 * U : U < .26 ? .40 + 8.1 * U * U : .95 - (U - .26) * 2.61;
		};
		for (int32 I = -24; I < 24; ++I)
		{
			const double A = I / 48., B = (I + 1) / 48.;
			Line(A, CableZ(A), B, CableZ(B), .029, Paint);
			if (I % 2 == 0)
			{
				Line(A, Road, A, CableZ(A), .009, Cable);
			}
		}
	}

	void FModel::Industrial()
	{
		if (Style == Palms)
		{
			// A handful of leaning trunks and pointed fronds along the near shore.
			for (int32 I = -2; I <= 2; ++I)
			{
				const double X = I * .22 + Random.FRandRange(-.05f, .05f);
				const double Z = Random.FRandRange(.62f, .91f);
				Line(X + .015, 0, X, Z, .042, Paint);
				for (int32 J = -3; J <= 3; ++J)
				{
					const double A = J * .66;
					const double U = X + .056 * FMath::Sin(A);
					const double V = Z + .22 * FMath::Cos(A);
					const FVector Tip = P(U, V - .12);
					Out.Quad(P(X, Z), P(.58 * U + .42 * X, Z + .095), Tip, Tip, Paint);
				}
			}
		}
		else if (Style == BigA)
		{
			for (int32 S : { -1, 1 })
			{
				Line(.45 * S, 0, 0, 1, .12, Palette[RedSteel]);
			}
			Line(-.28, .39, .28, .39, .1, Palette[RedSteel]);
			Line(-.26, .83, .26, .83, .045, Brass);
		}
		else if (Style == Bartle || Style == Silos)
		{
			const int32 Count = Style == Bartle ? 4 : 7;
			Block(0, 0, .27, 1, Paint);
			for (int32 I = 0; I < Count; ++I)
			{
				const double X = (I + .5) / Count - .5;
				if (Style == Bartle)
				{
					Line(X, .18, X, .9, .068, Paint);
					Tier(X, .86, 1, .11, .025 * (I + 1), Paint * .67f, 6);
					for (int32 S : { -1, 1 })
					{
						Line(X, .77, X + S * .11, .26, .014, Paint);
					}
				}
				else
				{
					Tier(X, 0, .97, .144, .144, Paint, 8);
				}
			}
		}
		else if (E.Shape == Stack)
		{
			Tier(0, 0, 1, 1, .65, Paint, 8);
			Tier(0, .78, .87, .78, .75, Palette[White], 8);
		}
		else if (E.Shape == Crane)
		{
			for (int32 I = -1; I <= 1; ++I)
			{
				const double X = I * .33;
				for (int32 S : { -1, 1 })
				{
					Line(X + S * .08, 0, X + S * .045, .56, .048, Paint);
					Line(X + S * .14, .64, X, .97, .016, Paint);
				}
				Line(X, .45, X, .99, .05, Paint);
				Line(X - .20, .69, X + .14, .56, .052, Paint);
			}
		}
		else if (E.Shape == Stadium)
		{
			Tier(0, 0, .86, .74, 1, Paint, 16);
			Tier(0, .86, 1, 1, .92, Paint * 1.4f, 16);
			Tier(0, .99, 1.02, .75, .75, Paint * .52f, 16);
		}
		else
		{
			const int32 Count = FMath::Clamp(FMath::RoundToInt(E.Width / 35), 4, 34);
			for (int32 I = 0; I < Count; ++I)
			{
				const double X = (I + .5) / Count - .5;
				const double Roof = Random.FRandRange(.38f, 1.f);
				const FInk Shade = Paint * Random.FRandRange(.76f, 1.22f);
				Block(X, -.1, Roof, 1.11 / Count, Shade);
				if (I % 3 == 0)
				{
					Block(X, Roof, Roof + .12, .38 / Count, Shade * .8f);
				}
			}
		}
	}

	void FModel::Landmark()
	{
		if (Style == Wings)
		{
			for (int32 S : { -1, 1 })
			{
				for (int32 I = 0; I < 8; ++I)
				{
					Line(.014 * I * S, 0, .06 * I * S, .35 + .093 * I, .04, Paint);
				}
			}
		}
		else if (E.Shape == Arch)
		{
			// The Gateway Arch is a weighted catenary, nearly vertical at the feet.
			auto Z = [](double X) { return 1 - (FMath::Cosh(6 * X) - 1) / (FMath::Cosh(3.) - 1); };
			for (int32 I = -24; I < 24; ++I)
			{
				const double A = I / 48., B = (I + 1) / 48.;
				const double Thickness = .037 + .08 * FMath::Abs(A);
				Line(A, Z(A), B, Z(B), Thickness, Paint * .84f);
				Line(A - .008, Z(A), B - .008, Z(B), Thickness * .52, Palette[White], -.35);
			}
		}
		else if (Style == Wheel)
		{
			for (int32 I = 0; I < 24; ++I)
			{
				const double A = 2 * PI * I / 24, B = 2 * PI * (I + 1) / 24;
				const double X = .49 * FMath::Cos(A), Z = .51 + .47 * FMath::Sin(A);
				Line(X, Z, .49 * FMath::Cos(B), .51 + .47 * FMath::Sin(B), .039, Paint);
				if (I % 3 == 0)
				{
					Line(0, .51, X, Z, .012, Paint * .77f);
				}
			}
			for (int32 S : { -1, 1 })
			{
				Line(.21 * S, 0, 0, .51, .05, Paint);
			}
		}
		else if (E.Shape == Dome)
		{
			// Give the pale Capitol enough contrast against summer clouds.
			if (Style == Capitol)
			{
				Paint = FInk(.285f, .296f, .307f);
			}
			const FInk Roof = Style == Gilt ? Brass : Style == Patina ? Verdigris : Paint;
			const bool bDrum = Style == Capitol || Style == Gilt || Style == Patina;
			const double R = bDrum ? .51 : 1, Start = bDrum ? .47 : .26;
			Block(0, 0, Start * .74, 1, Paint * .89f);
			Tier(0, Start * .74, Start, R, R, Paint, 12);
			for (int32 I = 0; I < 5; ++I)
			{
				const double A = PI * I / 10, B = PI * (I + 1) / 10, Rise = bDrum ? .36 : .74;
				Tier(0, Start + Rise * FMath::Sin(A), Start + Rise * FMath::Sin(B), R * FMath::Cos(A), R * FMath::Cos(B), Roof,
				     12);
			}
			if (bDrum)
			{
				Tier(0, .81, 1, .084, .035, Roof, 6);
			}
			if (Style == Capitol)
			{
				Tier(0, .44, .49, .59, .59, Paint * .67f, 12);
				for (int32 I = -3; I <= 3; ++I)
				{
					Line(.063 * I, .48, .014 * I, .82, .016, Palette[White], -.3);
				}
			}
		}
		else if (Style == Sutro)
		{
			for (int32 I = -1; I <= 1; ++I)
			{
				Line(I * .58, 0, I * .21, .54, .026, Paint);
				Line(I * .21, .54, I * .6, 1, .019, Paint);
			}
			for (double Z : { .34, .65, .81 })
			{
				Line(-.69, Z, .69, Z, .034, Palette[White]);
			}
		}
		else if (Style == Liberty)
		{
			Tier(0, 0, .44, 1, .65, Palette[Stone]);
			Block(0, .42, .48, .81, Palette[Stone]);
			Tier(0, .48, .78, .62, .39, Paint);
			Tier(0, .78, .88, .25, .32, Paint, 6);
			Line(-.12, .73, -.38, .96, .064, Paint);
			Line(.2, .73, .30, .62, .057, Paint);
			for (int32 I = -2; I <= 2; ++I)
			{
				Line(0, .84, I * .15, .924 - .016 * FMath::Abs(I), .018, Paint);
			}
			Tier(-.38, .94, 1.02, .18, .035, Brass, 6);
		}
		else if (Style == Fountain)
		{
			Tier(0, 0, .92, .08, .21, Paint, 6);
			Tier(0, .92, 1, .24, .01, Paint, 6);
			for (int32 S : { -1, 1 })
			{
				Line(0, .91, S * .26, .77, .022, Paint);
				Line(S * .26, .77, S * .36, .54, .013, Paint);
			}
		}
		else if (Style == Globe)
		{
			Tier(0, 0, .82, .26, .26, Paint, 8);
			Line(-.47, .88, .47, .88, .012, Palette[White], -.58);
			for (int32 S : { -1, 1 })
			{
				Line(-.32, .88 - S * .081, .32, .88 + S * .081, .012, Palette[White], -.59);
			}
			for (int32 I = -3; I < 3; ++I)
			{
				const double A = PI * I / 6, B = PI * (I + 1) / 6;
				Tier(0, .88 + .12 * FMath::Sin(A), .88 + .12 * FMath::Sin(B), FMath::Cos(A), FMath::Cos(B), Paint, 10);
			}
		}
		else if (Style == Saucer)
		{
			for (int32 S : { -1, 0, 1 })
			{
				Line(S * .32, 0, S * .096, .48, .031, Paint);
				Line(S * .096, .48, S * .31, .70, .031, Paint);
			}
			Tier(0, .69, .75, .48, 1, Paint, 12);
			Tier(0, .75, .80, .82, .91, Palette[GlassDark], 12);
			Tier(0, .80, .84, 1.08, .22, Paint, 12);
			Line(0, .84, 0, 1, .018, Paint);
		}
		else // CN Tower
		{
			Tier(0, 0, .60, .75, .29, Paint, 6);
			Tier(0, .60, .64, .32, 1, Paint, 10);
			Tier(0, .64, .68, 1, .89, Palette[GlassDark], 10);
			Tier(0, .68, .70, .94, .23, Paint, 10);
			Tier(0, .70, .83, .23, .15, Paint, 6);
			Tier(0, .79, .82, .36, .33, Paint, 8);
			Line(0, .82, 0, 1, .009, Paint);
		}
	}

	void FModel::Tower()
	{
		const FInk Light = Paint * 1.3f, Dark = Paint * .70f;
		const FInk Cap = Style == Patina ? Verdigris : Style == Gilt ? Brass : Light;
		switch (Style)
		{
		case Willis:
			for (int32 I = 0; I < 3; ++I)
			{
				const double X = (I - 1) * .33;
				Block(X, 0, I == 0 ? .69 : .89, .35, Paint);
				Block(X, 0, I == 2 ? .46 : .62, .35, Light, -.32);
				if (I)
				{
					Line(X, .89, X, 1.02, .009, Palette[White]);
				}
			}
			break;
		case Hancock:
		case Braced: {
			const double Taper = Style == Hancock ? .49 : 0;
			Tier(0, 0, 1, 1, 1 - Taper, Paint);
			for (int32 S : { -1, 1 })
			{
				if (Taper)
				{
					Line(.16 * S, 1, .16 * S, 1.19, .009, Palette[White]);
				}
				for (int32 I = 0; I < 5; ++I)
				{
					Line(.43 * S * (1 - Taper * I / 5), I * .2, -.43 * S * (1 - Taper * (I + 1) / 5), (I + 1) * .2, .011,
					     Light * 1.4f, -.55);
				}
			}
			break;
		}
		case Empire:
			Block(0, 0, .27, 1.18, Paint);
			Block(0, .27, .67, .84, Paint);
			Block(0, .67, .77, .68, Paint);
			Block(0, .77, .83, .46, Light);
			Tier(0, .83, .91, .28, .12, Light, 8);
			Line(0, .91, 0, 1.09, .013, Light);
			break;
		case Chrysler:
			Block(0, 0, .62, 1, Paint);
			for (int32 I = 0; I < 5; ++I)
			{
				Tier(0, .62 + I * .055, .675 + I * .055, 1.04 - I * .18, .75 - I * .18, Palette[White], 8);
			}
			Line(0, .88, 0, 1, .012, Light);
			break;
		case Trade:
			Block(0, 0, .12, 1, Dark);
			Tier(0, .12, .81, 1, .59, Paint);
			Out.Quad(P(-.49, .12, -.23), P(.1, .81, -.32), P(.29, .81, -.31), P(.29, .81, -.31), Light);
			Line(0, .81, 0, 1, .013, Light);
			break;
		case Transamerica:
			Tier(0, 0, 1, 1, 0, Paint);
			for (int32 S : { -1, 1 })
			{
				Block(S * .24, .46, .69, .123, Dark);
			}
			break;
		case Obelisk:
			Tier(0, 0, .90, 1, .65, Paint * .53f);
			Line(-.36, .01, -.24, .90, .021, Light, -.54);
			Tier(0, .9, 1, .65, 0, Light);
			break;
		case Clock:
		case Cupola:
		case Beacon: {
			const double Size = FMath::Min(1., H * .32 / W);
			Block(0, 0, .27, 1, Paint);
			Block(0, .27, .74, Size * .74, Paint);
			Block(0, .67, .79, Size * .86, Dark);
			Tier(0, .79, .94, Size * .79, Size * .21, Style == Clock ? Verdigris : Cap, 8);
			Line(0, .91, 0, 1, .028, Style == Beacon ? Palette[RedSteel] : Paint);
			if (Style == Clock)
			{
				Line(0, .675, 0, .765, .105, Palette[White], -.58);
				Line(0, .711, 0, .75, .012, Dark, -.62);
			}
			break;
		}
		case Satellites:
		case Emerald:
		case Corncobs:
		case Twins: {
			const int32 Count = Style == Emerald || Style == Satellites ? 4 : 2;
			for (int32 I = 0; I < Count; ++I)
			{
				double X = (I + .5) / Count - .5;
				if (Style == Satellites)
				{
					// Leave a gap for the taller central cylinder.
					X += X < 0 ? -.19 : .19;
					Tier(X, 0, 1, .235, .235, I % 2 ? Light : Paint, 10);
					Tier(X, .95, 1, .24, .24, Light * 1.4f, 10);
					continue;
				}
				const double Top = Style == Emerald ? 1 - I * .08 : 1 - I * .025;
				Tier(X, 0, Top, .94 / Count, .94 / Count, Paint, Style == Twins ? 4 : Style == Emerald ? 6 : 10, I % 2 * .21);
			}
			break;
		}
		case Pinnacles:
		case TwinSpire:
		case Minarets:
			Block(0, 0, Style == Minarets ? .37 : .8, 1, Paint);
			for (int32 I = -2; I <= 2; ++I)
			{
				if (Style == TwinSpire && FMath::Abs(I) != 2)
				{
					continue;
				}
				const double Z = I % 2 == 0 ? 1 : .89;
				Block(I * .214, .31, Z - .15, .14, Light);
				Tier(I * .214, Z - .15, Z, .18, 0, Light, 6);
			}
			break;
		case Keyhole:
			Block(0, 0, .72, 1, Paint);
			for (int32 S : { -1, 1 })
			{
				Block(.34 * S, .72, .91, .32, Paint);
			}
			Tier(0, .91, 1, 1, .54, Light);
			break;
		case Wedge:
		case Sail:
			Block(0, 0, .73, 1, Paint);
			Out.Quad(P(-.5, .72), P(.5, .72), P(.5, .95), P(-.5, .75), Light);
			if (Style == Sail)
			{
				Line(.39, .77, .39, 1.03, .012, Light);
			}
			break;
		case Cash:
			Block(0, 0, .74, 1, Paint);
			for (int32 I = 0; I < 10; ++I)
			{
				const double A = I * PI / 20, B = (I + 1) * PI / 20;
				const double X = FMath::Sin(A) - .5, U = FMath::Sin(B) - .5;
				Out.Quad(P(X, .73), P(U, .73), P(U, .74 + .26 * FMath::Cos(B)), P(X, .74 + .26 * FMath::Cos(A)), Paint);
				Line(X, .74 + .26 * FMath::Cos(A), U, .74 + .26 * FMath::Cos(B), .028, Light, -.51);
			}
			break;
		case Dutch:
			// Houston's staggered group of steep gables.
			for (int32 I = -1; I <= 1; ++I)
			{
				const double X = I * .32, Z = I == 0 ? .86 : .71;
				Block(X, 0, Z, .35, Paint);
				Tier(X, Z, Z + .14, .35, 0, Light);
			}
			break;
		case Terraces:
			Block(0, 0, .71, 1, Dark);
			for (int32 I = 0; I < 4; ++I)
			{
				Block(0, .71 + .05 * I, .76 + .05 * I, .94 - .15 * I, Paint);
			}
			Tier(0, .91, 1, .48, 0, Light);
			break;
		case Library:
			Block(0, 0, .51, 1, Paint);
			Block(0, .51, .72, .88, Paint);
			Tier(0, .72, .86, .84, .84, Paint, 10);
			Tier(0, .86, .96, .7, .7, Light, 10);
			Tier(0, .96, 1, .76, .76, Dark, 10);
			break;
		case Rounded:
		case Halo:
			Tier(0, 0, .75, 1, .94, Paint, 12);
			Tier(0, .75, .92, .94, .8, Paint, 12);
			Tier(0, .92, 1, Style == Halo ? 1.09 : .8, Style == Halo ? 1.09 : .57, Light, 12);
			break;
		case Facets:
			for (int32 I = 0; I < 3; ++I)
			{
				Tier(0, I / 3., (I + 1) / 3., .77, 1, Paint, 6);
			}
			break;
		case Coit:
			Tier(0, 0, .86, 1, .76, Paint, 8);
			Tier(0, .86, 1, 1, 1, Light, 8);
			break;
		case Pedestal:
			Tier(0, 0, .24, .24, 1, Light);
			Block(0, .24, 1, 1, Paint);
			break;
		case Carrier:
			Tier(0, 0, .38, .72, 1, Paint);
			Line(-.51, .39, .51, .39, .08, Palette[Steel]);
			Block(.12, .38, .72, .17, Paint);
			Line(.12, .72, .12, 1, .038, Paint);
			break;
		case Tiara:
			Block(0, 0, .78, 1, Paint);
			for (int32 I = -5; I <= 5; ++I)
			{
				Line(I * .08, .78, I * .1, 1 - .04 * FMath::Abs(I), .019, Palette[White]);
			}
			break;
		case Stem:
		case Offset:
			Block(0, 0, .87, 1, Paint);
			Block(Style == Offset ? -.35 : .12, 0, 1, .27, Light, -.37);
			break;
		case Setbacks:
			Block(0, 0, .56, 1, Paint);
			Block(.1, .56, .75, .8, Paint);
			Block(.17, .75, E.Shape == TowerSpire ? .84 : 1, .63, Paint);
			if (E.Shape == TowerSpire)
			{
				Line(.17, .84, .17, 1, .012, Light);
			}
			break;
		default:
			if (E.Shape == Pyramid || Style == Gables || Style == Gilt || Style == Patina)
			{
				Block(0, 0, .79, 1, Paint);
				Tier(0, .79, 1, .95, 0, Cap);
			}
			else if (E.Shape == TowerSpire)
			{
				Block(0, 0, .79, 1, Paint);
				Tier(0, .79, .86, .79, Style == Mast ? .75 : .27, Dark);
				Line(0, .86, 0, 1, .017, Light);
			}
			else if (E.Shape == Stepped)
			{
				Block(0, 0, .67, 1, Paint);
				for (int32 I = 0; I < 3; ++I)
				{
					Block(0, .67 + .11 * I, .78 + .11 * I, .82 - .18 * I, Paint);
				}
			}
			else
			{
				Tier(0, 0, 1, 1, 1, Paint, Style == Pentagon ? 5 : E.Shape == Cylinder ? 10 : 4);
			}
		}
	}

	void FModel::Build()
	{
		switch (E.Shape)
		{
		case Water:
			Shoreline();
			break;
		case Ridge:
		case Mountain:
			Terrain();
			break;
		case SuspensionBridge:
		case ArchBridge:
		case CableStayedBridge:
			Bridge();
			break;
		case Arch:
		case Dome:
		case Needle:
			Landmark();
			break;
		case Stack:
		case Crane:
		case Stadium:
		case LowBlock:
			if (Style == Clock)
			{
				Tower();
			}
			else
			{
				Industrial();
			}
			break;
		default:
			if (Style == Wheel)
			{
				Landmark();
			}
			else
			{
				Tower();
			}
		}
	}

	void DrawCity(FCityMesh& City, int32 Id)
	{
		FRandomStream Seed(812 + Id);
		// A low, irregular far bank ties the silhouettes together where the existing
		// wooded hills dip. Secondary rooftops cluster only around occupied blocks.
		FModel Bank(City, { Ridge, 0, 6, 1, 1, 1, GlassGreen }, Id);
		Bank.W = Bank.Range * PI;
		Bank.H = Bank.Range;
		double Last = -.06;
		for (int32 I = 0; I < 180; ++I)
		{
			const double A = I / 180. - .5, B = (I + 1) / 180. - .5;
			const double Z = Seed.FRandRange(-.002f, .002f) - FMath::Max(0., FMath::Abs(B) - .32) * .54;
			City.Quad(Bank.P(A, -.1), Bank.P(B, -.1), Bank.P(B, Z), Bank.P(A, Last), FInk(.10f, .19f, .214f));
			Last = Z;
		}
		for (const FElement& E : Cities[Id])
		{
			const bool bHighRise = E.Shape == Box || E.Shape == Slab || E.Shape == TowerSpire || E.Shape == Stepped ||
			                       E.Shape == Cylinder || E.Shape == Pyramid;
			if (bHighRise && E.Height > 95 && E.Detail != Obelisk)
			{
				// Low street fronts in silhouette and a more distant second row.
				const FElement Street{
					LowBlock, E.Bearing, .98, 105, 35, FMath::Min(33., E.Height * .16), E.Finish == GlassBlue ? Steel : Stone
				};
				FModel(City, Street, Seed.RandRange(1, 65535)).Build();
				for (int32 I = 0; I < 7; ++I)
				{
					const double Az = E.Bearing + Seed.FRandRange(-4.5f, 4.5f);
					const double Height = FMath::Min(210., E.Height * .78) * Seed.FRandRange(.5f, 1.f);
					constexpr EFinish Tints[] = { GlassDark, Steel, Concrete };
					const double Km = Seed.FRandRange(3.4f, 4.35f);
					const double Width = Seed.FRandRange(42.f, 95.f);
					const FElement Fill{ Box, Az, Km, Width, 40, Height, Tints[I % 3] };
					FModel(City, Fill, I).Build();
				}
			}
			FModel(City, E, Seed.RandRange(1, 65535)).Build();
		}
	}
} // namespace

int32 PreviewClub()
{
	FString Value;
	int32 Id = INDEX_NONE;
	if (!FParse::Value(FCommandLine::Get(), TEXT("-BbSkylineClub="), Value) || !LexTryParseString(Id, *Value) ||
	    FString::FromInt(Id) != Value || Id < 0 || Id >= UE_ARRAY_COUNT(Cities))
	{
		return INDEX_NONE;
	}
	return Id;
}

void Build(UWorld* World, AActor* Owner, int32 ClubId, const FBbSkylineFrame& Frame)
{
	if (!World || !Owner || ClubId < 0 || ClubId >= UE_ARRAY_COUNT(Cities))
	{
		return;
	}
#if WITH_EDITOR
	const FVector Forward = Frame.ToCenter.GetSafeNormal2D();
	if (Forward.IsZero())
	{
		return;
	}
	FCityMesh City;
	DrawCity(City, ClubId);

	UMaterial* Material = NewObject<UMaterial>(GetTransientPackage(), NAME_None, RF_Transient);
	Material->SetShadingModel(MSM_Unlit);
	Material->TwoSided = true;
	auto* Colors = NewObject<UMaterialExpressionVertexColor>(Material);
	Material->GetExpressionCollection().AddExpression(Colors);
	Material->GetEditorOnlyData()->EmissiveColor.Connect(0, Colors);
	Material->PostEditChange();

	auto* Mesh = NewObject<UStaticMesh>(Owner, NAME_None, RF_Transient);
	Mesh->GetStaticMaterials().Add(FStaticMaterial(Material, TEXT("Skyline")));
	UStaticMesh::FBuildMeshDescriptionsParams Params;
	Params.bFastBuild = true;
	Params.bMarkPackageDirty = false;
	Params.bCommitMeshDescription = false;
	Params.bBuildSimpleCollision = false;
	Mesh->BuildFromMeshDescriptions({ &City.Mesh }, Params);

	auto* Part = NewObject<UStaticMeshComponent>(Owner);
	Part->SetupAttachment(Owner->GetRootComponent());
	Part->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Part->SetCastShadow(false);
	Part->SetStaticMesh(Mesh);
	Part->RegisterComponentWithWorld(World);
	Part->SetWorldLocationAndRotation(Frame.Home, Forward.Rotation());
	UE_LOG(LogBbSkyline, Display, TEXT("BB_SKYLINE club=%d triangles=%d"), ClubId, City.Mesh.Triangles().Num());
#endif
}
} // namespace BbSkyline
