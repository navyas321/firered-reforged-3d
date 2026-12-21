"""A door opens as Let's Go's own motion file opens it (card slide-door-two-halves).

The owner, 12-21, on a video of Viridian's Pokemon Center door: "The door doesn't work. That's a sliding door that opens from the middle."
Before, every door model was written as one piece: a sliding door slid its whole width along the wall, a hinged one swung 90 degrees. Let's Go
sets each door model beside a motion file (bin/field/model/anm/<door model>.gfbanm): the Center's and the Gym's models have two leaves, each
bound to a joint behind the doorway that turns 60 degrees; a Mart's glass slides along x; a house door turns 75 degrees.

These tests are made up (a model of two leaves, a motion file written here as a FlatBuffer in the layout the real ones were read in); the last
tests read your own Let's Go files (FIRERED_LETSGO_ROMFS) and are skipped without them.
usage: python -m pytest tools/letsgo/test_door_leaves.py
"""
import math
import os
import struct
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import door_panels as dp  # noqa: E402
import glb_merge  # noqa: E402
import gfbanm  # noqa: E402
import import_letsgo_kit as kit  # noqa: E402

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
S = 0.01


# ---- a motion file made by hand -------------------------------------------------------------------------------------------------------------

def build(root):
    """A FlatBuffer from nested dicts {slot: (kind, value)}: ('I', n) ('B', n) ('fff', (x, y, z)) inline; ('str', s) ('tab', dict) ('tabs', [dict])
    ('vech', [n]) ('vec3', [(x, y, z)]) ('vec6', [(a, b, c)]) by offset (written after their table, so every offset points forward)."""
    buf = bytearray(4)

    def align(n):
        while len(buf) % n:
            buf.append(0)

    def table(spec):
        align(4)
        size = {'I': 4, 'B': 1, 'fff': 12}
        fields, pos = {}, 4
        for slot in sorted(spec):
            k = spec[slot][0]
            n = size.get(k, 4)
            a = min(n, 4)
            pos = (pos + a - 1) // a * a
            fields[slot] = pos
            pos += n
        pos = (pos + 3) // 4 * 4
        nslots = max(spec) + 1 if spec else 0
        vt = len(buf)
        buf.extend(struct.pack('<HH', 4 + 2 * nslots, pos))
        for s in range(nslots):
            buf.extend(struct.pack('<H', fields.get(s, 0)))
        align(4)
        tp = len(buf)
        buf.extend(struct.pack('<i', tp - vt))
        buf.extend(bytes(pos - 4))
        refs = []
        for slot, (k, v) in spec.items():
            at = tp + fields[slot]
            if k == 'I':
                struct.pack_into('<I', buf, at, v)
            elif k == 'B':
                buf[at] = v
            elif k == 'fff':
                struct.pack_into('<fff', buf, at, *v)
            else:
                refs.append((at, k, v))
        for at, k, v in refs:
            align(4)
            target = len(buf)
            if k == 'str':
                b = v.encode()
                buf.extend(struct.pack('<I', len(b)) + b + b'\0')
            elif k == 'vec3':
                buf.extend(struct.pack('<I', len(v)) + b''.join(struct.pack('<fff', *x) for x in v))
            elif k == 'vec6':
                buf.extend(struct.pack('<I', len(v)) + b''.join(struct.pack('<HHH', *x) for x in v))
            elif k == 'vech':
                buf.extend(struct.pack('<I', len(v)) + struct.pack('<%dH' % len(v), *v))
            elif k == 'tab':
                struct.pack_into('<I', buf, at, table(v) - at)
                continue
            elif k == 'tabs':
                buf.extend(struct.pack('<I', len(v)) + bytes(4 * len(v)))
                struct.pack_into('<I', buf, at, target - at)
                for i, child in enumerate(v):
                    slot_at = target + 4 + 4 * i
                    align(4)
                    struct.pack_into('<I', buf, slot_at, table(child) - slot_at)
                continue
            struct.pack_into('<I', buf, at, target - at)
        return tp

    rp = table(root)
    struct.pack_into('<I', buf, 0, rp)
    return bytes(buf)


MAXV = 1 / (0x399E * math.sqrt(2.0))


def packed_yaw(angle):
    """The three ushorts gfbanm.packed_quat reads as a turn of `angle` radians about y (the form with w the rebuilt component)."""
    y, w = math.sin(angle / 2), math.cos(angle / 2)
    sign = 1 if w >= 0 else -1
    pack = lambda v: ((1 << 14) | v) if v >= 0 else v + 0x4000
    num = (pack(0) << 30) | (pack(round(sign * y / MAXV)) << 15) | pack(0)
    cq = (num << 3) | 3 | (0 if sign > 0 else 4)
    return (cq & 0xFFFF, (cq >> 16) & 0xFFFF, (cq >> 32) & 0xFFFF)


def packed_quat_xy(x, y):
    """A turn about x and y at once (w the rebuilt component): what a motion this importer does not read looks like."""
    w = math.sqrt(1 - x * x - y * y)
    pack = lambda v: ((1 << 14) | v) if v >= 0 else v + 0x4000
    num = (pack(0) << 30) | (pack(round(y / MAXV)) << 15) | pack(round(x / MAXV))
    cq = (num << 3) | 3
    assert w > 0
    return (cq & 0xFFFF, (cq >> 16) & 0xFFFF, (cq >> 32) & 0xFFFF)


def rot_track(frames, angles):
    return {3: ('B', 3), 4: ('tab', {0: ('vech', frames), 1: ('vec6', [packed_yaw(a) for a in angles])})}


def trans_track(frames, points):
    return {5: ('B', 3), 6: ('tab', {0: ('vech', frames), 1: ('vec3', points)})}


def fixed_trans(point):
    return {5: ('B', 1), 6: ('tab', {0: ('fff', point)})}


def clip(bones, frames=11):
    """A motion file of `frames` frames at 30 a second; `bones` = [(name, {the bone's track fields})]."""
    return build({0: ('tab', {1: ('I', frames), 2: ('I', 30)}),
                  1: ('tab', {0: ('tabs', [{0: ('str', n), **tracks} for n, tracks in bones])})})


def centre_door_clip():
    """Let's Go's Center door as read from the game's files: two joints at (0, 0, -64), the left turning to -60 degrees and the right to +60."""
    angles = [-math.radians(60), math.radians(60)]
    return clip([('L_joint', {**rot_track([0, 10], [0.0, angles[0]]), **fixed_trans((0.0, 0.0, -64.0))}),
                 ('R_joint', {**rot_track([0, 10], [0.0, angles[1]]), **fixed_trans((0.0, 0.0, -64.0))})])


# ---- a door model made by hand ------------------------------------------------------------------------------------------------------------

def made_model(joints, leaf_cols):
    """A model of the file's shape: `joints` = [(name, (x, y, z))] bones of type 1 (after one of type 0), one mesh of one triangle per entry of
    `leaf_cols` = [(joint number, [three corners])]; every corner is bound to its mesh's joint."""
    bones = [dict(name='model', type=0, parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))]
    bones += [dict(name=n, type=1, parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=t) for n, t in joints]
    meshes = [dict(polys=[dict(material=0, faces=[0, 1, 2])], cols={0: corners, 1: [(0.0, 0.0, 1.0, 1.0)] * 3, 3: [(0.1, 0.1)] * 3,
                                                                  11: [(bone, 0, 0, 0)] * 3}) for bone, corners in leaf_cols]
    return dict(textures=['glass'], bones=bones, groups=[dict(mesh=i) for i in range(len(meshes))], meshes=meshes,
                materials=[dict(name='glass', shader='FieldObjectShader', maps=[('Texture01', 0)], values={}, colors={}, switches={})])


def use_model(monkeypatch, model):
    monkeypatch.setattr(kit.gfbmdl, 'load', lambda d: model)
    monkeypatch.setattr(kit, 'decode_vertices', lambda mesh: (3, mesh['cols']))


# The Center's shape: the left leaf spans x -100 to -10 and the right 10 to 100, both 10 deep at z 10; their joints are behind the doorway (z -60).
LEFT = [(-100.0, 0.0, 10.0), (-10.0, 0.0, 10.0), (-10.0, 100.0, 10.0)]
RIGHT = [(100.0, 0.0, 10.0), (10.0, 0.0, 10.0), (10.0, 100.0, 10.0)]      # the left leaf's mirror image
CENTRE = made_model([('L_joint', (0.0, 0.0, -60.0)), ('R_joint', (0.0, 0.0, -60.0))], [(1, LEFT), (2, RIGHT)])


def flat(points):
    return [c for p in points for c in p]


def top_nodes(path):
    """The top nodes of a written file as (name, translation, [positions of the triangles' corners, in the glb's units])."""
    j, b = glb_merge.read(path)
    out = []
    for n in j['scenes'][0]['nodes']:
        node = j['nodes'][n]
        corners = []
        for p in j['meshes'][node['mesh']]['primitives']:
            vals, width, _ = glb_merge.accessor_values(j, b, p['attributes']['POSITION'])
            corners += [tuple(vals[i:i + 3]) for i in range(0, len(vals), 3)]
        out.append((node['name'], node.get('translation'), corners))
    return out


def test_a_door_of_two_leaves_is_written_as_one_node_per_leaf_each_at_its_joint(monkeypatch, tmp_path):
    use_model(monkeypatch, CENTRE)
    out = str(tmp_path / 'door.glb')
    info = kit.whole_model(b'', str(tmp_path), out, keep_origin=True, split=True)
    nodes = top_nodes(out)
    assert [n[0] for n in nodes] == ['leaf0', 'leaf1']
    assert [n[1] for n in nodes] == [[0.0, 0.0, -0.6], [0.0, 0.0, -0.6]], 'each at its own joint, in the glb units'
    # the left leaf's three corners, counted from its joint: x -100..-10, z 10 - (-60) = 70
    assert flat(nodes[0][2]) == pytest.approx(flat([(-1.0, 0.0, 0.7), (-0.1, 0.0, 0.7), (-0.1, 1.0, 0.7)]), abs=1e-6)
    assert flat(nodes[1][2]) == pytest.approx(flat([(1.0, 0.0, 0.7), (0.1, 0.0, 0.7), (0.1, 1.0, 0.7)]), abs=1e-6)
    assert sum(len(n[2]) for n in nodes) == 6, 'every triangle of the model is in exactly one leaf'
    assert [(l['bone'], l['name'], l['triangles']) for l in info['leaves']] == [(1, 'L_joint', 1), (2, 'R_joint', 1)]


def test_a_triangle_goes_to_the_bone_most_of_its_corners_are_bound_to(monkeypatch, tmp_path):
    model = made_model([('L_joint', (0.0, 0.0, -60.0)), ('R_joint', (0.0, 0.0, -60.0))], [(1, LEFT), (2, RIGHT)])
    model['meshes'][0]['cols'][11] = [(1, 0, 0, 0), (2, 0, 0, 0), (1, 0, 0, 0)]      # two corners of the first triangle on the left joint, one on the right
    model['meshes'][1]['cols'][11] = [(1, 0, 0, 0), (2, 0, 0, 0), (2, 0, 0, 0)]
    use_model(monkeypatch, model)
    info = kit.whole_model(b'', str(tmp_path), str(tmp_path / 'door.glb'), keep_origin=True, split=True)
    assert [(l['bone'], l['triangles']) for l in info['leaves']] == [(1, 1), (2, 1)]


def test_a_model_is_written_whole_as_before_unless_it_is_to_be_split(monkeypatch, tmp_path):
    use_model(monkeypatch, CENTRE)
    out = str(tmp_path / 'door.glb')
    info = kit.whole_model(b'', str(tmp_path), out, keep_origin=True)
    assert info['leaves'] is None
    nodes = top_nodes(out)
    assert len(nodes) == 1 and nodes[0][1] is None and len(nodes[0][2]) == 6


def posed(path, keys_of, amount):
    """Where the corners of each leaf stand when `amount` open, by the same rule the game poses a leaf by: its node turned about y by the turn at the frame
    and moved by the shift, between two keys evenly (door_anim::leaf_pose); in the glb's units, from the door's own origin."""
    last = max(k[0] for keys in keys_of for k in keys)
    out = []
    for (name, place, corners), keys in zip(top_nodes(path), keys_of):
        f = amount * last
        k = max(i for i, key in enumerate(keys) if key[0] <= f)
        a, b = keys[k], keys[min(k + 1, len(keys) - 1)]
        w = 0.0 if b[0] == a[0] else (f - a[0]) / (b[0] - a[0])
        turn = a[1] + (b[1] - a[1]) * w
        shift = [x + (y - x) * w for x, y in zip(a[2], b[2])]
        c, s = math.cos(turn), math.sin(turn)
        out.append([(place[0] + shift[0] + p[0] * c + p[2] * s, place[1] + shift[1] + p[1], place[2] + shift[2] - p[0] * s + p[2] * c) for p in corners])
    return out


def test_at_open_the_left_leafs_middle_has_gone_left_and_the_rights_right_mirrored_and_shut_they_stand_as_laid(monkeypatch, tmp_path):
    use_model(monkeypatch, CENTRE)
    out = str(tmp_path / 'door.glb')
    info = kit.whole_model(b'', str(tmp_path), out, keep_origin=True, split=True)
    anim = gfbanm.load(centre_door_clip())
    leaves, length = dp.motion(anim, info['leaves'], info['unit'])
    assert length == 10
    keys = [l['keys'] for l in leaves]
    # shut: every corner is where the model has it (x, y and z of the glb: the model's units times 0.01)
    shut = posed(out, keys, 0.0)
    assert flat(shut[0]) == pytest.approx(flat([(-1.0, 0.0, 0.1), (-0.1, 0.0, 0.1), (-0.1, 1.0, 0.1)]), abs=1e-5)
    assert flat(shut[1]) == pytest.approx(flat([(1.0, 0.0, 0.1), (0.1, 0.0, 0.1), (0.1, 1.0, 0.1)]), abs=1e-5)
    # open: the leaf's middle (x -55 and 55) has gone outwards, and the one is the other's mirror image
    opened = posed(out, keys, 1.0)
    mid = lambda corners: tuple(sum(p[i] for p in corners) / 3 for i in range(3))
    left, right = mid(opened[0]), mid(opened[1])
    assert left[0] < mid(shut[0])[0] - 0.3 and right[0] > mid(shut[1])[0] + 0.3, 'the left leaf went left, the right leaf went right'
    assert left == pytest.approx((-right[0], right[1], right[2]), abs=1e-5), 'mirror images'
    assert left[2] < mid(shut[0])[2] - 0.3, 'both went round behind the doorway'
    # the leaf was turned by the 60 degrees the file says: its near and far corners keep their distance (a turn, not a slide or a stretch)
    assert math.dist(opened[0][0], opened[0][1]) == pytest.approx(math.dist(shut[0][0], shut[0][1]), abs=1e-5)


def test_the_keys_are_read_from_the_motion_file_as_it_has_them():
    anim = gfbanm.load(centre_door_clip())
    leaves = [dict(name='L_joint', joint=(0.0, 0.0, -60.0), rot=(0.0, 0.0, 0.0)), dict(name='R_joint', joint=(0.0, 0.0, -60.0), rot=(0.0, 0.0, 0.0))]
    made, length = dp.motion(anim, leaves, S)
    assert length == 10
    assert [(m['node'], m['joint'], m['place']) for m in made] == [('leaf0', 'L_joint', [0.0, 0.0, -0.6]), ('leaf1', 'R_joint', [0.0, 0.0, -0.6])]
    for m, sign in zip(made, (-1, 1)):
        assert [k[0] for k in m['keys']] == [0, 10], 'the file has a key at each end: none is made up between them'
        assert m['keys'][0][1:] == [0.0, [0.0, 0.0, 0.0]]
        assert m['keys'][1][1] == pytest.approx(sign * math.radians(60), abs=1e-3)
        assert m['keys'][1][2] == [0.0, 0.0, 0.0], 'a joint that only turns is not moved'


def test_a_one_leaf_slide_is_the_files_shift_from_the_laid_pose_in_the_glb_units():
    anim = gfbanm.load(clip([('glass_joint', trans_track([0, 5, 10], [(0.0, 0.0, 0.0), (51.0, 0.0, 0.0), (102.0, 0.0, 0.0)]))]))
    made, length = dp.motion(anim, [dict(name='glass_joint', joint=(0.0, 0.0, 0.0), rot=(0.0, 0.0, 0.0))], S)
    assert length == 10
    assert made[0]['keys'] == [[0, 0.0, [0.0, 0.0, 0.0]], [5, 0.0, [0.51, 0.0, 0.0]], [10, 0.0, [1.02, 0.0, 0.0]]]


def test_a_swing_is_the_files_own_angle_not_a_quarter_turn():
    anim = gfbanm.load(clip([('door_joint', {**rot_track([0, 10], [0.0, -math.radians(75)]), **fixed_trans((0.0, 0.0, 0.0))})]))
    made, _ = dp.motion(anim, [dict(name='door_joint', joint=(0.0, 0.0, 0.0), rot=(0.0, 0.0, 0.0))], S)
    assert made[0]['keys'][-1][1] == pytest.approx(-math.radians(75), abs=1e-3)
    assert abs(made[0]['keys'][-1][1]) < math.pi / 2 - 0.2, 'not 90 degrees'


def test_a_joint_laid_turned_and_a_file_that_starts_moved_are_read_from_the_laid_pose():
    # town006_door02's right joint is laid turned and its file turns it from there; a file whose first key is already off the joint's own place
    # (town008_door03: 20 units) moves the door by the keys' difference from the first: it stands as laid when shut
    anim = gfbanm.load(clip([('R_joint', {**rot_track([0, 10], [1.0, 0.4]), **trans_track([0, 10], [(5.0, 0.0, -20.0), (5.0, 0.0, -20.0)])})]))
    made, _ = dp.motion(anim, [dict(name='R_joint', joint=(5.0, 0.0, 0.0), rot=(0.0, 1.0, 0.0))], S)
    assert made[0]['keys'][0] == [0, 0.0, [0.0, 0.0, 0.0]]
    assert made[0]['keys'][1][1] == pytest.approx(-0.6, abs=1e-3), 'the turn from the first key, not from the model'
    assert made[0]['keys'][1][2] == [0.0, 0.0, 0.0]


def test_a_bone_the_file_does_not_move_has_no_keys_and_stands():
    anim = gfbanm.load(centre_door_clip())
    made, _ = dp.motion(anim, [dict(name='frame_joint', joint=(0.0, 0.0, 0.0), rot=(0.0, 0.0, 0.0))], S)
    assert made[0]['keys'] == []


def test_a_motion_that_turns_about_another_axis_is_refused_by_name():
    bad = clip([('door_joint', {3: ('B', 3), 4: ('tab', {0: ('vech', [0, 10]), 1: ('vec6', [packed_yaw(0.0), packed_quat_xy(0.3, 0.2)])}), **fixed_trans((0.0, 0.0, 0.0))})])
    with pytest.raises(dp.DoorPanelError, match='the motion of door_joint turns about an axis other than y'):
        dp.motion(gfbanm.load(bad), [dict(name='door_joint', joint=(0.0, 0.0, 0.0), rot=(0.0, 0.0, 0.0))], S)
    with pytest.raises(dp.DoorPanelError, match='the joint door_joint of the door model is turned about an axis other than y'):
        dp.motion(gfbanm.load(centre_door_clip()), [dict(name='door_joint', joint=(0.0, 0.0, 0.0), rot=(0.4, 0.0, 0.0))], S)
    scaled = clip([('door_joint', {1: ('B', 1), 2: ('tab', {0: ('fff', (2.0, 1.0, 1.0))})})])
    with pytest.raises(dp.DoorPanelError, match='scales it'):
        dp.motion(gfbanm.load(scaled), [dict(name='door_joint', joint=(0.0, 0.0, 0.0), rot=(0.0, 0.0, 0.0))], S)


# ---- export_models: the file beside the model, none, a broken one -----------------------------------------------------------------------------

def fake_romfs(monkeypatch, tmp_path, anm=None):
    """A Let's Go folder with a door model `town_door01` in the buildmodel pack (read by the made model) and, when `anm` is given, its motion file."""
    import gfpak
    romfs = str(tmp_path / 'romfs')
    os.makedirs(os.path.join(romfs, dp.MOTION_DIR))
    if anm is not None:
        open(os.path.join(romfs, dp.MOTION_DIR, 'town_door01.gfbanm'), 'wb').write(anm)
    monkeypatch.setattr(gfpak, 'read', lambda path: [(gfpak.fnv1a64(dp.MODEL_DIR + 'town_door01.gfbmdl'), b'')])
    dp._FILES.clear()
    dp._NOT_EXPORTED.clear()
    dp._NO_MOTION_SAID.clear()
    texdir = str(tmp_path / 'tex')
    os.makedirs(texdir)
    return romfs, texdir


def test_a_door_model_with_a_motion_file_is_split_and_carries_the_motion(monkeypatch, tmp_path):
    use_model(monkeypatch, CENTRE)
    romfs, texdir = fake_romfs(monkeypatch, tmp_path, anm=build_for_town())
    made = dp.export_models(romfs, texdir, str(tmp_path), ['town_door01'], prefix='m_')['town_door01']
    assert [l['node'] for l in made['leaves']] == ['leaf0', 'leaf1'] and made['length'] == 10
    assert [n[0] for n in top_nodes(made['file'])] == ['leaf0', 'leaf1']
    assert made['bounds'] == [[-100.0, 0.0, 10.0], [100.0, 100.0, 10.0]], 'the box and the middle are the whole model as before'


def build_for_town():
    angles = [-math.radians(60), math.radians(60)]
    return clip([('L_joint', rot_track([0, 10], [0.0, angles[0]])), ('R_joint', rot_track([0, 10], [0.0, angles[1]]))])


def test_a_door_model_with_no_motion_file_is_written_whole_as_before_and_named_once(monkeypatch, tmp_path):
    use_model(monkeypatch, CENTRE)
    romfs, texdir = fake_romfs(monkeypatch, tmp_path)
    log = []
    made = dp.export_models(romfs, texdir, str(tmp_path), ['town_door01'], prefix='a_', log=log.append)['town_door01']
    assert made['leaves'] is None and len(top_nodes(made['file'])) == 1
    dp.export_models(romfs, texdir, str(tmp_path), ['town_door01'], prefix='b_', log=log.append)
    assert log == ['door panels: the door model town_door01 has no motion file in the game files: its door keeps the movement of one piece']


def test_a_broken_motion_file_is_a_door_panel_error_so_the_map_is_made_with_no_door_panels(monkeypatch, tmp_path):
    use_model(monkeypatch, CENTRE)
    romfs, texdir = fake_romfs(monkeypatch, tmp_path, anm=b'\x00\x01\x02')
    with pytest.raises(dp.DoorPanelError, match='the motion file of the door model town_door01 cannot be read'):
        dp.export_models(romfs, texdir, str(tmp_path), ['town_door01'])
    import import_letsgo_field as field
    log = []
    got, why = field.door_step('town', 'the door panels of the map', lambda: dp.export_models(romfs, texdir, str(tmp_path), ['town_door01']), log.append)
    assert got is None and 'cannot be read' in why and len(log) == 1


# ---- the record the importer writes ------------------------------------------------------------------------------------------------------------

def test_a_panel_record_carries_the_motion_of_its_door_model_and_one_without_carries_none(tmp_path):
    import test_door_panels as t
    field = t.field
    leaves = [dict(node='leaf0', joint='L_joint', place=[0.0, 0.0, -0.6], keys=[[0, 0.0, [0, 0, 0]], [10, -1.047198, [0, 0, 0]]]),
              dict(node='leaf1', joint='R_joint', place=[0.0, 0.0, -0.6], keys=[[0, 0.0, [0, 0, 0]], [10, 1.047198, [0, 0, 0]]])]

    class WithMotion(t.FakeModels):
        def door_model(self, mid, name):
            return dict(super().door_model(mid, name), leaves=leaves, length=10)
    for models, want in ((WithMotion, True), (t.FakeModels, False)):
        log, seen = [], {}
        with t.merging(seen):
            out = str(tmp_path / ('with' if want else 'without'))
            os.makedirs(out)
            rec = dict(name='town001_00', root=(0.0, 0.0, 0.01), doors=[t.importer_door(0, t.PALLET_FRAMES[0])])
            jobs = [(rec, rec['doors'][0], (10.0, 20.0, 0.01), 0.5, None, ((3, 4),))]
            _, rep = field.door_panel_entry('town', jobs, models(t.PALLET_DOORS[:1]), out, log.append, t.door_fm(normal=[(3, 4)]))
        (record,) = rep['doors']
        if want:
            assert record['leaves'] == leaves and record['length'] == 10
        else:
            assert 'leaves' not in record and 'length' not in record, 'a door with no motion keeps the record it had'


# ---- the player's own files ----------------------------------------------------------------------------------------------------------------------

needs_files = pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS or ''), reason='needs your own Let\'s Go files (FIRERED_LETSGO_ROMFS)')


@needs_files
def test_the_centres_and_the_gyms_doors_are_two_leaves_that_turn_sixty_degrees_outwards_in_the_game_files():
    import gfbmdl
    import gfpak
    files = dict(gfpak.read(os.path.join(ROMFS, 'bin', 'archive', 'field', 'buildmodel.gfpak')))
    for name, joint_z in (('combldg_pc_door01', -64.0), ('combldg_gym_door01', -74.0)):
        m = gfbmdl.load(files[gfpak.fnv1a64(dp.MODEL_DIR + name + '.gfbmdl')])
        joints = [b for b in m['bones'] if b['type'] == 1 and b['name'].endswith('_joint') and ('_L_' in b['name'] or '_R_' in b['name'])]
        assert len(joints) == 2 and all(abs(b['trans'][2] - joint_z) < 0.01 for b in joints), name
        anim = gfbanm.load(dp.motion_file(ROMFS, name))
        keys = {b['name']: dp.leaf_keys(anim, dict(name=b['name'], joint=b['trans'], rot=b['rot']), S) for b in joints}
        left = [k for n, k in keys.items() if '_L_' in n][0]
        right = [k for n, k in keys.items() if '_R_' in n][0]
        assert left[-1][1] == pytest.approx(-math.radians(60), abs=2e-3) and right[-1][1] == pytest.approx(math.radians(60), abs=2e-3), name


@needs_files
def test_every_door_model_with_a_motion_file_reads_and_every_door_model_of_the_placement_is_one_of_them_or_named():
    import gfbmdl
    import gfpak
    files = dict(gfpak.read(os.path.join(ROMFS, 'bin', 'archive', 'field', 'buildmodel.gfpak')))
    names = sorted({i['model'] for found in dp.instances(ROMFS).values() for i in found})
    assert names
    without = []
    for name in names:
        raw = dp.motion_file(ROMFS, name)
        if raw is None:
            without.append(name)
            continue
        m = gfbmdl.load(files[gfpak.fnv1a64(dp.MODEL_DIR + name + '.gfbmdl')])
        anim = gfbanm.load(raw)
        # every joint the vertices are bound to is a bone of the model and reads (a turn about y, no scale, or it is refused by name)
        used = {int(c[0]) for g in m['groups'] for c in __import__('gf2glb').decode_vertices(m['meshes'][g['mesh']])[1][11]}
        leaves = [dict(name=m['bones'][b]['name'], joint=m['bones'][b]['trans'], rot=m['bones'][b]['rot']) for b in sorted(used)]
        made, length = dp.motion(anim, leaves, S)
        assert length == 10 and made, name
    print('door models of the placement with no motion file:', without)


# ---- the Setup row -------------------------------------------------------------------------------------------------------------------------------

def test_the_setup_row_names_maps_of_the_importer_once_each_and_says_what_a_player_gets():
    import json
    import import_letsgo_field as f
    row = json.load(open(os.path.join(HERE, '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'a-door-opens-as-lets-go-opens-it.json'), encoding='utf-8'))
    assert row['id'] == 'a-door-opens-as-lets-go-opens-it' and row['at'] == '1.2.2'
    maps = set(f.plan()) | set(f.sevii_made(f.world()))
    assert row['areas'] == sorted(set(row['areas'])) and set(row['areas']) <= maps, 'every area is a map of the importer, named once'
    assert {'pallet', 'viridian', 'pewter', 'route2'} <= set(row['areas']), 'the maps of the Centers, Gyms and houses'
    assert 'open from the middle' in row['gains'] and 'swing' in row['gains']
