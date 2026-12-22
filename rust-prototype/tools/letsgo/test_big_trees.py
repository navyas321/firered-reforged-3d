"""safari-hill-lumps-133: one big tree for each FireRed draws in the Safari Zone, its trunk on a blocked cell, its crown never under 2 tiles over a walked one (that part: test_stand_steps.py)."""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

import area_rules  # noqa: E402
import game_data  # noqa: E402


def safari():
    with open(game_data.data_file('world.json', PROTO), encoding='utf-8') as f:
        world = json.load(f)['maps']
    return [m for m in (world.values() if isinstance(world, dict) else world) if m['id'].startswith('safari_zone') and area_rules.big_tree_cells(m)]


def test_every_safari_map_stands_one_tree_a_crown_on_no_walked_cell():
    maps = safari()
    assert len(maps) == 4
    for fm in maps:
        w = len(fm['tiles'][0])
        crowns = [(x, z) for x, z in area_rules.big_tree_cells(fm) if fm['cells'][z * w + x] & 0x3ff == 766]
        trees = area_rules.big_trees(fm)
        assert sorted(a for a, _ in trees) == sorted(crowns) and crowns, fm['id']
        for (x, z), trunk in trees:
            assert trunk in ((x, z), (x, z + 1)) and not area_rules.walkable(fm, *trunk), (fm['id'], trunk)
        for x, z in area_rules.big_tree_cells(fm):
            assert area_rules.fill_kind(fm, x, z) == 'tree', (fm['id'], x, z)      # 772 and 780 stood rocks
