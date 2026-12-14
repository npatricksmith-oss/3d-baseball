// The game's sounds (docs/sound.md; owner ruling Q123, 2026-12-09). The physical sounds (bat,
// mitt, glove, bounce, slide) are real recordings where the kit has them (client/Sounds/sfx,
// chosen and made louder or softer by the play's physics), otherwise made in code from the
// play's speeds (BbSoundSynth.h); the voices (umpires, fielders) are WAV clips read from a folder outside the repository, and are
// silent when it has none. Presentation only: nothing here is known to the sim.
#pragma once

#include "CoreMinimal.h"
#include "UObject/Object.h"
#include "BbSoundSynth.h"
#include "BbAudio.generated.h"

class USoundAttenuation;
class UAudioComponent;

/** What a sound is. */
enum class EBbSound : uint8 { Bat, Mitt, Glove, Bounce, Slide, Voice };

/** One sound of a play: when (play time), where (Unreal frame, cm), what, and its inputs. */
struct FBbSoundCue
{
	float T = 0.f;
	EBbSound Kind = EBbSound::Voice;
	FVector At = FVector::ZeroVector;
	/** Bat: exit speed and pitch speed (m/s). Mitt, glove, bounce: the ball's speed (m/s).
	 *  Slide: run speed (m/s) and length (s). */
	float A = 0.f, B = 0.f;
	/** Bat: distance of the impact from the barrel end, m, and the bat's length, m. */
	float C = 0.f, D = 0.f;
	/** Bat: a foul tip. Bounce: 0 grass, 1 dirt, 2 the wall (in Surface). */
	bool bFlag = false;
	int32 Surface = 0;
	/** Voice: the clip's name (docs/sound.md §3), e.g. "umpire/strike", and the next to try if
	 *  that one is missing (e.g. "umpire/ball" for "umpire/ball_low"). */
	FString Voice, Fallback;
	uint64 Seed = 1;
};

UCLASS()
class UBbAudio : public UObject
{
	GENERATED_BODY()

public:
	/** Reads the recorded sounds and voice clips under Dir (docs/sound.md §1.1, §3); logs what it found. */
	void Init(const FString& Dir);
	/** Plays the cues whose time falls in (From, To]. */
	void PlayBetween(const TArray<FBbSoundCue>& Cues, float From, float To);
	/** Master volume, 0..1 (-BbVolume=). */
	float Volume = 1.f;
	/** How many recordings were found. */
	int32 NumClips() const;
	/** Stops each sound once its length has passed (a procedural wave may not end by itself)
	 *  and the oldest above MaxPlaying. Call every frame. */
	void Prune();
	int32 NumPlaying() const { return Playing.Num(); }
	static constexpr int32 MaxPlaying = 48;

private:
	void Play(const FBbSoundCue& Cue);
	/** Plays one take of the named recording (or of Fallback), picked by Seed; false if there
	 *  is none, and the sound is then made in code. */
	bool PlayClip(const FString& Name, const FString& Fallback, uint64 Seed, const FVector& At, float Gain);
	void PlaySamples(const std::vector<float>& Samples, int32 Rate, const FVector& At, float Gain, float Pitch = 1.f);
	/** Recordings by name ("sfx/bat_sweet", "umpire/strike"): each name may have several takes
	 *  (name.wav, name_1.wav, ...). */
	TMap<FString, TArray<BbSound::FClip>> Clips;
	UPROPERTY()
	TObjectPtr<USoundAttenuation> Attenuation;
	/** The sounds now playing, kept from the garbage collector until they end. */
	UPROPERTY()
	TArray<TObjectPtr<UAudioComponent>> Playing;
	/** When each of Playing is to stop (real time, s, FPlatformTime::Seconds). */
	TArray<double> StopAt;
};
