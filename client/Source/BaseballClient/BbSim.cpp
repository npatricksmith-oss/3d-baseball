#include "BbSim.h"
#include "HAL/PlatformProcess.h"
#include "Misc/AutomationTest.h"

DEFINE_LOG_CATEGORY_STATIC(LogBbSim, Log, All);

#if WITH_DEV_AUTOMATION_TESTS
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FBbLineupTest, "Baseball.LeaguePlayback.Substitution",
	EAutomationTestFlags_ApplicationContextMask | EAutomationTestFlags::EngineFilter)

bool FBbLineupTest::RunTest(const FString&)
{
	for (uint16 Agent : {0x81, 0x103}) // visiting pitcher, home batting slot three
	{
		FBbPlay Before, After;
		TestTrue(TEXT("Two unknown identities match by slot"), After.MatchesPlayer(Agent, nullptr));
		BbPlayer Starter{};
		Starter.player_id = 17;
		Starter.batting_order = Agent & 0x80 ? 0 : Agent & 0xff;
		Starter.bat_agent = Agent & 0x80 ? 0 : Agent;
		Starter.field_agent = Agent & 0x80 ? Agent : MAX_uint16;
		Before.Roster.Add(Starter);
		After.Roster.Add(Starter);
		const BbPlayer* Outgoing = Before.Player(Agent);
		TestNotNull(TEXT("Resolve the original slot"), Outgoing);
		if (!Outgoing) return false;
		TestTrue(TEXT("Same player stays"), After.MatchesPlayer(Agent, Outgoing));
		After.Roster[0].player_id = 18;
		FBbSim Sim;
		Sim.UseRecorded(After.Roster, nullptr);
		TestTrue(TEXT("Live figure uses replacement"), Sim.Player(Agent) && Sim.Player(Agent)->player_id == 18);
		TestEqual(TEXT("Outgoing player stays in the previous pitch"), Outgoing->player_id, 17u);
		TestFalse(TEXT("Replacement cannot take over a pose or cancel an exit"), After.MatchesPlayer(Agent, Outgoing));
	}
	return true;
}
#endif

FBbSim::~FBbSim()
{
	if (Game && FnGameFree)
	{
		FnGameFree(Game);
	}
	if (Handle)
	{
		FPlatformProcess::FreeDllHandle(Handle);
	}
}

bool FBbSim::Start(const FString& LibraryPath, uint64 Seed, BbLeague* League, const TCHAR* ExhibitionArgs)
{
	Handle = FPlatformProcess::GetDllHandle(*LibraryPath);
	if (!Handle)
	{
		UE_LOG(LogBbSim, Error, TEXT("Could not load the sim library at %s"), *LibraryPath);
		return false;
	}
	auto Sym = [this](const TCHAR* Name) { return FPlatformProcess::GetDllExport(Handle, Name); };
	FnCreate = reinterpret_cast<decltype(FnCreate)>(Sym(TEXT("bb_game_create")));
	FnAdvance = reinterpret_cast<decltype(FnAdvance)>(Sym(TEXT("bb_game_advance_action")));
	// Older cores without throw overs only expose the pitch stream.
	if (!FnAdvance) FnAdvance = reinterpret_cast<decltype(FnAdvance)>(Sym(TEXT("bb_game_advance")));
	FnBlobFree = reinterpret_cast<decltype(FnBlobFree)>(Sym(TEXT("bb_blob_free")));
	FnGameFree = reinterpret_cast<decltype(FnGameFree)>(Sym(TEXT("bb_game_free")));
	FnInfo = reinterpret_cast<decltype(FnInfo)>(Sym(TEXT("bb_timeline_info")));
	FnFirstBaseCall = reinterpret_cast<decltype(FnFirstBaseCall)>(Sym(TEXT("bb_timeline_first_base_call")));
	FnSample = reinterpret_cast<decltype(FnSample)>(Sym(TEXT("bb_timeline_sample")));
	FnPlayer = reinterpret_cast<decltype(FnPlayer)>(Sym(TEXT("bb_game_player")));
	// Optional: an older library without the box score still plays the game.
	FnBoxScore = reinterpret_cast<decltype(FnBoxScore)>(Sym(TEXT("bb_game_box_score")));
	FnBoxBeforePitch = reinterpret_cast<decltype(FnBoxBeforePitch)>(Sym(TEXT("bb_game_box_before_pitch")));
	FnPark = reinterpret_cast<decltype(FnPark)>(Sym(TEXT("bb_game_park")));
	if (!FnPark || !FnPlayer || !FnCreate || !FnAdvance || !FnBlobFree || !FnGameFree || !FnInfo || !FnSample)
	{
		UE_LOG(LogBbSim, Error, TEXT("The sim library at %s is missing part of the C ABI"), *LibraryPath);
		return false;
	}
	// The structs the client reads must have the layout it was compiled with (Q39 review P3-5):
	// a library of another ABI version would write past them.
	using FAbiVersion = uint32 (*)();
	const FAbiVersion FnAbi = reinterpret_cast<FAbiVersion>(Sym(TEXT("bb_abi_version")));
	const uint32 LibAbi = FnAbi ? FnAbi() : 1;
	if (LibAbi != BB_ABI_VERSION)
	{
		UE_LOG(LogBbSim, Error, TEXT("The sim library at %s speaks C ABI version %u; this client was built for version %u. Rebuild both from one checkout (client/run.sh does: cargo build --release -p bb_ffi, then the client)."), *LibraryPath, LibAbi, (uint32)BB_ABI_VERSION);
		return false;
	}
	uint64 WeatherSeed = 0;
	if (League)
	{
		FnPitchCount = reinterpret_cast<decltype(FnPitchCount)>(Sym(TEXT("bb_game_pitch_count")));
		auto Take = reinterpret_cast<decltype(&bb_league_take_game)>(Sym(TEXT("bb_league_take_game")));
		Game = Take ? Take(League) : nullptr;
	}
	else if (ExhibitionArgs && FParse::Value(ExhibitionArgs, TEXT("BbWeatherSeed="), WeatherSeed))
	{
		auto CreateWeather = reinterpret_cast<decltype(&bb_game_create_weather)>(Sym(TEXT("bb_game_create_weather")));
		if (!CreateWeather)
		{
			UE_LOG(LogBbSim, Error, TEXT("Rebuild bb_ffi to use -BbWeatherSeed"));
			return false;
		}
		int32 ParkIndex = 0;
		FParse::Value(ExhibitionArgs, TEXT("BbWeatherPark="), ParkIndex);
		Game = CreateWeather(Seed, WeatherSeed, FMath::Clamp(ParkIndex, 0, 29), 110); // midsummer
	}
	else Game = FnCreate(Seed);
	if (!Game)
	{
		return false;
	}
	if (FnPark(Game, &ParkDesc) != 1 || ParkDesc.n_wall < 3)
	{
		UE_LOG(LogBbSim, Error, TEXT("The sim gave no park"));
		return false;
	}
	// League playback hands us the actual game, including its original weather.
	auto ReadWeather = reinterpret_cast<decltype(&bb_game_weather)>(Sym(TEXT("bb_game_weather")));
	BbWeather Conditions{};
	if (ReadWeather && ReadWeather(Game, &Conditions) == 1) Weather = Conditions;
	UseRecorded(ReadRoster(), nullptr);
	return true;
}

// A substitute inherits a slot, not an identity. Look up the batting agents
// directly: a pinch hitter or runner can still be on the bench list awaiting
// a field assignment. His usual position may belong to somebody else.
TArray<BbPlayer> FBbSim::ReadRoster() const
{
	TArray<BbPlayer> Roster;
	for (uint16 Side = 0; Side < 2; ++Side)
	{
		bool bDH = false;
		for (uint16 Order = 1; Order <= 9; ++Order)
		{
			BbPlayer P{}, Fielder{};
			if (FnPlayer(Game, (Side << 8) | Order, &P) != 1) return {};
			bDH |= P.position == 10;
			if (FnPlayer(Game, P.field_agent, &Fielder) != 1 || Fielder.player_id != P.player_id)
			{
				P.field_agent = MAX_uint16; // bats or runs only on this pitch
			}
			Roster.Add(P);
		}
		if (bDH)
		{
			BbPlayer Pitcher{};
			if (FnPlayer(Game, (Side << 8) | 0x81, &Pitcher) != 1) return {};
			Roster.Add(Pitcher);
		}
	}
	return Roster;
}

bool FBbSim::ReadInfo(FBbPlay& Play) const
{
	if (FnInfo(Play.Blob, Play.Len, &Play.Info) != 1) return false;
	// Older libraries and recordings have no wave-off. Keep the cue with this pitch for replay.
	if (FnFirstBaseCall && Play.Info.contact_s >= 0.f)
	{
		FnFirstBaseCall(Play.Blob, Play.Len, &Play.FirstBaseCaller, &Play.FirstBaseCallS);
	}
	return true;
}

FBbPlay FBbSim::Next()
{
	FBbPlay Play;
	FScopeLock Lock(&GameLock);
	if (Game && PitchStream.Next(Game, FnAdvance, FnBlobFree, Play, [this](FBbPlay& P) { return ReadInfo(P); }))
	{
		Play.bValid = true;
		Play.Roster = ReadRoster();
		// The last out already points to the next half. The batter still identifies this pitch.
		if (FnPitchCount) Play.PitchesAfter = FnPitchCount(Game, 1 - (Play.Info.batter >> 8));
	}
	return Play;
}

FBbPlay FBbSim::LoadTimeline(const TArray<uint8>& Bytes) const
{
	FBbPlay Play;
	if (!FnInfo || Bytes.IsEmpty())
	{
		return Play;
	}
	Play.Storage = MakeShared<TArray<uint8>>(Bytes);
	Play.Blob = Play.Storage->GetData();
	Play.Len = static_cast<size_t>(Play.Storage->Num());
	Play.bSimOwned = false;
	Play.bValid = ReadInfo(Play);
	if (!Play.bValid)
	{
		Play = FBbPlay();
	}
	return Play;
}

bool FBbSim::InfoSane(const BbPlayInfo& Info, FString& Why)
{
	auto Finite = [](float V) { return FMath::IsFinite(V); };
	if (!Finite(Info.duration_s) || Info.duration_s <= 0.f || Info.duration_s > MaxRecordedPlayS)
	{
		Why = FString::Printf(TEXT("its duration is %g s (must be above 0 and at most %g s)"), Info.duration_s, MaxRecordedPlayS);
		return false;
	}
	if (!Finite(Info.release_speed_mps) || !Finite(Info.exit_velocity_mps) || !Finite(Info.launch_angle_rad)
		|| !Finite(Info.contact_s) || !Finite(Info.call_s) || !Finite(Info.dead_s)
		|| !Finite(Info.projected_distance_m) || !Finite(Info.plate_x_m) || !Finite(Info.plate_z_m)
		|| !Finite(Info.zone_bottom_m) || !Finite(Info.zone_top_m) || !Finite(Info.zone_half_width_m))
	{
		Why = TEXT("its summary holds a value that is not a number");
		return false;
	}
	if (Info.contact_s > Info.duration_s || Info.call_s > Info.duration_s + 1.f || Info.dead_s > Info.duration_s + 1.f)
	{
		Why = TEXT("its contact, call or dead time lies beyond its end");
		return false;
	}
	if (Info.n_calls > BB_MAX_CALLS)
	{
		Why = FString::Printf(TEXT("it lists %u umpire calls (at most %d)"), Info.n_calls, BB_MAX_CALLS);
		return false;
	}
	for (uint32 I = 0; I < Info.n_calls; ++I)
	{
		if (!Finite(Info.calls[I].t_s) || !Finite(Info.calls[I].margin_s))
		{
			Why = TEXT("an umpire call holds a value that is not a number");
			return false;
		}
	}
	return true;
}

FBbPlay FBbSim::LoadRecorded(const TArray<uint8>& Bytes, FString& Why) const
{
	Why.Reset();
	if (Bytes.IsEmpty())
	{
		Why = TEXT("the file is empty");
		return FBbPlay();
	}
	FBbPlay Play = LoadTimeline(Bytes);
	if (!Play.bValid)
	{
		Why = TEXT("it is not a readable BBTL timeline");
		return FBbPlay();
	}
	if (!InfoSane(Play.Info, Why))
	{
		FBbPlay Bad = MoveTemp(Play);
		Release(Bad);
		return FBbPlay();
	}
	// Frames across the whole play, the ends included (a fixed number, so a long play costs the
	// same as a short one): each must read back and hold something sane.
	constexpr int32 Samples = 48;
	for (int32 K = 0; K <= Samples; ++K)
	{
		const float T = Play.Info.duration_s * static_cast<float>(K) / static_cast<float>(Samples);
		BbFrame F{};
		bool bOk = Sample(Play, T, F);
		if (bOk)
		{
			bOk = F.n_actors >= 1 && F.n_actors <= BB_MAX_ACTORS && F.n_dives <= BB_MAX_DIVES;
		}
		if (bOk)
		{
			bOk = FMath::IsFinite(F.ball[0]) && FMath::IsFinite(F.ball[1]) && FMath::IsFinite(F.ball[2])
				&& FMath::Abs(F.ball[0]) < 2000.f && FMath::Abs(F.ball[1]) < 2000.f && FMath::Abs(F.ball[2]) < 2000.f;
		}
		for (uint32 I = 0; bOk && I < F.n_actors; ++I)
		{
			const BbActor& A = F.actors[I];
			bOk = FMath::IsFinite(A.pos[0]) && FMath::IsFinite(A.pos[1]) && FMath::IsFinite(A.pos[2]) && FMath::IsFinite(A.yaw)
				&& FMath::Abs(A.pos[0]) < 2000.f && FMath::Abs(A.pos[1]) < 2000.f && FMath::Abs(A.pos[2]) < 2000.f;
		}
		if (!bOk)
		{
			Why = FString::Printf(TEXT("its frame at %.2f s is missing or not sane (no actors, or a position that is not a number)"), T);
			FBbPlay Bad = MoveTemp(Play);
			Release(Bad);
			return FBbPlay();
		}
	}
	return Play;
}

void FBbSim::UseRecorded(const TArray<BbPlayer>& Roster, const BbPark* RecordedPark)
{
	Players.Reset();
	for (const BbPlayer& P : Roster)
	{
		if (P.batting_order) Players.Add(P.bat_agent, P);
		if (P.field_agent != MAX_uint16) Players.Add(P.field_agent, P);
	}
	if (RecordedPark)
	{
		ParkDesc = *RecordedPark;
	}
}

bool FBbSim::BoxScore(uint32 ThroughPlays, BbBoxScore& Out, bool bBeforePitch) const
{
	if (!Game || !FnBoxScore)
	{
		return false;
	}
	FScopeLock Lock(&GameLock);
	const auto Read = bBeforePitch && FnBoxBeforePitch ? FnBoxBeforePitch : FnBoxScore;
	return Read(Game, ThroughPlays, &Out) == 1;
}

bool FBbSim::Sample(const FBbPlay& Play, float T, BbFrame& Out) const
{
	return Play.bValid && FnSample(Play.Blob, Play.Len, T, &Out) == 1;
}

void FBbSim::Release(FBbPlay& Play) const
{
	if (Play.Blob && Play.bSimOwned && FnBlobFree)
	{
		FnBlobFree(Play.Blob, Play.Len);
	}
	Play = FBbPlay();
}
