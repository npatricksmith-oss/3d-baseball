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
	{"Fielding","field","PLAYS",{"G","BIP","PLAYS"}},
	// The stats engine's numbers (league_stats.rs): a second batting and pitching view.
	{"Adv. batting","batAdv","WAR",{"G","PA","OPS+","wRC+","wOBA","ISO","BABIP","K%","BB%","wRAA","BsR","EV","HH%","WAR"}},
	{"Adv. pitching","pitAdv","WAR",{"G","IP","ERA","ERA+","FIP","WHIP","K/9","BB/9","HR/9","K%","BB%","oAVG","WAR"}}
};
// A view after the player tables: one row for each club (`Teams[i].stats`).
inline const int ClubView=Tables.Num();
inline const TArray<FString> ClubColumns={"G","R","RA","HR","OPS","OPS+","wRC+","ERA","ERA+","FIP","DER","bWAR","pWAR","WAR"};
// Statistics where the lowest value is the best. A column of these sorts from low to high first.
inline const TSet<FString> LowIsBest={"RA9","RA","ERA","FIP","WHIP","BB/9","HR/9","oAVG"};
inline const TArray<FString> Periods={"season","farm","post"};
inline const TMap<FString,int> Decimals={{"AVG",3},{"OBP",3},{"SLG",3},{"OPS",3},{"RA9",2},
	{"OPS+",0},{"wRC+",0},{"ERA+",0},{"wOBA",3},{"ISO",3},{"BABIP",3},{"K%",1},{"BB%",1},{"wRAA",1},{"BsR",1},{"EV",1},{"HH%",1},
	{"WAR",1},{"bWAR",1},{"pWAR",1},{"ERA",2},{"FIP",2},{"WHIP",2},{"K/9",1},{"BB/9",1},{"HR/9",2},{"oAVG",3},{"DER",3}};

inline TSharedPtr<FJsonObject> Stat(const TSharedPtr<FJsonObject>& Player, int Period, int Category)
{
	auto Lines=Player->GetObjectField(Periods[Period]);
	const auto& Key=Tables[Category].Line;
	return Lines->HasField(Key) ? Lines->GetObjectField(Key) : nullptr;
}

// A statistic that is the text "inf" (ERA+ of a pitcher who allowed no earned run) prints as
// it is and ranks best (or worst, for a low-is-best column); one the engine leaves out prints a dash.
inline bool IsText(const TSharedPtr<FJsonObject>& Line, const FString& Key)
{
	return Line->HasTypedField<EJson::String>(Key);
}

inline FString FormatStat(const TSharedPtr<FJsonObject>& Line, const FString& Key)
{
	if (!Line->HasField(Key)) return TEXT("-");
	if (IsText(Line,Key)) return Line->GetStringField(Key);
	return FString::Printf(TEXT("%.*f"),Decimals.FindRef(Key),Line->GetNumberField(Key));
}

// Innings arrive as "7.1" for seven innings and one out. Decimal ordering
// works for comparison only. Leave all baseball arithmetic to the scorer.
inline double RankValue(const TSharedPtr<FJsonObject>& Line, const FString& Key)
{
	if (!IsText(Line,Key)) return Line->GetNumberField(Key);
	const FString Text=Line->GetStringField(Key);
	if (Text=="inf") return MAX_dbl;
	if (Text=="-inf") return -MAX_dbl;
	return FCString::Atod(*Text);
}
}
