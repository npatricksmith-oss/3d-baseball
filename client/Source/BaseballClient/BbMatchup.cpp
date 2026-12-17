#include "BbHud.h"
#include "BbSim.h"
#include "Misc/AutomationTest.h"

const TCHAR* BbHud::PositionCode(uint8 Pos)
{
	// bb_stats::BatterLine::position_code, including league substitutions.
	static const TCHAR* Codes[] = { TEXT(""), TEXT("P"), TEXT("C"), TEXT("1B"), TEXT("2B"), TEXT("3B"), TEXT("SS"), TEXT("LF"), TEXT("CF"), TEXT("RF"), TEXT("DH"), TEXT("PH"), TEXT("PR") };
	return Pos < UE_ARRAY_COUNT(Codes) ? Codes[Pos] : TEXT("");
}

namespace
{
	FString BattingDay(const BbBatLine& L)
	{
		if (L.pa == 0) return TEXT("first time up");
		FString Day = FString::Printf(TEXT("%d-%d"), L.h, L.ab);
		auto Add = [&Day](int32 N, const TCHAR* What)
		{
			if (N > 0)
			{
				Day += N > 1 ? FString::Printf(TEXT(", %d %s"), N, What) : FString::Printf(TEXT(", %s"), What);
			}
		};
		Add(L.hr, TEXT("HR"));
		Add(L.triples, TEXT("3B"));
		Add(L.doubles, TEXT("2B"));
		Add(L.rbi, TEXT("RBI"));
		Add(L.bb, TEXT("BB"));
		Add(L.k, TEXT("K"));
		return Day;
	}
}

void FBbBugInfo::SetMatchup(const FBbPlay& Play, const BbBoxScore& Box, bool bReleased, bool bKnown)
{
	const uint16 Agent = Play.Info.batter;
	const int32 Fielding = bTop ? 1 : 0;
	const BbPlayer* P = Play.Player((Fielding << 8) | 0x81);
	const int32 NP = Box.n_pitchers[Fielding];
	const BbPitchLine* Last = NP ? &Box.pitchers[Fielding][NP - 1] : nullptr;
	if (P || Last)
	{
		Pitcher = FString(UTF8_TO_TCHAR(P ? P->family : Last->family)).ToUpper();
		PitcherNumber = P ? P->number : Last->number;
		if (P && Play.PitchesAfter > 0)
		{
			// League playback keeps the actual total even for a ninth pitcher.
			Pitches = Play.PitchesAfter - (bReleased ? 0 : 1);
		}
		else if (Last && Last->number == PitcherNumber)
		{
			// Exhibition or older sim. Count the pitch in flight only until the box catches up.
			Pitches = Last->pitches + (bReleased && !bKnown ? 1 : 0);
		}
		else
		{
			// A full box can keep showing pitcher eight for the rest of the game.
			Pitches = NP < BB_BOX_MAX_PITCHERS && !bKnown ? (bReleased ? 1 : 0) : -1;
		}
	}

	const BbPlayer* B = Play.Player(Agent);
	const BbBoxTeam& Batting = Box.teams[1 - Fielding];
	// Substitutes share a slot. Uniform numbers are unique within the club.
	for (int32 I = Batting.n_lines - 1; I >= 0; --I)
	{
		const BbBatLine& L = Batting.lines[I];
		if (L.agent != Agent || (B && L.number != B->number)) continue;
		Batter = FString(UTF8_TO_TCHAR(L.family)).ToUpper();
		BatterNumber = L.number;
		BatterPosition = BbHud::PositionCode(L.position);
		BatterToday = BattingDay(L);
		return;
	}
	if (B)
	{
		Batter = FString(UTF8_TO_TCHAR(B->family)).ToUpper();
		BatterNumber = B->number;
		// Beyond the box limit the roster still marks a pinch hitter awaiting a
		// field assignment. Only the first pitch introduces him. A DH stays a DH.
		const bool bPinchHitter = B->position != 10 && (Play.bNewBatter || B->field_agent == MAX_uint16);
		BatterPosition = BbHud::PositionCode(bPinchHitter ? 11 : B->position);
		BatterToday = Play.bNewBatter && !bKnown ? TEXT("first time up") : TEXT("");
	}
}

#if WITH_DEV_AUTOMATION_TESTS
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FBbLateRelieverTest, "Baseball.LeaguePlayback.LateReliever",
	EAutomationTestFlags_ApplicationContextMask | EAutomationTestFlags::EngineFilter)

bool FBbLateRelieverTest::RunTest(const FString&)
{
	FBbBugInfo Bug;
	FBbPlay Play;
	BbBoxScore Box{};
	Box.n_pitchers[1] = BB_BOX_MAX_PITCHERS;
	BbPitchLine& Eighth = Box.pitchers[1][BB_BOX_MAX_PITCHERS - 1];
	Eighth.number = 18;
	Eighth.pitches = 12;
	BbPlayer& Pitcher = Play.Roster.AddDefaulted_GetRef();
	Pitcher.field_agent = 0x181;
	Pitcher.number = 35;
	for (int32 N : {23, 24, 25, 23}) // replay the first pitch too
	{
		Play.PitchesAfter = N;
		Bug.SetMatchup(Play, Box, false, false);
		TestEqual(TEXT("Ninth pitcher before release"), Bug.Pitches, N - 1);
		Bug.SetMatchup(Play, Box, true, false);
		TestEqual(TEXT("Count the pitch in flight"), Bug.Pitches, N);
		Bug.SetMatchup(Play, Box, true, true);
		TestEqual(TEXT("Count stays put after the call"), Bug.Pitches, N);
	}
	Play.PitchesAfter = -1;
	Bug.SetMatchup(Play, Box, false, false);
	TestEqual(TEXT("Unknown count hidden before delivery"), Bug.Pitches, -1);
	Bug.SetMatchup(Play, Box, true, true);
	TestEqual(TEXT("Unknown count hidden after delivery"), Bug.Pitches, -1);
	Pitcher.number = Eighth.number;
	Bug.SetMatchup(Play, Box, true, false);
	TestEqual(TEXT("Eighth pitcher still has a usable line"), Bug.Pitches, 13);
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FBbMissingBatterTest, "Baseball.LeaguePlayback.MissingBatter",
	EAutomationTestFlags_ApplicationContextMask | EAutomationTestFlags::EngineFilter)

bool FBbMissingBatterTest::RunTest(const FString&)
{
	FBbBugInfo Bug;
	Bug.BatterToday = TEXT("1-2, HR");
	FBbPlay Play;
	Play.Info.batter = 9;
	BbPlayer& B = Play.Roster.AddDefaulted_GetRef();
	B.bat_agent = B.batting_order = 9;
	B.field_agent = 0x86;
	B.position = 6;
	B.number = 24;
	BbBoxScore Box{};
	Box.teams[0].n_lines = BB_BOX_MAX_BATTERS;
	Bug.SetMatchup(Play, Box, false, false);
	TestEqual(TEXT("Returning starter keeps lineup position"), Bug.BatterPosition, FString(TEXT("SS")));
	TestTrue(TEXT("No made-up or stale stats"), Bug.BatterToday.IsEmpty());
	Bug.SetMatchup(Play, Box, true, true);
	TestTrue(TEXT("Still blank after the call"), Bug.BatterToday.IsEmpty());

	B.number = 33;
	B.position = 2;
	B.field_agent = MAX_uint16;
	Play.bNewBatter = true;
	Bug.SetMatchup(Play, Box, false, false);
	TestEqual(TEXT("Pinch hitter beyond the box limit"), Bug.BatterPosition, FString(TEXT("PH")));
	Play.bNewBatter = false;
	Bug.SetMatchup(Play, Box, false, false);
	TestEqual(TEXT("Still pinch hitting on the next pitch"), Bug.BatterPosition, FString(TEXT("PH")));
	TestTrue(TEXT("No repeat introduction"), Bug.BatterToday.IsEmpty());
	Bug.SetMatchup(Play, Box, true, true);
	TestEqual(TEXT("Still pinch hitting after the call"), Bug.BatterPosition, FString(TEXT("PH")));
	B.position = 10;
	Bug.SetMatchup(Play, Box, false, false);
	TestEqual(TEXT("DH without a field assignment"), Bug.BatterPosition, FString(TEXT("DH")));
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FBbPinchHitterTest, "Baseball.LeaguePlayback.PinchHitter",
	EAutomationTestFlags_ApplicationContextMask | EAutomationTestFlags::EngineFilter)

bool FBbPinchHitterTest::RunTest(const FString&)
{
	FBbBugInfo Bug;
	FBbPlay Play;
	Play.Info.batter = 3;
	Play.bNewBatter = true;
	BbPlayer& B = Play.Roster.AddDefaulted_GetRef();
	B.bat_agent = B.batting_order = 3;
	B.number = 33;
	B.position = 2; // Molina's usual position on the bench
	BbBoxScore Box{};
	BbBoxTeam& Team = Box.teams[0];
	Team.n_lines = 1;
	Team.lines[0].agent = 3;
	Team.lines[0].number = 24;
	Team.lines[0].pa = 2;
	Bug.SetMatchup(Play, Box, false, false);
	TestEqual(TEXT("Confirmed substitution"), Bug.BatterPosition, FString(TEXT("PH")));
	TestEqual(TEXT("Ignores outgoing hitter's stats"), Bug.BatterToday, FString(TEXT("first time up")));
	BbBatLine& Line = Team.lines[Team.n_lines++];
	Line.agent = 3;
	Line.number = 33;
	Line.position = 11;
	Bug.SetMatchup(Play, Box, true, true);
	TestEqual(TEXT("Box catches up"), Bug.BatterPosition, FString(TEXT("PH")));
	Play.bNewBatter = false;
	Bug.SetMatchup(Play, Box, false, false);
	TestEqual(TEXT("Next pitch"), Bug.BatterPosition, FString(TEXT("PH")));
	Line.pa = Line.ab = Line.k = 1;
	Bug.SetMatchup(Play, Box, true, true);
	TestEqual(TEXT("Completed appearance"), Bug.BatterToday, FString(TEXT("0-1, K")));
	TestEqual(TEXT("Designated hitter"), FString(BbHud::PositionCode(10)), FString(TEXT("DH")));
	TestEqual(TEXT("Pinch runner"), FString(BbHud::PositionCode(12)), FString(TEXT("PR")));
	TestTrue(TEXT("Unknown position"), FString(BbHud::PositionCode(99)).IsEmpty());
	return true;
}
#endif
