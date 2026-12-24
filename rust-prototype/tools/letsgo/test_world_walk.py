"""2.0.0 wave 1's done-when (world/walk.py): the zones one comes to from the start by the walked cells, on made-up zones."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from world import walk  # noqa: E402


def zone(cells, doors=(), joins=()):
    return dict(cells=cells, width=len(cells[0]), height=len(cells), doors=list(doors), joins=list(joins))


def door(to, cells, arrive, n=0):
    return dict(id='d%d' % n, cells=cells, to=to, arrive=arrive)


def test_one_goes_by_walked_cells_doors_ledges_water_and_joins():
    zones = {'a': zone(['..#..', '..#..'], doors=[door('b', [[1, 1]], [0, 0])]),
             'b': zone(['...', 'vvv', '.~.'], doors=[], joins=[dict(to='c', offset=[0, 3])]),
             'c': zone(['~~~', '...'], joins=[dict(to='b', offset=[0, -3])])}
    seen = walk.walk(zones, 'a', [0, 0])
    assert (3, 0) not in seen['a'], 'beyond the wall'
    assert (0, 2) in seen['b'] and (1, 2) in seen['b'] and (2, 1) in seen['c']


def test_a_ledge_is_jumped_one_way_only():
    zones = {'b': zone(['...', 'vvv', '...'])}
    assert (0, 0) not in walk.walk(zones, 'b', [0, 2])['b'] and (0, 2) in walk.walk(zones, 'b', [0, 0])['b']


def test_a_zone_not_come_to_is_named_with_its_cause_and_the_known_ones_apart():
    zones = {'a': zone(['.#.'], doors=[door('b', [[2, 0]], [0, 0])]),
             'b': zone(['..'], doors=[door('c', [[0, 0]], [0, 0], 1)]),
             'c': zone(['..']), 'gogo_park01': zone(['..'])}
    known, other = walk.report(zones, 'a', [0, 0])
    assert other == ['b: one is in a but does not come to its door d0', 'c: its ways in start in zones not come to: b']
    assert [k.split(':')[0] for k in known] == ['gogo_park01']


def test_a_zone_one_cannot_leave_is_a_fault_unless_it_is_known():
    zones = {'a': zone(['...'], doors=[door('t010champ07', [[2, 0]], [0, 0]), door('b', [[1, 0]], [0, 0], 1)]),
             't010champ07': zone(['..']), 'b': zone(['..'])}
    known, other = walk.report(zones, 'a', [0, 0])
    assert other == ['b: no way out of it'] and [k.split(':')[0] for k in known] == ['t010champ07']
