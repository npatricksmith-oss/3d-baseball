#pragma once

#include "bb_ffi.h"

// Heights in metres. The screen and the bullpen behind a fence section
// follow that section, including when a saved play supplies the walls.
namespace BbFence
{
	inline constexpr double WallThick = 0.3;
	inline constexpr double PenDeep = 7.0;

	inline double PoleScreenBottom(const BbWallPiece& Fence)
	{
		return Fence.top_m + 0.6;
	}

	inline double PenWallTop(const BbWallPiece& Fence)
	{
		return Fence.top_m;
	}

	inline double PenLanding(const BbWallPiece& Fence, double Out, double LandZ)
	{
		return Out < PenDeep ? 0.0 : Out < PenDeep + WallThick ? PenWallTop(Fence) : LandZ;
	}
}
