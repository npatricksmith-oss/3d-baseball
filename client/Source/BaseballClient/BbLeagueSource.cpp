#include "BbLeagueSource.h"
#include "BbSim.h"
#include "HAL/PlatformProcess.h"
#include "Serialization/JsonSerializer.h"

static TSharedPtr<FJsonObject> LeagueError(const FString& Why)
{
	auto Doc = MakeShared<FJsonObject>();
	Doc->SetStringField(TEXT("error"), Why);
	return Doc;
}

FBbLeagueSource::~FBbLeagueSource()
{
	if (Handle) Close(Handle);
	if (Library) FPlatformProcess::FreeDllHandle(Library);
}

TSharedPtr<FJsonObject> FBbLeagueSource::Open(const FString& Path, int32 Viewer, bool ReadOnly)
{
	if (Path.IsEmpty()) return LeagueError(TEXT("Supply a league save with -BbLeague=/path/to/save.bbl"));
	if (Viewer < 0 || Viewer > MAX_uint16) return LeagueError(TEXT("Invalid scouting club"));
	Lib = FPaths::ConvertRelativePathToFull(FPaths::Combine(FPaths::ProjectDir(), TEXT("../sim/target/release/libbb_ffi.so")));
	Library = FPlatformProcess::GetDllHandle(*Lib);
	if (!Library) return LeagueError(TEXT("Could not load ") + Lib);
	auto Sym = [this](const TCHAR* Name) { return FPlatformProcess::GetDllExport(Library, Name); };
	auto Version = reinterpret_cast<decltype(&bb_abi_version)>(Sym(TEXT("bb_abi_version")));
	auto Read = reinterpret_cast<decltype(&bb_league_open)>(Sym(ReadOnly ? TEXT("bb_league_open") : TEXT("bb_league_manage")));
	Send = reinterpret_cast<decltype(Send)>(Sym(TEXT("bb_league_command")));
	ReadBox = reinterpret_cast<decltype(ReadBox)>(Sym(TEXT("bb_league_box")));
	ReadPlayer = reinterpret_cast<decltype(ReadPlayer)>(Sym(TEXT("bb_league_player")));
	Close = reinterpret_cast<decltype(Close)>(Sym(TEXT("bb_league_close")));
	Free = reinterpret_cast<decltype(Free)>(Sym(TEXT("bb_blob_free")));
	if (!Version || Version() != BB_ABI_VERSION || !Send || !Read || !ReadBox || !ReadPlayer || !Close || !Free)
	{
		return LeagueError(TEXT("Rebuild bb_ffi and the client from the same checkout."));
	}
	uint8* Bytes = nullptr;
	size_t Size = 0;
	Handle = Read(TCHAR_TO_UTF8(*Path), Viewer, &Bytes, &Size);
	return Decode(Bytes, Size);
}

TSharedPtr<FJsonObject> FBbLeagueSource::Command(const FString& Request)
{
	uint8* Bytes = nullptr;
	size_t Size = 0;
	Send(Handle, TCHAR_TO_UTF8(*Request), &Bytes, &Size);
	return Decode(Bytes, Size);
}

bool FBbLeagueSource::StartPlayback(FBbSim& Sim)
{
	if (!Sim.Start(Lib, 0, Handle)) return false;
	Close(Handle);
	Handle = nullptr;
	return true;
}

TSharedPtr<FJsonObject> FBbLeagueSource::Box(uint32 Id)
{
	uint8* Bytes = nullptr;
	size_t Size = 0;
	ReadBox(Handle, Id, &Bytes, &Size);
	return Decode(Bytes, Size);
}

TSharedPtr<FJsonObject> FBbLeagueSource::PlayerStats(uint32 Id)
{
	uint8* Bytes = nullptr;
	size_t Size = 0;
	ReadPlayer(Handle, Id, &Bytes, &Size);
	return Decode(Bytes, Size);
}

TSharedPtr<FJsonObject> FBbLeagueSource::Decode(uint8* Bytes, size_t Size)
{
	TSharedPtr<FJsonObject> Doc;
	if (Bytes && Size < MAX_int32)
	{
		const FUTF8ToTCHAR Converted(reinterpret_cast<ANSICHAR*>(Bytes), static_cast<int32>(Size));
		auto Reader = TJsonReaderFactory<>::Create(FString(Converted.Length(), Converted.Get()));
		if (!FJsonSerializer::Deserialize(Reader, Doc)) Doc.Reset();
	}
	Free(Bytes, Size);
	if (!Doc || (!Doc->HasField(TEXT("error")) && Doc->GetIntegerField(TEXT("schema")) != 1))
	{
		return LeagueError(TEXT("Unreadable league response. Rebuild bb_ffi and the client together."));
	}
	return Doc;
}
