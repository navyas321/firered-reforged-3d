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


# ---- second reader (Fixer 3 #23, 12-21): gaps found reading the step, tests a, b, c, f of the review (fixer3-runs\island-rule-review.md) ----
def _world_with_holes(root, tiles, heights, hole_cells):
    """_glb_world plus the height file's `holes` (res 1: one row of '0'/'1' letters per grid row; 1 = the game fills ground there)."""
    import json
    _glb_world(root, tiles, heights)
    hp = os.path.join(root, 't_height.json')
    h = json.load(open(hp))
    h['holes'] = [''.join('1' if (x, z) in hole_cells else '0' for x in range(len(tiles[0]))) for z in range(len(tiles))]
    json.dump(h, open(hp, 'w'))


def test_a_island_sample_the_game_would_fill_is_not_also_drawn_by_the_islands_flat_piece():
    """RISK 1: on the line, Route 23's island samples at x 8..9.5 are holes (1): the game fills ground there at the grid height. The step lays its own
    flat piece at that same height over the same samples and must take the hole off (0), or the two coplanar sheets fight. Red on the PR head."""
    import json
    import tempfile
    tiles = ['.......', '.WWWWW.', '.W...W.', '.W...W.', '.WWWWW.', '.......']
    cells = {(x, z) for x in (2, 3, 4) for z in (2, 3)}
    with tempfile.TemporaryDirectory() as root:
        _world_with_holes(root, tiles, {c: 3.4 for c in cells}, {(2, 2), (2, 3)})
        assert island_rules.apply(root, 't', {'id': 't', 'tiles': tiles}, log=lambda s: None)
        holes = json.load(open(os.path.join(root, 't_height.json')))['holes']
        assert all(holes[z][x] == '0' for x, z in cells), 'the flat piece draws the island: no sample of it is left for the game to fill'


def test_b_an_island_the_step_cannot_draw_keeps_a_bank_face_from_someone():
    """RISK 2: covered() takes W8's faces off every island of a Let's Go map, but apply() leaves an island with no ground material in the files
    ('left as it is'): then nobody lays its faces. After apply, either the island's faces exist (<map>_islandbank.glb) or covered() no longer names it.
    The file holds no ground over the island, only over the shore. Red on the PR head (which does neither)."""
    import json
    import tempfile
    tiles = ['.......', '.WWWWW.', '.W...W.', '.W...W.', '.WWWWW.', '.......']
    cells = {(x, z) for x in (2, 3, 4) for z in (2, 3)}
    with tempfile.TemporaryDirectory() as root:
        _glb_world(root, tiles, {c: 3.4 for c in cells})
        # the ground file keeps only the shore: rewrite it with the island's cells left out
        import harbour_rules as hr
        grid = json.load(open(os.path.join(root, 't_height.json')))['grid']
        hr.write_walk(os.path.join(root, 'ground.glb'), [((x, z), 'grass01_com') for z in range(len(tiles)) for x in range(len(tiles[0]))
                                                           if tiles[z][x] != 'W' and (x, z) not in cells], {}, [], grid, 1)
        fm = {'id': 't', 'tiles': tiles}
        island_rules.apply(root, 't', fm, log=lambda s: None)
        entry = json.load(open(os.path.join(root, 'scenery.json')))['t']
        faces_laid = os.path.exists(os.path.join(root, 't_islandbank.glb'))
        files = [os.path.join(root, 'ground.glb')]
        grid = json.load(open(os.path.join(root, 't_height.json')))['grid']
        # the importer's wet rules ask with the files and the grid (wet_rules.bank_step): an island rule I leaves is not named, so W8 keeps its faces
        assert faces_laid or not (island_rules.covered(fm, entry, files, grid, 1) & cells), 'an island left alone must keep W8\'s faces'


def test_c_an_island_with_a_ledge_cell_and_a_big_spread_is_left_not_flattened():
    """RISK 3: the median flattens whatever the island holds. A ledge ('L') or stairs inside an island is a real drop: an island holding any cell that is
    not plain walked ground ('.') and whose samples span more than 1.0 is left as it is. Red on the PR head (it flattens everything)."""
    import json
    import tempfile
    tiles = ['.......', '.WWWWW.', '.W.L.W.', '.W...W.', '.WWWWW.', '.......']
    cells = {(x, z) for x in (2, 3, 4) for z in (2, 3)}
    heights = {c: (4.6 if c[0] == 4 else 3.2 if c[0] == 3 else 2.8) for c in cells}
    with tempfile.TemporaryDirectory() as root:
        _glb_world(root, tiles, heights)
        before = json.load(open(os.path.join(root, 't_height.json')))['grid']
        island_rules.apply(root, 't', {'id': 't', 'tiles': tiles}, log=lambda s: None)
        assert json.load(open(os.path.join(root, 't_height.json')))['grid'] == before, 'a ledge island keeps its heights'


def test_f_a_second_run_changes_nothing():
    """RISK 8: the step is skipped on a second run (its file is in the entry), and the grid, the manifest and the files stay byte for byte."""
    import json
    import tempfile
    tiles = ['.......', '.WWWWW.', '.W...W.', '.W...W.', '.WWWWW.', '.......']
    cells = {(x, z) for x in (2, 3, 4) for z in (2, 3)}
    with tempfile.TemporaryDirectory() as root:
        _glb_world(root, tiles, {c: 2.7 + 0.45 * (c[0] - 2) for c in cells})
        fm = {'id': 't', 'tiles': tiles}
        island_rules.apply(root, 't', fm, log=lambda s: None)
        snap = {n: open(os.path.join(root, n), 'rb').read() for n in sorted(os.listdir(root))}
        island_rules.apply(root, 't', fm, log=lambda s: None)
        assert snap == {n: open(os.path.join(root, n), 'rb').read() for n in sorted(os.listdir(root))}



def test_d_a_bridge_strip_ringed_by_water_is_not_an_island_and_keeps_w8s_faces():
    """RISK 4: world.json's tile letters cannot tell a bridge deck from land, so a bridge strip with water all round passes `islands`. The files can: a
    triangle of a bridge's material over the cells makes it no island: nothing cut, no walk height set, and the wet rules' faces stay (covered names none)."""
    import json
    import tempfile
    import harbour_rules as hr
    tiles = ['.......', '.WWWWW.', '.W...W.', '.WWWWW.', '.......']
    cells = {(2, 2), (3, 2), (4, 2)}
    with tempfile.TemporaryDirectory() as root:
        _glb_world(root, tiles, {c: 3.4 for c in cells})
        grid = json.load(open(os.path.join(root, 't_height.json')))['grid']
        # the strip is drawn as a deck: the shore keeps grass, the strip's cells a bridge material
        hr.write_walk(os.path.join(root, 'ground.glb'), [((x, z), 'bridge02_com' if (x, z) in cells else 'grass01_com') for z in range(len(tiles))
                                                           for x in range(len(tiles[0])) if tiles[z][x] != 'W'], {}, [], grid, 1)
        fm = {'id': 't', 'tiles': tiles}
        entry = json.load(open(os.path.join(root, 'scenery.json')))['t']
        files = [os.path.join(root, 'ground.glb')]
        assert island_rules.islands(fm), 'the tiles alone call it an island'
        assert not island_rules.covered(fm, entry, files, grid, 1), 'the files show a deck: W8 keeps the faces'
        logged = []
        island_rules.apply(root, 't', fm, log=logged.append)
        assert json.load(open(os.path.join(root, 't_height.json')))['grid'] == grid
        assert not os.path.exists(os.path.join(root, 't_island.glb')) and any('bridge' in s for s in logged)


def test_e_a_census_of_the_made_files_finds_the_islands_cut_samples_drawn():
    """RISK 7: the ground over the island is cut at its cell edges after the lane census; a later census over the made files (terrain.DrawnGround of the
    entry's scenes, which float_census reads) must find the flat piece standing there at the island's level, never nothing and never the tilted ground."""
    import json
    import tempfile
    import terrain
    tiles = ['.......', '.WWWWW.', '.W...W.', '.W...W.', '.WWWWW.', '.......']
    cells = {(x, z) for x in (2, 3, 4) for z in (2, 3)}
    heights = {c: 2.7 + 0.45 * (c[0] - 2) for c in cells}
    with tempfile.TemporaryDirectory() as root:
        _glb_world(root, tiles, heights)
        island_rules.apply(root, 't', {'id': 't', 'tiles': tiles}, log=lambda s: None)
        scenes = json.load(open(os.path.join(root, 'scenery.json')))['t']['scenes']
        drawn = terrain.DrawnGround(terrain.up_ground([os.path.join(root, os.path.basename(e['path'])) for e in scenes]), 1, [[-99.0] * 7 for _ in range(6)])
        level = json.load(open(os.path.join(root, 't_height.json')))['grid'][2][3]
        for x, z in cells:
            assert abs(drawn.at(x, z) - level) < 0.02, 'the sample (%d, %d) is drawn at the island\'s level, not bare (-99) nor tilted' % (x, z)


def test_a_declined_island_is_logged_with_its_reason_and_keeps_its_faces():
    """RISK 3: the limit's log line, and the declined island's faces (laid at the edge the files draw), where the PR head laid none."""
    import json
    import tempfile
    tiles = ['.......', '.WWWWW.', '.W.L.W.', '.W...W.', '.WWWWW.', '.......']
    cells = {(x, z) for x in (2, 3, 4) for z in (2, 3)}
    heights = {c: (4.6 if c[0] == 4 else 3.2 if c[0] == 3 else 2.8) for c in cells}
    with tempfile.TemporaryDirectory() as root:
        _glb_world(root, tiles, heights)
        import wet_rules
        water = [((x, 1.0, z), (x + 1, 1.0, z), (x, 1.0, z + 1)) for z in range(len(tiles)) for x in range(len(tiles[0])) if tiles[z][x] == 'W']
        saved = wet_rules._body_triangles, wet_rules.bank_material
        wet_rules._body_triangles = lambda f: [tuple((a + 0.5, y, b + 0.5) for a, y, b in t) for t in water]      # the water sheet the files would draw
        wet_rules.bank_material = lambda files, top: (os.path.join(root, 'ground.glb'), 'grass01_com')
        logged = []
        try:
            island_rules.apply(root, 't', {'id': 't', 'tiles': tiles}, log=logged.append)
        finally:
            wet_rules._body_triangles, wet_rules.bank_material = saved
        assert any('left as it is' in s and 'ledge' in s for s in logged), logged
        assert os.path.exists(os.path.join(root, 't_islandbank.glb')), 'the declined island carries the faces the wet rules left off it'


def test_a_plain_island_over_the_spread_limit_is_left_and_route_23s_tilt_is_not():
    assert island_rules.declined(['.W.'], {(0, 0)}, [1.0, 1.0 + island_rules.MAX_SPREAD + 0.1])
    assert island_rules.declined(['.W.'], {(0, 0)}, [1.96, 3.64]) is None, "Route 23's 1.68 tilt is what the rule is for"
    assert island_rules.declined(['L.W'], {(0, 0), (1, 0)}, [1.0, 1.4]) is None, 'a ledge island with a small spread is a plain tilt'
