// Builds and checks the game's physical sounds outside Unreal (docs/sound.md).
//   client/Tools/sound/build.sh           compile, run the checks, write the listening set
//   sound_tool check                       the checks only (exit 1 on a failure)
//   sound_tool preview <dir>               WAV files of each sound across its range
//   sound_tool kit-preview <kit> <dir>     the recorded kit (make_kit.py) as the game plays it
#include "../../Source/BaseballClient/BbSoundSynth.h"

#include <cstdio>
#include <string>

using namespace BbSound;

static void WriteWav(const std::string& Path, const std::vector<float>& S, int Rate = SampleRate)
{
	const std::vector<int16_t> P = ToPcm16(S);
	FILE* F = std::fopen(Path.c_str(), "wb");
	if (!F) { std::fprintf(stderr, "cannot write %s\n", Path.c_str()); return; }
	auto W32 = [&](uint32_t V) { std::fwrite(&V, 4, 1, F); };
	auto W16 = [&](uint16_t V) { std::fwrite(&V, 2, 1, F); };
	const uint32_t Bytes = (uint32_t)(P.size() * 2);
	std::fwrite("RIFF", 1, 4, F); W32(36 + Bytes); std::fwrite("WAVEfmt ", 1, 8, F);
	W32(16); W16(1); W16(1); W32((uint32_t)Rate); W32((uint32_t)Rate * 2); W16(2); W16(16);
	std::fwrite("data", 1, 4, F); W32(Bytes); std::fwrite(P.data(), 2, P.size(), F);
	std::fclose(F);
}

static double Rms(const std::vector<float>& S)
{
	double E = 0.0;
	for (float V : S) E += (double)V * V;
	return std::sqrt(E / S.size());
}

/** Energy share in [Lo, Hi] Hz, by a direct transform on a 1 Hz-step grid of bins (slow but plain). */
static double BandShare(const std::vector<float>& S, double Lo, double Hi, double MaxHz = 8000.0)
{
	double In = 0.0, All = 0.0;
	for (double F = 40.0; F <= MaxHz; F += 20.0)
	{
		double Re = 0.0, Im = 0.0;
		for (size_t I = 0; I < S.size(); ++I)
		{
			const double A = 2.0 * Pi * F * I / SampleRate;
			Re += S[I] * std::cos(A); Im += S[I] * std::sin(A);
		}
		const double P = Re * Re + Im * Im;
		All += P;
		if (F >= Lo && F <= Hi) In += P;
	}
	return In / All;
}

static int Failures = 0;
static void Check(bool Ok, const char* What, double A = 0.0, double B = 0.0)
{
	std::printf("%s  %s  (%.4g, %.4g)\n", Ok ? "ok  " : "FAIL", What, A, B);
	if (!Ok) ++Failures;
}

static bool Sane(const std::vector<float>& S)
{
	float M = 0.f;
	for (float V : S) { if (!std::isfinite(V)) return false; M = std::max(M, std::fabs(V)); }
	return M > 0.001f && M <= 0.95f;
}

static int RunChecks()
{
	// The bending modes' nodes bracket the sweet zone Russell measured on a wood bat: 5–7 in
	// (12.7–17.8 cm) from the barrel end, between the nodes of the first two modes (Acoustics
	// Today, Winter 2017, Fig. 4). A 34 in (0.864 m) bat.
	const double L = 0.864, N1 = FirstNode(0, L), N2 = FirstNode(1, L);
	Check(N2 < 0.127 && N1 > 0.178, "sweet zone 12.7-17.8 cm lies between the 2nd and 1st mode nodes", N2, N1);
	Check(std::fabs(N1 - 0.165) < 0.035, "1st mode node near Russell's 6.5 in (16.5 cm) from the end", N1, 0.165);
	// A sweet-spot hit rings the bending modes less than a hit off the end or in on the hands.
	FBatHit Sweet; Sweet.ExitMps = 45; Sweet.PitchMps = 40; Sweet.FromTipM = 0.15; Sweet.LengthM = L;
	FBatHit Jam = Sweet; Jam.FromTipM = 0.40; Jam.ExitMps = 30;
	FBatHit End = Sweet; End.FromTipM = 0.03; End.ExitMps = 33;
	const auto S = BatHit(Sweet), J = BatHit(Jam), E = BatHit(End);
	const double BS = BandShare(S, 100, 700), BJ = BandShare(J, 100, 700), BE = BandShare(E, 100, 700);
	Check(BS < 0.5 * BJ && BS < 0.5 * BE, "bending-mode band (100-700 Hz) share: sweet < half of jammed and end", BS, std::min(BJ, BE));
	Check(BandShare(S, 1500, 6000) > BandShare(J, 1500, 6000), "sweet hit is the brighter (1.5-6 kHz share)", BandShare(S, 1500, 6000), BandShare(J, 1500, 6000));
	// Louder the harder: peak rises with exit speed at the same spot.
	FBatHit Soft = Sweet; Soft.ExitMps = 20; Soft.PitchMps = 30;
	Check(Rms(BatHit(Soft)) < Rms(S), "a soft hit is quieter than a hard one", Rms(BatHit(Soft)), Rms(S));
	FBatHit Tip = Sweet; Tip.bTip = true;
	Check(Rms(BatHit(Tip)) < 0.5 * Rms(S), "a foul tip is much quieter than a hit", Rms(BatHit(Tip)), Rms(S));
	// Gloves: a fastball into the mitt is louder and brighter than a slow ball.
	FCatch Fast{ 40.0, true, 3 }, Slow{ 30.0, true, 3 }, Glove{ 30.0, false, 3 };
	const auto CF = Catch(Fast), CS = Catch(Slow), CG = Catch(Glove);
	Check(Rms(CF) > Rms(CS), "mitt: 40 m/s louder than 30 m/s", Rms(CF), Rms(CS));
	Check(BandShare(CF, 2500, 5000) > BandShare(CS, 2500, 5000), "mitt: the fast pitch pops (2.5-5 kHz share)", BandShare(CF, 2500, 5000), BandShare(CS, 2500, 5000));
	Check(Rms(CG) < Rms(CS), "a fielder's glove is quieter than the mitt at the same speed", Rms(CG), Rms(CS));
	// Every sound is finite, audible and below clipping; the same seed gives the same sound.
	bool AllSane = Sane(S) && Sane(J) && Sane(E) && Sane(CF) && Sane(CG);
	for (int Sf = 0; Sf < 3; ++Sf) AllSane = AllSane && Sane(Bounce(FBounce{ 25.0, Sf, 5 }));
	AllSane = AllSane && Sane(Slide(FSlide{ 7.5, 0.7, 9 }));
	Check(AllSane, "all sounds finite, audible, peak <= 0.95");
	Check(BatHit(Sweet) == S, "same seed, same sound (replays)");
	// The WAV reader reads back what was written, at 16 bits.
	WriteWav("/tmp/bb_sound_check.wav", CF);
	FILE* F = std::fopen("/tmp/bb_sound_check.wav", "rb");
	std::vector<uint8_t> Bytes;
	if (F) { int C; while ((C = std::fgetc(F)) != EOF) Bytes.push_back((uint8_t)C); std::fclose(F); }
	const FClip Clip = ReadWav(Bytes.data(), Bytes.size());
	double MaxErr = Clip.Valid() && Clip.Samples.size() == CF.size() ? 0.0 : 1.0;
	for (size_t I = 0; MaxErr < 1.0 && I < CF.size(); ++I) MaxErr = std::max(MaxErr, (double)std::fabs(Clip.Samples[I] - CF[I]));
	Check(Clip.Rate == SampleRate && MaxErr < 1.0 / 16000.0, "WAV round trip within 16-bit step", (double)Clip.Rate, MaxErr);
	Check(!ReadWav(Bytes.data(), 20).Valid(), "a cut-off WAV reads as no clip");
	std::printf("%d failure(s)\n", Failures);
	return Failures ? 1 : 0;
}

static void Preview(const std::string& Dir)
{
	auto Name = [&](const char* Fmt, double A, double B = 0) { char Buf[160]; std::snprintf(Buf, sizeof Buf, Fmt, A, B); return Dir + "/" + Buf; };
	// The bat: a hard line drive off the sweet spot, softer contact, off the end, jammed, a tip.
	const struct { const char* Tag; double Exit, Pitch, FromTip; bool bTip; } Bats[] = {
		{ "bat_1_barrel_105mph", 47.0, 40.0, 0.15, false }, { "bat_2_barrel_90mph", 40.0, 40.0, 0.15, false },
		{ "bat_3_barrel_70mph", 31.0, 38.0, 0.17, false }, { "bat_4_end_of_bat_75mph", 33.5, 40.0, 0.04, false },
		{ "bat_5_jammed_65mph", 29.0, 40.0, 0.38, false }, { "bat_6_handle_50mph", 22.0, 40.0, 0.50, false },
		{ "bat_7_bunt_30mph", 13.0, 38.0, 0.20, false }, { "bat_8_foul_tip", 40.0, 40.0, 0.15, true } };
	for (const auto& B : Bats)
	{
		FBatHit H; H.ExitMps = B.Exit; H.PitchMps = B.Pitch; H.FromTipM = B.FromTip; H.bTip = B.bTip; H.Seed = 11;
		WriteWav(Dir + "/" + B.Tag + ".wav", BatHit(H));
	}
	const double Pitches[] = { 43.0, 38.0, 33.0, 28.0 }; // about 96, 85, 74, 63 mph at the mitt
	for (double V : Pitches) WriteWav(Name("mitt_%.0fmph.wav", V / 0.44704), Catch(FCatch{ V, true, 21 }));
	const double Balls[] = { 35.0, 25.0, 15.0 };
	for (double V : Balls) WriteWav(Name("glove_%.0fmph.wav", V / 0.44704), Catch(FCatch{ V, false, 31 }));
	const char* Surf[] = { "grass", "dirt", "wall" };
	for (int Sf = 0; Sf < 3; ++Sf) WriteWav(Dir + "/bounce_" + Surf[Sf] + "_55mph.wav", Bounce(FBounce{ 24.5, Sf, 41 }));
	WriteWav(Dir + "/bounce_grass_25mph.wav", Bounce(FBounce{ 11.0, 0, 42 }));
	WriteWav(Dir + "/slide_fast.wav", Slide(FSlide{ 8.0, 0.75, 51 }));
	WriteWav(Dir + "/slide_slow.wav", Slide(FSlide{ 6.0, 0.55, 52 }));
	// A pitch in play heard as a sequence: crack, the ball on the dirt, into the glove.
	std::vector<float> Seq = Silence(2.0);
	auto Put = [&](const std::vector<float>& S, double At) { for (size_t I = 0; I < S.size() && (size_t)(At * SampleRate) + I < Seq.size(); ++I) Seq[(size_t)(At * SampleRate) + I] += S[I]; };
	FBatHit H; H.ExitMps = 42; H.PitchMps = 40; H.FromTipM = 0.16; H.Seed = 61;
	Put(BatHit(H), 0.2); Put(Bounce(FBounce{ 30.0, 1, 62 }), 0.62); Put(Bounce(FBounce{ 22.0, 1, 63 }), 0.95); Put(Catch(FCatch{ 18.0, false, 64 }), 1.30);
	Normalize(Seq, 0.9);
	WriteWav(Dir + "/sequence_ground_ball.wav", Seq);
	std::printf("wrote the listening set to %s\n", Dir.c_str());
}

static FClip ReadFile(const std::string& Path)
{
	FILE* F = std::fopen(Path.c_str(), "rb");
	std::vector<uint8_t> Bytes;
	if (F) { int C; while ((C = std::fgetc(F)) != EOF) Bytes.push_back((uint8_t)C); std::fclose(F); }
	return Bytes.empty() ? FClip() : ReadWav(Bytes.data(), Bytes.size());
}

/** Takes of one recording in the kit: name_1.wav, name_2.wav, ... */
static std::vector<FClip> Takes(const std::string& Kit, const std::string& Name)
{
	std::vector<FClip> Out;
	for (int I = 1; I < 100; ++I)
	{
		FClip C = ReadFile(Kit + "/sfx/" + Name + "_" + std::to_string(I) + ".wav");
		if (!C.Valid()) break;
		Out.push_back(std::move(C));
	}
	return Out;
}

/** As the client plays a take (UBbAudio::PlayClip): picked by seed, scaled by the physics'
 *  loudness, its pitch moved up to 3% (here by resampling). */
static std::vector<float> AsPlayed(const std::vector<FClip>& Set, uint64_t Seed, double Gain)
{
	if (Set.empty()) return {};
	const FClip& C = Set[Seed % Set.size()];
	const double Pitch = 1.0 + 0.03 * ((int)((Seed >> 8) % 201) - 100) / 100.0;
	const double Step = Pitch * C.Rate / SampleRate;
	std::vector<float> Out;
	for (double P = 0.0; P + 1.0 < C.Samples.size(); P += Step)
	{
		const size_t I = (size_t)P;
		const double F = P - I;
		Out.push_back((float)(Gain * (C.Samples[I] * (1.0 - F) + C.Samples[I + 1] * F)));
	}
	return Out;
}

/** The kit as the game would play it: the bat across speeds and places on the bat, the mitt
 *  and gloves across speeds, and two plays heard from pitch to catch. */
static void KitPreview(const std::string& Kit, const std::string& Dir)
{
	const auto Sweet = Takes(Kit, "bat_sweet"), Off = Takes(Kit, "bat_off"), Mitt = Takes(Kit, "mitt"), Glove = Takes(Kit, "glove");
	std::printf("kit: %zu sweet, %zu off-centre bat takes; %zu mitt, %zu glove takes\n", Sweet.size(), Off.size(), Mitt.size(), Glove.size());
	if (Sweet.empty() || Mitt.empty()) { std::printf("no kit at %s (run make_kit.py)\n", Kit.c_str()); return; }
	auto Bat = [&](double Exit, double Pitch, double FromTip, uint64_t Seed)
	{
		const bool bOff = BatRing(FromTip, 0.864) > 0.5 && !Off.empty();
		return AsPlayed(bOff ? Off : Sweet, Seed, BatGain(Exit, Pitch, false));
	};
	const struct { const char* Tag; double Exit, Pitch, FromTip; } Bats[] = {
		{ "bat_1_barrel_105mph", 47.0, 40.0, 0.15 }, { "bat_2_barrel_90mph", 40.0, 40.0, 0.15 }, { "bat_3_barrel_70mph", 31.0, 38.0, 0.17 },
		{ "bat_4_end_of_bat_75mph", 33.5, 40.0, 0.04 }, { "bat_5_jammed_65mph", 29.0, 40.0, 0.38 }, { "bat_7_bunt_30mph", 13.0, 38.0, 0.20 } };
	for (const auto& B : Bats) WriteWav(Dir + "/" + B.Tag + ".wav", Bat(B.Exit, B.Pitch, B.FromTip, 1234567));
	for (double V : { 43.0, 38.0, 33.0 })
	{
		char N[64]; std::snprintf(N, sizeof N, "/mitt_%.0fmph.wav", V / 0.44704);
		WriteWav(Dir + N, AsPlayed(Mitt, 777, CatchGain(V, true)));
	}
	char N[64]; std::snprintf(N, sizeof N, "/glove_%.0fmph.wav", 25.0 / 0.44704);
	WriteWav(Dir + N, AsPlayed(Glove, 888, CatchGain(25.0, false)));
	// Plays: a fastball taken (mitt), then a hard grounder to short and the throw to first.
	std::vector<float> Seq = Silence(4.0);
	auto Put = [&](const std::vector<float>& S, double At) { for (size_t I = 0; I < S.size() && (size_t)(At * SampleRate) + I < Seq.size(); ++I) Seq[(size_t)(At * SampleRate) + I] += S[I]; };
	Put(AsPlayed(Mitt, 31, CatchGain(41.0, true)), 0.3);
	Put(Bat(43.0, 40.0, 0.16, 61), 1.5);
	Put(Bounce(FBounce{ 30.0, 1, 62 }), 1.80); Put(Bounce(FBounce{ 24.0, 0, 63 }), 2.05);
	Put(AsPlayed(Glove, 64, CatchGain(22.0, false)), 2.35);
	Put(AsPlayed(Glove, 65, CatchGain(36.0, false)), 3.45);
	WriteWav(Dir + "/sequence_pitch_then_grounder.wav", Seq);
	std::printf("wrote the kit listening set to %s\n", Dir.c_str());
}

int main(int Argc, char** Argv)
{
	const std::string Cmd = Argc > 1 ? Argv[1] : "check";
	if (Cmd == "preview") { Preview(Argc > 2 ? Argv[2] : "."); return 0; }
	if (Cmd == "kit-preview") { KitPreview(Argc > 2 ? Argv[2] : "client/Sounds", Argc > 3 ? Argv[3] : "."); return 0; }
	return RunChecks();
}
