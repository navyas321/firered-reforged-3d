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
