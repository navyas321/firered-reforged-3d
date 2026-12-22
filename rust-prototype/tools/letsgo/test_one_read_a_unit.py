"""One wet unit read a map's files again in every step (the line's follow, 12-22 18:02: three of six workers stood in a glb's parse at once). The unit is one
block of kept parses, the accessors come out of the bytes as an array, and the lips ask only the faces of their own cell."""
import os

import numpy as np

import harbour_rules
import hung_layers
import import_letsgo_field as field
import world_fit
import test_import_speed as speed


def made(tmp_path, seed, age=True):
    path = speed.GlbTrianglesSame().made(str(tmp_path), seed, False, True)
    if age:
        t = os.stat(path).st_mtime - 100
        os.utime(path, (t, t))
    return path


def test_an_inner_block_keeps_to_the_outer_ones_entries_and_a_file_written_in_between_is_read_anew(tmp_path):
    a, b = made(tmp_path, 1), made(tmp_path, 2)
    with world_fit.kept_parses():
        with world_fit.kept_parses():
            world_fit.glb_triangles(a, materials=True)
        before = world_fit.PARSES
        world_fit.glb_triangles(a, materials=True)
        assert world_fit.PARSES == before
        with open(a, 'wb') as f, open(b, 'rb') as g:
            f.write(g.read())
        assert world_fit.glb_triangles(a, materials=True) == speed.glb_triangles_old(b, materials=True)
    assert getattr(world_fit._kept, 'cache', None) is None


def test_every_step_of_a_wet_unit_reads_inside_one_block(tmp_path, monkeypatch):
    seen = []

    def step(*a, **k):
        seen.append(getattr(world_fit._kept, 'cache', None))
        return False
    for module in ('wet_rules', 'rock_tips', 'hung_layers', 'low_over_walked', 'ledge_paving', 'riser_skirt', 'cave_mouth', 'entrance_slab', 'decal_late',
                   'hill_mound', 'one_sea_files', 'lip_close'):
        monkeypatch.setattr(getattr(field, module), 'apply', step)
    monkeypatch.setattr(field.wet_rules, 'record_tops', step)
    monkeypatch.setattr(field, 'pool_maps', lambda: {'a': {}})
    monkeypatch.setattr(field, 'wet_map', lambda mid, fm: {})
    field.wet_unit_made((str(tmp_path), 'a', {'scenes': []}))
    assert len(seen) > 8 and seen[0] is not None and all(c is seen[0] for c in seen)
    assert getattr(world_fit._kept, 'cache', None) is None


def test_an_accessor_is_read_as_an_array_and_gives_the_same_tuples(monkeypatch):
    b = np.array([[1.5, -2.25, 3.0], [0.1, 0.2, 0.3]], '<f4').tobytes() + np.array([1, 0, 1], '<u2').tobytes()
    j = dict(bufferViews=[dict(byteOffset=0), dict(byteOffset=24)],
             accessors=[dict(bufferView=0, type='VEC3', componentType=5126, count=2), dict(bufferView=1, type='SCALAR', componentType=5123, count=3)])
    calls, real = [], harbour_rules._accessor_np
    monkeypatch.setattr(harbour_rules, '_accessor_np', lambda *a: calls.append(1) or real(*a))
    pos, idx = harbour_rules._accessor(j, b, 0, 0), harbour_rules._accessor(j, b, 0, 1)
    assert pos == [(1.5, -2.25, 3.0), tuple(float(np.float32(v)) for v in (0.1, 0.2, 0.3))] and idx == [(1,), (0,), (1,)]
    assert type(pos[0][0]) is float and type(idx[0][0]) is int and len(calls) == 2


def test_a_face_closes_a_half_lip_only_from_that_half(monkeypatch):
    grid = [[0, 0, 0, 0, 0, 0, 0, .5, .5, .5] for _ in range(6)]
    fm = dict(tiles=['.....', '...XX', '.....'])

    def quad(x0, x1, z0, z1, y):
        return [((x0, y, z0), (x1, y, z1), (x1, y, z0)), ((x0, y, z0), (x0, y, z1), (x1, y, z1))]

    def lips_with(wall_x):
        wall = [((wall_x, 0.0, .6), (wall_x, .5, 1.4), (wall_x, 0.0, 1.4))]
        tris = quad(-.5, 4.5, -.5, 2.5, 0.0) + quad(2.65, 4.5, .5, 1.5, .5) + wall
        monkeypatch.setattr(world_fit, 'glb_triangles', lambda path, materials=False: [('n', 'grass01_com_soil01_com', t) for t in tris])
        return hung_layers.lips(['f'], fm, grid, 2)

    assert (2.5, 3.0, .5, 1.5) not in lips_with(2.8) and (2.5, 3.0, .5, 1.5) in lips_with(3.6)
