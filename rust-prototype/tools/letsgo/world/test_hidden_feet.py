import json
import os

import numpy as np

import hidden_feet

VIEWS = json.load(open(os.path.join(os.path.dirname(__file__), 'dress.json'), encoding='utf-8'))['views']


def wall(z, x0=0.0, x1=3.0, high=2.0):
    a, b, c, d = (x0, 0, z), (x1, 0, z), (x1, high, z), (x0, high, z)
    return [('wall01', np.array([[a, b, c], [a, c, d]], float))]


def test_a_cell_in_a_wall_that_hides_him_is_shut():
    zone = {'cells': ['...', '...', '...'], 'middle_shut': [[1, 0], [1, 1]], 'doors': [], 'spots': []}
    rows, shut = hidden_feet.cells(zone, [{'firered': 'x_house1'}], wall(2.0), VIEWS)
    assert shut == [(1, 1)] and rows == ['...', '.#.', '...']      # (1,0) is seen over the wall; (0,1) is in no collision


def test_a_named_cell_and_a_way_stay():
    zone = {'cells': ['###', '...', '###'], 'middle_shut': [[1, 1]], 'doors': [], 'spots': []}
    assert hidden_feet.cells(zone, [{'firered': 'x_house1'}], wall(2.0), VIEWS)[1] == []      # the only way
    zone = {'cells': ['...', '...', '...'], 'middle_shut': [[1, 1]], 'doors': [], 'spots': []}
    assert hidden_feet.cells(zone, [{'firered': 'x_house1', 'cells': {'npc:1': [1, 1]}}], wall(2.0), VIEWS)[1] == []


def test_a_hidden_cell_in_a_gate_s_doorway_is_shut_like_any_other():
    """A cell is never kept walked because it is the way round a shut gate (D-1962): the gate shuts its whole doorway."""
    zone = {'cells': ['...', '...', '...'], 'middle_shut': [[1, 1]], 'doors': [], 'spots': []}
    gate = {'cells': [[0, 1], [2, 1]], 'opens': [{'flag': 620, 'set': True}]}
    assert hidden_feet.cells(zone, [{'firered': 'x_house1', 'gates': [gate]}], wall(2.0), VIEWS)[1] == [(1, 1)]
