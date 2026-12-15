// Shared by the engine follower and the standalone delivery check. Component cm,
// X left, Y forward. R is a rotation from BASE bind space, not bone-local.
namespace BbBase
{
constexpr int Count = 34;
struct Joint { FVector P; FQuat R; };
struct Pose
{
	FVector Pelvis;
	FQuat Hip, Chest, Head;
	FVector Shoulder[2], Elbow[2], Wrist[2], Knee[2], Ankle[2];
	FQuat Foot[2];
	double Grip[2];
	// Added forearm rotation relative to a thumb-up grip, radians.
	double Roll[2]{}, WristFlex[2]{};
};

inline FQuat Align(FQuat Parent, FVector Rest, FVector Goal)
{
	return (FQuat::FindBetweenNormals(Parent.RotateVector(Rest.GetSafeNormal()), Goal.GetSafeNormal()) * Parent).GetNormalized();
}

/** Where the ball sits in a hand: the centre of a 73.4 mm ball in the closed grip, from the
 *  hand joint in bind space (the left hand's is the mirror). The game draws the held ball here
 *  and the preview (sample.h, gear.py) carries it here. */
inline FVector GripOffset(int Side)
{
	return FVector(Side ? -1.70668 : 1.70668, 2.61081, -11.52564);
}

/** BbPose.cpp's Smooth: 0 before A, 1 after B, eased between. */
inline double Ease(double A, double B, double X)
{
	const double U = FMath::Clamp((X - A) / (B - A), 0.0, 1.0);
	return U * U * (3.0 - 2.0 * U);
}

/** One number through keys, as BbPose.cpp's FTrack runs a curve through them (its X). */
inline double Keyed(const float* T, const double* P, int N, float Time)
{
	if (Time <= T[0]) return P[0];
	if (Time >= T[N-1]) return P[N-1];
	auto Slope = [&](int I)
	{
		if (I <= 0 || I >= N-1 || FMath::Abs(P[I]-P[I-1]) <= 1e-6 || FMath::Abs(P[I]-P[I+1]) <= 1e-6) return 0.0;
		return (P[I+1]-P[I-1]) / (double)(T[I+1]-T[I-1]);
	};
	int I = 0;
	while (I+2 < N && Time > T[I+1]) ++I;
	const double Dt = T[I+1]-T[I], U = (Time-T[I]) / Dt;
	const double U2 = U*U, U3 = U2*U;
	return P[I]*(2*U3-3*U2+1) + Slope(I)*((U3-2*U2+U)*Dt) + P[I+1]*(-2*U3+3*U2) + Slope(I+1)*((U3-U2)*Dt);
}

/** The hands through the delivery, T seconds from release, as the right-hander's driver has
 *  them (side 1 throws; mirror afterwards for a left-hander). The throwing hand's grip opens
 *  as the ball goes and relaxes after; the wrist flexes back at layback and snaps through
 *  release; the palm follows the elbow through layback and rolls over as the arm slows; the
 *  glove hand's fingers hold the glove until the hands break and its palm turns toward the
 *  shoulder as it tucks. Weight blends from the pose as it was (0) to these hands (1).
 *  The one source of these hands for the game's follower and for the preview the audit
 *  checks (art/pitcher/sample.h). */
inline void DeliveryHands(Pose& S, double T, double Weight)
{
	static const float FlexT[] = {-.18f, -.08f, -.05f, -.03f, -.015f, 0.f, .02f, .045f, .09f, .20f, .38f};
	static const double FlexDeg[] = {0, -9, -17, -36, -43, -30, 7, 33, 17, 6, 0};
	const double Flex = FMath::DegreesToRadians(Keyed(FlexT, FlexDeg, 11, (float)T));
	const double Roll = .68 - .54*Ease(-.39, -.15, T) + 1.02*Ease(-.012, .07, T) - .93*Ease(.19, .5, T);
	const double GloveRoll = -.55*Ease(-.42, -.26, T) + .64*Ease(-.19, -.06, T);
	const double Grip = 1 - Ease(0., .043, T) + .19*Ease(.06, .22, T);
	const double GloveGrip = .65*(1 - Ease(-.56, -.43, T));
	S.WristFlex[1] = FMath::Lerp(S.WristFlex[1], Flex, Weight);
	S.Roll[1] = FMath::Lerp(S.Roll[1], Roll, Weight);
	S.Roll[0] = FMath::Lerp(S.Roll[0], GloveRoll, Weight);
	S.Grip[1] = FMath::Lerp(S.Grip[1], Grip, Weight);
	S.Grip[0] = FMath::Lerp(S.Grip[0], GloveGrip, Weight);
}

/** The same pose in a mirror across the figure's own X (a left-hander made from a right-handed
 *  motion): points X-flipped, sides swapped, turns reflected. A turn about a limb's own axis
 *  (Roll, WristFlex) changes sign. MirrorX(FQuat) is the shim's or the follower's. */
inline Pose Mirror(const Pose& S)
{
	auto Flip = [](const FVector& V) { return FVector(-V.X, V.Y, V.Z); };
	Pose M = S;
	M.Pelvis = Flip(S.Pelvis);
	M.Hip = MirrorX(S.Hip);
	M.Chest = MirrorX(S.Chest);
	M.Head = MirrorX(S.Head);
	for (int Side = 0; Side < 2; ++Side)
	{
		const int Other = 1 - Side;
		M.Shoulder[Side] = Flip(S.Shoulder[Other]);
		M.Elbow[Side] = Flip(S.Elbow[Other]);
		M.Wrist[Side] = Flip(S.Wrist[Other]);
		M.Knee[Side] = Flip(S.Knee[Other]);
		M.Ankle[Side] = Flip(S.Ankle[Other]);
		M.Foot[Side] = MirrorX(S.Foot[Other]);
		M.Grip[Side] = S.Grip[Other];
		M.Roll[Side] = -S.Roll[Other];
		M.WristFlex[Side] = -S.WristFlex[Other];
	}
	return M;
}

inline void Retarget(const FVector* B, const Pose& S, Joint* J)
{
	J[0] = {FVector::ZeroVector, FQuat::Identity};
	J[1] = {S.Pelvis, S.Hip};
	auto Child = [&](int I, int Parent, FQuat Q)
	{
		J[I] = {J[Parent].P + J[Parent].R.RotateVector(B[I] - B[Parent]), Q};
	};
	for (int I = 2; I <= 6; ++I)
		Child(I, I-1, FQuat::Slerp(S.Hip, S.Chest, (I-1)/5.0));
	// The driver may have a shorter torso. Spread that difference over
	// the spine instead of stretching only the shirt at the shoulder seam.
	const FVector RestOffset = (B[11]+B[23])*0.5 - B[6];
	const FVector ChestShift = (S.Shoulder[0]+S.Shoulder[1])*0.5 - J[6].P - S.Chest.RotateVector(RestOffset);
	for (int I = 2; I <= 6; ++I)
		J[I].P += ChestShift * ((I-1)/5.0);
	for (int I = 7; I <= 9; ++I)
		Child(I, I-1, FQuat::Slerp(S.Chest, S.Head, (I-6)/3.0));
	for (int Side = 0; Side < 2; ++Side)
	{
		const int A = 10 + 12*Side;
		// Distribute shoulder elevation through the clavicle. Preserve the
		// driver's elbow, wrist and ankle anchors for attachments and contact.
		Child(A, 6, S.Chest);
		const FVector E = S.Elbow[Side], W = S.Wrist[Side], K = S.Knee[Side];
		const FVector Upper = (E-S.Shoulder[Side]).GetSafeNormal();
		const FVector Fore = (W-E).GetSafeNormal();
		const FQuat Swing = Align(S.Chest, B[A+2]-B[A+1], Upper);
		const FQuat Reach = Align(Swing, B[A+3]-B[A+2], Fore);
		// Pure shortest-arc alignment leaves the palm facing backward at
		// layback. Carry the elbow plane around with the shoulder and share
		// its axial turn over the sleeve, forearm and hand. Ease out when
		// the plane becomes indeterminate on a straight arm.
		const FVector BindAxis = ((B[A+2]-B[A+1]) ^ (B[A+3]-B[A+2])).GetSafeNormal();
		const FVector From = Reach.RotateVector(BindAxis);
		const FVector Axis = Upper ^ Fore;
		const double Weight = FMath::Clamp((Axis.Size()-0.06)/0.22, 0., 1.);
		const double Twist = Weight * FMath::Atan2((From ^ Axis) | Fore, From | Axis);
		const double Palm = Twist + S.Roll[Side];
		const FQuat U = FQuat(Upper, 0.23*Twist) * Swing;
		const FQuat L = FQuat(Fore, 0.63*Palm) * Reach;
		J[A].R = FQuat::Slerp(S.Chest, Swing, 0.22);
		J[A+1] = {S.Shoulder[Side], U};
		J[A+2] = {E, L};
		const FVector FlexAxis = (Fore ^ Axis).GetSafeNormal();
		const FQuat Hand = Align(FQuat(Fore, Palm)*Reach, B[A+9]-B[A+3], Fore);
		J[A+3] = {W, S.WristFlex[Side] == 0. ? Hand : FQuat(FlexAxis, S.WristFlex[Side])*Hand};
		Child(A+4, 1, S.Hip);
		const FQuat T = Align(S.Hip, B[A+5]-B[A+4], K-J[A+4].P);
		const FQuat C = Align(T, B[A+6]-B[A+5], S.Ankle[Side]-K);
		J[A+4].R = T;
		J[A+5] = {K, C};
		// Carry the sole through vertical with the shin. A world-up reference
		// becomes singular as the toe points down during the kick-through.
		const FVector Forward(0,1,0);
		const FVector Toe = S.Foot[Side].RotateVector(Forward);
		const double Tip = FMath::Clamp((-Toe.Z - 0.30) / 0.45, 0., 1.);
		const double Lift = FMath::Clamp((S.Ankle[Side].Z - K.Z + 37.) / 40., 0., 1.);
		const double Mix = Lift + (1.-Lift)*Tip*Tip*(3.-2.*Tip);
		const FQuat Sole = FQuat::Slerp(S.Foot[Side], Align(C, Forward, Toe), Mix*Mix*(3.-2.*Mix));
		J[A+6] = {S.Ankle[Side], Sole};
		// Intermediate rotations preserve the outside of flexed joints in LBS.
		J[A+7] = {E, FQuat::Slerp(U, L, 0.5)};
		J[A+8] = {K, FQuat::Slerp(T, C, 0.5)};
		// Flex around the knuckle row in the hand's own frame. A tight
		// fist embeds the fingertips in the ball. Fit the two phalange
		// groups and oppose the thumb around a 36.7 mm radius instead.
		const double Grip = S.Grip[Side];
		const double Sign = Side ? -1. : 1.;
		const FVector Along = (B[A+9]-B[A+3]).GetSafeNormal();
		const FVector Across = ((Along ^ (B[A+11]-B[A+3])) ^ Along).GetSafeNormal();
		// The thumb turns about a fixed axis in bind space. A mirror across X reverses an axis of
		// turn in Y and Z but keeps its X (it is an axial vector), so Y and Z take the side's sign
		// and X does not. The right thumb (Sign -1) is the one the grip check measured. (Sign on
		// X and Z turned the left thumb ~40 deg off: the right-hander's glove thumb and the
		// left-hander's throwing thumb.)
		const FVector ThumbAxis(0.36835, -Sign*0.04873, -Sign*0.42844);
		Child(A+9, A+3, J[A+3].R * FQuat(Across, Sign*0.241*Grip));
		Child(A+10, A+9, J[A+9].R * FQuat(Across, Sign*0.674*Grip));
		Child(A+11, A+3, J[A+3].R * FQuat(ThumbAxis.GetSafeNormal(), -ThumbAxis.Size()*Grip));
	}
}
}
