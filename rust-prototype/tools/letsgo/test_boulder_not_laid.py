"""A boulder is no ground to lay: its material is rock by its kind, and the lay pass took its top for the ground of a walked sample, cut it along the
sample lines and laid it on the walk (C39: a tree, hedge or boulder is never cut)."""
import gf2glb
import hole_lay
import terrain
from test_ground_one_height import ROOT, model

BOULDER, CLIFF = 'rock02_01_area03', 'cliff01_com_grass01_com'


def grounds(name, y):
    m = model([(name, -0.5, 0.5, -0.5, 0.5, y, y)])
    return m, hole_lay.ModelGround(m, ROOT, 4, [[0.0] * 4 for _ in range(4)])


def test_a_boulders_top_is_not_the_ground_under_a_sample():
    assert grounds(BOULDER, 0.6)[1].at(0.0, 0.0) is None
    assert grounds(CLIFF, 0.6)[1].at(0.0, 0.0) is not None, 'a cliff with its grass is ground as before'


def test_the_lay_pass_leaves_a_boulder_over_a_laid_sample_whole():
    m, ground = grounds(BOULDER, 0.6)
    mesh, names = m['meshes'][0], [mt['name'] for mt in m['materials']]
    pos = list(terrain.decode_vertices(mesh)[1][0])
    n = len(pos)
    lay = dict(squares=hole_lay.lay_squares([[True] * 2], 4), ground=ground.wears, up=terrain.STAND_NORMAL, y=lambda x, z: 0.0, layer=lambda x, z: 0.0, tol=0.05)
    opened = gf2glb.lay_ground_faces(mesh['polys'], names, pos, [(0.0, 1.0, 0.0)] * n, [0.0] * n, {}, [], {7: None, 3: None}, n, lay, lambda pi, t, tri: False)
    assert not opened and len(pos) == n and all(abs(p[1] - 0.6) < 1e-6 for p in pos)
