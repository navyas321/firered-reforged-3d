"""pallet-cube-cells (D-1273, G3; coordinator's pick): a blocked stone cell inside the FireRed body of a building Let's Go draws is that building's cell: no
cube, nothing drawn, still blocked. Pallet's lab is 5 cells wide in Let's Go and 7 in FireRed: its east two columns, (18..19,10..13), stood a cube each.
Pallet is a released map (its height file is the released importer's), so the step is a post step on <map>_height.json, as add_roof_heights."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import door_rule  # noqa: E402
import import_letsgo_field as f  # noqa: E402
import test_walk_ground as tw  # noqa: E402

LAB_EAST = {(x, z) for x in (18, 19) for z in range(10, 14)}


def world_or_none():
    import register_areas
    try:
        return register_areas.world()
    except FileNotFoundError as e:
        print('skipped:', e)
        return None


def pallet_fm(ms):
    fm = ms['pallet']
    return fm, len(fm['tiles'][0])


def test_the_bodies_of_pallets_buildings_hold_the_labs_east_columns():
    ms = world_or_none()
    if ms is None:
        return
    fm, w = pallet_fm(ms)
    body = door_rule.drawn_body_cells(fm, ms)
    assert LAB_EAST <= body
    stone = set(fm['stone_metatiles'])
    assert all((fm['cells'][z * w + x] & 0x3ff) in stone for x, z in LAB_EAST)


def test_the_step_covers_exactly_those_cells_of_pallet_and_leaves_route_1_and_the_rest_as_they_are(tmp_path=None):
    import tempfile
    ms = world_or_none()
    if ms is None:
        return
    fm, w = pallet_fm(ms)
    out = tempfile.mkdtemp()
    cover = [[0.0] * w for _ in fm['tiles']]
    for z, row in enumerate(fm['tiles']):                      # what the released importer wrote: building cells covered, the lab's east columns bare
        for x, ch in enumerate(row):
            if ch == 'X' and (x, z) not in LAB_EAST and (fm['cells'][z * w + x] & 0x3ff) in set(fm['stone_metatiles']):
                cover[z][x] = 1.0
    for mid in ('pallet', 'route1'):
        c = cover if mid == 'pallet' else [[0.25] * len(ms[mid]['tiles'][0]) for _ in ms[mid]['tiles']]
        json.dump(dict(res=4, cover=c), open(os.path.join(out, mid + '_height.json'), 'w'))
    f.released_body_cover(out, ms, log=lambda *_: None)
    got = json.load(open(os.path.join(out, 'pallet_height.json')))['cover']
    assert {(x, z) for z, row in enumerate(got) for x, v in enumerate(row) if v != cover[z][x]} == LAB_EAST
    assert all(got[z][x] == 1.0 for x, z in LAB_EAST)
    assert json.load(open(os.path.join(out, 'route1_height.json')))['cover'] == [[0.25] * len(ms['route1']['tiles'][0]) for _ in ms['route1']['tiles']]


def test_a_cell_outside_every_body_keeps_its_cube():
    ms = world_or_none()
    if ms is None:
        return
    fm, w = pallet_fm(ms)
    assert (0, 0) not in door_rule.drawn_body_cells(fm, ms)


def test_the_row_names_pallet():
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    row = json.load(open(os.path.join(root, 'a-building-body-firered-has-more-of-gets-no-cube.json'), encoding='utf-8'))
    assert row['at'] == '1.2.2' and row['areas'] == ['pallet']
