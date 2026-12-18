"""cave-rock-cull (BUG-3d511dda): SF-10 drops a cave's rock triangle whose middle is on a cell FireRed walks unless it is a FLOOR face. The floor test of the
drop (terrain.floor_face_keys) read the average VERTEX normal, which a cliff's rounded normals lean up, so a steep wall drawn over a walkable cell was a 'floor key' and
was never dropped (Rock Tunnel 942 and Victory Road 3F 1442 such triangles); the census (scenery_proof) reads the triangle's own geometry. It reads the geometry now.
Made-up model, no game files."""
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as ilf  # noqa: E402
import scenery_kinds  # noqa: E402
import terrain  # noqa: E402


def model(tris, normal_y):
    """One mesh of a rock material: `tris` = [((x, y, z) x3)], each vertex carrying the normal (0, normal_y, 1 - normal_y)."""
    pos, nrm, faces = [], [], []
    for t in tris:
        base = len(pos)
        for v in t:
            pos.append(v)
            nrm.append((0.0, normal_y, max(0.0, 1.0 - normal_y)))
        faces += [base, base + 1, base + 2]
    data = b''.join(struct.pack('<3f', *p) + struct.pack('<3e', *n) for p, n in zip(pos, nrm))
    mesh = dict(attrs=[dict(type=0, fmt=0, count=3), dict(type=1, fmt=1, count=3)], data=data, polys=[dict(material=0, faces=faces)])
    return dict(groups=[dict(mesh=0)], meshes=[mesh], materials=[dict(name='cliff001_01_r010d01_gr')])


WALL = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 3.0, 0.0))      # stands upright: geometric normal y 0
FLOOR = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, 1.0))     # lies flat: geometric normal y 1


def key(t):
    return (round(sum(v[0] for v in t) / 3, 3), round(sum(v[2] for v in t) / 3, 3), round(max(v[1] for v in t), 3))


def test_a_steep_wall_with_rounded_normals_that_lean_up_is_no_floor_key():
    assert scenery_kinds.kind('cliff001_01_r010d01_gr') == 'rock', 'the made-up material is a rock'
    keys = terrain.floor_face_keys(model([WALL], 0.9))
    assert key(WALL) not in keys, 'an upright triangle is a wall whatever its vertex normals say'


def test_a_flat_rock_triangle_is_still_a_floor_key():
    assert key(FLOOR) in terrain.floor_face_keys(model([FLOOR], 0.9))
    assert key(FLOOR) in terrain.floor_face_keys(model([FLOOR], 1.0))


def test_the_setup_row_names_the_cave_maps_the_rule_reaches():
    rows = ilf.plan()
    reached = ilf.cave_rock_maps(ilf.MAPS, rows)
    assert reached, 'the maps whose table rows are caves'
    assert all(not ilf.MAPS[m].get('released') for m in reached)
    assert all(any(r['cave'] for r in rows[m]) for m in reached)
    row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'cave-steep-rock-over-a-walkable-cell-goes.json')
    assert os.path.exists(row), 'the row of 1.2.0 is missing'
    import json
    j = json.load(open(row, encoding='utf-8'))
    assert j['at'] == '1.2.0' and j['areas'] == reached
