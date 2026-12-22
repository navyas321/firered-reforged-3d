"""route12-bridge-end: the last pass marks the samples of walked cells that have no ground in the finished files and no hole mark (late_bare.py)."""
import json
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp
import late_bare
from test_over_neighbour import glb, square

RES = 2
TILES = ['...', 'W..']


def made(ground, deck=(), standing=(), marked=()):
    """A folder with a 3 x 2 map: ground squares on `ground` cells, a bridge deck on `deck` cells, a fence on `standing` cells, hole marks on `marked` cells."""
    out = tempfile.mkdtemp()
    scenes = []
    for k, (name, cells) in enumerate((('grass01_com_soil01_com', ground), ('bridge01_com', deck), ('fence03_area02', standing))):
        if not cells:
            continue
        tris = [t for c in cells for t in square(c, 0.0)]
        src = glb(name, tris)
        dst = os.path.join(out, 'm_%d.glb' % k)
        os.replace(src, dst)
        scenes.append(dict(path='letsgo/m_%d.glb' % k))
    json.dump(dict(m=dict(scenes=scenes)), open(os.path.join(out, 'scenery.json'), 'w'))
    holes = [['0'] * (3 * RES) for _ in range(2 * RES)]
    for x, z in marked:
        for dj in range(RES):
            for di in range(RES):
                holes[z * RES + dj][x * RES + di] = '1'
    json.dump(dict(res=RES, holes=[''.join(r) for r in holes]), open(os.path.join(out, 'm_height.json'), 'w'))
    return out


def cells_of(samples):
    return sorted({(i // RES, j // RES) for j, i in samples})


def test_a_walked_cell_with_no_ground_and_no_mark_is_marked_and_the_file_written():
    out = made(ground=[(0, 0), (2, 0), (1, 1)], deck=[(2, 1)])        # the gap is cell (1, 0); cell (0, 1) is water
    got = late_bare.apply(out, 'm', dict(tiles=TILES))
    assert cells_of(got) == [(1, 0)] and len(got) == RES * RES
    holes = json.load(open(os.path.join(out, 'm_height.json')))['holes']
    assert [r[1 * RES:2 * RES] for r in holes[:RES]] == ['11'] * RES
    assert sum(r.count('1') for r in holes) == RES * RES, 'nothing else is marked'


def test_a_deck_is_ground_a_mark_stays_and_a_water_cell_is_left_out():
    out = made(ground=[(0, 0), (1, 0), (2, 0), (1, 1)], deck=[(2, 1)])
    assert late_bare.apply(out, 'm', dict(tiles=TILES)) == []        # (2, 1) holds a deck, (0, 1) is water
    out = made(ground=[(0, 0), (1, 0), (2, 0), (1, 1)], marked=[(2, 1)])
    assert late_bare.apply(out, 'm', dict(tiles=TILES)) == []        # (2, 1) has no ground but a mark
    out = made(ground=[(0, 0), (1, 0), (2, 0), (1, 1)], deck=[(2, 1)])
    assert [json.load(open(os.path.join(out, 'm_height.json')))['holes']] == [made_holes_zero()]


def made_holes_zero():
    return [''.join(['0'] * (3 * RES)) for _ in range(2 * RES)]


def test_a_fence_is_no_ground():
    out = made(ground=[(0, 0), (2, 0), (1, 1)], deck=[(2, 1)], standing=[(1, 0)])
    assert cells_of(late_bare.apply(out, 'm', dict(tiles=TILES))) == [(1, 0)]


def test_a_gap_a_later_pass_opens_is_found_because_the_pass_reads_the_finished_files():
    out = made(ground=[(0, 0), (1, 0), (2, 0), (1, 1)], deck=[(2, 1)])
    assert late_bare.apply(out, 'm', dict(tiles=TILES), write=False) == []
    # the later pass: it takes cell (1, 0)'s ground out of the file (a stand-in for a cut)
    os.replace(glb('grass01_com_soil01_com', [t for c in [(0, 0), (2, 0), (1, 1)] for t in square(c, 0.0)]), os.path.join(out, 'm_0.glb'))
    assert cells_of(late_bare.apply(out, 'm', dict(tiles=TILES))) == [(1, 0)]


def test_it_is_the_last_pass_of_the_water_then_walls_step(monkeypatch):
    """The import's two whole-run paths end in water_then_walls; inside it the order is the wet rules, this pass, the walls. Nothing after it changes a map's files."""
    said = []
    monkeypatch.setattr(imp, 'water_pass', lambda out, log=print, mids=None: said.append('water pass'))
    monkeypatch.setattr(late_bare, 'run', lambda out, mids, maps_, log=print: said.append('late bare'))
    monkeypatch.setattr(imp, 'write_walls', lambda out, mids, log=print: said.append('walls'))
    monkeypatch.setattr(imp, 'world', lambda: {})
    imp.water_then_walls('x', None, log=lambda *a: None)
    assert said == ['water pass', 'late bare', 'walls']


# 12-21 (the coordinator, after Route 12's pictures): a pier's or bridge's cell gets no ground of ours at all; a land cell beside a pier gets its ground; a cave is not touched.
PIER_TILES = ['W.W', '...', 'WXW']       # the middle column's top cell (1, 0) has water at x-1 and x+1; (1, 1) is land beside the pier's cells


def pier(deck, marked=(), tiles=PIER_TILES, ground=()):
    out = made(ground=list(ground), deck=list(deck), marked=marked)
    return out, dict(tiles=tiles)


def test_a_pier_cell_over_water_loses_its_marks_and_is_never_marked():
    # cell (1, 0): the deck covers it, water on both sides; an old mark sits on it (a strip of ground the game laid beside the deck)
    out, fm = pier(deck=[(1, 0)], marked=[(1, 0)], ground=[(0, 1), (1, 1), (2, 1)])
    got = late_bare.apply(out, 'm', fm)
    assert cells_of(got) == []
    holes = json.load(open(os.path.join(out, 'm_height.json')))['holes']
    assert sum(r.count('1') for r in holes) == 0, 'the old marks of a pier cell are taken out in the same pass'


def test_a_cell_the_deck_covers_in_part_with_water_beside_it_is_a_pier_cell_too():
    # the deck of Route 12's pier lies 0.25 of a cell off the cells' middle: its samples beside the deck show the water, they are no gap
    out = made(ground=[(0, 1), (1, 1), (2, 1)], deck=[(1.375, 0)])      # the deck covers the right half of cell (1, 0) (a quarter at res 4)
    got = late_bare.apply(out, 'm', dict(tiles=PIER_TILES))
    assert cells_of(got) == []


def test_a_land_cell_beside_a_pier_with_no_ground_gets_it():
    out = made(ground=[(1, 1), (2, 1), (0, 1)], deck=[(1, 0)])
    got = late_bare.apply(out, 'm', dict(tiles=['...', '...']))
    assert cells_of(got) == [(0, 0), (2, 0)] and len(got) == 2 * RES * RES


def add_floor(out, name, cell, k):
    """One more floor piece named `name` on `cell` in the made folder."""
    os.replace(glb(name, square(cell, 0.0)), os.path.join(out, 'm_%d.glb' % k))
    entry = json.load(open(os.path.join(out, 'scenery.json')))
    entry['m']['scenes'].append(dict(path='letsgo/m_%d.glb' % k))
    json.dump(entry, open(os.path.join(out, 'scenery.json'), 'w'))


CAVE = dict(tiles=TILES, map_type='MAP_TYPE_UNDERGROUND')


def test_a_cave_gets_the_games_own_ground_where_the_made_files_have_none():
    """cave-late-bare (was: a cave is not touched, which left Mt. Moon 1F (4, 5) with no triangle and no hole mark, so nothing was drawn there): the pass runs in a cave too."""
    out = made(ground=[(0, 0), (2, 0), (1, 1)], deck=[(2, 1)], marked=[])
    got = late_bare.apply(out, 'm', dict(CAVE))
    assert cells_of(got) == [(1, 0)] and len(got) == RES * RES
    assert sum(r.count('1') for r in json.load(open(os.path.join(out, 'm_height.json')))['holes']) == RES * RES


def test_a_caves_floor_of_the_shadow_table_alone_is_its_floor_not_a_trees_shade():
    """In a cave the shadow table is the floor (letsgo_kinds cave_materials); outdoors it is the shade under a tree, no ground."""
    out = made(ground=[(0, 0), (2, 0), (1, 1)], deck=[(2, 1)])
    add_floor(out, 'shadowtable02_t', (1, 0), 9)
    assert late_bare.apply(out, 'm', dict(CAVE), write=False) == []
    assert cells_of(late_bare.apply(out, 'm', dict(tiles=TILES), write=False)) == [(1, 0)]     # outdoors the same piece is no ground


def test_a_caves_floor_named_by_its_picture_part_is_ground_whichever_part_comes_first():
    for k, name in enumerate(('shadowtable02_t|grass01_r020d01', 'cliff001_01_r004d01_grd004_02|grd001_02_r004d01', 'rockmask03_r004d01|grd001_01_r023d01')):
        out = made(ground=[(0, 0), (2, 0), (1, 1)], deck=[(2, 1)])
        add_floor(out, name, (1, 0), 9)
        assert late_bare.apply(out, 'm', dict(CAVE), write=False) == [], name
    out = made(ground=[(0, 0), (2, 0), (1, 1)], deck=[(2, 1)])
    add_floor(out, 'tree19_01_com__tree19_02_com__tree', (1, 0), 9)
    assert cells_of(late_bare.apply(out, 'm', dict(CAVE), write=False)) == [(1, 0)]     # a tree's own picture is still no floor


def test_a_floor_whose_material_reads_shadow_over_ground_is_ground():
    """Seafoam B1F's floor: 'shadowtable02_t|grass01_r020d01...': classes() reads the first part (a tree) and calls it a standing piece; the second is a ground picture."""
    tris = [t for c in [(0, 0), (2, 0), (1, 1), (2, 1)] for t in square(c, 0.0)]
    out = made(ground=[(0, 0), (2, 0), (1, 1)], deck=[(2, 1)])
    shadow = glb('shadowtable02_t|grass01_r020d01_floor', square((1, 0), 0.0))
    os.replace(shadow, os.path.join(out, 'm_9.glb'))
    entry = json.load(open(os.path.join(out, 'scenery.json')))
    entry['m']['scenes'].append(dict(path='letsgo/m_9.glb'))
    json.dump(entry, open(os.path.join(out, 'scenery.json'), 'w'))
    assert late_bare.apply(out, 'm', dict(tiles=TILES), write=False) == []
    # a fence-named piece alone is still no ground
    out2 = made(ground=[(0, 0), (2, 0), (1, 1)], deck=[(2, 1)], standing=[(1, 0)])
    assert cells_of(late_bare.apply(out2, 'm', dict(tiles=TILES), write=False)) == [(1, 0)]


def test_the_hole_soil_key_stays_and_a_new_hole_or_a_removed_mark_has_none():
    """#1552: hole_soil is the picture of each hole sample ('0'..'9', '.' where the model had no ground), the same grid as holes."""
    out = made(ground=[(0, 0), (2, 0), (1, 1)], deck=[(2, 1)], marked=[(0, 0)])
    p = os.path.join(out, 'm_height.json')
    h = json.load(open(p))
    h['hole_soil'] = [''.join('5' for i in range(3 * RES)) for j in range(2 * RES)]      # a stale digit everywhere: the pass must put '.' on what it marks
    json.dump(h, open(p, 'w'))
    late_bare.apply(out, 'm', dict(tiles=TILES))
    h = json.load(open(p))
    assert 'hole_soil' in h and len(h['hole_soil']) == 2 * RES
    assert h['hole_soil'][0][0] == '5', 'an old mark keeps its picture'
    assert h['hole_soil'][0][1 * RES] == '.' and h['holes'][0][1 * RES] == '1', 'the new hole (cell (1, 0)) has no soil picture'


def test_a_walked_cell_whose_ground_lies_a_step_under_the_walking_height_is_marked():
    # Route 7 (12, 8): a lawn 0.3 under the walking height and no hole mark: the game drew no ground at the height RED walks on
    for height, want in ((0.3, [(0, 0), (1, 0), (1, 1), (2, 0)]), (0.2, [(1, 0)])):
        out = made(ground=[(0, 0), (2, 0), (1, 1)], deck=[(2, 1)])
        path = os.path.join(out, 'm_height.json')
        heights = json.load(open(path))
        json.dump(dict(heights, grid=[[height] * (3 * RES) for _ in range(2 * RES)]), open(path, 'w'))
        assert cells_of(late_bare.apply(out, 'm', dict(tiles=TILES), write=False)) == want, height
