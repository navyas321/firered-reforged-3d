"""BUG-eb1fffef: a cave drawn from its own Let's Go scene shows its own rock, not the kit's small tree, on the blocked cells its
scenes leave bare (import_letsgo_field.cave_rock, wall_faces.bare_rock, stand_in.cave_cliff_looks and stand_in.rock_faces).
Made-up maps and faces: no game file is read."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import stand_in  # noqa: E402
import wall_faces  # noqa: E402
import world_fit  # noqa: E402


def quad_tris(q):
    return [(q[0], q[1], q[2]), (q[0], q[2], q[3])]


def steep(x, z, lo, hi):
    """A wall face standing on cell (x, z)'s west edge, from lo to hi."""
    return [((x - .5, lo, z - .5), (x - .5, lo, z + .5), (x - .5, hi, z + .5)), ((x - .5, lo, z - .5), (x - .5, hi, z + .5), (x - .5, hi, z - .5))]


def test_a_cave_s_rock_is_its_own_cliff_never_its_gate():
    tris = []
    # the cave mouth's gate covers the most steep area (Mt. Moon 1F's first scene is its gate alone)...
    for x in range(10):
        tris += [('cavegate01_01_com', t) for t in steep(x, 0, 0.0, 3.0)]
    # ...the cave's cliffs stand 0.8 and 1.0 high over their cells, two of each kind...
    for x, h in ((0, 0.8), (1, 0.8), (2, 0.8), (3, 1.0)):
        tris += [('cliff002_01_r020d01_grd003', t) for t in steep(x, 5, 0.0, h)]
    tris += [('cliff001_01_r004d01_grd002_01', t) for t in steep(0, 9, 0.0, 2.0)]
    # ...and its floor faces up.
    tris += [('grd004_02_r020d01_01', ((0, 0, 0), (0, 0, 1), (1, 0, 0)))]
    looks = stand_in.cave_cliff_looks(tris)
    assert looks['wall'] == 'cliff002_01_r020d01_grd003', looks
    assert abs(looks['wall_height'] - 0.8) < 1e-9, looks
    try:
        stand_in.cave_cliff_looks([('cavegate01_01_com', t) for t in steep(0, 0, 0.0, 3.0)])
    except stand_in.SeviiError:
        pass
    else:
        raise AssertionError('a cave with no cliff picture is made with no rock')


def test_the_rock_stands_on_the_ground_one_walks_on():
    # cell (1, 1)'s own ground is the rock's top (5); the cell east of it, one walks on, lies at 0
    ground = lambda x, z: 5.0 if x < 1.5 else 0.0
    least = lambda x, z: 0.0
    q = stand_in.rock_faces({(1, 1), (1, 2)}, {(1, 1): [(1, 0)]}, ground, 0.8, least)['wall']
    top, side = q[0], q[1]
    assert all(abs(p[1] - 0.8) < 1e-9 for p in top), 'the top stands its height over the ground beside it, not over the rock top'
    assert sorted(round(p[0], 3) for p in top) == [0.5, 0.5, 1.5, 1.5]
    assert all(abs(p[0] - 1.5) < 1e-9 for p in side), "the side stands on the cell's east edge"
    assert sorted(round(p[1], 3) for p in side) == [0.0, 0.0, 0.8, 0.8], 'the side runs from the ground one walks on up to the top'
    # never under `least`: the cell must show as drawn
    q = stand_in.rock_faces({(1, 1), (1, 2)}, {(1, 1): [(1, 0)]}, ground, 0.8, lambda x, z: 5.5)['wall']
    assert all(abs(p[1] - 5.5) < 1e-9 for p in q[0])
    # a cell with no side met from a cell one walks on: a top over its own ground
    # (VR-BOXES: a top only where a neighbouring box shares it, so this one has a neighbour)
    q = stand_in.rock_faces({(1, 1), (1, 2)}, {}, lambda x, z: 2.0, 0.8, least)['wall']
    assert len(q) == 2 and all(abs(p[1] - 2.8) < 1e-9 for p in q[0])


def test_the_rock_top_clears_a_spike_of_ground_between_coarse_samples():
    # a spike of ground at the centroid of the top's triangle (x - 1/6, z + 1/6) that a 3 x 3 sampling of the cell never meets
    spike = lambda x, z: 3.0 if abs(x - (4 - 1 / 6)) < 0.02 and abs(z - (7 + 1 / 6)) < 0.02 else 0.0
    assert stand_in.rock_least(spike, 4, 7) >= 3.0 + 2 * world_fit.HIGH


def cave(tiles, behaviors=None, warps=(), signs=()):
    w = len(tiles[0])
    return dict(tiles=tiles, behaviors=behaviors or [0] * (w * len(tiles)), warps=[dict(at=list(a)) for a in warps], signs=[dict(at=list(a)) for a in signs])


def samples_of(cells):
    return wall_faces.whole_cells(set(), cells)


def test_the_cave_s_rock_leaves_the_walls_file_nothing_where_the_game_stood_a_tree():
    fm = cave(['XXXX', 'X..X', 'XXXX'])
    blocked = {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'X'}
    # the scene covers every blocked cell but (0, 1), the west wall of the room
    samples = samples_of(blocked - {(0, 1)})
    cover = [[1.0] * 4, [0.0, 1.0, 1.0, 1.0], [1.0] * 4]
    # Today: the walls file lists (0, 1), and the game stands its filler there (in a cave, the kit's small tree).
    assert wall_faces.bare_cells(fm, samples) == [(0, 1)]
    cells, open_sides, low = wall_faces.bare_rock(fm, samples, cover)
    assert cells == {(0, 1)} and open_sides == {(0, 1): [(1, 0)]} and low == {(0, 1)}
    ground = lambda x, z: 0.0
    made = stand_in.rock_faces(cells, open_sides, ground, 0.8, lambda x, z: 2 * world_fit.HIGH)
    # (VR-BOXES: a lone box is its bare side with no top, so it adds no cover sample; the importer lists its cell in the height
    # file's `rock_boxes` and walls_without_no_cube leaves it out of the walls file: no tree stands there)
    import tempfile
    import import_letsgo_field as f
    with tempfile.TemporaryDirectory() as out:
        walls = wall_faces.walls_name('m')
        import json
        json.dump({'cells': [list(c) for c in wall_faces.bare_cells(fm, samples)]}, open(os.path.join(out, walls), 'w'))
        assert f.walls_without_no_cube(out, 'm', [(0, 1)], dict(rock_boxes=[[0, 1]])) == [], 'the rock shows the cell: the walls file lists nothing, no tree stands'
        assert json.load(open(os.path.join(out, walls)))['cells'] == []


def test_no_rock_stands_in_a_way_out_on_a_warp_or_on_a_sign():
    # (1, 1) is an arrow warp west (MB_WEST_ARROW_WARP 0x63): (0, 1) is the cave's way out, where its mouth stands
    tiles = ['XXXXX', 'X...X', 'XXXXX']
    behaviors = [0] * 15
    behaviors[1 * 5 + 1] = 0x63
    fm = cave(tiles, behaviors, warps=[(1, 1)], signs=[(2, 0)])
    samples = set()
    cover = [[0.0] * 5 for _ in range(3)]
    cells, _, _ = wall_faces.bare_rock(fm, samples, cover)
    assert (0, 1) not in cells, 'a way out'
    assert (2, 0) not in cells, "a sign's cell"
    assert (4, 1) in cells and (3, 0) in cells
    fm = cave(['X.X'], warps=[(0, 0)])
    cells, _, _ = wall_faces.bare_rock(fm, set(), [[0.0, 1.0, 0.0]])
    assert cells == {(2, 0)}, "a warp's own cell"


def test_over_the_made_assets_no_kanto_cave_is_left_to_the_games_trees():
    """Over a made assets folder (FIRERED_LETSGO_ASSETS holding letsgo/, FR3D_GAME_DATA the game data): in every Kanto cave drawn from its own scene the
    walls file lists no cell and no blocked cell but a way out, a warp or a sign is under half covered, so the game stands none of its filler there.
    Fails on 0.20.5's files (1,267 cells over 17 caves); skipped without them."""
    import json
    assets = os.environ.get('FIRERED_LETSGO_ASSETS')
    data = os.environ.get('FR3D_GAME_DATA')
    if not assets or not data or not os.path.exists(os.path.join(assets, 'letsgo', 'scenery.json')) or not os.path.exists(os.path.join(data, 'world.json')):
        import pytest
        pytest.skip('no made assets or game data here')
    man = json.load(open(os.path.join(assets, 'letsgo', 'scenery.json'), encoding='utf-8'))
    maps = {m['id']: m for m in json.load(open(os.path.join(data, 'world.json'), encoding='utf-8'))['maps']}
    bare = {}
    for mid, e in man.items():
        if not e.get('cave') or 'sevii' in e:
            continue
        fm = maps[mid]
        walls = json.load(open(os.path.join(assets, 'letsgo', wall_faces.walls_name(mid)), encoding='utf-8'))['cells']
        cover = json.load(open(os.path.join(assets, e['heights']), encoding='utf-8'))['cover']
        keep_off = {tuple(w['at']) for w in fm.get('warps', [])} | {tuple(g['at']) for g in fm.get('signs', [])}
        low = [(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row)
               if ch == 'X' and cover[z][x] < 0.5 and (x, z) not in keep_off and not wall_faces.exit_cell(fm, x, z)]
        listed = [tuple(c) for c in walls if tuple(c) not in keep_off and not wall_faces.exit_cell(fm, *c)]
        if low or listed:
            bare[mid] = (len(listed), len(low))
    assert not bare, f'caves still left to the kit trees (walls cells, cells under half covered): {bare}'


if __name__ == '__main__':
    for name, f in sorted(globals().items()):
        if name.startswith('test_'):
            f()
    print('ok')


# --- VR-BOXES (victory-road-slabs): a box only where nothing of the model stands on FireRed's rock cell; a top only where a neighbour shares it
def bare_room():
    """A room whose west wall cell (0, 1) is rock with a side one walks up to (1, 1), the scene covering all but it."""
    fm = cave(['XXXX', 'X..X', 'XXXX'])
    cover = [[1.0] * 4, [0.0, 1.0, 1.0, 1.0], [1.0] * 4]
    blocked = {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'X'}
    return fm, cover, blocked


def test_a_cave_cell_the_model_covers_with_a_fill_column_gets_no_box():
    fm, cover, blocked = bare_room()
    # a drum (fills.glb column) stands on a fifth of the cell, away from the side one meets it from
    samples = samples_of(blocked - {(0, 1)}) | wall_faces.rect_samples(-0.45, 0.55, -0.25, 1.45)
    stood = set()
    cells, _, _ = wall_faces.bare_rock(fm, samples, cover, stood)
    assert cells == set() and stood == {(0, 1)}


def test_a_cave_cell_the_model_covers_with_a_wall_piece_gets_no_box():
    fm, cover, blocked = bare_room()
    # a wall piece covers the far half of the cell (the side band, the near half, shows nothing)
    samples = samples_of(blocked - {(0, 1)}) | wall_faces.rect_samples(-0.5, 0.5, -0.1, 1.5)
    stood = set()
    cells, _, _ = wall_faces.bare_rock(fm, samples, cover, stood)
    assert cells == set() and stood == {(0, 1)}


def test_a_cave_cell_nothing_stands_on_keeps_its_box():
    fm, cover, blocked = bare_room()
    stood = set()
    cells, open_sides, _ = wall_faces.bare_rock(fm, samples_of(blocked - {(0, 1)}), cover, stood)
    assert cells == {(0, 1)} and open_sides == {(0, 1): [(1, 0)]} and stood == set()


def test_a_box_top_is_not_a_lone_flat_plate():
    ground = lambda x, z: 0.0
    least = lambda x, z: 0.0
    up = lambda quads: [q for q in quads if len({p[1] for p in q}) == 1]
    lone = stand_in.rock_faces({(0, 1)}, {(0, 1): [(1, 0)]}, ground, 0.8, least)['wall']
    assert len(lone) == 1 and not up(lone), 'a lone box is its bare side: no flat top'
    pair = stand_in.rock_faces({(0, 1), (0, 2)}, {(0, 1): [(1, 0)], (0, 2): [(1, 0)]}, ground, 0.8, least)['wall']
    assert len(up(pair)) == 2, 'boxes side by side share their tops'


def test_two_neighbouring_boxes_with_lids_at_different_heights_leave_no_gap_between_them():
    """cave-rock-lids (Mt. Moon B2F (35,28)/(35,29): lids 0.67 apart, nothing between): the higher box has a face on its side toward the lower one, from the lower lid up."""
    ground = lambda x, z: 0.0 if z < 2 else 0.5                                    # the second box's feet stand 0.5 higher: its lid is 0.5 higher
    q = stand_in.rock_faces({(1, 1), (1, 2)}, {(1, 1): [(1, 0)], (1, 2): [(1, 0)]}, ground, 0.8, lambda x, z: 0.0)['wall']
    lids = {round(p[1], 3) for f in q if len({round(v[1], 3) for v in f}) == 1 for p in f}
    assert lids == {0.8, 1.3}, lids
    shared = [f for f in q if all(abs(v[2] - 1.5) < 1e-6 for v in f)]               # a face on the line between the two cells (z = 1.5)
    assert len(shared) == 1, shared
    ys = sorted(v[1] for v in shared[0])
    assert ys[0] == 0.8 and ys[-1] == 1.3, ys                                       # from the lower lid up to the higher
    # two boxes whose lids are level get no such face
    level = stand_in.rock_faces({(1, 1), (1, 2)}, {(1, 1): [(1, 0)], (1, 2): [(1, 0)]}, lambda x, z: 0.0, 0.8, lambda x, z: 0.0)['wall']
    assert not [f for f in level if all(abs(v[2] - 1.5) < 1e-6 for v in f)]
