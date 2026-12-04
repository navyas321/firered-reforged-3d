"""The bicycle's look (bike_rule.py, design 0.13.0 RD-7), on made-up meshes and a made-up skeleton: a bicycle's mesh is cut into its
wheels, crank, pedals, saddle and grips by rule, wherever it stands and whichever way it faces; the bicycle's own motions go round
together (a pedal opposite the other, a wheel GEAR turns a crank turn); a two-bone limb reaches a point and bends towards its pole.
The check over the real bicycle needs your own Let's Go files (FIRERED_LETSGO_ROMFS) and is skipped without them.
Run: python -I tools/letsgo/test_bike_rule.py"""
import math, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bike_rule

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')


class Builder:
    """A mesh made of separate shells (each its own vertices), in centimetres."""

    def __init__(self):
        self.P, self.T, self.names = [], [], []

    def box(self, lo, hi, name=''):
        (x0, y0, z0), (x1, y1, z1) = lo, hi
        v = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
        base = len(self.P)
        self.P += v
        for a, b, c in ((0, 1, 3), (0, 3, 2), (4, 6, 7), (4, 7, 5), (0, 4, 5), (0, 5, 1), (2, 3, 7), (2, 7, 6), (0, 2, 6), (0, 6, 4), (1, 5, 7), (1, 7, 3)):
            self.T.append((base + a, base + b, base + c))
        self.names.append(name)

    def segment(self, hub, r_in, r_out, a0, a1, half, arc=5):
        """A piece of a tyre between two angles (measured from the bottom), across the bicycle by +-half (x is across), with `arc`
        points along each edge (a real tyre's pieces are long arcs, which is what pins the wheel's radius)."""
        base = len(self.P)
        for r in (r_in, r_out):
            for i in range(arc):
                a = a0 + (a1 - a0) * i / (arc - 1)
                for dx in (-half, half):
                    self.P.append((hub[0] + dx, hub[1] - r * math.cos(a), hub[2] + r * math.sin(a)))
        for ring in (0, 1):
            for i in range(arc - 1):
                p = base + ring * 2 * arc + 2 * i
                self.T += [(p, p + 1, p + 2), (p + 1, p + 2, p + 3)]
        for i in range(arc):
            inner, outer = base + 2 * i, base + 2 * arc + 2 * i
            self.T += [(inner, inner + 1, outer), (inner + 1, outer, outer + 1)]
        self.names.append('tyre')


def made_up_bicycle(turn=0.0, at=(500.0, 0.0, 300.0)):
    """A small bicycle facing +z (x across it, y up), then turned about the vertical by `turn` radians and moved to `at`. A wheel is four
    tyre pieces, a hub and four spokes, all inside the wheel's disc; the frame's tubes run out of it."""
    b = Builder()
    R, hub_y = 30.0, 30.0
    for z in (-45.0, 45.0):
        for k in range(4):
            b.segment((0.0, hub_y, z), R - 3, R, k * math.pi / 2, (k + 1) * math.pi / 2, 2.0)
        b.box((-2, hub_y - 2, z - 2), (2, hub_y + 2, z + 2))
        for k in range(4):
            a = k * math.pi / 4
            b.box((-0.5, hub_y + 20 * math.sin(a) - 1, z + 20 * math.cos(a) - 1), (0.5, hub_y + 20 * math.sin(a) + 1, z + 20 * math.cos(a) + 1))
    # The frame: a top tube and a down tube (long), a seat tube, the fork running up from the front hub, the handlebar and its grips.
    b.box((-1.5, 60, -40), (1.5, 63, 41))
    b.box((-1.5, 30, -22), (1.5, 33, 45))
    b.box((-1.5, 30, -24), (1.5, 74, -22))
    b.box((-1.5, 30, 44), (1.5, 100, 46))
    b.box((-30, 96, 42), (30, 99, 48))
    for sx in (-1, 1):
        b.box((min(sx * 12, sx * 24), 94, 43), (max(sx * 12, sx * 24), 100, 49))
    # The saddle: narrow, high, in the rear half.
    b.box((-4, 72, -38), (4, 76, -22))
    # The crank (axle at y 30, z 0, midway between the hubs): a bolt, two arms and a pedal on each side, opposite each other, the left one forward and level.
    cz = 0.0
    b.box((5, 28, cz - 2), (8, 32, cz + 2), 'bolt')
    for side, phase in ((1, math.pi / 2), (-1, 3 * math.pi / 2)):
        py, pz = 30 + 11 * math.cos(phase), cz + 11 * math.sin(phase)
        b.box((min(side * 6, side * 9), 29, cz - 1), (max(side * 6, side * 9), 31, cz + 1), 'arm')
        b.box((min(side * 14, side * 19), py - 1.5, pz - 5), (max(side * 14, side * 19), py + 1.5, pz + 5), 'pedal')
    P = np.array(b.P, dtype=float)
    c, s = math.cos(turn), math.sin(turn)
    X = P[:, 0] * c + P[:, 2] * s + at[0]
    Z = -P[:, 0] * s + P[:, 2] * c + at[2]
    return np.stack([X, P[:, 1], Z], axis=1), np.array(b.T)


def test_a_stay_inside_the_wheel_or_near_the_crank_stays_with_the_frame():
    # A chain stay from the rear hub to the crank's axle lies inside the rear disc and inside the crank's reach: one bar, not
    # round about the axle, so it is frame and neither turns with the wheel nor with the crank.
    for turn in (0.0, 1.1):
        P, T = made_up_bicycle(turn)
        n0 = len(P)
        b = Builder()
        b.box((-8, 29, -45), (-6, 31, -17), 'stay')
        shift = np.array([500.0, 0.0, 300.0])
        c, s = math.cos(turn), math.sin(turn)
        B = np.array(b.P, dtype=float)
        B = np.stack([B[:, 0] * c + B[:, 2] * s, B[:, 1], -B[:, 0] * s + B[:, 2] * c], axis=1) + shift
        P2 = np.concatenate([P, B])
        T2 = np.concatenate([T, np.array(b.T) + n0])
        parts = bike_rule.read_parts(P2, T2)
        k = [i for i, sh in enumerate(parts.shells) if n0 in sh][0]
        assert parts.role[k] == 'frame', (turn, parts.role[k])
        roles = [parts.role[i] for i in range(len(parts.shells))]
        assert roles.count('wheel_rear') == 9 and roles.count('crank') == 3, roles


def test_the_parts_of_a_bicycle_are_found_wherever_it_stands_and_whichever_way_it_faces():
    for turn in (0.0, 0.6, 2.0, -1.3):
        P, T = made_up_bicycle(turn)
        parts = bike_rule.read_parts(P, T)
        roles = [parts.role[k] for k in range(len(parts.shells))]
        for role, count in (('wheel_front', 9), ('wheel_rear', 9), ('pedal_left', 1), ('pedal_right', 1)):
            assert roles.count(role) == count, (turn, role, roles.count(role))
        assert roles.count('crank') == 3, 'the bolt and the two arms are the crank'
        # In the bike frame: the front wheel ahead of the crank, the rear behind it, both on the ground, a wheelbase 90 apart.
        f, r = parts.wheels['front'], parts.wheels['rear']
        assert abs(f[1] - 30) < 1.5 and abs(r[1] - 30) < 1.5, (f, r)
        assert abs((f[0][2] - r[0][2]) - 90) < 1.0 and f[0][2] > 0 > r[0][2], (turn, f, r)
        # The crank's axle at y 30; the pedals opposite; the left one forward and the left grip on the left.
        assert abs(parts.crank['centre'][1] - 30) < 1.0, parts.crank
        assert abs(parts.crank['radius'] - 11) < 1.0, parts.crank
        assert abs(parts.pedals['left']['centre'][0]) > 10 and parts.pedals['left']['centre'][0] > 0 > parts.pedals['right']['centre'][0], parts.pedals
        assert abs(parts.saddle[1] - 76) < 1.0 and abs(parts.saddle[2] - (-30.0)) < 6.0, parts.saddle   # about 30 behind the crank (the seat tube's top is in the mean)
        assert parts.grips['left'][0] > 5 > -5 > parts.grips['right'][0], parts.grips
        assert parts.grips['left'][2] > 30 and parts.grips['left'][1] > 90, parts.grips
        # Round trip: the mesh's own points in the bike frame put the front hub where the parts say.
        Q = bike_rule.to_bike(parts, P)
        assert abs(Q[:, 1].min()) < 1e-6, 'the ground is y 0'


def test_a_mesh_that_is_not_separate_parts_is_refused_in_plain_words():
    b = Builder()
    b.box((0, 0, 0), (10, 10, 10))
    P, T = np.array(b.P, dtype=float), np.array(b.T)
    try:
        bike_rule.read_parts(P, T)
    except bike_rule.BikeNotFound as e:
        assert 'shell' in str(e)
    else:
        raise AssertionError('one block is no bicycle')
    # Two wheels but no crank: refused, naming it.
    P, T = made_up_bicycle()
    try:
        bike_rule.read_parts(P[: len(P) - 8 * 5], np.array([t for t in T if max(t) < len(P) - 8 * 5]))
    except bike_rule.BikeNotFound as e:
        assert str(e)
    else:
        raise AssertionError('a bicycle without pedals is refused')


def test_the_bicycles_motions_go_round_together():
    P, T = made_up_bicycle(0.8)
    parts = bike_rule.read_parts(P, T)
    n = bike_rule.loop_frames()
    first, last = bike_rule.motion(parts, 0, n), bike_rule.motion(parts, n, n)
    # One loop is one crank turn: the crank and the pedals are where they began, the wheel has turned GEAR times.
    assert abs(math.cos(first['crank']) - math.cos(last['crank'])) < 1e-9 and abs(last['wheel'] - bike_rule.GEAR * 2 * math.pi) < 1e-9
    for name in ('left', 'right'):
        assert np.allclose(first['pedals'][name], last['pedals'][name], atol=1e-6)
    # The pedals stay opposite each other round the axle all the way, and level (they only translate).
    B = np.array(parts.crank['centre'])
    for f in range(0, n, 5):
        mv = bike_rule.motion(parts, f, n)
        a, b = np.array(mv['pedals']['left']) - B, np.array(mv['pedals']['right']) - B
        assert np.allclose(a[1:], -b[1:], atol=1e-6) and abs(np.linalg.norm(a[1:]) - parts.crank['radius']) < 1.0
    # At rest the left pedal is forward and level, as the rider's idle wants it.
    idle = np.array(first['pedals']['left']) - B
    assert idle[2] > 0.9 * parts.crank['radius'] and abs(idle[1]) < 0.1 * parts.crank['radius'], idle
    # Forward pedalling: a quarter turn later the left pedal is at the bottom.
    q = np.array(bike_rule.motion(parts, n // 4, n)['pedals']['left']) - B
    assert q[1] < -0.9 * parts.crank['radius'], q
    # The ground passes at the wheel's own turning: GEAR turns of a wheel of radius r per loop.
    r = max(w[1] for w in parts.wheels.values())
    assert abs(bike_rule.ride_speed(parts, n) - bike_rule.GEAR * 2 * math.pi * r * 0.01 / (n / 60.0)) < 1e-9


def chain():
    """A made-up skeleton: Origin, Waist, then an arm of two bones along local +x (the Let's Go way: the bone's own x runs along it)."""
    def bone(name, parent, trans, rot=(0., 0., 0.)):
        return dict(name=name, parent=parent, trans=trans, rot=rot, scale=(1., 1., 1.), rigid=False)
    return [bone('Origin', -1, (0., 0., 0.)), bone('Waist', 0, (0., 80., 0.)), bone('LArm', 1, (0., 0., 8.)),
            bone('LForeArm', 2, (24., 0., 0.)), bone('LHand', 3, (26., 0., 0.))]


def test_a_two_bone_limb_reaches_its_point_and_bends_towards_its_pole():
    bones = chain()
    rig = bike_rule.Rig(bones)
    clip = dict(frames=1, fps=60, bones={}, visible={}, events=[])
    for target in ((10.0, 60.0, 30.0), (0.0, 70.0, 20.0), (-6.0, 85.0, 40.0)):
        locs = rig.locals_at(clip, 0)
        bike_rule._limb(rig, locs, ('LArm', 'LForeArm', 'LHand'), np.array(target), np.array([0.0, -1.0, 0.0]))
        w = rig.world(locs)
        end, mid, root = rig.pos(w, 'LHand'), rig.pos(w, 'LForeArm'), rig.pos(w, 'LArm')
        assert np.linalg.norm(end - np.array(target)) < 0.05, (target, end)
        assert abs(np.linalg.norm(mid - root) - 24) < 1e-6 and abs(np.linalg.norm(end - mid) - 26) < 1e-6, 'the bones keep their lengths'
        # The middle joint is on the pole's side of the line from the root to the end (the elbow down).
        line = (end - root) / np.linalg.norm(end - root)
        off = (mid - root) - line * np.dot(mid - root, line)
        assert off[1] < 0, (target, off)
    # Out of reach: the end stops as far as the limb goes, on the line towards the point.
    locs = rig.locals_at(clip, 0)
    bike_rule._limb(rig, locs, ('LArm', 'LForeArm', 'LHand'), np.array((0.0, 80.0, 300.0)), np.array([0.0, -1.0, 0.0]))
    w = rig.world(locs)
    reach = np.linalg.norm(rig.pos(w, 'LHand') - rig.pos(w, 'LArm'))
    assert 49.9 < reach <= 50.0, reach


def test_the_lean_and_the_seat_put_the_waist_where_the_saddle_is():
    bones = chain()
    rig = bike_rule.Rig(bones)
    clip = dict(frames=1, fps=60, bones={}, visible={}, events=[])
    P, T = made_up_bicycle(0.3)
    parts = bike_rule.read_parts(P, T)
    locs = rig.locals_at(clip, 0)
    bike_rule.seat_pose(rig, locs, parts, 10.0, (0.0, 0.0, parts.saddle[2] + 5.0))
    w = rig.world(locs)
    waist = rig.pos(w, 'Waist')
    assert abs(waist[1] - (parts.saddle[1] + 10.0)) < 1e-6 and abs(waist[2] - (parts.saddle[2] + 5.0)) < 1e-6 and abs(waist[0]) < 1e-6
    # A forward lean about the waist (up goes forward) swings a point ahead of it down, about the side axis (x stays).
    before = rig.pos(w, 'LArm')
    rig.rotate_world(locs, 'Waist', bike_rule._pitch(0.5))
    after = rig.pos(rig.world(locs), 'LArm')
    assert abs(after[0] - before[0]) < 1e-6 and after[1] < before[1] and np.linalg.norm(after - before) > 1.0, (before, after)


def test_the_real_bicycle_is_cut_into_wheels_crank_pedals_saddle_and_grips():
    if not ROMFS:
        print('SKIPPED test_the_real_bicycle...: no FIRERED_LETSGO_ROMFS')
        return
    root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    found = bike_rule.read_bicycle(ROMFS, root)
    assert found is not None, 'the Bike Shop plan names a bicycle and the room is in the RomFS'
    parts, mesh, room = found
    roles = [parts.role[k] for k in range(len(parts.shells))]
    assert roles.count('pedal_left') >= 1 and roles.count('pedal_right') >= 1 and roles.count('crank') >= 2
    assert sum(r.startswith('wheel_') for r in roles) >= 40, 'both wheels are many separate pieces'
    for name in ('front', 'rear'):
        assert 25 < parts.wheels[name][1] < 40, parts.wheels
    assert bike_rule.ride_speed(parts, bike_rule.loop_frames()) > 6.0, 'faster than the run: FireRed\'s bicycle speed'


if __name__ == '__main__':
    for k, v in list(globals().items()):
        if k.startswith('test_'):
            v()
            print('ok', k)
