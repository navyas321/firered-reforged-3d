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


def test_the_places_seen_wrong_stand_a_big_tree():
    """BUG-18fb0872, batch 6: rock lumps, a hedge and small bushes in East at (13, 18) and (42, 11) and North at (20, 6). (cells of the trees there, their crowns)"""
    by = {m['id']: m for m in safari()}
    for mid, xs, zs, crowns in (('safari_zone_east', range(9, 12), range(13, 20), [(10, 14), (10, 16), (10, 18)]),
                                ('safari_zone_east', range(45, 47), range(6, 13), [(46, 7), (46, 9), (46, 11)]),
                                ('safari_zone_north', range(16, 24), range(1, 5), [(16, 2), (19, 2), (22, 2)])):
        fm = by[mid]
        planted = [a for a, _ in area_rules.big_trees(fm)]
        assert all(c in planted for c in crowns), (mid, crowns, planted)
        for x in xs:
            for z in zs:
                assert (x, z) in area_rules.big_tree_cells(fm) and area_rules.fill_kind(fm, x, z) == 'tree', (mid, x, z)
