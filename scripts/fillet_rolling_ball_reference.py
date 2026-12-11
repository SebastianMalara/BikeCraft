"""Rolling-ball reference volumes for the #234 fillet model (crates/bikecraft-core/src/fillet.rs).

Independent of the model: a Monte Carlo count of the points that no ball of the
fillet radius reaches while it stays clear of two crossing tubes.

Target: infinite cylinder of radius Rt along z. Source: infinite cylinder of
radius Rs through the origin, its axis at `angle` degrees to z. A point outside
both tubes is fillet when its distance to C, the set of possible ball centres
(at least r from both tubes), exceeds r. The boundary of C is the edge where the
two tubes grown by r meet, or a grown surface where it lies outside the other
grown tube.

Needs numpy and scipy. Usage:
    python3 scripts/fillet_rolling_ball_reference.py 14.3,18,73,6 [Rs,Rt,angle,r ...]
"""
import sys

import numpy as np
from scipy.spatial import cKDTree


def crossing(a, u, v, rs, rt, m):
    """The near intersection of the source (radius rs) with the target (rt)."""
    t = np.linspace(0, 2 * np.pi, m, endpoint=False)
    off = rs * (np.cos(t)[:, None] * u + np.sin(t)[:, None] * v)
    qa = a[0] ** 2 + a[1] ** 2
    qb = 2 * (a[0] * off[:, 0] + a[1] * off[:, 1])
    qc = off[:, 0] ** 2 + off[:, 1] ** 2 - rt ** 2
    s = (-qb + np.sqrt(qb * qb - 4 * qa * qc)) / (2 * qa)
    return s[:, None] * a + off


def volume(rs, rt, angle, r, n=6_000_000, seed=1):
    th = np.radians(angle)
    a = np.array([np.sin(th), 0, np.cos(th)])
    u = np.array([np.cos(th), 0, -np.sin(th)])
    v = np.array([0, 1.0, 0])
    corner = crossing(a, u, v, rs, rt, 720)
    edge = crossing(a, u, v, rs + r, rt + r, 40000)
    tree = cKDTree(edge)
    lo = np.minimum(corner.min(0), edge.min(0)) - 1
    hi = np.maximum(corner.max(0), edge.max(0)) + 1
    rng = np.random.default_rng(seed)
    hits, chunk = 0, 1_000_000
    for _ in range(n // chunk):
        p = lo + (hi - lo) * rng.random((chunk, 3))
        rho2 = np.hypot(p[:, 0], p[:, 1])
        s = p @ a
        rho1 = np.linalg.norm(p - s[:, None] * a, axis=1)
        keep = (rho1 > rs) & (rho2 > rt) & ((rho1 < rs + r) | (rho2 < rt + r))
        p, rho1, rho2, s = p[keep], rho1[keep], rho2[keep], s[keep]
        d = tree.query(p)[0]
        q1 = s[:, None] * a + (p - s[:, None] * a) * ((rs + r) / rho1)[:, None]
        ok1 = np.hypot(q1[:, 0], q1[:, 1]) >= rt + r
        d = np.where(ok1, np.minimum(d, np.abs(rs + r - rho1)), d)
        q2 = p * np.array([(rt + r) / rho2, (rt + r) / rho2, np.ones_like(rho2)]).T
        s2 = q2 @ a
        ok2 = np.linalg.norm(q2 - s2[:, None] * a, axis=1) >= rs + r
        d = np.where(ok2, np.minimum(d, np.abs(rt + r - rho2)), d)
        hits += int((d > r).sum())
    return hits / (n // chunk * chunk) * np.prod(hi - lo)


if __name__ == '__main__':
    for case in sys.argv[1:]:
        rs, rt, angle, r = map(float, case.split(','))
        print(f'Rs {rs} Rt {rt} angle {angle} r {r}: {volume(rs, rt, angle, r):.1f} mm³', flush=True)
