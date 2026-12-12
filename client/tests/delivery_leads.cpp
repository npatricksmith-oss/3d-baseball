// From the repo root after cargo build --manifest-path sim/Cargo.toml -p bb_ffi:
// g++ -std=c++17 -Isim/crates/bb_ffi/include client/tests/delivery_leads.cpp -Lsim/target/debug -lbb_ffi -o /tmp/leads
// LD_LIBRARY_PATH=sim/target/debug /tmp/leads saved-plays/seed7855-play9[12]-*.timeline
#include "../Source/BaseballClient/BbDeliveryLeads.h"
#include <algorithm>
#include <cassert>
#include <cmath>
#include <cstring>
#include <fstream>
#include <iterator>
#include <vector>
#ifdef NDEBUG
#error This standalone check requires assertions enabled.
#endif

static void Check(const uint8_t* Blob, size_t Len, uint32_t Play)
{
	BbPlayInfo Info{};
	assert(bb_timeline_info(Blob, Len, &Info) == 1 && Info.play_index == Play && Info.batter == 259);
	for (float T : {-1.4f, -0.64f, -0.20f, 0.f, 0.4f})
	{
		BbFrame Frame{};
		assert(bb_timeline_sample(Blob, Len, std::max(T, 0.f), &Frame) == 1);
		const BbFrame Original = Frame;
		int Samples = 0;
		const FBbDeliveryLeads Leads(T, false, Info.batter, [&](float Time, BbFrame& Out) {
			++Samples;
			assert(Time == T);
			return bb_timeline_sample(Blob, Len, Time, &Out) == 1;
		});
		assert(Samples == (T < 0.f ? 1 : 0));
		bool Runner = false, Batter = false;
		for (uint32_t I = 0; I < Frame.n_actors; ++I)
		{
			const BbActor A = Leads.Actor(Frame.actors[I]);
			if (A.agent == 258)
			{
				Runner = true;
				const double M = std::hypot(A.pos[0], 27.432 * std::sqrt(2.) - A.pos[1]);
				const double Expected = T <= -0.64f ? 4.70 : T < 0.f ? 4.97923 : T == 0.f ? 5.29077 : 6.26;
				assert(std::abs(M - Expected) < 0.001);
			}
			else
			{
				Batter |= A.agent == Info.batter;
				assert(std::memcmp(&A, &Original.actors[I], sizeof A) == 0);
			}
		}
		// The camera, ball and bat still consume the original frame.
		assert(Runner && Batter && std::memcmp(&Frame, &Original, sizeof Frame) == 0);
	}
}

int main(int Argc, char** Argv)
{
	assert(Argc == 3 && bb_abi_version() == BB_ABI_VERSION);
	for (int I = 1; I <= 2; ++I)
	{
		std::ifstream File(Argv[I], std::ios::binary);
		const std::vector<uint8_t> Bytes(std::istreambuf_iterator<char>(File), {});
		Check(Bytes.data(), Bytes.size(), 90 + I);
	}
	// Different positions and order expose accidental changes even when the two
	// samples from the real file happen to have identical batter and fielder roots.
	auto Sample = [](float, BbFrame& Out) {
		Out = {};
		Out.n_actors = 3;
		Out.actors[0].agent = 259;
		Out.actors[1].agent = 129;
		Out.actors[2].agent = 258;
		return true;
	};
	BbActor A{};
	A.pos[0] = 7.f;
	const FBbDeliveryLeads Leads(-0.2f, false, 259, Sample);
	for (uint16_t Id : {259, 129, 257})
	{
		A.agent = Id;
		assert(Leads.Actor(A).pos[0] == 7.f);
	}
	A.agent = 258;
	assert(Leads.Actor(A).pos[0] == 0.f);
	const FBbDeliveryLeads Failed(-0.2f, false, 259, [&](float T, BbFrame& Out) {
		Sample(T, Out);
		return false;
	});
	assert(Failed.Actor(A).pos[0] == 7.f);
	const FBbDeliveryLeads Reset(-0.2f, true, 259, [](float, BbFrame&) { assert(false); return false; });
	assert(Reset.Actor(A).pos[0] == 7.f);
}
