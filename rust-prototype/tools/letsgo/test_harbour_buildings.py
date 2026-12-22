"""harbour-buildings (1.3.2): the ferry harbour one walks into on the Sevii islands was "not drawn": every town house, at the scales a building takes, stood over a
cell one walks on round its door. A house of the map now takes the box of FireRed's own harbour cells, its door at the entry. Made maps and parts, no game file."""
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules
import import_letsgo_field as imp
import world_fit
from test_area_rules import made_map
from test_gate_slide import solid

# FireRed's harbour: the warp (4, 1) one walks south into, the blocked block below it (3..5, 2..3); everything else is walked on
ROWS = ['.........', '.........', '...XXX...', '...XXX...', '.........', '.........']
BLOCK = [(x, z) for x in (3, 4, 5) for z in (2, 3)]
SOUTH = next(k for k, v in world_fit.ARROW_WARPS.items() if v == 'down')


def harbour(rows=ROWS, at=(4, 1)):
    """The made map and its entry as the importer reads them (world_fit.entries, ports)."""
    w = len(rows[0])
    behaviors = [0] * (w * len(rows))
    behaviors[at[1] * w + at[0]] = SOUTH
    fm = made_map(rows, behaviors=behaviors, warps=[dict(at=list(at), map='two_island_harbor')])
    maps = dict(two_island_harbor=dict(tilesets=[world_fit.ISLAND_HARBOR_TILESET], indoor=True))
    got = world_fit.entries(fm, maps, ports=True)
    assert [(e['cells'], e['kind'], e['arrow']) for e in got] == [([at], 'house', 'down')], got
    return fm, got[0]


def models_of(opening='up'):
    door = dict(opening=opening, bbox=(7.5, 8.5, 0.0, 0.125) if opening == 'up' else (7.5, 8.5, 11.875, 12.0), centre=(8.0, 0.0625 if opening == 'up' else 11.9375), node='door', parts=[(1, 0)], kind='house')
    rec = dict(doors=[door], name='town')
    parts = [solid((1, 0), 0.0, 16.0, 0.0, 12.0, 2.0)]      # a town house far wider and deeper than the harbour's three cells

    class Models:
        def aparts(self, r, trees=True):
            return parts
        boxes = aparts

        def lighten(self, r):
            pass
    return Models(), [(rec, door, 'house')], parts


def test_the_harbour_takes_a_house_of_the_map_as_big_as_the_block_behind_its_one_warp_cell():
    models, cands, parts = models_of()
    fm, entry = harbour()
    pl = imp.harbour_copy(models, cands, entry, fm, lambda x, z: 0.0)
    assert pl is not None and pl['cells'] == []
    kx, kz = pl['axis']
    cover = set(area_rules.covered_cells(parts, pl['src'], pl['dst'], pl['scale'], lambda x, z: 0.0, kx=kx, kz=kz, tall=True, fm=fm))
    assert {x for x, _ in cover} == {3, 4, 5} and cover <= set(BLOCK), cover      # the block's width, never one cell
    assert pl['dst'] == world_fit.entry_face(entry, 'up'), 'the door stands where one walks in'


def test_a_block_at_the_maps_last_row_goes_one_row_on():
    fm, entry = harbour(['.....', '.....', '.XXX.'], at=(2, 1))
    assert imp.harbour_cells(fm, entry) == [(1, 2), (2, 2), (3, 2), (1, 3), (2, 3), (3, 3)]


def test_with_only_south_facing_doors_the_house_stands_on_the_block_its_back_to_the_way_in():
    models, cands, parts = models_of(opening='down')      # what the models give: every candidate's door opens south
    fm, entry = harbour()
    pl = imp.harbour_copy(models, cands, entry, fm, lambda x, z: 0.0)
    assert pl is not None and pl['cells'] == []
    kx, kz = pl['axis']
    cover = set(area_rules.covered_cells(parts, pl['src'], pl['dst'], pl['scale'], lambda x, z: 0.0, kx=kx, kz=kz, tall=True, fm=fm))
    assert {x for x, _ in cover} == {3, 4, 5} and cover <= set(BLOCK), cover


def test_on_all_nine_of_firereds_harbours_a_house_turned_away_stands_on_its_block_whatever_column_its_door_is_in():
    # FireRed's own map data through the importer's readers (skipped without it). The door is off the house's middle, as the models' are: put at the way in's column
    # it stood Four Island's house one column east, over the water.
    import json
    import register_areas
    try:
        maps = register_areas.world()
    except FileNotFoundError as e:
        pytest.skip(str(e))
    row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'a-ferry-harbour-has-its-building.json')
    with open(row, encoding='utf-8') as fh:
        nine = json.load(fh)['areas']
    door = dict(opening='down', bbox=(5.0, 6.0, 11.875, 12.0), centre=(5.5, 11.9375), node='door', parts=[(1, 0)], kind='house')
    rec = dict(doors=[door], name='town')
    parts = [solid((1, 0), 4.0, 12.0, 0.0, 12.0, 2.0)]

    class Models:
        def aparts(self, r, trees=True):
            return parts
        boxes = aparts

        def lighten(self, r):
            pass
    assert len(nine) == 9
    for mid in nine:
        fm = maps[mid]
        entry = next(e for e in world_fit.entries(fm, maps, ports=True) if imp.harbour_entry(fm, e))
        pl = imp.harbour_copy(Models(), [(rec, door, 'house')], entry, fm, lambda x, z: 0.0)
        assert pl is not None and pl['cells'] == [], mid
        block = imp.harbour_cells(fm, entry)
        assert all(fm['tiles'][r][c] == 'X' for c, r in block if r < len(fm['tiles'])), mid
        (kx, kz), src, dst = pl['axis'], pl['src'], pl['dst']
        vs = [v for _, tri in parts[0]['tris'] for v in tri]
        for i, k in ((0, kx), (1, kz)):
            placed = [dst[i] + k * (v[2 * i] - src[i]) for v in vs]
            lo, hi = min(c[i] for c in block) - 0.5, max(c[i] for c in block) + 0.5
            assert lo - 0.1 <= min(placed) and max(placed) <= hi + 0.1, (mid, i, min(placed), max(placed), lo, hi)
            assert i or (min(placed) <= lo + 0.1 and max(placed) >= hi - 0.1), (mid, 'a column of the block is bare', min(placed), max(placed))


def test_only_a_door_into_a_harbour_room_is_a_harbour_entry():
    fm = dict(warps=[dict(at=[4, 3], map='two_island_harbor'), dict(at=[1, 1], map='two_island_house')])
    assert imp.harbour_entry(fm, dict(at=(4, 3)))
    assert not imp.harbour_entry(fm, dict(at=(1, 1)))


def test_place_entry_gives_a_harbour_its_building_before_it_is_listed_as_not_drawn():
    src = open(imp.__file__, encoding='utf-8').read()
    at = src.index('harbour_copy(models, cands, e, fm, ground_final)')
    assert at < src.index('of its kind in the models read: not drawn')
