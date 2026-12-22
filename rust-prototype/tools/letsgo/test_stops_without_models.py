"""The stops of a map run that can be met with no Let's Go file, over every map of world.json: each part of import_map that reads FireRed's map alone,
run on every map it would be run on; and, where the Let's Go files are, the sea rule over every island map with water."""
import json
import os

import pytest

import area_rules
import cave_plan
import fence_plan
import game_data
import hole_outline
import import_letsgo_field as F
import stand_in
import tile_colour
from test_cave_plan import PROTO

HERE = os.path.dirname(os.path.abspath(__file__))


def world_maps():
    world = json.load(open(game_data.data_file('world.json', PROTO), encoding='utf-8'))['maps']
    return {m['id']: m for m in (world.values() if isinstance(world, dict) else world)}


def made_by_rule(maps):
    """(caves, island maps): the maps of the run with no row of the table."""
    made = [m for m in F.field_order(None)[1] if m not in F.MAPS]
    under = lambda m: maps[m].get('map_type') == 'MAP_TYPE_UNDERGROUND'
    return [m for m in made if under(m)], [m for m in made if not under(m)]


def flat(x, z):
    return 0.0


def outdoor_parts(fm):
    cells = [(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row)]
    area_rules.ponds(fm, flat)
    for x, z in cells:
        if fm['tiles'][z][x] == 'X':
            area_rules.fill_kind(fm, x, z)
            area_rules.line_kind(fm, x, z)
    fenced = fence_plan.fence_cells(fm)
    if fenced:
        fence_plan.fence_plan(fm, [], flat, cells=fenced)
    hole_outline.eased_corners(fm['tiles'], set(cells))


def cave_parts(fm):
    for _, lfm in stand_in.layouts(fm):
        lfm = dict(lfm, lone_rocks=True)
        warps = stand_in.warp_looks(lfm)
        open_ = stand_in.opened(lfm, warps)
        water = stand_in.cave_water(lfm)
        assert water == stand_in.cave_water(fm), 'its layouts have other water cells (SV-10, SV-11)'
        cave_plan.plan(lfm, up=set(cave_plan.up_ladders(lfm)))
        falls = cave_plan.falls(lfm)
        fallen = {c for f in falls for c in f['cells']}
        stand_in.cave_ponds(lfm, lambda x, z: 1e9 if (x, z) in fallen else 0.0, water - fallen)
        for z, row in enumerate(lfm['tiles']):
            for x, c in enumerate(row):
                stand_in.made_wall(lfm, open_, water, x, z)
                stand_in.made_rock(lfm, x, z)
                if c != 'X':
                    stand_in.floor_patch(lfm, x, z)
    colours = tile_colour.cave_rgb(F.PROTO, fm['id'])
    assert colours.get('floor') and colours.get('wall'), f'no FireRed colour for it: {colours}'


def island_parts(fm):
    outdoor_parts(fm)
    yellow = stand_in.yellow_ground(fm)
    for z, row in enumerate(fm['tiles']):
        for x in range(len(row)):
            stand_in.cell_class(fm, x, z, yellow)
    stand_in.donor(fm)


def test_every_map_of_the_world_passes_the_parts_of_the_import_that_need_no_lets_go_file():
    maps = world_maps()
    caves, islands = made_by_rule(maps)
    assert len(caves) > 60 and len(islands) > 25, (len(caves), len(islands))
    failed = []
    for mid, fm in maps.items():
        parts = cave_parts if mid in caves else island_parts if mid in islands else (lambda fm: None) if fm.get('indoor') else outdoor_parts
        try:
            parts(fm)
        except Exception as e:
            failed.append(f'{mid}: {type(e).__name__}: {e}'[:200])
    assert not failed, '\n'.join(failed)


@pytest.mark.skipif(not os.environ.get('FIRERED_LETSGO_ROMFS'), reason="no Let's Go files here")
def test_every_island_maps_water_lies_on_its_donor_areas_sea(tmp_path):
    maps = world_maps()
    models = F.Models(os.environ['FIRERED_LETSGO_ROMFS'], str(tmp_path))
    failed, seen = [], 0
    for mid in made_by_rule(maps)[1]:
        if not area_rules.cells_of(maps[mid], 'W'):
            continue
        seen += 1
        try:
            F.sevii_sea(mid, maps[mid], models, stand_in.donor(maps[mid])[0])
        except stand_in.SeviiError as e:
            failed.append(str(e))
    assert seen > 20 and not failed, (seen, failed)
