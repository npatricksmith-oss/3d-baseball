// Run-time binding to the Rust sim core's C ABI (libbb_ffi.so).
#pragma once

#include "CoreMinimal.h"
#include "bb_ffi.h"
#include "BbPitchStream.h"
#include "BbLook.h"
#include "HAL/CriticalSection.h"

/** One pitch's timeline blob, owned by the sim library (bSimOwned) or by Storage; release it
 *  with FBbSim::Release. */
struct FBbPlay
{
	uint8* Blob = nullptr;
	size_t Len = 0;
	BbPlayInfo Info{};
	BbPlayInfo Before{};
	uint16 FirstBaseCaller = MAX_uint16;
	float FirstBaseCallS = -1.f;
	bool bValid = false;
	bool bSimOwned = true;
	TSharedPtr<TArray<uint8>> Storage;
	/** Identities at this pitch, after the managers' changes and before any lookahead. */
	TArray<BbPlayer> Roster;
	/** Resolve a slot on this pitch without changing the displayed pitch's roster. */
	const BbPlayer* Player(uint16 Agent) const
	{
		return Roster.FindByPredicate([Agent](const BbPlayer& P)
		{
			return (P.batting_order && P.bat_agent == Agent) || (P.field_agent != MAX_uint16 && P.field_agent == Agent);
		});
	}
	bool MatchesPlayer(uint16 Agent, const BbPlayer* Previous) const
	{
		const BbPlayer* Now = Player(Agent);
		return Previous && Now ? Previous->player_id == Now->player_id : !Previous && !Now;
	}
	/** Workload through this pitch, captured before the worker advances again. */
	int32 PitchesAfter = -1;
	/** A different player took the slot now batting, compared with the preceding pitch. */
	bool bNewBatter = false;
};

class FBbSim
{
public:
	~FBbSim();
	BbLook::FBbUniforms Uniforms;
	/** Load the library and start a game. False (with an error logged) if anything is missing. */
	bool Start(const FString& LibraryPath, uint64 Seed, BbLeague* League=nullptr, const TCHAR* ExhibitionArgs=nullptr);
	/** Mean conditions read once before the first pitch, if the library supplies them. */
	TOptional<BbWeather> Weather;
	/** Simulate the next pitch. Not valid once the game is over. Safe to call off the game thread. */
	FBbPlay Next();
	/** Build a playable FBbPlay from recorded FlatBuffer bytes (does not advance the sim). */
	FBbPlay LoadTimeline(const TArray<uint8>& Bytes) const;
	/** LoadTimeline plus the checks a recording must pass before it is played: the summary is
	 *  finite with a duration inside (0, MaxRecordedPlayS], and frames sampled across the whole
	 *  play (the first and the last included) all read back with a finite ball and between one
	 *  and BB_MAX_ACTORS finite actors. An empty or half-empty timeline, or one whose duration
	 *  would stall playback, comes back invalid with Why saying what is wrong. */
	FBbPlay LoadRecorded(const TArray<uint8>& Bytes, FString& Why) const;
	/** The summary checks of LoadRecorded alone (testable on a made-up summary). */
	static bool InfoSane(const BbPlayInfo& Info, FString& Why);
	/** The longest recorded play accepted, s. A real pitch with a home run's trot is under a minute. */
	static constexpr float MaxRecordedPlayS = 120.f;
	bool Sample(const FBbPlay& Play, float T, BbFrame& Out) const;
	void Release(FBbPlay& Play) const;
	/** Install a live or recorded pitch's identities on the display thread. */
	void UseRecorded(const TArray<BbPlayer>& Roster, const BbPark* RecordedPark);
	/** The box score of the pitches shown so far (the first ThroughPlays of the game), read by
	 *  the sim from its event log when asked. False if the library has no box score or the log
	 *  cannot be read. The worker runs a pitch ahead, which is why the count is passed: the
	 *  screen shows only what has happened on it. Safe beside a worker running Next(): it waits
	 *  for the pitch in hand. */
	bool BoxScore(uint32 ThroughPlays, BbBoxScore& Out, bool bBeforePitch = false) const;
	/** Display thread only. The worker captures the next roster separately. */
	bool ThrowsLeft(uint16 Agent) const { const auto* P = Player(Agent); return P && P->throws == 1; }
	FString FamilyName(uint16 Agent) const { const auto* P = Player(Agent); return P ? FString(UTF8_TO_TCHAR(P->family)) : FString(); }
	const BbPlayer* Player(uint16 Agent) const { return Players.Find(Agent); }
	/** The park the game is played in, as the physics has it. Read once at the start. */
	const BbPark& Park() const { return ParkDesc; }

private:
	void* Handle = nullptr;
	BbGame* Game = nullptr;
	FBbPitchStream PitchStream;
	BbGame* (*FnCreate)(uint64) = nullptr;
	int32 (*FnAdvance)(BbGame*, uint8**, size_t*) = nullptr;
	void (*FnBlobFree)(uint8*, size_t) = nullptr;
	void (*FnGameFree)(BbGame*) = nullptr;
	int32 (*FnInfo)(const uint8*, size_t, BbPlayInfo*) = nullptr;
	decltype(&bb_timeline_first_base_call) FnFirstBaseCall = nullptr;
	bool ReadInfo(FBbPlay& Play) const;
	int32 (*FnSample)(const uint8*, size_t, float, BbFrame*) = nullptr;
	decltype(&bb_game_player) FnPlayer = nullptr;
	decltype(&bb_game_pitch_count) FnPitchCount = nullptr;
	TArray<BbPlayer> ReadRoster() const;
	int32 (*FnBoxScore)(const BbGame*, uint32, BbBoxScore*) = nullptr;
	decltype(&bb_game_box_before_pitch) FnBoxBeforePitch = nullptr;
	/** Held while the game is stepped or read for the box score: the library's game handle is
	 *  not shared between threads. */
	mutable FCriticalSection GameLock;
	/** The players by both agent ids. */
	TMap<uint16, BbPlayer> Players;
	int32 (*FnPark)(const BbGame*, BbPark*) = nullptr;
	BbPark ParkDesc{};
};
