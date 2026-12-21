"""HOLE-STRIP-1221 (card saffron-strip, BUG-3ef82d8b): where two maps meet over cells nobody walks and stand at different heights, nothing was drawn on the border
line (Saffron Connection beside Route 8: steps of 1.62 and 0.62). The later map of the pair writes the face (riser_skirt.border_faces). Made-up grids, no model."""
import json
import os
import sys
import types

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import riser_skirt as rs  # noqa: E402
import seam_blend  # noqa: E402

RES = 4


def rows_map(mid, rows, connections):
    w = len(rows[0])
    return dict(id=mid, tiles=rows, cells=[0] * (w * len(rows)), behaviors=[0] * (w * len(rows)), warps=[], connections=connections, props=[])


def flat(w, h, y):
    return [[y] * (w * RES) for _ in range(h * RES)]


def pair(own_y=2.73, their_y=3.35, own_rows=None, their_rows=None):
    """a (4 x 4, the later map) with b to its right (made): rows 0..1 walked on both, rows 2..3 blocked; b stands `their_y` on the blocked rows."""
    a = rows_map('a', own_rows or ['....', '....', 'XXXX', 'XXXX'], [dict(direction='right', map='b', offset=0)])
    b = rows_map('b', their_rows or ['....', '....', 'XXXX', 'XXXX'], [dict(direction='left', map='a', offset=0)])
    gb = flat(4, 4, 2.73)
    for j in range(2 * RES, 4 * RES):
        gb[j] = [their_y] * (4 * RES)
    return a, {'a': a, 'b': b}, flat(4, 4, own_y), {'b': dict(res=RES, grid=gb)}


def test_blocked_step_gets_one_face():
    a, maps, grid, made = pair()
    faces = rs.border_faces(a, grid, RES, maps, made)
    assert len(faces) == 8, len(faces)      # two blocked cells, four samples each
    for (pa, pb, ta, tb, bottom, n, s0, s1, tri) in faces:
        assert pa[0] == pb[0] == 3.5, (pa, pb)      # on the border line
        assert 1.5 <= pa[1] <= 3.5 and 1.5 <= pb[1] <= 3.5      # on the blocked rows only
        assert ta == tb == 3.35 and abs(bottom - 2.68) < 1e-9
        assert n == (-1.0, 0.0)      # looking toward the lower ground (a's side)


def test_no_face_under_a_quarter_or_over_six():
    for their in (2.73 + 0.2, 2.73 + 6.5):
        a, maps, grid, made = pair(their_y=their)
        assert rs.border_faces(a, grid, RES, maps, made) == [], their


def test_no_face_on_water():
    a, maps, grid, made = pair(own_rows=['....', '....', 'WWWW', 'WWWW'])
    assert rs.border_faces(a, grid, RES, maps, made) == []
    a, maps, grid, made = pair(their_rows=['....', '....', 'WWWW', 'WWWW'])
    assert rs.border_faces(a, grid, RES, maps, made) == []


def test_face_is_laid_once():
    a, maps, grid, made = pair()
    assert rs.border_faces(a, grid, RES, maps, made)      # the later map (a) returns it
    assert rs.border_faces(a, grid, RES, maps, {}) == []      # the earlier one has no made neighbour to read: none
    # through apply's reading of the table: the earlier map of the two asks with no made neighbour at all
    import tempfile
    with tempfile.TemporaryDirectory() as out:
        for mid, g in (('a', grid), ('b', made['b']['grid'])):
            json.dump(dict(res=RES, grid=g), open(os.path.join(out, mid + '_height.json'), 'w'))
        m = types.SimpleNamespace(grid=grid, res=RES, solid=types.SimpleNamespace(at=lambda x, z: []))
        quiet = lambda s: None  # noqa: E731
        assert len(rs._border_faces_of(out, 'a', a, m, {'b': maps['b'], 'a': a}, quiet)) == 8      # b before a in the table: a is the later map
        assert rs._border_faces_of(out, 'a', a, m, {'a': a, 'b': maps['b']}, quiet) == []      # a before b: a is the earlier map, none
        mb = types.SimpleNamespace(grid=made['b']['grid'], res=RES, solid=types.SimpleNamespace(at=lambda x, z: []))
        assert len(rs._border_faces_of(out, 'b', maps['b'], mb, {'a': a, 'b': maps['b']}, quiet)) == 8      # and then b is the later one: the pair once


def test_face_stops_at_a_wall():
    a, maps, grid, made = pair()
    # something already stands on the border line at the first blocked cell, between the two heights
    wall = lambda x, z, lo, hi: 1.5 <= z <= 2.5  # noqa: E731
    faces = rs.border_faces(a, grid, RES, maps, made, standing=wall)
    assert len(faces) == 4 and all(f[0][1] > 2.5 or f[1][1] > 2.5 for f in faces), len(faces)
    # the rule's own probe: a standing triangle inside the face's height span
    tri = ((3.0, 2.8, 2.0), (4.0, 3.3, 2.0), (3.5, 3.05, 3.0))
    m = types.SimpleNamespace(grid=grid, res=RES, solid=rs.Index([tri]))
    import tempfile
    with tempfile.TemporaryDirectory() as out:
        json.dump(dict(res=RES, grid=made['b']['grid']), open(os.path.join(out, 'b_height.json'), 'w'))
        got = rs._border_faces_of(out, 'a', a, m, {'b': maps['b'], 'a': a}, lambda s: None)      # b earlier in the table
        assert 0 < len(got) < 8      # the triangle stands on the line between the two heights at some samples: no face there


def test_blocked_rows_keep_their_level():
    a, maps, grid, made = pair()
    made['b']['grid'][0:RES] = [[3.35] * (4 * RES) for _ in range(RES)]      # the walked rows differ, so the levelling has something to blend
    made['b']['grid'][RES:2 * RES] = [[3.65] * (4 * RES) for _ in range(RES)]
    import import_letsgo_field as imp
    offset, residuals = imp.edge_level(a, grid, RES, maps, made, log=lambda *x: None)
    residuals = seam_blend.walk_residuals(a, maps, residuals, RES)
    grid = [[round(v + offset, 3) for v in row] for row in grid]
    seam_blend.blend_edges(a, grid, RES, residuals)
    for j in range(2 * RES + 1, 4 * RES):      # the blocked rows (the first sample of row 2 is the widened end of the walked run)
        assert all(abs(v - (2.73 + offset)) < 0.002 for v in grid[j]), (j, grid[j])




def test_no_face_where_the_game_draws_the_edge_sample_itself():
    """Design section 9, read in presentation::spawn_ground_rows: a hole's quad at a map's edge reaches 0.25 past it and takes the neighbour's height at its outer
    corners, so the game closes the step there: no face where either edge sample is a hole."""
    a, maps, grid, made = pair()
    own_holes = {(i, j) for j in range(2 * RES, 4 * RES) for i in range(3 * RES, 4 * RES)}      # a's last sample column on the blocked rows
    assert rs.border_faces(a, grid, RES, maps, made, holes=own_holes) == []
    a, maps, grid, made = pair()
    made['b']['holes'] = ['0' * (4 * RES) if j < 2 * RES else '1' + '0' * (4 * RES - 1) for j in range(4 * RES)]      # b's first column on the blocked rows
    assert rs.border_faces(a, grid, RES, maps, made) == []
    made['b']['holes'] = None
    assert len(rs.border_faces(a, grid, RES, maps, made)) == 8


def test_a_border_gets_its_faces_once_from_one_caller():
    """After the merge of the stack and route22-slabs (held-stack-2): riser_skirt.apply (via _border_faces_of) is the ONE place a border's face is made. No other
    importer module calls border_faces or writes a `<map>_border.glb`, so a pair cut by over_neighbour is not faced twice."""
    here = os.path.dirname(os.path.abspath(__file__))
    callers = []
    for name in sorted(os.listdir(here)):
        if not name.endswith('.py') or name.startswith('test_'):
            continue
        text = open(os.path.join(here, name), encoding='utf-8').read()
        if name != 'riser_skirt.py' and ('border_faces(' in text or '_border.glb' in text):
            callers.append(name)
    assert callers == [], callers
    text = open(os.path.join(here, 'riser_skirt.py'), encoding='utf-8').read()
    assert text.count('border_faces(fm, m.grid') == 1 and text.count('+ _border_faces_of(out, mid') == 1


if __name__ == '__main__':
    for name, fn in sorted(globals().items()):
        if name.startswith('test_') and callable(fn):
            fn()
            print('ok', name)
