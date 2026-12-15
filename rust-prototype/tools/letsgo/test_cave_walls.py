"""S-15, D-260 in a cave (BUG-fba48c15): a cave's rock cell with a side one walks up to that nothing drawn shows is listed in
<map>_walls.json, as on every other map, so the game stands its filler there. Caves were left out ("their released look"):
0.20.5's Mt. Moon B2F, Rock Tunnel 1F and Victory Road 2F had 121 such cells and no file.

No game files: a made-up cave and an import folder with no scenes.
"""
import json
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))
import import_letsgo_field as imp  # noqa: E402


def cave(rows):
    w = len(rows[0])
    return {'id': 'cave_a', 'tiles': rows, 'map_type': 'MAP_TYPE_UNDERGROUND', 'cells': [0] * (w * len(rows)), 'behaviors': [0] * (w * len(rows)),
            'signs': [], 'props': [], 'warps': [], 'fence_metatiles': []}


def written(fm, entry):
    out = tempfile.mkdtemp()
    json.dump({'cave_a': dict(entry, scenes=[], heights='letsgo/cave_a_height.json')}, open(os.path.join(out, 'scenery.json'), 'w'))
    json.dump(dict(res=1, grid=[[0.0] * (len(fm['tiles'][0]) + 1) for _ in range(len(fm['tiles']) + 1)]), open(os.path.join(out, 'cave_a_height.json'), 'w'))
    kept = imp.world
    imp.world = lambda: {'cave_a': fm}
    try:
        imp.write_walls(out, ['cave_a'], log=lambda line: None)
    finally:
        imp.world = kept
    path = os.path.join(out, 'cave_a_walls.json')
    return json.load(open(path, encoding='utf-8'))['cells'] if os.path.exists(path) else None


def test_a_caves_bare_rock_side_is_listed_for_the_games_filler():
    # Row 0 is rock, row 1 the cave floor: the south side of each rock cell is met from the floor and nothing is drawn there.
    fm = cave(['XXX', '...'])
    assert written(fm, {'cave': True}) == [[0, 0], [1, 0], [2, 0]], 'a cave writes its walls file as any map does'
    assert written(fm, {}) == [[0, 0], [1, 0], [2, 0]], 'by its map type, whether or not the area is a cave model'


def test_a_cave_with_no_bare_side_lists_none():
    assert written(cave(['XXX', 'XXX']), {'cave': True}) == []
