"""The rules that lay a map's Let's Go models on FireRed's grid (area_rules.py, world_fit.entries), on made-up maps:
no game file needed. usage: python test_area_rules.py   (or pytest)
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import world_fit  # noqa: E402


def made_map(rows, **kw):
    w = len(rows[0])
    return dict(dict(id='m', tiles=rows, cells=[0] * (w * len(rows)), behaviors=[0] * (w * len(rows)), warps=[],
                     connections=[], props=[]), **kw)


def test_a_cave_fill_takes_no_stone_with_grass_on_it_and_keeps_the_bare_ones():
    def stone(*mats):
        return dict(kind='rock', tris=[(m, ((0, 0, 0), (1, 0, 0), (0, 1, 0))) for m in mats], bbox=(0, 1, 0, 1), centre=(0.5, 0.5))
    grassy = stone('rock01_com_grass01_com|rock01_com', 'rock01_com_grass01_com|grass01_com')
    bare = stone('rock01_com|rock01_com')
    assert area_rules.has_grass(grassy) and not area_rules.has_grass(bare)
    pool = [('road020_00', [grassy, bare]), ('road003_00', [grassy])]
    got = area_rules.bare_stones(True, pool)
    assert got == [('road020_00', [bare]), ('road003_00', [])], got
    assert area_rules.bare_stones(False, pool) == pool, 'an outdoor map keeps its grassy stones'
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "rocks_by_model[:] = area_rules.bare_stones(cave, rocks_by_model)" in src


def test_a_cave_fill_takes_the_caves_own_rock_and_never_a_grass_one_from_the_last_tier():
    def stone(mat):
        return dict(kind='rock', tris=[(mat, ((0, 0, 0), (1, 0, 0), (0, 1, 0)))], bbox=(0, 1, 0, 1), centre=(0.5, 0.5))
    own, grassy, bare = stone('rock01_r011d01'), stone('grass01_com'), stone('rock01_com')
    pool = [('r011d0102_00', [own]), ('road002_2_00', [bare])]
    assert area_rules.own_stones(True, pool, {'r011d0102_00'}) == [('r011d0102_00', [own])]
    assert area_rules.own_stones(False, pool, {'r011d0102_00'}) == pool
    assert area_rules.own_stones(True, pool, {'none'}) == pool, 'a cave whose model holds no rock keeps the bare neighbour rocks'
    late = [('road003_00', [grassy, bare])]
    assert area_rules.late_stones(True, late, pool, {'r011d0102_00'}) == []
    assert area_rules.late_stones(True, late, pool, {'none'}) == [('road003_00', [bare])]
    assert area_rules.late_stones(False, late, pool, {'r011d0102_00'}) == late
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "area_rules.late_stones(cave, " in src and "area_rules.own_stones(cave, rocks_by_model, mine)" in src


def test_a_cave_with_no_rock_of_its_own_is_never_filled_with_a_neighbours_grass_topped_rock():
    """BUG-d497c68c seen again (Seafoam B3F): a model's own material is `rock01_com_grass01_com` (the `|layer` names come only in the converted file), so the
    grass test read it as bare rock. No rock that wears a grass or leaf picture is planted in a cave, from any tier; with none left the fill draws nothing
    and the cell takes the made cave rock (cave_rock)."""
    def rock(mat):
        tris = [(mat, ((0.1, 0, 0.1), (0.9, 0, 0.1), (0.5, 0.6, 0.9))), (mat, ((0.1, 0, 0.1), (0.5, 0.6, 0.9), (0.1, 0.6, 0.5)))]
        return dict(kind='rock', key=(0, 0), path='', tris=tris, bbox=(0.1, 0.9, 0.1, 0.9), centre=(0.5, 0.5), low=0.0)
    fm = made_map(['XX', '..'])
    pool = [('road020_00', [rock('rock01_com_grass01_com')]), ('road003_00', [rock('rock02_leaf01')])]
    mine = {'r020d0103_00'}
    rocks = area_rules.own_stones(True, area_rules.bare_stones(True, pool), mine)
    late = lambda: ([], area_rules.late_stones(True, pool, rocks, mine))
    cover = [[0.0, 0.0], [0.0, 0.0]]
    out = area_rules.fill(fm, cover, [], rocks, ground=lambda x, z: 0.0, more=late)
    assert [f for f in out if f.get('drawn') or f.get('source')] == [], out
    bare = [('road002_00', [rock('rock01_com')])]
    out = area_rules.fill(fm, cover, [], area_rules.bare_stones(True, bare), ground=lambda x, z: 0.0)
    assert any(f.get('source') for f in out), 'a bare rock is still planted'


def test_seam_is_the_middle_of_the_overlap():
    # Route 2's way: a south model on rows 40-79 and a north model on rows 0-49 of a 24 x 80 map.
    south, north = [0, 24, 40, 80], [0, 24, 0, 50]
    s, n = area_rules.band_seams([south, north], 24, 80)
    assert s == {'up': 44.5} and n == {'down': 44.5}
    assert area_rules.beyond(s, 10, 40) and not area_rules.beyond(s, 10, 50)
    assert area_rules.beyond(n, 10, 50) and not area_rules.beyond(n, 10, 40)
    # Bands that only touch: the seam is their shared edge; a band reaching the map's edge has no seam there.
    a, b = area_rules.band_seams([[0, 30, 0, 20], [30, 108, 0, 20]], 108, 20)
    assert a == {'right': 29.5} and b == {'left': 29.5}
    assert area_rules.band_seams([[0, 24, 0, 20]], 24, 20) == [{}]


def test_entries_group_cells_and_take_kinds():
    maps = dict(gate=dict(id='gate', indoor=True, tiles=['.'], connections=[], tilesets=['primary/general', 'secondary/gate']),
                cave=dict(id='cave', indoor=False, tiles=['.'], connections=[], tilesets=['primary/general', 'secondary/cave']),
                route_center=dict(id='route_center', indoor=True, tiles=['.'], connections=[], tilesets=['primary/general', 'secondary/pokemon_center']))
    fm = made_map(['....'] * 4, connections=[dict(map='x', direction='up', offset=0)],
                  warps=[dict(at=[1, 2], map='gate'), dict(at=[2, 2], map='gate'), dict(at=[0, 0], map='cave'),
                         dict(at=[3, 3], map='route_center')])
    es = world_fit.entries(fm, maps)
    got = sorted((e['at'], e['kind']) for e in es)
    assert got == [((0.0, 0.0), 'cave'), ((1.5, 2.0), 'gate'), ((3.0, 3.0), 'pc')], got
    # A map no connection joins (a cave floor) has no cave mouths of its own: its warps are ladders.
    fm2 = made_map(['..'], warps=[dict(at=[0, 0], map='cave')])
    assert world_fit.entries(fm2, maps) == []


def part(kind, centre, mats=('x',), size=0.4, low=0.0):
    x, z = centre
    tri = ((x - size, low, z - size), (x + size, low + 1.0, z), (x, low + 1.0, z + size))
    return dict(kind=kind, key=(0, int(x * 100 + z)), centre=centre, bbox=(x - size, x + size, z - size, z + size),
                tris=[(m, tri) for m in mats], low=low, path='')


def test_a_tree_of_a_batched_mesh_goes_whole_with_its_own_crown_not_the_nearest():
    # C39 (tree-crown-seat-by-trunk-class): model_parts gives each part of a batched tree mesh its tree (`tree`, from tree_crowns.owners).
    # Tree A stands on a cell one walks on, tree B on a blocking cell; A's crown card hangs nearer B's trunk than A's. SF-5 takes A
    # with its own crown and keeps B whole: the crown never stays drawn over a trunk taken away.
    fm = made_map(['.X.', '...'])
    a_trunk = dict(part('tree', (0, 0), ('area02_tree1_tree_miki',)), tree=(0, 0))
    b_trunk = dict(part('tree', (1, 0), ('area02_tree1_tree_miki',)), tree=(0, 50))
    a_crown = dict(part('tree', (0.8, 0.1)), tree=(0, 0))
    b_crown = dict(part('tree', (1.1, 0.2)), tree=(0, 50))
    gone, kept, n = area_rules.cull([a_trunk, b_trunk, a_crown, b_crown], fm, lambda x, z: 0.0)
    assert gone == {a_trunk['key'], a_crown['key']}
    assert [{p['key'] for p in t['parts']} for t in kept] == [{b_trunk['key'], b_crown['key']}]
    # Two trees of one mesh are never one thing by nearness, even with their trunks closer than TREE_REACH.
    near = dict(part('tree', (1.3, 0.1), ('area02_tree1_tree_miki',)), tree=(0, 99))
    groups = sorted(sorted(p['key'] for p in t['parts']) for t in area_rules.things([b_trunk, near, b_crown]))
    assert groups == sorted([sorted([b_trunk['key'], b_crown['key']]), [near['key']]])
    # Nor through a trunk between them that no batched mesh names (a trunk-only mesh): it joins one of them, never both.
    a2 = dict(part('tree', (0, 0), ('area02_tree1_tree_miki',)), tree=(0, 0))
    between = part('tree', (0.54, 0), ('area02_tree1_tree_miki',))
    b2 = dict(part('tree', (1.08, 0), ('area02_tree1_tree_miki',)), tree=(0, 50))
    for t in area_rules.things([a2, between, b2]):
        assert len({p['tree'] for p in t['parts'] if p.get('tree')}) <= 1, [p['key'] for p in t['parts']]


def test_a_tree_on_a_walkable_cell_goes_and_one_on_a_blocking_cell_stays():
    fm = made_map(['X..', '...'])
    parts = [part('tree', (0, 0), ('area02_tree1_tree_miki',)), part('tree', (0.3, 0.2)),
             part('tree', (2, 1), ('area02_tree1_tree_miki',)), part('tree', (2.2, 1.1))]
    gone, kept, n = area_rules.cull(parts, fm, lambda x, z: 0.0)
    assert n == 1 and len(kept) == 1
    assert {p['key'] for p in kept[0]['parts']} == {parts[0]['key'], parts[1]['key']}
    assert gone == {parts[2]['key'], parts[3]['key']}


def test_a_lamp_post_is_taken_away_whole_or_stays_whole_and_stands_on_the_ground():
    # S-30: a lamp is base, pole and head, one above the other. Its pole stands on a path cell and its head's middle falls in
    # the blocking cell beside it: judged by part the head stayed in the air (Viridian City); judged as a lamp it goes with its base.
    fm = made_map(['..', '.X'])
    lamp = [part('prop', (1.0, 0.4), size=0.2, low=0.0), part('prop', (1.0, 0.45), size=0.2, low=1.0),
            part('prop', (1.0, 0.7), size=0.4, low=2.0)]
    for i, p in enumerate(lamp):
        p['key'] = (0, i)
    gone, kept, n = area_rules.cull(lamp, fm, lambda x, z: 0.0)
    assert gone == {(0, 0), (0, 1), (0, 2)} and kept == [] and n == 1, (gone, kept)
    fm2 = made_map(['XX'])
    gone, kept, n = area_rules.cull(lamp, fm2, lambda x, z: 0.0)
    assert gone == set() and len(kept) == 1 and len(kept[0]['parts']) == 3
    # the ground-level check: the same lamp over ground one and a half tiles lower hangs in the air, over ground higher it is sunk
    gone, kept, n = area_rules.cull(lamp, fm2, lambda x, z: -1.5)
    assert len(gone) == 3 and kept == []
    gone, kept, n = area_rules.cull(lamp, fm2, lambda x, z: 1.5)
    assert len(gone) == 3 and kept == []


def test_a_flower_card_that_hangs_over_a_walked_cell_is_not_drawn():
    """BUG-e99fce33 (Safari Center (10,17) to (11,19)): Let's Go's flower cards of a raised bed stayed in the air over the walk when the bed's ground was taken."""
    fm = made_map(['XX..', '....'])
    hung = part('walk', (2, 0), mats=('flower01_com2',), low=0.55)
    stands = part('walk', (3, 0), mats=('flower01_com1',), low=0.05)
    on_cliff = part('walk', (0, 0), mats=('flower01_com',), low=1.0)
    bed = part('walk', (2, 1), mats=('flowerbed01_com',), low=0.55)
    mown = part('walk', (3, 1), mats=('grass_s01',), low=0.55)
    for k, p in enumerate((hung, stands, on_cliff, bed, mown)):
        p['key'] = (0, k)
    gone = area_rules.cull([hung, stands, on_cliff, bed, mown], fm, lambda x, z: 0.0)[0]
    assert gone == {(0, 0)}
    # a placed building's own window box stays with it
    assert area_rules.cull([hung], fm, lambda x, z: 0.0, keep={(0, 0)})[0] == set()
    # and where the importer lifts the model's part onto the walk, it is measured there
    assert area_rules.cull([hung], fm, lambda x, z: 0.0, lift=lambda x, z: -0.5)[0] == set()


def test_a_cave_fill_takes_no_crystal_that_stands_on_its_point():
    """BUG-0b7aa320's Cerulean rows: the cave's hanging crystals were stood on floor cells, point down."""
    def cone(x, foot, top):
        def ring(r, y):
            return [(x + r, y, 0.0), (x, y, r), (x - r, y, 0.0), (x, y, -r)]
        a, b = ring(foot, 0.0), ring(top, 1.0)
        tris = [('crystal_t004d01_02', t) for i in range(4) for t in ((a[i], a[(i + 1) % 4], b[i]), (a[(i + 1) % 4], b[(i + 1) % 4], b[i]))]
        r = max(foot, top)
        return dict(kind='rock', key=(0, x), centre=(x, 0), bbox=(x - r, x + r, -r, r), tris=tris, low=0.0, path='')
    down, up = cone(0, 0.02, 0.3), cone(3, 0.3, 0.02)
    assert area_rules.point_down(down) and not area_rules.point_down(up)
    assert [p['key'] for p in area_rules.boulders([down, up], cave=False)] == [(0, 0), (0, 3)], 'outdoors as before'
    # Victory Road's drums: a cliff column is Let's Go's to place, never a cell's rock
    drum = dict(up, key=(0, 9), tris=[('column01_01', t) for _, t in up['tris']])
    assert area_rules.is_column(drum) and not area_rules.is_column(up)


def test_mountain_cells_are_firereds_wall_and_top_never_a_single_rock():
    fm = made_map(['XXX.'])
    fm['tilesets'] = ['primary/general', 'secondary/x']
    fm['cells'] = [113, 159, 121, 113]
    assert area_rules.mountain_cells(fm) == {(0, 0), (2, 0)}
    assert not area_rules.mountain_cells(dict(fm, indoor=True))


def test_a_mountain_of_4_by_3_cells_has_no_single_rock_and_a_closed_top(tmp_path, monkeypatch):
    """cliffs-as-boulders (BUG-74d4b493): Route 22's mountain stood as one boulder a cell."""
    import import_letsgo_field as field
    import cliff_mesh
    import stand_in
    uv = ((0.0, 0.0),) * 3
    wall = [((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (1.0, 2.0, 0.0)), ((0.0, 0.0, 0.0), (1.0, 2.0, 0.0), (0.0, 2.0, 0.0))]
    faces = [('ground01', ((0.0, 0.0, 0.0), (0.0, 0.0, 1.0), (1.0, 0.0, 0.0)), uv)] + [('cliff01_com', t, uv) for t in wall]
    written = {}

    def write(dst, faces_out, pictures, rates, meshes, mesh_pictures, foot=None):
        written.update(faces_out)
        open(dst, 'wb').write(b'mountain')
    monkeypatch.setattr(field.gf2glb, 'convert', lambda tmp, texdir, dst, **kw: open(dst, 'wb').write(b'model'))
    monkeypatch.setattr(stand_in, 'glb_faces', lambda path, detail=False: faces)
    monkeypatch.setattr(stand_in, 'material_picture', lambda glb, mat, dst: dst)
    monkeypatch.setattr(stand_in, 'picture_rate', lambda f, mat: 1.0)
    monkeypatch.setattr(stand_in, 'write_faces', write)
    monkeypatch.setattr(cliff_mesh, 'band_templates', lambda f: {})
    fm = made_map(['......', '.XXXX.', '.XXXX.', '.XXXX.', '......'])
    fm['tilesets'] = ['primary/general', 'secondary/x']
    fm['cells'] = [113 if ch == 'X' else 1 for row in fm['tiles'] for ch in row]
    cells = {(x, z) for x in range(1, 5) for z in range(1, 4)}
    heights = dict(fill=[dict(cell=list(c), kind='rock', source=dict(model='m')) for c in sorted(cells)], cover=[[0.0] * 6 for _ in range(5)])
    md = dict(area='area01', row=dict(model='road'), rec=dict(tmp='t', texdir='x'))
    # the model's own rise under one cell is not the wall's height: the made mass stands there too
    rise = [((0.6, 0.5, 0.6), (1.4, 0.5, 0.6), (1.0, 0.5, 1.4))]
    got = field.mountain_step(str(tmp_path), 'made', fm, heights, lambda x, z: 0.0, rise, [md], str(tmp_path), None, lambda *a: None)
    assert got['path'] == 'letsgo/made_cliffs.glb'
    assert heights['fill'] == [] and all(heights['cover'][z][x] == 1.0 for x, z in cells), 'no single rock on it'
    tops = {(round(sum(v[0] for v in q) / 4), round(sum(v[2] for v in q) / 4)) for name, quads in written.items() for q in quads
            if max(v[1] for v in q) - min(v[1] for v in q) < 1e-6 and q[0][1] > 1.0}
    assert tops == cells, 'no hole in its top'
    left = field.walls_without_no_cube(str(tmp_path), 'made', [[1, 1], [0, 0]], heights)
    assert left == [[0, 0]], 'and no filler of the game on it'
    # and where the model's own cliff stands at that height, nothing is made over it
    high = [((-1.0, 5.0, -1.0), (20.0, 5.0, -1.0), (-1.0, 5.0, 20.0))]
    heights['fill'] = [dict(cell=list(c), kind='rock', source=dict(model='m')) for c in sorted(cells)]
    assert field.mountain_step(str(tmp_path), 'made', fm, heights, lambda x, z: 0.0, high, [md], str(tmp_path), None, lambda *a: None) is None and heights['fill'] == []


def test_a_low_crystal_is_no_stone_of_a_cell():
    """BUG-2ade1ce1: a flat pink splash and pale shards lay on Cerulean Cave 2F's floor."""
    piece = lambda h, name: dict(tris=[(name, ((0.0, 0.0, 0.0), (0.6, 0.0, 0.0), (0.3, h, 0.3)))])
    assert area_rules.is_shard(piece(0.24, 'crystal_t004d01_02|crystal_01_t004d01'))
    assert not area_rules.is_shard(piece(0.8, 'crystal_01')) and not area_rules.is_shard(piece(0.24, 'rock01')), 'a standing crystal, a low rock'


def test_fill_kind_reads_firered_tiles():
    fm = made_map(['XX'], tree_metatiles=[5], props=[dict(kind='house', at=[1, 0], size=[1, 1])])
    fm['cells'] = [5, 9]
    assert area_rules.fill_kind(fm, 0, 0) == 'tree' and area_rules.fill_kind(fm, 1, 0) == 'tree'
    out = area_rules.fill(fm, [[0.0, 1.0]], [('own', [dict(kind='tree', parts=[part('tree', (3, 0))], centre=(3, 0))])], [])
    assert out == [dict(cell=[0, 0], kind='tree', scale=1.0, shrunk=False, intrudes=0, source=dict(model='own', group=0, first=300, at=[3, 0],
                                                                            parts=[[0, 300]], low=0.0))]


def walk_blocked_above(monkeypatch):
    """A made thing with `clears` stands on a walked cell, at any scale over it, on the two cells by the path (x 0 and 1). (A tree moved off its trunk's middle is planted on its own middle, so a
    lopsided box no longer makes a fill that must shrink.)"""
    monkeypatch.setattr(area_rules, 'blocks_walk', lambda fm, t, x, z, k, *rest: x <= 1 and k > t.get('clears', 9.0))


def test_a_tree_cell_takes_the_maps_own_tree_at_three_quarters_before_another_models(monkeypatch):
    """row T (maps one by one): 13 maps took another model's tree though their own model has one."""
    walk_blocked_above(monkeypatch)
    fm = made_map(['X.'], tree_metatiles=[5])
    fm['cells'] = [5, 0]
    own = dict(kind='tree', parts=[part('tree', (5, 5), size=0.4)], centre=(5, 5), clears=0.75)      # over the path at its size, clear at 0.75
    other = dict(kind='tree', parts=[part('tree', (9, 9), size=0.4)], centre=(9, 9))
    models = [('mine', [own]), ('next_door', [other])]
    out = area_rules.fill(dict(fm, own_models={'mine'}), [[0.0, 0.0]], models, [])
    assert out[0]['source']['model'] == 'mine' and out[0]['scale'] == 0.75 and out[0]['shrunk'], out
    out = area_rules.fill(fm, [[0.0, 0.0]], models, [])
    assert out[0]['source']['model'] == 'next_door', 'with no own model named, as before'


def test_fill_kind_takes_the_maps_own_fence_metatiles():
    # BUG-d154595f: Route 18's picket rail along Cycling Road is metatile 244, a fence in the map's `fence_metatiles` (D-716) but not in the
    # general tileset's short FENCES list; it was filled with a boulder (a 0.4 hump on the rail's line), not a fence.
    fm = made_map(['XXX'], tree_metatiles=[5])
    fm['cells'] = [244, 231, 9]
    fm['fence_metatiles'] = [244]
    assert area_rules.fill_kind(fm, 0, 0) == 'fence'      # the map's own fence metatile
    assert area_rules.fill_kind(fm, 1, 0) == 'fence'      # the general list still holds
    assert area_rules.fill_kind(fm, 2, 0) == 'rock'       # any other blocked cell stays rock
    assert area_rules.fill_kind(dict(fm, fence_metatiles=[]), 0, 0) == 'rock'


def test_fill_kind_order_tree_and_sign_beat_a_fence_metatile_and_a_fence_beats_a_house_cell():
    # D-716 order: a tree metatile and a sign are read before the fence rule, so a fence metatile that is also a tree metatile or has a sign
    # on it stays a tree / a sign; the fence rule is read before a house footprint's undergrowth (the old FENCES list stood there too).
    fm = made_map(['XXXX'])
    fm['cells'] = [244, 244, 244, 244]
    fm['fence_metatiles'] = [244]
    assert area_rules.fill_kind(fm, 0, 0) == 'fence'
    assert area_rules.fill_kind(dict(fm, tree_metatiles=[244]), 0, 0) == 'tree'
    assert area_rules.fill_kind(dict(fm, signs=[dict(at=(1, 0))]), 1, 0) == 'sign'
    assert area_rules.fill_kind(dict(fm, signs=[dict(at=(1, 0))]), 0, 0) == 'fence'
    house = dict(fm, props=[dict(kind='house', at=(2, 0), size=(2, 1))])
    assert area_rules.fill_kind(house, 2, 0) == 'fence'
    assert area_rules.fill_kind(dict(house, fence_metatiles=[]), 2, 0) == 'tree'


def test_fill_kind_on_the_real_maps_route18_rail_and_three_island_rows():
    # BUG-d154595f on the real world.json (skipped without it): Route 18's rail x=17 rows 0..5 and Three Island's rows z=6, z=12 (x=16..20 / the
    # island's 20 column) are fence metatiles of the map: with the old rule (no fence_metatiles) every one of them was a rock.
    import register_areas
    try:
        maps = register_areas.world()
    except FileNotFoundError as e:
        print('skipped:', e)
        return
    r18 = maps['route18']
    for z in range(0, 6):
        assert r18['tiles'][z][17] == 'X' and area_rules.fill_kind(r18, 17, z) == 'fence' and area_rules.fill_kind(dict(r18, fence_metatiles=[]), 17, z) == 'rock', z
    t3 = maps['three_island']
    for x, z in ((16, 6), (17, 6), (20, 8), (20, 9), (20, 10)):
        assert area_rules.fill_kind(t3, x, z) == 'fence' and area_rules.fill_kind(dict(t3, fence_metatiles=[]), x, z) == 'rock', (x, z)


def test_a_sevii_map_draws_a_fence_metatile_cell_as_ground_not_as_a_cliff_wall():
    # SV-3 (sevii_ground): a blocked cell is a cliff wall only when fill_kind calls it rock. A map's own fence metatile (a log post, a rail) is ground
    # with a fence fill, as on every Kanto map; a bare rock cell is still a wall; a building's cell is still no wall.
    import import_letsgo_field
    fm = made_map(['XXXX'])
    fm['cells'] = [244, 9, 9, 9]
    fm['fence_metatiles'] = [244]
    assert not import_letsgo_field.sevii_wall_cell(fm, 0, 0)
    assert import_letsgo_field.sevii_wall_cell(fm, 1, 0)
    assert not import_letsgo_field.sevii_wall_cell(fm, 1, 0, built={(1, 0)})
    assert import_letsgo_field.sevii_wall_cell(dict(fm, fence_metatiles=[]), 0, 0)


def test_a_fill_stays_off_the_cells_one_walks_on():
    # A wide tree on the blocking cell beside a path: drawn smaller, so it covers less than half of the path cell.
    fm = made_map(['X.'], tree_metatiles=[5])
    fm['cells'] = [5, 0]
    wide = dict(kind='tree', parts=[part('tree', (5, 5), size=1.4)], centre=(5, 5))
    narrow = dict(kind='tree', parts=[part('tree', (9, 9), size=0.4)], centre=(9, 9))
    # R6: the nearest (wide) would have to shrink to 0.54 to fit its cell; a tree is never shrunk under 0.75 where a smaller one of its kind is there (12-22): the narrow one.
    harbour_fm = dict(fm, id='vermilion')
    out = area_rules.fill(harbour_fm, [[0.0, 0.0]], [('own', [wide, narrow])], [])
    assert out[0]['scale'] == 1.0 and out[0]['source']['at'] == [9, 9] and not out[0]['shrunk'], out
    assert area_rules.fill(harbour_fm, [[0.0, 0.0]], [('own', [wide])], [])[0]['scale'] == 0.54, 'with no smaller tree the cell is not left bare'
    # (a tree whose body lies off its centre, over the path: it is planted on its own middle, at full size; it took the 0.75 shrink until 12-22)
    lopsided = dict(kind='tree', parts=[part('tree', (6.0, 5), size=0.4)], centre=(5, 5))
    out = area_rules.fill(fm, [[0.0, 0.0]], [('own', [lopsided])], [])
    assert out[0]['scale'] == 1.0 and not out[0]['shrunk'] and out[0]['source']['at'] == [6.0, 5], out


def test_nothing_covers_a_way_in():
    # S-3: a crown above head height is fine over an ordinary path cell, not over the two cells before a door.
    fm = made_map(['X..'], tree_metatiles=[5])
    fm['cells'] = [5, 0, 0]
    fm['warps'] = [dict(at=[2, 0], map='house')]
    assert area_rules.ways_in(fm) == {(1, 0), (2, 0)}
    crown = dict(kind='tree', parts=[part('tree', (5, 5), size=1.4)], centre=(5, 5))
    ground = lambda x, z: 0.0
    out = area_rules.fill(fm, [[0.0, 1.0, 1.0]], [('own', [crown])], [], ground)
    assert out[0].get('source') is None or not area_rules.reaches(fm, crown, 0, 0, out[0]['scale'], ground, None, area_rules.ways_in(fm)), out


def test_no_fill_stands_on_the_cell_an_arrow_warp_leads_into():
    """stills10-diglett-entrances-sealed: a blocked cell with nothing covering it, that an arrow warp leads into, gets no fill (Victory Road's ways out)."""
    fm = made_map(['.X'], tree_metatiles=[5])
    fm['cells'] = [0, 5]
    w = len(fm['tiles'][0])
    fm['behaviors'] = [0x62, 0]                     # MB_EAST_ARROW_WARP on cell (0, 0): one walks east into (1, 0)
    fm['warps'] = [dict(at=[0, 0], map='outside')]
    wide = dict(kind='tree', parts=[part('tree', (5, 5), size=0.4)], centre=(5, 5))
    out = area_rules.fill(fm, [[1.0, 0.0]], [('own', [wide])], [], lambda x, z: 0.0)
    assert out == [dict(cell=[1, 0], kind='tree', source=None, dropped=True)], out


def test_a_crown_above_head_height_stands_on_nothing():
    # SF-5a: a flat crown 2 cells up over a path cell stands on nothing; the same at 1 cell up stands there.
    high = ((-0.5, 2.0, -0.5), (0.5, 2.0, -0.5), (0.0, 2.0, 0.5))
    low = tuple((x, 1.0, z) for x, _, z in high)
    assert not world_fit.low_samples(high, 0.0) and len(world_fit.low_samples(low, 0.0)) >= 4


if __name__ == '__main__':
    test_a_fill_stays_off_the_cells_one_walks_on()
    test_nothing_covers_a_way_in()
    test_a_crown_above_head_height_stands_on_nothing()
    test_seam_is_the_middle_of_the_overlap()
    test_entries_group_cells_and_take_kinds()
    test_a_tree_on_a_walkable_cell_goes_and_one_on_a_blocking_cell_stays()
    test_fill_kind_reads_firered_tiles()
    print('ok')


def test_a_patch_of_grass_is_cells_side_by_side():
    # S-7: a diagonal touch is not a patch.
    got = sorted(sorted(p) for p in area_rules.patches({(0, 0), (1, 0), (1, 1), (5, 5), (6, 6)}))
    assert got == [[(0, 0), (1, 0), (1, 1)], [(5, 5)], [(6, 6)]]


def test_a_buildings_sill_is_never_below_its_ground():
    # R-15 census: over slopes, a building placed on its door stands with every foundation vertex at or above the ground under it (up to the lift cap);
    # the old rule (the ground at the door alone) sank the uphill side into the hill (Route 2).
    foundation = [('x', ((0.0, 0.0, 0.0), (2.0, 0.0, 0.0), (2.0, 0.0, 2.0))), ('x', ((0.0, 0.0, 0.0), (2.0, 0.0, 2.0), (0.0, 0.0, 2.0))),
                  ('x', ((0.0, 0.0, 0.0), (2.0, 3.0, 0.0), (0.0, 3.0, 2.0)))]
    parts = [dict(kind='building', key=(0, 1), centre=(1, 1), bbox=(0, 2, 0, 2), tris=foundation, low=0.0, path='')]
    src, dst = (1.0, 0.0), (5.0, 5.0)
    for slope in (0.0, 0.05, 0.2, 0.4, 2.0):
        for k in (1.0, 0.8):
            ground = lambda x, z, s=slope: s * (z - 5.0)
            dy = area_rules.sill_dy(parts, src, dst, k, ground, 0.0)
            at_door = ground(*dst)
            assert dy >= at_door - 1e-9, (slope, k)
            assert dy <= at_door + area_rules.SILL_LIFT_MAX + 1e-9, (slope, k)
            for _, tri in foundation[:2]:
                for v in tri:
                    g = ground(dst[0] + k * (v[0] - src[0]), dst[1] + k * (v[2] - src[1]))
                    assert dy + k * v[1] >= min(g, at_door + area_rules.SILL_LIFT_MAX) - 1e-9, (slope, k, v)



def test_a_building_is_lifted_only_by_the_ground_under_it_on_cells_one_walks_on():
    # R-15a (BUG-85342e11, the float census): ground rising under a building's back over cells one cannot reach lifted the whole building and its
    # door off the street (Saffron's east gate stand-in stood 0.6 over the street, its back corner over the border's 0.5).
    foundation = [('x', ((0.0, 0.0, 0.0), (4.0, 0.0, 0.0), (4.0, 0.0, 4.0))), ('x', ((0.0, 0.0, 0.0), (4.0, 0.0, 4.0), (0.0, 0.0, 4.0)))]
    parts = [dict(kind='building', key=(0, 1), centre=(2, 2), bbox=(0, 4, 0, 4), tris=foundation, low=0.0, path='')]
    src, dst = (2.0, 4.0), (10.0, 10.5)          # the door's face on the south side: the building stands on cells 8..12, 6..10 (world)
    back = lambda x, z: 0.5 if z < 7.5 else 0.0     # the ground rises under its back row (world z 6.5: cell row 7)
    fm = made_map(['X' * 16] * 8 + ['.' * 16] * 8, tree_metatiles=[])      # rows 0..7 cannot be walked on, rows 8.. can
    assert area_rules.sill_dy(parts, src, dst, 1.0, back, 0.0) == 0.5, 'R-15: every foundation vertex lifts it'
    assert area_rules.sill_dy(parts, src, dst, 1.0, back, 0.0, area_rules.walked(fm)) == 0.0, 'R-15a: the back over cells one cannot reach does not'
    front = lambda x, z: 0.3 if x > 11.5 and z > 9.0 else 0.0     # ground rising under its front east corner, on a cell one walks on, still lifts it
    assert abs(area_rules.sill_dy(parts, src, dst, 1.0, lambda x, z: max(back(x, z), front(x, z)), 0.0, area_rules.walked(fm)) - 0.3) < 1e-9


def test_nothing_of_the_ground_or_border_is_above_the_horizon_band():
    # R-15b census: ground, paving and border parts above the highest ground by more than the reach are sky; the rest of the kinds are left alone.
    top = 10.0
    for kind in ('ground', 'paving', 'border'):
        assert not area_rules.in_the_sky(kind, top + area_rules.SKY_REACH, top)
        assert area_rules.in_the_sky(kind, top + area_rules.SKY_REACH + 0.01, top)
    assert not area_rules.in_the_sky('building', top + 100, top) and not area_rules.in_the_sky('tree', top + 100, top)

def test_the_shore_boulder_is_the_harbours_but_a_wide_fill_is_scaled_to_its_cell_on_every_map():
    # D-629: a shore boulder cell imports as it did on every map but the harbour; R6's fit to the cell (at most 1.5 across) is every map's now.
    shore = made_map(['XW'], tree_metatiles=[])
    shore['cells'] = [0, 0]
    assert area_rules.fill_kind(shore, 0, 0) == 'rock' and area_rules.fill_kind(dict(shore, id='vermilion'), 0, 0) == 'fence'
    fm = made_map(['X.'], tree_metatiles=[5])
    fm['cells'] = [5, 0]
    wide = dict(kind='tree', parts=[part('tree', (5, 5), size=1.4)], centre=(5, 5))
    for m in (fm, dict(fm, id='vermilion')):
        assert area_rules.fill(m, [[0.0, 0.0]], [('own', [wide])], [])[0]['scale'] == 0.54


def test_a_trunk_no_mesh_names_joins_the_nearer_named_tree_whatever_the_order():
    # (terrain.tree_filter's rule: the nearest trunk first.) The unnamed trunk is 0.5 from A's trunk and 0.58 from B's, both within TREE_REACH:
    # it is A's, in every order the parts come in.
    a = dict(part('tree', (0, 0), ('area02_tree1_tree_miki',)), tree=(0, 0))
    between = part('tree', (0.5, 0), ('area02_tree1_tree_miki',))
    b = dict(part('tree', (1.08, 0), ('area02_tree1_tree_miki',)), tree=(0, 50))
    want = sorted([sorted([a['key'], between['key']]), [b['key']]])
    import itertools
    for order in itertools.permutations([a, between, b]):
        got = sorted(sorted(p['key'] for p in t['parts']) for t in area_rules.things(list(order)))
        assert got == want, ([p['key'] for p in order], got)


def test_every_firered_way_out_is_open():
    """stills10-diglett-entrances-sealed, on the real world.json: the cell every arrow warp of every map leads into (FireRed's way out, drawn open in
    its wall) is a way in (area_rules.ways_in), so no fill stands on it; a cave's six ways out are entries of kind 'cave' at exactly those cells.
    Skipped without the world (CI makes it first)."""
    import register_areas
    try:
        maps = register_areas.world()
    except FileNotFoundError as e:
        print('skipped:', e)
        return
    n = 0
    for mid, fm in maps.items():
        w = len(fm['tiles'][0])
        ways = area_rules.ways_in(fm)
        for wp in fm['warps']:
            step = world_fit.ARROW_WARP_STEP.get(fm['behaviors'][wp['at'][1] * w + wp['at'][0]])
            if step is not None:
                n += 1
                assert (wp['at'][0] + step[0], wp['at'][1] + step[1]) in ways, (mid, wp['at'])
    assert n > 0
    caves = {'mt_moon_1f', 'mt_moon_b1f', 'mt_moon_b2f', 'rock_tunnel_1f', 'rock_tunnel_b1f', 'digletts_cave_north_entrance', 'digletts_cave_b1f',
             'digletts_cave_south_entrance', 'victory_road_1f', 'victory_road_2f', 'victory_road_3f'}
    exits = {mid: [(e['warp'], e['at'], e['map'], e['kind']) for e in world_fit.cave_exits(maps[mid], maps, caves)] for mid in sorted(caves)}
    assert exits['digletts_cave_north_entrance'] == [((4, 6), (4, 7), 'route2', 'cave')]
    assert exits['digletts_cave_south_entrance'] == [((4, 6), (4, 7), 'route11', 'cave')]
    assert exits['mt_moon_1f'] == [((18, 37), (18, 38), 'route4', 'cave')]
    assert exits['rock_tunnel_1f'] == [((18, 37), (18, 38), 'route10', 'cave')]
    assert exits['victory_road_1f'] == [((11, 20), (11, 21), 'route23', 'cave')]
    assert exits['victory_road_2f'] == [((48, 12), (48, 13), 'route23', 'cave')]
    assert not any(exits[m] for m in caves - {'digletts_cave_north_entrance', 'digletts_cave_south_entrance', 'mt_moon_1f', 'rock_tunnel_1f',
                                             'victory_road_1f', 'victory_road_2f'})


def test_a_fill_is_judged_by_the_triangles_it_emitted_not_by_the_nearest_fill_cell():
    """saffron-16-10-tree-fill (Saffron (16,10) was covered 0.62 by a tree fill the check had not dropped): two adjacent fills and a third scene share the
    walkable cell (16,10). Fill A's wide crown (cell (16,8)) reaches over it, its middle nearer fill B's cell (17,8); B's own crown stands
    nowhere near. The fill to drop is A: the cell is clear once A's triangles are gone, and B (which never touched the cell) stays."""
    import import_letsgo_field as imp
    rows = ['X' * 24 for _ in range(14)]
    rows[10] = rows[10][:16] + '.' + rows[10][17:]
    fm = made_map(rows)
    crown_a = [[(15.5, 1.0, 9.5), (19.5, 1.0, 10.0), (15.5, 1.0, 10.5)]]
    crown_b = [[(17.2, 1.0, 7.8), (17.8, 1.0, 7.8), (17.8, 1.0, 8.4)]]
    other = [[(15.5, 1.0, 10.3), (16.5, 1.0, 10.3), (16.5, 1.0, 10.5)]]
    half = world_fit.SUB * world_fit.SUB / 2
    on_cell = lambda tris: {s for t in tris for s in world_fit.low_samples(t, 0.0, world_fit.HEAD) if (s[0] // world_fit.SUB, s[1] // world_fit.SUB) == (16, 10)}
    assert len(on_cell(crown_a)) >= half and len(on_cell(other)) > 0 and not on_cell(crown_b)       # A alone covers the cell, B not at all
    tris = [((16, 8), t) for t in crown_a] + [((17, 8), t) for t in crown_b]
    dropped = imp.fills_on_ways(fm, lambda x, z: 0.0, set(), other, tris)
    assert dropped == {(16, 8)}, dropped
    left = [t for cell, t in tris if cell not in dropped]
    assert len(on_cell(left + other)) < half


def test_cull_takes_nothing_whose_middle_stands_on_a_cell_firered_blocks():
    # Route 17 (second reviewer): a piece is taken away only where FireRed's cell is walkable. A fence with no FireRed fence run
    # on a blocking cell stays; a tree on a blocking cell stays even when its triangles reach a walkable cell beside it.
    fm = made_map(['X.', 'X.'])
    fence = part('fence', (0, 0), ('area02_fence1',), size=0.45)
    big_tree = part('tree', (0, 1), ('area02_tree1_tree_miki',), size=0.9)
    gone, kept, n = area_rules.cull([fence, big_tree], fm, lambda x, z: 0.0)
    assert gone == set() and n == 0 and len(kept) == 2, (gone, n, len(kept))
    # the same fence on a walkable cell, still with no run to fit, goes
    fm2 = made_map(['.X', '.X'])
    gone, kept, n = area_rules.cull([fence], fm2, lambda x, z: 0.0)
    assert n == 1 and gone == {fence['key']}, (gone, n)


def _stone_parts(group=7, at=(4.0, 4.0), side=0.6):
    """A stone drawn flat-shaded as Victory Road's rubble is: a cube of 12 triangles in three parts of two faces each, every part with corners of its
    own (joined to the others by place only, as world_fit's parts split such a mesh)."""
    x0, z0 = at
    c = lambda i, j, k: (x0 + i * side, k * side, z0 + j * side)      # noqa: E731
    faces = [  # two triangles a face; corners (i, j, k): x, z, y
        [(c(0, 0, 1), c(1, 0, 1), c(1, 1, 1)), (c(0, 0, 1), c(1, 1, 1), c(0, 1, 1))],      # top
        [(c(0, 0, 0), c(1, 0, 0), c(1, 0, 1)), (c(0, 0, 0), c(1, 0, 1), c(0, 0, 1))],      # front
        [(c(0, 1, 0), c(1, 1, 0), c(1, 1, 1)), (c(0, 1, 0), c(1, 1, 1), c(0, 1, 1))],      # back
        [(c(0, 0, 0), c(0, 1, 0), c(0, 1, 1)), (c(0, 0, 0), c(0, 1, 1), c(0, 0, 1))],      # left
        [(c(1, 0, 0), c(1, 1, 0), c(1, 1, 1)), (c(1, 0, 0), c(1, 1, 1), c(1, 0, 1))],      # right
        [(c(0, 0, 0), c(1, 0, 0), c(1, 1, 0)), (c(0, 0, 0), c(1, 1, 0), c(0, 1, 0))],      # bottom
    ]
    parts = []
    for n, (a, b) in enumerate(((0, 1), (2, 3), (4, 5))):
        tris = [('rock01_r023d02', t) for t in faces[a] + faces[b]]      # no column picture: BUG-0b7aa320 takes those from the pool
        xs = [v[0] for _, t in tris for v in t]
        zs = [v[2] for _, t in tris for v in t]
        bbox = (min(xs), max(xs), min(zs), max(zs))
        parts.append(dict(group=group, first=n * 8, path='column_block', tris=tris, bbox=bbox, centre=((bbox[0] + bbox[1]) / 2, (bbox[2] + bbox[3]) / 2),
                          low=min(v[1] for _, t in tris for v in t), key=(group, n * 8), kind='rock'))
    return parts


def test_mc11_a_caves_rock_is_the_whole_stone_not_one_of_its_faces():
    # BUG-cc0edacb: Victory Road's fills took one part of a stone, two or three of its faces, and stood it on a blocked cell: thin dark slabs tilted
    # in the floor. A cave's rock is the stone: the parts of one mesh that meet at a corner's place.
    parts = _stone_parts()
    other = _stone_parts(group=8, at=(4.6, 4.0))          # another mesh touching it at a face: a stone of its own
    faces = area_rules.boulders(parts + other)
    assert len(faces) == 6 and all(len(p['tris']) == 4 for p in faces), 'outdoors the rule is as it was: each part'
    rocks = area_rules.boulders(parts + other, cave=True)
    assert [len(r['tris']) for r in rocks] == [12, 12], rocks
    assert [[q['key'] for q in r['stone']] for r in rocks] == [[p['key'] for p in parts], [p['key'] for p in other]]
    assert rocks[0]['bbox'] == (4.0, 4.6, 4.0, 4.6) and rocks[0]['low'] == 0.0
    # the fill of a blocked cell takes the whole stone: every part, placed by the stone's middle
    out = area_rules.fill(made_map(['X']), [[0.0]], [], [('own', rocks[:1])])
    src = out[0]['source']
    assert src['parts'] == [list(p['key']) for p in parts] and src['at'] == [4.3, 4.3] and src['low'] == 0.0, out


def test_mc11_census_no_rock_of_victory_roads_floors_is_a_face_of_a_stone():
    # With your own Let's Go files: the three floors' fills can take only whole stones (the smallest has 12 triangles or more); on the line before
    # MC-11 their pools were 624 parts of 4 to 24 triangles, every one a face group of a stone.
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs or not os.path.isdir(romfs):
        print("skipped: FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        return
    import tempfile
    import gf2glb
    import import_letsgo_field as field

    class Models(field.Models):
        def texdir(self, area):          # geometry only: no picture is exported
            return os.path.join(self.work, 'tex', area)
    with tempfile.TemporaryDirectory() as work:
        models = Models(romfs, work)
        for mid in ('victory_road_1f', 'victory_road_2f', 'victory_road_3f'):
            row = field.plan()[mid][0]
            assert row['cave'], mid
            root = (row['root'][0], row['root'][1], field.SCALE)
            rec = models.get(row['area'], row['model'], root)
            parts = area_rules.model_parts(rec['m'], root, True, gf2glb.decode_vertices, rec['placed'])
            rocks = area_rules.boulders(parts, cave=True)
            # BUG-0b7aa320: the floors' models hold no stone but their cliff columns, and those are no cell's rock
            assert not any(area_rules.is_column(r) for r in rocks), mid
            small = [(r['key'], len(r['tris'])) for r in rocks if len(r['tris']) < 12]
            assert not small, (mid, small[:5])
            models.cache.clear()


def test_r15a_lifts_by_the_ground_alone_an_eave_is_the_over_walked_rule_s():
    # over-walked-clearance: the lift that raised an eave to just over 1.5 is gone (1.5 is under RED's head); what hangs under the clearance over a
    # walked cell is cut or slid by the over-walked rules (test_walk_clearance.py), and the building stays on its ground.
    foundation = [('x', ((0.0, 0.0, 0.0), (4.0, 0.0, 0.0), (4.0, 0.0, 4.0))), ('x', ((0.0, 0.0, 0.0), (4.0, 0.0, 4.0), (0.0, 0.0, 4.0)))]
    src, dst = (2.0, 4.0), (10.0, 10.5)          # the building stands on world cells 8..12, 6..10; its roof edge (src x 5) hangs over world x 13
    back = lambda x, z: 0.12 if z < 7.5 else 0.0     # the ground rises under its back row, over cells one cannot reach
    fm = made_map(['X' * 13 + '.' * 3] * 8 + ['.' * 16] * 8, tree_metatiles=[])      # rows 0..7: only x 13.. can be walked on
    walk = area_rules.walked(fm)

    def lift(eave_y):
        roof = [('roof', ((3.0, eave_y, 0.0), (5.0, eave_y, 0.0), (5.0, eave_y, 2.0)))]
        parts = [dict(kind='building', key=(0, 1), centre=(2, 2), bbox=(0, 5, 0, 4), tris=foundation + roof, low=0.0, path='')]
        return area_rules.sill_dy(parts, src, dst, 1.0, back, 0.0, walk), area_rules.sill_dy(parts, src, dst, 1.0, back, 0.0)
    assert lift(3.0) == (0.0, 0.12), 'a roof well over head height: R-15a lowers it as before'
    assert lift(1.6) == (0.0, 0.12) and lift(3.0) == (0.0, 0.12)


def test_a_fence_cell_nothing_touches_is_not_covered():
    # BUG-6e58efa6: three blocked cells with a FireRed fence metatile (231, the general list) and cover 1.0 (set by a building's box): the one no triangle touches is named;
    # the one a triangle lies on and the one a triangle's box only reaches the edge of keep their cover.
    fm = made_map(['XXX'])
    fm['cells'] = [231, 231, 231]
    cover = [[1.0, 1.0, 1.0]]
    boxes = [(-0.4, 0.4, -0.4, 0.4)]            # a triangle over cell 0
    assert area_rules.fence_cells_nothing_touches(fm, cover, boxes) == [(1, 0), (2, 0)]
    assert area_rules.fence_cells_nothing_touches(fm, cover, boxes + [(0.5, 1.5, 0, 0.2)]) == [(2, 0)], 'a triangle over cell 1 touches it'
    # a box that only reaches the cell's edge (x 0.5) does not touch cell 1 ... but one that reaches 0.51 does
    assert area_rules.fence_cells_nothing_touches(fm, cover, [(-0.4, 0.5, 0, 0)]) == [(1, 0), (2, 0)]
    assert area_rules.fence_cells_nothing_touches(fm, cover, [(-0.4, 0.51, 0, 0)]) == [(2, 0)]


def test_a_cell_with_a_real_triangle_or_no_cover_or_another_kind_is_left_alone():
    fm = made_map(['XXX'], tree_metatiles=[5])
    fm['cells'] = [231, 5, 231]
    # cell 1 is a tree cell (not a fence); cell 2 has cover under half already; cell 0 is covered and touched
    cover = [[1.0, 1.0, 0.3]]
    assert area_rules.fence_cells_nothing_touches(fm, cover, [(-0.4, 0.4, -0.4, 0.4)]) == []


def test_a_fence_cell_a_fill_piece_lies_on_is_not_left_to_the_game_filler():
    # Saffron Connection (22,1) and (27,0): fence cells (metatiles 246 and 244, in the map's fence_metatiles) the planner drew no fence on (cover under half),
    # with a rock fill piece of the stairs lying on them: the game stood its plain white filler fence beside the rock.
    fm = made_map(['XXXX'], fence_metatiles=[246, 244])
    fm['cells'] = [246, 244, 246, 5]
    cover = [[0.0, 0.49, 0.0, 0.0]]
    rock = [(-0.4, 0.4, -0.4, 0.4), (0.7, 1.6, 0.0, 0.3)]      # a piece on cell 0 and one across cells 1 and 2 (to x 1.6 reaches cell 2's square)
    assert area_rules.fence_cells_a_fill_piece_touches(fm, cover, rock) == [(0, 0), (1, 0), (2, 0)]
    # a fence cell nothing touches still gets its fence (the game's filler); a cell of another kind (5) is not a fence cell
    assert area_rules.fence_cells_a_fill_piece_touches(fm, cover, [(-0.4, 0.4, -0.4, 0.4)]) == [(0, 0)]
    assert area_rules.fence_cells_a_fill_piece_touches(fm, cover, [(2.6, 3.4, 0, 0)]) == []
    # a cell with a real piece drawn on it (cover 1.0 once drawn) is unchanged
    assert area_rules.fence_cells_a_fill_piece_touches(fm, [[1.0, 1.0, 1.0, 1.0]], rock) == []
    # a box that only reaches a cell's edge does not touch it
    assert area_rules.fence_cells_a_fill_piece_touches(fm, cover, [(-0.4, 0.5, 0, 0)]) == [(0, 0)]


# --- BUG-b63569f9 (D-1174, D-1175): a bare stone cell stands a mound, not a flat slab -------------------------------------------------

def rock_slab(centre, width, high, depth=None, key=(0, 1)):
    """One Let's Go rock: a flat-topped box `width` x `high` x `depth` (two top triangles, two sides), its foot at height 0."""
    x, z = centre
    d = depth if depth is not None else width
    a, b, c, e = (x - width / 2, 0.0, z - d / 2), (x + width / 2, 0.0, z - d / 2), (x + width / 2, high, z - d / 2), (x - width / 2, high, z - d / 2)
    f, g = (x - width / 2, high, z + d / 2), (x + width / 2, high, z + d / 2)
    tris = [('rock', (e, c, g)), ('rock', (e, g, f)), ('rock', (a, b, c)), ('rock', (a, c, e))]
    return dict(kind='rock', key=key, centre=centre, bbox=(x - width / 2, x + width / 2, z - d / 2, z + d / 2), tris=tris, low=0.0, path='')


def stone_map(rows, cells, **kw):
    fm = made_map(rows, tree_metatiles=[], stone_metatiles=[105], fence_metatiles=[])
    fm['cells'] = cells
    return dict(fm, **kw)


def test_a_bare_stone_cell_takes_a_mound_over_walked_cells_nothing_of_it():
    # D-1174 M-1 to M-4: Lavender row 19's case: one 1.11 x 0.34 x 1.03 rock on a stone cell at the map's edge beside a walked cell: stretched up to stand
    # 0.75 over the ground, and (a rim cell) kept inside its own cell, so nothing of it lies over the walked cell at any height (today: 0.34 and 0.055 over it).
    fm = stone_map(['X.'], [105, 0])
    rock = rock_slab((5, 5), 1.11, 0.34, 1.03)
    out = area_rules.fill(fm, [[0.0, 1.0]], [], [('own', [rock])], ground=lambda x, z: 0.0, mound={(0, 0)})
    assert len(out) == 1 and out[0]['mound'] is True and 'mound_fallback' not in out[0]
    top = 0.34 * out[0]['scale'] * out[0]['stretch']
    assert abs(top - area_rules.MOUND_HIGH) < 0.01, out
    assert out[0]['scale'] * 1.11 <= 1.0 + 1e-9 and out[0]['scale'] * 1.03 <= 1.0 + 1e-9     # a rim cell stays inside its cell
    assert not area_rules.blocks_walk(fm, dict(kind='rock', parts=[rock], centre=rock['centre']), 0, 0, out[0]['scale'], lambda x, z: 0.0, {}, (), out[0]['stretch'])
    # the rule today: no mound, the rock at its own height over the walked cell beside it
    today = area_rules.fill(fm, [[0.0, 1.0]], [], [('own', [rock])], ground=lambda x, z: 0.0)
    assert 'mound' not in today[0] and 'stretch' not in today[0]


def test_a_core_cell_keeps_its_width_and_a_rim_cell_does_not():
    fm = stone_map(['XXX', 'XXX', 'XXX'], [105] * 9)
    rock = rock_slab((5, 5), 1.3, 0.4, 1.3)
    out = area_rules.fill(fm, [[0.0] * 3] * 3, [], [('own', [rock])], ground=lambda x, z: 0.0, mound={(1, 1)})
    core = [f for f in out if f['cell'] == [1, 1]][0]
    assert core['scale'] == 1.0 and core['mound'] is True      # nothing walked among its 8 neighbours, not on the edge
    fm2 = stone_map(['XXX', 'XXX', 'XX.'], [105] * 8 + [0])
    edge = area_rules.fill(fm2, [[0.0] * 3] * 3, [], [('own', [rock])], ground=lambda x, z: 0.0, mound={(1, 1)})
    assert [f for f in edge if f['cell'] == [1, 1]][0]['scale'] < 1.0      # a walked cell among its 8 neighbours: inside its own cell
    #                                                                # the map's corner: inside its own cell


def test_mound_cells_that_cannot_take_a_mound_keep_todays_fill_and_are_counted():
    # M-8: no whole rock (a pebble under ROCK_WHOLE), or one that would need more than MOUND_STRETCH: today's fill, marked `mound_fallback`.
    fm = stone_map(['X.'], [105, 0])
    pebble = rock_slab((5, 5), 0.5, 0.2, 0.5)
    flat = rock_slab((5, 5), 1.2, 0.3, 1.2, key=(0, 2))        # as a rim cell: 0.83 wide, 0.25 high: 3.01 over the stretch
    for pieces in ([pebble], [flat]):
        out = area_rules.fill(fm, [[0.0, 1.0]], [], [('own', pieces)], ground=lambda x, z: 0.0, mound={(0, 0)})
        today = area_rules.fill(fm, [[0.0, 1.0]], [], [('own', pieces)], ground=lambda x, z: 0.0)
        assert out[0].get('mound_fallback') is True and 'mound' not in out[0] and 'stretch' not in out[0], out
        assert {k: v for k, v in out[0].items() if k != 'mound_fallback'} == today[0]


def test_cells_outside_the_mound_set_do_not_change():
    # a rock cell whose metatile is not stone, a cave's cell, a D-260 lowered cell: the importer leaves them out of `mound`; the fill is today's, record for record.
    fm = stone_map(['XX'], [105, 9])
    rock = rock_slab((5, 5), 1.11, 0.34, 1.03)
    base = area_rules.fill(fm, [[0.0, 0.0]], [], [('own', [rock])], ground=lambda x, z: 0.0)
    out = area_rules.fill(fm, [[0.0, 0.0]], [], [('own', [rock])], ground=lambda x, z: 0.0, mound={(0, 0)})
    assert out[1] == base[1] and 'mound' not in out[1]


def test_a_metatile_in_both_the_fence_and_stone_lists_is_a_fence():
    fm = stone_map(['X'], [105], fence_metatiles=[105])
    assert area_rules.fill_kind(fm, 0, 0) == 'fence'


def test_a_mound_is_measured_as_drawn_stretch_included():
    # M-7: a rock 0.2 high lies under the step (HIGH 0.25) over the walked cell beside it; stretched it reaches over it.
    fm = stone_map(['X.'], [105, 0])
    t = dict(kind='rock', parts=[rock_slab((0.5, 0), 1.8, 0.2, 1.0)], centre=(0.5, 0))
    assert not area_rules.reaches(fm, t, 0, 0, 1.0, lambda x, z: 0.0)
    assert area_rules.reaches(fm, t, 0, 0, 1.0, lambda x, z: 0.0, ky=3.0) == [(1, 0)]


def test_a_foreign_rock_on_a_stone_cell_is_rock_all_over():
    # M-6: Lavender's sand: a rock taken from Route 10's model wore Route 10's soil on its up-facing faces. rock_all: the side picture on every face.
    import gf2glb as g
    mat = dict(maps=[('Rock_tex', 0)], values={})
    assert g.choose('FieldRockShader01', mat, None, 1.0, 0.0)[0] == 'GroundTex01'
    assert g.choose('FieldRockShader01', mat, None, 1.0, 0.0, rock_all=True)[0] == 'Rock_tex'


def test_ground_under_a_covered_fence_cell_is_not_something_drawn_there():
    # Saffron Connection (45..47,22): asphalt lay under cells a box covered and a fence stands on in FireRed; the asphalt counted as a triangle that touches them.
    ground = ('asphalt1', 'asphalt01_area07', [(-0.4, 0, -0.4), (0.4, 0, -0.4), (0.4, 0, 0.4)])
    post = ('fence', 'fence01_01_area07_2', [(1.6, 0, -0.1), (1.9, 0, -0.1), (1.9, 0.5, 0.1)])
    boxes = area_rules.standing_boxes([ground, post])
    assert boxes == [(1.6, 1.9, -0.1, 0.1)], 'only the standing triangle is kept'
    fm = made_map(['XXX'])
    fm['cells'] = [231, 231, 231]
    assert area_rules.fence_cells_nothing_touches(fm, [[1.0, 1.0, 1.0]], area_rules.standing_boxes([ground])) == [(0, 0), (1, 0), (2, 0)]
    assert area_rules.fence_cells_nothing_touches(fm, [[1.0, 1.0, 1.0]], boxes) == [(0, 0), (1, 0)]


def _fence_map(w, h):
    fm = made_map(['X' * w] * h)
    fm['cells'] = [231] * (w * h)
    return fm, [[1.0] * w for _ in range(h)]


def _planned(mat_tris, w, h):
    # the fence cells the rule names for these standing triangles ([(name, material, triangle)])
    fm, cover = _fence_map(w, h)
    return set(area_rules.fence_cells_nothing_touches(fm, cover, area_rules.standing_triangles(mat_tris)))


def test_a_wide_flat_triangle_whose_box_but_not_area_covers_a_fence_cell_leaves_it_to_the_fence():
    # BUG-6e58efa6 (Route 21 North (3,14)): a sea-rock triangle 65 tiles wide has a box over the cell but the triangle itself does not cover it.
    # Half a 10 by 10 square, cut along the diagonal x + z = 10: cell (8,8) lies wholly beyond the cut, inside the box.
    tri = ('rock', 'fence01_01_area07_2', [(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (0.0, 0.0, 10.0)])
    planned = _planned([tri], 12, 12)
    assert (8, 8) in planned, 'the triangle does not cover cell (8,8): it is planned a fence'
    assert (11, 11) in planned and (1, 1) not in planned and (0, 0) not in planned, 'a cell the triangle lies on is not'


def test_a_triangle_that_covers_part_of_a_fence_cell_touches_it():
    # the other side: cell (5,5) (x and z 4.5 to 5.5) holds the cut's corner point (4.5, 4.5) side of x + z = 10, so the triangle lies on part of it
    tri = ('rock', 'fence01_01_area07_2', [(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (0.0, 0.0, 10.0)])
    planned = _planned([tri], 12, 12)
    assert (5, 5) not in planned and (4, 5) not in planned and (5, 4) not in planned
    assert (6, 6) in planned and (7, 5) in planned, 'cells wholly past the cut are planned'


def test_a_thin_triangle_crossing_a_fence_cell_diagonally_touches_it():
    # no corner of the triangle is inside cell (3,2) and no corner of the cell inside the triangle: only its edges cross the square
    tri = ('rock', 'fence01_01_area07_2', [(2.0, 0.0, 1.0), (4.0, 0.0, 3.0), (4.0, 0.0, 2.9)])
    planned = _planned([tri], 6, 6)
    assert (3, 2) not in planned and (2, 1) not in planned and (4, 3) not in planned
    assert (0, 5) in planned and (3, 0) in planned and (1, 3) in planned, 'cells it does not cross are planned'


def _fence_move(firered, reshaped, bent, change=8.89):
    # how far a fence part (a solid part no seat sets down) moves in all, as the importer adds it: `lift` (on a FireRed-ground map, FireRed's
    # ground minus the model's under the part's middle: the whole change) plus `thing_lift` where the rule asks for one (the same change minus
    # the map's offset, 0.0 on such a map).
    lift = change if firered else 0.0
    thing = change if area_rules.wants_thing_lift(firered, reshaped, bent) else 0.0
    return lift + thing


def test_a_fence_on_a_firered_ground_map_with_reshaped_ground_moves_by_the_change_once():
    # Route 5 (BUG: fences high in the sky seen from Cerulean): its fence group moved by 17.78 where the ground changed by 8.89, twice.
    assert _fence_move(True, [[True]], False) == 8.89, 'lift is the whole change on FireRed ground: no second one'


def test_a_firered_ground_map_with_no_reshaped_ground_moves_a_fence_by_the_change_once():
    assert _fence_move(True, None, False) == 8.89


def test_a_model_ground_map_with_reshaped_ground_still_moves_things_by_the_ground_change():
    # there `lift` is only the map's constant offset, and the change under the part comes from thing_lift (guard on the other side)
    assert area_rules.wants_thing_lift(False, [[True]], False)
    assert area_rules.wants_thing_lift(False, None, True), 'a cave floor levelled (bent) too'
    assert not area_rules.wants_thing_lift(False, None, False)


def test_a_firered_ground_map_with_a_bent_floor_asks_for_no_second_move():
    assert not area_rules.wants_thing_lift(True, None, True)


# --- BUG-70e70b97 (gaps-new-cells): a blocked cell of no kind that a player meets takes a mound ------------------------------------------

def kindless_map(rows, cells):
    fm = stone_map(rows, cells)
    fm['behaviors'] = [0] * len(cells)
    fm['map_type'] = 'MAP_TYPE_CITY'
    fm['signs'], fm['props'] = [], []
    return fm


def test_a_kindless_blocked_cell_beside_a_walked_cell_is_a_mound_cell():
    # Fuchsia's strip (metatile 824: no kind), Viridian Forest (643) and Route 2 (232): FireRed blocks them, nothing of Let's Go's stands on them.
    fm = kindless_map(['..X', '.XX', 'XXX'], [1, 1, 824, 1, 105, 232, 1, 643, 1])
    got = area_rules.kindless_beside_walk(fm)
    # (1,1) is a stone cell (105): the stone rule has it; (2,2) touches no walked cell: nobody meets it
    assert got == {(2, 0), (2, 1), (0, 2), (1, 2)}, got


def test_no_mound_stands_in_line_with_a_door_two_cells_or_less():
    # Pewter's museum door (25,4): the walked cell in front (25,5) and the kindless cell beyond (25,6) stay clear; the kindless cells beside it keep their mounds.
    rows = ['.....', '..d..', '.....', 'XXXXX']
    fm = kindless_map(rows, [1] * 15 + [824] * 5)
    fm['warps'] = [dict(at=[2, 1], map='m', to=[0, 0])]
    assert area_rules.kindless_beside_walk(dict(fm, warps=[])) == {(0, 3), (1, 3), (2, 3), (3, 3), (4, 3)}
    assert area_rules.kindless_beside_walk(fm) == {(0, 3), (1, 3), (3, 3), (4, 3)}


def test_a_cave_or_an_indoor_map_has_no_kindless_mound_cells():
    fm = kindless_map(['..X', '.XX', 'XXX'], [1, 1, 824, 1, 105, 232, 1, 643, 1])
    assert area_rules.kindless_beside_walk(dict(fm, map_type='MAP_TYPE_UNDERGROUND')) == set()
    assert area_rules.kindless_beside_walk(dict(fm, indoor=True)) == set()


def test_the_mound_cells_are_stone_cells_not_lowered_plus_every_kindless_cell_a_player_meets():
    # a D-260 lowered stone cell keeps today's fill (BUG-b63569f9), but a lowered KINDLESS cell (Route 2 (12,2): a 0.22 rock under tree crowns) takes the mound
    fm = kindless_map(['..X', '.XX', 'XXX'], [1, 1, 824, 1, 105, 232, 1, 643, 1])
    assert area_rules.mound_cells(fm, lowered={}) == {(1, 1), (2, 0), (2, 1), (0, 2), (1, 2)}
    assert area_rules.mound_cells(fm, lowered={(1, 1): 1.0, (2, 1): 1.0}) == {(2, 0), (2, 1), (0, 2), (1, 2)}


def test_the_setup_row_names_the_three_maps_measured_on_the_1_2_0_made_files():
    # measured (fixer3-runs/gaps/row-maps.json): the maps with a kindless blocked cell beside a walkable cell that the 1.2.0 report lists bare or its walls file lists
    import json
    here = os.path.dirname(os.path.abspath(__file__))
    row = json.load(open(os.path.join(here, '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'blocked-cells-of-no-kind-beside-a-path-take-a-mound.json'), encoding='utf-8'))
    assert row['at'] == '1.2.1' and sorted(row['areas']) == ['fuchsia', 'route2', 'viridian_forest']


# --- D-1282 (vp-stone-rows): a run of bare stone cells is not one stretched rock repeated ------------------------------------------------

def test_neighbouring_mounds_are_not_the_same_rock_and_a_second_call_gives_the_same_result():
    # Route 22's and Viridian's comb: the nearest whole rock took every cell of a run (Route 22: 362 stones from 13 rocks, one copied 50 times).
    # Four whole rocks stand near a 6 x 3 block of stone cells (a king's move needs four): no two cells that touch (8 neighbours) take the same source rock, every mound still
    # stands over its cell (MOUND_HIGH reached within MOUND_STRETCH), and a second call gives the same record for record.
    fm = stone_map(['XXXXXX'] * 3, [105] * 18)
    rocks = [rock_slab((0.5, 1), 1.0, 0.3, key=(1, 1)), rock_slab((2.5, 1), 1.1, 0.32, key=(1, 2)), rock_slab((4.5, 1), 0.9, 0.28, key=(1, 3)), rock_slab((3.5, 2), 1.0, 0.3, key=(1, 4))]
    cells = {(x, z) for x in range(6) for z in range(3)}
    run = lambda: area_rules.fill(fm, [[0.0] * 6] * 3, [], [('own', rocks)], ground=lambda x, z: 0.0, mound=cells)
    out = run()
    assert len(out) == 18 and all(f['mound'] is True for f in out), out
    key = {tuple(f['cell']): f['source']['first'] for f in out}
    for (x, z), k in key.items():
        for a in (-1, 0, 1):
            for b in (-1, 0, 1):
                if (a or b) and (x + a, z + b) in key:
                    assert key[(x + a, z + b)] != k, ((x, z), (x + a, z + b))
    assert all(f['stretch'] <= area_rules.MOUND_STRETCH for f in out)
    assert run() == out, 'stable per cell: two imports give the same result'


def test_a_run_of_mounds_is_turned_too_no_two_cells_that_share_an_edge_alike():
    # D-1282 (stone-rows-turn): the owner asked for the rocks of a stone row to differ in source rock, size AND turn. One whole rock, 6 x 3 stone cells: every mound
    # carries a quarter-turn in degrees (`turn`, 0 90 180 270), the cells that share an edge differ in it, all four turns are used, and a second call gives the same.
    fm = stone_map(['XXXXXX'] * 3, [105] * 18)
    rocks = [rock_slab((2.5, 1), 0.9, 0.3, depth=0.5, key=(1, 1))]
    cells = {(x, z) for x in range(6) for z in range(3)}
    run = lambda: area_rules.fill(fm, [[0.0] * 6] * 3, [], [('own', rocks)], ground=lambda x, z: 0.0, mound=cells)
    out = run()
    turn = {tuple(f['cell']): f['source']['turn'] for f in out}
    assert len(turn) == 18 and set(turn.values()) == {0, 90, 180, 270}, turn
    for (x, z), t_ in turn.items():
        for a, b in ((1, 0), (0, 1)):
            assert turn.get((x + a, z + b), -1) != t_, ((x, z), (x + a, z + b))
    assert run() == out, 'stable per cell: two imports give the same result'


def test_a_quarter_turn_swaps_a_rock_s_sides_about_its_middle_and_four_make_it_whole():
    rock = dict(kind='rock', centre=(2.5, 1.0), parts=[rock_slab((2.5, 1), 1.0, 0.3, depth=0.5, key=(1, 1))])
    one = area_rules.turn_thing(rock, 1)
    x0, x1, z0, z1 = one['parts'][0]['bbox']
    assert (round(x1 - x0, 3), round(z1 - z0, 3)) == (0.5, 1.0) and one['centre'] == rock['centre']
    assert (round((x0 + x1) / 2, 3), round((z0 + z1) / 2, 3)) == (2.5, 1.0)
    assert area_rules.turn_thing(rock, 0) is rock
    four = area_rules.turn_thing(area_rules.turn_thing(area_rules.turn_thing(one, 1), 1), 1)
    assert [[[round(c, 6) for c in v] for v in tri] for _, tri in four['parts'][0]['tris']] == [[[round(c, 6) for c in v] for v in tri] for _, tri in rock['parts'][0]['tris']]


def test_with_two_rocks_the_cells_that_share_an_edge_still_differ():
    fm = stone_map(['XXXXXX'] * 3, [105] * 18)
    rocks = [rock_slab((0.5, 1), 1.0, 0.3, key=(1, 1)), rock_slab((4.5, 1), 1.0, 0.3, key=(1, 2))]
    out = area_rules.fill(fm, [[0.0] * 6] * 3, [], [('own', rocks)], ground=lambda x, z: 0.0, mound={(x, z) for x in range(6) for z in range(3)})
    key = {tuple(f['cell']): f['source']['first'] for f in out}
    for (x, z), k in key.items():
        for a, b in ((1, 0), (0, 1)):
            assert key.get((x + a, z + b), -1) != k, ((x, z), (x + a, z + b))


# --- vp-fence-doubled (D-1273, G9): a model fence standing on a cell's border covers the cell -----------------------------------------------

def _route2_fence_row():
    # Route 2 (16..21,26): FireRed's fence row (metatile 230, a map `fence_metatiles` one; (18,26) is the open gate). The model's own posts stand at
    # z 26.36 to 26.6, on the border of rows 26 and 27 (x 15.36 to 15.6, 16.13 to 16.33, 16.86 to 17.1, 19.36 to 19.6, 20.13 to 20.33, 20.86 to 21.1).
    fm = made_map(['.' * 24] * 28, fence_metatiles=[230])
    w = 24
    for x in (16, 17, 19, 20, 21):
        fm['tiles'][26] = fm['tiles'][26][:x] + 'X' + fm['tiles'][26][x + 1:]
        fm['cells'][26 * w + x] = 230
    posts = [(15.36, 15.6), (16.13, 16.33), (16.86, 17.1), (19.36, 19.6), (20.13, 20.33), (20.86, 21.1)]
    tris = [((x0, 26.36), (x1, 26.36), (x1, 26.6)) for x0, x1 in posts]
    return fm, [[0.0] * w for _ in range(28)], tris


def _route2_fence_rails():
    # route2-fence-posts: the rails between those posts (0.75 long, a thin sheet on the border of rows 26 and 27): a piece with its rail is whole.
    return [((x0, 26.5), (x1, 26.5), (x1, 26.52)) for x0, x1 in ((15.6, 16.13), (16.33, 16.86), (19.6, 20.13), (20.33, 20.86))]


def test_a_model_fence_on_the_border_of_a_fence_row_covers_the_cells_it_borders():
    fm, cover, tris = _route2_fence_row()
    got = area_rules.fence_cells_a_model_fence_stands_on(fm, cover, tris + _route2_fence_rails())
    assert got == [(16, 26), (17, 26), (19, 26), (20, 26), (21, 26)], got


def _route4_fence_row():
    # Route 4 (97..107, 5): FireRed's fence row 5 (water, row 6, below it); Let's Go's rails of that fence stand at z 5.72 to 5.78, 0.75 off, over x 97.25..107.75,
    # with posts every cell on the same line.
    fm = made_map(['.' * 110] * 9, fence_metatiles=[230])
    w = 110
    for x in range(97, 108):
        fm['tiles'][5] = fm['tiles'][5][:x] + 'X' + fm['tiles'][5][x + 1:]
        fm['cells'][5 * w + x] = 230
    rails = [((97.25, 5.72), (107.75, 5.72), (107.75, 5.78)), ((97.25, 5.72), (107.75, 5.78), (97.25, 5.78))]
    posts = [((x - 0.09, 5.70), (x + 0.09, 5.70), (x + 0.09, 5.80)) for x in range(98, 108)]
    return fm, [[0.0] * w for _ in range(9)], rails, posts


def test_a_model_fence_that_runs_along_a_fence_row_within_a_cell_is_that_rows_fence():
    """Route 4 (97..107, 5) (decided 12-21): Let's Go's rails 0.75 off FireRed's fence row, beside all of it: one fence there, Let's Go's own, so the fence fill and
    the game's own pickets (walls file) lay none."""
    fm, cover, rails, posts = _route4_fence_row()
    got = area_rules.fence_cells_a_model_fence_stands_on(fm, cover, rails + posts)
    assert got == [(x, 5) for x in range(97, 108)], got


def test_a_model_fence_two_cells_off_or_beside_little_of_the_row_is_not_its_fence():
    fm, cover, rails, posts = _route4_fence_row()
    far = [((97.25, 6.3), (107.75, 6.3), (107.75, 6.36))]
    assert area_rules.fence_cells_a_model_fence_stands_on(fm, cover, far) == [], 'a rail 1.3 cells off the row is another fence'
    past = [((90.0, 5.72), (100.0, 5.72), (100.0, 5.78))]      # 3.5 of its 10 tiles lie beside the row's cells: not most of it
    assert area_rules.fence_cells_a_model_fence_stands_on(fm, cover, past) == []
    short = [((101.0, 5.72), (103.0, 5.72), (103.0, 5.78))]    # all of its length beside three cells of the row
    assert area_rules.fence_cells_a_model_fence_stands_on(fm, cover, short) == [(101, 5), (102, 5), (103, 5)]


def test_posts_alone_are_not_the_cells_fence():
    """route2-fence-posts: Route 2 (16..21,26) in 1.3.0 had only the six posts left (the cull took the rails, whose middle z 26.5 is on row 27): the posts
    counted as the cells' fence and the fill stood none, so six thin sticks stood in the grass. A post, or its side, is not a fence piece."""
    fm, cover, tris = _route2_fence_row()
    assert area_rules.fence_cells_a_model_fence_stands_on(fm, cover, tris) == []
    cells, loose = area_rules.whole_fence_cells(fm, tris)
    assert cells == set() and sorted(loose) == [0, 1, 2, 3, 4, 5], 'every post is a leftover to be taken away'


def test_a_post_beside_a_whole_piece_stays_and_a_sliver_alone_goes():
    fm, cover, tris = _route2_fence_row()
    rails = _route2_fence_rails()[:2]       # rails 15.6..16.86 only: cells 16 and 17 whole; the posts of 19, 20, 21 are alone
    cells, loose = area_rules.whole_fence_cells(fm, tris + rails)
    assert cells == {(16, 26), (17, 26)}, cells
    assert sorted(loose) == [3, 4, 5], loose        # posts 0..2 are joined to the rails (one piece), 3..5 stand alone
    sliver = [((16.0, 26.4), (16.02, 26.4), (16.02, 26.6))]
    assert area_rules.whole_fence_cells(fm, sliver) == (set(), [0])


def test_a_model_fence_exactly_on_a_cell_border_covers_that_cell_too():
    fm, cover, _ = _route2_fence_row()
    on_border = [((16.0, 26.5), (16.44, 26.5), (16.44, 26.9))]      # a rail: its edge lies on the border of rows 26 and 27
    assert area_rules.fence_cells_a_model_fence_stands_on(fm, cover, on_border) == [(16, 26)]


def test_a_model_fence_far_from_a_fence_cell_or_over_a_covered_one_changes_nothing():
    fm, cover, tris = _route2_fence_row()
    assert area_rules.fence_cells_a_model_fence_stands_on(fm, cover, [((16.0, 28.6), (16.3, 28.6), (16.3, 28.9))]) == []
    cover[26][16] = 1.0
    got = area_rules.fence_cells_a_model_fence_stands_on(fm, cover, tris + _route2_fence_rails())
    assert (16, 26) not in got and (17, 26) in got, 'a cell that is already covered is not named'


def test_the_shipped_route_2_fence_row_is_covered_by_the_models_own_fence():
    """With the made files of a shipped install (FIRERED_SHIPPED_LETSGO = its assets/letsgo): Route 2's model fence (road002_2_00_fence_02_group)
    stands at z 26.4 to 26.6 and the fence fill added a second line on (16,26) (17,26) (19,26) (20,26) (21,26) (shipped 1.2.1)."""
    import glob
    folder = os.environ.get('FIRERED_SHIPPED_LETSGO')
    if not folder:
        print('skipped: FIRERED_SHIPPED_LETSGO is not set: needs the made files of an install')
        return
    import register_areas
    fm = register_areas.world()['route2']
    tris = [tuple((v[0], v[2]) for v in t) for f in sorted(glob.glob(os.path.join(folder, 'route2_[0-9]*.glb')))
            for p, t in world_fit.glb_triangles(f) if 'fence' in p.lower()]
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    got = area_rules.fence_cells_a_model_fence_stands_on(fm, [[0.0] * w for _ in range(h)], tris)
    assert {(16, 26), (17, 26), (19, 26), (20, 26), (21, 26)} <= set(got), got


def _fence_row():
    import json
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    return json.load(open(os.path.join(root, 'fence-the-model-draws-is-the-cells-fence.json'), encoding='utf-8'))


MODEL_FENCE_MAPS = ['celadon', 'cerulean', 'fuchsia', 'route10', 'route11', 'route12', 'route13', 'route14', 'route15', 'route16', 'route18', 'route2',
                    'route22', 'route23', 'route24', 'route25', 'route3', 'route4', 'route5', 'route6', 'route7', 'route8', 'route9', 'safari_zone_east',
                    'saffron', 'saffron_connection', 'vermilion', 'viridian']


def test_the_model_fence_row_names_the_maps_the_rule_reaches():
    row = _fence_row()
    assert row['at'] == '1.2.2'
    assert sorted(row['areas']) == MODEL_FENCE_MAPS


def test_the_model_fence_row_is_what_the_shipped_files_say():
    """With the made files of a shipped install (FIRERED_SHIPPED_LETSGO = its assets/letsgo): the maps where the fence fill stood a fence on a
    blocked fence cell that the model's own fence stands on or borders (28 maps in shipped 1.2.1)."""
    import glob
    import json
    folder = os.environ.get('FIRERED_SHIPPED_LETSGO')
    if not folder:
        print('skipped: FIRERED_SHIPPED_LETSGO is not set: needs the made files of an install')
        return
    import register_areas
    found = set()
    for mid, fm in register_areas.world().items():
        hp = os.path.join(folder, mid + '_height.json')
        scenes = sorted(glob.glob(os.path.join(folder, mid + '_[0-9]*.glb')))
        if not os.path.exists(hp) or not scenes:
            continue
        w, h = len(fm['tiles'][0]), len(fm['tiles'])
        cover = [[1.0] * w for _ in range(h)]
        for f in json.load(open(hp, encoding='utf-8')).get('fill', []):
            if f['kind'] == 'fence':
                cover[f['cell'][1]][f['cell'][0]] = 0.0       # a fence the fill stood: the cell was under half covered
        tris = [tuple((v[0], v[2]) for v in t) for fp in scenes for p, t in world_fit.glb_triangles(fp) if 'fence' in p.lower()]
        if area_rules.fence_cells_a_model_fence_stands_on(fm, cover, tris):
            found.add(mid)
    assert sorted(found) == MODEL_FENCE_MAPS


# --- vp-cobble-rest (D-1273, G3): a stone cell a Let's Go wall lies on gets no cube ----------------------------------------------------------

def _stone_map(w=6):
    fm = made_map(['X' * w] * 2, stone_metatiles=[7])
    fm['cells'] = [7] * (w * 2)
    return fm, [[0.0] * w for _ in range(2)]


def test_a_stone_cell_a_model_wall_lies_on_is_covered_by_it_and_gets_no_cube():
    # Viridian Forest (5..9,0..1) and 43 more cells: FireRed's wall cell, Let's Go's own cliff piece over part of it (cover under 0.5), the cube stood anyway.
    fm, cover = _stone_map()
    wall = ((0.9, 0.0), (1.4, 0.0), (0.9, 0.4))             # a piece over part of cell (1,0)
    got = area_rules.stone_cells_a_model_wall_touches(fm, cover, [wall])
    assert got == [(1, 0)], got


def test_a_stone_cell_nothing_of_the_model_lies_on_keeps_its_cube():
    fm, cover = _stone_map()
    got = area_rules.stone_cells_a_model_wall_touches(fm, cover, [((0.9, 0.0), (1.4, 0.0), (0.9, 0.4))])
    assert (0, 0) not in got and (2, 0) not in got and (5, 1) not in got, 'cells the piece is not on stay for the filler'
    assert area_rules.stone_cells_a_model_wall_touches(fm, cover, []) == []


def test_only_a_stone_cell_under_half_covered_is_named_and_a_piece_on_the_border_is_not_on_the_cell():
    fm, cover = _stone_map()
    cover[0][1] = 0.5
    assert area_rules.stone_cells_a_model_wall_touches(fm, cover, [((0.9, 0.0), (1.4, 0.0), (0.9, 0.4))]) == []
    cover[0][1] = 0.0
    edge = ((1.5, 0.0), (1.9, 0.0), (1.5, 0.4))             # starts exactly on the border of cells 1 and 2: it is on cell 2 only
    assert area_rules.stone_cells_a_model_wall_touches(fm, cover, [edge]) == [(2, 0)]
    fm['cells'][0 * 6 + 3] = 8                              # a blocked cell of no stone metatile is no stone cell
    assert (3, 0) not in area_rules.stone_cells_a_model_wall_touches(fm, cover, [((3.2, 0.0), (3.8, 0.0), (3.2, 0.4))])


def test_the_shipped_forest_cells_a_rock_or_building_piece_lies_on_lose_their_cube():
    """With the made files of a shipped install (FIRERED_SHIPPED_LETSGO): Viridian Forest has 59 stone cells under half covered; 43 have a rock- or
    building-kind piece of the model on them, 16 do not ((2,5) (9,6) (9,7) (10,6..9) and the gate row (26..32,67..68))."""
    import glob
    import json
    folder = os.environ.get('FIRERED_SHIPPED_LETSGO')
    if not folder:
        print('skipped: FIRERED_SHIPPED_LETSGO is not set: needs the made files of an install')
        return
    import register_areas
    import scenery_kinds
    fm = register_areas.world()['viridian_forest']
    cover = json.load(open(os.path.join(folder, 'viridian_forest_height.json'), encoding='utf-8'))['cover']
    tris = [tuple((v[0], v[2]) for v in t) for f in sorted(glob.glob(os.path.join(folder, 'viridian_forest_[0-9]*.glb')))
            for p, m, t in world_fit.glb_triangles(f, materials=True) if scenery_kinds.kind(m) in ('rock', 'building') and not world_fit.walk_through(p)]
    w = len(fm['tiles'][0])
    stone = [(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row)
             if c == 'X' and cover[z][x] < 0.5 and (fm['cells'][z * w + x] & 0x3ff) in set(fm['stone_metatiles'])]
    got = set(area_rules.stone_cells_a_model_wall_touches(fm, cover, tris))
    assert len(stone) == 59 and len(got) == 43, (len(stone), len(got))
    assert not got & {(2, 5), (9, 6), (9, 7), (10, 6), (10, 7), (10, 8), (10, 9), (26, 67), (27, 68), (32, 68)}


def test_the_stone_cells_row_names_the_maps_the_rule_reaches_in_the_shipped_files():
    import json
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    row = json.load(open(os.path.join(root, 'stone-cells-a-model-wall-lies-on-get-no-cube.json'), encoding='utf-8'))
    assert row['at'] == '1.2.2'
    assert sorted(row['areas']) == ['celadon', 'viridian_forest'], 'read from shipped 1.2.1: celadon 21 cells, viridian_forest 43; no other map has one'


def test_a_fence_cell_is_not_filled_by_a_lone_post():
    # vp-small-pieces G9: a fence FILL took ONE part, and on Route 2, Pewter and Route 3 the nearest fence part is a post (16 triangles, a quarter
    # of a cell across, no rail): 40 cells of hair-thin sticks. A fence cell takes a part a cell wide (a rail, up to a cell and a half so it is
    # never scaled), else a wider rail, else ONLY where no model of any tier has a rail, a post (a fence cell is never left open).
    post = part('fence', (0.0, 0.0), size=0.12)
    post2 = part('fence', (1.0, 0.0), size=0.12)
    rail = part('fence', (3.0, 0.0), size=0.6)         # 1.2 across
    long_rail = part('fence', (6.0, 0.0), size=2.75)   # 5.5 across
    thing = lambda p_: dict(kind='fence', parts=[p_], centre=p_['centre'])
    key = lambda pool: [t['parts'][0]['key'] for _, t in pool]
    both = [('m', [thing(post), thing(post2), thing(long_rail), thing(rail)])]
    assert key(area_rules._pool('fence', both, [], 0.0)) == [rail['key']], 'a rail a cell wide, not a post and not a rail to scale down'
    wide_only = [('m', [thing(post), thing(post2), thing(long_rail)])]
    assert key(area_rules._pool('fence', wide_only, [], 0.0)) == [long_rail['key']], 'else the wider rail'
    only_posts = [('m', [thing(post), thing(post2)])]
    assert area_rules._pool('fence', only_posts, [], 0.0) == [] and len(area_rules._pool('fence', only_posts, [], 0.0, True)) == 2
    assert area_rules.is_fence_sized(thing(rail)) and not area_rules.is_fence_sized(thing(post))
    # the fill: the cell takes the rail of the area's other model when its own has only posts; with no rail anywhere, the post; never open
    fm = made_map(['.X.'], fence_metatiles=[7], cells=[0, 7, 0])
    out = area_rules.fill(fm, [[0.0, 0.0, 0.0]], [('own', [thing(post), thing(post2)])], [], more=lambda: ([('other', [thing(rail)])], []))
    assert [o['source']['parts'] for o in out if o['kind'] == 'fence'] == [[list(rail['key'])]], out
    out = area_rules.fill(fm, [[0.0, 0.0, 0.0]], [('own', [thing(post), thing(post2)])], [])
    assert [o['source'] is not None for o in out if o['kind'] == 'fence'] == [True], 'no rail anywhere: the post, the cell is not left open'


def test_the_fence_fill_row_names_the_maps_whose_fills_were_posts_or_cards():
    # read from the shipped 1.2.1 fills (fixer3-runs/fence-post-fills.out): 43 maps carry a post or a flat card as a fence fill; Route 2 has 40 of 40
    import json
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    row = json.load(open(os.path.join(root, 'a-fence-cell-is-not-filled-by-a-lone-post.json'), encoding='utf-8'))
    assert row['at'] == '1.2.2'
    assert len(row['areas']) == 43 and {'route2', 'pewter', 'route3'} <= set(row['areas']), row['areas']
    assert not {'bond_bridge', 'green_path', 'two_island'} & set(row['areas']), 'maps whose fence fills are all rails do not change'


def test_a_fence_rail_in_a_cell_never_stands_on_a_cell_one_walks_on():
    # vp-small-pieces G9: a rail a cell and a fifth wide, centred on its cell, reaches a tenth of a cell into each neighbour; where that neighbour is
    # walkable (a door, the way beside the run) the rail would stand on it. The fill takes the rail that fits the run's free length (one that lies
    # along the run), and only if none fits, the post; the cell is never left open.
    def bar(centre, along_x, long=0.6, thin=0.04):
        x, z = centre
        dx, dz = (long, thin) if along_x else (thin, long)
        tri = ((x - dx, 0.0, z - dz), (x + dx, 1.0, z), (x, 1.0, z + dz))
        return dict(kind='fence', key=(0, int(x * 100 + z + (1 if along_x else 2))), centre=centre, bbox=(x - dx, x + dx, z - dz, z + dz), tris=[('x', tri)], low=0.0, path='')
    thing = lambda p_: dict(kind='fence', parts=[p_], centre=p_['centre'])
    across = bar((3.0, 0.0), True)      # lies across the cell's row: a walkable cell on its left and right
    along = bar((6.0, 0.0), False)      # lies along the column: reaches only the cells above and below, which are blocked
    fm = made_map(['XXX', '.X.', 'XXX'], fence_metatiles=[7], cells=[0] * 4 + [7] + [0] * 4)
    cover = [[1.0, 1.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0]]
    out = area_rules.fill(fm, cover, [('own', [thing(across), thing(along)])], [])
    assert [o['source']['parts'] for o in out if o['cell'] == [1, 1]] == [[list(along['key'])]], out
    only_across = area_rules.fill(fm, cover, [('own', [thing(across)])], [])
    assert [o['source'] is not None for o in only_across if o['cell'] == [1, 1]] == [True], 'no rail fits: the cell still gets a piece, never open'


def test_the_made_rock_cells_of_a_sevii_map_are_listed_for_the_camera_boom_and_only_those():
    # BUG-2561de2a: heights `made_rock` = the cells sevii_ground draws as a cliff wall (the boom stops at them as at any solid thing; a map with none writes no key).
    import import_letsgo_field
    fm = made_map(['XXXXX', '.....'])
    fm['cells'] = [244, 9, 9, 9, 9, 1, 1, 1, 1, 1]
    fm['fence_metatiles'] = [244]
    assert import_letsgo_field.made_rock_cells(fm, built={(4, 0)}) == [[1, 0], [2, 0], [3, 0]]
    assert import_letsgo_field.made_rock_cells(made_map(['...']), built=()) == []


# --- safari-cells part 1: a kindless cell inside a building's bounding box that nothing of the building stands on ---------------------------

def test_a_kindless_cell_in_a_buildings_box_with_nothing_over_it_takes_a_mound():
    # Cinnabar (12,11) and (16,11), and 37 more on 16 maps: FireRed blocks them, no kind, beside a walked cell; the building's bounding box holds
    # them (building_cells) but no triangle of it stands over them (cover 0.0): the box is only its bounding rectangle, so they take the mound.
    dry = [[0.0, 0.0], [0.0, 0.0]]
    got = area_rules.bare_kindless({(0, 1), (1, 1)}, dry, line_cells=set(), building_cells={(0, 1), (1, 1)})
    assert got == {(0, 1), (1, 1)}, got


def test_a_kindless_cell_a_building_stands_over_a_little_stays_with_the_building():
    dry = [[0.0, 0.0], [0.0, 0.25]]
    got = area_rules.bare_kindless({(0, 1), (1, 1)}, dry, line_cells=set(), building_cells={(0, 1), (1, 1)})
    assert got == {(0, 1)}, got       # (1,1): a wall reaches 0.25 into it, so the building keeps it


def test_a_kindless_cell_a_line_piece_holds_or_half_covered_keeps_what_it_has():
    dry = [[0.5, 0.0], [0.0, 0.0]]
    got = area_rules.bare_kindless({(0, 0), (0, 1), (1, 1)}, dry, line_cells={(0, 1)}, building_cells=set())
    assert got == {(1, 1)}, got       # (0,0) half covered, (0,1) held by a line piece


def test_saffron_road_squares_a_shadow_decal_is_no_part_of_a_thing_a_fill_plants():
    # saffron-road-squares (BUG-37debd39): Saffron's connection held 64 copies of a 112-triangle shadow decal (0.08 x 0.05 triangles, blended: black squares on the road)
    # in its fills: `things` joins a tree's shadow to its tree, and a shadow with no trunk near is a "tree" of its own, which the fill planted. A thing a fill plants
    # carries none of the decal parts (the game draws no shadow of its own for the planted thing), and a thing of nothing else is no thing.
    trunk = part('tree', (0, 0), ('area02_tree1_tree_miki',))
    crown = part('tree', (0.2, 0.1), ('area02_tree1_leaf',))
    shade = part('walk', (0.1, 0.1), ('shadow01_01_2|shadow01_01',))
    lone = part('walk', (9, 9), ('shadow01_01_2|shadow01_01',))
    made = [t for t in area_rules.things([trunk, crown, shade, lone]) if t['kind'] == 'tree']
    assert any(p is lone for t in made for p in t['parts']), 'the decal alone is a thing (a tree) today'
    pool = area_rules.sources([('m', made)], 'tree')
    names = [n for _, t in pool for p in t['parts'] for n, _ in p['tris']]
    assert names and not any('shadow' in n for n in names), names
    assert len(pool) == 1 and {p['key'] for p in pool[0][1]['parts']} == {trunk['key'], crown['key']}


def test_a_tree_thing_of_a_trunk_alone_is_no_tree_a_fill_plants():
    # vforest-crownless-trunks: Let's Go's forest holds trunks whose crown is another piece of the model (108 stand 2.3 to 5.5 tiles over their own crown). The cut leaves a trunk of
    # them cut at 5.5 over its foot, and a fill that took it as the nearest "tree" planted bare poles on the forest's blocked cells (66 of them on Viridian Forest). A thing a fill
    # plants as a tree has a crown: a thing of trunk parts alone is no source.
    trunk = part('tree', (0, 0), ('area02_tree1_tree_miki',))
    crown = part('tree', (0.2, 0.1), ('area02_tree1_leaf',))
    pole = part('tree', (9, 9), ('area02_tree2_tree_miki',))
    made = [t for t in area_rules.things([trunk, crown, pole]) if t['kind'] == 'tree']
    assert any(p is pole for t in made for p in t['parts']), 'the trunk alone is a thing (a tree) today'
    pool = area_rules.sources([('m', made)], 'tree')
    assert len(pool) == 1 and {p['key'] for p in pool[0][1]['parts']} == {trunk['key'], crown['key']}


def test_seafoam_plates_a_ceiling_piece_is_no_rock_fill():
    # seafoam-b3f-plates: Seafoam's fills were all `tenjo_01` parts (the cave's roof): slabs and cubes standing on the floor. A part wholly in a
    # ceiling picture is no boulder; a rock of the same size in a rock picture still is.
    def part(material, n):
        tris = [(material, ((0.0, 0.0, 0.0), (0.6, 0.0, 0.0), (0.0, 0.6, 0.6))), (material, ((0.6, 0.0, 0.0), (0.6, 0.6, 0.6), (0.0, 0.6, 0.6))),
                (material, ((0.0, 0.0, 0.6), (0.6, 0.0, 0.6), (0.3, 0.6, 0.3)))]
        xs = [v[0] for _, tr in tris for v in tr]
        zs = [v[2] for _, tr in tris for v in tr]
        bbox = (min(xs), max(xs), min(zs), max(zs))
        return dict(group=0, first=n * 8, path='x', tris=tris, bbox=bbox, centre=((bbox[0] + bbox[1]) / 2, (bbox[2] + bbox[3]) / 2),
                    low=0.0, key=(0, n * 8), kind='rock')
    ceiling, rock = part('tenjo_01_r020d01_01|tenjo_01_r020d01', 0), part('rock03_r020d01', 1)
    assert area_rules.is_ceiling(ceiling) and not area_rules.is_ceiling(rock)
    assert area_rules.boulders([ceiling, rock], cave=True) == [rock]
    assert area_rules.boulders([ceiling], cave=True) == []


def _route5_fence_column():
    # Route 5 (19, 0..8): FireRed's fence column (metatile 230) with a gap at (19,3). The model's fence there ends in a rail 0.59 long ACROSS the column
    # (x 18.35 to 18.94 at z 3.4, its post at x 18.76 to 18.94): the cut took the rest of that fence off the walked cells to the west, and this end stood
    # loose over the blocked cell, so the cell counted as covered and the fill laid no fence there.
    fm = made_map(['.' * 24] * 10, fence_metatiles=[230])
    w = 24
    for z in range(0, 9):
        fm['tiles'][z] = fm['tiles'][z][:19] + 'X' + fm['tiles'][z][20:]
        fm['cells'][z * w + 19] = 230
    return fm, [[0.0] * w for _ in range(10)]


def test_a_rail_across_the_fence_column_is_no_fence_cell_s_fence_and_is_left_over():
    fm, cover = _route5_fence_column()
    stub = [((18.35, 3.37), (18.85, 3.37), (18.85, 3.43)), ((18.85, 3.35), (18.94, 3.35), (18.94, 3.45))]
    cells, loose = area_rules.whole_fence_cells(fm, stub)
    assert cells == set(), cells
    assert sorted(loose) == [0, 1], 'the stub is taken away and the fill lays the cell its fence'
    assert area_rules.fence_cells_a_model_fence_stands_on(fm, cover, stub) == []


def test_a_rail_along_the_fence_column_still_covers_its_cells():
    fm, cover = _route5_fence_column()
    along = [((18.97, 4.4), (19.03, 4.4), (19.03, 5.5))]
    cells, loose = area_rules.whole_fence_cells(fm, along)
    assert (19, 4) in cells and (19, 5) in cells and loose == []
    # a rail that turns the fence's corner: its row has a fence cell beside the one it stands on
    fm['tiles'][3] = fm['tiles'][3][:20] + 'X' + fm['tiles'][3][21:]
    fm['cells'][3 * 24 + 20] = 230
    across = [((19.0, 3.4), (20.0, 3.4), (20.0, 3.45))]
    cells, loose = area_rules.whole_fence_cells(fm, across)
    assert (20, 3) in cells and loose == []


def test_rock_is_what_firered_draws_as_rock_a_stone_and_a_port_are_no_cliff():
    # BUG-2cf6cddb (C3): a group of one or two blocked cells is a stone; the small block an arrow warp opens into is a building's; any other group is a cliff.
    import import_letsgo_field as f
    import stand_in
    rows = ['....X....', '.........', '..XXXXX..', '..XXXXX..', '..XXXXX..', '.........', '.XXXX....', '.XXXX....', '.XXXX....', '.........']
    n = len(rows[0]) * len(rows)
    beh = [0] * n
    beh[1 * 9 + 5] = 0x65      # a south arrow warp on (5, 1): it opens into (5, 2), the top of the 5 x 3 block
    fm = made_map(rows, behaviors=beh, warps=[dict(at=[5, 1], map='x')])
    walls = {(x, z) for z in range(len(rows)) for x in range(9) if f.sevii_wall_cell(fm, x, z)}
    assert walls == {(x, z) for z in (6, 7, 8) for x in (1, 2, 3, 4)}, 'the 4 x 3 block is the only cliff'
    assert (4, 0) not in walls, 'the lone stone is no cliff'
    assert not walls & {(x, z) for z in (2, 3, 4) for x in range(2, 7)}, 'the port block is no wall'
    assert f.made_rock_cells(fm) == [[x, z] for z in (6, 7, 8) for x in (1, 2, 3, 4)]
    big = made_map(['X' * 20] * 3 + ['.' * 20], behaviors=[0] * 80)
    big['behaviors'][0] = 0
    assert f.sevii_wall_cell(big, 3, 1), 'a cliff far over the port size is a wall though a warp opens into it'


def test_a_lone_stone_the_cliff_rule_spares_is_drawn_by_the_stone_fill_as_a_low_mound():
    # BUG-2cf6cddb (Q1): a lone stone FireRed draws is no cliff (sevii_spared), so no cliff cover stands on it and the stone fill takes it: a mound MOUND_HIGH (half a head) high,
    # never a 2.55 pillar. The cliff's own cells are not among the mound cells.
    import import_letsgo_field as f
    rows = ['....X....', '.........', '..XXXXX..', '..XXXXX..', '..XXXXX..']
    fm = made_map(rows, stone_metatiles=[5])
    fm['cells'] = [5 if (x, z) == (4, 0) else 0 for z in range(len(rows)) for x in range(9)]
    spared, walls = f.sevii_spared(fm), set(f.made_rock_cells(fm) and [tuple(c) for c in f.made_rock_cells(fm)])
    assert (4, 0) in spared and (4, 0) not in walls
    assert (4, 0) in area_rules.mound_cells(fm)
    assert area_rules.MOUND_HIGH < 1.0, 'a low stone: under head height'


def mountain_made(tmp_path, monkeypatch, md_list, gates=(), trees=(), gate_tris=(), ground=lambda x, z: 0.0):
    """mountain_step run to its end on a mountain of 4 by 3 cells; (its answer, the cells that take the made mass)."""
    import import_letsgo_field as field
    import stand_in
    uv = ((0.0, 0.0),) * 3
    faces = [('ground01', ((0.0, 0.0, 0.0), (0.0, 0.0, 1.0), (1.0, 0.0, 0.0)), uv), ('cliff01_com', ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (1.0, 2.0, 0.0)), uv)]
    made = set()

    def wall_faces(mid, fm, at, looks, rock, own, log, maps, floors=True):
        made.update((x, z) for z in range(5) for x in range(6) if rock(x, z))
        return [], []
    monkeypatch.setattr(field.gf2glb, 'convert', lambda tmp, texdir, dst, **kw: open(dst, 'wb').write(b'model'))
    monkeypatch.setattr(stand_in, 'glb_faces', lambda path, detail=False: faces)
    monkeypatch.setattr(stand_in, 'donor_looks', lambda f, cliffs=False: dict(wall_height=2.0))
    monkeypatch.setattr(stand_in, 'terrace_looks', lambda f, looks: {})
    monkeypatch.setattr(field, 'sevii_wall_faces', wall_faces)
    monkeypatch.setattr(field, 'sevii_wall_pictures', lambda *a: None)
    monkeypatch.setattr(stand_in, 'write_faces', lambda dst, *a, **kw: open(dst, 'wb').write(b'mountain'))
    fm = made_map(['......', '.XXXX.', '.XXXX.', '.XXXX.', '......'])
    fm['tilesets'] = ['primary/general', 'secondary/x']
    fm['cells'] = [113 if ch == 'X' else 0 for row in fm['tiles'] for ch in row]
    heights = dict(fill=[], cover=[[0.0] * 6 for _ in range(5)])
    if gate_tris:      # import_map's order: the placed gate takes its cells first
        import gate_opening
        gate_opening.cover_gate_cells(heights, gate_opening.covered_cells(gate_tris, fm['tiles']))
    got = field.mountain_step(str(tmp_path), 'made_up', fm, heights, ground, [], md_list, str(tmp_path), {}, lambda s: None, gates=gates, trees=trees)
    return got, made


MD = [dict(area='a', row=dict(model='m'), rec=dict(tmp='', texdir=''))]


def test_the_gates_cells_then_the_ground_plan_then_the_mountain_run_to_their_end(tmp_path, monkeypatch):
    """#1699 with #1703: the gate's cells are told first, the map's ground is planned once (`finish_ground`), then the made mass stands on that ground."""
    import gate_opening
    import import_letsgo_field as field
    import terrain
    from test_ground_one_height import ROOT, firered, flat, model
    fm = firered(['......', '.XXXX.', '.XXXX.', '.XXXX.', '......'])
    fm['tilesets'] = ['primary/general', 'secondary/x']
    post = lambda x: [((x, 0.0, 1.6), (x + 0.2, 0.0, 1.6), (x, 2.0, 1.6)), ((x, 0.0, 2.4), (x + 0.2, 0.0, 2.4), (x, 2.0, 2.4))]
    tris = post(1.6) + post(3.2)
    cells = gate_opening.covered_cells(tris, fm['tiles'])
    grid = [[0.0] * 24 for _ in range(20)]
    md = dict(rec=dict(m=model([flat(-0.5, 5.5, 0.5, 5)])), root=ROOT, cave=False, res=4, offset=0.0, holes=[[False] * 24 for _ in range(20)])
    field.finish_ground(fm, [md], 6, 5, 4, grid, 0.0, set(), None, [], [], False, False, lambda s: None)
    got, made = mountain_made(tmp_path, monkeypatch, MD, gate_tris=tris, ground=lambda x, z: terrain.sample(4, grid, x, z))
    assert cells and got and not set(cells) & made and (1, 1) in made, (sorted(cells), sorted(made))
    src = open(field.__file__, encoding='utf-8').read()
    order = [src.index(k) for k in ('gate_cells |= gate_opening.covered_cells(', '= finish_ground(dict(fm, id=mid)', 'gate_opening.cover_gate_cells(heights', 'cliff_face = mountain_step(')]
    assert order == sorted(order)


def test_a_map_with_no_model_of_its_own_takes_no_made_mountain(tmp_path, monkeypatch):
    """The 30 Sevii maps under the open sky (rows=[] and a donor): the call read md_list[0] and stopped every one."""
    assert mountain_made(tmp_path, monkeypatch, []) == (None, set())


def test_the_made_mountain_stays_off_a_gate_and_off_the_models_trees(tmp_path, monkeypatch):
    gate = (0.6, 2.4, 0.6, 1.4, 2.4)      # over cells (1,1) and (2,1)
    tree = [((3.4, 1.5, 2.4), (4.6, 1.5, 2.4), (4.6, 1.5, 3.6)), ((3.4, 1.5, 2.4), (4.6, 1.5, 3.6), (3.4, 1.5, 3.6))]      # over cell (4,3)
    got, made = mountain_made(tmp_path, monkeypatch, MD, gates=[gate], trees=tree)
    assert got and made == {(x, z) for x in range(1, 5) for z in range(1, 4)} - {(1, 1), (2, 1), (4, 3)}, sorted(made)


def test_a_prop_with_its_middle_on_a_walked_cell_is_seated_on_the_nearest_blocked_cell():
    """RE-SEAT: a lamp of the map's own model standing on a cell FireRed walks was taken away; it is moved to the nearest free blocked cell."""
    fm = made_map(['......', 'XXXXXX', '......', '......', '......'])
    ground = lambda x, z: 0.0
    lamp = part('prop', (3.0, 2.2), ('lamp01_x',), size=0.2)
    res = area_rules.reseat([lamp], fm, ground)
    assert not res['left_out'], res
    moved = area_rules.moved_part(lamp, res['moved'][lamp['key']])
    assert area_rules.cell_of(*moved['centre']) == (3, 1), moved['centre']
    assert not any(area_rules.walkable(fm, sx // world_fit.SUB, sz // world_fit.SUB) for sx, sz in area_rules.standing_samples_of(dict(kind='prop', parts=[moved], centre=moved['centre'], bbox=moved['bbox']), ground))
    gone, kept, n = area_rules.cull([moved], fm, ground)
    assert lamp['key'] not in gone and len(kept) == 1


def test_a_bench_on_a_walked_cell_goes_and_one_on_a_blocked_cell_stays():
    fm = made_map(['......', 'XXXXXX', '......', '......', '......'])
    ground = lambda x, z: 0.0
    on_walk = part('prop', (3.0, 2.2), ('roadbench02_area07',), size=0.2)
    res = area_rules.reseat([on_walk], fm, ground)
    assert not res['moved'] and [r['thing'] for r in res['left_out']] == ['roadbench'], res
    gone, kept, n = area_rules.cull([on_walk], fm, ground)
    assert on_walk['key'] in gone
    on_block = part('prop', (3.0, 1.0), ('roadbench02_area07_2',), size=0.2)
    res = area_rules.reseat([on_block], fm, ground)
    assert not res['moved'] and not res['left_out'], res
    gone, kept, n = area_rules.cull([on_block], fm, ground)
    assert on_block['key'] not in gone


def test_a_prop_with_no_place_is_named_not_lost():
    fm = made_map(['......'] * 5)
    lamp = part('prop', (3.0, 2.2), ('lamp01_x',), size=0.2)
    res = area_rules.reseat([lamp], fm, lambda x, z: 0.0)
    assert not res['moved'] and [r['thing'] for r in res['left_out']] == ['lamp01_x'] and res['left_out'][0]['why'], res
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "area_rules.reseat(" in src and "props_left_out=report.get('props_left_out', [])" in src


def test_a_cave_gate_in_a_mountain_keeps_no_made_mass_between_its_posts(tmp_path, monkeypatch):
    """Review of #1703, M2: the gate covers its cells and the mountain comes after it, in import_map's order, to the walls file."""
    import json
    import import_letsgo_field as field
    post = lambda x: [((x, 0.0, 1.6), (x + 0.2, 0.0, 1.6), (x, 2.0, 1.6)), ((x, 0.0, 2.4), (x + 0.2, 0.0, 2.4), (x, 2.0, 2.4))]
    got, made = mountain_made(tmp_path, monkeypatch, MD, gate_tris=post(1.6) + post(3.2))      # posts beside the way in: cells (2,2) and (3,2) between them
    assert got and not {(2, 2), (3, 2)} & made and (1, 1) in made, sorted(made)
    hj = dict(gate_cells=[[2, 2], [3, 2]], mountain=[[1, 1]])
    assert field.walls_without_no_cube(str(tmp_path), 'made_up', [[2, 2], [1, 1], [4, 3]], hj) == [[4, 3]]
    src = open(field.__file__, encoding='utf-8').read()
    assert src.index('gate_opening.cover_gate_cells(heights') < src.index('cliff_face = mountain_step(') and 'card_bare=' not in src


def test_every_tree_cell_of_fire_reds_takes_a_tree_and_not_the_nearer_hedge():
    """Batch 6 beside FireRed, L7: Route 16's row of trees north of its fence stood as clipped hedge lines."""
    def tree(key, high, at):
        x, z = at
        tris = [('tree06_01', ((x - 0.8, 0.0, z - 0.8), (x + 0.8, 0.0, z - 0.8), (x, high, z + 0.8))),
                ('tree06_01', ((x - 0.8, 0.0, z - 0.8), (x, high, z + 0.8), (x - 0.8, high, z)))]
        p = dict(kind='tree', key=(0, key), path='', tris=tris, bbox=(x - 0.8, x + 0.8, z - 0.8, z + 0.8), centre=(x, z), low=0.0)
        return dict(kind='tree', parts=[p], centre=(x, z), bbox=p['bbox'])
    fm = made_map(['XX'], tree_metatiles=[20])
    fm['cells'] = [20, 20]
    hedge, big = tree(1, 0.4, (0.5, 0.0)), tree(2, 2.8, (9.0, 9.0))
    out = area_rules.fill(fm, [[0.0, 0.0]], [('road016_2_00', [hedge, big])], [], ground=lambda x, z: 0.0)
    assert [f['source']['first'] for f in out] == [2, 2], out


def test_a_fill_tree_of_several_parts_keeps_to_a_cell_and_a_half():
    """The fill trees reached 0.41 to 0.78 into the next row, FILL_WIDEST allowing 0.25 (Route 15, maps-read): it was each part that was measured, never the tree."""
    fm = made_map(['X..'], tree_metatiles=[5])
    fm['cells'] = [5, 0, 0]
    # two crowns 1.1 wide each, 1.8 together, round a trunk a fifth of a tile off their middle: it moves to its middle, then shrinks whole
    tree = dict(kind='tree', parts=[part('tree', (4.65, 5), size=0.55), part('tree', (5.35, 5), size=0.55)], centre=(4.8, 5))
    got = area_rules.fill(fm, [[0.0, 1.0, 1.0]], [('own', [tree])], [], lambda x, z: 0.0)[0]
    k, (ax, az) = got['scale'], got['source']['at']
    reach = max((ax - 4.1) * k, (5.9 - ax) * k, (az - 4.45) * k, (5.55 - az) * k)
    assert k == 0.83 and reach <= 0.76 and 'stretch' not in got, (k, ax, az, reach)


def test_a_grove_is_planted_by_its_single_trees_and_a_tree_too_wide_gives_way_to_a_smaller_one():
    fm = made_map(['X..'], tree_metatiles=[5])
    fm['cells'] = [5, 0, 0]
    ground = lambda x, z: 0.0
    one = lambda x: [part('tree', (x, 5), ('a_tree_miki',), size=0.1), part('tree', (x + 0.02, 5), size=0.75)]
    grove = dict(kind='tree', parts=one(3.0) + one(4.6) + one(6.2), centre=(4.6, 5))
    got = area_rules.fill(fm, [[0.0, 1.0, 1.0]], [('own', [grove])], [], ground)[0]
    assert got['scale'] == 1.0 and len(got['source']['parts']) == 2 and 'stretch' not in got, got
    wide = dict(kind='tree', parts=[part('tree', (5, 5), size=1.3)], centre=(5, 5))
    small = dict(kind='tree', parts=[part('tree', (9, 9), size=0.5)], centre=(9, 9))
    got = area_rules.fill(fm, [[0.0, 1.0, 1.0]], [('own', [wide, small])], [], ground)[0]
    assert got['scale'] == 1.0 and got['source']['at'] == [9, 9], got


def test_a_fill_tree_that_fits_stands_on_its_trunk_as_before_and_a_shadow_is_not_measured():
    fm = made_map(['X..'], tree_metatiles=[5])
    fm['cells'] = [5, 0, 0]
    shadow = dict(part('walk', (5, 5), ('shadow01_x',), size=1.3), key=(9, 9))
    tree = dict(kind='tree', parts=[part('tree', (5.1, 5), size=0.6), shadow], centre=(5, 5))
    got = area_rules.fill(fm, [[0.0, 1.0, 1.0]], [('own', [tree])], [], lambda x, z: 0.0)[0]
    assert got['scale'] == 1.0 and got['source']['at'] == [5, 5], got
