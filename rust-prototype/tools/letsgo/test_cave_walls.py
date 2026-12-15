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


def test_a_warps_way_out_is_no_wall():
    import wall_faces
    # A cave's exit: the player walks down onto a south arrow warp (MB_SOUTH_ARROW_WARP, 0x65) and leaves by the rock cell under it
    # (Rock Tunnel 1F (18, 37) and (18, 38)). That side is the exit's opening; the rock beside it is still rock.
    m = {'tiles': ['...', 'XXX'], 'behaviors': [0, 0x65, 0, 0, 0, 0]}
    assert wall_faces.bare_cells(m, set()) == [(0, 1), (2, 1)]
    assert wall_faces.exit_cell(m, 1, 1) and not wall_faces.exit_cell(m, 0, 1)
    assert wall_faces.bare_cells(dict(m, behaviors=[0, 0x64, 0, 0, 0, 0]), set()) == [(0, 1), (1, 1), (2, 1)], 'an arrow pointing away'
    assert wall_faces.bare_cells(dict(m, behaviors=[0] * 6), set()) == [(0, 1), (1, 1), (2, 1)]
    # A cave door (MB_CAVE_DOOR, 0x60) is cut into the rock beside it (the Lost Cave's rooms).
    assert wall_faces.bare_cells({'tiles': ['X', '.'], 'behaviors': [0, 0x60]}, set()) == []
    assert wall_faces.bare_cells({'tiles': ['X', '.']}, set()) == [(0, 0)], 'a map without behaviours: every side as before'


def test_a_caves_exit_is_not_listed_with_its_walls():
    fm = cave(['XXX', '...'])
    fm['behaviors'][4] = 0x64     # (1, 1) is a north arrow warp into (1, 0)
    assert written(fm, {'cave': True}) == [[0, 0], [2, 0]]
