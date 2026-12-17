// From the repo root after cargo build --manifest-path sim/Cargo.toml -p bb_ffi:
// g++ -std=c++17 -Isim/crates/bb_ffi/include client/tests/park_heights.cpp -Lsim/target/debug -lbb_ffi -o sim/target/park_heights
// LD_LIBRARY_PATH=sim/target/debug sim/target/park_heights
#include "../Source/BaseballClient/BbFence.h"
#include <algorithm>
#include <cassert>
#include <cmath>
#include <limits>
#ifdef NDEBUG
#error This standalone check requires assertions enabled.
#endif

static constexpr double Degrees = 3.141592653589793 / 180.0;

static void BostonFence(const BbPark& Park)
{
	// Intersect the ray from home with the cap the renderer actually builds.
	const double Bearing = -43.65 * Degrees;
	const double Physics = (9.0 + 20.0 * std::pow(43.65 / 45.0, 2)) * 0.3048;
	const double Radius = 0.0366, BallZ = Physics + Radius + 0.001;
	assert(BallZ + Radius < Park.wall[0].top_m); // completely under the old flat top
	double Drawn = 0.0;
	BbFence::FenceSpans(Park, Park.wall[0], Park.wall[1], [&](BbFence::Vertex A, BbFence::Vertex B)
	{
		const double From = A.X - A.Y * std::tan(Bearing);
		const double To = B.X - B.Y * std::tan(Bearing);
		if (From <= 0 && To >= 0) Drawn = A.Top + (B.Top - A.Top) * (-From / (To - From));
	});
	assert(std::abs(Drawn - Physics) < 0.0002);
	assert(BallZ - Radius >= Drawn);

	uint32_t Count = 0;
	while (Count < Park.n_wall && Park.wall[Count].kind == 0) ++Count;
	assert(Count >= 4);
	for (uint32_t Side : {0u, 1u})
	{
		const auto& Piece = Park.wall[Side == 0 ? 0 : Count - 1];
		const auto& Pole = Park.poles[Side];
		const double Top = BbFence::FenceTop(Park, Piece, Pole[0], Pole[1]);
		assert(std::abs(Top - (Side == 0 ? 29 : 8) * 0.3048) < 1e-6);
		int Bars = 0;
		BbFence::PoleScreenBars(Top + BbFence::ScreenGap, [&](double Z)
		{
			if (Bars == 0) assert(std::abs(Z - Top - 0.6) < 1e-6);
			if (Bars == 12) assert(std::abs(Z - 11.9) < 1e-6);
			assert(++Bars <= 13);
		});
		assert(Bars == 13);
	}

	assert(Park.wall[Count / 3].top_m > Park.wall[2 * Count / 3].top_m);
	for (uint32_t I : {Count / 3, 2 * Count / 3})
	{
		const auto& Piece = Park.wall[I];
		assert(Piece.top_m < Park.fence_height_m);
		assert(BbFence::PenWallTop(Piece) == Piece.top_m);
		assert(BbFence::PenLanding(Piece, 6.99, -0.3).Height == 0.0);
		assert(BbFence::PenLanding(Piece, 7.15, -0.3).Height == Piece.top_m);
		assert(BbFence::PenLanding(Piece, 7.31, -0.3).Height == -0.3);
	}
}

static void CheckAllFences()
{
	for (uint16_t Club = 0; Club < bb_park_count(); ++Club)
	{
		BbGame* Game = bb_game_create_weather(11, 7, Club, 110);
		BbPark Park{};
		assert(bb_game_park(Game, &Park) == 1);
		bb_game_free(Game);
		const auto& H = Park.info.fence_heights_m;
		for (uint32_t I = 0; I < Park.n_wall; ++I)
		{
			const auto& Piece = Park.wall[I];
			assert(BbFence::ValidWall(Piece.top_m, Piece.kind));
			if (Piece.kind != 0 || (H[0] == H[1] && H[1] == H[2])) continue;
			BbFence::FenceSpans(Park, Piece, Park.wall[I + 1], [&](BbFence::Vertex A, BbFence::Vertex B)
			{
				for (int K = 0; K <= 16; ++K)
				{
					const double T = K / 16.0;
					const double X = A.X + T * (B.X - A.X), Y = A.Y + T * (B.Y - A.Y);
					const double Top = BbFence::FenceTop(Park, Piece, X, Y);
					const double Cap = A.Top + T * (B.Top - A.Top);
					assert(Cap <= Top && Top - Cap < 0.0002);
				}
			});
		}
	}
}

static void SavedWalls()
{
	BbPark Old{};
	Old.wall[0].top_m = 11.305f;
	const double Top = BbFence::FenceTop(Old, Old.wall[0], -100, 100);
	assert(Top == Old.wall[0].top_m);
	assert(!BbFence::ValidWall(Top, 0));
	for (double Bottom : {Top + BbFence::ScreenGap, BbFence::ScreenTop, 12.0})
	{
		BbFence::PoleScreenBars(Bottom, [](double) { assert(false); });
	}
	int Bars = 0;
	BbFence::PoleScreenBars(11.89999, [&](double) { assert(++Bars <= 13); });
	assert(Bars == 13);
	assert(!BbFence::ValidWall(-1, 0));
	assert(!BbFence::ValidWall(1e100, 1));
	assert(!BbFence::ValidWall(std::numeric_limits<double>::quiet_NaN(), 2));
	assert(!BbFence::ValidWall(3, 0.5));
	assert(!BbFence::ValidWall(0, 0));
	assert(BbFence::ValidWall(0, 4));
}

static void DenverLanding()
{
	BbGame* Game = bb_game_create_weather(0, 7, 27, 110);
	BbPark Park{};
	assert(bb_game_park(Game, &Park) == 1);
	uint8_t* Blob = nullptr;
	size_t Len = 0;
	BbPlayInfo Play{};
	for (int I = 0; I <= 139; ++I)
	{
		assert(bb_game_advance(Game, &Blob, &Len) == 1);
		if (I != 139) bb_blob_free(Blob, Len);
	}
	assert(bb_timeline_info(Blob, Len, &Play) == 1);
	assert(Play.play_index == 139 && Play.dead_reason == 2);
	// Find the first sample on the back wall of a bullpen.
	bool Hit = false;
	for (int Ms = 0; Ms <= 1000 && !Hit; ++Ms)
	{
		BbFrame F{};
		assert(bb_timeline_sample(Blob, Len, Play.dead_s + Ms * 0.001f, &F) == 1);
		double Out = 1e9;
		uint32_t Nearest = 0;
		for (uint32_t I = 0; I < Park.n_wall && Park.wall[I].kind == 0; ++I)
		{
			const auto& A = Park.wall[I].from;
			const auto& B = Park.wall[I + 1].from;
			const double X = F.ball[0] - A[0], Y = F.ball[1] - A[1];
			const double DX = B[0] - A[0], DY = B[1] - A[1];
			const double T = std::clamp((X * DX + Y * DY) / (DX * DX + DY * DY), 0.0, 1.0);
			const double D = std::hypot(X - T * DX, Y - T * DY);
			if (D < Out) { Nearest = I; Out = D; }
		}
		if (Out < 7.0) continue;
		const auto& Piece = Park.wall[Nearest];
		const auto& B = Park.wall[Nearest + 1].from;
		const double Angle = std::abs(std::atan2(Piece.from[0] + B[0], Piece.from[1] + B[1]) / Degrees);
		assert(Angle >= 8 && Angle <= 22);
		const auto Landing = BbFence::PenLanding(Piece, Out, -0.3);
		assert(std::abs(F.ball[2] - 3.77) < 0.1);
		assert(std::abs(Landing.Height - 8.992) < 0.001);
		assert(!Landing.bHidden);
		Hit = true;
	}
	assert(Hit);
	bb_blob_free(Blob, Len);
	bb_game_free(Game);
	const auto Eye = BbFence::EyeLanding(1.5, -0.3);
	assert(Eye.Height == 11.0 && Eye.bHidden);
	assert(!BbFence::EyeLanding(1.0, -0.3).bHidden);
	assert(!BbFence::EyeLanding(6.0, -0.3).bHidden);
}

int main()
{
	assert(bb_abi_version() == BB_ABI_VERSION);
	BbGame* Game = bb_game_create_weather(11, 7, 0, 110);
	BbPark Park{};
	assert(bb_game_park(Game, &Park) == 1);
	bb_game_free(Game);
	BostonFence(Park);
	CheckAllFences();
	SavedWalls();
	DenverLanding();
}
