"""One talked to across a counter keeps the cell he is talked to from (BUG-5e1a7b85's reach red, CELADON RESTAURANT): nobody walks beside its
cook, FireRed's counter is in front of him, and the cell two off was shut for hiding who stands on it."""
import numpy as np

import hidden_feet
from test_hidden_feet import VIEWS, wall


def test_the_cell_two_off_of_one_nobody_walks_beside_stays():
    zone = {'cells': ['###', '###', '...', '...'], 'middle_shut': [[1, 2]], 'doors': [], 'spots': []}
    layers = [{'firered': 'x_house1', 'cells': {'npc:1': [1, 0]}}]
    assert hidden_feet.cells(zone, layers, wall(3.0), VIEWS)[1] == []


def test_one_somebody_walks_beside_asks_nothing_two_off():
    zone = {'cells': ['###', '...', '...', '...'], 'middle_shut': [[1, 2]], 'doors': [], 'spots': []}
    layers = [{'firered': 'x_house1', 'cells': {'npc:1': [1, 0]}}]
    assert hidden_feet.cells(zone, layers, wall(3.0), VIEWS)[1] == [(1, 2)]
