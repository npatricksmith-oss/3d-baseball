#pragma once

namespace BbWeatherHud
{
	// From home, the sim's wind (sin, cos) points right at 90 and out at 0.
	// On an inward diagonal name the field it comes FROM, opposite the bearing.
	inline const char* Wind(unsigned Mph, unsigned TowardDeg)
	{
		if (!Mph) return "calm";
		constexpr const char* Directions[] = {
			"out to center", "out to right", "across to right", "in from left",
			"in from center", "in from right", "across to left", "out to left"
		};
		return Directions[((TowardDeg + 22) / 45) % 8];
	}
}
