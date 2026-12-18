#pragma once

#include "bb_ffi.h"

// The director presents pitches. Consume all intervening actions on the
// worker and freeze the board with the pitch before looking ahead again.
struct FBbPitchStream
{
	BbPlayInfo Board{};

	FBbPitchStream() { Board.inning = Board.top = 1; }

	template<class TPlay, class TRead>
	bool Next(BbGame* Game, decltype(&bb_game_advance_action) Advance,
		decltype(&bb_blob_free) Free, TPlay& Play, TRead Read)
	{
		for (;;)
		{
			const int32_t Kind = Advance(Game, &Play.Blob, &Play.Len);
			if (Kind <= 0) return false;
			const bool Valid = Read(Play);
			if (Valid)
			{
				Play.Before = Board;
				Board = Play.Info;
				if (Kind == 1) return true;
			}
			Free(Play.Blob, Play.Len);
			Play = TPlay{};
			if (!Valid) return false;
		}
	}
};
