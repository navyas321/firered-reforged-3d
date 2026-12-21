"""lavender-tower (1.3.1): the Pokemon Tower's own doorway (node tower005_00_018, group 4) is in no door-node row of letsgo_kinds.json, so
world_fit.doors() found no drawn door in the Tower: FireRed's door (18, 6) had none to pair with (within PAIR_REACH, 8 cells: the doorway stands
4.7 cells north of it, the model's porch against FireRed's alcove), every group of the Tower went to `gone_parts` as a building without a door
(the front, inside the map, was cut; the back, outside it, stayed) and a stand-in house stood on the entry. The node is a door node now.

No game files: made-up parts.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as imp  # noqa: E402
import world_fit  # noqa: E402

WALL = 'bldg_pc_wall01_com'
FM = {'tiles': ['.' * 40] * 20}


def part(group, path, box, y=2.0):
    x0, x1, z0, z1 = box
    verts = [(x0, 0.0, z0), (x1, 0.0, z0), (x1, y, z1), (x0, y, z1)]
    return dict(group=group, first=0, path=path, mats=[WALL], verts=verts, centre=((x0 + x1) / 2, (z0 + z1) / 2))


def tower(dx=0.0):
    return [part(5, 'town005_00_obj/tower005_00/tower005_00_003', (15.9 + dx, 21.6 + dx, -2.9, 2.85)),
            part(8, 'town005_00_obj/tower005_00/body', (16.0 + dx, 21.5 + dx, -3.0, 2.0)),
            part(4, 'town005_00_obj/tower005_00/tower005_00_018', (18.2 + dx, 19.4 + dx, 0.5, 1.8)),
            part(6, 'town005_00_obj/tower005_00/tower005_00_002', (18.0 + dx, 19.5 + dx, 1.9, 1.9))]


ENTRY = dict(at=(18.0, 6.0), cells=[(18, 6)], kind='house', map='pokemon_tower_1f')


def fit(parts, entries):
    return world_fit.fit_moves(parts, FM, {}, 'lavender', log=lambda *a: None, entry_list=entries, limit=imp.PAIR_REACH)


def test_the_towers_own_doorway_is_paired_with_the_door_four_cells_south_and_the_tower_keeps_every_group():
    parts = tower()
    shift, rep = fit(parts, [ENTRY])
    assert [(d['node'], t) for d, t in rep['paired']] == [('tower005_00_018', (18.0, 6.0))], rep
    assert not rep['unmatched_tiles'] and not rep['buildings_without_door'] and not rep['gone_parts'], \
        "no stand-in house, no group of the Tower dropped (every triangle of it is kept)"
    moves = {p['group']: shift(p) for p in parts}
    assert len(set(moves.values())) == 1 and moves[5][1] > 4.0, moves       # the whole Tower moves south as one


