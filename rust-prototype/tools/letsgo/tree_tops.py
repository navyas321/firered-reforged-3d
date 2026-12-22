"""Rule T (reports/design-no-plan-1222.md section 5, BUG-fe5e733b): a tree ends in leaves. Let's Go's forest has no crown for its thick trunk (its camera never
shows the tops), so a trunk its leaves do not close is cut and given a crown made from leaf fans by rule. Pure geometry in tiles, y up: a triangle is three
(x, y, z) points."""
import math
import statistics

import area_rules

NEAR_AXIS = 1.0        # a leaf this near the trunk's axis, horizontally, hides its end from that side
UNDER_TOP = 0.5        # leaves count from this far under the trunk's top
SIDES_HIDDEN = 6       # of eight directions
CROWN_OVER_FOOT = 4.5  # a map with no closed tree: the crown's height over the foot
ROOT_UNDER_CUT = 0.3
TILT = math.radians(10)    # each fan of the ring leans its outer end down by this
RING = 6
WALKED_CLEAR = 2.0     # no made leaf lies lower than this over a walked cell


def axis_of(trunk):
    pts = [v for t in trunk for v in t]
    return (min(p[0] for p in pts) + max(p[0] for p in pts)) / 2, (min(p[2] for p in pts) + max(p[2] for p in pts)) / 2


def top_of(tris):
    return max(v[1] for t in tris for v in t)


def _covers(tri, x, z):
    (ax, _, az), (bx, _, bz), (cx, _, cz) = tri
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-12:
        return False
    a = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
    b = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
    return min(a, b, 1 - a - b) >= -1e-9


def closed(trunk, leaves, top=None):
    """Whether the leaves hide the trunk's end: leaf lies over the trunk's middle above its top, and within NEAR_AXIS of its axis in SIDES_HIDDEN of eight
    directions between UNDER_TOP under the top and above it. No height limit: a short stump is judged too."""
    top = top_of(trunk) if top is None else top
    x, z = axis_of(trunk)
    if not any(_covers(t, x, z) and max(v[1] for v in t) >= top for t in leaves):
        return False
    hidden = set()
    for t in leaves:
        for p in list(t) + [tuple(sum(v[k] for v in t) / 3 for k in range(3))]:
            dx, dz = p[0] - x, p[2] - z
            if p[1] >= top - UNDER_TOP and 1e-6 < math.hypot(dx, dz) <= NEAR_AXIS:
                hidden.add(int(math.floor((math.atan2(dz, dx) + math.pi) / (math.pi / 4))) % 8)
    return len(hidden) >= SIDES_HIDDEN


def fans(leaves):
    """The leaf fans: triangles joined by a shared place, each a list."""
    out = {}
    for tri, group in zip(leaves, area_rules._vertex_groups(leaves)):
        out.setdefault(group, []).append(tri)
    return list(out.values())


def highest_fan(leaves):
    return max(fans(leaves), key=top_of) if leaves else None


def fan_root(fan, axis):
    """The fan's own vertex nearest its tree's axis: where it grows from."""
    return min((v for t in fan for v in t), key=lambda v: (math.hypot(v[0] - axis[0], v[2] - axis[1]), v[1]))


def placement(fan, root, at, yaw, tilt):
    """The fan moved so that `root` lies at `at`, pointing to `yaw` (radians from +x toward +z), its outer end leant down by `tilt`."""
    pts = [v for t in fan for v in t]
    cx, cz = sum(p[0] for p in pts) / len(pts) - root[0], sum(p[2] for p in pts) / len(pts) - root[2]
    turn = yaw - math.atan2(cz, cx)
    out = []
    for t in fan:
        moved = []
        for v in t:
            x, y, z = v[0] - root[0], v[1] - root[1], v[2] - root[2]
            x, z = x * math.cos(turn) - z * math.sin(turn), x * math.sin(turn) + z * math.cos(turn)
            along, across = x * math.cos(yaw) + z * math.sin(yaw), -x * math.sin(yaw) + z * math.cos(yaw)
            along, y = along * math.cos(tilt) + y * math.sin(tilt), y * math.cos(tilt) - along * math.sin(tilt)
            moved.append((at[0] + along * math.cos(yaw) - across * math.sin(yaw), at[1] + y, at[2] + along * math.sin(yaw) + across * math.cos(yaw)))
        out.append(tuple(moved))
    return out


def middle(fan, root, at):
    """The upright fan over the trunk's middle: the fan moved so that its own middle, seen from above, lies on the axis and its root's height at `at`."""
    pts = [v for t in fan for v in t]
    cx, cz = (min(p[0] for p in pts) + max(p[0] for p in pts)) / 2, (min(p[2] for p in pts) + max(p[2] for p in pts)) / 2
    return [tuple((v[0] - cx + at[0], v[1] - root[1] + at[1] + ROOT_UNDER_CUT, v[2] - cz + at[2]) for v in t) for t in fan]


def over_walked(fm, ground, fan):
    """`fan` raised until no vertex over a walked cell lies under WALKED_CLEAR above that ground."""
    lack = 0.0
    for t in fan:
        for x, y, z in t:
            if area_rules.walkable(fm, *area_rules.cell_of(x, z)):
                lack = max(lack, ground(x, z) + WALKED_CLEAR - y)
    return [tuple((x, y + lack, z) for x, y, z in t) for t in fan] if lack > 0 else fan


def crown(fan, axis, fan_axis, cut, fm, ground):
    """The made crown: RING copies of the fan round the axis, their roots ROOT_UNDER_CUT under the cut and leant out, and one upright over the middle."""
    root = fan_root(fan, fan_axis)
    at = (axis[0], cut - ROOT_UNDER_CUT, axis[1])
    copies = [placement(fan, root, at, math.tau * k / RING, TILT) for k in range(RING)] + [middle(fan, root, at)]
    return [over_walked(fm, ground, c) for c in copies]


def plan(trees, fm, ground):
    """`trees`: [dict(trunk=[triangle], leaves=[triangle])] as they stand after every cut (D-1165's cut of low leaves runs first). For each, in order:
    None where its leaves already close it (nothing changes), else dict(cut=height the trunk ends at, crown=[fan copy], fan_of=index of the tree whose
    fan was taken). A tree with no leaf of its own takes the fan of the nearest tree that has one; None for every open tree of a map with no leaf at all."""
    shut = [bool(t['trunk']) and closed(t['trunk'], t['leaves']) for t in trees]
    tops = [top_of(t['trunk']) for t, s in zip(trees, shut) if s]
    usual = statistics.median(tops) if tops else None
    # (an open tree's leaves are side fans; a closed tree's crown is one piece, taken only where no open tree has a fan)
    with_leaves = [i for i, t in enumerate(trees) if t['leaves'] and t['trunk'] and not shut[i]] or [i for i, t in enumerate(trees) if t['leaves'] and t['trunk']]
    out = []
    for i, t in enumerate(trees):
        if not t['trunk'] or shut[i] or not with_leaves:
            out.append(None)
            continue
        axis = axis_of(t['trunk'])
        src = i if t['leaves'] else min(with_leaves, key=lambda j: math.dist(axis, axis_of(trees[j]['trunk'])))
        foot = min(v[1] for tri in t['trunk'] for v in tri)
        cut = min(top_of(t['trunk']), usual if usual is not None else foot + CROWN_OVER_FOOT)
        out.append(dict(cut=cut, fan_of=src, crown=crown(highest_fan(trees[src]['leaves']), axis, axis_of(trees[src]['trunk']), cut, fm, ground)))
    return out
