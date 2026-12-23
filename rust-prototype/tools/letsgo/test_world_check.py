"""2.0.0 wave 1: the check over a made world (world/check.py): every door's two ends exist, every zone can be entered and left, and
what can be reached from the start; on made-up zones."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from world import check  # noqa: E402


def zone(cells, origin=(0, 0), doors=(), joins=()):
    return dict(cells=cells, origin=list(origin), width=len(cells[0]), height=len(cells), doors=list(doors), joins=list(joins))


def door(to, cells, arrive, n=0):
    return dict(id='d%d' % n, cells=cells, to=to, arrive=arrive)


def good():
    return {'town': zone(['...', '...'], doors=[door('house', [[0, 0]], [1, 1])], joins=[dict(to='road', offset=[0, -2])]),
            'road': zone(['...', '...'], origin=(0, -2), joins=[dict(to='town', offset=[0, 2])]),
            'house': zone(['...', '...'], doors=[door('town', [[1, 1]], [0, 0])])}


def test_a_sound_world_has_nothing_to_say():
    assert check.faults(good(), 'house') == []


def test_a_door_whose_end_is_not_there_or_not_walked_is_named():
    zones = good()
    zones['town']['doors'] = [door('nowhere', [[0, 0]], [0, 0]), door('house', [[9, 0]], [1, 1], 1), door('house', [[0, 0]], [5, 5], 2)]
    assert check.faults(zones, 'house') == ['d0: leads to nowhere, which is not a zone', 'd1: its cell [9, 0] is not walked in town',
                                            'd2: it arrives on [5, 5], not walked in house', 'house: no way in']


def test_a_zone_one_cannot_leave_or_come_to_is_named():
    zones = good()
    zones['house']['doors'] = []
    zones['cellar'] = zone(['..'])
    out = check.faults(zones, 'town')
    assert out == ['cellar: no way in', 'cellar: no way out', 'house: no way out']


def test_a_join_nobody_can_walk_over_is_no_way():
    zones = good()
    zones['road']['cells'] = ['...', '###']
    assert check.faults(zones, 'town') == ['road: no way in', 'road: no way out']


def test_what_cannot_be_reached_from_the_start_is_said_once():
    zones = good()
    zones['a'] = zone(['..'], doors=[door('b', [[0, 0]], [0, 0])])
    zones['b'] = zone(['..'], doors=[door('a', [[0, 0]], [0, 0])])
    assert check.faults(zones, 'town') == ['not reached from town: a, b']


def test_the_tool_reads_a_made_folder(tmp_path):
    os.makedirs(tmp_path / 'zones')
    zones = good()
    for name, z in zones.items():
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(z))
    (tmp_path / 'index.json').write_text(json.dumps(dict(zones=list(zones), start=dict(zone='house', cell=[0, 0]))))
    assert check.main([str(tmp_path)]) == 0
    zones['house']['doors'] = []
    (tmp_path / 'zones' / 'house.json').write_text(json.dumps(zones['house']))
    assert check.main([str(tmp_path)]) == 1


def test_a_sea_join_is_a_way_since_water_is_surfed():
    zones = good()
    zones['road']['cells'] = ['~~~', '~~~']
    assert check.faults(zones, 'house') == []


def test_a_cell_is_in_one_zone_of_an_area_and_a_join_is_listed_from_both_sides():
    def outdoor(cells, origin, joins):
        return dict(zone(cells, origin, joins=joins), area='a', source=dict(pack='a/x'))

    zones = {'w': outdoor(['..  '], (0, 0), [dict(to='e', offset=[2, 0])]), 'e': outdoor(['..'], (2, 0), [dict(to='w', offset=[-2, 0])])}
    assert check.shared(zones) == []
    zones['e']['origin'] = [1, 0]
    zones['w']['joins'] = [dict(to='e', offset=[1, 0])]
    zones['e']['joins'] = []
    assert check.shared(zones) == ['e and w: 1 cells are not blank in both', 'w: its join to e is not listed the same way back']
    rooms = {n: dict(z, source=dict(room='a/x'), joins=[]) for n, z in zones.items()}
    assert check.shared(rooms) == []
