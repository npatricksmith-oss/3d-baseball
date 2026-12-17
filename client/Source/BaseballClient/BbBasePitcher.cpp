// A native skinned follower. The stock animation instance remains authoritative
// for release, the glove, running, replay scrubbing and all pose blends.
#include "BbFigure.h"
#include "Components/PoseableMeshComponent.h"
#include "Components/SkeletalMeshComponent.h"
#include "Engine/SkeletalMesh.h"
#include "Materials/MaterialInterface.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "ReferenceSkeleton.h"
#include "Rendering/SkeletalMeshRenderData.h"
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

static bool BaseLineupEnabled()
{
	static const bool bEnabled = FParse::Param(FCommandLine::Get(), TEXT("BbBaseLineup"));
	return bEnabled;
}

static bool BaseSkinEnabled()
{
	static const bool bEnabled = FParse::Param(FCommandLine::Get(), TEXT("BbBasePitcher"));
	return bEnabled || BaseLineupEnabled();
}

void UBbFigureShop::LoadBasePitcher()
{
	if (!BaseSkinEnabled()) return;
	// The 90 MB mesh took ~1.7 s to load on the first pitch, and the play stood still meanwhile.
	// Load it with the shop instead, before the first play starts.
	const double Start = FPlatformTime::Seconds();
	BaseMesh = LoadObject<USkeletalMesh>(nullptr, TEXT("/Game/BasePitcher/BASE05.BASE05"));
	BaseCloth = LoadObject<UMaterialInterface>(nullptr, TEXT("/Game/BasePitcher/M_Larks.M_Larks"));
	if (BaseLineupEnabled() || Uniforms.Club(0).IsLeague())
	{
		LineupCloth = LoadObject<UMaterialInterface>(nullptr, TEXT("/Game/BasePitcher/M_Lineup.M_Lineup"));
		if (!LineupCloth)
			UE_LOG(LogTemp, Error, TEXT("BB_BASE05 missing M_Lineup. Keeping legacy lineup."));
	}
	UE_LOG(LogTemp, Display, TEXT("BB_BASE05 loaded at level start in %.0f ms (mesh %s, cloth %s)"),
		1000.0 * (FPlatformTime::Seconds() - Start), BaseMesh ? TEXT("ok") : TEXT("missing"), BaseCloth ? TEXT("ok") : TEXT("missing"));
	if (BaseMesh && FParse::Param(FCommandLine::Get(), TEXT("BbPitchStrip")))
	{
		if (const auto* Data = BaseMesh->GetResourceForRendering())
			for (const auto& Level : Data->LODRenderData)
				UE_LOG(LogTemp, Display, TEXT("BB_BASE05 triangles=%d"), Level.GetTotalFaces());
	}
}

bool ABbFigure::InitBaseSkin()
{
	const double Start = FPlatformTime::Seconds();
	USkeletalMeshComponent* Driver = GetSkeletalMeshComponent();
	USkeletalMesh* Asset = Shop->BasePitcherMesh();
	UMaterialInterface* Cloth = Shop->BasePitcherCloth();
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

	if (Shop->BaseLineupCloth())
	{
		LineupPaint = UMaterialInstanceDynamic::Create(Shop->BaseLineupCloth(), this);
		// Project the imported bind vertices onto the figure's own axes.
		auto AxisColor = [&](FVector Direction)
		{
			const FVector V = ToFigure.UnrotateVector(Direction);
			return FLinearColor(float(V.X), float(V.Y), float(V.Z));
		};
		LineupPaint->SetVectorParameterValue(TEXT("BindX"), AxisColor(FVector(1, 0, 0)));
		LineupPaint->SetVectorParameterValue(TEXT("BindY"), AxisColor(FVector(0, 1, 0)));
		LineupPaint->SetVectorParameterValue(TEXT("BindZ"), AxisColor(FVector(0, 0, 1)));
		DressBaseLineup();
	}

	BaseSkin = NewObject<UPoseableMeshComponent>(this);
	BaseSkin->SetupAttachment(Driver);
	// The hidden mannequin supplies the pose, but its LOD thresholds are unrelated.
	BaseSkin->bSyncAttachParentLOD = false;
	BaseSkin->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	BaseSkin->SetSkinnedAssetAndUpdate(Asset, true);
	BaseSkin->SetMaterial(0, Cloth);
	// import_base.py already allows for the stride along the skin's local Y.
	BaseSkin->SetBoundsScale(1.2f);
	BaseSkin->RegisterComponent();
	BaseSkin->AddTickPrerequisiteComponent(Driver);
	Driver->RegisterOnBoneTransformsFinalizedDelegate(
		FOnBoneTransformsFinalizedMultiCast::FDelegate::CreateUObject(this, &ABbFigure::SyncBaseSkin));
	UE_LOG(LogTemp, Display, TEXT("BB_BASE05 ready: %d joints in %.0f ms"), BbBase::Count, 1000.0 * (FPlatformTime::Seconds() - Start));
	return true;
}

void ABbFigure::SetBaseModel(EBbBaseModel Model)
{
	if (!Shop || !BaseSkinEnabled()) return;
	// Keep the pitcher's special motion, but only exhibitions wear the baked Larks atlas.
	const bool bLeague = Shop->Club(Side).IsLeague();
	if ((Model == EBbBaseModel::Lineup && !BaseLineupEnabled()) ||
		((Model == EBbBaseModel::Lineup || bLeague) && !Shop->BaseLineupCloth()))
		Model = EBbBaseModel::Legacy;
	if (Model == BaseModel) return;
	if (Model != EBbBaseModel::Legacy && !BaseSkin)
	{
		if (bBaseTried) return;
		bBaseTried = true;
		if (!InitBaseSkin())
		{
			UE_LOG(LogTemp, Error, TEXT("BB_BASE05 missing asset or invalid bind. Keeping legacy figure."));
			return;
		}
	}
	BaseModel = Model;
	BaseWeight = 0.f;
	bBaseBall = false;
	BaseHeldBall.Reset();
	const bool bVisible = BaseModel != EBbBaseModel::Legacy;
	if (bVisible)
		BaseSkin->SetMaterial(0, IsBasePitcher() && !bLeague ? Shop->BasePitcherCloth() : LineupPaint.Get());
	BaseSkin->SetVisibility(bVisible);
	// Only the pitch strip audit requires the unreduced mesh (one-based LOD).
	if (FParse::Param(FCommandLine::Get(), TEXT("BbPitchStrip")))
		BaseSkin->SetForcedLOD(IsBasePitcher() ? 1 : 0);
	ApplyKit();
	if (bVisible) SyncBaseSkin();
}

void ABbFigure::NoteBaseBall(const FVector& World, AActor* InBall)
{
	if (!IsBasePitcher()) return;
	// In the skin's own space, where the follower places the joints (its -1 X scale for a
	// left-hander undoes the actor's mirror).
	BaseBall = BaseSkin->GetComponentTransform().InverseTransformPosition(World);
	BaseHeldBall = InBall;
	bBaseBall = true;
}

void ABbFigure::SyncBaseSkin()
{
	if (BaseModel == EBbBaseModel::Legacy) return;
	static const bool bLogLOD = FParse::Param(FCommandLine::Get(), TEXT("BbStagingLog"));
	if (bLogLOD)
		UE_LOG(LogTemp, Display, TEXT("BB_BASE05 lod=%d screen=%.3f"), BaseSkin->GetPredictedLODLevel(),
			2.f * FMath::Sqrt(BaseSkin->MaxDistanceFactor));
	const auto& CS = GetSkeletalMeshComponent()->GetComponentSpaceTransforms();
	for (int32 Index : DriverIndices)
		if (Index != INDEX_NONE && !CS.IsValidIndex(Index)) return;
	// Undo actor mirroring on the skin and reflect the motion instead so the
	// lettering remains legible for both throwing and batting sides.
	const FVector Scale(bMirrored ? -1. : 1., 1., 1.);
	if (!BaseSkin->GetRelativeScale3D().Equals(Scale)) BaseSkin->SetRelativeScale3D(Scale);
	// The pose as the driver has it (a left-hander's is the right-handed motion), then the
	// hands of the delivery, then the mirror: the preview (art/pitcher/sample.h) makes its
	// hands with the same BbBase::DeliveryHands, and mirror_test checks BbBase::Mirror.
	auto Point = [&](int32 I) { return CS[DriverIndices[I]].GetLocation(); };
	auto Turn = [&](int32 I) { return CS[DriverIndices[I]].GetRotation() * DriverBind[I].GetRotation().Inverse(); };
	BbBase::Pose S;
	S.Pelvis = Point(1);
	S.Hip = Turn(1);
	S.Chest = Turn(6);
	S.Head = Turn(9);
	// The glove hand as drawn is the left unless he throws left; the driver's is the other
	// one when he is shown in a mirror.
	const int32 GloveSide = (bThrowsLeft ? 1 : 0) ^ (bMirrored ? 1 : 0);
	for (int32 Sd = 0; Sd < 2; ++Sd)
	{
		const int32 I = 10 + Sd * 12;
		S.Shoulder[Sd] = Point(I+1);
		S.Elbow[Sd] = Point(I+2);
		S.Wrist[Sd] = Point(I+3);
		S.Knee[Sd] = Point(I+5);
		S.Ankle[Sd] = Point(I+6);
		S.Foot[Sd] = Turn(I+6);
		S.Grip[Sd] = Sd == GloveSide ? BaseClose : BaseCurl;
	}
	// The delivery is right-handed in the driver (side 1 throws).
	if (IsBasePitcher() && BaseWeight > 0.f && GloveSide == 0) BbBase::DeliveryHands(S, BaseT, BaseWeight);
	if (bMirrored) S = BbBase::Mirror(S);
	FVector Bind[BbBase::Count];
	BbBase::Joint J[BbBase::Count];
	for (int32 I = 0; I < BbBase::Count; ++I) Bind[I] = BaseBind[I].GetLocation();
	BbBase::Retarget(Bind, S, J);
	const bool bLineup = BaseModel == EBbBaseModel::Lineup;
	if (bLineup && WearsHelmet())
	{
		// The driver's helmet and cage follow its head socket, with eyes 9 cm
		// above it. BASE's eyes are 3.5 cm above its head pivot. Centre the
		// face inside that kit, including when the cage is tossed away.
		FVector Socket = Point(9);
		if (bMirrored) Socket.X = -Socket.X;
		J[9].P = Socket + S.Head.RotateVector(FVector(0, -1.5, 5.5));
	}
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
		// Keep the socket-driven hands for bat contact, glove and exchanges.
		// The grip, curl and thumb inherit the collapsed wrist. Skip those
		// children to avoid converting through a zero-scale parent.
		if (bLineup && ((I >= 19 && I <= 21) || I >= 31)) continue;
		const bool bSocketHand = bLineup && (I == 13 || I == 25);
		const FTransform Bone(J[I].R * BaseBind[I].GetRotation(), J[I].P,
			bSocketHand ? FVector::ZeroVector : FVector::OneVector);
		BaseSkin->SetBoneTransformByName(BbBase::Names[I], Bone, EBoneSpaces::ComponentSpace);
	}
	// The old figure's hand holds the ball 9 cm from the wrist; BASE's longer fingers close
	// on it 11.9 cm out (review of PR 7, P2-3: drawn on the old grip it sat 1.75 cm inside
	// his palm and thumb at release). Draw it in his fingers, as the preview has it. The sim's
	// release point is unchanged: the ball leaves from there the frame after.
	const FVector OldGrip = BaseBall;
	if (bBaseBall)
	{
		const int32 Throw = bThrowsLeft ? 0 : 1;
		const int32 H = 13 + 12 * Throw;
		BaseBall = J[H].P + J[H].R.RotateVector(BbBase::GripOffset(Throw));
		if (AActor* Held = BaseHeldBall.Get())
		{
			Held->SetActorLocation(BaseSkin->GetComponentTransform().TransformPosition(BaseBall));
		}
	}
	static const bool bAudit = FParse::Param(FCommandLine::Get(), TEXT("BbPitchStrip"));
	if (bAudit && IsBasePitcher())
	{
		double Error = 0.;
		for (int32 I : {12,13,15,16,24,25,27,28})
		{
			const FVector Actual = BaseSkin->GetBoneTransformByName(BbBase::Names[I], EBoneSpaces::ComponentSpace).GetLocation();
			Error = FMath::Max(Error, FVector::Dist(Actual, J[I].P));
		}
		UE_LOG(LogTemp, Display, TEXT("BB_BASE05 anchors_cm=%.5f"), Error);
		// What the game draws, for art/pitcher/audit.py --game: once the bind, then each
		// delivery sample's joints (as the preview's wind.bin has them: x y z qx qy qz qw) and
		// the ball where it is drawn in his hand (none after it goes), in the skin's space.
		static bool bBindLogged = false;
		if (!bBindLogged)
		{
			bBindLogged = true;
			FString Line;
			for (const FVector& P : Bind) Line += FString::Printf(TEXT(" %.4f %.4f %.4f"), P.X, P.Y, P.Z);
			UE_LOG(LogTemp, Display, TEXT("BB_BASE05 bind%s"), *Line);
		}
		static float LoggedT = 1e9f;
		if (BaseWeight > 0.f && BaseT != LoggedT)
		{
			LoggedT = BaseT;
			FString Line;
			for (const BbBase::Joint& Joint : J)
				Line += FString::Printf(TEXT(" %.4f %.4f %.4f %.6f %.6f %.6f %.6f"), Joint.P.X, Joint.P.Y, Joint.P.Z, Joint.R.X, Joint.R.Y, Joint.R.Z, Joint.R.W);
			auto Text = [&](const FVector& P) { return bBaseBall ? FString::Printf(TEXT("%.4f,%.4f,%.4f"), P.X, P.Y, P.Z) : FString(TEXT("none")); };
			UE_LOG(LogTemp, Display, TEXT("BB_BASE05 pose t=%.3f left=%d shown=%.2f ball=%s old_grip=%s j=%s"), BaseT, bThrowsLeft ? 1 : 0, BaseWeight, *Text(BaseBall), *Text(OldGrip), *Line);
		}
	}
	bBaseBall = false;
	BaseHeldBall.Reset();
}
