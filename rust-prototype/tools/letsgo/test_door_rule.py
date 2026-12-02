"""BL-3282, BL-3283: door_rule.py (the importer's copy of the game's door rule) gives the cells the game's tests pin:
Route 2's north gate is a doorway four cells wide in an eight-wide building (its rows 13 to 18), and no cell of it is a tree's.
Reads FireRed's world.json (data/world.json, or FIRERED_WORLD_JSON); skipped without it.
usage: python test_door_rule.py   (or pytest)
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import door_rule  # noqa: E402

WORLD = os.environ.get('FIRERED_WORLD_JSON') or os.path.join(HERE, '..', '..', 'data', 'world.json')


def maps():
    if not os.path.exists(WORLD):
        return None
    return {m['id']: m for m in json.load(open(WORLD, encoding='utf-8'))['maps']}


def test_route_2_north_gate():
    ms = maps()
    if ms is None:
        print('skipped: no world.json')
        return
    fm = ms['route2']
    indoor = lambda mid: ms[mid]['indoor']
    extra = door_rule.doorway_cells(fm, fm['warps'], indoor)
    assert {c for c, _ in extra if c[1] == 13} == {(4, 13), (7, 13)}
    into = door_rule.way_in(fm, (5, 13))
    assert into == (0, 1)
    body = door_rule.building_body(fm, [(4, 13), (5, 13), (6, 13), (7, 13)], into)
    assert {(2, 13), (3, 13), (8, 13), (9, 13), (5, 14), (5, 18)} <= body
    assert all(2 <= x <= 10 and 13 <= z <= 18 for x, z in body)
    assert not any(fm['cells'][z * 24 + x] & 0x3ff in fm['tree_metatiles'] for x, z in body)
    assert door_rule.kit_body_cells(fm, ms, [[5.5, 13.0]]) == body


if __name__ == '__main__':
    test_route_2_north_gate()
    print('ok')
