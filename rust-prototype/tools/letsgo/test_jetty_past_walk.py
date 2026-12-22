"""BUG-2bb4ca64 / BUG-85f4b3db: the S.S. Anne's jetty was torn halfway, with strips, a slot and frames over the sea. The dock's pier model was trimmed by each
triangle's MIDDLE and only on the walk surfaces near the walk. The jetty's real cells (ssanne_exterior: cols 57 and 58 walked, 59 blocked, rows 5..28, all else
water there), made-up pieces, the step the importer calls run to its end. No game files."""
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import wet_rules  # noqa: E402
import world_fit  # noqa: E402

JETTY = dict(tiles=['W' * 70] * 5 + ['W' * 57 + '..X' + 'W' * 10] * 24 + ['W' * 70] * 3, map_type='MAP_TYPE_INDOOR')


def write(path, things):
    g = gf2glb.GLB()
    for mat, quads in things:
        mi = g.material(mat, None, False, False, color=(0.5, 0.5, 0.5, 1.0), extras=dict(kind=1, shader='x', tex=[], cloud=-1))
        pos, idx = [], []
        for quad in quads:
            base = len(pos)
            pos += quad
            idx += [base, base + 1, base + 2, base, base + 2, base + 3]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True)), indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='n%d' % len(g.j['nodes']), mesh=len(g.j['meshes']) - 1))
        g.j['scenes'][0]['nodes'].append(len(g.j['nodes']) - 1)
    g.save(path)


def flat(x0, x1, z0, z1, y=0.0):
    return [(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)]


def test_the_piers_deck_ends_where_the_jettys_cells_end():
    path = os.path.join(tempfile.mkdtemp(), 'ssanne_exterior_pier.glb')
    write(path, [('asphalt01_area02', [flat(56.0, 59.5, 15.0, 34.0), flat(59.5, 76.0, 15.0, 18.0)]),
                 ('tile03_01_area09', [flat(56.2, 78.0, 15.2, 15.5, 0.05)]),
                 ('searock02_com', [flat(62.0, 65.0, 23.0, 26.0, 0.6)])])
    wet_rules.cut_pier_past_walk(path, JETTY)
    tris = [(m.split('|')[0], t) for _, m, t in world_fit.glb_triangles(path, materials=True)]
    deck = [v for m, t in tris if m != 'searock02_com' for v in t]
    assert deck
    assert min(v[0] for v in deck) >= 56.5 - 1e-6 and max(v[0] for v in deck) <= 59.5 + 1e-6, 'nothing over the water beside the jetty'
    assert max(v[2] for v in deck) <= 28.5 + 1e-6, 'nothing past the end of the walk'
    area = lambda t: abs((t[1][0] - t[0][0]) * (t[2][2] - t[0][2]) - (t[2][0] - t[0][0]) * (t[1][2] - t[0][2])) / 2
    covered = sum(area(t) for m, t in tris if m == 'asphalt01_area02')
    assert abs(covered - 3.0 * 13.5) < 1e-3, 'the jetty is whole over its cells from z 15 to its end, no gap: %r' % covered
    assert any(m == 'searock02_com' for m, _ in tris), 'a sea rock stands in the water'
