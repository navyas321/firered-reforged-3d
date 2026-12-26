"""Trainer Tower and the Safari rest houses, one design (12-26): one maker for one FireRed thing. A thing a cell has is read from FireRed's
tile or behaviour by the makers; no hand row names a cell of these rooms."""
import json
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))


def test_no_hand_row_names_a_cell_of_the_tower_or_a_rest_house():
    with open(os.path.join(HERE, 'dress.json'), encoding='utf-8') as f:
        rows = json.load(f).get('furnished', {})
    assert not [name for name in rows if re.match(r'(trainer_tower|safari_\w+_rest_house)', name)]
