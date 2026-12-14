"""Rest-shape displacements in metres; no rig or topology changes."""
import numpy as np

# Normalized weights are centred on the measured 188 cm master.
# Stature adds length at the legs and trunk, not at the crown, hands or feet.
PROPORTIONS = {
    "Leg balance cm": (0.0, -5.0, 5.0),
    "Upper arm length cm": (0.0, -3.0, 3.0),
    "Forearm length cm": (0.0, -3.0, 3.0),
    "Trunk fullness": (0.0, -1.0, 1.0),
}

def smooth(a):
    a = np.clip(a, 0, 1)
    return a * a * (3 - 2 * a)

def offsets(positions, guides):
    p = np.atleast_2d(np.array(positions, dtype=float))
    z = p[:,2]
    x = np.abs(p[:,0])
    # Distal arms translate with their shoulder as stature/trunk proportions change.
    arm_mask = smooth((x-.19)/.13) * smooth((z-.78)/.13)
    za = z + (1.510-z)*arm_mask
    knots = [0., .12, .528, .976, 1.640, 1.880]
    def vertical(w):
        a = np.zeros_like(p)
        a[:,2] = np.interp(za, knots, w)
        return a
    # 1 cm of each output. Leg balance adds to the inseam, subtracts at the trunk.
    result = {
        "Height cm": vertical([0,0,.00265,.0056,.01,.01]),
        "Leg balance cm": vertical([0,0,.0048,.01,0,0]),
    }
    mirrored = p.copy()
    mirrored[:,0] = x
    a,b,c = [np.array(guides[k])/1000 for k in ("upperarm_l","lowerarm_l","hand_l")]
    for name, start,end in (("Upper arm length cm",a,b),("Forearm length cm",b,c)):
        direction = end-start
        length = np.linalg.norm(direction)
        direction /= length
        u = (mirrored-start) @ direction / length
        # Arm/thorax transition, then a constant translation beyond the segment.
        # The hand retains its own dimensions even on long/short arms.
        w = smooth((x-.19)/.11) * smooth((z-.78)/.13)
        v = (np.clip(u,0,1)*w*.01)[:,None]*direction
        v[:,0] *= np.where(p[:,0] < 0,-1,1)
        result[name] = v
    # Local circumference change alongside the older global adiposity shape.
    # Restrict it to the trunk, blending clear of elbows and distal limbs.
    t = smooth((z-.94)/.18) * smooth((1.43-z)/.16) * (1-smooth((x-.22)/.17))
    v = np.zeros_like(p)
    v[:,0] = p[:,0] * t * .17
    v[:,1] = (p[:,1]-.012) * t * np.where(p[:,1]<.012,.32,.11)
    result["Trunk fullness"] = v
    return result
