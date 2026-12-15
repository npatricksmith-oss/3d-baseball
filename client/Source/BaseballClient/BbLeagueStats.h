#pragma once

#include "CoreMinimal.h"
#include "Dom/JsonObject.h"

namespace BbOffice
{
// The keys match league.rs::stats. A table can reuse an existing line, for
// example a second batting view with advanced metrics or a left/right split.
struct StatTable
{
	FString Title;
	FString Line;
	FString DefaultSort;
	TArray<FString> Columns;
};

inline const TArray<StatTable> Tables={
	{"Batting","bat","PA",{"G","PA","AB","R","H","2B","3B","HR","RBI","BB","K","HBP","SF","AVG","OBP","SLG","OPS"}},
	{"Pitching","pit","K",{"G","W","L","IP","BF","H","R","HR","BB","K","HBP","P","RA9"}},
	{"Fielding","field","PLAYS",{"G","BIP","PLAYS"}}
};
inline const TArray<FString> Periods={"season","farm","post"};
inline const TMap<FString,int> Decimals={{"AVG",3},{"OBP",3},{"SLG",3},{"OPS",3},{"RA9",2}};

inline TSharedPtr<FJsonObject> Stat(const TSharedPtr<FJsonObject>& Player, int Period, int Category)
{
	auto Lines=Player->GetObjectField(Periods[Period]);
	const auto& Key=Tables[Category].Line;
	return Lines->HasField(Key) ? Lines->GetObjectField(Key) : nullptr;
}

inline FString FormatStat(const TSharedPtr<FJsonObject>& Line, const FString& Key)
{
	if (!Line->HasField(Key)) return TEXT("-");
	if (Key=="IP") return Line->GetStringField(Key);
	return FString::Printf(TEXT("%.*f"),Decimals.FindRef(Key),Line->GetNumberField(Key));
}

// Innings arrive as "7.1" for seven innings and one out. Decimal ordering
// works for comparison only. Leave all baseball arithmetic to the scorer.
inline double RankValue(const TSharedPtr<FJsonObject>& Line, const FString& Key)
{
	return Key=="IP" ? FCString::Atod(*Line->GetStringField(Key)) : Line->GetNumberField(Key);
}
}
