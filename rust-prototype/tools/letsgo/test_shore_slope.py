"""BUG-48d7ae15 (Navel Rock's right wall): a made shore face whose top slopes from a cliff's lid to the ground at its other end took every steep piece under its
HIGHER end, and left a dark wedge over the slope. A piece goes only where the face stands over all of it. A made file, the step run to its end."""
import gf2glb
import shore
import world_fit

EDGE = dict(a=(10.5, 11.5), b=(11.5, 11.5), d=(0, -1), tops=(2.4, 0.0), bottom=-0.8, source='made')


def wall(tmp_path, pieces):
    g = gf2glb.GLB()
    mi = g.material('sevii_cliff_0', None, False, False, color=(0.4, 0.4, 0.4, 1.0))
    pos = [v for t in pieces for v in t]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 0.0, 1.0)] * len(pos), 'VEC3'), TEXCOORD_0=g.acc([(p[0], p[1]) for p in pos], 'VEC2')),
                indices=g.acc(list(range(len(pos))), 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='wall', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    path = str(tmp_path / 'w.glb')
    g.save(path)
    return path


def piece(x, y, z=11.45):
    return [(x, y, z), (x + 0.1, y, z), (x, y + 0.1, z)]


def test_a_piece_over_the_slope_of_a_made_face_stays_and_one_under_it_goes(tmp_path):
    under, over = piece(10.55, 1.5), piece(11.25, 1.5)
    path = wall(tmp_path, [under, over])
    assert shore.drop_behind(path, [EDGE]) == 1
    left = [t for _, t in world_fit.glb_triangles(path)]
    assert len(left) == 1 and min(v[0] for v in left[0]) > 11.0
