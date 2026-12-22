"""two-island-counter-bare: the Game Corner's counter is made by rule on FireRed's cells, not Let's Go's curved reception counter."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as R  # noqa: E402

PROTO = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..')


def test_two_islands_game_corner_counter_is_made_by_rule():
    with open(os.path.join(PROTO, 'rooms.json'), encoding='utf-8') as f:
        data = json.load(f)
    assert R.made_how(data, 'TwoIsland_JoyfulGameCorner', 'counter') == 'counter'
