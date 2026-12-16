#include "BbPose.h"
#include "BbHand.h"
#include "Animation/AnimNodeBase.h"
#include "BonePose.h"
#include "Engine/SkeletalMesh.h"
#include "ReferenceSkeleton.h"

DEFINE_LOG_CATEGORY_STATIC(LogBbPose, Log, All);

namespace
{
	/** The cleats under the ball of the foot are this far ahead of the ankle, cm. */
	constexpr double StudAheadCm = 14.0;
	/** The least angle between the foot and the shin, degrees: a shin leaning 38 degrees over
	 *  a foot with weight on it. And the most a heel is let up to keep to it. */
	constexpr double AnkleLeastDeg = 52.0, HeelMostDeg = 60.0;

	/** The turn that takes the mannequin as it was made (facing +Y, standing along +Z) to
	 *  facing Fwd and standing as nearly along Up as that allows. */
	FQuat Facing(const FVector& Fwd, const FVector& Up)
	{
		const FVector F = Fwd.GetSafeNormal(1e-6, FVector(0, 1, 0));
		FVector U = Up - F * (Up | F);
		if (!U.Normalize())
		{
			U = FMath::Abs(F.Z) < 0.9 ? FVector(0, 0, 1) : FVector(0, -1, 0);
			U = (U - F * (U | F)).GetSafeNormal();
		}
		return FRotationMatrix::MakeFromYZ(F, U).ToQuat();
	}

	/** Two bones of lengths A and B from Root to Target, the middle joint toward Pole: where
	 *  the middle joint goes, and where the end can get to (Target, or as near as it reaches). */
	void TwoBone(const FVector& Root, const FVector& Target, double A, double B, const FVector& Pole, FVector& OutMid, FVector& OutEnd)
	{
		FVector D = Target - Root;
		double L = D.Size();
		if (L < 1e-3)
		{
			D = FVector(0, 0, -1);
			L = 1e-3;
		}
		else
		{
			D /= L;
		}
		const double Lc = FMath::Clamp(L, FMath::Abs(A - B) + 0.5, A + B - 0.05);
		const double X = (A * A - B * B + Lc * Lc) / (2.0 * Lc);
		const double H = FMath::Sqrt(FMath::Max(0.0, A * A - X * X));
		FVector P = Pole - D * (Pole | D);
		if (!P.Normalize())
		{
			P = FVector(0, 1, 0) - D * D.Y;
			if (!P.Normalize())
			{
				P = FVector(1, 0, 0);
			}
		}
		OutMid = Root + D * X + P * H;
		OutEnd = Root + D * Lc;
	}

	double Smooth(double A, double B, double X)
	{
		const double U = FMath::Clamp((X - A) / (B - A), 0.0, 1.0);
		return U * U * (3.0 - 2.0 * U);
	}
}

bool FBbSkeleton::Init(const USkeletalMesh* Mesh)
{
	bOk = false;
	if (!Mesh)
	{
		return false;
	}
	const FReferenceSkeleton& Ref = Mesh->GetRefSkeleton();
	const int32 N = Ref.GetNum();
	Bones.SetNum(N);
	for (int32 I = 0; I < N; ++I)
	{
		FBone& B = Bones[I];
		B.Parent = Ref.GetParentIndex(I);
		B.RefLocal = Ref.GetRefBonePose()[I];
		B.Ref = B.Parent >= 0 ? B.RefLocal * Bones[B.Parent].Ref : B.RefLocal;
	}
	bool bAll = true;
	auto Find = [&](const FString& Name)
	{
		const int32 I = Ref.FindBoneIndex(FName(*Name));
		if (I == INDEX_NONE)
		{
			UE_LOG(LogBbPose, Warning, TEXT("The mannequin has no bone %s: no coded motions"), *Name);
			bAll = false;
		}
		return I;
	};
	auto Mark = [&](const FString& Name, ERole Role, int32 Side, float Share, const FString& Next)
	{
		const int32 I = Find(Name);
		if (I == INDEX_NONE)
		{
			return I;
		}
		Bones[I].Role = Role;
		Bones[I].Side = Side;
		Bones[I].Share = Share;
		if (!Next.IsEmpty())
		{
			const int32 J = Find(Next);
			if (J != INDEX_NONE)
			{
				Bones[I].Along = (Bones[J].Ref.GetLocation() - Bones[I].Ref.GetLocation()).GetSafeNormal();
			}
		}
		return I;
	};
	PelvisIndex = Mark(TEXT("pelvis"), Pelvis, 0, 0.f, FString());
	for (int32 K = 1; K <= 5; ++K)
	{
		SpineTopIndex = Mark(FString::Printf(TEXT("spine_%02d"), K), Spine, 0, K / 5.f, FString());
	}
	Mark(TEXT("neck_01"), Neck, 0, 1.f / 3.f, FString());
	Mark(TEXT("neck_02"), Neck, 0, 2.f / 3.f, FString());
	Mark(TEXT("head"), Head, 0, 1.f, FString());
	for (int32 Side = 0; Side < 2; ++Side)
	{
		const TCHAR* S = Side == 0 ? TEXT("_l") : TEXT("_r");
		const int32 Upper = Mark(FString(TEXT("upperarm")) + S, UpperArm0, Side, 0.f, FString(TEXT("lowerarm")) + S);
		const int32 Lower = Mark(FString(TEXT("lowerarm")) + S, LowerArm0, Side, 0.f, FString(TEXT("hand")) + S);
		const int32 Hand = Mark(FString(TEXT("hand")) + S, Hand0, Side, 0.f, FString(TEXT("middle_01")) + S);
		const int32 Hip = Mark(FString(TEXT("thigh")) + S, Thigh0, Side, 0.f, FString(TEXT("calf")) + S);
		const int32 Shin = Mark(FString(TEXT("calf")) + S, Calf0, Side, 0.f, FString(TEXT("foot")) + S);
		const int32 Foot = Mark(FString(TEXT("foot")) + S, Foot0, Side, 0.f, FString());
		BallIndices[Side] = Mark(FString(TEXT("ball")) + S, Ball0, Side, 0.f, FString());
		if (!bAll)
		{
			return false;
		}
		PalmAxis[Side] = FBbHandFrame::FromRef(Ref, S, Bones[Hand].Ref.GetLocation(), Bones[Hand].Along,
			[&](int32 I) { return Bones[I].Ref.GetLocation(); }).Palm;
		FootIndices[Side] = Foot;
		ThighIndices[Side] = Hip;
		// Ball of the shoe on level ground, in the foot bone's own frame.
		const FVector Ankle = Bones[Foot].Ref.GetLocation();
		Studs[Side] = Bones[Foot].Ref.InverseTransformPosition(FVector(Ankle.X, Ankle.Y + StudAheadCm, 0));
		if (Side == 0)
		{
			UpperArm = (Bones[Lower].Ref.GetLocation() - Bones[Upper].Ref.GetLocation()).Size();
			ForeArm = (Bones[Hand].Ref.GetLocation() - Bones[Lower].Ref.GetLocation()).Size();
			Thigh = (Bones[Shin].Ref.GetLocation() - Bones[Hip].Ref.GetLocation()).Size();
			Calf = (Bones[Foot].Ref.GetLocation() - Bones[Shin].Ref.GetLocation()).Size();
			AnkleZ = Bones[Foot].Ref.GetLocation().Z;
		}
	}
	UE_LOG(LogBbPose, Display, TEXT("BB_POSE skeleton: %d bones; upper arm %.1f forearm %.1f thigh %.1f calf %.1f ankle %.1f cm"), N, UpperArm, ForeArm, Thigh, Calf, AnkleZ);
	bOk = bAll;
	return bOk;
}

TArray<bool> FBbSkeleton::UpperBones() const
{
	// Everything from the first bone of the spine up and out.
	TArray<bool> Out;
	Out.SetNum(Bones.Num());
	for (int32 I = 0; I < Bones.Num(); ++I)
	{
		Out[I] = Bones[I].Role == Spine || (Bones[I].Parent >= 0 && Out[Bones[I].Parent]);
	}
	return Out;
}

void FBbSkeleton::PelvisFacing(const FTransform& Bone, FVector& OutFwd, FVector& OutUp) const
{
	const FQuat D = Bones.IsValidIndex(PelvisIndex) ? Bone.GetRotation() * Bones[PelvisIndex].Ref.GetRotation().Inverse() : FQuat::Identity;
	OutFwd = D.RotateVector(FVector(0, 1, 0));
	OutUp = D.RotateVector(FVector(0, 0, 1));
}

namespace
{
	/** How far the upper arm is turned about itself, degrees: carry the hanging arm's
	 *  forward-pointing forearm round with the upper arm by the shortest way, and see how far
	 *  the forearm is turned from it. Positive is the forearm swung away from the body's middle. */
	double ArmTurnDeg(const FQuat& Chest, const FVector& Shoulder, const FVector& Elbow, const FVector& Wrist, int32 Sd)
	{
		const FVector U = Chest.UnrotateVector((Elbow - Shoulder).GetSafeNormal(1e-6, FVector(0, 0, -1)));
		const FVector F = Chest.UnrotateVector((Wrist - Elbow).GetSafeNormal(1e-6, U));
		const FVector Rest = FQuat::FindBetweenNormals(FVector(0, 0, -1), U).RotateVector(FVector(0, 1, 0));
		const FVector Now = (F - U * (F | U)).GetSafeNormal(1e-6, Rest);
		return FMath::RadiansToDegrees(FMath::Atan2((Rest ^ Now) | U, Rest | Now)) * (Sd == 0 ? 1.0 : -1.0);
	}
}

void FBbSkeleton::Solve(const FBbStick& S, const FBbReach& Reach, TArray<FTransform>& OutLocal, FVector OutHold[2], FVector OutWrist[2]) const
{
	const int32 N = Bones.Num();
	OutLocal.SetNum(N);
	TArray<FTransform, TInlineAllocator<128>> Cs;
	Cs.SetNum(N);
	const FQuat Dh = Facing(S.HeadFwd, S.HeadUp);
	FQuat Dp = Facing(S.PelvisFwd, S.PelvisUp), Dc = Facing(S.ChestFwd, S.ChestUp);
	FVector PelvisAt = S.Pelvis;
	Note = FSolveNote();
	const bool bBody = Reach.bBody;
	auto BendDeg = [](const FVector& A, const FVector& Mid, const FVector& B)
	{
		return FMath::RadiansToDegrees(FMath::Acos(FMath::Clamp((Mid - A).GetSafeNormal() | (B - Mid).GetSafeNormal(), -1.0, 1.0)));
	};
	auto Between = [](const FVector& A, const FVector& B)
	{
		return FMath::Acos(FMath::Clamp(A | B, -1.0, 1.0));
	};
	// A unit vector turned toward another by no more than an angle.
	auto Toward = [&](const FVector& A, const FVector& B, double Most)
	{
		const double Angle = Between(A, B);
		if (Angle <= Most || Angle < 1e-4)
		{
			return B;
		}
		const FVector Axis = (A ^ B).GetSafeNormal();
		return Axis.IsNearlyZero() ? A : FQuat(Axis, Most).RotateVector(A);
	};
	// Twice over: the first pass finds how far short an arm falls of a point it must reach,
	// and the second moves the whole body that far (the legs take it up). With a lean
	// (FBbReach::Lean) three times: the trunk is leaned for its share after the first, what is
	// still short after the second moves the body, and the third is the pose.
	const double Lean = FMath::Clamp((double)Reach.Lean, 0.0, 1.0);
	// (A ball on the ground gets one more: the hips keep to the height a fielder holds if the
	// glove can get there, and go lower only when nothing else will put it on the ball.)
	const int32 Passes = Reach.bScoop && bBody ? 4 : Lean > 0.0 || Reach.bScoop ? 3 : 2;
	// A neck turns the head about 75 degrees from the chest and no more: when the trunk
	// folds for a ball on the ground, the head comes down with it and the eyes do the rest.
	auto HeadTurned = [&]() -> FQuat
	{
		if (!bBody)
		{
			return Dh;
		}
		FQuat Rel = Dc.Inverse() * Dh;
		Rel.EnforceShortestArcWith(FQuat::Identity);
		const double Angle = Rel.GetAngle(), Most = FMath::DegreesToRadians(75.0);
		return Angle > Most ? Dc * FQuat::Slerp(FQuat::Identity, Rel, Most / Angle) : Dh;
	};
	FVector ShoulderMid = FVector::ZeroVector;
	for (int32 Pass = 0; Pass < Passes; ++Pass)
	{
		FVector Shift = FVector::ZeroVector;
		ShoulderMid = FVector::ZeroVector;
		// The limbs' joints and turns, found at the first bone of each and used by the rest.
		FVector Mid[2][2], End[2][2], Point[2], Toe[2], PoleUsed[2];
		FQuat TurnA[2][2], TurnB[2][2];
		// The legs first: the arms have to keep out of them. A man's knee points where his
		// foot does, give or take. (The ball of each foot stays exactly where the pose plants
		// it; the heel comes up when the ankle will bend no farther.)
		FVector HipAt[2], AnkleWant[2];
		FQuat HeelRoll[2] = { FQuat::Identity, FQuat::Identity };
		for (int32 Sd = 0; Sd < 2; ++Sd)
		{
			const FTransform Root(Dp * Bones[PelvisIndex].Ref.GetRotation(), PelvisAt);
			HipAt[Sd] = (Bones[ThighIndices[Sd]].RefLocal * Root).GetLocation();
			FVector Pole = S.Knee[Sd];
			Toe[Sd] = S.Toe[Sd].GetSafeNormal(1e-6, FVector(0, 1, 0));
			AnkleWant[Sd] = S.Ankle[Sd];
			TwoBone(HipAt[Sd], AnkleWant[Sd], Thigh, Calf, Pole, Mid[1][Sd], End[1][Sd]);
			for (int32 K = 0; K < 2 && bBody; ++K)
			{
				const FVector Leg = (End[1][Sd] - HipAt[Sd]).GetSafeNormal(1e-6, FVector(0, 0, -1));
				bool bAgain = false;
				// The knee toward the toe.
				const FVector KneeOut = (Mid[1][Sd] - HipAt[Sd]) - Leg * ((Mid[1][Sd] - HipAt[Sd]) | Leg);
				const FVector ToeOut = Toe[Sd] - Leg * (Toe[Sd] | Leg);
				if (KneeOut.SizeSquared() > 16.0 && ToeOut.SizeSquared() > 0.09)
				{
					const FVector From = KneeOut.GetSafeNormal(), To = ToeOut.GetSafeNormal();
					const double Off = Between(From, To) - FMath::DegreesToRadians(48.0);
					if (Off > 0.005)
					{
						Pole = FQuat((From ^ To).GetSafeNormal(1e-6, Leg), Off).RotateVector(From);
						bAgain = true;
					}
				}
				if (!bAgain)
				{
					break;
				}
				TwoBone(HipAt[Sd], AnkleWant[Sd], Thigh, Calf, Pole, Mid[1][Sd], End[1][Sd]);
			}
			Note.HeelUp[Sd] = 0.0;
			if (bBody)
			{
				// The ankle: with weight on the foot the shin leans over it about 38 degrees
				// and no more (docs/research/body/12-trunk-bending-and-feet.md, D1). Past
				// that the heel comes up: the foot rolls about the cleats under its ball,
				// which stay where they are, and the leg is solved again to the ankle's new
				// place. Each turn of the loop rolls by what the ankle is still short. (Never
				// more than half again what the flat foot was short: a heel coming up bends
				// the knee, which leans the shin, which asks for more heel, and with the leg
				// nearly straight a few degrees short would turn into twenty and back again
				// from one frame to the next.)
				const FVector Flat = Toe[Sd];
				const FVector Sole = (FVector::UpVector - Flat * Flat.Z).GetSafeNormal(1e-6, FVector::UpVector);
				const FVector Across = (Sole ^ Flat).GetSafeNormal();
				const FVector Cleats = S.Ankle[Sd] + Flat * StudAheadCm - Sole * AnkleZ;
				// (Half a degree inside the limit, so that what is left of the loop's last step
				// does not leave the ankle a hair past it.)
				const double Least = FMath::DegreesToRadians(AnkleLeastDeg + 0.5), Most = FMath::DegreesToRadians(HeelMostDeg);
				double Roll = 0.0, Cap = 0.0;
				for (int32 K = 0; K < 8 && !Across.IsNearlyZero(); ++K)
				{
					const FVector Shin = (End[1][Sd] - Mid[1][Sd]).GetSafeNormal(1e-6, FVector(0, 0, -1));
					const double Lack = Least - Between(-Shin, Toe[Sd]);
					Cap = K == 0 ? FMath::Min(Most, 1.5 * FMath::Max(Lack, 0.0)) : Cap;
					const double Next = FMath::Clamp(Roll + Lack, 0.0, Cap);
					if (FMath::Abs(Next - Roll) < 0.002)
					{
						break;
					}
					Roll = Next;
					HeelRoll[Sd] = FQuat(Across, Roll);
					Toe[Sd] = HeelRoll[Sd].RotateVector(Flat);
					AnkleWant[Sd] = Cleats + HeelRoll[Sd].RotateVector(S.Ankle[Sd] - Cleats);
					TwoBone(HipAt[Sd], AnkleWant[Sd], Thigh, Calf, Pole, Mid[1][Sd], End[1][Sd]);
				}
				Note.HeelUp[Sd] = FMath::RadiansToDegrees(Roll);
			}
		}
		// What an arm has to keep out of: the trunk (an oval about the spine, wider than it
		// is deep, turned with the hips below and the chest above), the legs and the head.
		FVector TrunkLow = PelvisAt, TrunkUp(0, 0, 1);
		double TrunkTall = 50.0;
		FVector SkullAt = FVector::ZeroVector;
		bool bTrunk = false;
		// (No wider than the arm's own shoulder is out from the spine: an arm hanging straight
		// down from its shoulder is beside the trunk, not in it.)
		double ArmWide = 1e3;
		auto Deepest = [&](const FVector& X, double R, FVector& OutAway)
		{
			double Most = -1e3;
			auto Rod = [&](const FVector& A, const FVector& B, double RA, double RB)
			{
				const FVector AB = B - A;
				const double L2 = AB.SizeSquared();
				const double U = L2 > 1e-6 ? FMath::Clamp(((X - A) | AB) / L2, 0.0, 1.0) : 0.0;
				const FVector V = X - (A + AB * U);
				const double Far = V.Size();
				const double Depth = FMath::Lerp(RA, RB, U) + R - Far;
				if (Depth > Most)
				{
					Most = Depth;
					OutAway = Far > 1e-3 ? V / Far : FVector(0, 1, 0);
				}
			};
			if (bTrunk)
			{
				const FVector V = X - TrunkLow;
				const double H = (V | TrunkUp) / TrunkTall;
				if (H > 0.02 && H < 0.96)
				{
					const FQuat Turn = FQuat::Slerp(Dp, Dc, FMath::SmoothStep(0.2, 0.8, H));
					FVector Side = Turn.RotateVector(FVector(1, 0, 0));
					Side = (Side - TrunkUp * (Side | TrunkUp)).GetSafeNormal(1e-6, FVector(1, 0, 0));
					const FVector Front = TrunkUp ^ Side;
					const double Wide = FMath::Min(15.4 + R, ArmWide), Deep = 10.6 + R;
					const double Ax = (V | Side) / Wide, Ay = (V | Front) / Deep;
					// (The ends are rounded off, so a hand below the belt is let by.)
					const double Cap = FMath::Min(FMath::SmoothStep(0.02, 0.14, H), 1.0);
					const double Depth = (1.0 - FMath::Sqrt(Ax * Ax + Ay * Ay)) * Deep * Cap;
					if (Depth > Most)
					{
						Most = Depth;
						OutAway = (Side * (Ax / Wide) + Front * (Ay / Deep)).GetSafeNormal(1e-9, Front);
					}
				}
				Rod(SkullAt, SkullAt, 9.3, 9.3);
			}
			for (int32 Leg = 0; Leg < 2; ++Leg)
			{
				Rod(HipAt[Leg], Mid[1][Leg], 9.4, 6.9);
				Rod(Mid[1][Leg], End[1][Leg], 6.3, 4.6);
			}
			return Most;
		};
		for (int32 I = 0; I < N; ++I)
		{
			const FBone& B = Bones[I];
			const FTransform Fk = B.Parent >= 0 ? B.RefLocal * Cs[B.Parent] : B.RefLocal;
			const FQuat Ref = B.Ref.GetRotation();
			switch (B.Role)
			{
			case Pelvis:
				Cs[I] = FTransform(Dp * Ref, PelvisAt);
				break;
			case Spine:
				Cs[I] = FTransform(FQuat::Slerp(Dp, Dc, B.Share) * Ref, Fk.GetLocation());
				if (I == SpineTopIndex)
				{
					const FVector Top = Fk.GetLocation() + Dc.RotateVector(FVector(0, 0, 9));
					TrunkLow = PelvisAt - Dp.RotateVector(FVector(0, 0, 5));
					TrunkTall = FMath::Max((Top - TrunkLow).Size(), 1.0);
					TrunkUp = (Top - TrunkLow) / TrunkTall;
					SkullAt = Top + Dc.RotateVector(FVector(0, 0, 7)) + HeadTurned().RotateVector(FVector(0, 1.5, 11));
					bTrunk = true;
				}
				break;
			case Neck:
			case Head:
				Cs[I] = FTransform(FQuat::Slerp(Dc, HeadTurned(), B.Share) * Ref, Fk.GetLocation());
				if (B.Role == Head)
				{
					Note.Head = Fk.GetLocation();
				}
				else if (B.Share < 0.5f)
				{
					Note.Neck = Fk.GetLocation();
				}
				break;
			case UpperArm0:
			{
				const int32 Sd = B.Side;
				const FVector Shoulder = Fk.GetLocation();
				ArmWide = FMath::Max(FMath::Abs((Shoulder - TrunkLow) | Dc.RotateVector(FVector(1, 0, 0))) - 0.3, 8.0);
				ShoulderMid += 0.5 * Shoulder;
				Note.Shoulder[Sd] = Shoulder;
				const FVector Posed = Shoulder + Dc.RotateVector(S.Wrist[Sd]);
				FVector Want = Posed;
				FVector Pole = Dc.RotateVector(S.Elbow[Sd]);
				const float W = Reach.Weight[Sd];
				const bool bExchange = Reach.bTransfer && Sd == 1;
				// The glove's pocket on a ball: the wrist is the pocket's length back along the
				// fingers, wherever they come to point.
				const bool bPocket = Sd == 0 && W > 0.f && Reach.PocketCm > 0.f && !S.Fingers[0].IsNearlyZero();
				const FVector Asked = S.Fingers[Sd].GetSafeNormal();
				const FVector BallAt = bPocket ? Reach.At[0] + Asked * Reach.PocketCm : FVector::ZeroVector;
				FVector Fingers = Asked;
				auto Aim = [&]()
				{
					Want = Posed;
					if (W > 0.f && !bExchange)
					{
						const FVector Target = bPocket ? BallAt - Fingers * Reach.PocketCm : Reach.At[Sd];
						const FVector To = Target - Shoulder;
						Want = FMath::Lerp(Posed, Target - To.GetSafeNormal() * Reach.Past[Sd], (double)W);
					}
				};
				Aim();
				if (W > 0.f && !bExchange)
				{
					const FVector To = Want - Shoulder;
					const FVector Full = (bPocket ? BallAt - Fingers * Reach.PocketCm : Reach.At[Sd]) - Shoulder;
					const double Short = (Full.Size() - Reach.Past[Sd]) - 0.97 * (UpperArm + ForeArm);
					if (Pass < Passes - 1 && Short > 0.0)
					{
						const FVector Need = Full.GetSafeNormal() * Short * W;
						// Combine two-arm reach shortfalls without double-counting along a shared
						// axis (e.g. both hands reaching out front on a swing), while preserving
						// exact single-arm behavior for pitching, catching, and fielding.
						auto MergeAxis = [](double A, double B)
						{
							return (A * B > 0.0) ? (FMath::Abs(A) >= FMath::Abs(B) ? A : B) : (A + B);
						};
						Shift.X = MergeAxis(Shift.X, Need.X);
						Shift.Y = MergeAxis(Shift.Y, Need.Y);
						Shift.Z = MergeAxis(Shift.Z, Need.Z);
					}
				}
				TwoBone(Shoulder, Want, UpperArm, ForeArm, Pole, Mid[0][Sd], End[0][Sd]);
				if (bExchange)
				{
					// Enter and withdraw through the opening. Keep the wrist a
					// hand length outside the pocket even with the elbow folded.
					const FVector Outside = Reach.At[Sd] + Reach.Palm * (Reach.Past[Sd] + 10. * (1 - W));
					Want = FMath::Lerp(Want, Outside, double(W));
					TwoBone(Shoulder, Want, UpperArm, ForeArm, Pole, Mid[0][Sd], End[0][Sd]);
				}
				// What he holds sits on along the forearm, which is not the line from the
				// shoulder when the elbow is bent: the wrist is moved until it is on the point.
				for (int32 K = 0; K < 3 && !bExchange && W > 0.f && Reach.Past[Sd] > 0.f; ++K)
				{
					const FVector At = Reach.At[Sd] - (End[0][Sd] - Mid[0][Sd]).GetSafeNormal() * Reach.Past[Sd];
					Want = FMath::Lerp(Posed, At, (double)W);
					TwoBone(Shoulder, Want, UpperArm, ForeArm, Pole, Mid[0][Sd], End[0][Sd]);
				}
				// How much of the pose's hand shows: its fingers' length is its weight, so a
				// hand easing into a catch turns from where the forearm carries it.
				const double Hand = bExchange ? 0.0 : FMath::Min(S.Fingers[Sd].Size(), 1.0) * (Sd == 0 && !Reach.Palm.IsNearlyZero() ? FMath::Clamp((double)Reach.PalmWeight, 0.0, 1.0) : 1.0);
				const bool bPalm = Sd == 0 && !Reach.Palm.IsNearlyZero() && Hand > 0.0;
				if (bBody && bPalm)
				{
					// The forearm turns the palm a quarter turn either way from thumb up and no
					// more; past that the elbow swings round, as a man's does for a backhand.
					const FVector Line = (End[0][Sd] - Shoulder).GetSafeNormal(1e-6, FVector(0, 1, 0));
					const FVector Face = Reach.Palm - Line * (Reach.Palm | Line);
					const FVector Now = Pole - Line * (Pole | Line);
					if (Face.SizeSquared() > 0.12 && Now.SizeSquared() > 1e-4)
					{
						const FVector Best = (Face.GetSafeNormal() ^ Line).GetSafeNormal();
						const FVector From = Now.GetSafeNormal();
						double Off = (Between(From, Best) - FMath::DegreesToRadians(78.0)) * Hand * FMath::SmoothStep(0.12, 0.5, Face.SizeSquared());
						if (Off > 0.005)
						{
							// (As far as the shoulder turns the arm in or out, and no farther: what
							// is left the palm goes without.)
							const FVector Axis = (From ^ Best).GetSafeNormal(1e-6, Line);
							const FVector PoleWas = Pole;
							for (int32 K = 0; K < 5; ++K)
							{
								Pole = FQuat(Axis, Off).RotateVector(From);
								TwoBone(Shoulder, Want, UpperArm, ForeArm, Pole, Mid[0][Sd], End[0][Sd]);
								const double Turn = ArmTurnDeg(Dc, Shoulder, Mid[0][Sd], End[0][Sd], Sd);
								if (Turn > -92.0 && Turn < 172.0)
								{
									break;
								}
								Off *= 0.6;
								if (K == 4)
								{
									Off = 0.0;
									Pole = PoleWas;
									TwoBone(Shoulder, Want, UpperArm, ForeArm, Pole, Mid[0][Sd], End[0][Sd]);
								}
							}
							Note.ElbowSwung[Sd] = FMath::RadiansToDegrees(Off);
						}
					}
				}
				// The wrist bends about 65 degrees: fingers asked to point farther from the
				// forearm than that come round toward it, in the palm's own plane first so
				// that the pocket stays open to the ball.
				auto Ease = [&]()
				{
					const FVector Fore = (End[0][Sd] - Mid[0][Sd]).GetSafeNormal(1e-6, FVector(0, 0, -1));
					FVector Out = Hand > 0.0 ? FMath::Lerp(Fore, Asked, Hand).GetSafeNormal(1e-6, Fore) : Fore;
					if (bBody && Hand > 0.0)
					{
						const double Most = FMath::DegreesToRadians(65.0);
						if (Between(Fore, Out) > Most)
						{
							// Straight toward the forearm is the least the hand has to give.
							const FVector Least = Toward(Fore, Out, Most);
							FVector Open = Least;
							const FVector Flat = bPalm ? Fore - Reach.Palm * (Fore | Reach.Palm) : FVector::ZeroVector;
							if (Flat.SizeSquared() > 0.25)
							{
								// Or round in the palm's own plane, which keeps the pocket square
								// to the ball: taken when it costs little more.
								const FVector Near = Flat.GetSafeNormal();
								const FVector Axis = (Out ^ Near).GetSafeNormal();
								const double All = Between(Out, Near);
								if (!Axis.IsNearlyZero() && Between(Fore, Near) < Most)
								{
									double Lo = 0.0, Hi = All;
									for (int32 K = 0; K < 8; ++K)
									{
										const double Try = 0.5 * (Lo + Hi);
										(Between(Fore, FQuat(Axis, Try).RotateVector(Out)) > Most ? Lo : Hi) = Try;
									}
									Open = FQuat(Axis, Hi).RotateVector(Out);
								}
							}
							const bool bRound = Flat.SizeSquared() > 0.25 && Between(Fore, Open) <= Most + 0.01;
							const FVector Eased = bRound && Between(Open, Out) < Between(Least, Out) + FMath::DegreesToRadians(15.0) ? Open : Least;
							// With the glove on a ball the pocket stays square to it (invariant 4):
							// the fingers come round in its plane, or are left as the pose has them.
							const double Catching = Sd == 0 ? FMath::SmoothStep(0.5, 0.95, (double)FMath::Max(W, Reach.Handoff)) : 0.0;
							const FVector Held = bRound ? Open : Out;
							Out = Catching <= 0.0 ? Eased : FQuat::Slerp(FQuat::Identity, FQuat::FindBetweenNormals(Eased, Held), Catching).RotateVector(Eased);
						}
					}
					return Out;
				};
				Fingers = Ease();
				for (int32 K = 0; K < 3 && bPocket && bBody; ++K)
				{
					if (Between(Fingers, Asked) < 0.01)
					{
						break;
					}
					Aim();
					TwoBone(Shoulder, Want, UpperArm, ForeArm, Pole, Mid[0][Sd], End[0][Sd]);
					Fingers = Ease();
				}
				Note.WristEased[Sd] = Hand > 0.0 ? FMath::RadiansToDegrees(Between(Fingers, FMath::Lerp((End[0][Sd] - Mid[0][Sd]).GetSafeNormal(1e-6, FVector(0, 0, -1)), Asked, Hand).GetSafeNormal(1e-6, Asked))) : 0.0;
				if (bBody && bTrunk)
				{
					// Nothing of the arm inside the trunk, a leg or the head. A hand that is
					// free to be anywhere is moved out the nearest way; the elbow of an arm
					// whose hand has somewhere to be swings clear.
					const double Free = bExchange ? 0.0 : 1.0 - FMath::Clamp(2.0 * (double)W, 0.0, 1.0);
					// (Sized so that an arm hanging at his side, glove against the thigh, is let be:
					// flesh and leather rest against the body, they do not stand off it.)
					const double PadR = Sd == 0 ? 5.0 : 3.0, PadAt = Sd == 0 ? 11.0 : 6.0;
					for (int32 K = 0; K < 4; ++K)
					{
						bool bMoved = false;
						FVector Away;
						if (Free > 0.0)
						{
							const FVector Fore = End[0][Sd] - Mid[0][Sd];
							const FVector Spots[4] = { End[0][Sd] + Fingers * PadAt, End[0][Sd], Mid[0][Sd] + Fore * 0.55, Mid[0][Sd] };
							const double Radii[4] = { PadR, 2.8, 3.0, 3.0 }, Gain[4] = { 1.0, 1.0, 1.6, 1.2 };
							FVector Push = FVector::ZeroVector;
							for (int32 J = 0; J < 4; ++J)
							{
								const double Depth = Deepest(Spots[J], Radii[J], Away);
								if (Depth > 0.0)
								{
									Push += Away * ((Depth + 0.3) * Gain[J] * Free);
								}
							}
							if (!Push.IsNearlyZero(0.05))
							{
								Push = Push.GetClampedToMaxSize(12.0);
								Want += Push;
								Note.Pushed[Sd] += Push.Size();
								bMoved = true;
							}
						}
						{
							const FVector Line = (End[0][Sd] - Shoulder).GetSafeNormal(1e-6, FVector(0, 1, 0));
							const FVector Upper = Mid[0][Sd] - Shoulder, Fore = End[0][Sd] - Mid[0][Sd];
							const FVector Spots[3] = { Mid[0][Sd], Shoulder + Upper * 0.7, Mid[0][Sd] + Fore * 0.3 };
							const double Radii[3] = { 3.0, 3.0, 3.0 };
							const double Out = FMath::Max((Mid[0][Sd] - Shoulder - Line * ((Mid[0][Sd] - Shoulder) | Line)).Size(), 6.0);
							FVector Swing = FVector::ZeroVector;
							for (int32 J = 0; J < 3; ++J)
							{
								const double Depth = Deepest(Spots[J], Radii[J], Away);
								if (Depth > 0.0)
								{
									Swing += (Away - Line * (Away | Line)) * ((Depth + 0.3) / Out);
								}
							}
							if (!Swing.IsNearlyZero(0.005))
							{
								const FVector Now = (Pole - Line * (Pole | Line)).GetSafeNormal(1e-6, Away);
								Pole = (Now + Swing.GetClampedToMaxSize(0.7)).GetSafeNormal(1e-6, Now);
								bMoved = true;
							}
						}
						if (!bMoved)
						{
							break;
						}
						TwoBone(Shoulder, Want, UpperArm, ForeArm, Pole, Mid[0][Sd], End[0][Sd]);
						if (!bPocket)
						{
							Fingers = Ease();
						}
					}
				}
				Point[Sd] = Fingers;
				PoleUsed[Sd] = Pole;
				TurnA[0][Sd] = FQuat::FindBetweenNormals(Dc.RotateVector(B.Along), (Mid[0][Sd] - Shoulder).GetSafeNormal()) * Dc;
				Cs[I] = FTransform(TurnA[0][Sd] * Ref, Shoulder);
				Note.ElbowDeg[Sd] = BendDeg(Shoulder, Mid[0][Sd], End[0][Sd]);
				Note.Elbow[Sd] = Mid[0][Sd];
				break;
			}
			case LowerArm0:
			{
				const int32 Sd = B.Side;
				TurnB[0][Sd] = FQuat::FindBetweenNormals(TurnA[0][Sd].RotateVector(B.Along), (End[0][Sd] - Mid[0][Sd]).GetSafeNormal()) * TurnA[0][Sd];
				Cs[I] = FTransform(TurnB[0][Sd] * Ref, Mid[0][Sd]);
				break;
			}
			case Hand0:
			{
				const int32 Sd = B.Side;
				FQuat Turn = TurnB[0][Sd];
				// The hand mesh points along the middle knuckle in the bind
				// pose. Even at a neutral wrist that differs from the ulna.
				const FVector Fore = (End[0][Sd] - Mid[0][Sd]).GetSafeNormal();
				const bool bTaking = Sd == 1 && Reach.bTransfer;
				FVector Aimed = bTaking ? FMath::Lerp(Fore, -Reach.Palm, double(Reach.Weight[1])).GetSafeNormal(1e-6, Fore) : Point[Sd];
				Turn = FQuat::FindBetweenNormals(Turn.RotateVector(B.Along), Aimed) * Turn;
				// Which way the palm faces. Left alone, a forearm carries the hand thumb up:
				// the palm faces across the elbow's hinge, toward the body's middle. A glove
				// held to a ball faces it, as far as the forearm can turn (the elbow has
				// already swung round for the rest).
				const FVector Upper = (Mid[0][Sd] - Note.Shoulder[Sd]).GetSafeNormal();
				FVector Hinge = Upper ^ Fore;
				if (Hinge.SizeSquared() < 0.01)
				{
					Hinge = (bBody ? PoleUsed[Sd] : Dc.RotateVector(S.Elbow[Sd])) ^ Fore;
				}
				const FVector Thumb = (Hinge.GetSafeNormal(1e-6, FVector(1, 0, 0)) * (Sd == 0 ? -1.0 : 1.0));
				const FVector Rest = FVector::VectorPlaneProject(Thumb, Aimed).GetSafeNormal();
				const FVector From = Turn.RotateVector(PalmAxis[Sd]);
				FVector To = Rest;
				if (Sd == 0 && !Reach.Palm.IsNearlyZero())
				{
					const FVector Face = FVector::VectorPlaneProject(Reach.Palm, Aimed).GetSafeNormal();
					const double Weight = FMath::Clamp((double)Reach.PalmWeight, 0.0, 1.0) * FMath::Min(S.Fingers[0].Size(), 1.0);
					if (!bBody)
					{
						To = Face;
					}
					else if (!Face.IsNearlyZero() && !Rest.IsNearlyZero())
					{
						// (A straight arm turns as one piece from the shoulder, and farther.)
						// With the glove on a ball the pocket faces it squarely (invariant 4); the
						// elbow has already come round as far as the shoulder lets it.
						const double Most = FMath::DegreesToRadians(FMath::Lerp(FMath::Lerp(150.0, 98.0, FMath::SmoothStep(8.0, 35.0, Note.ElbowDeg[Sd])), 180.0,
							FMath::SmoothStep(0.5, 0.95, (double)FMath::Max(Reach.Weight[0], Reach.Handoff))));
						To = Toward(Rest, Face, FMath::Min(Most, Between(Rest, Face) * Weight));
					}
					else if (!Face.IsNearlyZero())
					{
						To = Face;
					}
				}
				else if (!bBody)
				{
					To = FVector::ZeroVector;
				}
				if (!To.IsNearlyZero())
				{
					const double Roll = FMath::Atan2((From ^ To) | Aimed, From | To);
					Turn = FQuat(Aimed, Roll) * Turn;
				}
				Cs[I] = FTransform(Turn * Ref, End[0][Sd]);
				OutWrist[Sd] = End[0][Sd];
				Note.Wrist[Sd] = End[0][Sd];
				Note.Fingers[Sd] = Turn.RotateVector(B.Along);
				Note.PalmOut[Sd] = Turn.RotateVector(PalmAxis[Sd]);
				OutHold[Sd] = End[0][Sd] + (bTaking ? Aimed : Fore) * BbMotion::BallInHandCm;
				if (Sd == 0)
				{
					Note.Palm = Turn.RotateVector(PalmAxis[Sd]);
				}
				break;
			}
			case Thigh0:
			{
				const int32 Sd = B.Side;
				const FVector Hip = HipAt[Sd];
				TurnA[1][Sd] = FQuat::FindBetweenNormals(Dp.RotateVector(B.Along), (Mid[1][Sd] - Hip).GetSafeNormal()) * Dp;
				Cs[I] = FTransform(TurnA[1][Sd] * Ref, Hip);
				Note.KneeDeg[Sd] = BendDeg(Hip, Mid[1][Sd], End[1][Sd]);
				Note.Hip[Sd] = Hip;
				Note.Knee[Sd] = Mid[1][Sd];
				Note.Ankle[Sd] = End[1][Sd];
				Note.LegShort[Sd] = (AnkleWant[Sd] - End[1][Sd]).Size();
				break;
			}
			case Calf0:
			{
				const int32 Sd = B.Side;
				TurnB[1][Sd] = FQuat::FindBetweenNormals(TurnA[1][Sd].RotateVector(B.Along), (End[1][Sd] - Mid[1][Sd]).GetSafeNormal()) * TurnA[1][Sd];
				Cs[I] = FTransform(TurnB[1][Sd] * Ref, Mid[1][Sd]);
				break;
			}
			case Foot0:
				Cs[I] = FTransform(Facing(Toe[B.Side], FVector(0, 0, 1)) * Ref, End[1][B.Side]);
				Note.Toe[B.Side] = Toe[B.Side];
				{
					const FVector Flat = Toe[B.Side];
					const FVector Up = (FVector::UpVector - Flat * Flat.Z).GetSafeNormal(1e-6, FVector::UpVector);
					Note.Stud[B.Side] = End[1][B.Side] + Flat * StudAheadCm - Up * AnkleZ;
				}
				break;
			case Ball0:
				// The front of the shoe stays flat on the ground while the heel is up.
				Cs[I] = FTransform(HeelRoll[B.Side].Inverse() * Fk.GetRotation(), Fk.GetLocation());
				break;
			default:
				Cs[I] = Fk;
				break;
			}
		}
		// (Not far, and not far down: a man reaching does not sit down to do it. For a batter
		// with Lean > 0, never sink the pelvis to reach or the braced front knee buckles.)
		// (Over all the passes together: a man still running does not sit down to reach.)
		Shift.Z = FMath::Max(Shift.Z, (Lean > 0.0 ? -0.5 : -14.0) - (bBody ? Note.Shift.Z : 0.0));
		if (Reach.bScoop)
		{
			// A ball on the ground is reached by folding at the hips, the back flat, and
			// by getting the hips down only as far as an infielder does.
			const double Floor = bBody && Pass < 2 ? (double)Reach.HipFloor : 25.0;
			Shift.Z = FMath::Max(Shift.Z, FMath::Min(0.0, Floor - PelvisAt.Z));
		}
		Note.ShoulderLead = ShoulderMid.Y - PelvisAt.Y;
		Note.GloveLean = ShoulderMid.X - PelvisAt.X;
		Shift = bBody ? (Note.Shift + Shift).GetClampedToMaxSize(24.0) - Note.Shift : Shift.GetClampedToMaxSize(24.0);
		if (Shift.IsNearlyZero(0.01))
		{
			break;
		}
		if (Pass == 0 && Reach.bScoop)
		{
			// The fold first, and the hips with it for half as much: what is still short
			// after that, the next pass moves the body for.
			const FVector Arm = ShoulderMid - PelvisAt;
			const FQuat Tip = FQuat::FindBetweenVectors(Arm, Arm + Shift * 1.5);
			const double Angle = Tip.GetAngle();
			if (Angle > 1e-3)
			{
				// (Never the shoulders below the hips: a fielder's back is flat, his head up.)
				const double Room = FMath::Max(0.0, FMath::Asin(FMath::Clamp(Arm.GetSafeNormal().Z, -1.0, 1.0)) - 0.04);
				const FQuat Fold = FQuat::Slerp(FQuat::Identity, Tip, FMath::Min3(1.0, 0.75 / Angle, Room / Angle));
				Dc = Fold * Dc;
				Dp = FQuat::Slerp(FQuat::Identity, Fold, 0.4) * Dp;
			}
			continue;
		}
		else if (Pass == 0 && Lean > 0.0)
		{
			// The trunk's share: tip the chest over toward the hands (level only, and not far),
			// about the hips. The spine takes the turn bone by bone, so the shoulders go a
			// little less far than the chest's own turn would carry them; the next pass finds
			// what is left.
			FVector Tip = FVector(Shift.X, Shift.Y, 0.0) * Lean;
			const double Far = Tip.Size();
			const double Tall = FMath::Max(ShoulderMid.Z - PelvisAt.Z, 20.0);
			if (Far > 0.01)
			{
				const double Angle = FMath::Min(1.5 * Far / Tall, FMath::DegreesToRadians(16.0));
				Dc = FQuat(FVector::CrossProduct(FVector(0, 0, 1), Tip / Far).GetSafeNormal(), Angle) * Dc;
				Note.LeanDeg = FMath::RadiansToDegrees(Angle);
				Shift -= Tip;
			}
		}
		PelvisAt += Shift;
		Note.Shift += Shift;
	}
	Note.PelvisAt = PelvisAt;
	Note.PelvisTurn = Dp;
	Note.ChestTurn = Dc;
	Note.HeadTurn = HeadTurned();
	for (int32 I = 0; I < N; ++I)
	{
		OutLocal[I] = Bones[I].Parent >= 0 ? Cs[I].GetRelativeTransform(Cs[Bones[I].Parent]) : Cs[I];
		OutLocal[I].NormalizeRotation();
	}
}

const TCHAR* FBbSkeleton::PartName(int32 Part)
{
	static const TCHAR* Names[NumParts] = { TEXT("trunk"), TEXT("head"), TEXT("thigh_l"), TEXT("thigh_r"), TEXT("shin_l"), TEXT("shin_r"),
		TEXT("foot_l"), TEXT("foot_r"), TEXT("upper_l"), TEXT("upper_r"), TEXT("fore_l"), TEXT("fore_r"), TEXT("glove"), TEXT("hand") };
	return Part >= 0 && Part < NumParts ? Names[Part] : TEXT("none");
}

FBbSkeleton::FBodyNote FBbSkeleton::BodyCheck() const
{
	// The figure's own sizes (BbFigure.cpp): a rod from A to B, RA thick at A and RB at B.
	// A sphere is a rod with both ends at one point.
	struct FRod
	{
		FVector A, B;
		double RA, RB;
	};
	FRod Rods[NumParts];
	const FVector HeadUp = Note.HeadTurn.RotateVector(FVector(0, 0, 1)), HeadFwd = Note.HeadTurn.RotateVector(FVector(0, 1, 0));
	const FVector Skull = Note.Head + HeadUp * 9.0 + HeadFwd * 1.5;
	Rods[EPart::Skull] = { Skull, Skull, 9.3, 9.3 };
	for (int32 Sd = 0; Sd < 2; ++Sd)
	{
		Rods[ThighL + Sd] = { Note.Hip[Sd], Note.Knee[Sd], 9.4, 6.9 };
		Rods[ShinL + Sd] = { Note.Knee[Sd], Note.Ankle[Sd], 6.3, 4.6 };
		Rods[FootL + Sd] = { Note.Ankle[Sd] - FVector(0, 0, 3), Note.Ankle[Sd] - FVector(0, 0, 3) + Note.Toe[Sd] * 15.0, 4.2, 3.6 };
		Rods[UpperL + Sd] = { Note.Shoulder[Sd], Note.Elbow[Sd], 5.6, 4.4 };
		Rods[ForeL + Sd] = { Note.Elbow[Sd], Note.Wrist[Sd], 4.4, 3.1 };
	}
	// The glove is a pad about the pocket; the bare hand a fist's worth past the wrist.
	const FVector Pad = Note.Wrist[0] + Note.Fingers[0] * 11.0;
	Rods[Glove] = { Pad, Pad, 7.5, 7.5 };
	Rods[BareHand] = { Note.Wrist[1] + Note.Fingers[1] * 3.0, Note.Wrist[1] + Note.Fingers[1] * 9.0, 3.6, 3.2 };
	FBodyNote Out;
	auto Deeper = [&](double Depth, int32 A, int32 B)
	{
		if (Depth > Out.Overlap)
		{
			Out.Overlap = Depth;
			Out.PartA = A;
			Out.PartB = B;
		}
	};
	auto Pair = [&](int32 A, int32 B, double FromA = 0.0, double FromB = 0.0)
	{
		// (From: leave out this share of the rod at its first end, where it joins a neighbour.)
		const FRod& P = Rods[A];
		const FRod& Q = Rods[B];
		const FVector PA = FMath::Lerp(P.A, P.B, FromA), QA = FMath::Lerp(Q.A, Q.B, FromB);
		FVector OnP, OnQ;
		FMath::SegmentDistToSegmentSafe(PA, P.B, QA, Q.B, OnP, OnQ);
		const double LP = (P.B - P.A).Size(), LQ = (Q.B - Q.A).Size();
		const double RP = FMath::Lerp(P.RA, P.RB, LP > 1e-3 ? (OnP - P.A).Size() / LP : 0.0);
		const double RQ = FMath::Lerp(Q.RA, Q.RB, LQ > 1e-3 ? (OnQ - Q.A).Size() / LQ : 0.0);
		Deeper(RP + RQ - (OnP - OnQ).Size(), A, B);
	};
	// The trunk is wider than it is deep: an oval about the line from the hips to the neck,
	// turned with the hips below and the chest above.
	const FVector Low = Note.PelvisAt - Note.PelvisTurn.RotateVector(FVector(0, 0, 1)) * 5.0;
	const FVector Spine = Note.Neck - Low;
	const double Tall = FMath::Max(Spine.Size(), 1.0);
	const FVector Up = Spine / Tall;
	auto Against = [&](int32 Part, double From)
	{
		const FRod& P = Rods[Part];
		for (int32 K = 0; K <= 6; ++K)
		{
			const double U = FMath::Lerp(From, 1.0, K / 6.0);
			const FVector X = FMath::Lerp(P.A, P.B, U) - Low;
			const double R = FMath::Lerp(P.RA, P.RB, U);
			const double H = (X | Up) / Tall;
			if (H < 0.08 || H > 0.97)
			{
				continue;
			}
			const FQuat Turn = FQuat::Slerp(Note.PelvisTurn, Note.ChestTurn, FMath::SmoothStep(0.2, 0.8, H));
			FVector Side = Turn.RotateVector(FVector(1, 0, 0));
			Side = (Side - Up * (Side | Up)).GetSafeNormal(1e-6, FVector(1, 0, 0));
			const FVector Front = Up ^ Side;
			const double Wide = 15.4 + R, Deep = 10.6 + R;
			const double D = FMath::Sqrt(FMath::Square((X | Side) / Wide) + FMath::Square((X | Front) / Deep));
			Deeper((1.0 - D) * Deep, Trunk, Part);
		}
	};
	for (int32 Sd = 0; Sd < 2; ++Sd)
	{
		const int32 Other = 1 - Sd;
		// An arm against the trunk, the head and the legs. (The upper arm joins the trunk
		// at the shoulder: only its far half is looked at.)
		Against(UpperL + Sd, 0.6);
		Against(ForeL + Sd, 0.0);
		Against(ShinL + Sd, 0.0);
		Against(ThighL + Sd, 0.7);
		Pair(ForeL + Sd, EPart::Skull);
		for (int32 Leg = 0; Leg < 2; ++Leg)
		{
			Pair(ForeL + Sd, ThighL + Leg);
			Pair(ForeL + Sd, ShinL + Leg);
			Pair(UpperL + Sd, ThighL + Leg, 0.5, 0.3);
			Pair(Sd == 0 ? Glove : BareHand, ThighL + Leg);
			Pair(Sd == 0 ? Glove : BareHand, ShinL + Leg);
			Pair(EPart::Skull, ThighL + Leg, 0.0, 0.4);
			Pair(EPart::Skull, ShinL + Leg);
		}
		Pair(ForeL + Sd, UpperL + Other, 0.0, 0.3);
		// One leg against the other. (The thighs meet at the hips.)
		Pair(ShinL + Sd, ThighL + Other, 0.0, 0.5);
		Pair(FootL + Sd, ShinL + Other);
		Pair(FootL + Sd, ThighL + Other, 0.0, 0.4);
	}
	Against(Glove, 0.0);
	Against(BareHand, 0.0);
	Pair(Glove, EPart::Skull);
	Pair(BareHand, EPart::Skull);
	Pair(Glove, ForeR);
	Pair(Glove, UpperR, 0.0, 0.3);
	Pair(BareHand, UpperL, 0.0, 0.3);
	Pair(ForeL, ForeR, 0.25, 0.25);
	Pair(ThighL, ThighR, 0.55, 0.55);
	Pair(ShinL, ShinR);
	Pair(FootL, FootR);
	Out.Overlap = FMath::Max(Out.Overlap, 0.0);

	// The joints, each against what a man's joint can do.
	auto Deg = [](double Cos) { return FMath::RadiansToDegrees(FMath::Acos(FMath::Clamp(Cos, -1.0, 1.0))); };
	auto PastBy = [&](double By, const TCHAR* What, int32 Sd)
	{
		if (By > 0.0)
		{
			++Out.Past;
			if (By > Out.PastDeg)
			{
				Out.PastDeg = By;
				Out.PastWhat = Sd < 0 ? FString(What) : FString::Printf(TEXT("%s_%s"), What, Sd == 0 ? TEXT("l") : TEXT("r"));
			}
		}
	};
	for (int32 Sd = 0; Sd < 2; ++Sd)
	{
		// Out from the body on this side, in the figure's left-right sense.
		const double Outward = Sd == 0 ? 1.0 : -1.0;
		const FVector UpperDir = (Note.Elbow[Sd] - Note.Shoulder[Sd]).GetSafeNormal(1e-6, FVector(0, 0, -1));
		const FVector ForeDir = (Note.Wrist[Sd] - Note.Elbow[Sd]).GetSafeNormal(1e-6, UpperDir);
		// The wrist bends about 70 degrees either way and half that to the side.
		Out.Wrist[Sd] = Deg(ForeDir | Note.Fingers[Sd]);
		PastBy(Out.Wrist[Sd] - 70.0, TEXT("wrist"), Sd);
		// The forearm turns the palm a quarter turn either way from thumb up. With the
		// elbow bent the hinge is across the arm; the palm of a thumb-up hand faces along it.
		const FVector Hinge = UpperDir ^ ForeDir;
		if (Note.ElbowDeg[Sd] > 35.0 && Hinge.SizeSquared() > 1e-6)
		{
			const FVector In = Hinge.GetSafeNormal() * (Sd == 0 ? -1.0 : 1.0);
			const FVector Palm = (Note.PalmOut[Sd] - ForeDir * (Note.PalmOut[Sd] | ForeDir)).GetSafeNormal(1e-6, In);
			Out.Forearm[Sd] = Deg(Palm | In);
			PastBy(Out.Forearm[Sd] - 95.0, TEXT("forearm"), Sd);
		}
		// The upper arm in the chest's frame: across, forward, up.
		const FVector U = Note.ChestTurn.UnrotateVector(UpperDir);
		const double Lateral = U.X * Outward;
		Out.ArmBack[Sd] = FMath::RadiansToDegrees(FMath::Asin(FMath::Clamp(-U.Y, -1.0, 1.0)));
		Out.ArmAcross[Sd] = FMath::RadiansToDegrees(FMath::Atan2(-Lateral, FMath::Max(U.Y, 0.0)));
		// Behind him it goes about 50 degrees with the arm down and less with it raised.
		PastBy(Out.ArmBack[Sd] - FMath::Lerp(55.0, 40.0, FMath::Clamp(U.Z + 0.5, 0.0, 1.0)), TEXT("arm_back"), Sd);
		// Across the chest the elbow reaches about the far nipple.
		if (U.Y > 0.0 || Lateral < 0.0)
		{
			PastBy(Out.ArmAcross[Sd] - 50.0, TEXT("arm_across"), Sd);
		}
		// Turned about itself: carry the hanging arm's forward-pointing forearm round with
		// the upper arm by the shortest way, and see how far the forearm is turned from it.
		if (Note.ElbowDeg[Sd] > 25.0)
		{
			const FQuat Swing = FQuat::FindBetweenNormals(FVector(0, 0, -1), U);
			const FVector Rest = Swing.RotateVector(FVector(0, 1, 0));
			const FVector F = Note.ChestTurn.UnrotateVector(ForeDir);
			const FVector Now = (F - U * (F | U)).GetSafeNormal(1e-6, Rest);
			// Outward is the forearm swinging away from the middle of the body.
			Out.ArmTurn[Sd] = FMath::RadiansToDegrees(FMath::Atan2((Rest ^ Now) | U, Rest | Now)) * Outward;
			PastBy(Out.ArmTurn[Sd] - 175.0, TEXT("arm_turn_out"), Sd);
			PastBy(-Out.ArmTurn[Sd] - 95.0, TEXT("arm_turn_in"), Sd);
		}
		PastBy(Note.ElbowDeg[Sd] - 150.0, TEXT("elbow"), Sd);
		// The thigh in the hips' frame.
		const FVector T = Note.PelvisTurn.UnrotateVector((Note.Knee[Sd] - Note.Hip[Sd]).GetSafeNormal(1e-6, FVector(0, 0, -1)));
		Out.HipFlex[Sd] = FMath::RadiansToDegrees(FMath::Atan2(T.Y, -T.Z));
		Out.HipOut[Sd] = FMath::RadiansToDegrees(FMath::Asin(FMath::Clamp(T.X * Outward, -1.0, 1.0)));
		PastBy(Out.HipFlex[Sd] - 125.0, TEXT("hip_flex"), Sd);
		PastBy(-Out.HipFlex[Sd] - 30.0, TEXT("hip_back"), Sd);
		PastBy(Out.HipOut[Sd] - 55.0, TEXT("hip_out"), Sd);
		PastBy(-Out.HipOut[Sd] - 30.0, TEXT("hip_across"), Sd);
		PastBy(Note.KneeDeg[Sd] - 150.0, TEXT("knee"), Sd);
		// The foot against the shin, and the toe against the way the knee points.
		const FVector Shin = (Note.Ankle[Sd] - Note.Knee[Sd]).GetSafeNormal(1e-6, FVector(0, 0, -1));
		Out.Ankle[Sd] = Deg(-(Shin | Note.Toe[Sd]));
		PastBy(AnkleLeastDeg - Out.Ankle[Sd], TEXT("ankle_up"), Sd);
		PastBy(Out.Ankle[Sd] - 145.0, TEXT("ankle_down"), Sd);
		const FVector ThighDir = (Note.Knee[Sd] - Note.Hip[Sd]).GetSafeNormal(1e-6, FVector(0, 0, -1));
		FVector KneeFwd = ThighDir - Shin;
		KneeFwd = KneeFwd - Shin * (KneeFwd | Shin);
		const FVector ToeFlat = Note.Toe[Sd] - Shin * (Note.Toe[Sd] | Shin);
		if (Note.KneeDeg[Sd] > 20.0 && KneeFwd.Normalize() && ToeFlat.SizeSquared() > 0.04)
		{
			Out.ToeTurn[Sd] = Deg(KneeFwd | ToeFlat.GetSafeNormal());
			PastBy(Out.ToeTurn[Sd] - 55.0, TEXT("toe_turn"), Sd);
		}
	}
	// The chest against the hips.
	{
		const FQuat Rel = Note.PelvisTurn.Inverse() * Note.ChestTurn;
		const FVector Fwd = Rel.RotateVector(FVector(0, 1, 0)), UpC = Rel.RotateVector(FVector(0, 0, 1));
		Out.SpineBend = FMath::RadiansToDegrees(FMath::Atan2(UpC.Y, UpC.Z));
		Out.SpineSide = FMath::RadiansToDegrees(FMath::Asin(FMath::Clamp(UpC.X, -1.0, 1.0)));
		// The turn about the spine, with the bend taken out.
		const FQuat Unbend = FQuat::FindBetweenNormals(UpC, FVector(0, 0, 1));
		const FVector Flat = Unbend.RotateVector(Fwd);
		Out.SpineTurn = FMath::RadiansToDegrees(FMath::Atan2(-Flat.X, Flat.Y));
		PastBy(FMath::Abs(Out.SpineTurn) - 55.0, TEXT("spine_turn"), -1);
		PastBy(Out.SpineBend - 80.0, TEXT("spine_bend"), -1);
		PastBy(-Out.SpineBend - 30.0, TEXT("spine_back"), -1);
		PastBy(FMath::Abs(Out.SpineSide) - 40.0, TEXT("spine_side"), -1);
		const FVector HeadIn = Note.ChestTurn.UnrotateVector(HeadFwd);
		Out.NeckTurn = Deg(HeadIn.Y);
		PastBy(Out.NeckTurn - 85.0, TEXT("neck"), -1);
	}
	return Out;
}

namespace
{
	struct FKey
	{
		float T;
		FBbStick S;
	};

	/** The pose at T from keys in time order: a curve through them that keeps its speed
	 *  across each key, so the motion flows instead of stopping at every one. */
	FBbStick Through(const TArray<FKey>& Keys, float T)
	{
		const int32 N = Keys.Num();
		if (T <= Keys[0].T)
		{
			return Keys[0].S;
		}
		if (T >= Keys[N - 1].T)
		{
			return Keys[N - 1].S;
		}
		int32 I = 0;
		while (I + 2 < N && T > Keys[I + 1].T)
		{
			++I;
		}
		const FKey& A = Keys[I];
		const FKey& B = Keys[I + 1];
		const FKey& Prev = Keys[FMath::Max(I - 1, 0)];
		const FKey& Next = Keys[FMath::Min(I + 2, N - 1)];
		const double Dt = B.T - A.T, U = (T - A.T) / Dt;
		const double U2 = U * U, U3 = U2 * U;
		const double H00 = 2 * U3 - 3 * U2 + 1, H10 = U3 - 2 * U2 + U, H01 = -2 * U3 + 3 * U2, H11 = U3 - U2;
		FBbStick Out;
		for (int32 K = 0; K < FBbStick::Num; ++K)
		{
			const FVector& Pa = A.S.V()[K];
			const FVector& Pb = B.S.V()[K];
			// The speed through a key: the slope between its neighbours (none at the ends).
			const FVector Ma = I > 0 ? (Pb - Prev.S.V()[K]) / (double)(B.T - Prev.T) : FVector::ZeroVector;
			const FVector Mb = I + 2 < N ? (Next.S.V()[K] - Pa) / (double)(Next.T - A.T) : FVector::ZeroVector;
			Out.V()[K] = Pa * H00 + Ma * (H10 * Dt) + Pb * H01 + Mb * (H11 * Dt);
		}
		return Out;
	}

	/** Puts the ground under each foot: an ankle's third number is how far the foot is off it. */
	void Stand(FBbStick& S, const FBbSkeleton& Skel, const FBbMotionGround& Ground)
	{
		for (int32 Sd = 0; Sd < 2; ++Sd)
		{
			S.Ankle[Sd].Z = Ground.Height(S.Ankle[Sd].X, S.Ankle[Sd].Y) + Skel.AnkleCm() + FMath::Max(0.0, S.Ankle[Sd].Z);
		}
	}

	/** One part of a pose over time, with keys of its own: a curve through them that keeps its
	 *  speed across each key, and comes to rest at a key next to one holding the same value (a
	 *  planted foot stays planted, a held pose is left gently). */
	struct FTrack
	{
		TArray<float> T;
		TArray<FVector> P;
		FTrack& operator()(float Time, double X, double Y, double Z)
		{
			T.Add(Time);
			P.Add(FVector(X, Y, Z));
			return *this;
		}
		FVector Slope(int32 I) const
		{
			if (I <= 0 || I >= T.Num() - 1 || P[I].Equals(P[I - 1], 1e-6) || P[I].Equals(P[I + 1], 1e-6))
			{
				return FVector::ZeroVector;
			}
			return (P[I + 1] - P[I - 1]) / (double)(T[I + 1] - T[I - 1]);
		}
		FVector At(float Time) const
		{
			const int32 N = T.Num();
			if (Time <= T[0])
			{
				return P[0];
			}
			if (Time >= T[N - 1])
			{
				return P[N - 1];
			}
			int32 I = 0;
			while (I + 2 < N && Time > T[I + 1])
			{
				++I;
			}
			const double Dt = T[I + 1] - T[I], U = (Time - T[I]) / Dt;
			const double U2 = U * U, U3 = U2 * U;
			return P[I] * (2 * U3 - 3 * U2 + 1) + Slope(I) * ((U3 - 2 * U2 + U) * Dt) + P[I + 1] * (-2 * U3 + 3 * U2) + Slope(I + 1) * ((U3 - U2) * Dt);
		}
	};

	/** Which way the hips or the chest face and stand, from angles in degrees. Turn: which way
	 *  it faces, from third base (0, a right-hander side on) round to the plate (90) and past.
	 *  The spine is tipped Bend forward and Lean toward the glove side, both measured the way
	 *  the hips face (Frame), as a trunk bends from the hips whichever way the shoulders have
	 *  turned on it. */
	void Aim(double Turn, double Frame, double Bend, double Lean, FVector& OutFwd, FVector& OutUp)
	{
		const double Th = FMath::DegreesToRadians(Turn), Fr = FMath::DegreesToRadians(Frame);
		const double Ph = FMath::DegreesToRadians(Bend), Ro = FMath::DegreesToRadians(Lean);
		const FVector Face(-FMath::Cos(Th), FMath::Sin(Th), 0.0);
		const FVector FrameFwd(-FMath::Cos(Fr), FMath::Sin(Fr), 0.0), FrameLeft(FMath::Sin(Fr), FMath::Cos(Fr), 0.0);
		FVector Up = FVector(0, 0, 1) * FMath::Cos(Ph) + FrameFwd * FMath::Sin(Ph);
		Up = (Up * FMath::Cos(Ro) + FrameLeft * FMath::Sin(Ro)).GetSafeNormal();
		OutFwd = (Face - Up * (Face | Up)).GetSafeNormal();
		OutUp = Up;
	}

	/** The delivery (BbMotion::Delivery), from the stretch, as a real pitcher's goes (the owner's
	 *  slow-motion references: Oswalt, Kyle Wright, Wheeler, Strider; docs/research/delivery).
	 *  A right-hander: he stands side on, chest to third base (-X), glove shoulder to the plate
	 *  (+Y). Every part has keys of its own, because the parts of a delivery do not move
	 *  together: the hips go down the mound before the front leg goes out, the hips open before
	 *  the chest, the chest turns before the arm comes through.
	 *
	 *  In order: the set; the front knee lifts as the weight goes back over the rubber (-0.84 s,
	 *  the top of the lift); the foot comes DOWN beside the back leg while the hips lead toward
	 *  the plate and he sits on the back leg; the hands break at the belt (-0.46); the front foot
	 *  sweeps out low and the back leg drives; the hips start to open before the foot lands
	 *  (-0.17), the back knee turning in and the back heel coming up, the chest still closed; the
	 *  chest turns after the hips (-0.12 to -0.03) and the forearm lays back (-0.045); the front
	 *  leg firms up and the arm comes through to release (0); the arm carries on down across the
	 *  front knee, the trunk folds over the front leg, the back leg comes up off the ground
	 *  behind him and swings round to land beside the front foot, square to the plate (+0.6).
	 *
	 *  The top of the lift is at the sim's `ShuffleParams::commit_s` (bb_agents running.rs,
	 *  0.84 s): runners read the pitcher's commitment from it. The sim's value leads (PLAN D4). */
	struct FDeliveryTracks
	{
		/** The pelvis joint, cm. */
		FTrack Pelvis;
		/** The hips and the chest: turn, bend forward, lean to the glove side, degrees (Aim). */
		FTrack Hips, Chest;
		FTrack HeadFwd, HeadUp;
		/** Each wrist and elbow from its own shoulder in the chest's frame, cm (the elbow's is
		 *  where the elbow is to be: the solver takes its side of the arm from it). */
		FTrack Wrist[2], Elbow[2];
		/** Throwing arm: external rotation about the humerus, elbow flexion (degrees). */
		FTrack Arm;
		/** Each ankle (across, along, height off the ground), knee direction and toe direction. */
		FTrack Ankle[2], Knee[2], Toe[2];
	};

	/** bBase: the tracks made for the BASE 05 pitcher (-BbBasePitcher). Without it, the
	 *  delivery every pitcher had before BASE 05, key for key. */
	void BuildDeliveryTracks(FDeliveryTracks& D, bool bBase)
	{
		const int32 L = 0, R = 1;
		const float T0 = BbMotion::DeliveryStartS, T1 = BbMotion::DeliveryEndS;
		// The set is held to -1.12 s (the pose is laid over the standing figure in the first 0.3 s).
		const float Go = -1.12f;

		// The pelvis. Back over the rubber and tall at the top of the lift; then forward and
		// down the whole way to the plant, lowest as the front foot lands; up a little as the
		// front leg firms; over the front foot in the follow-through.
		D.Pelvis(T0, -16, 21, 91)(Go, -16, 21, 91)(-0.98f, -16, 13, 92)(-0.84f, -16, 8, 93)(-0.70f, -16, 15, 91)
			(-0.56f, -16, 25, 84)(-0.44f, -16, 35, 73)(-0.36f, -16, 45, 65)(-0.28f, -16, 61, 61)(-0.22f, -17, 76, 59)
			(-0.17f, -17, 89, 60)(-0.10f, -18, 101, 65)(-0.045f, -19, 109, 72)(0.f, -20, 116, 76)(0.08f, -15, 128, 79)
			(0.20f, -9, 137, 79)(0.36f, -11, 141, 80)(0.50f, -17, 142, 79)(T1, -22, 141, 76);
		// The hips: coiled away from the plate at the top of the lift, closed down the slope,
		// opening from just before the front foot lands, square to the plate well before release.
		D.Hips(T0, 0, 0, 0)(Go, 0, 0, 0)(-0.84f, -18, 0, -2)(-0.60f, -16, 0, -4)(-0.42f, -9, 0, -6)(-0.30f, -4, 0, -8)
			(-0.22f, 22, 0, -5)(-0.17f, 45, 2, 0)(-0.12f, 73, 4, 4)(-0.08f, 84, 6, 4)(-0.045f, 92, 8, 5)(0.f, 98, 14, 6)
			(0.08f, 108, 24, 5)(0.20f, 118, 34, 2)(0.36f, 106, 24, 0)(0.50f, 94, 14, 0)(T1, 90, 10, 0);
		// The chest: turned a little further away than the hips, the front shoulder up and the
		// weight back through the stride, still closed when the front foot lands; then round
		// after the hips, over the front leg and toward the glove side at release, folding on
		// down and round in the follow-through.
		if (bBase)
		{
			D.Chest(T0, 0, 4, 0)(Go, 0, 4, 0)(-0.84f, -15, 3, -3)(-0.60f, -14, 2, -6)(-0.42f, -11, 0, -9)(-0.30f, -8, 0, -10)
				(-0.22f, -6, 0, -9)(-0.17f, -1, 2, -6)(-0.12f, 20, 6, 0)(-0.08f, 52, 12, 4)(-0.045f, 82, 22, 11)(0.f, 104, 35, 16)
				(0.08f, 128, 52, 23)(0.20f, 148, 67, 20)(0.36f, 126, 54, 13)(0.50f, 100, 34, 0)(T1, 90, 24, 0);
			// Leave some of the look to the eyes. During the coil the chin travels
			// with the front shoulder so the neck never has to turn past it.
			D.HeadFwd(T0, -0.22, 1, -0.04)(Go, -0.22, 1, -0.04)(-0.84f, -0.51, 1, -0.04)
				(-0.60f, -0.48, 1, -0.04)(-0.30f, -0.36, 1, -0.05)(-0.17f, -0.22, 1, -0.05)
				(-0.08f, -0.04, 1, -0.06)(0.f, 0, 1, -0.10)
				(0.20f, 0.19, 1, -0.26)(0.40f, 0.06, 1, -0.13)(T1, 0, 1, -0.05);
		}
		else
		{
			D.Chest(T0, 0, 4, 0)(Go, 0, 4, 0)(-0.84f, -24, 3, -3)(-0.60f, -22, 2, -6)(-0.42f, -16, 0, -9)(-0.30f, -11, 0, -10)
				(-0.22f, -6, 0, -9)(-0.17f, -1, 2, -6)(-0.12f, 20, 6, 0)(-0.08f, 52, 12, 4)(-0.045f, 82, 22, 11)(0.f, 104, 35, 16)
				(0.08f, 128, 52, 23)(0.20f, 148, 67, 20)(0.36f, 126, 54, 13)(0.50f, 100, 34, 0)(T1, 90, 24, 0);
			// His eyes stay on the plate.
			D.HeadFwd(T0, -0.20, 1, -0.04)(Go, -0.20, 1, -0.04)(-0.84f, -0.15, 1, -0.04)(-0.30f, -0.08, 1, -0.05)(0.f, 0, 1, -0.10)
				(0.20f, 0.05, 1, -0.20)(0.40f, 0.03, 1, -0.10)(T1, 0, 1, -0.05);
		}
		D.HeadUp(T0, 0, 0, 1)(Go, 0, 0, 1)(-0.17f, 0, -0.05, 1)(0.f, 0.18, 0.12, 1)(0.20f, 0.10, 0.45, 1)(0.40f, 0.03, 0.15, 1)(T1, 0, 0, 1);

		if (bBase)
		{
			// BASE 05 pitcher (-BbBasePitcher) only: the arm circle from upper-arm
			// rotation and elbow bend (D.Arm, applied in Delivery()).
			// Keep a hand target for the two-handed part of the delivery. On
			// separation the elbow leads the hand down, out, then up. Give it
			// room in front of the ribs on the way across and back down.
			D.Wrist[R](T0, 15, 22, -23)(Go, 15, 22, -23)(-0.84f, 16, 20, -15)
				(-0.66f, 15, 21, -22)(-0.50f, 14, 20, -32)(-0.43f, -7, 23, -43);
			D.Elbow[R](T0, -4, 2, -27)(Go, -4, 2, -27)(-0.84f, -5, 0, -27)(-0.50f, -6, -3, -29)
				(-0.43f, -12, -2, -27)(-0.36f, -19, -6, -22)(-0.29f, -24, -11, -14)
				(-0.23f, -27, -11, -7)(-0.17f, -29, -7, -2)(-0.11f, -30, -4, -1)
				(-0.06f, -30, 0, 0)(-0.04f, -29.6, 2.8, 3.2)(-0.02f, -28.2, 4.9, 8.7)
				(-0.01f, -27.1, 6.5, 10.9)(0.f, -26.1, 8.9, 11.6)
				(0.01f, -24.7, 14.2, 9.1)(0.02f, -21.5, 20.4, 4)(0.04f, -12, 26, -8)
				(0.08f, -1, 23, -19)(0.14f, 6, 22, -21)(0.20f, 7, 23, -22)
				(0.28f, 2, 19, -24)(0.36f, -7, 9, -28)(0.46f, -13, -3, -26)(T1, -9, 2, -27);
			// Wind the shoulder outward continuously. Crossing the line of a
			// wrist target with an independent elbow pole used to invert the
			// bend here. Maximal layback follows the trunk turn, then extension
			// and internal rotation carry the hand through release.
			D.Arm(-0.50f, -42, 96, 0)(-0.43f, -44, 66, 0)(-0.36f, -35, 41, 0)
				(-0.31f, -11, 33, 0)(-0.26f, 31, 43, 0)(-0.21f, 73, 65, 0)
				(-0.17f, 100, 81, 0)(-0.11f, 123, 91, 0)(-0.07f, 151, 95, 0)
				(-0.045f, 165, 96, 0)(-0.03f, 165, 90, 0)(-0.02f, 159, 79, 0)
				(-0.01f, 146, 61, 0)(0.f, 115, 32, 0)(0.01f, 72, 23, 0)
				(0.02f, 30, 21, 0)(0.03f, -6, 24, 0)(0.04f, -30, 29, 0)
				(0.08f, -54, 38, 0)(0.15f, -74, 45, 0)(0.22f, -65, 50, 0)
				// Keep the hand in front of the lead knee and give the thigh
				// room to swing through before drawing the elbow back in.
				(0.32f, -22, 48, 0)(0.46f, -5, 83, 0)(T1, -27, 97, 0);
			// The glove arm. Out toward the plate after the break, the elbow down; the chest comes
			// round to the glove, which ends tucked at the left side of the chest.
			D.Wrist[L](T0, -14, 24, -23)(Go, -14, 24, -23)(-0.84f, -15, 22, -15)(-0.66f, -14, 23, -22)(-0.50f, -13, 22, -31)
				(-0.42f, -2, 26, -28)(-0.34f, 26, 18, -14)(-0.26f, 52, 8, -4)(-0.17f, 50, 12, 0)(-0.12f, 26, 26, -10)
				(-0.08f, 13, 22, -16)(-0.045f, 8, 18, -14)(0.f, 6, 14, -13)
				(0.08f, 5, 14, -12)(0.20f, 4, 15, -12)(0.32f, 1, 19, -18)(0.44f, -2, 22, -28)(T1, -4, 26, -26);
			D.Elbow[L](T0, 4, 2, -27)(Go, 4, 2, -27)(-0.84f, 5, 0, -27)(-0.50f, 6, -3, -27)(-0.42f, 10, 2, -26)
				(-0.34f, 15, 3, -23)(-0.26f, 25, -2, -12)(-0.17f, 26, 0, -10)(-0.12f, 22, 0, -17)(-0.08f, 20, -8, -18)
				(-0.045f, 16, -10, -21)(0.f, 13, -11, -23)(0.08f, 10, -9, -25)(0.20f, 10, -8, -25)(0.44f, 8, -2, -27)(T1, 6, 0, -27);
		}
		else
		{
			// The throwing arm. Hands together at the chest, up a little with the knee, down to
			// the belt; they break at -0.46; the hand goes down past the back hip, back and up with
			// the elbow leading. Sweep behind the elbow (negative chest Y) as the wrist rises
			// past elbow height so the two-bone bend never flips sides. The forearm is up as the front foot lands; it lays back as the
			// chest turns (-0.045) and comes over the top to release; then long down and across to
			// the outside of the front knee, the elbow bending as it slows, and loose.
			D.Wrist[R](T0, 15, 22, -23)(Go, 15, 22, -23)(-0.84f, 16, 20, -15)(-0.66f, 15, 21, -22)(-0.50f, 14, 20, -32)
				(-0.43f, -7, 23, -43)(-0.36f, -30, 12, -42)(-0.30f, -41, -8, -32)
				(-0.26f, -41, -21, -26)(-0.23f, -43, -25, -10)(-0.20f, -42, -24, 6)(-0.17f, -38, -19, 19)
				(-0.11f, -32, -20, 21)(-0.045f, -31, -26, 6)(-0.022f, -32, -8, 22)(0.f, -36, 28, 30)(0.03f, -18, 51, 1)
				(0.08f, 7, 45, -27)(0.14f, 32, 27, -33)(0.22f, 21, 21, -42)(0.34f, -5, 13, -51)(0.46f, -16, 15, -39)(T1, 6, 24, -28);
			D.Elbow[R](T0, -4, 2, -27)(Go, -4, 2, -27)(-0.84f, -5, 0, -27)(-0.50f, -6, -3, -27)(-0.43f, -14, 2, -23)
				(-0.36f, -22, -2, -16)(-0.30f, -26, 1, -10)
				(-0.26f, -26, 1, -9)(-0.23f, -24, -4, -10)(-0.20f, -26, -7, -8)(-0.17f, -27, -5, -7)(-0.11f, -27, -3, -5)
				(-0.045f, -27, 6, -3)(-0.022f, -25, 13, 1)(0.f, -20, 14, 14)(0.03f, -17, 19, -10)(0.08f, -12, 15, -20)
				(0.14f, 6, 14, -23)(0.22f, 4, 8, -26)(0.34f, -6, 0, -27)(0.46f, -13, -6, -24)(T1, -6, 0, -27);
			// The glove arm. Out toward the plate after the break, the elbow down; the chest comes
			// round to the glove, which ends tucked at the left side of the chest.
			D.Wrist[L](T0, -14, 24, -23)(Go, -14, 24, -23)(-0.84f, -15, 22, -15)(-0.66f, -14, 23, -22)(-0.50f, -13, 22, -31)
				(-0.42f, -2, 26, -28)(-0.34f, 26, 18, -14)(-0.26f, 52, 8, -4)(-0.17f, 50, 12, 0)(-0.12f, 26, 26, -10)
				(-0.08f, 13, 22, -19)(-0.045f, 8, 18, -22)(0.f, 8, 14, -22)(0.08f, 4, 20, -22)(0.20f, 2, 24, -20)(0.44f, -2, 22, -28)(T1, -4, 26, -26);
			D.Elbow[L](T0, 4, 2, -27)(Go, 4, 2, -27)(-0.84f, 5, 0, -27)(-0.50f, 6, -3, -27)(-0.42f, 10, 2, -26)
				(-0.34f, 15, 3, -23)(-0.26f, 25, -2, -12)(-0.17f, 26, 0, -10)(-0.12f, 22, 0, -17)(-0.08f, 20, -8, -18)
				(-0.045f, 19, -11, -17)(0.f, 18, -12, -17)(0.08f, 15, 2, -23)(0.20f, 13, 6, -24)(0.44f, 8, -2, -27)(T1, 6, 0, -27);
		}

		// The back leg. On the rubber, the knee bending as he sits on it and then driving; from
		// -0.3 the knee turns in toward the plate and the heel comes up as the hips open; the toe
		// drags forward to release; the heel rises behind the bent knee, then sweeps wide as the trunk
		// comes up. Turn the toe through the outside of the arc, avoiding a flip at the peak.
		D.Ankle[R](T0, -16, 0, 0)(-0.30f, -16, 0, 0)(-0.24f, -16, 2, 4)(-0.17f, -16, 9, 8)(-0.135f, -16.5, 20, 10)(-0.10f, -17, 30, 11)(-0.045f, -18, 48, 11)
			(0.f, -19, 64, 13)(0.08f, -24, 71, 40)(0.18f, -37, 76, 83)(0.24f, -52, 86, 92)
			(0.32f, -66, 101, 81)(0.40f, -69, 121, 54)(0.48f, -58, 135, 24)
			(0.56f, -44, 141, 0)(T1, -44, 141, 0);
		D.Knee[R](T0, -1, 0, 0)(-0.84f, -1, 0, 0)(-0.56f, -1, 0.3, 0)(-0.32f, -0.7, 0.7, 0)(-0.24f, -0.5, 0.8, -0.2)
			(-0.17f, -0.25, 0.9, -0.4)(-0.10f, -0.1, 0.8, -0.6)(0.f, 0, 0.7, -0.7)(0.08f, 0, 0.4, -0.9)(0.20f, 0, 0.3, -1)
			(0.32f, -0.4, 0.6, -0.85)(0.42f, -0.55, 1, -0.25)(0.52f, -0.3, 1, 0.2)(T1, -0.2, 1, 0.1);
		D.Toe[R](T0, -1, 0, 0)(-0.30f, -1, 0, 0)(-0.24f, -0.9, 0.35, -0.25)(-0.17f, -0.6, 0.6, -0.55)(-0.10f, -0.3, 0.6, -0.75)
			(0.f, -0.1, 0.45, -0.9)(0.08f, -0.05, -0.2, -1)(0.20f, -0.15, -1, -0.08)(0.28f, -0.65, -0.78, 0)
			(0.36f, -0.95, -0.16, -0.35)(0.44f, -0.63, 0.58, -0.54)(0.50f, -0.3, 0.92, -0.32)
			(0.56f, -0.15, 1, 0)(T1, -0.15, 1, 0);
		// The front leg. Coil the knee just past the hip toward second, above the belt,
		// the shin hanging under it. Keep the ankle clear of the standing leg. Then the
		// foot comes down beside the back leg while the hips move off toward the plate, and only
		// then goes out, low over the dirt, the side of the foot leading; it lands a little
		// closed and stays where it lands.
		D.Ankle[L](T0, -16, 42, 0)(Go, -16, 42, 0)(-1.02f, -22, 35, 13)(-0.93f, -37, 20, 42)(-0.84f, -47, 11, 60)(-0.70f, -40, 17, 46)
			(-0.58f, -30, 32, 24)(-0.48f, -22, 47, 17)(-0.38f, -16, 76, 13)(-0.28f, -14, 115, 11)(-0.21f, -13, 140, 5)
			(-0.17f, -13, 148, 0)(T1, -13, 148, 0);
		D.Knee[L](T0, -1, 0, 0)(Go, -1, 0, 0)(-1.02f, -1, 0.03, 0.3)(-0.84f, -1, -0.20, 0.3)(-0.70f, -1, -0.08, 0.3)
			(-0.58f, -0.95, 0.24, 0.25)(-0.48f, -0.75, 0.60, 0.25)(-0.38f, -0.45, 0.85, 0.3)(-0.28f, -0.3, 0.95, 0.3)
			(-0.17f, -0.1, 1, 0.3)(0.f, 0, 1, 0.25)(T1, 0.1, 1, 0.1);
		D.Toe[L](T0, -1, 0, 0)(Go, -1, 0, 0)(-1.02f, -0.95, 0, -0.3)(-0.84f, -0.85, -0.12, -0.6)(-0.58f, -0.9, 0.3, -0.3)
			(-0.48f, -0.95, 0.3, -0.1)(-0.28f, -0.8, 0.6, 0)(-0.17f, -0.3, 0.95, 0)(0.20f, -0.3, 0.95, 0)(T1, -0.05, 1, 0);
	}

	const FDeliveryTracks& DeliveryTracks(bool bBase)
	{
		static FDeliveryTracks Old, Base;
		FDeliveryTracks& D = bBase ? Base : Old;
		if (D.Pelvis.T.Num() == 0)
		{
			BuildDeliveryTracks(D, bBase);
		}
		return D;
	}
}

FBbStick BbMotion::Delivery(float T, const FBbSkeleton& Skel, const FBbMotionGround& Ground, bool bWindup, double RubberY, bool bBase)
{
	const FDeliveryTracks& D = DeliveryTracks(bBase);
	FBbStick S;
	S.Pelvis = D.Pelvis.At(T);
	const FVector Hips = D.Hips.At(T), Chest = D.Chest.At(T);
	Aim(Hips.X, Hips.X, Hips.Y, Hips.Z, S.PelvisFwd, S.PelvisUp);
	Aim(Chest.X, Hips.X, Chest.Y, Chest.Z, S.ChestFwd, S.ChestUp);
	S.HeadFwd = D.HeadFwd.At(T);
	S.HeadUp = D.HeadUp.At(T);
	for (int32 Sd = 0; Sd < 2; ++Sd)
	{
		S.Wrist[Sd] = D.Wrist[Sd].At(T);
		S.Elbow[Sd] = D.Elbow[Sd].At(T);
		S.Ankle[Sd] = D.Ankle[Sd].At(T);
		S.Knee[Sd] = D.Knee[Sd].At(T);
		S.Toe[Sd] = D.Toe[Sd].At(T);
	}
	if (bBase && T > -0.50f)
	{
		// Transport the flexion plane from the hanging arm, then turn it
		// about the upper arm. Feed a reachable wrist and its matching elbow
		// to the usual solve so the live ball can still override the release.
		const FVector U = S.Elbow[1].GetSafeNormal();
		const FVector Angles = D.Arm.At(T);
		const FQuat Swing = FQuat::FindBetweenNormals(FVector(0, 0, -1), U);
		const FQuat Roll(U, -FMath::DegreesToRadians(Angles.X));
		const FVector Bent = (Roll * Swing).RotateVector(FVector(0, 1, 0));
		const double Flex = FMath::DegreesToRadians(Angles.Y);
		const FVector Fore = U * FMath::Cos(Flex) + Bent * FMath::Sin(Flex);
		const FVector Wrist = U * Skel.UpperArmCm() + Fore * (Skel.ArmCm() - Skel.UpperArmCm());
		S.Wrist[1] = FMath::Lerp(S.Wrist[1], Wrist, Smooth(-0.50, -0.41, T));
	}
	if (bWindup && T < -0.84f)
	{
		// Face the plate, rock back with the glove foot, then turn on
		// the rubber. Keep the rear ankle fixed as the cleat pivots.
		const double Rock = Smooth(-2.02, -1.61, T);
		const double Pivot = Smooth(-1.67, -1.21, T);
		const double Rise = Smooth(-1.29, -0.84, T);
		const double Hands = Smooth(-2.01, -1.45, T) * (1.0 - Smooth(-1.45, -0.88, T));
		const double Face = 1.0 - Pivot;
		const double Back = Rock * (1.0 - Rise);
		S.Pelvis = FMath::Lerp(FVector(-3 - 13 * Pivot + 5 * Back, 2 - 12 * Back, 90 - 4 * Back), S.Pelvis, Rise);
		const double HipsTurn = 90 * Face + Rise * Hips.X;
		Aim(HipsTurn, HipsTurn, Rise * Hips.Y, Rise * Hips.Z, S.PelvisFwd, S.PelvisUp);
		Aim(90 * (1.0 - Smooth(-1.59, -1.12, T)) + Rise * Chest.X, HipsTurn,
			4 - 7 * Hands, Rise * Chest.Z, S.ChestFwd, S.ChestUp);
		S.Toe[1] = S.Knee[1] = FVector(-Pivot, Face, 0).GetSafeNormal();
		S.Ankle[0] = FMath::Lerp(FVector(11 + 4 * Rock, 1 - 26 * Rock, 8 * 4 * Rock * (1 - Rock)), S.Ankle[0], Rise);
		S.Ankle[0].Z += 11 * 4 * Rise * (1 - Rise);
		if (bBase)
		{
			// Relax the lead ankle during the rock step and as the leg folds.
			S.Toe[0] = FMath::Lerp(FVector(0, 1, -0.22 * Back), S.Toe[0], Rise);
			S.Toe[0].Z -= 0.30 * 4 * Rise * (1 - Rise);
		}
		else
		{
			S.Toe[0] = FMath::Lerp(FVector(0, 1, 0), S.Toe[0], Rise);
		}
		S.Knee[0] = FMath::Lerp(FVector(0.18, 1, 0), S.Knee[0], Rise);
		for (int Side = 0; Side < 2; ++Side)
		{
			// Bring the joined hands to the brow, then back down as the
			// knee comes up. The same hand break and release serve both.
			S.Wrist[Side] += FVector(0, 6, 39) * Hands;
			S.Elbow[Side] = FMath::Lerp(S.Elbow[Side], FVector(Side ? -14 : 14, 12, -16), Hands);
		}
	}
	// The timeline places the pitcher a little in front of the rubber.
	// Set against the real edge. Ease the offset out of the lead foot
	// in flight and keep the drive shoe there until it rolls off.
	const double Drive = RubberY * (1.0 - Smooth(-0.30, -0.12, T));
	S.Ankle[1].Y += Drive;
	S.Pelvis.Y += Drive;
	S.Ankle[0].Y += RubberY * (1.0 - Smooth(-0.50, -0.17, T));
	Stand(S, Skel, Ground);
	return S;
}

FVector BbMotion::DeliverySweep(float T)
{
	// Local hand travel per 10 ms of playback. A stationary IK target brakes
	// the ball before release. Carry it through zero, rounding down and
	// across as the wrist rolls over. Only used during the short reach blend.
	const double Steps = T / 0.010;
	const double After = FMath::Max(0.0, Steps);
	return FVector(0, 21, -3) * Steps + FVector(9, -5, -7) * (After * After);
}

float BbMotion::DeliveryReach(float T)
{
	// Nothing through the lay-back (-0.045 s), so that the forearm does lay back; on to the
	// sim's release point as the arm comes through, wholly there as the ball goes; let go at
	// once after it, so that the arm carries on down and across.
	return (float)(Smooth(-0.042, -0.004, T) * (1.0 - Smooth(0.001, 0.018, T)));
}

FVector2D BbMotion::DeliveryTravel(float T)
{
	// To where the finish stands him (its pelvis), over the stride and the follow-through,
	// while the pose alone is shown.
	return FVector2D(-22.0, 141.0) * Smooth(-0.55, 0.35, T);
}

FBbStick BbMotion::Crouch(const FVector& MittAt, const FBbSkeleton& Skel, const FBbMotionGround& Ground, FBbReach& OutReach)
{
	const int32 L = 0, R = 1;
	const double Y0 = CrouchBack.Y;
	FBbStick S;
	S.Pelvis = { 0, Y0 - 16, 37 + Ground.Height(0, Y0) };
	S.PelvisFwd = { 0, 1, 0 };
	// He bends to a low pitch and sits up to a high one.
	const double Low = 1.0 - Smooth(15.0, 75.0, MittAt.Z);
	S.ChestFwd = { 0, 1, -0.25 - 0.75 * Low };
	S.ChestUp = { 0, 0.25 + 0.75 * Low, 1 };
	S.HeadFwd = { 0, 1, 0.12 };
	// On the balls of his feet, knees wide.
	S.Ankle[L] = { 24, Y0, 5 };
	S.Ankle[R] = { -24, Y0, 5 };
	S.Knee[L] = { 0.75, 1, 0.5 };
	S.Knee[R] = { -0.75, 1, 0.5 };
	S.Toe[L] = { 0.45, 1, -0.25 };
	S.Toe[R] = { -0.45, 1, -0.25 };
	// The bare hand out of harm's way behind the right leg.
	S.Wrist[R] = { -8, -6, -46 };
	S.Elbow[R] = { -1, -1, 0 };
	S.Wrist[L] = { -8, 40, -5 };
	S.Elbow[L] = { 1, -0.2, -0.8 };
	// The mitt's fingers point away from the middle of him: up for a pitch above the belt,
	// down for a low one, out to the side for a wide one.
	const FVector From(MittAt.X, 0.0, MittAt.Z - 50.0);
	const double Far = From.Size();
	FVector Point = From + FVector(0, 0, 1) * 14.0 * FMath::Exp(-Far / 14.0);
	Point = Point.GetSafeNormal(1e-6, FVector(0, 0, 1)) + FVector(0, 0.3, 0);
	Point.Normalize();
	S.Fingers[L] = Point;
	OutReach.At[L] = MittAt - Point * BallInMittCm;
	OutReach.Weight[L] = 1.f;
	Stand(S, Skel, Ground);
	return S;
}

double BbMotion::HandsDeg(const FVector& Knob, const FVector& Tip)
{
	const FVector H = Knob + (Tip - Knob).GetSafeNormal() * (0.5 * (GripLowCm + GripHighCm));
	return FMath::RadiansToDegrees(FMath::Atan2(H.Y, -H.X));
}

BbMotion::FBattingStyle BbMotion::BattingStyle(uint32 PlayerId, const FVector& Knob, const FVector& Tip)
{
	// Shared starting shapes, then continuous adjustments from the actual static grip
	// and barrel. No lineup slot, pitch, clock or random draw enters a player's style.
	static constexpr FBattingStyle Families[] = {
		//             width  open  rise lift   bend  coil wrap rock elbow
		{TEXT("Crouch"), 73,    3,  -10, 12,   .13,   4,  -7, 1.4, -.08},
		{TEXT("Tall"),   49,   -2,    3, 24,  -.10,  -3,   7,  .7,  .12},
		{TEXT("Wide"),   85,   -4,   -6,  5,   .04,  -2,  -5,  .5,  .04},
		{TEXT("Open"),   66,   26,   -2, 19,  -.03,   5,   6, 1.8,  .10},
		{TEXT("Closed"), 61,  -17,   -1, 15,   .03,   6,   3,  .9, -.04},
		{TEXT("Compact"),76,    2,   -4,  8,   .06,  -4,  -9,  .4, -.14},
		{TEXT("Kick"),   54,   10,    0, 37,  -.04,   3,   9, 2.0,  .06},
		{TEXT("Balanced"),62,   0,    0, 22,     0,   0,   0, 1.0,    0},
	};
	FBattingStyle Style = Families[(PlayerId * 5u) % UE_ARRAY_COUNT(Families)];
	const double High = FMath::Clamp((Knob.Z - 135.) / 10., -1., 1.);
	const double Upright = FMath::Clamp(((Tip - Knob).GetSafeNormal().Z - .83) / .14, -1., 1.);
	const double Reach = FMath::Clamp((-Knob.X - 27.) / 6., -1., 1.);
	Style.WidthCm += 4 * Reach;
	Style.OpenCm += 5 * Upright;
	Style.RiseCm += 1.5 * High;
	Style.LiftCm *= 1 + .12 * Upright;
	Style.Bend -= .04 * High;
	Style.CoilDeg += 2 * Reach;
	Style.WrapDeg += 3 * Upright;
	Style.Elbow += .08 * High;
	return Style;
}

FBbStick BbMotion::Swing(const FSwingIn& In, const FBbSkeleton& Skel, const FBbMotionGround& Ground, FBbReach& OutReach)
{
	const int32 L = 0, R = 1;
	// A direction seen from above, by degrees round from the plate's side (-X) toward the pitcher (+Y).
	auto Dir = [](double Deg, double Z)
	{
		const double A = FMath::DegreesToRadians(Deg);
		return FVector(-FMath::Cos(A), FMath::Sin(A), Z);
	};
	const FVector Axis = (In.Tip - In.Knob).GetSafeNormal(1e-6, FVector(0, 0, 1));
	const FVector Hands = In.Knob + Axis * (0.5 * (GripLowCm + GripHighCm));
	const double W = FMath::Clamp((double)In.Swing, 0.0, 1.0);
	const double Load = FMath::Clamp((double)In.Load, 0.0, 1.0);
	const double Step = FMath::Clamp((double)In.Stride, 0.0, 1.0);
	const double Lift = FMath::Clamp((double)In.Lift, 0.0, 1.0);
	const double Plant = FMath::Clamp((double)In.Plant, 0.0, 1.0);
	const double EarlyOpen = FMath::Clamp((double)In.EarlyOpen, 0.0, 1.0);
	const double Follow = FMath::Clamp((double)In.Follow, 0.0, 1.0);
	const double Rest = FMath::Clamp((double)In.Rest, 0.0, 1.0);

	// The swing runs on its own clock, forward from the moment he starts it, at his own tempo:
	// U is 0 as he starts and 1 when the bat is turning fastest, which is where he planned to
	// meet the ball; After is seconds past that moment. (A hitter who is late meets it before
	// U is 1, with his hips and chest not yet through.)
	// The body goes in a hitter's order (Fortenbaugh [4], Welch [3]): back knee and hips first,
	// the chest behind them, and the arms and bat last, so the hips are well open while the
	// hands are still back. Nothing here reads how far the bat has come round.
	//   Drive    : the back knee turns in and the back heel comes up (first half of the swing)
	//   HipGo    : the hips open, fastest about halfway (peak ~770 deg/s at a 0.155 s tempo)
	//   ChestGo  : the chest follows the hips (~20 deg behind them mid-swing, level at U = 1)
	//   Brace    : the front leg firms up and blocks into contact
	//   Ext      : the arms go out through the ball after contact (to +60 ms)
	//   Through  : the weight goes on to the front leg and the back foot is drawn after it
	//   PostWrap : the finish, round over the front shoulder
	const double Tempo = FMath::Clamp((double)In.Tempo, 0.10, 0.24);
	const double U = FMath::Max(0.0, (double)In.Clock) / Tempo;
	const double After = FMath::Max(0.0, (double)In.Clock) - Tempo;
	const FBattingStyle& Style = In.Style;
	// Feet keep their own starting spots even between pitches. Only the
	// upper-body pose relaxes as he lowers the bat.
	const double Feet = 1.0 - Step;
	const double Set = Feet * (1.0 - Rest);
	const double Drive = W * Smooth(0.0, 0.50, U);
	const double HipGo = W * Smooth(0.0, 1.0, U);
	const double ChestGo = Smooth(0.10 + .006 * Style.CoilDeg, 1.05, U);
	const double Brace = W * Smooth(0.35, 1.0, U);
	const double Ext = W * Smooth(-0.01, 0.06, After);
	const double Through = W * Smooth(-0.02, 0.07, After);
	const double PostWrap = FMath::Clamp(FMath::Max(Follow, W * Smooth(0.07, 0.24, After)), 0.0, 1.0);
	const double Coil = Load * (1.0 - Drive);

	// Pitch location adaptation: reach out over the plate (Far) and down for low pitches (Low).
	// (They come in over the first third of the swing, so a stance with the hands low or far
	// out does not bend him the moment he starts.)
	const double Reaching = W * Smooth(0.0, 0.30, U) * (1.0 - 0.85 * PostWrap);
	const double Far = Smooth(28.0, 74.0, FVector2D(Hands.X, Hands.Y).Size()) * Reaching;
	const double Low = (1.0 - Smooth(82.0, 118.0, Hands.Z)) * Reaching;

	// Subtle stance breathing / rhythm before load begins.
	const double Rock = Style.RockCm * In.Rock * (1.0 - Load) * Set;
	const double Gather = Style.CoilDeg * Coil * (1.0 - Plant);
	const double Finish = Style.WrapDeg * PostWrap;

	FBbStick S;

	// 1. Pelvis translation (Fortenbaugh [4] & MLB slow-mo comparison):
	//    - Negative move: pelvis gathers -6 cm back over the rear hip during load/lift.
	//    - Wide athletic stride (98 cm ankle-to-ankle, -34..+64 cm): the pelvis comes forward
	//      WITH the stride, to +8 cm as the foot lands (before this it was +1 cm, which left the
	//      hip 97 cm from the ankle, the leg's full length, so the leg landed locked straight
	//      and 3.5 cm short of its spot), then glides on to +12 cm at soft plant, drives to
	//      +14 cm into contact, and carries to +21 cm over the front leg through extension so
	//      the hands stay within natural arm reach without lunging.
	//    - Height: 86 cm in stance, 78.5 cm as the foot lands (front knee ~26 deg bent),
	//      77 cm in the load, 79 cm at contact (front knee ~15 deg bent), and 81 cm over the
	//      firmed front leg through extension and finish (higher and the foot falls short).
	const double PelvisX = 6.0 + 1.0 * Coil - 1.0 * Plant - 3.0 * Brace - 3.0 * Far + 2.0 * PostWrap;
	const double PelvisY = Rock - .35 * Gather - 2.0 - 6.0 * Load + 16.0 * Step + 2.0 * Plant + 4.0 * Drive + 7.0 * Through + 1.0 * PostWrap;
	const double PelvisZ = 86.0 + Style.RiseCm * Feet + 0.5 * Rock - 2.5 * Load - 5.0 * Step - 1.5 * Plant
		+ 2.6 * Brace + 1.8 * Through - 0.5 * PostWrap - 2.5 * Low;
	S.Pelvis = { PelvisX, PelvisY, PelvisZ };

	// 2. Pelvis & upper-trunk turn (Fortenbaugh [4] kinematic sequence, Q42):
	//    - Load / coiling: pelvis (-21 deg) and trunk (-22 deg) coil together (~1-2 deg sep).
	//    - Weight commitment (Q42): on EVERY pitch (swing or take) the pelvis opens 18 deg early
	//      while the chest resists; held up cleanly on a take.
	//    - Swing: the hips carry on from there to 77 deg at U = 1, the chest to 75 deg, the
	//      hips ahead by about 20 deg mid-swing.
	//    - After that the hips slow (77 -> 95 deg) and the chest carries smoothly on to about 135 deg
	//      on the swing's own clock (monotonic, zero snap or wrap reversal).
	const double HipPre = .45 * Style.OpenCm * Set - .5 * Gather + FMath::Lerp(-6.0, -2.0, Rest) - 15.0 * Load + 18.0 * EarlyOpen;
	const double Hip = HipPre + 80.0 * HipGo + 18.0 * W * Smooth(0.0, 0.16, After);
	const double ChestPre = .30 * Style.OpenCm * Set - Gather + FMath::Lerp(-10.0, -4.0, Rest) - 12.0 * Load + 4.0 * EarlyOpen;
	// (The chest's own carry-on starts a little before U = 1 and ramps monotonically to the
	// individual finish on the swing clock, so it never snaps or reverses when the hands wrap.)
	const double ChestAdd = 93.0 * ChestGo + (60.0 + Style.WrapDeg) * Smooth(-0.03, 0.14, After);
	const double Chest = ChestPre + W * ChestAdd;
	S.PelvisFwd = Dir(Hip, 0.0);

	// 3. Trunk posture swap (Welch [3], Fortenbaugh [4], MLB slow-mo comparison):
	//    - Build ChestUp directly (side-bend over the plate -X and backward spine tilt -Y behind
	//      the front-leg block), and solve ChestFwd.Z so ChestFwd · ChestUp == 0.
	//    - Backward spine tilt begins as the hips fire (so the rear shoulder works under in the
	//      slot), peaks ~14-15 deg behind the front hip at contact, and HOLDS positive (~10 deg
	//      back) through arm extension before easing gently to ~5 deg back in the finish.
	// When the hands wrap well past the front shoulder, let the trunk
	// straighten toward them. Otherwise arm IK lifts the planted foot.
	const double WideWrap = PostWrap * Smooth(18.0, 35.0, Hands.X);
	const double PlateBend = Style.Bend * Set + 0.30 + 0.06 * Step * (1.0 - Brace) + 0.08 * Brace + 0.14 * Low + 0.10 * Far + 0.06 * Ext * (1.0 - PostWrap) - 0.22 * PostWrap - 0.22 * WideWrap;
	const double BackTilt = .004 * Finish + 0.04 * Load + (0.10 * Drive + 0.16 * Brace) * (1.0 - 0.25 * Ext) * (1.0 - 0.60 * PostWrap);
	S.ChestUp = FVector(-PlateBend, -BackTilt, 0.94).GetSafeNormal();
	{
		const FVector ChestHoriz = Dir(Chest, 0.0);
		const double ChestZ = -(ChestHoriz.X * S.ChestUp.X + ChestHoriz.Y * S.ChestUp.Y) / FMath::Max(S.ChestUp.Z, 0.25);
		S.ChestFwd = FVector(ChestHoriz.X, ChestHoriz.Y, ChestZ);
	}

	// 4. Rear leg (R): anchored at -34 cm through stride & plant (heel down [2]). As the swing
	//    starts the knee turns in and the heel comes up sharply onto the toe; by contact the knee
	//    is bent in an L under the hip, and through extension the rear foot drags smoothly
	//    forward behind the rotating hips instead of locking straight.
	const double RearDrive = FMath::Clamp(Drive + 0.25 * PostWrap, 0.0, 1.0);
	S.Ankle[R] = { 1.5 * Coil - 3.0 * Brace, -34.0 + 4.0 * Brace + 10.0 * Through + 2.0 * PostWrap + .35 * Finish, 3.5 * Drive + 7.0 * Brace + 1.5 * PostWrap };
	S.Toe[R] = Dir(Finish + 0.85 * FMath::Max(0.0, Hip) - 6.0 * (1.0 - RearDrive), -0.25 * Drive - 0.45 * Brace - 0.15 * PostWrap);
	S.Knee[R] = Dir(0.90 * Hip, -0.15 * Drive - 0.35 * Brace - 0.15 * PostWrap);

	// 5. Front leg (L) (Fortenbaugh [4] & Welch [3]):
	//    - Balanced reference: 62 cm ankle-to-ankle (-34..+28 cm), knees flexed ~45 deg.
	//    - Wide athletic stride: lifts cleanly (22 cm) with subtle inward gather, travels +36 cm
	//      forward (98 cm ankle-to-ankle, read by eye off one slow-motion clip: docs/research/
	//      swing/13-betts-clip-stance.md; not a measured base), lands CLOSED (-8.5 cm toward
	//      plate) with the knee bent about 26 deg, because the hips have come forward with it.
	//    - Contact, extension & finish: the lead knee firms toward contact (about 15 deg bent
	//      at contact) and then straightens against the block through extension; lead foot
	//      opens smoothly after contact.
	const double LeadFootOpen = .65 * Style.OpenCm * Feet + 24.0 * Step + 32.0 * FMath::Clamp(0.45 * Ext + 0.55 * PostWrap, 0.0, 1.0);
	// Meet the same braced landing from different starting widths. A high
	// kick tucks back toward the rear leg before the foot strides out.
	// On the way back, pick the foot up just enough to step back into the
	// box. Lift is nonzero throughout the outward stride, including the tap.
	const double ReturnLift = Lift == 0. ? (6. + .12 * Style.WrapDeg) * 4. * Step * Feet : 0.;
	const double Tuck = FMath::Max(0., Style.LiftCm - 15.) * Lift;
	S.Ankle[L] = { Style.OpenCm * Feet - 8.5 * Step + 3.0 * Lift,
		28.0 + (Style.WidthCm - 62.) * Feet + 36.0 * Step - .6 * Tuck, Style.LiftCm * Lift + ReturnLift };
	S.Toe[L] = Dir(LeadFootOpen - 12.0 * Lift, -0.32 * Lift);
	S.Knee[L] = Dir(.45 * Style.OpenCm * Feet + 14.0 * Step - 18.0 * Lift - .6 * Tuck + 28.0 * Brace + 22.0 * PostWrap, 0.35 * Lift);

	// 6. Head & eyes (Fortenbaugh [4]):
	//    - Quiet after foot plant, eyes locked on pitcher then ball, and held down on the contact
	//      zone through early extension before lifting toward the field in the finish.
	{
		const FVector Eye(S.Pelvis.X - 4.0, S.Pelvis.Y, S.Pelvis.Z + 68.0);
		FVector See = (In.Look - Eye).GetSafeNormal(1e-6, FVector(0, 1, 0));
		const FVector FieldDir = Dir(79.0, 0.05).GetSafeNormal();
		const double HeadUpOut = W * Smooth(0.10, 0.26, After);
		See = FMath::Lerp(See, FieldDir, 0.65 * HeadUpOut).GetSafeNormal();
		const FVector Front = S.ChestFwd.GetSafeNormal();
		FVector Round3;
		double Angle = 0.0;
		FQuat::FindBetweenNormals(Front, See).ToAxisAndAngle(Round3, Angle);
		const double Most = FMath::DegreesToRadians(102.0);
		if (Angle > Most)
		{
			See = FQuat(Round3, Most).RotateVector(Front);
		}
		See.Z = FMath::Clamp(See.Z, -0.58, 0.38);
		S.HeadFwd = See;
		const double HeadTilt = 0.24 * Brace * (1.0 - 0.85 * HeadUpOut);
		S.HeadUp = { -HeadTilt, -0.10 * Drive * (1.0 - HeadUpOut), 0.96 };
	}

	// 7. Hands locked to the bat handle (Invariant D4: 0.0 cm error) + chest-local elbow poles:
	//    - Both elbows stay relaxed off the ribs in stance/load (below shoulder height), then
	//      slot cleanly in front of the trail hip into contact before extending out through the
	//      ball and wrapping into the high finish.
	OutReach.At[L] = In.Knob + Axis * GripLowCm;
	OutReach.At[R] = In.Knob + Axis * GripHighCm;
	OutReach.Lean = 0.7f;
	for (int32 Sd = 0; Sd < 2; ++Sd)
	{
		OutReach.Weight[Sd] = 1.f;
		OutReach.Past[Sd] = (float)GripPastCm;
	}
	const FVector ElbowLStance(0.55, 0.85, -0.55);
	const FVector ElbowLExt(0.48, 1.0, -0.42);
	const FVector ElbowLFinish(0.45, 0.90, -0.25);
	S.Elbow[L] = FMath::Lerp(FMath::Lerp(ElbowLStance, ElbowLExt, Ext), ElbowLFinish, PostWrap);

	// Back elbow stays relaxed out/down below shoulder height in stance & load (air gap off the
	// ribs without chicken-winging), then slots cleanly down/forward in front of the trail hip.
	const FVector ElbowRStance(-0.55 - Style.Elbow, 0.10, -0.82 + Style.Elbow);
	const FVector ElbowRSlot(-0.15, 0.70, -0.95);
	const FVector ElbowRExt(-0.28, 0.90, -0.45);
	const FVector ElbowRFinish(-0.22, 0.95, -0.32);
	const FVector ElbowRPre = FMath::Lerp(ElbowRStance, ElbowRSlot, Drive);
	S.Elbow[R] = FMath::Lerp(FMath::Lerp(ElbowRPre, ElbowRExt, Ext), ElbowRFinish, PostWrap);

	Stand(S, Skel, Ground);
	return S;
}

namespace
{
	FBbStick Mix(const FBbStick& A, const FBbStick& B, double W)
	{
		if (W <= 0.0)
		{
			return A;
		}
		if (W >= 1.0)
		{
			return B;
		}
		FBbStick Out;
		for (int32 K = 0; K < FBbStick::Num; ++K)
		{
			Out.V()[K] = FMath::Lerp(A.V()[K], B.V()[K], W);
		}
		return Out;
	}

	/** His eyes on a point, as far round as a neck turns from the chest. */
	FVector Watch(const FBbStick& S, const FVector& Look, double MostDeg)
	{
		const FVector Eye(S.Pelvis.X, S.Pelvis.Y, S.Pelvis.Z + 68.0);
		FVector See = (Look - Eye).GetSafeNormal(1e-6, FVector(0, 1, 0));
		const FVector Front = S.ChestFwd.GetSafeNormal(1e-6, FVector(0, 1, 0));
		FVector Round;
		double Angle = 0.0;
		FQuat::FindBetweenNormals(Front, See).ToAxisAndAngle(Round, Angle);
		const double Most = FMath::DegreesToRadians(MostDeg);
		if (Angle > Most)
		{
			See = FQuat(Round, Most).RotateVector(Front);
		}
		See.Z = FMath::Clamp(See.Z, -0.7, 0.8);
		return See;
	}

	/** A fielder's throw (BbMotion::Field), toward +Y: a right-hander turns side on (chest to
	 *  -X, glove shoulder at the target), steps at it and throws three-quarter. The stride is
	 *  laid out about where he stands, so that he ends the throw near the same spot. */
	const TArray<FKey>& ThrowKeys()
	{
		static TArray<FKey> Keys;
		if (Keys.Num() > 0)
		{
			return Keys;
		}
		auto Add = [&](float T, TFunctionRef<void(FBbStick&)> Fill)
		{
			FKey K;
			K.T = T;
			Fill(K.S);
			Keys.Add(K);
		};
		const int32 L = 0, R = 1;
		// The gather: the ball brought in to the hand, the body starting to turn.
		Add(BbMotion::ThrowStartS, [&](FBbStick& S)
		{
			S.Pelvis = { 0, -8, 91 };
			S.PelvisFwd = { -0.5, 0.85, 0 };
			S.ChestFwd = { -0.5, 0.85, -0.1 };
			S.HeadFwd = { 0, 1, 0 };
			S.Wrist[R] = { 15, 25, -26 };
			S.Wrist[L] = { -15, 25, -26 };
			S.Elbow[R] = { -1, -0.2, -0.6 };
			S.Elbow[L] = { 1, -0.2, -0.6 };
			S.Ankle[R] = { -12, -18, 0 };
			S.Ankle[L] = { 12, -4, 0 };
			S.Knee[R] = { -0.5, 0.85, 0 };
			S.Knee[L] = { -0.5, 0.85, 0 };
			S.Toe[R] = { -0.5, 0.85, 0 };
			S.Toe[L] = { -0.5, 0.85, 0 };
		});
		// Side on, the weight on the back foot, the hands breaking, the front foot coming up.
		Add(-0.27f, [&](FBbStick& S)
		{
			S.Pelvis = { 0, -22, 88 };
			S.PelvisFwd = { -1, 0.1, 0 };
			S.ChestFwd = { -1, 0, -0.05 };
			S.ChestUp = { 0, -0.1, 1 };
			S.HeadFwd = { -0.3, 1, 0 };
			S.Wrist[R] = { -36, -10, -37 };
			S.Elbow[R] = { -1, -0.5, 0.1 };
			S.Wrist[L] = { 46, 14, -10 };
			S.Elbow[L] = { 0.3, -0.3, -1 };
			S.Ankle[R] = { -2, -40, 0 };
			S.Knee[R] = { -0.9, 0.4, 0 };
			S.Toe[R] = { -1, 0.1, 0 };
			S.Ankle[L] = { -4, -6, 12 };
			S.Knee[L] = { -0.6, 1, 0.3 };
			S.Toe[L] = { -0.5, 1, -0.2 };
		});
		// The front foot down, the hips opening, the chest still closed, the arm up and cocked.
		Add(-0.12f, [&](FBbStick& S)
		{
			S.Pelvis = { -1, -4, 84 };
			S.PelvisFwd = { -0.58, 0.82, -0.05 };
			S.PelvisUp = { 0, 0.08, 1 };
			S.ChestFwd = { -1, 0.15, 0 };
			S.ChestUp = { 0, 0.08, 1 };
			S.HeadFwd = { -0.1, 1, 0 };
			S.Wrist[R] = { -40, -14, 24 };
			S.Elbow[R] = { -1, -0.2, -1 };
			S.Wrist[L] = { 43, 15, -10 };
			S.Elbow[L] = { 0.3, -0.3, -1 };
			S.Ankle[R] = { 0, -40, 2 };
			S.Knee[R] = { -0.5, 1, -0.2 };
			S.Toe[R] = { -0.8, 0.4, -0.3 };
			S.Ankle[L] = { 0, 34, 0 };
			S.Knee[L] = { -0.1, 1, 0.3 };
			S.Toe[L] = { -0.2, 1, 0 };
		});
		// The arm laid back: the chest square to the target, the elbow leading the hand.
		Add(-0.04f, [&](FBbStick& S)
		{
			S.Pelvis = { -2, 6, 84 };
			S.PelvisFwd = { 0.08, 1, -0.16 };
			S.ChestFwd = { -0.35, 1, -0.21 };
			S.ChestUp = { 0.08, 0.26, 1 };
			S.HeadFwd = { 0, 1, 0 };
			S.Wrist[R] = { -33, -27, 17 };
			S.Elbow[R] = { -1, 0.5, -0.5 };
			S.Wrist[L] = { 2, 24, -22 };
			S.Elbow[L] = { 0.6, -0.5, -0.8 };
			S.Ankle[R] = { -4, -32, 6 };
			S.Knee[R] = { -0.2, 1, -0.5 };
			S.Toe[R] = { -0.4, 0.6, -0.6 };
			S.Ankle[L] = { 0, 34, 0 };
			S.Knee[L] = { -0.1, 1, 0.3 };
			S.Toe[L] = { -0.2, 1, 0 };
		});
		// The release: over the front leg, the arm out and up.
		Add(0.f, [&](FBbStick& S)
		{
			S.Pelvis = { -2, 12, 85 };
			S.PelvisFwd = { 0.29, 1, -0.25 };
			S.ChestFwd = { 0.35, 1, -0.51 };
			S.ChestUp = { 0.32, 0.51, 1 };
			S.HeadFwd = { 0, 1, -0.05 };
			S.HeadUp = { 0.12, 0.05, 1 };
			S.Wrist[R] = { -31, 32, 30 };
			S.Elbow[R] = { -1, -0.2, -0.6 };
			S.Wrist[L] = { -4, 25, -21 };
			S.Elbow[L] = { 0.4, -0.5, -1 };
			S.Ankle[R] = { -8, -20, 10 };
			S.Knee[R] = { -0.1, 1, -0.6 };
			S.Toe[R] = { -0.2, 0.6, -0.8 };
			S.Ankle[L] = { 0, 34, 0 };
			S.Knee[L] = { 0, 1, 0.2 };
			S.Toe[L] = { -0.2, 1, 0 };
		});
		// The follow-through: the trunk carried on over the front leg by the arm's own weight,
		// the hand finishing down past the far knee, the glove tucked at the ribs with its
		// elbow down and back, the back leg coming through.
		Add(0.18f, [&](FBbStick& S)
		{
			S.Pelvis = { 7, 25, 87 };
			S.PelvisFwd = { 0.4, 1, -0.50 };
			S.ChestFwd = { 0.6, 0.8, -1.1 };
			S.ChestUp = { 0.5, 1.1, 0.78 };
			S.HeadFwd = { 0, 1, -0.1 };
			S.Wrist[R] = { 30, 40, -24 };
			S.Elbow[R] = { -0.6, 0.2, -1 };
			S.Wrist[L] = { -6, 26, -20 };
			S.Elbow[L] = { 0.3, -0.5, -1 };
			S.Ankle[R] = { -20, 8, 14 };
			S.Knee[R] = { -0.3, 1, 0 };
			S.Toe[R] = { 0, 0.8, -0.6 };
			S.Ankle[L] = { 0, 34, 0 };
			S.Knee[L] = { 0, 1, 0.2 };
			S.Toe[L] = { -0.2, 1, 0 };
		});
		// The finish: both feet down, square to where the ball went.
		Add(BbMotion::ThrowEndS, [&](FBbStick& S)
		{
			S.Pelvis = { -4, 22, 93 };
			S.ChestFwd = { 0, 1, -0.1 };
			S.Wrist[R] = { -4, 10, -48 };
			S.Wrist[L] = { 4, 10, -48 };
			// (Arms hanging, the elbows back: not out to the sides like hands on hips.)
			S.Elbow[R] = { -0.3, -1, -0.2 };
			S.Elbow[L] = { 0.3, -1, -0.2 };
			S.Ankle[R] = { -18, 20, 0 };
			S.Ankle[L] = { 10, 34, 0 };
		});
		return Keys;
	}

	/** A fielder's quick throw (BbMotion::Field, FFieldIn::Quick): the short feed to a base from
	 *  a man who has just taken the ball, a snap throw. He stays square to the target and the
	 *  ball goes from both hands to the ear and out with a short flick of the forearm: no turn
	 *  side on, no stride, no arm laid back. (The sim lets the ball go from its overhand
	 *  height, so the hand ends high, as for any throw: invariant 4.) Same times as
	 *  ThrowKeys. A right-hander (a left-hander is shown in a mirror). */
	const TArray<FKey>& QuickKeys()
	{
		static TArray<FKey> Keys;
		if (Keys.Num() > 0)
		{
			return Keys;
		}
		auto Add = [&](float T, TFunctionRef<void(FBbStick&)> Fill)
		{
			FKey K;
			K.T = T;
			Fill(K.S);
			Keys.Add(K);
		};
		const int32 L = 0, R = 1;
		// The gather, as the throw's: the ball brought in to the hands.
		Add(BbMotion::ThrowStartS, [&](FBbStick& S)
		{
			S.Pelvis = { 0, -4, 92 };
			S.ChestFwd = { 0, 1, -0.1 };
			S.Wrist[R] = { 15, 25, -26 };
			S.Wrist[L] = { -15, 25, -26 };
			S.Elbow[R] = { -1, -0.2, -0.6 };
			S.Elbow[L] = { 1, -0.2, -0.6 };
		});
		// The ball up by the ear, the elbow bent and in close, the glove hand out to the target.
		Add(-0.1f, [&](FBbStick& S)
		{
			S.Pelvis = { 0, -1, 91 };
			S.ChestFwd = { 0, 1, -0.1 };
			S.HeadFwd = { 0, 1, 0 };
			S.Wrist[R] = { 4, 6, 22 };
			S.Elbow[R] = { -1, -0.8, -0.2 };
			S.Wrist[L] = { -10, 34, -10 };
			S.Elbow[L] = { 1, -0.3, -0.6 };
			S.Ankle[L] = { 14, 10, 0 };
		});
		// The release: the forearm flicked forward, the chest leaning at the target.
		Add(0.f, [&](FBbStick& S)
		{
			S.Pelvis = { 0, 5, 90 };
			S.ChestFwd = { 0, 1, -0.28 };
			S.ChestUp = { 0, 0.12, 1 };
			S.HeadFwd = { 0, 1, -0.05 };
			S.Wrist[R] = { 2, 34, 26 };
			S.Elbow[R] = { -1, -0.3, -0.2 };
			S.Wrist[L] = { -8, 22, -30 };
			S.Elbow[L] = { 1, -0.3, -0.6 };
			S.Ankle[L] = { 14, 20, 0 };
			S.Knee[L] = { 0, 1, 0.3 };
		});
		// The hand follows through and drops.
		Add(0.15f, [&](FBbStick& S)
		{
			S.Pelvis = { 0, 8, 91 };
			S.ChestFwd = { 0, 1, -0.22 };
			S.Wrist[R] = { 0, 30, -20 };
			S.Elbow[R] = { -1, -0.2, -0.6 };
			S.Wrist[L] = { -8, 22, -32 };
			S.Ankle[L] = { 14, 20, 0 };
		});
		// The finish: easy, square to where the ball went.
		Add(BbMotion::ThrowEndS, [&](FBbStick& S)
		{
			S.Pelvis = { 0, 9, 94 };
			S.ChestFwd = { 0, 1, -0.05 };
			S.Wrist[R] = { -4, 10, -48 };
			S.Wrist[L] = { 4, 10, -48 };
			S.Ankle[L] = { 12, 18, 0 };
		});
		return Keys;
	}
}

FBbStick BbMotion::Field(const FFieldIn& In, const FBbSkeleton& Skel, const FBbMotionGround& Ground, FBbReach& OutReach, FVector& OutPocket, FVector& OutLanding)
{
	const int32 L = 0, R = 1;
	// Standing easy, and down and set as the pitch is thrown: feet wide, knees bent, the
	// trunk forward, hands hanging in front of the knees.
	FBbStick S;
	{
		FBbStick Set;
		Set.Pelvis = { 0, -6, 81 };
		Set.ChestFwd = { 0, 1, -0.5 };
		Set.ChestUp = { 0, 0.5, 1 };
		Set.Ankle[L] = { 27, 0, 0 };
		Set.Ankle[R] = { -27, 0, 0 };
		Set.Knee[L] = { 0.35, 1, 0 };
		Set.Knee[R] = { -0.35, 1, 0 };
		Set.Toe[L] = { 0.25, 1, 0 };
		Set.Toe[R] = { -0.25, 1, 0 };
		Set.Wrist[L] = { 0, 20, -44 };
		Set.Wrist[R] = { 0, 20, -44 };
		Set.Elbow[L] = { 1, -0.3, -0.2 };
		Set.Elbow[R] = { -1, -0.3, -0.2 };
		S = Mix(S, Set, Smooth(0.0, 1.0, In.Ready));
	}
	// With the ball: hands together in front of his chest.
	{
		FBbStick Has;
		Has.ChestFwd = { 0, 1, -0.08 };
		// Leave the leather on the glove side once the bare hand
		// withdraws. The ready-to-throw grip needs its own space.
		Has.Wrist[R] = { 6, 25, -19 };
		Has.Wrist[L] = { -6, 29, -32 };
		Has.Fingers[L] = { 0.2, 0.1, 1 };
		Has.Elbow[R] = { -1, -0.2, -0.6 };
		Has.Elbow[L] = { 1, -0.2, -0.6 };
		S = Mix(S, Has, FMath::Clamp((double)In.Carry, 0.0, 1.0));
	}
	// The glove to the ball. He bends for a low one and reaches up for a high one, turns his
	// chest to it, and steps toward one that is away from him with the foot on that side.
	OutPocket = FVector(0, 0.3, 1).GetSafeNormal();
	const double Throw = FMath::Clamp((double)In.Throw, 0.0, 1.0);
	if (In.Glove > 0.f || In.StepT >= 0.f || In.Plant > 0.f)
	{
		// The sim has many a ball caught over the man's own feet. He takes it in front of
		// him: he gives ground until it is a forearm ahead of his middle.
		const double Back = FMath::Clamp(34.0 - In.GloveAt.Y, 0.0, 50.0) * (1.0 - Smooth(40.0, 70.0, FMath::Abs(In.GloveAt.X)));
		const FVector2D Flat(In.GloveAt.X, In.GloveAt.Y + Back);
		const double Dist = Flat.Size();
		// (Which way a ball close in lies means little; one away from him he turns and leans to.)
		const double Away = Smooth(25.0, 60.0, Dist);
		const FVector2D Dir = (Dist > 1.0 ? Flat / Dist : FVector2D(0.0, 1.0)) * Away + FVector2D(0.0, 1.0 - Away);
		const double Low = 1.0 - Smooth(25.0, 95.0, In.GloveAt.Z);
		const double High = Smooth(170.0, 240.0, In.GloveAt.Z);
		const double Far = Smooth(45.0, 110.0, Dist);
		FBbStick G;
		// (One over his head he goes up for: BbMotion::JumpForCm.)
		const double Jump = JumpForCm(In.GloveAt.Z);
		// For a ball on the ground his hips come down about to his knees and no lower, and go
		// back behind his heels; he folds at them until his back is flat and his shoulders are
		// over the ball, the glove out in front of his face (Vizquel, Kikuchi, Sakamoto and a
		// Baltimore shortstop in slow motion, player-visuals §10). On the run he stays higher.
		const double HipLow = In.bCharging ? 33.0 : 36.0;
		G.Pelvis = { Dir.X * 18.0 * Far, 2.0 + Dir.Y * 18.0 * Far - (In.bCharging ? 17.0 : 22.0) * Low, 96.0 - HipLow * Low - 4.0 * Far + Jump };
		G.ChestFwd = FMath::Lerp(FVector(Dir.X * 0.6, 0.6 + Dir.Y * 0.6, -0.15 + 0.3 * High), FVector(Dir.X * 0.3, 0.36, -1.0), Low);
		G.ChestUp = FMath::Lerp(FVector(Dir.X * 0.3 * Far, 0.2 + Dir.Y * 0.3 * Far, 1.0), FVector(0.0, 1.0, 0.36), Low);
		G.PelvisFwd = FVector(0.0, 1.0, -1.25 * Low);
		G.PelvisUp = FVector(0.0, 1.25 * Low, 1.0);
		OutReach.HipFloor = float(96.0 - HipLow - 6.0);
		// Reach across the body with the glove shoulder. The hips stay
		// more open to the next step, with the spine taking the difference.
		const double Across = FMath::Clamp(-In.GloveAt.X / 45., -1., 1.);
		const double ReachTurn = 0.22 + 0.12 * Low + 0.12 * Across;
		const FQuat HipTurn(FVector::UpVector, -0.4 * ReachTurn);
		const FQuat ShoulderTurn(FVector::UpVector, ReachTurn);
		G.PelvisFwd = HipTurn.RotateVector(G.PelvisFwd);
		G.PelvisUp = HipTurn.RotateVector(G.PelvisUp);
		G.ChestFwd = ShoulderTurn.RotateVector(G.ChestFwd);
		G.ChestUp = ShoulderTurn.RotateVector(G.ChestUp);
		// (A wide base for a low one, the glove-side foot a little ahead.)
		const double Wide = 14.0 + 21.0 * Low;
		G.Ankle[L] = { Wide, 5.0 * Low, Jump };
		G.Ankle[R] = { -Wide, -4 - 4.0 * Low, Jump };
		if (Jump > 0.0)
		{
			G.Toe[L] = G.Toe[R] = FVector(0.0, 1.0, -FMath::Min(Jump / 15.0, 1.2));
		}
		G.Toe[L].X += 0.3 * Low;
		G.Toe[R].X -= 0.3 * Low;
		const int32 Near = Dir.X >= 0.0 ? L : R;
		G.Ankle[Near] += FVector(Dir.X, Dir.Y, 0.0) * (45.0 * Far);
		G.Toe[Near] = FVector(Dir.X * Far, 1.0 - Far + Dir.Y * Far, 0.0).GetSafeNormal(1e-6, FVector(0, 1, 0));
		G.Knee[L] = { 0.3 + 0.3 * Low, 1, 0 };
		G.Knee[R] = { -0.3 - 0.3 * Low, 1, 0 };
		G.Knee[Near] = FMath::Lerp(G.Knee[Near], FVector(Dir.X, Dir.Y, 0.0), 0.7 * Far);
		G.Wrist[L] = { -4, 34, -20 };
		G.Elbow[L] = { 1, -0.2, -0.8 };
		G.Pelvis.Y -= Back;
		G.Ankle[L].Y -= Back;
		G.Ankle[R].Y -= Back;
		// The bare hand beside the glove for a ball in front of him, out of the way otherwise.
		const double Two = (1.0 - Far) * (1.0 - High);
		// (Bent over a ground ball, "in front of the chest" is toward the ground: the bare hand
		// rides just above and beside the glove, ready to cover the ball.)
		G.Wrist[R] = FMath::Lerp(FVector(-6, 6, -50), FMath::Lerp(FVector(4, 30, -28), FVector(-7, 37, 3), Low), Two);
		if (In.bCharging)
		{
			// On the run the bare hand hangs ahead of that hip, the elbow behind it, ready to
			// come to the glove: not parked on the hip with the elbow in the air.
			G.Wrist[R] = Facing(G.ChestFwd, G.ChestUp).UnrotateVector(FVector(-11, 17, -44));
		}
		G.Elbow[R] = In.bCharging ? Facing(G.ChestFwd, G.ChestUp).UnrotateVector(FVector(-0.5, -1, 0.1)) : FVector(-1, -0.3, -0.5);
		// The glove's fingers point away from his middle: up above the belt, down below it,
		// out to the side for a wide one.
		const FVector From(In.GloveAt.X, 0.0, In.GloveAt.Z - 100.0);
		FVector Point = From + FVector(0, 0, 1) * 14.0 * FMath::Exp(-From.Size() / 14.0);
		Point = Point.GetSafeNormal(1e-6, FVector(0, 0, 1)) + FVector(0, 0.3, 0);
		Point.Normalize();
		G.Fingers[L] = Point;
		OutPocket = Point;
		// The stretch at a bag (agent-models §5.8; the owner's plays 86 and 5593/3): for a
		// throw he takes well out from the bag (the sim has him take it up to 2.1 m from it)
		// the foot of his throwing side stays on the bag's edge toward the ball, the glove-side
		// foot steps out along the line to the ball, his hips go out and down between them as
		// far as the back leg lets them, and his trunk leans over the front knee after the
		// glove. The further out the ball, the longer and lower the stretch. A ball above his
		// head is not stretched for.
		double Stretch = 0.0;
		// A force at first he can reach (In.bFinalFirst): the planted stance below. Which shoe is
		// on the bag, and how far the other steps, is not the same question as how far the glove
		// has to go, so the feet are posed on their own clocks (In.Plant, In.Stride) and only the
		// size of the stride follows the throw.
		bool bPlanted = false;
		FBbStick Planted;
		if (In.Bag > 0.f)
		{
			const FVector2D FromBag(In.GloveAt.X - In.BagAt.X, In.GloveAt.Y - In.BagAt.Y);
			const double D = FromBag.Size();
			Stretch = FMath::Clamp((double)In.Bag, 0.0, 1.0) * Smooth(BagStretchFromCm, BagStretchFromCm + 50.0, D) * (1.0 - Smooth(180.0, 235.0, In.GloveAt.Z));
			if (In.bFinalFirst)
			{
				// Only a ball overhead is left to the regular pose (he jumps for it).
				Stretch = FMath::Clamp((double)In.Bag, 0.0, 1.0) * (1.0 - Smooth(235.0, 275.0, In.GloveAt.Z));
			}
			if (Stretch > 0.0)
			{
				const FVector2D Back2(-In.Incoming.X, -In.Incoming.Y);
				const FVector2D Thrower = Back2.IsNearlyZero(1e-4) ? FVector2D(0.0, 1.0) : Back2.GetSafeNormal();
				// Toward the ball from the bag; for one over the bag, toward the man who threw it.
				const FVector2D Aim = In.bFinalFirst && D > 1.0
					? FMath::Lerp(Thrower, FromBag / D, Smooth(25.0, 60.0, D)).GetSafeNormal()
					: (D > 1.0 ? FromBag / D : Thrower);
				const FVector U(Aim.X, Aim.Y, 0.0);
				// On first the heel can use the near edge of the 18-inch bag.
				const double Plant = In.bFinalFirst ? 18.0 : BagToeCm;
				const FVector Rear = FVector(In.BagAt.X, In.BagAt.Y, 0.0) + U * Plant;
				// How much of the full stretch the ball asks for, from his back foot.
				const double Long = In.bFinalFirst ? FMath::Clamp((D - 30.0) / 140.0, 0.0, 1.0)
					: FMath::Clamp((D - BagToeCm - 100.0) / 95.0, 0.0, 1.0);
				const double Out = In.bFinalFirst ? 8.0 + 62.0 * Long : 15.0 + 63.0 * Long;
				// The back leg nearly straight from the bag to the hip.
				const double Leg = 0.97 * Skel.LegCm();
				const double RearHip = BagHighCm + Skel.AnkleCm() + FMath::Sqrt(FMath::Max(Leg * Leg - Out * Out, 0.0));
				// The step the glove asks for: short for a ball over the bag, a full split for one
				// well out in front.
				const double LeadDist = In.bFinalFirst ? 32.0 + 56.0 * Long : 0.0;
				double Hip = RearHip;
				if (In.bFinalFirst)
				{
					const double Span = (LeadDist - Out) * (LeadDist - Out) + 64.0;
					Hip = FMath::Min(RearHip, Skel.AnkleCm() + FMath::Sqrt(FMath::Max(Leg * Leg - Span, 0.0))) - 5.0 * (1.0 - Long);
				}
				FBbStick T = G;
				T.Pelvis = Rear + U * Out + FVector(0.0, 0.0, FMath::Max(Hip, 44.0));
				T.PelvisFwd = FVector(U.X, U.Y, 0.0);
				T.PelvisUp = FVector(0, 0, 1) + U * (0.25 * Long);
				T.ChestUp = FVector(0, 0, 1) + U * (0.25 + 0.75 * Long);
				T.ChestFwd = U + FVector(0, 0, -0.2 - 0.5 * Long);
				if (In.bFinalFirst)
				{
					// Turn the glove shoulder toward the throw and reach along
					// the forearm, so the solver need not drag the hips after it.
					const FVector Side(U.Y, -U.X, 0.0);
					const FVector Forward = T.ChestFwd.GetSafeNormal();
					// Open the hips with the shoulders, bringing the rear hip
					// over the bag and the lead hip over the planted heel.
					// (The turn grows with the throw's distance: a ball over the bag is taken
					// nearly square, one far out is reached for glove shoulder first.)
					const double Turn = 1.5 * Smooth(60.0, 150.0, D);
					T.PelvisFwd = U - Side * (1.5 * Smooth(90.0, 120.0, D));
					T.ChestUp = FVector::CrossProduct(Side, Forward);
					T.ChestFwd = Forward - Side * Turn;
					const FVector Shoulder = T.Pelvis + T.ChestUp * 45.0;
					Point = FMath::Lerp(Point, (In.GloveAt - Shoulder).GetSafeNormal(), Stretch).GetSafeNormal();
					G.Fingers[L] = T.Fingers[L] = OutPocket = Point;
				}
				T.Ankle[R] = FVector(Rear.X, Rear.Y, BagHighCm);
				T.Toe[R] = U;
				T.Knee[R] = U * 0.4 + FVector(0, 0, -1);
				// As the hips lower, use the available length of the lead leg. Keep a
				// little flex in that knee to take the weight after the catch.
				const double Rise = T.Pelvis.Z - Skel.AnkleCm();
				const double Lead = FMath::Sqrt(FMath::Max(0.0, Leg * Leg - Rise * Rise - 64.0));
				const double Ahead = In.bFinalFirst ? LeadDist : Out + FMath::Clamp(Lead, 42.0, 42.0 + 22.0 * Long);
				T.Ankle[L] = Rear + U * Ahead + FVector(U.Y, -U.X, 0.0) * 8.0;
				T.Toe[L] = U;
				T.Knee[L] = U + FVector(0, 0, 0.3);
				T.Wrist[L] = { 0, 52, 4 };
				T.Elbow[L] = { 1, -0.2, -0.6 };
				// The bare hand back and out for balance.
				T.Wrist[R] = { -22, -14, -40 };
				T.Elbow[R] = { -1, -0.6, 0 };
				G = Mix(G, T, Stretch);
				bPlanted = In.bFinalFirst;
				Planted = G;
				// His feet stay where they are (the back one on the bag): what the arm falls
				// short by, the trunk makes up, not the whole body (review 2026-12-06 P2: the
				// shoe was pulled off the bag).
				OutReach.Lean = FMath::Max(OutReach.Lean, (float)Stretch);
			}
		}
		// The palm normal, not the finger axis, faces the arriving ball.
		// Work in figure space so the actor mirror handles either hand.
		OutReach.Palm = In.Incoming.GetSafeNormal(1e-6, FVector(0, 1, 0));
		Point = FVector::VectorPlaneProject(Point, OutReach.Palm).GetSafeNormal(1e-6,
			FVector::VectorPlaneProject(FVector::UpVector, OutReach.Palm).GetSafeNormal(1e-6, FVector(0, 1, 0)));
		G.Fingers[L] = Point;
		// What the bend, the turn and the step leave short, the whole of him makes up: he
		// lunges at one away from him, gets down to one on the ground, leaves his feet for
		// one overhead. (Not from a stretch at a bag: his foot stays on it.)
		{
			const FVector Shoulder = G.Pelvis + G.ChestUp.GetSafeNormal() * 46.0 + G.ChestFwd.GetSafeNormal() * 6.0;
			const FVector Need = In.GloveAt - Point * BallInMittCm - Shoulder;
			const double Short = (Need.Size() - 0.9 * Skel.ArmCm()) * (1.0 - Stretch);
			if (Short > 0.0)
			{
				const FVector Go = Need.GetSafeNormal() * FMath::Min(Short, 90.0);
				const double Up = FMath::Max(Go.Z, 0.0), Down = FMath::Max(-Go.Z, 0.0);
				G.Pelvis += FVector(Go.X, Go.Y, Up - FMath::Min(Down, FMath::Max(G.Pelvis.Z - (96.0 - HipLow - 4.0), 0.0)));
				G.Ankle[Near] += FVector(Go.X, Go.Y, 0.0);
				// He rises on his toes for a little of it, before his feet leave the ground:
				// a ball within a stretch of his reach is not a jump (the owner's play 83).
				const double Off = FMath::Max(Up - ToeRiseCm, 0.0);
				G.Ankle[L].Z += Off;
				G.Ankle[R].Z += Off;
			}
		}
		OutPocket = Point;
		G.Fingers[L] = OutPocket;
		OutReach.At[L] = In.GloveAt - Point * BallInMittCm;
		OutReach.PocketCm = BallInMittCm;
		OutReach.Weight[L] = (float)(FMath::Clamp((double)In.Glove, 0.0, 1.0) * (1.0 - Throw));
		OutReach.bScoop = In.GloveAt.Z < 45.0 && In.Bag == 0.f;
		const FBbStick Standing = S;
		S = Mix(S, G, In.bCharging ? In.Glove : Smooth(0.0, 1.0, In.Glove));
		// The feet of a planted stance run on their own clocks: the throwing-side shoe is on the
		// edge of the bag before the glove comes out, and the free one is down a moment before
		// the catch. After the catch the hips and trunk come over the bent lead knee first
		// (below, with the step through); without a step through the feet ease back together.
		if (bPlanted && In.StepT < 0.f)
		{
			const double Pw = FMath::Clamp((double)In.Plant, 0.0, 1.0), Sw = FMath::Clamp((double)In.Stride, 0.0, 1.0);
			S.Ankle[R] = FMath::Lerp(Standing.Ankle[R], Planted.Ankle[R], Pw);
			S.Ankle[R].Z += 9.0 * 4.0 * Pw * (1.0 - Pw);
			S.Toe[R] = FMath::Lerp(Standing.Toe[R], Planted.Toe[R], Pw).GetSafeNormal(1e-6, FVector(0, 1, 0));
			S.Knee[R] = FMath::Lerp(Standing.Knee[R], Planted.Knee[R], Pw);
			S.Ankle[L] = FMath::Lerp(Standing.Ankle[L], Planted.Ankle[L], Sw);
			S.Ankle[L].Z += 16.0 * 4.0 * Sw * (1.0 - Sw);
			S.Toe[L] = FMath::Lerp(Standing.Toe[L], Planted.Toe[L], Sw).GetSafeNormal(1e-6, FVector(0, 1, 0));
			S.Knee[L] = FMath::Lerp(Standing.Knee[L], Planted.Knee[L], Sw);
			// Neither leg can reach farther than it is long: the hips follow the shoe that is down.
			const double LegLen = 0.97 * Skel.LegCm();
			for (int32 Side : { R, L })
			{
				const double Up = S.Pelvis.Z - S.Ankle[Side].Z;
				const double Reach = FMath::Sqrt(FMath::Max(LegLen * LegLen - Up * Up, 0.0));
				FVector Over = S.Pelvis - S.Ankle[Side];
				Over.Z = 0.0;
				if (Over.Size() > Reach)
				{
					S.Pelvis -= Over.GetSafeNormal() * (Over.Size() - Reach);
				}
			}
		}
		if (In.StepT >= 0.f && bPlanted)
		{
			// He already secured the throw. Keep the lead shoe planted, lift the
			// trailing foot off the bag and bring it up alongside. The hands still
			// close together on the ordinary transfer clock. The trunk comes up with
			// the hips (not on the faster clock of the glove), so the chest does not
			// recoil while the belt is still over the front knee.
			const FVector Step = G.Ankle[L] - Standing.Ankle[L];
			OutLanding = Step;
			const double Lift = Smooth(0.10, 0.48, In.StepT);
			const double Rise = Smooth(0.10, 0.50, In.StepT);
			S.Ankle[L] = G.Ankle[L];
			S.Ankle[R] = FMath::Lerp(G.Ankle[R], Standing.Ankle[R] + Step, Lift);
			S.Ankle[R].Z += 14.0 * 4.0 * Lift * (1.0 - Lift);
			S.Pelvis = FMath::Lerp(G.Pelvis, Standing.Pelvis + Step, Rise);
			S.PelvisUp = FMath::Lerp(G.PelvisUp, Standing.PelvisUp, Rise);
			S.PelvisFwd = FMath::Lerp(G.PelvisFwd, Standing.PelvisFwd, Rise);
			S.ChestUp = FMath::Lerp(G.ChestUp, Standing.ChestUp, Rise);
			S.ChestFwd = FMath::Lerp(G.ChestFwd, Standing.ChestFwd, Rise);
			for (int32 Side = 0; Side < 2; ++Side)
			{
				S.Knee[Side] = FMath::Lerp(G.Knee[Side], Standing.Knee[Side], Lift);
				S.Toe[Side] = FMath::Lerp(G.Toe[Side], Standing.Toe[Side], Lift);
			}
		}
	}
	if (Throw > 0.0)
	{
		FBbStick Th = Through(ThrowKeys(), In.ThrowT);
		// Stay long through pronation before the hand crosses the belt.
		const double Whip = Smooth(0., 0.052, In.ThrowT) * (1 - Smooth(0.052, 0.16, In.ThrowT));
		Th.Wrist[R] = FMath::Lerp(Th.Wrist[R], FVector(-14, 51, -9), Whip);
		// Ease into ground contact without the neighbouring airborne keys
		// carrying the shoe past the plant. Step out only after the arm crosses.
		if (In.ThrowT >= -0.27f)
		{
			const double Stride = Smooth(-0.27, -0.12, In.ThrowT);
			Th.Ankle[L] = FMath::Lerp(FVector(-4, -6, 12), FVector(0, 34, 0), Stride);
			Th.Ankle[L].X += 10.0 * Smooth(0.18, ThrowEndS, In.ThrowT);
		}
		const double Quick = FMath::Clamp((double)In.Quick, 0.0, 1.0);
		if (Quick > 0.0)
		{
			Th = Mix(Th, Through(QuickKeys(), In.ThrowT), Quick);
		}
		if (Quick > 0.0 && !In.bFlip)
		{
			// A running feed has time for a short draw behind the ear,
			// but no full arm circle or across-the-body recovery step.
			const double Draw = Quick * Smooth(-0.27, -0.135, In.ThrowT) * (1 - Smooth(-0.135, -0.035, In.ThrowT));
			Th.Wrist[R] = FMath::Lerp(Th.Wrist[R], FVector(-20, -19, 23), Draw);
			Th.Elbow[R] = FMath::Lerp(Th.Elbow[R], FVector(-1, -0.25, -0.6), Draw);
			const double Follow = Quick * Smooth(-0.09, 0.04, In.ThrowT) * (1 - Smooth(0.10, 0.34, In.ThrowT));
			Th.Wrist[R] = FMath::Lerp(Th.Wrist[R], FVector(-4, 50, 12), Whip * Quick);
			Th.ChestUp.X += 0.24 * Follow;
			Th.ChestFwd.X += 0.13 * Follow;
			Th.ChestFwd.Z -= 0.18 * Follow;
		}
		if (In.bFlip)
		{
			// Low force feed: pendulum from behind the thigh through the
			// recorded waist-high release. Finish palm up toward the receiver.
			const double T = In.ThrowT;
			const double Swing = Smooth(-0.18, 0.15, T);
			const double W = Smooth(-0.38, -0.16, T) * (1 - Smooth(0.15, 0.40, T));
			Th.Wrist[R] = FMath::Lerp(Th.Wrist[R], FVector(-6, -26 + 80 * Swing, -51 + 42 * Swing * Swing), W);
			Th.Elbow[R] = FMath::Lerp(Th.Elbow[R], FVector(-0.4, -1, -0.3), W);
			Th.Fingers[R] = FVector(0, 1, 0.5) * W;
			Th.Pelvis.Z -= 6 * W;
			Th.ChestUp.Y += 0.15 * W;
		}
		// The trunk follows the arm over the braced leg. Rotate in the
		// target frame so mirroring carries the finish to the other side.
		const double Spill = Smooth(-0.04, 0.12, In.ThrowT) * (1 - Smooth(0.12, 0.39, In.ThrowT));
		const FQuat Follow(FVector(0, 1, 0), Spill * (1 - Quick) * 0.24);
		Th.ChestUp = Follow.RotateVector(Th.ChestUp);
		Th.ChestFwd = Follow.RotateVector(Th.ChestFwd);
		Th.Pelvis.Z -= In.ThrowSink * (1.0 - Quick);
		if (In.bSteps && In.ThrowT >= 0.05f)
		{
			// The recovery step lands in the ready stance. Blending back
			// to the final throw key would slide the foot a second time.
			Th.Ankle[L] = S.Ankle[L];
			Th.Ankle[R] = S.Ankle[R];
			Th.Pelvis.Y = FMath::Lerp(Th.Pelvis.Y, S.Pelvis.Y, Smooth(0.12, 0.31, In.ThrowT));
		}
		S = Mix(S, Th, Throw);
	}
	// On the run the hips are the clip's, and the trunk is built on them.
	const double Lower = FMath::Clamp((double)In.Lower, 0.0, 1.0);
	S.Pelvis = FMath::Lerp(In.ClipPelvis, S.Pelvis, Lower);
	S.PelvisFwd = FMath::Lerp(In.ClipFwd, S.PelvisFwd, Lower);
	S.PelvisUp = FMath::Lerp(In.ClipUp, S.PelvisUp, Lower);
	// His eyes on the ball; through the throw, on where it is going.
	S.HeadFwd = FMath::Lerp(Watch(S, In.Look, 80.0), S.HeadFwd, Throw);
	Stand(S, Skel, Ground);
	return S;
}

namespace
{
	FKey Key(float T, TFunctionRef<void(FBbStick&)> Fill)
	{
		FKey K;
		K.T = T;
		Fill(K.S);
		return K;
	}

	/** Lying on his front where the dive left him, the glove arm out ahead. */
	void DiveDown(FBbStick& S)
	{
		const int32 L = 0, R = 1;
		S.Pelvis = { 0, -12, 15 };
		S.PelvisUp = { 0, 1, 0.05 };
		S.PelvisFwd = { 0, 0.05, -1 };
		S.ChestUp = { 0, 1, 0.22 };
		S.ChestFwd = { 0, 0.22, -1 };
		S.HeadFwd = { 0, 1, -0.25 };
		S.HeadUp = { 0, 0.5, 1 };
		S.Ankle[L] = { 13, -96, 0 };
		S.Ankle[R] = { -13, -96, 0 };
		S.Knee[L] = { 0.1, 0, -1 };
		S.Knee[R] = { -0.1, 0, -1 };
		S.Toe[L] = { 0.4, -1, -0.1 };
		S.Toe[R] = { -0.4, -1, -0.1 };
		S.Wrist[L] = { 4, 4, 52 };
		S.Elbow[L] = { 1, -0.3, 0 };
		S.Fingers[L] = { 0, 1, 0.1 };
		S.Wrist[R] = { -24, 16, 14 };
		S.Elbow[R] = { -1, -0.6, 0 };
	}

	/** The fall, by seconds since he left his feet. */
	const TArray<FKey>& DiveKeys()
	{
		static TArray<FKey> Keys;
		if (Keys.Num() > 0)
		{
			return Keys;
		}
		const int32 L = 0, R = 1;
		// The drive: off the back foot, the trunk going over, the glove leading.
		Keys.Add(Key(0.f, [&](FBbStick& S)
		{
			S.Pelvis = { 0, -14, 74 };
			S.PelvisUp = { 0, 0.5, 1 };
			S.PelvisFwd = { 0, 1, -0.5 };
			S.ChestUp = { 0, 0.9, 1 };
			S.ChestFwd = { 0, 1, -0.9 };
			S.HeadFwd = { 0, 1, -0.3 };
			S.Ankle[L] = { 12, -30, 0 };
			S.Ankle[R] = { -12, -58, 4 };
			S.Knee[L] = { 0.2, 1, 0 };
			S.Knee[R] = { -0.2, 1, -0.3 };
			S.Toe[R] = { 0, 0.6, -0.8 };
			S.Wrist[L] = { 6, 14, 40 };
			S.Elbow[L] = { 1, -0.3, 0 };
			S.Fingers[L] = { 0, 1, 0.1 };
			S.Wrist[R] = { -12, 20, -18 };
			S.Elbow[R] = { -1, -0.6, 0 };
		}));
		// Laid out in the air.
		Keys.Add(Key(0.16f, [&](FBbStick& S)
		{
			DiveDown(S);
			S.Pelvis = { 0, -12, 50 };
			S.PelvisUp = { 0, 1, 0.12 };
			S.PelvisFwd = { 0, 0.12, -1 };
			S.ChestUp = { 0, 1, 0.2 };
			S.ChestFwd = { 0, 0.2, -1 };
			S.Ankle[L] = { 12, -95, 36 };
			S.Ankle[R] = { -12, -95, 42 };
			S.Wrist[R] = { -22, 10, 22 };
		}));
		Keys.Add(Key(BbMotion::DiveFallS, DiveDown));
		return Keys;
	}

	/** Getting up, by seconds since he began to. */
	const TArray<FKey>& RiseKeys()
	{
		static TArray<FKey> Keys;
		if (Keys.Num() > 0)
		{
			return Keys;
		}
		const int32 L = 0, R = 1;
		Keys.Add(Key(0.f, DiveDown));
		// Onto his hands and knees, the glove coming in under him.
		Keys.Add(Key(0.3f, [&](FBbStick& S)
		{
			S.Pelvis = { 0, -30, 48 };
			S.PelvisUp = { 0, 1, 0.25 };
			S.PelvisFwd = { 0, 0.25, -1 };
			S.ChestUp = { 0, 1, 0.45 };
			S.ChestFwd = { 0, 0.45, -1 };
			S.HeadFwd = { 0, 1, -0.3 };
			S.HeadUp = { 0, 0.4, 1 };
			S.Ankle[L] = { 13, -78, 0 };
			S.Ankle[R] = { -13, -78, 0 };
			S.Knee[L] = { 0.1, 1, -0.7 };
			S.Knee[R] = { -0.1, 1, -0.7 };
			S.Toe[L] = { 0.3, -1, -0.2 };
			S.Toe[R] = { -0.3, -1, -0.2 };
			S.Wrist[L] = { 8, 30, 10 };
			S.Elbow[L] = { 1, -0.4, 0 };
			S.Wrist[R] = { -20, 42, 6 };
			S.Elbow[R] = { -1, -0.4, 0 };
		}));
		// One foot under him, the other knee still down, the hands coming together.
		Keys.Add(Key(0.6f, [&](FBbStick& S)
		{
			S.Pelvis = { 0, -12, 60 };
			S.PelvisUp = { 0, 0.3, 1 };
			S.PelvisFwd = { 0, 1, -0.3 };
			S.ChestUp = { 0, 0.35, 1 };
			S.ChestFwd = { 0, 1, -0.35 };
			S.Ankle[R] = { -15, 22, 0 };
			S.Knee[R] = { -0.2, 1, 0.4 };
			S.Ankle[L] = { 14, -62, 2 };
			S.Knee[L] = { 0.1, 1, -0.6 };
			S.Toe[L] = { 0.3, -1, -0.2 };
			S.Wrist[L] = { -4, 28, -18 };
			S.Elbow[L] = { 1, -0.2, -0.6 };
			S.Wrist[R] = { 4, 26, -20 };
			S.Elbow[R] = { -1, -0.2, -0.6 };
		}));
		// Up, the ball in both hands.
		Keys.Add(Key(BbMotion::DiveRiseS, [&](FBbStick& S)
		{
			S.ChestFwd = { 0, 1, -0.08 };
			S.Wrist[R] = { 15, 25, -26 };
			S.Wrist[L] = { -15, 25, -26 };
			S.Elbow[R] = { -1, -0.2, -0.6 };
			S.Elbow[L] = { 1, -0.2, -0.6 };
		}));
		return Keys;
	}

	/** The slide, by seconds from his arrival at the bag. */
	const TArray<FKey>& SlideKeys()
	{
		static TArray<FKey> Keys;
		if (Keys.Num() > 0)
		{
			return Keys;
		}
		const int32 L = 0, R = 1;
		// Still running: a last stride, the right leg forward.
		Keys.Add(Key(BbMotion::SlideStartS, [&](FBbStick& S)
		{
			S.Pelvis = { 0, 0, 92 };
			S.Ankle[R] = { -10, 36, 4 };
			S.Ankle[L] = { 10, -32, 18 };
			S.Knee[L] = { 0, 1, -0.2 };
			S.Wrist[L] = { 8, 22, -30 };
			S.Wrist[R] = { -8, -14, -36 };
		}));
		// Going down: he sits back, the left leg folding under, the right reaching.
		Keys.Add(Key(-0.3f, [&](FBbStick& S)
		{
			S.Pelvis = { 0, -22, 60 };
			S.PelvisUp = { 0, -0.35, 1 };
			S.PelvisFwd = { 0, 1, 0.35 };
			S.ChestUp = { 0, -0.2, 1 };
			S.ChestFwd = { 0, 1, 0.2 };
			S.Ankle[R] = { -10, 52, 10 };
			S.Knee[R] = { -0.1, 1, 0.6 };
			S.Toe[R] = { 0, 1, 0.4 };
			S.Ankle[L] = { 12, 4, 4 };
			S.Knee[L] = { 0.7, 1, 0.1 };
			S.Toe[L] = { -0.5, 1, 0 };
			S.Wrist[L] = { 34, 6, -8 };
			S.Elbow[L] = { 1, -0.4, -0.5 };
			S.Wrist[R] = { -34, 6, -8 };
			S.Elbow[R] = { -1, -0.4, -0.5 };
		}));
		// Down and sliding: on his left hip, leaning back, hands up off the dirt.
		auto Down = [&](FBbStick& S)
		{
			S.Pelvis = { 4, -58, 21 };
			S.PelvisUp = { 0.1, -0.8, 1 };
			S.PelvisFwd = { 0, 1, 0.8 };
			S.ChestUp = { 0.05, -0.5, 1 };
			S.ChestFwd = { 0, 1, 0.5 };
			S.HeadFwd = { 0, 1, -0.15 };
			S.Ankle[R] = { -8, 24, 6 };
			S.Knee[R] = { -0.1, 0.2, 1 };
			S.Toe[R] = { 0, 0.5, 1 };
			S.Ankle[L] = { -4, -28, 0 };
			S.Knee[L] = { 1, 0.6, 0.1 };
			S.Toe[L] = { -1, 0.3, 0 };
			S.Wrist[L] = { 44, 12, -2 };
			S.Elbow[L] = { 0.6, -0.5, -1 };
			S.Wrist[R] = { -44, 12, -2 };
			S.Elbow[R] = { -0.6, -0.5, -1 };
		};
		Keys.Add(Key(-0.16f, Down));
		// The foot on the bag.
		auto There = [&](FBbStick& S)
		{
			Down(S);
			S.Pelvis = { 4, -64, 20 };
			S.Ankle[R] = { -6, 14, 5 };
			S.Knee[R] = { -0.1, 0.1, 1 };
		};
		Keys.Add(Key(0.f, There));
		// He sits up.
		Keys.Add(Key(0.35f, [&](FBbStick& S)
		{
			There(S);
			S.PelvisUp = { 0.05, -0.45, 1 };
			S.PelvisFwd = { 0, 1, 0.45 };
			S.ChestUp = { 0, 0.05, 1 };
			S.ChestFwd = { 0, 1, -0.05 };
			S.Wrist[L] = { 26, 12, -30 };
			S.Wrist[R] = { -26, 12, -30 };
		}));
		// Up over the bag foot, pushing off the other.
		Keys.Add(Key(0.8f, [&](FBbStick& S)
		{
			S.Pelvis = { 0, -26, 62 };
			S.PelvisUp = { 0, 0.3, 1 };
			S.PelvisFwd = { 0, 1, -0.3 };
			S.ChestUp = { 0, 0.4, 1 };
			S.ChestFwd = { 0, 1, -0.4 };
			S.Ankle[R] = { -8, 8, 0 };
			S.Knee[R] = { -0.2, 1, 0.3 };
			S.Ankle[L] = { 13, -50, 2 };
			S.Knee[L] = { 0.4, 1, -0.3 };
			S.Toe[L] = { 0.3, 1, -0.5 };
			S.Wrist[L] = { 14, 24, -30 };
			S.Wrist[R] = { -14, 24, -30 };
		}));
		// Standing on the bag.
		Keys.Add(Key(BbMotion::SlideEndS, [&](FBbStick& S) {}));
		return Keys;
	}
}

namespace
{
	/** Down on his front after a dive back, his right hand on the bag at the origin, the left
	 *  beside it, his body laid out behind. */
	void DiveBackDown(FBbStick& S)
	{
		const int32 L = 0, R = 1;
		S.Pelvis = { 0, -100, 15 };
		S.PelvisUp = { 0, 1, 0.05 };
		S.PelvisFwd = { 0, 0.05, -1 };
		S.ChestUp = { 0, 1, 0.15 };
		S.ChestFwd = { 0, 0.15, -1 };
		S.HeadFwd = { 0, 1, 0.1 };
		S.HeadUp = { 0, 0.2, 1 };
		S.Ankle[L] = { 13, -184, 0 };
		S.Ankle[R] = { -13, -184, 0 };
		S.Knee[L] = { 0.1, 0, -1 };
		S.Knee[R] = { -0.1, 0, -1 };
		S.Toe[L] = { 0.4, -1, -0.1 };
		S.Toe[R] = { -0.4, -1, -0.1 };
		S.Wrist[L] = { 14, 6, 46 };
		S.Elbow[L] = { 1, -0.4, 0 };
		S.Fingers[L] = { 0.2, 1, 0 };
		S.Wrist[R] = { -4, 6, 54 };
		S.Elbow[R] = { -1, -0.4, 0 };
		S.Fingers[R] = { 0, 1, 0 };
	}

	/** The dive back in the air, by how far through the glide he is (0 leaving his feet, 1 the
	 *  hand on the bag). */
	const TArray<FKey>& DiveBackKeys()
	{
		static TArray<FKey> Keys;
		if (Keys.Num() > 0)
		{
			return Keys;
		}
		const int32 L = 0, R = 1;
		// Off the left foot, low, the trunk going over, both hands reaching for the bag. (The
		// origin is still his path point here, 0.4 m behind where the hand will be.)
		Keys.Add(Key(0.f, [&](FBbStick& S)
		{
			S.Pelvis = { 0, -20, 66 };
			S.PelvisUp = { 0, 0.6, 1 };
			S.PelvisFwd = { 0, 1, -0.6 };
			S.ChestUp = { 0, 1, 0.7 };
			S.ChestFwd = { 0, 0.7, -1 };
			S.HeadFwd = { 0, 1, -0.2 };
			S.Ankle[L] = { 12, -38, 0 };
			S.Ankle[R] = { -12, -80, 14 };
			S.Knee[L] = { 0.2, 1, 0 };
			S.Knee[R] = { -0.2, 1, -0.3 };
			S.Toe[R] = { 0, 0.6, -0.8 };
			S.Wrist[L] = { 10, 12, 42 };
			S.Elbow[L] = { 1, -0.3, 0 };
			S.Wrist[R] = { -6, 12, 46 };
			S.Elbow[R] = { -1, -0.3, 0 };
		}));
		// Laid out, coming down chest first.
		Keys.Add(Key(0.55f, [&](FBbStick& S)
		{
			DiveBackDown(S);
			S.Pelvis = { 0, -104, 34 };
			S.PelvisUp = { 0, 1, 0.12 };
			S.PelvisFwd = { 0, 0.12, -1 };
			S.Ankle[L] = { 12, -186, 26 };
			S.Ankle[R] = { -12, -186, 30 };
		}));
		Keys.Add(Key(1.f, DiveBackDown));
		return Keys;
	}

	/** Up from a dive back, by seconds since he began to: onto his hands and knees with the
	 *  hands on the bag, a foot under him, standing on the bag. */
	const TArray<FKey>& DiveBackRiseKeys()
	{
		static TArray<FKey> Keys;
		if (Keys.Num() > 0)
		{
			return Keys;
		}
		const int32 L = 0, R = 1;
		Keys.Add(Key(0.f, DiveBackDown));
		Keys.Add(Key(0.3f, [&](FBbStick& S)
		{
			S.Pelvis = { 0, -66, 46 };
			S.PelvisUp = { 0, 1, 0.25 };
			S.PelvisFwd = { 0, 0.25, -1 };
			S.ChestUp = { 0, 1, 0.4 };
			S.ChestFwd = { 0, 0.4, -1 };
			S.HeadFwd = { 0, 1, -0.2 };
			S.HeadUp = { 0, 0.4, 1 };
			S.Ankle[L] = { 13, -118, 0 };
			S.Ankle[R] = { -13, -118, 0 };
			S.Knee[L] = { 0.1, 1, -0.7 };
			S.Knee[R] = { -0.1, 1, -0.7 };
			S.Toe[L] = { 0.3, -1, -0.2 };
			S.Toe[R] = { -0.3, -1, -0.2 };
			S.Wrist[L] = { 6, 34, 8 };
			S.Elbow[L] = { 1, -0.4, 0 };
			S.Wrist[R] = { -6, 34, 8 };
			S.Elbow[R] = { -1, -0.4, 0 };
		}));
		// The right foot up to the bag, the left knee still down.
		Keys.Add(Key(0.5f, [&](FBbStick& S)
		{
			S.Pelvis = { 0, -26, 58 };
			S.PelvisUp = { 0, 0.3, 1 };
			S.PelvisFwd = { 0, 1, -0.3 };
			S.ChestUp = { 0, 0.4, 1 };
			S.ChestFwd = { 0, 1, -0.4 };
			S.Ankle[R] = { -15, -4, 0 };
			S.Knee[R] = { -0.2, 1, 0.4 };
			S.Ankle[L] = { 14, -76, 2 };
			S.Knee[L] = { 0.1, 1, -0.6 };
			S.Toe[L] = { 0.3, -1, -0.2 };
			S.Wrist[L] = { 10, 20, -30 };
			S.Wrist[R] = { -10, 20, -30 };
		}));
		// Standing on the bag.
		Keys.Add(Key(BbMotion::DiveBackRiseS, [&](FBbStick& S) {}));
		return Keys;
	}
}

FBbStick BbMotion::DiveBack(float Since, float EndIn, float UpIn, bool bTouched, const FBbSkeleton& Skel, const FBbMotionGround& Ground, FBbReach& OutReach)
{
	const int32 R = 1;
	FBbStick S;
	double Hand = 0.0;
	if (EndIn > 0.f)
	{
		const float F = Since / FMath::Max(Since + EndIn, 0.05f);
		S = Through(DiveBackKeys(), F);
		Hand = Smooth(0.5, 1.0, F);
	}
	else if (UpIn > DiveBackRiseS)
	{
		S = Through(DiveBackKeys(), 1.f);
		Hand = 1.0;
	}
	else
	{
		const float T = DiveBackRiseS - UpIn;
		S = Through(DiveBackRiseKeys(), T);
		Hand = 1.0 - Smooth(0.3, 0.5, T);
	}
	// The hand on the bag where and when the sim has it (invariant 4); short of it, on the
	// dirt where the sim's glide left it.
	OutReach.At[R] = FVector(0.0, 0.0, bTouched ? 6.0 : 2.0);
	OutReach.Weight[R] = (float)Hand;
	Stand(S, Skel, Ground);
	return S;
}

FBbStick BbMotion::Dive(float Since, float UpIn, const FVector& GloveAt, float Glove, const FVector& Look, const FBbSkeleton& Skel, const FBbMotionGround& Ground, FBbReach& OutReach, FVector& OutPocket)
{
	const int32 L = 0;
	FBbStick S = UpIn < DiveRiseS ? Through(RiseKeys(), DiveRiseS - UpIn) : Through(DiveKeys(), Since);
	// The glove's fingers lead: toward the ball if there is one to take.
	FVector Point = FVector(GloveAt.X * 0.6, 60.0, FMath::Max(GloveAt.Z - 30.0, 0.0) * 0.6).GetSafeNormal();
	const double W = FMath::Clamp((double)Glove, 0.0, 1.0);
	if (W > 0.0)
	{
		S.Fingers[L] = FMath::Lerp(S.Fingers[L], Point, W);
		OutReach.At[L] = GloveAt - Point * BallInMittCm;
		OutReach.Weight[L] = (float)W;
		OutReach.PocketCm = BallInMittCm;
		// A ball farther off than his arm: he is that much farther on his way to it (the
		// sim has the ball in his glove first and his body travelling after).
		const double Lean = FMath::Clamp(GloveAt.Y - 100.0, 0.0, 60.0) * W;
		S.Pelvis.Y += Lean;
		S.Ankle[0].Y += Lean;
		S.Ankle[1].Y += Lean;
	}
	OutPocket = S.Fingers[L].GetSafeNormal(1e-6, FVector(0, 1, 0));
	// While he is down his eyes are on the ball; as he gets up, where he is going.
	const double Down = UpIn < DiveRiseS ? Smooth(0.3, 0.6, UpIn) : 1.0;
	S.HeadFwd = FMath::Lerp(S.HeadFwd, Watch(S, Look, 60.0), 0.6 * Down);
	Stand(S, Skel, Ground);
	return S;
}

FBbStick BbMotion::Brake(float T, FVector Bag, double Speed, const FBbSkeleton& Skel, const FBbMotionGround& Ground)
{
	FBbStick S;
	Bag.Z = 0;
	// Final running step lands ahead of the hips. Absorb the stop with
	// flexed knees, then step around the planted foot to regain balance.
	const double Effort = Smooth(3.0, 8.0, Speed);
	const double Reach = Smooth(-0.24, -0.025, T);
	const double Swing = Smooth(-0.125, 0.19, T);
	const double Settle = Smooth(0.12, 0.60, T);
	const double Load = Smooth(-0.28, -0.035, T) * (1 - Settle);
	const double Over = Smooth(-0.08, 0.21, T) * (1 - Settle);
	const double Trail = FMath::Min(0.17 * Speed * 100, 145.0);
	// Over a symmetric braking interval, integrate a linear ramp from
	// approach speed to zero. Subtract the timeline's instantaneous stop.
	const double BrakeS = 0.16;
	const double Remaining = FMath::Max(0.0, BrakeS - FMath::Abs(double(T)));
	const double Lag = 100 * Speed * Remaining * Remaining / (4 * BrakeS);
	S.Ankle[1] = FMath::Lerp(FVector(-11, -26, 12), Bag + FVector(-9, -8, 0), Reach);
	S.Ankle[1].Z += 12 * 4 * Reach * (1 - Reach);
	S.Ankle[0] = Bag + FMath::Lerp(FVector(11, -Trail, 0), FVector(19, 12 + 14 * Effort, 0), Swing);
	S.Ankle[0].Z += (13 + 10 * Effort) * 4 * Swing * (1 - Swing);
	S.Pelvis = FVector(-4 * Load + 6 * Over, -Lag + 12 * Over, 91 - (12 + 5 * Effort) * Load);
	S.PelvisFwd = FVector(-0.18 * Load + 0.35 * Over, 1, 0);
	S.ChestUp = FVector(-0.08 * Load, -0.18 * Load + 0.44 * Over, 1);
	S.ChestFwd = FVector(0.20 * Load - 0.34 * Over, 1, -S.ChestUp.Y);
	S.HeadFwd = FVector(0, 1, -0.35 * Load);
	S.Knee[0] = FVector(0.35, 1, 0.1);
	S.Knee[1] = FVector(-0.1, 1, 0.25);
	S.Wrist[0] = FVector(7 + 24 * Load, 28 * Load - 40 * Over, -46 + 20 * Load);
	S.Wrist[1] = FVector(-7 - 24 * Load, -20 * Load + 45 * Over, -46 + 22 * Load);
	Stand(S, Skel, Ground);
	return S;
}

FBbStick BbMotion::Slide(float T, const FBbSkeleton& Skel, const FBbMotionGround& Ground)
{
	FBbStick S = Through(SlideKeys(), T);
	// Once the heel touches the bag, use that leg as the fixed support
	// while the tucked foot comes out under him. Avoid spline overshoot.
	if (T >= 0.f)
	{
		const double StandUp = Smooth(0.42, 1.12, T);
		S.Ankle[1] = FMath::Lerp(FVector(-6, 14, 5), FVector(-6, 14, 0), StandUp);
		S.Ankle[0].Z += 9 * FMath::Sin(PI * Smooth(0.45, 0.85, T));
	}
	Stand(S, Skel, Ground);
	return S;
}

double BbMotion::JumpForCm(double BallZ)
{
	return FMath::Clamp(BallZ - 212.0, 0.0, 55.0);
}

float BbMotion::ThrowReach(float T)
{
	return (float)(Smooth(-0.055, -0.003, T) * (1.0 - Smooth(0.0, 0.023, T)));
}

namespace
{
	/** A direction given in the figure's frame, as the chest (which may be bent over) has it:
	 *  wrists and elbows are told to the solver that way. */
	FVector InChest(const FBbStick& S, const FVector& V)
	{
		const FVector Fwd = S.ChestFwd.GetSafeNormal(1e-6, FVector(0, 1, 0));
		const FVector Up = (S.ChestUp - Fwd * FVector::DotProduct(S.ChestUp, Fwd)).GetSafeNormal(1e-6, FVector(0, 0, 1));
		const FVector Left = FVector::CrossProduct(Fwd, Up);
		return FVector(FVector::DotProduct(V, Left), FVector::DotProduct(V, Fwd), FVector::DotProduct(V, Up));
	}

	/** A hand put at a point of the figure's frame (given for the left; the right is its
	 *  mirror): the wrist from its shoulder as the chest has it. */
	void HandAt(FBbStick& S, int32 Sd, const FVector& At, const FVector& Elbow)
	{
		const double Sign = Sd == 0 ? 1.0 : -1.0;
		const FVector Fwd = S.ChestFwd.GetSafeNormal(1e-6, FVector(0, 1, 0));
		const FVector Up = (S.ChestUp - Fwd * FVector::DotProduct(S.ChestUp, Fwd)).GetSafeNormal(1e-6, FVector(0, 0, 1));
		// (The shoulder is about 46 cm up the trunk from the pelvis and 18 out.)
		const FVector Shoulder = S.Pelvis + Up * 46.0 + FVector(Sign * 18.0, 0, 0);
		S.Wrist[Sd] = InChest(S, FVector(Sign * At.X, At.Y, At.Z) - Shoulder);
		S.Elbow[Sd] = FVector(Sign * Elbow.X, Elbow.Y, Elbow.Z);
	}
}

FBbStick BbMotion::Crew(const FCrewIn& In, const FBbSkeleton& Skel, const FBbMotionGround& Ground)
{
	const int32 L = 0, R = 1;
	// Standing easy: his hands at his sides, or on his hips.
	FBbStick Easy;
	Easy.Ankle[L] = { 15, 0, 0 };
	Easy.Ankle[R] = { -15, 0, 0 };
	Easy.Toe[L] = { 0.2, 1, 0 };
	Easy.Toe[R] = { -0.2, 1, 0 };
	if (In.Hips > 0.f)
	{
		FBbStick H = Easy;
		H.Wrist[L] = { 4, 3, -40 };
		H.Wrist[R] = { -4, 3, -40 };
		H.Elbow[L] = { 1, -0.7, 0 };
		H.Elbow[R] = { -1, -0.7, 0 };
		Easy = Mix(Easy, H, In.Hips);
	}
	// Down for the pitch: feet wide, knees bent, bent over with his hands on his knees. The
	// plate umpire squats lower and stays more upright, to see over the catcher.
	FBbStick Down;
	const double Wide = In.bPlate ? 30.0 : 27.0;
	Down.Pelvis = In.bPlate ? FVector(0, -16, 66) : FVector(0, -18, 80);
	Down.ChestFwd = In.bPlate ? FVector(0, 1, -0.45) : FVector(0, 1, -0.75);
	Down.ChestUp = In.bPlate ? FVector(0, 0.45, 1) : FVector(0, 0.75, 1);
	Down.Ankle[L] = { Wide, 0, 0 };
	Down.Ankle[R] = { -Wide, 0, 0 };
	Down.Knee[L] = { 0.35, 1, 0 };
	Down.Knee[R] = { -0.35, 1, 0 };
	Down.Toe[L] = { 0.3, 1, 0 };
	Down.Toe[R] = { -0.3, 1, 0 };
	for (int32 Sd = 0; Sd < 2; ++Sd)
	{
		HandAt(Down, Sd, FVector(Wide + 2.0, In.bPlate ? 22.0 : 14.0, In.bPlate ? 52.0 : 58.0), FVector(1, -0.4, 0.2));
	}
	FBbStick S = Mix(Easy, Down, FMath::Clamp((double)In.Set, 0.0, 1.0));
	if (In.Signal != ESignal::None && In.SignalT >= 0.f && In.SignalT < SignalS)
	{
		const double T = In.SignalT;
		// Into the signal's first shape, on to its second, held, and let go.
		const double Go = Smooth(0.12, 0.34, T);
		FBbStick A = Easy, B;
		A.Wrist[L] = { 4, 4, -48 };
		A.Wrist[R] = { -4, 4, -48 };
		switch (In.Signal)
		{
		case ESignal::Strike:
			// He comes up, turns to his right and points that arm straight out to the side.
			A.Wrist[R] = { -16, 14, 10 };
			A.Elbow[R] = { -1, -0.4, -0.3 };
			B = A;
			B.ChestFwd = { -0.35, 1, 0 };
			B.Wrist[R] = { -50, 12, 2 };
			B.Elbow[R] = { -0.2, -0.3, -1 };
			break;
		case ESignal::Out:
			// The fist up beside his head, then punched forward.
			A.Wrist[R] = { -12, 10, 34 };
			A.Elbow[R] = { -1, -0.2, -0.4 };
			B = A;
			B.ChestFwd = { 0.15, 1, -0.18 };
			B.ChestUp = { 0, 0.18, 1 };
			B.Wrist[R] = { -6, 36, 10 };
			B.Elbow[R] = { -0.8, -0.3, -0.6 };
			B.Wrist[L] = { 8, 6, -40 };
			break;
		case ESignal::Safe:
			// Arms crossed in front of his chest, then swept out flat to both sides.
			A.Wrist[L] = { -20, 30, -6 };
			A.Wrist[R] = { 20, 30, -4 };
			A.Elbow[L] = { 0.6, -0.3, -1 };
			A.Elbow[R] = { -0.6, -0.3, -1 };
			A.Pelvis = { 0, -4, 90 };
			A.ChestFwd = { 0, 1, -0.25 };
			A.ChestUp = { 0, 0.25, 1 };
			A.Ankle[L] = { 24, 0, 0 };
			A.Ankle[R] = { -24, 0, 0 };
			B = A;
			B.Wrist[L] = { 51, 8, -3 };
			B.Wrist[R] = { -51, 8, -3 };
			B.Elbow[L] = { 0, -0.5, -1 };
			B.Elbow[R] = { 0, -0.5, -1 };
			break;
		case ESignal::Fair:
		{
			// The arm on the infield side comes up and points straight out toward fair
			// ground; the other hangs.
			const int32 Arm = In.Point.X > 0.0 ? L : R;
			const double Side = Arm == L ? 1.0 : -1.0;
			A.Wrist[Arm] = { Side * 16.0, 14.0, 10.0 };
			A.Elbow[Arm] = { Side * 1.0, -0.4, -0.3 };
			B = A;
			B.Wrist[Arm] = { In.Point.X * 52.0, In.Point.Y * 52.0 + 8.0, 2.0 };
			B.Elbow[Arm] = { Side * 0.2, -0.3, -1.0 };
			break;
		}
		default:
			// Foul: both arms up and out.
			A.Wrist[L] = { 20, 14, 20 };
			A.Wrist[R] = { -20, 14, 20 };
			A.Elbow[L] = { 1, -0.3, -0.5 };
			A.Elbow[R] = { -1, -0.3, -0.5 };
			B = A;
			B.Wrist[L] = { 24, 6, 46 };
			B.Wrist[R] = { -24, 6, 46 };
			B.Elbow[L] = { 1, -0.4, 0 };
			B.Elbow[R] = { -1, -0.4, 0 };
			break;
		}
		const double W = Smooth(0.0, 0.16, T) * (1.0 - Smooth(SignalS - 0.35, SignalS, T));
		S = Mix(S, Mix(A, B, Go), W);
	}
	S.HeadFwd = Watch(S, In.Look, 70.0);
	Stand(S, Skel, Ground);
	return S;
}

FBbStick BbMotion::Seated(int32 Variant, double SeatCm, const FVector& Look, const FBbSkeleton& Skel)
{
	const int32 L = 0, R = 1;
	FBbStick S;
	// Sitting on the front of the bench: thighs level, shins down, feet flat on the floor.
	S.Pelvis = { 0, -12, SeatCm + 9.0 };
	S.Ankle[L] = { 15, 34, Skel.AnkleCm() };
	S.Ankle[R] = { -15, 34, Skel.AnkleCm() };
	S.Knee[L] = { 0.15, 1, 0.8 };
	S.Knee[R] = { -0.15, 1, 0.8 };
	const double KneeY = 30.0, KneeZ = SeatCm + 12.0;
	switch (((Variant % 3) + 3) % 3)
	{
	case 0:
		// Leaning forward, forearms on his thighs.
		S.ChestFwd = { 0, 1, -0.7 };
		S.ChestUp = { 0, 0.7, 1 };
		for (int32 Sd = 0; Sd < 2; ++Sd)
		{
			HandAt(S, Sd, FVector(8, KneeY + 6, KneeZ + 4), FVector(1, -0.2, 0));
		}
		break;
	case 1:
		// Sitting up, a hand on each thigh.
		S.ChestFwd = { 0, 1, -0.12 };
		S.ChestUp = { 0, 0.12, 1 };
		for (int32 Sd = 0; Sd < 2; ++Sd)
		{
			HandAt(S, Sd, FVector(15, 12, KneeZ + 5), FVector(1, -1, 0));
		}
		break;
	default:
		// Leaning back against the wall, arms folded.
		S.Pelvis = { 0, -16, SeatCm + 9.0 };
		S.ChestFwd = { 0, 1, 0.22 };
		S.ChestUp = { 0, -0.22, 1 };
		S.Ankle[L] = { 17, 44, Skel.AnkleCm() };
		S.Ankle[R] = { -17, 44, Skel.AnkleCm() };
		HandAt(S, L, FVector(-9, 6, SeatCm + 36.0), FVector(1, 0.2, -1));
		HandAt(S, R, FVector(-9, 8, SeatCm + 33.0), FVector(1, 0.2, -1));
		break;
	}
	S.HeadFwd = Watch(S, Look, 60.0);
	return S;
}

void FBbPoseProxy::PreUpdate(UAnimInstance* InAnimInstance, float DeltaSeconds)
{
	FAnimSingleNodeInstanceProxy::PreUpdate(InAnimInstance, DeltaSeconds);
	UBbPoseAnim* Anim = CastChecked<UBbPoseAnim>(InAnimInstance);
	Anim->ClipPelvis = ClipPelvis;
	Anim->bClipPelvis = bClipPelvis;
	const FBbStride& Next = Anim->Stride;
	if (Next.Agent != Stride.Agent || Next.Gait != Stride.Gait || Next.Time < Stride.Time
		|| Next.Time - Stride.Time > 0.10f || !Next.World.GetScale3D().Equals(Stride.World.GetScale3D(), 0.001))
	{
		for (FContact& Contact : Contacts) Contact = FContact{};
	}
	Travel = Next.World.InverseTransformVector(Next.World.GetLocation() - Stride.World.GetLocation()).GetSafeNormal2D();
	FrameSeconds = Next.Time - Stride.Time;
	Stride = Next;
	Weight = Anim->PoseWeight;
	LowerWeight = Anim->LowerWeight;
	PelvisBone = Anim->PelvisBone;
	if (Upper.Num() != Anim->UpperBones.Num())
	{
		Upper = Anim->UpperBones;
	}
	if (Weight > 0.f)
	{
		Local = Anim->PoseLocal;
	}
}

bool FBbPoseProxy::Evaluate(FPoseContext& Output)
{
	const bool bDone = FAnimSingleNodeInstanceProxy::Evaluate(Output);
	const FBoneContainer& Container = Output.Pose.GetBoneContainer();
	// Where the clip alone has the hips: a motion made on the run builds the trunk on them.
	bClipPelvis = false;
	if (PelvisBone != INDEX_NONE)
	{
		FCompactPoseBoneIndex I = Container.MakeCompactPoseIndex(FMeshPoseBoneIndex(PelvisBone));
		if (I.GetInt() != INDEX_NONE)
		{
			FTransform T = Output.Pose[I];
			for (I = Container.GetParentBoneIndex(I); I.GetInt() != INDEX_NONE; I = Container.GetParentBoneIndex(I))
			{
				T = T * Output.Pose[I];
			}
			T.NormalizeRotation();
			ClipPelvis = T;
			bClipPelvis = true;
		}
	}
	if (Weight > 0.f && Local.Num() > 0)
	{
		for (const FCompactPoseBoneIndex I : Output.Pose.ForEachBoneIndex())
		{
			const int32 M = Container.MakeMeshPoseIndex(I).GetInt();
			if (Local.IsValidIndex(M))
			{
				// Blending the pelvis with the clip a second time raises
				// the rendered glove above the ball as the fielder stands up.
				const float Lower = M == PelvisBone ? FMath::Lerp(LowerWeight, 1.f, Stride.SolvedPelvis) : LowerWeight;
				const float W = Upper.IsValidIndex(M) && !Upper[M] ? Weight * Lower : Weight;
				FTransform& Bone = Output.Pose[I];
				if (W >= 1.f)
				{
					Bone = Local[M];
				}
				else if (W > 0.f)
				{
					Bone.NormalizeRotation();
					Bone.BlendWith(Local[M], W);
					Bone.NormalizeRotation();
				}
			}
		}
	}
	GroundStride(Output);
	return bDone;
}

void FBbPoseProxy::GroundStride(FPoseContext& Output)
{
	// Pin the forefoot during support. The ankle can still roll over the
	// toes, and the foot is free as soon as the clip begins to lift it.
	const double Clip = 1.0 - Weight * LowerWeight;
	if (!Stride.Gait || Clip <= 0.001)
	{
		for (FContact& Contact : Contacts) Contact = FContact{};
		return;
	}
	const FBoneContainer& Bones = Output.Pose.GetBoneContainer();
	for (int32 Side = 0; Side < 2; ++Side)
	{
		if (Stride.Foot[Side] == INDEX_NONE) continue;
		const auto Foot = Bones.MakeCompactPoseIndex(FMeshPoseBoneIndex(Stride.Foot[Side]));
		if (Foot.GetInt() == INDEX_NONE) continue;
		const auto Calf = Bones.GetParentBoneIndex(Foot);
		const auto Thigh = Bones.GetParentBoneIndex(Calf);
		auto Parent = Bones.GetParentBoneIndex(Thigh);
		FTransform Base = FTransform::Identity;
		for (; Parent.GetInt() != INDEX_NONE; Parent = Bones.GetParentBoneIndex(Parent))
		{
			Base = Base * Output.Pose[Parent];
		}
		const FTransform UpperLeg = Output.Pose[Thigh] * Base;
		const FTransform LowerLeg = Output.Pose[Calf] * UpperLeg;
		const FTransform Shoe = Output.Pose[Foot] * LowerLeg;
		const FVector Raw = Shoe.TransformPosition(Stride.Stud[Side]);
		const FVector World = Stride.World.TransformPosition(Raw);
		FContact& Contact = Contacts[Side];
		// A shuffle or a short walk can brush the ground mid-swing. The
		// supporting foot moves back relative to the hips. If the shoe is
		// overtaking them, give it clearance until it comes back to plant.
		const double Ahead = Stride.Gait != 2 && Contact.bPrevious && FrameSeconds > 1e-5
			? ((Raw - Contact.Previous) | Travel) / FrameSeconds : 0.0;
		Contact.Previous = Raw;
		Contact.bPrevious = true;
		const double Clearance = 4.0 * Smooth(20.0, 110.0, Ahead);
		// When the authored legs still dominate, correct penetration only.
		// A new support phase belongs to the walk once it takes over.
		const bool bPassing = Clearance > 0.0 || Clip < 0.5;
		const bool bNew = !Contact.bDown;
		// The walk clips barely lift the toe compared with a sprint.
		// Release their anchor early enough to plant the next step.
		const double Off = Stride.Gait == 2 ? 8.0 : 4.0;
		if (Raw.Z > Off || (Raw.Z < -12 && Stride.SolvedPelvis <= 0.f))
		{
			Contact.bDown = false;
			continue;
		}
		if (bPassing)
		{
			Contact.bDown = false;
			if (Raw.Z >= Clearance) continue;
		}
		else if (bNew)
		{
			if (Raw.Z > 1.8) continue;
			Contact.Ground = World;
			Contact.bDown = true;
		}
		FVector Goal = bPassing ? Raw : Stride.World.InverseTransformPosition(Contact.Ground);
		Goal.Z = Clearance;
		// Keep one anchor per stance. Blend it away at toe-off or when
		// an abrupt path change would pull the hip too far past the foot.
		const double Error = FVector::Dist2D(World, Contact.Ground);
		const double Pin = Smooth(0.5, 1.0, Clip) * (bPassing ? 1.0 :
			(1.0 - Smooth(1.4, Off, Raw.Z)) * (1.0 - Smooth(25.0, 50.0, Error)));
		const FVector Hip = UpperLeg.GetLocation(), Knee = LowerLeg.GetLocation(), Ankle = Shoe.GetLocation();
		const FVector Direction = (Ankle - Hip).GetSafeNormal();
		const FVector Pole = Knee - Hip - Direction * ((Knee - Hip) | Direction);
		// A runner pushes off the ball of the foot. As the hip travels
		// past the stud, raise the heel just enough to avoid reaching
		// the leg limit. Solve the hip-ankle-stud triangle for that roll.
		const double A = (Hip - Knee).Size(), B = (Knee - Ankle).Size();
		FVector Target = FMath::Lerp(Raw, Goal, Pin);
		// Blending bent and extended legs can put the toe below the
		// surface even if both source poses individually clear it.
		Target.Z = FMath::Max(Target.Z, Clearance * Smooth(0.0, 1.0, Clip));
		if (Stride.SolvedPelvis > 0.f)
		{
			Target.Z = FMath::Max(Target.Z, Raw.Z - Ankle.Z + 7.5);
		}
		const FVector Span = Target - Hip, Sole = Raw - Ankle;
		const double Length = A + B - 0.35;
		FQuat Roll = FQuat::Identity;
		if ((Span - Sole).SizeSquared() > Length * Length && Pin > 0.0)
		{
			const double Den = FMath::Max(1.0, Span.Size() * Sole.Size());
			const double Angle = FMath::Acos((Span | Sole) / Den);
			const double Limit = FMath::Acos((Span.SizeSquared() + Sole.SizeSquared() - Length * Length) / (2 * Den));
			const FVector Axis = (Sole ^ Span).GetSafeNormal();
			if (!Axis.IsNearlyZero())
			{
				Roll = FQuat(Axis, FMath::Clamp(Angle - Limit, 0.0, 0.75 * Pin));
			}
		}
		FVector Bend, End;
		TwoBone(Hip, Target - Roll.RotateVector(Sole), A, B, Pole, Bend, End);
		// Apply the component-space rotations back in each parent's frame.
		const FQuat U = FQuat::FindBetweenVectors(Knee - Hip, Bend - Hip) * UpperLeg.GetRotation();
		const FQuat L = FQuat::FindBetweenVectors(Ankle - Knee, End - Bend) * LowerLeg.GetRotation();
		Output.Pose[Thigh].SetRotation((Base.GetRotation().Inverse() * U).GetNormalized());
		Output.Pose[Calf].SetRotation((U.Inverse() * L).GetNormalized());
		Output.Pose[Foot].SetRotation((L.Inverse() * Roll * Shoe.GetRotation()).GetNormalized());
		// The front of the shoe stays as the clip has it while the heel rolls up behind it.
		const auto Ball = Stride.Ball[Side] != INDEX_NONE ? Bones.MakeCompactPoseIndex(FMeshPoseBoneIndex(Stride.Ball[Side])) : FCompactPoseBoneIndex(INDEX_NONE);
		if (Ball.GetInt() != INDEX_NONE)
		{
			const FQuat Was = Shoe.GetRotation() * Output.Pose[Ball].GetRotation();
			Output.Pose[Ball].SetRotation(((Roll * Shoe.GetRotation()).Inverse() * Was).GetNormalized());
		}
		if (Stride.bLog)
		{
			const FTransform Solved = Output.Pose[Foot] * (Output.Pose[Calf] * (Output.Pose[Thigh] * Base));
			const FVector Stud = Stride.World.TransformPosition(Solved.TransformPosition(Stride.Stud[Side]));
			if (bPassing)
			{
				UE_LOG(LogBbPose, Display, TEXT("BB_CLEARANCE agent=0x%03x side=%d gait=%d t=%.3f speed=%.2f raw=%.2f height=%.2f"),
					Stride.Agent, Side, Stride.Gait, Stride.Time, Ahead, Raw.Z, Solved.TransformPosition(Stride.Stud[Side]).Z);
				continue;
			}
			UE_LOG(LogBbPose, Display, TEXT("BB_STUD agent=0x%03x side=%d gait=%d t=%.3f start=%d height=%.2f pin=%.2f raw=%.2f drift=%.2f"),
				Stride.Agent, Side, Stride.Gait, Stride.Time, bNew, Raw.Z, Pin, FVector::Dist2D(World, Contact.Ground), FVector::Dist2D(Stud, Contact.Ground));
		}
	}
}

FAnimInstanceProxy* UBbPoseAnim::CreateAnimInstanceProxy()
{
	return new FBbPoseProxy(this);
}
