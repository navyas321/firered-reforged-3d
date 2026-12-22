"""Every FireRed thing outdoors has a piece of its own kind, and no loose piece stands where FireRed has nothing.
usage: python -m pytest test_every_thing.py; FR3D_MADE_FILES=<folders of assets/letsgo, `;` between> runs the census over an import's files."""
import glob
import json
import os

import pytest

import area_rules
import block_fit
import doorless_houses
import game_data
import loose_things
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


# the places the pictures saw something of the model's on ground FireRed leaves open (BUG-0cf67da5), by map and cells x0, z0, x1, z1
LOOSE_SPOTS = [('lavender', (13, 7, 15, 10)),            # boulders
               ('safari_zone_center', (8, 15, 10, 20)),  # mossy rocks, bench, lamp
               ('safari_zone_east', (8, 16, 12, 20)),    # the same
               ('cerulean', (39, 10, 39, 10)), ('cerulean', (39, 26, 39, 26)),      # flat blocks or boards
               ('saffron', (30, 11, 34, 13)), ('saffron', (20, 22, 26, 25)), ('saffron', (30, 14, 32, 16))]      # planters and stone blocks


@pytest.mark.parametrize('mid,spot', LOOSE_SPOTS)
def test_nothing_of_the_models_stands_on_the_open_ground_of_a_place_seen(mid, spot):
    made = [d for d in os.environ.get('FR3D_MADE_FILES', '').split(';') if d and os.path.exists(os.path.join(d, mid + '_height.json'))]
    path = game_data.data_file('world.json', os.path.join(HERE, '..', '..'))
    if not made or not os.path.exists(path):
        pytest.skip('no made files of this map named')
    fm = next(m for m in json.load(open(path, encoding='utf-8'))['maps'] if m['id'] == mid)
    x0, z0, x1, z1 = spot
    free = {c for c in loose_things.free_cells(fm) if x0 <= c[0] <= x1 and z0 <= c[1] <= z1}
    stands = {}
    for f in glob.glob(os.path.join(made[0], mid + '_*.glb')):
        name = os.path.basename(f)[len(mid) + 1:]
        if not (name.split('.')[0].isdigit() or name in ('things.glb', 'fills.glb')):
            continue
        by = {}
        for node, mat, tri in world_fit.glb_triangles(f, materials=True):
            if loose_things.may_go(mat) or 'flowerbed' in str(mat).lower():
                by.setdefault((node, str(mat)), []).extend(tri)
        for (_, mat), pos in by.items():
            for t in range(0, len(pos) - 2, 3):
                tri = pos[t:t + 3]
                cell = area_rules.cell_of(sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3)
                if cell in free and max(v[1] for v in tri) - min(v[1] for v in tri) > loose_things.UP:
                    stands.setdefault(mat, set()).add(cell)
    assert not stands, {m: sorted(c)[:4] for m, c in stands.items()}


def test_a_gate_with_a_door_a_row_in_takes_the_rows_between_its_doors_and_the_width_behind_them():
    # Route 12's gate: three cells wide at the north door's row, five behind it, the south door a row in between its wings
    block = {(x, z) for z in range(17, 21) for x in range(12, 17)} | {(x, 16) for x in range(13, 16)} | {(x, 21) for x in (12, 13, 15, 16)}
    ways = [((14.0, 15.5), (0, 1), 1), ((14.0, 20.5), (0, -1), 1)]
    assert block_fit.target_box(block, ways) == (11.5, 16.5, 15.5, 20.5)


def test_every_gate_house_of_fire_reds_has_a_box():
    path = game_data.data_file('world.json', os.path.join(HERE, '..', '..'))
    if not os.path.exists(path):
        pytest.skip('no world.json made here')
    maps = {m['id']: m for m in json.load(open(path, encoding='utf-8'))['maps']}
    ours, without, seen = block_fit.building_metatiles(maps), [], 0
    for mid, fm in maps.items():
        if fm.get('indoor'):
            continue
        entries = world_fit.entries(fm, maps)
        gates = {}
        for e in entries:
            if e['kind'] == 'gate':
                block = block_fit.building_block(fm, e, entries, ours)
                if block:
                    gates.setdefault(frozenset(block), []).append(block_fit.faces(fm, e))
        for block, ways in gates.items():
            north, south = [f[1] for f, side, _ in ways if side == (0, 1)], [f[1] for f, side, _ in ways if side == (0, -1)]
            if north and south and max(south) - min(north) >= 3:      # a gate one walks through north to south (Route 23's two ways in lie on one row or two)
                seen += 1
                box = block_fit.target_box(set(block), ways)
                if box is None:
                    without.append((mid, block_fit.outline(set(block))))
                    continue
                # no walked cell under a gate house but the box's corners, which the body steps back off (block_fit.step_back)
                ends = {int(box[0] + 0.5), int(box[1] - 0.5)}
                under = [(x, z) for x in range(int(box[0] + 0.5), int(box[1] + 0.5)) for z in range(int(box[2] + 0.5), int(box[3] + 0.5))
                         if (x, z) not in block and fm['tiles'][z][x] != 'X']
                assert all(x in ends for x, z in under), (mid, box, under)
    assert seen and not without, without


def test_every_flower_cell_of_every_map_is_one_the_game_plants():
    """BUG-e99fce33: the game plants the kit's flower on every `f` tile, on a map drawn by its own model too (presentation::spawn_model_beds), so every cell
    that draws FireRed's flowers must be an `f` tile."""
    path = game_data.data_file('world.json', os.path.join(HERE, '..', '..'))
    if not os.path.exists(path):
        pytest.skip('no world.json made here')
    bare, seen = [], 0
    for m in json.load(open(path, encoding='utf-8'))['maps']:
        if m.get('indoor') or (m.get('tilesets') or [''])[0] != 'primary/general':
            continue
        w = len(m['tiles'][0])
        for i, v in enumerate(m.get('cells') or ()):
            if v & 0x3ff == 4:
                seen += 1
                if m['tiles'][i // w][i % w] != 'f':
                    bare.append((m['id'], (i % w, i // w)))
    assert seen >= 400 and not bare, bare[:8]


def test_the_two_rules_for_lets_gos_benches_and_lamps_agree():
    """A bench or a lamp on a walked cell is moved onto a blocked one (area_rules.reseat) or left out; one on open ground is not drawn (loose_things). No cell the
    first moves to is one the second takes it from, on any map."""
    path = game_data.data_file('world.json', os.path.join(HERE, '..', '..'))
    if not os.path.exists(path):
        pytest.skip('no world.json made here')
    seen = 0
    for m in json.load(open(path, encoding='utf-8'))['maps']:
        if m.get('indoor') or not m.get('cells'):
            continue
        w, trees = len(m['tiles'][0]), set(m.get('tree_metatiles') or [])
        seats = {(x, z) for z, row in enumerate(m['tiles']) for x, c in enumerate(row)
                 if c == 'X' and area_rules.fill_kind(m, x, z) not in ('sign', 'fence') and m['cells'][z * w + x] & 0x3ff not in trees}
        both = seats & loose_things.free_cells(m)
        assert not both, (m['id'], sorted(both)[:5])
        seen += len(seats)
    assert seen > 1000, seen
