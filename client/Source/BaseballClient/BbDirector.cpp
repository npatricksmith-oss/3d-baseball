#include "BbDirector.h"
#include "BbBaseMap.h"
#include "BbDeliveryLeads.h"
#include "BbOutfieldView.h"
#include <limits>
#include "BbFigure.h"
#include "BbFrame.h"
#include "BbPark.h"
#include "BbPose.h"
#include "BbGameMode.h"
#include "BbSavePlay.h"
#include "Animation/AnimSequence.h"
#include "Engine/GameViewportClient.h"
#include "Framework/Application/SlateApplication.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Input/SMultiLineEditableTextBox.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/SOverlay.h"
#include "Widgets/Text/STextBlock.h"
#include "Animation/SkeletalMeshActor.h"
#include "Animation/Skeleton.h"
#include "Async/Async.h"
#include "Camera/CameraActor.h"
#include "Camera/CameraComponent.h"
#include "Camera/PlayerCameraManager.h"
#include "Components/DirectionalLightComponent.h"
#include "Components/SkyAtmosphereComponent.h"
#include "Components/SkyLightComponent.h"
#include "Components/SkeletalMeshComponent.h"
#include "ProceduralMeshComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/SkeletalMesh.h"
#include "Engine/DirectionalLight.h"
#include "Engine/ExponentialHeightFog.h"
#include "Engine/SkyLight.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "Engine/World.h"
#include "GameFramework/PlayerController.h"
#include "InputCoreTypes.h"
#include "HAL/PlatformMemory.h"
#include "Kismet/GameplayStatics.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/Material.h"
#include "Materials/MaterialExpressionConstant2Vector.h"
#include "Materials/MaterialExpressionDistance.h"
#include "Materials/MaterialExpressionDivide.h"
#include "Materials/MaterialExpressionMultiply.h"
#include "Materials/MaterialExpressionOneMinus.h"
#include "Materials/MaterialExpressionSaturate.h"
#include "Materials/MaterialExpressionTextureCoordinate.h"
#include "Materials/MaterialExpressionVertexColor.h"
#include "Materials/MaterialExpressionVectorParameter.h"
#include "HAL/FileManager.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "UnrealClient.h"

DEFINE_LOG_CATEGORY_STATIC(LogBb, Log, All);

using BbFrameConv::ToUE;

namespace
{
	const int32 MaxActors = BB_MAX_ACTORS;
	constexpr double OnDeckClearanceM = 1.5;

#if !UE_BUILD_SHIPPING
	bool AtPinchRunnerEntrance(int32 Team, const FVector2D& OffsetFromDoor)
	{
		return OffsetFromDoor.Equals(FVector2D(Team ? -3.0 : 3.0, 0.0), 0.01);
	}
#endif

	bool IsOutfielder(uint16 Agent)
	{
		const int32 Position = Agent & 0x7F;
		return (Agent & 0x80) != 0 && Position >= 7 && Position <= 9;
	}

	/** Where an Unreal-frame figure at Foot looks to face the plate. */
	float YawToPlate(const FVector& Foot)
	{
		return (ToUE(0, 0.3, 0) - Foot).Rotation().Yaw;
	}

	/** Starts a clip on a figure from its beginning (the figure's animation instance stays
	 *  the one that can lay a coded pose over the clip, BbPose.h). */
	void PlayClip(USkeletalMeshComponent* C, UAnimSequence* Clip, bool bLoop)
	{
		C->SetAnimation(Clip);
		C->Play(bLoop);
	}

	/** At first the batter can run through. The 0.5 m proximity check can precede his
	 *  touch, so keep a delay there. SafePlayS is the window for a throw to first. */
	const float FirstSafeDelayS = 0.3f, SafePlayS = 1.2f;
	/** Where the catcher takes a pitch, from the rear point of the plate, m (the sim ends a
	 *  taken pitch there), and where he holds his mitt for a target. */
	const float MittPlaneY = -1.2f;
	const float MittTargetZ = 0.55f;

	/** A bone's place in the clip's component space at Time, cm (its parents composed). */
	FVector ClipBoneAt(const UAnimSequence* Clip, const FReferenceSkeleton& Ref, int32 Bone, double Time)
	{
		FTransform T = FTransform::Identity;
		for (int32 B = Bone; B != INDEX_NONE; B = Ref.GetParentIndex(B))
		{
			FTransform Local;
			Clip->GetBoneTransform(Local, FSkeletonPoseBoneIndex(B), FAnimExtractContext(Time), false);
			T = T * Local;
		}
		return T.GetLocation();
	}

	/**
	 * The ground speed a walk or run clip is animated for, cm/s, measured from the clip itself
	 * (-BbClipSpeeds). The mannequin's clips carry their travel in the root bone, so that is
	 * the speed: how far the root goes in one loop over the loop's length. As a check, Detail
	 * also gives how fast the planted feet pass back under the root (the same speed when the
	 * feet hold the ground) and how much a planted foot itself slides in the clip. A foot is
	 * planted while it is within 2 cm of its lowest point.
	 */
	float ClipGroundSpeed(const UAnimSequence* Clip, FString& Detail)
	{
		const USkeleton* Skel = Clip ? Clip->GetSkeleton() : nullptr;
		if (!Skel)
		{
			return 0.f;
		}
		const FReferenceSkeleton& Ref = Skel->GetReferenceSkeleton();
		const double Len = Clip->GetPlayLength();
		const int32 N = 240;
		const double Dt = Len / N;
		const float RootCmps = (ClipBoneAt(Clip, Ref, 0, Len) - ClipBoneAt(Clip, Ref, 0, 0.0)).Size2D() / Len;
		double PassSum = 0.0, SlideSum = 0.0;
		int32 Count = 0;
		for (const TCHAR* Name : { TEXT("ball_l"), TEXT("ball_r") })
		{
			const int32 Bone = Ref.FindBoneIndex(FName(Name));
			if (Bone == INDEX_NONE)
			{
				continue;
			}
			TArray<FVector> Foot, Root;
			double Low = TNumericLimits<double>::Max();
			for (int32 I = 0; I <= N; ++I)
			{
				Foot.Add(ClipBoneAt(Clip, Ref, Bone, I * Dt));
				Root.Add(ClipBoneAt(Clip, Ref, 0, I * Dt));
				Low = FMath::Min(Low, Foot.Last().Z);
			}
			for (int32 I = 0; I < N; ++I)
			{
				if (Foot[I].Z < Low + 2.0 && Foot[I + 1].Z < Low + 2.0)
				{
					PassSum += ((Foot[I + 1] - Root[I + 1]) - (Foot[I] - Root[I])).Size2D() / Dt;
					SlideSum += (Foot[I + 1] - Foot[I]).Size2D() / Dt;
					++Count;
				}
			}
		}
		Detail = FString::Printf(TEXT("length=%.3f s root_motion=%d planted_foot_passes_root=%.2f m/s planted_foot_slides=%.2f m/s"),
			Len, Clip->HasRootMotion() ? 1 : 0, Count ? PassSum / Count / 100.0 : 0.0, Count ? SlideSum / Count / 100.0 : 0.0);
		return RootCmps;
	}
}

namespace
{
	/** A dark disc on the engine's 1 m plane, solid in the middle and fading to nothing over the
	 *  outer SoftFrac of its radius: the ball's shadow, soft-edged (owner, 2026-11-16). Built in
	 *  code like the park's materials; null outside the editor build, where the hard disc stays. */
	UMaterialInterface* SoftDiscMaterial(float SoftFrac)
	{
#if WITH_EDITOR
		UMaterial* M = NewObject<UMaterial>(GetTransientPackage(), NAME_None, RF_Transient);
		M->BlendMode = BLEND_Translucent;
		M->SetShadingModel(MSM_Unlit);
		UMaterialExpressionVectorParameter* Color = NewObject<UMaterialExpressionVectorParameter>(M);
		Color->ParameterName = TEXT("Color");
		Color->DefaultValue = FLinearColor(0.02f, 0.03f, 0.02f);
		UMaterialExpressionTextureCoordinate* Uv = NewObject<UMaterialExpressionTextureCoordinate>(M);
		UMaterialExpressionConstant2Vector* Mid = NewObject<UMaterialExpressionConstant2Vector>(M);
		Mid->R = 0.5f;
		Mid->G = 0.5f;
		// Distance from the middle as a share of the radius: 0 at the centre, 1 at the rim.
		UMaterialExpressionDistance* Dist = NewObject<UMaterialExpressionDistance>(M);
		Dist->A.Connect(0, Uv);
		Dist->B.Connect(0, Mid);
		UMaterialExpressionMultiply* Share = NewObject<UMaterialExpressionMultiply>(M);
		Share->A.Connect(0, Dist);
		Share->ConstB = 2.f;
		// Opacity (1 − share) / SoftFrac, held to 0..1: solid inside, a linear fade at the rim.
		UMaterialExpressionOneMinus* Inward = NewObject<UMaterialExpressionOneMinus>(M);
		Inward->Input.Connect(0, Share);
		UMaterialExpressionDivide* Ramp = NewObject<UMaterialExpressionDivide>(M);
		Ramp->A.Connect(0, Inward);
		Ramp->ConstB = FMath::Max(SoftFrac, 1e-3f);
		UMaterialExpressionSaturate* Opacity = NewObject<UMaterialExpressionSaturate>(M);
		Opacity->Input.Connect(0, Ramp);
		for (UMaterialExpression* E : { (UMaterialExpression*)Color, (UMaterialExpression*)Uv, (UMaterialExpression*)Mid, (UMaterialExpression*)Dist, (UMaterialExpression*)Share, (UMaterialExpression*)Inward, (UMaterialExpression*)Ramp, (UMaterialExpression*)Opacity })
		{
			M->GetExpressionCollection().AddExpression(E);
		}
		M->GetEditorOnlyData()->EmissiveColor.Connect(0, Color);
		M->GetEditorOnlyData()->Opacity.Connect(0, Opacity);
		M->PostEditChange();
		return M;
#else
		return nullptr;
#endif
	}
}

namespace
{
	/** White from the vertex colours, opaque only as far as their alpha: the ball's trail, whose
	 *  fade is painted along the ribbon. Built in code like the park's materials; null outside
	 *  the editor build (the trail is then left out). */
	UMaterialInterface* TrailMaterial()
	{
#if WITH_EDITOR
		UMaterial* M = NewObject<UMaterial>(GetTransientPackage(), NAME_None, RF_Transient);
		M->BlendMode = BLEND_Translucent;
		M->SetShadingModel(MSM_Unlit);
		M->TwoSided = true;
		UMaterialExpressionVertexColor* Vc = NewObject<UMaterialExpressionVertexColor>(M);
		M->GetExpressionCollection().AddExpression(Vc);
		M->GetEditorOnlyData()->EmissiveColor.Connect(0, Vc);
		M->GetEditorOnlyData()->Opacity.Connect(4, Vc);
		M->PostEditChange();
		return M;
#else
		return nullptr;
#endif
	}
}

ABbDirector::ABbDirector()
{
	PrimaryActorTick.bCanEverTick = true;
	RootComponent = CreateDefaultSubobject<USceneComponent>(TEXT("Root"));
}

AStaticMeshActor* ABbDirector::Shape(UStaticMesh* Mesh, const FVector& Location, const FVector& Scale, const FLinearColor& Color, const FRotator& Rotation)
{
	AStaticMeshActor* A = GetWorld()->SpawnActor<AStaticMeshActor>(Location, Rotation);
	UStaticMeshComponent* C = A->GetStaticMeshComponent();
	C->SetMobility(EComponentMobility::Movable);
	C->SetStaticMesh(Mesh);
	C->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	A->SetActorScale3D(Scale);
	if (BaseMaterial)
	{
		UMaterialInstanceDynamic* M = UMaterialInstanceDynamic::Create(BaseMaterial, A);
		M->SetVectorParameterValue(TEXT("Color"), Color);
		C->SetMaterial(0, M);
	}
	return A;
}

namespace
{
	/** The value of -BbSavedPlay=<path> (or another option given as Name, e.g.
	 *  "-BbSavedPlayCheckFile="): true if the argument is there at all, with Out empty
	 *  when nothing follows the equals sign before the next space (FParse::Value would take the
	 *  next option for the value). A quoted value may hold spaces. */
	bool SavedPlayArgument(const TCHAR* Cmd, FString& Out, const TCHAR* Name = TEXT("-BbSavedPlay="))
	{
		Out.Reset();
		const FString All(Cmd);
		int32 At = All.Find(Name, ESearchCase::IgnoreCase);
		if (At == INDEX_NONE)
		{
			return false;
		}
		int32 I = At + FCString::Strlen(Name);
		if (I < All.Len() && All[I] == TEXT('"'))
		{
			++I;
			while (I < All.Len() && All[I] != TEXT('"'))
			{
				Out.AppendChar(All[I++]);
			}
		}
		else
		{
			while (I < All.Len() && !FChar::IsWhitespace(All[I]))
			{
				Out.AppendChar(All[I++]);
			}
		}
		return true;
	}
}

void ABbDirector::BeginPlay()
{
	Super::BeginPlay();
	Cube = LoadObject<UStaticMesh>(nullptr, TEXT("/Engine/BasicShapes/Cube.Cube"));
	Sphere = LoadObject<UStaticMesh>(nullptr, TEXT("/Engine/BasicShapes/Sphere.Sphere"));
	Cylinder = LoadObject<UStaticMesh>(nullptr, TEXT("/Engine/BasicShapes/Cylinder.Cylinder"));
	Plane = LoadObject<UStaticMesh>(nullptr, TEXT("/Engine/BasicShapes/Plane.Plane"));
	BaseMaterial = LoadObject<UMaterialInterface>(nullptr, TEXT("/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial"));

	// Whatever the template map contains (a floor, a player start) is not part of the park.
	TArray<AActor*> Existing;
	UGameplayStatics::GetAllActorsOfClass(GetWorld(), AStaticMeshActor::StaticClass(), Existing);
	for (AActor* A : Existing)
	{
		A->Destroy();
	}

	// The park (BbPark): the sun and sky now, the field and stands once the sim has said what
	// park the game is in.
	Park = GetWorld()->SpawnActor<ABbPark>();
	Park->BuildLights();

	// Players. Human figures if the mannequin assets are in Content (client/run.sh copies
	// them from the engine's templates; they are not in the repository).
	FigureMesh = LoadObject<USkeletalMesh>(nullptr, TEXT("/Game/Characters/Mannequins/Meshes/SKM_Manny_Simple.SKM_Manny_Simple"));
	AnimIdle = LoadObject<UAnimSequence>(nullptr, TEXT("/Game/Characters/Mannequins/Anims/Unarmed/MM_Idle.MM_Idle"));
	AnimWalk = LoadObject<UAnimSequence>(nullptr, TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Walk/MF_Unarmed_Walk_Fwd.MF_Unarmed_Walk_Fwd"));
	AnimJog = LoadObject<UAnimSequence>(nullptr, TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Jog/MF_Unarmed_Jog_Fwd.MF_Unarmed_Jog_Fwd"));
	AnimPitch = LoadObject<UAnimSequence>(nullptr, TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Attack/MM_ChargedAttack.MM_ChargedAttack"));
	AnimThrow = LoadObject<UAnimSequence>(nullptr, TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Attack/MM_Attack_02.MM_Attack_02"));
	AnimCrouch = LoadObject<UAnimSequence>(nullptr, TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Jump/MM_Land.MM_Land"));
	AnimStance = LoadObject<UAnimSequence>(nullptr, TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Attack/MM_Attack_01.MM_Attack_01"));
	AnimDive = LoadObject<UAnimSequence>(nullptr, TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Jump/MM_WallJump.MM_WallJump"));
	AnimWalkBack = LoadObject<UAnimSequence>(nullptr, TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Walk/MF_Unarmed_Walk_Bwd.MF_Unarmed_Walk_Bwd"));
	AnimWalkLeft = LoadObject<UAnimSequence>(nullptr, TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Walk/MF_Unarmed_Walk_Left.MF_Unarmed_Walk_Left"));
	AnimWalkRight = LoadObject<UAnimSequence>(nullptr, TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Walk/MF_Unarmed_Walk_Right.MF_Unarmed_Walk_Right"));
	const bool bFigures = FigureMesh && AnimIdle && AnimWalk && AnimJog;
	if (bFigures && !FParse::Param(FCommandLine::Get(), TEXT("BbStockMotions")))
	{
		Skel.Init(FigureMesh);
	}
	if (!bFigures)
	{
		UE_LOG(LogBb, Warning, TEXT("Mannequin assets not found under /Game/Characters/Mannequins: drawing players as cylinders. Run client/run.sh once to copy them."));
	}
	// Figures for the frame's actors, then for players walking off after their last pitch.
	const int32 Pool = MaxActors + MaxExiting + 1; // Last slot waits on deck.
	SpareBats.SetNum(MaxExiting + 1);
	FigureState.SetNum(Pool);
	Exits.SetNum(MaxExiting);
	for (int32 I = 0; bFigures && I < Pool; ++I)
	{
		ASkeletalMeshActor* F = GetWorld()->SpawnActor<ABbFigure>(FVector::ZeroVector, FRotator::ZeroRotator);
		USkeletalMeshComponent* C = F->GetSkeletalMeshComponent();
		C->SetMobility(EComponentMobility::Movable);
		C->SetSkeletalMeshAsset(FigureMesh);
		C->SetCollisionEnabled(ECollisionEnabled::NoCollision);
		// One clip at a time, with a coded pose laid over it when a motion calls for one.
		C->SetAnimInstanceClass(UBbPoseAnim::StaticClass());
		// The director poses the figures; they work their bones out after it has.
		C->AddTickPrerequisiteActor(this);
		C->RegisterOnBoneTransformsFinalizedDelegate(
			FOnBoneTransformsFinalizedMultiCast::FDelegate::CreateUObject(this, &ABbDirector::PlaceCarriedBat, I));
		// Animate even when a figure is small or briefly off screen: the camera cuts often.
		C->VisibilityBasedAnimTickOption = EVisibilityBasedAnimTickOption::AlwaysTickPoseAndRefreshBones;
		F->SetActorHiddenInGame(true);
		Figures.Add(F);
	}
	// Cylinder stand-ins: a body and a head each, hidden until a frame uses them.
	for (int32 I = 0; I < Pool; ++I)
	{
		AStaticMeshActor* Body = Shape(Cylinder, FVector::ZeroVector, FVector(0.5, 0.5, 1.5), FLinearColor::White);
		AStaticMeshActor* Head = Shape(Sphere, FVector::ZeroVector, FVector(0.28), FLinearColor(0.8f, 0.6f, 0.45f));
		Body->SetActorHiddenInGame(true);
		Head->SetActorHiddenInGame(true);
		Bodies.Add(Body);
		Heads.Add(Head);
	}
	// The ball at its real size (owner, 2026-12-15).
	Ball = Shape(Sphere, FVector::ZeroVector, FVector(BallDiameterM), FLinearColor(1.f, 1.f, 0.9f));
	if (UMaterialInterface* Trail = TrailMaterial())
	{
		BallTrail = NewObject<UProceduralMeshComponent>(this);
		BallTrail->SetupAttachment(RootComponent);
		BallTrail->SetMobility(EComponentMobility::Movable);
		BallTrail->SetCollisionEnabled(ECollisionEnabled::NoCollision);
		BallTrail->SetCastShadow(false);
		BallTrail->SetUsingAbsoluteLocation(true);
		BallTrail->SetUsingAbsoluteRotation(true);
		BallTrail->SetUsingAbsoluteScale(true);
		BallTrail->RegisterComponent();
		BallTrail->SetWorldTransform(FTransform::Identity);
		BallTrail->SetMaterial(0, Trail);
	}
	// The ball's shadow as a viewer reads it: a dark disc on the ground straight under the
	// ball (the sun's own shadow of so small a ball is lost at a distance and falls well
	// to the side of a high fly), its rim faded (BallShadowSoftFrac). Its size follows the
	// ball's height, so height reads too.
	if (UMaterialInterface* Soft = SoftDiscMaterial(BallShadowSoftFrac))
	{
		BallShadow = Shape(Plane, FVector::ZeroVector, FVector(BallShadowM, BallShadowM, 1.0), FLinearColor(0.02f, 0.03f, 0.02f));
		BallShadow->GetStaticMeshComponent()->SetMaterial(0, Soft);
	}
	else
	{
		BallShadow = Shape(Cylinder, FVector::ZeroVector, FVector(BallShadowM, BallShadowM, 0.002), FLinearColor(0.02f, 0.03f, 0.02f));
	}
	BallShadow->GetStaticMeshComponent()->SetCastShadow(false);
	// The bat: a cylinder stretched between the knob and the tip the sim reports, drawn a
	// little thicker than real so the swing reads from the stands.
	Bat = Shape(Cylinder, FVector::ZeroVector, FVector(0.09, 0.09, 0.86), FLinearColor(0.75f, 0.55f, 0.3f));
	// Nothing on the field until the first pitch is ready.
	Ball->SetActorHiddenInGame(true);
	BallShadow->SetActorHiddenInGame(true);
	Bat->SetActorHiddenInGame(true);

	Camera = GetWorld()->SpawnActor<ACameraActor>();
	SetPitchCamera();
	Camera->GetCameraComponent()->bConstrainAspectRatio = false;
	// Exposure and the grade are the park's, for every camera (ABbPark::BuildLights).
	Camera->SetActorRotation((CamLook - Camera->GetActorLocation()).Rotation());
	if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
	{
		PC->SetViewTarget(Camera);
	}

	const TCHAR* Cmd = FCommandLine::Get();
	FString Lib = FPaths::ConvertRelativePathToFull(FPaths::Combine(FPaths::ProjectDir(), TEXT("../sim/target/release/libbb_ffi.so")));
	FParse::Value(Cmd, TEXT("BbSimLib="), Lib);
	SimLibPath = Lib;
	uint64 Seed = 7;
	FParse::Value(Cmd, TEXT("BbSeed="), Seed);
	// The headless check of saving and reopening plays: it needs no game of this director's,
	// only the library, and its exit status says whether it passed.
	{
		FString CheckFile;
		const bool bCheckFile = SavedPlayArgument(Cmd, CheckFile, TEXT("-BbSavedPlayCheckFile="));
		if (bCheckFile || FParse::Param(Cmd, TEXT("BbSavedPlayCheck")))
		{
			bGameOver = true;
			FPlatformMisc::RequestExitWithStatus(false, (uint8)RunSavedPlayCheck(Seed, bCheckFile, CheckFile));
			return;
		}
	}
	if (FParse::Param(Cmd, TEXT("BbBaseMapCheck")))
	{
		bGameOver = true;
		FPlatformMisc::RequestExitWithStatus(false, (uint8)RunBaseMapCheck(Seed));
		return;
	}
	// -BbSavedPlay=<toml>: an empty value is still saved mode (never a quiet live game): the
	// viewer then says what is missing. Argument present, so the play comes from the file alone.
	BbSavePlay::FView SavedView;
	FString SavedArg;
	if (SavedPlayArgument(Cmd, SavedArg))
	{
		bSavedPlay = true;
		BbSavePlay::BeginView(SavedArg, SavedView);
		SavedPlay = SavedView.Meta;
		if (SavedView.bRead && SavedView.Meta.bHasSeed)
		{
			Seed = SavedView.Meta.What.Seed;
		}
	}
	// The game is started here, before anything is drawn, because the park comes from it.
	TUniquePtr<FBbSim> Started = Sim ? MoveTemp(Sim) : MakeUnique<FBbSim>();
	if (LeagueMatch.IsEmpty() && !Started->Start(Lib, Seed, nullptr, bSavedPlay ? nullptr : Cmd))
	{
		bGameOver = true;
		if (bSavedPlay)
		{
			// Nothing can be shown without the library, but say so on screen and in the log.
			bSavedPlayBroken = true;
			SavedErrorTitle = TEXT("SIM LIBRARY NOT LOADED");
			SavedErrorBody = FString::Printf(TEXT("Could not start the sim from %s, so this play cannot be shown.\nBuild it with: cd sim && cargo build --release -p bb_ffi"), *Lib);
			UE_LOG(LogBb, Error, TEXT("BB_SAVED_PLAY could not start the sim from %s"), *Lib);
		}
		return;
	}
	if (bSavedPlay && SavedView.ErrTitle.IsEmpty())
	{
		// Loads and checks the timeline and puts the recorded roster and park into the sim,
		// before the park is built from it.
		BbSavePlay::FinishView(*Started, SavedView);
		if (SavedView.bOk) League = SavedPlay.What.League;
	}
	if (!bSavedPlay && Started->Weather.IsSet())
	{
		auto* PC = GetWorld()->GetFirstPlayerController();
		if (auto* Hud = PC ? Cast<ABbHUD>(PC->GetHUD()) : nullptr)
			Hud->SetWeather(Started->Weather.GetValue());
	}
	if (League.IsSet())
	{
		auto* PC = GetWorld()->GetFirstPlayerController();
		if (auto* Hud = PC ? Cast<ABbHUD>(PC->GetHUD()) : nullptr)
		{
			for (int Side = 0; Side < 2; ++Side)
			{
				Hud->LeagueAbbr[Side] = League.Abbr[Side];
				Hud->LeagueName[Side] = League.Name[Side];
				const auto& Club = Started->Uniforms.Sides[Side];
				Hud->LeaguePrimary[Side] = Club.Cap.Color;
				Hud->ClubColor[Side] = Club.Bill.Color;
			}
		}
	}
	if (LeagueMatch.IsEmpty())
	{
		UE_LOG(LogBb, Display, TEXT("Sim loaded from %s, seed %llu"), *Lib, Seed);
	}
	else
	{
		UE_LOG(LogBb, Display, TEXT("League playback: %s"), *LeagueMatch);
	}
	Park->Build(Started->Park());
	// The figures are dressed with the park's paints, so they are built after it.
	bMannequin = FParse::Param(FCommandLine::Get(), TEXT("BbMannequin"));
	if (bFigures && !bMannequin)
	{
		FigureShop = NewObject<UBbFigureShop>(this);
		if (FigureShop->Init(FigureMesh, Park, Started->Uniforms))
		{
			for (ASkeletalMeshActor* F : Figures)
			{
				CastChecked<ABbFigure>(F)->Build(FigureShop);
			}
			// The turned bat in place of the cylinder: its knob at its origin.
			Bat->GetStaticMeshComponent()->SetStaticMesh(FigureShop->BatMesh());
			Bat->GetStaticMeshComponent()->SetMaterial(0, FigureShop->BatPaint());
			bTurnedBat = true;
		}
		else
		{
			FigureShop = nullptr;
		}
	}
	FParse::Value(Cmd, TEXT("BbSpeed="), Speed);
	FParse::Value(Cmd, TEXT("BbCamera="), CameraMode);
	CameraMode = FMath::Clamp(CameraMode, 0, 4);
	{
		FString At, Look;
		TArray<FString> A, L;
		if (FParse::Value(Cmd, TEXT("BbCamAt="), At) && FParse::Value(Cmd, TEXT("BbCamLook="), Look)
			&& At.ParseIntoArray(A, TEXT("/")) == 3 && Look.ParseIntoArray(L, TEXT("/")) == 3)
		{
			bFixedCam = true;
			FixedCamAt = ToUE(FCString::Atod(*A[0]), FCString::Atod(*A[1]), FCString::Atod(*A[2]));
			FixedCamLook = ToUE(FCString::Atod(*L[0]), FCString::Atod(*L[1]), FCString::Atod(*L[2]));
		}
	}
	FParse::Value(Cmd, TEXT("BbShots="), ShotsLeft);
	FParse::Value(Cmd, TEXT("BbRushAt="), RushAt);
	FParse::Value(Cmd, TEXT("BbReplayAt="), ReplayAt);
	FParse::Value(Cmd, TEXT("BbSaveAt="), SaveAt);
	bSaveAtHandoff = FParse::Param(Cmd, TEXT("BbSaveAtHandoff"));
	SeedShown = Seed;
	FParse::Value(Cmd, TEXT("BbShotEvery="), ShotEvery);
	FParse::Value(Cmd, TEXT("BbShotStart="), NextShot);
	FParse::Value(Cmd, TEXT("BbBenchSeconds="), BenchSeconds);
	FParse::Value(Cmd, TEXT("BbDiveShots="), DiveShotsLeft);
	{
		FString Spec;
		TArray<FString> Parts;
		if (FParse::Value(Cmd, TEXT("BbFielderShots="), Spec) && Spec.ParseIntoArray(Parts, TEXT(":")) >= 4)
		{
			FielderShotAgent = (int32)FCString::Strtoi(*Parts[0], nullptr, 16);
			FielderShotFrom = FCString::Atof(*Parts[1]);
			FielderShotTo = FCString::Atof(*Parts[2]);
			FielderShotEvery = FMath::Max(0.01f, FCString::Atof(*Parts[3]));
			FielderShotSide = Parts.Num() > 4 ? FCString::Atoi(*Parts[4]) : 0;
		}
	}
	FParse::Value(Cmd, TEXT("BbDiveBackShots="), DiveBackShotsLeft);
	FParse::Value(Cmd, TEXT("BbSlideShots="), SlideShotsLeft);
	FParse::Value(Cmd, TEXT("BbBaseMapShots="), BaseMapShotsLeft);
	FParse::Value(Cmd, TEXT("BbBoxShots="), BoxShotAtPlay);
	FParse::Value(Cmd, TEXT("BbBoxHold="), BoxHoldS);
	FParse::Value(Cmd, TEXT("BbParkShotsAt="), ParkShotsAt);
	ParkShot = FParse::Param(Cmd, TEXT("BbParkShots")) ? 0 : -1;
	{
		int32 Cut = 1;
		FParse::Value(Cmd, TEXT("BbSideCut="), Cut);
		FParse::Value(Cmd, TEXT("BbSideCardHold="), SideCardHoldS);
		FParse::Value(Cmd, TEXT("BbCardEnterAt="), SideCardEnterAt);
		bSideCut = Cut != 0;
	}
	bStagingLog = FParse::Param(Cmd, TEXT("BbStagingLog"));
#if !UE_BUILD_SHIPPING
	if (bStagingLog)
	{
		// The manager only pinch-runs at first and second. Exercise all three
		// destinations from both dugouts, using this park's actual base positions.
		for (int32 Team = 0; Team < 2; ++Team)
		{
			const uint16 Runner = (Team << 8) | 1;
			const FVector2D Door = Park->DugoutDoor(Team ? 1.0 : -1.0);
			for (int32 Base = 0; Base < 3; ++Base)
			{
				const auto& Bag = Started->Park().bases[Base];
				const FVector2D Start = DugoutEntry(Runner, FVector2D(Bag[0], Bag[1]), true);
				const FVector2D Offset = Start - Door;
				UE_LOG(LogBb, Display, TEXT("BB_PINCH_ENTRY team=%s base=%d door_offset_m=(%.2f,%.2f)"),
					Team ? TEXT("home") : TEXT("away"), Base + 1, Offset.X, Offset.Y);
				if (!AtPinchRunnerEntrance(Team, Offset))
				{
					UE_LOG(LogBb, Error, TEXT("BB_PINCH_ENTRY expected a start 3 m toward the centerline from the door"));
					FPlatformMisc::RequestExitWithStatus(false, 1);
					return;
				}
			}
		}
	}
#endif
	bStiffBody = FParse::Param(Cmd, TEXT("BbStiffBody"));
	bFootLog = FParse::Param(Cmd, TEXT("BbFootLog"));
	bMotionShots = FParse::Param(Cmd, TEXT("BbMotionShots"));
	bSwingLineup = FParse::Param(Cmd, TEXT("BbSwingLineup"));
	if (bSwingLineup)
	{
		// The comparison tool rejects files left over from an earlier capture.
		const FDateTime Now = FDateTime::UtcNow();
		const int64 StartMs = Now.ToUnixTimestamp() * 1000 + Now.GetMillisecond();
		UE_LOG(LogBb, Display, TEXT("BB_LINEUP_START unix_ms=%lld"), (long long)StartMs);
	}
	bSwingStrip = bSwingLineup || FParse::Param(Cmd, TEXT("BbSwingStrip"));
	if (bSwingStrip)
	{
		Speed = FMath::Max(Speed, 8.f);
		bSideCut = false;
	}
	bPitchStrip = FParse::Param(Cmd, TEXT("BbPitchStrip"));
	if (bPitchStrip)
	{
		Speed = FMath::Max(Speed, 4.f);
		bSideCut = false;
		bZoneOn = false;
		float StepMs = 0.f;
		if (FParse::Value(Cmd, TEXT("BbPitchStripStep="), StepMs) && StepMs >= 5.f)
		{
			PitchStripStepS = StepMs / 1000.f;
		}
	}
	bSwingViewer = FParse::Param(Cmd, TEXT("BbSwingViewer"));
	if (bSwingViewer)
	{
		if (!FParse::Value(Cmd, TEXT("BbSpeed="), Speed))
		{
			Speed = 0.25f;
		}
		FParse::Value(Cmd, TEXT("BbSwingAngle="), SwingViewerAngle);
		SwingViewerAngle = FMath::Clamp(SwingViewerAngle, 0, 3);
		bSideCut = false;
		bZoneOn = false;
	}
	if (FParse::Param(Cmd, TEXT("BbClipSpeeds")))
	{
		// The pace each gait clip is animated for, to check the staging speeds against.
		const UAnimSequence* Gaits[5] = { AnimWalk, AnimJog, AnimWalkBack, AnimWalkLeft, AnimWalkRight };
		for (const UAnimSequence* Clip : Gaits)
		{
			FString Detail;
			const float Cmps = ClipGroundSpeed(Clip, Detail);
			UE_LOG(LogBb, Display, TEXT("BB_CLIP %s ground_speed=%.2f m/s %s"), Clip ? *Clip->GetName() : TEXT("(missing)"), Cmps / 100.f, *Detail);
		}
	}

	// Dive preview (-BbAnimTest=dive): candidate clips, each held at a fraction of its length,
	// on figures tipped forward as a dive lays them out (BbAnimTilt degrees, default 80), seen
	// side-on diving toward screen right, for choosing the dive's stand-in. No game is played.
	FString AnimTest;
	if (FParse::Value(Cmd, TEXT("BbAnimTest="), AnimTest) && AnimTest == TEXT("dive") && Figures.Num() >= 8)
	{
		const TCHAR* Clips[8] = {
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Jump/MM_Fall_Loop.MM_Fall_Loop"),
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Jump/MM_Jump.MM_Jump"),
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Jump/MM_Dash.MM_Dash"),
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Jump/MM_WallJump.MM_WallJump"),
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Attack/MM_Attack_02.MM_Attack_02"),
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Attack/MM_Attack_03.MM_Attack_03"),
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Jump/MM_Land.MM_Land"),
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Attack/MM_ChargedAttack.MM_ChargedAttack"),
		};
		float Frac = 0.5f;
		float Tilt = 80.f;
		FParse::Value(Cmd, TEXT("BbAnimFrac="), Frac);
		FParse::Value(Cmd, TEXT("BbAnimTilt="), Tilt);
		float Lift = 0.f;
		FParse::Value(Cmd, TEXT("BbAnimLift="), Lift);
		for (int32 I = 0; I < 8; ++I)
		{
			UAnimSequence* Clip = LoadObject<UAnimSequence>(nullptr, Clips[I]);
			ASkeletalMeshActor* F = Figures[I];
			F->SetActorHiddenInGame(false);
			// Facing sim +X (screen right from behind home), Unreal yaw 90.
			PlaceDiver(F, ToUE(-7.0 + 2.2 * I, 8.0, 0.0), 90.f, Tilt, Lift);
			if (Clip)
			{
				UE_LOG(LogBb, Display, TEXT("BB_ANIM %d %s length %.2f s, held at %.2f s"), I, Clips[I], Clip->GetPlayLength(), Frac * Clip->GetPlayLength());
				USkeletalMeshComponent* C = F->GetSkeletalMeshComponent();
				PlayClip(C, Clip, false);
				C->SetPlayRate(0.f);
				C->SetPosition(Frac * Clip->GetPlayLength(), false);
			}
		}
		Camera->SetActorLocation(ToUE(0, 1, 3.0));
		Camera->SetActorRotation((ToUE(0, 8, 0.3) - ToUE(0, 1, 3.0)).Rotation());
		Camera->GetCameraComponent()->SetFieldOfView(90.f);
		return;
	}
	// Clip preview (-BbAnimTest): a row of figures each looping one stock clip slowly, for
	// choosing which clip stands in for which baseball motion. No game is played.
	if (FParse::Param(Cmd, TEXT("BbAnimTest")) && Figures.Num() >= 8)
	{
		const TCHAR* Clips[8] = {
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Attack/MM_Attack_01.MM_Attack_01"),
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Attack/MM_Attack_02.MM_Attack_02"),
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Attack/MM_Attack_03.MM_Attack_03"),
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Attack/MM_ChargedAttack.MM_ChargedAttack"),
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Jump/MM_Jump.MM_Jump"),
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Jump/MM_Dash.MM_Dash"),
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Jump/MM_Land.MM_Land"),
			TEXT("/Game/Characters/Mannequins/Anims/Unarmed/Jump/MM_Fall_Loop.MM_Fall_Loop"),
		};
		for (int32 I = 0; I < 8; ++I)
		{
			UAnimSequence* Clip = LoadObject<UAnimSequence>(nullptr, Clips[I]);
			ASkeletalMeshActor* F = Figures[I];
			F->SetActorHiddenInGame(false);
			F->SetActorLocation(ToUE(-7.0 + 2.0 * I, 12.0, 0.0));
			// Three-quarter view: turned a little off facing the camera.
			F->SetActorRotation(FRotator(0.f, 180.f - 90.f + 35.f, 0.f));
			if (Clip)
			{
				UE_LOG(LogBb, Display, TEXT("clip %d %s length %.2f s"), I, Clips[I], Clip->GetPlayLength());
				PlayClip(F->GetSkeletalMeshComponent(), Clip, true);
				F->GetSkeletalMeshComponent()->SetPlayRate(0.25f);
			}
		}
		Camera->SetActorLocation(ToUE(0, -1, 2.0));
		Camera->SetActorRotation((ToUE(0, 12, 1.0) - ToUE(0, -1, 2.0)).Rotation());
		Camera->GetCameraComponent()->SetFieldOfView(62.f);
		return;
	}

	// The people who are not playing: umpires, base coaches, the benches (player-visuals §12).
	// (Not for the swing's own strip and viewer: the plate umpire stands in the catcher-side
	// camera's corner, and nothing there is about anyone but the batter.)
	if (FigureShop && Skel.Ok() && !FParse::Param(Cmd, TEXT("BbNoCrew")) && !bSwingStrip && !bSwingViewer && !bPitchStrip)
	{
		Crew = NewObject<UBbCrew>(this);
		Crew->Init(this, Park, FigureShop, &Skel, FigureMesh, AnimIdle, *Started);
		UE_LOG(LogBb, Display, TEXT("BB_CREW %d figures besides the players"), Crew->Num());
	}
	// The sounds (docs/sound.md): not in the unattended picture and timing checks.
	if (!FParse::Param(Cmd, TEXT("BbNoSound")) && !FParse::Param(Cmd, TEXT("RenderOffscreen")) && !bSwingStrip && !bSwingViewer && !bPitchStrip)
	{
		FString SoundDir = FPaths::Combine(FPaths::ProjectDir(), TEXT("Sounds"));
		FParse::Value(Cmd, TEXT("BbSounds="), SoundDir);
		Audio = NewObject<UBbAudio>(this);
		Audio->Init(FPaths::ConvertRelativePathToFull(SoundDir));
		FParse::Value(Cmd, TEXT("BbVolume="), Audio->Volume);
	}
	if (Crew && FParse::Param(Cmd, TEXT("BbCrewShots")))
	{
		CrewShot = 0;
		return;
	}
	// Figure check (-BbFigureShots): both nines in a row, front and back, then one player
	// turned through eight angles, plain and in a mirror. No game is played.
	if (FParse::Param(Cmd, TEXT("BbFigureShots")) && Figures.Num() >= 9)
	{
		for (uint16 Side = 0; Side < 2; ++Side)
		{
			for (uint16 Order = 1; Order <= 9; ++Order)
			{
				const BbPlayer* P = Started->Player((uint16)(Side << 8 | Order));
				ShotPlayers.Add(P ? *P : BbPlayer{});
			}
		}
		FigureShot = 0;
		return;
	}
	// (The checks above return without a game: they need only the park.)
	Sim = MoveTemp(Started);
	if (bSavedPlay)
	{
		SavedBefore = SavedView.Before;
		SavedWarning = SavedView.CurrentBuildNote;
		if (!SavedView.bOk)
		{
			bSavedPlayBroken = true;
			SavedErrorTitle = SavedView.ErrTitle;
			SavedErrorBody = SavedView.ErrBody;
			return;
		}
		Current = MoveTemp(SavedView.Play);
		RestartSavedPlay();
		UE_LOG(LogBb, Display, TEXT("BB_SAVED_PLAY loaded %s play=%u commit=%s timeline=%s names_and_park=%s"),
			*SavedPlay.What.Source(), Current.Info.play_index, SavedPlay.Commit.IsEmpty() ? TEXT("unknown") : *SavedPlay.Commit, *SavedPlay.TimelinePath,
			SavedWarning.IsEmpty() ? TEXT("recorded") : TEXT("current build"));
		return;
	}
	// The first pitch, like every other, resolves on a worker; Tick starts it when it is ready.
	RequestNext();
}

float ABbDirector::SideCutFade(float SimDt, float RealDt)
{
	if (!bSideCutPlanned)
	{
		return 0.f;
	}
	const float BackAt = ResetDuration - SideCutTailS;
	if (!bSideCutJumped)
	{
		const float Out = FMath::Clamp((ResetTime - SideCutLeadS) / SideCutFadeS, 0.f, 1.f);
		if (Out < 1.f)
		{
			return Out;
		}
		// Black: skip the middle of the jog. The movers (on ResetTime) and the players going
		// off (on ExitClock) jump together, so everyone is where the full changeover would
		// have him as the picture is due back; both then wait while the card is held.
		const float Skip = FMath::Max(0.f, BackAt - ResetTime);
		ResetTime += Skip;
		ExitClock += Skip;
		bSideCutJumped = true;
		bSideCardOn = SideCardHoldS > 0.f;
		bSideCardSkip = false;
		SideCardHeldS = 0.f;
		if (bStagingLog)
		{
			UE_LOG(LogBb, Display, TEXT("BB_SIDECUT play=%u skipped=%.2f of %.2f s back_at=%.2f"), NextPlay.Info.play_index, Skip, ResetDuration, BackAt);
		}
		return 1.f;
	}
	if (bSideCardOn)
	{
		// The card is held on real time: the speed keys and the rush do not shorten it.
		SideCardHeldS += bPaused ? 0.f : RealDt;
		if (SideCardEnterAt >= 0.f && SideCardHeldS >= SideCardEnterAt)
		{
			SideCardEnterAt = -1.f;
			bSideCardSkip = true;
		}
		if (bSideCardSkip || SideCardHeldS >= SideCardHoldS)
		{
			bSideCardOn = false;
			if (bStagingLog)
			{
				UE_LOG(LogBb, Display, TEXT("BB_CARD play=%u held=%.2f of %.1f s%s"), NextPlay.Info.play_index, SideCardHeldS, SideCardHoldS, bSideCardSkip ? TEXT(" (Enter)") : TEXT(""));
			}
		}
		else
		{
			// Everything stands still behind the black.
			ResetTime -= SimDt;
			ExitClock -= SimDt;
			return 1.f;
		}
	}
	return 1.f - FMath::Clamp((ResetTime - BackAt) / SideCutFadeS, 0.f, 1.f);
}

void ABbDirector::RequestNext()
{
	if (!Sim || bPending)
	{
		return;
	}
	FBbSim* S = Sim.Get();
	// The sim never runs on the game thread while a play is on screen (PLAN §3.4).
	Pending = Async(EAsyncExecution::ThreadPool, [S]() { return S->Next(); });
	bPending = true;
}

void ABbDirector::StartPitchClock()
{
	// A restart or a new pitch starts a fresh clock for turn steps and their cooldown.
	for (FFigureState& St : FigureState)
	{
		St.ResetTurn();
	}
	// Current.Info already includes the result of this pitch. A third
	// out on this play must not erase the runners before the delivery.
	const bool bEmpty = (Before.bases & 7) == 0;
	PreRoll = bEmpty ? -BbMotion::WindupStartS : -BbMotion::DeliveryStartS;
	PlayTime = bSwingViewer ? -0.35f : -PreRoll;
	if (bStagingLog)
	{
		UE_LOG(LogBb, Display, TEXT("BB_DELIVERY play=%u bases=%u windup=%d preroll=%.2f"),
			Current.Info.play_index, Before.bases & 7, bEmpty, PreRoll);
	}
}

void ABbDirector::BeginPlayback(FBbPlay&& Play)
{
	// The next pitch is ready: a skip asked for with Enter ends here.
	if (bRush && RushClock > 0.f)
	{
		UE_LOG(LogBb, Display, TEXT("BB_RUSH off at=%.2f s"), RushClock);
	}
	bRush = false;
	bReplay = false;
	const BbPlayInfo BoardBefore = Before;
	// A throw over may have changed the count, runners or half between pitches.
	Before = Play.Before;
	if (Current.bValid)
	{
		// A substitution on this pitch changes the occupant of the slot now at bat.
		// Keep the comparison with the pitch so replay sees the same introduction.
		const BbPlayer* Previous = Current.Player(Play.Info.batter);
		const BbPlayer* Batter = Play.Player(Play.Info.batter);
		Play.bNewBatter = Previous && Batter && Previous->player_id != Batter->player_id;
	}
	// The last play's throws: was each one's clip drawn?
	for (const FThrowNote& N : Throws)
	{
		if (Figures.Num() == 0)
		{
			break;
		}
		N.FirstClip >= 0.f ? ++ThrowsShown : ++ThrowsMissed;
		if (bStagingLog)
		{
			UE_LOG(LogBb, Display, TEXT("BB_THROW play=%u agent=0x%03x release=%.3f staged=0 first_clip=%.3f%s"), Current.Info.play_index, N.Agent, N.ReleaseAt, N.FirstClip, N.FirstClip >= 0.f ? TEXT("") : TEXT(" MISSED"));
		}
	}
	Throws.Reset();
	ThrowsSampledTo = -1.f;
	if (Current.Blob && (!bSwingViewer || bSwingViewerTakes || BatNote.bSwing))
	{
		// Kept for the replay keys; the oldest goes when there are too many.
		History.Add({ Current, BoardBefore });
		if (History.Num() > HistoryMax)
		{
			Sim->Release(History[0].Play);
			History.RemoveAt(0);
		}
	}
	else if (Current.Blob && Sim)
	{
		Sim->Release(Current);
	}
	Current = MoveTemp(Play);
	if (Current.bValid) Sim->UseRecorded(Current.Roster, nullptr);
	// Each pitch opens with the wind-up: play time runs from −PreRoll to the release at 0.
	// In -BbSwingViewer, start right before the pre-swing load (-0.35 s) with zero wind-up wait.
	StartPitchClock();
	MotionShotNext = 0;
	NotePitch();
	if (bSwingViewer)
	{
		BatLook = FVector::ZeroVector;
		bSwingViewerAdvance = Current.bValid && !bSwingViewerTakes && (!BatNote.bBat || !BatNote.bSwing);
	}
	bBallInPlay = false;
	bBallDead = false;
	bDeadCut = false;
	bHomeRunCut = false;
	bHrDown = false;
	HrCutAt = -1.f;
	bFoulOut = false;
	CallsLogged = 0;
	if (!Current.bValid)
	{
		bGameOver = true;
		UE_LOG(LogBb, Display, TEXT("Game over after %d pitches"), PlaysShown);
		if (Sim)
		{
			// The final box: every pitch, read by the sim from its log. The worker has nothing
			// left to do, so nothing contends for the game.
			RefreshBox(0xFFFFFFFFu);
			bBoxFinal = bBoxValid;
			BoxFinalTime = 0.f;
		}
		return;
	}
	++PlaysShown;
	if (bSaveAtHandoff && PlaysShown == 3)
	{
		bSaveHandoffNow = true;
	}
	// Anyone still walking off who is in this pitch after all (only when no reset was staged).
	BbFrame Start;
	if (SampleDrawn(Current, 0.f, Start))
	{
		PurgeExits(Start);
	}
	bHomeRun = Current.Info.dead_reason == 2;
	bFoulOut = Current.Info.dead_reason == 4;
	HoldAfter = EndHoldSeconds();
}

void ABbDirector::ShowReplay(int32 Index)
{
	ReplayIdx = FMath::Clamp(Index, 0, History.Num());
	const bool bLive = ReplayIdx == History.Num();
	Current = bLive ? LivePlay : History[ReplayIdx].Play;
	Sim->UseRecorded(Current.Roster, nullptr);
	Before = bLive ? LiveBefore : History[ReplayIdx].Before;
	// The pitch from its wind-up, as BeginPlayback starts one.
	Throws.Reset();
	ThrowsSampledTo = -1.f;
	StartPitchClock();
	NotePitch();
	if (bSwingViewer)
	{
		BatLook = FVector::ZeroVector;
	}
	bBallInPlay = false;
	bBallDead = false;
	bDeadCut = false;
	bHomeRunCut = false;
	bHrDown = false;
	HrCutAt = -1.f;
	CallsLogged = 0;
	bRush = false;
	BbFrame Start;
	if (SampleDrawn(Current, 0.f, Start))
	{
		PurgeExits(Start);
	}
	bHomeRun = Current.Info.dead_reason == 2;
	bFoulOut = Current.Info.dead_reason == 4;
	HoldAfter = EndHoldSeconds();
	UE_LOG(LogBb, Display, TEXT("BB_REPLAY show play=%u live=%d kept=%d"), Current.Info.play_index, bLive ? 1 : 0, History.Num());
}

void ABbDirector::RestartSavedPlay()
{
	if (!Current.bValid)
	{
		return;
	}
	Before = SavedBefore;
	Throws.Reset();
	ThrowsSampledTo = -1.f;
	StartPitchClock();
	NotePitch();
	if (bSwingViewer)
	{
		BatLook = FVector::ZeroVector;
	}
	bBallInPlay = false;
	bBallDead = false;
	bDeadCut = false;
	bHomeRunCut = false;
	bHrDown = false;
	HrCutAt = -1.f;
	CallsLogged = 0;
	bRush = false;
	BbFrame Start;
	if (SampleDrawn(Current, 0.f, Start))
	{
		PurgeExits(Start);
	}
	bHomeRun = Current.Info.dead_reason == 2;
	bFoulOut = Current.Info.dead_reason == 4;
	HoldAfter = EndHoldSeconds();
	UE_LOG(LogBb, Display, TEXT("BB_SAVED_PLAY play=%u %s"), Current.Info.play_index, *SavedPlay.What.Source());
}

namespace
{
	/** A pitch with no live ball: not hit, or a foul tip (the catcher holds it, pitch_call 5).
	 *  The runners take, they never go (agent-models §6.1, "After the pitch"). */
	bool IsTake(const BbPlayInfo& Info)
	{
		return Info.contact_s < 0.f || Info.pitch_call == 5;
	}

	/** A BbSavePlay::FBoard from the sim's box score. */
	BbSavePlay::FBoard BoardOf(const BbBoxScore& Box)
	{
		BbSavePlay::FBoard B;
		B.bValid = true;
		B.FirstInning = Box.first_inning;
		for (int32 T = 0; T < 2; ++T)
		{
			B.Hits[T] = Box.teams[T].totals.h;
			const int32 N = FMath::Min<int32>(Box.teams[T].n_batted, BB_BOX_MAX_INNINGS);
			for (int32 I = 0; I < N; ++I)
			{
				B.Runs[T].Add(Box.teams[T].runs[I]);
			}
		}
		return B;
	}

	/** Record the board at delivery, including intervening pickoffs, and after this pitch. */
	BbSavePlay::FWhat WhatOf(const FBbSim& Sim, uint64 Seed, const BbPlayInfo& Info, const BbPlayInfo& Before)
	{
		BbSavePlay::FWhat What;
		What.Seed = Seed;
		What.Play = Info.play_index;
		What.Inning = Before.inning;
		What.bTop = Before.top != 0;
		What.Outs = Before.outs;
		What.Balls = Before.balls;
		What.Strikes = Before.strikes;
		What.AwayRuns = Before.away_runs;
		What.HomeRuns = Before.home_runs;
		What.bHasBases = true;
		What.Bases = Before.bases & 7;
		BbBoxScore Box{};
		if (Sim.BoxScore(Info.play_index, Box, true))
		{
			What.BoardBefore = BoardOf(Box);
		}
		if (Sim.BoxScore(Info.play_index + 1, Box))
		{
			What.BoardAfter = BoardOf(Box);
		}
		return What;
	}
}

void ABbDirector::SavedBoard(bool bKnown, const BbPlayInfo& Src, int32 Inning, BbBoxScore& Out, bool& bHitsKnown) const
{
	FMemory::Memzero(Out);
	Out.innings = static_cast<uint8>(FMath::Clamp(Inning, 1, 255));
	Out.first_inning = 1;
	// After the result the board shows the play's line score and hits; before it, the earlier
	// ones. A save that did not record them has an empty line score and no hit totals (a dash),
	// never a made-up zero.
	const BbSavePlay::FBoard& B = bKnown ? SavedPlay.What.BoardAfter : SavedPlay.What.BoardBefore;
	bHitsKnown = B.bValid;
	if (B.bValid)
	{
		Out.first_inning = static_cast<uint8>(FMath::Clamp(B.FirstInning, 1, 255));
		for (int32 T = 0; T < 2; ++T)
		{
			const int32 N = FMath::Min(B.Runs[T].Num(), BB_BOX_MAX_INNINGS);
			Out.teams[T].n_batted = static_cast<uint8>(N);
			for (int32 I = 0; I < N; ++I)
			{
				Out.teams[T].runs[I] = B.Runs[T][I];
			}
			Out.teams[T].totals.h = static_cast<uint16>(B.Hits[T]);
		}
		Out.innings = static_cast<uint8>(FMath::Max<int32>(Out.innings, FMath::Max(B.Runs[0].Num(), B.Runs[1].Num()) + B.FirstInning - 1));
	}
	Out.teams[0].totals.r = Src.away_runs;
	Out.teams[1].totals.r = Src.home_runs;
}

int32 ABbDirector::RunBaseMapCheck(uint64 Seed)
{
	FBbSim Game;
	if (!Game.Start(SimLibPath, Seed))
	{
		UE_LOG(LogBb, Error, TEXT("BB_BASE_MAP_CHECK FAIL: could not start the game sim"));
		return 1;
	}
	int32 Failures = 0, Cases = 0, Plays = 0, WithRunners = 0, MovedLit = 0, DotSamples = 0;
	auto Expect = [&](bool bOk, const FString& Why)
	{
		++Cases;
		if (!bOk && ++Failures <= 20)
		{
			UE_LOG(LogBb, Error, TEXT("BB_BASE_MAP_CHECK FAIL: %s"), *Why);
		}
		return bOk;
	};
	const BbPark& Ground = Game.Park();
	auto Pop = [](uint8 Bits) { return (int32)((Bits & 1) + ((Bits >> 1) & 1) + ((Bits >> 2) & 1)); };

	// 1. Fixed points of the projection: the bases' own sim coordinates land on the corners of
	//    the picture, and halfway along a path lands halfway (x toward first base, y toward second).
	{
		auto Near = [](const FVector2D& A, double X, double Y) { return FMath::Abs(A.X - X) < 1e-4 && FMath::Abs(A.Y - Y) < 1e-4; };
		const float* F1 = Ground.bases[0];
		const float* F2 = Ground.bases[1];
		const float* F3 = Ground.bases[2];
		Expect(Near(BbBaseMap::ToDiamond(0.f, 0.f, Ground), 0, 0), TEXT("home does not map to the picture's home"));
		Expect(Near(BbBaseMap::ToDiamond(F1[0], F1[1], Ground), 1, 1), TEXT("first base does not map to the picture's first-base corner"));
		Expect(Near(BbBaseMap::ToDiamond(F2[0], F2[1], Ground), 0, 2), TEXT("second base does not map to the picture's second-base corner"));
		Expect(Near(BbBaseMap::ToDiamond(F3[0], F3[1], Ground), -1, 1), TEXT("third base does not map to the picture's third-base corner"));
		Expect(Near(BbBaseMap::ToDiamond(F1[0] * 0.5f, F1[1] * 0.5f, Ground), 0.5, 0.5), TEXT("halfway to first does not map halfway"));
		Expect(Near(BbBaseMap::ToDiamond((F1[0] + F2[0]) * 0.5f, (F1[1] + F2[1]) * 0.5f, Ground), 0.5, 1.5), TEXT("halfway from first to second does not map halfway"));
		Expect(Near(BbBaseMap::ToDiamond((F2[0] + F3[0]) * 0.5f, (F2[1] + F3[1]) * 0.5f, Ground), -0.5, 1.5), TEXT("halfway from second to third does not map halfway"));
		Expect(Near(BbBaseMap::ToDiamond(F3[0] * 0.5f, F3[1] * 0.5f, Ground), -0.5, 0.5), TEXT("halfway from home to third does not map halfway"));
	}
	const double HomeToFirstM = FMath::Sqrt((double)Ground.bases[0][0] * Ground.bases[0][0] + (double)Ground.bases[0][1] * Ground.bases[0][1]);
	const double ScalePerM = FMath::Sqrt(2.0) / HomeToFirstM; // |(1, 1)| picture units per metre

	for (int32 I = 0; I < 400; ++I)
	{
		FBbPlay Play = Game.Next();
		if (!Play.bValid)
		{
			break;
		}
		const BbPlayInfo& Info = Play.Info;
		const uint8 OnBefore = Play.Before.bases & 7;
		const int32 OutsBefore = Play.Before.outs;
		++Plays;
		uint8 Last = 0xFF;
		int32 LitChanges = 0;
		TMap<uint16, FVector2D> PrevDot;
		float PrevT = 0.f;
		// Every sample of the play, to judge the lit bases against each runner's own track.
		struct FTrack { float T; uint8 Lit; TMap<uint16, FVector2D> Pos; };
		TArray<FTrack> Track;
		for (int32 K = 0;; ++K)
		{
			const float T = FMath::Min(K * 0.0333333f, Info.duration_s);
			BbFrame F{};
			if (!Game.Sample(Play, T, F))
			{
				Expect(false, FString::Printf(TEXT("play %u: no frame at t=%.3f"), Info.play_index, T));
				break;
			}
			BbBaseMap::FMap M;
			BbBaseMap::Read(F, Ground, Info, OnBefore, OutsBefore, T, M);
			// Independent of the function: a dot is where the runner is, to scale. The picture's
			// distance from home is the runner's distance from home in the timeline times one
			// constant, and a runner moves no faster on the picture than he runs.
			int32 NRunners = 0;
			for (uint32 A = 0; A < F.n_actors; ++A)
			{
				NRunners += (F.actors[A].agent & 0x80) ? 0 : 1;
			}
			Expect(M.Dots.Num() <= NRunners && Pop(M.Lit) <= M.Dots.Num(), FString::Printf(TEXT("play %u t=%.2f: %d dots, %d lit, %d runners"), Info.play_index, T, M.Dots.Num(), Pop(M.Lit), NRunners));
			for (const BbBaseMap::FDot& D : M.Dots)
			{
				if (D.Agent == 0)
				{
					continue;
				}
				const BbActor* Who = nullptr;
				for (uint32 A = 0; A < F.n_actors; ++A)
				{
					Who = F.actors[A].agent == D.Agent ? &F.actors[A] : Who;
				}
				if (!Expect(Who != nullptr, FString::Printf(TEXT("play %u: a dot for agent %x who is not in the frame"), Info.play_index, D.Agent)))
				{
					continue;
				}
				++DotSamples;
				const double SimR = FMath::Sqrt((double)Who->pos[0] * Who->pos[0] + (double)Who->pos[1] * Who->pos[1]);
				Expect(FMath::Abs(D.At.Size() - SimR * ScalePerM) < 2e-3 * (1.0 + SimR * ScalePerM), FString::Printf(TEXT("play %u t=%.2f: dot %.3f from home, runner %.2f m out should be %.3f"), Info.play_index, T, D.At.Size(), SimR, SimR * ScalePerM));
				if (const FVector2D* Was = PrevDot.Find(D.Agent))
				{
					Expect(FVector2D::Distance(*Was, D.At) <= 12.0 * (T - PrevT) * ScalePerM + 1e-3, FString::Printf(TEXT("play %u t=%.2f: agent %x's dot jumped"), Info.play_index, T, D.Agent));
				}
			}
			{
				FTrack& Row = Track.AddDefaulted_GetRef();
				Row.T = T;
				Row.Lit = M.Lit;
				for (uint32 A = 0; A < F.n_actors; ++A)
				{
					if (!(F.actors[A].agent & 0x80))
					{
						Row.Pos.Add(F.actors[A].agent, FVector2D(F.actors[A].pos[0], F.actors[A].pos[1]));
					}
				}
			}
			// The umpire's out calls and a runner who has scored take their dots away.
			for (const BbBaseMap::FDot& D : M.Dots)
			{
				if (D.Agent == 0)
				{
					continue;
				}
				for (uint32 C = 0; C < Info.n_calls; ++C)
				{
					Expect(!(Info.calls[C].runner == D.Agent && T >= Info.calls[C].t_s), FString::Printf(TEXT("play %u t=%.2f: agent %x has a dot after he was called out at %.2f"), Info.play_index, T, D.Agent, Info.calls[C].t_s));
				}
				for (uint32 A = 0; A < F.n_actors; ++A)
				{
					if (F.actors[A].agent == D.Agent)
					{
						Expect(F.actors[A].pos[0] * F.actors[A].pos[0] + F.actors[A].pos[1] * F.actors[A].pos[1] > 1.f, FString::Printf(TEXT("play %u t=%.2f: agent %x has a dot at the plate"), Info.play_index, T, D.Agent));
					}
				}
			}
			PrevDot.Reset();
			for (const BbBaseMap::FDot& D : M.Dots)
			{
				PrevDot.Add(D.Agent, D.At);
			}
			PrevT = T;
			if (K == 0)
			{
				Expect(M.Lit == OnBefore && M.Dots.Num() == Pop(OnBefore), FString::Printf(TEXT("play %u: at the pitch the map shows %u with %d dots, the runners on were %u"), Info.play_index, M.Lit, M.Dots.Num(), OnBefore));
			}
			if (M.Lit != Last)
			{
				++LitChanges;
				Last = M.Lit;
			}
			if (T >= Info.duration_s)
			{
				Expect(M.Lit == (Info.bases & 7) && M.Dots.Num() == Pop(Info.bases & 7), FString::Printf(TEXT("play %u (%hs): at the end the map shows %u with %d dots (pitch_call %d, before %u), the result is %u"), Info.play_index, Info.summary, M.Lit, M.Dots.Num(), Info.pitch_call, OnBefore, Info.bases & 7));
				break;
			}
		}
		// A base stays lit while its runner is there: for each runner still on the field at the end
		// (not out, not scored, not a foul, not the half's end), by his own track and the base
		// distances in metres, never by the path rule under test. If he began the play at a base
		// and ended at that same base, it was lit at every sample; if he arrived at a base
		// (within a metre of it), it was lit at every sample from then on.
		if (!BbBaseMap::IsFoul(Info) && OutsBefore + (int32)Info.n_calls < 3 && Track.Num() > 1)
		{
			auto Near = [&](const FVector2D& P, int32 B, double R) { return FVector2D::Distance(P, FVector2D(Ground.bases[B][0], Ground.bases[B][1])) <= R; };
			for (const TPair<uint16, FVector2D>& R : Track.Last().Pos)
			{
				bool bGone = R.Value.Size() <= BbBaseMap::HomeHideM;
				for (uint32 C = 0; C < Info.n_calls; ++C)
				{
					bGone |= Info.calls[C].runner == R.Key;
				}
				for (int32 B = 0; B < 3 && !bGone; ++B)
				{
					if (!Near(R.Value, B, 7.0))
					{
						continue;
					}
					const FVector2D* Start = Track[0].Pos.Find(R.Key);
					int32 From = -1;
					if (Start && Near(*Start, B, 7.0))
					{
						From = 0;
					}
					else
					{
						for (int32 K = 0; K < Track.Num() && From < 0; ++K)
						{
							const FVector2D* At = Track[K].Pos.Find(R.Key);
							From = At && Near(*At, B, 1.0) ? K : From;
						}
					}
					for (int32 K = FMath::Max(From, 0); From >= 0 && K < Track.Num(); ++K)
					{
						if (!Expect(((Track[K].Lit >> B) & 1) != 0, FString::Printf(TEXT("play %u (%hs): base %d went dark at t=%.2f while its runner %x was there (reached it at sample %d)"), Info.play_index, Info.summary, B + 1, Track[K].T, R.Key, From)))
						{
							break;
						}
					}
				}
			}
		}
		if (OnBefore != 0 || (Info.bases & 7) != 0)
		{
			++WithRunners;
			MovedLit += LitChanges > 1 ? 1 : 0;
		}
		Game.Release(Play);
	}
	UE_LOG(LogBb, Display, TEXT("BB_BASE_MAP_CHECK %s plays=%d with_runners=%d lit_set_changed_in=%d dot_samples=%d cases=%d failures=%d"), Failures == 0 ? TEXT("PASS") : TEXT("FAILED"), Plays, WithRunners, MovedLit, DotSamples, Cases, Failures);
	return Failures == 0 ? 0 : 1;
}

int32 ABbDirector::RunSavedPlayCheck(uint64 Seed, bool bFileOnly, const FString& File)
{
	// A saved play is opened here through BbSavePlay::BeginView and FinishView, the loader the
	// viewer (-BbSavedPlay) itself calls, on sims of this check's own.
	auto OpenFile = [this](const FString& Arg, BbSavePlay::FView& V, FBbSim& Viewer)
	{
		BbSavePlay::BeginView(Arg, V);
		if (V.ErrTitle.IsEmpty())
		{
			if (!Viewer.Start(SimLibPath, V.Meta.What.Seed))
			{
				V.ErrTitle = TEXT("SIM LIBRARY NOT LOADED");
				V.ErrBody = TEXT("The sim library could not be started.");
				return;
			}
			BbSavePlay::FinishView(Viewer, V);
		}
	};
	if (bFileOnly)
	{
		if (File.IsEmpty())
		{
			UE_LOG(LogBb, Display, TEXT("BB_SAVED_PLAY_CHECK_FILE REFUSED no file given: -BbSavedPlayCheckFile= needs a path to a .toml"));
			return 1;
		}
		BbSavePlay::FView V;
		FBbSim Lone;
		OpenFile(File, V, Lone);
		if (V.bOk)
		{
			UE_LOG(LogBb, Display, TEXT("BB_SAVED_PLAY_CHECK_FILE OPENED %s %s play=%u names_and_park=%s"), *V.TomlPath, *V.Meta.What.Source(), V.Play.Info.play_index, V.CurrentBuildNote.IsEmpty() ? TEXT("recorded") : TEXT("current build"));
			Lone.Release(V.Play);
			return 0;
		}
		UE_LOG(LogBb, Display, TEXT("BB_SAVED_PLAY_CHECK_FILE REFUSED %s: %s"), *V.ErrTitle, *V.ErrBody.Replace(TEXT("\n"), TEXT(" ")));
		return 1;
	}

	const FString TempDir = FPaths::ConvertRelativePathToFull(
		FPaths::Combine(FPaths::ProjectSavedDir(), TEXT("SavedPlayCheck"), FString::Printf(TEXT("run-%d"), FPlatformProcess::GetCurrentProcessId())));
	IFileManager::Get().MakeDirectory(*TempDir, true);
	int32 Failures = 0;
	auto Fail = [&](const FString& Why)
	{
		UE_LOG(LogBb, Error, TEXT("BB_SAVED_PLAY_CHECK FAIL: %s"), *Why);
		++Failures;
	};
	int32 Cases = 0;
	auto Expect = [&](bool bOk, const FString& What)
	{
		++Cases;
		if (!bOk)
		{
			Fail(What);
		}
		return bOk;
	};
	auto Finish = [&]() -> int32
	{
		IFileManager::Get().DeleteDirectory(*TempDir, false, true);
		if (Failures == 0)
		{
			UE_LOG(LogBb, Display, TEXT("BB_SAVED_PLAY_CHECK PASS commit=%s cases=%d"), *BbSavePlay::BuildCommit(), Cases);
			return 0;
		}
		UE_LOG(LogBb, Error, TEXT("BB_SAVED_PLAY_CHECK FAILED %d of %d checks"), Failures, Cases);
		return 1;
	};
	if (FPaths::IsUnderDirectory(TempDir, BbSavePlay::Folder()))
	{
		Fail(TEXT("the check's folder is inside saved-plays/"));
		return Finish();
	}

	// 1. A ball in play with a runner on and the board just before delivery.
	FBbSim Game;
	if (!Game.Start(SimLibPath, Seed))
	{
		Fail(TEXT("could not start the game sim"));
		return Finish();
	}
	FBbPlay Chosen;
	BbPlayInfo ChosenBefore{};
	for (int32 I = 0; I < 60; ++I)
	{
		FBbPlay Next = Game.Next();
		if (!Next.bValid)
		{
			break;
		}
		const bool bPick = I >= 3 && Next.Info.exit_velocity_mps > 0.f && Next.Before.bases != 0;
		if (bPick || I == 59)
		{
			ChosenBefore = Next.Before;
			Chosen = Next;
			break;
		}
		Game.Release(Next);
	}
	if (!Expect(Chosen.bValid, TEXT("no play to save")))
	{
		return Finish();
	}
	UE_LOG(LogBb, Display, TEXT("BB_SAVED_PLAY_CHECK saving play=%u (runners before: %u, ball in play: %d)"), Chosen.Info.play_index, ChosenBefore.bases, Chosen.Info.exit_velocity_mps > 0.f ? 1 : 0);

	// 2. Save it with a roster and park that differ from today's (a new name, a hand turned
	//    round, a taller fence), reopen it through the viewer's loader on a fresh sim, and
	//    require every frame, the board fields and the recorded (not today's) names and park.
	BbSavePlay::FContext Context = BbSavePlay::ContextOf(Game, Chosen);
	if (!Expect(Context.HasRoster(ChosenBefore.top != 0) && Context.bHasPark, TEXT("the sim did not give a full lineup and a park")))
	{
		Game.Release(Chosen);
		return Finish();
	}
	// The same missing shortstop is legal only while his team bats.
	for (int Side = 0; Side < 2; ++Side)
	{
		BbSavePlay::FContext Missing = Context;
		for (BbPlayer& P : Missing.Roster)
		{
			if (P.side == Side && P.position == 6) P.field_agent = MAX_uint16;
		}
		Expect(!Missing.HasRoster(Side == 1), TEXT("accepted a defense without a shortstop"));
		Expect(Missing.HasRoster(Side == 0), TEXT("refused a pinch hitter awaiting a field assignment"));
	}
	const uint16 ChangedAgent = Context.Roster[0].bat_agent;
	const uint16 ChangedField = Context.Roster[0].field_agent;
	const bool bWasLeft = Context.Roster[0].throws == 1;
	FCStringAnsi::Strncpy(Context.Roster[0].family, "Recorded", BB_NAME_LEN);
	Context.Roster[0].throws = bWasLeft ? 2 : 1;
	const float Fence = Context.Park.fence_height_m + 3.f;
	Context.Park.fence_height_m = Fence;
	const BbSavePlay::FWhat What = WhatOf(Game, Seed, Chosen.Info, ChosenBefore);
	const FString Comment = TEXT("Saved play check: \"quotes\", a back\\slash\nand a second line.");
	const FString Toml = BbSavePlay::WriteTo(TempDir, What, Context, Comment, Chosen.Blob, Chosen.Len);
	if (!Expect(!Toml.IsEmpty(), TEXT("WriteTo gave no file")))
	{
		Game.Release(Chosen);
		return Finish();
	}
	{
		BbSavePlay::FView V;
		FBbSim Viewer;
		OpenFile(Toml, V, Viewer);
		if (Expect(V.bOk, FString::Printf(TEXT("the saved play did not open: %s %s"), *V.ErrTitle, *V.ErrBody)))
		{
			Expect(V.CurrentBuildNote.IsEmpty(), TEXT("a save with names and park says they come from the current build"));
			Expect(V.Meta.Commit == BbSavePlay::BuildCommit(), FString::Printf(TEXT("commit '%s' is not the build's '%s'"), *V.Meta.Commit, *BbSavePlay::BuildCommit()));
			Expect(V.Meta.Comment == Comment, TEXT("the comment did not round-trip"));
			Expect(V.Meta.What.Seed == Seed && V.Meta.What.Play == Chosen.Info.play_index, TEXT("seed or play changed"));
			Expect(FMemory::Memcmp(&V.Play.Info, &Chosen.Info, sizeof(BbPlayInfo)) == 0, TEXT("the play's summary changed"));
			Expect(V.Before.inning == ChosenBefore.inning && V.Before.top == ChosenBefore.top && V.Before.outs == ChosenBefore.outs
				&& V.Before.balls == ChosenBefore.balls && V.Before.strikes == ChosenBefore.strikes
				&& V.Before.away_runs == ChosenBefore.away_runs && V.Before.home_runs == ChosenBefore.home_runs, TEXT("the board before the pitch changed"));
			Expect(V.Before.bases == (ChosenBefore.bases & 7), FString::Printf(TEXT("the runners on changed: saved %u, opened %u"), ChosenBefore.bases & 7, V.Before.bases));
			Expect(V.Meta.What.BoardBefore.bValid && V.Meta.What.BoardAfter.bValid, TEXT("the board's line score and hits were not recorded"));
			if (V.Meta.What.BoardBefore.bValid)
			{
				Expect(V.Meta.What.BoardBefore.Hits[0] == What.BoardBefore.Hits[0] && V.Meta.What.BoardBefore.Hits[1] == What.BoardBefore.Hits[1]
					&& V.Meta.What.BoardBefore.Runs[0] == What.BoardBefore.Runs[0] && V.Meta.What.BoardBefore.Runs[1] == What.BoardBefore.Runs[1], TEXT("the line score before changed"));
			}
			Expect(Viewer.FamilyName(ChangedAgent) == TEXT("Recorded") && Viewer.FamilyName(ChangedField) == TEXT("Recorded"), TEXT("the viewer does not show the recorded name"));
			Expect(Viewer.ThrowsLeft(ChangedAgent) == !bWasLeft, TEXT("the viewer does not use the recorded throwing hand"));
			Expect(FMath::IsNearlyEqual(Viewer.Park().fence_height_m, Fence, 0.f) && Viewer.Park().n_wall == Game.Park().n_wall, TEXT("the viewer does not use the recorded park"));
			int32 Steps = 0;
			for (int32 K = 0;; ++K)
			{
				const float T = FMath::Min(K * SimTickS, Chosen.Info.duration_s);
				BbFrame FA{}, FB{};
				if (!Game.Sample(Chosen, T, FA) || !Viewer.Sample(V.Play, T, FB))
				{
					Fail(FString::Printf(TEXT("a frame could not be sampled at t=%.4f"), T));
					break;
				}
				if (FMemory::Memcmp(&FA, &FB, sizeof(BbFrame)) != 0)
				{
					Fail(FString::Printf(TEXT("frame mismatch at t=%.4f"), T));
					break;
				}
				++Steps;
				if (T >= Chosen.Info.duration_s)
				{
					break;
				}
			}
			Expect(Steps >= 2, TEXT("fewer than two frames compared"));
			UE_LOG(LogBb, Display, TEXT("BB_SAVED_PLAY_CHECK opened through the viewer's loader: %d frames equal, recorded name/hand/fence used"), Steps);
		}
		Viewer.Release(V.Play);
	}

	// A league clip must dress both clubs without reopening the league.
	for (bool bHasPalette : {true, false})
	{
		BbSavePlay::FWhat Clip = What;
		auto& Match = Clip.League;
		Match.File = TEXT("test-league.bbl");
		Match.Season = Match.Day = Match.Game = 1;
		Match.Abbr[0] = TEXT("CHI");
		Match.Abbr[1] = TEXT("BOS");
		Match.Name[0] = TEXT("Chicago Smokestacks");
		Match.Name[1] = TEXT("Boston Lanterns");
		auto Clubs = Context;
		const auto Primary = FLinearColor::FromSRGBColor(FColor(31, 56, 74));
		const auto Accent = FLinearColor::FromSRGBColor(FColor(203, 95, 41));
		for (int32 Side = 0; Side < 2; ++Side)
		{
			auto& Club = Clubs.Uniforms.Sides[Side];
			Club.Place = Side ? TEXT("BOSTON") : TEXT("CHICAGO");
			Club.Name = Side ? TEXT("LANTERNS") : TEXT("SMOKESTACKS");
			if (bHasPalette)
				Club.SetLeagueColors(Side, Side ? TEXT("raglan") : TEXT("yoke"), Primary, Accent, FLinearColor::White);
		}
		const FString Path = BbSavePlay::WriteTo(TempDir, Clip, Clubs, Comment, Chosen.Blob, Chosen.Len);
		BbSavePlay::FView V;
		FBbSim Viewer;
		OpenFile(Path, V, Viewer);
		if (Expect(V.bOk, TEXT("the league play did not open")))
		{
			for (int32 Side = 0; Side < 2; ++Side)
			{
				const auto& Saved = Clubs.Uniforms.Sides[Side];
				const auto& Loaded = Viewer.Uniforms.Sides[Side];
				Expect(Loaded.Place == Saved.Place && Loaded.Name == Saved.Name
					&& Loaded.Chest == (Side ? Saved.Name : Saved.Place), TEXT("the recorded league lettering changed"));
				Expect(Loaded.Cut == Saved.Cut && Loaded.Jersey.Color == Saved.Jersey.Color
					&& Loaded.Bill.Color == Saved.Bill.Color && Loaded.Trim == Saved.Trim,
					bHasPalette ? TEXT("the recorded league colours changed") : TEXT("the default colours changed"));
			}
		}
		Viewer.Release(V.Play);
	}

	// 3. Files the viewer must refuse, each through the same loader, each with a message.
	auto Refused = [&](const FString& Arg, const TCHAR* ExpectTitle, const TCHAR* Label)
	{
		BbSavePlay::FView V;
		FBbSim Viewer;
		OpenFile(Arg, V, Viewer);
		const bool bRefused = !V.bOk && !V.ErrTitle.IsEmpty() && !V.ErrBody.IsEmpty();
		if (V.bOk)
		{
			Viewer.Release(V.Play);
		}
		Expect(bRefused && (!ExpectTitle || V.ErrTitle == ExpectTitle), FString::Printf(TEXT("%s: %s (%s)"), Label, bRefused ? TEXT("refused with the wrong message") : TEXT("was not refused"), *V.ErrTitle));
		UE_LOG(LogBb, Display, TEXT("BB_SAVED_PLAY_CHECK %s -> %s"), Label, *V.ErrTitle);
	};
	auto Copy = [&](const FString& Name, TFunctionRef<void(FString& Toml, TArray<uint8>& Timeline)> Edit) -> FString
	{
		FString Text;
		TArray<uint8> Bytes;
		FFileHelper::LoadFileToString(Text, *Toml);
		FFileHelper::LoadFileToArray(Bytes, *FPaths::ChangeExtension(Toml, TEXT("timeline")));
		Edit(Text, Bytes);
		const FString Dir = FPaths::Combine(TempDir, Name);
		IFileManager::Get().MakeDirectory(*Dir, true);
		FFileHelper::SaveArrayToFile(Bytes, *FPaths::Combine(Dir, FPaths::GetBaseFilename(Toml) + TEXT(".timeline")));
		const FString Path = FPaths::Combine(Dir, FPaths::GetBaseFilename(Toml) + TEXT(".toml"));
		FFileHelper::SaveStringToFile(Text, *Path, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
		return Path;
	};
	auto DropMd5 = [](FString& Text)
	{
		TArray<FString> Lines;
		Text.ParseIntoArray(Lines, TEXT("\n"), false);
		Lines.RemoveAll([](const FString& L) { return L.StartsWith(TEXT("timeline_md5")); });
		Text = FString::Join(Lines, TEXT("\n"));
	};
	Refused(FString(), TEXT("NO SAVED PLAY GIVEN"), TEXT("empty argument"));
	Refused(FPaths::Combine(TempDir, TEXT("no-such-file.toml")), TEXT("COULD NOT OPEN SAVED PLAY"), TEXT("missing TOML"));
	Refused(Copy(TEXT("flipped"), [](FString&, TArray<uint8>& B) { B[B.Num() / 2] ^= 0x5A; }), TEXT("TIMELINE DOES NOT MATCH ITS SAVE"), TEXT("one flipped byte"));
	Refused(Copy(TEXT("truncated"), [&](FString& T, TArray<uint8>& B) { B.SetNum(B.Num() / 2); DropMd5(T); }), TEXT("TIMELINE UNUSABLE"), TEXT("truncated, no MD5"));
	Refused(Copy(TEXT("empty"), [&](FString& T, TArray<uint8>& B) { B.Reset(); DropMd5(T); }), nullptr, TEXT("empty timeline file"));
	Refused(Copy(TEXT("noname"), [&](FString& T, TArray<uint8>&) { T = T.Replace(TEXT("timeline = \""), TEXT("timeline = \"gone-")); }), TEXT("TIMELINE FILE MISSING"), TEXT("missing timeline file"));
	Refused(Copy(TEXT("play"), [&](FString& T, TArray<uint8>&) { DropMd5(T); T = T.Replace(*FString::Printf(TEXT("\nplay = %u\n"), Chosen.Info.play_index), *FString::Printf(TEXT("\nplay = %u\n"), Chosen.Info.play_index + 1)); }), TEXT("TIMELINE IS ANOTHER PLAY"), TEXT("timeline of another play"));
	{
		// Another game's play with the same play number, put in place of this one's: only the MD5 can tell.
		const uint64 OtherSeed = Seed == 3647 ? 11 : 3647;
		FBbSim Other;
		FBbPlay OtherPlay;
		if (Expect(Other.Start(SimLibPath, OtherSeed), TEXT("could not start the second sim")))
		{
			for (uint32 I = 0; I <= Chosen.Info.play_index; ++I)
			{
				Other.Release(OtherPlay);
				OtherPlay = Other.Next();
			}
			if (Expect(OtherPlay.bValid && OtherPlay.Info.play_index == Chosen.Info.play_index, TEXT("the second sim has no play with the same number")))
			{
				Refused(Copy(TEXT("swapped"), [&](FString&, TArray<uint8>& B) { B.Reset(); B.Append(OtherPlay.Blob, OtherPlay.Len); }), TEXT("TIMELINE DOES NOT MATCH ITS SAVE"), TEXT("same-numbered play of another game"));
			}
			Other.Release(OtherPlay);
		}
	}
	// Summaries that would play wrongly or hang, though they are valid FlatBuffers: refused by the sanity checks.
	{
		FString Why;
		BbPlayInfo I = Chosen.Info;
		Expect(FBbSim::InfoSane(I, Why), FString::Printf(TEXT("the real summary was refused: %s"), *Why));
		auto Bad = [&](const TCHAR* Label, TFunctionRef<void(BbPlayInfo&)> Mutate)
		{
			BbPlayInfo M = Chosen.Info;
			Mutate(M);
			FString W;
			Expect(!FBbSim::InfoSane(M, W) && !W.IsEmpty(), FString::Printf(TEXT("a summary with %s was accepted"), Label));
		};
		Bad(TEXT("zero duration"), [](BbPlayInfo& M) { M.duration_s = 0.f; });
		Bad(TEXT("negative duration"), [](BbPlayInfo& M) { M.duration_s = -3.f; });
		Bad(TEXT("a huge duration"), [](BbPlayInfo& M) { M.duration_s = 3.0e9f; });
		Bad(TEXT("a NaN duration"), [](BbPlayInfo& M) { M.duration_s = std::numeric_limits<float>::quiet_NaN(); });
		Bad(TEXT("an infinite exit speed"), [](BbPlayInfo& M) { M.exit_velocity_mps = std::numeric_limits<float>::infinity(); });
		Bad(TEXT("contact after the end"), [](BbPlayInfo& M) { M.contact_s = M.duration_s + 5.f; });
		Bad(TEXT("too many calls"), [](BbPlayInfo& M) { M.n_calls = 9; });
	}
	// An older save: a recording but no roster, park or board fields. It opens, and says so.
	{
		const BbSavePlay::FWhat Old = [&] { BbSavePlay::FWhat W = What; W.bHasBases = false; W.BoardBefore = BbSavePlay::FBoard(); W.BoardAfter = BbSavePlay::FBoard(); return W; }();
		const FString OldToml = BbSavePlay::WriteTo(TempDir, Old, BbSavePlay::FContext(), TEXT("old"), Chosen.Blob, Chosen.Len);
		BbSavePlay::FView V;
		FBbSim Viewer;
		OpenFile(OldToml, V, Viewer);
		if (Expect(V.bOk, TEXT("a save without roster and park did not open")))
		{
			Expect(!V.CurrentBuildNote.IsEmpty(), TEXT("a save without roster and park does not say its names and park come from the current build"));
			Expect(!V.Meta.What.BoardBefore.bValid && !V.Meta.What.BoardAfter.bValid, TEXT("an old save claims board fields"));
			Viewer.Release(V.Play);
		}
	}
	// A pickoff between pitches 186 and 187 retires the side. Check the
	// actual worker, saved metadata and viewer loader on that boundary.
	{
		FBbSim PickoffGame;
		FBbPlay Pitch;
		if (Expect(PickoffGame.Start(SimLibPath, 98), TEXT("could not start the pickoff game")))
		{
			for (uint32 I = 0; I <= 187; ++I)
			{
				Pitch = PickoffGame.Next();
				if (!Pitch.bValid || I == 187) break;
				PickoffGame.Release(Pitch);
			}
			if (Expect(Pitch.bValid && Pitch.Info.play_index == 187, TEXT("missing pitch after the pickoff")))
			{
				auto StartsSeventh = [](const BbPlayInfo& B)
				{
					return B.inning == 7 && B.top && !B.outs && !B.balls && !B.strikes && !B.bases;
				};
				Expect(StartsSeventh(Pitch.Before), TEXT("the live pitch kept the sixth inning after the pickoff"));
				const auto W = WhatOf(PickoffGame, 98, Pitch.Info, Pitch.Before);
				const auto C = BbSavePlay::ContextOf(PickoffGame, Pitch);
				const FString Path = BbSavePlay::WriteTo(TempDir, W, C, TEXT("pickoff"), Pitch.Blob, Pitch.Len);
				BbSavePlay::FView V;
				FBbSim Viewer;
				OpenFile(Path, V, Viewer);
				if (Expect(V.bOk, TEXT("the pitch after the pickoff did not reopen")))
				{
					Expect(StartsSeventh(V.Before), TEXT("the saved pitch kept the sixth inning after the pickoff"));
					Viewer.Release(V.Play);
				}
			}
			PickoffGame.Release(Pitch);
		}
	}
	// A legacy save with no recording at all: parsed, refused with the commit it needs.
	{
		const FString NoTl = FPaths::Combine(TempDir, TEXT("old-no-timeline.toml"));
		FFileHelper::SaveStringToFile(TEXT("seed = 3647\nplay = 15\ncommit = \"30634cf\"\ncommit_inferred = true\ninning = 1\nhalf = \"bottom\"\nouts = 0\ncount = \"1-1\"\nscore = \"away 2, home 0\"\nsaved = 2026-11-15T23:41:03\ncomment = \"\"\"\nold note\n\"\"\"\n"), *NoTl, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
		BbSavePlay::FView V;
		FBbSim Viewer;
		OpenFile(NoTl, V, Viewer);
		Expect(!V.bOk && V.ErrTitle == TEXT("NO RECORDED TIMELINE") && V.ErrBody.Contains(TEXT("30634cf")) && V.Meta.bCommitInferred && V.Meta.Comment == TEXT("old note"), TEXT("a legacy save without a timeline was not refused with its commit"));
	}
	Game.Release(Chosen);
	return Finish();
}

void ABbDirector::ReplayBack()
{
	if (bSavedPlay)
	{
		if (!bSavedPlayBroken && Current.bValid)
		{
			RestartSavedPlay();
		}
		return;
	}
	if (!Current.bValid || bGameOver || !Sim)
	{
		return;
	}
	bool bSame = PlayTime > -PreRoll + ReplayBackS;
	if (!bReplay)
	{
		// Leaving the live game: the pitch on screen is kept aside, and a walk back into
		// place under way is dropped (the next pitch stays in NextPlay and is staged again
		// when the replay comes back to the end of this one).
		LivePlay = Current;
		LiveBefore = Before;
		ReplayIdx = History.Num();
		bReplay = true;
		if (bReset)
		{
			bSame = true;
			bReset = false;
			bSideCutPlanned = false;
			bSideCardOn = false;
			if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
			{
				if (PC->PlayerCameraManager)
				{
					PC->PlayerCameraManager->SetManualCameraFade(0.f, FLinearColor::Black, false);
				}
				if (ABbHUD* CardHud = Cast<ABbHUD>(PC->GetHUD()))
				{
					CardHud->CardAlpha = 0.f;
					CardHud->Card.Reset();
				}
			}
		}
	}
	ShowReplay(bSame ? ReplayIdx : ReplayIdx - 1);
}

void ABbDirector::ReplayForward()
{
	if (bSavedPlay || !bReplay)
	{
		return;
	}
	if (ReplayIdx >= History.Num())
	{
		// Already on the live pitch: carry on from here.
		bReplay = false;
		UE_LOG(LogBb, Display, TEXT("BB_REPLAY end play=%u"), Current.Info.play_index);
		return;
	}
	ShowReplay(ReplayIdx + 1);
}

float ABbDirector::SwingViewerEndT() const
{
	if (BatNote.bSwing)
	{
		return FMath::Max(BatNote.EndT + 0.35f, 0.90f);
	}
	const float TakeEnd = (PitchEndT >= 0.f ? PitchEndT : 0.45f) + 0.35f;
	return FMath::Max(TakeEnd, 0.85f);
}

void ABbDirector::SwingViewerPrev()
{
	if (!Current.bValid || !Sim || History.Num() == 0)
	{
		return;
	}
	if (!bReplay)
	{
		LivePlay = Current;
		LiveBefore = Before;
		ReplayIdx = History.Num();
		bReplay = true;
	}
	if (ReplayIdx > 0)
	{
		ShowReplay(ReplayIdx - 1);
	}
	else
	{
		PlayTime = -0.35f;
	}
}

void ABbDirector::SwingViewerNext()
{
	if (!Current.bValid || !Sim)
	{
		return;
	}
	if (bReplay && ReplayIdx < History.Num())
	{
		ShowReplay(ReplayIdx + 1);
		if (ReplayIdx == History.Num())
		{
			bReplay = false;
		}
		return;
	}
	bReplay = false;
	bSwingViewerAdvance = true;
}

void ABbDirector::SyncCursor()
{
	APlayerController* PC = GetWorld()->GetFirstPlayerController();
	if (!PC || !GEngine || !GEngine->GameViewport)
	{
		return;
	}
	if (!SaveButtonLayer.IsValid())
	{
		// The replay's button, top right; it shows only while a replay runs.
		TWeakObjectPtr<ABbDirector> Self(this);
		SaveButtonLayer = SNew(SOverlay)
			+ SOverlay::Slot().HAlign(HAlign_Right).VAlign(VAlign_Top).Padding(FMargin(0.f, 24.f, 28.f, 0.f))
			[
				SNew(SButton)
				.IsFocusable(false)
				.ContentPadding(FMargin(14.f, 5.f))
				.Visibility_Lambda([Self]() { return Self.IsValid() && Self->bReplay && !Self->bSaveOpen ? EVisibility::Visible : EVisibility::Collapsed; })
				.OnClicked_Lambda([Self]() { if (Self.IsValid()) { Self->OpenSaveDialog(); } return FReply::Handled(); })
				[
					SNew(STextBlock).Text(FText::FromString(TEXT("Save this play  (S)"))).Font(FCoreStyle::GetDefaultFontStyle("Bold", 14))
				]
			];
		GEngine->GameViewport->AddViewportWidgetContent(SaveButtonLayer.ToSharedRef(), 50);
	}
	const int32 Want = bSaveOpen ? 2 : bReplay ? 1 : 0;
	if (Want == InputModeSet)
	{
		return;
	}
	InputModeSet = Want;
	PC->bShowMouseCursor = Want != 0;
	if (Want == 2 && SaveDialog.IsValid())
	{
		FInputModeUIOnly Mode;
		Mode.SetWidgetToFocus(SaveDialog->Box);
		Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
		PC->SetInputMode(Mode);
		FSlateApplication::Get().SetKeyboardFocus(SaveDialog->Box);
	}
	else if (Want == 1)
	{
		FInputModeGameAndUI Mode;
		Mode.SetHideCursorDuringCapture(false);
		Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
		PC->SetInputMode(Mode);
	}
	else
	{
		PC->SetInputMode(FInputModeGameOnly());
	}
}

const FBbPlay* ABbDirector::FindPlay(const uint8* Blob) const
{
	if (!Blob) return nullptr;
	if (Current.Blob == Blob) return &Current;
	if (LivePlay.Blob == Blob) return &LivePlay;
	if (NextPlay.Blob == Blob) return &NextPlay;
	for (const FShown& H : History)
	{
		if (H.Play.Blob == Blob) return &H.Play;
	}
	return nullptr;
}

void ABbDirector::OpenSaveDialog()
{
	// The play saved is the one the last drawn tick showed (Presented), taken now and copied:
	// Current may already be the next play (a handoff runs at the end of a tick), and nothing
	// that happens while the dialog is open can change what Save writes.
	if (bSavedPlay || bSaveOpen || !Presented.bValid || !Sim || !GEngine || !GEngine->GameViewport)
	{
		return;
	}
	const FBbPlay* Shown = FindPlay(Presented.Blob);
	if (!Shown || Presented.Len == 0)
	{
		UE_LOG(LogBb, Warning, TEXT("BB_SAVE not opened: the play on screen is no longer held"));
		return;
	}
	SaveTarget = FSaveTarget();
	SaveTarget.Blob.Append(Presented.Blob, static_cast<int32>(Presented.Len));
	SaveTarget.What = WhatOf(*Sim, SeedShown, Presented.Info, Presented.Before);
	SaveTarget.What.League = League;
	SaveTarget.Context = BbSavePlay::ContextOf(*Sim, *Shown);
	bSaveOpen = true;
	SaveClose = 0;
	bPausedBeforeSave = bPaused;
	bPaused = true;
	TWeakObjectPtr<ABbDirector> Self(this);
	const FText Title = FText::FromString(League.IsSet()
		? FString::Printf(TEXT("%s @ %s   DAY %d   PLAY %u"), *League.Abbr[0], *League.Abbr[1], League.Day, SaveTarget.What.Play)
		: FString::Printf(TEXT("[SEED %llu    PLAY %u]"), SeedShown, SaveTarget.What.Play));
	// A floating window, not over the middle of the field: it opens at the top right, under
	// the replay's button, where it was last left, and is dragged by any part that is not a
	// button or the text box. The field is not dimmed.
	SaveDialogLayer = SNew(SOverlay)
		+ SOverlay::Slot().HAlign(HAlign_Right).VAlign(VAlign_Top)
		.Padding(TAttribute<FMargin>::CreateLambda([Self]() { return Self.IsValid() && Self->SaveDialog.IsValid() ? Self->SaveDialog->Margin() : FMargin(0.f); }))
		[
			SAssignNew(SaveDialog, SBbSavePlayDialog)
			.Title(Title)
			.Offset(SaveDialogOffset)
			.OnCancel_Lambda([Self]() { if (Self.IsValid()) { Self->SaveClose = 1; } })
			.OnSave_Lambda([Self](const FString& Comment) { if (Self.IsValid()) { Self->SaveComment = Comment; Self->SaveClose = 2; } })
		];
	GEngine->GameViewport->AddViewportWidgetContent(SaveDialogLayer.ToSharedRef(), 100);
	SyncCursor();
	UE_LOG(LogBb, Display, TEXT("BB_SAVE open %s play=%u (current play now %u%s)"), *SaveTarget.What.Source(), SaveTarget.What.Play, Current.Info.play_index, bReset ? TEXT(", walking back into place") : TEXT(""));
}

void ABbDirector::CloseSaveDialog(bool bSave)
{
	if (!bSaveOpen)
	{
		return;
	}
	if (bSave)
	{
		const BbSavePlay::FWhat& What = SaveTarget.What;
		const FString Path = BbSavePlay::Write(What, SaveTarget.Context, SaveComment, SaveTarget.Blob.GetData(), SaveTarget.Blob.Num());
		SavedNote = Path.IsEmpty() ? FString(TEXT("Could not save the play")) : FString::Printf(TEXT("Saved: saved-plays/%s"), *FPaths::GetCleanFilename(Path));
		SavedUntil = Wall + 4.0;
		UE_LOG(LogBb, Display, TEXT("BB_SAVE %s %s play=%u commit=%s path=%s"), Path.IsEmpty() ? TEXT("failed") : TEXT("saved"), *What.Source(), What.Play, *BbSavePlay::BuildCommit(), *Path);
	}
	else
	{
		UE_LOG(LogBb, Display, TEXT("BB_SAVE cancel"));
	}
	if (SaveDialog.IsValid())
	{
		SaveDialogOffset = SaveDialog->Offset;
	}
	if (GEngine && GEngine->GameViewport && SaveDialogLayer.IsValid())
	{
		GEngine->GameViewport->RemoveViewportWidgetContent(SaveDialogLayer.ToSharedRef());
	}
	SaveDialogLayer.Reset();
	SaveDialog.Reset();
	SaveComment.Reset();
	SaveTarget = FSaveTarget();
	SaveClose = 0;
	bSaveOpen = false;
	bPaused = bPausedBeforeSave;
	SyncCursor();
}

FVector ABbDirector::BatterFrame(const float P[3], const FBatNote& N)
{
	// He is shown facing the pitcher with the plate on his right; a left-handed batter (the
	// first-base side's box, sim x > 0) is that in a mirror.
	return FVector((N.bLeftBox ? 1.0 : -1.0) * (P[0] - N.Spot.X) * 100.0, (P[1] - N.Spot.Y) * 100.0, P[2] * 100.0);
}

void ABbDirector::NoteBat(const FBbPlay& Play, FBatNote& Out) const
{
	Out = FBatNote();
	BbFrame F0;
	if (!Sim || !Play.bValid || !Sim->Sample(Play, 0.f, F0) || F0.has_bat == 0)
	{
		return;
	}
	// The batter: whoever of the side at bat stands by the bat.
	double Best = 1.6 * 1.6;
	for (uint32 I = 0; I < F0.n_actors; ++I)
	{
		const BbActor& A = F0.actors[I];
		const double D = FMath::Square(A.pos[0] - F0.bat_knob[0]) + FMath::Square(A.pos[1] - F0.bat_knob[1]);
		if ((A.agent & 0x80) == 0 && D < Best)
		{
			Best = D;
			Out.bBat = true;
			Out.Spot = FVector2D(A.pos[0], A.pos[1]);
		}
	}
	if (!Out.bBat)
	{
		return;
	}
	Out.bLeftBox = Out.Spot.X > 0.0;
	const BbPlayer* Hitter = Play.Roster.IsEmpty() ? Sim->Player(Play.Info.batter) : Play.Player(Play.Info.batter);
	Out.Style = BbMotion::BattingStyle(Hitter ? Hitter->player_id : Play.Info.batter,
		BatterFrame(F0.bat_knob, Out), BatterFrame(F0.bat_tip, Out));
	Out.StanceKnob = Out.EndKnob = ToUE(F0.bat_knob);
	Out.StanceTip = Out.EndTip = ToUE(F0.bat_tip);
	// The swing, if there is one (PLAN D23 / Q42): the sim's bat track runs continuously from
	// static stance through pre-swing load on EVERY pitch (takes included), so we distinguish a
	// real swing from a gentle pre-swing load by barrel angular speed (> 5 rad/s) or pitch call.
	// (The bat's track runs on past the play's end on a swing and a miss: the play ends at the
	// catch, the swing at its finish. Read all of it, or he stops with his arms out.)
	constexpr float LoadEndS = 0.22f;
	const float Until = 1.5f;
	const bool bCallSwing = Play.Info.contact_s >= 0.f || Play.Info.pitch_call == 3 || Play.Info.pitch_call == 4 || Play.Info.pitch_call == 5 || Play.Info.pitch_call == 6;
	float FirstFastT = -1.f, MaxAngRate = 0.f, MaxAngRateT = 0.f, LastMove = 0.f;
	struct FBbBatSample { float T; float Deg; bool bMoved; FVector Knob, Tip; float AngRate; };
	TArray<FBbBatSample> Samples;
	Samples.Reserve(256);
	BbFrame Prev = F0;
	FVector PrevAx = (ToUE(F0.bat_tip) - ToUE(F0.bat_knob)).GetSafeNormal();
	for (float T = 0.005f; T <= Until; T += 0.005f)
	{
		BbFrame F;
		if (!Sim->Sample(Play, T, F) || F.has_bat == 0)
		{
			break;
		}
		const FVector K = ToUE(F.bat_knob), Tip = ToUE(F.bat_tip);
		const FVector Ax = (Tip - K).GetSafeNormal();
		const float AngRate = FMath::Acos(FMath::Clamp((float)(Ax | PrevAx), -1.f, 1.f)) / 0.005f;
		const bool bMoved = (K - ToUE(Prev.bat_knob)).SizeSquared() > 1e-4 || (Tip - ToUE(Prev.bat_tip)).SizeSquared() > 1e-4;
		// A steep stance can turn faster than 5 rad/s during the universal load
		// (seed 7, play 169). Search for launch only after PRE_SWING_LOAD_S.
		if (T > LoadEndS && AngRate > MaxAngRate)
		{
			MaxAngRate = AngRate;
			MaxAngRateT = T;
		}
		if (T > LoadEndS && FirstFastT < 0.f && AngRate > 5.0f)
		{
			FirstFastT = T - 0.005f;
		}
		const float Deg = (float)BbMotion::HandsDeg(BatterFrame(F.bat_knob, Out), BatterFrame(F.bat_tip, Out));
		Samples.Add({ T, Deg, bMoved, K, Tip, AngRate });
		if (bMoved)
		{
			LastMove = T;
		}
		Prev = F;
		PrevAx = Ax;
	}
	if (bCallSwing || MaxAngRate > 6.5f)
	{
		Out.bSwing = true;
		Out.StartT = FirstFastT >= 0.f ? FirstFastT : FMath::Max(0.f, (Play.Info.contact_s >= 0.f ? Play.Info.contact_s : 0.40f) - 0.15f);
		float LeastDeg = 1e9f, MostDeg = -1e9f;
		Out.LaunchT = Out.StartT;
		for (const FBbBatSample& Sm : Samples)
		{
			if (Sm.T >= Out.StartT - 0.015f && Sm.T <= Out.StartT + 0.045f && Sm.Deg < LeastDeg)
			{
				LeastDeg = Sm.Deg;
				Out.LaunchT = Sm.T;
			}
		}
		if (LeastDeg > 1e8f && Samples.Num() > 0)
		{
			LeastDeg = Samples[0].Deg;
		}
		MostDeg = LeastDeg;
		for (const FBbBatSample& Sm : Samples)
		{
			if (Sm.T >= Out.LaunchT)
			{
				if (Sm.Deg > MostDeg)
				{
					MostDeg = Sm.Deg;
				}
				if (Sm.bMoved)
				{
					Out.EndT = Sm.T;
					Out.EndKnob = Sm.Knob;
					Out.EndTip = Sm.Tip;
				}
			}
		}
		Out.LaunchDeg = LeastDeg;
		Out.PeakTurnDeg = FMath::Max(0.f, MostDeg - LeastDeg);
		// When he begins: back from the first fast moment to where the bat was last still (the
		// load is over by 0.22 s; a take holds it there). Not more than 0.13 s back, and not
		// into the load itself.
		Out.BeginT = Out.StartT;
		for (int32 I = Samples.Num() - 1; I >= 0; --I)
		{
			const FBbBatSample& Sm = Samples[I];
			if (Sm.T >= Out.StartT)
			{
				continue;
			}
			// (Still: this sample and the one before it. The track is in 5 ms steps, and one
			// step read twice shows as a moment of no motion.)
			const bool bStill = Sm.AngRate < 0.25f && (I == 0 || Samples[I - 1].AngRate < 0.25f);
			if (bStill || Sm.T < Out.StartT - 0.13f || Sm.T < LoadEndS)
			{
				break;
			}
			Out.BeginT = Sm.T;
		}
		Out.TempoS = FMath::Clamp(MaxAngRateT - Out.BeginT, 0.12f, 0.22f);
		Out.ContactLookT = Play.Info.contact_s >= 0.f ? Play.Info.contact_s : (Out.BeginT + Out.TempoS);
		BbFrame FC;
		if (Sim->Sample(Play, Out.ContactLookT, FC))
		{
			Out.ContactLookAt = ToUE(FC.ball[0], FMath::Max(FC.ball[1], -0.2f), FC.ball[2]);
		}
		else
		{
			Out.ContactLookAt = ToUE(0.0, 0.3, 0.85);
		}
		if (Out.EndT < Out.LaunchT)
		{
			Out.EndT = LastMove;
		}
	}
}

void ABbDirector::NotePitch()
{
	Return.Release = -1.f;
	bMaskToss = false;
	PitchEndT = -1.f;
	CrouchUntil = 0.6f;
	NoteBat(Current, BatNote);
	// Only a batter actually leaving the box discards the bat. A foul may
	// send him running too. Leave the recorded swing intact through its finish.
	const bool bWalk = Current.Info.pitch_call == 1 && Before.balls == 3;
	const bool bHitAway = Current.Info.exit_velocity_mps > 0.f && Current.Info.contact_s >= 0.f
		&& Current.Info.pitch_call != 5 && BatNote.EndT >= Current.Info.contact_s;
	BbFrame Departure;
	if (BatNote.bBat && !bSwingViewer && !bSwingStrip && (bHitAway || bWalk)
		&& Sim->Sample(Current, Current.Info.duration_s, Departure))
	{
		for (uint32 I = 0; I < Departure.n_actors; ++I)
		{
			const BbActor& A = Departure.actors[I];
			if (A.agent != Current.Info.batter || FVector2D::DistSquared(BatNote.Spot, FVector2D(A.pos[0], A.pos[1])) < 0.25)
			{
				continue;
			}
			BatNote.bWalk = bWalk;
			BatNote.DropT = bWalk ? Current.Info.call_s + 0.32f : BatNote.EndT;
			BatNote.DropKnob = BatNote.EndKnob;
			BatNote.DropTip = BatNote.EndTip;
			if (bWalk)
			{
				// Lower the handle forward and in toward the plate before letting go.
				const double Side = BatNote.bLeftBox ? 1.0 : -1.0;
				BatNote.DropKnob = FVector(15, Side * 54, 103);
				BatNote.DropTip = BatNote.DropKnob + FVector(0.76, -Side * 0.50, 0.42).GetSafeNormal() * BatLenCm;
			}
			break;
		}
	}
	MotionStrip = -1;
	SwingStripKind = -1;
	if (bSwingStrip && Current.bValid && BatNote.bBat)
	{
		const bool bHit = Current.Info.contact_s >= 0.f;
		// Use the same hand-turn distinction as the swing viewer. Contact takes priority.
		const int32 Kind = !BatNote.bSwing ? 2 : bHit ? 0 : BatNote.PeakTurnDeg < 65.f ? 3 : 1;
		// A walk or hit by pitch sends him to first before he can recover.
		const bool bWanted = bSwingLineup
			? BatNote.PeakTurnDeg >= 65.f && !LineupSeen.Contains(Current.Info.batter)
			: !bSwingStripDone[Kind];
		if (bWanted && !bWalk && Current.Info.pitch_call != 7)
		{
			SwingStripKind = Kind;
			if (bSwingLineup)
			{
				LineupSeen.Add(Current.Info.batter);
				UE_LOG(LogBb, Display, TEXT("BB_LINEUP batter=%u style=%s left=%d play=%u"),
					Current.Info.batter, BatNote.Style.Name, BatNote.bLeftBox, Current.Info.play_index);
			}
		}
		if (SwingStripKind >= 0)
		{
			SwingStripT = -0.30f;
			SwingStripAngle = 0;
			SwingStripFrame = 0;
			SwingStripLoggedFrame = -1;
			SwingStripSettle = 0;
			UE_LOG(LogBb, Display, TEXT("BB_SWINGSTRIP start kind=%d play=%u left=%d begin=%.3f tempo=%.3f launch=%.3f contact=%.3f end=%.3f peak_turn=%.1f"),
				SwingStripKind, Current.Info.play_index, BatNote.bLeftBox ? 1 : 0, BatNote.BeginT, BatNote.TempoS, BatNote.LaunchT, Current.Info.contact_s, BatNote.EndT, BatNote.PeakTurnDeg);
		}
	}
	if (bPitchStrip && Current.bValid && !bPitchStripDone && Current.Info.play_index >= 1)
	{
		bPitchStripActive = true;
		// The full review includes the rock back and hand lift before the stride.
		PitchStripT = FParse::Param(FCommandLine::Get(), TEXT("BbFullDelivery")) ? -PreRoll : -1.10f;
		PitchStripAngle = 0;
		PitchStripFrame = 0;
		PitchStripSettle = 0;
		bPitchStripLefty = false;
		BbFrame F0{};
		if (SampleDrawn(Current, 0.f, F0))
		{
			for (uint32 I = 0; I < F0.n_actors; ++I)
			{
				if ((F0.actors[I].agent & 0x80) != 0 && (F0.actors[I].agent & 0x0F) == 1)
				{
					bPitchStripLefty = Sim && Sim->ThrowsLeft(F0.actors[I].agent);
					break;
				}
			}
		}
		UE_LOG(LogBb, Display, TEXT("BB_PITCHSTRIP start play=%u left=%d"), Current.Info.play_index, bPitchStripLefty ? 1 : 0);
	}
	if (bMotionShots && Current.bValid)
	{
		// The first three pitches for the pitcher and the catcher; then the first ball hit,
		// the first swing and miss, and the first pitch taken, for the batter.
		const int32 Index = (int32)Current.Info.play_index;
		const bool bHit = Current.Info.contact_s >= 0.f;
		if (Index >= 1 && Index <= 3)
		{
			MotionStrip = Index - 1;
		}
		else if (Index > 3 && BatNote.bSwing && bHit && !bStripDone[3])
		{
			MotionStrip = 3;
		}
		else if (Index > 3 && BatNote.bSwing && !bHit && !bStripDone[4])
		{
			MotionStrip = 4;
		}
		else if (Index > 3 && BatNote.bBat && !BatNote.bSwing && !bStripDone[5])
		{
			MotionStrip = 5;
		}
	}
	NoteCatches();
	NoteSignals();
	NoteSlides();
	NoteSounds();
	if (Crew)
	{
		Crew->SetSignals(Signals);
	}
	if (bStagingLog)
	{
		static const TCHAR* const Kinds[6] = { TEXT("none"), TEXT("strike"), TEXT("out"), TEXT("safe"), TEXT("foul"), TEXT("fair") };
		for (const FBbSignal& S : Signals)
		{
			UE_LOG(LogBb, Display, TEXT("BB_SIGNAL play=%u t=%.2f of %.2f umpire=%d %s at=(%.1f, %.1f) \"%s\""), Current.Info.play_index, S.T, Current.Info.duration_s, S.Umpire, Kinds[(int32)S.Kind], S.At.X, S.At.Y, UTF8_TO_TCHAR(Current.Info.summary));
		}
	}
	ReadyUntil = Current.bValid && Current.Info.contact_s >= 0.f ? Current.Info.contact_s + 0.3f : 0.8f;
	AwardedLeadEnd.Reset();
	if (Sim && Current.bValid && IsTake(Current.Info))
	{
		// A runner the pitch's end leaves far from where he stood was awarded a base (the
		// others walk back to their leads).
		BbFrame First, Last;
		if (Sim->Sample(Current, 0.f, First) && Sim->Sample(Current, Current.Info.duration_s, Last))
		{
			for (uint32 F = 0; F < First.n_actors; ++F)
			{
				const BbActor& Was = First.actors[F];
				if ((Was.agent & 0x80) || Was.agent == Current.Info.batter)
				{
					continue;
				}
				for (uint32 L = 0; L < Last.n_actors; ++L)
				{
					const BbActor& Now = Last.actors[L];
					if (Now.agent == Was.agent && FVector2D(Now.pos[0] - Was.pos[0], Now.pos[1] - Was.pos[1]).Size() > 10.0)
					{
						// His lead ends where his shuffle has come to a stop (the first rest
						// after he has moved); the jog to the base begins after it.
						float StopT = Current.Info.call_s;
						bool bMoved = false;
						FVector2D Prev(Was.pos[0], Was.pos[1]);
						for (float T = 0.05f; T < Current.Info.duration_s; T += 0.05f)
						{
							BbFrame At;
							if (!Sim->Sample(Current, T, At))
							{
								break;
							}
							for (uint32 K = 0; K < At.n_actors; ++K)
							{
								if (At.actors[K].agent != Was.agent)
								{
									continue;
								}
								const FVector2D P(At.actors[K].pos[0], At.actors[K].pos[1]);
								const bool bStill = (P - Prev).Size() < 0.0005;
								bMoved = bMoved || !bStill;
								if (bMoved && bStill)
								{
									StopT = T;
									T = Current.Info.duration_s;
								}
								Prev = P;
								break;
							}
						}
						AwardedLeadEnd.Add(Was.agent, StopT);
					}
				}
			}
		}
	}
	BbFrame Start;
	if (!Sim || !Current.bValid || !SampleDrawn(Current, 0.f, Start))
	{
		return;
	}
	PitchFrom = ToUE(Start.ball);
	const float Contact = Current.Info.contact_s;
	if (Contact >= 0.f)
	{
		// Hit: the mitt goes to where the pitch was heading, and he is up at once.
		CrouchUntil = Contact + 0.12f;
		// Read the flight, including caught fouls (which are scored as outs).
		// A second out, a high ball still near home is the catcher's to pursue.
		BbFrame Pop;
		if (Current.Info.duration_s >= Contact + 1.f && SampleDrawn(Current, Contact + 1.f, Pop)
			&& Pop.holder < 0 && Pop.ball[2] > 5.f && Pop.ball[1] < FMath::Abs(Pop.ball[0])
			&& FVector2D(Pop.ball[0], Pop.ball[1]).Size() < 7.0)
		{
			bMaskToss = true;
			MaskOut = FVector::ZeroVector;
		}
		const float Ta = FMath::Max(Contact - 0.03f, 0.f), Tb = FMath::Max(Contact - 0.004f, 0.f);
		BbFrame A, B;
		if (Tb > Ta && SampleDrawn(Current, Ta, A) && SampleDrawn(Current, Tb, B) && B.ball[1] < A.ball[1] - 1e-3f)
		{
			const float K = (MittPlaneY - B.ball[1]) / (B.ball[1] - A.ball[1]);
			PitchEndAt = ToUE(B.ball[0] + K * (B.ball[0] - A.ball[0]), MittPlaneY, FMath::Max(0.05f, B.ball[2] + K * (B.ball[2] - A.ball[2])));
			PitchEndT = Tb + K * (Tb - Ta);
		}
		return;
	}
	// Taken or missed: the ball stops in the mitt. When it first gets there:
	BbFrame Last;
	if (!SampleDrawn(Current, Current.Info.duration_s, Last) || FMath::Abs(Last.ball[1] - MittPlaneY) > 0.4f)
	{
		return;
	}
	const FVector End = ToUE(Last.ball);
	for (float T = 0.2f; T <= Current.Info.duration_s + 0.005f; T += 0.005f)
	{
		BbFrame F;
		if (SampleDrawn(Current, T, F) && (ToUE(F.ball) - End).SizeSquared() < 9.0)
		{
			PitchEndT = T;
			PitchEndAt = End;
			CrouchUntil = T + ReceiveHoldS;
			PlanCatcherReturn(Last);
			break;
		}
	}
}

float ABbDirector::EndHoldSeconds() const
{
	if (Return.Release >= 0.f)
	{
		// Finish both the runner track and the pitcher's reception.
		return FMath::Max(0.f, Return.Done - Current.Info.duration_s);
	}
	return bHomeRun ? HrHoldS : bFoulOut ? FoulOutHoldS : Current.Info.exit_velocity_mps > 0.f ? 2.5f : 0.7f;
}

static FVector LobAt(const FVector& From, const FVector& To, float Flight, float U)
{
	return FMath::Lerp(From, To, U) + FVector(0, 0, 4.9 * Flight * Flight * U * (1.f - U));
}

FVector ABbDirector::FCatcherReturn::BallAt(float T) const
{
	const float U = FMath::Clamp((T - Release) / Flight, 0.f, 1.f);
	return LobAt(Hand, Glove, Flight, U);
}

void ABbDirector::PlanCatcherReturn(const BbFrame& Last)
{
	const BbPlayInfo& Info = Current.Info;
	// Only an ordinary ball or strike with the at-bat continuing. A play on a runner,
	// an award, or a change of sides still uses the actual end of that play.
	if (!FBbPitchReturnTiming::Eligible(Info, Before, !Throws.IsEmpty()))
	{
		return;
	}
	const BbActor* Catcher = nullptr;
	const BbActor* Pitcher = nullptr;
	for (uint32 I = 0; I < Last.n_actors; ++I)
	{
		const BbActor& A = Last.actors[I];
		if ((A.agent & 0xff) == 0x82) Catcher = &A;
		if ((A.agent & 0xff) == 0x81) Pitcher = &A;
	}
	if (!Catcher || !Pitcher) return;

	Return.Catcher = Catcher->agent;
	Return.Pitcher = Pitcher->agent;
	const float ArmSide = Sim->ThrowsLeft(Catcher->agent) ? -0.35f : 0.35f;
	Return.Hand = FVector(Catcher->pos[0] + ArmSide, Catcher->pos[1], 1.8);
	Return.Glove = FVector(Pitcher->pos[0], Pitcher->pos[1], 1.4 + Park->GroundZ(Pitcher->pos[0], Pitcher->pos[1]));
	const float Flight = FMath::Clamp(float((Return.Glove - Return.Hand).Size()) / ResetThrowMps, 0.35f, 2.5f);
	// Let the crouch blend out before the throw blends in. Switching directly
	// between the two coded poses drops the crouch in a single frame.
	Return.Plan(PitchEndT, MotionBlendS, ThrowReleaseS, Flight, GloveInS);
	CrouchUntil = Return.Rise;

	FThrowNote& Throw = Throws.AddDefaulted_GetRef();
	Throw.Agent = Return.Catcher;
	Throw.ReleaseAt = Return.Release;
	Throw.bFrom = true;
	Throw.From = ToUE(Return.Hand.X, Return.Hand.Y, Return.Hand.Z);
	FCatchNote& Catch = Catches.AddDefaulted_GetRef();
	Catch.Agent = Return.Pitcher;
	Catch.T = Return.Release + Return.Flight;
	Catch.At = ToUE(Return.Glove.X, Return.Glove.Y, Return.Glove.Z);
	const FVector Prev = Return.BallAt(Catch.T - SimTickS);
	Catch.Prev = ToUE(Prev.X, Prev.Y, Prev.Z);
	Catch.Incoming = (Catch.Prev - Catch.At).GetSafeNormal();
	Throw.Yaw = (Catch.At - Throw.From).Rotation().Yaw;
	if (bStagingLog)
	{
		UE_LOG(LogBb, Display, TEXT("BB_PITCH_RETURN play=%u mitt=%.3f release=%.3f arrival=%.3f"), Info.play_index, PitchEndT, Return.Release, Catch.T);
	}
}

void ABbDirector::NoteThrows(float From, float To)
{
	// Every frame from just after the last one sampled up to To, at least every 0.1 s: a
	// fielder holding the ball with a throw to make says when he lets go (release_in_s).
	if (To <= From)
	{
		return;
	}
	for (float S = FMath::Max(From + 0.1f, 0.f);; S += 0.1f)
	{
		const float At = FMath::Min(S, To);
		BbFrame F;
		if (SampleDrawn(Current, At, F) && F.holder >= 0 && F.release_in_s >= 0.f)
		{
			AddThrow((uint16)F.holder, At + F.release_in_s);
		}
		if (At >= To)
		{
			break;
		}
	}
}

void ABbDirector::AddThrow(uint16 Agent, float ReleaseAt)
{
	if (Throws.ContainsByPredicate([&](const FThrowNote& N) { return N.Agent == Agent && FMath::Abs(N.ReleaseAt - ReleaseAt) < 0.05f; }))
	{
		return;
	}
	// He turns toward where the ball goes: from his feet at the release to the ball a moment
	// into its flight.
	FThrowNote N;
	N.Agent = Agent;
	N.ReleaseAt = ReleaseAt;
	BbFrame AtRelease, InFlight, Gone;
	FVector Foot = FVector::ZeroVector;
	if (SampleDrawn(Current, ReleaseAt, AtRelease))
	{
		for (uint32 I = 0; I < AtRelease.n_actors; ++I)
		{
			if (AtRelease.actors[I].agent == Agent)
			{
				Foot = ToUE(AtRelease.actors[I].pos);
			}
		}
	}
	N.Yaw = SampleDrawn(Current, ReleaseAt + 0.35f, InFlight) ? (ToUE(InFlight.ball) - Foot).Rotation().Yaw : YawToPlate(Foot);
	// Where the sim lets it go: the ball as its flight starts (two moments on, carried back).
	BbFrame Later;
	if (SampleDrawn(Current, ReleaseAt + 0.004f, Gone) && SampleDrawn(Current, ReleaseAt + 0.008f, Later) && Gone.holder < 0 && Later.holder < 0)
	{
		const FVector A = ToUE(Gone.ball), B = ToUE(Later.ball);
		N.From = A - (B - A);
		N.bFrom = (N.From - Foot).Size() < 350.0;
	}
	Throws.Add(N);
}

void ABbDirector::NoteCatches()
{
	// The whole pitch, a fiftieth of a second at a time: each moment the ball passes into a
	// fielder's hands (found to the millisecond), and each throw he then has to make.
	Catches.Reset();
	StripCatch = -1;
	StripThrow = -1;
	if (!Sim || !Current.bValid)
	{
		return;
	}
	const float End = Current.Info.duration_s;
	auto SampleFoot = [&](uint16 Agent, float Time, FVector& Out)
	{
		BbFrame F;
		if (SampleDrawn(Current, FMath::Clamp(Time, 0.f, End), F))
		{
			for (uint32 I = 0; I < F.n_actors; ++I)
			{
				if (F.actors[I].agent == Agent)
				{
					Out = ToUE(F.actors[I].pos);
					return true;
				}
			}
		}
		return false;
	};
	int32 Prev = -1, LastHolder = -1;
	float PrevT = 0.f;
	for (float T = 0.f;; T += 0.02f)
	{
		const float At = FMath::Min(T, End);
		BbFrame F;
		if (!SampleDrawn(Current, At, F))
		{
			break;
		}
		if (F.holder >= 0 && F.holder != Prev)
		{
			float Lo = PrevT, Hi = At;
			BbFrame M, Free = F;
			bool bFree = false;
			for (int32 K = 0; K < 6 && Hi - Lo > 0.0008f; ++K)
			{
				const float Mid = 0.5f * (Lo + Hi);
				if (SampleDrawn(Current, Mid, M) && M.holder == F.holder)
				{
					Hi = Mid;
				}
				else
				{
					Lo = Mid;
					Free = M;
					bFree = true;
				}
			}
			if (!bFree)
			{
				bFree = At > 0.f && SampleDrawn(Current, Lo, Free) && Free.holder != F.holder;
			}
			// Where the ball is as he takes it: the timeline has the ball at each step of the
			// sim, and in the step that ends with the catch it jumps to his holding point. So
			// the two steps before, carried on one more.
			BbFrame One, Two;
			if (bFree && Free.holder < 0 && Lo > 2.f * SimTickS && SampleDrawn(Current, Lo - SimTickS, One) && SampleDrawn(Current, Lo - 2.f * SimTickS, Two) && One.holder < 0 && Two.holder < 0)
			{
				FCatchNote N;
				N.Agent = (uint16)F.holder;
				N.T = Hi;
				N.Prev = ToUE(One.ball);
				N.At = N.Prev + (N.Prev - ToUE(Two.ball));
				N.At.Z = FMath::Max(N.At.Z, 4.0);
				N.bThrown = LastHolder >= 0;
				N.Incoming = (ToUE(Two.ball) - N.Prev).GetSafeNormal();
				// Some timelines interpolate toward the 1.2 m holding point
				// before ownership changes. Read two earlier, free samples.
				BbFrame Three;
				if (!N.bThrown && Lo > 3 * SimTickS && SampleDrawn(Current, Lo - 3 * SimTickS, Three) && Three.holder < 0)
				{
					const FVector A = ToUE(Three.ball), B = ToUE(Two.ball);
					N.Incoming = (A - B).GetSafeNormal();
					if (A.Z <= 12 && B.Z <= 12 && FMath::Abs(A.Z - B.Z) < 1.5)
					{
						N.bRoll = true;
						N.RollFrom = B;
						N.RollTime = Lo - 2 * SimTickS;
						N.RollVelocity = (B - A) / SimTickS;
						N.At = N.RollAt(Hi);
					}
				}
				FVector BeforeTake, AtTake;
				const bool bRoute = SampleFoot(N.Agent, Hi - 0.2f, BeforeTake) && SampleFoot(N.Agent, Hi, AtTake);
				const double Mps = bRoute ? FVector::Dist2D(AtTake, BeforeTake) / 20.0 : -1.0;
				N.bRunningCatch = !N.bThrown && Mps >= 1.5 && (N.Agent & 0x7f) >= 3;
				if (N.bRunningCatch)
				{
					N.Center = AtTake;
				}
				if (N.bRunningCatch && N.At.Z < 45
					&& SampleFoot(N.Agent, Hi - 0.14f, N.PreviousStep) && SampleFoot(N.Agent, Hi + 0.14f, N.NextStep))
				{
					// Field the ball ahead of the shoe. Take it off the glove
					// foot in front, or over the other knee on the backhand.
					const FVector Along = (AtTake - BeforeTake).GetSafeNormal2D();
					const FVector Across = FVector(Along.Y, -Along.X, 0) * (Sim->ThrowsLeft(N.Agent) ? -1.0 : 1.0);
					if (N.bRoll)
					{
						// Move the stance, never the incoming grounder.
						const double SideAt = (N.At - AtTake) | Across;
						const FVector Lead = AtTake + Along * 38. + Across * (SideAt < -8 ? -24. : 24.);
						const FVector Delta = (N.At - Lead).GetClampedToMaxSize2D(65.);
						N.StanceShift = FVector(Delta.X, Delta.Y, 0.);
						N.Center += N.StanceShift;
						N.PreviousStep += N.StanceShift;
						N.NextStep += N.StanceShift;
					}
					const FVector BallOffset = N.At - N.Center;
					const double Side = (BallOffset | Across) < -8.0 ? -1.0 : 1.0;
					// A wide base, and the ball out in front of the toes where he can see it
					// into the glove: not between his feet (Vizquel, Sakamoto, Kikuchi).
					const double Wide = FMath::Clamp(FMath::Abs(BallOffset | Across) * 0.5 + 12.0, 30.0, 42.0);
					const double Depth = FMath::Clamp((BallOffset | Along) - 48.0, -58.0, 30.0);
					N.SupportFoot = Side > 0 ? 0 : 1;
					N.Support = N.Center + Across * (Wide * Side) + Along * Depth;
					N.PreviousStep -= Across * (24 * Side);
					N.NextStep -= Across * (24 * Side);
				}
				N.Mps = (float)((N.Prev - ToUE(Two.ball)).Size() / SimTickS / 100.0);
				Catches.Add(N);
				if (bStagingLog)
				{
					UE_LOG(LogBb, Display, TEXT("BB_CATCHRUN play=%u agent=0x%03x t=%.2f run_mps=%.2f thrown=%d ball_z_cm=%.0f"), Current.Info.play_index, N.Agent, Hi, Mps, N.bThrown ? 1 : 0, N.At.Z);
				}
			}
			if (F.release_in_s >= 0.f)
			{
				AddThrow((uint16)F.holder, At + F.release_in_s);
			}
		}
		if (F.holder >= 0)
		{
			LastHolder = F.holder;
		}
		Prev = F.holder;
		PrevT = At;
		if (At >= End)
		{
			break;
		}
	}
	// A final throw to a man set on first. The sim can start his shuffle
	// off the bag after the catch. Keep the plant fixed as his root moves.
	if (!Catches.IsEmpty())
	{
		FCatchNote& Last = Catches.Last();
		BbFrame Take, Finish;
		if (Last.bThrown && (Last.Agent & 0xff) == 0x83 &&
			SampleDrawn(Current, Last.T, Take) && SampleDrawn(Current, End, Finish) &&
			Finish.holder == Last.Agent)
		{
			const BbPark& Pk = Sim->Park();
			const FVector2D First(Pk.bases[0][0], Pk.bases[0][1]);
			auto FromFirst = [&](const BbFrame& F)
			{
				for (uint32 I = 0; I < F.n_actors; ++I)
				{
					const BbActor& A = F.actors[I];
					if (A.agent == Last.Agent)
					{
						return FVector2D::Distance(First, FVector2D(A.pos[0], A.pos[1]));
					}
				}
				return TNumericLimits<double>::Max();
			};
			Last.bFinishFirst = FromFirst(Take) < 0.05 && FromFirst(Finish) <= BagStandM;
			// A shoe can reach the bag from anywhere a man is counted as on it.
			Last.bPlantFirst = FromFirst(Take) <= BagStandM && FromFirst(Finish) <= BagStandM;
		}
	}
	// Which throws are quick tosses: a short feed to the next man to take the ball.
	for (FThrowNote& Tn : Throws)
	{
		const FCatchNote* Next = nullptr;
		for (const FCatchNote& Cn : Catches)
		{
			if (Cn.Agent != Tn.Agent && Cn.T > Tn.ReleaseAt && Cn.T < Tn.ReleaseAt + 3.f && (!Next || Cn.T < Next->T))
			{
				Next = &Cn;
			}
		}
		// The timeline names no target for a throw (only who holds the ball and when he lets
		// go), so the receiver is taken as the intended man only when he takes it at a base
		// (the aimed base's man); a ball taken anywhere else, by a backup or a runner-side
		// man, is not drawn as a snap throw.
		bool bAtBase = false;
		if (Next)
		{
			const FVector Bases[4] = {ToUE(0, 0, 0), ToUE(19.4, 19.4, 0), ToUE(0, 38.8, 0), ToUE(-19.4, 19.4, 0)};
			for (const FVector& B : Bases)
			{
				bAtBase |= (Next->At - B).Size2D() <= QuickBaseCm;
			}
		}
		if (Next && Tn.bFrom && bAtBase)
		{
			Tn.Quick = 1.f - FMath::SmoothStep(QuickNearCm, QuickFarCm, (float)(Next->At - Tn.From).Size2D());
		}
		// Anchor each stance to the actual route. A running feed can cross the
		// target line sideways, so a forward-speed estimate alone will skate.
		Tn.bSteps = Tn.bFrom && (Tn.Agent & 0x7f) >= 3
			&& SampleFoot(Tn.Agent, Tn.ReleaseAt - 0.43f, Tn.Gather)
			&& SampleFoot(Tn.Agent, Tn.ReleaseAt - 0.215f, Tn.Drive)
			&& SampleFoot(Tn.Agent, Tn.ReleaseAt - 0.025f, Tn.Plant)
			&& SampleFoot(Tn.Agent, Tn.ReleaseAt, Tn.ReleaseFoot)
			&& SampleFoot(Tn.Agent, Tn.ReleaseAt + 0.17f, Tn.Recover);
		if (Tn.bSteps)
		{
			Tn.Run = FMath::SmoothStep(80.f, 260.f, float((Tn.Plant - Tn.Drive).Size2D() / 0.19));
			Tn.bFlip = Tn.From.Z - Tn.Plant.Z < 115.0;
			if (Tn.bFlip)
			{
				Tn.Quick = 1.f;
			}
			// Only hop with the ball secured and enough time for both contacts.
			const FCatchNote* Taken = nullptr;
			for (const FCatchNote& Cn : Catches)
			{
				if (Cn.Agent == Tn.Agent && Cn.T < Tn.ReleaseAt && (!Taken || Cn.T > Taken->T))
				{
					Taken = &Cn;
				}
			}
			// Count the approach once. If he is still running across the
			// throw or retreating, let him throw off that stride instead.
			const FVector Axis = FRotator(0, Tn.Yaw, 0).Vector();
			const FVector Route = Tn.ReleaseFoot - Tn.Gather;
			const double Along = Route | Axis;
			Tn.bHop = Along >= -25. && (Route - Axis * Along).Size2D() < 65.
				&& IsOutfielder(Tn.Agent) && Taken && Tn.ReleaseAt - Taken->T >= 0.55f
				&& Next && (Next->At - Tn.From).Size2D() >= 3000.0 && !Tn.bFlip;
			if (Next && Taken && !Tn.bFlip && Skel.Ok())
			{
				const double Travel = Tn.bHop ? FMath::Max(60., FThrowNote::HopCm - Along) : FMath::Lerp(86., 51., double(Tn.Quick));
				const double Distance = (Next->At - Tn.From).Size2D();
				Tn.Advance = Axis * FMath::Min(Travel, 0.06 * Distance);
				Tn.RunOut = Tn.bHop ? Tn.Advance - Axis * (FThrowNote::HopCm - FThrowNote::HopTravelCm) : Tn.Advance * 0.68;
				Tn.RejoinAt = FMath::Lerp(Tn.ReleaseAt, Next->T, 0.88f);
			}
		}
		if (bStagingLog)
		{
			// The ball's speed just after the release, read from the timeline's ball positions.
			float BallMps = -1.f;
			BbFrame B0, B1;
			if (SampleDrawn(Current, Tn.ReleaseAt + 0.04f, B0) && SampleDrawn(Current, Tn.ReleaseAt + 0.08f, B1))
			{
				BallMps = (ToUE(B1.ball) - ToUE(B0.ball)).Size() / 100.f / 0.04f;
			}
			UE_LOG(LogBb, Display, TEXT("BB_TOSSSPEED play=%u agent=0x%03x ball_mps=%.1f"), Current.Info.play_index, Tn.Agent, BallMps);
			UE_LOG(LogBb, Display, TEXT("BB_TOSS play=%u agent=0x%03x release=%.2f from_known=%d from_z_cm=%.0f next_taker=%s feed_cm=%.0f at_base=%d quick=%.2f"), Current.Info.play_index, Tn.Agent, Tn.ReleaseAt, Tn.bFrom ? 1 : 0, Tn.From.Z, Next ? *FString::Printf(TEXT("0x%03x"), Next->Agent) : TEXT("none"), Next ? (Next->At - Tn.From).Size2D() : -1.0, bAtBase ? 1 : 0, Tn.Quick);
		}
	}
	if (bMotionShots && MotionStrip < 0 && Current.Info.play_index > 3)
	{
		// The strips of the field: a batted ball taken and thrown by the same man (not the
		// pitcher or the catcher); then, another pitch, a throw taken.
		for (int32 C = 0; C < Catches.Num() && MotionStrip < 0; ++C)
		{
			const FCatchNote& N = Catches[C];
			if ((N.Agent & 0x7F) < 3)
			{
				continue;
			}
			if (!N.bThrown && !bStripDone[6])
			{
				for (int32 W = 0; W < Throws.Num(); ++W)
				{
					if (Throws[W].Agent == N.Agent && Throws[W].bFrom && Throws[W].ReleaseAt > N.T && Throws[W].ReleaseAt < N.T + 3.f)
					{
						MotionStrip = 6;
						StripCatch = C;
						StripThrow = W;
						break;
					}
				}
			}
			else if (N.bThrown && bStripDone[6] && !bStripDone[7])
			{
				MotionStrip = 7;
				StripCatch = C;
			}
		}
	}
}

FVector2D ABbDirector::Dugout(uint16 Agent) const
{
	// The dugouts are the sim's openings in the stands' wall (physics-spec §9.5): home on the
	// first-base side, away on the third-base side. A player walking off goes in at the middle
	// of the opening and disappears under the roof.
	return Park->DugoutDoor((Agent >> 8) != 0 ? 1.0 : -1.0);
}

FVector2D ABbDirector::DugoutEntry(uint16 Agent, const FVector2D& To, bool bNew) const
{
	FVector2D From = Dugout(Agent);
	const double Side = (Agent >> 8) ? 1.0 : -1.0;
	const bool bPinchRunner = bNew && (Agent & 0x80) == 0;
	if (bPinchRunner)
	{
		// The door is 1.5 m under the roof. Start clear of it and the departing
		// runner, even when the trip to the opposite base exceeds ResetEnterMaxM.
		return From - FVector2D(Side * 3.0, 0.0);
	}
	if (bNew && (Agent & 0xff) == 0x81)
	{
		// Leave the middle of the opening for the pitcher coming off.
		From += FVector2D(Side * 2.0, 2.0);
	}
	const double Dist = (To - From).Size();
	return Dist > ResetEnterMaxM ? To + (From - To) * (ResetEnterMaxM / Dist) : From;
}

bool ABbDirector::SampleDrawn(const FBbPlay& Play, float T, BbFrame& Out) const
{
	if (!Sim->Sample(Play, T, Out))
	{
		return false;
	}
	// The sim's ground is level; the drawn field has the mound's height (park-visuals §2).
	// The ball is never drawn under the drawn ground: a ball in the air is where the sim has
	// it. (Players are stood on the drawn ground where they are posed, in Tick.)
	const float Under = (float)Park->GroundZ(Out.ball[0], Out.ball[1]);
	if (Under > 0.f)
	{
		Out.ball[2] = FMath::Max(Out.ball[2], Under + 0.037f);
	}
	return true;
}

void ABbDirector::CarryFigure(const TArray<FFigureState>& Old, int32 Slot, uint16 Agent, int32 Walking)
{
	FigureState[Slot].ResetTurn();
	// Only take a pose from an exit slot when that specific player rejoins.
	const int32 First = Walking == INDEX_NONE ? 0 : MaxActors + Walking;
	const int32 End = Walking == INDEX_NONE ? MaxActors : First + 1;
	for (int32 J = First; J < End; ++J)
	{
		if (Old[J].Agent != Agent)
		{
			continue;
		}
		if (J != Slot)
		{
			// Another figure takes him over where the last one left him. Its tint (Team)
			// belongs to the figure, so it stays; its clip restarts.
			FFigureState& St = FigureState[Slot];
			St.Agent = Agent;
			St.Pos = Old[J].Pos;
			St.Yaw = Old[J].Yaw;
			St.SpeedCm = Old[J].SpeedCm;
			St.Gait = -1;
			St.Manual = nullptr;
			St.Motion = Old[J].Motion;
			St.MotionW = Old[J].MotionW;
			St.MotionT = Old[J].MotionT;
			St.Off = Old[J].Off;
		}
		return;
	}
}

// Keep the scoreboard and the outgoing play on the current roster until BeginPlayback.
const BbPlayer* ABbDirector::FieldPlayer(uint16 Agent) const
{
	return bReset ? NextPlay.Player(Agent) : Sim->Player(Agent);
}

const BbPlayer* ABbDirector::FigurePlayer(int32 Slot, uint16 Agent) const
{
	if (Exits.IsValidIndex(Slot - MaxActors))
	{
		return Exits[Slot - MaxActors].Player.GetPtrOrNull();
	}
	return FieldPlayer(Agent);
}

bool ABbDirector::StartReset(const FBbPlay& Next)
{
	BbFrame From, To;
	// The next pitch begins with its delivery: a runner's first knot (his primary lead) can be
	// before the release (agent-models §6.1), and everyone else holds his place until then.
	if (!SampleDrawn(Current, Current.Info.duration_s, From) || !SampleDrawn(Next, -PreRoll, To) || To.n_actors == 0)
	{
		return false;
	}
	// StartReset can overlap the tail of a routine pitch. From still names the endpoints
	// so any change from today's lead to the next one starts where the sim leaves him.
	ResetLeadLeft = FMath::Max(0.f, Current.Info.duration_s - PlayTime);
	// Start both a return walk and a change-of-sides exit where his feet landed.
	for (uint32 I = 0; I < From.n_actors; ++I)
	{
		BbActor& A = From.actors[I];
		ClearForRunner(A, PlayTime);
		for (const FSlideNote& N : Slides)
		{
			if (N.Agent == A.agent && N.FrozenAt >= 0.f)
			{
				A.pos[0] = N.At.Y / 100.0;
				A.pos[1] = N.At.X / 100.0;
			}
		}
		for (const FFigureState& St : FigureState)
		{
			if (A.agent == From.holder && St.Agent == A.agent)
			{
				A.pos[0] += St.BagStepM.X;
				A.pos[1] += St.BagStepM.Y;
				break;
			}
		}
	}
	NoteBat(Next, NextBatNote);
	auto Find = [](const BbFrame& F, uint16 Agent) -> const BbActor*
	{
		for (uint32 I = 0; I < F.n_actors; ++I)
		{
			if (F.actors[I].agent == Agent)
			{
				return &F.actors[I];
			}
		}
		return nullptr;
	};
	// Fielders carry 0x80 plus their position in the low byte: 1 the pitcher, 2 the catcher.
	auto AtPosition = [](const BbFrame& F, int32 Position) -> const BbActor*
	{
		for (uint32 I = 0; I < F.n_actors; ++I)
		{
			if ((F.actors[I].agent & 0xFF) == (0x80 | Position))
			{
				return &F.actors[I];
			}
		}
		return nullptr;
	};
	const BbActor* WasPitcher = AtPosition(From, 1);
	const BbActor* Pitcher = AtPosition(To, 1);
	const bool bSideChange = WasPitcher && Pitcher && (WasPitcher->agent >> 8) != (Pitcher->agent >> 8);
	// A replacement inherits the agent ID, but starts a new walk. The old
	// player can still be heading to the dugout in a separate exit slot.
	auto Replaced = [this, &Next](uint16 Agent)
	{
		return !Next.MatchesPlayer(Agent, Current.Player(Agent));
	};
	// Figures follow their player into his slot for the reset (the next pitch's order).
	const TArray<FFigureState> Old = FigureState;

	// Everyone in the next pitch first, in its order, so the hand-over to the play is seamless.
	Movers.Reset();
	for (uint32 I = 0; I < To.n_actors; ++I)
	{
		const BbActor& A = To.actors[I];
		FResetMover M;
		M.Agent = A.agent;
		M.To = FVector2D(A.pos[0], A.pos[1]);
		const bool bNew = Replaced(A.agent);
		const BbActor* Was = bNew ? nullptr : Find(From, A.agent);
		const int32 Walking = Was ? INDEX_NONE : Exits.IndexOfByPredicate([&](const FExitSlot& X) { return X.Rejoins(Next, A.agent); });
		const bool bTurns = Was || Walking != INDEX_NONE;
		// At a change of sides the fielders taking the field jog all the way from their dugout.
		const bool bTakesField = bSideChange && (A.agent & 0x80) != 0;
		// A pinch hitter can take the same batting slot as the man he replaces.
		const bool bBatter = A.agent == Next.Info.batter;
		const bool bWalkUp = bBatter && (A.agent != Current.Info.batter || !Was);
		if (Was)
		{
			M.From = FVector2D(Was->pos[0], Was->pos[1]);
		}
		else if (Walking != INDEX_NONE)
		{
			// Still on his way off, and in the next pitch after all: he comes back from there.
			M.From = ExitAt(Exits[Walking].Move);
			EndExit(Walking, TEXT("rejoined"));
		}
		else
		{
			// Only the incoming hitter was on deck. At a change of sides the
			// fielders jog the whole way from the door.
			M.From = bBatter ? Park->OnDeckCircle(A.agent) :
				bTakesField ? Dugout(A.agent) : DugoutEntry(A.agent, M.To, bNew);
		}
#if !UE_BUILD_SHIPPING
		if (bStagingLog && bNew && !bBatter && (A.agent & 0x80) == 0)
		{
			const double Gap = (M.From - Park->OnDeckCircle(Next.Info.batter)).Size();
			const FVector2D Offset = M.From - Dugout(A.agent);
			UE_LOG(LogBb, Display, TEXT("BB_PINCH_RUNNER play=%u agent=0x%03x deck_gap_m=%.2f door_offset_m=(%.2f,%.2f) travel_m=%.2f"),
				Next.Info.play_index, A.agent, Gap, Offset.X, Offset.Y, (M.To - M.From).Size());
			if (Gap <= OnDeckClearanceM || !AtPinchRunnerEntrance(A.agent >> 8, Offset))
			{
				UE_LOG(LogBb, Error, TEXT("BB_PINCH_RUNNER expected a start just outside the dugout, clear of the on-deck hitter"));
				FPlatformMisc::RequestExitWithStatus(false, 1);
				return false;
			}
		}
#endif
		const float Dist = (M.To - M.From).Size();
		M.SpeedMps = Dist < ResetWalkWithinM ? ResetWalkMps : ResetJogMps;
		if (bWalkUp)
		{
			// Walk the whole way, even when that takes longer than ResetMaxSeconds.
			M.SpeedMps = ResetWalkMps;
		}
		else if (bTakesField)
		{
			M.SpeedMps = SideChangeJogMps;
		}
		// He quickens rather than keep the next pitch waiting, but only up to a jog: a
		// sprint (or faster than legs go) back to his spot looks wrong.
		else if (TravelSeconds(Dist, M.SpeedMps, ResetAccelMps2) > ResetMaxSeconds)
		{
			M.SpeedMps = FMath::Max(M.SpeedMps, SpeedFor(Dist, ResetMaxSeconds, ResetAccelMps2, ResetHurryMps));
		}
		// Someone already on the field with a real way to go turns toward it before he sets
		// off; a short move is a shuffle and needs no turn.
		M.Depart = bTurns && Dist >= ShuffleMaxM ? ResetTurnS : 0.f;
		M.bFinishLead = Was && ResetLeadLeft > 0.f && !(M.Agent & 0x80) && M.Agent != Current.Info.batter;
		if (M.bFinishLead)
		{
			M.Depart += ResetLeadLeft;
		}
		Movers.Add(M);
		if (bTurns)
		{
			CarryFigure(Old, I, A.agent, Walking);
		}
		else
		{
			// Even the same figure and agent can now represent a new person.
			FigureState[I].Agent = 0xFFFF;
		}
	}
	// Then whoever is leaving (the retired batter, a runner who scored, the side going in):
	// they walk to their dugout in figures of their own, through the reset and on into the
	// next pitch if they need to. Even on the third out, strike three is a walk off.
	int32 Leaving = 0;
	for (uint32 I = 0; I < From.n_actors; ++I)
	{
		const BbActor& A = From.actors[I];
		if (!Find(To, A.agent) || Replaced(A.agent))
		{
			AddExit(Old, A.agent, FVector2D(A.pos[0], A.pos[1]), bSideChange);
			++Leaving;
		}
	}
	ResetDuration = 0.6f;
	float WalkUpAt = 0.f;
	if (bSideChange)
	{
		const BbPlayer* Leadoff = Next.Player(Next.Info.batter);
		// The next half inning does not start with the last one's fielders still out there.
		for (const FExitSlot& X : Exits)
		{
			if (X.bActive)
			{
				const float Left = X.Move.Depart + TravelSeconds((X.Move.To - X.Move.From).Size(), X.Move.SpeedMps, ResetAccelMps2) - ExitClock;
				ResetDuration = FMath::Max(ResetDuration, Left);
				// The catcher crosses the walk-up path. The hitter himself may still be
				// jogging off under a different agent ID. Let both get inside first.
				if ((X.Move.Agent & 0xff) == 0x82 || (Leadoff && X.Player && X.Player->player_id == Leadoff->player_id))
				{
					WalkUpAt = FMath::Max(WalkUpAt, Left + ResetTurnS);
				}
			}
		}
	}
	for (FResetMover& M : Movers)
	{
		if (bSideChange && M.Agent == Next.Info.batter)
		{
			M.Depart = FMath::Max(M.Depart, WalkUpAt);
		}
		// If the batter arrives last, he still needs time to take his grip before
		// the next pitch starts with the bat already in its simulated stance.
		const float Dist = (M.To - M.From).Size();
		const bool bArriving = Dist >= 1e-3f && NextBatNote.bBat && (M.Agent & 0x80) == 0
			&& FVector2D::DistSquared(M.To, NextBatNote.Spot) < 0.04;
		ResetDuration = FMath::Max(ResetDuration, M.Depart + TravelSeconds(Dist, M.SpeedMps, ResetAccelMps2) + (bArriving ? SetLeadS : 0.f));
	}

	// The ball: whoever ended the play with it throws it to the pitcher so that it reaches
	// him as he gets back to the mound. If nobody has it (a home run, a foul into the seats)
	// the catcher throws a new one. At a change of sides nothing is thrown.
	ResetThrower = -1;
	ResetThrowFirstClip = -1.f;
	ResetBallFrom = FVector(From.ball[0], From.ball[1], From.ball[2]);
	ResetBallTo = Pitcher ? FVector(Pitcher->pos[0], Pitcher->pos[1], 1.4) : FVector(0.0, Sim->Park().rubber_m, 1.4);
	if (!bSideChange && Pitcher && !Replaced(Pitcher->agent) && Return.Release < 0.f)
	{
		int32 Thrower = -1;
		for (int32 I = 0; I < Movers.Num(); ++I)
		{
			if (From.holder == (int32)Movers[I].Agent && !Replaced(Movers[I].Agent) && Find(From, Movers[I].Agent))
			{
				Thrower = I;
			}
		}
		if (Thrower < 0)
		{
			for (int32 I = 0; I < Movers.Num(); ++I)
			{
				if ((Movers[I].Agent & 0xFF) == 0x82)
				{
					Thrower = I;
					ResetBallFrom = FVector(Movers[I].From.X, Movers[I].From.Y, 1.2);
				}
			}
		}
		if (Thrower >= 0 && Movers[Thrower].Agent != Pitcher->agent)
		{
			FResetMover& M = Movers[Thrower];
			const FResetMover* PitcherMove = Movers.FindByPredicate([Pitcher](const FResetMover& X) { return X.Agent == Pitcher->agent; });
			const float PitcherArrives = PitcherMove ? PitcherMove->Depart + TravelSeconds((PitcherMove->To - PitcherMove->From).Size(), PitcherMove->SpeedMps, ResetAccelMps2) : 0.f;
			const float Dist = (ResetBallTo - FVector(M.From.X, M.From.Y, 1.2)).Size();
			ResetThrower = Thrower;
			// He lets it go as the sim's fielders do: 1.8 m up, off to his throwing side.
			const FVector2D Line = (FVector2D(ResetBallTo.X, ResetBallTo.Y) - M.From).GetSafeNormal();
			const BbPlayer* Source = Next.Player(M.Agent);
			const double ArmSide = Source && Source->throws == 1 ? -0.35 : 0.35;
			ResetHand = FVector(M.From.X + Line.Y * ArmSide, M.From.Y - Line.X * ArmSide, 1.8);
			ResetFlight = FMath::Clamp(Dist / ResetThrowMps, 0.35f, 2.5f);
			ResetThrowAt = FMath::Max(0.55f, PitcherArrives - ResetFlight);
			// He stands for the throw and its follow-through (turning to go as it ends), then
			// makes up the time.
			const float Walk = (M.To - M.From).Size();
			M.Depart = ResetThrowAt + (ThrowClipS - ThrowReleaseS) + (Walk >= ShuffleMaxM ? ResetTurnS : 0.f);
			M.SpeedMps = FMath::Max(M.SpeedMps, SpeedFor(Walk, 3.f, ResetAccelMps2, ResetHurryMps));
			ResetDuration = FMath::Max3(ResetDuration, ResetThrowAt + ResetFlight + 0.3f, M.Depart + TravelSeconds(Walk, M.SpeedMps, ResetAccelMps2));
		}
	}
	// Worth cutting only if there is a middle to skip.
	bSideCutPlanned = bSideCut && bSideChange && ResetDuration > SideCutLeadS + 2.f * SideCutFadeS + SideCutTailS + 3.5f;
	bSideCutJumped = false;
	if (bStagingLog)
	{
		UE_LOG(LogBb, Display, TEXT("BB_RESET play=%u side_change=%d staying=%d leaving=%d duration=%.2f throw_at=%.2f lead_left=%.3f"),
			Next.Info.play_index, bSideChange ? 1 : 0, Movers.Num(), Leaving, ResetDuration, ResetThrower >= 0 ? ResetThrowAt : -1.f, ResetLeadLeft);
	}
	return true;
}

FVector2D ABbDirector::FPlateFinish::At(float Now) const
{
	const double T = FMath::Clamp(Now - Touch, 0.f, Duration());
	const double S = EntryMps * T - 2 * T * T;
	// Fan out past the catcher when two runs come home on one play.
	const double U = FMath::SmoothStep(0.0, 1.0, T / FMath::Max(0.1f, Duration()));
	return Along * S + FVector2D(-Along.Y, Along.X) * (Lane * U);
}

float ABbDirector::AddExit(const TArray<FFigureState>& Old, uint16 Agent, const FVector2D& From, bool bJog)
{
	FResetMover M;
	M.Agent = Agent;
	M.From = From;
	M.To = Dugout(Agent);
	float Coast = 0.f;
	for (const FPlateFinish& N : PlateFinishes)
	{
		if (N.Agent == Agent && PlayTime >= N.Touch)
		{
			M.Finish = N;
			M.Finish.Touch += ExitClock - PlayTime;
			Coast = FMath::Max(0.f, N.Touch + N.Duration() - PlayTime);
			M.From = N.At(N.Touch + N.Duration());
			break;
		}
	}
	const float Dist = (M.To - M.From).Size();
	M.SpeedMps = Dist < ResetWalkWithinM ? ResetWalkMps : ResetJogMps;
	// A called strike, miss or caught foul tip only ends his turn if he was
	// called out at the plate. A runner can also be out on this pitch.
	const BbPlayInfo& Info = Current.Info;
	if (Agent == Info.batter && (Info.pitch_call == 2 || Info.pitch_call == 3 || Info.pitch_call == 5))
	{
		for (uint32 I = 0; I < Info.n_calls; ++I)
		{
			if (Info.calls[I].runner == Agent && Info.calls[I].base == 0)
			{
				M.bStrikeout = true;
				M.bLeftBox = BatNote.bLeftBox;
				break;
			}
		}
	}
	if (M.bStrikeout)
	{
		M.SpeedMps = StrikeoutWalkMps;
	}
	else if (bJog)
	{
		M.SpeedMps = SideChangeJogMps;
	}
	else if (TravelSeconds(Dist, M.SpeedMps, ResetAccelMps2) > ResetMaxSeconds)
	{
		M.SpeedMps = FMath::Max(M.SpeedMps, SpeedFor(Dist, ResetMaxSeconds, ResetAccelMps2, ResetHurryMps));
	}
	M.Depart = ExitClock + Coast + (Dist >= ShuffleMaxM ? ResetTurnS : 0.f);
	int32 Slot = Exits.IndexOfByPredicate([](const FExitSlot& X) { return !X.bActive; });
	if (Slot == INDEX_NONE)
	{
		// Out of figures (a side change needs at most 16 of 24): the one nearest his dugout
		// goes in now.
		float Least = TNumericLimits<float>::Max();
		for (int32 X = 0; X < Exits.Num(); ++X)
		{
			const float Left = (Exits[X].Move.To - ExitAt(Exits[X].Move)).Size();
			if (Left < Least)
			{
				Least = Left;
				Slot = X;
			}
		}
		EndExit(Slot, TEXT("overflow"));
	}
	Exits[Slot].bActive = true;
	Exits[Slot].Move = M;
	Exits[Slot].Player.Reset();
	if (const BbPlayer* P = Sim->Player(Agent)) Exits[Slot].Player = *P;
	CarryFigure(Old, MaxActors + Slot, Agent);
	// The stance solver owns the live batter's bat. The departing hitter
	// uses a separate bat on his walking hand from here on.
	if (M.bStrikeout)
	{
		FigureState[MaxActors + Slot].Motion = 0;
		FigureState[MaxActors + Slot].MotionW = 0.f;
	}
	return M.Depart - ExitClock + TravelSeconds(Dist, M.SpeedMps, ResetAccelMps2);
}

FVector2D ABbDirector::ExitAt(const FResetMover& M) const
{
	if (M.Finish.EntryMps > 0.f && ExitClock < M.Finish.Touch + M.Finish.Duration())
	{
		return M.Finish.At(ExitClock);
	}
	const FVector2D Path = M.To - M.From;
	const double Dist = Path.Size();
	if (Dist <= 1e-3)
	{
		return M.To;
	}
	return M.From + Path * (TravelGone(Dist, M.SpeedMps, ResetAccelMps2, ExitClock - M.Depart) / Dist);
}

void ABbDirector::EndExit(int32 Index, const TCHAR* Reason)
{
	FExitSlot& X = Exits[Index];
	if (!X.bActive)
	{
		return;
	}
	const float Left = (X.Move.To - ExitAt(X.Move)).Size();
	if (FCString::Strcmp(Reason, TEXT("arrived")) == 0)
	{
		++ExitsArrived;
	}
	else if (FCString::Strcmp(Reason, TEXT("rejoined")) == 0)
	{
		++ExitsRejoined;
	}
	else if (Left > 0.05f)
	{
		++ExitsCut;
	}
	if (bStagingLog)
	{
		UE_LOG(LogBb, Display, TEXT("BB_EXIT play=%u agent=0x%03x %s left=%.2f m after %.2f s"), Current.Info.play_index, X.Move.Agent, Reason, Left, ExitClock - X.Move.Depart);
	}
	X.bActive = false;
}

void ABbDirector::PurgeExits(const BbFrame& Frame)
{
	for (int32 X = 0; X < Exits.Num(); ++X)
	{
		for (uint32 I = 0; Exits[X].bActive && I < Frame.n_actors; ++I)
		{
			if (Exits[X].Rejoins(Current, Frame.actors[I].agent))
			{
				EndExit(X, TEXT("rejoined"));
			}
		}
	}
}

ABbDirector::FPoseInput ABbDirector::StagedInput(const FResetMover& M, float T) const
{
	FPoseInput In;
	In.bStaged = true;
	if (M.Finish.EntryMps > 0.f && T < M.Finish.Touch + M.Finish.Duration())
	{
		In.Dir = M.Finish.Along;
		In.bMoving = In.bFacePath = true;
		In.PlannedMps = FMath::Max(0.f, M.Finish.EntryMps - 4.f * (T - M.Finish.Touch));
		return In;
	}
	const FVector2D Path = M.To - M.From;
	const float Dist = Path.Size();
	if (Dist < 1e-3f)
	{
		return In;
	}
	In.Dir = Path / Dist;
	const float S = T - M.Depart;
	const float Total = TravelSeconds(Dist, M.SpeedMps, ResetAccelMps2);
	In.bMoving = S >= 0.f && S < Total;
	In.PlannedMps = In.bMoving ? TravelSpeed(Dist, M.SpeedMps, ResetAccelMps2, S) : 0.f;
	In.bFacePath = Dist >= ShuffleMaxM && S >= -ResetTurnS && S < Total;
	return In;
}

float ABbDirector::TravelSpeed(float Dist, float V, float A, float T)
{
	const float Total = TravelSeconds(Dist, V, A);
	if (T <= 0.f || T >= Total)
	{
		return 0.f;
	}
	const float Peak = FMath::Min(V, FMath::Sqrt(A * Dist));
	const float Ramp = Peak / A;
	if (T < Ramp)
	{
		return A * T;
	}
	if (T > Total - Ramp)
	{
		return A * (Total - T);
	}
	return Peak;
}

float ABbDirector::TravelSeconds(float Dist, float V, float A)
{
	if (Dist <= 0.f || V <= 0.f || A <= 0.f)
	{
		return 0.f;
	}
	// Too short to reach V: speed up halfway, slow down the rest.
	if (Dist < V * V / A)
	{
		return 2.f * FMath::Sqrt(Dist / A);
	}
	return Dist / V + V / A;
}

float ABbDirector::TravelGone(float Dist, float V, float A, float T)
{
	const float Total = TravelSeconds(Dist, V, A);
	if (T <= 0.f || Total <= 0.f)
	{
		return 0.f;
	}
	if (T >= Total)
	{
		return Dist;
	}
	const float Peak = FMath::Min(V, FMath::Sqrt(A * Dist)); // top speed actually reached
	const float Ramp = Peak / A;
	if (T < Ramp)
	{
		return 0.5f * A * T * T;
	}
	if (T > Total - Ramp)
	{
		const float Left = Total - T;
		return Dist - 0.5f * A * Left * Left;
	}
	return 0.5f * Peak * Ramp + Peak * (T - Ramp);
}

float ABbDirector::SpeedFor(float Dist, float Seconds, float A, float Cap)
{
	// Dist / V + V / A = Seconds; the smaller root is the gentler pace. No root means even
	// speeding up and slowing down the whole way is not enough.
	const float Disc = A * A * Seconds * Seconds - 4.f * A * Dist;
	if (Disc < 0.f)
	{
		return Cap;
	}
	return FMath::Min(Cap, 0.5f * (A * Seconds - FMath::Sqrt(Disc)));
}

void ABbDirector::ResetFrame(float T, BbFrame& Out, bool& bBallShown) const
{
	FMemory::Memzero(Out);
	Out.n_actors = Movers.Num();
	Out.holder = -1;
	Out.release_in_s = -1.f;
	BbFrame Leads;
	const bool bLeads = T < ResetLeadLeft && Sim->Sample(Current, Current.Info.duration_s - ResetLeadLeft + T, Leads);
	for (int32 I = 0; I < Movers.Num(); ++I)
	{
		const FResetMover& M = Movers[I];
		const FVector2D Path = M.To - M.From;
		const double Dist = Path.Size();
		const double Gone = TravelGone(Dist, M.SpeedMps, ResetAccelMps2, T - M.Depart);
		const FVector2D P = Dist > 1e-3 ? M.From + Path * (Gone / Dist) : M.To;
		Out.actors[I].agent = M.Agent;
		Out.actors[I].pos[0] = P.X;
		Out.actors[I].pos[1] = P.Y;
		if (bLeads && M.bFinishLead)
		{
			// Reset slots follow the next pitch. Match by player, never by slot.
			for (uint32 J = 0; J < Leads.n_actors; ++J)
			{
				if (Leads.actors[J].agent == M.Agent)
				{
					Out.actors[I] = Leads.actors[J];
					break;
				}
			}
		}
	}
	FVector B = ResetBallTo;
	bBallShown = false;
	if (ResetThrower >= 0)
	{
		// The thrower stands still until the ball is gone, and lets it go beside his head.
		const FVector Hand = ResetHand;
		const float U = (T - ResetThrowAt) / ResetFlight;
		if (U < 0.f)
		{
			B = FMath::Lerp(ResetBallFrom, Hand, FMath::Clamp(T / 0.2f, 0.f, 1.f));
			bBallShown = true;
			Out.holder = Movers[ResetThrower].Agent;
			Out.release_in_s = ResetThrowAt - T;
		}
		else if (U < 1.f)
		{
			// A lob under gravity: the arc's height follows from its time in the air.
			B = LobAt(Hand, ResetBallTo, ResetFlight, U);
			bBallShown = true;
		}
	}
	Out.ball[0] = B.X;
	Out.ball[1] = B.Y;
	Out.ball[2] = B.Z;
}

void ABbDirector::NoteSignals()
{
	// What the umpires signal on this pitch, from the sim's own record of it: a strike (the
	// plate umpire), a foul ball (whoever's line it is), each out (the umpire at that base; a
	// caught fly, the umpire nearest it). "Safe" is added by NoteSlides.
	Signals.Reset();
	if (!Sim || !Current.bValid)
	{
		return;
	}
	using BbMotion::ESignal;
	const BbPlayInfo& Info = Current.Info;
	const FString Words(UTF8_TO_TCHAR(Info.summary));
	const double L = 27.432 / UE_SQRT_2;
	const FVector2D Bags[5] = { FVector2D(0.0, 0.0), FVector2D(L, L), FVector2D(0.0, 2.0 * L), FVector2D(-L, L), FVector2D(0.0, 0.0) };
	auto Near = [](const FVector2D& P, bool bLinesOnly)
	{
		const double R = P.Size();
		return R < 15.0 || P.Y < 0.0 ? 0 : P.X > 0.35 * R ? 1 : P.X < -0.35 * R ? 3 : bLinesOnly ? 0 : 2;
	};
	auto BallAt = [&](float T)
	{
		BbFrame F;
		return SampleDrawn(Current, FMath::Clamp(T, 0.f, Info.duration_s), F) ? FVector(F.ball[0], F.ball[1], F.ball[2]) : FVector::ZeroVector;
	};
	const bool bContact = Info.contact_s >= 0.f;
	if (Words.Contains(TEXT("trike")))
	{
		Signals.Add(FBbSignal{ bContact ? Info.contact_s + 0.5f : Info.call_s, 0, ESignal::Strike, FVector2D(0.0, 18.0) });
	}
	else if (bContact && BbBaseMap::IsFoul(Info))
	{
		// Called when it comes down (or leaves the field).
		float T = Info.dead_s >= 0.f ? Info.dead_s : Info.duration_s;
		for (float At = Info.contact_s + 0.1f; At < T; At += 0.05f)
		{
			if (BallAt(At).Z < 0.12)
			{
				T = At;
				break;
			}
		}
		const FVector B = BallAt(T);
		Signals.Add(FBbSignal{ FMath::Min(T + UmpireCallLagS, Info.duration_s), Near(FVector2D(B.X, B.Y), true), ESignal::Foul, FVector2D(B.X, B.Y) });
	}
	else if (bContact && Info.pitch_call == 6)
	{
		// A fair ball that had a call to make is pointed to as soon as it is fair under the
		// rules: first touched by a fielder (not caught in the air), or passing first or third
		// on the ground or after a bound, or settling in front of the bag; a fly beyond the bag
		// where it comes down; a fly over the fence where it clears it. The plate umpire has a
		// ball that is fair in front of the bags, the base umpire one that is fair at or past his.
		// Only a ball decided within FairNearLineDeg of the line (seen from home) is signalled.
		const double BagM = 27.432;
		auto Along = [](const FVector2D& P) { return (FMath::Abs(P.X) + P.Y) / UE_SQRT_2; };
		auto Inside = [](const FVector2D& P) { return (P.Y - FMath::Abs(P.X)) / UE_SQRT_2; };
		const float End = Info.dead_s >= 0.f ? FMath::Min(Info.dead_s, Info.duration_s) : Info.duration_s;
		bool bGround = false, bDecided = false;
		FVector2D Was = FVector2D::ZeroVector, At = FVector2D::ZeroVector;
		float DecidedAt = End, Slow = 0.f;
		for (float Tt = Info.contact_s + 0.05f; Tt <= End && !bDecided; Tt += 0.02f)
		{
			BbFrame F;
			if (!SampleDrawn(Current, Tt, F))
			{
				break;
			}
			const FVector2D P(F.ball[0], F.ball[1]);
			const bool bLanding = !bGround && F.ball[2] < 0.12;
			const bool bPassing = bGround && Along(Was) < BagM && Along(P) >= BagM;
			if (bLanding)
			{
				bGround = true;
			}
			if (bGround)
			{
				Slow = (P - Was).Size() / 0.02 < 0.5 && F.ball[2] < 0.2 && Tt > Info.contact_s + 0.3f ? Slow + 0.02f : 0.f;
			}
			Was = P;
			At = P;
			DecidedAt = Tt;
			if (F.holder >= 0)
			{
				// Taken in the air: the out is the call; taken off the ground, fair there.
				bDecided = bGround;
				if (!bGround)
				{
					break;
				}
			}
			else if (bLanding)
			{
				bDecided = Along(P) >= BagM;
			}
			else if (bPassing || Slow >= 0.1f)
			{
				bDecided = true;
			}
		}
		if (!bDecided && Info.dead_reason == 2 && Info.dead_s >= 0.f)
		{
			// Over the fence in flight: fair where it clears it.
			At = FVector2D(Info.dead_at[0], Info.dead_at[1]);
			DecidedAt = Info.dead_s;
			bDecided = true;
		}
		if (bDecided)
		{
			if (Inside(At) >= 0.0 && FMath::RadiansToDegrees(FMath::Atan2(Inside(At), FMath::Max(Along(At), 1e-3))) <= FairNearLineDeg)
			{
				Signals.Add(FBbSignal{ FMath::Min(DecidedAt + UmpireCallLagS, Info.duration_s), Along(At) < BagM - 3.0 ? 0 : At.X > 0.0 ? 1 : 3, ESignal::Fair, At });
			}
		}
	}
	for (uint32 C = 0; C < Info.n_calls; ++C)
	{
		const BbCall& Call = Info.calls[C];
		if (Call.base == 0)
		{
			// A strikeout is the strike's signal; a caught fly is called by whoever is nearest.
			if (bContact)
			{
				const FVector B = BallAt(Call.t_s);
				Signals.Add(FBbSignal{ Call.t_s, Near(FVector2D(B.X, B.Y), false), ESignal::Out, FVector2D(B.X, B.Y) });
			}
		}
		else if (Call.base <= 4)
		{
			Signals.Add(FBbSignal{ Call.t_s, Call.base == 4 ? 0 : (int32)Call.base, ESignal::Out, Bags[Call.base] });
		}
	}
}

void ABbDirector::ArrangeCrewShot(int32 Step)
{
	// No game: the crew alone, told what to do. The plate umpire set and calling a strike; the
	// first-base umpire calling out, safe and foul, and set; the coach at first; the benches;
	// everyone from behind home.
	using BbMotion::ESignal;
	FBbCrewTick T;
	T.Batting = 0;
	T.BatterX = -0.8;
	T.bSet = Step == 0 || Step == 5 || Step == 6;
	T.Force = Step == 1 ? ESignal::Strike : Step == 2 ? ESignal::Out : Step == 3 ? ESignal::Safe : Step == 4 ? ESignal::Foul : Step == 10 ? ESignal::Fair : ESignal::None;
	CrewShotTick = T;
	FVector Eye, Look;
	float Fov = 40.f;
	if (Step <= 1)
	{
		const FVector2D U = Crew->UmpireAt(0, T);
		Eye = ToUE(U.X + 4.6, U.Y + 3.6, 1.5);
		Look = ToUE(U.X, U.Y, 1.05);
	}
	else if (Step <= 5 || Step == 10)
	{
		const FVector2D U = Crew->UmpireAt(1, T);
		Eye = ToUE(U.X * 0.78, U.Y * 0.78 - 1.5, 1.4);
		Look = ToUE(U.X, U.Y, 1.0);
	}
	else if (Step == 6)
	{
		const FVector2D U = UBbCrew::CoachAt(1.0);
		Eye = ToUE(U.X * 0.72, U.Y * 0.72, 1.4);
		Look = ToUE(U.X, U.Y, 1.0);
	}
	else if (Step <= 8)
	{
		FVector2D From, Along, Face;
		double Length = 0.0, SeatZ = 0.0, FloorZ = 0.0;
		Park->Bench(Step == 7 ? 1.0 : -1.0, From, Along, Face, Length, SeatZ, FloorZ);
		const FVector2D Mid = From + Along * (Length * 0.5), At = Mid + Face * 10.0;
		Eye = ToUE(At.X, At.Y, 1.7);
		Look = ToUE(Mid.X, Mid.Y, 0.0);
		Fov = 70.f;
	}
	else
	{
		Eye = ToUE(0.0, -16.0, 9.0);
		Look = ToUE(0.0, 16.0, 0.0);
		Fov = 75.f;
	}
	Camera->SetActorLocationAndRotation(Eye, (Look - Eye).Rotation());
	Camera->GetCameraComponent()->SetFieldOfView(Fov);
	ShownCam = -1;
}

void ABbDirector::ClearForRunner(BbActor& A, float Time) const
{
	for (const FSlideNote& N : Slides)
	{
		if (N.Cover != A.agent || Time <= N.ClearAt)
		{
			continue;
		}
		const FVector2D Bag(N.At.Y / 100.0, N.At.X / 100.0);
		const FVector2D Pos(A.pos[0], A.pos[1]);
		const double Distance = (Pos - Bag).Size();
		// Follow the recorded departure. Step across the running line
		// only after he leaves the bag, then rejoin his walk.
		const double Step = FMath::SmoothStep(N.ClearAt, N.T, Time)
			* FMath::SmoothStep(0.01, 0.13, Distance) * (1.0 - FMath::SmoothStep(0.85, 2.5, Distance));
		const FVector2D Drawn = Pos + N.Clear * Step;
		A.pos[0] = Drawn.X;
		A.pos[1] = Drawn.Y;
		if (bStagingLog && FMath::Abs(Time - N.T) < 0.12f)
		{
			UE_LOG(LogBb, Display, TEXT("BB_FORCE_CLEAR play=%u base=%d agent=0x%03x t=%.3f lane=%.3f"),
				Current.Info.play_index, N.Base, A.agent, Time - N.T, (Drawn - Bag) | N.Clear.GetSafeNormal());
		}
	}
	for (const FSlideNote& N : Stops)
	{
		if (N.Cover != A.agent || Time <= N.T - 0.85f)
		{
			continue;
		}
		const FVector2D Bag(N.At.Y / 100.0, N.At.X / 100.0);
		const FVector2D Pos(A.pos[0], A.pos[1]);
		const double Distance = (Pos - Bag).Size();
		const double Step = FMath::SmoothStep(-0.85f, -0.12f, Time - N.T)
			* (1.0 - FMath::SmoothStep(0.35, 2.6, Distance));
		const FVector2D Drawn = Pos + N.Clear * Step;
		A.pos[0] = Drawn.X;
		A.pos[1] = Drawn.Y;
		if (bStagingLog && Time >= N.T && Time < N.T + 0.50f)
		{
			UE_LOG(LogBb, Display, TEXT("BB_COVER_STEP play=%u base=%d agent=0x%03x t=%.3f distance=%.3f"),
				Current.Info.play_index, N.Base, A.agent, Time - N.T, (Drawn - Bag).Size());
		}
	}
}

void ABbDirector::NoteSounds()
{
	// Every sound of this pitch, read from its timeline when it comes up (docs/sound.md): the
	// bat, the ball into gloves, its bounces and the wall, slides, the umpires' and the
	// fielders' calls. Made only for listening: nothing here goes back to the sim.
	SoundCues.Reset();
	if (!Audio || !Sim || !Current.bValid)
	{
		return;
	}
	// For the check that sounds end (docs/sound.md §2): near 0 between pitches.
	UE_LOG(LogBb, Log, TEXT("BB_SOUND_PLAYING play=%u playing=%d"), Current.Info.play_index, Audio->NumPlaying());
	const BbPlayInfo& Info = Current.Info;
	const float End = Info.duration_s;
	const uint64 Base = ((uint64)Info.play_index << 16) ^ 0x5bd1e995ull;
	auto Cue = [&](float T, EBbSound Kind, const FVector& At, uint64 Salt)
	{
		FBbSoundCue C;
		C.T = T;
		C.Kind = Kind;
		C.At = At;
		C.Seed = Base * 31ull + Salt;
		return C;
	};
	auto Voice = [&](float T, const FVector& At, const TCHAR* Name, const TCHAR* Fallback, uint64 Salt)
	{
		FBbSoundCue C = Cue(T, EBbSound::Voice, At, Salt);
		C.Voice = Name;
		C.Fallback = Fallback ? Fallback : TEXT("");
		SoundCues.Add(C);
	};
	auto Fielder = [](uint16 Agent) { return (Agent & 0x80) != 0 ? (int32)(Agent & 0x7F) : 0; };
	auto Where = [&](float T, uint16 Agent, FVector& Out)
	{
		BbFrame F;
		if (!SampleDrawn(Current, FMath::Clamp(T, 0.f, End), F))
		{
			return false;
		}
		for (uint32 I = 0; I < F.n_actors; ++I)
		{
			if (F.actors[I].agent == Agent)
			{
				Out = ToUE(F.actors[I].pos[0], F.actors[I].pos[1], 1.7);
				return true;
			}
		}
		return false;
	};
	const FVector Plate = ToUE(0.0, 0.0, 1.0);
	const FVector PlateUmpire = ToUE(0.0, -2.4, 1.7);
	const bool bContact = Info.contact_s >= 0.f;

	// The bat: how hard the two met, and where on the bat (from the barrel end), from the
	// timeline's bat and ball at contact. A foul tip is the sim's own call.
	if (bContact)
	{
		BbFrame F;
		FBbSoundCue C = Cue(Info.contact_s, EBbSound::Bat, Plate, 1);
		C.A = Info.exit_velocity_mps;
		C.B = 0.9f * Info.release_speed_mps;
		C.C = 0.15f;
		C.D = 0.86f;
		if (SampleDrawn(Current, FMath::Max(0.f, Info.contact_s - 0.5f * SimTickS), F) && F.has_bat)
		{
			const FVector Knob(F.bat_knob[0], F.bat_knob[1], F.bat_knob[2]), Tip(F.bat_tip[0], F.bat_tip[1], F.bat_tip[2]), BallAt(F.ball[0], F.ball[1], F.ball[2]);
			const double Len = (Tip - Knob).Size();
			if (Len > 0.5)
			{
				const double Along = FVector::DotProduct(BallAt - Knob, (Tip - Knob) / Len);
				C.C = (float)FMath::Clamp(Len - Along, 0.0, Len);
				C.D = (float)Len;
			}
			C.At = ToUE(BallAt.X, BallAt.Y, BallAt.Z);
		}
		SoundCues.Add(C);
	}
	else if (Info.pitch_call == 5)
	{
		// (A foul tip has no contact time: the ball goes on into the mitt.)
		FBbSoundCue C = Cue(FMath::Max(0.f, Info.call_s - 0.01f), EBbSound::Bat, Plate, 1);
		C.A = 0.9f * Info.release_speed_mps;
		C.B = 0.9f * Info.release_speed_mps;
		C.C = 0.15f;
		C.D = 0.86f;
		C.bFlag = true;
		SoundCues.Add(C);
	}

	// The ball into a glove: the catcher's mitt pops, the others' gloves slap.
	for (int32 K = 0; K < Catches.Num(); ++K)
	{
		const FCatchNote& N = Catches[K];
		const bool bMitt = Fielder(N.Agent) == 2;
		FBbSoundCue C = Cue(N.T, bMitt ? EBbSound::Mitt : EBbSound::Glove, N.At, 100 + K);
		C.A = N.Mps > 1.f ? N.Mps : (bMitt ? 0.9f * Info.release_speed_mps : 20.f);
		SoundCues.Add(C);
	}

	// The ball on the ground and against the walls, from its path (sampled each sim step):
	// a bounce where it was coming down and goes up again, at the moment its incoming line
	// reaches the ground; a wall where it is within reach of one of the park's wall pieces and
	// its run along the ground turns back or loses half its speed.
	{
		const BbPark& Field = Sim->Park();
		// The infield dirt, as bb_physics::ground::Field::dirt_at has it (its constants, feet
		// converted): the home circle, the mound, the cut-outs round the bases, the base paths,
		// and in fair ground the skin out to the grass line.
		auto Dirt = [&](double X, double Y)
		{
			constexpr double Ft = 0.3048, Line = 90.0 * Ft, HomeC = 8.5 / 12.0 * Ft, HomeR = 13.0 * Ft, MoundC = 59.0 * Ft, MoundR = 9.0 * Ft;
			constexpr double CutR = 13.0 * Ft, PathHalf = 3.0 * Ft, GrassIn = 3.0 * Ft, GrassIn1B = 2.0 * Ft, PlateC = 60.75 * Ft;
			const double Bl = Line / UE_SQRT_2;
			auto Near = [&](double Cx, double Cy, double R) { return FVector2D(X - Cx, Y - Cy).Size() < R; };
			if (Near(0.0, HomeC, HomeR) || Near(0.0, MoundC, MoundR) || Near(Bl, Bl, CutR) || Near(0.0, 2.0 * Bl, CutR) || Near(-Bl, Bl, CutR))
			{
				return true;
			}
			const double U = (Y + X) / UE_SQRT_2, W = (Y - X) / UE_SQRT_2;
			auto On = [&](double A) { return A >= -PathHalf && A <= Line + PathHalf; };
			if ((W >= -PathHalf && W <= GrassIn1B && On(U)) || (FMath::Abs(U) <= PathHalf && On(W)) || (FMath::Abs(U - Line) <= PathHalf && On(W)) || (FMath::Abs(W - Line) <= PathHalf && On(U)))
			{
				return true;
			}
			if (Y < FMath::Abs(X))
			{
				return false;
			}
			const bool bInnerGrass = W > GrassIn1B && U > GrassIn && U < Line - GrassIn && W < Line - GrassIn;
			return !bInnerGrass && FVector2D(X, Y - PlateC).Size() < Field.dirt_radius_m;
		};
		// How far the point is from the nearest wall piece (the closed loop of the park's
		// boundary, bb_ffi.h BbPark), m, and that piece's top.
		auto WallGap = [&](double X, double Y, double& Top)
		{
			double Best = 1e9;
			const uint32 N = FMath::Min<uint32>(Field.n_wall, BB_PARK_MAX_WALL);
			for (uint32 I = 0; I < N; ++I)
			{
				if (Field.wall[I].top_m <= 0.f)
				{
					continue; // a dugout's opening: no wall there
				}
				const FVector2D A(Field.wall[I].from[0], Field.wall[I].from[1]), B(Field.wall[(I + 1) % N].from[0], Field.wall[(I + 1) % N].from[1]);
				const FVector2D D = B - A;
				const double S = D.SizeSquared() > 0.0 ? FMath::Clamp(FVector2D::DotProduct(FVector2D(X, Y) - A, D) / D.SizeSquared(), 0.0, 1.0) : 0.0;
				const double G = (FVector2D(X, Y) - (A + S * D)).Size();
				if (G < Best)
				{
					Best = G;
					Top = Field.wall[I].top_m;
				}
			}
			return Best;
		};
		constexpr double BallR = 0.0366;
		const float Step = SimTickS;
		const float From = bContact ? Info.contact_s + 0.04f : 0.3f;
		FVector P0 = FVector::ZeroVector, P1 = FVector::ZeroVector;
		bool bHave0 = false, bHave1 = false, bHeld0 = true, bHeld1 = true;
		float LastWall = -1.f;
		int32 Salt = 300;
		for (float T = From; T <= End; T += Step)
		{
			BbFrame F;
			if (!SampleDrawn(Current, T, F))
			{
				break;
			}
			const FVector P(F.ball[0], F.ball[1], F.ball[2]);
			const bool bHeld = F.holder >= 0;
			if (bHave0 && bHave1 && !bHeld && !bHeld1 && !bHeld0)
			{
				const FVector VIn = (P1 - P0) / Step, VOut = (P - P1) / Step;
				const FVector2D HIn(VIn.X, VIn.Y), HOut(VOut.X, VOut.Y);
				// The ground: down, then up, low enough that the turn was the ground's.
				if (VIn.Z < -1.0 && VOut.Z > 0.0 && FMath::Min(P0.Z, P1.Z) < 0.6)
				{
					// When the incoming line reaches the ground (no earlier than the step before).
					const double Back = FMath::Clamp((P1.Z - BallR) / -VIn.Z, 0.0, (double)Step);
					const FVector Hit = P1 - VIn * Back;
					FBbSoundCue C = Cue(T - Step - (float)Back, EBbSound::Bounce, ToUE(Hit.X, Hit.Y, BallR), Salt++);
					C.A = (float)VIn.Size();
					C.Surface = Dirt(Hit.X, Hit.Y) ? 1 : 0;
					SoundCues.Add(C);
				}
				double Top = 0.0;
				const double Gap = WallGap(P1.X, P1.Y, Top);
				if (HIn.Size() > 2.0 && Gap < 1.0 && P1.Z < Top + 0.5 && T - LastWall > 0.3f
					&& (FVector2D::DotProduct(HIn, HOut) < 0.0 || HOut.Size() < 0.5 * HIn.Size()))
				{
					FBbSoundCue C = Cue(T - Step, EBbSound::Bounce, ToUE(P1.X, P1.Y, P1.Z), Salt++);
					C.A = (float)HIn.Size();
					C.Surface = 2;
					SoundCues.Add(C);
					LastWall = T;
				}
			}
			P0 = P1; bHave0 = bHave1; bHeld0 = bHeld1;
			P1 = P; bHave1 = true; bHeld1 = bHeld;
		}
	}

	// Slides: he goes down a little before the bag and stops on it (BbMotion::SlideStartS).
	for (int32 K = 0; K < Slides.Num(); ++K)
	{
		const FSlideNote& N = Slides[K];
		FBbSoundCue C = Cue(FMath::Max(0.f, N.T + BbMotion::SlideStartS), EBbSound::Slide, N.At + FVector(0, 0, 30), 400 + K);
		C.A = 7.5f;
		C.B = -BbMotion::SlideStartS + 0.1f;
		SoundCues.Add(C);
	}

	// The umpires: what they signal (NoteSignals, NoteSlides), and the plate umpire's balls.
	const FString Words(UTF8_TO_TCHAR(Info.summary));
	const double L = 27.432 / UE_SQRT_2;
	auto UmpireAt = [&](int32 U)
	{
		switch (U)
		{
		case 1: return ToUE(L + 2.5, L + 4.0, 1.7);
		case 2: return ToUE(-2.0, 2.0 * L + 3.0, 1.7);
		case 3: return ToUE(-L - 2.5, L + 4.0, 1.7);
		default: return PlateUmpire;
		}
	};
	int32 VoiceSalt = 500;
	for (const FBbSignal& S : Signals)
	{
		using BbMotion::ESignal;
		const FVector At = UmpireAt(S.Umpire);
		switch (S.Kind)
		{
		case ESignal::Strike:
			Voice(S.T, At, Words.StartsWith(TEXT("Strikeout")) ? TEXT("umpire/strike_three") : TEXT("umpire/strike"), TEXT("umpire/strike"), VoiceSalt++);
			break;
		case ESignal::Out: Voice(S.T, At, TEXT("umpire/out"), nullptr, VoiceSalt++); break;
		case ESignal::Safe: Voice(S.T, At, TEXT("umpire/safe"), nullptr, VoiceSalt++); break;
		case ESignal::Foul: Voice(S.T, At, TEXT("umpire/foul"), nullptr, VoiceSalt++); break;
		default: break;
		}
	}
	if (!bContact && Info.pitch_call == 1 && Info.plate_crossed)
	{
		// Where it missed, the way the plate umpire says it: low, high, inside (toward the
		// batter), outside. The ball touches the zone if any part of it does (OBR Definitions).
		const double R = 0.0366;
		const double Low = Info.zone_bottom_m - (Info.plate_z_m + R), High = (Info.plate_z_m - R) - Info.zone_top_m;
		const double Wide = FMath::Abs(Info.plate_x_m) - R - Info.zone_half_width_m;
		const bool bBatterOnFirstSide = BatNote.bBat ? BatNote.bLeftBox : false;
		const bool bInside = (Info.plate_x_m > 0.0) == bBatterOnFirstSide;
		const double Most = FMath::Max3(Low, High, Wide);
		const TCHAR* Name = Words.StartsWith(TEXT("Walk")) ? TEXT("umpire/ball_four")
			: Most <= 0.0 ? TEXT("umpire/ball") : Most == Low ? TEXT("umpire/ball_low") : Most == High ? TEXT("umpire/ball_high")
			: bInside ? TEXT("umpire/ball_inside") : TEXT("umpire/ball_outside");
		Voice(Info.call_s, PlateUmpire, Name, TEXT("umpire/ball"), VoiceSalt++);
	}
	else if (Info.pitch_call == 7)
	{
		Voice(Info.call_s, PlateUmpire, TEXT("umpire/hit_by_pitch"), nullptr, VoiceSalt++);
	}

	// The fielders: on a ball in the air long enough to call (docs/sound.md §2), the man who
	// takes it calls for it, and a man near enough to have been going for it answers.
	if (bContact)
	{
		for (int32 K = 0; K < Catches.Num(); ++K)
		{
			const FCatchNote& N = Catches[K];
			bool bBounced = false;
			for (const FBbSoundCue& C : SoundCues)
			{
				bBounced |= C.Kind == EBbSound::Bounce && C.T < N.T;
			}
			const float Hang = N.T - Info.contact_s;
			if (N.bThrown || bBounced || Hang < CallMinHangS || N.At.Z < 30.0)
			{
				continue;
			}
			const float CallT = FMath::Min(FMath::Max(Info.contact_s + 1.2f, N.T - 2.2f), N.T - 0.8f);
			FVector Caller;
			if (!Where(CallT, N.Agent, Caller))
			{
				continue;
			}
			Voice(CallT, Caller, TEXT("fielder/i_got_it"), nullptr, 600 + K);
			BbFrame F;
			if (SampleDrawn(Current, CallT, F))
			{
				for (uint32 I = 0; I < F.n_actors; ++I)
				{
					const BbActor& A = F.actors[I];
					const FVector P = ToUE(A.pos[0], A.pos[1], 1.7);
					if (A.agent != N.Agent && Fielder(A.agent) >= 1 && FVector2D(P - N.At).Size() < CallNearCm && FVector2D(P - N.At).Size() < 2.0 * FVector2D(Caller - N.At).Size() + 500.0)
					{
						Voice(CallT + 0.45f, P, TEXT("fielder/take_it"), nullptr, 700 + K);
						break;
					}
				}
			}
		}
	}
}

void ABbDirector::NoteSlides()
{
	// The whole pitch again (after NoteCatches: the ball's takers are known). The timeline has
	// everyone's place every tenth of a second, so a runner who runs into a base and stops
	// shows as full speed up to one of those moments and still from it.
	Slides.Reset();
	Stops.Reset();
	PlateFinishes.Reset();
	ExtraShots.Reset();
	ExtraShotNext = 0;
	ShotDiver = -1;
	if (!Sim || !Current.bValid || Current.Info.contact_s < 0.f)
	{
		return;
	}
	const double L = 27.432 / UE_SQRT_2;
	const FVector2D Bags[3] = { FVector2D(0.0, 2.0 * L), FVector2D(-L, L), FVector2D(0.0, 0.0) };
	const float End = Current.Info.duration_s, Step = 0.02f;
	TArray<BbFrame> Seen;
	for (float T = 0.f; T < End + Step; T += Step)
	{
		BbFrame F;
		if (!SampleDrawn(Current, FMath::Min(T, End), F))
		{
			break;
		}
		Seen.Add(F);
	}
	auto Find = [&](int32 K, uint16 Agent, FVector2D& Out)
	{
		const BbFrame& F = Seen[FMath::Clamp(K, 0, Seen.Num() - 1)];
		for (uint32 I = 0; I < F.n_actors; ++I)
		{
			if (F.actors[I].agent == Agent)
			{
				Out = FVector2D(F.actors[I].pos[0], F.actors[I].pos[1]);
				return true;
			}
		}
		return false;
	};
	for (int32 K = 15; K < Seen.Num(); ++K)
	{
		const BbFrame& F = Seen[K];
		for (uint32 I = 0; I < F.n_actors; ++I)
		{
			const uint16 Agent = F.actors[I].agent;
			if ((Agent & 0x80) != 0)
			{
				continue;
			}
			const FVector2D P(F.actors[I].pos[0], F.actors[I].pos[1]);
			for (int32 B = 0; B < 3; ++B)
			{
				FVector2D Was, Prior, Earlier, Later;
				// Just there, having come at a run, and stopping (not rounding it).
				if ((P - Bags[B]).Size() > 0.04 || !Find(K - 1, Agent, Was) || (Was - Bags[B]).Size() <= 0.04
					|| !Find(K - 5, Agent, Prior) || !Find(K - 15, Agent, Earlier)
					|| (Find(K + 10, Agent, Later) && (Later - Bags[B]).Size() > 0.1))
				{
					continue;
				}
				const float T = K * Step;
				const double Mps = (Prior - Earlier).Size() / (10 * Step);
				// Is a play being made on him there?
				bool bPlay = false;
				for (const FCatchNote& N : Catches)
				{
					bPlay |= FMath::Abs(N.T - T) < SlidePlayS && (FVector2D(N.At.Y, N.At.X) / 100.0 - Bags[B]).Size() < SlidePlayM;
				}
				for (uint32 C = 0; C < Current.Info.n_calls; ++C)
				{
					bPlay |= Current.Info.calls[C].runner == Agent && Current.Info.calls[C].base == B + 2;
				}
				FVector2D Holder;
				bPlay |= F.holder >= 0 && Find(K, (uint16)F.holder, Holder) && (Holder - Bags[B]).Size() < SlidePlayM;
				// A runner diving back into the bag is the sim's dive, drawn as such, not a slide.
				bool bDivingBack = false;
				for (int32 J = FMath::Max(K - 30, 0); J <= FMath::Min(K + 5, Seen.Num() - 1); ++J)
				{
					for (uint32 D = 0; D < Seen[J].n_dives; ++D)
					{
						bDivingBack |= Seen[J].dives[D].agent == Agent && Seen[J].dives[D].base == B + 2;
					}
				}
				const bool bSlide = bPlay && Mps >= SlideMinMps && !bDivingBack;
				// A play on him and no out: the umpire there has him safe.
				bool bOutThere = false;
				for (uint32 C = 0; C < Current.Info.n_calls; ++C)
				{
					bOutThere |= Current.Info.calls[C].runner == Agent && Current.Info.calls[C].base == B + 2;
				}
				if (bPlay && !bOutThere)
				{
					// Start the gesture and voice on the touch. The last sample may be
					// clamped to the end of the play between two 20 ms steps.
					Signals.Add(FBbSignal{ FMath::Min(T, End), B == 0 ? 2 : B == 1 ? 3 : 0, BbMotion::ESignal::Safe, Bags[B] });
				}
				if (bStagingLog)
				{
					UE_LOG(LogBb, Display, TEXT("BB_SLIDE play=%u agent=0x%03x base=%d t=%.2f of %.2f s in=%.1f m/s play_on_him=%d slides=%d"), Current.Info.play_index, Agent, B + 2, T, End, Mps, bPlay ? 1 : 0, bSlide ? 1 : 0);
				}
				if (B == 2 && !bPlay && !bDivingBack && Mps >= 3.0)
				{
					FVector2D Last;
					if (Find(Seen.Num() - 1, Agent, Last) && Last.Size() < 0.05
						&& !PlateFinishes.ContainsByPredicate([&](const FPlateFinish& N) { return N.Agent == Agent; }))
					{
						FPlateFinish N;
						N.Agent = Agent;
						N.Touch = T;
						N.EntryMps = FMath::Min(10.0, Mps);
						N.Along = (Prior - Earlier).GetSafeNormal();
						N.Lane = PlateFinishes.Num() * 1.3;
						PlateFinishes.Add(N);
					}
				}
				if (bSlide || (B < 2 && !bPlay && !bDivingBack && Mps >= 3.0))
				{
					FSlideNote N;
					N.Agent = Agent;
					N.T = T;
					N.Base = B + 2;
					N.Yaw = ToUE(Prior.X - Earlier.X, Prior.Y - Earlier.Y, 0.0).Rotation().Yaw;
					N.At = ToUE(Bags[B].X, Bags[B].Y, 0.0);
					N.Speed = Mps;
					// With no play here the cover can wait beside the bag.
					// Some timelines park both men exactly on its centre. Keep
					// the ball carrier, receivers and throwers on their routes.
					if (!bSlide)
					{
						for (uint32 J = 0; J < F.n_actors; ++J)
						{
							const BbActor& Cover = F.actors[J];
							if ((Cover.agent & 0x80) == 0 || Cover.agent == F.holder
								|| FVector2D::Distance(FVector2D(Cover.pos[0], Cover.pos[1]), Bags[B]) > 0.25
								|| Catches.ContainsByPredicate([&](const FCatchNote& C) { return C.Agent == Cover.agent && C.T >= T - 1.f; })
								|| Throws.ContainsByPredicate([&](const FThrowNote& R) { return R.Agent == Cover.agent && R.ReleaseAt >= T - 1.f; }))
							{
								continue;
							}
							const FVector2D Along = (Prior - Earlier).GetSafeNormal();
							const FVector2D Across(-Along.Y, Along.X);
							N.Cover = Cover.agent;
							N.Clear = Across * ((Across | Bags[B]) > 0 ? -0.95 : 0.95);
							break;
						}
					}
					(bSlide ? Slides : Stops).Add(N);
				}
			}
		}
	}
	// A close force can stop the recorded runner before he reaches the
	// base. Require a sustained stop, a straight approach and a nearby
	// out call. Never extend a rundown, retreat or a dive back.
	for (uint32 C = 0; C < Current.Info.n_calls; ++C)
	{
		const BbCall& Call = Current.Info.calls[C];
		if (Call.base < 2 || Call.base > 4 || Call.margin_s > 0.55f
			|| Slides.ContainsByPredicate([&](const FSlideNote& N) { return N.Agent == Call.runner && N.Base == Call.base; }))
		{
			continue;
		}
		const FVector2D Bag = Bags[Call.base - 2];
		const int32 First = FMath::Max(12, FMath::FloorToInt((Call.t_s - 1.f) / Step));
		for (int32 K = First; K + 8 < Seen.Num() && K * Step <= Call.t_s + 0.1f; ++K)
		{
			FVector2D P, After, Prev, Earlier, Last;
			if (!Find(K, Call.runner, P) || !Find(K + 8, Call.runner, After) || (P - After).Size() > 0.015
				|| !Find(K - 2, Call.runner, Prev) || !Find(K - 12, Call.runner, Earlier)
				|| !Find(Seen.Num() - 1, Call.runner, Last) || (P - Last).Size() > 0.03)
			{
				continue;
			}
			const FVector2D ToBag = Bag - P;
			const double Distance = ToBag.Size(), EntryMps = (Prev - Earlier).Size() / (10 * Step);
			if (EntryMps < SlideMinMps || Distance < 0.15 || Distance > FMath::Min(4.5, EntryMps * 0.55)
				|| FVector2D::DotProduct((Prev - Earlier).GetSafeNormal(), ToBag.GetSafeNormal()) < 0.98)
			{
				continue;
			}
			bool bDive = false;
			for (int32 J = K - 12; J <= K + 8; ++J)
			{
				for (uint32 D = 0; D < Seen[J].n_dives; ++D)
				{
					bDive |= Seen[J].dives[D].agent == Call.runner;
				}
			}
			if (bDive) break;
			FSlideNote N;
			N.Agent = Call.runner;
			N.Base = Call.base;
			N.At = ToUE(Bag.X, Bag.Y, 0.0);
			N.Yaw = ToUE(ToBag.X, ToBag.Y, 0.0).Rotation().Yaw;
			N.Speed = EntryMps;
			N.Frozen = P;
			N.FrozenAt = K * Step;
			// Lose speed over the final stretch, with a continuous entry
			// velocity and zero velocity as the toe reaches the bag.
			N.T = N.FrozenAt + 1.35 * Distance / EntryMps;
			if (N.T <= End)
			{
				// If the last receiver has made the force and his walk
				// crosses the restored slide, carry him around the runner.
				// Never change an approach to the catch or a relay throw.
				if (N.Base < 4 && !Catches.IsEmpty())
				{
					const FCatchNote& Taken = Catches.Last();
					FVector2D Take, Leave;
					const FVector2D Along = ToBag.GetSafeNormal();
					const FVector2D Across(-Along.Y, Along.X);
					if (Taken.bThrown && Taken.T + 0.25f < N.T && N.T - Taken.T < 0.8f
						&& !Throws.ContainsByPredicate([&](const FThrowNote& R) { return R.Agent == Taken.Agent && R.ReleaseAt > Taken.T; })
						&& Find(FMath::RoundToInt(Taken.T / Step), Taken.Agent, Take) && (Take - Bag).Size() < 0.2
						&& Find(FMath::RoundToInt(N.T / Step), Taken.Agent, Leave))
					{
						const FVector2D Away = Leave - Bag;
						const double Side = Away | Across;
						if ((Away | Along) < -0.10 && (Away | Along) > -1.25 && FMath::Abs(Side) < 0.70)
						{
							N.Cover = Taken.Agent;
							N.ClearAt = Taken.T + 0.08f;
							N.Clear = Across * ((Side < 0 ? -1.0 : 1.0) * FMath::Min(0.55, 0.85 - FMath::Abs(Side)));
						}
					}
				}
				Slides.Add(N);
				if (bStagingLog)
				{
					UE_LOG(LogBb, Display, TEXT("BB_FORCE_SLIDE play=%u agent=0x%03x base=%d freeze=%.3f touch=%.3f gap_m=%.2f mps=%.2f"),
						Current.Info.play_index, N.Agent, N.Base, N.FrozenAt, N.T, Distance, EntryMps);
				}
			}
			break;
		}
	}
	// The batter at first: a throw taken at the bag about when he gets there, and no out.
	{
		const FVector2D First(L, L);
		const uint16 Batter = Current.Info.batter;
		bool bOutThere = false;
		for (uint32 C = 0; C < Current.Info.n_calls; ++C)
		{
			bOutThere |= Current.Info.calls[C].base == 1;
		}
		FVector2D P;
		for (int32 K = 0; !bOutThere && K < Seen.Num(); ++K)
		{
			if (Find(K, Batter, P) && (P - First).Size() < 0.5)
			{
				const float T = K * Step;
				bool bPlay = false;
				for (const FCatchNote& N : Catches)
				{
					bPlay |= FMath::Abs(N.T - T) < SafePlayS && (FVector2D(N.At.Y, N.At.X) / 100.0 - First).Size() < 3.0;
				}
				if (bPlay)
				{
					Signals.Add(FBbSignal{ T + FirstSafeDelayS, 1, BbMotion::ESignal::Safe, First });
				}
				break;
			}
		}
	}
	// What -BbSlideShots and -BbDiveShots photograph of this pitch: its first slide going
	// down, sliding, at the bag, sitting up and getting up; its first dive driving off, in the
	// air, down, on hands and knees and getting up.
	const bool bWantSlides = SlideShotsLeft > 0, bWantDives = DiveShotsLeft > 0;
	if (bWantSlides && Slides.Num() > 0)
	{
		const float Marks[5] = { -0.3f, -0.15f, 0.f, 0.4f, 0.8f };
		for (int32 M = 0; M < 5; ++M)
		{
			ExtraShots.Emplace(Slides[0].T + Marks[M], FString::Printf(TEXT("slide_%02d_%d.png"), SlideShotIndex, M + 1));
		}
		ShotSlide = 0;
		++SlideShotIndex;
		--SlideShotsLeft;
	}
	else
	{
		ShotSlide = -1;
	}
	// -BbDiveBackShots: its first runner's dive back leaving his feet, in the air, the hand on
	// the bag, down, and getting up.
	for (int32 K = 0; DiveBackShotsLeft > 0 && K < Seen.Num() && ShotDiver < 0; ++K)
	{
		for (uint32 D = 0; D < Seen[K].n_dives && ShotDiver < 0; ++D)
		{
			const BbDive& Dv = Seen[K].dives[D];
			if (Dv.base == 0)
			{
				continue;
			}
			const float T0 = K * Step - Dv.since_s, Touch = T0 + Dv.since_s + Dv.end_in_s, Up = T0 + Dv.since_s + Dv.up_in_s;
			const float Marks[5] = { T0, 0.5f * (T0 + Touch), Touch, Up - 0.45f, Up - 0.15f };
			for (int32 M = 0; M < 5; ++M)
			{
				ExtraShots.Emplace(Marks[M], FString::Printf(TEXT("diveback_%02d_%d.png"), DiveBackShotIndex, M + 1));
			}
			ShotDiver = Dv.agent;
			ShotDiveFrom = T0;
			ShotDiveYaw = ToUE(Dv.dir[0], Dv.dir[1], 0.0).Rotation().Yaw;
			if (bStagingLog)
			{
				UE_LOG(LogBb, Display, TEXT("BB_DIVEBACK play=%u agent=0x%03x base=%d leave=%.2f end=%.2f touched=%u up=%.2f"), Current.Info.play_index, Dv.agent, Dv.base, T0, Touch, Dv.touched, Up);
			}
			++DiveBackShotIndex;
			--DiveBackShotsLeft;
		}
	}
	for (int32 K = 0; bWantDives && K < Seen.Num() && ShotDiver < 0; ++K)
	{
		if (Seen[K].n_dives > 0 && Seen[K].dives[0].base == 0)
		{
			const BbDive& Dv = Seen[K].dives[0];
			const float T0 = K * Step - Dv.since_s, Up = T0 + Dv.since_s + Dv.up_in_s;
			const float Marks[5] = { T0 - 0.13f, T0, T0 + 0.25f, Up - 0.6f, Up - 0.3f };
			for (int32 M = 0; M < 5; ++M)
			{
				ExtraShots.Emplace(Marks[M], FString::Printf(TEXT("dive_%02d_%d.png"), DiveShotIndex, M + 1));
			}
			ShotDiver = Dv.agent;
			ShotDiveFrom = T0;
			ShotDiveYaw = ToUE(Dv.dir[0], Dv.dir[1], 0.0).Rotation().Yaw;
			++DiveShotIndex;
			--DiveShotsLeft;
		}
	}
	// -BbBaseMapShots: a play with a runner on or one left on, photographed along its length.
	if (BaseMapShotsLeft > 0 && ((Before.bases & 7) != 0 || (Current.Info.bases & 7) != 0))
	{
		const float Marks[4] = { 0.2f, 0.4f, 0.6f, 0.85f };
		for (int32 M = 0; M < 4; ++M)
		{
			ExtraShots.Emplace(Current.Info.duration_s * Marks[M], FString::Printf(TEXT("basemap_%02d_%d.png"), BaseMapShotIndex, M + 1));
		}
		++BaseMapShotIndex;
		--BaseMapShotsLeft;
	}
	// -BbFielderShots: one man, from one side, along a stretch of the play.
	if (FielderShotAgent >= 0)
	{
		for (float T = FielderShotFrom; T <= FielderShotTo + 1e-4f; T += FielderShotEvery)
		{
			ExtraShots.Emplace(T, FString::Printf(TEXT("fielder_%x_%d_%05d.png"), FielderShotAgent, FielderShotSide, FMath::RoundToInt(T * 1000.f)));
		}
	}
	ExtraShots.Sort([](const TPair<float, FString>& A, const TPair<float, FString>& B) { return A.Key < B.Key; });
}

void ABbDirector::PlaceDiver(ASkeletalMeshActor* F, const FVector& Foot, float Yaw, float TiltDeg, float LiftCm) const
{
	// The mannequin's mesh faces +Y in its own frame. A tilt tips him forward about the axis
	// across his body, pivoting at the feet; tipped, his middle (not his feet) is kept over
	// the sim's position. LiftCm raises (or, negative, lowers) him.
	const FQuat Facing(FRotator(0.f, Yaw - 90.f, 0.f));
	const float S = FMath::Sin(FMath::DegreesToRadians(FMath::Abs(TiltDeg)));
	const FQuat Tip(FVector(1.f, 0.f, 0.f), FMath::DegreesToRadians(DiveTiltSign * TiltDeg));
	const FVector Ahead = FRotator(0.f, Yaw, 0.f).Vector();
	F->SetActorLocationAndRotation(Foot - Ahead * (DiveBodyBackCm * S) + FVector(0, 0, LiftCm), Facing * Tip);
}

// A loose bat has no gameplay contacts. Sample its flight and first skip
// directly from play time so pausing or seeking needs no animation history.
void ABbDirector::LooseBat(double Elapsed, FVector& Knob, FVector& Tip) const
{
	constexpr double Balance = 0.64; // fraction from the knob toward the heavier barrel
	constexpr double Gravity = 981.0; // cm/s²
	const FVector Start = FMath::Lerp(BatNote.DropKnob, BatNote.DropTip, Balance);
	const FVector Axis = BatNote.DropTip - BatNote.DropKnob;
	const double Length = Axis.Size();
	const double Side = BatNote.bWalk ? (Current.Info.top ? -1.0 : 1.0) : (BatNote.bLeftBox ? 1.0 : -1.0);
	// Lie in foul ground, clear of the catcher and the line to first.
	const FVector Landing(BatNote.bWalk ? 20.0 : -18.0, Side * 152.4, 0);
	const double KnobR = 2.6 * BbLook::BatThick, BarrelR = 3.3 * BbLook::BatThick;
	const double Floor = FMath::Lerp(KnobR, BarrelR, Balance);
	const double Vz = BatNote.bWalk ? 55.0 : -35.0;
	const double Flight = (Vz + FMath::Sqrt(Vz * Vz + 2 * Gravity * (Start.Z - Floor))) / Gravity;
	const double Air = FMath::Min(Elapsed, Flight);
	const double Skip = (Gravity * Flight - Vz) * 0.14;
	const double Bounce = FMath::Clamp(Elapsed - Flight, 0.0, 2 * Skip / Gravity);
	const double Slide = FMath::Clamp((Elapsed - Flight) / 0.30, 0.0, 1.0);
	const FVector Drift = (Landing - Start).GetSafeNormal2D();
	FVector Center = FMath::Lerp(Start, Landing - Drift * 12, Air / Flight) + Drift * (12 * Slide * (2 - Slide));
	Center.Z = Air < Flight ? Start.Z + Vz * Air - 0.5 * Gravity * Air * Air
		: Floor + Bounce * (Skip - 0.5 * Gravity * Bounce);
	// Finish with both ends supported by their different radii.
	const double Rise = BarrelR - KnobR;
	FVector Flat = Axis.GetSafeNormal2D(1e-6, FVector::ForwardVector) * FMath::Sqrt(Length * Length - Rise * Rise);
	Flat.Z = Rise;
	const FVector Along = FQuat::Slerp(FQuat::Identity, FQuat::FindBetweenNormals(Axis / Length, Flat / Length),
		Air / Flight).RotateVector(Axis);
	Knob = Center - Balance * Along;
	Tip = Knob + Along;
}

void ABbDirector::PlaceBat(AStaticMeshActor* Stick, const FVector& Knob, const FVector& Tip)
{
	// Either shape's long axis is its local Z: the cylinder's middle is its origin, the
	// turned bat's knob is.
	Stick->SetActorRotation(FRotationMatrix::MakeFromZ(Tip - Knob).Rotator());
	if (bTurnedBat)
	{
		Stick->SetActorLocation(Knob);
		Stick->SetActorScale3D(FVector(BbLook::BatThick, BbLook::BatThick, (Tip - Knob).Size() / UBbFigureShop::BatCm));
	}
	else
	{
		Stick->SetActorLocation((Knob + Tip) * 0.5);
	}
}

// The walk and the coded stance blend in bone space. Follow the actual blended
// wrist after animation, including the frame in which the idle clip replaces the walk.
void ABbDirector::PlaceCarriedBat(int32 Slot)
{
	const bool bAtBat = Slot == BatCarrier;
	AStaticMeshActor* Stick = bAtBat ? Bat.Get() : (Slot >= MaxActors ? SpareBats[Slot - MaxActors].Get() : nullptr);
	if (!Stick || Stick->IsHidden() || !Figures.IsValidIndex(Slot) || Figures[Slot]->IsHidden())
	{
		return;
	}
	const double Lift = bAtBat ? CarryLift : 0.0;
	const float WalkTime = bAtBat ? ResetTime : ExitClock;
	const FTransform Body = Figures[Slot]->GetActorTransform();
	const FVector Down = Body.TransformVector(CarryAxis).GetSafeNormal();
	USkeletalMeshComponent* Skin = Figures[Slot]->GetSkeletalMeshComponent();
	const FVector Wrist = Skin->GetSocketLocation(TEXT("hand_r"));
	// The handle lies across the closed hand, where the arm solver puts the grip: a
	// GripPastCm along the forearm from the wrist (the bat used to pass through the wrist).
	const FVector Forearm = (Wrist - Skin->GetSocketLocation(TEXT("lowerarm_r"))).GetSafeNormal();
	FVector Axis = Down;
	if (Lift > 0.0)
	{
		const FQuat Raise = FQuat::FindBetweenNormals(Down, (BatTip - BatKnob).GetSafeNormal());
		Axis = FQuat::Slerp(FQuat::Identity, Raise, Lift).RotateVector(Down);
	}
	// While he walks the barrel swings about the grip, fore and aft like the arm it hangs
	// from, a tenth of a second behind it, and dies away as the second hand takes hold: the
	// handle stays in the palm and only its angle changes (both ends are placed from the
	// grip at the bat's own length). Nothing is left of it by the stance.
	const double Walking = FMath::SmoothStep(15.0, 90.0, (double)FigureState[Slot].SpeedCm) * (1.0 - FMath::SmoothStep(0.0, 0.5, Lift));
	if (Walking > 0.0)
	{
		const FVector Lateral = Body.TransformVector(FVector(1, 0, 0)).GetSafeNormal();
		const double Swing = BatWalkSwingDeg * Walking * FMath::Sin(2.0 * PI * BatWalkHz * (WalkTime - BatWalkLagS));
		Axis = FQuat(Lateral, FMath::DegreesToRadians(Swing)).RotateVector(Axis);
	}
	const double Grip = FMath::Lerp(CarryGripCm, BbMotion::GripHighCm * FMath::Abs(Body.GetScale3D().Z), Lift);
	const FVector HandAt = FMath::Lerp(Wrist + Forearm * (BbMotion::GripPastCm * FMath::Abs(Body.GetScale3D().Z)), Wrist + CarryGripOffset, Lift);
	const FVector Knob = HandAt - Axis * Grip;
	PlaceBat(Stick, Knob, Knob + Axis * BatLenCm);
	if (ABbFigure* Carrier = Cast<ABbFigure>(Figures[Slot]))
	{
		// His upper hand closes on the handle; the lower one joins it as the bat comes up.
		Carrier->SetBatHold(Knob, Knob + Axis * BatLenCm, FMath::SmoothStep(0.55f, 0.95f, (float)Lift), 1.f);
		Carrier->FitBatHands();
	}
	if (bAtBat && bStagingLog && (Lift > 0.0 || FMath::Fmod(ResetTime, 0.25f) < GetWorld()->GetDeltaSeconds()))
	{
		UE_LOG(LogBb, Display, TEXT("BB_BATCARRY agent=0x%03x reset_t=%.3f lift=%.3f knob=(%.1f, %.1f, %.1f) tip_z=%.1f cm"),
			FigureState[Slot].Agent, ResetTime, Lift, Knob.X, Knob.Y, Knob.Z, Knob.Z + Axis.Z * BatLenCm);
	}
}

void ABbDirector::ArrangeFigureShot(int32 Step)
{
	// A row along the line from second base to centre field, on the outfield grass. The sun
	// is over the third-base side, so the row faces that way to be photographed from the
	// front and turns its back to the same camera for the numbers.
	// The last picture is the turn again with every figure shown in a mirror, as a
	// left-hander's motions are: the lettering must still read.
	// Then the kit (step 2): the home nine as they take the field, from the front and (every
	// one in a mirror, which must leave each glove on the same hand) from behind; and eight
	// visitors in batting helmets turned through eight angles, a bat stood beside the first.
	const bool bKitField = Step == 6 || Step == 7, bKitBat = Step == 8;
	const bool bTurn = Step == 4 || Step == 5 || bKitBat;
	const int32 Count = bTurn ? 8 : 9;
	const double Gap = bTurn ? 1.05 : 0.95, Y0 = 50.0 - Gap * (Count - 1) * 0.5;
	for (int32 I = 0; I < Figures.Num(); ++I)
	{
		ASkeletalMeshActor* F = Figures[I];
		F->SetActorHiddenInGame(I >= Count);
		if (I >= Count)
		{
			continue;
		}
		const BbPlayer& P = ShotPlayers[bKitBat ? I : bKitField ? 9 + I : bTurn ? 9 : (Step % 2) * 9 + I];
		if (ABbFigure* Dressed = FigureShop ? Cast<ABbFigure>(F) : nullptr)
		{
			Dressed->Dress(&P, P.side);
			Dressed->SetMirror(Step == 5 || Step == 7);
			Dressed->SetRole(bKitBat ? EBbRole::Hitter : !bKitField ? EBbRole::Plain : P.position == 2 ? EBbRole::Catcher : P.position == 3 ? EBbRole::FirstBaseman : EBbRole::Fielder);
			// The kit rows exercise the same equipment as the game. The pitcher-only
			// baseline historically shows the stock figures throughout this gallery.
			Dressed->SetBaseModel((bKitField || bKitBat) ? EBbBaseModel::Lineup : EBbBaseModel::Legacy);
		}
		const double Y = Y0 + Gap * I;
		const float Yaw = bTurn ? -90.f + 45.f * I : (Step == 2 || Step == 3 || Step == 7 ? 90.f : -90.f);
		PlaceDiver(F, ToUE(0.0, Y, Park->GroundZ(0.0, Y)), Yaw, 0.f, 0.f);
		USkeletalMeshComponent* C = F->GetSkeletalMeshComponent();
		PlayClip(C, AnimIdle, true);
	}
	Bat->SetActorHiddenInGame(!bKitBat);
	if (bKitBat)
	{
		const double Y = Y0 + Gap * 0.5, G = Park->GroundZ(-0.9, Y);
		PlaceBat(Bat, ToUE(-0.9, Y, G + 0.87), ToUE(-0.9, Y, G + 0.01));
	}
	const FVector Eye = ToUE(-8.6, 50.0, 1.35);
	Camera->SetActorLocationAndRotation(Eye, (ToUE(0.0, 50.0, 0.95) - Eye).Rotation());
	Camera->GetCameraComponent()->SetFieldOfView(54.f);
	ShownCam = -1;
}

void ABbDirector::PoseFigure(int32 Slot, const BbActor& A, const BbFrame& Frame, const FPoseInput& In, float SimDt, float DeltaSeconds)
{
	ASkeletalMeshActor* F = Figures[Slot];
	USkeletalMeshComponent* C = F->GetSkeletalMeshComponent();
	FFigureState& St = FigureState[Slot];
	St.BagStepM = FVector2D::ZeroVector;
	const FVector Foot = ToUE(A.pos);
	const float PathYaw = ToUE(In.Dir.X, In.Dir.Y, 0.0).Rotation().Yaw;
	// Speed from how far he moved in sim time. A new agent in this slot, or a jump of
	// more than a sprinter could cover (a new play), is a placement, not a run.
	if (St.Agent != A.agent)
	{
		St.ResetTurn();
		St.Agent = A.agent;
		St.SpeedCm = 0.f;
		St.Gait = -1;
		St.Yaw = In.bFacePath ? PathYaw : YawToPlate(Foot);
		St.Motion = 0;
		St.MotionW = 0.f;
		St.Off = FVector2D::ZeroVector;
		St.Ready = 0.f;
		St.Carry = 0.f;
		St.Lower = 1.f;
	}
	else if (SimDt > 1e-5f)
	{
		const float Raw = (Foot - St.Pos).Size2D() / SimDt;
		St.SpeedCm = Raw > 1400.f ? 0.f : FMath::FInterpTo(St.SpeedCm, Raw, DeltaSeconds, 12.f);
	}
	// Between pitches the client's own plan says how fast he is going, wherever the frames
	// happened to fall.
	if (In.bStaged)
	{
		St.SpeedCm = In.PlannedMps * 100.f;
	}
	// A short staged move is a shuffle: back-step or sidestep, still facing the plate.
	const bool bShuffleClips = AnimWalkBack && AnimWalkLeft && AnimWalkRight;
	const bool bShuffle = (In.bStaged && In.bMoving && !In.bFacePath && bShuffleClips) || (In.bLeading && bShuffleClips);
	// Facing: where he is going if he is moving, otherwise the plate (everyone watches the
	// pitch; the batter stands side-on to the pitcher). Between pitches it comes from the
	// planned path, so he turns before he sets off rather than after.
	const FVector Move = Foot - St.Pos;
	const int32 Position = A.agent & 0x7F;
	const bool bFielder = (A.agent & 0x80) != 0;
	const bool bOutfieldApproach = IsOutfielder(A.agent) && In.bPending && !In.bStaged;
	// Everyone reacts to the batted ball, including men covering a bag or
	// backing up the catch. Stop at first possession, before any relay.
	const bool bFirstMove = bFielder && Position >= 3 && Position <= 9 && !In.bStaged && !bReset
		&& Current.Info.exit_velocity_mps > 0.f && Current.Info.contact_s >= 0.f
		&& PlayTime >= Current.Info.contact_s + PendingAfterS
		&& (Catches.IsEmpty() || PlayTime < Catches[0].T)
		&& (Current.Info.dead_s < 0.f || PlayTime < Current.Info.dead_s);
	float WantYaw = St.Yaw;
	if (In.bStaged)
	{
		WantYaw = In.bFacePath || (In.bMoving && !bShuffleClips) ? PathYaw : YawToPlate(Foot);
	}
	else if (In.bLeading && bShuffleClips)
	{
		WantYaw = YawToPlate(Foot);
	}
	else if (bOutfieldApproach || (bFirstMove && (!In.bPending || St.SpeedCm < 40.f)))
	{
		// Let him open his shoulders with his steps. While planted he keeps watching
		// from his ready stance, even when the eventual catch is behind him.
		if (St.SpeedCm >= 40.f && Move.SizeSquared2D() > 1e-4)
		{
			WantYaw = Move.Rotation().Yaw;
		}
	}
	else if (In.bPending && St.SpeedCm < PendingRunCmps)
	{
		// A man who is to take a ball sets his face to where it comes down. At a walking pace
		// the sim's track may wander (a first step, a correction) and his heading with it,
		// which showed as a turn on the spot; he turns to the ball's spot and stays turned.
		const FVector To = In.PendingAt - Foot;
		if (To.SizeSquared2D() > 150.0 * 150.0)
		{
			WantYaw = To.Rotation().Yaw;
		}
	}
	else if (St.SpeedCm > 90.f && Move.SizeSquared2D() > 1e-4)
	{
		WantYaw = Move.Rotation().Yaw;
	}
	else if (St.SpeedCm < 40.f)
	{
		WantYaw = YawToPlate(Foot);
	}
	// Baseball motions, driven by play time so they hold their place when paused or sped up.
	// A player walking off makes none.
	const bool bMotions = !In.bExiting;
	const bool bStill = St.SpeedCm < 40.f;
	const UAnimSequence* Manual = nullptr;
	float ClipTime = 0.f;
	// The stand-in clips are right-handed. A left-hander's delivery, throw or stance is the
	// same clip in a mirror: the figure is flipped across his own facing (owner backlog A1).
	const BbPlayer* Player = FigurePlayer(Slot, A.agent);
	const bool bLefty = Player && Player->throws == 1;
	// The coded motions (BbPose.h): the pitcher's delivery and the catcher's crouch. Each
	// begins in the last moments of the reset (he comes set, the catcher squats), so the
	// pitch opens on it.
	UBbPoseAnim* Coded = Skel.Ok() ? Cast<UBbPoseAnim>(C->GetAnimInstance()) : nullptr;
	if (Coded && Coded->PelvisBone == INDEX_NONE)
	{
		Coded->UpperBones = Skel.UpperBones();
		Coded->PelvisBone = Skel.PelvisBone();
		for (int32 Side = 0; Side < 2; ++Side)
		{
			Coded->Stride.Foot[Side] = Skel.FootBone(Side);
			Coded->Stride.Ball[Side] = Skel.BallBone(Side);
			Coded->Stride.Stud[Side] = Skel.Stud(Side);
		}
	}
	// The coded motions are right-handed, so a left-handed fielder is shown in a mirror the
	// whole time he is out there (his glove then sits on the hand the viewer expects).
	bool bMirror = Coded && bFielder && bLefty;
	if (In.bExiting && Exits[Slot - MaxActors].Move.bStrikeout)
	{
		bMirror = Exits[Slot - MaxActors].Move.bLeftBox;
	}
	else if (Slot == MaxActors + MaxExiting)
	{
		// Keep the bat in the same hand when the walk starts. A switch
		// hitter bats opposite the opposing pitcher's throwing hand.
		const uint16 Pitcher = ((A.agent ^ 0x100) & 0x100) | 0x81;
		const BbPlayer* Arm = FieldPlayer(Pitcher);
		bMirror = Player && (Player->bats == 1 || (Player->bats == 3 && (!Arm || Arm->throws != 1)));
	}
	const float MaskT = bMaskToss && !bReset && Position == 2 && bFielder && Coded
		? PlayTime - Current.Info.contact_s : -1.f;
	constexpr float Grip = 0.39f, MaskReleaseS = 0.65f, FollowEnd = 1.05f;
	int32 Motion = 0;
	float MotionT = St.MotionT;
	const bool bSetUp = bReset && In.bStaged && !In.bMoving && ResetDuration - ResetTime < SetLeadS;
	// A fielder away from the battery is down and set as the pitch is thrown.
	const bool bReadyNow = bFielder && Position >= 3 && bStill && (bSetUp || (!bReset && PlayTime < ReadyUntil));
	St.Ready = FMath::FInterpConstantTo(St.Ready, bReadyNow ? 1.f : 0.f, SimDt, 1.f / 0.35f);
	St.Carry = FMath::FInterpConstantTo(St.Carry, In.bHolds ? 1.f : 0.f, SimDt, 1.f / 0.2f);
	// A man settling under a ball or stepping to a throw, short of a run, squares up to it:
	// he faces the ball and his feet are the pose's. (At a run he takes it going away.)
	const bool bSettle = In.bCatch && (In.CatchDt < 0.15f || (In.bBag && (In.bFinishFirst || In.bPlantFirst))) && St.SpeedCm < SettleMaxCmps;
	constexpr float StandCmps = 60.f;
	constexpr float LegBlendS = 0.25f;
	St.Lower = FMath::FInterpConstantTo(St.Lower, (St.SpeedCm < StandCmps || bSettle || St.bTurn) && !(In.bStaged && In.bMoving) ? 1.f : 0.f, SimDt, 1.f / (St.bTurn ? 0.08f : LegBlendS));
	if (Coded && bMotions && bFielder && In.DiveSince < 0.f)
	{
		if (Position == 1 && !bReset && PlayTime < BbMotion::DeliveryEndS)
		{
			Motion = 1;
			MotionT = PlayTime;
		}
		else if (Position == 1 && bSetUp && St.Off.IsNearlyZero(2.0))
		{
			Motion = 1;
			MotionT = (Current.Info.bases & 7) == 0 || Current.Info.outs >= 3 ? BbMotion::WindupStartS : BbMotion::DeliveryStartS;
		}
		else if (Position == 2 && bStill && (bSetUp || (!bReset && PlayTime < CrouchUntil)))
		{
			Motion = 2;
		}
		// A throw to make, a ball to take, the ball in his hands, or the ready position (the
		// catcher's crouch takes the pitch itself).
		if (In.bThrow || (Motion != 2 && In.bCatch) || (Motion == 0 && (In.bHolds || bReadyNow || (MaskT >= 0.12f && MaskT < FollowEnd))))
		{
			Motion = 4;
		}
	}
	// A dive (player-visuals §11): as the sim has it, he leaves his feet toward the ball,
	// lies where he landed, and is back up when the sim says.
	if (Coded && bMotions && bFielder && In.DiveSince >= 0.f)
	{
		Motion = 5;
	}
	// The batter at the plate, from the moment he stands in: at ease between pitches, in his
	// stance as the pitcher comes set, and whatever the bat does from there.
	const FBatNote& Bn = bReset ? NextBatNote : BatNote;
	if (Coded && bMotions && !bFielder && Bn.bBat && bStill && (!bReset || (In.bStaged && !In.bMoving))
		&& FMath::Square(A.pos[0] - Bn.Spot.X) + FMath::Square(A.pos[1] - Bn.Spot.Y) < 0.04)
	{
		Motion = 3;
	}
	// On his way to the plate he has his bat in his hand (placed once the figures are drawn).
	if (Coded && bMotions && bReset && In.bToPlate && Motion != 3)
	{
		// Mirror for the batting side throughout, so the same hand stays on top.
		bMirror = Bn.bLeftBox;
		BatCarrier = Slot;
		CarryLift = 0.0;
	}
	// A runner sliding into a base.
	if (Coded && bMotions && !bFielder && (In.bSlide || In.bBrake) && !bReset)
	{
		Motion = In.bSlide ? 6 : 8;
		MotionT = In.SlideT;
	}
	// A runner diving back to a bag, as the sim has it (player-visuals §11).
	if (Coded && bMotions && !bFielder && In.bDiveBack && !bReset)
	{
		Motion = 7;
	}
	// (A pitcher who dives on an early comebacker is diving, not finishing his delivery.)
	if (!Coded && bMotions && bFielder && Position == 1 && !In.bStaged && PlayTime < 0.8f && AnimPitch && In.DiveSince < 0.f)
	{
		// The delivery: the clip's strike (1.0 s in) lands on the release (play time 0).
		Manual = AnimPitch;
		ClipTime = PlayTime + 1.0f;
		WantYaw = YawToPlate(Foot);
		bMirror = bLefty;
	}
	else if (!Coded && bMotions && bFielder && AnimDive && AnimCrouch && In.DiveSince >= 0.f)
	{
		// A dive, as the sim has it: he leaves his feet toward the ball (the sim carries his
		// body there), lies where he landed, and is back up when the sim says. Stand-ins:
		// a held leap with an arm reaching overhead, which the layout (below) turns into a
		// reach for the ball; then, over the last DiveRiseS, a landing clip from its crouch
		// up to standing.
		if (In.DiveUpIn < DiveRiseS)
		{
			Manual = AnimCrouch;
			ClipTime = (1.f - In.DiveUpIn / DiveRiseS) * 0.9f * AnimCrouch->GetPlayLength();
		}
		else
		{
			Manual = AnimDive;
			ClipTime = DiveClipFrac * AnimDive->GetPlayLength();
		}
		if (In.bDiveDir)
		{
			WantYaw = In.DiveYaw;
		}
	}
	else if (!Coded && bMotions && bFielder && AnimThrow && In.ThrowClip >= 0.f && In.ThrowClip <= ThrowClipS)
	{
		// A throw: the clip's release (ThrowReleaseS in) lands on the known release time, and
		// its phase follows from that time every frame, follow-through included. He turns
		// toward where the ball is going. Possession comes from the sim's record (or the
		// staging's plan), never from how near the ball is.
		Manual = AnimThrow;
		ClipTime = In.ThrowClip;
		WantYaw = In.ThrowYaw;
		// The stand-in throw clip strikes with the left arm (owner, 2026-11-15: right-handed
		// infielders looked left-handed), so it is the right-hander who gets the mirror.
		bMirror = bThrowClipLeftArm ? !bLefty : bLefty;
	}
	if (!Coded && bMotions && !Manual && bFielder && Position == 2 && bStill && !In.bStaged && PlayTime < 0.6f && AnimCrouch)
	{
		// The catcher squats to receive the pitch.
		Manual = AnimCrouch;
		ClipTime = 0.1f;
	}
	if (!Coded && bMotions && !bFielder && Frame.has_bat != 0 && AnimStance)
	{
		// The batter: whoever is at the bat's knob. Hands up in a stance; as the bat comes
		// around, his body turns with it.
		const FVector Knob = ToUE(Frame.bat_knob);
		if ((FVector(Knob.X, Knob.Y, 0) - FVector(Foot.X, Foot.Y, 0)).Size() < 160.f && bStill)
		{
			Manual = AnimStance;
			ClipTime = 0.f;
			// A left-handed batter (in the first-base-side box, sim x > 0) is the right-handed
			// stance in a mirror.
			bMirror = A.pos[0] > 0.f;
			const FVector Along = ToUE(Frame.bat_tip) - Knob;
			if (Along.Size2D() > 45.f)
			{
				// Hips lead the barrel: face between the bat's direction and the pitcher.
				WantYaw = (Along.GetSafeNormal2D() + ToUE(0, 1, 0).GetSafeNormal() * 0.6).Rotation().Yaw;
			}
		}
	}
	// A coded motion: how much of it shows. It comes in and goes out over MotionBlendS (a
	// dive or a slide comes in faster: he is down in a third of a second). The motions are
	// right-handed, so a left-hander is shown in a mirror for as long as any of one shows.
	if (Manual || !Coded)
	{
		St.MotionW = 0.f;
		Motion = 0;
	}
	if (Motion != 0 && Motion != St.Motion)
	{
		// (A dive ends standing with the ball in his hands, as the fielder's pose has him.)
		if (!(St.Motion == 5 && Motion == 4))
		{
			St.MotionW = 0.f;
		}
		St.Motion = Motion;
	}
	St.MotionW = FMath::FInterpConstantTo(St.MotionW, Motion != 0 ? 1.f : 0.f, SimDt, 1.f / (Motion >= 5 ? 0.12f : MotionBlendS));
	St.MotionT = MotionT;
	const float MotionShown = St.MotionW * St.MotionW * (3.f - 2.f * St.MotionW);
	if (St.MotionW > 0.f)
	{
		// (The batter is posed facing the pitcher; which side he bats from is where he stands.)
		if (St.Motion == 5)
		{
			// He faces the way he dove.
			WantYaw = In.DiveSince >= 0.f && In.bDiveDir ? In.DiveYaw : St.Yaw;
		}
		else if (St.Motion == 6 || St.Motion == 8)
		{
			WantYaw = In.bSlide || In.bBrake ? In.SlideYaw : St.Yaw;
		}
		else if (St.Motion == 7)
		{
			WantYaw = In.bDiveBack ? In.DiveBackYaw : St.Yaw;
		}
		else if (St.Motion != 4)
		{
			WantYaw = St.Motion == 3 ? ToUE(0.0, 1.0, 0.0).Rotation().Yaw : YawToPlate(Foot);
		}
		else if (In.Pickup)
		{
			// Stay on the approach through the scoop. Turn as he rises,
			// leaving time for the shoulders to come round after the hips.
			const FVector Line = In.Pickup->Center - In.Pickup->PreviousStep;
			WantYaw = Line.Rotation().Yaw;
			if (In.bThrow)
			{
				const float End = FMath::Clamp(In.CatchDt - In.ThrowT - 0.12f, 0.22f, 0.38f);
				WantYaw += FRotator::NormalizeAxis(In.ThrowYaw - WantYaw) * FMath::SmoothStep(0.075f, End, In.CatchDt);
			}
		}
		else if (In.bThrow)
		{
			// He turns to throw where the ball is going.
			WantYaw = In.ThrowYaw;
		}
		else if (!bReset && In.bHolds && !In.bCatch && IsOutfielder(A.agent))
		{
			// When he has time after the exchange, open toward the
			// target on the gather step, before replacing the lead foot.
			for (const FThrowNote& Throw : Throws)
			{
				const float Until = Throw.ReleaseAt - PlayTime;
				if (Throw.Agent == A.agent && Throw.bHop && Until > 0.f && Until <= 0.67f)
				{
					WantYaw = Throw.Yaw;
					break;
				}
			}
		}
		else if (bSettle && In.bPlantFirst && In.bBag)
		{
			// On the bag for a force he faces the way he stretches: toward where the ball is
			// to be caught if it is out from the bag, toward the man who threw it if not.
			const FVector Out = In.CatchAt - In.BagAt;
			WantYaw = Out.SizeSquared2D() > 45.0 * 45.0 ? Out.Rotation().Yaw : In.Incoming.Rotation().Yaw;
		}
		else if (bSettle && In.CatchDt < 0.f && (ToUE(Frame.ball) - Foot).SizeSquared2D() > 900.0)
		{
			WantYaw = (ToUE(Frame.ball) - Foot).Rotation().Yaw;
		}
		else if (bSettle)
		{
			WantYaw = St.Yaw;
		}
		bMirror = St.Motion == 3 ? Bn.bLeftBox : St.Motion >= 6 ? false : bLefty;
	}
	// Turns ease on play time, so a pause holds them and fast playback keeps up.
	const float PreviousYaw = St.Yaw;
	const float EasedYaw = FMath::RInterpTo(FRotator(0, St.Yaw, 0), FRotator(0, WantYaw, 0), SimDt, Manual || (St.Motion == 4 && In.bThrow) || (St.MotionW > 0.f && St.Motion >= 5) ? 18.f : TurnRate).Yaw;
	const bool bTurnWithSteps = (bOutfieldApproach || bFirstMove) && !Manual && !bSettle && !In.bThrow
		&& (St.MotionW <= 0.f || St.Motion == 4);
	St.Yaw = bTurnWithSteps
		? FMath::FixedTurn(St.Yaw, EasedYaw, Move.Size2D() * FieldTurnDegPerCm)
		: EasedYaw;
	// A relay can reverse the heading. A turn proportional to the
	// whole remaining angle snaps the torso around in the first frame.
	if (St.Motion == 4 && SimDt > 0 && (In.bCatch || In.bThrow || (In.bHolds && !bReset)))
	{
		const float Delta = FMath::Abs(FRotator::NormalizeAxis(In.ThrowYaw - PreviousYaw));
		const float Rate = In.bThrow ? FMath::Max(490.f, Delta / FMath::Max(0.09f, -In.ThrowT - 0.13f)) : 410.f;
		St.Yaw = FMath::FixedTurn(PreviousYaw, St.Yaw, Rate * SimDt);
	}
	// A big change of heading at a walk is a step, not a swivel about the origin: the yaw is
	// laid out here and the feet are put on the field in the pose block below.
	const float TurnClock = bReset ? ResetTime : PlayTime;
	if (St.bTurn && (TurnClock < St.TurnT0 - 0.02f || TurnClock > St.TurnT0 + St.TurnDur))
	{
		if (TurnClock >= St.TurnT0)
		{
			St.Yaw = FRotator::NormalizeAxis(St.TurnY0 + St.TurnDelta);
		}
		St.bTurn = false;
		St.TurnEnd = TurnClock;
	}
	if (!St.bTurn && St.Motion == 4 && St.MotionW > 0.3f && !bReset && bFielder && IsOutfielder(A.agent) && !Manual
		&& !In.bThrow && !In.Pickup && !In.bExiting && !In.bStaged && St.SpeedCm < SettleMaxCmps
		&& TurnClock > St.TurnEnd + 0.3f && (bSettle || In.bPending || In.bCatch))
	{
		const float Need = FRotator::NormalizeAxis(WantYaw - PreviousYaw);
		if (FMath::Abs(Need) > TurnStepMinDeg)
		{
			St.bTurn = true;
			St.TurnT0 = TurnClock;
			St.TurnY0 = PreviousYaw;
			St.TurnDelta = Need;
			St.TurnDur = FMath::Clamp(0.2f + 0.0016f * FMath::Abs(Need), 0.3f, 0.46f);
			St.bTurnPivotLeft = Need > 0.f;
			St.TurnOrigin = Foot + FVector(St.Off.X, St.Off.Y, 0.f);
			if (bStagingLog)
			{
				UE_LOG(LogBb, Display, TEXT("BB_TURNSTEP play=%u agent=0x%03x t=%.3f from=%.0f by=%.0f dur=%.2f speed_cmps=%.0f"),
					Current.Info.play_index, A.agent, TurnClock, PreviousYaw, Need, St.TurnDur, St.SpeedCm);
			}
		}
	}
	if (St.bTurn)
	{
		// The hips follow the opening foot: they start after it has lifted and are round by
		// the time it is down.
		const float U = FMath::Clamp((TurnClock - St.TurnT0) / St.TurnDur, 0.f, 1.f);
		St.Yaw = FRotator::NormalizeAxis(St.TurnY0 + St.TurnDelta * FMath::SmoothStep(0.2f, 0.9f, U));
	}
	St.Pos = Foot;
	// A dive lays him out: tipped forward from the feet over DiveFallS, coming down onto the
	// turf as he lands (late, so he is in the air first), flat until he gets up.
	float Tilt = 0.f;
	float Lift = 0.f;
	if (Manual && Manual == AnimDive && In.DiveSince >= 0.f)
	{
		const float Down = FMath::Clamp(In.DiveSince / DiveFallS, 0.f, 1.f);
		Tilt = DiveTiltDeg * FMath::Sin(HALF_PI * Down);
		Lift = DiveDropCm * Down * Down;
	}
	else if (Manual && Manual == AnimCrouch && In.DiveSince >= 0.f)
	{
		// Getting up: the layout eases off over the first half of the rise, so he comes up
		// from where he lay rather than jumping to his feet.
		const float Left = FMath::Clamp((In.DiveUpIn / DiveRiseS - 0.5f) / 0.5f, 0.f, 1.f);
		const float Ease = Left * Left * (3.f - 2.f * Left);
		Tilt = DiveTiltDeg * Ease;
		Lift = DiveDropCm * Ease;
	}
	// The mannequin faces +Y in its own frame, so its left and right are its X.
	ABbFigure* Dressed = FigureShop ? Cast<ABbFigure>(F) : nullptr;
	if (Dressed)
	{
		// Who he is: his club's uniform, his number, his own height and build.
		if (MaskT < Grip)
		{
			Dressed->PlaceMask(nullptr);
		}
#if !UE_BUILD_SHIPPING
		if (bStagingLog && bReset)
		{
			const BbPlayer* BeforePlayer = Sim->Player(A.agent);
			const BbPlayer* AfterPlayer = NextPlay.Player(A.agent);
			if (BeforePlayer && AfterPlayer && BeforePlayer->player_id != AfterPlayer->player_id)
			{
				const BbPlayer* Expected = In.bExiting ? BeforePlayer : AfterPlayer;
				if (!Player || Player->player_id != Expected->player_id || Player->number != Expected->number || Player->throws != Expected->throws)
				{
					UE_LOG(LogBb, Error, TEXT("BB_SUBSTITUTION wrong player staged for agent %u"), A.agent);
					FPlatformMisc::RequestExitWithStatus(false, 1);
					return;
				}
				UE_LOG(LogBb, Display, TEXT("BB_SUBSTITUTION play=%u exit=%d t=%.2f player=%s number=%u bats=%u throws=%u x=%.2f y=%.2f"),
					NextPlay.Info.play_index, In.bExiting, ResetTime, UTF8_TO_TCHAR(Player->family), Player->number, Player->bats, Player->throws, A.pos[0], A.pos[1]);
			}
		}
#endif
		Dressed->Dress(Player, A.agent >> 8);
		Dressed->SetMirror(bMirror);
		Dressed->SetRole(!bFielder ? (St.Motion == 3 ? EBbRole::Hitter : EBbRole::Batter)
				: Position == 2 ? EBbRole::Catcher : Position == 3 ? EBbRole::FirstBaseman : EBbRole::Fielder);
		Dressed->SetBaseModel(bFielder && Position == 1 ? EBbBaseModel::Pitcher : EBbBaseModel::Lineup);
		Dressed->ClearBatHold();
	}
	else
	{
		const FVector Scale = F->GetActorScale3D();
		const float WantX = FMath::Abs(Scale.X) * (bMirror ? -1.f : 1.f);
		if (Scale.X != WantX)
		{
			F->SetActorScale3D(FVector(WantX, Scale.Y, Scale.Z));
		}
	}
	if (Dressed && MaskT >= MaskReleaseS)
	{
		// Advance by replay time, even after the arm has blended back to the run.
		if (MaskOut.IsZero())
		{
			// A seek can skip the whole hand motion.
			MaskOut = FVector(0, bLefty ? -1 : 1, 0);
			FVector Origin(-100, 0, 0);
			BbFrame AtRelease;
			if (SampleDrawn(Current, Current.Info.contact_s + MaskReleaseS, AtRelease))
			{
				for (uint32 I = 0; I < AtRelease.n_actors; ++I)
				{
					if (AtRelease.actors[I].agent == A.agent)
					{
						Origin = ToUE(AtRelease.actors[I].pos);
						break;
					}
				}
			}
			MaskRelease = Origin + FVector(0, 0, 170) + MaskOut * 55;
		}
		// Centimetres, with a small second arc after the first impact.
		const double Floor = 10.0;
		const double Fall = (110 + FMath::Sqrt(12100 + 1962 * FMath::Max(0.0, MaskRelease.Z - Floor))) / 981;
		const double T = FMath::Min(double(MaskT - MaskReleaseS), Fall + 0.2);
		const double Air = FMath::Min(T, Fall), Bounce = T - Air;
		FVector Center = MaskRelease + MaskOut * (320 * Air + 90 * Bounce);
		Center.Z += Air * (110 - 490.5 * Air) + 490.5 * Bounce * (0.2 - Bounce);
		const FQuat Spin(MaskOut ^ FVector::UpVector, 12 * Air + 4 * Bounce);
		Dressed->PlaceMask(&Center, Spin * FQuat::FindBetweenNormals(FVector(0, bLefty ? 1 : -1, 0), MaskOut));
	}
	if (bMirror)
	{
		++MirroredFrames;
	}
	// Where he is drawn. A motion's positions are measured from the sim's place for him
	// (Base); the figure itself may be drawn off it (St.Off): the delivery carries the
	// pitcher down the mound and leaves him there, the catcher sits back of his spot.
	const FQuat FacingQ(FRotator(0.f, St.Yaw - 90.f, 0.f));
	const FVector Scale = F->GetActorScale3D();
	const FTransform Base(FacingQ, Foot, Scale);
	auto OnGround = [&](const FVector2D& V) { return FVector2D(Base.TransformVector(FVector(V.X, V.Y, 0.0))); };
	// Start back up the mound as the delivery ends, in time to receive
	// the return even when the runner is still on his recorded track.
	const bool bWalkingBack = bReset || (Return.Release >= 0.f && A.agent == Return.Pitcher && PlayTime >= BbMotion::DeliveryEndS);
	if (St.Motion == 1 && Motion == 1 && !bReset)
	{
		St.Off = OnGround(BbMotion::DeliveryTravel(PlayTime));
	}
	else if (St.Motion == 2)
	{
		St.Off = OnGround(BbMotion::CrouchBack) * MotionShown;
	}
	else if (St.Motion == 4 && In.Steps && !In.Steps->Advance.IsNearlyZero())
	{
		// Carry the origin with the play. A crow hop starts at the
		// gather, crosses the replacement foot and runs out past the brace.
		const FThrowNote& Plan = *In.Steps;
		const double T = In.ThrowT;
		if (Plan.bHop)
		{
			// Work back from the visible release. Blend off the recorded
			// run at takeoff and return to its velocity after the throw.
			const double Progress = FMath::SmoothStep(-0.45, 0.24, T);
			const FVector Axis = FRotator(0, Plan.Yaw, 0).Vector();
			const FVector FromRoute = (Plan.ReleaseFoot - Foot) * (1 - FMath::SmoothStep(0., 0.24, T));
			const FVector Offset = Plan.RunOut + FromRoute - Axis * (FThrowNote::HopTravelCm * (1 - Progress));
			St.Off = FVector2D(Offset) * FMath::SmoothStep(-0.45, -0.285, T);
		}
		else
		{
			St.Off = FVector2D(Plan.RunOut) * FMath::SmoothStep(-0.26, 0.25, T);
		}
	}
	else
	{
		// Left off his spot by a motion: gathered in as he runs, stepped back between pitches.
		// (A pitcher with a play to make is where the sim has him.)
		// A slow first step must not pull a finishing fielder backwards.
		const float Gather = Position >= 3 && St.Motion == 4 && !In.bCatch
			? FMath::Min(GatherCmps, 0.35f * St.SpeedCm) : GatherCmps;
		const float Rate = St.SpeedCm > 40.f || (St.Motion == 4 && Motion == 4) ? Gather : bWalkingBack ? StepBackCmps : 0.f;
		St.Off = FMath::Vector2DInterpConstantTo(St.Off, FVector2D::ZeroVector, SimDt, Rate);
	}
	const bool bStepBack = bWalkingBack && St.SpeedCm <= 40.f && bFielder && !St.Off.IsNearlyZero(1.0);
	if (St.MotionW <= 0.f && St.Off.IsNearlyZero(0.01))
	{
		St.Motion = 0;
	}
	FVector At = Foot + FVector(St.Off.X, St.Off.Y, 0.0);
	if (In.Pickup)
	{
		// The throw's drive foot has its own world-space plant. Return
		// the hips to that route before the rear knee runs out of reach.
		const float Exit = In.Steps ? FMath::Clamp(In.CatchDt - In.ThrowT - 0.28f, 0.16f, 0.345f) : 0.345f;
		const double Set = FMath::SmoothStep(-0.45f, -0.025f, In.CatchDt) * (1.f - FMath::SmoothStep(0.065f, Exit, In.CatchDt));
		At += In.Pickup->StanceShift * Set;
	}
	const double GroundAtFoot = Park->GroundZ(A.pos[0], A.pos[1]);
	At.Z += 100.0 * (Park->GroundZ(At.Y / 100.0, At.X / 100.0) - GroundAtFoot);
	PlaceDiver(F, At, St.Yaw, Tilt, Lift);
	St.bHand = false;
	if (Dressed)
	{
		Dressed->SetBaseDelivery(0.f, 0.f);
	}
	if (Dressed && (!Coded || MotionShown <= 0.f || St.Motion == 0))
	{
		Dressed->SetGrip(0.f, 0.f);
	}
	if (Coded)
	{
		Coded->PoseWeight = 0.f;
		Coded->LowerWeight = 1.f;
		if (MotionShown > 0.f && St.Motion != 0)
		{
			const FTransform Own(FacingQ, At, Scale);
			// (The fielder's motion is laid out about the figure as it is drawn.)
			const double GroundAtOwn = Park->GroundZ(At.Y / 100.0, At.X / 100.0);
			auto GroundOwnFn = [&](double X, double Y)
			{
				const FVector Wd = Own.TransformPosition(FVector(X, Y, 0.0));
				return (Park->GroundZ(Wd.Y / 100.0, Wd.X / 100.0) - GroundAtOwn) * 100.0 / FMath::Abs(Scale.Z);
			};
			const FBbMotionGround GroundOwn{ GroundOwnFn };
			FVector Pocket(0, 0, 1);
			auto GroundFn = [&](double X, double Y)
			{
				const FVector Wd = Base.TransformPosition(FVector(X, Y, 0.0));
				return (Park->GroundZ(Wd.Y / 100.0, Wd.X / 100.0) - GroundAtFoot) * 100.0 / FMath::Abs(Scale.Z);
			};
			const FBbMotionGround Ground{ GroundFn };
			FBbReach Reach;
			FBbStick S;
			if (St.Motion == 1)
			{
				const bool bWindup = bReset ? St.MotionT == BbMotion::WindupStartS : PreRoll > -BbMotion::DeliveryStartS;
				const double RubberY = Base.InverseTransformPosition(ToUE(0.0, Sim->Park().rubber_m, 0.0)).Y;
				// The BASE 05 pitcher (-BbBasePitcher) has an arm circle of his own; every
				// other pitcher keeps the delivery he had before it.
				const bool bBaseArm = Dressed && Dressed->IsBasePitcher();
				S = BbMotion::Delivery(St.MotionT, Skel, Ground, bWindup, RubberY, bBaseArm);
				if (bBaseArm)
				{
					Dressed->SetBaseDelivery(St.MotionT, MotionShown);
				}
				// A low slot or a tall pitcher brings the release point inside
				// the arm circle. Move over the brace toward the glove side
				// gradually, sized from the unassisted shoulder at release.
				const double Block = FMath::SmoothStep(-0.16f, 0.f, St.MotionT) * (1 - FMath::SmoothStep(0.03f, 0.25f, St.MotionT));
				if (!bReset && Block > 0)
				{
					FVector GripAt[2], JointAt[2];
					Skel.Solve(BbMotion::Delivery(0.f, Skel, Ground, bWindup, RubberY, bBaseArm), FBbReach{}, Coded->PoseLocal, GripAt, JointAt);
					const FVector Arm = Base.InverseTransformPosition(PitchFrom) - Skel.Note.Shoulder[1];
					const double Span = Skel.ArmCm() * 0.95 + BbMotion::BallInHandCm;
					const double Across = FMath::Sqrt(FMath::Max(0., Span * Span - Arm.Y * Arm.Y - Arm.Z * Arm.Z));
					S.Pelvis.X += Block * FMath::Clamp(Across + Arm.X, 0., 11.);
				}
				// The hand to the sim's release point as the ball goes.
				Reach.At[1] = Own.InverseTransformPosition(PitchFrom);
				Reach.Weight[1] = bReset ? 0.f : BbMotion::DeliveryReach(St.MotionT);
				if (Reach.Weight[1] > 0.f)
				{
					Reach.At[1] += BbMotion::DeliverySweep(St.MotionT);
				}
				Reach.Past[1] = BbMotion::BallInHandCm;
			}
			else if (St.Motion == 4)
			{
				// A fielder (player-visuals §10): ready, the glove to the ball where the sim
				// has it caught, the ball brought in to his hand, the throw with the hand on
				// the visible release point as the ball goes.
				BbMotion::FFieldIn Fi;
				Fi.Ready = St.Ready;
				Fi.Carry = St.Carry;
				Fi.Lower = St.Lower;
				if (In.bCatch)
				{
					Fi.GloveAt = Own.InverseTransformPosition(In.CatchAt);
					Fi.Incoming = Own.InverseTransformVector(In.Incoming).GetSafeNormal();
					Fi.Glove = FMath::SmoothStep(-GloveOutS, -GloveThereS, In.CatchDt) * (1.f - FMath::SmoothStep(GloveStayS, GloveInS, In.CatchDt));
					if (In.Pickup)
					{
						// Lower the glove in front of the moving body. Reaching
						// for the fixed intercept too early yanks it out of stride.
						Fi.GloveAt = Own.InverseTransformVector(In.CatchAt - In.Pickup->Center);
						Fi.Glove = FMath::SmoothStep(-0.44f, -0.055f, In.CatchDt)
							* (1.f - FMath::SmoothStep(0.005f, 0.295f, In.CatchDt));
						Fi.bCharging = true;
					}
					if (In.bBag && St.SpeedCm < ((In.bFinishFirst || In.bPlantFirst) && In.CatchDt > 0.f ? SettleMaxCmps : BagStillCmps))
					{
						Fi.BagAt = Own.InverseTransformPosition(In.BagAt);
						Fi.Bag = 1.f;
						Fi.bFinalFirst = In.bFinishFirst || In.bPlantFirst;
						if (Fi.bFinalFirst)
						{
							// The throwing-side shoe settles on the bag's edge early; the free
							// foot steps out and is down a moment before the ball. Both let go
							// together if he has no step through (the pose handles that).
							if (bStagingLog && FMath::Abs(In.CatchDt) < 0.03f)
							{
								UE_LOG(LogBb, Display, TEXT("BB_PLANT play=%u t=%.3f yaw=%.0f glove=(%.0f,%.0f,%.0f) bag=(%.0f,%.0f) incoming=(%.2f,%.2f,%.2f) world_out_yaw=%.0f world_in_yaw=%.0f"),
									Current.Info.play_index, In.CatchDt, St.Yaw, Fi.GloveAt.X, Fi.GloveAt.Y, Fi.GloveAt.Z, Fi.BagAt.X, Fi.BagAt.Y,
									Fi.Incoming.X, Fi.Incoming.Y, Fi.Incoming.Z, (In.CatchAt - In.BagAt).Rotation().Yaw, In.Incoming.Rotation().Yaw);
							}
							const float Gone = 1.f - FMath::SmoothStep(0.30f, 0.55f, In.CatchDt);
							Fi.Plant = FMath::SmoothStep(-0.95f, -0.62f, In.CatchDt) * Gone;
							Fi.Stride = FMath::SmoothStep(-0.42f, -0.08f, In.CatchDt) * Gone;
						}
						if (In.bFinishFirst && In.bHolds)
						{
							Fi.StepT = In.CatchDt;
						}
					}
				}
				if (In.bThrow)
				{
					Fi.ThrowT = In.ThrowT;
					Fi.Quick = In.ThrowQuick;
					Fi.bSteps = In.Steps != nullptr;
					Fi.bFlip = In.Steps && In.Steps->bFlip;
					Fi.Throw = FMath::SmoothStep(BbMotion::ThrowStartS, BbMotion::ThrowStartS + 0.15f, In.ThrowT) * (1.f - FMath::SmoothStep(BbMotion::ThrowEndS - 0.2f, BbMotion::ThrowEndS, In.ThrowT));
					if (In.bCatch && In.CatchDt < 0.2f && In.ThrowT <= 0.f)
					{
						// A quick one: the throw waits for the ball to be in the glove.
						const float UntilRelease = In.CatchDt - In.ThrowT;
						if (UntilRelease > 0.f)
						{
							const float Gather = FMath::Min(0.2f, UntilRelease * 0.65f);
							Fi.Throw *= FMath::SmoothStep(Gather * 0.2f, Gather, In.CatchDt);
						}
					}
					// A full throw has its own stride. As he slows, plant on that leg
					// before the walk switches to idle and changes the hip height under him.
					if (!In.bStaged)
					{
						const float Slow = 1.f - FMath::SmoothStep(StandCmps, SettleMaxCmps, St.SpeedCm);
						// Load on the stride, then give the legs back to the walk at
						// the normal blend rate as soon as the ball leaves his hand.
						const float Load = FMath::SmoothStep(-0.32f, -0.14f, In.ThrowT);
						const float Plant = Slow * Load * (1.f - FMath::Clamp(In.ThrowT / LegBlendS, 0.f, 1.f));
						Fi.Lower = FMath::Max(Fi.Lower, Fi.Throw * (1.f - Fi.Quick) * Plant);
					}
					// Lift the ball out of the scoop before coiling for the
					// throw. A rushed underhand flip has less time to gather.
					if (In.Pickup && In.ThrowT < 0.f)
					{
						const float Window = FMath::Min(0.32f, 0.58f * (In.CatchDt - In.ThrowT));
						Fi.Throw *= FMath::SmoothStep(Window * 0.46f, Window, In.CatchDt);
					}
					if (In.bThrowFrom)
					{
						Reach.At[1] = Own.InverseTransformPosition(In.ThrowFrom);
						Reach.Weight[1] = BbMotion::ThrowReach(In.ThrowT) * Fi.Throw;
						Fi.ThrowSink = (float)FMath::Clamp(168.0 - Reach.At[1].Z, 0.0, 30.0) * (In.Steps ? 0.5f : 1.f);
						// Carry the hand through the release instead of braking at a
						// fixed point for the last several frames.
						if (Reach.Weight[1] > 0 && !Fi.bFlip)
						{
							const double Dt = FMath::Min(0.f, In.ThrowT);
							const double HandSpeed = FMath::Lerp(1350., 600., double(Fi.Quick));
							Reach.At[1].Y += HandSpeed * Dt;
							Reach.At[1].Z -= 0.16 * HandSpeed * Dt;
						}
						Reach.Past[1] = BbMotion::BallInHandCm;
					}
				}
				// His eyes: on the ball until he has it, then on where it is to go.
				Fi.Look = In.bHolds || (In.bThrow && !In.bCatch) || bReset ? FVector(0.0, 1500.0, 150.0) : Own.InverseTransformPosition(ToUE(Frame.ball));
				if (In.Pickup && In.CatchDt < 0.f)
				{
					Fi.Look = FMath::Lerp(Fi.Look, Fi.GloveAt, double(FMath::SmoothStep(-0.145f, -0.036f, In.CatchDt)));
				}
				else if (In.bCatch && In.bHolds && In.CatchDt >= 0.f)
				{
					// Keep the eyes on the pocket through the pickup. Look up
					// over the next step rather than snapping upright at touch.
					Fi.Look = FMath::Lerp(Fi.GloveAt, FVector(0, 175, 145), double(FMath::SmoothStep(0.04f, 0.245f, In.CatchDt)));
				}
				if (Coded->bClipPelvis)
				{
					Fi.ClipPelvis = Coded->ClipPelvis.GetLocation();
					Skel.PelvisFacing(Coded->ClipPelvis, Fi.ClipFwd, Fi.ClipUp);
				}
				else
				{
					Fi.Lower = 1.f;
				}
				// A low ball taken on the run: he gets down to it, legs and all.
				// One over his head he leaves his feet for.
				Fi.Lower = FMath::Max3(Fi.Lower, (Fi.bCharging ? 0.f : Fi.Glove) * (1.f - FMath::SmoothStep(45.f, 95.f, (float)Fi.GloveAt.Z)), Fi.Glove * FMath::SmoothStep(0.f, 8.f, (float)BbMotion::JumpForCm(Fi.GloveAt.Z)));
				float StepWeight = 0.f;
				if (In.Steps)
				{
					// Take both legs from the run for the drive and block. Give
					// them back as the free leg passes through, earlier at speed.
					const float T = In.ThrowT;
					const float End = FMath::Lerp(0.24f, 0.16f, In.Steps->Run);
					StepWeight = FMath::SmoothStep(-0.45f, -0.32f, T) * (1.f - FMath::SmoothStep(0.05f, End, T));
					Fi.Lower = FMath::Max(Fi.Lower, StepWeight);
				}
				double PickupWeight = 0.0;
				if (In.Pickup)
				{
					PickupWeight = FMath::SmoothStep(-0.225f, -0.07f, In.CatchDt)
						* (1.f - FMath::SmoothStep(0.065f, 0.245f, In.CatchDt));
					// On a fast exchange the push leg takes over without waiting
					// for a second full running stride.
					if (In.Steps)
					{
						PickupWeight *= 1.f - FMath::SmoothStep(-0.40f, -0.28f, In.ThrowT);
					}
					Fi.Lower = FMath::Max(Fi.Lower, float(PickupWeight));
				}
				Coded->LowerWeight = Fi.Lower;
				FVector Landing = FVector::ZeroVector;
				S = BbMotion::Field(Fi, Skel, GroundOwn, Reach, Pocket, Landing);
				if (St.bTurn && Fi.Lower > 0.f)
				{
					// The step of a turn (player-visuals §10): the foot on the far side of the turn
					// stays down on the field, forefoot fixed, heel turning on it; the other opens
					// toward the new line, lands round the body, and takes the weight; then the
					// first comes through to the new stance. Hips follow the opening foot, the
					// shoulders lead the hips.
					const double U = FMath::Clamp((TurnClock - St.TurnT0) / St.TurnDur, 0.f, 1.f);
					const double Y0 = St.TurnY0, Delta = St.TurnDelta, Rad = 17.0 * FMath::Abs(Scale.Z);
					auto Dir = [](double Yaw) { return FRotator(0, Yaw, 0).Vector(); };
					const double Open = FMath::SmoothStep(0.1, 0.62, U), Come = FMath::SmoothStep(0.55, 1.0, U);
					const double Lead = FMath::SmoothStep(0.2, 0.9, U);
					const double Fade = FMath::SmoothStep(0.0, 0.1, U) * (1.0 - FMath::SmoothStep(0.94, 1.0, U)) * Fi.Lower;
					const double FreeA0 = St.bTurnPivotLeft ? Y0 + 90.0 : Y0 - 90.0, PivotA0 = St.bTurnPivotLeft ? Y0 - 90.0 : Y0 + 90.0;
					const FVector O = St.TurnOrigin;
					const FVector FreeAt = O + Dir(FreeA0 + Delta * Open) * Rad;
					// The pivot foot's forefoot stays where it was; the ankle goes round it as the
					// toe turns with the hips (most of the way: the heel rolls out).
					const FVector Pivot0 = O + Dir(PivotA0) * Rad;
					const FVector Forefoot = Pivot0 + Dir(Y0) * 17.0;
					const double PivotToe = FMath::Lerp(Y0 + Delta * 0.7 * Lead, Y0 + Delta, Come);
					const FVector Down = Forefoot - Dir(Y0 + Delta * 0.7 * Lead) * 17.0;
					const FVector PivotEnd = O + Dir(PivotA0 + Delta) * Rad;
					const FVector PivotAt = FMath::Lerp(Down, PivotEnd, Come);
					const double FreeToe = Y0 + Delta * Open;
					struct FSpot { FVector At; double Toe; double Lift; };
					const FSpot World[2] = {
						{ St.bTurnPivotLeft ? PivotAt : FreeAt, St.bTurnPivotLeft ? PivotToe : FreeToe, St.bTurnPivotLeft ? 6.0 * 4.0 * Come * (1.0 - Come) : 16.0 * 4.0 * Open * (1.0 - Open) },
						{ St.bTurnPivotLeft ? FreeAt : PivotAt, St.bTurnPivotLeft ? FreeToe : PivotToe, St.bTurnPivotLeft ? 16.0 * 4.0 * Open * (1.0 - Open) : 6.0 * 4.0 * Come * (1.0 - Come) } };
					// Only the figure's mirror swaps left and right, even past 90 degrees.
					for (int32 W = 0; W < 2; ++W)
					{
						const int32 FigureSide = bMirror ? 1 - W : W;
						FVector V = Own.InverseTransformPosition(World[W].At);
						V.Z = GroundOwn.Height(V.X, V.Y) + Skel.AnkleCm() + World[W].Lift;
						S.Ankle[FigureSide] = FMath::Lerp(S.Ankle[FigureSide], V, Fade);
						FVector Toe = Own.InverseTransformVector(Dir(World[W].Toe));
						Toe.Z = 0.0;
						Toe = Toe.GetSafeNormal(1e-6, FVector(0, 1, 0));
						S.Toe[FigureSide] = FMath::Lerp(S.Toe[FigureSide], Toe, Fade).GetSafeNormal(1e-6, FVector(0, 1, 0));
						S.Knee[FigureSide] = FMath::Lerp(S.Knee[FigureSide], Toe, Fade);
					}
					// His weight goes over the foot that is down: the pivot while the other opens,
					// the landed foot while the pivot comes through.
					const FVector Weight = (PivotEnd.IsZero() ? O : O) + (Pivot0 - O) * (0.35 * FMath::SmoothStep(0.05, 0.3, U) * (1.0 - FMath::SmoothStep(0.45, 0.65, U)))
						+ (Dir(FreeA0 + Delta) * Rad) * (0.35 * FMath::SmoothStep(0.55, 0.75, U) * (1.0 - FMath::SmoothStep(0.85, 1.0, U)));
					const FVector Shift = Own.InverseTransformVector(Weight - O);
					S.Pelvis += FVector(Shift.X, Shift.Y, -3.0 * FMath::Sin(PI * U)) * Fade;
					FVector Chest = Own.InverseTransformVector(Dir(Y0 + Delta * FMath::SmoothStep(0.0, 0.6, U)));
					Chest = FVector(Chest.X, Chest.Y, S.ChestFwd.Z).GetSafeNormal(1e-6, S.ChestFwd);
					S.ChestFwd = FMath::Lerp(S.ChestFwd, Chest, Fade).GetSafeNormal(1e-6, S.ChestFwd);
				}
				if (In.Steps && In.ThrowT < 0.28f)
				{
					const FThrowNote& Plan = *In.Steps;
					const double T = In.ThrowT, Run = Plan.bHop ? 0. : Plan.Run, Short = Plan.Quick;
					// A lateral feed keeps the stride on the running line. Blend
					// the bearings by the shortest arc, including across +/-180.
					const float Path = (Plan.Plant - Plan.Drive).Rotation().Yaw;
					const float StepYaw = Plan.Yaw + FRotator::NormalizeAxis(Path - Plan.Yaw) * Run;
					const FTransform Target(FQuat(FRotator(0.f, StepYaw - 90.f, 0.f)), FVector::ZeroVector, Scale);
					// The recorded release is near the actor origin. Leave room
					// behind it for a full arm and a forward-moving shoulder.
					// Keep the offset constant on the field through both plants.
					const double FullDepth = FMath::Lerp(66., 75., FMath::SmoothStep(150., 174., Plan.From.Z - Plan.Plant.Z));
					const double DriveDepth = Plan.bFlip ? 0.0 : FMath::Lerp(FullDepth, 51., Short);
					const FVector Stance = Plan.Advance - FRotator(0, Plan.Yaw, 0).Vector() * (DriveDepth * FMath::Abs(Scale.Z));
					auto Anchor = [&](FVector Track, double Across, double Along)
					{
						FVector V = Own.InverseTransformPosition(Track + Target.TransformVector(FVector(Across, Along, 0)));
						V.Z = GroundOwn.Height(V.X, V.Y) + Skel.AnkleCm();
						return V;
					};
					// Left shoe leaves first. A distance throw replaces the left
					// foot with the right under the hips, then strides to the target.
					const double Compact = FMath::Max(Run, Short);
					const double Hop = Plan.bHop ? 1.0 : 0.0;
					const double Start = Plan.bHop ? -0.39 : -0.29;
					const double Land = -0.12 + 0.04 * Compact;
					const double Stride = FMath::SmoothStep(Start, Land, T);
					// At speed the first contact must be under the moving
					// hips. A shoe left at the start of the gather could be a
					// metre behind him before the free leg came through.
					const FVector Push = Anchor(FMath::Lerp(Plan.Gather, Plan.Drive, 0.52 * Run), 10, 4 * Hop);
					const FVector Brace = Anchor((Plan.bHop ? Plan.ReleaseFoot : Plan.Plant) + Stance, 10 * Compact, 42 - 32 * Compact);
					FVector Front = FMath::Lerp(Push, Brace, Stride);
					Front.Z += (22 + 5 * Hop - 7 * Compact) * 4 * Stride * (1 - Stride);
					const double Replace = FMath::SmoothStep(-0.44, -0.285, T);
					// A sprint can cover a metre between the two samples. Move
					// the push contact under the body before pinning it to the field.
					const double Extra = FMath::Clamp((Plan.Plant - Plan.Drive).Size2D() - 70., 0., 16.) * Run;
					const FVector DriveAt = Plan.bHop ? Plan.ReleaseFoot : Plan.Drive + (Plan.Plant - Plan.Drive).GetSafeNormal2D() * Extra;
					const FVector Back = Anchor(DriveAt + Stance, -3 - 8 * Compact, -50 + 42 * Compact + 12 * Run);
					const FVector Next = Anchor(Plan.Recover + Plan.RunOut, -14, 10 * Run);
					const double Pass = FMath::SmoothStep(-0.014 - 0.07 * Compact, 0.155 - 0.05 * Run, T);
					FVector Rear = FMath::Lerp(FMath::Lerp(Anchor(Plan.Gather, -15, -18), Back, Replace), Next, Pass);
					Rear.Z += (10 + 6 * Hop) * 4 * Replace * (1 - Replace) + 24 * 4 * Pass * (1 - Pass);
					// Keep the brace down until the rear foot has passed it.
					// Lift through the step back into the gait, including when
					// the first animation frame happens to be a flat foot.
					const double Enter = FMath::SmoothStep(-0.45, -0.32, T);
					const double StepOut = FMath::SmoothStep(0.155 - 0.05 * Run, 0.28 - 0.09 * Run, T);
					S.Ankle[0] = FMath::Lerp(S.Ankle[0], Front, Enter * (1 - StepOut));
					S.Ankle[0].Z += 8 * 4 * Enter * (1 - Enter) + 14 * 4 * StepOut * (1 - StepOut);
					const double RearWeight = T < 0.05 ? StepWeight : 1.0 - FMath::SmoothStep(0.05, 0.155 - 0.05 * Run, T);
					S.Ankle[1] = FMath::Lerp(S.Ankle[1], Rear, RearWeight);
					// Absorb the replacement step, extend off the instep and
					// firm the stride leg as the hips pass the rear foot.
					const double Air = FMath::Clamp((T + 0.39) / 0.105, 0.0, 1.0);
					const double Load = FMath::SmoothStep(-0.36, -0.23, T) * (1 - FMath::SmoothStep(-0.16, -0.01, T));
					S.Pelvis.Z += StepWeight * (Hop * 4 * Air * (1 - Air) * 5 - 4 * Compact - (11 + 3 * Compact) * Load);
					if (Plan.bHop)
					{
						// The origin already travels forward. Do not add the
						// stationary throw's backward weight shift to it.
						const double OverDrive = FMath::SmoothStep(-0.38, -0.145, T) * (1 - FMath::SmoothStep(-0.11, 0.005, T));
						S.Pelvis.Y = FMath::Lerp(S.Pelvis.Y, 11 * OverDrive, FMath::SmoothStep(-0.45, -0.39, T));
						// A lower arm slot reaches farther out in front. Bring the
						// hips over the shorter stance before the hand takes the ball
						// through release so the arm solve cannot jerk the pelvis.
						const double Carry = FMath::SmoothStep(-0.135, -0.015, T) * (1 - FMath::SmoothStep(0.02, 0.16, T));
						S.Pelvis.Y += (75. - FullDepth) * Carry + 2 * FMath::SmoothStep(0.16, 0.28, T);
					}
					else
					{
						S.Pelvis.Y *= 1 - 0.6 * Compact * StepWeight;
						S.Pelvis.Y -= (1 - Compact) * 6 * Load;
						const FVector PlantDelta = Stance - FVector(St.Off, 0.);
						S.Pelvis += Own.InverseTransformVector(PlantDelta) * (StepWeight * FMath::SmoothStep(-0.45, -0.20, T));
					}
					const FVector Route = Own.InverseTransformVector(Target.TransformVector(FVector(0, 1, 0))).GetSafeNormal2D();
					const double Turn = FMath::Clamp(FMath::Atan2(Route.X, Route.Y), -1.35, 1.35);
					const FVector Heading(FMath::Sin(Turn), FMath::Cos(Turn), 0);
					S.PelvisFwd = FMath::Lerp(S.PelvisFwd, Heading, Run * StepWeight * 0.72);
					for (int Side = 0; Side < 2; ++Side)
					{
						S.Knee[Side] = FMath::Lerp(S.Knee[Side], Heading, Run * StepWeight * 0.8);
						// (The front shoe keeps its line for as long as it is down: it turns
						// back to the run as it steps out, not while its cleats are in the dirt.)
						S.Toe[Side] = FMath::Lerp(S.Toe[Side], Heading, Run * (Side == 0 ? Enter * (1 - StepOut) : (double)StepWeight));
					}
					// Roll the rear cleat around its toe before it leaves the
					// dirt. The rotating ankle must travel with the heel.
					// On a running snap throw the hips cross the drive foot
					// earlier. Rise onto the toe before the knee locks.
					const double Snap = Run * Short;
					const double Roll = FMath::SmoothStep(-0.095 - 0.043 * Snap, -0.012 - 0.027 * Snap, T) * (1 - FMath::SmoothStep(0., 0.135, T));
					const double Angle = Roll * (0.93 - 0.32 * Compact);
					const double Sn = FMath::Sin(Angle), Cs = FMath::Cos(Angle);
					const FVector ToeDir = Own.InverseTransformVector(Target.TransformVector(FVector(-0.42 * (1 - Run), 1, 0))).GetSafeNormal2D();
					constexpr double ToeReach = 17.;
					const FVector Pivot = ToeDir * (ToeReach * (1 - Cs) + Skel.AnkleCm() * Sn)
						+ FVector::UpVector * (ToeReach * Sn - Skel.AnkleCm() * (1 - Cs));
					S.Ankle[1] += Pivot * (1 - Pass);
					// (The shoe has turned to its line by the time it comes down at -0.285: its
					// cleats do not swing round in the dirt after it.)
					const double Contact = FMath::SmoothStep(-0.40, -0.29, T) * (1 - FMath::SmoothStep(0.04, 0.145, T));
					S.Toe[1] = FMath::Lerp(S.Toe[1], ToeDir * Cs - FVector::UpVector * Sn, Contact);
				}
				if (PickupWeight > 0.0)
				{
					const FCatchNote& N = *In.Pickup;
					const int32 Down = N.SupportFoot, Free = 1 - Down;
					auto Sole = [&](const FVector& Spot)
					{
						FVector Local = Own.InverseTransformPosition(Spot);
						Local.Z = GroundOwn.Height(Local.X, Local.Y) + Skel.AnkleCm();
						return Local;
					};
					const double Pass = FMath::SmoothStep(-0.125f, 0.125f, In.CatchDt);
					FVector Swing = FMath::Lerp(Sole(N.PreviousStep), Sole(N.NextStep), Pass);
					Swing.Z += 15 * 4 * Pass * (1 - Pass);
					S.Ankle[Free] = FMath::Lerp(S.Ankle[Free], Swing, PickupWeight);
					S.Ankle[Down] = FMath::Lerp(S.Ankle[Down], Sole(N.Support), PickupWeight);
					S.Ankle[Down].Z += 7 * 4 * PickupWeight * (1 - PickupWeight);
					// Open the thighs but keep both knees ahead. An upward
					// pole can flip the trailing knee behind the bent hip.
					for (int Side = 0; Side < 2; ++Side)
					{
						const FVector Bend(Side == 0 ? 0.9 : -0.9, 1., 0.12);
						S.Knee[Side] = FMath::Lerp(S.Knee[Side], Bend, PickupWeight);
					}
					const FVector Line = Own.InverseTransformVector(N.NextStep - N.PreviousStep).GetSafeNormal2D();
					if (!Line.IsNearlyZero())
					{
						S.Toe[Down] = FMath::Lerp(S.Toe[Down], Line, PickupWeight);
						S.Knee[Down] = FMath::Lerp(S.Knee[Down], Line, PickupWeight * 0.32);
					}
				}
				if (MaskT >= 0.f && MaskT < FollowEnd)
				{
					// Bare hand to the chin, pull forward clear of the brim, flick out.
					const float W = FMath::SmoothStep(0.16f, Grip, MaskT) * (1.f - FMath::SmoothStep(MaskReleaseS + 0.04f, FollowEnd, MaskT));
					const float LiftMask = FMath::SmoothStep(Grip, 0.53f, MaskT);
					const float Flick = FMath::SmoothStep(0.50f, 0.75f, MaskT);
					const FVector Hand(13 - 53 * Flick, 15 + 20 * LiftMask - 24 * Flick, 12 + 8 * LiftMask + 8 * Flick);
					S.Wrist[1] = FMath::Lerp(S.Wrist[1], Hand, W);
					S.Elbow[1] = FMath::Lerp(S.Elbow[1], FVector(-1, 0.3, -1), W);
					S.Fingers[1] = FMath::Lerp(S.Fingers[1], FVector(0.3, 0.5, 1), W);
					Reach.Weight[1] *= 1.f - W;
				}
				if (Fi.StepT >= 0.5f && Fi.Lower >= 1.f)
				{
					const FVector Step = Own.TransformVector(Landing);
					St.BagStepM = FVector2D(Step.Y, Step.X) / 100.0;
				}
			}
			else if (St.Motion == 5)
			{
				// A dive: the glove to the ball if he gets one. (Going out, he is on his feet.)
				FVector GloveAt(0.0, 95.0, 20.0);
				float Glove = 0.f;
				if (In.bCatch)
				{
					GloveAt = Own.InverseTransformPosition(In.CatchAt);
					// (The glove stays on the ball while the rest of him comes down behind it.)
					Glove = FMath::SmoothStep(-GloveOutS, -GloveThereS, In.CatchDt) * (1.f - FMath::SmoothStep(0.2f, GloveInS + 0.02f, In.CatchDt));
				}
				const bool bDown = In.DiveSince >= 0.f;
				S = BbMotion::Dive(bDown ? In.DiveSince : 9.f, bDown ? In.DiveUpIn : 0.f, GloveAt, Glove, Own.InverseTransformPosition(ToUE(Frame.ball)), Skel, GroundOwn, Reach, Pocket);
			}
			else if (St.Motion == 8)
			{
				const FVector Bag = In.bBrake ? Own.InverseTransformPosition(In.StopAt) : FVector::ZeroVector;
				S = BbMotion::Brake(St.MotionT, Bag, In.ArrivalMps, Skel, GroundOwn);
			}
			else if (St.Motion == 6)
			{
				S = BbMotion::Slide(St.MotionT, Skel, GroundOwn);
			}
			else if (St.Motion == 7)
			{
				// (Blending out after he is up: standing on the bag, the pose's last key.)
				S = In.bDiveBack ? BbMotion::DiveBack(In.DiveBackSince, In.DiveBackEndIn, In.DiveBackUpIn, In.bDiveBackTouched, Skel, GroundOwn, Reach) : BbMotion::DiveBack(9.f, -9.f, 0.f, true, Skel, GroundOwn, Reach);
			}
			else if (St.Motion == 3)
			{
				// The batter. The bat is the sim's while the sim has it. Otherwise it is his
				// to carry, in his own frame:
				auto Put = [&](const FVector& K, const FVector& Axis, FVector& OutKnob, FVector& OutTip)
				{
					OutKnob = Base.TransformPosition(K);
					OutTip = OutKnob + Base.TransformVector(Axis).GetSafeNormal() * BatLenCm;
				};
				if (!bReset && Bn.bWalk && PlayTime >= Bn.DropT - LowerBatS)
				{
					const double U = FMath::SmoothStep(Bn.DropT - LowerBatS, Bn.DropT, PlayTime);
					BatKnob = FMath::Lerp(Bn.StanceKnob, Bn.DropKnob, U);
					const FVector Axis = FMath::Lerp(Bn.StanceTip - Bn.StanceKnob, Bn.DropTip - Bn.DropKnob, U);
					BatTip = BatKnob + Axis.GetSafeNormal() * BatLenCm;
				}
				else if (!bBatSim && !bReset && Bn.bSwing && PlayTime > Bn.EndT)
				{
					// Swing v3 (PLAN D23): the sim's continuous 3D bat track already carries the
					// bat all the way to this batter's own finish pose at Bn.EndT. Hold that
					// finish briefly (BatHoldS), then unwind cleanly back to the shoulder.
					const FVector K0 = Base.InverseTransformPosition(Bn.EndKnob);
					const FVector A0 = (Base.InverseTransformPosition(Bn.EndTip) - K0).GetSafeNormal();
					const FVector ARest = BbMotion::RestAxis.GetSafeNormal();
					const bool bFullSwing = Bn.PeakTurnDeg >= 65.f;
					const float TPost = PlayTime - Bn.EndT;
					FVector K = K0, Ax = A0;
					if (bFullSwing && TPost < BatHoldS)
					{
						// Hold the batter's own sim finish pose cleanly.
						K = K0;
						Ax = A0;
					}
					else if (bFullSwing)
					{
						// Unwind cleanly from this batter's finish pose back to the shoulder.
						const float U = FMath::SmoothStep(0.f, BatReturnS, TPost - BatHoldS);
						const FVector A1(0.0, 1.0, -0.1), A2(-0.75, 0.25, -0.6);
						const double V = (double)U * 3.0;
						Ax = V < 1.0 ? FMath::Lerp(A0, A1, V) : V < 2.0 ? FMath::Lerp(A1, A2, V - 1.0) : FMath::Lerp(A2, ARest, V - 2.0);
						K = FMath::Lerp(K0, BbMotion::RestKnob, (double)U);
						K.Z -= 8.0 * FMath::Sin(PI * (double)U);
					}
					else
					{
						const float U = FMath::SmoothStep(0.f, BatReturnS * 0.7f, TPost);
						K = FMath::Lerp(K0, BbMotion::RestKnob, (double)U);
						Ax = FMath::Lerp(A0, ARest, (double)U);
					}
					Put(K, Ax, BatKnob, BatTip);
				}
				else if (!bBatSim)
				{
					// at ease on his shoulder between pitches, up into the next pitch's
					// stance as the pitcher comes set.
					FVector WantKnob = Bn.StanceKnob, WantTip = Bn.StanceTip;
					if (bReset && ResetDuration - ResetTime >= SetLeadS)
					{
						Put(BbMotion::RestKnob, BbMotion::RestAxis, WantKnob, WantTip);
					}
					if (BatHolder != A.agent)
					{
						BatKnob = WantKnob;
						BatTip = WantTip;
					}
					else
					{
						BatKnob = FMath::VInterpTo(BatKnob, WantKnob, SimDt, 6.f);
						BatTip = FMath::VInterpTo(BatTip, WantTip, SimDt, 6.f);
						BatTip = BatKnob + (BatTip - BatKnob).GetSafeNormal() * BatLenCm;
					}
				}
				BatHolder = A.agent;
				bBatHeld = true;
				// Both hands close round the handle until the bat is dropped. (Carrying it up to
				// the plate, PlaceCarriedBat sets his hands.)
				if (Dressed && !(In.bToPlate && MotionShown < 1.f) && !(!bReset && Bn.DropT >= 0.f && PlayTime >= Bn.DropT))
				{
					Dressed->SetBatHold(BatKnob, BatTip, 1.f, 1.f);
				}
				BbMotion::FSwingIn Sw;
				Sw.Style = Bn.Style;
				Sw.Knob = Own.InverseTransformPosition(BatKnob);
				Sw.Tip = Own.InverseTransformPosition(BatTip);
				Sw.Look = Own.InverseTransformPosition(BatLook);
				Sw.Swing = BatSwingW;
				Sw.Load = BatLoad;
				Sw.Lift = BatLift;
				Sw.Stride = BatStride;
				Sw.Plant = BatPlant;
				Sw.EarlyOpen = BatEarlyOpen;
				Sw.Follow = BatFollow;
				Sw.Rock = BatRock;
				Sw.Rest = BatRest;
				// The body's clock: from when he begins to swing, at his own tempo. A checked
				// swing's clock runs slow and stops with the bat, and never gets past
				// CheckClockMost of a swing (the hips about two-thirds open).
				Sw.Tempo = Bn.TempoS;
				Sw.Clock = -1.f;
				if (!bReset && Bn.bSwing && PlayTime >= Bn.BeginT)
				{
					Sw.Clock = Bn.PeakTurnDeg >= 65.f ? PlayTime - Bn.BeginT
						: FMath::Min(CheckClockShare * (FMath::Min(PlayTime, Bn.EndT) - Bn.BeginT), CheckClockMost * Bn.TempoS);
				}
				S = BbMotion::Swing(Sw, Skel, Ground, Reach);
				if (bSwingStrip && !bReset && SwingStripKind >= 0 && PlayTime == SwingStripT)
				{
					// -BbSwingStrip: one line of the body's numbers per captured moment, so the
					// order of the swing (legs, hips, chest, hands) can be read as well as seen.
					if (SwingStripLoggedFrame != SwingStripFrame)
					{
						SwingStripLoggedFrame = SwingStripFrame;
						TArray<FTransform> Local;
						FVector Hold[2], Wrist[2];
						Skel.Solve(S, Reach, Local, Hold, Wrist);
						auto Yaw = [](const FVector& F) { return FMath::RadiansToDegrees(FMath::Atan2(F.Y, -F.X)); };
						if (bSwingLineup)
						{
							UE_LOG(LogBb, Display, TEXT("BB_LINEUP_POSE batter=%u frame=%d width=%.1f open=%.1f lift=%.1f"),
								Current.Info.batter, SwingStripFrame, S.Ankle[0].Y - S.Ankle[1].Y, S.Ankle[0].X,
								S.Ankle[0].Z - Skel.AnkleCm() - GroundOwn.Height(S.Ankle[0].X, S.Ankle[0].Y));
						}
						const FVector Hd = 0.5 * (Reach.At[0] + Reach.At[1]);
						UE_LOG(LogBb, Display, TEXT("BB_SWINGPOSE kind=%d t=%.3f hands_deg=%.1f hands=(%.0f,%.0f,%.0f) bat_az=%.0f bat_el=%.0f hip=%.1f chest=%.1f pelvis=(%.1f,%.1f,%.1f) shift=(%.1f,%.1f,%.1f) knee_front=%.0f knee_rear=%.0f elbow_lead=%.0f elbow_rear=%.0f leg_short=(%.1f,%.1f) lean=%.1f"),
							SwingStripKind, PlayTime, BbMotion::HandsDeg(Sw.Knob, Sw.Tip), Hd.X, Hd.Y, Hd.Z,
							Yaw(Sw.Tip - Sw.Knob), FMath::RadiansToDegrees(FMath::Asin((Sw.Tip - Sw.Knob).GetSafeNormal().Z)),
							Yaw(S.PelvisFwd), Yaw(S.ChestFwd), S.Pelvis.X, S.Pelvis.Y, S.Pelvis.Z,
							Skel.Note.Shift.X, Skel.Note.Shift.Y, Skel.Note.Shift.Z,
							Skel.Note.KneeDeg[0], Skel.Note.KneeDeg[1], Skel.Note.ElbowDeg[0], Skel.Note.ElbowDeg[1], Skel.Note.LegShort[0], Skel.Note.LegShort[1], Skel.Note.LeanDeg);
					}
				}
			}
			else
			{
				// The mitt: held for a target, then to the ball where the sim has it caught.
				FVector Mitt = ToUE(0.0, MittPlaneY, MittTargetZ);
				if (!bReset && PitchEndT >= 0.f)
				{
					const float U = FMath::Clamp((PlayTime - (PitchEndT - ReceiveEarlyS - ReceiveMoveS)) / ReceiveMoveS, 0.f, 1.f);
					Mitt = FMath::Lerp(Mitt, PitchEndAt, (double)(U * U * (3.f - 2.f * U)));
				}
				S = BbMotion::Crouch(Own.InverseTransformPosition(Mitt), Skel, Ground, Reach);
			}
			// From the motion's frame to the figure's own, wherever it is drawn.
			for (FVector* P : { &S.Pelvis, &S.Ankle[0], &S.Ankle[1] })
			{
				if (St.Motion < 4)
				{
					*P = Own.InverseTransformPosition(Base.TransformPosition(*P));
				}
			}
			FVector Hold[2], Wrist[2];
			// A short exchange has to finish before the release reach starts.
			// Half the throw window also keeps the clock continuous as it opens.
			float ToHand = 1.f;
			float Meet = 0.f;
			float Phase = 0.f;
			if (St.Motion == 4 && In.bCatch && In.bHolds && In.CatchDt >= 0.f)
			{
				const float Normal = In.Pickup ? 0.26f : -0.5f * BbMotion::ThrowStartS;
				const float Exchange = In.bThrow ? FMath::Clamp((In.CatchDt - In.ThrowT) * 0.5f, 0.01f, Normal) : Normal;
				Phase = In.CatchDt / Exchange;
				ToHand = FMath::SmoothStep(0.9f, 1.05f, Phase);
				Meet = FMath::SmoothStep(0.5f, 0.9f, Phase) * (1.f - FMath::SmoothStep(1.05f, 1.5f, Phase));
				// Keep the mitt close to the chest until the bare hand has the ball,
				// even when the stride and torso turn are already under way.
				const double Gather = FMath::SmoothStep(0.32f, 0.85f, Phase) * (1 - FMath::SmoothStep(1.1f, 1.5f, Phase));
				S.Wrist[0] = FMath::Lerp(S.Wrist[0], FVector(-12, 29, -28), Gather);
				// Keep the throwing hand to its own side until the glove
				// presents the pocket. Separate again as the ball comes out.
				S.Wrist[1] = FMath::Lerp(S.Wrist[1], FVector(4, 22, -13), FMath::SmoothStep(0., 0.37, double(Phase)) *
					(1 - FMath::SmoothStep(1.25, 1.65, double(Phase))));
				// After a running pickup the old interception point can already
				// be a metre behind him. Let it go as he brings the mitt in.
				Reach.Weight[0] *= 1.f - FMath::SmoothStep(0.13f, 0.83f, Phase);
			}
			// Close around the incoming ball first. Open the glove as the
			// throwing fingers take over, then unroll them through release.
			float Close = 0.f, Curl = 0.f;
			if (St.Motion == 1)
			{
				Curl = 1.f - FMath::SmoothStep(-0.008f, 0.045f, St.MotionT);
				Close = 0.65f * (1.f - FMath::SmoothStep(-0.56f, -0.43f, St.MotionT));
			}
			else if (St.Motion == 2)
			{
				Reach.Palm = FVector(0, 1, 0);
				if (!bReset && PitchEndT >= 0.f && Current.Info.contact_s < 0.f)
				{
					Close = FMath::SmoothStep(0.f, 0.065f, PlayTime - PitchEndT);
				}
			}
			else if (St.Motion == 4 || St.Motion == 5)
			{
				if (St.Motion == 4 && In.bHolds && !In.bThrow)
				{
					Reach.Palm = FVector(-1, -0.48, 0.24).GetSafeNormal();
				}
				if (In.bCatch && ((St.Motion == 5 && In.bHolds) || (In.CatchDt < GloveInS + 0.03f && Phase < 1.5f)))
				{
					// Keep the pocket open to the flight through impact. Turn
					// the whole hand (palm and fingers together) before entry.
					const FVector Normal = Own.InverseTransformVector(In.Incoming).GetSafeNormal(1e-6, FVector(0, 1, 0));
					const FQuat Receive = FRotationMatrix::MakeFromXZ(Normal, Pocket).ToQuat();
					const FQuat Present = FRotationMatrix::MakeFromXZ(FVector(-1, -0.48, 0.24), FVector::UpVector).ToQuat();
					const double Roll = FMath::SmoothStep(0.19f, 0.83f, Phase);
					const FQuat Hand = FQuat::Slerp(Receive, Present, Roll);
					Reach.Palm = Hand.GetAxisX();
					Pocket = S.Fingers[0] = Hand.GetAxisZ();
					if (In.Pickup && In.bHolds && Phase <= 1.f)
					{
						// Describe the lift at the pocket, not at the wrist.
						// The wrist circles the ball as the fingers turn up.
						const double PocketLift = FMath::SmoothStep(0., 1., double(Phase));
						const FVector Low = Own.InverseTransformVector(In.CatchAt - In.Pickup->Center);
						const FVector Cradle(9, 25, 112);
						const FVector AtPocket = FMath::Lerp(Low, Cradle, PocketLift) + FVector(0, 9, 0) * (4 * PocketLift * (1 - PocketLift));
						Reach.At[0] = AtPocket - Pocket * BbMotion::BallInMittCm;
						Reach.Weight[0] = 1.f - FMath::SmoothStep(0.60f, 1.f, Phase);
					}
					Close = FMath::SmoothStep(0.f, 0.055f, In.CatchDt) *
						(1.f - FMath::SmoothStep(0.49f, 0.86f, Phase));
				}
				if (St.Motion == 4 && (In.bHolds || (In.bThrow && In.ThrowT >= 0.f)))
				{
					const float Grasp = In.bCatch && In.bHolds ? FMath::SmoothStep(0.73f, 1.03f, Phase) : 1.f;
					Curl = Grasp * (In.bThrow ? 1.f - FMath::SmoothStep(-0.008f, 0.045f, In.ThrowT) : 1.f);
				}
				// "I've got first." The pickup starts the lift. Once the ball is in the
				// bare hand, carry the empty mitt up and turn its pocket to the pitcher.
				// Pose only the arm, on the play clock, so a seek needs no reset.
				if (!bReset && St.Motion == 4 && In.bHolds && !In.bThrow && !In.bBag
					&& A.agent == Current.FirstBaseCaller && Current.FirstBaseCallS >= 0.f)
				{
					const float Age = PlayTime - Current.FirstBaseCallS;
					const float Free = In.bCatch ? FMath::SmoothStep(1.05f, 1.75f, Phase) : 1.f;
					const double Up = Free * FMath::SmoothStep(0.f, 0.55f, Age) * (1.f - FMath::SmoothStep(0.80f, 1.08f, Age));
					if (bStagingLog && Age >= 0.f && Age <= 1.15f)
					{
						UE_LOG(LogBb, Display, TEXT("BB_FIRST_BASE_CALL play=%u agent=0x%03x marker=%.3f t=%.3f up=%.3f"),
							Current.Info.play_index, A.agent, Current.FirstBaseCallS, PlayTime, Up);
					}
					if (Up > 0.)
					{
						FVector Target = ToUE(0., Sim->Park().rubber_m, 0.);
						for (uint32 I = 0; I < Frame.n_actors; ++I)
						{
							if ((Frame.actors[I].agent & 0xff) == 0x81)
							{
								Target = ToUE(Frame.actors[I].pos);
								break;
							}
						}
						const FVector Toward = Own.InverseTransformPosition(Target).GetSafeNormal2D();
						S.Wrist[0] = FMath::Lerp(S.Wrist[0], FVector(22 * Toward.X, 24 + 10 * Toward.Y, 39), Up);
						S.Elbow[0] = FMath::Lerp(S.Elbow[0], FVector(1, 0.25, -0.6), Up);
						S.Fingers[0] = FMath::Lerp(S.Fingers[0], FVector::UpVector, Up);
						Reach.Palm = FMath::Lerp(Reach.Palm, Toward, Up);
					}
				}
			}
			if (Curl > 0.f)
			{
				S.Fingers[1] = FVector::ZeroVector;
			}
			if (Dressed)
			{
				Dressed->SetGrip(Close, Curl);
			}
			// A fielder's joints keep to a man's range and his arms stay out of his body.
			const bool bLimits = !bStiffBody && (St.Motion == 4 || St.Motion == 5);
			Reach.bBody = bLimits;
			Reach.Handoff = Reach.Weight[1] == 0.f && !Reach.Palm.IsNearlyZero() ? Meet : 0.f;
			Skel.Solve(S, Reach, Coded->PoseLocal, Hold, Wrist);
			St.HipLag = 0.f;
			if (bLimits && St.Motion == 4)
			{
				// His hips have mass. They follow where the pose has them, at the pose's own
				// speed, but are never pulled harder than about eight g: where the pose would
				// (the legs handed back to the run in a tenth of a second, a reach let go,
				// one pose's weight switched for another's) they keep the speed they had and
				// are brought round over the next few frames, never more than a hand's width
				// off. The glove and the throwing hand still go where the sim has the ball:
				// the arms take up the difference, and only if they cannot does the body move
				// for them. A planted leg is never stretched for it.
				const FVector Want = Skel.Note.PelvisAt;
				const float Clock = bReset ? ResetTime : PlayTime;
				const float Dt = Clock - St.HipT;
				if (Dt <= 0.f || Dt > 0.05f || St.bHipReset != bReset || MotionShown < 0.02f)
				{
					St.Hip = Want;
					St.HipVel = FVector::ZeroVector;
				}
				else
				{
					const FVector WantVel = (Want - St.HipWas) / Dt;
					const int32 Steps = FMath::Max(1, FMath::CeilToInt32(Dt / 0.004f));
					const double H = Dt / Steps, Rate = 30.0, Most = 8000.0, Far = 8.0;
					for (int32 K = 0; K < Steps; ++K)
					{
						const FVector Now = FMath::Lerp(St.HipWas, Want, double(K + 1) / Steps);
						const FVector Pull = ((Now - St.Hip) * (Rate * Rate) + (WantVel - St.HipVel) * (2.0 * Rate)).GetClampedToMaxSize(Most);
						St.HipVel += Pull * H;
						St.Hip += St.HipVel * H;
					}
					const FVector Gap = St.Hip - Want;
					if (Gap.SizeSquared() > Far * Far)
					{
						St.Hip = Want + Gap.GetClampedToMaxSize(Far);
						St.HipVel = WantVel;
					}
				}
				St.HipWas = Want;
				St.HipT = Clock;
				St.bHipReset = bReset;
				const FVector Off = St.Hip - Want;
				if (Off.SizeSquared() > 0.01)
				{
					// (As much of it as leaves both legs able to reach their shoes. What the
					// solver moves the body for a reach, it works out again from there.)
					const FVector Posed = S.Pelvis;
					const double Short = FMath::Max(Skel.Note.LegShort[0], Skel.Note.LegShort[1]);
					double Part = 1.0;
					for (int32 K = 0; K < 4; ++K)
					{
						Part = K < 3 ? Part : 0.0;
						S.Pelvis = Posed + Off * Part;
						Skel.Solve(S, Reach, Coded->PoseLocal, Hold, Wrist);
						if (K == 3 || FMath::Max(Skel.Note.LegShort[0], Skel.Note.LegShort[1]) <= Short + 0.3)
						{
							break;
						}
						Part *= 0.5;
					}
					St.HipLag = (float)(FMath::SmoothStep(0.5, 2.0, Off.Size()) * FMath::Min(1.0, Part * 4.0));
				}
			}
			if (bLimits)
			{
				// The ball rides where the glove's fingers came to point.
				Pocket = Skel.Note.Fingers[0];
			}
			if (Meet > 0.f && Reach.Weight[1] == 0.f && !Reach.Palm.IsNearlyZero())
			{
				// Follow the solved pocket without moving the receiving shoulder.
				Reach.At[1] = Wrist[0] + Pocket * BbMotion::BallInMittCm;
				Reach.Weight[1] = Meet;
				Reach.Past[1] = BbMotion::BallInHandCm;
				Reach.bTransfer = true;
				Skel.Solve(S, Reach, Coded->PoseLocal, Hold, Wrist);
				if (bLimits)
				{
					Pocket = Skel.Note.Fingers[0];
				}
				if (bStagingLog)
				{
					const FVector PocketAt = Wrist[0] + Pocket * BbMotion::BallInMittCm;
					UE_LOG(LogBb, Display, TEXT("BB_TRANSFER play=%u agent=0x%03x phase=%.3f gap_cm=%.2f pocket_y=%.2f outside=%.2f open=%.2f"),
						Current.Info.play_index, A.agent, Phase, FVector::Dist(PocketAt, Hold[1]), PocketAt.Y, (Wrist[1] - PocketAt) | Skel.Note.Palm, 1 - Close);
				}
			}
			if (Dressed && MaskT >= Grip && MaskT < MaskReleaseS)
			{
				const FVector Center = Own.TransformPosition(Wrist[1] + FVector(2, 3, 7));
				Dressed->PlaceMask(&Center, FacingQ);
				MaskRelease = Center;
				MaskOut = Own.TransformVector(FVector(-1, 0, 0)).GetSafeNormal();
			}
			if (In.bToPlate && St.Motion == 3 && MotionShown < 1.f)
			{
				// Keep the full pose as the IK target. Only the rendered bat follows
				// the wrist, sliding down the handle as the second hand joins it.
				BatCarrier = Slot;
				CarryLift = MotionShown;
				CarryGripOffset = Own.TransformVector(Reach.At[1] - Wrist[1]);
			}
			if (bStagingLog && St.Motion == 4 && In.bBag && In.bFinishFirst && In.CatchDt >= 0.f && In.CatchDt <= 0.6f)
			{
				UE_LOG(LogBb, Display, TEXT("BB_BAGSTEP play=%u agent=0x%03x t=%.3f lead_short_cm=%.1f rear_short_cm=%.1f rear_z_cm=%.1f step_m=%.2f"),
					Current.Info.play_index, A.agent, In.CatchDt, Skel.Note.LegShort[0], Skel.Note.LegShort[1],
					S.Ankle[1].Z - Skel.AnkleCm(), St.BagStepM.Size());
			}
			if (bStagingLog && !bReset && (Close > 0.f || Curl > 0.f))
			{
				UE_LOG(LogBb, Display, TEXT("BB_GRIP play=%u agent=0x%03x t=%.3f close=%.3f curl=%.3f transfer=%.3f"),
					Current.Info.play_index, A.agent, PlayTime, Close, Curl, ToHand);
			}
			if (bStagingLog && !bReset && MotionShown > 0.5f && (St.Motion == 1 || St.Motion == 4))
			{
				// The body check: parts passing through one another and joints past their range.
				const FBbSkeleton::FBodyNote Body = Skel.BodyCheck();
				if (Body.Overlap > 1.5 || Body.Past > 0)
				{
					UE_LOG(LogBb, Display, TEXT("BB_BODY play=%u agent=0x%03x t=%.3f motion=%d catch_dt=%.3f throw_t=%.3f overlap_cm=%.1f parts=%s/%s past=%d worst=%s by=%.0f lower=%.2f"),
						Current.Info.play_index, A.agent, PlayTime, St.Motion, In.bCatch ? In.CatchDt : -9.f, In.bThrow ? In.ThrowT : -9.f,
						Body.Overlap, FBbSkeleton::PartName(Body.PartA), FBbSkeleton::PartName(Body.PartB), Body.Past,
						Body.Past > 0 ? *Body.PastWhat : TEXT("none"), Body.PastDeg, Coded->LowerWeight);
				}
			}
			if (bStagingLog && !bReset && St.Motion == 4 && (In.bCatch || In.bThrow))
			{
				// How the heavy parts move on the field: a body does not change its speed at once.
				const FVector Now[5] = { Own.TransformPosition(Skel.Note.PelvisAt), Own.TransformPosition(0.5 * (Skel.Note.Shoulder[0] + Skel.Note.Shoulder[1])),
					Own.TransformPosition(Wrist[0]), Own.TransformPosition(Wrist[1]), Own.GetLocation() };
				const float Dt = PlayTime - St.WasT;
				if (Dt > 0.004f && Dt < 0.05f)
				{
					FVector Vel[5];
					double Mps[5], Mps2[5];
					for (int32 K = 0; K < 5; ++K)
					{
						Vel[K] = (Now[K] - St.Was[K]) / Dt;
						Mps[K] = Vel[K].Size() / 100.0;
						Mps2[K] = St.WasFrames > 0 ? (Vel[K] - St.WasVel[K]).Size() / Dt / 100.0 : 0.0;
						St.WasVel[K] = Vel[K];
					}
					++St.WasFrames;
					// (The wrists and elbows from their shoulders, in the chest's own frame.)
					const FVector ArmL = Skel.Note.ChestTurn.UnrotateVector(Skel.Note.Wrist[0] - Skel.Note.Shoulder[0]), ArmR = Skel.Note.ChestTurn.UnrotateVector(Skel.Note.Wrist[1] - Skel.Note.Shoulder[1]);
					const FVector BendL = Skel.Note.ChestTurn.UnrotateVector(Skel.Note.Elbow[0] - Skel.Note.Shoulder[0]), BendR = Skel.Note.ChestTurn.UnrotateVector(Skel.Note.Elbow[1] - Skel.Note.Shoulder[1]);
					UE_LOG(LogBb, Display, TEXT("BB_MOVE play=%u agent=0x%03x t=%.3f catch_dt=%.3f throw_t=%.3f hips_mps=%.2f hips_mps2=%.0f chest_mps=%.2f chest_mps2=%.0f glove_mps=%.2f glove_mps2=%.0f hand_mps=%.2f hand_mps2=%.0f hip_z=%.1f lower=%.2f spot_mps2=%.0f shift_cm=%.1f pose=(%.1f,%.1f,%.1f) pushed=%.1f/%.1f swung=%.0f eased=%.0f clip_z=%.1f lag=%.2f arm_l=(%.0f,%.0f,%.0f) arm_r=(%.0f,%.0f,%.0f) elbow_l=(%.0f,%.0f,%.0f) elbow_r=(%.0f,%.0f,%.0f) heel=(%.0f,%.0f)"),
						Current.Info.play_index, A.agent, PlayTime, In.bCatch ? In.CatchDt : -9.f, In.bThrow ? In.ThrowT : -9.f,
						Mps[0], Mps2[0], Mps[1], Mps2[1], Mps[2], Mps2[2], Mps[3], Mps2[3], Skel.Note.PelvisAt.Z, Coded->LowerWeight,
						Mps2[4], Skel.Note.Shift.Size(), S.Pelvis.X, S.Pelvis.Y, S.Pelvis.Z, Skel.Note.Pushed[0], Skel.Note.Pushed[1],
						Skel.Note.ElbowSwung[0], Skel.Note.WristEased[0],
						Coded->bClipPelvis ? Coded->ClipPelvis.GetLocation().Z : -1.0, St.HipLag,
						ArmL.X, ArmL.Y, ArmL.Z, ArmR.X, ArmR.Y, ArmR.Z, BendL.X, BendL.Y, BendL.Z, BendR.X, BendR.Y, BendR.Z, Skel.Note.HeelUp[0], Skel.Note.HeelUp[1]);
				}
				else
				{
					St.WasFrames = 0;
				}
				for (int32 K = 0; K < 5; ++K)
				{
					St.Was[K] = Now[K];
				}
				St.WasT = PlayTime;
			}
			if ((bStagingLog || bPitchStripActive) && !bReset && (St.Motion == 1 || (St.Motion == 4 && In.bThrow)))
			{
				const FVector Arm = Hold[1] - Skel.Note.Shoulder[1];
				UE_LOG(LogBb, Display, TEXT("BB_POWER play=%u agent=0x%03x pitch=%d t=%.3f left=%d lean=%.2f arm=%.2f forward=%.2f bend=%.1f rear=%.1f thigh=%.2f"),
					Current.Info.play_index, A.agent, St.Motion == 1, St.Motion == 1 ? St.MotionT : In.ThrowT, bLefty,
					Skel.Note.GloveLean, Arm.Size(), Arm.Y, Skel.Note.ElbowDeg[1], Skel.Note.KneeDeg[1],
					FMath::PointDistToSegment(Hold[1], Skel.Note.Hip[1], Skel.Note.Knee[1]));
			}
			if (bStagingLog && St.Motion == 1 && !bReset)
			{
				// Measure from the rubber even after the figure origin starts
				// tracking the pitcher's hips down the slope.
				auto AtRubber = [&](FVector Joint) { return Base.InverseTransformPosition(Own.TransformPosition(Joint)); };
				const FVector Lead = AtRubber(Skel.Note.Ankle[0]);
				const FVector Edge = ToUE(0.0, Sim->Park().rubber_m, 0.0);
				const double Gap = Edge.X - Own.TransformPosition(Skel.Note.Ankle[1]).X;
				UE_LOG(LogBb, Display, TEXT("BB_MOUND play=%u t=%.3f rear=%.2f rubber=%.2f lead=%.2f lift=%.2f hip=%.2f wrist=%.2f short_cm=%.2f"),
					Current.Info.play_index, St.MotionT, Gap, Base.InverseTransformPosition(Edge).Y, Lead.Y,
					Lead.Z - Skel.AnkleCm() - Ground.Height(Lead.X, Lead.Y), AtRubber(S.Pelvis).Y, AtRubber(Wrist[1]).Z, Skel.Note.LegShort[1]);
			}
			if (bStagingLog && (In.bSlide || In.bBrake))
			{
				const FVector Shoe = Own.TransformPosition(Skel.Note.Ankle[1]);
				UE_LOG(LogBb, Display, TEXT("BB_ARRIVE play=%u agent=0x%03x t=%.3f slide=%d x=%.2f y=%.2f foot_x=%.2f foot_y=%.2f short_cm=%.2f hip_z=%.2f"),
					Current.Info.play_index, A.agent, St.MotionT, In.bSlide, A.pos[0], A.pos[1], Shoe.X, Shoe.Y, Skel.Note.LegShort[1], S.Pelvis.Z);
			}
			if (bStagingLog && St.Motion == 4 && In.Pickup && FMath::Abs(In.CatchDt) <= 0.16f)
			{
				const int32 Down = In.Pickup->SupportFoot;
				// (The planted shoe at the cleats under the ball of the foot: they stay where
				// they are while the heel comes up. The free foot at its ankle.)
				const FVector Shoe = Own.TransformPosition(Skel.Note.Stud[Down]);
				UE_LOG(LogBb, Display, TEXT("BB_PICKUP play=%u agent=0x%03x t=%.3f down=%d x=%.2f y=%.2f z=%.2f swing=%.2f short_cm=%.2f knee=%.2f hips=%.2f lead=%.2f trail=%.2f heel_deg=%.0f"),
					Current.Info.play_index, A.agent, In.CatchDt, Down, Shoe.X, Shoe.Y,
					Skel.Note.Stud[Down].Z, Skel.Note.Ankle[1 - Down].Z - Skel.AnkleCm(), Skel.Note.LegShort[Down],
					FMath::Min(Skel.Note.Knee[0].Z, Skel.Note.Knee[1].Z), S.Pelvis.Z + Skel.Note.Shift.Z,
					Skel.Note.Knee[Down].Y - S.Pelvis.Y - Skel.Note.Shift.Y, Skel.Note.Knee[1 - Down].Y - S.Pelvis.Y - Skel.Note.Shift.Y, Skel.Note.HeelUp[Down]);
			}
			if (bStagingLog && St.Motion == 4 && In.bThrow && !bReset)
			{
				if (In.Steps)
				{
					const FVector Front = Own.TransformPosition(Skel.Note.Ankle[0]);
					const FVector Rear = Own.TransformPosition(Skel.Note.Ankle[1]);
					const FVector Axis = FRotator(0, In.Steps->Yaw, 0).Vector();
					const FVector Hips = Own.TransformPosition(S.Pelvis + Skel.Note.Shift);
					UE_LOG(LogBb, Display, TEXT("BB_DRIVE play=%u agent=0x%03x t=%.3f hop=%d hips=%.2f front=%.2f rear=%.2f hip_z=%.2f rear_bend=%.2f"),
						Current.Info.play_index, A.agent, In.ThrowT, In.Steps->bHop, (Hips - In.Steps->Gather) | Axis,
						(Front - In.Steps->Gather) | Axis, (Rear - In.Steps->Gather) | Axis, Hips.Z, Skel.Note.KneeDeg[1]);
					// (x, y, z and rx, ry, rz: the front and rear ankles, z above where a flat
					// foot has it. cx.. and rcx..: the cleats under the ball of each foot, which
					// stay where they are in a stance while the heel comes up.)
					const FVector FrontStud = Own.TransformPosition(Skel.Note.Stud[0]), RearStud = Own.TransformPosition(Skel.Note.Stud[1]);
					UE_LOG(LogBb, Display, TEXT("BB_CLEATS play=%u agent=0x%03x t=%.3f hop=%d flip=%d run=%.2f x=%.2f y=%.2f z=%.2f rx=%.2f ry=%.2f rz=%.2f cx=%.2f cy=%.2f cz=%.2f rcx=%.2f rcy=%.2f rcz=%.2f heel_deg=%.0f rheel_deg=%.0f"),
						Current.Info.play_index, A.agent, In.ThrowT, In.Steps->bHop, In.Steps->bFlip, In.Steps->Run,
						Front.X, Front.Y, Skel.Note.Ankle[0].Z - Skel.AnkleCm(), Rear.X, Rear.Y, Skel.Note.Ankle[1].Z - Skel.AnkleCm(),
						FrontStud.X, FrontStud.Y, Skel.Note.Stud[0].Z, RearStud.X, RearStud.Y, Skel.Note.Stud[1].Z, Skel.Note.HeelUp[0], Skel.Note.HeelUp[1]);
				}
				UE_LOG(LogBb, Display, TEXT("BB_FIELDTHROW play=%u agent=0x%03x t=%.3f quick=%.2f lead_cm=%.1f front_knee_deg=%.1f front_short_cm=%.1f shown=%.2f legs=%.2f speed_cmps=%.1f"),
					Current.Info.play_index, A.agent, In.ThrowT, In.ThrowQuick, Skel.Note.ShoulderLead,
					Skel.Note.KneeDeg[0], Skel.Note.LegShort[0], MotionShown, Coded->LowerWeight, St.SpeedCm);
			}
			if (St.Motion == 4)
			{
				// The ball he has: in the glove's pocket as he takes it, then in his hand.
				const FVector InGlove = Wrist[0] + Pocket * BbMotion::BallInMittCm;
				if (bStagingLog && In.bCatch && !bReset && In.CatchDt >= -0.21f && In.CatchDt < 0.32f)
				{
					const FVector Intercept = In.Pickup && In.Pickup->bRoll ? In.Pickup->RollAt(In.Pickup->T) : In.CatchAt;
					const FVector Face = Own.TransformVector(Skel.Note.Palm).GetSafeNormal();
					UE_LOG(LogBb, Display, TEXT("BB_RECEPTION play=%u agent=0x%03x t=%.3f facing=%.3f fingers=%.3f close=%.3f x=%.2f y=%.2f z=%.2f hips=%.1f chest=%.1f yaw=%.1f line_cm=%.2f"),
						Current.Info.play_index, A.agent, In.CatchDt, Face | In.Incoming, Own.TransformVector(Pocket).GetSafeNormal() | In.Incoming,
						Close, InGlove.X, InGlove.Y, InGlove.Z, S.PelvisFwd.Rotation().Yaw, S.ChestFwd.Rotation().Yaw, St.Yaw, FVector::Dist(Own.TransformPosition(InGlove), Intercept));
				}
				if (In.bHolds && MotionShown >= 0.5f)
				{
					St.bHand = true;
					St.Hand = Own.TransformPosition(FMath::Lerp(InGlove, Hold[1], (double)ToHand));
				}
				// -BbStagingLog: the glove's pocket from the ball as he takes it, and his hand
				// from the sim's release point as he lets it go (the play is held on each).
				if (bStagingLog && In.bCatch && In.CatchDt == 0.f)
				{
					UE_LOG(LogBb, Display, TEXT("BB_CATCH play=%u agent=0x%03x staged=%d left=%d ball=(%.2f, %.2f, %.2f) m from feet, glove_off=%.1f cm lower=%.2f shown=%.2f"), Current.Info.play_index, A.agent, bReset ? 1 : 0, bLefty ? 1 : 0,
						(In.CatchAt.Y - At.Y) / 100.0, (In.CatchAt.X - At.X) / 100.0, (In.CatchAt.Z - At.Z) / 100.0, (Own.TransformPosition(InGlove) - In.CatchAt).Size(), Coded->LowerWeight, MotionShown);
				}
				if (bStagingLog && In.bThrow && In.ThrowT >= 0.f && In.bThrowFrom && !LetGoLogged.Contains(Current.Info.play_index << 12 | A.agent))
				{
					// The first sampled frame at or after the release (not float equality).
					LetGoLogged.Add(Current.Info.play_index << 12 | A.agent);
					UE_LOG(LogBb, Display, TEXT("BB_LETGO play=%u agent=0x%03x after_release_s=%.3f staged=%d left=%d hand_off=%.1f cm lower=%.2f shown=%.2f point=(%.0f, %.0f, %.0f) cm his frame, weight=%.2f yaw_off=%.0f deg"), Current.Info.play_index, A.agent, In.ThrowT, bReset ? 1 : 0, bLefty ? 1 : 0,
						(Own.TransformPosition(Hold[1]) - In.ThrowFrom).Size(), Coded->LowerWeight, MotionShown, Reach.At[1].X, Reach.At[1].Y, Reach.At[1].Z, Reach.Weight[1], FRotator::NormalizeAxis(St.Yaw - In.ThrowYaw));
				}
			}
			if (St.Motion == 5)
			{
				// The ball he dove for and got stays in his glove until he is up.
				const FVector InGlove = Wrist[0] + Pocket * BbMotion::BallInMittCm;
				if (In.bHolds && MotionShown >= 0.5f)
				{
					St.bHand = true;
					St.Hand = Own.TransformPosition(InGlove);
				}
				if (bStagingLog && In.bCatch && In.CatchDt == 0.f)
				{
					UE_LOG(LogBb, Display, TEXT("BB_CATCH play=%u agent=0x%03x dive=1 since=%.2f left=%d ball=(%.2f, %.2f, %.2f) m from him, glove_off=%.1f cm shown=%.2f"), Current.Info.play_index, A.agent, In.DiveSince, bLefty ? 1 : 0,
						Reach.At[0].X / 100.0, Reach.At[0].Y / 100.0, Reach.At[0].Z / 100.0, (Own.TransformPosition(InGlove) - In.CatchAt).Size(), MotionShown);
				}
			}
			// -BbStagingLog: how far the hand is from the sim's release point as the ball goes
			// (the play is held on that moment), and the mitt from the ball once it is caught.
			if (bPitchStrip && bPitchStripActive && St.Motion == 1 && !bReset)
			{
				static int32 LoggedPitchFrame = -1;
				if (LoggedPitchFrame != PitchStripFrame)
				{
					LoggedPitchFrame = PitchStripFrame;
					// Compare solved points in the rubber frame as the figure moves.
					auto FromRubber = [&](const FVector& P)
					{
						const FVector V = Base.InverseTransformPosition(Own.TransformPosition(P));
						return FString::Printf(TEXT("(%.2f,%.2f,%.2f)"), V.X, V.Y, V.Z);
					};
					auto YawDeg = [](const FVector& F) { return FMath::RadiansToDegrees(FMath::Atan2(F.Y, -F.X)); };
					const FVector Release = Own.InverseTransformPosition(PitchFrom);
					const double HipDeg = YawDeg(S.PelvisFwd);
					const double ChestDeg = YawDeg(S.ChestFwd);
					UE_LOG(LogBb, Display, TEXT("BB_PITCHPOSE t=%.3f left=%d hip=%.1f chest=%.1f sep=%.1f pelvis=(%.1f,%.1f,%.1f) shift=(%.1f,%.1f,%.1f) knee_lead=%.0f knee_rear=%.0f elbow_glove=%.0f elbow_throw=%.0f leg_short=(%.1f,%.1f) reach_w=%.2f hand_off=%.1f shown=%.2f rel=(%.1f,%.1f,%.1f) ankle_z=(%.1f,%.1f) lead_hip=%s lead_knee=%s throw_elbow=%s hold=%s"),
						PlayTime, bLefty ? 1 : 0, HipDeg, ChestDeg, FMath::FindDeltaAngleDegrees(ChestDeg, HipDeg),
						S.Pelvis.X, S.Pelvis.Y, S.Pelvis.Z,
						Skel.Note.Shift.X, Skel.Note.Shift.Y, Skel.Note.Shift.Z,
						Skel.Note.KneeDeg[0], Skel.Note.KneeDeg[1], Skel.Note.ElbowDeg[0], Skel.Note.ElbowDeg[1],
						Skel.Note.LegShort[0], Skel.Note.LegShort[1], Reach.Weight[1],
						(Own.TransformPosition(Hold[1]) - PitchFrom).Size(), MotionShown,
						Release.X, Release.Y, Release.Z,
						S.Ankle[0].Z, S.Ankle[1].Z, *FromRubber(Skel.Note.Hip[0]), *FromRubber(Skel.Note.Knee[0]),
						*FromRubber(Skel.Note.Elbow[1]), *FromRubber(Hold[1]));
				}
			}
			if (bStagingLog && St.Motion == 1 && !bReset && PlayTime == 0.f)
			{
				UE_LOG(LogBb, Display, TEXT("BB_RELEASE play=%u agent=0x%03x left=%d height=%.3f hand_off=%.1f cm shown=%.2f"), Current.Info.play_index, A.agent, bLefty ? 1 : 0,
					FMath::Abs(Scale.Z), (Own.TransformPosition(Hold[1]) - PitchFrom).Size(), MotionShown);
			}
			if (bStagingLog && St.Motion == 2 && !bReset && PitchEndT >= 0.f && Current.Info.contact_s < 0.f && PlayTime >= PitchEndT + 0.05f && PlayTime - SimDt < PitchEndT + 0.05f)
			{
				UE_LOG(LogBb, Display, TEXT("BB_RECEIVE play=%u agent=0x%03x left=%d ball=(%.2f, %.2f) wrist_off=%.1f cm shown=%.2f"), Current.Info.play_index, A.agent, bLefty ? 1 : 0,
					PitchEndAt.Y / 100.0, PitchEndAt.Z / 100.0, (Wrist[0] - Reach.At[0]).Size() * FMath::Abs(Scale.Z), MotionShown);
			}
			// And each hand from the handle as the bat meets the ball (0: on it).
			if (bStagingLog && St.Motion == 3 && !bReset && Current.Info.contact_s >= 0.f && PlayTime == Current.Info.contact_s)
			{
				UE_LOG(LogBb, Display, TEXT("BB_SWING play=%u agent=0x%03x left=%d height=%.3f low_off=%.1f high_off=%.1f cm launch=%.3f s turn=%.0f deg shown=%.2f"), Current.Info.play_index, A.agent, Bn.bLeftBox ? 1 : 0,
					FMath::Abs(Scale.Z), ((Wrist[0] - Reach.At[0]).Size() - Reach.Past[0]) * FMath::Abs(Scale.Z), ((Wrist[1] - Reach.At[1]).Size() - Reach.Past[1]) * FMath::Abs(Scale.Z),
					Bn.LaunchT, BbMotion::HandsDeg(Own.InverseTransformPosition(BatKnob), Own.InverseTransformPosition(BatTip)) - Bn.LaunchDeg, MotionShown);
			}
			Coded->PoseWeight = MotionShown;
			if (St.Motion == 1 && !bReset && PlayTime < 0.f && MotionShown >= 0.99f)
			{
				St.bHand = true;
				St.Hand = Own.TransformPosition(Hold[1]);
				if (Dressed)
				{
					Dressed->NoteBaseBall(St.Hand, Ball);
				}
			}
		}
	}

	if (Manual)
	{
		if (St.Manual != Manual)
		{
			St.Manual = Manual;
			St.Gait = -1;
			PlayClip(C, const_cast<UAnimSequence*>(Manual), false);
		}
		C->SetPlayRate(0.f);
		C->SetPosition(FMath::Clamp(ClipTime, 0.f, Manual->GetPlayLength() - 0.02f), false);
	}
	else
	{
		St.Manual = nullptr;
	}
	// The gait: from the plan between pitches (a step for even the shortest move, idle once
	// there), from measured speed during a play.
	int32 Gait = 0;
	if (In.bStaged)
	{
		if (!In.bMoving)
		{
			Gait = 0;
		}
		else if (bShuffle)
		{
			// Which way the path runs from where he faces (Unreal yaw turns clockwise seen
			// from above: positive is to his right).
			const float Rel = FRotator::NormalizeAxis(PathYaw - St.Yaw);
			Gait = FMath::Abs(Rel) < 45.f ? 1 : (FMath::Abs(Rel) > 135.f ? 3 : (Rel > 0.f ? 5 : 4));
		}
		else
		{
			Gait = In.PlannedMps < 2.5f ? 1 : 2;
		}
	}
	else if (bTurnWithSteps && SimDt <= 1e-5f && St.Gait >= 0)
	{
		Gait = St.Gait;
	}
	else if ((bShuffle || (bTurnWithSteps && bShuffleClips)) && St.SpeedCm >= 40.f && Move.SizeSquared2D() > 1e-4)
	{
		// Keep stepping back or sideways until his shoulders come round to his run.
		const float Rel = FRotator::NormalizeAxis(Move.Rotation().Yaw - St.Yaw);
		const int32 Forward = bTurnWithSteps && St.SpeedCm >= 250.f ? 2 : 1;
		Gait = FMath::Abs(Rel) < 45.f ? Forward : (FMath::Abs(Rel) > 135.f ? 3 : (Rel > 0.f ? 5 : 4));
	}
	else
	{
		Gait = St.SpeedCm < 40.f ? 0 : (St.SpeedCm < 250.f ? 1 : 2);
	}
	if (bStagingLog && !bReset && bFielder && Position >= 3 && Position <= 9 && Current.Info.contact_s >= 0.f
		&& PlayTime >= Current.Info.contact_s && PlayTime <= Current.Info.contact_s + 1.5f)
	{
		UE_LOG(LogBb, Display, TEXT("BB_FIRSTSTEP play=%u pos=%d t=%.4f step_cm=%.3f turn_deg=%.3f speed_cmps=%.1f gait=%d pending=%d settle=%d"),
			Current.Info.play_index, Position, PlayTime - Current.Info.contact_s, Move.Size2D(),
			FRotator::NormalizeAxis(St.Yaw - PreviousYaw), St.SpeedCm, Gait, In.bPending ? 1 : 0, bSettle ? 1 : 0);
	}
	// A pitcher going back up to the rubber backs up the mound, watching the plate.
	if (bStepBack && Gait == 0 && AnimWalkBack)
	{
		Gait = 3;
	}
	if (!Manual && Gait != St.Gait)
	{
		UAnimSequence* Clips[6] = { AnimIdle, AnimWalk, AnimJog, AnimWalkBack, AnimWalkLeft, AnimWalkRight };
		St.Gait = Gait;
		PlayClip(C, Clips[Gait], true);
	}
	// Match the distance covered by a cycle to the scaled leg length.
	// Walk and shuffle clips travel 3 m per second at native speed.
	if (!Manual)
	{
		const float Floor = Gait == 2 ? 0.45f : 0.20f;
		const float ClipSpeed = (Gait == 2 ? JogClipMps * 100.f : 300.f) * FMath::Max(0.5f, float(FMath::Abs(Scale.Z)));
		const float Rate = Gait == 0 ? 1.f : FMath::Clamp((bStepBack ? StepBackCmps : St.SpeedCm) / ClipSpeed, Floor, 1.9f);
		C->SetPlayRate(SimDt <= 1e-5f ? 0.f : Rate * (SimDt / FMath::Max(DeltaSeconds, 1e-5f)));
	}

	if (Coded)
	{
		// The authored slides, dives, deliveries and fielding plants
		// supply their own ground contacts. Only correct the gait clips.
		Coded->Stride.SolvedPelvis = St.Motion == 4 && In.bCatch
			? FMath::SmoothStep(-0.32f, -0.12f, In.CatchDt) * (1 - FMath::SmoothStep(0.245f, 0.35f, In.CatchDt)) : 0.f;
		// (Hips being carried to where the clip has them are the pose's until they arrive.)
		Coded->Stride.SolvedPelvis = FMath::Max(Coded->Stride.SolvedPelvis, St.Motion == 4 ? St.HipLag : 0.f);
		Coded->Stride.Agent = A.agent;
		Coded->Stride.World = C->GetComponentTransform();
		Coded->Stride.Time = bReset ? ResetTime : PlayTime;
		Coded->Stride.Gait = !Manual && (St.Motion == 0 || St.Motion == 4) ? Gait : 0;
		Coded->Stride.bLog = bFootLog && !bReset;
	}
	// The bare mannequin (-BbMannequin): home white, away blue; fielders a shade apart from
	// batters and runners.
	const bool bHome = (A.agent >> 8) != 0;
	const int32 Team = (bHome ? 2 : 0) + (bFielder ? 1 : 0);
	if (!Dressed && Team != St.Team)
	{
		St.Team = Team;
		const FLinearColor Col = bHome ? (bFielder ? FLinearColor(0.8f, 0.8f, 0.85f) : FLinearColor(0.95f, 0.95f, 0.95f)) : (bFielder ? FLinearColor(0.08f, 0.12f, 0.4f) : FLinearColor(0.15f, 0.2f, 0.6f));
		for (int32 M = 0; M < C->GetNumMaterials(); ++M)
		{
			// The mannequin's own material, with its painted panels tinted to the uniform.
			UMaterialInstanceDynamic* Mat = Cast<UMaterialInstanceDynamic>(C->GetMaterial(M));
			if (!Mat)
			{
				Mat = C->CreateDynamicMaterialInstance(M);
			}
			if (Mat)
			{
				Mat->SetVectorParameterValue(TEXT("Paint Tint"), Col);
			}
		}
	}
}

void ABbDirector::SetPitchCamera()
{
	ShownCam = 0;
	Camera->SetActorLocation(ToUE(-9, 136, 16));
	CamLook = ToUE(0, 6, 1.0);
	Camera->GetCameraComponent()->SetFieldOfView(PitchCamFov);
}

void ABbDirector::UpdateCamera(const BbFrame& Frame, float DeltaSeconds)
{
	UCameraComponent* C = Camera->GetCameraComponent();
	const FVector BallUE = ToUE(Frame.ball);
	// Once the ball has left the field and is dead the camera stops following it: the wide
	// view from behind home on the whole field (A10). Behind home (mode 1) a home run does
	// the same.
	const bool bGone = bBallDead || bHomeRunCut;
	const bool bOnBall = bBallInPlay && !bGone;
	// Track possession even in other views so a cut back during the throw
	// still frames the lead runner. Only a release clears a live holder.
	const auto IsOutfielder = [](int32 Agent) { return Agent >= 0 && (Agent & 0x80) != 0 && (Agent & 0x7F) >= 7 && (Agent & 0x7F) <= 9; };
	const bool bRelease = bOnBall && Frame.holder < 0 && IsOutfielder(CamLastHolder);
	CamLastHolder = bOnBall ? Frame.holder : -1;
	if (!bOnBall || IsOutfielder(CamLastHolder))
	{
		bCamThrowIn = false;
	}
	const BbActor* Lead = (bRelease || bCamThrowIn)
		? BbBaseMap::LeadRunner(Frame, Sim->Park(), Current.Info, Before.outs, PlayTime) : nullptr;
	bCamThrowIn = Lead != nullptr;
	if (bFixedCam)
	{
		Camera->SetActorLocationAndRotation(FixedCamAt, (FixedCamLook - FixedCamAt).Rotation());
		C->SetFieldOfView(58.f);
		ShownCam = 2;
		return;
	}
	// Mode 0 cuts like a broadcast: the pitch from beyond center field through a long lens,
	// then the play from behind home, above the plate umpire. Mode 1 stays behind
	// home; mode 2 looks straight down on the whole field; mode 3 faces the batter from
	// across the plate; mode 4 looks down from overhead the batter.
	if (CameraMode == 2)
	{
		Camera->SetActorLocation(ToUE(0, 55, 230));
		Camera->SetActorRotation(FRotator(-90.f, 0.f, 0.f));
		C->SetFieldOfView(50.f);
		ShownCam = 2;
		return;
	}
	if (CameraMode == 3 || CameraMode == 4)
	{
		const FBatNote& Bn = bReset && NextBatNote.bBat ? NextBatNote : BatNote;
		const double Side = Bn.bBat ? (Bn.bLeftBox ? 1.0 : -1.0) : -1.0;
		const FVector2D Spot = Bn.bBat ? Bn.Spot : FVector2D(-0.9, 0.2);
		const FVector Eye = CameraMode == 3
			? ToUE(-Side * 3.55, 0.35, 1.12)
			: ToUE(Spot.X - Side * 0.55, Spot.Y - 0.35, 4.4);
		const FVector Look = CameraMode == 3
			? ToUE(Spot.X * 0.65, Spot.Y + 0.12, 0.94)
			: ToUE(Spot.X * 0.55, Spot.Y + 0.15, 0.90);
		Camera->SetActorLocationAndRotation(Eye, (Look - Eye).Rotation());
		C->SetFieldOfView(CameraMode == 3 ? 44.f : 42.f);
		ShownCam = CameraMode + 1;
		return;
	}
	// A home run, once the ball is over the wall (A16): from beyond center field looking in at
	// the diamond, for the trot, until the next pitch.
	if (bHomeRunCut && CameraMode == 0)
	{
		if (ShownCam != 3)
		{
			ShownCam = 3;
			Camera->SetActorLocation(ToUE(0, 125, 22));
			CamLook = ToUE(0, 21, 0);
			C->SetFieldOfView(HrViewFov);
		}
		Camera->SetActorRotation((CamLook - Camera->GetActorLocation()).Rotation());
		return;
	}
	const bool bFollow = bBallInPlay || CameraMode == 1;
	const int32 Want = bFollow ? 1 : 0;
	if (!bFollow)
	{
		if (Want != ShownCam)
		{
			SetPitchCamera();
		}
		Camera->SetActorRotation((CamLook - Camera->GetActorLocation()).Rotation());
		return;
	}
	// From behind home (the header's HomeCam* notes): wide on the infield, turning a little
	// toward the ball; on a ball in the outfield, the ball and the closest fielders in the
	// picture and the lens drawn in on them slowly as they come together. It uses only where
	// the ball, the fielders and the runners are now and the outs already called, never where
	// the play will go.
	const FVector Near = ToUE(HomeCamAtM[0], HomeCamAtM[1], HomeCamAtM[2]);
	const FVector Far = ToUE(HomeCamFarAtM[0], HomeCamFarAtM[1], HomeCamFarAtM[2]);
	const FVector WideLook = ToUE(HomeCamLookM[0], HomeCamLookM[1], HomeCamLookM[2]);
	const FVector2D BallM(Frame.ball[0], Frame.ball[1]);
	const float BackWant = bOnBall ? 1.f - FMath::SmoothStep(HomeCamBackFullM, HomeCamBackFromM, Frame.ball[1]) : 0.f;
	const bool bCut = Want != ShownCam || (bGone && !bDeadCut);
	const float Out = Lead ? 1.f : (bOnBall ? FMath::SmoothStep(HomeCamOutFromM, HomeCamOutFullM, (float)BallM.Size()) : 0.f);
	if (bCut)
	{
		// A cut, not a pan: from the long lens in center field, or back from the seats.
		ShownCam = Want;
		bDeadCut = bGone;
		CamBack = BackWant;
	}
	CamBack = FMath::FInterpTo(CamBack, BackWant, DeltaSeconds, 2.5f);
	const FVector Eye = FMath::Lerp(Near, Far, CamBack);
	Camera->SetActorLocation(Eye);
	// What it looks at: in the infield part of the way to the ball, lifted toward a ball in
	// the air, but never so far up the field that the plate leaves the bottom of the wide
	// picture; in the outfield centered on the ball and its pursuers, with the
	// lens no tighter than holds them, so a fly ball is in the picture all the way down
	// and the lens closes on the man as the ball comes to him.
	FVector Target = WideLook;
	float WantFov = HomeCamWideFov;
	if (bOnBall)
	{
		Target = FMath::Lerp(WideLook, ToUE(BallM.X, BallM.Y, FMath::Min(Frame.ball[2], 15.f) * 0.5f), HomeCamInfieldFollow);
		// The plate (the sim frame's origin) stays HomeCamPlatePadDeg above the bottom edge
		// of the wide picture, which is 9/16 as tall as it is wide.
		const FRotator ToTarget = (Target - Eye).Rotation();
		const float PlateDown = FMath::RadiansToDegrees(FMath::Atan2((float)Eye.Z, (float)FVector2D(Eye.X, Eye.Y).Size()));
		const float HalfUp = FMath::RadiansToDegrees(FMath::Atan(FMath::Tan(FMath::DegreesToRadians(HomeCamWideFov * 0.5f)) * 9.f / 16.f));
		const float MaxPitch = -(PlateDown - HalfUp + HomeCamPlatePadDeg);
		if (ToTarget.Pitch > MaxPitch)
		{
			Target = Eye + FRotator(MaxPitch, ToTarget.Yaw, 0.f).Vector() * (Target - Eye).Size();
		}
		if (Out > 0.f)
		{
			// The lens that shows HomeCamOutViewM across at the ball (a ball on the grass is
			// framed at a player's chest height).
			const FVector ToBall = ToUE(BallM.X, BallM.Y, FMath::Max(Frame.ball[2], 1.f)) - Eye;
			float Tight = FMath::RadiansToDegrees(2.f * FMath::Atan2(HomeCamOutViewM * 50.f, (float)ToBall.Size()));
			const FRotator Rb = ToBall.Rotation();
			const FBbOutfieldView View(Frame, Lead, [&](const BbActor& A)
			{
				const FRotator Rf = (ToUE(A.pos[0], A.pos[1], 1.0) - Eye).Rotation();
				return FVector2D(FMath::FindDeltaAngleDegrees(Rb.Yaw, Rf.Yaw), FMath::FindDeltaAngleDegrees(Rb.Pitch, Rf.Pitch));
			});
			const float Span = FMath::Max(View.Right - View.Left, (View.Top - View.Bottom) * 16.f / 9.f);
			Tight = FMath::Max(Tight, Span * HomeCamKeepShare + 2.f * HomeCamKeepPadDeg);
			const FRotator Center(Rb.Pitch + (View.Top + View.Bottom) * 0.5f, Rb.Yaw + (View.Left + View.Right) * 0.5f, 0.f);
			const FVector OutLook = Eye + Center.Vector() * ToBall.Size();
			Tight = FMath::Clamp(Tight, HomeCamTightFov, HomeCamWideFov);
			// Between the two lenses by ratio, so the zoom is even to the eye.
			WantFov = HomeCamWideFov * FMath::Pow(Tight / HomeCamWideFov, Out);
			Target = Eye + 1000.0 * FMath::Lerp((Target - Eye).GetSafeNormal(), (OutLook - Eye).GetSafeNormal(), Out);
		}
	}
	if (bCut)
	{
		CamLook = Target;
		CamPanVel = FVector::ZeroVector;
		CamZoomVel = 0.f;
		C->SetFieldOfView(WantFov);
	}
	else
	{
		// Damp the sight line. A change of subject preserves the current pan velocity.
		const FVector Aim = (Target - Eye).GetSafeNormal();
		const FVector PanOff = (CamLook - Eye).GetSafeNormal() - Aim;
		const FVector PanCarry = (CamPanVel + HomeCamPanRate * PanOff) * DeltaSeconds;
		const float PanDecay = FMath::Exp(-HomeCamPanRate * DeltaSeconds);
		CamPanVel = (CamPanVel - HomeCamPanRate * PanCarry) * PanDecay;
		CamLook = Eye + (Aim + (PanOff + PanCarry) * PanDecay) * 1000.0;
		// The lens eases off and eases in (a critically damped spring on the ratio of the
		// two lenses, stepped exactly), so a throw leaving the outfielder's hand does not
		// snap the picture open.
		const float Rate = WantFov < C->FieldOfView ? HomeCamZoomInRate : bCamThrowIn ? HomeCamThrowOutRate : HomeCamZoomOutRate;
		const float Off = FMath::Loge(C->FieldOfView / WantFov);
		const float Decay = FMath::Exp(-Rate * DeltaSeconds);
		const float Carry = (CamZoomVel + Rate * Off) * DeltaSeconds;
		CamZoomVel = (CamZoomVel - Rate * Carry) * Decay;
		C->SetFieldOfView(FMath::Clamp(WantFov * FMath::Exp((Off + Carry) * Decay), HomeCamTightFov, HomeCamWideFov));
	}
	Camera->SetActorRotation((CamLook - Eye).Rotation());
	if (bStagingLog && bOnBall && (PlayTime < CamLogT || PlayTime >= CamLogT + 0.25f))
	{
		CamLogT = PlayTime;
		UE_LOG(LogBb, Display, TEXT("BB_CAM play=%u t=%.2f ball=(%.1f, %.1f, %.1f) from_home=%.1f out=%.2f fov=%.1f want=%.1f back=%.2f throw_in=%d pitch=%.1f"),
			Current.Info.play_index, PlayTime, Frame.ball[0], Frame.ball[1], Frame.ball[2], BallM.Size(), Out, C->FieldOfView, WantFov, CamBack, bCamThrowIn ? 1 : 0, (CamLook - Eye).Rotation().Pitch);
	}
}

// The ball and its trail follow the same path into a glove and out of a throw.
FVector ABbDirector::FreeBallAt(const BbFrame& Frame, float Time) const
{
	FVector BallAt = ToUE(Frame.ball);
	// The last step into a glove, on the ball's own line (FCatchNote::Prev).
	for (const FCatchNote& N : Catches)
	{
		if (N.bRoll && Time >= N.RollTime && Time < N.T)
		{
			BallAt = N.RollAt(Time);
		}
		else if (Time > N.T - SimTickS && Time < N.T)
		{
			BallAt = FMath::Lerp(N.Prev, N.At, (double)((Time - (N.T - SimTickS)) / SimTickS));
		}
	}
	for (const FThrowNote& N : Throws)
	{
		if (Time >= N.ReleaseAt && Time < N.RejoinAt)
		{
			// Preserve both endpoint velocities. The actual simulation,
			// receiver, and time of arrival are unchanged.
			BallAt += N.Advance * (1 - FMath::SmoothStep(N.ReleaseAt, N.RejoinAt, Time));
		}
	}
	return BallAt;
}

void ABbDirector::UpdateBallTrail(const FVector& BallAt, float FlightStart)
{
	if (!BallTrail)
	{
		return;
	}
	const float Clock = bReset ? ResetTime : PlayTime;
	if (CameraMode == 0 || FlightStart < 0.f || Clock <= FlightStart)
	{
		BallTrail->ClearAllMeshSections();
		return;
	}
	// Sample the flight itself. Even one fast-forward frame can span several trails.
	constexpr int32 Steps = 5;
	const float Tail = FMath::Max(FlightStart, Clock - BallTrailS);
	TArray<TPair<float, FVector>, TInlineAllocator<Steps + 1>> TrailPoints;
	for (int32 I = 0; I < Steps; ++I)
	{
		const float Time = FMath::Lerp(Tail, Clock, float(I) / Steps);
		BbFrame Sample;
		if (bReset)
		{
			const FVector P = LobAt(ResetHand, ResetBallTo, ResetFlight, (Time - ResetThrowAt) / ResetFlight);
			TrailPoints.Emplace(Time, ToUE(P.X, P.Y, P.Z));
		}
		else if (Return.Release >= 0.f && Time >= Return.Release)
		{
			const FVector P = Return.BallAt(Time);
			TrailPoints.Emplace(Time, ToUE(P.X, P.Y, P.Z));
		}
		else if (SampleDrawn(Current, Time, Sample) && Sample.holder < 0)
		{
			TrailPoints.Emplace(Time, FreeBallAt(Sample, Time));
		}
		else
		{
			// Never join two flights across possession.
			TrailPoints.Reset();
		}
	}
	TrailPoints.Emplace(Clock, BallAt);
	// A held or failed sample can leave a single point: nothing to draw.
	if (TrailPoints.Num() < 2)
	{
		BallTrail->ClearAllMeshSections();
		return;
	}
	// A ribbon turned to the camera, tapering and fading from the ball back along the path.
	const FVector Eye = Camera ? Camera->GetActorLocation() : FVector::ZeroVector;
	TArray<FVector> Verts;
	TArray<int32> Tris;
	TArray<FVector> Normals;
	TArray<FVector2D> Uv;
	TArray<FLinearColor> Colors;
	TArray<FProcMeshTangent> Tangents;
	const int32 N = TrailPoints.Num();
	for (int32 I = 0; I < N; ++I)
	{
		const FVector& P = TrailPoints[I].Value;
		const FVector Along = (TrailPoints[FMath::Min(I + 1, N - 1)].Value - TrailPoints[FMath::Max(I - 1, 0)].Value).GetSafeNormal();
		const FVector ToEye = (Eye - P).GetSafeNormal();
		FVector Side = FVector::CrossProduct(Along, ToEye).GetSafeNormal();
		if (Side.IsNearlyZero())
		{
			Side = FVector::UpVector;
		}
		// 0 at the oldest point, 1 at the ball.
		const float Age = FMath::Clamp((Clock - TrailPoints[I].Key) / BallTrailS, 0.f, 1.f);
		const float Head = 1.f - Age;
		const float Width = FMath::Max(100.f * BallTrailWidthM, BallTrailViewShare * FVector::Dist(Eye, P));
		const FVector Half = Side * (0.5f * Width * Head);
		Verts.Add(P + Half);
		Verts.Add(P - Half);
		Normals.Add(ToEye);
		Normals.Add(ToEye);
		Uv.Add(FVector2D(0, Age));
		Uv.Add(FVector2D(1, Age));
		const float Alpha = BallTrailAlpha * Head * Head;
		Colors.Add(FLinearColor(1.f, 1.f, 1.f, Alpha));
		Colors.Add(FLinearColor(1.f, 1.f, 1.f, Alpha));
		Tangents.Add(FProcMeshTangent(Along, false));
		Tangents.Add(FProcMeshTangent(Along, false));
		if (I > 0)
		{
			const int32 A = 2 * (I - 1);
			Tris.Append({ A, A + 1, A + 2, A + 1, A + 3, A + 2 });
		}
	}
	BallTrail->CreateMeshSection_LinearColor(0, Verts, Tris, Normals, Uv, Colors, Tangents, false);
}

void ABbDirector::PlaceBallShadow(const BbFrame& Frame, bool bShown)
{
	// While held, the timeline ball sits over the fielder's old spot.
	// Show the marker only in flight, directly under the drawn ball.
	bShown = bShown && Frame.holder < 0;
	const FVector Drawn = Ball->GetActorLocation();
	const double FieldX = Drawn.Y / 100., FieldY = Drawn.X / 100.;
	// Just above the drawn ground (which rises at the mound), below anything else.
	// A home run ball past the fence: on what stands there (not on the batter's eye, a wall).
	const bool bBeyond = bHomeRun && !bReset && PlayTime >= Current.Info.dead_s;
	const float GroundM = (float)(bBeyond ? Park->BeyondFenceZ(FieldX, FieldY) : Park->GroundZ(FieldX, FieldY));
	bShown = bShown && GroundM < 8.f;
	const FVector At = ToUE(FieldX, FieldY, GroundM + 0.012);
	const FVector Look = At - Camera->GetActorLocation();
	const float DistM = Look.Size() / 100.f;
	// Width of the view at the shadow's distance, m: a far shadow is drawn larger so it keeps
	// about a fixed share of the screen (a long lens shows less, so it needs less). Slant
	// distance stands in for the camera-space depth, which is close enough near the aim.
	const float HalfFov = FMath::DegreesToRadians(Camera->GetCameraComponent()->FieldOfView * 0.5f);
	const float ViewM = 2.f * DistM * FMath::Tan(HalfFov);
	// Height reads from the size (owner, 2026-11-15): nothing under a ball on the ground or
	// rolling, a small shadow that closes up as the ball comes down to the grass, and a
	// larger one the higher the ball is.
	const float H = FMath::Max(0.f, float(Drawn.Z / 100.) - GroundM);
	const float Near = FMath::Clamp((H - BallShadowNoneM) / (BallShadowFullM - BallShadowNoneM), 0.f, 1.f);
	const float High = FMath::Clamp((H - BallShadowFullM) / (BallShadowHighM - BallShadowFullM), 0.f, 1.f);
	const float Climb = Near * FMath::Lerp(BallShadowLowScale, BallShadowHighScale, High);
	bShown = bShown && Climb > 0.f;
	const float Across = FMath::Max(BallShadowM, ViewM * BallShadowViewShare) * Climb;
	// Seen from above at angle E, a disc shows sin E of its width in height. Lengthen it along
	// the line of sight by 1/sqrt(sin E), at most BallShadowMaxStretch.
	const float SinE = DistM > 0.f ? FMath::Clamp((float)(-Look.Z / Look.Size()), 0.f, 1.f) : 1.f;
	const float Along = Across * FMath::Min(BallShadowMaxStretch, 1.f / FMath::Sqrt(FMath::Max(SinE, 1e-4f)));
	// The cylinder's local X lies along the line of sight on the ground.
	const float Yaw = FMath::RadiansToDegrees(FMath::Atan2(Look.Y, Look.X));
	BallShadow->SetActorLocationAndRotation(At, FRotator(0.f, Yaw, 0.f));
	BallShadow->SetActorScale3D(FVector(Along, Across, BallShadow->GetActorScale3D().Z));
	BallShadow->SetActorHiddenInGame(!bShown);
	// -BbStagingLog: the shadow's size on screen ten times a second while the ball is drawn,
	// so a check can see that a pitch and a throw have one (BB_SHADOW).
	if (bStagingLog && (bShown || Frame.ball[2] - GroundM > BallShadowNoneM) && Wall >= ShadowLogAt + 0.1)
	{
		ShadowLogAt = Wall;
		const FIntPoint Size = GEngine && GEngine->GameViewport && GEngine->GameViewport->Viewport ? GEngine->GameViewport->Viewport->GetSizeXY() : FIntPoint(0, 0);
		const float PxPerM = ViewM > 0.f ? Size.X / ViewM : 0.f;
		UE_LOG(LogBb, Display, TEXT("BB_SHADOW play=%u t=%.2f reset=%d shown=%d height=%.2f wide_px=%.1f tall_px=%.1f view_px=%d"),
			Current.Info.play_index, PlayTime, bReset ? 1 : 0, bShown ? 1 : 0, H, Across * PxPerM, Along * SinE * PxPerM, Size.X);
	}
}

void ABbDirector::Tick(float DeltaSeconds)
{
	BatCarrier = -1;
	Super::Tick(DeltaSeconds);
	Wall += DeltaSeconds;
	++Frames;
	if (Wall > 5.0)
	{
		WorstFrame = FMath::Max(WorstFrame, (double)DeltaSeconds);
	}

	// Keys: Space pauses, - and = change speed, C changes camera, Tab holds the box score,
	// Esc or Q quits.
	bool bTabHeld = false;
	// The save dialog (BbSavePlay): its buttons close it here, a tick after their click.
	if (SaveClose != 0)
	{
		CloseSaveDialog(SaveClose == 2);
	}
	if (bSaveHandoffNow)
	{
		bSaveHandoffNow = false;
		SaveAt = 0.f;
		SaveAuto = 0;
	}
	// -BbSaveAt=<s>: S, then Save a second later, for an unattended check.
	if (SaveAt >= 0.f && Presented.bValid && Wall >= SaveAt + (SaveAuto == 1 ? 1.f : 0.f))
	{
		if (SaveAuto == 0)
		{
			OpenSaveDialog();
			++SaveAuto;
		}
		else
		{
			SaveComment = TEXT("Unattended check (-BbSaveAt): \"quotes\", a back\\slash\nand a second line.");
			CloseSaveDialog(true);
			SaveAt = -1.f;
		}
	}
	SyncCursor();
	if (!LeagueMatch.IsEmpty() && !bSaveOpen)
	{
		auto* PC = GetWorld()->GetFirstPlayerController();
		bool ReturnForCheck = false;
#if !UE_BUILD_SHIPPING
		ReturnForCheck = PlaysShown >= 2 && FParse::Param(FCommandLine::Get(), TEXT("BbOfficeCheck")) &&
			!FCString::Strifind(FCommandLine::Get(), TEXT("BbShots="));
#endif
		if (ReturnForCheck || (PC && (PC->WasInputKeyJustPressed(EKeys::Escape) || PC->WasInputKeyJustPressed(EKeys::Q))))
		{
			UGameplayStatics::OpenLevel(this, GetWorld()->GetOutermost()->GetFName(), true, TEXT("BbReturn"));
			return;
		}
	}
	APlayerController* KeysPC = bSaveOpen ? nullptr : GetWorld()->GetFirstPlayerController();
	if (APlayerController* PC = KeysPC)
	{
		if (bSwingViewer)
		{
			if (PC->WasInputKeyJustPressed(EKeys::SpaceBar))
			{
				bPaused = !bPaused;
			}
			// 1-4 jump directly to the four swing-review camera angles; C cycles them.
			static const FKey AngleKeys[4] = { EKeys::One, EKeys::Two, EKeys::Three, EKeys::Four };
			for (int32 I = 0; I < 4; ++I)
			{
				if (PC->WasInputKeyJustPressed(AngleKeys[I]))
				{
					SwingViewerAngle = I;
				}
			}
			if (PC->WasInputKeyJustPressed(EKeys::C))
			{
				SwingViewerAngle = (SwingViewerAngle + 1) % 4;
			}
			// Frame stepping: Left/Right +-10 ms, Down/Up +-50 ms (auto-pauses).
			const float EndT = SwingViewerEndT();
			float StepS = 0.f;
			if (PC->WasInputKeyJustPressed(EKeys::Left))  StepS = -0.010f;
			if (PC->WasInputKeyJustPressed(EKeys::Right)) StepS =  0.010f;
			if (PC->WasInputKeyJustPressed(EKeys::Down))  StepS = -0.050f;
			if (PC->WasInputKeyJustPressed(EKeys::Up))    StepS =  0.050f;
			if (StepS != 0.f)
			{
				bPaused = true;
				PlayTime = FMath::Clamp(PlayTime + StepS, -0.35f, EndT);
			}
			// Clean slow-motion speed ladder: 0.10x, 0.25x, 0.50x, 0.75x, 1.00x.
			static const float SlowSteps[] = { 0.10f, 0.25f, 0.50f, 0.75f, 1.00f };
			if (PC->WasInputKeyJustPressed(EKeys::Hyphen))
			{
				for (int32 I = UE_ARRAY_COUNT(SlowSteps) - 1; I >= 0; --I)
				{
					if (SlowSteps[I] < Speed - 0.01f) { Speed = SlowSteps[I]; break; }
				}
			}
			if (PC->WasInputKeyJustPressed(EKeys::Equals))
			{
				for (int32 I = 0; I < UE_ARRAY_COUNT(SlowSteps); ++I)
				{
					if (SlowSteps[I] > Speed + 0.01f) { Speed = SlowSteps[I]; break; }
				}
			}
			if (PC->WasInputKeyJustPressed(EKeys::N) || PC->WasInputKeyJustPressed(EKeys::Enter))
			{
				SwingViewerNext();
			}
			if (PC->WasInputKeyJustPressed(EKeys::P) || PC->WasInputKeyJustPressed(EKeys::R))
			{
				SwingViewerPrev();
			}
			if (PC->WasInputKeyJustPressed(EKeys::L))
			{
				PlayTime = -0.35f;
				BatLook = FVector::ZeroVector;
			}
			if (PC->WasInputKeyJustPressed(EKeys::T))
			{
				bSwingViewerTakes = !bSwingViewerTakes;
			}
			if (PC->WasInputKeyJustPressed(EKeys::Z))
			{
				bZoneOn = !bZoneOn;
			}
			if (PC->WasInputKeyJustPressed(EKeys::Escape) || PC->WasInputKeyJustPressed(EKeys::Q))
			{
				FPlatformMisc::RequestExit(false);
			}
			bTabHeld = false;
		}
		else
		{
		// S: save the pitch on screen, with a comment (BbSavePlay).
		if (PC->WasInputKeyJustPressed(EKeys::S) && Presented.bValid && !bSavedPlay)
		{
			OpenSaveDialog();
		}
		if (PC->WasInputKeyJustPressed(EKeys::SpaceBar))
		{
			bPaused = !bPaused;
		}
		// Speed keys (owner, 2026-11-16): 1 to 5 jump to 1x, 2x, 4x, 6x and 10x; minus slows
		// down a quarter at a time (to 0.25x at least), equals speeds up the same way.
		static const FKey SpeedKeys[] = { EKeys::One, EKeys::Two, EKeys::Three, EKeys::Four, EKeys::Five };
		static const float SpeedJumps[] = { 1.f, 2.f, 4.f, 6.f, 10.f };
		for (int32 I = 0; I < UE_ARRAY_COUNT(SpeedKeys); ++I)
		{
			if (PC->WasInputKeyJustPressed(SpeedKeys[I]))
			{
				Speed = SpeedJumps[I];
			}
		}
		if (PC->WasInputKeyJustPressed(EKeys::Z))
		{
			bZoneOn = !bZoneOn;
		}
		if (PC->WasInputKeyJustPressed(EKeys::Hyphen))
		{
			Speed = FMath::Max(0.25f, Speed - 0.25f);
		}
		if (PC->WasInputKeyJustPressed(EKeys::Equals))
		{
			Speed = FMath::Min(10.f, Speed + 0.25f);
		}
		// Enter: run at RushSpeed (or the chosen speed, if faster) until the next pitch is
		// ready to be thrown, then back to the chosen speed (owner, 2026-11-15). Again: stop.
		if (PC->WasInputKeyJustPressed(EKeys::Enter))
		{
			if (bSideCardOn)
			{
				// The between-innings card: Enter ends the hold and goes on to the next pitch.
				bSideCardSkip = true;
				bRush = true;
			}
			else
			{
				bRush = !bRush;
			}
		}
		if (PC->WasInputKeyJustPressed(EKeys::R))
		{
			ReplayBack();
		}
		if (PC->WasInputKeyJustPressed(EKeys::F))
		{
			ReplayForward();
		}
		if (PC->WasInputKeyJustPressed(EKeys::C))
		{
			CameraMode = (CameraMode + 1) % 5;
		}
		if (PC->WasInputKeyJustPressed(EKeys::Escape) || PC->WasInputKeyJustPressed(EKeys::Q))
		{
			FPlatformMisc::RequestExit(false);
		}
		bTabHeld = PC->IsInputKeyDown(EKeys::Tab);
		}
	}

	// The first pitch resolves on a worker like every other (PLAN §3.4): until it is ready
	// the park stands empty.
	if (!Current.bValid && !bGameOver && Sim && bPending && Pending.IsReady())
	{
		FBbPlay First = Pending.Get();
		bPending = false;
#if !UE_BUILD_SHIPPING
		// On a disposable league, exercise saving a real reliever's pitch.
		// Keep two later pitches so -BbReplayAt can step back to it.
		if (League.IsSet() && FParse::Param(FCommandLine::Get(), TEXT("BbClubCheck")))
		{
			// With -BbStagePlay=N, start one pitch earlier to watch the substitution itself.
			uint32 StagePlay = 0;
			FParse::Value(FCommandLine::Get(), TEXT("BbStagePlay="), StagePlay);
			while (First.bValid)
			{
				if (StagePlay && First.Info.play_index + 1 == StagePlay) break;
				const uint16 Arm = (First.Info.batter & 0x100) ? 0x81 : 0x181;
				const BbPlayer* Reliever = First.Player(Arm);
				if (!StagePlay && Reliever && Sim->Player(Arm) && Reliever->player_id != Sim->Player(Arm)->player_id)
				{
					UE_LOG(LogBb, Display, TEXT("BB_CLUB_CHECK play=%u pitcher=%s replaced=%s"), First.Info.play_index,
						UTF8_TO_TCHAR(Reliever->family), *Sim->FamilyName(Arm));
					for (int I = 0; I < 2 && First.bValid; ++I)
					{
						BeginPlayback(MoveTemp(First));
						First = Sim->Next();
					}
					break;
				}
				Before = First.Before;
				Sim->Release(Current);
				Current = MoveTemp(First);
				First = Sim->Next();
			}
			if (!First.bValid)
			{
				UE_LOG(LogBb, Error, TEXT("BB_CLUB_CHECK requested play or relief appearance not found"));
				FPlatformMisc::RequestExitWithStatus(false, 1);
				return;
			}
		}
#endif
		BeginPlayback(MoveTemp(First));
		if (!bGameOver)
		{
			RequestNext();
		}
	}
	else if (!Current.bValid && ((!bGameOver && Sim) || (bSavedPlay && bSavedPlayBroken)))
	{
		if (ABbHUD* Hud = GetWorld()->GetFirstPlayerController() ? Cast<ABbHUD>(GetWorld()->GetFirstPlayerController()->GetHUD()) : nullptr)
		{
			if (bSavedPlay && bSavedPlayBroken)
			{
				if (SavedPlay.bHasSeed || SavedPlay.bHasPlay)
				{
					FBbBugInfo& Bug = Hud->Bug;
					Bug = FBbBugInfo();
					Bug.bValid = true;
					Bug.Runs[0] = SavedBefore.away_runs;
					Bug.Runs[1] = SavedBefore.home_runs;
					Bug.Inning = SavedBefore.inning;
					Bug.bTop = SavedBefore.top != 0;
					Bug.Outs = SavedBefore.outs;
					Bug.Balls = SavedBefore.balls;
					Bug.Strikes = SavedBefore.strikes;
					Bug.Bases = SavedBefore.bases;
					FString CommitTag = SavedPlay.Commit.IsEmpty() ? TEXT("unknown") : SavedPlay.Commit;
					if (SavedPlay.bCommitInferred)
					{
						CommitTag += TEXT(" (inferred)");
					}
					Hud->Replay = SavedPlay.What.SavedTag(CommitTag);
					Hud->SavedCommentTitle = SavedPlay.Saved.IsEmpty() ? FString(TEXT("COMMENT")) : FString::Printf(TEXT("COMMENT  (%s)"), *SavedPlay.Saved);
					Hud->SavedComment = SavedPlay.Comment.IsEmpty() ? FString(TEXT("(no comment)")) : SavedPlay.Comment;
					{
						BbBoxScore ErrBox{};
						bool bHits = false;
						SavedBoard(false, SavedBefore, SavedBefore.inning, ErrBox, bHits);
						Park->ShowBoard(ErrBox, SavedBefore.inning, SavedBefore.top != 0, SavedBefore.balls, SavedBefore.strikes, SavedBefore.outs, bHits);
					}
				}
				else
				{
					Hud->Bug = FBbBugInfo();
					Hud->Replay = TEXT("SAVED PLAY");
					Hud->SavedCommentTitle.Reset();
					Hud->SavedComment.Reset();
				}
				Hud->PitchLine.Reset();
				Hud->Call.Reset();
				Hud->Umpire.Reset();
				Hud->bZoneShown = false;
				Hud->HomeRunAlpha = 0.f;
				Hud->SavedErrorTitle = SavedErrorTitle;
				Hud->SavedErrorBody = SavedErrorBody;
				Hud->SavedWarning.Reset();
				Hud->Footer = TEXT("C: camera    Q: quit");
			}
			else
			{
				Hud->Bug = FBbBugInfo();
				Hud->Call = TEXT("Warming up");
			}
		}
	}

	if (Current.bValid && Sim)
	{
		// -BbReplayAt=<s>: R twice, then F six seconds later, for an unattended check.
		if (ReplayAt >= 0.f && (RushClock += RushAt >= 0.f ? 0.f : DeltaSeconds) >= ReplayAt + (ReplayAuto == 2 ? 6.f : 0.f))
		{
			if (ReplayAuto < 2)
			{
				ReplayBack();
				++ReplayAuto;
			}
			else
			{
				ReplayForward();
				ReplayAt = -1.f;
			}
		}
		// -BbRushAt=<s>: Enter, pressed for an unattended check that many seconds in.
		if (RushAt >= 0.f && (RushClock += DeltaSeconds) >= RushAt)
		{
			RushAt = -1.f;
			bRush = true;
			UE_LOG(LogBb, Display, TEXT("BB_RUSH on play=%u play_time=%.2f reset=%d"), Current.Info.play_index, PlayTime, bReset ? 1 : 0);
		}
		const float BeforeStep = PlayTime;
		float SimDt = bPaused ? 0.f : DeltaSeconds * (bRush ? FMath::Max(Speed, RushSpeed) : Speed);
		if (bSavedPlay)
		{
			// Single-play viewing has no walk to the dugout to finish this step.
			float EndHold = Current.Info.duration_s + HoldAfter;
			for (const FPlateFinish& N : PlateFinishes)
			{
				EndHold = FMath::Max(EndHold, N.Touch + N.Duration() + 0.25f);
			}
			const float NextT = FMath::Min(PlayTime + SimDt, EndHold);
			SimDt = FMath::Max(0.f, NextT - PlayTime);
			PlayTime = NextT;
		}
		else
		{
			PlayTime += SimDt;
		}
		ExitClock += SimDt;
		// The play is held on the moment of release for a frame when the motions are checked.
		if ((bStagingLog || bMotionShots) && !bReset && PlayTime >= 0.f && PlayTime - SimDt < 0.f)
		{
			PlayTime = 0.f;
		}
		// And on the moment of contact, for the hands' distance from the handle.
		if (bStagingLog && !bReset && Current.Info.contact_s >= 0.f && PlayTime >= Current.Info.contact_s && PlayTime - SimDt < Current.Info.contact_s)
		{
			PlayTime = Current.Info.contact_s;
		}
		// And on each catch and each throw's release, for the glove's and the hand's distances.
		if (bStagingLog && !bReset)
		{
			float HoldAt = -1.f;
			auto Crossed = [&](float At)
			{
				if (PlayTime >= At && PlayTime - SimDt < At && (HoldAt < 0.f || At < HoldAt))
				{
					HoldAt = At;
				}
			};
			for (const FCatchNote& N : Catches)
			{
				Crossed(N.T);
			}
			for (const FThrowNote& N : Throws)
			{
				Crossed(N.ReleaseAt);
			}
			if (HoldAt >= 0.f)
			{
				PlayTime = HoldAt;
			}
		}
		// The sounds whose moment this frame passed (docs/sound.md). A jump back (a replay) or a
		// new pitch starts the count again from where the play now is; a jump forward or a fast
		// run plays nothing.
		if (Audio)
		{
			if (SoundPlay != Current.Info.play_index || PlayTime < SoundT)
			{
				SoundPlay = Current.Info.play_index;
				SoundT = PlayTime;
			}
			const float Rate = bRush ? FMath::Max(Speed, RushSpeed) : Speed;
			Audio->Prune();
			if (PlayTime > SoundT && PlayTime - SoundT <= SoundJumpS && Rate <= SoundMaxSpeed && !bReset)
			{
				Audio->PlayBetween(SoundCues, SoundT, PlayTime);
			}
			SoundT = PlayTime;
		}
		// -BbMotionShots: the first pitch from beside the pitcher, the second from the plate,
		// the third beside the catcher; then the batter: the first ball hit, the first swing
		// and miss, the first pitch taken. Each held on its named moments and photographed.
		if (bMotionShots && !bReset && Current.bValid && MotionStrip >= 0)
		{
			struct FMark { float T; const TCHAR* Name; };
			const float E = PitchEndT >= 0.f ? PitchEndT : 0.45f;
			const FBatNote& B = BatNote;
			const float C = Current.Info.contact_s >= 0.f ? Current.Info.contact_s : B.LaunchT + 0.15f;
			const FMark Swing[] = { { -0.5f, TEXT("stance") }, { 0.f, TEXT("stride") }, { B.LaunchT, TEXT("launch") }, { 0.5f * (B.LaunchT + C), TEXT("turn") }, { C, TEXT("contact") },
				{ C + 0.05f, TEXT("through") }, { B.EndT, TEXT("finish") }, { B.EndT + 0.4f * BatReturnS, TEXT("back") }, { B.EndT + BatReturnS + 0.1f, TEXT("rest") } };
			const FMark Take[] = { { 0.17f, TEXT("stride_down") }, { E + 0.15f, TEXT("take") } };
			const FMark Pitch[] = { { -1.10f, TEXT("set") }, { -0.84f, TEXT("lift") }, { -0.42f, TEXT("stride") }, { -0.17f, TEXT("plant") },
				{ -0.045f, TEXT("laid_back") }, { 0.f, TEXT("release") }, { 0.24f, TEXT("follow") }, { 0.6f, TEXT("finish") } };
			const FMark Catch[] = { { -0.6f, TEXT("target") }, { E - 0.12f, TEXT("reach") }, { E + 0.01f, TEXT("receive") }, { E + 0.5f, TEXT("hold") } };
			// (Not the first pitch: the picture is still settling. A ball hit has the batter
			// running once his swing is done, so its strip stops at the finish.)
			const int32 Which = MotionStrip;
			// The field: a ball taken and thrown; a throw taken.
			TArray<FMark, TInlineAllocator<10>> Field;
			if (Which >= 6 && Catches.IsValidIndex(StripCatch))
			{
				const float Tc = Catches[StripCatch].T;
				Field.Add({ 0.05f, TEXT("ready") });
				Field.Add({ Tc - 0.5f, TEXT("coming") });
				Field.Add({ Tc - 0.12f, TEXT("reach") });
				Field.Add({ Tc, TEXT("catch") });
				if (Which == 6 && Throws.IsValidIndex(StripThrow))
				{
					const float Tr = Throws[StripThrow].ReleaseAt;
					Field.Add({ Tc + 0.22f, TEXT("in") });
					Field.Add({ Tr - 0.27f, TEXT("step") });
					Field.Add({ Tr - 0.12f, TEXT("cocked") });
					Field.Add({ Tr - 0.04f, TEXT("laid_back") });
					Field.Add({ Tr, TEXT("release") });
					Field.Add({ Tr + 0.18f, TEXT("follow") });
				}
				else
				{
					Field.Add({ Tc + 0.3f, TEXT("in") });
				}
				for (int32 K = 1; K < Field.Num(); ++K)
				{
					Field[K].T = FMath::Max(Field[K].T, Field[K - 1].T + 0.01f);
				}
			}
			const FMark* Marks = Which >= 6 ? Field.GetData() : Which < 2 ? Pitch : Which == 2 ? Catch : Which < 5 ? Swing : Take;
			const int32 Count = Which >= 6 ? Field.Num() : Which < 2 ? UE_ARRAY_COUNT(Pitch) : Which == 2 ? UE_ARRAY_COUNT(Catch) : Which == 3 ? UE_ARRAY_COUNT(Swing) - 2 : Which == 4 ? UE_ARRAY_COUNT(Swing) : UE_ARRAY_COUNT(Take);
			// (No moment later than the pitch stays on screen.)
			const float At = MotionShotNext < Count ? FMath::Min(Marks[MotionShotNext].T, Current.Info.duration_s + HoldAfter - 0.05f) : 0.f;
			if (MotionShotNext < Count && PlayTime >= At)
			{
				PlayTime = At;
				const FString Name = FPaths::Combine(FPaths::ProjectSavedDir(), TEXT("Shots"), FString::Printf(TEXT("motion_%d_%d_%s.png"), Which + 1, MotionShotNext + 1, Marks[MotionShotNext].Name));
				FScreenshotRequest::RequestScreenshot(Name, false, false);
				if (++MotionShotNext == Count)
				{
					bStripDone[Which] = true;
					if (bStripDone[2] && bStripDone[3] && bStripDone[4] && bStripDone[5] && bStripDone[6] && bStripDone[7])
					{
						BenchSeconds = FMath::Max(BenchSeconds, (float)Wall + 2.f);
					}
				}
			}
		}
		// -BbPitchStrip: multi-angle capture (side, front, back, top) of the full delivery.
		int32 PitchStripCamAngle = PitchStripAngle;
		if (bPitchStrip && bPitchStripActive && !bReset && Current.bValid)
		{
			const float EndAt = FMath::Min(BbMotion::DeliveryEndS, Current.Info.duration_s + HoldAfter - 0.05f);
			if (PlayTime >= PitchStripT)
			{
				PlayTime = PitchStripT;
				if (PitchStripSettle == 0)
				{
					PitchStripSettle = 1;
				}
				else
				{
					static const TCHAR* Angles[4] = { TEXT("side"), TEXT("front"), TEXT("back"), TEXT("top") };
					const int32 Ms = FMath::RoundToInt(PitchStripT * 1000.f);
					const FString MsTag = Ms < 0 ? FString::Printf(TEXT("m%04d"), -Ms) : FString::Printf(TEXT("p%04d"), Ms);
					const FString Name = FPaths::Combine(FPaths::ProjectSavedDir(), TEXT("Shots"),
						FString::Printf(TEXT("pitchstrip_%s_%03d_%sms.png"), Angles[PitchStripAngle], PitchStripFrame, *MsTag));
					FScreenshotRequest::RequestScreenshot(Name, false, false);
					PitchStripCamAngle = PitchStripAngle;
					PitchStripSettle = 0;
					if (++PitchStripAngle >= 4)
					{
						PitchStripAngle = 0;
						if (PitchStripStepS > 0.f)
						{
							PitchStripT += PitchStripStepS;
						}
						else
						{
							const float Step = (PitchStripT >= -0.245f && PitchStripT < 0.295f) ? 0.02f : 0.06f;
							PitchStripT = (PitchStripT < -0.245f && PitchStripT + Step > -0.245f) ? -0.24f : (PitchStripT + Step);
						}
						if (FMath::Abs(PitchStripT) < 0.001f)
						{
							PitchStripT = 0.f;
						}
						++PitchStripFrame;
						if (PitchStripT > EndAt + 0.001f)
						{
							UE_LOG(LogBb, Display, TEXT("BB_PITCHSTRIP done frames=%d left=%d"), PitchStripFrame, bPitchStripLefty ? 1 : 0);
							bPitchStripDone = true;
							bPitchStripActive = false;
							BenchSeconds = FMath::Max(BenchSeconds, (float)Wall + 1.5f);
						}
					}
				}
			}
		}
		// Advance only after the top view has rendered. The camera, actor visibility and
		// pose log below all need the same kind and frame as the screenshot request.
		int32 SwingStripCamAngle = 0;
		if (bSwingStrip && !bReset && Current.bValid && SwingStripKind >= 0)
		{
			static const TCHAR* Kinds[] = { TEXT("hit"), TEXT("whiff"), TEXT("take"), TEXT("check") };
			static const TCHAR* Angles[] = { TEXT("side"), TEXT("pitcher"), TEXT("catcher"), TEXT("top"), TEXT("broadcast") };
			const float Landmarks[] = { -0.30f, 0.055f, 0.21f, BatNote.ContactLookT, BatNote.EndT };
			if (SwingStripAngle == (bSwingLineup ? 5 : 4))
			{
				const float TakeEnd = (PitchEndT >= 0.f ? PitchEndT : 0.45f) + 0.22f;
				const float EndAt = SwingStripKind == 2 ? TakeEnd
					: SwingStripKind == 0 ? BatNote.EndT + (BatNote.PeakTurnDeg >= 65.f ? 0.14f : 0.12f)
					: BatNote.EndT + (SwingStripKind == 1 ? BatHoldS : 0.f) + BatReturnS;
				SwingStripAngle = 0;
				++SwingStripFrame;
				if (bSwingLineup ? SwingStripFrame >= UE_ARRAY_COUNT(Landmarks) : SwingStripT >= EndAt)
				{
					UE_LOG(LogBb, Display, TEXT("BB_SWINGSTRIP done kind=%s frames=%d"), Kinds[SwingStripKind], SwingStripFrame);
					bSwingStripDone[SwingStripKind] = true;
					SwingStripKind = -1;
					if (bSwingLineup ? LineupSeen.Num() == 18 : bSwingStripDone[0] && bSwingStripDone[1] && bSwingStripDone[2] && bSwingStripDone[3])
					{
						BenchSeconds = FMath::Max(BenchSeconds, (float)Wall + 1.5f);
					}
				}
				else
				{
					SwingStripT = bSwingLineup ? Landmarks[SwingStripFrame] : (SwingStripFrame - 30) * 0.01f;
				}
			}
			SwingStripCamAngle = SwingStripAngle;
			if (SwingStripKind >= 0 && PlayTime >= SwingStripT)
			{
				PlayTime = SwingStripT;
				if (++SwingStripSettle == 2)
				{
					const int32 Ms = (SwingStripFrame - 30) * 10;
					const FString MsTag = Ms < 0 ? FString::Printf(TEXT("m%03d"), -Ms) : FString::Printf(TEXT("p%03d"), Ms);
					const FString Name = FPaths::Combine(FPaths::ProjectSavedDir(), TEXT("Shots"),
						bSwingLineup ? FString::Printf(TEXT("lineup_%u_%s_%d.png"), Current.Info.batter, Angles[SwingStripAngle], SwingStripFrame)
						: FString::Printf(TEXT("swingstrip_%s_%s_%03d_%sms.png"), Kinds[SwingStripKind], Angles[SwingStripAngle], SwingStripFrame, *MsTag));
					FScreenshotRequest::RequestScreenshot(Name, false, false);
					SwingStripSettle = 0;
					++SwingStripAngle;
				}
			}
		}
		// -BbSlideShots, -BbDiveShots: the play held on each of the slide's or the dive's
		// moments (NoteSlides lists them) and photographed.
		if (!bReset && Current.bValid && ExtraShotNext < ExtraShots.Num())
		{
			const float At = FMath::Min(ExtraShots[ExtraShotNext].Key, Current.Info.duration_s + HoldAfter - 0.05f);
			if (PlayTime >= At)
			{
				PlayTime = At;
				const FString Name = FPaths::Combine(FPaths::ProjectSavedDir(), TEXT("Shots"), ExtraShots[ExtraShotNext].Value);
				FScreenshotRequest::RequestScreenshot(Name, false, false);
				UE_LOG(LogBb, Display, TEXT("BB_EXTRA_SHOT %s play %u t %.2f"), *Name, Current.Info.play_index, At);
				if (++ExtraShotNext == ExtraShots.Num() && SlideShotsLeft <= 0 && DiveShotsLeft <= 0 && DiveBackShotsLeft <= 0 && BaseMapShotsLeft <= 0)
				{
					BenchSeconds = FMath::Max(BenchSeconds, (float)Wall + 2.f);
				}
			}
		}
		// A review frame can advance 20 ms during a 50 ms render tick.
		// Use the distance actually covered in play time for the gait
		// and contact blends, or a running catch turns into a standing one.
		if (!bReset && FielderShotAgent >= 0)
		{
			SimDt = FMath::Max(0.f, PlayTime - BeforeStep);
		}
		const float T = FMath::Clamp(PlayTime, 0.f, Current.Info.duration_s);
		BbFrame Frame;
		bool bHave = false;
		// During the wind-up the ball is in the pitcher's glove.
		bool bBallShown = PlayTime >= 0.f;
		if (bReset)
		{
			ResetTime += SimDt;
			const float Black = SideCutFade(SimDt, DeltaSeconds);
			if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
			{
				if (PC->PlayerCameraManager)
				{
					PC->PlayerCameraManager->SetManualCameraFade(Black, FLinearColor::Black, false);
				}
				if (ABbHUD* CardHud = Cast<ABbHUD>(PC->GetHUD()))
				{
					CardHud->CardAlpha = Black;
					CardHud->CardSecondsLeft = bSideCardOn ? FMath::CeilToInt(SideCardHoldS - SideCardHeldS) : 0;
					if (Black > 0.f && CardHud->Card.IsEmpty())
					{
						// The half just played is the board before the last play.
						static const TCHAR* Ord[] = { TEXT("th"), TEXT("st"), TEXT("nd"), TEXT("rd") };
						const int32 N = Before.inning;
						const TCHAR* Suffix = (N % 100 >= 11 && N % 100 <= 13) || N % 10 > 3 ? Ord[0] : Ord[N % 10];
						CardHud->Card = FString::Printf(TEXT("%s of the %d%s"), Before.top ? TEXT("Middle") : TEXT("End"), N, Suffix);
						CardHud->CardRuns[0] = Current.Info.away_runs;
						CardHud->CardRuns[1] = Current.Info.home_runs;
					}
					else if (Black <= 0.f)
					{
						CardHud->Card.Reset();
					}
				}
			}
			ResetFrame(ResetTime, Frame, bBallShown);
			bHave = true;
		}
		else
		{
			bHave = SampleDrawn(Current, T, Frame);
			if (bHave && Return.Release >= 0.f && PlayTime >= CrouchUntil)
			{
				if (PlayTime < Return.Release)
				{
					// In the closed mitt while he rises. Show it again once the
					// throwing hand has taken over from the glove.
					bBallShown = PlayTime >= Return.ThrowStart + MotionBlendS * 0.5f;
					if (PlayTime >= Return.ThrowStart)
					{
						Frame.holder = Return.Catcher;
					}
				}
				else
				{
					const FVector BallPos = Return.BallAt(PlayTime);
					Frame.ball[0] = BallPos.X;
					Frame.ball[1] = BallPos.Y;
					Frame.ball[2] = BallPos.Z;
					bBallShown = PlayTime < Return.Release + Return.Flight;
					Frame.holder = bBallShown ? -1 : Return.Pitcher;
				}
			}
			// Throws coming up, from every frame since the last one drawn.
			NoteThrows(ThrowsSampledTo, T);
			ThrowsSampledTo = FMath::Max(ThrowsSampledTo, T);
		}
		// Players who have reached their dugout are gone into it.
		for (int32 X = 0; X < Exits.Num(); ++X)
		{
			const FResetMover& M = Exits[X].Move;
			if (Exits[X].bActive && ExitClock - M.Depart >= TravelSeconds((M.To - M.From).Size(), M.SpeedMps, ResetAccelMps2))
			{
				EndExit(X, TEXT("arrived"));
			}
		}
		// A ball that left the field is dead (A10; rules-spec 5.8): a foul or a throw into the
		// seats or a dugout, or a fair ball bounding out. The camera stops following it and cuts
		// back to the field, and the ball is gone from view. A home run keeps the follow (A16).
		if (!bBallDead && Current.Info.dead_s >= 0.f && Current.Info.dead_reason != 2 && PlayTime >= Current.Info.dead_s)
		{
			bBallDead = true;
			UE_LOG(LogBb, Display, TEXT("BB_DEAD wall=%.2f play=%u t=%.2f reason=%u at=(%.1f, %.1f)"), Wall, Current.Info.play_index, Current.Info.dead_s, Current.Info.dead_reason, Current.Info.dead_at[0], Current.Info.dead_at[1]);
		}
		// A home run (A16): the camera stays on the ball over the wall and down into what stands
		// beyond it (the park's seats are not in the sim, so the timeline flies the ball on to
		// the field's level under them). It lies where it comes down; the batter's eye is a
		// wall, and a ball that reaches it is gone from sight.
		if (bHomeRun && !bReset && bHave && PlayTime >= Current.Info.dead_s)
		{
			if (HrCutAt < 0.f)
			{
				// Does the ball's track go on past the wall? (A play saved before 2026-12-06
				// holds the ball where its track ended.)
				BbFrame Then, Later;
				const bool bFlies = Sim->Sample(Current, Current.Info.dead_s, Then) && Sim->Sample(Current, Current.Info.dead_s + 0.15f, Later)
					&& FVector::Dist(FVector(Later.ball[0], Later.ball[1], Later.ball[2]), FVector(Then.ball[0], Then.ball[1], Then.ball[2])) > 0.05;
				HrCutAt = Current.Info.dead_s + (bFlies ? HrLingerS : 0.f);
			}
			// Down: at or under the top of what stands there (the field's level at least: the
			// timeline's flight ends there, over the lower land outside the park).
			const auto Down = [this](const BbFrame& F) { return F.ball[2] - 0.037f <= FMath::Max(0.f, (float)Park->BeyondFenceZ(F.ball[0], F.ball[1])) + 0.01f; };
			if (!bHrDown && Down(Frame))
			{
				// Where it first was, between the last frame and this one (at several times
				// speed a frame is metres of flight, and this one may be deep in the bank).
				float Lo = FMath::Max(Current.Info.dead_s, T - SimDt), Hi = T;
				BbFrame At = Frame, Mid;
				for (int32 K = 0; K < 10 && Hi - Lo > 1e-3f; ++K)
				{
					const float M = 0.5f * (Lo + Hi);
					if (SampleDrawn(Current, M, Mid) && Down(Mid))
					{
						Hi = M;
						At = Mid;
					}
					else
					{
						Lo = M;
					}
				}
				bHrDown = true;
				HrDownAt[0] = At.ball[0];
				HrDownAt[1] = At.ball[1];
				HrDownAt[2] = (float)Park->BeyondFenceZ(At.ball[0], At.ball[1]) + 0.037f;
				UE_LOG(LogBb, Display, TEXT("BB_HR_DOWN wall=%.2f play=%u t=%.2f after_wall=%.2f at=(%.1f, %.1f, %.1f)"), Wall, Current.Info.play_index, Hi, Hi - Current.Info.dead_s, HrDownAt[0], HrDownAt[1], HrDownAt[2]);
			}
			if (bHrDown)
			{
				FMemory::Memcpy(Frame.ball, HrDownAt, sizeof(HrDownAt));
				bBallShown = bBallShown && HrDownAt[2] < 8.f;
			}
		}
		// HrLingerS after it cleared the wall the camera cuts to center field to watch the trot,
		// and the card goes up.
		if (bHomeRun && !bHomeRunCut && HrCutAt >= 0.f && PlayTime >= HrCutAt)
		{
			bHomeRunCut = true;
			const int32 Runs = Before.top ? Current.Info.away_runs - Before.away_runs : Current.Info.home_runs - Before.home_runs;
			static const TCHAR* Kinds[] = { TEXT("Home run"), TEXT("Solo home run"), TEXT("Two-run home run"), TEXT("Three-run home run"), TEXT("Grand slam") };
			HrKind = Kinds[FMath::Clamp(Runs, 0, 4)];
			HrName = Sim->FamilyName(Current.Info.batter).ToUpper();
			HrLine = FString::Printf(TEXT("%d ft     %d mph"), FMath::RoundToInt(Current.Info.projected_distance_m / 0.3048f), FMath::RoundToInt(Current.Info.exit_velocity_mps * 2.2369363f));
			UE_LOG(LogBb, Display, TEXT("BB_HR wall=%.2f play=%u t=%.2f trot_end=%.2f card=\"%s / %s / %s\""), Wall, Current.Info.play_index, HrCutAt, Current.Info.duration_s, *HrName, *HrLine, *HrKind);
		}
		if ((bBallDead || bHomeRunCut) && !bReset)
		{
			bBallShown = false;
		}
		if (bHave)
		{
			if (!bReset && BatNote.bSwing && PlayTime > T && PlayTime <= BatNote.EndT)
			{
				// A swing and a miss: the play is over at the catch, but the swing is not. The
				// bat's own track runs on to its finish, so read it at the swing's time.
				BbFrame Late;
				if (Sim->Sample(Current, PlayTime, Late) && Late.has_bat != 0)
				{
					Frame.has_bat = 1;
					FMemory::Memcpy(Frame.bat_knob, Late.bat_knob, sizeof(Frame.bat_knob));
					FMemory::Memcpy(Frame.bat_tip, Late.bat_tip, sizeof(Frame.bat_tip));
				}
			}
			if (!Skel.Ok())
			{
				// Without the coded motions the bat is the sim's alone, in nobody's hands.
				Bat->SetActorHiddenInGame(Frame.has_bat == 0);
				if (Frame.has_bat != 0)
				{
					PlaceBat(Bat, ToUE(Frame.bat_knob), ToUE(Frame.bat_tip));
				}
			}
			// The bat (player-visuals §9). It is the sim's for as long as the sim's bat is in
			// his hands and moving or waiting to: through the stance and the swing. After the
			// swing, and between pitches, it is the batter's own to carry (PoseFigure).
			bBatHeld = false;
			bBatSim = !bReset && Frame.has_bat != 0 && (!BatNote.bSwing || PlayTime <= BatNote.EndT);
			if (bBatSim)
			{
				BatKnob = ToUE(Frame.bat_knob);
				BatTip = ToUE(Frame.bat_tip);
			}
			{
				// What the batter's body goes by besides the bat. In a pitch these follow from
				// play time alone, so a held, replayed, or strip-captured moment shows the exact same pose.
				const bool bFullSwing = BatNote.bSwing && BatNote.PeakTurnDeg >= 65.f;
				const float PostEnd = BatNote.EndT + (bFullSwing ? BatHoldS : 0.f);
				const float TakeEnd = (PitchEndT >= 0.f ? PitchEndT : 0.45f) + 0.18f;
				const float RecoverT = BatNote.bSwing ? PostEnd : TakeEnd;
				if (!bReset)
				{
					if (BatNote.bSwing && PlayTime >= BatNote.BeginT)
					{
						// (Everything the swing adds to the body starts from nothing at its
						// begin, so this only has to be on by the time anything has moved.)
						const float Up = FMath::SmoothStep(BatNote.BeginT, BatNote.BeginT + 0.015f, PlayTime);
						const float Down = 1.f - FMath::SmoothStep(PostEnd, PostEnd + BatReturnS, PlayTime);
						BatSwingW = Up * Down;
					}
					else
					{
						BatSwingW = 0.f;
					}
					// Swing v3 (PLAN D23): sim's bat track ends at the batter's finish pose (t_c + 0.34 s),
					// so body wrap ramps smoothly over the last BatFollowS (0.22 s) into BatNote.EndT.
					const float WrapStart = FMath::Max(BatNote.LaunchT + 0.16f, BatNote.EndT - BatFollowS);
					BatFollow = (bFullSwing && PlayTime > WrapStart)
						? FMath::SmoothStep(WrapStart, BatNote.EndT, PlayTime) * (1.f - FMath::SmoothStep(PostEnd, PostEnd + BatReturnS * 0.6f, PlayTime))
						: 0.f;
					// Fortenbaugh (2011) [4] release-anchored pre-swing clock (Q41/Q42, review P2-2):
					// Load, inward coil, stride, soft closed foot plant, and early hip turn run on
					// fixed offsets from pitch release (ZERO dependence on PitchEndT) synchronized
					// to the sim's PRE_SWING_LOAD_S = 0.22 s bat load, so fastballs, curveballs,
					// swings, and takes produce identical pre-decision body motion.
					constexpr float TLoadStart = -0.30f;
					constexpr float TFootOff   = -0.10f;
					constexpr float TFootDown  =  0.21f;
					constexpr float TLoadPeak  =  0.22f; // matches sim PRE_SWING_LOAD_S
					constexpr float TCommit    =  0.22f; // Q42 early hip initiation (post-load)
					BatLoad = FMath::SmoothStep(TLoadStart, TLoadPeak, PlayTime) * (1.f - FMath::SmoothStep(RecoverT, RecoverT + 0.45f, PlayTime));
					// A longer wrap takes a little longer to step back from.
					const float StepBackS = 0.55f + 0.006f * BatNote.Style.WrapDeg;
					BatStride = FMath::SmoothStep(TFootOff, TFootDown, PlayTime) * (1.f - FMath::SmoothStep(RecoverT, RecoverT + StepBackS, PlayTime));
					BatLift = (PlayTime > TFootOff && PlayTime < TFootDown) ? FMath::Sin(PI * FMath::SmoothStep(TFootOff, TFootDown, PlayTime)) : 0.f;
					BatPlant = FMath::SmoothStep(TFootDown, TCommit + 0.05f, PlayTime) * (1.f - FMath::SmoothStep(RecoverT, RecoverT + 0.50f, PlayTime));
					// Q42: hips begin opening after load peak on every pitch, and hold up cleanly
					// after 0.42 s on a take. A swing carries on from the early turn as it stands
					// when he begins (until then it is a take's, to the moment), and it goes back
					// with the rest of him afterwards.
					const float HoldUpAt = BatNote.bSwing ? FMath::Min(PlayTime, BatNote.BeginT) : PlayTime;
					BatEarlyOpen = FMath::SmoothStep(TCommit, TCommit + 0.09f, PlayTime) * (1.f - FMath::SmoothStep(0.42f, 0.62f, HoldUpAt))
						* (BatNote.bSwing ? 1.f - FMath::SmoothStep(RecoverT, RecoverT + 0.45f, PlayTime) : 1.f);
					// Reset leaves the hitter still. Ease in the amplitude, not the
					// phase, so his rhythm stays on the pitch clock even when seeking.
					const float RockIn = FMath::SmoothStep(-PreRoll, -PreRoll + 0.25f, PlayTime);
					BatRock = RockIn * FMath::Sin(PlayTime * (2.5f + 0.55f * BatNote.Style.RockCm));
					if (bStagingLog && PlayTime < -PreRoll + 0.30f)
					{
						UE_LOG(LogBb, Display, TEXT("BB_STANCE play=%u elapsed=%.4f rock_cm=%.5f"),
							Current.Info.play_index, PlayTime + PreRoll, BatRock * BatNote.Style.RockCm);
					}
					BatRest = FMath::SmoothStep(RecoverT + 0.15f, RecoverT + 0.65f, PlayTime);
				}
				else
				{
					BatSwingW = FMath::FInterpConstantTo(BatSwingW, 0.f, SimDt, 1.f / 0.45f);
					BatFollow = FMath::FInterpConstantTo(BatFollow, 0.f, SimDt, 1.f / 0.45f);
					BatLoad = FMath::FInterpConstantTo(BatLoad, 0.f, SimDt, 2.5f);
					BatStride = FMath::FInterpConstantTo(BatStride, 0.f, SimDt, 2.f);
					BatPlant = FMath::FInterpConstantTo(BatPlant, 0.f, SimDt, 2.f);
					BatEarlyOpen = FMath::FInterpConstantTo(BatEarlyOpen, 0.f, SimDt, 3.f);
					BatLift = 0.f;
					BatRock = 0.f;
					BatRest = FMath::FInterpConstantTo(BatRest, ResetDuration - ResetTime >= SetLeadS ? 1.f : 0.f, SimDt, 2.f);
				}
				// His eyes: on the pitcher, then on the ball; on a swing, hold down on the contact
				// zone through early extension (~80 ms) before lifting to track the batted ball.
				// Once the catcher has the pitch, settle the eyes back on the
				// mound even while the return ball is visible again.
				const bool bReturned = Return.Release >= 0.f && PlayTime >= CrouchUntil;
				const FVector LiveSee = bReset || bReturned || PlayTime < 0.f || !bBallShown ? ToUE(0.0, 17.0, 1.8) : ToUE(Frame.ball[0], FMath::Max(Frame.ball[1], -0.5f), Frame.ball[2]);
				FVector See = LiveSee;
				if (!bReset && BatNote.bSwing && BatNote.ContactLookT >= 0.f && PlayTime >= BatNote.ContactLookT)
				{
					const float LiftEyes = FMath::SmoothStep(BatNote.ContactLookT + 0.08f, BatNote.ContactLookT + 0.18f, PlayTime);
					See = FMath::Lerp(BatNote.ContactLookAt, LiveSee, LiftEyes);
				}
				BatLook = (BatLook.IsZero() || bSwingStrip) ? See : FMath::VInterpTo(BatLook, See, SimDt, 12.f);
			}
			const FBbDeliveryLeads DeliveryLeads(PlayTime, bReset, Current.Info.batter,
				[this](float LeadTime, BbFrame& Out) { return Sim->Sample(Current, LeadTime, Out); });
			// The batting id (unlike the scoreboard) still names the right
			// side on the pitch that ends a half. The order runs from 1 to 9.
			const uint16 Hitter = bReset ? NextPlay.Info.batter : Current.Info.batter;
			const uint16 Deck = (Hitter & 0xff00) | ((Hitter & 0x7f) % 9 + 1);
			const int32 Pool = Bodies.Num();
			const bool bFigure = Figures.Num() == Pool;
			for (int32 I = 0; I < Pool; ++I)
			{
				BbActor A{};
				FPoseInput In;
				bool bShow = false;
				if (I < MaxActors)
				{
					bShow = I < (int32)Frame.n_actors;
					if (bShow)
					{
						A = DeliveryLeads.Actor(Frame.actors[I]);
						// The swing's strip and viewer look at the batter alone: the catcher is
						// not drawn, or he stands up into the side camera's view of a ball hit.
						if ((bSwingViewer || (bSwingStrip && SwingStripKind >= 0)) && BatNote.bBat && (A.agent & 0x80) != 0
							&& FVector2D::DistSquared(FVector2D(A.pos[0], A.pos[1]), BatNote.Spot) < 4.0 * 4.0)
						{
							bShow = false;
						}
					}
					if (bShow && bReset && I < Movers.Num())
					{
						// Keep his place in the circle reserved, but don't draw a second
						// copy of the leadoff hitter (or his bat) while he is still leaving.
						if (A.agent == Hitter && (Hitter >> 8) != (Current.Info.batter >> 8) && ResetTime < Movers[I].Depart)
						{
							bShow = false;
						}
						if (Movers[I].bFinishLead && ResetTime < ResetLeadLeft)
						{
							In.bLeading = true;
						}
						else
						{
							In = StagedInput(Movers[I], ResetTime);
						}
						In.bToPlate = NextBatNote.bBat && (Movers[I].Agent & 0x80) == 0 && FVector2D::DistSquared(Movers[I].To, NextBatNote.Spot) < 0.04;
						if (ResetThrower >= 0 && I != ResetThrower && (A.agent & 0xFF) == 0x81)
						{
							// The pitcher takes the ball thrown back to him.
							const float Dt = ResetTime - (ResetThrowAt + ResetFlight);
							if (Dt >= -0.45f && Dt <= CatchDoneS)
							{
								In.bCatch = true;
								In.CatchDt = Dt;
								In.CatchAt = ToUE(ResetBallTo.X, ResetBallTo.Y, ResetBallTo.Z);
							}
						}
						if (I == ResetThrower)
						{
							const float Tt = ResetTime - ResetThrowAt;
							if (Tt >= BbMotion::ThrowStartS && Tt <= BbMotion::ThrowEndS)
							{
								In.bThrow = true;
								In.ThrowT = Tt;
								In.bThrowFrom = true;
								In.ThrowFrom = ToUE(ResetHand.X, ResetHand.Y, ResetHand.Z);
							}
							// The return throw's clip phase from its known release, every frame.
							In.ThrowClip = ResetTime - (ResetThrowAt - ThrowReleaseS);
							In.ThrowYaw = (ToUE(ResetBallTo.X, ResetBallTo.Y, 0.0) - ToUE(Movers[I].From.X, Movers[I].From.Y, 0.0)).Rotation().Yaw;
							if (bFigure && ResetThrowFirstClip < 0.f && In.ThrowClip >= 0.f && In.ThrowClip <= ThrowClipS)
							{
								ResetThrowFirstClip = In.ThrowClip;
							}
						}
					}
					else if (bShow && !bReset)
					{
						// A runner (not the batter) before contact, or on a pitch not hit, is on
						// his lead: the sim moves him at a shuffle's pace then (agent-models §6.1).
						// Up to contact; on a pitch with no live ball (IsTake) the whole take, his
						// walk back included, but for a runner awarded a base, whose lead ends
						// when his shuffle has stopped: then he jogs to his base facing his path.
						const bool bRunner = (A.agent & 0x80) == 0 && A.agent != Current.Info.batter;
						const bool bTake = IsTake(Current.Info);
						In.bLeading = bRunner && (bTake ? (!AwardedLeadEnd.Contains(A.agent) || PlayTime < AwardedLeadEnd[A.agent]) : PlayTime < Current.Info.contact_s);
						// The sim has a diving fielder take the ball at the moment he leaves his
						// feet and travel after it; a man laid out has left his feet already. So
						// the drawn dive runs DiveLeadS ahead of the sim's: he is in the air, the
						// glove on the ball, as the sim has it caught.
						for (uint32 D = 0; D < Frame.n_dives; ++D)
						{
							const BbDive& Dv = Frame.dives[D];
							if (Dv.agent == A.agent && Dv.base != 0)
							{
								// A runner's dive back (agent-models §6.4), on the sim's clock. He is
								// drawn from his touching hand, which the sim's glide carries at a
								// constant speed from hand_from to hand_to (the bag, if he touched),
								// where it lies from the glide's end on. At take-off the origin is
								// still his path point, DIVE_REACH_M (0.4 m) behind the hand; it
								// moves onto the hand over the first half of the glide.
								In.bDiveBack = true;
								In.DiveBackSince = Dv.since_s;
								In.DiveBackEndIn = Dv.end_in_s;
								In.DiveBackUpIn = Dv.up_in_s;
								In.bDiveBackTouched = Dv.touched != 0;
								In.DiveBackYaw = ToUE(Dv.dir[0], Dv.dir[1], 0.0).Rotation().Yaw;
								const float F = Dv.end_in_s > 0.f ? FMath::Clamp(Dv.since_s / FMath::Max(Dv.since_s + Dv.end_in_s, 0.05f), 0.f, 1.f) : 1.f;
								const float Behind = 0.4f * (1.f - FMath::SmoothStep(0.f, 0.5f, F));
								A.pos[0] = FMath::Lerp(Dv.hand_from[0], Dv.hand_to[0], F) - Dv.dir[0] * Behind;
								A.pos[1] = FMath::Lerp(Dv.hand_from[1], Dv.hand_to[1], F) - Dv.dir[1] * Behind;
							}
							else if (Dv.agent == A.agent)
							{
								In.DiveSince = Dv.since_s + DiveLeadS;
								In.DiveUpIn = Dv.up_in_s;
								In.bDiveDir = Dv.dir[0] != 0.f || Dv.dir[1] != 0.f;
								In.DiveYaw = ToUE(Dv.dir[0], Dv.dir[1], 0.0).Rotation().Yaw;
							}
						}
						// A runner about to dive back: the pose blends in over the DiveBackLeadS
						// before the sim's take-off, so he is leaving his feet when the sim has him
						// leave them (review P3-6); his place is the sim's until then.
						BbFrame Ahead;
						if (!In.bDiveBack && bFigure && PlayTime + DiveBackLeadS <= Current.Info.duration_s && SampleDrawn(Current, PlayTime + DiveBackLeadS, Ahead))
						{
							for (uint32 D = 0; D < Ahead.n_dives; ++D)
							{
								const BbDive& Dv = Ahead.dives[D];
								if (Dv.agent == A.agent && Dv.base != 0 && Dv.since_s < DiveBackLeadS)
								{
									In.bDiveBack = true;
									In.DiveBackSince = Dv.since_s - DiveBackLeadS;
									In.DiveBackEndIn = Dv.end_in_s + DiveBackLeadS;
									In.DiveBackUpIn = Dv.up_in_s + DiveBackLeadS;
									In.bDiveBackTouched = Dv.touched != 0;
									In.DiveBackYaw = ToUE(Dv.dir[0], Dv.dir[1], 0.0).Rotation().Yaw;
								}
							}
						}
						if (In.DiveSince < 0.f && bFigure && PlayTime + DiveLeadS <= Current.Info.duration_s && SampleDrawn(Current, PlayTime + DiveLeadS, Ahead))
						{
							for (uint32 D = 0; D < Ahead.n_dives; ++D)
							{
								const BbDive& Dv = Ahead.dives[D];
								if (Dv.agent == A.agent && Dv.base == 0)
								{
									In.DiveSince = Dv.since_s;
									In.DiveUpIn = Dv.up_in_s + DiveLeadS;
									In.bDiveDir = Dv.dir[0] != 0.f || Dv.dir[1] != 0.f;
									In.DiveYaw = ToUE(Dv.dir[0], Dv.dir[1], 0.0).Rotation().Yaw;
								}
							}
						}
						for (FThrowNote& N : Throws)
						{
							const float Clip = PlayTime - (N.ReleaseAt - ThrowReleaseS);
							if (N.Agent == A.agent && Clip >= 0.f && Clip <= ThrowClipS)
							{
								In.ThrowClip = Clip;
								In.ThrowYaw = N.Yaw;
								if (bFigure && N.FirstClip < 0.f)
								{
									N.FirstClip = Clip;
								}
							}
							const float Tt = PlayTime - N.ReleaseAt;
							if (N.Agent == A.agent && Tt >= BbMotion::ThrowStartS && Tt <= BbMotion::ThrowEndS)
							{
								In.bThrow = true;
								In.ThrowT = Tt;
								In.ThrowYaw = N.Yaw;
								In.bThrowFrom = N.bFrom;
								In.ThrowFrom = N.From + N.Advance;
								In.ThrowQuick = N.Quick;
								In.Steps = N.bSteps ? &N : nullptr;
							}
						}
						// A ball he is still to take: the first, if the play has begun in earnest.
						float PendingT = 0.f;
						const float ApproachDelay = IsOutfielder(A.agent) ? 0.f : PendingAfterS;
						if (Current.Info.contact_s >= 0.f && PlayTime >= Current.Info.contact_s + ApproachDelay)
						{
							for (const FCatchNote& N : Catches)
							{
								if (N.Agent == A.agent && !N.bThrown && N.T > PlayTime && (!In.bPending || N.T < PendingT))
								{
									In.bPending = true;
									In.PendingAt = N.At;
									PendingT = N.T;
								}
							}
						}
						// The catch of his nearest in time.
						bool bThrownCatch = false;
						for (const FCatchNote& N : Catches)
						{
							const float Dt = PlayTime - N.T;
							// Get the glove out of the sprint arm swing a stride
							// before a scoop, without reaching early for a fly.
							const float Prepare = N.SupportFoot != INDEX_NONE ? 0.65f : N.bPlantFirst ? 1.0f : 0.45f;
							if (N.Agent == A.agent && Dt >= -Prepare && (Dt <= CatchDoneS || N.bFinishFirst || N.bPlantFirst) && (!In.bCatch || FMath::Abs(Dt) < FMath::Abs(In.CatchDt)))
							{
								In.bCatch = true;
								In.CatchDt = Dt;
								In.CatchAt = N.At;
								In.Incoming = N.Incoming;
								In.Pickup = N.SupportFoot != INDEX_NONE ? &N : nullptr;
								// Keep the interception fixed until the catch. Afterward
								// the glove moves with the run, even on a chest-high ball.
								// Ground pickups apply this in their own footwork solve.
								if (N.bRunningCatch && !In.Pickup && Dt > 0.f && Frame.holder == (int32)A.agent)
								{
									In.CatchAt += (ToUE(A.pos) - N.Center) * FMath::SmoothStep(0.f, 0.055f, Dt);
								}
								bThrownCatch = N.bThrown;
								In.bFinishFirst = N.bFinishFirst;
								In.bPlantFirst = N.bPlantFirst;
							}
						}
						// On a base as he takes a throw: his foot stays on the bag (the stretch).
						// (Not a batted ball picked up beside a base; a man still on the move
						// is left out where he is posed.)
						if (In.bCatch && bThrownCatch)
						{
							const BbPark& Pk = Sim->Park();
							const FVector2D B1(Pk.bases[0][0], Pk.bases[0][1]), B2(Pk.bases[1][0], Pk.bases[1][1]), B3(Pk.bases[2][0], Pk.bases[2][1]);
							// Where the sim has each base, and the middle of the bag as drawn
							// (first and third lie inside the square's corner: ABbPark::BuildFurniture).
							const double Half = 0.5 * 18.0 * 0.0254;
							const FVector2D Marks[4] = { FVector2D(0.0, 0.0), B1, B2, B3 };
							const FVector2D Drawn[4] = { FVector2D(0.0, 0.2159), B1 + ((-B1).GetSafeNormal() + (B2 - B1).GetSafeNormal()) * Half, B2, B3 + ((-B3).GetSafeNormal() + (B2 - B3).GetSafeNormal()) * Half };
							for (int32 K = 0; K < 4; ++K)
							{
								if (FVector2D::Distance(Marks[K], FVector2D(A.pos[0], A.pos[1])) <= BagStandM)
								{
									In.bBag = true;
									In.bFinishFirst = In.bFinishFirst && K == 1;
									In.bPlantFirst = In.bPlantFirst && K == 1;
									In.BagAt = ToUE(Drawn[K].X, Drawn[K].Y, 0.0);
								}
							}
						}
					}
					for (const FPlateFinish& N : PlateFinishes)
					{
						if (bShow && !bReset && N.Agent == A.agent && PlayTime >= N.Touch)
						{
							const FVector2D P = N.At(PlayTime);
							A.pos[0] = P.X;
							A.pos[1] = P.Y;
							if (bStagingLog && PlayTime - N.Touch < N.Duration() + 0.15f)
							{
								UE_LOG(LogBb, Display, TEXT("BB_SCORE_STEP play=%u agent=0x%03x t=%.3f speed=%.3f along=%.3f"),
									Current.Info.play_index, N.Agent, PlayTime - N.Touch, N.EntryMps, FVector2D::DotProduct(P, N.Along));
							}
						}
					}
					for (const FSlideNote& N : Stops)
					{
						const float Tt = PlayTime - N.T;
						if (bShow && !bReset && N.Agent == A.agent && Tt >= -0.32f && Tt <= 0.62f)
						{
							In.bBrake = true;
							In.SlideT = Tt;
							In.SlideYaw = N.Yaw;
							In.StopAt = N.At;
							In.ArrivalMps = N.Speed;
						}
					}
					for (const FSlideNote& N : Slides)
					{
						const float Tt = PlayTime - N.T;
						if (bShow && !bReset && N.Agent == A.agent && N.FrozenAt >= 0.f && PlayTime >= N.FrozenAt)
						{
							const double U = FMath::Clamp((PlayTime - N.FrozenAt) / (N.T - N.FrozenAt), 0.f, 1.f);
							const double Travel = U * (1.35 + U * (0.30 - 0.65 * U));
							const FVector2D P = FMath::Lerp(N.Frozen, FVector2D(N.At.Y, N.At.X) / 100.0, Travel);
							A.pos[0] = P.X;
							A.pos[1] = P.Y;
						}
						if (bShow && !bReset && N.Agent == A.agent && Tt >= BbMotion::SlideStartS && Tt <= BbMotion::SlideEndS)
						{
							In.bSlide = true;
							In.SlideT = Tt;
							In.SlideYaw = N.Yaw;
						}
					}
					if (bShow && !bReset && (A.agent & 0x80) != 0)
					{
						ClearForRunner(A, PlayTime);
					}
					In.bHolds = bShow && Frame.holder == (int32)A.agent;
				}
				else if (I == Pool - 1)
				{
					const FVector2D Circle = Park->OnDeckCircle(Deck);
					const BbPlayer* Waiting = FieldPlayer(Deck);
					bShow = !bSwingViewer && !bSwingStrip && Waiting;
					// At a side change he can still be jogging off under his fielding ID.
					if (bShow && Exits.ContainsByPredicate([Waiting](const FExitSlot& X)
					{
						return X.bActive && X.Player && X.Player->player_id == Waiting->player_id;
					}))
					{
						bShow = false;
					}
					// Wait until the previous occupant has cleared the circle.
					for (uint32 K = 0; bShow && K < Frame.n_actors; ++K)
					{
						const BbActor& Other = Frame.actors[K];
						bShow = Other.agent != Deck && (Other.agent != Hitter ||
							FVector2D::DistSquared(Circle, FVector2D(Other.pos[0], Other.pos[1])) > FMath::Square(OnDeckClearanceM));
					}
					A.agent = Deck;
					A.pos[0] = Circle.X;
					A.pos[1] = Circle.Y;
					In.bStaged = true;
				}
				else if (Exits[I - MaxActors].bActive)
				{
					const FResetMover& M = Exits[I - MaxActors].Move;
					const FVector2D P = ExitAt(M);
					bShow = true;
					A.agent = M.Agent;
					A.pos[0] = P.X;
					A.pos[1] = P.Y;
					In = StagedInput(M, ExitClock);
					In.bExiting = true;
				}
				if (bFigure && I >= MaxActors)
				{
					const bool bCarry = bShow && (I == Pool - 1 || Exits[I - MaxActors].Move.bStrikeout);
					auto& Spare = SpareBats[I - MaxActors];
					if (bCarry && !Spare)
					{
						UStaticMeshComponent* Model = Bat->GetStaticMeshComponent();
						Spare = Shape(Model->GetStaticMesh(), FVector::ZeroVector, Bat->GetActorScale3D(), FLinearColor::White);
						Spare->GetStaticMeshComponent()->SetMaterial(0, Model->GetMaterial(0));
					}
					if (Spare)
					{
						Spare->SetActorHiddenInGame(!bCarry);
					}
				}
				// Everyone stands on the ground that is drawn, wherever the play or the reset
				// has put him: on the mound that is up to 10 in above the sim's level field.
				A.pos[2] += (float)Park->GroundZ(A.pos[0], A.pos[1]);
				Bodies[I]->SetActorHiddenInGame(!bShow || bFigure);
				Heads[I]->SetActorHiddenInGame(!bShow || bFigure);
				if (bFigure)
				{
					Figures[I]->SetActorHiddenInGame(!bShow);
					if (bShow)
					{
						PoseFigure(I, A, Frame, In, SimDt, DeltaSeconds);
					}
					else
					{
						FigureState[I].Agent = 0xFFFF;
						FigureState[I].bHand = false;
					}
					continue;
				}
				if (!bShow)
				{
					continue;
				}
				const FVector Foot = ToUE(A.pos);
				Bodies[I]->SetActorLocation(Foot + FVector(0, 0, 75));
				Bodies[I]->SetActorRotation(BbFrameConv::YawToUE(A.yaw));
				Heads[I]->SetActorLocation(Foot + FVector(0, 0, 165));
				// Team colors: home white, away grey; fielders a shade darker than batters.
				const bool bHome = (A.agent >> 8) != 0;
				const bool bFielder = (A.agent & 0x80) != 0;
				const FLinearColor Col = bHome ? (bFielder ? FLinearColor(0.85f, 0.85f, 0.9f) : FLinearColor(1.f, 1.f, 1.f)) : (bFielder ? FLinearColor(0.15f, 0.2f, 0.5f) : FLinearColor(0.25f, 0.3f, 0.7f));
				if (UMaterialInstanceDynamic* M = Cast<UMaterialInstanceDynamic>(Bodies[I]->GetStaticMeshComponent()->GetMaterial(0)))
				{
					M->SetVectorParameterValue(TEXT("Color"), Col);
				}
			}
			if (Crew)
			{
				// The people who are not playing: told where the play has got to, who is at bat
				// and behind the plate, and who is out on the field (so not on his bench).
				FBbCrewTick Ct;
				Ct.PlayTime = PlayTime;
				Ct.Dt = SimDt;
				Ct.bPlay = !bReset;
				Ct.bSet = bReset ? ResetDuration - ResetTime < SetLeadS : PlayTime < (Current.Info.contact_s >= 0.f ? Current.Info.contact_s : PitchEndT >= 0.f ? PitchEndT : 0.5f);
				Ct.bBall = bBallShown;
				Ct.Ball = FVector(Frame.ball[0], Frame.ball[1], Frame.ball[2]);
				Ct.Batting = Current.bValid ? (Current.Info.top ? 0 : 1) : 0;
				TSet<uint32> Shown;
				double BatterAt = 4.0;
				for (uint32 K = 0; K < Frame.n_actors; ++K)
				{
					const BbActor& A = Frame.actors[K];
					const FVector2D P(A.pos[0], A.pos[1]);
					if ((A.agent & 0x80) == 0)
					{
						Ct.Batting = A.agent >> 8;
						if (P.Size() < BatterAt)
						{
							BatterAt = P.Size();
							Ct.BatterX = P.X;
						}
					}
				}
				for (int32 I = 0; I < FigureState.Num() && I < Figures.Num(); ++I)
				{
					const BbPlayer* P = FigureState[I].Agent != 0xFFFF && !Figures[I]->IsHidden() ? FigurePlayer(I, FigureState[I].Agent) : nullptr;
					if (P)
					{
						Shown.Add(P->player_id);
					}
				}
				Ct.Shown = &Shown;
				Crew->Tick(Ct);
			}
			if (Skel.Ok())
			{
				// The loose bat is drawn separately from the fading grip pose.
				bool bShowBat = bBatHeld || (bBatSim && (BatNote.bSwing || PlayTime < 0.5f));
				// The carry is drawn after this frame's bones finish blending.
				bShowBat |= BatCarrier >= 0;
				if (!bReset && BatNote.DropT >= 0.f && PlayTime >= BatNote.DropT)
				{
					const double Dt = PlayTime - BatNote.DropT;
					LooseBat(Dt, BatKnob, BatTip);
					bBatHeld = false;
					bShowBat = true;
					if (bStagingLog && Dt <= 2.0)
					{
						UE_LOG(LogBb, Display, TEXT("BB_BATDROP play=%u walk=%d t=%.4f dt=%.4f knob=%.2f,%.2f,%.2f tip=%.2f,%.2f,%.2f"),
							Current.Info.play_index, BatNote.bWalk ? 1 : 0, PlayTime, Dt, BatKnob.X, BatKnob.Y, BatKnob.Z, BatTip.X, BatTip.Y, BatTip.Z);
					}
				}
				Bat->SetActorHiddenInGame(!bShowBat);
				if (bShowBat && BatCarrier < 0)
				{
					PlaceBat(Bat, BatKnob, BatTip);
				}
				if (!bBatHeld)
				{
					BatHolder = 0xFFFF;
				}
			}
			// In play: the ball has been hit and is heading out. Not before the bat meets it on
			// screen (owner, saved play 112): the director holds the whole play, so anything it
			// does because the ball will be hit (the cut from the long lens to the follow view)
			// has to wait for the contact the viewer sees. This used to start at T > 0.35 s with
			// the ball still short of the plate, 0.048 s before contact in play 112.
			if (!bBallInPlay && Current.Info.exit_velocity_mps > 0.f && Current.Info.contact_s >= 0.f && T >= Current.Info.contact_s && Frame.ball[1] > 1.5f)
			{
				bBallInPlay = true;
				if (bStagingLog)
				{
					UE_LOG(LogBb, Display, TEXT("BB_INPLAY play=%u t=%.3f contact=%.3f"), Current.Info.play_index, T, Current.Info.contact_s);
				}
			}
			// A held ball is drawn in the holder's hand, not at the sim's holding point over his
			// feet (owner, 2026-11-15: the ball hung in the air through the catcher's throw). The
			// sim's ball is still the truth: the drawn one eases into the glove when he takes it,
			// and leaves the hand at release. Field throws ease back onto the recorded path.
			FVector BallAt = !bReset && Frame.holder < 0 ? FreeBallAt(Frame, PlayTime) : ToUE(Frame.ball);
			bool bInHand = false;
			if (Frame.holder >= 0)
			{
				for (int32 I = 0; I < FigureState.Num() && I < Figures.Num(); ++I)
				{
					if (FigureState[I].Agent == (uint16)Frame.holder && Figures[I] && !Figures[I]->IsHidden())
					{
						// Where his pose has it; failing a pose, his throwing hand. (The stock
						// throw clip swings the left arm, mirrored for a right-hander; with the
						// coded motions a left-hander is in a mirror, so it is the right bone.)
						const BbPlayer* Holder = FieldPlayer((uint16)Frame.holder);
						const bool bLeftBone = Skel.Ok() ? false : FigureState[I].Manual == AnimThrow ? bThrowClipLeftArm : Holder && Holder->throws == 1;
						const FVector Hand = FigureState[I].bHand ? FigureState[I].Hand : Figures[I]->GetSkeletalMeshComponent()->GetSocketLocation(bLeftBone ? TEXT("hand_l") : TEXT("hand_r"));
						HeldOffset = Hand - BallAt;
						bInHand = true;
						if (FigureState[I].bHand)
						{
							// (His glove was on the ball as he took it: nothing to ease.)
							HeldBlend = 1.f;
						}
						break;
					}
				}
			}
			HeldBlend = FMath::Clamp(HeldBlend + (bInHand ? SimDt / HeldTakeS : -SimDt / HeldLetGoS), 0.f, 1.f);
			if (!bInHand && Skel.Ok() && HeldBlend > 0.f)
			{
				// Just thrown by a coded throw: nothing to ease, the hand was where the flight starts.
				bool bThrown = bReset && ResetThrower >= 0 && ResetTime >= ResetThrowAt;
				for (const FThrowNote& N : Throws)
				{
					bThrown = bThrown || (!bReset && N.bFrom && PlayTime >= N.ReleaseAt && PlayTime - N.ReleaseAt < 0.25f);
				}
				if (bThrown)
				{
					HeldBlend = 0.f;
				}
			}
			if (!bBallShown)
			{
				HeldBlend = 0.f;
			}
			BallAt += HeldOffset * HeldBlend;
			Ball->GetStaticMeshComponent()->SetCastShadow(bBallShown && Frame.holder < 0);
			Ball->SetActorScale3D(FVector(BallDiameterM));
			Ball->SetActorLocation(BallAt);
			Ball->SetActorHiddenInGame(!bBallShown);
			// Throws include the catcher's return even when there was no contact.
			float FlightStart = bReset ? ResetThrowAt : Current.Info.contact_s;
			if (!bReset)
			{
				for (const FThrowNote& N : Throws)
				{
					if (PlayTime >= N.ReleaseAt)
					{
						FlightStart = FMath::Max(FlightStart, N.ReleaseAt);
					}
				}
			}
			// A home run ball that has come down stays where it landed: no trail along the path it would have taken.
			const bool bFree = bBallShown && Frame.holder < 0 && HeldBlend <= 0.f && !bHrDown;
			// Through the wind-up the ball is in the pitcher's hand, where his pose has it.
			for (int32 I = 0; !bReset && PlayTime < 0.f && I < MaxActors && I < FigureState.Num(); ++I)
			{
				if (FigureState[I].bHand && FigureState[I].Agent != 0xFFFF)
				{
					Ball->SetActorLocation(FigureState[I].Hand);
					Ball->SetActorHiddenInGame(false);
				}
			}
			// The camera keeps pace with the play when it is shown faster than life, and still
			// settles in real time while the play is paused.
			UpdateCamera(Frame, FMath::Max(DeltaSeconds, SimDt));
			if (bSwingViewer && !bReset && BatNote.bBat)
			{
				// Four swing-review camera angles locked on the batter:
				// 0 Open Side, 1 Pitcher's View, 2 Behind Catcher (cage view), 3 Overhead.
				const double Side = BatNote.bLeftBox ? 1.0 : -1.0;
				FVector Eye, Look;
				float Fov = 42.f;
				if (SwingViewerAngle == 0)
				{
					Eye = ToUE(-Side * 3.55, 0.30, 1.12);
					Look = ToUE(BatNote.Spot.X * 0.65, BatNote.Spot.Y + 0.14, 0.96);
					Fov = 42.f;
				}
				else if (SwingViewerAngle == 1)
				{
					Eye = ToUE(-Side * 0.85, 4.90, 1.32);
					Look = ToUE(BatNote.Spot.X * 0.55, BatNote.Spot.Y + 0.10, 0.96);
					Fov = 36.f;
				}
				else if (SwingViewerAngle == 2)
				{
					Eye = ToUE(BatNote.Spot.X * 0.80, -4.55, 1.65);
					Look = ToUE(BatNote.Spot.X * 0.50, BatNote.Spot.Y + 0.18, 0.96);
					Fov = 44.f;
				}
				else
				{
					Eye = ToUE(BatNote.Spot.X - Side * 0.45, BatNote.Spot.Y - 0.25, 4.30);
					Look = ToUE(BatNote.Spot.X * 0.55, BatNote.Spot.Y + 0.18, 0.90);
					Fov = 42.f;
				}
				Camera->SetActorLocationAndRotation(Eye, (Look - Eye).Rotation());
				Camera->GetCameraComponent()->SetFieldOfView(Fov);
				ShownCam = -1;
			}
			else if (bPitchStrip && (bPitchStripActive || bPitchStripDone) && !bReset)
			{
				// Four angles on the pitcher, mirrored for a left-hander so angle 0 is always
				// his open chest side (3B side for RHP, 1B side for LHP).
				const double Side = bPitchStripLefty ? -1.0 : 1.0;
				FVector Eye, Look;
				float Fov = 38.f;
				if (PitchStripCamAngle == 0)
				{
					Eye = ToUE(-Side * 5.2, 17.5, 1.35);
					Look = ToUE(0.0, 17.5, 1.12);
					Fov = 38.f;
				}
				else if (PitchStripCamAngle == 1)
				{
					Eye = ToUE(-Side * 1.1, 11.4, 1.45);
					Look = ToUE(0.0, 17.4, 1.14);
					Fov = 35.f;
				}
				else if (PitchStripCamAngle == 2)
				{
					Eye = ToUE(Side * 5.2, 17.5, 1.35);
					Look = ToUE(0.0, 17.5, 1.12);
					Fov = 38.f;
				}
				else
				{
					Eye = ToUE(-Side * 0.4, 17.5, 5.20);
					Look = ToUE(0.0, 17.5, 1.00);
					Fov = 40.f;
				}
				Camera->SetActorLocationAndRotation(Eye, (Look - Eye).Rotation());
				Camera->GetCameraComponent()->SetFieldOfView(Fov);
				ShownCam = -1;
			}
			else if (bSwingLineup && !bReset && SwingStripKind >= 0 && SwingStripCamAngle == 4)
			{
				SetPitchCamera();
				Camera->SetActorRotation((CamLook - Camera->GetActorLocation()).Rotation());
			}
			else if (bSwingStrip && !bReset && SwingStripKind >= 0)
			{
				// Four angles on the batter, wider than -BbSwingViewer to include feet and barrel: 0 open side, 1 pitcher's view,
				// 2 behind the catcher, 3 overhead.
				const double Side = BatNote.bLeftBox ? 1.0 : -1.0;
				FVector Eye, Look;
				float Fov = 58.f;
				if (SwingStripCamAngle == 0)
				{
					Eye = ToUE(-Side * 3.55, 0.30, 1.12);
					Look = ToUE(BatNote.Spot.X * 0.65, BatNote.Spot.Y + 0.14, 0.96);
					Fov = 58.f;
				}
				else if (SwingStripCamAngle == 1)
				{
					Eye = ToUE(-Side * 0.85, 4.90, 1.32);
					Look = ToUE(BatNote.Spot.X * 0.55, BatNote.Spot.Y + 0.10, 0.96);
					Fov = 52.f;
				}
				else if (SwingStripCamAngle == 2)
				{
					Eye = ToUE(BatNote.Spot.X * 0.80, -4.55, 1.65);
					Look = ToUE(BatNote.Spot.X * 0.50, BatNote.Spot.Y + 0.18, 0.96);
					Fov = 60.f;
				}
				else
				{
					Eye = ToUE(BatNote.Spot.X - Side * 0.45, BatNote.Spot.Y - 0.25, 4.30);
					Look = ToUE(BatNote.Spot.X * 0.55, BatNote.Spot.Y + 0.18, 0.90);
					Fov = 58.f;
				}
				Camera->SetActorLocationAndRotation(Eye, (Look - Eye).Rotation());
				Camera->GetCameraComponent()->SetFieldOfView(Fov);
				ShownCam = -1;
			}
			else if (bMotionShots && !bReset && MotionStrip >= 3 && MotionStrip <= 5)
			{
				// The batter: from across the plate, in front of him (a ball hit, a pitch taken);
				// from the mound's side of him (a swing and a miss).
				const double Side = BatNote.bLeftBox ? 1.0 : -1.0;
				const FVector Eye = MotionStrip == 4 ? ToUE(-Side * 1.3, 5.2, 1.5) : ToUE(-Side * 3.4, 0.9, 1.25);
				const FVector Look = ToUE(BatNote.Spot.X * (MotionStrip == 4 ? 0.7 : 1.0), BatNote.Spot.Y, MotionStrip == 4 ? 0.85 : 1.0);
				Camera->SetActorLocationAndRotation(Eye, (Look - Eye).Rotation());
				Camera->GetCameraComponent()->SetFieldOfView(MotionStrip == 4 ? 36.f : 48.f);
				ShownCam = -1;
			}
			else if (bMotionShots && !bReset && MotionStrip >= 6 && Catches.IsValidIndex(StripCatch))
			{
				// The field. The camera goes with the man, 6 m off: in front of him and a little
				// to his glove side until he has the ball (so the glove shows), then on the side
				// his chest turns to as he throws.
				const FCatchNote& Cn = Catches[StripCatch];
				FVector Feet = FVector(Cn.At.X, Cn.At.Y, 0.0);
				for (uint32 I = 0; I < Frame.n_actors; ++I)
				{
					if (Frame.actors[I].agent == Cn.Agent)
					{
						Feet = ToUE(Frame.actors[I].pos);
					}
				}
				const double Side = Sim->ThrowsLeft(Cn.Agent) ? -1.0 : 1.0;
				FVector Eye;
				if (MotionStrip == 6 && Throws.IsValidIndex(StripThrow) && PlayTime > Cn.T + 0.1f)
				{
					const FVector Line = FRotator(0.f, Throws[StripThrow].Yaw, 0.f).Vector();
					Eye = Feet + FVector(-Line.Y, Line.X, 0.0) * (600.0 * Side) + Line * 120.0 + FVector(0.0, 0.0, 140.0);
				}
				else
				{
					// Where the ball comes from: along its line if that has any length on the
					// ground (a throw, a grounder), else from the plate (a fly).
					FVector Line = (Cn.At - Cn.Prev).GetSafeNormal2D();
					if ((Cn.At - Cn.Prev).Size2D() < 0.3 * (Cn.At - Cn.Prev).Size())
					{
						Line = (Feet - ToUE(0.0, 0.0, 0.0)).GetSafeNormal2D();
					}
					Eye = Feet - Line * 500.0 - FVector(-Line.Y, Line.X, 0.0) * (330.0 * Side) + FVector(0.0, 0.0, 150.0);
				}
				const FVector Look = Feet + FVector(0.0, 0.0, 105.0);
				Camera->SetActorLocationAndRotation(Eye, (Look - Eye).Rotation());
				Camera->GetCameraComponent()->SetFieldOfView(40.f);
				ShownCam = -1;
			}
			else if (bMotionShots && !bReset && MotionStrip >= 0)
			{
				// Beside the pitcher (the third-base side, which a right-hander's chest faces),
				// then from the plate, then beside the catcher, away from the batter.
				FVector Eye = ToUE(-7.5, 17.4, 1.5), Look = ToUE(0.0, 17.2, 1.05);
				float Fov = 34.f;
				if (Current.Info.play_index == 2)
				{
					Eye = ToUE(0.9, 8.6, 1.3);
					Look = ToUE(0.0, 16.9, 0.95);
					Fov = 26.f;
				}
				else if (Current.Info.play_index == 3)
				{
					float BatterX = 1.f;
					for (uint32 I = 0; I < Frame.n_actors; ++I)
					{
						if ((Frame.actors[I].agent & 0x80) == 0 && FMath::Abs(Frame.actors[I].pos[1]) < 1.5f)
						{
							BatterX = Frame.actors[I].pos[0];
						}
					}
					Eye = ToUE(BatterX > 0.f ? -2.4 : 2.4, 1.5, 1.1);
					Look = ToUE(0.0, -1.5, 0.6);
					Fov = 42.f;
				}
				Camera->SetActorLocationAndRotation(Eye, (Look - Eye).Rotation());
				Camera->GetCameraComponent()->SetFieldOfView(Fov);
				ShownCam = -1;
			}
			// -BbSlideShots: the camera beside the bag from a little before he slides.
			if (!bReset && Slides.IsValidIndex(ShotSlide) && PlayTime > Slides[ShotSlide].T - 1.f)
			{
				const FSlideNote& N = Slides[ShotSlide];
				const FVector Dir = FRotator(0.f, N.Yaw, 0.f).Vector();
				const FVector Eye = N.At - Dir * 120.f + FVector(-Dir.Y, Dir.X, 0.f) * 520.f + FVector(0, 0, 170.f);
				Camera->SetActorLocationAndRotation(Eye, (N.At - Dir * 60.f + FVector(0, 0, 60.f) - Eye).Rotation());
				Camera->GetCameraComponent()->SetFieldOfView(50.f);
				ShownCam = -1;
			}
			// -BbDiveShots: the camera on the diver, from his side, from a little before he goes.
			if (!bReset && ShotDiver >= 0 && PlayTime > ShotDiveFrom - 0.7f && PlayTime < ShotDiveFrom + 2.5f)
			{
				for (uint32 I = 0; I < Frame.n_actors; ++I)
				{
					if (Frame.actors[I].agent == ShotDiver)
					{
						const FVector P = ToUE(Frame.actors[I].pos);
						const FVector Dir = FRotator(0.f, ShotDiveYaw, 0.f).Vector();
						const FVector Eye = P + FVector(-Dir.Y, Dir.X, 0.f) * 560.f + Dir * 60.f + FVector(0, 0, 170.f);
						Camera->SetActorLocationAndRotation(Eye, (P + Dir * 30.f + FVector(0, 0, 50.f) - Eye).Rotation());
						Camera->GetCameraComponent()->SetFieldOfView(50.f);
						ShownCam = -1;
					}
				}
			}
			// -BbFielderShots: the camera on that man, the side asked for.
			if (!bReset && FielderShotAgent >= 0 && PlayTime >= FielderShotFrom - 0.5f && PlayTime <= FielderShotTo + 0.5f)
			{
				for (uint32 I = 0; I < Frame.n_actors; ++I)
				{
					if (Frame.actors[I].agent == FielderShotAgent)
					{
						// Follow the drawn motion on a slide or a pitching stride.
						// Both move beyond the recorded actor's position.
						const bool bRunner = (FielderShotAgent & 0x80) == 0;
						const bool bTrack = bRunner || (FielderShotAgent & 0xff) == 0x81;
						const FVector P = bTrack && Figures.IsValidIndex(I) ? Figures[I]->GetActorLocation() : ToUE(Frame.actors[I].pos);
						// Out is away from home plate; the sides are about that line.
						const FVector Out = FVector(P.X, P.Y, 0.0).GetSafeNormal();
						const FVector Right(Out.Y, -Out.X, 0.0);
						const FVector Dir = FielderShotSide == 0 ? -Out : FielderShotSide == 1 ? Right : FielderShotSide == 2 ? -Right : Out;
						// Angles 4 through 6 follow the ball for pocket and grip checks.
						const bool bDetail = FielderShotSide >= 4 && FielderShotSide <= 6;
						const FVector Look = bDetail ? Ball->GetActorLocation() : P + FVector(0, 0, bRunner ? 80.f : 100.f);
						const FVector DetailOffset = FielderShotSide == 6 ? -Out * 116 + FVector(0, 0, 24)
							: Right * (FielderShotSide == 4 ? 100 : -100) - Out * 60 + FVector(0, 0, 32);
						const FVector Eye = bDetail ? Look + DetailOffset
							: P + Dir * (bTrack ? 825.f : 650.f) + FVector(0, 0, bRunner ? 185.f : 130.f);
						Camera->SetActorLocationAndRotation(Eye, (Look - Eye).Rotation());
						Camera->GetCameraComponent()->SetFieldOfView(bDetail ? 29.f : 40.f);
						ShownCam = -1;
					}
				}
			}
			// Both the ribbon and the shadow need this frame's camera.
			UpdateBallTrail(BallAt, bFree ? FlightStart : -1.f);
			PlaceBallShadow(Frame, bBallShown);
		}
		if (ABbHUD* Hud = GetWorld()->GetFirstPlayerController() ? Cast<ABbHUD>(GetWorld()->GetFirstPlayerController()->GetHUD()) : nullptr)
		{
			const BbPlayInfo& In = Current.Info;
			// The home-run card: up as the camera cuts to the trot, fading in over 0.4 s, down
			// as the reset begins.
			Hud->HomeRunName = HrName;
			Hud->HomeRunLine = HrLine;
			Hud->HomeRunKind = HrKind;
			Hud->HomeRunSide = Before.top ? 0 : 1;
			Hud->HomeRunAlpha = bHomeRunCut && !bReset ? FMath::Clamp((PlayTime - HrCutAt) / 0.4f, 0.f, 1.f) : 0.f;
			// The call appears when a viewer would know it: at the umpire's call if the pitch
			// was not hit, at the end of the play if it was (the sim says when: call_s), and
			// never before the umpire has signalled the last out (strike three).
			const float LastCall = In.n_calls > 0 ? In.calls[In.n_calls - 1].t_s : 0.f;
			const bool bKnown = PlayTime >= FMath::Max(In.call_s, LastCall);
			Hud->Call = bKnown ? FString(UTF8_TO_TCHAR(In.summary)) : FString();
			// Outs, though, are called by the umpire as they happen (the sim times each
			// signal: at once on a close play, within a second on a routine one).
			int32 Called = 0;
			while (Called < (int32)In.n_calls && PlayTime >= In.calls[Called].t_s)
			{
				++Called;
			}
			Hud->Umpire.Reset();
			if (Called > 0 && PlayTime < In.calls[Called - 1].t_s + UmpireShowS)
			{
				const BbCall& C = In.calls[Called - 1];
				static const TCHAR* Where[5] = { TEXT(""), TEXT(" at first"), TEXT(" at second"), TEXT(" at third"), TEXT(" at home") };
				// Base 0 is the batter retired at the plate: a caught ball, or strike three.
				const TCHAR* At = C.base == 0 ? (In.exit_velocity_mps > 0.f ? TEXT(", caught") : TEXT("")) : Where[FMath::Min<int32>(C.base, 4)];
				// Emphasis for a bang-bang play in the field, not for strike three.
				Hud->bUmpireClose = C.margin_s <= CloseCallS && !(C.base == 0 && In.exit_velocity_mps <= 0.f);
				Hud->Umpire = FString::Printf(TEXT("OUT%s%s"), Hud->bUmpireClose ? TEXT("!") : TEXT(""), At);
				if (Called > CallsLogged)
				{
					// For unattended checks: when each call went up, to aim screenshots at it.
					UE_LOG(LogBb, Display, TEXT("BB_CALL wall=%.2f play=%u t=%.2f margin=%.2f %s"), Wall, In.play_index, PlayTime, C.margin_s, *Hud->Umpire);
					CallsLogged = Called;
				}
			}
			static const TCHAR* CamNames[5] = { TEXT("broadcast"), TEXT("behind home"), TEXT("overhead"), TEXT("batter side"), TEXT("batter overhead") };
			if (bSwingViewer)
			{
				static const TCHAR* AngleNames[4] = { TEXT("1: Open Side"), TEXT("2: Pitcher View"), TEXT("3: Behind Catcher"), TEXT("4: Overhead") };
				const TCHAR* KindStr = !BatNote.bSwing ? TEXT("TAKE")
					: (In.contact_s >= 0.f ? TEXT("CONTACT") : (BatNote.PeakTurnDeg < 65.f ? TEXT("CHECK SWING") : TEXT("WHIFF")));
				const int32 Ms = FMath::RoundToInt(PlayTime * 1000.f);
				const FString MsStr = Ms >= 0 ? FString::Printf(TEXT("+%03d ms"), Ms) : FString::Printf(TEXT("-%03d ms"), -Ms);
				Hud->Replay = FString::Printf(TEXT("SWING VIEWER  |  %s  |  t = %s  |  %.2fx%s  |  Play #%u (%s %s)  |  %s  |  %s"),
					AngleNames[FMath::Clamp(SwingViewerAngle, 0, 3)],
					*MsStr,
					Speed,
					bPaused ? TEXT(" [PAUSED]") : TEXT(""),
					In.play_index,
					BatNote.bLeftBox ? TEXT("LHB") : TEXT("RHB"),
					KindStr, BatNote.Style.Name,
					bSwingViewerTakes ? TEXT("SWINGS + TAKES") : TEXT("SWINGS ONLY"));
				Hud->HomeRunAlpha = 0.f;
				Hud->SavedCommentTitle.Reset();
				Hud->SavedComment.Reset();
				Hud->SavedErrorTitle.Reset();
				Hud->SavedErrorBody.Reset();
				Hud->SavedWarning.Reset();
				Hud->Footer = TEXT("1-4/C: camera   Space: pause   Left/Right: +-10ms   Down/Up: +-50ms   -/=: speed   N/P: next/prev   L: restart   T: takes   Z: zone   Q: quit");
			}
			else if (bSavedPlay)
			{
				FString CommitTag = SavedPlay.Commit.IsEmpty() ? TEXT("unknown") : SavedPlay.Commit;
				if (SavedPlay.bCommitInferred)
				{
					CommitTag += TEXT(" (inferred)");
				}
				Hud->Replay = SavedPlay.What.SavedTag(CommitTag);
				Hud->SavedCommentTitle = SavedPlay.Saved.IsEmpty() ? FString(TEXT("COMMENT")) : FString::Printf(TEXT("COMMENT  (%s)"), *SavedPlay.Saved);
				Hud->SavedComment = SavedPlay.Comment.IsEmpty() ? FString(TEXT("(no comment)")) : SavedPlay.Comment;
				Hud->SavedErrorTitle.Reset();
				Hud->SavedErrorBody.Reset();
				Hud->SavedWarning = SavedWarning;
				Hud->Footer = FString::Printf(TEXT("Space: %s    Speed %.2fx: 1-5 for 1/2/4/6/10x, - / = by 0.25x    R: replay    C: camera (%s)    Z: zone    Q: quit"), bPaused ? TEXT("paused") : TEXT("pause"), Speed, CamNames[CameraMode]);
			}
			else
			{
				Hud->Replay = bReplay ? FString::Printf(TEXT("REPLAY    seed %llu    play %u"), SeedShown, Current.Info.play_index) : LeagueMatch;
				Hud->SavedCommentTitle.Reset();
				Hud->SavedComment.Reset();
				Hud->SavedErrorTitle.Reset();
				Hud->SavedErrorBody.Reset();
				Hud->SavedWarning.Reset();
				Hud->Footer = FString::Printf(TEXT("Space: %s    Speed %.2fx: 1-5 for 1/2/4/6/10x, - / = by 0.25x    Enter: %s    R / F: replay    S: save play    C: camera (%s)    Z: zone    Q: quit"), bPaused ? TEXT("paused") : TEXT("pause"), Speed, bRush ? TEXT("skipping") : TEXT("next pitch"), CamNames[CameraMode]);
				if (!LeagueMatch.IsEmpty())
				{
					Hud->Footer.ReplaceInline(TEXT("Q: quit"), TEXT("Q: front office"));
					if (bReplay) Hud->Replay = TEXT("REPLAY    ") + LeagueMatch;
				}
			}
			Hud->Notice = Wall < SavedUntil ? SavedNote : FString();
			// The outs on the board are the ones called so far. Runs, count and bases change
			// when the play is known. A play that ends the half inning leaves it on the board,
			// at three outs, until the next pitch (BeginPlayback).
			{
				const BbPlayInfo& Src = bKnown ? In : Before;
				const bool bHalfOver = In.inning != Before.inning || In.top != Before.top;
				const BbPlayInfo& Half = bHalfOver ? Before : Src;
				const int32 Outs = FMath::Min<int32>(Before.outs + Called, 3);
				FBbBugInfo& Bug = Hud->Bug;
				Bug.bValid = true;
				Bug.Runs[0] = Src.away_runs;
				Bug.Runs[1] = Src.home_runs;
				Bug.Inning = Half.inning;
				Bug.bTop = Half.top != 0;
				Bug.Outs = Outs;
				Bug.Balls = bHalfOver && bKnown ? 0 : Src.balls;
				Bug.Strikes = bHalfOver && bKnown ? 0 : Src.strikes;
				Bug.Bases = Src.bases;
				// The base map follows the runners in the timeline at the playback clock (owner,
				// 2026-11-21): a dot for each, a base lit while one is at it. Its end is the
				// sim's result, so there is no jump when the play is known.
				Bug.Dots.Reset();
				if (bHave && Sim)
				{
					BbBaseMap::FMap Map;
					BbBaseMap::Read(Frame, Sim->Park(), In, Before.bases & 7, Before.outs, T, Map);
					Bug.Bases = Map.Lit;
					for (const BbBaseMap::FDot& D : Map.Dots)
					{
						Bug.Dots.Add(D.At);
					}
				}
				// The board in the outfield shows the same, with the line score read from the
				// sim's log once a pitch.
				const uint32 Through = In.play_index + (bKnown ? 1u : 0u);
				// The same pitch count can bracket a pickoff.
				const bool bBeforePitch = !bKnown;
				if (!bSavedPlay && Sim && (BoardThrough != Through || bBoardBeforePitch != bBeforePitch))
				{
					bBoardBeforePitch = bBeforePitch;
					bBoardValid = Sim->BoxScore(Through, BoardBox, bBoardBeforePitch);
					BoardThrough = Through;
					// The between-innings card shows this line score too (hud.md step 4).
					Hud->LineBox = BoardBox;
					// The card shows the half just played (the board before the last play).
					BbHud::TrimUnplayed(Hud->LineBox, Before.inning, Before.top != 0);
					Hud->bLineBox = bBoardValid;
				}

				Bug.Pitcher.Reset();
				Bug.Batter.Reset();
				Bug.BatterToday.Reset();
				Bug.Pitches = -1;
				if (bSavedPlay || !bBoardValid)
				{
					// Without a live box, show the recorded identities alone.
					const int32 Fielding = Half.top ? 1 : 0;
					if (const BbPlayer* P = Sim->Player(static_cast<uint16>((Fielding << 8) | 0x81)))
					{
						Bug.Pitcher = FString(UTF8_TO_TCHAR(P->family)).ToUpper();
						Bug.PitcherNumber = P->number;
					}
					if (const BbPlayer* B = Sim->Player(In.batter))
					{
						Bug.Batter = FString(UTF8_TO_TCHAR(B->family)).ToUpper();
						Bug.BatterNumber = B->number;
						Bug.BatterPosition = BbHud::PositionCode(B->field_agent == MAX_uint16 && B->position != 10 ? 11 : B->position);
					}
				}
				if (bSavedPlay)
				{
					// The board as the save recorded it, every tick (the park repaints only on a
					// change): the outs go up with the umpire's call, the runs and hits with the result.
					BbBoxScore SavedBox{};
					bool bSavedHits = false;
					SavedBoard(bKnown, Src, Half.inning, SavedBox, bSavedHits);
					Park->ShowBoard(SavedBox, Half.inning, Half.top != 0, Bug.Balls, Bug.Strikes, Outs, bSavedHits);
				}
				else if (bBoardValid)
				{
					Bug.SetMatchup(Current, BoardBox, PlayTime >= 0.f, bKnown);
					Park->ShowBoard(BoardBox, Half.inning, Half.top != 0, Bug.Balls, Bug.Strikes, Outs);
				}
			}
			const float Mph = In.release_speed_mps * 2.23694f;
			// Contact measurements only once the bat has met the ball: before that they would
			// say he is going to swing and hit it.
			// The pitch's speed and type once it has reached the plate (or the bat), not
			// before: then the ball off the bat once it is hit.
			static const TCHAR* Types[] = { TEXT(""), TEXT("Four-seam"), TEXT("Sinker"), TEXT("Cutter"), TEXT("Slider"), TEXT("Sweeper"), TEXT("Slurve"), TEXT("Curveball"), TEXT("Knuckle curve"), TEXT("Changeup"), TEXT("Splitter") };
			const TCHAR* Type = In.pitch_type <= 10 ? Types[In.pitch_type] : TEXT("");
			const float Arrived = In.contact_s >= 0.f ? In.contact_s : In.call_s - 0.2f;
			if (PlayTime < Arrived)
			{
				Hud->PitchLine.Reset();
			}
			else if (In.exit_velocity_mps > 0.f && In.contact_s >= 0.f)
			{
				Hud->PitchLine = FString::Printf(TEXT("%.0f mph %s    Off the bat %.0f mph, %.0f deg"), Mph, Type, In.exit_velocity_mps * 2.23694f, FMath::RadiansToDegrees(In.launch_angle_rad));
			}
			else
			{
				Hud->PitchLine = FString::Printf(TEXT("%.0f mph %s"), Mph, Type);
			}
			// The strike-zone box (hud.md step 3): this batter's zone, and the pitches of
			// this at-bat. The ones before this pitch are the plays just before it in the
			// history with the same batter (his id carries his side, and nobody bats twice
			// running); this one goes in when it reaches the plate.
			{
				FBbZoneInfo& Zone = Hud->Zone;
				Zone.bValid = In.zone_top_m > In.zone_bottom_m;
				Zone.Bottom = In.zone_bottom_m;
				Zone.Top = In.zone_top_m;
				Zone.HalfWidth = In.zone_half_width_m;
				Zone.Marks.Reset();
				auto Mark = [&Zone](const BbPlayInfo& P)
				{
					if (P.plate_crossed)
					{
						Zone.Marks.Add({ P.plate_x_m, P.plate_z_m, P.pitch_call });
					}
				};
				int32 First = bReplay ? ReplayIdx : History.Num();
				while (First > 0 && History[First - 1].Play.Info.batter == In.batter)
				{
					--First;
				}
				for (int32 I = First; I < (bReplay ? ReplayIdx : History.Num()); ++I)
				{
					Mark(History[I].Play.Info);
				}
				if (PlayTime >= Arrived)
				{
					Mark(In);
				}
				Hud->bZoneShown = bZoneOn;
			}
		}
		// What this tick drew, for the save dialog (before any handoff below replaces Current).
		Presented.bValid = true;
		Presented.Blob = Current.Blob;
		Presented.Len = Current.Len;
		Presented.Info = Current.Info;
		Presented.Before = Before;
		if (bSwingViewer)
		{
			// Swing-only review studio: skip takes / advance immediately without walk-back resets,
			// and loop the active swing cleanly from stance (-0.35 s) through follow-through.
			if (bSwingViewerAdvance && !bGameOver)
			{
				if (bPending && Pending.IsReady())
				{
					FBbPlay Next = Pending.Get();
					bPending = false;
					BeginPlayback(MoveTemp(Next));
					if (!bGameOver)
					{
						RequestNext();
					}
				}
			}
			else if (!bPaused && PlayTime >= SwingViewerEndT())
			{
				PlayTime = -0.35f;
				BatLook = FVector::ZeroVector;
			}
		}
		else if (bSavedPlay)
		{
			// Single recorded play: hold at the end until R restarts or Q quits.
		}
		else if (bSaveOpen)
		{
			// The save dialog is open: the screen stays on the play being saved.
		}
		else if (bReplay && ReplayIdx >= History.Num() && PlayTime >= Current.Info.duration_s)
		{
			// The replay has run through the live pitch: the game carries on.
			bReplay = false;
			UE_LOG(LogBb, Display, TEXT("BB_REPLAY end play=%u"), Current.Info.play_index);
		}
		// A planned return belongs to this pitch. StartReset deliberately
		// skips its own throw in that case, so never cut this one short.
		const float ResetAt = Return.ResetAt(Current.Info.duration_s + HoldAfter, bReplay);
		if (bSwingViewer || (bSwingStrip && SwingStripKind >= 0))
		{
			// Hold the pitch until all four views of the last sample are captured.
			// Handoff and looping handled above; never run walk-back resets in swing-viewer mode.
		}
		else if (bReplay && ReplayIdx < History.Num())
		{
			// A replayed pitch runs straight on into the next one.
			if (PlayTime >= ResetAt)
			{
				ShowReplay(ReplayIdx + 1);
			}
		}
		else if (bReset)
		{
			if (ResetTime >= ResetDuration)
			{
				if (ResetThrower >= 0 && Figures.Num() > 0)
				{
					ResetThrowFirstClip >= 0.f ? ++ThrowsShown : ++ThrowsMissed;
					if (bStagingLog)
					{
						UE_LOG(LogBb, Display, TEXT("BB_THROW play=%u agent=0x%03x release=%.3f staged=1 first_clip=%.3f%s"), NextPlay.Info.play_index, Movers[ResetThrower].Agent, ResetThrowAt, ResetThrowFirstClip, ResetThrowFirstClip >= 0.f ? TEXT("") : TEXT(" MISSED"));
					}
				}
				bReset = false;
				bSideCutPlanned = false;
				bSideCardOn = false;
				if (APlayerController* PC = GetWorld()->GetFirstPlayerController())
				{
					if (PC->PlayerCameraManager)
					{
						PC->PlayerCameraManager->SetManualCameraFade(0.f, FLinearColor::Black, false);
					}
					if (ABbHUD* CardHud = Cast<ABbHUD>(PC->GetHUD()))
					{
						CardHud->CardAlpha = 0.f;
						CardHud->Card.Reset();
					}
				}
				BeginPlayback(MoveTemp(NextPlay));
				NextPlay = FBbPlay();
			}
		}
		else if (PlayTime >= ResetAt && NextPlay.bValid && !bSaveOpen)
		{
			// The next pitch was already in hand when a replay began: stage the walk to it again.
			if (!bFoulOut && StartReset(NextPlay))
			{
				bReset = true;
				ResetTime = 0.f;
			}
			else
			{
				BeginPlayback(MoveTemp(NextPlay));
				NextPlay = FBbPlay();
			}
		}
		else if (PlayTime >= ResetAt && bPending && Pending.IsReady() && !bSaveOpen)
		{
			FBbPlay Next = Pending.Get();
			bPending = false;
			if (Next.bValid && !bFoulOut && StartReset(Next))
			{
				// The next pitch waits while everyone gets back into place.
				NextPlay = MoveTemp(Next);
				bReset = true;
				ResetTime = 0.f;
				RequestNext();
			}
			else
			{
				BeginPlayback(MoveTemp(Next));
				if (!bGameOver)
				{
					RequestNext();
				}
			}
		}
	}

	// Unattended checks: screenshots at intervals, or a timed frame-rate measurement.
	if (ShotsLeft > 0 && Wall >= NextShot)
	{
		const FString Name = FPaths::Combine(FPaths::ProjectSavedDir(), TEXT("Shots"), FString::Printf(TEXT("shot_%02d.png"), ShotIndex++));
		FScreenshotRequest::RequestScreenshot(Name, true, false);
		NextShot += ShotEvery;
		if (--ShotsLeft == 0)
		{
			BenchSeconds = FMath::Max(BenchSeconds, (float)Wall + 2.f);
		}
	}
	// -BbParkShots: the camera goes round the park's fixed spots, a picture from each.
	if (ParkShot >= 0 && Sim && Wall >= ParkShotsAt)
	{
		const TArray<FBbParkSpot> Spots = ABbPark::Spots(Sim->Park());
		if (ParkShot >= Spots.Num())
		{
			if (Wall >= ParkShotSince + 1.0)
			{
				Finish();
			}
		}
		else
		{
			const FBbParkSpot& Spot = Spots[ParkShot];
			Camera->SetActorLocationAndRotation(Spot.Eye, Spot.Look);
			Camera->GetCameraComponent()->SetFieldOfView(Spot.Fov);
			ShownCam = -1;
			if (ParkShotSince == 0.0)
			{
				ParkShotSince = Wall;
			}
			if (!bParkShotAsked && Wall >= ParkShotSince + 1.0)
			{
				FScreenshotRequest::RequestScreenshot(FPaths::Combine(FPaths::ProjectSavedDir(), TEXT("Shots"), FString::Printf(TEXT("park_%d_%s.png"), ParkShot + 1, Spot.Name)), false, false);
				bParkShotAsked = true;
			}
			else if (bParkShotAsked && Wall >= ParkShotSince + 1.5)
			{
				++ParkShot;
				ParkShotSince = Wall;
				bParkShotAsked = false;
			}
		}
	}
	// -BbCrewShots: the crew alone, each arrangement held a while and photographed.
	if (CrewShot >= 0 && Wall >= 8.0)
	{
		static const TCHAR* const Names[11] = { TEXT("plate_set"), TEXT("strike"), TEXT("out"), TEXT("safe"), TEXT("foul"), TEXT("base_set"), TEXT("coach"),
			TEXT("bench_home"), TEXT("bench_away"), TEXT("all"), TEXT("fair") };
		if (ParkShotSince == 0.0)
		{
			ArrangeCrewShot(CrewShot);
			ParkShotSince = Wall;
		}
		CrewShotTick.Dt = DeltaSeconds;
		Crew->Tick(CrewShotTick);
		if (!bParkShotAsked && Wall >= ParkShotSince + 1.5)
		{
			FScreenshotRequest::RequestScreenshot(FPaths::Combine(FPaths::ProjectSavedDir(), TEXT("Shots"), FString::Printf(TEXT("crew_%02d_%s.png"), CrewShot + 1, Names[CrewShot])), false, false);
			bParkShotAsked = true;
		}
		else if (bParkShotAsked && Wall >= ParkShotSince + 2.0)
		{
			bParkShotAsked = false;
			ParkShotSince = 0.0;
			if (++CrewShot == 11)
			{
				CrewShot = -1;
				Finish();
			}
		}
	}
	// -BbFigureShots: each arrangement of figures stands a second, is photographed, and
	// gives way to the next.
	if (FigureShot >= 0 && Wall >= 8.0)
	{
		static const TCHAR* const Names[9] = { TEXT("away_front"), TEXT("home_front"), TEXT("away_back"), TEXT("home_back"), TEXT("turn"), TEXT("turn_mirrored"),
			TEXT("kit_field"), TEXT("kit_field_mirrored_back"), TEXT("kit_bat") };
		if (ParkShotSince == 0.0)
		{
			ArrangeFigureShot(FigureShot);
			ParkShotSince = Wall;
		}
		if (!bParkShotAsked && Wall >= ParkShotSince + 1.0)
		{
			FScreenshotRequest::RequestScreenshot(FPaths::Combine(FPaths::ProjectSavedDir(), TEXT("Shots"), FString::Printf(TEXT("figure_%d_%s.png"), FigureShot + 1, Names[FigureShot])), false, false);
			bParkShotAsked = true;
		}
		else if (bParkShotAsked && Wall >= ParkShotSince + 1.5)
		{
			bParkShotAsked = false;
			ParkShotSince = 0.0;
			if (++FigureShot == 9)
			{
				FigureShot = -1;
				Finish();
			}
		}
	}
	UpdateBoxScreen(DeltaSeconds, bTabHeld);
	// A game that has ended leaves the final box up: an unattended run waits for it to settle
	// (BoxHoldS) before it quits; a player quits with Esc or Q.
	const bool bBoxSettled = !bBoxFinal || BoxFinalTime >= BoxHoldS;
	if ((BenchSeconds > 0.f && Wall >= BenchSeconds) || (bGameOver && bBoxSettled && (bSwingStrip || ShotsLeft > 0 || BenchSeconds > 0.f)))
	{
		Finish();
	}
	if (bBoxFinalShot && Wall >= BoxShotWall + 1.5f)
	{
		Finish();
	}
}

void ABbDirector::RefreshBox(uint32 Through, bool bBeforePitch)
{
	if (!Sim || (bBoxValid && BoxThrough == Through && bBoxBeforePitch == bBeforePitch))
	{
		return;
	}
	bBoxValid = Sim->BoxScore(Through, Box, bBeforePitch);
	bBoxBeforePitch = bBeforePitch;
	BoxThrough = Through;
	if (!bBoxValid)
	{
		UE_LOG(LogBb, Warning, TEXT("No box score from the sim library"));
	}
}

void ABbDirector::BoxTitles(FString& Title, FString& Subtitle) const
{
	// The clubs by nickname, as on the bug; at the end the winner comes first.
	const int32 Runs[2] = { Box.teams[0].totals.r, Box.teams[1].totals.r };
	const int32 First = Box.is_final && Runs[1] > Runs[0] ? 1 : 0;
	const auto* Hud = Cast<ABbHUD>(GetWorld()->GetFirstPlayerController()->GetHUD());
	auto Club = [Hud](int Side) { return Hud && !Hud->LeagueAbbr[Side].IsEmpty() ? *Hud->LeagueAbbr[Side] : *BbLook::Clubs[Side].Name; };
	Title = FString::Printf(TEXT("%s %d, %s %d"), Club(First), Runs[First], Club(1 - First), Runs[1 - First]);
	if (Box.is_final)
	{
		Subtitle = Box.innings == 9 ? FString(TEXT("FINAL")) : FString::Printf(TEXT("FINAL  -  %d INNINGS"), Box.innings);
	}
	else
	{
		Subtitle = TEXT("GAME IN PROGRESS");
	}
}

void ABbDirector::UpdateBoxScreen(float DeltaSeconds, bool bTabHeld)
{
	APlayerController* PC = GetWorld()->GetFirstPlayerController();
	ABbHUD* Hud = PC ? Cast<ABbHUD>(PC->GetHUD()) : nullptr;
	if (!Hud)
	{
		return;
	}
	if (bBoxFinal)
	{
		// Fade to black, then the paper comes up on it. The sim has stopped; nothing else moves.
		BoxFinalTime += DeltaSeconds;
		if (PC->PlayerCameraManager)
		{
			PC->PlayerCameraManager->SetManualCameraFade(FMath::Clamp(BoxFinalTime / BoxFadeS, 0.f, 1.f), FLinearColor::Black, false);
		}
		BoxTitles(Hud->BoxTitle, Hud->BoxSubtitle);
		Hud->Box = Box;
		Hud->bBoxData = bBoxValid;
		Hud->BoxDim = 1.f;
		Hud->BoxAlpha = FMath::Clamp((BoxFinalTime - BoxFadeS * 0.8f) / BoxInS, 0.f, 1.f);
		if (BoxShotAtPlay >= 0 && !bBoxFinalShot && BoxFinalTime >= BoxFadeS + BoxInS + 0.8f)
		{
			FScreenshotRequest::RequestScreenshot(FPaths::Combine(FPaths::ProjectSavedDir(), TEXT("Shots"), TEXT("box_final.png")), true, false);
			bBoxFinalShot = true;
			BoxShotWall = (float)Wall;
		}
		return;
	}
	// Unattended: hold the Tab view once, at pitch BoxShotAtPlay.
	bool bWant = bTabHeld;
	if (BoxShotAtPlay >= 0 && !bBoxMidShot && PlaysShown >= BoxShotAtPlay && !bGameOver)
	{
		bWant = true;
		if (BoxShotWall < 0.f)
		{
			BoxShotWall = (float)Wall;
		}
		else if (Wall >= BoxShotWall + 0.8f)
		{
			FScreenshotRequest::RequestScreenshot(FPaths::Combine(FPaths::ProjectSavedDir(), TEXT("Shots"), TEXT("box_midgame.png")), true, false);
			bBoxMidShot = true;
			BoxShotWall = -1.f;
		}
	}
	bWant = bWant && Current.bValid && Sim && !bSavedPlay;
	BoxPeek = FMath::Clamp(BoxPeek + (bWant ? 1.f : -1.f) * DeltaSeconds / BoxPeekS, 0.f, 1.f);
	if (bWant)
	{
		// The pitches that have played out on screen; the worker is a pitch ahead and the
		// box must not be.
		const bool bBeforeResult = PlayTime < Current.Info.duration_s;
		RefreshBox(Current.Info.play_index + (bBeforeResult ? 0u : 1u), bBeforeResult);
	}
	Hud->BoxAlpha = bBoxValid ? BoxPeek : 0.f;
	Hud->BoxDim = 0.62f;
	if (BoxPeek > 0.f && bBoxValid)
	{
		BoxTitles(Hud->BoxTitle, Hud->BoxSubtitle);
		Hud->Box = Box;
		Hud->bBoxData = true;
	}
	else
	{
		Hud->bBoxData = false;
	}
}

void ABbDirector::Finish()
{
	const FPlatformMemoryStats Mem = FPlatformMemory::GetStats();
	UE_LOG(LogBb, Display, TEXT("BB_RESULT plays=%d frames=%d seconds=%.1f avg_fps=%.1f worst_frame_ms=%.1f used_physical_mb=%llu peak_physical_mb=%llu"),
		PlaysShown, Frames, Wall, Frames / FMath::Max(Wall, 0.001), WorstFrame * 1000.0, Mem.UsedPhysical >> 20, Mem.PeakUsedPhysical >> 20);
	if (bStagingLog)
	{
		// exits_cut counts players removed short of their dugout (should be 0); throws_missed
		// throws whose clip was never drawn.
		int32 Walking = 0;
		for (const FExitSlot& X : Exits)
		{
			Walking += X.bActive ? 1 : 0;
		}
		UE_LOG(LogBb, Display, TEXT("BB_STAGING speed=%.2f exits_arrived=%d exits_rejoined=%d exits_cut=%d exits_walking=%d throws_shown=%d throws_missed=%d mirrored_frames=%d"),
			Speed, ExitsArrived, ExitsRejoined, ExitsCut, Walking, ThrowsShown, ThrowsMissed, MirroredFrames);
	}
	BenchSeconds = 0.f;
	ShotsLeft = 0;
	if (bSwingStrip && !bSwingLineup)
	{
		for (int32 Kind = 0; Kind < 4; ++Kind)
		{
			if (!bSwingStripDone[Kind])
			{
				UE_LOG(LogBb, Warning, TEXT("BB_SWINGSTRIP missing kind=%d"), Kind);
			}
		}
	}
	FPlatformMisc::RequestExit(false);
}

void ABbDirector::EndPlay(const EEndPlayReason::Type Reason)
{
	// Let the worker finish before the library goes away.
	if (bPending)
	{
		FBbPlay P = Pending.Get();
		if (Sim)
		{
			Sim->Release(P);
		}
		bPending = false;
	}
	if (GEngine && GEngine->GameViewport)
	{
		if (SaveDialogLayer.IsValid())
		{
			GEngine->GameViewport->RemoveViewportWidgetContent(SaveDialogLayer.ToSharedRef());
		}
		if (SaveButtonLayer.IsValid())
		{
			GEngine->GameViewport->RemoveViewportWidgetContent(SaveButtonLayer.ToSharedRef());
		}
	}
	SaveDialogLayer.Reset();
	SaveDialog.Reset();
	SaveButtonLayer.Reset();
	if (bReplay)
	{
		// The pitch on screen may be one of the kept ones: release each blob once.
		Current = LivePlay;
	}
	for (FShown& Old : History)
	{
		if (Sim && Old.Play.Blob)
		{
			Sim->Release(Old.Play);
		}
	}
	History.Reset();
	if (Sim && Current.Blob)
	{
		Sim->Release(Current);
	}
	if (Sim && NextPlay.Blob)
	{
		Sim->Release(NextPlay);
	}
	Sim.Reset();
	Super::EndPlay(Reason);
}
