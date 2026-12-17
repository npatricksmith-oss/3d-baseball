// c++ -std=c++17 client/tests/weather.cpp -o /tmp/weather && /tmp/weather
#include "../Source/BaseballClient/BbWeather.h"
#include <cassert>
#include <string_view>
#ifdef NDEBUG
#error This standalone check requires assertions enabled.
#endif

int main()
{
	using BbWeatherHud::Wind;
	using namespace std::literals;
	assert(Wind(0, 225) == "calm"sv);
	assert(Wind(10, 0) == "out to center"sv);
	assert(Wind(10, 22) == "out to center"sv);
	assert(Wind(10, 23) == "out to right"sv);
	assert(Wind(10, 90) == "across to right"sv);
	assert(Wind(10, 135) == "in from left"sv);
	assert(Wind(10, 180) == "in from center"sv);
	assert(Wind(10, 225) == "in from right"sv);
	assert(Wind(10, 270) == "across to left"sv);
	assert(Wind(10, 337) == "out to left"sv);
	assert(Wind(10, 338) == "out to center"sv);
	assert(Wind(10, 359) == "out to center"sv);
}
