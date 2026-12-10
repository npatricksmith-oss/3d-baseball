#include "BbAudio.h"

#include "Components/AudioComponent.h"
#include "HAL/FileManager.h"
#include "Kismet/GameplayStatics.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Sound/SoundAttenuation.h"
#include "Sound/SoundWaveProcedural.h"

DEFINE_LOG_CATEGORY_STATIC(LogBbAudio, Log, All);

void UBbAudio::Init(const FString& Dir)
{
	// A large stadium: full loudness within 30 m of the sound, falling off naturally to 300 m,
	// and placed left or right of the camera.
	Attenuation = NewObject<USoundAttenuation>(this);
	FSoundAttenuationSettings& S = Attenuation->Attenuation;
	S.bAttenuate = true;
	S.bSpatialize = true;
	S.AttenuationShape = EAttenuationShape::Sphere;
	S.AttenuationShapeExtents = FVector(3000.f, 0.f, 0.f);
	S.FalloffDistance = 30000.f;
	S.DistanceAlgorithm = EAttenuationDistanceModel::NaturalSound;
	S.dBAttenuationAtMax = -24.f;

	Clips.Reset();
	TArray<FString> Files;
	IFileManager::Get().FindFilesRecursive(Files, *Dir, TEXT("*.wav"), true, false);
	for (const FString& File : Files)
	{
		TArray<uint8> Bytes;
		if (!FFileHelper::LoadFileToArray(Bytes, *File))
		{
			continue;
		}
		BbSound::FClip Clip = BbSound::ReadWav(Bytes.GetData(), Bytes.Num());
		if (!Clip.Valid())
		{
			UE_LOG(LogBbAudio, Warning, TEXT("BB_SOUND cannot read %s (16- or 24-bit PCM or 32-bit float WAV only)"), *File);
			continue;
		}
		// "umpire/strike_2.wav" is a second take of "umpire/strike".
		FString Name = File.RightChop(Dir.Len()).Replace(TEXT("\\"), TEXT("/"));
		Name.RemoveFromStart(TEXT("/"));
		Name.LeftChopInline(4); // ".wav"
		Name.ToLowerInline();
		int32 Under;
		if (Name.FindLastChar(TEXT('_'), Under) && Name.Mid(Under + 1).IsNumeric())
		{
			Name.LeftInline(Under);
		}
		Clips.FindOrAdd(Name).Add(MoveTemp(Clip));
	}
	UE_LOG(LogBbAudio, Display, TEXT("BB_SOUND %d recorded takes (%d names) from %s"), NumClips(), Clips.Num(), *Dir);
}

int32 UBbAudio::NumClips() const
{
	int32 N = 0;
	for (const TPair<FString, TArray<BbSound::FClip>>& P : Clips)
	{
		N += P.Value.Num();
	}
	return N;
}

void UBbAudio::Prune()
{
	const double Now = FPlatformTime::Seconds();
	for (int32 I = Playing.Num() - 1; I >= 0; --I)
	{
		UAudioComponent* C = Playing[I];
		// (Kept until its length has passed whatever IsPlaying says: a sound just started may
		// not show as playing yet.)
		if (!C || Now >= StopAt[I])
		{
			if (C)
			{
				C->Stop();
			}
			Playing.RemoveAt(I);
			StopAt.RemoveAt(I);
		}
	}
	while (Playing.Num() > MaxPlaying)
	{
		if (UAudioComponent* C = Playing[0])
		{
			C->Stop();
		}
		Playing.RemoveAt(0);
		StopAt.RemoveAt(0);
	}
}

void UBbAudio::PlayBetween(const TArray<FBbSoundCue>& Cues, float From, float To)
{
	for (const FBbSoundCue& Cue : Cues)
	{
		if (Cue.T > From && Cue.T <= To)
		{
			Play(Cue);
		}
	}
}

void UBbAudio::Play(const FBbSoundCue& Cue)
{
	using namespace BbSound;
	switch (Cue.Kind)
	{
	case EBbSound::Bat:
	{
		FBatHit H;
		H.ExitMps = Cue.A;
		H.PitchMps = Cue.B;
		H.FromTipM = Cue.C;
		H.LengthM = Cue.D > 0.5f ? Cue.D : 0.86;
		H.bTip = Cue.bFlag;
		H.Seed = Cue.Seed;
		// A recorded hit: the sweet-spot set where the bat hardly rings, the off-centre set
		// where it does; as loud as the two met.
		const float Gain = (float)BatGain(H.ExitMps, H.PitchMps, H.bTip);
		const TCHAR* Set = H.bTip ? TEXT("sfx/bat_tip") : BatRing(H.FromTipM, H.LengthM) > 0.5 ? TEXT("sfx/bat_off") : TEXT("sfx/bat_sweet");
		if (!PlayClip(Set, H.bTip ? FString() : FString(TEXT("sfx/bat_sweet")), Cue.Seed, Cue.At, Gain))
		{
			PlaySamples(BatHit(H), SampleRate, Cue.At, 1.f);
		}
		break;
	}
	case EBbSound::Mitt:
	case EBbSound::Glove:
	{
		const bool bMitt = Cue.Kind == EBbSound::Mitt;
		if (!PlayClip(bMitt ? TEXT("sfx/mitt") : TEXT("sfx/glove"), bMitt ? TEXT("sfx/glove") : TEXT("sfx/mitt"), Cue.Seed, Cue.At, (float)CatchGain(Cue.A, bMitt)))
		{
			PlaySamples(Catch(FCatch{ Cue.A, bMitt, Cue.Seed }), SampleRate, Cue.At, 1.f);
		}
		break;
	}
	case EBbSound::Bounce:
	{
		const TCHAR* Set = Cue.Surface == 2 ? TEXT("sfx/wall") : Cue.Surface == 1 ? TEXT("sfx/bounce_dirt") : TEXT("sfx/bounce_grass");
		if (!PlayClip(Set, FString(), Cue.Seed, Cue.At, (float)BounceGain(Cue.A)))
		{
			PlaySamples(Bounce(FBounce{ Cue.A, Cue.Surface, Cue.Seed }), SampleRate, Cue.At, 1.f);
		}
		break;
	}
	case EBbSound::Slide:
		if (!PlayClip(TEXT("sfx/slide"), FString(), Cue.Seed, Cue.At, (float)SlideGain(Cue.A)))
		{
			PlaySamples(Slide(FSlide{ Cue.A, Cue.B, Cue.Seed }), SampleRate, Cue.At, 1.f);
		}
		break;
	case EBbSound::Voice:
		PlayClip(Cue.Voice, Cue.Fallback, Cue.Seed, Cue.At, 1.f);
		break;
	}
}

bool UBbAudio::PlayClip(const FString& Name, const FString& Fallback, uint64 Seed, const FVector& At, float Gain)
{
	const TArray<BbSound::FClip>* Takes = Clips.Find(Name);
	if ((!Takes || Takes->Num() == 0) && !Fallback.IsEmpty())
	{
		Takes = Clips.Find(Fallback);
	}
	if (!Takes || Takes->Num() == 0)
	{
		return false;
	}
	const BbSound::FClip& Clip = (*Takes)[(int32)(Seed % (uint64)Takes->Num())];
	// A small change of pitch, so the same take twice is not the same sound (±3%).
	const float Pitch = 1.f + 0.03f * (float)((int32)((Seed >> 8) % 201) - 100) / 100.f;
	PlaySamples(Clip.Samples, Clip.Rate, At, Gain, Pitch);
	return true;
}

void UBbAudio::PlaySamples(const std::vector<float>& Samples, int32 Rate, const FVector& At, float Gain, float Pitch)
{
	UWorld* World = GetWorld() ? GetWorld() : (GetOuter() ? GetOuter()->GetWorld() : nullptr);
	if (!World || Samples.empty() || Rate <= 0 || Volume <= 0.f)
	{
		return;
	}
	USoundWaveProcedural* Wave = NewObject<USoundWaveProcedural>(this);
	Wave->SetSampleRate(Rate);
	Wave->NumChannels = 1;
	Wave->Duration = (float)Samples.size() / (float)Rate;
	Wave->bLooping = false;
	Wave->SoundGroup = SOUNDGROUP_Default;
	const std::vector<int16_t> Pcm = BbSound::ToPcm16(Samples);
	Wave->QueueAudio(reinterpret_cast<const uint8*>(Pcm.data()), (int32)(Pcm.size() * sizeof(int16_t)));
	UAudioComponent* C = UGameplayStatics::SpawnSoundAtLocation(World, Wave, At, FRotator::ZeroRotator, Volume * Gain, Pitch, 0.f, Attenuation, nullptr, true);
	if (C)
	{
		Playing.Add(C);
		StopAt.Add(FPlatformTime::Seconds() + Wave->Duration / FMath::Max(Pitch, 0.5f) + 0.1);
		Prune();
	}
}
