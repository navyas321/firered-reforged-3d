"""The cell a thing of FireRed's is faced from is never shut for hiding him: the painting of a house and the sign of the Warden's room lie in
a wall, and the one walked cell before each was shut after the layers were written (R15: nothing of FireRed's is dropped)."""
import hidden_feet
from test_hidden_feet import VIEWS, wall


def _shut(layer):
    zone = {'cells': ['###', '...', '...'], 'middle_shut': [[1, 1]], 'doors': [], 'spots': []}
    return hidden_feet.cells(zone, [dict(layer, firered='x_house1')], wall(2.0), VIEWS)[1]


def test_the_cell_a_sign_or_an_act_is_faced_from_stays_walked():
    assert _shut({}) == [(1, 1)]      # nothing to face: shut as ever
    assert _shut({'cells': {'sign:6,4': [1, 0]}}) == []
    assert _shut({'acts': [{'cell': [1, 0], 'behavior': 0x94}]}) == []
    assert _shut({'acts': [{'cell': [1, 0], 'behavior': 0x86}]}) == []      # a television: from the south alone
    assert _shut({'cells': {'trigger:1,0': [1, 0]}}) == [(1, 1)]      # stood on, not faced
