"""Nobody stands in a piece of furniture (card mansion-b1f-bed-foot): a walked cell whose middle Let's Go's collision holds, and over
whose middle a drawn thing lies at the body's height, is shut, though the camera still sees him (the foot of a bed in POKEMON
MANSION's cellar stood round RED's legs)."""
import json
import os

import numpy as np

import hidden_feet

VIEWS = json.load(open(os.path.join(os.path.dirname(__file__), 'dress.json'), encoding='utf-8'))['views']


def bed(end, x0=0.6, x1=2.4, high=0.5):
    """A bed from the room's far side up to `end`: its top and its foot."""
    top = [(x0, high, 0.0), (x1, high, 0.0), (x1, high, end), (x0, high, end)]
    foot = [(x0, 0.0, end), (x1, 0.0, end), (x1, high, end), (x0, high, end)]
    return [('bed01', np.array([[a, b, c] for a, b, c in (q[:3] for q in (top, foot))] + [[q[0], q[2], q[3]] for q in (top, foot)], float))]


def zone(shut):
    return {'cells': ['###', '...', '...'], 'middle_shut': shut, 'doors': [], 'spots': []}


def test_a_cell_the_foot_of_a_bed_stands_in_is_shut():
    rows, shut = hidden_feet.cells(zone([[1, 1]]), [{'firered': 'x_house1'}], bed(1.38), VIEWS)
    assert shut == [(1, 1)] and rows == ['###', '.#.', '...'], 'the bed reaches 0.12 from the cell middle: he would stand in it'


def test_a_bed_that_ends_short_of_the_body_leaves_the_cell():
    assert hidden_feet.cells(zone([[1, 1]]), [{'firered': 'x_house1'}], bed(1.2), VIEWS)[1] == []


def test_a_cell_the_collision_does_not_hold_is_not_asked():
    assert hidden_feet.cells(zone([]), [{'firered': 'x_house1'}], bed(1.38), VIEWS)[1] == []


def test_a_cell_that_is_the_only_way_past_is_never_shut():
    z = dict(zone([[1, 1]]), cells=['###', '...', '###'])
    assert hidden_feet.cells(z, [{'firered': 'x_house1'}], bed(1.38), VIEWS)[1] == [], 'shut, the row would fall apart'


def test_a_layer_s_own_wall_counts_as_no_way_round():
    """The trees' cells of CELADON GYM: the way round through a cell a layer walls is none, so the cell stays (the leader was cut off)."""
    z = dict(zone([[1, 1]]), cells=['###', '...', '...'])
    layer = {'firered': 'x_house1', 'blocked': [{'cell': [1, 2], 'what': 'wall'}]}
    assert hidden_feet.cells(z, [layer], bed(1.38), VIEWS)[1] == []
    assert hidden_feet.cells(z, [{'firered': 'x_house1'}], bed(1.38), VIEWS)[1] == [(1, 1)]
