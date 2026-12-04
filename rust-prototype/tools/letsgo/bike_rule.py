"""The bicycle's own look (design 0.13.0 RD-7, ruled 2026-12-03): Let's Go's Bike Shop bicycle with RED posed on it.

Let's Go has no rideable bicycle and no sitting motion that fits one (its riders straddle a Pokemon), and its bike is one
static mesh. So the look is computed from the player's own files, nothing typed:

- WHICH model: the bicycle piece the Bike Shop's pinned plan names (room-plans-released.json, kind "bicycle": the room model and
  the part of it), read by `pinned_bicycle`.
- ITS PARTS, by rule (`read_parts`): the mesh is cut into connected shells (gf2glb.components). The two shells' clumps that touch
  the ground in two places a wheelbase apart and lie inside a disc standing on it are the WHEELS (round about an axle); the
  handlebar (the widest high part) says which is the front; the shells of the two outer sides low on the frame, one each side,
  are the PEDALS, opposite each other round the CRANK's axle, which is where the two pedals' middle lies; every shell that fits
  inside the crank's reach is the CRANK. The saddle is the highest narrow part of the rear half, the grips are the ends of the
  handlebar. If a part is not separate in the mesh, `BikeNotFound` says which and nothing is made: the BICYCLE keeps FireRed's
  refusal line.
- THE LOOK (`bake`): the base is the hero's own straddle loop of the land rider whose pose needs the least from the next steps
  (already on RED's skeleton, ride_rule.retarget); the waist is put on the saddle, the torso leans as far as the reach to the
  grips needs, and a two-bone IK (`two_bone`) puts the feet on the pedals (kept level) and the hands on the grips. Both are
  BAKED into RED's motions Ride0000Idle and Ride0000Walk (one crank turn), so the game only plays clips, as for a Pokemon
  (species 0 is the bicycle: src/riding.rs).
- THE BICYCLE'S OWN MOTIONS (`motion`, `write_glb`): the wheels and the crank turn with the ground speed (a wheel turns GEAR
  times for a crank turn; one loop is one crank turn), the pedals stay level and go round with the crank.

Bike frame: x left, y up from the ground, z forward, centimetres at Let's Go's own size (the glb is written at 0.01), the
origin on the ground under the crank's axle on the bicycle's middle: the mount's root, as for a Pokemon.
"""
import json
import math
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import char2glb
import gf2glb
import gfbmdl
from gf2glb import GLB, quat_xyz

S = 0.01
FPS = 60
# A wheel turns this many times for one turn of the crank (the loop is one crank turn, so the wheel's turns are whole).
GEAR = 3
# The crank's turns a minute in the ride-walk loop (the game plays it faster or slower with the pace).
CADENCE_RPM = 90
# The rider's pose on the bicycle, centimetres: the wrist is this far from the middle of a grip (up, back), and the
# crank's idle (standing still) position: the left pedal forward and level.
WRIST_FROM_GRIP = (0.0, 2.0, -4.0)
IDLE_LEFT_PEDAL = math.pi / 2
MAX_LEAN = math.radians(60)
# How far of the full stretch a limb is asked to reach (never fully straight).
REACH = 0.97
# The hands hold the handlebar toward its ends, the palm on the bar (a share of the widest, from the middle): the outer part of
# the bar's tube, where the arms still reach (the very tips are past the reach of a rider leaning at most MAX_LEAN).
GRIP_BAND = (0.6, 0.9)
# He sits this far forward of the middle of the saddle's top, centimetres; and sinks into it by up to this much (the cushion
# gives) where his legs would not reach the lowest pedal otherwise, with the legs never quite straight.
SIT_FORWARD = 5.0
SINK_MAX = 6.0
LEG_REACH = 0.99

CONTACT = 1.5        # a vertex this near the lowest point stands on the ground
WHEELBASE_GAP = 10   # contact points further apart than this are two wheels
HUB_NEAR = 3.0       # a shell whose middle is this near the axle is of the wheel (the hub, a full ring)
TWIN_TOL = 1.0       # twins have radii and sideways places equal within this
CRANK_MARGIN = 2.5   # the crank's shells lie within the arm's length plus this of the axle, seen from the side (a stay is longer)
RIM = 0.8            # a shell inside the wheel's disc by this much is of the wheel
SIDE_LOW = 0.5       # the crank's sides are the shells lower than this share of the height ...
SIDE_FAR = 5.0       # ... and further from the middle plane than this ...
PEDAL_SHARE = 0.7    # ... and the pedals are those of them at least this share of the farthest out


class BikeNotFound(ValueError):
    """The mesh does not hold a bicycle this rule can take apart; the message says why, in plain words."""


# ---- which model ----------------------------------------------------------------------------------------------------------

def pinned_bicycle(root):
    """(room model key 'folder/name', bone name) of the bicycle the Bike Shop's plan pins, from room-plans-released.json (the
    first room by name that pins a piece of kind "bicycle"; its source reads "folder/name:bone"). None where there is none."""
    path = os.path.join(root, 'room-plans-released.json')
    if not os.path.exists(path):
        return None
    for room, plan in sorted(json.load(open(path, encoding='utf8')).get('rooms', {}).items()):
        source = plan.get('pieces', {}).get('bicycle', {}).get('source')
        if source and ':' in source:
            model, bone = source.split(':', 1)
            return model, bone
    return None


class Mesh:
    """The vertices and triangles under one bone of a room model, at Let's Go's own size, as the glb is written."""

    def __init__(self, m, bone):
        names = [b['name'] for b in m['bones']]
        if bone not in names:
            raise BikeNotFound('the room model has no part %s' % bone)
        top = names.index(bone)
        under, stack = set(), [top]
        while stack:
            i = stack.pop()
            under.add(i)
            stack += [j for j, b in enumerate(m['bones']) if b['parent'] == i]
        chain = []
        j = top
        while j >= 0:
            chain.append(m['bones'][j])
            j = m['bones'][j]['parent']
        if any(max(abs(v) for v in b['trans']) > 1e-3 or max(abs(v) for v in b['rot']) > 1e-6 or max(abs(v - 1) for v in b['scale']) > 1e-6 for b in chain + [m['bones'][i] for i in under]):
            raise BikeNotFound('the part %s is placed by its bones (this rule reads parts at rest)' % bone)
        self.model = m
        pos, nor, uv, uv1, col, tris, mats = [], [], [], [], [], [], []
        for grp in m['groups']:
            if grp['bone'] not in under:
                continue
            mesh = m['meshes'][grp['mesh']]
            n, cols = gf2glb.decode_vertices(mesh)
            base = len(pos)
            pos += [tuple(p[:3]) for p in cols[0]]
            normals = cols.get(1, [(0, 1, 0)] * n)
            for v in normals:
                l = math.sqrt(sum(c * c for c in v[:3])) or 1.0
                nor.append((v[0] / l, v[1] / l, v[2] / l))
            uv += [tuple(cols.get(3, [(0, 0)] * n)[i][:2]) for i in range(n)]
            uv1 += [tuple(cols.get(4, [(0, 0)] * n)[i][:2]) for i in range(n)]
            col += [tuple(x / 255.0 for x in cols.get(7, [(255, 255, 255, 255)] * n)[i]) for i in range(n)]
            for poly in mesh['polys']:
                if (m['materials'][poly['material']]['shader'] or '') in gf2glb.SKIP_SHADERS:
                    continue
                f = poly['faces']
                for t in range(0, len(f) - 2, 3):
                    tris.append((base + f[t], base + f[t + 1], base + f[t + 2]))
                    mats.append(poly['material'])
        if not tris:
            raise BikeNotFound('the part %s has no triangles' % bone)
        self.P = np.array(pos, dtype=float)
        self.N = np.array(nor, dtype=float)
        self.UV, self.UV1, self.VC = np.array(uv, dtype=float), np.array(uv1, dtype=float), np.array(col, dtype=float)
        self.tris = np.array(tris, dtype=int)
        self.mat = np.array(mats, dtype=int)


# ---- the parts, by rule ---------------------------------------------------------------------------------------------------

def shells_of(n, tris):
    """The connected shells of a mesh: lists of vertex indices (gf2glb.components), the same order every time."""
    return gf2glb.components(n, [list(np.asarray(tris).reshape(-1))])


class Parts:
    """What `read_parts` found. All in the bike frame (centimetres): x left, y up from the ground, z forward."""

    def __init__(self):
        self.fwd = self.left = None   # the bicycle's forward and left, in the mesh's own coordinates
        self.ymin = 0.0
        self.shells = []
        self.role = []        # per shell: frame, wheel_front, wheel_rear, crank, pedal_left, pedal_right
        self.wheels = {}      # 'front'/'rear': (hub (x, y, z), radius)
        self.crank = None     # dict(centre (0, y, z), radius, phase: angle of the left pedal from the top towards the front)
        self.pedals = {}      # 'left'/'right': centre of its shells and the top of its platform
        self.saddle = None    # the top of the saddle, (x, y, z)
        self.grips = {}       # 'left'/'right': the middle of the grip region
        self.height = 0.0


def read_parts(P, tris):
    """Cut a bicycle's mesh into its parts (see the module's text). Raises BikeNotFound where a part is not separate."""
    P = np.asarray(P, dtype=float)
    tris = np.asarray(tris, dtype=int)
    n = len(P)
    shells = shells_of(n, tris)
    if len(shells) < 8:
        raise BikeNotFound('the mesh is %d shell(s), not separate parts' % len(shells))
    ymin = float(P[:, 1].min())
    height = float(P[:, 1].max() - ymin)
    # The long axis of the footprint (the wheels are along it) and the side axis across it.
    H = P[:, [0, 2]]
    centre = H.mean(axis=0)
    _, _, vt = np.linalg.svd(H - centre, full_matrices=False)
    a, side = vt[0], vt[1]
    U = (H - centre) @ a
    Sd = (H - centre) @ side
    Y = P[:, 1] - ymin
    owner = np.zeros(n, dtype=int)
    for k, sh in enumerate(shells):
        owner[sh] = k
    # Wheels: two groups of ground contacts along the long axis; the radius the contact shells fit best (the largest of those
    # that fit nearly as well as the best: the tyre's outside); every shell wholly inside the disc is of the wheel.
    low = np.where(Y <= CONTACT)[0]
    if len(low) == 0:
        raise BikeNotFound('nothing stands on the ground')
    us = np.sort(U[low])
    groups = [[us[0]]]
    for v in us[1:]:
        if v - groups[-1][-1] > WHEELBASE_GAP:
            groups.append([v])
        else:
            groups[-1].append(v)
    if len(groups) != 2:
        raise BikeNotFound('%d place(s) touch the ground, a bicycle has two wheels' % len(groups))
    contacts = [float(np.mean(g)) for g in groups]
    wheel_of = {}
    hubs = []
    for ci, uc in enumerate(contacts):
        touching = [k for k, sh in enumerate(shells) if Y[sh].min() <= CONTACT and abs(U[sh].mean() - uc) < 40]
        pts = np.concatenate([np.array(shells[k]) for k in touching])
        best, counts = None, {}
        for R in np.arange(8.0, 60.0, 0.5):
            d = np.hypot(U[pts] - uc, Y[pts] - R)
            counts[R] = int((abs(d - R) < RIM).sum())
        top = max(counts.values())
        R = max(r for r, c in counts.items() if c >= 0.9 * top)
        hubs.append((uc, R))
        inside = [k for k, sh in enumerate(shells) if np.all(np.hypot(U[sh] - uc, Y[sh] - R) <= R + RIM)]
        # Only what is round about the axle turns with the wheel: a shell at the hub, or one that has a twin (the same radii
        # and the same sideways places) turned round the axle. A stay or a stand inside the disc is one bar: it stays frame.
        sig = {}
        for k in inside:
            sh = shells[k]
            sig[k] = (np.sort(np.hypot(U[sh] - uc, Y[sh] - R)), np.sort(Sd[sh]))
        for k in inside:
            sh = shells[k]
            at_hub = float(np.hypot(U[sh].mean() - uc, Y[sh].mean() - R)) <= HUB_NEAR
            twin = any(j != k and len(sig[j][0]) == len(sig[k][0]) and np.abs(sig[j][0] - sig[k][0]).max() <= TWIN_TOL
                       and np.abs(sig[j][1] - sig[k][1]).max() <= TWIN_TOL for j in inside)
            if at_hub or twin:
                wheel_of[k] = ci
    for ci in range(2):
        if sum(1 for v in wheel_of.values() if v == ci) < 3:
            raise BikeNotFound('the wheel at %.0f cm is not made of separate shells' % contacts[ci])
    s0 = float(np.mean([Sd[shells[k]].mean() for k in wheel_of]))
    DS = Sd - s0
    free = np.array([k for k in range(len(shells)) if k not in wheel_of])
    free_v = np.concatenate([shells[k] for k in free])
    # The front: the handlebar is the widest of the high parts; its ends lie by the front wheel.
    high = free_v[Y[free_v] >= 0.7 * height]
    if len(high) == 0:
        raise BikeNotFound('no handlebar above the wheels')
    widest = float(np.abs(DS[high]).max())
    bar = high[np.abs(DS[high]) >= 0.75 * widest]
    bar_u = float(U[bar].mean())
    front = 0 if abs(contacts[0] - bar_u) < abs(contacts[1] - bar_u) else 1
    sign = 1.0 if contacts[front] > contacts[1 - front] else -1.0
    fwd2 = a * sign
    parts = Parts()
    parts.ymin, parts.height = ymin, height
    fwd = np.array([fwd2[0], 0.0, fwd2[1]])
    left = np.array([fwd[2], 0.0, -fwd[0]])   # up x fwd
    # Which way is left along the side axis (the side axis' own sign is arbitrary).
    sgn_side = 1.0 if (side[0] * left[0] + side[1] * left[2]) > 0 else -1.0
    Uf = U * sign                              # along the bicycle, forward
    Sl = DS * sgn_side                         # across it, to the left
    # The saddle: the highest narrow part of the rear half.
    mid = (contacts[0] + contacts[1]) / 2 * sign
    rear = free_v[(Uf[free_v] <= mid) & (np.abs(Sl[free_v]) <= 12)]
    if len(rear) == 0:
        raise BikeNotFound('no saddle in the rear half')
    top_y = float(Y[rear].max())
    sad = rear[Y[rear] >= top_y - 3]
    saddle_u = float(Uf[sad].mean())
    # The grips: the ends of the handlebar, the left one and the right one.
    grips = {}
    for name, sg in (('left', 1.0), ('right', -1.0)):
        ends = high[((Sl[high] * sg) >= GRIP_BAND[0] * widest) & ((Sl[high] * sg) <= GRIP_BAND[1] * widest)]
        if len(ends) == 0:
            raise BikeNotFound('the handlebar has no %s grip' % name)
        grips[name] = (float(Sl[ends].mean()), float((Y[ends].min() + Y[ends].max()) / 2), float((Uf[ends].min() + Uf[ends].max()) / 2))
    # The two hands are one distance out, the same height and depth (the bar is one bar).
    gx = (grips['left'][0] - grips['right'][0]) / 2
    gy = (grips['left'][1] + grips['right'][1]) / 2
    gz = (grips['left'][2] + grips['right'][2]) / 2
    grips = {'left': (gx, gy, gz), 'right': (-gx, gy, gz)}
    # The crank: the sides low on the frame, one each side, hold the pedals.
    side_shells = [k for k in free if Y[shells[k]].mean() < SIDE_LOW * height and abs(Sl[shells[k]].mean()) > SIDE_FAR]
    if len(side_shells) < 2:
        raise BikeNotFound('no crank and pedals on the frame')
    far = max(abs(Sl[shells[k]].mean()) for k in side_shells)
    outer = [k for k in side_shells if abs(Sl[shells[k]].mean()) >= PEDAL_SHARE * far]
    pedal_k = {'left': [k for k in outer if Sl[shells[k]].mean() > 0], 'right': [k for k in outer if Sl[shells[k]].mean() < 0]}
    if not pedal_k['left'] or not pedal_k['right']:
        raise BikeNotFound('the pedals are not one on each side')
    Q = np.stack([Sl, Y, Uf], axis=1)      # (x left, y up, z forward) with the origin to be moved under the crank
    centre_of, top_of = {}, {}
    for name, ks in pedal_k.items():
        vs = np.concatenate([shells[k] for k in ks])
        lo, hi = Q[vs].min(axis=0), Q[vs].max(axis=0)
        centre_of[name] = (lo + hi) / 2
        top_of[name] = float(hi[1])
    cl, cr = centre_of['left'], centre_of['right']
    B = (cl + cr) / 2
    arm = math.hypot(cl[1] - B[1], cl[2] - B[2])
    arm_r = math.hypot(cr[1] - B[1], cr[2] - B[2])
    if arm < 2.0 or abs(arm - arm_r) > 0.15 * arm:
        raise BikeNotFound('the two pedals are not opposite each other round one axle')
    # The crank is everything inside the pedals' reach round the axle (the frame's tubes run out of it).
    reach = (arm + arm_r) / 2 + CRANK_MARGIN
    crank_k = [k for k in free if np.all(np.hypot(Q[shells[k]][:, 1] - B[1], Q[shells[k]][:, 2] - B[2]) <= reach)]
    roles = ['frame'] * len(shells)
    for k, ci in wheel_of.items():
        roles[k] = 'wheel_front' if ci == front else 'wheel_rear'
    for k in crank_k:
        roles[k] = 'crank'
    for name, ks in pedal_k.items():
        for k in ks:
            roles[k] = 'pedal_' + name
    # The frame of reference: the origin on the ground under the crank's axle, on the bicycle's middle.
    along_zero = float(B[2])
    parts.fwd, parts.left = fwd, left
    parts.shells, parts.role = shells, roles
    # Everything above in the bike frame, with z from the crank and x from the middle plane.
    parts.wheels = {('front' if ci == front else 'rear'): ((0.0, hubs[ci][1], float(contacts[ci] * sign - along_zero)), hubs[ci][1]) for ci in range(2)}
    parts.saddle = (0.0, top_y, saddle_u - along_zero)
    parts.grips = {k: (g[0], g[1], g[2] - along_zero) for k, g in grips.items()}
    parts.crank = dict(centre=(0.0, float(B[1]), 0.0), radius=float((arm + arm_r) / 2), phase=float(math.atan2(cl[2] - B[2], cl[1] - B[1])))
    parts.pedals = {k: dict(centre=(float(c[0]), float(c[1]), float(c[2] - along_zero)), top=top_of[k]) for k, c in centre_of.items()}
    parts.wheels = {k: ((0.0, h[0][1], h[0][2]), h[1]) for k, h in parts.wheels.items()}
    parts.sign, parts.side_sign, parts.s0, parts.a, parts.side, parts.centre2 = sign, sgn_side, s0, a, side, centre
    parts.along_zero = along_zero
    return parts


def to_bike(parts, P):
    """Mesh coordinates -> bike frame (x left from the middle plane, y up from the ground, z forward from the crank's axle)."""
    P = np.asarray(P, dtype=float)
    H = P[:, [0, 2]] - parts.centre2
    U = (H @ parts.a) * parts.sign
    Sl = (H @ parts.side - parts.s0) * parts.side_sign
    return np.stack([Sl, P[:, 1] - parts.ymin, U - parts.along_zero], axis=1)


# ---- the bicycle's own motions --------------------------------------------------------------------------------------------

def loop_frames():
    """Frames of the ride-walk loop: one crank turn at CADENCE_RPM."""
    return int(round(FPS * 60.0 / CADENCE_RPM))


def crank_angle(parts, f, n):
    """How far the crank has turned from the mesh's own position at frame f of an n-frame loop (radians, forward)."""
    return (IDLE_LEFT_PEDAL - parts.crank['phase']) + 2 * math.pi * f / n


def motion(parts, f, n):
    """Where the bicycle's moving parts are at frame f of the n-frame ride-walk loop (f = 0 is the idle):
    dict(crank angle, wheel angle, pedal centres (the pedals stay level, going round the axle)). Angles turn about +x
    (up goes forward: a wheel's top moves ahead)."""
    alpha = crank_angle(parts, f, n)
    wheel = GEAR * 2 * math.pi * f / n
    B = parts.crank['centre']
    pedals = {}
    for name, p in parts.pedals.items():
        dy, dz = p['centre'][1] - B[1], p['centre'][2] - B[2]
        c, s = math.cos(alpha), math.sin(alpha)
        # rotating about +x by alpha takes y to z: (dy, dz) -> (dy cos - dz sin, dy sin + dz cos)
        pedals[name] = (p['centre'][0], B[1] + dy * c - dz * s, B[2] + dy * s + dz * c)
    return dict(crank=alpha, wheel=wheel, pedals=pedals)


def ride_speed(parts, n):
    """Metres a second the ground passes under the bicycle at the loop's own speed: a wheel's turns round, at its size."""
    radius = max(w[1] for w in parts.wheels.values())
    return GEAR * 2 * math.pi * radius * S / (n / float(FPS))


# ---- the glb --------------------------------------------------------------------------------------------------------------

def _quat_x(angle):
    return (math.sin(angle / 2), 0.0, 0.0, math.cos(angle / 2))


def _primitives(g, mesh, tri_ids, to_local, texdir):
    """The glTF primitives (one per material) of these triangles; `to_local` maps mesh points and directions into the part."""
    m = mesh.model
    out = []
    for mi in sorted({int(mesh.mat[t]) for t in tri_ids}):
        mat = m['materials'][mi]
        pos, nr, uv, uv1, vc, idx = [], [], [], [], [], []
        for t in tri_ids:
            if int(mesh.mat[t]) != mi:
                continue
            for v in mesh.tris[t]:
                p, nn = to_local(mesh.P[v], mesh.N[v])
                pos.append(tuple(float(x) for x in p))
                nr.append(tuple(float(x) for x in nn))
                uv.append(tuple(mesh.UV[v]))
                uv1.append(tuple(mesh.UV1[v]))
                vc.append(tuple(mesh.VC[v]))
                idx.append(len(idx))
        s, _ = gf2glb.choose(mat['shader'] or '', mat, m, 1.0, 0.0)
        tn = gf2glb.tree_texture(m, mat, texdir) if s == 'TREE' else (gf2glb.tex_name(m, mat, s) if s else None)
        mask = mat['switches'].get('DiscardEnable', False) or mat['switches'].get('TextureAlphaTestEnable', False)
        ex = gf2glb.lg_extras(g, m, mat, mat['shader'] or '', texdir, tn)
        cutoff = min(ex['discard'], 0.6) if mask and ex['discard'] > 0 else 0.5
        mid = g.material(mat['name'], os.path.join(texdir, tn + '.png') if tn else None, mask, True, None, ex, cutoff)
        out.append(dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc(nr, 'VEC3'), TEXCOORD_0=g.acc(uv, 'VEC2'),
                                        TEXCOORD_1=g.acc(uv1, 'VEC2'), COLOR_0=g.acc(vc, 'VEC4')),
                        indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mid))
    return out


def write_glb(parts, mesh, texdir, out):
    """The bicycle as a glb standing on y=0 in the bike frame at 0.01: a node for the frame, each wheel, the crank and each
    pedal, and the clips Idle and RideIdle (standing) and RideWalk (one crank turn) over them. Returns dict(size, speed, loop)."""
    g = GLB()
    Q = to_bike(parts, mesh.P)
    # The mesh's normals and points turned to the bike frame (a rotation, so a direction goes the same way).
    def direction(v):
        return np.array([float(np.dot(v, parts.left)), float(v[1]), float(np.dot(v, parts.fwd))])
    n_of = {}
    for k, sh in enumerate(parts.shells):
        for v in sh:
            n_of[v] = k
    tri_shell = np.array([n_of[int(t[0])] for t in mesh.tris])
    nodes_of = {'frame': (None, 'frame'), 'wheel_front': ('wheel_front', None), 'wheel_rear': ('wheel_rear', None), 'crank': ('crank', None),
                'pedal_left': ('pedal_left', None), 'pedal_right': ('pedal_right', None)}
    pivot = {'frame': np.zeros(3), 'crank': np.array(parts.crank['centre'])}
    for name, (c, _) in parts.wheels.items():
        pivot['wheel_' + name] = np.array(c)
    for name, p in parts.pedals.items():
        pivot['pedal_' + name] = np.array(p['centre'])
    # Each pedal and the crank keep to the mesh's own place at rest; the wheel hubs are the pivots.
    children, index = [], {}
    g.j['nodes'].append(dict(name='bicycle', children=[]))
    for role in ('frame', 'wheel_front', 'wheel_rear', 'crank', 'pedal_left', 'pedal_right'):
        ids = [t for t in range(len(mesh.tris)) if parts.role[tri_shell[t]] == role]
        if not ids:
            continue
        piv = pivot[role]
        def local(p, nn, piv=piv):
            q = to_bike(parts, np.array([p]))[0]
            return (q - piv) * S, direction(nn)
        prims = _primitives(g, mesh, ids, local, texdir)
        g.j['meshes'].append(dict(name=role, primitives=prims))
        node = dict(name=role, mesh=len(g.j['meshes']) - 1, translation=[float(x) * S for x in piv])
        g.j['nodes'].append(node)
        index[role] = len(g.j['nodes']) - 1
        g.j['nodes'][0]['children'].append(index[role])
    g.j['scenes'][0]['nodes'] = [0]
    n = loop_frames()
    clips = {}
    for name, frames in (('RideIdle', [0]), ('RideWalk', list(range(n + 1)))):
        sampler_in, channels, samplers = None, [], []
        times = [f / float(FPS) for f in (frames if len(frames) > 1 else [0, 1])]
        t_acc = g.acc(times, 'SCALAR', minmax=True)
        def channel(role, path, values):
            kind = {'translation': 'VEC3', 'rotation': 'VEC4'}[path]
            samplers.append(dict(input=t_acc, output=g.acc(values, kind), interpolation='LINEAR'))
            channels.append(dict(sampler=len(samplers) - 1, target=dict(node=index[role], path=path)))
        fs = frames if len(frames) > 1 else [0, 0]
        moves = [motion(parts, f, n) for f in fs]
        # The standing bicycle holds the idle's crank; the loop turns it (one crank turn, the wheels GEAR times).
        for role in ('crank',):
            if role in index:
                channel(role, 'rotation', _continuous([_quat_x(mv['crank']) for mv in moves]))
        for w in ('wheel_front', 'wheel_rear'):
            if w in index:
                channel(w, 'rotation', _continuous([_quat_x(mv['wheel']) for mv in moves]))
        for p in ('left', 'right'):
            if 'pedal_' + p in index:
                channel('pedal_' + p, 'translation', [tuple(float(x) * S for x in mv['pedals'][p]) for mv in moves])
        g.j.setdefault('animations', []).append(dict(name=name, channels=channels, samplers=samplers))
        clips[name] = len(g.j['animations']) - 1
    # The model's own Idle (the game plays it when it has nothing else to play): the standing bicycle.
    idle = dict(g.j['animations'][clips['RideIdle']])
    idle['name'] = 'Idle'
    g.j['animations'].append(idle)
    for k in ('textures', 'images'):
        if not g.j[k]:
            del g.j[k]
    g.save(out)
    allq = to_bike(parts, mesh.P)
    ext = allq.max(axis=0) - allq.min(axis=0)
    return dict(size=[round(float(x) * S, 3) for x in (ext[0], ext[1], ext[2])], speed=ride_speed(parts, n), loop=n,
                top=float(allq[:, 1].max()) * S)


def _continuous(quats):
    """Quaternions along a path, each on the same side as the one before (the shortest way round)."""
    out = [tuple(quats[0])]
    for q in quats[1:]:
        p = out[-1]
        if sum(a * b for a, b in zip(p, q)) < 0:
            q = tuple(-x for x in q)
        out.append(tuple(q))
    return out


# ---- the rider ------------------------------------------------------------------------------------------------------------

def _rot_between(a, b):
    """The smallest rotation (3x3) taking direction a to direction b."""
    a = a / (np.linalg.norm(a) or 1.0)
    b = b / (np.linalg.norm(b) or 1.0)
    v = np.cross(a, b)
    c = float(np.dot(a, b))
    if c < -0.999999:
        axis = np.cross(a, np.array([1.0, 0.0, 0.0]))
        if np.linalg.norm(axis) < 1e-6:
            axis = np.cross(a, np.array([0.0, 1.0, 0.0]))
        axis /= np.linalg.norm(axis)
        return 2 * np.outer(axis, axis) - np.eye(3)
    vx = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + vx + vx @ vx / (1.0 + c)


def _quat_of(R):
    """Quaternion (x, y, z, w) of a rotation matrix."""
    t = R[0, 0] + R[1, 1] + R[2, 2]
    if t > 0:
        s = math.sqrt(t + 1.0) * 2
        q = ((R[2, 1] - R[1, 2]) / s, (R[0, 2] - R[2, 0]) / s, (R[1, 0] - R[0, 1]) / s, 0.25 * s)
    elif R[0, 0] > R[1, 1] and R[0, 0] > R[2, 2]:
        s = math.sqrt(1.0 + R[0, 0] - R[1, 1] - R[2, 2]) * 2
        q = (0.25 * s, (R[0, 1] + R[1, 0]) / s, (R[0, 2] + R[2, 0]) / s, (R[2, 1] - R[1, 2]) / s)
    elif R[1, 1] > R[2, 2]:
        s = math.sqrt(1.0 + R[1, 1] - R[0, 0] - R[2, 2]) * 2
        q = ((R[0, 1] + R[1, 0]) / s, 0.25 * s, (R[1, 2] + R[2, 1]) / s, (R[0, 2] - R[2, 0]) / s)
    else:
        s = math.sqrt(1.0 + R[2, 2] - R[0, 0] - R[1, 1]) * 2
        q = ((R[0, 2] + R[2, 0]) / s, (R[1, 2] + R[2, 1]) / s, 0.25 * s, (R[1, 0] - R[0, 1]) / s)
    l = math.sqrt(sum(x * x for x in q)) or 1.0
    return tuple(x / l for x in q)


def two_bone(root, mid, end, target, pole):
    """The two bones of a limb turned to put its end on `target` (clamped to what it reaches): the points the root, middle
    and end are at, the point wanted and the direction the middle bends towards. Returns (turn of the first bone, turn of the
    second after it) as world rotations to apply, and the point the end will be at."""
    root, mid, end, target = (np.asarray(x, dtype=float) for x in (root, mid, end, target))
    l1, l2 = float(np.linalg.norm(mid - root)), float(np.linalg.norm(end - mid))
    to = target - root
    dist = float(np.linalg.norm(to))
    u = to / (dist or 1.0)
    d = min(max(dist, abs(l1 - l2) + 1e-6), (l1 + l2) * 0.9999)
    along = (l1 * l1 - l2 * l2 + d * d) / (2 * d)
    h = math.sqrt(max(l1 * l1 - along * along, 0.0))
    perp = np.asarray(pole, dtype=float)
    perp = perp - u * float(np.dot(perp, u))
    if np.linalg.norm(perp) < 1e-6:
        perp = np.cross(u, np.array([1.0, 0.0, 0.0]))
    perp /= np.linalg.norm(perp)
    new_mid = root + u * along + perp * h
    new_end = root + u * d
    r1 = _rot_between(mid - root, new_mid - root)
    end1 = root + r1 @ (end - root)      # where the end goes with the first turn
    r2 = _rot_between(end1 - new_mid, new_end - new_mid)
    return r1, r2, new_end


class Rig:
    """RED's skeleton posed: the local transforms, and what is needed to turn a joint by a world rotation."""

    def __init__(self, bones):
        self.bones = bones
        self.index = {b['name']: i for i, b in enumerate(bones)}
        self.bind = [(tuple(b['trans']), tuple(quat_xyz(*b['rot'])), tuple(b['scale'])) for b in bones]

    def locals_at(self, clip, frame):
        return [list(x) for x in char2glb.pose_locals(self.bones, self.bind, clip, frame)]

    def world(self, locs):
        return char2glb.world_matrices(self.bones, [tuple(x) for x in locs])

    def pos(self, w, name):
        return w[self.index[name]][:3, 3].copy()

    def turn_of(self, w, name):
        """The world rotation of a joint (no scale: Let's Go's joints are not scaled)."""
        m = w[self.index[name]][:3, :3]
        scale = np.linalg.norm(m, axis=0)
        return m / np.where(scale == 0, 1, scale)

    def rotate_world(self, locs, name, delta):
        """Turn a joint by the world rotation `delta` about itself: its local turn becomes parent^-1 delta parent local."""
        i = self.index[name]
        par = self.bones[i]['parent']
        w = self.world(locs)
        P = self.turn_of(w, self.bones[par]['name']) if par >= 0 else np.eye(3)
        L = char2glb.trs_matrix((0, 0, 0), locs[i][1], (1, 1, 1))[:3, :3]
        locs[i][1] = _quat_of(P.T @ delta @ P @ L)

    def set_world_turn(self, locs, name, turn):
        """Give a joint the world rotation `turn`."""
        i = self.index[name]
        par = self.bones[i]['parent']
        w = self.world(locs)
        P = self.turn_of(w, self.bones[par]['name']) if par >= 0 else np.eye(3)
        locs[i][1] = _quat_of(P.T @ turn)


LIMBS = {'left': dict(leg=('LThigh', 'LLeg', 'LFoot'), arm=('LArm', 'LForeArm', 'LHand'), sign=1.0),
         'right': dict(leg=('RThigh', 'RLeg', 'RFoot'), arm=('RArm', 'RForeArm', 'RHand'), sign=-1.0)}
SPINE = ('Spine1', 'Spine2', 'Spine3')


def _limb(rig, locs, chain, target, pole):
    """Put the end of a three-joint limb on the target."""
    w = rig.world(locs)
    a, b, c = (rig.pos(w, n) for n in chain)
    r1, r2, _ = two_bone(a, b, c, target, pole)
    rig.rotate_world(locs, chain[0], r1)
    w = rig.world(locs)
    a, b, c = (rig.pos(w, n) for n in chain)
    # The second bone turns about its own joint from where the end is now to the point wanted.
    want = np.asarray(target, dtype=float)
    reach = float(np.linalg.norm(c - b) + np.linalg.norm(b - a)) * 0.9999
    if np.linalg.norm(want - a) > reach:
        want = a + (want - a) / np.linalg.norm(want - a) * reach
    rig.rotate_world(locs, chain[1], _rot_between(c - b, want - b))


def seat_pose(rig, locs, parts, seat_depth, sit):
    """Waist on the saddle: its translation from the saddle's top and the pelvis's own depth, the root at rest."""
    top = parts.saddle
    waist = rig.index['Waist']
    t = list(locs[waist][0])
    # The waist's parent is the Origin at the root: the translation is its place.
    locs[waist][0] = (sit[0], top[1] + seat_depth, sit[2])
    root = rig.index.get('Origin')
    if root is not None:
        locs[root][0] = rig.bind[root][0]
    return t


def bake(parts, bones, base_clips, stand, seat_depth, say=print):
    """RED's two motions on the bicycle, baked: {'Ride0000Idle': clip, 'Ride0000Walk': clip}.
    `bones`: RED's gfbmdl bones; `base_clips`: {name: clip on RED's skeleton} of the land riders' wait loops (retarget's);
    `stand`: RED's standing clip; `seat_depth`: ride_rule.seat_depth of RED's model. Returns (clips, report dict)."""
    rig = Rig(bones)
    n = loop_frames()
    # Where he sits on the saddle: over its front part (the rider's weight is forward on a small saddle).
    sit = (0.0, 0.0, parts.saddle[2] + SIT_FORWARD)
    # The foot's own proportions from his standing pose.
    ws = rig.world(rig.locals_at(stand, 0))
    stand_turn = {'left': rig.turn_of(ws, 'LFoot'), 'right': rig.turn_of(ws, 'RFoot')}
    ankle_h = float(rig.pos(ws, 'LFoot')[1] - min(rig.pos(ws, 'LToe')[1], rig.pos(ws, 'RToe')[1]))
    ball = float(rig.pos(ws, 'LToe')[2] - rig.pos(ws, 'LFoot')[2]) * 0.6

    def targets(f, count):
        mv = motion(parts, f, count)
        out = {}
        for side, sg in (('left', 1.0), ('right', -1.0)):
            c = mv['pedals'][side]
            top = parts.pedals[side]['top'] - parts.pedals[side]['centre'][1] + c[1]
            out['foot_' + side] = np.array([c[0], top + ankle_h, c[2] - ball])
            g = parts.grips[side]
            out['hand_' + side] = np.array([g[0] + WRIST_FROM_GRIP[0] * sg, g[1] + WRIST_FROM_GRIP[1], g[2] + WRIST_FROM_GRIP[2]])
        return out

    def posed(clip, fb, lean, tg):
        locs = rig.locals_at(clip, fb)
        seat_pose(rig, locs, parts, seat_depth, sit)
        # The torso leans over the saddle (pitch forward about the side axis), the head stays up.
        for j in SPINE:
            rig.rotate_world(locs, j, _pitch(lean / len(SPINE)))
        rig.rotate_world(locs, 'Neck', _pitch(-0.8 * lean))
        for side, info in LIMBS.items():
            sg = info['sign']
            _limb(rig, locs, info['leg'], tg['foot_' + side], np.array([sg * 0.25, 0.1, 1.0]))
            rig.set_world_turn(locs, info['leg'][2], stand_turn[side])
        for side, info in LIMBS.items():
            sg = info['sign']
            _limb(rig, locs, info['arm'], tg['hand_' + side], np.array([sg * 1.0, -0.6, -0.4]))
        return locs

    # The base: the land rider whose wait pose is nearest the bicycle's reach (feet and hands off their places, smallest sum).
    t0 = targets(0, n)
    best, best_cost = None, None
    for name, clip in sorted(base_clips.items()):
        locs = rig.locals_at(clip, 0)
        seat_pose(rig, locs, parts, seat_depth, sit)
        w = rig.world(locs)
        cost = (sum(float(np.linalg.norm(rig.pos(w, j) - t0[k])) for j, k in (('LFoot', 'foot_left'), ('RFoot', 'foot_right'), ('LHand', 'hand_left'), ('RHand', 'hand_right'))))
        if best_cost is None or cost < best_cost:
            best, best_cost = name, cost
    base = base_clips[best]
    # The seat: on the saddle, sunk into it by what the lowest pedal asks of the legs (at most SINK_MAX).
    locs = rig.locals_at(base, 0)
    seat_pose(rig, locs, parts, seat_depth, sit)
    w = rig.world(locs)
    worst = 0.0
    for side, info in LIMBS.items():
        a, b, c = (rig.pos(w, nm) for nm in info['leg'])
        length = (np.linalg.norm(b - a) + np.linalg.norm(c - b)) * LEG_REACH
        worst = max([worst] + [float(np.linalg.norm(targets(f, n)['foot_' + side] - a)) - length for f in range(n)])
    sink = min(worst, SINK_MAX)
    seat_depth -= sink
    # The lean: the least that lets both hands reach their grips with the arms not straight.
    lean, short = 0.0, 0.0
    for step in range(0, int(round(math.degrees(MAX_LEAN))) + 1):
        lean = math.radians(step)
        locs = rig.locals_at(base, 0)
        seat_pose(rig, locs, parts, seat_depth, sit)
        for j in SPINE:
            rig.rotate_world(locs, j, _pitch(lean / len(SPINE)))
        w = rig.world(locs)
        ok = True
        for side, info in LIMBS.items():
            a, b, c = (rig.pos(w, nm) for nm in info['arm'])
            reach = (np.linalg.norm(b - a) + np.linalg.norm(c - b)) * REACH
            d = float(np.linalg.norm(t0['hand_' + side] - a))
            short = max(short, d - reach)
            ok = ok and d <= reach
        if ok:
            short = 0.0
            break
    report = dict(base=best, lean_deg=round(math.degrees(lean), 1), arm_short_cm=round(float(short), 2), sink_cm=round(float(sink), 1), loop=n)
    say('bicycle: RED sits on the saddle in the pose of %s, leaning %.1f degrees, sunk %.1f cm into it%s' % (best, report['lean_deg'], sink, '' if short <= 0 else ' (the arms are still %.1f cm short of the grips)' % short))
    clips = {}
    for name, count, frames in (('Ride0000Idle', 1, base['frames']), ('Ride0000Walk', n, n + 1)):
        per = []
        for f in range(frames):
            fb = f if name.endswith('Idle') else (f % n) * (base['frames'] - 1) / float(n)
            tg = targets(0 if name.endswith('Idle') else f, n)
            per.append(posed(base, fb, lean, tg))
        clips[name] = _as_clip(rig, per, base, (base['fps'] or FPS) if name.endswith('Idle') else FPS)
    return clips, report


def _pitch(angle):
    """A turn of `angle` about the world's x axis (its up goes forward)."""
    c, s = math.cos(angle), math.sin(angle)
    return np.array([[1, 0, 0], [0, c, -s], [0, s, c]], dtype=float)


def _as_clip(rig, per_frame, base, fps):
    """The frames' local transforms as a clip: a rotation track for every joint that ever turns off its bind pose or that the base
    clip moves, a translation track for the Waist and every joint the base moves, one key a frame."""
    bones = {}
    moved = set(base['bones'])
    for i, b in enumerate(rig.bones):
        name = b['name']
        rots = [(f, tuple(locs[i][1])) for f, locs in enumerate(per_frame)]
        trans = [(f, tuple(locs[i][0])) for f, locs in enumerate(per_frame)]
        turns = name in moved or any(not _same(q, rig.bind[i][1]) for _, q in rots)
        slides = name == 'Waist' or (name in moved and base['bones'][name].get('trans'))
        if not turns and not slides:
            continue
        rots = _hold_side(rots) if turns else None
        bones[name] = dict(scale=None, rot=rots, trans=trans if slides else None)
    return dict(frames=len(per_frame), fps=fps, bones=bones, visible={}, events=[])


def _same(a, b, eps=1e-4):
    return all(abs(x - y) <= eps for x, y in zip(a, b)) or all(abs(x + y) <= eps for x, y in zip(a, b))


def _hold_side(keys):
    """Keys of rotations, each on the side of the one before."""
    out = [keys[0]]
    for f, q in keys[1:]:
        p = out[-1][1]
        if sum(a * b for a, b in zip(p, q)) < 0:
            q = tuple(-x for x in q)
        out.append((f, tuple(q)))
    return out


# ---- the importers' part --------------------------------------------------------------------------------------------------

def read_bicycle(romfs, root):
    """(parts, mesh, room model key) of Let's Go's bicycle as the Bike Shop's plan pins it, or None where this RomFS has none or the
    plan names none. Raises BikeNotFound where the mesh cannot be taken apart."""
    pinned = pinned_bicycle(root)
    if pinned is None:
        return None
    key, bone = pinned
    path = os.path.join(romfs, 'bin', 'field', 'model', *key.split('/')) + '.gfbmdl'
    if not os.path.exists(path):
        return None
    mesh = Mesh(gfbmdl.load(open(path, 'rb').read()), bone)
    return read_parts(mesh.P, mesh.tris), mesh, key


def rider_clips(romfs, root, motions, sea, red_pack, say=print):
    """RED's motions on the bicycle for the people importer: ({'Ride0000Idle': clip, 'Ride0000Walk': clip}, facts) or ({}, None)
    where this RomFS holds no bicycle. `motions`, `sea`: ride_rule.rider's answer (RED's riding motions on every kind; the water
    riders). Raises BikeNotFound where the bicycle or the rider's pose cannot be made; the caller keeps FireRed's refusal line."""
    import anim_names
    import gfpak
    import ride_rule
    found = read_bicycle(romfs, root)
    if found is None:
        return {}, None
    parts, _, _ = found
    files, own = ride_rule.player_model(red_pack)
    named = anim_names.resolve(files, gfpak.name_hashes(red_pack))
    stand = anim_names.pick(named, 'fi0001_wait01', 'wait01')
    base = {k: v for k, v in motions.items() if k.endswith('Idle') and int(k[4:8]) not in sea}
    if stand is None or not base:
        raise BikeNotFound('no standing motion or no land rider to start from')
    clips, report = bake(parts, own['bones'], base, stand, ride_rule.seat_depth(own), say=say)
    report['speed'] = round(float(ride_speed(parts, loop_frames())), 3)
    return clips, report
