// From the repo root after cargo build --manifest-path sim/Cargo.toml -p bb_ffi:
// g++ -std=c++17 -Isim/crates/bb_ffi/include client/tests/outfield_view.cpp -Lsim/target/debug -lbb_ffi -o /tmp/outfield_view
// LD_LIBRARY_PATH=sim/target/debug /tmp/outfield_view saved-plays/seed7855-play44-*.timeline
#include "../Source/BaseballClient/BbOutfieldView.h"
#include <cassert>
#include <cstdio>
#include <fstream>
#include <iterator>
#include <vector>
#ifdef NDEBUG
#error This standalone check requires assertions enabled.
#endif

struct FAngles { float X, Y; };

// From the camera 15 m behind home, 12 m up, looking at chest height.
static FAngles Bearing(float X, float Y)
{
	return { std::atan2(X, Y + 15.f) * 57.29578f, std::atan2(-11.f, std::hypot(X, Y + 15.f)) * 57.29578f };
}

int main(int Argc, char** Argv)
{
	assert(Argc == 2 && bb_abi_version() == BB_ABI_VERSION);
	std::ifstream File(Argv[1], std::ios::binary);
	const std::vector<uint8_t> Blob(std::istreambuf_iterator<char>(File), {});
	BbPlayInfo Info{};
	assert(bb_timeline_info(Blob.data(), Blob.size(), &Info) && Info.play_index == 44);

	// Right and center switch order at 2.73 s. Check the desired outfield
	// shot before any infield blend or spring damping can mask a jump.
	float LastYaw = 0, LastWidth = 0, MaxPan = 0, MaxWidthChange = 0;
	for (int Tick = 200; Tick <= 460; ++Tick)
	{
		BbFrame F{};
		assert(bb_timeline_sample(Blob.data(), Blob.size(), Tick * 0.01f, &F));
		assert(F.holder < 0 && F.ball[2] < 1.f);
		const FAngles Ball = Bearing(F.ball[0], F.ball[1]);
		const FBbOutfieldView V(F, nullptr, [&](const BbActor& A)
		{
			const FAngles Player = Bearing(A.pos[0], A.pos[1]);
			return FAngles{ Player.X - Ball.X, Player.Y - Ball.Y };
		});
		const float Yaw = Ball.X + (V.Right + V.Left) * 0.5f;
		const float Width = V.Right - V.Left;
		if (Tick > 200)
		{
			MaxPan = std::max(MaxPan, std::abs(Yaw - LastYaw));
			MaxWidthChange = std::max(MaxWidthChange, std::abs(Width - LastWidth));
		}
		if (Tick == 273) assert(V.Left < -6.f && V.Right > 11.f);
		if (Tick == 460) assert(Width < 0.3f);
		LastYaw = Yaw;
		LastWidth = Width;
	}
	std::printf("7855/44 maximum change per 10 ms: aim %.3f deg, span %.3f deg\n", MaxPan, MaxWidthChange);
	assert(MaxPan < 0.1f && MaxWidthChange < 0.3f);

	// Ties must be independent of actor order. A throw back in still
	// frames the lead runner instead, even with both outfielders nearby.
	BbFrame F{};
	F.n_actors = 3;
	F.actors[0] = { 0x87, 0, { -8, 0, 0 }, 0 };
	F.actors[1] = { 0x88, 0, { 8, 0, 0 }, 0 };
	F.actors[2] = { 0x101, 0, { 1, -2, 0 }, 0 };
	auto Offset = [](const BbActor& A) { return FAngles{ A.pos[0], A.pos[1] }; };
	for (int I = 0; I < 2; ++I)
	{
		const FBbOutfieldView V(F, nullptr, Offset);
		assert(V.Left == -8 && V.Right == 8 && V.Bottom == 0 && V.Top == 0);
		std::swap(F.actors[0], F.actors[1]);
	}
	const FBbOutfieldView Throw(F, &F.actors[2], Offset);
	assert(Throw.Left == 0 && Throw.Right == 1 && Throw.Bottom == -2 && Throw.Top == 0);
}
