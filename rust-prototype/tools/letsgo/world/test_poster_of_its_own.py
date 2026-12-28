"""Viridian Mart: Let's Go's own posters are parts named `pic`. FireRed's poster was stood a second time, over the goods of the shelf,
the room's walls having no place left for it (BUG-893e1a13)."""
from . import made_furniture


def test_a_room_with_its_own_posters_is_given_no_second():
    zone = {'furniture': [{'name': 't002fs01_00_obj/pic', 'cells': [[4, 3], [5, 3]], 'at': [4.5, 1.78, 3.0]}]}
    assert made_furniture.lacking([{'cell': [9, 3], 'behavior': 0x98}], zone) == []
    assert made_furniture.lacking([{'cell': [9, 3], 'behavior': 0x98}], {'furniture': []}) == [((9, 3), 0x98)]
