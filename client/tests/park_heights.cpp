// From the repo root after cargo build --manifest-path sim/Cargo.toml -p bb_ffi:
// g++ -std=c++17 -Isim/crates/bb_ffi/include client/tests/park_heights.cpp -Lsim/target/debug -lbb_ffi -o /tmp/park_heights
// LD_LIBRARY_PATH=sim/target/debug /tmp/park_heights
#include "../Source/BaseballClient/BbFence.h"
#include <cassert>
#include <cmath>
#include <initializer_list>
#ifdef NDEBUG
#error This standalone check requires assertions enabled.
#endif

int main()
{
	assert(bb_abi_version() == BB_ABI_VERSION);
	BbGame* Game = bb_game_create_weather(11, 7, 0, 110); // Boston
	BbPark Park{};
	assert(bb_game_park(Game, &Park) == 1);
	bb_game_free(Game);

	// The first and last fence chords meet the poles. Each chord's top
	// is sampled at its midpoint, slightly away from the pole itself.
	uint32_t Count = 0;
	while (Count < Park.n_wall && Park.wall[Count].kind == 0)
	{
		++Count;
	}
	assert(Count >= 4);
	const auto& Left = Park.wall[0];
	const auto& Right = Park.wall[Count - 1];
	assert(Left.top_m > Right.top_m + 6.0);
	assert(std::abs(BbFence::PoleScreenBottom(Left) - Left.top_m - 0.6) < 1e-6);
	assert(std::abs(BbFence::PoleScreenBottom(Right) - Right.top_m - 0.6) < 1e-6);

	// One third and two thirds of the way around the fence are in the
	// two bullpens (about 15 degrees either side of centre field).
	assert(Park.wall[Count / 3].top_m > Park.wall[2 * Count / 3].top_m);
	for (uint32_t I : {Count / 3, 2 * Count / 3})
	{
		const auto& Piece = Park.wall[I];
		assert(Piece.top_m < Park.fence_height_m);
		assert(BbFence::PenWallTop(Piece) == Piece.top_m);
		assert(BbFence::PenLanding(Piece, 6.99, -0.3) == 0.0);
		assert(BbFence::PenLanding(Piece, 7.15, -0.3) == Piece.top_m);
		assert(BbFence::PenLanding(Piece, 7.31, -0.3) == -0.3);
	}
}
