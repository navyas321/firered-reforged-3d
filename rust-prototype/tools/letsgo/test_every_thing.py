"""Every FireRed thing outdoors has a piece of its own kind, and no loose piece stands where FireRed has nothing.
usage: python -m pytest test_every_thing.py; FR3D_MADE_FILES=<folders of assets/letsgo, `;` between> runs the census over an import's files."""
import json
import os

import pytest

import area_rules
import doorless_houses
import game_data
import pylons
import thing_census
import world_fit

HERE = os.path.dirname(os.path.abspath(__file__))


def test_a_thing_something_else_holds_covered_is_named_and_one_with_its_piece_is_not():
    fm = dict(tiles=['XXXX.'], cells=[20, 20, 20, 20, 1], tree_metatiles=[20])
    heights = dict(cover=[[1.0, 1.0, 1.0, 0.2, 0.0]], fill=[dict(cell=[1, 0], kind='tree')])
    assert thing_census.missing(fm, heights, {(2, 0): {'tree'}, (0, 0): {'building'}}) == {(0, 0): 'tree'}


def test_a_tree_or_a_fence_nothing_of_its_kind_stands_on_is_opened_to_the_fill_and_a_buildings_cell_is_not():
    # cells 0: bare tree under a paving; 1: tree with its own crown; 2: tree a house stands on; 3: fence under a lamp; 4: fence the plan holds; 5: rock; 6: grass
    fm = dict(tiles=['XXXXXX.'], cells=[20, 20, 20, 30, 30, 9, 1], tree_metatiles=[20], fence_metatiles=[30])
    cover = [[1.0, 1.0, 1.0, 0.8, 1.0, 1.0, 0.0]]
    pieces = {(0, 0): {'paving'}, (1, 0): {'tree'}, (2, 0): {'building'}, (3, 0): {'prop'}}
    assert area_rules.things_without_a_piece(fm, cover, pieces, {(4, 0)}) == [(0, 0), (3, 0)]


def test_every_thing_of_every_map_of_the_made_files():
    made = [d for d in os.environ.get('FR3D_MADE_FILES', '').split(';') if d]
    path = game_data.data_file('world.json', os.path.join(HERE, '..', '..'))
    if not made or not os.path.exists(path):
        pytest.skip('no made files named')
    maps = {m['id']: m for m in json.load(open(path, encoding='utf-8'))['maps']}
    bad = {}
    for mid, fm in maps.items():
        if fm.get('indoor') or fm.get('map_type') == 'MAP_TYPE_UNDERGROUND':
            continue
        doors = {tuple(c) for e in world_fit.entries(fm, maps) for c in e['cells']}
        got = next((g for g in (thing_census.census(d, mid, fm, doors) for d in made) if g), None)
        if got and (got[0] or got[1]):
            bad[mid] = (sorted(got[0].items())[:6], got[1])
    assert not bad, '\n'.join(f'{m}: missing {a}; {n} loose triangle(s)' for m, (a, n) in sorted(bad.items()))


def test_a_pylon_of_firereds_stands_as_a_red_mast_on_its_own_cell(tmp_path):
    fm = dict(tilesets=['primary/general', 'secondary/lavender_town'], tiles=['X.X', '.X.'], cells=[0x350, 1, 0x2de, 1, 0x751, 1])
    assert pylons.cells(fm) == [(1, 1)] and pylons.cells(dict(fm, tilesets=['primary/general'])) == []
    out = str(tmp_path / 'm_pylons.glb')
    assert pylons.write(out, fm, lambda x, z: 2.0) == [(1, 1)]
    got = [(m, v) for _, m, t in world_fit.glb_triangles(out, materials=True) for v in t]
    xs, ys, zs = ([v[i] for _, v in got] for i in range(3))
    assert {str(m) for m, _ in got} == {'hall_steel', 'hall_base'}
    assert 0.5 <= min(xs) and max(xs) <= 1.5 and 0.5 <= min(zs) and max(zs) <= 1.5 and max(ys) > 4.0 and min(ys) < 2.0


def test_the_two_houses_of_bug_1db723fc_are_whole_blocks_of_firereds():
    """Saffron's house beside the Copycat's (cells 25..28 x 11..14) and Cerulean's north-east house (38..43 x 8..10): each a block of its own with no door, so
    a house is built on all of it (doorless_houses) and no mound, filler or kerb stands on its cells."""
    path = game_data.data_file('world.json', os.path.join(HERE, '..', '..'))
    if not os.path.exists(path):
        pytest.skip('no world.json made here')
    maps = {m['id']: m for m in json.load(open(path, encoding='utf-8'))['maps']}
    for mid, block in (('saffron', (25, 28, 11, 14)), ('cerulean', (38, 43, 8, 10))):
        got = doorless_houses.blocks(maps[mid], [e for e in world_fit.entries(maps[mid], maps) if e['kind'] != 'cave'])
        assert block in [tuple(b) for b in got], (mid, got)
