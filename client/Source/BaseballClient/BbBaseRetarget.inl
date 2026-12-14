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
