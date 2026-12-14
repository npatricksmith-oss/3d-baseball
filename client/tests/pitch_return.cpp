// From the repo root after cargo build --manifest-path sim/Cargo.toml -p bb_ffi:
// g++ -std=c++17 -Isim/crates/bb_ffi/include client/tests/pitch_return.cpp -Lsim/target/debug -lbb_ffi -o /tmp/pitch_return
// LD_LIBRARY_PATH=sim/target/debug /tmp/pitch_return saved-plays/seed67906-play25-*.timeline saved-plays/seed7855-play{9,2,6,54}-*.timeline
#include "../Source/BaseballClient/BbPitchReturn.h"
#include <algorithm>
#include <cassert>
#include <cmath>
#include <cstdio>
#include <fstream>
#include <iterator>
#include <vector>
#ifdef NDEBUG
#error This standalone check requires assertions enabled.
#endif

static void Check(const char* Path, uint32_t Play, uint8_t Bases, bool Routine)
{
	std::ifstream File(Path, std::ios::binary);
	const std::vector<uint8_t> Bytes(std::istreambuf_iterator<char>(File), {});
	BbPlayInfo Info{}, Before{};
	assert(bb_timeline_info(Bytes.data(), Bytes.size(), &Info) == 1 && Info.play_index == Play);
	Before.bases = Bases;
	FBbPitchReturnTiming Return;
	assert(Return.Eligible(Info, Before, false) == Routine);
	if (!Routine)
	{
		// A walk or strikeout goes through the ordinary end-of-play staging.
		assert(Return.ResetAt(Info.duration_s + 0.7f, false) == Info.duration_s + 0.7f);
		return;
	}
	assert(!Return.Eligible(Info, Before, true)); // A recorded throw takes precedence.
	Before.bases ^= 1;
	assert(!Return.Eligible(Info, Before, false));

	auto Sample = [&](float T)
	{
		BbFrame Frame{};
		assert(bb_timeline_sample(Bytes.data(), Bytes.size(), T, &Frame) == 1);
		return Frame;
	};
	const BbFrame End = Sample(Info.duration_s);
	if (Play == 2)
	{
		// A pitch in the dirt stops short of the mitt. No return was planned.
		assert(std::abs(End.ball[1] + 1.2f) > 0.4f);
		assert(Return.ResetAt(Info.duration_s + 0.7f, false) == Info.duration_s + 0.7f);
		return;
	}
	float Mitt = 0.2f;
	for (; Mitt <= Info.duration_s + 0.005f; Mitt += 0.005f)
	{
		const BbFrame F = Sample(std::min(Mitt, Info.duration_s));
		if (std::hypot(F.ball[0] - End.ball[0], F.ball[1] - End.ball[1], F.ball[2] - End.ball[2]) < 0.03f) break;
	}
	assert(std::abs(End.ball[1] + 1.2f) < 0.01f && Mitt <= Info.duration_s + 0.005f);
	if (Play == 25) assert(std::abs(Mitt - 0.45f) < 0.001f);

	// A typical 19.2 m return at 22 m/s. The director also accounts for mound height.
	Return.Plan(Mitt, 0.30f, 0.45f, 19.2f / 22.f, 0.32f);
	const float Live = Return.ResetAt(Info.duration_s, false);
	const float Replay = Return.ResetAt(Info.duration_s, true);
	const float Arrival = Return.Release + Return.Flight;
	assert(Return.Rise > Mitt && Return.ThrowStart > Return.Rise && Return.Release > Return.ThrowStart);
	assert(Live >= Arrival + 0.32f && Replay == std::max(Info.duration_s, Live));
	// On these plays a runner is still shuffling back when the pitcher
	// receives the return. He must keep moving through the live reset.
	assert(Live < Info.duration_s && Replay == Info.duration_s);
	auto RunnerX = [&](float T)
	{
		const BbFrame F = Sample(T);
		for (uint32_t I = 0; I < F.n_actors; ++I)
		{
			const BbActor& A = F.actors[I];
			if (!(A.agent & 0x80) && A.agent != Info.batter) return A.pos[0];
		}
		assert(false);
		return 0.f;
	};
	assert(RunnerX(Return.Release) < RunnerX(Arrival));
	assert(RunnerX(Arrival) < RunnerX(Live) && RunnerX(Live) < RunnerX(Info.duration_s));
	// If the recording instead ends at the mitt (nobody on), both
	// modes must still show the return and the pitcher's reception.
	assert(Return.ResetAt(Mitt, false) == Live && Return.ResetAt(Mitt, true) == Live);
	std::printf("play %u mitt %.3f release %.3f arrival %.3f live reset %.3f replay end %.3f\n",
		Play, Mitt, Return.Release, Arrival, Live, Replay);
}

int main(int Argc, char** Argv)
{
	assert(Argc == 6 && bb_abi_version() == BB_ABI_VERSION);
	Check(Argv[1], 25, 1, true);
	Check(Argv[2], 9, 1, true);
	Check(Argv[3], 2, 0, true);
	Check(Argv[4], 6, 0, false);
	Check(Argv[5], 54, 0, false);
}
