// Baseball motions written in code as poses (docs/player-visuals.md, step 3; owner's Q16).
//
// A pose is a stick figure: where the hips are and which way they face, which way the chest
// and head face, where each wrist and ankle is, and which way each elbow and knee points.
// FBbSkeleton turns one into the mannequin's bone transforms (two-bone IK for the limbs), and
// UBbPoseAnim lays that over whatever stock clip is playing, by a weight, so a figure can go
// from standing into a motion and back. The motions themselves (BbMotion) are tables of key
// poses over the sim's own clock: the hand is put on the sim's release point at the sim's
// release time, the mitt on the ball where the sim has it caught (invariant 4).
#pragma once

#include "CoreMinimal.h"
#include "Animation/AnimSingleNodeInstance.h"
#include "Animation/AnimSingleNodeInstanceProxy.h"
#include "BbPose.generated.h"

class USkeletalMesh;

/** A pose as a stick figure, in the mannequin's own frame: cm, +Y the way he faces, +X his
 *  left, +Z up, the origin on the ground under him. Every field is a vector so that poses
 *  can be blended field by field (FBbStick::V). */
struct FBbStick
{
	/** The pelvis joint, and which way the hips face and stand. */
	FVector Pelvis{ 0, 2, 96 }, PelvisFwd{ 0, 1, 0 }, PelvisUp{ 0, 0, 1 };
	FVector ChestFwd{ 0, 1, 0 }, ChestUp{ 0, 0, 1 };
	FVector HeadFwd{ 0, 1, 0 }, HeadUp{ 0, 0, 1 };
	/** Each wrist, from its own shoulder, in the chest's frame (so an arm goes round with the
	 *  trunk); which way the elbow points, in the same frame; which way the fingers point, in
	 *  the figure's frame (zero: on along the forearm). 0 left, 1 right. */
	FVector Wrist[2]{ { 6, 6, -50 }, { -6, 6, -50 } };
	FVector Elbow[2]{ { 1, -0.5, -0.3 }, { -1, -0.5, -0.3 } };
	FVector Fingers[2]{ FVector::ZeroVector, FVector::ZeroVector };
	/** Each ankle: across, along, and how far the foot is off the ground (BbMotion puts the
	 *  ground under it); which way the knee points; which way the toe points. */
	FVector Ankle[2]{ { 14, 0, 0 }, { -14, 0, 0 } };
	FVector Knee[2]{ { 0, 1, 0 }, { 0, 1, 0 } };
	FVector Toe[2]{ { 0, 1, 0 }, { 0, 1, 0 } };

	static constexpr int32 Num = 19;
	FVector* V() { return &Pelvis; }
	const FVector* V() const { return &Pelvis; }
};
static_assert(sizeof(FBbStick) == FBbStick::Num * sizeof(FVector), "FBbStick is vectors only");

/** A wrist that must be at a point whatever the pose says (the release point, the ball in the
 *  mitt): the point in the figure's frame and how much of it applies. The body is moved as
 *  far as it takes for the arm to reach. */
struct FBbReach
{
	FVector At[2]{ FVector::ZeroVector, FVector::ZeroVector };
	float Weight[2]{ 0.f, 0.f };
	/** The point is where something held in the hand is to be, this far past the wrist, cm. */
	float Past[2]{ 0.f, 0.f };
	/** How much of what the arms fall short by is made up by the trunk leaning that way, the
	 *  shoulders going after the hands; the rest by moving the whole body. 0: the whole body
	 *  moves (a pitcher, a catcher, a fielder). The batter leans: his feet are planted, and a
	 *  hitter's arms go out after the ball from the shoulders, not by stepping after it. */
	float Lean = 0.f;
	/** The free hand follows the mitt without pulling the body away from the catch. */
	bool bTransfer = false;
	/** Tip the torso over a low pickup when arm reach alone falls short. */
	bool bScoop = false;
	/** Orient the open pocket toward the incoming ball around the wrist axis. */
	FVector Palm = FVector::ZeroVector;
	/** How much of that the glove hand has taken up: 0 the hand as the forearm carries it. */
	float PalmWeight = 1.f;
	/** The glove's reach is for a ball this far along its fingers from the wrist, cm (0: the
	 *  reach is for the wrist itself). When the wrist cannot bend as far as the pose asks,
	 *  the fingers come round toward the forearm and the wrist moves to keep the pocket on
	 *  the ball. */
	float PocketCm = 0.f;
	/** A ball on the ground: the hips go no lower than this for it, cm. */
	float HipFloor = 25.f;
	/** Keep the joints to a man's range and the arms out of the trunk, legs and head. */
	bool bBody = false;
	/** 0..1: the glove is holding its pocket open to the bare hand, which is coming in for
	 *  the ball. The pocket stays turned as Palm asks, as it does for a catch. */
	float Handoff = 0.f;
};

/** The mannequin's joints as the solver needs them, read once from its skeleton. */
struct FBbSkeleton
{
	bool Init(const USkeletalMesh* Mesh);
	bool Ok() const { return bOk; }
	/** The pose as bone transforms, each relative to its parent, for every bone of the mesh.
	 *  OutHold: where a ball held in each hand is, in the figure's frame; OutWrist: each wrist. */
	void Solve(const FBbStick& S, const FBbReach& Reach, TArray<FTransform>& OutLocal, FVector OutHold[2], FVector OutWrist[2]) const;
	/** The ankle joint's height when the foot is flat on the ground, cm. */
	double AnkleCm() const { return AnkleZ; }
	double UpperArmCm() const { return UpperArm; }
	double ArmCm() const { return UpperArm + ForeArm; }
	/** Which bones are the trunk, head and arms (the rest: the hips, the legs and the root),
	 *  by the mesh's bone index; and which bone is the pelvis. A motion made on the run lays
	 *  only the upper ones over the clip, so the legs keep running (UBbPoseAnim::LowerWeight). */
	TArray<bool> UpperBones() const;
	int32 PelvisBone() const { return PelvisIndex; }
	int32 FootBone(int32 Side) const { return FootIndices[Side]; }
	/** The joint at the ball of the foot: the front of the shoe bends there. */
	int32 BallBone(int32 Side) const { return BallIndices[Side]; }
	FVector Stud(int32 Side) const { return Studs[Side]; }
	/** Which way hips face and stand, given the pelvis bone's transform in the figure's frame. */
	void PelvisFacing(const FTransform& Bone, FVector& OutFwd, FVector& OutUp) const;

private:
	enum ERole : uint8 { Free, Pelvis, Spine, Neck, Head, UpperArm0, LowerArm0, Hand0, Thigh0, Calf0, Foot0, Ball0 };
	struct FBone
	{
		int32 Parent = INDEX_NONE;
		FTransform RefLocal, Ref;
		uint8 Role = Free;
		/** Left 0, right 1 for a limb; the share of the way up for the spine and neck. */
		int32 Side = 0;
		float Share = 0.f;
		/** Where the next joint lies from this one as the mannequin stands, unit. */
		FVector Along = FVector::ZeroVector;
	};
	TArray<FBone> Bones;
	double UpperArm = 27.0, ForeArm = 27.0, Thigh = 43.0, Calf = 42.0, AnkleZ = 8.0;
	int32 PelvisIndex = INDEX_NONE, SpineTopIndex = INDEX_NONE;
	int32 FootIndices[2] = { INDEX_NONE, INDEX_NONE }, BallIndices[2] = { INDEX_NONE, INDEX_NONE }, ThighIndices[2] = { INDEX_NONE, INDEX_NONE };
	FVector Studs[2], PalmAxis[2];
	bool bOk = false;

public:
	/** What the last Solve did, for the swing strip's log (BB_SWINGPOSE): how far the body was
	 *  moved for the arms to reach, cm, and how far each knee and elbow is bent, degrees
	 *  (0 straight). 0 left, 1 right. */
	struct FSolveNote
	{
		/** Solved joints in figure space for the delivery strip. */
		FVector Elbow[2], Hip[2], Knee[2], Ankle[2];
		FVector Shift = FVector::ZeroVector;
		double KneeDeg[2]{ 0, 0 }, ElbowDeg[2]{ 0, 0 };
		/** How far each foot falls short of where the pose wants it (the leg is too short), cm. */
		double LegShort[2]{ 0, 0 };
		/** How far the trunk was leaned for the arms to reach (FBbReach::Lean), degrees. */
		double LeanDeg = 0.0;
		/** Shoulder midpoint ahead of the pelvis along the throw direction, cm. */
		double ShoulderLead = 0.0;
		double GloveLean = 0.0;
		FVector Shoulder[2];
		FVector Palm = FVector::ZeroVector;
		/** For the body check: the wrists, where the fingers point and the palms face, the
		 *  pelvis joint, the base of the neck and of the skull, and the turns of the hips,
		 *  chest and head, all in the figure's frame. */
		FVector Wrist[2], Fingers[2], PalmOut[2], Toe[2];
		/** The cleats under the ball of each foot: where a planted shoe stays put while its
		 *  heel comes up. */
		FVector Stud[2];
		/** How far each heel was let up off the ground because the ankle would bend no
		 *  farther, degrees (0: the foot as the pose has it). */
		double HeelUp[2]{ 0, 0 };
		/** What the body's own limits changed: how far a wrist was moved to keep an arm out of
		 *  the trunk or a leg, cm; how far the hand was brought round toward the forearm and
		 *  the elbow swung for the palm, degrees. */
		double Pushed[2]{ 0, 0 }, WristEased[2]{ 0, 0 }, ElbowSwung[2]{ 0, 0 };
		FVector PelvisAt = FVector::ZeroVector, Neck = FVector::ZeroVector, Head = FVector::ZeroVector;
		FQuat PelvisTurn = FQuat::Identity, ChestTurn = FQuat::Identity, HeadTurn = FQuat::Identity;
	};
	mutable FSolveNote Note;
	double LegCm() const { return Thigh + Calf; }

	/** The parts of the body that take up room: none may pass through another. */
	enum EPart : int32 { Trunk, Skull, ThighL, ThighR, ShinL, ShinR, FootL, FootR, UpperL, UpperR, ForeL, ForeR, Glove, BareHand, NumParts };
	static const TCHAR* PartName(int32 Part);
	/** What the last Solve left wrong with the body (player-visuals §10, "The body check"):
	 *  how far two parts that are not joined overlap, and each joint against what a man's
	 *  joint can do. Angles in degrees. 0 left, 1 right. */
	struct FBodyNote
	{
		/** The deepest overlap, cm (0: none), and between which parts. */
		double Overlap = 0.0;
		int32 PartA = INDEX_NONE, PartB = INDEX_NONE;
		/** The hand against the forearm (0 straight on), and the palm against the way the
		 *  forearm can turn it (0 thumb up; past 90 it cannot go). */
		double Wrist[2]{ 0, 0 }, Forearm[2]{ 0, 0 };
		/** The upper arm behind the line of the shoulders, across the chest, and turned
		 *  about itself (+ outward, as an arm laid back to throw; - inward). */
		double ArmBack[2]{ 0, 0 }, ArmAcross[2]{ 0, 0 }, ArmTurn[2]{ 0, 0 };
		/** The thigh in front of the hips (- behind), and out to the side (- across). */
		double HipFlex[2]{ 0, 0 }, HipOut[2]{ 0, 0 };
		/** The foot against the shin (90 standing; less with the knee over the toe), and
		 *  the toe against the way the knee points. */
		double Ankle[2]{ 90, 90 }, ToeTurn[2]{ 0, 0 };
		/** The chest against the hips: turned, bent forward (- back), bent to the side. */
		double SpineTurn = 0.0, SpineBend = 0.0, SpineSide = 0.0;
		/** The head against the chest. */
		double NeckTurn = 0.0;
		/** How many joints are past their range, and the worst of them by how much. */
		int32 Past = 0;
		double PastDeg = 0.0;
		FString PastWhat;
	};
	FBodyNote BodyCheck() const;
};

/** What a motion needs to know about where the figure stands. */
struct FBbMotionGround
{
	/** Height of the drawn ground at a point of the figure's frame, against the ground at its
	 *  origin, cm in the figure's own scale. */
	TFunctionRef<double(double X, double Y)> Height;
};

namespace BbMotion
{
	/** The delivery from the stretch, by seconds from the sim's release (negative before):
	 *  each part of the body on keys of its own (FDeliveryTracks in BbPose.cpp says what he does).
	 *  Right-handed; a left-hander is the same shown in a mirror. Positions are from the
	 *  pitcher's place on the rubber. bBase: the arm, trunk, head, glove and windup-ankle tracks
	 *  made for the BASE 05 pitcher (-BbBasePitcher); false gives the delivery every pitcher had
	 *  before it. */
	FBbStick Delivery(float T, const FBbSkeleton& Skel, const FBbMotionGround& Ground, bool bWindup, double RubberY, bool bBase);
	/** Hand target relative to release, cm. Zero as the ball leaves. */
	FVector DeliverySweep(float T);
	/** Weight of this moving target, full at release. */
	float DeliveryReach(float T);
	/** Where the figure's own origin has got to at T, from the rubber (he finishes down the
	 *  mound, and stands there afterwards). */
	FVector2D DeliveryTravel(float T);
	/** The delivery's first and last moments, s from release. */
	constexpr float DeliveryStartS = -1.4f;
	constexpr float WindupStartS = -2.30f;
	constexpr float DeliveryEndS = 0.6f;

	/** The catcher's crouch. MittAt: where the ball is to be received, in the figure's frame.
	 *  The mitt's wrist target comes back in OutReach (the left arm; a left-handed catcher is
	 *  shown in a mirror). Positions are from the catcher's place as the sim has it; he sits
	 *  CrouchBack behind it, so that the mitt is out in front of him. */
	FBbStick Crouch(const FVector& MittAt, const FBbSkeleton& Skel, const FBbMotionGround& Ground, FBbReach& OutReach);
	/** Where the crouched figure's origin sits from the catcher's place. */
	const FVector2D CrouchBack(0.0, -66.0);
	/** How far past the wrist the ball sits in a hand, and in a mitt's pocket, cm. */
	constexpr double BallInHandCm = 9.0;
	constexpr double BallInMittCm = 14.0;

	/** Visual offsets in the right-handed batter frame. The bat and strike zone stay in the sim. */
	struct FBattingStyle
	{
		const TCHAR* Name = TEXT("Balanced");
		double WidthCm = 62, OpenCm = 0, RiseCm = 0, LiftCm = 22;
		double Bend = 0, CoilDeg = 0, WrapDeg = 0, RockCm = 1, Elbow = 0;
	};
	FBattingStyle BattingStyle(uint32 PlayerId, const FVector& Knob, const FVector& Tip);

	/** What the batter's pose is made from (player-visuals §9). Everything is in his own
	 *  frame as he is shown at the plate: facing the pitcher (+Y), the plate on his right
	 *  (-X), standing on the sim's spot for him. That is a right-handed batter; a left-handed
	 *  one is the same shown in a mirror. */
	struct FSwingIn
	{
		FBattingStyle Style;
		/** The bat he is holding: the sim's while the sim has one, cm. */
		FVector Knob = FVector::ZeroVector, Tip = FVector(0, 0, 1);
		/** What he is watching. */
		FVector Look = FVector(0, 1700, 170);
		/** How much of a swing is on, 0 standing to 1 swinging. */
		float Swing = 0.f;
		/** Seconds since he began to swing (below 0: he has not), and his own tempo: how long
		 *  his swing takes from there until the bat is turning fastest, which is where he
		 *  planned to meet the ball, s. The body runs on this
		 *  clock, legs and hips first, and never on how far the bat has come round. */
		float Clock = -1.f, Tempo = 0.16f;
		/** Gather / inward coil into the rear hip before launch, 0 stance to 1 coiled
		 *  (Fortenbaugh [4]: pelvis -21 deg, upper trunk -22 deg together, ~2 deg sep). */
		float Load = 0.f;
		/** Front-foot lift during the stride, 0 grounded to 1 peak lift. */
		float Lift = 0.f;
		/** The front foot's closed step toward the pitcher, 0 in the stance to 1 soft plant. */
		float Stride = 0.f;
		/** Coiling-phase forward weight shift from foot down to weight commitment (-170 ms),
		 *  0 at soft toe touch to 1 at 50% BW commitment (Fortenbaugh [4]). */
		float Plant = 0.f;
		/** Q42 early hip turn from weight commitment (-170 ms) on every pitch (swing or take);
		 *  held up smoothly on a take so nothing telegraphs before the decision. */
		float EarlyOpen = 0.f;
		/** High-wrap follow-through past the sim's bat end, 0 extension to 1 wrapped finish. */
		float Follow = 0.f;
		/** Signed stance rhythm, −1 to 1, eased in from rest at pitch start. */
		float Rock = 0.f;
		/** 0 in the stance, 1 at ease between pitches. */
		float Rest = 0.f;
	};
	/** The batter: Fortenbaugh (2011) / Welch (1995) MLB base swing (Q41/Q42): stance,
	 *  negative move & joint coil, controlled stride to closed soft plant, Q42 early hip
	 *  turn, small (~18 deg) hip-shoulder separation, firming lead-leg block, contact with
	 *  trunk side-bend/extension swap and bent elbows, post-contact extension, and high-wrap
	 *  finish. The hands follow the bat, never the other way (invariant 4): OutReach puts
	 *  the lower hand (his left) and the upper hand on the handle wherever the bat is. The
	 *  legs, hips and chest go ahead of the hands on the swing's own clock (FSwingIn::Clock). */
	FBbStick Swing(const FSwingIn& In, const FBbSkeleton& Skel, const FBbMotionGround& Ground, FBbReach& OutReach);
	/** Where his hands are round him, seen from above, degrees: 0 on the plate's side of him,
	 *  +90 toward the pitcher, -90 toward the catcher. */
	double HandsDeg(const FVector& Knob, const FVector& Tip);
	/** Where on the handle each hand is, from the knob, and how far the handle sits past a
	 *  wrist, cm. */
	constexpr double GripLowCm = 6.0;
	constexpr double GripHighCm = 15.0;
	constexpr double GripPastCm = 7.0;
	/** The bat at ease between pitches, on the back shoulder: knob and direction, his frame. */
	const FVector RestKnob(-14.0, -8.0, 100.0);
	const FVector RestAxis(0.35, -0.45, 0.82);

	/** What a fielder's pose is made from (player-visuals §10). Everything is in the frame of
	 *  the figure as it is drawn: +Y the way he faces. A right-handed thrower, the glove on
	 *  his left hand; a left-hander is the same shown in a mirror. */
	struct FFieldIn
	{
		/** The ready position as the pitch is thrown: 0 standing easy to 1 down and set. */
		float Ready = 0.f;
		/** The glove to the ball: where the ball is to be caught, and how much of the reach is
		 *  on (1 as the ball arrives). */
		FVector GloveAt = FVector(0, 40, 110);
		FVector Incoming = FVector::ZeroVector;
		float Glove = 0.f;
		/** A foot on a bag as he takes a throw (agent-models §5.8): where the bag is, and how
		 *  much of it is on. For a ball well out from the bag he stretches to it: the foot of
		 *  his throwing side stays on the bag, the other steps out toward the ball, and he gets
		 *  down and leans after his glove. */
		FVector BagAt = FVector::ZeroVector;
		float Bag = 0.f;
		/** Seconds after a final long reach at first, negative for no step through. */
		float StepT = -1.f;
		bool bFinalFirst = false;
		/** A force at first he can reach: the throwing-side shoe is on the bag's edge from well
		 *  before the catch (0 to 1 as it settles on it), the other foot steps out toward the
		 *  throw, a stride sized to where the glove has to go. */
		float Plant = 0.f;
		/** How far the free foot has stepped out to its landing, 0 to 1 (down just before the catch). */
		float Stride = 0.f;
		/** He has the ball: hands together in front of him. */
		float Carry = 0.f;
		/** The throw, toward +Y: seconds from the sim's release, and how much of it shows. */
		float ThrowT = 0.f, Throw = 0.f;
		/** How far he sinks to throw, cm: the sim's release point is at one height over its
		 *  level field, and a man on the mound stands above that. */
		float ThrowSink = 0.f;
		/** How much of the throw is the quick toss (a short feed to a base: a flip or a snap
		 *  from the chest, square to the target, no turn side on or wind-up): 0 the full
		 *  throw to 1 the toss. */
		float Quick = 0.f;
		bool bCharging = false;
		bool bFlip = false;
		/** The director supplies planted steps in field coordinates. */
		bool bSteps = false;
		/** What he is watching. */
		FVector Look = FVector(0, 1000, 150);
		/** How much the legs and hips are the pose's (1, standing) or the clip's (0, running);
		 *  and the hips as the clip has them, which the trunk is then built on. */
		float Lower = 1.f;
		FVector ClipPelvis = FVector(0, 2, 96), ClipFwd = FVector(0, 1, 0), ClipUp = FVector(0, 0, 1);
	};
	/** The fielder: ready, the glove to the ball, the ball brought in to the throwing hand,
	 *  the throw. OutReach puts the glove's pocket on GloveAt; the caller adds the throwing
	 *  hand's reach to the sim's release point (ThrowReach). OutPocket: which way the glove's
	 *  fingers point, the ball sitting BallInMittCm that way from the wrist. */
	FBbStick Field(const FFieldIn& In, const FBbSkeleton& Skel, const FBbMotionGround& Ground, FBbReach& OutReach, FVector& OutPocket, FVector& OutLanding);
	/** How much of the sim's release point the throwing hand takes at T: all of it at 0. */
	float ThrowReach(float T);
	/** How far he rises on his toes (feet still down) for a ball just beyond his reach, cm. */
	constexpr double ToeRiseCm = 10.0;
	/** The stretch at a bag (FFieldIn::Bag): it begins for a ball this far from the bag and is
	 *  full 50 cm farther; his back foot is this far from the bag's middle toward the ball, on
	 *  the bag's edge, and this high (the bag's top), cm. */
	constexpr double BagStretchFromCm = 95.0;
	constexpr double BagToeCm = 14.0;
	constexpr double BagHighCm = 7.6;
	/** How far off the ground he goes for a ball this high over his feet, cm. */
	double JumpForCm(double BallZ);
	/** The throw's first and last moments, s from release. */
	constexpr float ThrowStartS = -0.45f;
	constexpr float ThrowEndS = 0.5f;

	/** A fielder's dive (player-visuals §11): he drives off, is laid out in the air, lands on
	 *  his front and lies there, then gets up through his hands and knees. Since: seconds
	 *  since he left his feet; UpIn: seconds until the sim has him up. The figure faces the
	 *  way he dove and its origin is the sim's place for him, which is his middle as he lies.
	 *  GloveAt and Glove as for Field: OutReach puts the glove's pocket on the ball. */
	FBbStick Dive(float Since, float UpIn, const FVector& GloveAt, float Glove, const FVector& Look, const FBbSkeleton& Skel, const FBbMotionGround& Ground, FBbReach& OutReach, FVector& OutPocket);
	/** How long the fall takes and how long the getting up, s. */
	constexpr float DiveFallS = 0.3f;
	constexpr float DiveRiseS = 0.9f;

	/** A runner's feet-first slide (player-visuals §11), by seconds from the moment the sim
	 *  has him at the bag (negative before): he drops onto his left hip with that leg folded
	 *  under, the right foot out in front for the bag, sits there a moment and stands up on
	 *  it. The figure faces the way he ran; its origin is the sim's place for him, which is
	 *  his leading foot once he is down. */
	/** Carry the hips through two braking steps while holding the bag with the right foot. */
	FBbStick Brake(float T, FVector Bag, double Speed, const FBbSkeleton& Skel, const FBbMotionGround& Ground);
	FBbStick Slide(float T, const FBbSkeleton& Skel, const FBbMotionGround& Ground);
	/** The slide's first and last moments, s from his arrival. */
	constexpr float SlideStartS = -0.42f;
	constexpr float SlideEndS = 1.2f;

	/** A runner's dive back to a bag (player-visuals §11; the sim's dive back, agent-models
	 *  §6.4): from the moment he leaves his feet he is laid out headfirst, his right hand
	 *  reaching for the bag; it is on the bag when the sim has it touch, he lies there, and
	 *  gets up onto the bag through his hands and knees as the sim has him up. Put out in the
	 *  air (bTouched false), he lies where the glide ended, no hand on a bag, and gets up there.
	 *  Since: seconds since he left his feet (negative before: the pose's first key); EndIn:
	 *  seconds until his glide ends (negative after); UpIn: seconds until the sim has him up.
	 *  The figure faces the way he dove; its origin is where the sim has his touching hand
	 *  (his path point at take-off, moving onto the hand over the first half of the glide).
	 *  OutReach puts the right wrist on the origin while the hand is on the bag. */
	FBbStick DiveBack(float Since, float EndIn, float UpIn, bool bTouched, const FBbSkeleton& Skel, const FBbMotionGround& Ground, FBbReach& OutReach);
	/** How long the getting up onto the bag takes, s (the sim has him down DIVE_BACK_UP_S,
	 *  1.0 s, from the touch). */
	constexpr float DiveBackRiseS = 0.7f;

	/** The people who are not playing (player-visuals §12): umpires, base coaches, the men
	 *  on the bench. Everything is in the figure's own frame, +Y the way he faces. */
	enum class ESignal : uint8 { None, Strike, Out, Safe, Foul, Fair };
	struct FCrewIn
	{
		/** 0 standing easy to 1 down for the pitch, hands on his knees. */
		float Set = 0.f;
		/** The plate umpire's set is lower, behind the catcher. */
		bool bPlate = false;
		/** Standing easy with his hands on his hips (a coach, a manager) instead of at his sides. */
		float Hips = 0.f;
		/** An umpire's signal and the seconds since it began. */
		ESignal Signal = ESignal::None;
		float SignalT = 0.f;
		/** For a Fair signal: the way to fair ground in his own frame (x toward his left, y the
		 *  way he faces; unit). He points the arm on that side. */
		FVector2D Point = FVector2D(1.0, 0.0);
		/** What he is watching. */
		FVector Look = FVector(0, 1000, 150);
	};
	FBbStick Crew(const FCrewIn& In, const FBbSkeleton& Skel, const FBbMotionGround& Ground);
	/** How long a signal is held, s. */
	constexpr float SignalS = 1.5f;
	/** A man sitting on a bench SeatCm above the floor he has his feet on; the figure's origin
	 *  is on the floor under the bench's front edge. Variant: forearms on his thighs, sitting
	 *  up with his hands on his thighs, or leaning back with his arms folded. */
	FBbStick Seated(int32 Variant, double SeatCm, const FVector& Look, const FBbSkeleton& Skel);
}

/** Grounding data captured on the game thread for the final animation pass.
 * No park, actor or component access is needed on an animation worker. */
struct FBbStride
{
	int32 Foot[2] = { INDEX_NONE, INDEX_NONE }, Ball[2] = { INDEX_NONE, INDEX_NONE };
	FVector Stud[2] = { FVector::ZeroVector, FVector::ZeroVector };
	FTransform World = FTransform::Identity;
	int32 Agent = INDEX_NONE, Gait = 0;
	// Field() has already mixed the running hips into the receiving pose.
	float SolvedPelvis = 0.f;
	float Time = 0.f;
	bool bLog = false;
};

/** The single-clip player with a pose laid over it. */
struct FBbPoseProxy : public FAnimSingleNodeInstanceProxy
{
	FBbPoseProxy(UAnimInstance* In) : FAnimSingleNodeInstanceProxy(In) {}
	virtual void PreUpdate(UAnimInstance* InAnimInstance, float DeltaSeconds) override;
	virtual bool Evaluate(FPoseContext& Output) override;

	FBbStride Stride;
	struct FContact
	{
		FVector Ground = FVector::ZeroVector;
		FVector Previous = FVector::ZeroVector;
		bool bDown = false;
		bool bPrevious = false;
	};
	FContact Contacts[2];
	FVector Travel = FVector::ZeroVector;
	double FrameSeconds = 0;
	void GroundStride(FPoseContext& Output);

	TArray<FTransform> Local;
	TArray<bool> Upper;
	float Weight = 0.f;
	float LowerWeight = 1.f;
	int32 PelvisBone = INDEX_NONE;
	/** The pelvis as the clip alone has it, in the figure's frame, from the last evaluation. */
	FTransform ClipPelvis = FTransform::Identity;
	bool bClipPelvis = false;
};

UCLASS(Transient)
class UBbPoseAnim : public UAnimSingleNodeInstance
{
	GENERATED_BODY()

public:
	/** Bone transforms (each relative to its parent, by the mesh's bone index) to lay over
	 *  the clip, and how much: 0 the clip alone, 1 the pose alone. */
	FBbStride Stride;
	TArray<FTransform> PoseLocal;
	float PoseWeight = 0.f;
	/** How much of the pose the hips and legs take, as a share of PoseWeight: 1 the whole
	 *  figure, 0 the trunk, head and arms only (UpperBones says which those are). */
	float LowerWeight = 1.f;
	TArray<bool> UpperBones;
	int32 PelvisBone = INDEX_NONE;
	/** The pelvis as the clip alone had it when the figure was last worked out, in the
	 *  figure's frame; false until it has been. */
	FTransform ClipPelvis = FTransform::Identity;
	bool bClipPelvis = false;

protected:
	virtual FAnimInstanceProxy* CreateAnimInstanceProxy() override;
};
