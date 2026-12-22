"""CAVE-GATE-OPEN-1221: nothing of the ground or the cliffs stands between a cave gate's posts above the floor one walks in on (gate_opening.py).
A made-up gate shaped like Rock Tunnel's (two posts 1.78 apart, a lintel, a back wall with a vertex at the middle); no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gate_opening as go  # noqa: E402

BASE, LINTEL = 9.66, 11.46


def quad(a, b, c, d):
    return [(a, b, c), (a, c, d)]


def gate_down(at=(8.0, 19.0), half=0.89, outer=2.0, back=16.77, front=19.5):
    """A gate facing +z (down) at the door cell `at`: posts' inner faces at at_x -+ half, outer faces `outer` out, lintel over the middle."""
    ax = at[0]
    t = []
    for sgn in (-1, 1):
        inner, out = ax + sgn * half, ax + sgn * outer
        t += quad((inner, BASE, back), (inner, BASE, front), (inner, LINTEL, front), (inner, LINTEL, back))       # the inner face: one plane
        t += quad((out, BASE, back), (out, BASE, front), (out, LINTEL, front), (out, LINTEL, back))
        t += quad((inner, BASE, front), (out, BASE, front), (out, LINTEL, front), (inner, LINTEL, front))        # the post's front
    t += quad((ax - half, BASE, back), (ax + half, BASE, back), (ax + half, LINTEL, back), (ax - half, LINTEL, back))
    t = [tuple(tri) for tri in t]
    t += [((ax - half, BASE, back), (ax, BASE, back), (ax, LINTEL, back)), ((ax, BASE, back), (ax + half, BASE, back), (ax, LINTEL, back))]      # back wall's middle vertex
    t += quad((ax - outer, LINTEL, back), (ax + outer, LINTEL, back), (ax + outer, LINTEL + 0.4, front), (ax - outer, LINTEL + 0.4, front))     # the lintel
    return t


def turned(tris, to):
    """The gate turned from facing +z to facing `to` ('down', 'up', 'left', 'right') about the point (8, 19)."""
    def f(v):
        x, y, z = v[0] - 8.0, v[1], v[2] - 19.0
        x, z = {'down': (x, z), 'up': (-x, -z), 'right': (z, -x), 'left': (-z, x)}[to]
        return (x + 8.0, y, z + 19.0)
    return [tuple(f(v) for v in t) for t in tris]


def test_a_tree_or_a_sign_inside_the_gates_box_keeps_its_thing():
    """Review of #1703, S4."""
    tris = [((0.0, 1.0, 0.0), (2.0, 1.0, 0.0), (2.0, 1.0, 1.0))]
    assert go.covered_cells(tris, ['XXX', 'XXX']) == {(x, z) for x in range(3) for z in range(2)}
    assert (1, 1) not in go.covered_cells(tris, ['XXX', 'XXX'], {(1, 1)})


def test_the_opening_is_the_gap_between_the_posts_inner_faces():
    op = go.opening_of(gate_down(), (8.0, 19.0), 'down')
    assert op is not None
    assert abs(op['lat'][0] - 7.11) < 1e-9 and abs(op['lat'][1] - 8.89) < 1e-9      # not the middle vertex (8.0) of the back wall
    assert op['depth'] == (17.77, 19.5)      # from the door cell's outer edge to a tile short of the gate's back (that tile is the hill's own back wall)


def test_the_ground_and_cliffs_between_the_posts_go_above_the_floor_only():
    op = go.opening_of(gate_down(), (8.0, 19.0), 'down')
    floor = 9.27
    assert go.goes(op, floor, 8.0, 10.9, 18.0)      # a cliff step in the mouth
    assert go.goes(op, floor, 8.0, 11.7, 18.9)      # the hill's slope climbing to the lintel
    assert go.goes(op, floor, 7.3, 10.4, 19.2)      # beside the door cell's middle, still between the posts
    assert not go.goes(op, floor, 8.0, 9.7, 19.0)      # a step of the model's own ground (under half a tile above the floor) stays
    assert not go.goes(op, floor, 8.0, 9.95, 17.9)      # the floor may climb a little going in
    assert not go.goes(op, floor, 8.0, 8.76, 17.9)      # and what lies under it stays
    assert not go.goes(op, floor, 6.5, 10.9, 18.0)      # a post's own side: beyond the inner face
    assert not go.goes(op, floor, 8.0, 11.5, 17.3)      # the hill's back wall, the last tile before the gate's back
    assert not go.goes(op, floor, 8.0, 10.9, 19.8)      # in front of the door cell


def test_a_gate_open_in_the_model_cuts_nothing():
    op = go.opening_of(gate_down(at=(8.0, 57.0), back=53.62, front=57.5), (8.0, 57.0), 'down')      # the south exit: nothing stands there to go
    assert op['depth'] == (54.62, 57.5)
    # what Route 10's south mouth has in it: a lip of the grass bench in the door cell (to 0.48 over the floor), flat floor, the hill's face at the back
    pieces = [(8.0, 5.46, 57.4), (8.0, 5.35, 56.9), (8.0, 4.98, 56.0), (7.6, 4.98, 55.0), (8.0, 7.4, 53.9), (8.0, 6.95, 54.15)]
    assert not any(go.goes(op, 4.98, *p) for p in pieces)


def test_every_way_the_door_faces():
    for way in ('down', 'up', 'left', 'right'):
        tris = turned(gate_down(), way)
        op = go.opening_of(tris, (8.0, 19.0), way)
        assert op is not None, way
        inside_pt = {'down': (8.0, 18.5), 'up': (8.0, 19.5), 'right': (7.5, 19.0), 'left': (8.5, 19.0)}[way]      # inside the opening, toward the gate's back
        outside_pt = {'down': (6.5, 18.0), 'up': (6.5, 20.0), 'right': (7.0, 21.0), 'left': (9.0, 21.0)}[way]      # past a post
        assert go.inside(op, *inside_pt), way
        assert not go.inside(op, *outside_pt), way
        assert abs((op['lat'][1] - op['lat'][0]) - 1.78) < 1e-9, way


def test_no_gate_no_opening():
    assert go.opening_of([], (8.0, 19.0), 'down') is None
    one_post = [t for t in gate_down() if min(v[0] for v in t) >= 8.0]      # only the right post: nothing to frame an opening
    assert go.opening_of(one_post, (8.0, 19.0), 'down') is None


def test_route_23s_mounds_over_the_door_cells_neighbours_go():
    """Victory Road's door (5, 28): the gate is 3.9 deep (z 24.62..28.5) and the game's rock mounds beside and behind the door climb from 4.96 to the lintel."""
    op = go.opening_of(gate_down(at=(5.0, 28.0), back=24.62, front=28.5), (5.0, 28.0), 'down')
    floor = 4.96
    for y, z in ((5.9, 27.2), (6.4, 26.4), (6.9, 25.8)):      # the slope in steps right behind the last lawn cell
        assert go.goes(op, floor, 5.0, y, z)
    assert go.goes(op, floor, 4.3, 6.2, 27.0) and go.goes(op, floor, 5.7, 6.2, 27.0)      # a mound whose edge reaches in from the side
    assert not go.goes(op, floor, 5.0, 5.2, 27.0)      # the floor and its lip stay
    assert not go.goes(op, floor, 3.5, 6.2, 27.0)      # a mound under a post


def test_the_importer_drops_the_fill_with_a_triangle_in_the_opening_and_keeps_the_boulder_beside_the_door():
    import import_letsgo_field as field
    op = go.opening_of(gate_down(at=(5.0, 28.0), back=24.62, front=28.5), (5.0, 28.0), 'down')
    floor = 4.96
    mound = ((5.0, 27.0), [((4.9, 6.2, 27.0), (5.1, 6.2, 27.0), (5.0, 6.4, 27.2)), ((2.5, 5.5, 27.0), (2.7, 5.5, 27.0), (2.6, 5.7, 27.0))])      # one triangle in the mouth
    boulder = ((7.0, 28.0), [((7.5, 5.6, 28.0), (7.8, 5.6, 28.0), (7.6, 5.9, 28.1))])      # beside the door, past the post: does not reach in
    flat = ((5.0, 26.0), [((4.8, 4.98, 26.0), (5.2, 4.98, 26.0), (5.0, 4.99, 26.3))])      # on the floor in the mouth: the floor stays
    got = field.fills_in_gate_openings([(mound[0], t) for t in mound[1]] + [(boulder[0], boulder[1][0])] + [(flat[0], flat[1][0])], [(op, floor)])
    assert got == {(5.0, 27.0)}
    assert field.fills_in_gate_openings([(mound[0], mound[1][0])], []) == set()


def test_every_sample_between_the_posts_has_a_floor_once_the_floorless_ones_get_the_door_cells():
    op = go.opening_of(gate_down(), (8.0, 19.0), 'down')
    res = 4
    mine = go.samples_of(op, res)
    assert mine and all(go.inside(op, (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5) for i, j in mine)
    has = lambda x, z: x < 8.0 and z > 18.5      # a floor under the front left quarter only
    given = set(go.floorless(op, res, has))
    assert given and not any(has((i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5) for i, j in given)
    covered = {s for s in mine if has((s[0] + 0.5) / res - 0.5, (s[1] + 0.5) / res - 0.5)} | given
    assert covered == set(mine)      # every sample between the posts has a floor


def test_a_gate_with_a_floor_of_its_own_gets_none_added():
    op = go.opening_of(gate_down(), (8.0, 19.0), 'down')
    assert go.floorless(op, 4, lambda x, z: True) == []


def test_lay_floor_marks_the_floorless_samples_as_holes_at_the_door_cells_level_and_leaves_the_rest():
    op = go.opening_of(gate_down(), (8.0, 19.0), 'down')
    res = 4
    grid = [[5.2] * (20 * res) for _ in range(30 * res)]
    mark = [[False] * (20 * res) for _ in range(30 * res)]
    has = lambda x, z: x < 8.0
    laid = go.lay_floor(mark, grid, op, 5.0, res, has)
    assert laid and laid == set(go.floorless(dict(op, lat=op['foot']), res, has))
    assert all(mark[j][i] and grid[j][i] == 5.0 for i, j in laid)
    keep = set(go.samples_of(op, res)) - laid
    assert keep and all(not mark[j][i] and grid[j][i] == 5.2 for i, j in keep)      # a sample with a floor is left alone
    assert sum(map(sum, mark)) == len(laid)


def test_the_hill_that_goes_is_no_floor_so_the_samples_under_it_get_the_door_cells():
    """Route 10's north gate: the model's own hill is the walked height between the posts (11.76 at its top, the door cell 9.27), so the model "has ground" at
    those samples; but the rule drops that hill, and with no floor laid the mouth would be a gap."""
    op = go.opening_of(gate_down(), (8.0, 19.0), 'down')
    res, floor = 4, 9.27
    grid = [[floor if (j + 0.5) / res - 0.5 > 18.5 else 11.76 for _ in range(20 * res)] for j in range(30 * res)]
    mark = [[False] * (20 * res) for _ in range(30 * res)]
    laid = go.lay_floor(mark, grid, op, floor, res, lambda x, z: True)
    hill = {(i, j) for i, j in go.samples_of(op, res) if (j + 0.5) / res - 0.5 <= 18.5}
    assert hill and laid == hill
    assert all(mark[j][i] and grid[j][i] == floor for i, j in hill)


def test_the_black_doorway_stands_just_behind_the_arch():
    op = go.opening_of(gate_down(), (8.0, 19.0), 'down')
    top = 7.5
    sheet = go.dark_sheet(op, 5.0, top, (8.0, 19.0))
    xs = sorted(p[0] for p in (sheet['a'], sheet['b']))
    assert xs == [op['lat'][0], op['lat'][1]]      # post to post
    assert sheet['a'][1] == sheet['b'][1] == 18.5      # the door cell's inner edge (a door facing down), not the back of the gate
    assert (sheet['y0'], sheet['y1']) == (5.0, top)      # floor to lintel
    far = go.dark_sheet(op, 5.0, top, (8.0, 40.0))
    assert far['a'][1] == op['depth'][1], 'never outside the gate'
    side = dict(op, axis=0, sign=-1, depth=(2.0, 6.0), lat=(3.0, 5.0))
    assert go.dark_sheet(side, 0.0, 2.0, (4.0, 4.0))['a'] == (4.5, 3.0), 'a door that faces left: the sheet runs along z'


def test_the_dark_sheet_is_written_into_the_gates_file_as_one_dark_material():
    import tempfile
    import scene_ground
    path = os.path.join(tempfile.mkdtemp(), 'gate.glb')
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(name='letsgo_root', translation=[0, 0, 0], scale=[1.0])],
             meshes=[], materials=[], accessors=[], bufferViews=[], buffers=[dict(byteLength=0)])
    scene_ground._write(path, j, bytearray())
    scene_ground.dark_sheet(path, (7.1, 16.8), (8.9, 16.8), 5.0, 7.5)
    j2, blob = scene_ground._read(path)
    assert [m['name'] for m in j2['materials']] == ['dark_inside'] and j2['materials'][0]['pbrMetallicRoughness']['baseColorFactor'][:3] == [0.02, 0.02, 0.02]
    pos = j2['accessors'][j2['meshes'][0]['primitives'][0]['attributes']['POSITION']]
    assert pos['count'] == 4 and abs(pos['min'][0] - 7.1) < 1e-5 and abs(pos['max'][0] - 8.9) < 1e-5 and pos['min'][1] == 5.0 and pos['max'][1] == 7.5


def test_the_dark_sheet_ends_under_the_lintels_underside_or_a_little_under_the_top():
    op = go.opening_of(gate_down(), (8.0, 19.0), 'down')
    tris = gate_down()
    top = max(v[1] for t in tris for v in t)
    under = go.roof_underside(tris, op, BASE, top)
    assert under < top and abs(under - LINTEL) < 1e-6, 'the lintel quad over the opening starts at LINTEL: its underside'
    assert under <= top - 0.15 + 1e-9
    assert go.roof_underside([], op, 5.0, 7.5) == 7.5 - go.UNDER_ROOF


def test_the_floor_samples_of_a_gate_wear_dirt_in_the_hole_picture_rows():
    rows = ['....', '.3..', '....']
    got = go.dirt_rows(rows, {(1, 1), (2, 2)}, 4, 3)
    assert got == ['....', '.9..', '..9.']
    assert go.dirt_rows(None, {(0, 0)}, 2, 2) == ['9.', '..']
    assert go.dirt_rows(rows, set(), 4, 3) == rows and go.dirt_rows(None, set(), 4, 3) is None


def test_a_gate_high_on_its_hill_has_its_black_mouth_above_the_floor():
    # Route 4's gate at the Mt. Moon door (32, 5): the floor at 9.54, the gate's own heights from 0 (BUG-566bf2ad)
    tris = go.placed(gate_down(), (0.0, 0.0), (0.0, 0.0), 1.0, 9.54)
    op = go.opening_of(tris, (8.0, 19.0), 'down')
    top = go.roof_underside(tris, op, 9.54, max(v[1] for t in tris for v in t))
    sheet = go.dark_sheet(op, 9.54, top, (8.0, 19.0))
    assert sheet['y1'] > sheet['y0'] + 0.5, sheet


def test_blocked_cells_under_a_gates_posts_take_no_filler(tmp_path):
    """stones-before-door (BUG-39d0632d): a gate three cells wide, its door between two blocked cells: those cells are covered and leave walls.json, the others stay."""
    import json
    import import_letsgo_field as imp
    import wall_faces
    tiles = ['XXXXX', 'XXXXX', 'XX.XX', '.....']
    tris = [((0.7, 0.0, 0.6), (3.3, 0.0, 0.6), (3.3, 2.0, 2.4))]
    cells = go.covered_cells(tris, tiles)
    assert cells == {(1, 1), (2, 1), (3, 1), (1, 2), (3, 2)}
    heights = {'cover': [[0.0] * 5 for _ in tiles], 'fill': [{'cell': [1, 2], 'kind': 'rock'}, {'cell': [4, 1], 'kind': 'rock'}]}
    go.cover_gate_cells(heights, cells)
    assert all(heights['cover'][z][x] == 1.0 for x, z in cells) and heights['cover'][1][4] == 0.0
    assert heights['fill'] == [{'cell': [4, 1], 'kind': 'rock'}]
    walls = [(1, 2), (3, 2), (0, 0)]
    left = imp.walls_without_no_cube(str(tmp_path), 'a', walls, heights)
    assert left == [(0, 0)]
    assert json.load(open(tmp_path / wall_faces.walls_name('a'))) == {'cells': [[0, 0]]}


def test_the_floor_is_laid_out_to_the_gates_outer_faces_in_a_straight_edge():
    """ledge-stepped-edges: a hole with no model ground beside a gate's posts ended in a stair. A made-up gate (posts to 2.0 out) over no ground at all."""
    res = 4
    op = go.opening_of(gate_down(), (8.0, 19.0), 'down')
    assert op['foot'] == (6.0, 10.0)
    mark = [[False] * (16 * res) for _ in range(24 * res)]
    grid = [[0.0] * (16 * res) for _ in range(24 * res)]
    laid = go.lay_floor(mark, grid, op, BASE, res, lambda x, z: False)
    rows = {}
    for i, j in laid:
        rows.setdefault(j, set()).add(i)
    assert len({frozenset(r) for r in rows.values()}) == 1, 'every row of the laid floor has the same two ends'
    cols = next(iter(rows.values()))
    assert (min(cols) + 0.5) / res - 0.5 < 6.25 and (max(cols) + 0.5) / res - 0.5 > 9.75, sorted(cols)
