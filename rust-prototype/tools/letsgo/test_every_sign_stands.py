"""R15: a FireRed sign outdoors is not taken away by a house or a tree that reaches over its cell.
usage: python -m pytest test_every_sign_stands.py"""
import json
import os

import pytest

import area_rules
import game_data

HERE = os.path.dirname(os.path.abspath(__file__))


def test_every_sign_of_every_map_that_something_covers_is_opened():
    path = game_data.data_file('world.json', os.path.join(HERE, '..', '..'))
    if not os.path.exists(path):
        pytest.skip('no world.json made here')
    seen = 0
    for m in json.load(open(path, encoding='utf-8'))['maps']:
        if m.get('indoor') or not m.get('signs'):
            continue
        w, h = len(m['tiles'][0]), len(m['tiles'])
        covered = [[1.0] * w for _ in range(h)]
        for x, z in area_rules.signs_without_a_board(m, covered, set()):
            seen += 1
            assert area_rules.signs_without_a_board(m, covered, {(x, z)}).count((x, z)) == 0
            assert area_rules.signs_without_a_board(m, [[0.0] * w for _ in range(h)], set()) == [], 'an uncovered sign already stands'
    assert seen > 50, seen
