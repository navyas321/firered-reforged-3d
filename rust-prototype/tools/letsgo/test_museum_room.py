"""Pewter Museum 1F, the room made to its end from Let's Go's files (card pewter-museum-1f): the reception counter is one piece over its group, not one
whole U squeezed into each rectangle of it (a torn counter), and a glass case is never crushed into a row of stumps (a dark lump).
Needs Let's Go's files (FIRERED_LETSGO_ROMFS); skips without them. usage: python -m pytest test_museum_room.py"""
import json
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
pytestmark = pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="needs Let's Go's files (FIRERED_LETSGO_ROMFS)")
NAME = 'PewterCity_Museum_1F'


@pytest.fixture(scope='module')
def pieces(tmp_path_factory):
    out = str(tmp_path_factory.mktemp('out'))
    env = dict(os.environ)
    old = rooms.ONLY
    rooms.ONLY = {NAME}
    os.environ['FR3D_IMPORT_WORKERS'] = '1'
    try:
        rooms.import_rooms(ROMFS, out)
    finally:
        rooms.ONLY = old
        os.environ.clear()
        os.environ.update(env)
    with open(os.path.join(out, 'rooms', 'rooms.json'), encoding='utf-8') as f:
        return json.load(f)['rooms'][NAME]['pieces']


def test_the_reception_counter_is_one_piece_over_its_group(pieces):
    counter = pieces['counter']
    assert counter.get('whole') and not counter.get('repeat'), {k: counter.get(k) for k in ('whole', 'repeat', 'counted', 'worst')}
    assert counter['squeeze'] == [0.679, 1.0], "as the releases laid it"


def test_a_glass_case_lies_along_its_cells_and_is_not_crushed(pieces):
    case = pieces['display case']
    assert case['worst'] >= 0.5 and min(case['counted']) >= 0.5, {k: case.get(k) for k in ('size', 'want', 'counted', 'worst', 'repeat')}
    assert case['size'][2] > case['size'][0], 'turned: its long side runs along the four cells it faces across'
