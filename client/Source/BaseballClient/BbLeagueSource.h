#pragma once

#include "CoreMinimal.h"
#include "Dom/JsonObject.h"
#include "bb_ffi.h"

// The widget starts a single worker query at a time. The worker keeps this object
// alive even if the widget closes while the league is rebuilding its standings.
class FBbLeagueSource
{
public:
	~FBbLeagueSource();
	TSharedPtr<FJsonObject> Open(const FString& Path, int32 Viewer, bool ReadOnly);
	TSharedPtr<FJsonObject> Command(const FString& Request);
	bool StartPlayback(class FBbSim& Sim);
	TSharedPtr<FJsonObject> Box(uint32 Id);
	TSharedPtr<FJsonObject> PlayerStats(uint32 Id);

private:
	FString Lib;
	decltype(&bb_league_command) Send = nullptr;
	void* Library = nullptr;
	BbLeague* Handle = nullptr;
	decltype(&bb_league_box) ReadBox = nullptr;
	decltype(&bb_league_player) ReadPlayer = nullptr;
	decltype(&bb_blob_free) Free = nullptr;
	decltype(&bb_league_close) Close = nullptr;
	TSharedPtr<FJsonObject> Decode(uint8* Bytes, size_t Size);
};
