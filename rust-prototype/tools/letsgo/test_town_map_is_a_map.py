"""ROOMS row 7 (D-1411): FireRed's town map is one framed world map. A house's small pictures are not it: the kind asks for a part named a map, and where the room's own
model holds none, for the Pokemon Center's framed map."""
import json
import os

PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def test_the_town_map_is_never_a_picture():
    with open(os.path.join(PROTO, 'room-kinds.json'), encoding='utf-8') as f:
        kind = json.load(f)['kinds']['town map']
    assert kind['letsgo'] == ['map']
    assert kind['named'] == ['t002pc01/t002pc01_00:com_pc_map_01']
