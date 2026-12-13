#pragma once

#include "CoreMinimal.h"
#include "ReferenceSkeleton.h"

/** Shared bind-pose axes for the hand, its glove and the wrist solver.
 * Local Z points to the middle knuckle and +X comes out of the palm.
 * With fingers up and palm forward, a left thumb points toward the
 * player's right (-X in figure space). The actor mirror acts last. */
struct FBbHandFrame
{
	FVector Palm;
	double ThumbSide;

	static FBbHandFrame FromRef(const FReferenceSkeleton& Ref, const TCHAR* Suffix,
		const FVector& Wrist, const FVector& Fingers, TFunctionRef<FVector(int32)> Position)
	{
		auto Bone = [&](const TCHAR* Name)
		{
			return Ref.FindBoneIndex(FName(*(FString(Name) + Suffix)));
		};
		const double Side = Suffix[1] == TEXT('l') ? 1.0 : -1.0;
		const int32 Index = Bone(TEXT("index_01")), Pinky = Bone(TEXT("pinky_01"));
		FVector Across = FVector::ZeroVector;
		if (Index != INDEX_NONE && Pinky != INDEX_NONE)
		{
			Across = Position(Index) - Position(Pinky);
		}
		else if (const int32 Thumb = Bone(TEXT("thumb_02")); Thumb != INDEX_NONE)
		{
			Across = Position(Thumb) - Wrist;
		}
		FVector Palm = (Across ^ Fingers) * Side;
		if (!Palm.Normalize())
		{
			// A reduced skeleton can omit all the lateral finger bones.
			FVector Other;
			Fingers.GetSafeNormal().FindBestAxisVectors(Palm, Other);
		}
		return { Palm, Side };
	}
};
