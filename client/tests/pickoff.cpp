// Link with bb_ffi as in pitch_return.cpp.
#include "../Source/BaseballClient/BbPitchStream.h"
#include <cassert>
#ifdef NDEBUG
#error This standalone check requires assertions enabled.
#endif

int main()
{
	struct Pitch
	{
		uint8_t* Blob{};
		size_t Len{};
		BbPlayInfo Before{}, Info{};
	};
	BbGame* Game = bb_game_create(98);
	FBbPitchStream Stream;
	const auto Read = [](Pitch& P) { return bb_timeline_info(P.Blob, P.Len, &P.Info) == 1; };
	for (unsigned I = 0; I <= 187; ++I)
	{
		Pitch P;
		assert(Stream.Next(Game, bb_game_advance_action, bb_blob_free, P, Read));
		assert(P.Info.play_index == I);
		if (I == 186)
		{
			assert(P.Info.inning == 6 && !P.Info.top && P.Info.outs == 2);
			assert(P.Info.balls == 1 && P.Info.strikes == 1 && P.Info.bases);
		}
		if (I == 187)
		{
			assert(P.Before.inning == 7 && P.Before.top && !P.Before.outs);
			assert(!P.Before.balls && !P.Before.strikes && !P.Before.bases);
		}
		bb_blob_free(P.Blob, P.Len);
	}
	bb_game_free(Game);
}
