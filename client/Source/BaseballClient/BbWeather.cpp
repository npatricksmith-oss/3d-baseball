#include "BbWeather.h"
#include "BbGameMode.h"
#include "Engine/Canvas.h"
#include "Engine/World.h"

void ABbHUD::SetWeather(const BbWeather& Conditions)
{
	bRain = Conditions.rain != 0;
	WeatherLine = FString::Printf(TEXT("%d°F   "), Conditions.temperature_f);
	if (Conditions.wind_mph)
		WeatherLine += FString::Printf(TEXT("%d mph "), Conditions.wind_mph);
	WeatherLine += ANSI_TO_TCHAR(BbWeatherHud::Wind(Conditions.wind_mph, Conditions.wind_toward_deg));
	if (bRain) WeatherLine += TEXT("   rain");
	if (Conditions.elevation_ft >= 3000)
		WeatherLine += FString::Printf(TEXT("   %d ft"), Conditions.elevation_ft);
}

void ABbHUD::DrawRain(float S)
{
	// A fixed number of translucent streaks behind the score and captions.
	// Repeat the same starting positions every frame, with nearer drops falling faster.
	FRandomStream Drops(103);
	const float Time = GetWorld()->GetTimeSeconds();
	for (int32 I = 0; I < 128; ++I)
	{
		const float Depth = Drops.FRand();
		const float Length = (8.f + 12.f * Depth) * S;
		const float X = Drops.FRand() * Canvas->ClipX;
		const float Y = FMath::Frac(Drops.FRand() + Time * (0.75f + Depth)) * (Canvas->ClipY + Length) - Length;
		DrawRect(FLinearColor(0.76f, 0.87f, 1.f, 0.23f + 0.24f * Depth), X, Y, S, Length);
	}
}
