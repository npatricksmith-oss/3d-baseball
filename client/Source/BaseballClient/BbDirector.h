#pragma once

#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "Async/Future.h"
#include "BbSim.h"
#include "BbPose.h"
#include "BbPitchReturn.h"
#include "BbCrew.h"
#include "BbAudio.h"
#include "BbSavePlay.h"
#include "BbDirector.generated.h"

class AStaticMeshActor;
class ABbPark;
class UBbFigureShop;
class ASkeletalMeshActor;
class USkeletalMesh;
class UAnimSequence;
class ACameraActor;
class UProceduralMeshComponent;
class UStaticMesh;
class UMaterialInterface;

/**
 * Plays the sim's timelines in the park that BbPark builds: capsule players,
 * the ball, a broadcast camera, and the scoreboard. The sim runs on a worker thread, one
 * pitch ahead; nothing here decides anything about the game (PLAN §3.4, D4).
 *
 * Command line: -BbSimLib=<path to libbb_ffi.so> -BbSeed=<n> -BbSpeed=<x>
 *               -BbCamera=<0 broadcast | 1 behind home | 2 overhead>
 *               -BbCamAt=x/y/z -BbCamLook=x/y/z (a fixed camera, sim frame, m)
 *               -BbShots=<n> (take n screenshots, then quit) -BbShotEvery=<seconds> -BbShotStart=<seconds>
 *               -BbFigureShots (both nines stood in a row, front and back, one figure turned
 *               through eight angles, and the kit, as figure_<n>_<what>.png, then quit; no game
 *               is played);
 *               -BbMannequin (the grey mannequin instead of the figures);
 *               -BbStockMotions (the stock clips in place of the coded delivery, crouch, swing,
 *               catch and throw);
 *               -BbMotionShots (the delivery, the catcher's receive, a ball hit, a swing and a
 *               miss, a pitch taken, a ball fielded and thrown and a throw taken photographed
 *               at their named moments as motion_<strip>_<n>_<what>.png, then quit);
 *               -BbParkShots (photograph the park from its fixed spots as park_<spot>.png, then quit;
 *               -BbParkShotsAt=<seconds> when to start)
 *               -BbBoxShots=<n> (photograph the Tab box at pitch n and the final box, then quit)
 *               -BbCrewShots (the umpires set and signalling, a base coach and both benches
 *               photographed as crew_<n>_<what>.png, then quit; no game is played);
 *               -BbNoCrew (no umpires, coaches or benches);
 *               -BbDiveShots=<n> (photograph n dives: driving off, in the air, down, on hands
 *               and knees, getting up; then quit)
 *               -BbDiveBackShots=<n> (photograph n runners' dives back to a bag: leaving his
 *               feet, in the air, the hand on the bag, down, getting up; then quit; with
 *               -BbStagingLog each is logged as BB_DIVEBACK)
 *               -BbSlideShots=<n> (photograph n slides: going down, sliding, at the bag, sitting
 *               up, getting up; then quit; with -BbStagingLog each slide is logged as BB_SLIDE)
 *               -BbBaseMapShots=<n> (photograph n plays with runners four times along the play, basemap_<n>_<k>.png,
 *               then quit)
 *               -BbAnimTest (stock clips looping) or -BbAnimTest=dive (dive pose candidates;
 *               -BbAnimFrac=<0..1> -BbAnimTilt=<degrees>)
 *               -BbBenchSeconds=<s> (log frame rate and memory, then quit)
 *               -BbStagingLog (log each reset, each player leaving the field and each throw's
 *               first animation phase as BB_RESET / BB_EXIT / BB_THROW, a BB_STAGING summary, and
 *               the view from behind home on a ball in play as BB_CAM, four times a second of play, and the
 *               size on screen of the shadow of a ball in the air as BB_SHADOW, ten times a second)
 *               -BbStiffBody (fielders drawn without their joints' ranges or keeping arms out of the
 *               body; with -BbStagingLog, BB_BODY and BB_MOVE show what that costs)
 *               -BbRushAt=<s> (press Enter once, that many seconds in; logs BB_RUSH)
 *               -BbReplayAt=<s> (press R twice that many seconds in, F six seconds later; logs BB_REPLAY)
 *               -BbSaveAt=<s> (press S that many seconds in and Save a second later; logs BB_SAVE)
 *               -BbSaveAtHandoff (press S on the first tick after the third pitch begins, Save a second later)
 *               -BbSavedPlay=<path to .toml> (play back a saved timeline with no re-simulation)
 *               -BbSavedPlayCheck (headless check of saving and reopening plays through the viewer's own loader;
 *               exit status 1 if anything fails; -BbSavedPlayCheckFile=<toml> only tries to open that file)
 *               -BbBaseMapCheck (headless check that the score bug's base map follows the timeline's runners
 *               and ends on the play's recorded result; exit status 1 if anything fails)
 *               -BbClipSpeeds (log the ground speed each gait clip is animated for as BB_CLIP)
 */
UCLASS()
class ABbDirector : public AActor
{
	GENERATED_BODY()

public:
	ABbDirector();
	void SetLeagueGame(TUniquePtr<FBbSim> Game, const BbSavePlay::FLeague& Match)
	{
		Sim = MoveTemp(Game);
		League = Match;
		LeagueMatch = League.Match();
	}
	virtual void BeginPlay() override;
	virtual void Tick(float DeltaSeconds) override;
	virtual void EndPlay(const EEndPlayReason::Type Reason) override;

private:
	AStaticMeshActor* Shape(UStaticMesh* Mesh, const FVector& Location, const FVector& Scale, const FLinearColor& Color, const FRotator& Rotation = FRotator::ZeroRotator);
	/** The sim's frame of a play at T as it is drawn: on the drawn ground (the mound). */
	bool SampleDrawn(const FBbPlay& Play, float T, BbFrame& Out) const;
	void RequestNext();
	void BeginPlayback(FBbPlay&& Play);
	void SetPitchCamera();
	void UpdateCamera(const BbFrame& Frame, float DeltaSeconds);
	/** Puts the ball's shadow under the ball, sized for the camera as it now stands. */
	void PlaceBallShadow(const BbFrame& Frame, bool bShown);
	void Finish();
	/** Reads the box score of the first Through pitches from the sim (A12), once per change. */
	void RefreshBox(uint32 Through, bool bBeforePitch = false);
	/** The box-score screen: held with Tab during the game, final at its end. */
	void UpdateBoxScreen(float DeltaSeconds, bool bTabHeld);
	/** Words for the box's title and subtitle. */
	void BoxTitles(FString& Title, FString& Subtitle) const;

	BbSavePlay::FLeague League;
	FString LeagueMatch;
	TUniquePtr<FBbSim> Sim;
	FBbPlay Current;
	TFuture<FBbPlay> Pending;
	bool bPending = false;
	bool bGameOver = false;
	float PlayTime = 0.f;
	float Speed = 1.f;
	/** The strike-zone box is up (Z turns it off and on; hud.md step 3). */
	bool bZoneOn = true;
	float HoldAfter = 0.f;
	float EndHoldSeconds() const;
	// A routine pitch can be returned while the runners are still moving.
	struct FCatcherReturn : FBbPitchReturnTiming
	{
		uint16 Catcher = 0;
		uint16 Pitcher = 0;
		FVector Hand, Glove; // sim frame, metres
		FVector BallAt(float T) const;
	};
	FCatcherReturn Return;
	void PlanCatcherReturn(const BbFrame& Last);
	/** The scoreboard as the current play started (the previous play's result). During a
	 *  play the outs on it advance as the umpire calls each one. */
	BbPlayInfo Before{};
	/** How long the umpire's out signal stays up, s of play time. */
	static constexpr float UmpireShowS = 2.0f;
	/** A fair ball is signalled only if, where it was judged fair, it was within this angle of
	 *  a foul line seen from home plate (degrees): at the bags that is 1.9 m inside the line,
	 *  100 m out 7 m. An angle, not metres, because every point near the plate is a few
	 *  metres from the lines (player-visuals section 12). */
	static constexpr double FairNearLineDeg = 4.0;
	/** How long after the ball is fair (or foul) the umpire's arm goes up, s. */
	static constexpr float UmpireCallLagS = 0.15f;
	/** A play this close (runner's time short of the base, s) is called with emphasis. */
	static constexpr float CloseCallS = 0.15f;
	/** Calls of the current play already logged (BB_CALL). */
	int32 CallsLogged = 0;
	/** Seconds shown before each pitch's release: the pitcher's wind-up. */
	float PreRoll = -BbMotion::DeliveryStartS;

	/** Everything that stands still: field, walls, stands, lights (BbPark). */
	UPROPERTY()
	TObjectPtr<ABbPark> Park;
	UPROPERTY()
	TObjectPtr<UStaticMesh> Cube;
	UPROPERTY()
	TObjectPtr<UStaticMesh> Sphere;
	UPROPERTY()
	TObjectPtr<UStaticMesh> Cylinder;
	UPROPERTY()
	TObjectPtr<UStaticMesh> Plane;
	UPROPERTY()
	TObjectPtr<UMaterialInterface> BaseMaterial;
	UPROPERTY()
	TArray<TObjectPtr<AStaticMeshActor>> Bodies;
	UPROPERTY()
	TArray<TObjectPtr<AStaticMeshActor>> Heads;
	// Human figures (the engine's mannequin, copied into Content by client/run.sh). When
	// the assets are missing the cylinders above are used instead.
	UPROPERTY()
	TObjectPtr<USkeletalMesh> FigureMesh;
	UPROPERTY()
	TObjectPtr<UAnimSequence> AnimIdle;
	UPROPERTY()
	TObjectPtr<UAnimSequence> AnimWalk;
	UPROPERTY()
	TObjectPtr<UAnimSequence> AnimJog;
	// Stock fallback clips for delivery, throws, the catcher's crouch, and the batter's stance.
	UPROPERTY()
	TObjectPtr<UAnimSequence> AnimPitch;
	UPROPERTY()
	TObjectPtr<UAnimSequence> AnimThrow;
	UPROPERTY()
	TObjectPtr<UAnimSequence> AnimCrouch;
	UPROPERTY()
	TObjectPtr<UAnimSequence> AnimStance;
	// A dive: a stock fall, played forward as he goes down and backward as he gets up.
	UPROPERTY()
	TObjectPtr<UAnimSequence> AnimDive;
	// Sidestep and back-step walks, for a short shuffle that does not turn the body.
	UPROPERTY()
	TObjectPtr<UAnimSequence> AnimWalkBack;
	UPROPERTY()
	TObjectPtr<UAnimSequence> AnimWalkLeft;
	UPROPERTY()
	TObjectPtr<UAnimSequence> AnimWalkRight;
	/** Figures (and cylinder stand-ins): the first MaxActors show the frame's actors, the
	 *  next MaxExiting show players walking off, and the last is the on-deck hitter. */
	UPROPERTY()
	TArray<TObjectPtr<ASkeletalMeshActor>> Figures;
	struct FFigureState
	{
		uint16 Agent = 0xFFFF;
		FVector Pos = FVector::ZeroVector;
		float Yaw = 0.f;
		int32 Gait = -1; // 0 idle, 1 walk, 2 jog, 3 back-step, 4 sidestep left, 5 sidestep right
		float SpeedCm = 0.f;
		int32 Team = -1;
		// The clip being driven by hand (null while the gait clips play on their own).
		const UAnimSequence* Manual = nullptr;
		// A coded motion (BbPose.h): which (0 none, 1 the delivery, 2 the catcher's crouch,
		// 3 the batter at the plate, 4 a fielder's ready, catch and throw, 5 a dive, 6 a
		// slide, 7 a dive back, 8 a braking step), how much of it shows over the clip, and the motion's moment last shown.
		int32 Motion = 0;
		float MotionW = 0.f;
		float MotionT = 0.f;
		/** A fielder (motion 4): how far down in the ready position he is, how much he is
		 *  carrying the ball in his hands, and how much his legs are the pose's rather than
		 *  the running clip's. Eased on play time. */
		float Ready = 0.f, Carry = 0.f, Lower = 1.f;
		/** Where the figure is drawn from the sim's position, cm on the ground: a motion can
		 *  carry him off it (the pitcher finishes down the mound, the catcher sits back of
		 *  his spot), and he steps back in his own time. */
		FVector2D Off = FVector2D::ZeroVector;
		/** Where a step through first left him for the reset, relative to his sim position. */
		FVector2D BagStepM = FVector2D::ZeroVector;
		/** The ball in his hand (or glove) when the pose has it: the pitcher's before he lets
		 *  go, a fielder's from the catch to the throw. */
		bool bHand = false;
		FVector Hand = FVector::ZeroVector;
		/** For -BbStagingLog's BB_MOVE: where his hips, the middle of his shoulders and his
		 *  wrists were on the field at the last frame logged, how fast each was going, and when. */
		/** A fielder's hips have mass. Hip and HipVel are where they are carried and how fast
		 *  (his own frame, cm and cm/s); HipWas is where the pose alone had them last frame,
		 *  HipT when that was. HipLag is 0..1 for how far off the pose they are drawn (for the
		 *  animation node). */
		FVector Hip = FVector::ZeroVector, HipVel = FVector::ZeroVector, HipWas = FVector::ZeroVector;
		float HipT = -1e9f, HipLag = 0.f;
		bool bHipReset = false;
		/** A turn step (a man who has to face about, slow enough to take it on his feet): when it
		 *  began (play or reset clock), how long it takes, the heading he turned from and by how
		 *  much, whether the left foot (as the world sees it) is the one that stays down while the
		 *  right opens, where he stood, and when the last one ended. */
		bool bTurn = false, bTurnPivotLeft = false;
		float TurnT0 = 0.f, TurnDur = 0.f, TurnY0 = 0.f, TurnDelta = 0.f, TurnEnd = -1e9f;
		FVector TurnOrigin = FVector::ZeroVector;
		void ResetTurn()
		{
			bTurn = false;
			TurnEnd = -1e9f;
		}
		FVector Was[5], WasVel[5];
		float WasT = -1e9f;
		int32 WasFrames = 0;
	};
	/** The mannequin's joints, for the coded motions. */
	FBbSkeleton Skel;
	/** How long a figure takes to go into a coded motion or come out of one, s of play time. */
	static constexpr float MotionBlendS = 0.3f;
	/** The pitcher comes set, and the catcher squats, this long before the reset ends. */
	static constexpr float SetLeadS = 0.8f;
	/** A pitcher off the rubber after his delivery steps back at this pace between pitches,
	 *  and is gathered in this fast once the play has him running, cm/s. */
	static constexpr float StepBackCmps = 130.f;
	static constexpr float GatherCmps = 300.f;
	/** The pitch on screen: where the ball is let go; where and when it ends in the mitt (or
	 *  would have, had it not been hit); until when the catcher stays down. */
	FVector PitchFrom = FVector::ZeroVector;
	FVector PitchEndAt = FVector::ZeroVector;
	float PitchEndT = -1.f;
	float CrouchUntil = 0.6f;
	bool bMaskToss = false;
	FVector MaskRelease = FVector::ZeroVector;
	FVector MaskOut = FVector::ZeroVector;
	void StartPitchClock();
	void NotePitch();
	/** The catcher holds the ball he caught this long before he comes up, s. */
	static constexpr float ReceiveHoldS = 0.7f;
	/** The mitt goes from its target to the ball over this long, ending this long before the
	 *  ball is there, s. */
	static constexpr float ReceiveMoveS = 0.22f;
	static constexpr float ReceiveEarlyS = 0.03f;
	/** -BbMotionShots: the first pitches photographed at the motions' named moments, from
	 *  beside the pitcher, from the plate, and beside the catcher, as motion_<pitch>_<n>_<what>.png;
	 *  then quit. The play is held on each moment exactly. */
	bool bMotionShots = false;
	int32 MotionShotNext = 0;
	/** Which strip the pitch on screen is photographed for, or -1: 0 to 2 as above; then 3
	 *  the first swing, from in front of the batter; 4 the next swing, from the mound's side;
	 *  5 the first pitch taken; 6 the first ball fielded and thrown, from beside the fielder;
	 *  7 the next throw taken by a fielder, from beside him. */
	int32 MotionStrip = -1;
	bool bStripDone[8] = { false, false, false, false, false, false, false, false };
	/** The catch and the throw that strips 6 and 7 are about (indices into Catches, Throws). */
	int32 StripCatch = -1, StripThrow = -1;
	TArray<FFigureState> FigureState;
	/** What PoseFigure knows beyond the frame: the client's own plan for a staged move, and
	 *  a throw whose release time is known (so its clip phase never depends on which frames
	 *  happened to be drawn). */
	struct FThrowNote;
	struct FCatchNote;
	struct FPoseInput
	{
		/** Between pitches: posed from the planned move, not from measured speed. */
		bool bStaged = false;
		/** Walking off the field: no baseball motions. */
		bool bExiting = false;
		/** Between pitches: his planned move ends in the batter's box (he is the next batter). */
		bool bToPlate = false;
		/** Under way on the planned path (set off and not yet arrived). */
		bool bMoving = false;
		/** Turned to face along the path (a move long enough to turn for, from just before
		 *  he sets off until he arrives); otherwise a short move is a shuffle facing the plate. */
		bool bFacePath = false;
		/** During a pitch: a runner taking his lead, shuffling with the pitch, or walking back
		 *  to his lead after it went by (agent-models §6.1). He faces the plate and sidesteps
		 *  or backs up, never turning to run. */
		bool bLeading = false;
		FVector2D Dir = FVector2D::ZeroVector; // sim frame, unit
		float PlannedMps = 0.f;
		/** Seconds into AnimThrow (its release is ThrowReleaseS in), or negative for no throw. */
		float ThrowClip = -1.f;
		float ThrowYaw = 0.f; // Unreal yaw, degrees
		/** The coded throw: seconds from the release, and where the sim lets the ball go. */
		bool bThrow = false;
		float ThrowT = 0.f;
		bool bThrowFrom = false;
		FVector ThrowFrom = FVector::ZeroVector;
		float ThrowQuick = 0.f;
		const FThrowNote* Steps = nullptr;
		const FCatchNote* Pickup = nullptr;
		/** A catch of his near in time: seconds since it (negative before), and where the
		 *  ball is as he takes it. */
		bool bCatch = false;
		float CatchDt = 0.f;
		FVector CatchAt = FVector::ZeroVector;
		FVector Incoming = FVector::ZeroVector; // From the pocket toward the incoming ball.
		/** He stands on a base as he takes it (within BagStandM of it): where the bag is. A
		 *  ball taken well out from the bag is stretched for (BbMotion::FFieldIn::Bag). */
		bool bBag = false;
		bool bFinishFirst = false;
		/** The force at first he can reach: shoe on the bag through the catch (bFinishFirst is the
		 *  smaller set whose step through is carried into the walk). */
		bool bPlantFirst = false;
		FVector BagAt = FVector::ZeroVector;
		/** He is to take a batted ball later in this play (not yet reached it): where. He
		 *  turns to face that spot rather than to the wander of a slow first step. */
		bool bPending = false;
		FVector PendingAt = FVector::ZeroVector;
		/** He has the ball. */
		bool bHolds = false;
		/** Down from a dive (the sim's BbDive): seconds since he left his feet, or negative
		 *  for none; seconds until he is up; which way he dove (Unreal yaw, if bDiveDir). */
		float DiveSince = -1.f;
		float DiveUpIn = 0.f;
		bool bDiveDir = false;
		float DiveYaw = 0.f;
		/** A runner's dive back to a bag (the sim's BbDive with a base): seconds since he left
		 *  his feet (negative just before, as the pose blends in), until his glide ends
		 *  (negative after), until he is up; whether it ended with his hand on the bag; which
		 *  way he dove (Unreal yaw). */
		bool bDiveBack = false;
		float DiveBackSince = 0.f;
		float DiveBackEndIn = 0.f;
		float DiveBackUpIn = 0.f;
		bool bDiveBackTouched = true;
		float DiveBackYaw = 0.f;
		/** A runner's slide: seconds from his arrival at the bag, and which way he came. */
		bool bSlide = false;
		bool bBrake = false;
		FVector StopAt = FVector::ZeroVector;
		float ArrivalMps = 0.f;
		float SlideT = 0.f;
		float SlideYaw = 0.f;
	};
	void PoseFigure(int32 Slot, const BbActor& A, const BbFrame& Frame, const FPoseInput& In, float SimDt, float DeltaSeconds);
	/** A dive's layout (client presentation): he tips forward to DiveTiltDeg from the feet
	 *  over DiveFallS (the sim's lunge takes 0.3 s) and comes down DiveDropCm onto the turf
	 *  (the leap clip, held DiveClipFrac through, has him in the air and leaning 45° already),
	 *  lies there, and gets up over the last DiveRiseS before the sim has him up. Tipped
	 *  flat, his middle is DiveBodyBackCm from his feet. Check with -BbDiveShots. */
	/** The drawn dive begins this long before the sim's (PoseFigure's caller says why), s. */
	static constexpr float DiveLeadS = 0.17f;
	/** A runner's dive back starts its blend this long before the sim's take-off. */
	static constexpr float DiveBackLeadS = 0.12f;
	float DiveFallS = 0.3f;
	float DiveRiseS = 0.6f;
	float DiveTiltDeg = 45.f;
	float DiveTiltSign = -1.f;
	float DiveClipFrac = 0.5f;
	float DiveBodyBackCm = 90.f;
	float DiveDropCm = -40.f;
	/** Places a figure at Foot facing Yaw (Unreal degrees), tipped forward TiltDeg and raised LiftCm. */
	void PlaceDiver(ASkeletalMeshActor* F, const FVector& Foot, float Yaw, float TiltDeg, float LiftCm) const;
	/** The throw clip: its release this far in, and how long it runs. */
	static constexpr float ThrowReleaseS = 0.45f;
	static constexpr float ThrowClipS = 0.9f;
	/** A move shorter than this is a shuffle (no turn); longer, he turns first. */
	float ShuffleMaxM = 1.5f;
	/** Time a player who is turning to go takes before he sets off, s. */
	float ResetTurnS = 0.25f;
	/** Rate a figure's facing eases toward where it should face, per s of play time. */
	float TurnRate = 12.f;
	/** A man who is to take a ball turns to its spot from this long after contact (about
	 *  when the sim has him react) and follows his own heading only at a run, cm/s. */
	static constexpr float PendingAfterS = 0.15f;
	static constexpr float PendingRunCmps = 250.f;
	/** Maximum body turn per centimetre of a fielder’s approach (90 degrees in 1.5 m). */
	static constexpr float FieldTurnDegPerCm = 0.6f;
	/** An outfielder who has to turn more than this, at less than SettleMaxCmps, does it in a
	 *  step (St.bTurn): the foot on the far side stays down, the other opens toward the new line
	 *  and lands, then the first comes through. Over TurnStepS a degree. */
	static constexpr float TurnStepMinDeg = 60.f;

	/** A throw in the current timeline, as soon as any sampled frame shows it coming. */
	struct FThrowNote
	{
		uint16 Agent = 0;
		float ReleaseAt = 0.f; // play time
		float Yaw = 0.f;       // Unreal yaw toward the ball's flight
		float FirstClip = -1.f; // the clip time first drawn (for -BbStagingLog), or -1
		/** Where the sim lets the ball go (the ball's place as its flight starts). */
		bool bFrom = false;
		FVector From = FVector::ZeroVector;
		/** How much of a quick toss it is (BbMotion::FFieldIn::Quick): 1 for a feed of
		 *  QuickNearCm or less to the next man to take the ball, none from QuickFarCm. */
		float Quick = 0.f;
		// World positions on his recorded route, independent of frame rate and yaw.
		FVector Gather, Drive, Plant, ReleaseFoot, Recover;
		bool bSteps = false, bHop = false, bFlip = false;
		// The replay records the release over the original fielding spot.
		// Carry the visible release with the stride and rejoin the flight
		// before the receiver reaches for the ball.
		FVector Advance = FVector::ZeroVector;
		FVector RunOut = FVector::ZeroVector; // Body offset at the end of the step.
		static constexpr double HopCm = 155.; // Gather to ball at release.
		static constexpr double HopTravelCm = 130.; // Gather to hips after follow-through.
		float RejoinAt = 0.f;
		float Run = 0.f;
	};
	TArray<FThrowNote> Throws;
	static constexpr float QuickNearCm = 1200.f;
	static constexpr float QuickFarCm = 1900.f;
	/** A throw is a snap throw only if its receiver takes it within this of a base. */
	static constexpr float QuickBaseCm = 250.f;
	/** (play, agent) whose release has been logged by -BbStagingLog (BB_LETGO). */
	TSet<uint32> LetGoLogged;
	/** A fielder taking the ball in the current timeline (a batted ball or a throw): when,
	 *  and where the ball is at that moment. Read from the whole timeline as the pitch comes
	 *  up (NoteCatches), so the glove can be on its way before the ball is there. */
	struct FCatchNote
	{
		uint16 Agent = 0;
		float T = 0.f;
		FVector At = FVector::ZeroVector;
		/** The ball one step of the sim earlier (SimTickS): from there the timeline's ball
		 *  jumps to the sim's holding point over his feet, so the drawn ball is carried on
		 *  along its own line into the glove instead. */
		FVector Prev = FVector::ZeroVector;
		FVector Incoming = FVector::ZeroVector;
		// Two uncontaminated samples of a roller, before the transition to possession.
		FVector RollFrom = FVector::ZeroVector, RollVelocity = FVector::ZeroVector;
		float RollTime = 0.f;
		FVector RollAt(float Time) const { return RollFrom + RollVelocity * (Time - RollTime); }
		FVector StanceShift = FVector::ZeroVector;
		bool bRoll = false;
		/** It was thrown to him (someone held it before). */
		bool bThrown = false;
		// Once secured, a running catch travels with the fielder.
		bool bRunningCatch = false;
		FVector Center = FVector::ZeroVector;
		// Low ball on the move. One shoe is down through the pickup,
		// the other comes past it on the recorded line of approach.
		int32 SupportFoot = INDEX_NONE;
		FVector Support, PreviousStep, NextStep;
		bool bFinishFirst = false;
		bool bPlantFirst = false;
		/** The ball's speed over the step before he takes it, m/s (the glove's sound). */
		float Mps = 0.f;
	};
	TArray<FCatchNote> Catches;
	void NoteCatches();
	/** A runner who slides in the current timeline (player-visuals §11). The sim has no
	 *  slide: a runner going on to a base he stops at runs into it at full speed and is still
	 *  from the next moment. Where a play is being made on him at second, third or home that
	 *  stop is drawn as a feet-first slide (the client's choice of how to show what the sim
	 *  did; nothing feeds back). */
	struct FSlideNote
	{
		uint16 Agent = 0;
		float T = 0.f;   // play time the sim has him at the bag
		float Yaw = 0.f; // Unreal yaw of his run into it
		int32 Base = 0;  // 2, 3 or 4 (home)
		FVector At = FVector::ZeroVector;
		// For a close force with a frozen track, continue only the drawing.
		float FrozenAt = -1.f;
		FVector2D Frozen = FVector2D::ZeroVector;
		float Speed = 0.f;
		// An idle cover or the last receiver stepping off after a force.
		uint16 Cover = 0xffff;
		float ClearAt = 0.f;
		FVector2D Clear = FVector2D::ZeroVector;
	};
	/** A runner scoring without a play on him brakes beyond home. Keep
	 * the same motion on the exit clock if the pitch ends mid-stride. */
	struct FPlateFinish
	{
		uint16 Agent = 0;
		float Touch = 0.f, EntryMps = 0.f;
		FVector2D Along = FVector2D::ZeroVector;
		double Lane = 0;
		// The same braking rate as a protected overrun of first.
		float Duration() const { return EntryMps / 4.f; }
		FVector2D At(float Now) const;
	};
	TArray<FPlateFinish> PlateFinishes;
	TArray<FSlideNote> Stops;
	TArray<FSlideNote> Slides;
	void NoteSlides();
	void ClearForRunner(BbActor& A, float Time) const;
	/** The umpires, the base coaches and the benches (player-visuals §12), and the calls of
	 *  the pitch now shown for the umpires to signal: strikes, fouls and outs from the sim's
	 *  record (NoteSignals), and "safe" where a play was made on a runner who was not out
	 *  (NoteSlides, which knows the plays at the bases). */
	UPROPERTY()
	TObjectPtr<UBbCrew> Crew;
	TArray<FBbSignal> Signals;
	void NoteSignals();
	/** The sounds (docs/sound.md): the pitch's cues, read from its timeline as it comes up
	 *  (NoteSounds, after the catches, signals and slides), and played as the play time passes
	 *  them. Off with -BbNoSound and in the unattended picture and timing checks. */
	UPROPERTY()
	TObjectPtr<UBbAudio> Audio;
	TArray<FBbSoundCue> SoundCues;
	void NoteSounds();
	/** The play time up to which this pitch's cues have been played, and the pitch. */
	float SoundT = 0.f;
	uint32 SoundPlay = MAX_uint32;
	/** No sound when the play runs faster than this (the speed keys), or jumps further than
	 *  SoundJumpS in one frame (a skip; a long frame, such as a hitch, still plays its sounds). */
	static constexpr float SoundMaxSpeed = 2.f;
	static constexpr float SoundJumpS = 0.5f;
	/** A fielder calls for a ball in the air at least this long, s, and a man within this of
	 *  where it is taken (and not much further from it than the caller) answers, cm. */
	static constexpr float CallMinHangS = 2.5f;
	static constexpr float CallNearCm = 2000.f;
	/** -BbCrewShots: which picture is being taken, or -1, and what the crew is told for it. */
	int32 CrewShot = -1;
	FBbCrewTick CrewShotTick;
	void ArrangeCrewShot(int32 Step);
	/** He slides if he comes in at least this fast, m/s, and the ball is taken within
	 *  SlidePlayM of the bag within SlidePlayS of his getting there (or is already held
	 *  there, or he is called out there). */
	static constexpr float SlideMinMps = 5.f;
	static constexpr float SlidePlayM = 5.f;
	static constexpr float SlidePlayS = 1.5f;
	/** The live sim's step, s: the timeline has the ball at each one (bb_game::live DT). */
	static constexpr float SimTickS = 1.f / 60.f;
	void AddThrow(uint16 Agent, float ReleaseAt);
	/** The fielders stay down in the ready position until this play time. */
	float ReadyUntil = 0.8f;
	/** A pitch with no live ball (not hit, or a foul tip: the catcher holds it): the runners the
	 *  call awards a base (a walk, a hit batter), each with the play time his lead ends. He takes
	 *  his lead, shuffles and comes to a stop as on any pitch, then stands until the call and
	 *  jogs to his base facing his path (review 2026-11-30 P2-2). The other runners walk back
	 *  to their leads, facing the plate. */
	TMap<uint16, float> AwardedLeadEnd;
	/** The glove sets out for the ball this long before the catch and is there this long
	 *  before it; it stays this long after, and has come in to the hands by GloveInS. */
	/** A man this near a base as he catches has a foot on it, m (the sim's own measure of a
	 *  man on a bag is 0.6 m). */
	static constexpr float BagStandM = 0.7f;
	/** Moving faster than this he is arriving at the bag, not set on it: no stretch pose. */
	static constexpr float BagStillCmps = 120.f;
	static constexpr float GloveOutS = 0.36f;
	static constexpr float GloveThereS = 0.04f;
	static constexpr float GloveStayS = 0.10f;
	static constexpr float GloveInS = 0.32f;
	/** How long after a catch the catch is still his business: the hands finish their exchange
	 *  (1.65 of its longest, 0.26 s) before the throw's own pose has them. */
	static constexpr float CatchDoneS = 0.46f;
	/** Slower than this as the ball arrives, he turns to face it; faster, he takes it on
	 *  the run, facing where he runs, cm/s. */
	static constexpr float SettleMaxCmps = 300.f;
	/** Play time of the last frame sampled for throws; frames between it and the next are
	 *  sampled too, so fast playback cannot step over a throw. */
	float ThrowsSampledTo = 0.f;
	void NoteThrows(float From, float To);

	// Between pitches: the ball goes back to the pitcher and everyone walks or jogs to where
	// the next pitch starts; players leaving the field head for their dugout. This is the
	// client's own staging of dead time. The sim does not model it and nothing here feeds back.
	struct FResetMover
	{
		uint16 Agent = 0;
		FVector2D From = FVector2D::ZeroVector; // sim frame, metres
		FVector2D To = FVector2D::ZeroVector;
		float Depart = 0.f;
		FPlateFinish Finish;
		bool bStrikeout = false;
		bool bLeftBox = false;
		bool bFinishLead = false; // follow the recorded shuffle for the first ResetLeadLeft seconds
		/** Cruising speed; he speeds up to it and slows from it at ResetAccelMps2. */
		float SpeedMps = 0.f;
	};
	/** Seconds to cover Dist from rest to rest, cruising at V with acceleration A. */
	static float TravelSeconds(float Dist, float V, float A);
	/** Distance covered T seconds after setting off, on the same profile. */
	static float TravelGone(float Dist, float V, float A, float T);
	/** The cruising speed that covers Dist in Seconds (rest to rest), or Cap if none under it does. */
	static float SpeedFor(float Dist, float Seconds, float A, float Cap);
	/** The ground speed the mannequin's jog clip (MF_Unarmed_Jog_Fwd) is animated for, m/s:
	 *  its root bone travels 6.00 m/s over the 1.77 s loop, and its planted feet pass back
	 *  under the root at 5.9 m/s while sliding under 0.3 m/s themselves (measured with
	 *  -BbClipSpeeds, 2026-11-13). The jog clip plays at a figure's speed over this, so his
	 *  feet keep pace with the ground. */
	static constexpr float JogClipMps = 6.0f;
	/** At a change of sides, everyone going off (except a strikeout, including runners
	 *  left on) and the fielders coming on jog at this steady pace, speeding up and slowing
	 *  at ResetAccelMps2 at the ends. It plays the jog clip at 0.8 of its own rate: about 2.8
	 *  strides of 1.7 m a second, an easy ballplayer's jog (a home-run trot is 4.5–5 m/s).
	 *  At the clip's own 6 m/s, 3.5 strides a second, he would be running. */
	static constexpr float SideChangeJogMps = 4.8f;
	// Staging values (client presentation only). Players walk a short way and jog easily
	// farther; to keep the next pitch from waiting past ResetMaxSeconds they quicken, but
	// never past ResetHurryMps (a brisk jog). Someone farther than that allows, such as a
	// pitcher who chased a fly ball into the outfield, takes as long as it takes. Nobody
	// starts or stops dead: speed builds and falls at ResetAccelMps2. A change of sides is
	// staged differently: fielders and runners jog at SideChangeJogMps, however far.
	float ResetWalkMps = 1.6f;
	float ResetJogMps = 3.6f;
	float ResetHurryMps = 5.f;
	float ResetAccelMps2 = 3.f;
	float ResetWalkWithinM = 6.f;
	float ResetMaxSeconds = 6.f;
	float ResetEnterMaxM = 30.f;
	/** A strikeout walk continues independently through the next batter's turn. */
	static constexpr float StrikeoutWalkMps = 1.15f;
	float ResetThrowMps = 22.f;
	bool bReset = false;
	float ResetTime = 0.f;
	float ResetDuration = 0.f;
	/** Seconds of the runners' recorded shuffle still to play when the return begins. */
	float ResetLeadLeft = 0.f;
	// The cut at a change of sides (owner, 2026-11-14; to be a game setting): the jog off and
	// on takes 23-27 s, so the picture stays for SideCutLeadS while the sides start off, fades
	// to black over SideCutFadeS, skips the middle of the jog, holds the between-innings card
	// for SideCardHoldS of real time (owner, 2026-11-20, seed 51001 play 128: a second was far
	// too short) or until Enter is pressed, and fades back in SideCutTailS before the first
	// pitch, as the fielders reach their spots. Nothing in the staging changes: both staging
	// clocks jump together while the picture is black and stand still while the card is held.
	// -BbSideCut=0 plays the whole changeover.
	bool bSideCut = true;
	float SideCutLeadS = 4.f;
	float SideCutFadeS = 0.5f;
	/** How long the between-innings card stays up, s of real time (a game setting; neither the
	 *  speed keys nor Enter-rushing the play shorten it; Space stops the clock;
	 *  -BbSideCardHold=<s>). */
	float SideCardHoldS = 5.f;
	/** The card has been up this long, s of real time. */
	float SideCardHeldS = 0.f;
	/** The card is up and held. Enter pressed now ends the hold (bSideCardSkip). */
	bool bSideCardOn = false, bSideCardSkip = false;
	/** -BbCardEnterAt=<s>: press Enter this long after the card goes up, for an unattended check. */
	float SideCardEnterAt = -1.f;
	float SideCutTailS = 3.5f;
	/** This reset is a change of sides long enough to cut. */
	bool bSideCutPlanned = false;
	/** The jump over the middle of the jog has been made. */
	bool bSideCutJumped = false;
	/** How black the picture is (0 clear, 1 black) at ResetTime; makes the jump when it gets there. */
	float SideCutFade(float SimDt, float RealDt);
	FBbPlay NextPlay;
	TArray<FResetMover> Movers;
	/** The planned pose of a staged mover at time T on his own clock. */
	FPoseInput StagedInput(const FResetMover& M, float T) const;
	/** Speed on the TravelGone profile T seconds after setting off. */
	static float TravelSpeed(float Dist, float V, float A, float T);

	// Players leaving the field (the retired batter, a runner who scored, the side going in)
	// walk to their dugout on their own clock, through the reset and into the next pitch if
	// need be, in figures of their own; at a change of sides the next pitch waits for them.
	static constexpr int32 MaxExiting = 24;
	struct FExitSlot
	{
		bool bActive = false;
		FResetMover Move; // Depart is on ExitClock
		// A walk can outlast the pitch and its lineup.
		TOptional<BbPlayer> Player;
		bool Rejoins(const FBbPlay& Play, uint16 Agent) const
		{
			return bActive && Move.Agent == Agent && Play.MatchesPlayer(Agent, Player.GetPtrOrNull());
		}
	};
	TArray<FExitSlot> Exits;
	const BbPlayer* FieldPlayer(uint16 Agent) const;
	const BbPlayer* FigurePlayer(int32 Slot, uint16 Agent) const;
	float ExitClock = 0.f;
	/** Starts the walk off for Agent from From (a steady jog at SideChangeJogMps if bJog);
	 *  returns his seconds to the dugout. */
	float AddExit(const TArray<FFigureState>& Old, uint16 Agent, const FVector2D& From, bool bJog);
	/** Takes anyone in Frame out of the exit walk (he is in the next pitch after all). */
	void PurgeExits(const BbFrame& Frame);
	void EndExit(int32 Index, const TCHAR* Reason);
	FVector2D ExitAt(const FResetMover& M) const;
	/** Copies a figure's place, facing and speed from the slot that showed Agent until now. */
	void CarryFigure(const TArray<FFigureState>& Old, int32 Slot, uint16 Agent, int32 Walking = INDEX_NONE);
	FVector2D Dugout(uint16 Agent) const;
	FVector2D DugoutEntry(uint16 Agent, const FVector2D& To, bool bNew) const;
	/** Index into Movers of whoever returns the ball, or -1 when no ball is thrown back. */
	int32 ResetThrower = -1;
	FVector ResetBallFrom = FVector::ZeroVector; // sim frame, metres
	/** Where the returner lets the ball go: beside his head on his throwing side. */
	FVector ResetHand = FVector::ZeroVector;
	FVector ResetBallTo = FVector::ZeroVector;
	float ResetThrowAt = 0.f;
	float ResetFlight = 0.f;
	bool StartReset(const FBbPlay& Next);
	/** The staged frame at reset time T; false in bBallShown while the ball is in a glove. */
	void ResetFrame(float T, BbFrame& Out, bool& bBallShown) const;
	/** First throw-clip time drawn for the reset's throw (for -BbStagingLog), or -1. */
	float ResetThrowFirstClip = -1.f;
	UPROPERTY()
	TObjectPtr<AStaticMeshActor> Ball;
	UPROPERTY()
	TObjectPtr<AStaticMeshActor> BallShadow;
	/** The ball is drawn at its real size, 7.4 cm across (Nathan, 2026-12-15; it was drawn 1.5625
	 *  times that, 11.7 cm, and eased down to real size at every hand). Engine primitives are 1 m
	 *  across at scale 1. */
	static constexpr float BallDiameterM = 0.074f;
	/** A thin white trail behind the ball while it is in play after contact and on throws (none
	 *  on the pitch): the last BallTrailS seconds of its flight, fading to nothing. It is
	 *  BallTrailWidthM wide at the ball, or BallTrailViewShare of the camera's distance if that is
	 *  more (far away a real ball is under a pixel), and tapers to a point. */
	static constexpr float BallTrailS = 0.07f;
	static constexpr float BallTrailWidthM = 0.035f;
	static constexpr float BallTrailViewShare = 0.0016f;
	static constexpr float BallTrailAlpha = 0.85f;
	UPROPERTY()
	TObjectPtr<UProceduralMeshComponent> BallTrail;
	FVector FreeBallAt(const BbFrame& Frame, float Time) const;
	/** FlightStart is the contact or release on the current clock, or negative to clear. */
	void UpdateBallTrail(const FVector& BallAt, float FlightStart);
	/** Smallest diameter of the ball's ground shadow with the ball on the ground, m: the drawn
	 *  ball's own size, as the sun's shadow of a ball is. Close to the camera it stays this size. */
	static constexpr float BallShadowM = BallDiameterM;
	/** Minimum width of the shadow of a distant ball on the ground, as a share of the view
	 *  width (about 5.6 px at 1600 px). The ball's height scales this floor
	 *  (BallShadowLowScale to BallShadowHighScale). */
	static constexpr float BallShadowViewShare = 0.0035f;
	/** Fraction of the shadow radius over which the rim fades to transparent. */
	static constexpr float BallShadowSoftFrac = 0.3f;
	/** The shadow's size follows the ball's height (owner, 2026-11-15). At or below
	 *  BallShadowNoneM (the ball's centre resting or rolling on the ground, with a little room
	 *  for low skips) there is none; it opens to BallShadowLowScale times the sizes above by
	 *  BallShadowFullM, and grows to BallShadowHighScale times them by BallShadowHighM, so a
	 *  high fly's shadow is the largest and closes up as the ball comes down.
	 *  A pitch, a throw and a low liner fly at 0.5 to 2 m: until 2026-12-06 the shadow opened
	 *  only by 2 m and at 1.0 times the floor, so under them it was 2 to 4 px wide and a
	 *  pixel tall, and the owner saw none (observations.md, "ball shadow missing"). Now it is
	 *  open by half a metre and 1.4 times the floor there (about 8 x 2.3 px on a pitch from
	 *  the centre-field camera at 1600 px). A high fly's is as it was. */
	static constexpr float BallShadowNoneM = 0.12f;
	static constexpr float BallShadowFullM = 0.5f;
	static constexpr float BallShadowLowScale = 1.4f;
	static constexpr float BallShadowHighM = 30.0f;
	static constexpr float BallShadowHighScale = 2.5f;
	/** Most the shadow is drawn longer along the line of sight than across it. A camera low
	 *  over a far ball sees the disc nearly edge-on (19 m up and 155 m away it shows an eighth
	 *  of its width); the length makes up the square root of that, so the shadow still reads
	 *  as lying flat on the ground but stays a few pixels tall (deep fly: 11 x 3.4 px). */
	static constexpr float BallShadowMaxStretch = 2.5f;
	UPROPERTY()
	TObjectPtr<AStaticMeshActor> Bat;
	/** The bat is the figure shop's turned one (its knob at its origin), not the cylinder. */
	bool bTurnedBat = false;
	/** The on-deck hitter and departing hitters can all be carrying bats at once. */
	UPROPERTY()
	TArray<TObjectPtr<AStaticMeshActor>> SpareBats;
	void PlaceBat(AStaticMeshActor* Stick, const FVector& Knob, const FVector& Tip);
	/** The bat through one pitch, read from its timeline when the pitch comes up (NoteBat):
	 *  who stands where with it, how he holds it in the stance, and, if he swings, when the
	 *  bat leaves the stance, when his hands are furthest back (and where round him they are
	 *  then, BbMotion::HandsDeg), and when and where the sim's bat comes to rest. */
	struct FBatNote
	{
		bool bBat = false;
		/** Where the batter stands, sim m, and whether it is the first-base side's box (a
		 *  left-handed batter: shown in a mirror). */
		FVector2D Spot = FVector2D::ZeroVector;
		bool bLeftBox = false;
		BbMotion::FBattingStyle Style;
		FVector StanceKnob = FVector::ZeroVector, StanceTip = FVector::ZeroVector;
		bool bSwing = false;
		float StartT = -1.f, LaunchT = -1.f, EndT = -1.f;
		float LaunchDeg = 0.f;
		/** When he begins to swing (the bat first leaves what it does on a take), and his own
		 *  tempo: how long from there until the bat is turning fastest (within 10 ms of where
		 *  he planned to meet the ball, early or late as he may be), s. The body's clock
		 *  (BbMotion::FSwingIn::Clock) starts at BeginT and runs at this tempo, whether or not
		 *  the bat meets the ball. */
		float BeginT = -1.f, TempoS = 0.16f;
		/** Maximum hands turn reached during the sim's swing, deg: distinguishes full swings
		 *  from check swings for the client-side follow-through wrap. */
		float PeakTurnDeg = 0.f;
		FVector EndKnob = FVector::ZeroVector, EndTip = FVector::ZeroVector;
		/** After the recorded motion, when the departing batter lets go. */
		float DropT = -1.f;
		bool bWalk = false;
		FVector DropKnob = FVector::ZeroVector, DropTip = FVector::ZeroVector;
		/** Time and Unreal-frame ball position where the batter's eyes stay locked through
		 *  contact and early extension before lifting to follow the batted ball. */
		float ContactLookT = -1.f;
		FVector ContactLookAt = FVector::ZeroVector;
	};
	FBatNote BatNote, NextBatNote;
	void LooseBat(double Elapsed, FVector& Knob, FVector& Tip) const;
	static constexpr float LowerBatS = 0.24f;
	void NoteBat(const FBbPlay& Play, FBatNote& Out) const;
	/** A sim point in the batter's own frame (BbMotion::FSwingIn), cm, without the figure. */
	static FVector BatterFrame(const float P[3], const FBatNote& N);
	/** The bat as drawn this frame. The sim's while the sim has it in his hands (bBatSim);
	 *  the batter's own to carry otherwise, as long as he stands at the plate (bBatHeld): back
	 *  from the end of his swing to his shoulder, at ease between pitches, up into the stance. */
	FVector BatKnob = FVector::ZeroVector, BatTip = FVector(0, 0, 86);
	bool bBatSim = false, bBatHeld = false;
	uint16 BatHolder = 0xFFFF;
	/** The batter on his way to the plate between pitches brings his bat (owner, 2026-12-05:
	 *  "the bat just appears out of nowhere"): the figure carrying it this frame, or -1. He
	 *  has it closed in his upper batting hand, CarryGripCm up from the knob, the barrel ahead of him
	 *  and down (CarryAxis, his own frame: +Y the way he faces, +X his left). */
	int32 BatCarrier = -1;
	double CarryLift = 0.0;
	/** The walk-up bat swings about the grip this far either way (degrees), once a stride a
	 *  second or so, its barrel BatWalkLagS behind the arm. */
	static constexpr double BatWalkSwingDeg = 8.0;
	static constexpr double BatWalkHz = 0.95;
	static constexpr double BatWalkLagS = 0.1;
	FVector CarryGripOffset = FVector::ZeroVector;
	void PlaceCarriedBat(int32 Slot);
	static constexpr double CarryGripCm = 16.0;
	static inline const FVector CarryAxis = FVector(-0.10, 0.80, -0.59);
	/** Batter kinematic phase scalars (FSwingIn) and eased eye target. */
	float BatSwingW = 0.f, BatLoad = 0.f, BatLift = 0.f, BatStride = 0.f, BatPlant = 0.f, BatEarlyOpen = 0.f, BatFollow = 0.f, BatRock = 0.f, BatRest = 1.f;
	FVector BatLook = FVector::ZeroVector;
	/** A checked swing's body clock (BbMotion::FSwingIn::Clock): the share of the bat's own
	 *  time it runs at, and the most of a swing's tempo it ever reaches. */
	static constexpr float CheckClockShare = 0.8f, CheckClockMost = 0.6f;
	/** Follow-through body wrap ramp window leading into the sim's EndT (t_c + 0.34 s),
	 *  hold at the sim's finish pose, and return to the shoulder, s. */
	static constexpr float BatFollowS = 0.22f;
	static constexpr float BatHoldS = 0.24f;
	static constexpr float BatReturnS = 0.75f;
	static constexpr double BatLenCm = 86.36;
	UPROPERTY()
	TObjectPtr<ACameraActor> Camera;

	FVector CamLook = FVector::ZeroVector;
	// Center-field pitch view, both at startup and on the cut back from a play.
	// At 16:9 the frame spans 5.8 m vertically at the rubber and 6.7 m at home.
	static constexpr float PitchCamFov = 5.f;

	// The view from behind home (owner, 2026-12-05): close above and behind the plate umpire,
	// inside the backstop's net, wide enough for the plate and all four bases. A ball hit to
	// the outfield is zoomed in on slowly, to see the outfielder play it, and the view opens
	// out again as the ball comes back to the infield. Sim frame, m; Unreal's field of view
	// (across the picture), degrees.
	/** Where the camera sits, and what the wide view looks at. Higher since the owner saw it
	 *  moving (2026-12-05; it was 8 m up, looking at a point 16 m out), and tilted down to
	 *  match, so the plate umpire is still in the bottom of the picture. */
	static constexpr double HomeCamAtM[3] = { 0.0, -15.0, 12.0 };
	static constexpr double HomeCamLookM[3] = { 0.0, 12.0, 0.0 };
	static constexpr float HomeCamWideFov = 70.f;
	/** A ball that comes back behind the plate (a throw past the catcher) would pass under
	 *  the close spot: the camera draws back to this one, above and behind the backstop, as
	 *  the ball goes from HomeCamBackFromM to HomeCamBackFullM behind the plate's point. */
	static constexpr double HomeCamFarAtM[3] = { 0.0, -34.0, 19.0 };
	static constexpr float HomeCamBackFromM = -3.f, HomeCamBackFullM = -9.f;
	/** How far the wide view turns toward a ball in the infield: this share of the way from
	 *  HomeCamLookM to the ball (the whole infield is in the picture already). */
	static constexpr float HomeCamInfieldFollow = 0.35f;
	/** Following a ball up the field, the wide view keeps the plate at least this far above
	 *  the bottom edge of the picture, degrees. */
	static constexpr float HomeCamPlatePadDeg = 4.f;
	/** The outfield, for the zoom: none of it with the ball this far from home or nearer
	 *  (about where the infield dirt ends), all of it from the second distance out, m. */
	static constexpr float HomeCamOutFromM = 45.f, HomeCamOutFullM = 75.f;
	/** At full zoom a player fills about a seventh of the frame height. Halve the
	 *  target width and minimum angle together for twice the previous magnification
	 *  once settled. Room for both the ball and fielder still takes priority. */
	static constexpr float HomeCamOutViewM = 22.f;
	static constexpr float HomeCamTightFov = 9.f;
	/** Center on the angular bounds of the ball and nearest outfielder, allowing room
	 *  for another fielder at a similar distance. The lens spans at least this share of
	 *  those bounds, plus HomeCamKeepPadDeg each side. */
	static constexpr float HomeCamKeepShare = 1.3f, HomeCamKeepPadDeg = 2.f;
	/** How fast the lens follows (the spring's rate, 1/s; it is most of the way there after
	 *  about 2.5 / rate seconds). Close at the normal opening rate so a shallow fly
	 *  reaches the closer view before the throw. Throws with runners open faster. */
	static constexpr float HomeCamZoomInRate = 2.6f, HomeCamZoomOutRate = 2.6f;
	/** Spring rates in inverse seconds. Open faster to pick up the lead runner. */
	static constexpr float HomeCamThrowOutRate = 6.f, HomeCamPanRate = 8.f;
	FVector CamPanVel = FVector::ZeroVector;
	/** The previous frame’s holder (his agent id), or -1. */
	int32 CamLastHolder = -1;
	/** An outfielder has thrown in, a runner remains live, and no outfielder
	 *  has had the ball since. */
	bool bCamThrowIn = false;
	/** How fast the lens is now changing: the rate of change of the logarithm of its angle, 1/s. */
	float CamZoomVel = 0.f;
	/** How far back toward HomeCamFarAtM the camera now is, 0 to 1. */
	float CamBack = 0.f;
	/** -BbStagingLog: the wall time of the last BB_SHADOW line. */
	double ShadowLogAt = -1.0;
	/** -BbStagingLog: the play time of the last BB_CAM line. */
	float CamLogT = -1e9f;
	bool bBallInPlay = false;
	/** The ball left the playing field and is dead (a foul or a throw out of play, a fair ball
	 *  bounding out; BbPlayInfo::dead_s, A10): the camera has stopped following it. */
	bool bBallDead = false;
	/** The cut back to the field has been made for this play. */
	bool bDeadCut = false;
	/** A home run (BbPlayInfo.dead_reason 2; A16). The sim's play ends as the ball clears
	 *  the fence; the timeline then has the batter and runners trot round the bases to home
	 *  (bb_game::timeline, presentation only), and the play's duration covers it. */
	bool bHomeRun = false;
	/** A foul ball into the seats (BbPlayInfo.dead_reason 4): no walk back after it; the next
	 *  pitch starts with everyone already in place. */
	bool bFoulOut = false;
	/** How long the field is shown after a foul into the seats before the next pitch, s. */
	static constexpr float FoulOutHoldS = 1.0f;
	/** A home run: the camera has left the ball, is in center field for the trot, and the card
	 *  is up. HrLingerS after the ball cleared the wall. */
	bool bHomeRunCut = false;
	/** The camera stays on a home run ball this long after it clears the wall, s (owner,
	 *  2026-12-05: "linger on the ball for a bit (2-3 seconds) after it goes over the wall").
	 *  The timeline carries the ball on to where it comes down beyond the fence. */
	static constexpr float HrLingerS = 2.5f;
	/** The home run ball has come down in what stands beyond the fence (ABbPark::BeyondFenceZ)
	 *  at HrDownAt (sim frame, m): it lies there (gone from sight if that is the batter's eye,
	 *  a wall) and the camera holds on the spot. */
	bool bHrDown = false;
	float HrDownAt[3] = { 0.f, 0.f, 0.f };
	/** The play time of the cut to the trot; below 0 until the ball has cleared the wall. It
	 *  is dead_s + HrLingerS, or dead_s itself when the ball's track stops there: a play saved
	 *  before 2026-12-06, or a home run over the low wall beside a pole, which is dead only
	 *  once it is down in the seats (the camera has followed it all the way). */
	float HrCutAt = -1.f;
	/** The trot's view: from beyond center field, looking in at the diamond, wide enough for
	 *  all four bases (Unreal field of view, degrees). */
	static constexpr float HrViewFov = 30.f;
	/** After the last runner scores, the view holds this long before the reset, s. */
	static constexpr float HrHoldS = 1.5f;
	/** The card's lines: the batter's family name, "412 ft   108 mph", what it scored. */
	FString HrName, HrLine, HrKind;

	// The box score (A12). Box is the sim's reading of the log through BoxThrough pitches.
	BbBoxScore Box{};
	bool bBoxValid = false;
	uint32 BoxThrough = 0;
	bool bBoxBeforePitch = false;
	/** The same reading for the outfield board: through the pitches whose result is known. */
	BbBoxScore BoardBox{};
	uint32 BoardThrough = 0xFFFFFFFEu;
	bool bBoardBeforePitch = false;
	bool bBoardValid = false;
	/** How far the Tab view is up (0 to 1; it comes and goes in BoxPeekS). */
	float BoxPeek = 0.f;
	static constexpr float BoxPeekS = 0.15f;
	/** The game is over: the picture fades to black, then the box fades in and stays. */
	bool bBoxFinal = false;
	float BoxFinalTime = 0.f;
	static constexpr float BoxFadeS = 1.0f;
	static constexpr float BoxInS = 0.7f;
	/** Wall seconds an unattended run waits on the final box before it quits. */
	float BoxHoldS = 3.f;
	// -BbBoxShots=<n>: unattended check. At pitch n the Tab view is held for a moment and
	// photographed (box_midgame.png), and at the end of the game the final box is (box_final.png).
	int32 BoxShotAtPlay = -1;
	float BoxShotWall = -1.f;
	bool bBoxMidShot = false;
	bool bBoxFinalShot = false;

	/** 0 broadcast (cuts), 1 behind home, 2 overhead, 3 batter side (across plate), 4 batter overhead. */
	int32 CameraMode = 0;
	/** -BbCamAt=x/y/z -BbCamLook=x/y/z (sim frame, m): a fixed camera, for a close look at one
	 *  spot (a runner on a base) in a shot series. */
	bool bFixedCam = false;
	FVector FixedCamAt = FVector::ZeroVector;
	FVector FixedCamLook = FVector::ZeroVector;
	int32 ShownCam = -1;
	bool bPaused = false;
	/** Replay (owner, 2026-11-15), for looking at a play again. The pitches already shown are
	 *  kept (the newest HistoryMax), each with the board as it stood before it. R goes back:
	 *  to the start of the pitch on screen, or, within ReplayBackS of its start, to the pitch
	 *  before. F goes forward a pitch; from the newest one it leaves the replay. A replayed
	 *  pitch runs on into the next, up to the live one, and the game carries on from there.
	 *  The speed keys, pause and Enter work as always. */
	struct FShown
	{
		FBbPlay Play;
		BbPlayInfo Before{};
	};
	TArray<FShown> History;
	static constexpr int32 HistoryMax = 80;
	static constexpr float ReplayBackS = 1.0f;
	bool bReplay = false;
	/** Which pitch is on screen during a replay: an index into History, or History.Num() for
	 *  the live pitch (LivePlay), which is not in History until the next one begins. */
	int32 ReplayIdx = 0;
	FBbPlay LivePlay;
	BbPlayInfo LiveBefore{};
	uint64 SeedShown = 0;
	void ReplayBack();
	void ReplayForward();
	void ShowReplay(int32 Index);
	/** Viewing one saved play (-BbSavedPlay=<path to .toml>): plays the recorded timeline
	 *  with no re-simulation, or shows a notice if the TOML has no timeline. */
	bool bSavedPlay = false;
	bool bSavedPlayBroken = false;
	FString SimLibPath;
	BbSavePlay::FLoaded SavedPlay;
	BbPlayInfo SavedBefore{};
	FString SavedErrorTitle, SavedErrorBody;
	/** Set when the save records no names or park, so the screen says what is not as seen. */
	FString SavedWarning;
	void RestartSavedPlay();
	/** -BbSavedPlayCheck (and -BbSavedPlayCheckFile=<toml>): the headless round-trip check. It
	 *  runs from BeginPlay on sims of its own, through BbSavePlay::BeginView/FinishView, the
	 *  loading the viewer itself uses. Returns the exit status. */
	int32 RunSavedPlayCheck(uint64 Seed, bool bFileOnly, const FString& File);
	/** -BbBaseMapCheck: plays a game headlessly and, for every play, reads the score bug's base
	 *  map (BbBaseMap::Read) from the sampled timeline across the whole play. Returns the
	 *  exit status; see the .cpp for what is compared with what. */
	int32 RunBaseMapCheck(uint64 Seed);
	/** The board a saved play's park scoreboard shows, from what the save recorded. */
	void SavedBoard(bool bKnown, const BbPlayInfo& Src, int32 Inning, BbBoxScore& Box, bool& bHitsKnown) const;
	/** -BbReplayAt=<s>: seconds of real time after which R is pressed twice and, 6 s later, F
	 *  once (unattended check; logs BB_REPLAY). */
	float ReplayAt = -1.f;
	int32 ReplayAuto = 0;
	/** Saving a play (owner, 2026-11-15; BbSavePlay.h). During a replay a "Save this play"
	 *  button shows at the top right and the mouse is free to click it; it, or S at any
	 *  time, opens the dialog for the pitch on screen. The game pauses while it is open. */
	TSharedPtr<SWidget> SaveButtonLayer;
	TSharedPtr<SWidget> SaveDialogLayer;
	TSharedPtr<class SBbSavePlayDialog> SaveDialog;
	bool bSaveOpen = false;
	/** -BbSaveAtHandoff: press S on the first tick after the third pitch begins (the moment Current has just
	 *  moved on), then Save a second later: the case the dialog must get right (unattended check). */
	bool bSaveAtHandoff = false;
	bool bSaveHandoffNow = false;
	/** What the last drawn tick showed: its play (the blob is Current's, a history entry's or
	 *  the live play's, not owned here) and its board. The save dialog takes this, not Current,
	 *  which a handoff at the end of that tick may already have replaced (BbSavePlay review P1-1).
	 *  During the walk back into place after a play, the play shown is the one walked back from. */
	struct FPresented
	{
		bool bValid = false;
		const uint8* Blob = nullptr;
		size_t Len = 0;
		BbPlayInfo Info{};
		BbPlayInfo Before{};
	} Presented;
	/** Everything the open dialog will save, taken when it opened (the bytes are copied, so
	 *  nothing that happens while it is open can change the play being saved). */
	struct FSaveTarget
	{
		TArray<uint8> Blob;
		BbSavePlay::FWhat What;
		BbSavePlay::FContext Context;
	} SaveTarget;
	/** Find the pitch and its roster for a blob this director holds (Current, LivePlay, NextPlay or a history entry). */
	const FBbPlay* FindPlay(const uint8* Blob) const;
	/** Where the dialog was left: its distance from the screen's right and top edges (Slate units). */
	FVector2D SaveDialogOffset = FVector2D(28.f, 76.f);
	bool bPausedBeforeSave = false;
	/** The input mode last set: -1 none yet, 0 game only, 1 game and UI (replay), 2 UI only (dialog). */
	int32 InputModeSet = -1;
	/** The dialog's buttons close it on the next tick, not from inside their own click:
	 *  0 nothing, 1 cancel, 2 save SaveComment. */
	int32 SaveClose = 0;
	FString SaveComment;
	/** "Saved: saved-plays/seed7-play12-....toml" under the REPLAY line, until SavedUntil (Wall). */
	FString SavedNote;
	double SavedUntil = 0.0;
	void OpenSaveDialog();
	void CloseSaveDialog(bool bSave);
	/** Shows the mouse and lets Slate have clicks during a replay; hides it otherwise. */
	void SyncCursor();
	/** -BbSaveAt=<s>: seconds of real time after which S is pressed and, 1 s later, Save with a
	 *  test comment (unattended check; logs BB_SAVE). */
	float SaveAt = -1.f;
	int32 SaveAuto = 0;
	/** Drawing a held ball in the hand: the hand's offset from the sim's ball (cm), kept from
	 *  the last frame it was held, and how much of it is applied (1 in the hand, 0 on the
	 *  sim's path). It eases in over HeldTakeS when a fielder takes the ball and out over
	 *  HeldLetGoS once it is thrown, in play time. */
	FVector HeldOffset = FVector::ZeroVector;
	float HeldBlend = 0.f;
	static constexpr float HeldTakeS = 0.15f;
	static constexpr float HeldLetGoS = 0.12f;
	/** The stand-in throw clip (MM_Attack_02) swings its left arm; the pitch clip its right. */
	static constexpr bool bThrowClipLeftArm = true;
	/** Set by Enter: play at RushSpeed (or Speed, if that is faster) until the next pitch is
	 *  ready to be thrown (BeginPlayback), then return to Speed. Enter again cancels it. */
	bool bRush = false;
	static constexpr float RushSpeed = 4.f;
	/** -BbRushAt=<s>: seconds of real time after which Enter is pressed once (unattended check). */
	float RushAt = -1.f;
	float RushClock = 0.f;

	// Unattended checks.
	int32 ShotsLeft = 0;
	int32 ShotIndex = 0;
	/** -BbDiveShots=<n>: photograph the next n dives at five moments each, then quit. */
	int32 DiveShotsLeft = 0;
	int32 DiveShotIndex = 0;
	/** -BbDiveBackShots=<n>: the same for the next n runners' dives back to a bag. */
	int32 DiveBackShotsLeft = 0;
	int32 DiveBackShotIndex = 0;
	/** -BbSlideShots=<n>: the same for the next n slides. */
	int32 SlideShotsLeft = 0;
	/** -BbBaseMapShots: plays with runners still to photograph (four pictures each, the score bug's
	 *  base map along the play), and the next one's number. */
	int32 BaseMapShotsLeft = 0, BaseMapShotIndex = 0;
	int32 SlideShotIndex = 0;
	/** The moments of the pitch on screen that those two photograph (play time, file name),
	 *  in time order, and the next to take; which slide and which diver the camera is on. */
	TArray<TPair<float, FString>> ExtraShots;
	int32 ExtraShotNext = 0;
	int32 ShotSlide = -1;
	int32 ShotDiver = -1;
	float ShotDiveFrom = 0.f;
	float ShotDiveYaw = 0.f;
	/** -BbFielderShots=<agent hex>:<from s>:<to s>:<every s>[:<side>]: one man photographed on
	 *  the saved play every so often (a side of 0 from home plate, 1 from the right of the line out from home,
	 *  2 from his left, 3 from behind him; out is away from home plate). */
	int32 FielderShotAgent = -1;
	float FielderShotFrom = 0.f, FielderShotTo = 0.f, FielderShotEvery = 0.1f;
	int32 FielderShotSide = 0;
	float ShotEvery = 4.f;
	float NextShot = 3.f;
	/** -BbParkShots: the spot now being photographed, or -1; when its picture is asked for
	 *  (the camera sits there a moment first, so the picture is settled), and when it is taken. */
	int32 ParkShot = -1;
	/** -BbFigureShots: the figures stood in rows and photographed, no game played: which
	 *  picture is being taken, or -1. */
	int32 FigureShot = -1;
	TArray<BbPlayer> ShotPlayers;
	void ArrangeFigureShot(int32 Step);
	/** -BbMannequin: the grey mannequin as it was before the figures, for comparison. */
	bool bMannequin = false;
	UPROPERTY()
	TObjectPtr<UBbFigureShop> FigureShop;
	float ParkShotsAt = 12.f;
	double ParkShotSince = 0.0;
	bool bParkShotAsked = false;
	float BenchSeconds = 0.f;
	double Wall = 0.0;
	int32 Frames = 0;
	double WorstFrame = 0.0;
	int32 PlaysShown = 0;
	bool bStagingLog = false;
	/** -BbStiffBody: draw the fielders without the body's own limits (FBbReach::bBody), to compare. */
	bool bStiffBody = false;
	bool bFootLog = false;
	/** -BbSwingStrip: 10 ms multi-angle capture of contact, full miss, take and checked miss. */
	bool bSwingStrip = false;
	/** Comparison mode samples each hitter's first full swing at five landmarks. */
	bool bSwingLineup = false;
	TSet<uint16> LineupSeen;
	bool bSwingStripDone[4] = {};
	int32 SwingStripKind = -1; // 0 hit, 1 whiff, 2 take, 3 check
	int32 SwingStripAngle = 0; // 0 side, 1 pitcher, 2 catcher, 3 top
	int32 SwingStripFrame = 0;
	int32 SwingStripLoggedFrame = -1;
	int32 SwingStripSettle = 0;
	float SwingStripT = 0.f;
	/** -BbPitchStrip: multi-angle capture of the pitcher's full delivery (side3b, front, side1b, top)
	 *  with BB_PITCHPOSE telemetry at every frame. */
	bool bPitchStrip = false;
	bool bPitchStripDone = false;
	bool bPitchStripActive = false;
	bool bPitchStripLefty = false;
	int32 PitchStripAngle = 0; // 0 open side (3B for RHP), 1 front/catcher oblique, 2 back side (1B for RHP), 3 top
	int32 PitchStripFrame = 0;
	int32 PitchStripSettle = 0;
	float PitchStripT = 0.f;
	/** Optional uniform step in seconds for -BbPitchStrip (e.g. -BbPitchStripStep=10 for 10 ms / 100 fps movies). 0 uses the default adaptive step. */
	float PitchStripStepS = 0.f;
	/** -BbSwingViewer: interactive swing-only review studio (4 angles, slow-mo loop, frame step). */
	bool bSwingViewer = false;
	bool bSwingViewerTakes = false;
	bool bSwingViewerAdvance = false;
	int32 SwingViewerAngle = 0; // 0 side, 1 pitcher, 2 behind catcher, 3 overhead
	float SwingViewerEndT() const;
	void SwingViewerPrev();
	void SwingViewerNext();
	int32 ExitsArrived = 0;
	int32 ExitsCut = 0;
	int32 ExitsRejoined = 0;
	int32 ThrowsShown = 0;
	/** Figure-frames drawn mirrored (a left-hander pitching, throwing or batting). */
	int32 MirroredFrames = 0;
	int32 ThrowsMissed = 0;
};
