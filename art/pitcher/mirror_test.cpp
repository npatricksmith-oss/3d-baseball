// Mirror test for BbBase::Retarget (review of PR 7, P1-2). A left-handed pitcher is drawn from
// the right-handed motion seen in a mirror (BbBase::Mirror, as the client's follower does it).
// For every sampled preview pose this retargets the pose and its mirror and checks that each
// joint of one is the mirror of its partner on the other side: the point, and the turn through
// a 10 cm probe along each axis. The bind pose is symmetric, so any difference is a bug in the
// retarget. It cannot tell which side is wrong; the grip check (grip.py) says that. It also
// writes both retargets to {wind,set}.{rh,lh}.bin for grip.py.
// Built and run by mirror_test.py after sample.py has written out/pitcher/{wind,set}.pose.
#include "shim.h"
#include "BbBaseRetarget.inl"
#include <cstdio>
#include <string>
using namespace BbBase;

int main()
{
	FVector B[Count];
	std::ifstream in("bind.txt");
	for (auto &b : B)
		if (!(in >> b.X >> b.Y >> b.Z)) return 2;
	// The bind itself must be a mirror image, or the test below proves nothing.
	auto Partner = [](int I) { return I < 10 ? I : I < 22 ? I + 12 : I - 12; };
	auto Flip = [](FVector V) { return FVector(-V.X, V.Y, V.Z); };
	for (int I = 0; I < Count; ++I)
		if ((B[Partner(I)] - Flip(B[I])).Size() > 1e-9) return std::printf("bind not symmetric at %d\n", I), 2;
	const char *Names[Count] = {"root", "pelvis", "spine_01", "spine_02", "spine_03", "spine_04", "spine_05",
	                            "neck_01", "neck_02", "head", "clavicle_l", "upperarm_l", "lowerarm_l", "hand_l",
	                            "thigh_l", "calf_l", "foot_l", "elbow_l", "knee_l", "grip_l", "curl_l", "thumb_l",
	                            "clavicle_r", "upperarm_r", "lowerarm_r", "hand_r", "thigh_r", "calf_r", "foot_r",
	                            "elbow_r", "knee_r", "grip_r", "curl_r", "thumb_r"};
	double PointErr[Count] = {}, TurnErr[Count] = {};
	int Poses = 0;
	for (std::string Name : {"wind", "set"})
	{
		std::ifstream File(Name + ".pose", std::ios::binary);
		// Both retargets, as wind.bin is laid out, for grip.py's left-handed check.
		std::ofstream Right(Name + ".rh.bin", std::ios::binary), Left(Name + ".lh.bin", std::ios::binary);
		auto Write = [](std::ofstream &Out, const Joint *Js) {
			for (int I = 0; I < Count; ++I)
				for (double X : {Js[I].P.X, Js[I].P.Y, Js[I].P.Z, Js[I].R.v.X, Js[I].R.v.Y, Js[I].R.v.Z, Js[I].R.w})
					Out.write((const char *)&X, sizeof X);
		};
		Pose S;
		while (File.read((char *)&S, sizeof S))
		{
			++Poses;
			Joint J[Count], K[Count];
			Retarget(B, S, J);
			Retarget(B, Mirror(S), K);
			Write(Right, J);
			Write(Left, K);
			for (int I = 0; I < Count; ++I)
			{
				const Joint &M = K[Partner(I)];
				PointErr[I] = std::max(PointErr[I], (M.P - Flip(J[I].P)).Size());
				const FQuat R = MirrorX(J[I].R);
				for (FVector Probe : {FVector(10, 0, 0), FVector(0, 10, 0), FVector(0, 0, 10)})
					TurnErr[I] = std::max(TurnErr[I], (M.R.RotateVector(Probe) - R.RotateVector(Probe)).Size());
			}
		}
	}
	if (Poses == 0) return std::printf("no poses: run sample.py first\n"), 2;
	int Failed = 0;
	for (int I = 0; I < Count; ++I)
	{
		const bool Bad = PointErr[I] > 1e-6 || TurnErr[I] > 1e-6;
		Failed += Bad;
		std::printf("%-11s point %.7f cm  10 cm probe %.7f cm  %s\n", Names[I], PointErr[I], TurnErr[I],
		            Bad ? "FAIL" : "ok");
	}
	std::printf("%s: %d poses, %d of %d joints off their mirror\n", Failed ? "FAIL" : "PASS", Poses, Failed, Count);
	return Failed ? 1 : 0;
}
