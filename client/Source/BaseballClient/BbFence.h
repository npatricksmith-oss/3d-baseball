#pragma once

#include "bb_ffi.h"
#include <cmath>

// Heights in metres. The screen and the bullpen behind a fence section
// follow that section, including when a saved play supplies the walls.
namespace BbFence
{
	inline constexpr double WallThick = 0.3;
	inline constexpr double PenDeep = 7.0;
	inline constexpr double EyeHigh = 11.0, EyeBack = 1.5;
	inline constexpr double PoleHigh = 12.0, ScreenTop = PoleHigh - 0.1, ScreenGap = 0.6;
	inline constexpr double CapHeight = 0.12;

	// A fence must accommodate the cap and leave room for a screen at either pole.
	// Only a dugout opening has zero height.
	inline bool ValidWall(double Top, double Kind)
	{
		if (Kind == 4) return Top == 0.0;
		if (Kind == 0) return Top > CapHeight && Top + ScreenGap < ScreenTop;
		return (Kind == 1 || Kind == 2 || Kind == 3) && Top > 0.0 && Top <= PoleHigh;
	}

	// Match Field::fence_height_at. Old recordings only supply a top per piece.
	inline double FenceTop(const BbPark& Park, const BbWallPiece& Piece, double X, double Y)
	{
		const auto& H = Park.info.fence_heights_m;
		if (H[1] == 0.f) return Piece.top_m;
		constexpr double PoleAngle = 0.7853981633974483; // 45 degrees
		const double S = std::atan2(X, Y) / PoleAngle;
		if (S <= -1.0) return H[0];
		if (S >= 1.0) return H[2];
		return H[1] + (double(H[S < 0.0 ? 0 : 2]) - H[1]) * S * S;
	}

	struct Vertex { double X, Y, Top; };

	// Join samples along the chord. Eight sloping spans keep interpolation
	// error below 0.1 mm even at the steepest end of Boston's left wall.
	template<class Draw>
	void FenceSpans(const BbPark& Park, const BbWallPiece& A, const BbWallPiece& B, Draw Emit)
	{
		const auto At = [&](double T)
		{
			const double X = (1.0 - T) * A.from[0] + T * B.from[0];
			const double Y = (1.0 - T) * A.from[1] + T * B.from[1];
			// Keep even a ball exactly grazing the physics threshold above
			// the straight line between samples on a convex part of the curve.
			return Vertex{X, Y, FenceTop(Park, A, X, Y) - 0.0001};
		};
		Vertex From = At(0.0);
		for (int I = 1; I <= 8; ++I)
		{
			const Vertex To = At(I / 8.0);
			Emit(From, To);
			From = To;
		}
	}

	template<class Draw>
	void PoleScreenBars(double Bottom, Draw Emit)
	{
		if (!(Bottom < ScreenTop)) return;
		for (int I = 0; I <= 12; ++I)
		{
			Emit(Bottom + (ScreenTop - Bottom) * (I / 12.0));
		}
	}

	inline double PenWallTop(const BbWallPiece& Fence)
	{
		return Fence.top_m;
	}

	struct Landing
	{
		double Height;
		bool bHidden = false;
	};

	inline Landing PenLanding(const BbWallPiece& Fence, double Out, double LandZ)
	{
		return {Out < PenDeep ? 0.0 : Out < PenDeep + WallThick ? PenWallTop(Fence) : LandZ};
	}

	inline Landing EyeLanding(double Out, double LandZ)
	{
		// Treat the eye as solid for a few metres so a fast ball cannot step through it.
		if (Out >= EyeBack - 0.2 && Out < EyeBack + 4.0) return {EyeHigh, true};
		return {LandZ};
	}
}
