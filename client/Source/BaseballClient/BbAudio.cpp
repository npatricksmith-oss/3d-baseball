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
	UE_LOG(LogBbAudio, Display, TEXT("BB_SOUND %d voice clips (%d names) from %s"), NumClips(), Clips.Num(), *Dir);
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
		PlaySamples(BatHit(H), SampleRate, Cue.At, 1.f);
		break;
	}
	case EBbSound::Mitt:
	case EBbSound::Glove:
		PlaySamples(Catch(FCatch{ Cue.A, Cue.Kind == EBbSound::Mitt, Cue.Seed }), SampleRate, Cue.At, 1.f);
		break;
	case EBbSound::Bounce:
		PlaySamples(Bounce(FBounce{ Cue.A, Cue.Surface, Cue.Seed }), SampleRate, Cue.At, 1.f);
		break;
	case EBbSound::Slide:
		PlaySamples(Slide(FSlide{ Cue.A, Cue.B, Cue.Seed }), SampleRate, Cue.At, 1.f);
		break;
	case EBbSound::Voice:
	{
		const TArray<FClip>* Takes = Clips.Find(Cue.Voice);
		if (!Takes && !Cue.Fallback.IsEmpty())
		{
			Takes = Clips.Find(Cue.Fallback);
		}
		if (Takes && Takes->Num() > 0)
		{
			const FClip& Clip = (*Takes)[(int32)(Cue.Seed % (uint64)Takes->Num())];
			PlaySamples(Clip.Samples, Clip.Rate, Cue.At, 1.f);
		}
		break;
	}
	}
}

void UBbAudio::PlaySamples(const std::vector<float>& Samples, int32 Rate, const FVector& At, float Gain)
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
	UAudioComponent* C = UGameplayStatics::SpawnSoundAtLocation(World, Wave, At, FRotator::ZeroRotator, Volume * Gain, 1.f, 0.f, Attenuation, nullptr, true);
	if (C)
	{
		Playing.Add(C);
		StopAt.Add(FPlatformTime::Seconds() + Wave->Duration + 0.1);
		Prune();
	}
}
