"""route23-sign-hole (BUG: a square dirt pit at a sign's seat): a sample the importer does not call a hole, whose drawn ground all lies well under the walking
height, beside a sample the game draws at that height, is a square pit. The game draws it too."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import terrain  # noqa: E402

RES = 4


def quad(x0, x1, y, z0=-0.5, z1=0.5):
    a, b, c, d = (x0, y, z0), (x1, y, z0), (x0, y, z1), (x1, y, z1)
    return [('ground', (a, c, b)), ('ground', (b, c, d))]


def world(model_y, hole_from=4, width=3):
    """One row of `width` cells at walking height 1.0: samples from `hole_from` on are holes, the rest wear the model's ground at `model_y`."""
    grid = [[1.0] * (width * RES) for _ in range(RES)]
    holes = [[i >= hole_from for i in range(width * RES)] for _ in range(RES)]
    faces = quad(-0.5, -0.5 + hole_from / RES, model_y)
    return grid, holes, faces


def test_ground_under_the_walking_height_beside_a_hole_is_drawn_by_the_game():
    grid, holes, faces = world(0.55)
    found = terrain.sunken_samples(grid, holes, faces, RES, lambda x, z: True)
    assert found == {(i, j) for i in range(4) for j in range(RES)}      # the whole pit, its samples away from the hole too


def test_ground_at_the_walking_height_stays_the_models():
    grid, holes, faces = world(0.9)
    assert terrain.sunken_samples(grid, holes, faces, RES, lambda x, z: True) == set()


def test_a_face_at_the_height_covers_the_ground_under_it():
    grid, holes, faces = world(0.55)
    faces += [('cliff', f) for _, f in quad(-0.5, 0.5, 1.2)]
    assert terrain.sunken_samples(grid, holes, faces, RES, lambda x, z: True) == set()


def test_low_ground_with_no_hole_beside_it_is_no_pit_and_a_water_cell_keeps_its_bed():
    grid, holes, faces = world(0.55, hole_from=12)
    assert terrain.sunken_samples(grid, holes, faces, RES, lambda x, z: True) == set()
    grid, holes, faces = world(0.55)
    assert terrain.sunken_samples(grid, holes, faces, RES, lambda x, z: False) == set()


def test_water_drawn_over_the_bed_does_not_cover_it():
    grid, holes, faces = world(0.55)
    faces += [('sea_com', f) for _, f in quad(-0.5, 0.5, 1.0)]
    assert len(terrain.sunken_samples(grid, holes, faces, RES, lambda x, z: True)) == 16


def test_the_importers_step_runs_to_its_end_and_adds_the_pit_to_the_holes(monkeypatch, tmp_path):
    import import_letsgo_field as field
    grid, holes, faces = world(0.55)
    monkeypatch.setattr(field.world_fit, 'glb_triangles', lambda path, materials=False: [(0, mat, tri) for mat, tri in faces])
    said = []
    out = field.sunken_holes('route23', dict(tiles=['...'], signs=[dict(at=[0, 0])]), grid, holes, RES, set(), [dict(path='letsgo/a.glb'), dict(path='letsgo/b.glb', building=True)],
                             str(tmp_path), said.append)
    assert all(all(row) for row in out) and not all(all(row) for row in holes)
    assert 'route23: 16 sample(s)' in said[0]
    assert field.sunken_holes('route23', dict(tiles=['...'], signs=[dict(at=[2, 0])]), grid, holes, RES, set(), [dict(path='letsgo/a.glb')], str(tmp_path), said.append) is holes
