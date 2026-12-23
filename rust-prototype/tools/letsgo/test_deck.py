"""Decks over water (rule D of the design for piers, quays, jetties and plank bridges; step D1): FireRed's own tiles say which cells are deck, not the
water round them, and touching deck cells are one deck. Made-up map: a jetty 3 wide with a blocked rim, a quay 9 wide, a plank bridge between banks
and a sand bar."""
import os

import json

import deck
import world_fit

PLANK, RIM, SIDE, SAND, LAWN, UNKNOWN = 0x1C5, 0x303, 0x1CD, 0x115, 0x008, 0x3FE


def fm():
    w, h = 24, 14
    cells, tiles, behaviours = [LAWN] * (w * h), [['W'] * w for _ in range(h)], [0] * (w * h)

    def put(x, z, metatile, ch='.', behaviour=0):
        cells[z * w + x], tiles[z][x], behaviours[z * w + x] = metatile, ch, behaviour
    for z in range(1, 7):      # the jetty
        put(1, z, RIM, 'X'), put(2, z, PLANK), put(3, z, RIM, 'X')
    for x in range(6, 15):      # the quay, 9 wide: too wide for any guess by the water round it
        for z in (1, 2):
            put(x, z, PLANK)
    for x in range(18, 22):      # the bridge and its side row on the water
        put(x, 4, PLANK)
        put(x, 5, SIDE, 'W')
    for x in range(2, 9):      # the sand bar
        put(x, 10, SAND, '.', 0x21)
    put(12, 10, UNKNOWN)      # a crossing whose tile neither table names: water on both sides
    put(16, 10, LAWN)      # a neck of lawn between two waters: named land, no deck
    return dict(id='a', tiles=[''.join(r) for r in tiles], behaviors=behaviours, cells=cells, tilesets=['primary/general', 'secondary/vermilion_city'])


def test_firered_says_what_is_deck_and_each_run_is_one_deck():
    got = deck.cells(fm())
    assert len(got) == 6 * 3 + 9 * 2 + 4 and (1, 3) in got and (14, 1) in got and (18, 5) not in got and (2, 10) not in got and (12, 10) not in got
    assert sorted(len(r) for r in deck.runs(got)) == [4, 18, 18]


def test_sea_and_bed_lie_under_every_deck_cell_and_under_no_sand_bar():
    under, unnamed = deck.sea_cells(fm())
    assert set(deck.cells(fm())) <= set(under) and not any(z == 10 and x < 9 for x, z in under), 'the sand bar is shore'
    assert (12, 10) in under and unnamed == [(12, 10)], 'a crossing the table does not name keeps its sea, and is said'
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'wet_rules.py'), encoding='utf-8') as f:
        assert 'deck.sea_cells(fm)' in f.read()


def quad(x0, x1, z0, z1, y=0.5):
    q = [(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)]
    return [(q[0], q[2], q[1]), (q[0], q[3], q[2])]


def test_one_source_per_deck_lets_gos_own_only_when_it_fits():
    """Rule c: Let's Go's deck pieces are a deck's source only when they cover every deck cell, lie nowhere over 0.25 outside the outline and stand within
    0.05 of the walked height; else the deck is made, whole."""
    run = {(x, z) for x in (2, 3) for z in (1, 2, 3)}
    walk = lambda x, z: 0.5
    assert deck.source(run, quad(1.5, 3.5, 0.5, 3.5), walk) == 'model'
    assert deck.source(run, quad(1.3, 3.7, 0.5, 3.5), walk) == 'model', 'a little past the edge'
    assert deck.source(run, quad(1.5, 3.5, 0.5, 2.5), walk) == 'made', 'a cell uncovered'
    assert deck.source(run, quad(1.0, 3.5, 0.5, 3.5), walk) == 'made', 'half a cell off, over the water'
    assert deck.source(run, quad(1.5, 3.5, 0.5, 3.5, y=0.6), walk) == 'made', 'not at the walked height'
    assert deck.source(run, [], walk) == 'made'


def test_no_walked_crossing_over_water_is_left_unnamed():
    """Every walked cell with water on two opposite sides, over the game's maps, is named: a deck by its tile, or land (a neck of lawn or sand, a current)."""
    import register_areas
    under, unnamed = deck.sea_cells(fm())
    assert (16, 10) not in under and unnamed == [(12, 10)]
    left = {}
    for mid, m in register_areas.world().items():
        if not m.get('indoor') and m.get('cells'):
            got = deck.sea_cells(m)[1]
            if got:
                left[mid] = sorted({hex(m['cells'][z * len(m['tiles'][0]) + x] & 0x3FF) for x, z in got})
    assert not left, left


def area(tris):
    return sum(abs((b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])) / 2 for a, b, c in tris)


def test_a_models_deck_pieces_are_cut_on_the_outline():
    """Rule c: a deck that is made takes every deck-kind triangle off the cells within one cell of it and off every water cell; what lies farther stays,
    cut exactly on the cells' edges."""
    run = {(2, 1), (2, 2)}
    water = {(x, 6) for x in range(0, 9)}
    zone = deck.zone(run, water)
    assert (1, 0) in zone and (3, 3) in zone and (4, 1) not in zone and (5, 6) in zone
    kept = deck.cut(quad(0.5, 6.5, 0.5, 1.5), zone)      # along row 1, from the cell beside the deck on
    assert abs(area(kept) - 3.0) < 1e-6 and min(v[0] for t in kept for v in t) == 3.5, kept
    assert deck.cut(quad(2.0, 2.4, 1.0, 1.4), zone) == [] and area(deck.cut(quad(5.0, 6.0, 3.0, 4.0), zone)) == area(quad(5.0, 6.0, 3.0, 4.0))


def test_a_standing_thing_goes_or_stays_whole_by_its_foot():
    zone = deck.zone({(2, 2)}, set())
    assert not deck.stays((2.4, 2.0), zone) and deck.stays((6.0, 2.0), zone)


def test_a_made_deck_has_one_top_a_kerb_on_every_open_edge_and_a_side_down_to_the_water():
    """Rule d: a jetty of 2 x 3 cells, land north of it, water round the rest: the top ends on the outline, the kerb stands on every open edge and nowhere
    else, each open edge is closed from the top down, and at the join there is neither."""
    run = {(x, z) for x in (2, 3) for z in (2, 3, 4)}
    wet = lambda x, z: z >= 2 and (x, z) not in run
    got = deck.made(run, lambda x, z: 0.5, wet, bottom=0.2)
    assert len(got['top']) == len(run) and {p[1] for q in got['top'] for p in q} == {0.5}
    assert len(got['side']) == 3 + 3 + 2 == len(got['kerb_edges']), (len(got['side']), got['kerb_edges'])
    assert not any(q[0][2] == q[1][2] == 1.5 for q in got['side']), 'no face at the join with the land'
    assert all(sorted({p[1] for p in q}) == [0.2, 0.5] for q in got['side'])
    assert len(got['kerb']) == len(got['kerb_edges']) * 3 and max(p[1] for q in got['kerb'] for p in q) == 0.5 + deck.KERB_UP


def test_the_deck_step_run_to_its_end_on_a_made_up_map(tmp_path):
    """D2 and D3 together: Let's Go's deck covers half the jetty and spills over the water, so the jetty is made whole and no deck piece stays over water;
    the loose container on the deck goes whole, the neck of lawn keeps every triangle, its ground at the walked height, and the deck's own mesh has a top on every deck cell."""
    import stand_in
    import world_fit
    from PIL import Image
    w, h = 9, 8
    tiles, cells = [['W'] * w for _ in range(h)], [LAWN] * (w * h)
    for z in range(1, 6):
        for x in (1, 2):
            tiles[z][x], cells[z * w + x] = '.', PLANK
    neck = [(5, 2), (6, 2)]
    for x, z in neck:
        tiles[z][x] = '.'
    m = dict(id='a', tiles=[''.join(r) for r in tiles], behaviors=[0] * (w * h), cells=cells, tilesets=['primary/general'])
    pictures = {}
    for k in ('roadbrige', 'bm_container', 'grass', 'floor_deck', 'deck_side', 'deck_kerb'):
        pictures[k] = str(tmp_path / (k + '.png'))
        Image.new('RGB', (8, 8), (90, 90, 90)).save(pictures[k])
    def slab(x0, x1, z0, z1, y):
        return [(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)]
    faces = dict(roadbrige=[slab(0.5, 2.5, 0.5, 3.5, 0.5), slab(2.5, 4.0, 1.0, 2.0, 0.5)], bm_container=[slab(1.0, 2.0, 2.0, 3.0, 1.2)],
                 grass=[slab(x - 0.5, x + 0.5, z - 0.5, z + 0.5, 0.5) for x, z in neck])
    model = stand_in.write_faces(str(tmp_path / 'model.glb'), faces, pictures, {k: 1.0 for k in faces})

    def tris(path, word):
        return [t for _, mat, t in world_fit.glb_triangles(path, materials=True) if word in mat]
    dst = str(tmp_path / 'a_deck.glb')
    got = deck.lay([model], m, lambda x, z: 0.5, -0.5, pictures, {k: 1.0 for k in pictures}, dst, log=lambda s: None)
    assert got['made'] == 1 and got['model'] == 0
    assert tris(model, 'roadbrige') == [], 'no deck piece stays by a made deck or over water'
    assert area(tris(model, 'bm_container')) == 0 and len(tris(model, 'grass')) == 4, 'the loose container on the deck goes whole (design 3f); the neck stays'
    for x, z in neck:
        assert any(abs(v[1] - 0.5) < 0.01 for t in tris(model, 'grass') for v in t if abs(v[0] - x) <= 0.5 and abs(v[2] - z) <= 0.5), 'no hole on the neck'
    top = tris(dst, 'floor_deck')
    assert abs(area(top) - 10.0) < 1e-3 and tris(dst, 'deck_side') and not tris(dst, 'deck_kerb'), 'planks: posts, no kerb'


def test_the_map_step_writes_the_decks_mesh_names_it_and_cuts_the_models_planks(tmp_path):
    """What the importer runs on a map: the files the map's entry names, its height file, the pictures taken from the models' own materials."""
    import json
    import stand_in
    import wet_rules
    from PIL import Image
    w, h = 6, 6
    tiles, cells = [['W'] * w for _ in range(h)], [LAWN] * (w * h)
    for z in range(1, 4):
        tiles[z][1], cells[z * w + 1] = '.', PLANK
    m = dict(id='a', tiles=[''.join(r) for r in tiles], behaviors=[0] * (w * h), cells=cells, tilesets=['primary/general'])
    pic = str(tmp_path / 'p.png')
    Image.new('RGB', (8, 8), (90, 60, 30)).save(pic)
    model = stand_in.write_faces(str(tmp_path / 'a.glb'), dict(roadbrige=[[(0.5, 0.0, 0.5), (1.5, 0.0, 0.5), (1.5, 0.0, 1.5), (0.5, 0.0, 1.5)]]), dict(roadbrige=pic), dict(roadbrige=0.25))
    json.dump(dict(res=1, width=w, height=h, grid=[[0.0] * (w + 2) for _ in range(h + 2)], ponds=[], buildings=[]), open(tmp_path / 'a_height.json', 'w'))
    json.dump({'a': dict(scenes=[dict(path='letsgo/a.glb', sha256='x')])}, open(tmp_path / 'scenery.json', 'w'))
    assert wet_rules.apply(str(tmp_path), 'a', m, log=lambda s: None) is True
    scenes = json.load(open(tmp_path / 'scenery.json'))['a']['scenes']
    assert [s['path'] for s in scenes][:2] == ['letsgo/a.glb', 'letsgo/a_deck.glb'] and scenes[0]['sha256'] != 'x'
    assert (tmp_path / 'a_deck.glb').exists()
    assert wet_rules.apply(str(tmp_path), 'a', m, log=lambda s: None) is False, 'the step ran: the entry names the deck file'


def test_no_fill_thing_stands_on_a_deck_but_a_fence():
    """Rule e: a deck takes no planted thing; FireRed's fence cells on it stay."""
    m = dict(tiles=['W.W', 'W.W'], behaviors=[0] * 6, cells=[LAWN, PLANK, LAWN] * 2, tilesets=['primary/general'])
    fills = [dict(cell=[1, 0], kind='tree'), dict(cell=[1, 1], kind='fence'), dict(cell=[0, 0], kind='rock')]
    assert deck.fills_off(fills, m) == {(1, 0)}


LAND_NECK = 0x8


def test_a_walked_neck_of_land_has_a_ground_of_its_own_where_the_sea_was(tmp_path):
    """The crossings listed as land take no planks: the wet rules give every such cell its own ground at the walked height, no hole."""
    import tempfile
    import wet_rules
    from test_wet_rules import fm_of, water_scene
    folder = tempfile.mkdtemp()
    grid = [[0.0] * 3 for _ in range(3)]
    import stand_in
    from PIL import Image
    pic = os.path.join(folder, 'grass.png')
    Image.new('RGB', (8, 8), (40, 160, 60)).save(pic)
    north = [[(x - 0.5, 0.0, -0.5), (x + 0.5, 0.0, -0.5), (x + 0.5, 0.0, 0.5), (x - 0.5, 0.0, 0.5)] for x in range(3)]
    ground = stand_in.write_faces(os.path.join(folder, 'ground.glb'), dict(floor_grass01_com=north), dict(floor_grass01_com=pic), dict(floor_grass01_com=1.0))
    water = water_scene(folder, [0, 2], -0.5)
    m = dict(fm_of(['...', 'W.W', '...']), tilesets=['primary/general'], cells=[1] * 4 + [LAND_NECK] + [1] * 4, behaviors=[0] * 9)
    json.dump(dict(res=1, width=3, height=3, grid=grid, ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
    json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(q)) for q in (ground, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
    wet_rules.apply(folder, 't', m, log=lambda s: None)
    heights = json.load(open(os.path.join(folder, 't_height.json')))
    files = [os.path.join(folder, os.path.basename(e['path'])) for e in json.load(open(os.path.join(folder, 'scenery.json')))['t']['scenes']]
    up = [t for f in files for _, mat, t in world_fit.glb_triangles(f, materials=True) if 'water' not in mat and 'sea' not in mat]
    at_neck = [t for t in up if min(v[0] for v in t) <= 1 <= max(v[0] for v in t) and min(v[2] for v in t) <= 1 <= max(v[2] for v in t) and all(abs(v[1] - heights['grid'][1][1]) < 0.2 for v in t)]
    assert at_neck, 'the neck cell (1, 1) has a ground at its walked height'


def test_a_model_pier_that_fits_is_kept_whole_and_no_net_trims_it_first(tmp_path):
    """The deck step reads Let's Go's pieces whole: the old nets that trimmed them beforehand are gone."""
    import stand_in
    from PIL import Image
    w, h = 5, 6
    tiles, cells = [['W'] * w for _ in range(h)], [LAWN] * (w * h)
    for z in range(1, 4):
        tiles[z][2], cells[z * w + 2] = '.', PLANK
    m = dict(id='a', tiles=[''.join(r) for r in tiles], behaviors=[0] * (w * h), cells=cells, tilesets=['primary/general'])
    pic = str(tmp_path / 'p.png')
    Image.new('RGB', (8, 8), (90, 60, 30)).save(pic)
    model = stand_in.write_faces(str(tmp_path / 'pier.glb'), dict(roadbrige=[[(1.4, 0.0, 0.4), (2.6, 0.0, 0.4), (2.6, 0.0, 3.6), (1.4, 0.0, 3.6)]]), dict(roadbrige=pic), dict(roadbrige=0.25))
    before = open(model, 'rb').read()
    got = deck.lay([model], m, lambda x, z: 0.0, -0.5, {}, {}, str(tmp_path / 'a_deck.glb'), log=lambda s: None)
    assert got == dict(made=0, model=1) and open(model, 'rb').read() == before
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8') as f:
        source = f.read()
    for net in ('drop_far_land', 'skirt_over_water', 'bridge_stays_whole', 'bridge_pieces_off', 'cut_pier_past_walk', 'planks_onto_deck', 'partly_cut'):
        assert net not in source, net
