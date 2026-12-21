"""Rule I (route23-river-slab, owner decision via the coordinator): an island, a group of walked cells every neighbour of which is water, stands on ONE
level and has a bank face from that level down to the bed on every side. Route 23's island (x 8..13, z 99..103) was drawn as a tilted slab (its two
sides disagree by 0.9) with no face to the water. Pure helpers over FireRed's tiles and a height list (the importer feeds them)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import island_rules  # noqa: E402


def fm_of(rows):
    return {'tiles': rows}


def test_an_island_is_a_walked_group_ringed_by_water():
    fm = fm_of(['.......',
                '.WWWWW.',
                '.W...W.',
                '.W...W.',
                '.WWWWW.',
                '.......'])
    assert island_rules.islands(fm) == [{(2, 2), (3, 2), (4, 2), (2, 3), (3, 3), (4, 3)}]


def test_a_group_that_touches_a_blocked_cell_the_edge_or_the_shore_is_no_island():
    shore = fm_of(['WWWWW', 'W...W', 'W...W', 'WWW.W', '.....'])         # joined to the shore by one walked cell
    blocked = fm_of(['WWWWW', 'W.X.W', 'W...W', 'WWWWW'])               # a blocked cell inside: a rock, not a bare island
    edge = fm_of(['WWW', 'W..', 'WWW'])                                # runs to the map edge
    for fm in (shore, blocked, edge):
        assert island_rules.islands(fm) == []


def test_route23_has_one_island_x8_13_z99_103():
    try:
        maps = _world()
    except FileNotFoundError as e:
        print('skipped:', e)
        return
    found = island_rules.islands(maps['route23'])
    assert len(found) == 1
    assert found[0] == {(x, z) for x in range(8, 14) for z in range(99, 104)}


def test_the_island_takes_one_level_the_median_of_its_walk_samples():
    # Route 23: the hole samples run from 2.7 on the west to 3.6 on the east
    samples = [2.7, 2.7, 2.8, 3.2, 3.4, 3.5, 3.6, 3.6, 3.6]
    level = island_rules.island_level(samples)
    assert level == 3.4
    assert island_rules.island_level([5.0]) == 5.0
    assert island_rules.island_level([1.0, 2.0]) == 1.5


def test_a_bank_face_stands_on_every_outer_edge_of_the_island_and_on_no_other_shore():
    tiles = ['.......',
             '.WWWWW.',
             '.W...W.',
             '.WWWWW.',
             '.......']
    cells = {(2, 2), (3, 2), (4, 2)}
    levels = {(x, z): 1.0 for z, row in enumerate(tiles) for x, c in enumerate(row) if c == 'W'}
    faces = island_rules.island_faces(tiles, cells, levels, lambda x, z: [3.4] if 1.5 < x < 4.5 and 1.5 < z < 2.5 else [9.0])
    assert len(faces) == 3 * 2 + 2                                # 3 north + 3 south + 1 west + 1 east: the mainland's shore (cells at 9.0) gets none here
    assert all(max(f[2], f[3]) == 3.4 for f in faces)
    import wet_rules
    assert all(abs(f[4] - (1.0 - wet_rules.SHORE_DOWN)) < 1e-9 for f in faces), 'down to under the water, as W8 lays them'
    assert {f[5] for f in faces} == {(0, -1), (0, 1), (-1, 0), (1, 0)} or {f[5] for f in faces} == {(0, 1), (0, -1), (1, 0), (-1, 0)}


def test_the_wet_rules_lay_no_faces_on_an_islands_edge_and_keep_every_other_shore():
    import wet_rules
    tiles = ['.......', '.WWWWW.', '.W...W.', '.WWWWW.', '.......']
    cells = island_rules.covered({'tiles': tiles}, {})
    assert cells == {(2, 2), (3, 2), (4, 2)}
    levels = {(x, z): 1.0 for z, row in enumerate(tiles) for x, c in enumerate(row) if c == 'W'}
    faces = wet_rules.bank_faces(tiles, levels, lambda x, z: [3.4])
    kept = island_rules.without_island_edges(faces, cells)
    assert len(faces) - len(kept) == 8, 'the island carried 8 of W8\'s faces (3 north, 3 south, west, east)'
    assert kept and all(f in faces for f in kept), 'the mainland shore keeps its faces'
    assert island_rules.without_island_edges(faces, set()) == faces
    assert island_rules.covered({'tiles': tiles}, {'ground': 'firered'}) == set(), "on FireRed's own ground rule I does not run: W8 keeps the island"


def _glb_world(folder, tiles, heights):
    """A ground file drawn at `heights` ({cell: y}) in one grass material, and a height file of the same, for the step to read (res 1)."""
    import json
    import harbour_rules as hr
    path = os.path.join(folder, 'ground.glb')
    grid = [[heights.get((x, z), 0.0) for x in range(len(tiles[0]))] for z in range(len(tiles))]
    hr.write_walk(path, [((x, z), 'grass01_com') for z in range(len(tiles)) for x in range(len(tiles[0])) if tiles[z][x] != 'W'], {}, [], grid, 1)
    json.dump({'res': 1, 'grid': grid}, open(os.path.join(folder, 't_height.json'), 'w'))
    json.dump({'t': {'scenes': [{'path': 'letsgo/ground.glb', 'sha256': ''}]}}, open(os.path.join(folder, 'scenery.json'), 'w'))
    return path


def test_the_step_cuts_the_tilted_ground_and_sets_the_walk_height_to_the_islands_level():
    import json
    import tempfile
    tiles = ['.......', '.WWWWW.', '.W...W.', '.W...W.', '.WWWWW.', '.......']
    cells = {(x, z) for x in (2, 3, 4) for z in (2, 3)}
    heights = {c: 2.7 + 0.45 * (c[0] - 2) for c in cells}                # tilted 2.7 .. 3.6 across the island
    with tempfile.TemporaryDirectory() as root:
        _glb_world(root, tiles, heights)
        fm = {'id': 't', 'tiles': tiles}
        changed = island_rules.apply(root, 't', fm, log=lambda s: None)
        grid = json.load(open(os.path.join(root, 't_height.json')))['grid']
        assert changed
        level = {grid[z][x] for x, z in cells}
        assert len(level) == 1, 'one walk height for the whole island'
        assert abs(level.pop() - island_rules.island_level([heights[c] for c in cells])) < 0.001
        manifest = json.load(open(os.path.join(root, 'scenery.json')))
        assert any(e['path'].endswith('t_island.glb') for e in manifest['t']['scenes'])
        assert not island_rules.apply(root, 't', fm, log=lambda s: None), 'the step ran: left'


def test_the_row_names_the_ground_maps_with_an_island_computed_from_firereds_tiles():
    import json
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    row = json.load(open(os.path.join(root, 'an-island-stands-on-one-level.json'), encoding='utf-8'))
    assert row['id'] == 'an-island-stands-on-one-level' and row['at'] == '1.2.2'
    try:
        maps = _world()
        import test_walk_ground as tw
    except FileNotFoundError as e:
        print('skipped:', e)
        return
    got = sorted(m for m in tw.LETSGO_GROUND_MAPS if island_rules.islands(maps[m]))
    assert sorted(row['areas']) == got, "the row is what the rule says, from FireRed's tiles"


def _world():
    import register_areas
    return register_areas.world()
