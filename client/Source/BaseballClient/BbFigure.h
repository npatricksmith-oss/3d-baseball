// What a player is made of (docs/player-visuals.md, step 1): shaped pieces riding on the
// bones of the engine's mannequin, which stays as an unseen driver so that every motion
// that moved the mannequin moves the figure. The pieces are generated here in code, as the
// park is; the uniform's colours and the sizes of bodies are in BbLook.h.
#pragma once

#include "CoreMinimal.h"
#include "Animation/SkeletalMeshActor.h"
#include "bb_ffi.h"
#include "BbLook.h"
#include "BbFigure.generated.h"

class UPoseableMeshComponent;
class ABbPark;
class UStaticMesh;
class UStaticMeshComponent;
class UMaterialInstanceDynamic;
class UTexture2D;
class USkeletalMesh;
class UMaterialInterface;

/** What a piece is dressed in. */
enum class EBbCloth : uint8
{
	Jersey,
	Sleeve,
	/** The chest: the jersey with the club's name on the front and the number on the back. */
	Chest,
	Pants,
	Socks,
	Belt,
	Cap,
	Bill,
	Shoe,
	Skin,
	Hair,
	/** The kit (step 2): a hard hat in the cap's colour, the catcher's gear in the club's
	 *  trim, his mask, a glove's leather. */
	Helmet,
	Gear,
	Mask,
	Leather,
};

/** When a piece is worn. */
enum class EBbWear : uint8
{
	Always,
	/** The cap and its bill: off under a helmet. */
	Cap,
	/** The helmet's shell and ear flaps: a batter, a runner, the catcher. */
	Helmet,
	/** The helmet's bill: a batter or runner (the catcher's has none, under the mask). */
	HelmetBill,
	/** Mask, chest protector, shin guards. */
	Catcher,
	/** A glove on the bone of that name's hand. */
	GloveL,
	GloveR,
	LegGuard,
};

/** What a figure is on the field to do, which decides his kit. */
enum class EBbRole : uint8
{
	/** Cap, bare hands. */
	Plain,
	/** Cap and glove. */
	Fielder,
	FirstBaseman,
	/** Helmet, mask, chest protector, shin guards, a larger glove. */
	Catcher,
	/** A batter or runner: helmet, bare hands. */
	Batter,
	Hitter,
	/** The umpire behind the plate: a cap and a mask. */
	PlateUmpire,
};

/** Which optional skin the director requests for an on-field figure. */
enum class EBbBaseModel : uint8 { Legacy, Pitcher, Lineup };

/** One ring of a piece turned about its own axis: where along the axis (cm), its half-widths
 *  across and front to back, and how far its centre sits off the axis toward the front. */
struct FBbRing
{
	double Z, Rx, Ry, Oy;
	double Ox = 0.0;
	// Section orientation for the wires of a cage, laces and fingers.
	FQuat Plane = FQuat::Identity;
};

/** A piece as every figure has it: its mesh, the bone it rides on and where it sits there. */
struct FBbPiece
{
	FName Bone;
	FTransform OnBone;
	EBbCloth Cloth;
	/** Thicker on a heavier man. */
	bool bBuild;
	bool bHand = false;
	int32 Mesh;
	int32 FirstMitt = INDEX_NONE, CatchMitt = INDEX_NONE;
	EBbWear Wear = EBbWear::Always;
};

/** The pieces, paints and jerseys shared by every figure: made once, from the mannequin's
 *  own skeleton, so a piece runs from joint to joint wherever the joints are. */
UCLASS()
class UBbFigureShop : public UObject
{
	GENERATED_BODY()

public:
	/** False (with a warning logged) if the skeleton lacks a bone the figure needs. */
	bool Init(USkeletalMesh* Skeleton, ABbPark* InPark, const BbLook::FBbUniforms& InUniforms);
	const BbLook::FBbClub& Club(int32 Side) const { return Uniforms.Club(Side); }
	const TArray<FBbPiece>& Pieces() const { return Parts; }
	UStaticMesh* MeshOf(const FBbPiece& P, EBbRole Role = EBbRole::Plain, int32 Bend = 0) const
	{
		if (Role == EBbRole::FirstBaseman && P.FirstMitt != INDEX_NONE) return Meshes[P.FirstMitt + Bend];
		if (Role == EBbRole::Catcher && P.CatchMitt != INDEX_NONE) return Meshes[P.CatchMitt + Bend];
		return Meshes[P.Mesh + Bend];
	}
	/** A hand piece closed Step of 8 on a bat handle, to be turned onto the bat by
	 *  ABbFigure::FitBatHands. Step 0 is the open hand. */
	UStaticMesh* BatHandOf(const FBbPiece& P, int32 Step) const
	{
		return Step <= 0 ? Meshes[P.Mesh] : Meshes[P.Mesh + 8 + FMath::Min(Step, 8)];
	}
	/** The paint for a piece of a side's uniform (0 away, 1 home) on a body. */
	UMaterialInstanceDynamic* PaintFor(EBbCloth Cloth, int32 Side, int32 Skin, int32 Hair) const;
	/** The chest's picture: Number 0 leaves the back plain. bMirror: for a figure shown in a
	 *  mirror (a left-hander's motion), painted backwards so that it still reads. */
	UTexture2D* Jersey(int32 Side, int32 Number, bool bMirror);
	UMaterialInstanceDynamic* NewChest(UObject* Outer) const;
	/** The mannequin's standing height, cm: what an actor scale of 1 gives. */
	double StandingCm() const { return Standing; }
	/** The bat, turned on the same lathe: its knob at the origin, BatCm long along Z. */
	UStaticMesh* BatMesh() const { return Bat; }
	UMaterialInstanceDynamic* BatPaint() const { return WoodPaint; }
	static constexpr double BatCm = 86.0;
	/** The shared BASE 05 mesh and cloth (-BbBasePitcher or -BbBaseLineup), loaded with the shop as the level
	 *  starts, so the first pitch does not stop to load them (review of PR 7, P2-2). Null without
	 *  the switch or the imported asset. */
	USkeletalMesh* BasePitcherMesh() const { return BaseMesh; }
	UMaterialInterface* BasePitcherCloth() const { return BaseCloth; }
	UMaterialInterface* BaseLineupCloth() const { return LineupCloth; }

private:
	void LoadBasePitcher();
	UPROPERTY()
	TObjectPtr<USkeletalMesh> BaseMesh;
	UPROPERTY()
	TObjectPtr<UMaterialInterface> BaseCloth;
	UPROPERTY()
	TObjectPtr<UMaterialInterface> LineupCloth;
	UStaticMesh* Lathe(const TArray<FBbRing>& Rings, int32 Sides);

	UPROPERTY()
	TObjectPtr<ABbPark> Park;
	UPROPERTY()
	TArray<TObjectPtr<UStaticMesh>> Meshes;
	/** Club paints: [side][cloth]. */
	UPROPERTY()
	TArray<TObjectPtr<UMaterialInstanceDynamic>> ClubPaints;
	UPROPERTY()
	TArray<TObjectPtr<UMaterialInstanceDynamic>> SkinPaints;
	UPROPERTY()
	TArray<TObjectPtr<UMaterialInstanceDynamic>> HairPaints;
	UPROPERTY()
	TObjectPtr<UMaterialInstanceDynamic> ShoePaint;
	UPROPERTY()
	TObjectPtr<UMaterialInstanceDynamic> BeltPaint;
	UPROPERTY()
	TObjectPtr<UMaterialInstanceDynamic> MaskPaint;
	UPROPERTY()
	TObjectPtr<UMaterialInstanceDynamic> LeatherPaint;
	UPROPERTY()
	TObjectPtr<UMaterialInstanceDynamic> WoodPaint;
	UPROPERTY()
	TObjectPtr<UStaticMesh> Bat;
	UPROPERTY()
	TMap<int32, TObjectPtr<UTexture2D>> Jerseys;
	BbLook::FBbUniforms Uniforms;
	TArray<FBbPiece> Parts;
	double Standing = 180.0;
};

UCLASS()
class ABbFigure : public ASkeletalMeshActor
{
	GENERATED_BODY()

public:
	/** Puts the pieces on the bones and hides the mannequin. */
	void Build(UBbFigureShop* InShop);
	/** Dresses the figure as a player: his club's uniform, his number, and a height, build
	 *  and skin tone that follow from his id (the same every time). Without a player, a
	 *  plain uniform of the side. Does nothing if he is dressed so already. */
	void Dress(const BbPlayer* Player, int32 Side);
	/** His kit for what he is doing (docs/player-visuals.md, step 2). The glove goes on the
	 *  hand he does not throw with, as the viewer sees it, mirror or no mirror. */
	void SetRole(EBbRole InRole);
	void SetGrip(float Glove, float Hand);
	/** The bat is in his hands this frame, world knob and tip; how closed each hand is
	 *  (0 open, 1 round the handle; the bones' left hand is the lower one in his stance). It
	 *  holds until ClearBatHold. Drawn as the BASE 05 lineup he turns each closed hand onto the
	 *  handle once his joints are placed. */
	void SetBatHold(const FVector& Knob, const FVector& Tip, float Low, float High);
	void ClearBatHold() { bBatHold = false; }
	/** Turns each closed hand about its wrist onto the bat set by SetBatHold, and sets it on
	 *  the handle. Runs after his bones finish each frame; callable again at any time. */
	void FitBatHands();
	void SetBaseModel(EBbBaseModel Model);
	/** Drawn as the BASE 05 pitcher now (either opt-in, the asset loaded, on the mound). */
	bool IsBasePitcher() const { return BaseModel == EBbBaseModel::Pitcher; }
	/** The BASE 05 pitcher's delivery this frame: seconds from release and how much of the
	 *  coded delivery is shown (0 when he is not delivering), for his hands (BbBase::DeliveryHands). */
	void SetBaseDelivery(float T, float Weight) { BaseT = T; BaseWeight = Weight; }
	/** The ball is in his hand this frame, put there (world) on the old figure's grip. Drawn
	 *  as the BASE 05 pitcher, he moves it into his own fingers (BbBase::GripOffset) once his
	 *  joints are placed this frame. */
	void NoteBaseBall(const FVector& World, AActor* InBall);
	/** Shown in a mirror across his own facing (a left-hander's motion from a right-handed
	 *  one). The lettering is repainted so that it does not read backwards. */
	void SetMirror(bool bMirror);
	/** Whether his pieces throw shadows. A man under a dugout's roof needs none, and they are
	 *  a good part of what a figure costs to draw. */
	void SetShadows(bool bCast);
	/** Null returns the cage to its original head socket transform. */
	void PlaceMask(const FVector* Center, FQuat Rotation = FQuat::Identity);

private:
	UPROPERTY()
	TObjectPtr<UMaterialInstanceDynamic> BareHandPaint;
	int32 MaskIndex = INDEX_NONE;
	bool bMaskOff = false;
	void Apply();
	void ApplyKit();
	bool WearsHelmet() const { return Role == EBbRole::Catcher || Role == EBbRole::Batter || Role == EBbRole::Hitter; }
	void DressBaseLineup();
	FLinearColor SkinTone;
	UPROPERTY()
	TObjectPtr<UMaterialInstanceDynamic> LineupPaint;
	void SyncBaseSkin();
	bool InitBaseSkin();
	EBbBaseModel BaseModel = EBbBaseModel::Legacy;
	bool bBaseTried = false;
	float BaseCurl = 0.f, BaseClose = 0.f;
	float BaseT = 0.f, BaseWeight = 0.f;
	FVector BaseBall = FVector::ZeroVector;
	bool bBaseBall = false;
	TWeakObjectPtr<AActor> BaseHeldBall;
	UPROPERTY()
	TObjectPtr<UPoseableMeshComponent> BaseSkin;
	TArray<FTransform> BaseBind, DriverBind;
	TArray<int32> DriverIndices;
	void ApplyGrip();
	int32 MittIndex = INDEX_NONE, HandIndex = INDEX_NONE;
	int32 MittBend = 0, HandBend = 0;
	/** The two hand parts (bones' left, right), how far each is closed on the bat and
	 *  whether its transform has been moved off its mount. */
	int32 BatHand[2] = { INDEX_NONE, INDEX_NONE };
	int32 BatStep[2] = { 0, 0 };
	bool bBatMoved[2] = { false, false };
	bool bBatHold = false;
	FVector BatKnobW = FVector::ZeroVector, BatTipW = FVector::ZeroVector;
	float BatClose[2] = { 0.f, 0.f };

	UPROPERTY()
	TObjectPtr<UBbFigureShop> Shop;
	UPROPERTY()
	TArray<TObjectPtr<UStaticMeshComponent>> Parts;
	UPROPERTY()
	TObjectPtr<UMaterialInstanceDynamic> ChestPaint;
	uint32 Dressed = 0;
	int32 Side = 1, Number = 0;
	float Height = 1.f;
	bool bMirrored = false;
	bool bThrowsLeft = false;
	EBbRole Role = EBbRole::Plain;
};
