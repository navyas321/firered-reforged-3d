"""thin-blue-line: a made-up step whose face ends 0.03 under the lawn on it: the lip is closed, once, and nowhere else."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lip_close  # noqa: E402
import world_fit  # noqa: E402
from test_shore_map import mesh_file  # noqa: E402

LAWN = [(1.0, 0.5, 0.0), (1.0, 0.5, 2.0), (3.0, 0.5, 2.0), (3.0, 0.5, 0.0)]
LOW = [(-1.0, 0.0, 0.0), (-1.0, 0.0, 2.0), (1.0, 0.0, 2.0), (1.0, 0.0, 0.0)]


def step(path, top):
    mesh_file(path, [('grass01_com', [LAWN, LOW]), ('cliff01_com', [[(1.0, 0.0, 0.0), (1.0, 0.0, 2.0), (1.0, top, 2.0), (1.0, top, 0.0)]])])


def walls(path):
    return [t for _, m, t in world_fit.glb_triangles(path, materials=True) if max(p[1] for p in t) - min(p[1] for p in t) > 0.01 and all(abs(p[0] - 1.0) < 1e-6 for p in t)]


def test_the_sky_between_a_lip_and_its_face_is_closed_once(tmp_path):
    folder = str(tmp_path)
    path = os.path.join(folder, 'g.glb')
    step(path, 0.47)
    entry = dict(scenes=[dict(path='letsgo/g.glb')])
    before = len(walls(path))
    assert lip_close.apply(folder, 't', entry, log=lambda s: None) and entry['scenes'][0]['sha256']
    strip = walls(path)[before:] if len(walls(path)) > before else []
    assert strip and min(p[1] for t in walls(path) for p in t if p[1] > 0.3) <= 0.47
    assert max(p[1] for t in strip for p in t) == 0.5
    assert not lip_close.apply(folder, 't', entry, log=lambda s: None)


def test_a_face_that_reaches_the_lawn_and_a_high_ledge_are_left(tmp_path):
    for name, top in (('flush.glb', 0.5), ('ledge.glb', 0.2)):
        path = os.path.join(str(tmp_path), name)
        step(path, top)
        assert lip_close.close(path) == 0, name


def test_a_lip_on_a_cell_s_border_finds_its_face_and_a_tower_s_faces_are_not_asked(monkeypatch):
    """The import's water step stood for minutes on Saffron: each rim edge asked every face edge of nine cells, a tower's forty storeys too."""
    tris = []
    for x in (0.99, 1.0, 1.01, -0.01):      # the lawn's rim at a cell's border, the face under it a little on the other side of it, at whole heights too
        for y in (0.0, 0.04, 1.0, -0.02):
            z = 10.0 * len(tris)
            tris.append((0, [(x + 1.0, y, z), (x + 1.0, y, z + 2.0), (x, y, z)]))
            tris.append((0, [(x + 1.0, y, z + 2.0), (x, y, z + 2.0), (x, y, z)]))
            tris.append((1, [(x - 0.015, y - 0.03, z), (x - 0.015, y - 0.03, z + 2.0), (x - 0.015, y - 2.0, z)]))
    lips = lip_close.strips(tris)
    assert len(lips) == 16 and all(s[0] == 1 for s in lips)
    storeys = [(2, [(1.5, 3.0 + n, z), (1.5, 4.0 + n, z), (1.5, 3.0 + n, z + 2.0)]) for n in range(40) for z in (0.0, 30.0, 60.0)]
    asked = []
    plain = lip_close._height_by
    monkeypatch.setattr(lip_close, '_height_by', lambda q, r, p: asked.append(q) or plain(q, r, p))
    assert lip_close.strips(tris + storeys) == lips
    assert not [q for q in asked if q[1] >= 3.0], 'a storey three cells over the lawn is never asked'
