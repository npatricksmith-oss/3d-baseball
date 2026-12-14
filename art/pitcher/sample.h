using namespace BbBase;
FQuat face(FVector y, FVector z)
{
	y.Normalize();
	z = (z - y * (z | y)).GetSafeNormal();
	FQuat q = FQuat::FindBetweenNormals({0, 1, 0}, y);
	auto up = q.RotateVector({0, 0, 1});
	return FQuat(y, atan2((up ^ z) | y, up | z)) * q;
}
int main()
{
	FVector B[Count];
	std::ifstream in("bind.txt");
	for (auto &b : B)
		if (!(in >> b.X >> b.Y >> b.Z)) return 1;
	const FVector grip(-1.70668, 2.61081, -11.52564);
	std::ofstream("grip.txt") << grip.X << " " << grip.Y << " " << grip.Z;
	std::vector<FVector> soles[2];
	std::ifstream supports("soles.txt");
	for (auto &sole : soles)
	{
		int count;
		if (!(supports >> count) || count <= 0) return 1;
		sole.resize(count);
		for (auto &v : sole)
			if (!(supports >> v.X >> v.Y >> v.Z)) return 1;
	}
	FTrack flex;
	flex(-.18f, 0, 0, 0)(-.08f, -9, 0, 0)(-.05f, -17, 0, 0)(-.03f, -36, 0, 0)(-.015f, -43, 0, 0)(
	    0.f, -30, 0, 0)(.02f, 7, 0, 0)(.045f, 33, 0, 0)(.09f, 17, 0, 0)(.20f, 6, 0, 0)(.38f, 0, 0, 0);
	const FBbSkeleton skel{(B[24] - B[23]).Size(), (B[25] - B[24]).Size()};
	for (bool wind : {false, true})
	{
		std::ofstream file(wind ? "wind.bin" : "set.bin", std::ios::binary);
		// The retarget inputs, for mirror_test.cpp (a raw BbBase::Pose per sample).
		std::ofstream poses(wind ? "wind.pose" : "set.pose", std::ios::binary);
		for (int i = wind ? -230 : -140; i <= 60; i++)
		{
			double t = i * .01;
			FBbStick s = BbMotion::Delivery(t, skel, {}, wind, 0., true);  // the BASE 05 tracks
			Pose m{};
			m.Pelvis = s.Pelvis;
			m.Hip = face(s.PelvisFwd, s.PelvisUp);
			m.Chest = face(s.ChestFwd, s.ChestUp);
			m.Head = face(s.HeadFwd, s.HeadUp);
			// BASE has longer legs than the reference mannequin. Use that extra
			// reach to rise over the drive foot and brace against the lead leg.
			const double tall = 1 - Smooth(-.84, -.4, t);
			m.Pelvis.Z += 3.6 * tall + 4.0 * Smooth(-.32, -.16, t) * (1 - Smooth(.23, .6, t));
			auto spine = m.Pelvis;
			for (int k = 1; k < 6; k++)
				spine += FQuat::Slerp(m.Hip, m.Chest, (k - 1) / 5.).RotateVector(B[k + 1] - B[k]);
			// The inspection mitt has a concrete pocket. Offset the two targets
			// before IK so the ball approaches its palm, then fade back to the live path.
			const double joined = 1 - Smooth(-.49, -.37, t);
			const double meet = 1 - Smooth(-.54, -.43, t);
			const double split = Smooth(-.55, -.47, t) * (1 - Smooth(-.47, -.38, t));
			// Tip the joined pocket forward as both hands drop. Rotate their
			// separation with the pocket to preserve the ball-to-leather gap.
			const FQuat tip = FQuat({0, 1, 0}, .19) * FQuat({1, 0, 0}, -.36 - .23 * Smooth(-.82, -.49, t));
			// Allow for the depth of the chest under the button placket.
			const double space = 1 - Smooth(-.50, -.406, t);
			s.Elbow[1] += FVector(-16., 4., 0) * space;
			s.Elbow[0] += FVector(5., 2., 0) * space;
			const auto nest =
			    s.Wrist[0] + B[11] - B[23] + tip.RotateVector(FVector(-11.5191, -10.9857, -.4616));
			s.Wrist[1] = FMath::Lerp(s.Wrist[1], nest, meet);
			s.Wrist[0] += FVector(.4, 4.6, 0) * joined + FVector(0, 8.5, 0) * split;
			s.Wrist[1] += FVector(.4, 4.6, 0) * meet - FVector(0, 1., 0) * split;
			for (auto &hand : s.Wrist)
				hand.Y += 6.5 * space;
			for (int k = 0; k < 2; k++)
			{
				int a = 10 + 12 * k;
				auto shoulder = m.Shoulder[k] = spine + m.Chest.RotateVector(B[a + 1] - B[6]);
				auto hip = m.Pelvis + m.Hip.RotateVector(B[a + 4] - B[1]);
				TwoBone(shoulder, shoulder + m.Chest.RotateVector(s.Wrist[k]), (B[a + 2] - B[a + 1]).Size(),
				        (B[a + 3] - B[a + 2]).Size(), m.Chest.RotateVector(s.Elbow[k]), m.Elbow[k],
				        m.Wrist[k]);
				TwoBone(hip, s.Ankle[k], (B[a + 5] - B[a + 4]).Size(), (B[a + 6] - B[a + 5]).Size(),
				        s.Knee[k], m.Knee[k], m.Ankle[k]);
				m.Foot[k] = face(s.Toe[k], {0, 0, 1});
				m.Grip[k] = k ? 1 - Smooth(0., .043, t) + .19 * Smooth(.06, .22, t)
				              : .65 * (1 - Smooth(-.56, -.43, t));
			}
			// The palm follows the elbow through layback and rolls over as the
			// arm decelerates. The glove turns toward the shoulder as it tucks.
			m.WristFlex[1] = FMath::DegreesToRadians(flex.At(t).X);
			m.Roll[1] =
			    .68 - .54 * Smooth(-.39, -.15, t) + 1.02 * Smooth(-.012, .07, t) - .93 * Smooth(.19, .5, t);
			m.Roll[0] = -.55 * Smooth(-.42, -.26, t) + .64 * Smooth(-.19, -.06, t);
			Joint J[Count];
			// Resolve the contact height before the last leg solve. Keep the drive
			// toe on the dirt until release, then let the rear foot come free.
			const FBbMotionGround ground;
			for (int pass = 0; pass < 3; pass++)
			{
				Retarget(B, m, J);
				for (int k = 0; k < 2; k++)
				{
					int a = 10 + k * 12;
					double gap = 1.e4;
					for (auto local : soles[k])
					{
						const auto pt = J[a + 6].P + J[a + 6].R.RotateVector(local);
						gap = std::min(gap, pt.Z - ground.Height(pt.X, pt.Y));
					}
					const double support = k && pass == 0 ? 1. - Smooth(.0, .04, t) : 0.;
					const double dz = gap < 0 ? -gap : -gap * support;
					if (std::abs(dz) < 1.e-5) continue;
					s.Ankle[k].Z += dz;
					TwoBone(J[a + 4].P, s.Ankle[k], (B[a + 5] - B[a + 4]).Size(),
					        (B[a + 6] - B[a + 5]).Size(), s.Knee[k], m.Knee[k], m.Ankle[k]);
				}
			}
			Retarget(B, m, J);
			poses.write((const char *)&m, sizeof m);
			// Aim local hand axes at the pocket; keep the grip and thumb in hand space.
			auto orient = [&](int hand, FVector dir, FVector ref, FVector aim, FVector pole) {
				auto z = aim.GetSafeNormal();
				auto q = FQuat::FindBetweenNormals(dir.GetSafeNormal(), z);
				auto x = q.RotateVector(ref);
				x = (x - z * (x | z)).GetSafeNormal();
				auto y = (pole - z * (pole | z)).GetSafeNormal();
				auto to = m.Chest * tip * FQuat(z, atan2((x ^ y) | z, x | y)) * q;
				auto delta = FQuat::make(J[hand].R.v * (-1), J[hand].R.w);
				auto corr = FQuat::Slerp(J[hand].R, to, joined) * delta;
				for (int id : {hand, hand + 6, hand + 7, hand + 8})
				{
					J[id].P = J[hand].P + corr.RotateVector(J[id].P - J[hand].P);
					J[id].R = corr * J[id].R;
				}
			};
			if (joined > 0)
			{
				orient(13, B[19] - B[13], B[21] - B[13], {-.56, .29, .78}, {.78, -.06, .60});
				orient(25, grip, B[33] - B[25], {4.2888, 6.3300, 9.1709}, {.3769, -.5383, .8779});
			}
			for (auto j : J)
				for (double x : {j.P.X, j.P.Y, j.P.Z, j.R.v.X, j.R.v.Y, j.R.v.Z, j.R.w})
					file.write((char *)&x, sizeof x);
		}
	}
}
