// A native skinned follower. The stock animation instance remains authoritative
// for release, the glove, running, replay scrubbing and all pose blends.
#include "BbFigure.h"
#include "Components/PoseableMeshComponent.h"
#include "Components/SkeletalMeshComponent.h"
#include "Engine/SkeletalMesh.h"
#include "Materials/MaterialInterface.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "ReferenceSkeleton.h"
// The turn seen in a mirror across X, for BbBase::Mirror.
static FQuat MirrorX(const FQuat& Q) { return FQuat(Q.X, -Q.Y, -Q.Z, Q.W); }
#include "BbBaseRetarget.inl"

namespace BbBase
{
static const FName Names[] = {
	TEXT("root"), TEXT("pelvis"), TEXT("spine_01"), TEXT("spine_02"), TEXT("spine_03"),
	TEXT("spine_04"), TEXT("spine_05"), TEXT("neck_01"), TEXT("neck_02"), TEXT("head"),
	TEXT("clavicle_l"), TEXT("upperarm_l"), TEXT("lowerarm_l"), TEXT("hand_l"), TEXT("thigh_l"),
	TEXT("calf_l"), TEXT("foot_l"), TEXT("elbow_l"), TEXT("knee_l"), TEXT("grip_l"), TEXT("curl_l"), TEXT("thumb_l"),
	TEXT("clavicle_r"), TEXT("upperarm_r"), TEXT("lowerarm_r"), TEXT("hand_r"), TEXT("thigh_r"),
	TEXT("calf_r"), TEXT("foot_r"), TEXT("elbow_r"), TEXT("knee_r"), TEXT("grip_r"), TEXT("curl_r"), TEXT("thumb_r")
};
static_assert(UE_ARRAY_COUNT(Names) == Count);

static FTransform BindAt(const FReferenceSkeleton& Ref, int32 I)
{
	FTransform T = Ref.GetRefBonePose()[I];
	while ((I = Ref.GetParentIndex(I)) != INDEX_NONE)
		T *= Ref.GetRefBonePose()[I];
	return T;
}
}

bool ABbFigure::InitBasePitcher()
{
	USkeletalMeshComponent* Driver = GetSkeletalMeshComponent();
	USkeletalMesh* Asset = LoadObject<USkeletalMesh>(nullptr, TEXT("/Game/BasePitcher/BASE05.BASE05"));
	UMaterialInterface* Cloth = LoadObject<UMaterialInterface>(nullptr, TEXT("/Game/BasePitcher/M_Larks.M_Larks"));
	if (!Asset || !Cloth || !Driver->GetSkeletalMeshAsset()) return false;
	const auto& Ref = Asset->GetRefSkeleton();
	const auto& Source = Driver->GetSkeletalMeshAsset()->GetRefSkeleton();
	for (int32 I = 0; I < BbBase::Count; ++I)
	{
		const int32 Target = Ref.FindBoneIndex(BbBase::Names[I]);
		if (Target == INDEX_NONE) return false;
		BaseBind.Add(BbBase::BindAt(Ref, Target));
		const int32 Index = Source.FindBoneIndex(BbBase::Names[I]);
		if (Index == INDEX_NONE && (I < 10 || (I-10)%12 < 7)) return false;
		DriverIndices.Add(Index);
		DriverBind.Add(Index == INDEX_NONE ? FTransform::Identity : BbBase::BindAt(Source, Index));
	}
	// Reject a non-centimetre or reflected import before hiding any legacy part.
	const FVector Across = BaseBind[11].GetLocation() - BaseBind[23].GetLocation();
	const FVector Up = BaseBind[9].GetLocation() - BaseBind[0].GetLocation();
	if (FMath::Abs(Across.Size()-39.6) > 1. || FMath::Abs(Up.Size()-172.76) > 2.) return false;
	// Pelvis is 4 mm behind the origin, head 46 mm in front.
	const FVector Axis = (BaseBind[1].GetLocation()-BaseBind[0].GetLocation()) + Up*(4./46.);
	const FQuat ToFigure = FRotationMatrix::MakeFromZX(Axis, Across).ToQuat().Inverse();
	for (FTransform& T : BaseBind) T *= FTransform(ToFigure);
	if (BaseBind[19].GetLocation().Y < 3.) return false;

	BaseSkin = NewObject<UPoseableMeshComponent>(this);
	BaseSkin->SetupAttachment(Driver);
	BaseSkin->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	BaseSkin->SetSkinnedAssetAndUpdate(Asset, true);
	BaseSkin->SetMaterial(0, Cloth);
	BaseSkin->SetBoundsScale(2.5f);
	BaseSkin->RegisterComponent();
	BaseSkin->AddTickPrerequisiteComponent(Driver);
	Driver->RegisterOnBoneTransformsFinalizedDelegate(
		FOnBoneTransformsFinalizedMultiCast::FDelegate::CreateUObject(this, &ABbFigure::SyncBasePitcher));
	UE_LOG(LogTemp, Display, TEXT("BB_BASE05 ready: %d joints"), BbBase::Count);
	return true;
}

void ABbFigure::SetBasePitcher(bool bPitcher)
{
	static const bool bEnabled = FParse::Param(FCommandLine::Get(), TEXT("BbBasePitcher"));
	if (!bEnabled || !Shop) return;
	if (bPitcher && !bBaseTried)
	{
		bBaseTried = true;
		if (!InitBasePitcher())
			UE_LOG(LogTemp, Error, TEXT("BB_BASE05 missing asset or invalid bind. Keeping legacy figure."));
	}
	if (!BaseSkin || bPitcher == bBaseActive) return;
	bBaseActive = bPitcher;
	BaseSkin->SetVisibility(bBaseActive);
	ApplyKit();
	if (bBaseActive) SyncBasePitcher();
}

void ABbFigure::SyncBasePitcher()
{
	if (!bBaseActive || !BaseSkin) return;
	const auto& CS = GetSkeletalMeshComponent()->GetComponentSpaceTransforms();
	for (int32 Index : DriverIndices)
		if (Index != INDEX_NONE && !CS.IsValidIndex(Index)) return;
	// Undo actor mirroring on the skin and reflect the motion instead so the
	// stitched name and number remain legible for a left-handed pitcher.
	const FVector Scale(bMirrored ? -1. : 1., 1., 1.);
	if (!BaseSkin->GetRelativeScale3D().Equals(Scale)) BaseSkin->SetRelativeScale3D(Scale);
	auto Point = [&](int32 I)
	{
		FVector P = CS[DriverIndices[I]].GetLocation();
		if (bMirrored) P.X *= -1.;
		return P;
	};
	auto Turn = [&](int32 I)
	{
		FQuat Q = CS[DriverIndices[I]].GetRotation() * DriverBind[I].GetRotation().Inverse();
		return bMirrored ? FQuat(Q.X, -Q.Y, -Q.Z, Q.W) : Q;
	};
	BbBase::Pose S;
	S.Pelvis = Point(1);
	S.Hip = Turn(1);
	S.Chest = Turn(6);
	S.Head = Turn(9);
	for (int32 SideIndex = 0; SideIndex < 2; ++SideIndex)
	{
		const int32 Src = bMirrored ? 1-SideIndex : SideIndex;
		const int32 I = 10 + Src * 12;
		S.Shoulder[SideIndex] = Point(I+1);
		S.Elbow[SideIndex] = Point(I+2);
		S.Wrist[SideIndex] = Point(I+3);
		S.Knee[SideIndex] = Point(I+5);
		S.Ankle[SideIndex] = Point(I+6);
		S.Foot[SideIndex] = Turn(I+6);
		S.Grip[SideIndex] = (SideIndex == int32(bThrowsLeft)) ? BaseClose : BaseCurl;
	}
	FVector Bind[BbBase::Count];
	BbBase::Joint J[BbBase::Count];
	for (int32 I = 0; I < BbBase::Count; ++I) Bind[I] = BaseBind[I].GetLocation();
	BbBase::Retarget(Bind, S, J);
	for (const BbBase::Joint& Joint : J)
	{
		if (Joint.P.ContainsNaN() || !Joint.R.IsNormalized())
		{
			UE_LOG(LogTemp, Error, TEXT("BB_BASE05 invalid pose"));
			return;
		}
	}
	for (int32 I = 0; I < BbBase::Count; ++I)
	{
		const FTransform Bone(J[I].R * BaseBind[I].GetRotation(), J[I].P);
		BaseSkin->SetBoneTransformByName(BbBase::Names[I], Bone, EBoneSpaces::ComponentSpace);
	}
	static const bool bAudit = FParse::Param(FCommandLine::Get(), TEXT("BbPitchStrip"));
	if (bAudit)
	{
		double Error = 0.;
		for (int32 I : {12,13,15,16,24,25,27,28})
		{
			const FVector Actual = BaseSkin->GetBoneTransformByName(BbBase::Names[I], EBoneSpaces::ComponentSpace).GetLocation();
			Error = FMath::Max(Error, FVector::Dist(Actual, J[I].P));
		}
		UE_LOG(LogTemp, Display, TEXT("BB_BASE05 anchors_cm=%.5f"), Error);
	}
}
