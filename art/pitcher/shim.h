// Minimal vector API for compiling the actual delivery curves without UE.
#include <cmath>
#include <algorithm>
#include <vector>
#include <iostream>
#include <fstream>
using int32 = int;
template <class T> struct TArray : std::vector<T>
{
	int Num() const
	{
		return this->size();
	}
	void Add(T t)
	{
		this->push_back(t);
	}
};
struct FMath
{
	static double Atan2(double y, double x)
	{
		return atan2(y, x);
	}
	static double DegreesToRadians(double x)
	{
		return x * M_PI / 180.;
	}
	static double Cos(double x)
	{
		return cos(x);
	}
	static double Sin(double x)
	{
		return sin(x);
	}
	static double Abs(double x)
	{
		return fabs(x);
	}
	static double Sqrt(double x)
	{
		return sqrt(x);
	}
	static double Max(double a, double b)
	{
		return std::max(a, b);
	}
	static double Clamp(double x, double a, double b)
	{
		return std::clamp(x, a, b);
	}
	template <class T> static T Lerp(T a, T b, double t)
	{
		return a + (b - a) * t;
	}
};
struct FVector
{
	double X, Y, Z;
	FVector(double x = 0, double y = 0, double z = 0) : X(x), Y(y), Z(z)
	{
	}
	static const FVector ZeroVector;
	FVector operator+(FVector b) const
	{
		return {X + b.X, Y + b.Y, Z + b.Z};
	}
	FVector operator-(FVector b) const
	{
		return {X - b.X, Y - b.Y, Z - b.Z};
	}
	FVector operator*(double b) const
	{
		return {X * b, Y * b, Z * b};
	}
	FVector operator/(double b) const
	{
		return *this * (1 / b);
	}
	void operator/=(double b)
	{
		*this = *this / b;
	}
	void operator+=(FVector b)
	{
		*this = *this + b;
	}
	double operator|(FVector b) const
	{
		return X * b.X + Y * b.Y + Z * b.Z;
	}
	FVector operator^(FVector b) const
	{
		return {Y * b.Z - Z * b.Y, Z * b.X - X * b.Z, X * b.Y - Y * b.X};
	}
	double Size() const
	{
		return sqrt(*this | *this);
	}
	bool Normalize()
	{
		double l = Size();
		if (l < 1e-8) return false;
		*this /= l;
		return true;
	}
	FVector GetSafeNormal() const
	{
		FVector r = *this;
		r.Normalize();
		return r;
	}
	bool Equals(FVector b, double e) const
	{
		return (*this - b).Size() <= e;
	}
};
const FVector FVector::ZeroVector{};
struct FQuat
{
	FVector v;
	double w;
	static const FQuat Identity;
	FQuat() : w(1)
	{
	}
	FQuat(FVector a, double t) : v(a * sin(t / 2)), w(cos(t / 2))
	{
	}
	static FQuat make(FVector a, double s)
	{
		FQuat q;
		q.v = a;
		q.w = s;
		return q;
	}
	FQuat GetNormalized() const
	{
		double l = sqrt((v | v) + w * w);
		return make(v / l, w / l);
	}
	FQuat operator*(FQuat b) const
	{
		return make(b.v * w + v * b.w + (v ^ b.v), w * b.w - (v | b.v));
	}
	FVector RotateVector(FVector x) const
	{
		return x + (v ^ (x * w + (v ^ x))) * 2;
	}
	static FQuat Slerp(FQuat a, FQuat b, double t)
	{
		double c = (a.v | b.v) + a.w * b.w, u = 1 - t, z = t;
		if (fabs(c) < .9999)
		{
			double l = acos(fabs(c));
			u = sin(u * l) / sin(l);
			z = sin(z * l) / sin(l);
		}
		if (c < 0) z = -z;
		return make(a.v * u + b.v * z, a.w * u + b.w * z).GetNormalized();
	}
	static FQuat FindBetweenNormals(FVector a, FVector b)
	{
		if ((a | b) < -.999999)
			return FQuat((a ^ (fabs(a.X) < .7 ? FVector(1, 0, 0) : FVector(0, 1, 0))).GetSafeNormal(), M_PI);
		return make(a ^ b, 1 + (a | b)).GetNormalized();
	}
};
const FQuat FQuat::Identity{};
// The turn seen in a mirror across X (the client's follower has its own for FQuat).
inline FQuat MirrorX(FQuat q)
{
	return FQuat::make(FVector(q.v.X, -q.v.Y, -q.v.Z), q.w);
}
struct FBbSkeleton
{
	double upper, lower;
	double UpperArmCm() const
	{
		return upper;
	}
	double ArmCm() const
	{
		return upper + lower;
	}
	double AnkleCm() const
	{
		return 7.7;
	}
};
struct FBbMotionGround
{
	double Height(double, double y) const
	{
		return -std::max(0., y - 15.) / 12.;
	}
};
