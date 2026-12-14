#pragma once

#include "bb_ffi.h"

// Play time, relative to the pitcher's release. The next pitch can be ready
// before the catcher has even received this one.
struct FBbPitchReturnTiming
{
	float Rise = 0.f;
	float ThrowStart = 0.f;
	float Release = -1.f;
	float Flight = 0.f;
	float Done = 0.f;

	static bool Eligible(const BbPlayInfo& Info, const BbPlayInfo& Before, bool HasThrows)
	{
		return Info.contact_s < 0.f && Info.pitch_call >= 1 && Info.pitch_call <= 3
			&& (Info.balls || Info.strikes) && !Info.n_calls && Before.bases == Info.bases && !HasThrows;
	}

	void Plan(float Mitt, float RiseS, float ThrowReleaseS, float FlightS, float GloveInS)
	{
		Rise = Mitt + 0.20f; // Secure the pitch before he comes out of his crouch.
		ThrowStart = Rise + RiseS;
		Release = ThrowStart + ThrowReleaseS;
		Flight = FlightS;
		Done = Release + Flight + GloveInS;
	}

	// In live play the reset can finish a runner's recorded shuffle. Replays
	// have no reset, so they need the whole recording as well as the return.
	float ResetAt(float PlayEnd, bool Replay) const
	{
		return Release >= 0.f && (!Replay || Done > PlayEnd) ? Done : PlayEnd;
	}
};
