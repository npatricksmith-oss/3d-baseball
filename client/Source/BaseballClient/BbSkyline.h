#pragma once

#include "CoreMinimal.h"

/** Unreal world coordinates, cm. The horizontal axis runs from home through second. */
struct FBbSkylineFrame
{
	FVector Home;
	FVector ToCenter;
};

namespace BbSkyline
{
	/** Temporary preview selector. INDEX_NONE leaves the park untouched. */
	int32 PreviewClub();
	void Build(UWorld* World, AActor* Owner, int32 ClubId, const FBbSkylineFrame& Frame);
}
