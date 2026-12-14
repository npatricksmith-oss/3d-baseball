#pragma once

#include "bb_ffi.h"
#include <algorithm>
#include <cmath>

// Angular bounds relative to the ball. Keep the nearest outfielder fully in
// frame. When two fielders are neck and neck, make room for both so a change
// in distance order cannot swing the camera from one to the other.
struct FBbOutfieldView
{
	float Left = 0.f, Right = 0.f, Bottom = 0.f, Top = 0.f;

	template<typename OffsetFromBall>
	FBbOutfieldView(const BbFrame& Frame, const BbActor* Lead, OffsetFromBall Offset)
	{
		auto Include = [&](const BbActor& A, float Weight)
		{
			const auto Delta = Offset(A);
			const float X = Delta.X * Weight, Y = Delta.Y * Weight;
			Left = std::min(Left, X);
			Right = std::max(Right, X);
			Bottom = std::min(Bottom, Y);
			Top = std::max(Top, Y);
		};
		if (Lead)
		{
			// On the throw in, only the ball and lead runner matter.
			Include(*Lead, 1.f);
			return;
		}

		struct FCandidate { const BbActor* Actor; float Distance; };
		FCandidate Fielders[BB_MAX_ACTORS];
		uint32_t Count = 0;
		float Nearest = 0.f;
		for (uint32_t I = 0; I < Frame.n_actors && I < BB_MAX_ACTORS; ++I)
		{
			const BbActor& A = Frame.actors[I];
			const int Pos = A.agent & 0xff;
			if (Pos >= 0x87 && Pos <= 0x89)
			{
				const float D = std::hypot(A.pos[0] - Frame.ball[0], A.pos[1] - Frame.ball[1]);
				Nearest = Count == 0 ? D : std::min(Nearest, D);
				Fielders[Count++] = { &A, D };
			}
		}
		// Fade the other fielders out over a second's run (8 m), reducing
		// that margin near the pickup so the shot settles on the fielder.
		const float Margin = std::min(8.f, 0.5f * Nearest);
		for (uint32_t I = 0; I < Count; ++I)
		{
			const float Gap = Fielders[I].Distance - Nearest;
			if (Gap == 0.f || Gap < Margin)
			{
				const float U = Gap == 0.f ? 0.f : Gap / Margin;
				Include(*Fielders[I].Actor, 1.f - U * U * (3.f - 2.f * U));
			}
		}
	}
};
