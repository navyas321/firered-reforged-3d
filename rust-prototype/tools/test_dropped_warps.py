"""The world import says which warps it left out (world-report.json). No warp of the game leads to a map that is not in it: `dropped_warps`
must be empty. The only warps FireRed has to a map the game does not hold are the link rooms upstairs in every Center (warp 1, cell 5,1, to the
Union Room and warp 2, cell 9,1, to the Trade Center, in each of the 19 Center 2F maps); this game has no link play, so the import deletes
those 38 on purpose, by name, and lists them as `deleted_link_warps`. A new door to a missing map fails here: build its map, or decide it
is not needed and put its target on the importer's LINK_ROOM_TARGETS list.
Run from rust-prototype after the importers: python -I tools/test_dropped_warps.py"""
import json
import os
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'letsgo'))
import game_data  # noqa: E402
world = json.loads(pathlib.Path(game_data.data_file('world.json', ROOT)).read_text(encoding='utf-8'))
report = json.loads(pathlib.Path(game_data.data_file('world-report.json', ROOT)).read_text(encoding='utf-8'))
CENTER_2F = ['viridian', 'pewter', 'route4', 'indigo', 'cerulean', 'vermilion', 'route10', 'lavender', 'celadon', 'fuchsia', 'saffron', 'cinnabar',
             'one_island', 'two_island', 'three_island', 'four_island', 'five_island', 'six_island', 'seven_island']
KNOWN = sorted((f'{c}_center_2f', at, 'MAP_UNION_ROOM' if at == [5, 1] else 'MAP_TRADE_CENTER') for c in CENTER_2F for at in ([5, 1], [9, 1]))


def test_no_warp_is_dropped_and_the_deleted_link_warps_are_the_known_list():
    assert report['dropped_warps'] == [], report['dropped_warps']
    got = sorted((w['map'], w['at'], w['dest_map']) for w in report['deleted_link_warps'])
    assert got == KNOWN, ([g for g in got if g not in KNOWN], [k for k in KNOWN if k not in got])
    assert len(KNOWN) == 38


def test_no_warp_in_the_world_points_at_a_map_that_is_not_imported():
    ids = {m['id'] for m in world['maps']}
    for m in world['maps']:
        assert all(w['map'] in ids for w in m['warps']), m['id']


def test_the_deleted_warp_cells_are_blocked_door_tiles_with_no_warp():
    maps = {m['id']: m for m in world['maps']}
    for w in report['deleted_link_warps']:
        m = maps[w['map']]
        x, y = w['at']
        assert m['tiles'][y][x] == 'X' and not any(v['at'] == w['at'] for v in m['warps']), w


if __name__ == '__main__':
    test_no_warp_is_dropped_and_the_deleted_link_warps_are_the_known_list()
    test_no_warp_in_the_world_points_at_a_map_that_is_not_imported()
    test_the_deleted_warp_cells_are_blocked_door_tiles_with_no_warp()
    print('ok')
