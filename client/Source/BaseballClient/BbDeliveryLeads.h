#pragma once

#include "bb_ffi.h"

// During the delivery only runners use negative timeline time. Keep the director's
// release frame intact for the camera, ball, bat and all other actors.
class FBbDeliveryLeads
{
public:
	template<typename SampleFrame>
	FBbDeliveryLeads(float PlayTime, bool bReset, uint16_t Batter, SampleFrame Sample)
		: BatterId(Batter)
	{
		if (!bReset && PlayTime < 0.f && Sample(PlayTime, Leads) && Leads.n_actors <= BB_MAX_ACTORS)
		{
			Count = Leads.n_actors;
		}
	}

	BbActor Actor(const BbActor& Original) const
	{
		if ((Original.agent & 0x80) == 0 && Original.agent != BatterId)
		{
			for (uint32_t I = 0; I < Count; ++I)
			{
				if (Leads.actors[I].agent == Original.agent)
				{
					return Leads.actors[I];
				}
			}
		}
		return Original;
	}

private:
	BbFrame Leads;
	uint16_t BatterId;
	uint32_t Count = 0;
};
