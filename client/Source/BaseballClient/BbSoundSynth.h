// The game's physical sounds, made from the play's own speeds and places (owner ruling Q123,
// 2026-12-09; docs/sound.md). Engine-free C++ (the standard library only), so it is built and
// tested outside Unreal: client/Tools/sound/ writes listening samples and checks it.
//
// Every function returns mono samples at SampleRate, peak at most about 0.9 at full loudness.
// Noise comes from a small seeded generator: the same play gives the same sound on a replay.
// This is presentation only: nothing here feeds back to the sim (PLAN §12).
#pragma once

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <string_view>
#include <vector>

namespace BbSound
{
	constexpr int SampleRate = 48000;
	constexpr double Pi = 3.14159265358979323846;

	/** Seeded noise in [-1, 1] (xorshift64*). */
	struct FNoise
	{
		uint64_t S;
		explicit FNoise(uint64_t Seed) : S(Seed * 0x9E3779B97F4A7C15ull + 0x2545F4914F6CDD1Dull) { if (S == 0) S = 1; }
		double Next()
		{
			S ^= S >> 12; S ^= S << 25; S ^= S >> 27;
			const uint64_t R = S * 0x2545F4914F6CDD1Dull;
			return (double)(R >> 11) * (2.0 / 9007199254740992.0) - 1.0;
		}
	};

	/** RBJ biquad (band-pass with constant 0 dB peak, low-pass, high-pass). */
	struct FBiquad
	{
		double B0 = 1, B1 = 0, B2 = 0, A1 = 0, A2 = 0, X1 = 0, X2 = 0, Y1 = 0, Y2 = 0;
		enum EKind { BandPass, LowPass, HighPass };
		FBiquad(EKind Kind, double Hz, double Q)
		{
			const double W = 2.0 * Pi * std::min(Hz, 0.45 * SampleRate) / SampleRate;
			const double Alpha = std::sin(W) / (2.0 * Q), C = std::cos(W), A0 = 1.0 + Alpha;
			if (Kind == BandPass) { B0 = Alpha; B1 = 0; B2 = -Alpha; }
			else if (Kind == LowPass) { B0 = (1 - C) / 2; B1 = 1 - C; B2 = (1 - C) / 2; }
			else { B0 = (1 + C) / 2; B1 = -(1 + C); B2 = (1 + C) / 2; }
			B0 /= A0; B1 /= A0; B2 /= A0; A1 = -2.0 * C / A0; A2 = (1.0 - Alpha) / A0;
		}
		double Step(double X)
		{
			const double Y = B0 * X + B1 * X1 + B2 * X2 - A1 * Y1 - A2 * Y2;
			X2 = X1; X1 = X; Y2 = Y1; Y1 = Y;
			return Y;
		}
	};

	inline std::vector<float> Silence(double Seconds) { return std::vector<float>((size_t)std::max(1.0, Seconds * SampleRate), 0.f); }

	/** Adds a decaying tone: Amp·e^(−t/Tau)·sin(2πf t + Phase), from StartS, with a short rise. */
	inline void AddMode(std::vector<float>& Out, double Hz, double TauS, double Amp, double StartS = 0.0, double Phase = 0.0, double RiseS = 0.0004)
	{
		const size_t From = (size_t)(StartS * SampleRate);
		for (size_t I = From; I < Out.size(); ++I)
		{
			const double T = (double)(I - From) / SampleRate;
			const double Env = std::exp(-T / TauS) * (RiseS > 0.0 ? std::min(1.0, T / RiseS) : 1.0);
			if (Env < 1e-5 && T > RiseS) break;
			Out[I] += (float)(Amp * Env * std::sin(2.0 * Pi * Hz * T + Phase));
		}
	}

	/** Adds filtered noise with an attack-then-exponential envelope. */
	inline void AddNoise(std::vector<float>& Out, FNoise& N, FBiquad F, double TauS, double Amp, double StartS = 0.0, double RiseS = 0.0005, int Passes = 1)
	{
		FBiquad F2 = F;
		const size_t From = (size_t)(StartS * SampleRate);
		for (size_t I = From; I < Out.size(); ++I)
		{
			const double T = (double)(I - From) / SampleRate;
			const double Env = std::exp(-T / TauS) * (RiseS > 0.0 ? std::min(1.0, T / RiseS) : 1.0);
			if (Env < 1e-5 && T > RiseS) break;
			double X = F.Step(N.Next());
			if (Passes > 1) X = F2.Step(X);
			Out[I] += (float)(Amp * Env * X);
		}
	}

	/** Scales so the peak is Peak (nothing if silent). */
	inline void Normalize(std::vector<float>& Out, double Peak)
	{
		float M = 0.f;
		for (float S : Out) M = std::max(M, std::fabs(S));
		if (M > 0.f) for (float& S : Out) S = (float)(S * Peak / M);
	}

	/** Loudness from 0 to 1 for a speed: (V/VFull)^Power, at most 1. */
	inline double Loud(double V, double VFull, double Power) { return std::min(1.0, std::pow(std::max(0.0, V) / VFull, Power)); }

	// ---- The bat -----------------------------------------------------------------------------

	/** A wood bat's bending modes [E]: Russell (Acoustics Today, Winter 2017) gives the first at
	 *  80–215 Hz (about 150–170 Hz for a wood bat) and the second at 350–750 Hz; the third and
	 *  fourth are set near the uniform beam's ratios. Decay times are guesses for a bat held in
	 *  two hands, set by ear. */
	constexpr double BendHz[4] = { 165.0, 560.0, 1150.0, 1850.0 };
	constexpr double BendTauS[4] = { 0.110, 0.055, 0.030, 0.018 };
	constexpr double BendGain[4] = { 1.0, 0.9, 0.6, 0.4 };
	/** βL of a free–free uniform beam's first four bending modes. */
	constexpr double BetaL[4] = { 4.73004, 7.85320, 10.99561, 14.13717 };

	/** Bending mode N's shape (free–free uniform beam) at Dist from the barrel end of a bat of
	 *  length LengthM, scaled to 1 at the end. Its zeros are the nodes: an impact there does
	 *  not set that mode ringing. */
	inline double ModeShape(int N, double DistM, double LengthM)
	{
		const double B = BetaL[N] / LengthM, X = B * std::clamp(DistM, 0.0, LengthM), BL = BetaL[N];
		const double Sigma = (std::cosh(BL) - std::cos(BL)) / (std::sinh(BL) - std::sin(BL));
		return 0.5 * (std::cosh(X) + std::cos(X) - Sigma * (std::sinh(X) + std::sin(X)));
	}

	/** The nodes of mode N nearest the barrel end, found on a fine grid (for checks). */
	inline double FirstNode(int N, double LengthM)
	{
		double Prev = ModeShape(N, 0.0, LengthM);
		for (int I = 1; I <= 4000; ++I)
		{
			const double D = LengthM * I / 4000.0, V = ModeShape(N, D, LengthM);
			if ((V > 0.0) != (Prev > 0.0)) return D;
			Prev = V;
		}
		return LengthM;
	}

	/** How hard bat and ball meet, roughly, m/s. */
	inline double BatMeet(double ExitMps, double PitchMps) { return ExitMps + 0.5 * PitchMps; }
	/** Loudness of the bat's sound, 0..1 (a foul tip is a quiet tick). */
	inline double BatGain(double ExitMps, double PitchMps, bool bTip) { return bTip ? 0.18 : 0.15 + 0.85 * Loud(BatMeet(ExitMps, PitchMps), 75.0, 1.6); }
	/** How much the bat rings for a hit at FromTipM, 0 in the sweet zone to 1 a hand's width
	 *  off: the larger of the first two bending modes' shapes there. */
	inline double BatRing(double FromTipM, double LengthM)
	{
		double Ring = 0.0;
		for (int M = 0; M < 2; ++M) Ring = std::max(Ring, std::fabs(ModeShape(M, FromTipM, LengthM)));
		return std::min(1.0, Ring / 0.6);
	}
	/** Loudness of a catch, a bounce, a slide, 0..1. */
	inline double CatchGain(double BallMps, bool bMitt) { return (bMitt ? 0.25 : 0.15) + (bMitt ? 0.75 : 0.55) * Loud(BallMps, 42.0, 1.4); }
	inline double BounceGain(double BallMps) { return 0.06 + 0.6 * Loud(BallMps, 40.0, 1.5); }
	inline double SlideGain(double RunMps) { return 0.2 + 0.6 * Loud(RunMps, 8.0, 1.2); }

	struct FBatHit
	{
		/** The ball's speed off the bat and the pitch's speed as it arrives, m/s. */
		double ExitMps = 40.0, PitchMps = 38.0;
		/** Where the ball met the bat: from the barrel end along the bat, m (the sweet spot is
		 *  0.15 m, bb_physics::bat::sweet_spot); and the bat's length. */
		double FromTipM = 0.15, LengthM = 0.86;
		/** A foul tip: the ball only grazed the bat. */
		bool bTip = false;
		uint64_t Seed = 1;
	};

	/** The bat meeting the ball. A hit in the sweet zone (between the nodes of the first two
	 *  bending modes, Russell 2017) sets the bat hardly ringing: what is heard is the impact
	 *  itself, the sharp "crack". Away from it, toward the hands or the end, the bending modes
	 *  ring: a duller, buzzing sound. Louder the harder the two meet. */
	inline std::vector<float> BatHit(const FBatHit& H)
	{
		std::vector<float> Out = Silence(H.bTip ? 0.12 : 0.40);
		FNoise N(H.Seed);
		const double Meet = BatMeet(H.ExitMps, H.PitchMps);
		const double Gain = BatGain(H.ExitMps, H.PitchMps, H.bTip);
		const double Ring = BatRing(H.FromTipM, H.LengthM);
		// The impact: a pressure pulse as long as the contact (about 0.7 ms), heard as a click,
		// and the wood's own short crack above 1.5 kHz. Crisper the harder and the sweeter.
		const double Crisp = (1.0 - 0.6 * Ring) * (0.4 + 0.6 * Loud(Meet, 75.0, 1.0));
		const double ContactS = 0.0007;
		for (size_t I = 0; I < (size_t)(ContactS * SampleRate); ++I)
		{
			const double P = (double)I / (ContactS * SampleRate);
			Out[I] += (float)(0.9 * std::sin(2.0 * Pi * P) * Crisp);
		}
		AddNoise(Out, N, FBiquad(FBiquad::BandPass, 2800.0, 0.9), H.bTip ? 0.004 : 0.008, 3.2 * Crisp, 0.0, 0.0003, 2);
		AddNoise(Out, N, FBiquad(FBiquad::BandPass, 5200.0, 1.2), 0.003, 1.6 * Crisp, 0.0, 0.0002, 1);
		AddMode(Out, 1900.0 + 300.0 * N.Next(), 0.010, 0.25 * Crisp, 0.0, 0.0, 0.0002);
		if (!H.bTip)
		{
			// The ball's own thud, under the crack.
			AddNoise(Out, N, FBiquad(FBiquad::LowPass, 700.0, 0.7), 0.012, 0.9 * (0.5 + 0.5 * Ring), 0.0, 0.0005, 2);
			// The bat's bending modes, each as strong as its shape at the impact point.
			for (int M = 0; M < 4; ++M)
			{
				const double A = BendGain[M] * std::fabs(ModeShape(M, H.FromTipM, H.LengthM));
				AddMode(Out, BendHz[M] * (1.0 + 0.01 * N.Next()), BendTauS[M], 0.55 * A, 0.0, Pi * 0.5 * N.Next(), 0.0008);
			}
		}
		Normalize(Out, 0.9 * Gain);
		return Out;
	}

	// ---- Gloves ------------------------------------------------------------------------------

	struct FCatch
	{
		/** The ball's speed into the glove, m/s. */
		double BallMps = 38.0;
		/** The catcher's mitt (heavy padding, a deep pocket: the "pop") or a fielder's glove. */
		bool bMitt = true;
		uint64_t Seed = 1;
	};

	/** The ball into leather: a slap of the leather (a band of noise near 1–1.5 kHz), the pocket's
	 *  low thump, and on a fast ball into the mitt the sharp "pop". */
	inline std::vector<float> Catch(const FCatch& C)
	{
		std::vector<float> Out = Silence(0.22);
		FNoise N(C.Seed);
		const double Fast = Loud(C.BallMps, 42.0, 2.0); // 0 slow toss .. 1 a 94 mph fastball
		const double Gain = CatchGain(C.BallMps, C.bMitt);
		const double Slap = C.bMitt ? 1300.0 : 950.0;
		AddNoise(Out, N, FBiquad(FBiquad::BandPass, Slap * (0.85 + 0.3 * Fast), 1.1), 0.006 + 0.006 * (1.0 - Fast), 2.6, 0.0, 0.0004, 2);
		if (C.bMitt) AddNoise(Out, N, FBiquad(FBiquad::BandPass, 3200.0, 1.5), 0.0025, 3.0 * Fast * Fast, 0.0, 0.0002, 2);
		AddMode(Out, C.bMitt ? 140.0 : 180.0, C.bMitt ? 0.030 : 0.020, 0.55, 0.0, 0.0, 0.0012);
		AddNoise(Out, N, FBiquad(FBiquad::LowPass, 450.0, 0.7), 0.020, 0.8, 0.0, 0.001, 2);
		Normalize(Out, 0.9 * Gain);
		return Out;
	}

	// ---- The ground and the wall -------------------------------------------------------------

	struct FBounce
	{
		/** The ball's speed into the ground or the wall, m/s. */
		double BallMps = 20.0;
		/** 0 grass, 1 dirt, 2 the padded wall. */
		int Surface = 0;
		uint64_t Seed = 1;
	};

	inline std::vector<float> Bounce(const FBounce& B)
	{
		std::vector<float> Out = Silence(B.Surface == 2 ? 0.30 : 0.15);
		FNoise N(B.Seed);
		const double Gain = BounceGain(B.BallMps);
		if (B.Surface == 2)
		{
			AddMode(Out, 85.0, 0.060, 1.0, 0.0, 0.0, 0.002);
			AddNoise(Out, N, FBiquad(FBiquad::LowPass, 500.0, 0.8), 0.040, 1.2, 0.0, 0.001, 2);
			AddNoise(Out, N, FBiquad(FBiquad::BandPass, 1800.0, 2.0), 0.015, 0.3, 0.0, 0.001, 1);
		}
		else
		{
			AddMode(Out, 120.0, 0.022, 0.8, 0.0, 0.0, 0.001);
			AddNoise(Out, N, FBiquad(FBiquad::LowPass, B.Surface == 1 ? 900.0 : 400.0, 0.7), 0.018, 1.0, 0.0, 0.0008, 2);
			if (B.Surface == 1) AddNoise(Out, N, FBiquad(FBiquad::BandPass, 2200.0, 0.8), 0.030, 0.5, 0.002, 0.004, 1);
		}
		Normalize(Out, 0.9 * Gain);
		return Out;
	}

	// ---- The slide ---------------------------------------------------------------------------

	struct FSlide
	{
		/** His speed as he goes down, m/s, and how long he slides, s. */
		double RunMps = 7.0, LengthS = 0.65;
		uint64_t Seed = 1;
	};

	/** A feet-first slide on the dirt: the body's thud as he goes down, then a scrape of dirt
	 *  (broad noise, crunching at random) fading as he slows, and the foot on the bag. */
	inline std::vector<float> Slide(const FSlide& S)
	{
		const double Len = std::clamp(S.LengthS, 0.2, 1.5);
		std::vector<float> Out = Silence(Len + 0.25);
		FNoise N(S.Seed);
		const double Gain = SlideGain(S.RunMps);
		AddMode(Out, 75.0, 0.060, 0.9, 0.0, 0.0, 0.004);
		AddNoise(Out, N, FBiquad(FBiquad::LowPass, 300.0, 0.7), 0.050, 0.8, 0.0, 0.003, 2);
		FBiquad Lo(FBiquad::LowPass, 3000.0, 0.7), Hi(FBiquad::HighPass, 250.0, 0.7), Grit(FBiquad::BandPass, 1500.0, 0.7);
		double Crunch = 0.0;
		const size_t End = (size_t)((Len + 0.05) * SampleRate);
		for (size_t I = 0; I < End && I < Out.size(); ++I)
		{
			const double T = (double)I / SampleRate;
			// Rises over 40 ms, then falls as his speed does (constant friction: linear).
			const double Env = std::min(1.0, T / 0.04) * std::max(0.0, 1.0 - T / Len);
			if (N.Next() > 0.996) Crunch = 1.0;
			Crunch *= 0.9985;
			const double X = Hi.Step(Lo.Step(N.Next())) * (0.55 + 0.45 * Crunch) + 0.6 * Grit.Step(N.Next()) * Crunch;
			Out[I] += (float)(0.9 * Env * X);
		}
		// The foot hits the bag as he stops.
		AddMode(Out, 110.0, 0.030, 0.5, Len - 0.05, 0.0, 0.002);
		AddNoise(Out, N, FBiquad(FBiquad::LowPass, 600.0, 0.7), 0.025, 0.6, Len - 0.05, 0.002, 2);
		Normalize(Out, 0.9 * Gain);
		return Out;
	}

	// ---- Recorded clips (the voices) ---------------------------------------------------------

	/** A clip read from a WAV file: mono samples and their rate. */
	struct FClip
	{
		std::vector<float> Samples;
		int Rate = 0;
		bool Valid() const { return Rate > 0 && !Samples.empty(); }
	};

	/** Reads a RIFF WAV held in memory: 16-bit or 24-bit PCM or 32-bit float, any rate, mono or
	 *  more channels (mixed down to mono). Anything else gives an empty clip. */
	inline FClip ReadWav(const uint8_t* Data, size_t Len)
	{
		FClip Clip;
		auto U16 = [&](size_t At) { return (uint32_t)Data[At] | ((uint32_t)Data[At + 1] << 8); };
		auto U32 = [&](size_t At) { return U16(At) | (U16(At + 2) << 16); };
		if (Len < 12 || std::string_view((const char*)Data, 4) != "RIFF" || std::string_view((const char*)Data + 8, 4) != "WAVE") return Clip;
		int Format = 0, Channels = 0, Bits = 0, Rate = 0;
		size_t At = 12;
		while (At + 8 <= Len)
		{
			const std::string_view Id((const char*)Data + At, 4);
			const size_t Size = U32(At + 4), Body = At + 8;
			if (Body + Size > Len && Id != "data") break;
			if (Id == "fmt " && Size >= 16)
			{
				Format = (int)U16(Body); Channels = (int)U16(Body + 2); Rate = (int)U32(Body + 4); Bits = (int)U16(Body + 14);
				if (Format == 0xFFFE && Size >= 26) Format = (int)U16(Body + 24); // WAVE_FORMAT_EXTENSIBLE: the sub-format's tag
			}
			else if (Id == "data" && Channels > 0 && Rate > 0)
			{
				const size_t Bytes = std::min(Size, Len - Body);
				const int Width = Bits / 8;
				if (!((Format == 1 && (Bits == 16 || Bits == 24)) || (Format == 3 && Bits == 32))) return Clip;
				const size_t Frames = Bytes / (size_t)(Width * Channels);
				Clip.Samples.resize(Frames);
				for (size_t F = 0; F < Frames; ++F)
				{
					double Sum = 0.0;
					for (int C = 0; C < Channels; ++C)
					{
						const uint8_t* P = Data + Body + (F * Channels + C) * Width;
						if (Format == 3) { float V; uint32_t W = (uint32_t)P[0] | ((uint32_t)P[1] << 8) | ((uint32_t)P[2] << 16) | ((uint32_t)P[3] << 24); std::memcpy(&V, &W, 4); Sum += V; }
						else if (Bits == 16) Sum += (int16_t)(P[0] | (P[1] << 8)) / 32768.0;
						else Sum += (double)((int32_t)(((uint32_t)P[0] << 8) | ((uint32_t)P[1] << 16) | ((uint32_t)P[2] << 24)) >> 8) / 8388608.0;
					}
					Clip.Samples[F] = (float)(Sum / Channels);
				}
				Clip.Rate = Rate;
				return Clip;
			}
			At = Body + Size + (Size & 1);
		}
		return Clip;
	}

	/** 16-bit PCM, clipped to the range. */
	inline std::vector<int16_t> ToPcm16(const std::vector<float>& In)
	{
		std::vector<int16_t> Out(In.size());
		for (size_t I = 0; I < In.size(); ++I) Out[I] = (int16_t)std::lround(std::clamp(In[I], -1.f, 1.f) * 32767.f);
		return Out;
	}
}
