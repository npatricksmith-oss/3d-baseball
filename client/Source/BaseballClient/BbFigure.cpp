#include "BbFigure.h"
#include "Components/PoseableMeshComponent.h"
#include "BbHand.h"
#include "BbLook.h"
#include "BbPose.h"
#include "BbPark.h"
#include "BbText.h"
#include "Components/SkeletalMeshComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/SkeletalMesh.h"
#include "Engine/StaticMesh.h"
#include "Engine/Texture2D.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "MeshDescription.h"
#include "ReferenceSkeleton.h"
#include "StaticMeshAttributes.h"

DEFINE_LOG_CATEGORY_STATIC(LogBbFigure, Log, All);

namespace
{
	/** Where the bat handle's axis crosses a hand closed on it, in the hand piece's frame
	 *  (X out of the palm, Z toward the knuckles; BbBase's GripPastCm along the forearm). */
	constexpr double BatGripCentreX = 1.6, BatGripCentreZ = 7.0;
	const int32 ClubCloths = 9;
	/** Where a club's paint for a cloth is kept, or -1 if the cloth is not the club's. */
	int32 ClubSlot(EBbCloth C)
	{
		switch (C)
		{
		case EBbCloth::Jersey: return 0;
		case EBbCloth::Pants: return 1;
		case EBbCloth::Socks: return 2;
		case EBbCloth::Cap: return 3;
		case EBbCloth::Bill: return 4;
		case EBbCloth::Chest: return 5;
		case EBbCloth::Helmet: return 6;
		case EBbCloth::Gear: return 7;
		case EBbCloth::Sleeve: return 8;
		default: return -1;
		}
	}

	/** A limb: a round tube from Z0 to Z1 along the axis, R0 thick at the start and R1 at the
	 *  end, each end either rounded off (a joint) or cut flat. */
	TArray<FBbRing> Tube(double Z0, double Z1, double R0, double R1, bool bRound0, bool bRound1)
	{
		TArray<FBbRing> R;
		if (bRound0)
		{
			R.Add({ Z0 - 0.9 * R0, 0, 0, 0 });
			R.Add({ Z0 - 0.62 * R0, 0.70 * R0, 0.70 * R0, 0 });
			R.Add({ Z0 - 0.28 * R0, 0.94 * R0, 0.94 * R0, 0 });
		}
		else
		{
			R.Add({ Z0, 0, 0, 0 });
		}
		R.Add({ Z0, R0, R0, 0 });
		R.Add({ Z1, R1, R1, 0 });
		if (bRound1)
		{
			R.Add({ Z1 + 0.28 * R1, 0.94 * R1, 0.94 * R1, 0 });
			R.Add({ Z1 + 0.62 * R1, 0.70 * R1, 0.70 * R1, 0 });
			R.Add({ Z1 + 0.9 * R1, 0, 0, 0 });
		}
		else
		{
			R.Add({ Z1, 0, 0, 0 });
		}
		return R;
	}

	/** Append a tapered, capped rod in the piece's own frame. A pair of
	 * zero-radius rings separates disjoint surfaces in the same mesh. */
	void Rod(TArray<FBbRing>& Rings, FVector A, FVector B, double Radius, double Tip = 0)
	{
		const FVector Axis = (B - A).GetSafeNormal();
		const FQuat Plane = FQuat::FindBetweenNormals(FVector::UpVector, Axis);
		const double End = Tip > 0 ? Tip : Radius;
		auto Section = [&](FVector P, double R)
		{
			Rings.Add({ P.Z, R, R, P.Y, P.X, Plane });
		};
		Section(A - Axis * (0.5 * Radius), 0);
		Section(A, Radius);
		Section(B, End);
		Section(B + Axis * (0.5 * End), 0);
	}

	/** A curved cage built as one piece so it leaves the catcher's
	 * head, tumbles and lands as a unit on a foul pop. */
	TArray<FBbRing> CageRings(double Fwd)
	{
		TArray<FBbRing> R;
		auto P = [Fwd](double X, double Y, double Z) { return FVector(X, Y * Fwd, Z); };
		for (double Side : {-1., 1.})
		{
			Rod(R, P(Side * 7, 9, -1), P(Side * 10, 6, 15), 1.25);
			Rod(R, P(Side * 6, 12, 0), P(Side * 7, 12, 15), 0.46);
			Rod(R, P(Side * 2, 14, 0), P(Side * 2.5, 15, 8), 0.38);
			Rod(R, P(Side * 10, 6, 14), P(Side * 9, -3, 10), 1.1);
		}
		for (double Z : {0., 4., 8., 14.5})
		{
			const double Radius = Z == 0 || Z > 10 ? 1.05 : 0.45;
			for (int I = -3; I < 3; ++I)
			{
				auto Wire = [&](int K)
				{
					const double Angle = 0.39 * K;
					return P((Z < 1 ? 8 : 10.7) * FMath::Sin(Angle), 5 + 10 * FMath::Cos(Angle), Z + 0.12 * K * K);
				};
				Rod(R, Wire(I), Wire(I + 1), Radius);
			}
		}
		return R;
	}

	/** An egg centred Cz along the axis and Oy off it: all of it (Lo -1, Hi 1) or the slice
	 *  between two heights given as fractions of its half-height, cut flat. */
	TArray<FBbRing> Egg(double Cz, double Rx, double Ry, double Rz, double Oy, double Lo = -1.0, double Hi = 1.0)
	{
		TArray<FBbRing> R;
		const int32 N = 8;
		for (int32 J = 0; J <= N; ++J)
		{
			const double S = FMath::Lerp(Lo, Hi, (double)J / N);
			const double C = FMath::Sqrt(FMath::Max(0.0, 1.0 - S * S));
			if (J == 0 && C > 1e-6)
			{
				R.Add({ Cz + Rz * S, 0, 0, Oy });
			}
			R.Add({ Cz + Rz * S, Rx * C, Ry * C, Oy });
			if (J == N && C > 1e-6)
			{
				R.Add({ Cz + Rz * S, 0, 0, Oy });
			}
		}
		return R;
	}
	// Local +Z runs from wrist to knuckles, +X out of the palm. The grip
	// centre is the very same point used for the exchange and release IK.
	constexpr int32 CurlSteps = 8;

	/** The bat handle in a closed hand: a cylinder along the hand's own Y (across the
	 *  knuckles) whose axis runs through BatGripX, BatGripZ in the hand's frame. Its radius is
	 *  the thin part of the turned bat. The fingers wrap it on a circle just outside, the thumb
	 *  crosses under and over the front. The figure turns the hand so that the cylinder lies on
	 *  the bat (ABbFigure::FitBatHands). */
	constexpr double BatGripX = BatGripCentreX, BatGripZ = BatGripCentreZ;
	constexpr double BatHandleCm = 1.3 * 1.35;

	TArray<FBbRing> HandShape(double Side, double Curl, bool bBat = false)
	{
		const double Z = BbMotion::BallInHandCm;
		TArray<FBbRing> R = Egg(4.2, 2.45, 4.1, 5.6, 0);
		for (FBbRing& Row : R)
		{
			Row.Ox = -Curl * FMath::Clamp(0.62 * Row.Z, 0., bBat ? 3.2 : 4.5);
		}
		if (bBat)
		{
			// Every finger leaves its knuckle upward, wraps round the handle and ends on its
			// far side; the lengths are the open hand's, so the little finger wraps least.
			const double Rf = BatHandleCm + 0.92;
			auto Bend = [&](FVector Open, FVector Closed)
			{
				FVector P = FMath::Lerp(Open, Closed, Curl);
				P.Y *= Side;
				return P;
			};
			for (int Digit = 0; Digit < 4; ++Digit)
			{
				const double Y = (1.5 - Digit) * 1.85;
				const double Length = 16.4 - FMath::Abs(Digit - 1) * 1.15;
				const double Wrap = (Length - 7.0) / Rf;
				constexpr int32 Knots = 6;
				FVector Prev;
				for (int32 K = 0; K < Knots; ++K)
				{
					const double U = double(K) / (Knots - 1);
					const FVector Open(FMath::Lerp(0., 2.3, U), Y * FMath::Lerp(1., 1.1, U), FMath::Lerp(7., Length, U));
					const FVector Shut(BatGripX - Rf * FMath::Cos(Wrap * U), Y, BatGripZ + Rf * FMath::Sin(Wrap * U));
					const FVector Here = Bend(Open, Shut);
					if (K > 0)
					{
						Rod(R, Prev, Here, FMath::Lerp(1.06, 0.84, double(K - 1) / (Knots - 1)), FMath::Lerp(1.06, 0.84, double(K) / (Knots - 1)));
					}
					Prev = Here;
				}
			}
			// The thumb leaves the heel of the palm, passes under the handle and comes up its
			// front over the fingers' ends.
			const double Rt = BatHandleCm + 1.55;
			auto Round = [&](double Angle, double Y)
			{
				return FVector(BatGripX - Rt * FMath::Cos(Angle), Y, BatGripZ + Rt * FMath::Sin(Angle));
			};
			const FVector T0 = Bend({0, 2.6, 3}, {-1.2, 2.7, 2.6});
			const FVector T1 = Bend({2, 4.6, 6.5}, Round(4.55, 3.2));
			const FVector T2 = Bend({2.8, 4.9, 8.2}, Round(3.95, 2.9));
			const FVector T3 = Bend({3.6, 5.2, 9.8}, Round(3.5, 2.3));
			Rod(R, T0, T1, 1.6, 1.2);
			Rod(R, T1, T2, 1.2, 1.05);
			Rod(R, T2, T3, 1.05, 0.9);
			return R;
		}
		auto Bend = [=](FVector Open, FVector Closed)
		{
			FVector P = FMath::Lerp(Open, Closed, Curl);
			P.Y *= Side;
			return P;
		};
		for (int Digit = 0; Digit < 4; ++Digit)
		{
			// Two fingertips over the crown, ring and little fingers
			// curled more tightly around the outside of the ball.
			const double Y = (1.5 - Digit) * 1.85;
			const double Length = 16.4 - FMath::Abs(Digit - 1) * 1.15;
			const double Lane = 1.28 - Digit * 1.8;
			const double Radius = FMath::Sqrt(4.74 * 4.74 - Lane * Lane);
			auto Around = [&](double Angle)
			{
				return FVector(-Radius * FMath::Cos(Angle), Lane, Z + Radius * FMath::Sin(Angle));
			};
			const FVector Base = Bend({0, Y, 7}, {-4.4, Y, 7.4});
			const FVector Middle = Bend({0.3, Y * 1.08, Length - 4.6}, Around(0.53));
			const FVector End = Bend({1.1, Y * 1.11, Length - 2.1}, Around(1.29));
			const FVector Tip = Bend({2.3, Y * 1.1, Length}, Around(1.95 + 0.16 * Digit));
			Rod(R, Base, Middle, 1.06, 1.0);
			Rod(R, Middle, End, 1.0, 0.92);
			Rod(R, End, Tip, 0.92, 0.81);
		}
		const FVector Thenar = Bend({0, 2.6, 3}, {-1.7, 2.5, 2.6});
		const FVector Joint = Bend({2, 4.6, 6.5}, {1.9, 3.2, Z - 3.6});
		const FVector Pad = Bend({3.6, 5.2, 9.8}, {4.4, 0.9, Z - 1.5});
		Rod(R, Thenar, Joint, 1.85, 1.33);
		Rod(R, Joint, Pad, 1.34, 1.09);
		return R;
	}

	TArray<FBbRing> GloveShape(double Side, double Close, EBbRole Type)
	{
		const bool bRound = Type == EBbRole::Catcher;
		const bool bLong = Type == EBbRole::FirstBaseman;
		const double Z = BbMotion::BallInMittCm;
		// A low heel and a dished back leave the pocket hollow. The
		// thumb and outer finger roll up opposite sides of the ball.
		TArray<FBbRing> R = Egg(4.8, BbLook::GloveThickCm, 7.1, 5.8, 0);
		for (FBbRing& Row : R)
		{
			Row.Ox = -0.3 * Row.Z;
		}
		auto P = [=](double X, double Y, double H) { return FVector(X, Side * Y, H); };
		auto Fold = [=](FVector Open, FVector Shut)
		{
			return FMath::Lerp(Open, Shut, Close);
		};
		const double Span = bRound ? 10.6 : BbLook::GloveWideCm;
		const double Height = bLong ? 27. : bRound ? 22. : 2 * BbLook::GloveLongCm - 2;
		const double Pad = bRound ? 3.7 : bLong ? 3.25 : 2.55;
		const FVector Hinge = P(-1, 5, 5);
		const FVector Joint = Fold(P(-0.8, Span, Z - 2), P(2, 7, Z - 2));
		const FVector Thumb = Fold(P(2, Span + 1, Z + 5), P(6, 2.6, Z + 3));
		Rod(R, Hinge, Joint, 3.9, 3.75);
		Rod(R, Joint, Thumb, 3.8, 3.05);
		FVector Prev, Index;
		for (int I = 0; I < 4; ++I)
		{
			const double U = I / 3.;
			const double Y = FMath::Lerp(3., -Span, U);
			const FVector Root = P(-3, 2 - 7 * U, 6);
			const FVector Mid = Fold(P(-6.6 + 5.5 * U * U, Y, Z), P(-6.7 + 9 * U * U, 2 - 9 * U, Z));
			const double H = Height - (bRound ? 6 : 4) * U * U;
			const FVector Tip = Fold(P(-2 + 4 * U, Y, H), P(2 + 4 * U, 1 - 3.6 * U, H - 2.2));
			Rod(R, Root, Mid, 3, Pad);
			Rod(R, Mid, Tip, Pad, Pad - 0.35);
			if (I == 0)
			{
				Index = Tip;
			}
			else
			{
				// A joined scoop on the first-base mitt and a thick rolled
				// rim on the catcher's mitt. Separate laced stalls elsewhere.
				Rod(R, Prev, Tip, bRound ? 3.6 : bLong ? 2.9 : 0.75);
			}
			Prev = Tip;
		}
		// Recessed web and its ladder laces hinge with both pads.
		const FVector Web = Fold(P(-5, 6, Z), P(-5, 4.2, Z));
		Rod(R, P(-4, 3, 7), Web, 2.7);
		Rod(R, Web, Index, 2.1);
		Rod(R, Index, Thumb, bRound ? 3.3 : 1.25);
		for (double U : {0.22, 0.47, 0.72})
		{
			Rod(R, FMath::Lerp(Web, Index, U), FMath::Lerp(Joint, Thumb, U), 0.86);
		}
		return R;
	}

}

UStaticMesh* UBbFigureShop::Lathe(const TArray<FBbRing>& Rings, int32 Sides)
{
	FMeshDescription Desc;
	FStaticMeshAttributes Attr(Desc);
	Attr.Register();
	const FPolygonGroupID Group = Desc.CreatePolygonGroup();
	Attr.GetPolygonGroupMaterialSlotNames()[Group] = TEXT("Paint");
	TVertexAttributesRef<FVector3f> Pos = Attr.GetVertexPositions();
	TVertexInstanceAttributesRef<FVector3f> Nor = Attr.GetVertexInstanceNormals();
	TVertexInstanceAttributesRef<FVector3f> Tan = Attr.GetVertexInstanceTangents();
	TVertexInstanceAttributesRef<float> Bin = Attr.GetVertexInstanceBinormalSigns();
	TVertexInstanceAttributesRef<FVector2f> Uv = Attr.GetVertexInstanceUVs();

	const int32 M = Rings.Num();
	double ZMin = Rings[0].Z, ZMax = Rings[0].Z;
	for (const FBbRing& R : Rings)
	{
		ZMin = FMath::Min(ZMin, R.Z);
		ZMax = FMath::Max(ZMax, R.Z);
	}
	auto At = [&](int32 I, int32 K)
	{
		const FBbRing& R = Rings[I];
		const double A = 2.0 * PI * K / Sides;
		return FVector(R.Ox, R.Oy, R.Z) + R.Plane.RotateVector(FVector(R.Rx * FMath::Cos(A), R.Ry * FMath::Sin(A), 0));
	};
	TArray<FVertexID> V;
	TArray<FVertexInstanceID> Inst;
	V.SetNum(M * Sides);
	Inst.SetNum(M * (Sides + 1));
	for (int32 I = 0; I < M; ++I)
	{
		for (int32 K = 0; K < Sides; ++K)
		{
			V[I * Sides + K] = Desc.CreateVertex();
			Pos[V[I * Sides + K]] = FVector3f(At(I, K));
		}
		for (int32 K = 0; K <= Sides; ++K)
		{
			const FVertexInstanceID Id = Desc.CreateVertexInstance(V[I * Sides + K % Sides]);
			Inst[I * (Sides + 1) + K] = Id;
			// Round the ring and along the piece. With rings rising along the axis this
			// cross product points outward (and down or up on a flat end).
			const FBbRing& R = Rings[I];
			const double A = 2.0 * PI * K / Sides;
			const FVector Round = R.Plane.RotateVector(FVector(-R.Rx * FMath::Sin(A), R.Ry * FMath::Cos(A), 0.0));
			const FVector Along = At(FMath::Min(I + 1, M - 1), K) - At(FMath::Max(I - 1, 0), K);
			FVector N = Round ^ Along;
			if (!N.Normalize())
			{
				const bool bStart = I + 1 < M && Rings[I + 1].Rx > 0.0;
				N = R.Plane.RotateVector(FVector(0, 0, bStart ? -1.0 : 1.0));
			}
			FVector T = Round;
			if (!T.Normalize())
			{
				T = R.Plane.RotateVector(FVector(1, 0, 0));
			}
			Nor[Id] = FVector3f(N);
			Tan[Id] = FVector3f(T);
			Bin[Id] = 1.f;
			// The picture wraps once round; its top row is the far end of the axis.
			Uv.Set(Id, 0, FVector2f((float)K / Sides, ZMax > ZMin ? (float)((ZMax - R.Z) / (ZMax - ZMin)) : 0.f));
		}
	}
	for (int32 I = 0; I + 1 < M; ++I)
	{
		const bool bPoint0 = Rings[I].Rx <= 0.0 && Rings[I].Ry <= 0.0;
		const bool bPoint1 = Rings[I + 1].Rx <= 0.0 && Rings[I + 1].Ry <= 0.0;
		for (int32 K = 0; K < Sides; ++K)
		{
			const FVertexInstanceID A = Inst[I * (Sides + 1) + K], B = Inst[I * (Sides + 1) + K + 1];
			const FVertexInstanceID C = Inst[(I + 1) * (Sides + 1) + K], D = Inst[(I + 1) * (Sides + 1) + K + 1];
			// Wound as the park's faces are: seen from outside, the engine's front.
			if (!bPoint0)
			{
				Desc.CreateTriangle(Group, { A, C, B });
			}
			if (!bPoint1)
			{
				Desc.CreateTriangle(Group, { B, C, D });
			}
		}
	}
	UStaticMesh* Mesh = NewObject<UStaticMesh>(this, NAME_None, RF_Transient);
	Mesh->GetStaticMaterials().Add(FStaticMaterial(Park ? Park->PaintBase() : nullptr, TEXT("Paint")));
	UStaticMesh::FBuildMeshDescriptionsParams Params;
	Params.bFastBuild = true;
	Params.bMarkPackageDirty = false;
	Params.bCommitMeshDescription = false;
	Params.bBuildSimpleCollision = false;
	Mesh->BuildFromMeshDescriptions({ &Desc }, Params);
	Meshes.Add(Mesh);
	return Mesh;
}

bool UBbFigureShop::Init(USkeletalMesh* Skeleton, ABbPark* InPark, const BbLook::FBbUniforms& InUniforms)
{
	Uniforms = InUniforms;
	Park = InPark;
	LoadBasePitcher();
	const FReferenceSkeleton& Ref = Skeleton->GetRefSkeleton();
	// Every joint where it is when the mannequin stands as it was made: in the mesh's own
	// frame, cm, Z up, facing along Y.
	TArray<FTransform> Cs;
	Cs.SetNum(Ref.GetNum());
	for (int32 I = 0; I < Ref.GetNum(); ++I)
	{
		const int32 Parent = Ref.GetParentIndex(I);
		Cs[I] = Parent >= 0 ? Ref.GetRefBonePose()[I] * Cs[Parent] : Ref.GetRefBonePose()[I];
	}
	bool bOk = true;
	auto Joint = [&](const FString& Name)
	{
		const int32 I = Ref.FindBoneIndex(FName(*Name));
		if (I == INDEX_NONE)
		{
			UE_LOG(LogBbFigure, Warning, TEXT("The mannequin has no bone %s"), *Name);
			bOk = false;
			return FVector::ZeroVector;
		}
		return Cs[I].GetLocation();
	};
	auto Add = [&](const FString& Bone, const FVector& From, const FVector& Axis, const TArray<FBbRing>& Rings, EBbCloth Cloth, bool bBuild, int32 Sides = 14, EBbWear Wear = EBbWear::Always, const FVector& CrossAxis = FVector(1, 0, 0))
	{
		const int32 I = Ref.FindBoneIndex(FName(*Bone));
		if (I == INDEX_NONE)
		{
			return;
		}
		// Most pieces take X across the body. Hands supply the palm normal.
		const FVector Z = Axis.GetSafeNormal();
		FVector X = FVector::VectorPlaneProject(CrossAxis, Z);
		if (X.SizeSquared() < 0.05)
		{
			X = FVector(0, 1, 0) - Z * Z.Y;
		}
		X.Normalize();
		const FVector Y = Z ^ X;
		FBbPiece P;
		P.Bone = FName(*Bone);
		P.OnBone = FTransform(X, Y, Z, From).GetRelativeTransform(Cs[I]);
		P.Cloth = Cloth;
		P.bBuild = bBuild;
		P.Wear = Wear;
		P.Mesh = Meshes.Num();
		Lathe(Rings, Sides);
		Parts.Add(P);
	};

	const FVector Up(0, 0, 1);
	const FVector Pelvis = Joint(TEXT("pelvis")), Spine1 = Joint(TEXT("spine_01")), Spine3 = Joint(TEXT("spine_03")), Spine4 = Joint(TEXT("spine_04"));
	const FVector Neck = Joint(TEXT("neck_01")), Head = Joint(TEXT("head"));
	const FVector ThighL = Joint(TEXT("thigh_l")), ShoulderL = Joint(TEXT("upperarm_l"));
	const FVector FootL = Joint(TEXT("foot_l")), BallL = Joint(TEXT("ball_l"));
	if (!bOk)
	{
		return false;
	}
	// Which way he faces along Y, from heel to toe.
	const double Fwd = BallL.Y >= FootL.Y ? 1.0 : -1.0;
	const double HeadTop = 20.6;
	Standing = Head.Z + HeadTop;
	UE_LOG(LogBbFigure, Display, TEXT("BB_FIGURE joints (cm): pelvis %s spine_01 %s spine_03 %s neck %s head %s thigh_l %s shoulder_l %s foot_l %s ball_l %s; standing %.1f"),
		*Pelvis.ToCompactString(), *Spine1.ToCompactString(), *Spine3.ToCompactString(), *Neck.ToCompactString(), *Head.ToCompactString(),
		*ThighL.ToCompactString(), *ShoulderL.ToCompactString(), *FootL.ToCompactString(), *BallL.ToCompactString(), Standing);

	// The trunk, in three stiff pieces that overlap where the spine bends: the shirt's
	// middle is tucked inside the chest above it and the trousers below.
	{
		const FVector Base(0, Pelvis.Y, ThighL.Z - 9.0);
		const double Top = FMath::Max(12.0, Spine1.Z - Base.Z + 2.0);
		const double Hip = FMath::Abs(ThighL.X) + 8.8;
		Add(TEXT("pelvis"), Base, Up, { { 0, 0, 0, 0 }, { 1.5, Hip * 0.55, 7.5, 0 }, { 5, Hip * 0.92, 10.2, 0 }, { 9, Hip, 10.9, 0 }, { Top, 14.9, 10.1, 0 }, { Top, 0, 0, 0 } }, EBbCloth::Pants, true, 16);
		Add(TEXT("pelvis"), Base, Up, { { Top - 3.2, 0, 0, 0 }, { Top - 3.2, 15.6, 10.8, 0 }, { Top + 0.8, 15.3, 10.5, 0 }, { Top + 0.8, 0, 0, 0 } }, EBbCloth::Belt, true, 16);
	}
	{
		const double L = (Spine4 - Spine1).Size();
		Add(TEXT("spine_02"), Spine1, Spine4 - Spine1, { { -3, 0, 0, 0 }, { -3, 14.8, 10.0, 0 }, { 2.6, 14.9, 10.1, 0 }, { 3.8, 15.9, 10.9, 0 }, { 6, 15.7, 10.8, 0 }, { L * 0.5, 15.9, 11, 0 }, { L + 2, 15.0, 10.3, 0 }, { L + 2, 0, 0, 0 } }, EBbCloth::Jersey, true, 16);
	}
	{
		const double L = (Neck - Spine3).Size();
		const double Sw = FMath::Abs(ShoulderL.X);
		Add(TEXT("spine_04"), Spine3, Neck - Spine3,
			{ { -2, 0, 0, 0 }, { -2, 16.0, 11.1, 0 }, { L * 0.35, Sw * 0.9 + 1.0, 11.7, 0 }, { L * 0.72, Sw + 1.5, 11.3, 0 }, { L * 0.9, Sw - 1.0, 9.6, 0 }, { L, 8.6, 7.6, 0 }, { L + 1.5, 6.2, 6.2, 0 }, { L + 1.5, 0, 0, 0 } },
			EBbCloth::Chest, true, 24);
	}
	Add(TEXT("neck_01"), Neck, Head - Neck, Tube(0.0, (Head - Neck).Size(), 5.4, 5.0, true, true), EBbCloth::Skin, false, 12);
	// The head, hair showing below the cap at the back and sides, and the cap with its bill.
	TArray<FBbRing> Face = { {-2,0,0, Fwd * 4}, {-0.8,4.1,5.4,Fwd * 3.7}, {2,6.3,7.4,Fwd * 2.6},
		{6.5,7.8,9,Fwd * 1.8}, {11,7.9,9.5,Fwd * 1.3}, {16,7,8,Fwd}, {20,0,0,0} };
	TArray<FBbRing> Detail;
	for (double Side : {-1., 1.})
	{
		Rod(Face, FVector(Side * 7.7, Fwd * 0.8, 5), FVector(Side * 7.8, Fwd * 0.8, 9), 1.15, 1.42);
		Rod(Detail, FVector(Side * 1.4, Fwd * 10.6, 10.4), FVector(Side * 5.0, Fwd * 8.9, 10.9), 0.37, 0.22);
		Rod(Detail, FVector(Side * 2.5, Fwd * 10.25, 9), FVector(Side * 3.9, Fwd * 9.64, 9), 0.48, 0.32);
	}
	Rod(Face, FVector(0, Fwd * 10.2, 9), FVector(0, Fwd * 11.35, 6.3), 0.72, 1.18);
	Rod(Detail, FVector(-2, Fwd * 10.17, 3.4), FVector(2, Fwd * 10.17, 3.4), 0.21);
	Add(TEXT("head"), Head, Up, Face, EBbCloth::Skin, false, 18);
	Add(TEXT("head"), Head, Up, Detail, EBbCloth::Belt, false, 8);
	Add(TEXT("head"), Head, Up, Egg(9.0, 8.25, 8.6, 11.4, -Fwd * 1.2, -0.58, 0.36), EBbCloth::Hair, false, 16);
	Add(TEXT("head"), Head, Up, Egg(9.0, 8.75, 10.3, 12.3, Fwd * 1.3, 0.22, 1.0), EBbCloth::Cap, false, 16, EBbWear::Cap);
	{
		const double Out = Fwd * 13.4;
		Add(TEXT("head"), Head + Up * 11.8, Up, { { 0, 0, 0, Out }, { 0, 8.0, 6.1, Out }, { 1.0, 7.8, 5.9, Out }, { 1.0, 0, 0, Out } }, EBbCloth::Bill, false, 16, EBbWear::Cap);
		// The helmet (step 2): a shell over the crown, flaps over the ears and the back of the
		// head that stop short of the face, and a short bill.
		Add(TEXT("head"), Head, Up, Egg(9.0, 9.3, 10.9, 12.9, Fwd * 1.3, 0.10, 1.0), EBbCloth::Helmet, false, 16, EBbWear::Helmet);
		Add(TEXT("head"), Head, Up, Egg(9.0, 9.3, 8.6, 12.9, -Fwd * 1.0, -0.50, 0.12), EBbCloth::Helmet, false, 16, EBbWear::Helmet);
		const double Brim = Fwd * 12.6;
		Add(TEXT("head"), Head + Up * 11.2, Up, { { 0, 0, 0, Brim }, { 0, 8.2, 5.4, Brim }, { 1.2, 8.0, 5.2, Brim }, { 1.2, 0, 0, Brim } }, EBbCloth::Helmet, false, 16, EBbWear::HelmetBill);
		// The catcher's mask: a dark cage over the face, from the brow to under the chin.
		Add(TEXT("head"), Head, Up, CageRings(Fwd), EBbCloth::Mask, false, 8, EBbWear::Catcher);
	}
	{
		// His chest protector: a plate hung in front of the chest and down over the belly.
		const double L = (Neck - Spine3).Size(), Oy = Fwd * 10.4;
		Add(TEXT("spine_04"), Spine3, Neck - Spine3,
			{ { -17, 0, 0, Oy }, { -17, 9.0, 2.4, Oy }, { -9, 13.0, 3.0, Oy }, { L * 0.5, 15.0, 3.3, Oy }, { L * 0.8, 13.0, 3.0, Oy }, { L * 0.96, 7.0, 2.4, Oy }, { L * 0.96, 0, 0, Oy } },
			EBbCloth::Gear, true, 16, EBbWear::Catcher);
		TArray<FBbRing> Pads;
		for (double Side : {-1., 1.})
		{
			Rod(Pads, FVector(Side * 9, Fwd * 11, 28), FVector(Side * 15, Fwd * 3, 36), 3.7);
			for (int Row = 0; Row < 6; ++Row)
			{
				const double Z = -10 + Row * 6;
				Rod(Pads, FVector(Side * 1.8, Fwd * 12.6, Z), FVector(Side * (10 + Row * 0.5), Fwd * 10.8, Z + 1.6), 2.7, 2.4);
			}
		}
		Add(TEXT("spine_04"), Spine3, Neck - Spine3, Pads, EBbCloth::Gear, true, 10, EBbWear::Catcher);
	}
	for (const TCHAR* S : { TEXT("_l"), TEXT("_r") })
	{
		const FVector Shoulder = Joint(FString(TEXT("upperarm")) + S), Elbow = Joint(FString(TEXT("lowerarm")) + S), Wrist = Joint(FString(TEXT("hand")) + S);
		const FVector Hip = Joint(FString(TEXT("thigh")) + S), Knee = Joint(FString(TEXT("calf")) + S), Ankle = Joint(FString(TEXT("foot")) + S), Ball = Joint(FString(TEXT("ball")) + S);
		if (!bOk)
		{
			return false;
		}
		// The arm: a short sleeve over the shoulder, the bare arm, the hand.
		const double Upper = (Elbow - Shoulder).Size(), Fore = (Wrist - Elbow).Size();
		Add(FString(TEXT("upperarm")) + S, Shoulder, Elbow - Shoulder, Tube(0.0, Upper * 0.55, 6.5, 5.9, true, false), EBbCloth::Sleeve, true, 12);
		Add(FString(TEXT("upperarm")) + S, Shoulder, Elbow - Shoulder, Tube(Upper * 0.3, Upper, 5.0, 4.4, false, true), EBbCloth::Skin, true, 12);
		Add(FString(TEXT("lowerarm")) + S, Elbow, Wrist - Elbow, Tube(0.0, Fore, 4.5, 3.1, true, true), EBbCloth::Skin, true, 12);
		const int32 Knuckle = Ref.FindBoneIndex(FName(*(FString(TEXT("middle_01")) + S)));
		const FVector Reach = Knuckle != INDEX_NONE ? Cs[Knuckle].GetLocation() - Wrist : Wrist - Elbow;
		const FBbHandFrame Frame = FBbHandFrame::FromRef(Ref, S, Wrist, Reach,
			[&](int32 I) { return Cs[I].GetLocation(); });
		const double Side = Frame.ThumbSide;
		// Cache the bends once per skeleton. A catch only swaps the two
		// visible meshes, never rebuilds geometry during a play.
		const FString HandBone = FString(TEXT("hand")) + S;
		Add(HandBone, Wrist, Reach, HandShape(Side, 0), EBbCloth::Skin, false, 10, EBbWear::Always, Frame.Palm);
		Parts.Last().bHand = true;
		for (int K = 1; K <= CurlSteps; ++K)
		{
			Lathe(HandShape(Side, double(K) / CurlSteps), 10);
		}
		// The same hand closing on a bat handle (UBbFigureShop::BatHandOf).
		for (int K = 1; K <= CurlSteps; ++K)
		{
			Lathe(HandShape(Side, double(K) / CurlSteps, true), 10);
		}
		Add(HandBone, Wrist, Reach, GloveShape(Side, 0, EBbRole::Fielder), EBbCloth::Leather, false, 12,
			S[1] == TEXT('l') ? EBbWear::GloveL : EBbWear::GloveR, Frame.Palm);
		// Check the assembled piece against the mannequin's independent
		// thumb joint. This also catches a reversed mount on a new rig.
		const int32 Thumb = Ref.FindBoneIndex(FName(*(FString(TEXT("thumb_02")) + S)));
		if (Thumb != INDEX_NONE)
		{
			const FTransform Glove = Parts.Last().OnBone * Cs[Ref.FindBoneIndex(FName(*HandBone))];
			const FVector ThumbAt = Glove.InverseTransformPosition(Cs[Thumb].GetLocation());
			ensureMsgf(ThumbAt.Y * Side > 0., TEXT("Glove thumb reversed on %s"), *HandBone);
			if (FParse::Param(FCommandLine::Get(), TEXT("BbStagingLog")))
			{
				UE_LOG(LogBbFigure, Display, TEXT("BB_HAND bone=%s thumb_side=%.0f thumb_y=%.2f palm=%s"),
					*HandBone, Side, ThumbAt.Y, *Frame.Palm.ToCompactString());
			}
		}
		for (EBbRole Type : {EBbRole::Fielder, EBbRole::FirstBaseman, EBbRole::Catcher})
		{
			if (Type == EBbRole::FirstBaseman) Parts.Last().FirstMitt = Meshes.Num();
			if (Type == EBbRole::Catcher) Parts.Last().CatchMitt = Meshes.Num();
			for (int K = Type == EBbRole::Fielder ? 1 : 0; K <= CurlSteps; ++K)
			{
				Lathe(GloveShape(Side, double(K) / CurlSteps, Type), 12);
			}
		}
		// The leg: trousers to the knee, the sock, the shoe.
		Add(FString(TEXT("thigh")) + S, Hip, Knee - Hip, Tube(0.0, (Knee - Hip).Size(), 9.8, 6.9, true, true), EBbCloth::Pants, true, 14);
		Add(FString(TEXT("calf")) + S, Knee, Ankle - Knee, Tube(0.0, (Ankle - Knee).Size(), 6.3, 4.6, true, true), EBbCloth::Socks, true, 12);
		{
			// The catcher's shin guard: over the knee and down the front of the shin, dark like
			// the mask so that it shows against the sock. (This
			// piece's own Y points to the back, its axis running down the leg.)
			const double L = (Ankle - Knee).Size(), Oy = -Fwd * 3.2;
			Add(FString(TEXT("calf")) + S, Knee, Ankle - Knee,
				{ { -7, 0, 0, Oy }, { -7, 5.0, 3.6, Oy }, { -2, 6.9, 5.0, Oy }, { 5, 6.3, 4.3, Oy }, { L - 2, 5.0, 3.8, Oy }, { L - 2, 0, 0, Oy } },
				EBbCloth::Mask, true, 12, EBbWear::Catcher);
		}
		if (S[1] == TEXT('l'))
		{
			// A posed hitter always leads with the mannequin's left leg.
			// Left-handed batters mirror the entire pose and its guard.
			const double L = (Ankle - Knee).Size(), Oy = -Fwd * 4.8;
			Add(FString(TEXT("calf")) + S, Knee, Ankle - Knee,
				{ { 7, 0, 0, Oy }, { 8, 5.6, 2.3, Oy }, { L - 8, 4.7, 2, Oy }, { L - 6, 0, 0, Oy } },
				EBbCloth::Gear, true, 12, EBbWear::LegGuard);
		}
		{
			// The shoe lies along the foot from ankle to ball and on past it to the toe. Its
			// frame's Y points down, so an offset of Oy lowers a ring's centre: each ring is
			// centred so that its underside is the sole, on the ground.
			const FVector Along = Ball - Ankle;
			const double L = Along.Size(), Drop = (Ankle.Z - Ball.Z) / FMath::Max(L, 1.0);
			auto Ring = [&](double Z, double Rx, double TopCm)
			{
				// TopCm: how high the shoe stands there. The axis there is this high:
				const double AxisZ = Ankle.Z - Drop * Z;
				return FBbRing{ Z, Rx, TopCm * 0.5, AxisZ - TopCm * 0.5 };
			};
			// A ring standing from Low to High off the ground: the rounded ends the two halves
			// of the shoe hide inside each other where it bends.
			auto Inner = [&](double Z, double Rx, double Low, double High)
			{
				const double Half = 0.5 * (High - Low);
				return FBbRing{ Z, Rx, Half, Ankle.Z - Drop * Z - Low - Half };
			};
			// In two halves, so that it bends at the ball of the foot as a shoe does: the back
			// rides on the foot, the front on the toes, and the front stays flat on the ground
			// while the heel comes up.
			TArray<FBbRing> R, Front;
			FBbRing Heel = Ring(-5.5, 0, 5.0);
			Heel.Ry = 0;
			R.Add(Heel);
			R.Add(Ring(-5.0, 3.2, 6.5));
			R.Add(Ring(0.0, 4.4, Ankle.Z + 1.5));
			R.Add(Ring(L, 5.0, Ball.Z + 3.5));
			R.Add(Inner(L + 1.6, 4.1, 0.4, Ball.Z + 3.0));
			R.Add(Inner(L + 2.4, 0, 1.6, 1.6));
			Front.Add(Inner(L - 2.4, 0, 1.6, 1.6));
			Front.Add(Inner(L - 1.6, 4.1, 0.4, Ball.Z + 3.0));
			Front.Add(Ring(L, 5.0, Ball.Z + 3.5));
			Front.Add(Ring(L + 4.0, 4.3, 4.4));
			FBbRing Toe = Ring(L + 6.0, 0, 3.0);
			Toe.Ry = 0;
			Front.Add(Toe);
			// Low molded studs and a raised lace crossing. Use the foot's
			// sloping frame, keeping the tips at turf height in the flat pose.
			for (double Z : {-2.0, 2.0, L - 3, L + 1})
			{
				const double Bottom = (Ankle.Z - Drop * Z) / FMath::Sqrt(1 - Drop * Drop);
				for (double X : {-2.7, 2.7})
				{
					Rod(Z > L ? Front : R, FVector(X, Bottom - 2.3, Z), FVector(X, Bottom - 0.15, Z), 0.84, 0.54);
				}
			}
			TArray<FBbRing> Laces;
			for (int Row = 0; Row < 4; ++Row)
			{
				const double Z = 3 + 2.4 * Row;
				const double Top = -1.5 - 0.115 * Z;
				Rod(Laces, FVector(-2.2, Top + 0.28, Z), FVector(2.2, Top - 0.12, Z + 1.5), 0.25);
				Rod(Laces, FVector(2.2, Top + 0.28, Z), FVector(-2.2, Top - 0.12, Z + 1.5), 0.25);
			}
			Add(FString(TEXT("foot")) + S, Ankle, Along, Laces, EBbCloth::Pants, false, 6);
			Add(FString(TEXT("foot")) + S, Ankle, Along, R, EBbCloth::Shoe, false, 12);
			Add(FString(TEXT("ball")) + S, Ankle, Along, Front, EBbCloth::Shoe, false, 12);
		}
	}

	// The paints: one of each, shared by every figure that wears it.
	for (int32 Side = 0; Side < 3; ++Side)
	{
		const BbLook::FBbClub& C = Club(Side);
		const FBbPaint Helmet{ C.Cap.Color, BbLook::HelmetRough }, Gear{ C.IsLeague() ? C.Cap.Color : C.Trim, BbLook::GearRough };
		const FBbPaint Sleeve{ C.Sleeve(), C.Jersey.Rough };
		for (const FBbPaint& P : { C.Jersey, C.Pants, C.Socks, C.Cap, C.Bill, C.Jersey, Helmet, Gear, Sleeve })
		{
			ClubPaints.Add(Park->PaintOf(P));
		}
	}
	for (const FBbPaint& P : BbLook::Skin)
	{
		SkinPaints.Add(Park->PaintOf(P));
	}
	for (int32 I = 0; I < BbLook::HairTones; ++I)
	{
		HairPaints.Add(Park->PaintOf(BbLook::Heads[I]));
	}
	ShoePaint = Park->PaintOf(BbLook::Shoe);
	BeltPaint = Park->PaintOf(BbLook::Belt);
	MaskPaint = Park->PaintOf(BbLook::Mask);
	LeatherPaint = Park->PaintOf(BbLook::Leather);
	WoodPaint = Park->PaintOf(BbLook::Wood);
	// The bat: a knob, a thin handle swelling to the barrel, a rounded end.
	{
		const double L = BatCm;
		Bat = Lathe({ { 0, 0, 0, 0 }, { 0, 2.3, 2.3, 0 }, { 1.0, 2.6, 2.6, 0 }, { 2.0, 2.3, 2.3, 0 }, { 3.2, 1.3, 1.3, 0 }, { L * 0.30, 1.3, 1.3, 0 }, { L * 0.50, 1.8, 1.8, 0 },
			{ L * 0.68, 2.9, 2.9, 0 }, { L * 0.80, 3.3, 3.3, 0 }, { L - 1.6, 3.3, 3.3, 0 }, { L - 0.5, 2.8, 2.8, 0 }, { L, 1.6, 1.6, 0 }, { L, 0, 0, 0 } }, 14);
	}
	UE_LOG(LogBbFigure, Display, TEXT("BB_FIGURE %d pieces a figure"), Parts.Num());
	return bOk;
}

UMaterialInstanceDynamic* UBbFigureShop::PaintFor(EBbCloth Cloth, int32 Side, int32 Skin, int32 Hair) const
{
	switch (Cloth)
	{
	case EBbCloth::Skin: return SkinPaints[Skin % SkinPaints.Num()];
	case EBbCloth::Hair: return HairPaints[Hair % HairPaints.Num()];
	case EBbCloth::Shoe: return ShoePaint;
	case EBbCloth::Belt: return BeltPaint;
	case EBbCloth::Mask: return MaskPaint;
	case EBbCloth::Leather: return LeatherPaint;
	default: return ClubPaints[FMath::Clamp(Side, 0, 2) * ClubCloths + ClubSlot(Cloth)];
	}
}

UMaterialInstanceDynamic* UBbFigureShop::NewChest(UObject* Outer) const
{
	UMaterialInterface* Base = Park ? Park->PictureBase() : nullptr;
	if (!Base)
	{
		return nullptr;
	}
	UMaterialInstanceDynamic* M = UMaterialInstanceDynamic::Create(Base, Outer);
	M->SetScalarParameterValue(TEXT("Rough"), Club(0).Jersey.Rough);
	return M;
}

UTexture2D* UBbFigureShop::Jersey(int32 Side, int32 Number, bool bMirror)
{
	const int32 Key = FMath::Clamp(Side, 0, 2) | (bMirror ? 4 : 0) | (Number << 3);
	if (TObjectPtr<UTexture2D>* Found = Jerseys.Find(Key))
	{
		return *Found;
	}
	// The picture wraps once round the chest from under one arm: the front is centred a
	// quarter of the way across, the back three quarters. Top row: the collar.
	const BbLook::FBbClub& C = Club(FMath::Clamp(Side, 0, 2));
	const int32 W = 1024, H = 256;
	FBbCanvas Cv(W, H, C.Jersey.Color);
	const int32 Front = W / 4, Back = 3 * W / 4;
	// Both meshes wear this picture. Keep the number clear of the stripes.
	const FLinearColor& Accent = C.Bill.Color;
	if (C.Cut == TEXT("pins"))
	{
		const FLinearColor Pin = FMath::Lerp(C.Jersey.Color, C.Trim, 0.32f);
		for (int32 X = 16; X < W; X += 32) Cv.Box(X, 0, X + 3, H, Pin);
	}
	else if (C.Cut == TEXT("bands"))
	{
		Cv.Box(0, 55, W, 129, Accent);
		Cv.Box(0, 62, W, 122, C.Jersey.Color);
	}
	else if (C.Cut == TEXT("yoke"))
	{
		Cv.Box(0, 0, W, 50, Accent);
		Cv.Box(0, 50, W, 57, C.Trim);
	}
	else if (C.Cut == TEXT("piping"))
	{
		Cv.Box(Front - 10, 0, Front + 10, H, Accent);
		Cv.Box(Front - 6, 0, Front + 6, H, C.Jersey.Color);
	}
	// The collar, and the placket down the front.
	if (C.IsLeague()) Cv.Box(0, 14, W, 20, Accent);
	Cv.Box(0, 0, W, 14, C.Trim);
	Cv.Box(Front - 2, 14, Front + 2, H, C.Trim);
	// Across the chest: the club's lettering, as large as fits.
	const FString Word = C.Chest;
	// (A dot of the lettering is wider than it is high in the picture: the picture is
	// about 10 dots to the centimetre round the chest and 6 up it.)
	const int32 Sx = FMath::Clamp(315 / FMath::Max(1, Word.Len() * 6 - 1), 3, 7), Sy = 6;
	const int32 WordY = 92;
	if (!Word.IsEmpty())
	{
		const int32 Half = FBbCanvas::TextW(Word, Sx) / 2 + 6;
		Cv.Box(Front - Half, WordY - 4 * Sy, Front + Half, WordY + 4 * Sy, C.Jersey.Color);
		if (C.IsLeague()) Cv.Text(Word, Front + 1, WordY + 2, Sx, Sy, Accent);
		Cv.Text(Word, Front, WordY, Sx, Sy, C.Trim);
	}
	// The number, on the back.
	if (Number > 0)
	{
		const FString Digits = FString::FromInt(Number);
		if (C.IsLeague())
		{
			const int32 Half = FBbCanvas::TextW(Digits, 19) / 2 + 9;
			Cv.Box(Back - Half, 70, Back + Half, 176, C.Jersey.Color);
			Cv.Text(Digits, Back + 4, 126, 19, 13, Accent);
		}
		Cv.Text(Digits, Back, 122, 19, 13, C.Trim);
	}
	// Seen from outside, the picture runs right to left round the piece, so each half is
	// turned over to read; a figure shown in a mirror wants it as painted.
	if (!bMirror)
	{
		for (int32 Y = 0; Y < H; ++Y)
		{
			for (int32 Half = 0; Half < 2; ++Half)
			{
				FColor* Row = &Cv.Px[Y * W + Half * (W / 2)];
				for (int32 X = 0; X < W / 4; ++X)
				{
					Swap(Row[X], Row[W / 2 - 1 - X]);
				}
			}
		}
	}
	UTexture2D* T = Park->MakeTexture(MoveTemp(Cv.Px), W, H);
	Jerseys.Add(Key, T);
	return T;
}

void ABbFigure::Build(UBbFigureShop* InShop)
{
	Shop = InShop;
	USkeletalMeshComponent* Driver = GetSkeletalMeshComponent();
	for (const FBbPiece& P : Shop->Pieces())
	{
		UStaticMeshComponent* C = NewObject<UStaticMeshComponent>(this);
		C->SetMobility(EComponentMobility::Movable);
		C->SetStaticMesh(Shop->MeshOf(P));
		C->SetCollisionEnabled(ECollisionEnabled::NoCollision);
		C->SetupAttachment(Driver, P.Bone);
		C->RegisterComponent();
		C->SetRelativeTransform(P.OnBone);
		if (P.Cloth == EBbCloth::Mask && P.Bone == TEXT("head"))
		{
			MaskIndex = Parts.Num();
		}
		if (P.bHand)
		{
			BatHand[P.Bone == TEXT("hand_l") ? 0 : 1] = Parts.Num();
		}
		Parts.Add(C);
	}
	Driver->RegisterOnBoneTransformsFinalizedDelegate(
		FOnBoneTransformsFinalizedMultiCast::FDelegate::CreateUObject(this, &ABbFigure::FitBatHands));
	ChestPaint = Shop->NewChest(this);
	// The mannequin goes on moving its bones, unseen.
	Driver->SetVisibility(false, false);
	Dressed = 0;
	Dress(nullptr, 1);
}

void ABbFigure::Dress(const BbPlayer* Player, int32 InSide)
{
	const uint32 Key = Player ? (Player->player_id | 0x40000000u) : (0x80000000u | (uint32)FMath::Clamp(InSide, 0, 2));
	if (Key == Dressed || !Shop)
	{
		return;
	}
	Dressed = Key;
	Side = FMath::Clamp(Player ? (int32)Player->side : InSide, 0, 2);
	Number = Player ? Player->number : 0;
	bThrowsLeft = Player && Player->throws == 1;
	// The body: from the player's id, the same every time (owner's Q18). Two draws averaged
	// bunch heights and builds toward the middle.
	FRandomStream Rng((int32)((Player ? Player->player_id : 0u) * 7919u + 13u));
	const float HeightU = (Rng.FRand() + Rng.FRand()) * 0.5f, BuildU = (Rng.FRand() + Rng.FRand()) * 0.5f;
	const int32 Skin = Rng.RandHelper(UE_ARRAY_COUNT(BbLook::Skin)), Hair = Rng.RandHelper(BbLook::HairTones);
	Height = Player ? FMath::Lerp(BbLook::HeightMinCm, BbLook::HeightMaxCm, HeightU) / (float)Shop->StandingCm() : 187.f / (float)Shop->StandingCm();
	const float Build = Player ? FMath::Lerp(BbLook::BuildMin, BbLook::BuildMax, BuildU) : 1.f;
	const float Shoulders = Player ? Rng.FRandRange(0.96f, 1.08f) : 1.f;
	const float Legs = Player ? Rng.FRandRange(0.97f, 1.08f) : 1.f;
	SkinTone = BbLook::Skin[Skin].Color;
	DressBaseLineup();
	BareHandPaint = Shop->PaintFor(EBbCloth::Skin, Side, Skin, Hair);
	const TArray<FBbPiece>& Pieces = Shop->Pieces();
	for (int32 I = 0; I < Parts.Num(); ++I)
	{
		const FBbPiece& P = Pieces[I];
		if (P.Cloth == EBbCloth::Chest && ChestPaint)
		{
			Parts[I]->SetMaterial(0, ChestPaint);
		}
		else
		{
			Parts[I]->SetMaterial(0, Shop->PaintFor(P.Cloth, Side, Skin, Hair));
		}
		// Keep the joint lengths and the ball contacts unchanged. A
		// broader shoulder line need not mean a thicker waist or legs.
		const bool bTop = P.Cloth == EBbCloth::Chest || P.Bone == TEXT("upperarm_l") || P.Bone == TEXT("upperarm_r");
		const bool bLeg = P.Bone == TEXT("thigh_l") || P.Bone == TEXT("thigh_r");
		const float Width = Build * (bTop ? Shoulders : bLeg ? Legs : 1.f);
		Parts[I]->SetRelativeScale3D(P.bBuild ? FVector(Width, Build, 1.f) : FVector::OneVector);
	}
	Apply();
	ApplyKit();
}

void ABbFigure::DressBaseLineup()
{
	if (!LineupPaint) return;
	const auto& Club = Shop->Club(Side);
	// The skin mirrors the motion, so its jersey always reads in bind space.
	LineupPaint->SetTextureParameterValue(TEXT("Jersey"), Shop->Jersey(Side, Number, true));
	LineupPaint->SetVectorParameterValue(TEXT("SkinTone"), SkinTone);
	LineupPaint->SetVectorParameterValue(TEXT("Cloth"), Club.Jersey.Color);
	LineupPaint->SetVectorParameterValue(TEXT("Trim"), Club.Trim);
	LineupPaint->SetScalarParameterValue(TEXT("LeagueKit"), Club.IsLeague() ? 1.f : 0.f);
	LineupPaint->SetVectorParameterValue(TEXT("CapColor"), Club.Cap.Color);
	LineupPaint->SetVectorParameterValue(TEXT("Accent"), Club.Bill.Color);
	LineupPaint->SetVectorParameterValue(TEXT("Sleeve"), Club.Sleeve());
	LineupPaint->SetVectorParameterValue(TEXT("Pants"), Club.Pants.Color);
}

void ABbFigure::SetRole(EBbRole InRole)
{
	if (InRole != Role)
	{
		Role = InRole;
		ApplyKit();
	}
}

void ABbFigure::PlaceMask(const FVector* Center, FQuat Rotation)
{
	if (MaskIndex == INDEX_NONE || (!Center && !bMaskOff))
	{
		return;
	}
	UStaticMeshComponent* Cage = Parts[MaskIndex];
	if (bMaskOff != (Center != nullptr))
	{
		bMaskOff = Center != nullptr;
		Cage->SetAbsolute(bMaskOff, bMaskOff, bMaskOff);
	}
	if (!Center)
	{
		Cage->SetRelativeTransform(Shop->Pieces()[MaskIndex].OnBone);
		return;
	}
	// The mesh origin is at the head joint. Spin about the cage itself.
	const FVector Offset = Cage->GetStaticMesh()->GetBounds().Origin * Height;
	Cage->SetWorldTransform(FTransform(Rotation, *Center - Rotation.RotateVector(Offset), FVector(Height)));
}

void ABbFigure::SetGrip(float Glove, float Hand)
{
	BaseCurl = Hand;
	BaseClose = Glove;
	const int32 Close = FMath::Clamp(FMath::RoundToInt(Glove * CurlSteps), 0, CurlSteps);
	const int32 Curl = FMath::Clamp(FMath::RoundToInt(Hand * CurlSteps), 0, CurlSteps);
	if (Close != MittBend || Curl != HandBend)
	{
		MittBend = Close;
		HandBend = Curl;
		ApplyGrip();
	}
}

void ABbFigure::SetBatHold(const FVector& Knob, const FVector& Tip, float Low, float High)
{
	bBatHold = true;
	BatKnobW = Knob;
	BatTipW = Tip;
	BatClose[0] = FMath::Clamp(Low, 0.f, 1.f);
	BatClose[1] = FMath::Clamp(High, 0.f, 1.f);
}

void ABbFigure::FitBatHands()
{
	// Only the BASE 05 lineup's batters hold a bat in a closed hand.
	if (!Shop || BaseModel != EBbBaseModel::Lineup) return;
	const bool bHold = bBatHold && (Role == EBbRole::Batter || Role == EBbRole::Hitter);
	USkeletalMeshComponent* Driver = GetSkeletalMeshComponent();
	const TArray<FTransform>& Cs = Driver->GetComponentSpaceTransforms();
	const TArray<FBbPiece>& Pieces = Shop->Pieces();
	const FTransform World = Driver->GetComponentTransform();
	// The bat in the driver's own space, where the bones are.
	const FVector Knob = World.InverseTransformPosition(BatKnobW);
	const FVector Axis = World.InverseTransformVector(BatTipW - BatKnobW).GetSafeNormal();
	for (int32 Hand = 0; Hand < 2; ++Hand)
	{
		const int32 Index = BatHand[Hand];
		if (Index == INDEX_NONE) continue;
		const FBbPiece& Piece = Pieces[Index];
		const int32 Step = bHold && !Axis.IsNearlyZero() ? FMath::RoundToInt(BatClose[Hand] * 8.f) : 0;
		if (Step != BatStep[Hand])
		{
			BatStep[Hand] = Step;
			Parts[Index]->SetStaticMesh(Shop->BatHandOf(Piece, Step));
		}
		const int32 Wrist = Driver->GetBoneIndex(Piece.Bone);
		const int32 Forearm = Driver->GetBoneIndex(Hand == 0 ? TEXT("lowerarm_l") : TEXT("lowerarm_r"));
		if (Step == 0 || !Cs.IsValidIndex(Wrist) || !Cs.IsValidIndex(Forearm))
		{
			if (bBatMoved[Hand])
			{
				Parts[Index]->SetRelativeTransform(Piece.OnBone);
				bBatMoved[Hand] = false;
			}
			continue;
		}
		// Where the arm solver put the hand: the handle point a GripPastCm along the forearm.
		const FTransform Mount = Piece.OnBone * Cs[Wrist];
		const FVector At = Cs[Wrist].GetLocation();
		const FVector Fore = (At - Cs[Forearm].GetLocation()).GetSafeNormal();
		const double Scale = World.GetScale3D().GetAbs().Z;
		const FVector Reach = At + Fore * (BbMotion::GripPastCm * Scale);
		const FVector Handle = Knob + Axis * FVector::DotProduct(Reach - Knob, Axis);
		// The hand's own grip axis (knob toward barrel runs from the little finger's side to
		// the thumb's) and the point on it the handle passes through, in the part's frame.
		const double Thumb = Hand == 0 ? 1.0 : -1.0;
		const FVector GripAxis(0, Thumb, 0);
		const FVector GripAt(BatGripCentreX, 0, BatGripCentreZ);
		FQuat Turn = FQuat::FindBetweenNormals(Mount.GetRotation().RotateVector(GripAxis), Axis) * Mount.GetRotation();
		// Roll about the bat so that the palm's heel stays on the side of the handle the wrist
		// is on.
		const FVector ToHandle = Handle - At;
		const FVector Want = (ToHandle - Axis * FVector::DotProduct(ToHandle, Axis)).GetSafeNormal();
		const FVector Now = Turn.RotateVector(GripAt).GetSafeNormal();
		if (!Want.IsNearlyZero())
		{
			Turn = FQuat(Axis, FMath::Atan2(FVector::DotProduct(FVector::CrossProduct(Now, Want), Axis), FVector::DotProduct(Now, Want))) * Turn;
		}
		// Every frame is a pose, so the grip is complete once the hand is a little closed
		// and eases in over the first third of the close.
		const double Fit = FMath::SmoothStep(0.0, 0.4, (double)BatClose[Hand]);
		const FQuat Used = FQuat::Slerp(Mount.GetRotation(), Turn, Fit);
		const FVector Put = FMath::Lerp(Mount.GetLocation(), Handle - Turn.RotateVector(GripAt), Fit);
		const FTransform Fitted(Used, Put);
		Parts[Index]->SetRelativeTransform(Fitted.GetRelativeTransform(Cs[Wrist]));
		bBatMoved[Hand] = true;
	}
}

void ABbFigure::ApplyGrip()
{
	if (MittIndex != INDEX_NONE && HandIndex != INDEX_NONE)
	{
		const auto& Pieces = Shop->Pieces();
		Parts[MittIndex]->SetStaticMesh(Shop->MeshOf(Pieces[MittIndex], Role, MittBend));
		Parts[HandIndex]->SetStaticMesh(Shop->MeshOf(Pieces[HandIndex], Role, HandBend));
	}
}

void ABbFigure::ApplyKit()
{
	if (!Shop)
	{
		return;
	}
	const bool bGlove = Role == EBbRole::Fielder || Role == EBbRole::FirstBaseman || Role == EBbRole::Catcher;
	const bool bBat = Role == EBbRole::Batter || Role == EBbRole::Hitter;
	const bool bHelmet = WearsHelmet();
	if (LineupPaint) LineupPaint->SetScalarParameterValue(TEXT("Helmet"), bHelmet ? 1.f : 0.f);
	// The glove goes on the hand he does not throw with. In a mirror the bones' left is the
	// viewer's right, so it changes bones to stay on the same hand.
	const bool bOnLeftBone = bThrowsLeft == bMirrored;
	MittIndex = HandIndex = INDEX_NONE;
	const TArray<FBbPiece>& Pieces = Shop->Pieces();
	for (int32 I = 0; I < Parts.Num(); ++I)
	{
		if (Pieces[I].bHand)
		{
			const bool bInside = bGlove && ((Pieces[I].Bone == TEXT("hand_l")) == bOnLeftBone);
			Parts[I]->SetVisibility(!bInside);
			if (bGlove && !bInside) HandIndex = I;
			else
			{
				Parts[I]->SetStaticMesh(Shop->MeshOf(Pieces[I]));
				// A new kit starts with open hands where the mannequin has them.
				const int32 Hand = Pieces[I].Bone == TEXT("hand_l") ? 0 : 1;
				BatStep[Hand] = 0;
				bBatMoved[Hand] = false;
				Parts[I]->SetRelativeTransform(Pieces[I].OnBone);
			}
			Parts[I]->SetMaterial(0, Role == EBbRole::Hitter ? Shop->PaintFor(EBbCloth::Gear, Side, 0, 0) : BareHandPaint.Get());
		}
		bool bWorn = true;
		switch (Pieces[I].Wear)
		{
		case EBbWear::Always: bWorn = !Pieces[I].bHand || Parts[I]->IsVisible(); break;
		case EBbWear::Cap: bWorn = !bHelmet; break;
		case EBbWear::Helmet: bWorn = bHelmet; break;
		case EBbWear::HelmetBill: bWorn = bBat; break;
		case EBbWear::LegGuard: bWorn = Role == EBbRole::Hitter; break;
		case EBbWear::Catcher: bWorn = Role == EBbRole::Catcher || (Role == EBbRole::PlateUmpire && Pieces[I].Cloth == EBbCloth::Mask); break;
		case EBbWear::GloveL: bWorn = bGlove && bOnLeftBone; break;
		case EBbWear::GloveR: bWorn = bGlove && !bOnLeftBone; break;
		}
		// Fit the two shell pieces to the BASE skull. Keep the bill, mask
		// and their contact points on the driver's original sockets.
		if (LineupPaint && Pieces[I].Wear == EBbWear::Helmet)
		{
			const bool bLineup = BaseModel == EBbBaseModel::Lineup;
			const FTransform& Mount = Pieces[I].OnBone;
			Parts[I]->SetRelativeLocation(Mount.TransformPosition(FVector(0, bLineup ? -1.5 : 0., 0)));
			Parts[I]->SetRelativeScale3D(bLineup ? FVector(1.07, 1.10, 1.03) : FVector::OneVector);
		}
		// BASE's jersey reaches 18.7 cm forward in the bind, about 7 cm
		// beyond the stock chest. Move both layers on their existing socket.
		if (LineupPaint && Pieces[I].Wear == EBbWear::Catcher && Pieces[I].Cloth == EBbCloth::Gear)
		{
			const FTransform& Mount = Pieces[I].OnBone;
			const double Offset = BaseModel == EBbBaseModel::Lineup ? 7.0 : 0.0;
			Parts[I]->SetRelativeLocation(Mount.TransformPosition(FVector(0, Offset, 0)));
		}
		const bool bKit = Pieces[I].Wear != EBbWear::Always && Pieces[I].Wear != EBbWear::Cap;
		const bool bShow = BaseModel == EBbBaseModel::Legacy || Pieces[I].FirstMitt != INDEX_NONE ||
			(BaseModel == EBbBaseModel::Lineup && (bKit || Pieces[I].bHand));
		Parts[I]->SetVisibility(bWorn && bShow);
		if (bWorn && Pieces[I].FirstMitt != INDEX_NONE)
		{
			MittIndex = I;
		}
	}
	ApplyGrip();
}

void ABbFigure::SetShadows(bool bCast)
{
	if (BaseSkin) BaseSkin->SetCastShadow(bCast);
	for (UStaticMeshComponent* C : Parts)
	{
		C->SetCastShadow(bCast);
	}
}

void ABbFigure::SetMirror(bool bMirror)
{
	if (bMirror != bMirrored)
	{
		bMirrored = bMirror;
		Apply();
		ApplyKit();
		// A mirror turns every face over. The engine keeps a piece's drawing orders from
		// when it was made, facing included, so they are made again; otherwise the figure
		// is drawn inside out (seen in figure_6_turn_mirrored, 2026-11-15).
		for (UStaticMeshComponent* C : Parts)
		{
			C->MarkRenderStateDirty();
		}
	}
}

void ABbFigure::Apply()
{
	// The mannequin faces +Y in its own frame, so its left and right are its X.
	SetActorScale3D(FVector(bMirrored ? -Height : Height, Height, Height));
	if (ChestPaint && Shop)
	{
		ChestPaint->SetTextureParameterValue(TEXT("Tex"), Shop->Jersey(Side, Number, bMirrored));
	}
}
