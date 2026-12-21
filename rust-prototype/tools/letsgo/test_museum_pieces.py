"""G22 (Pewter Museum, the owner's Viridian-to-Pewter census): the ground floor's "stairs up" was a block of another building (t007r08 stairs_02#1,
2.5 wide x 2.94 high). Decided for the owner (12-21, "Pewter Museum"): a hand row for Museum 1F ONLY takes the building's own flight, which Let's
Go models in the upper floor's file (t003r0102 r0102_stairs_00: it descends 1.2 from the 2F floor; seen from 1F it is the same flight going up).
A hand-picked flight must go the kind's way AS PLACED, so the row turns it by the quarter that steps on from its low end; a way up stands on the
floor by its lowest step (0.17.2), which lifts it by its own 1.2. No other room has a row for it.
The first tests need no game file; the others make the room from your own Let's Go files (FIRERED_LETSGO_ROMFS).
usage: python -m pytest test_museum_pieces.py
"""
import json
import os
import struct
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

PROTO = os.path.normpath(os.path.join(HERE, '..', '..'))
ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
MUSEUM = 'PewterCity_Museum_1F'
FLIGHT = 't003r01/t003r0102_00:r0102_stairs_00'
needs_files = pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")


def load(name):
    with open(os.path.join(PROTO, name), encoding='utf-8') as f:
        return json.load(f)


def test_exactly_one_room_has_a_hand_row_for_the_other_floors_flight():
    rows = [r for r in load('rooms.json')['corrections'] if r.get('piece') == FLIGHT]
    assert [r['map'] for r in rows] == [MUSEUM], rows
    assert rows[0]['quarter'] == 3, rows[0]   # the quarter that steps on from the flight's low end (-x): a way up AS PLACED


@needs_files
def test_museum_ground_floor_stairs_up_is_the_buildings_own_flight_standing_on_the_floor(tmp_path):
    assert not rooms.ONLY
    row = next(r for r in load('rooms.json')['rooms'] if r['map'] == MUSEUM)
    run = rooms.RoomRun(ROMFS, str(tmp_path / 'out'), PROTO, str(tmp_path / 'work'))
    made = rooms.make_rooms(run, [row], log=lambda *a: None)
    piece = made['rooms'][MUSEUM]['pieces']['stairs up']
    assert FLIGHT in piece['source'] or 'r0102_stairs_00' in piece['source'], piece['source']
    b = open(os.path.join(str(tmp_path / 'out'), piece['path'][len('letsgo/'):]), 'rb').read()
    n = struct.unpack('<I', b[12:16])[0]
    j = json.loads(b[20:20 + n])
    ys = [a for a in j['accessors'] if a.get('type') == 'VEC3' and 'max' in a]
    lo = min(a['min'][1] for a in ys)
    hi = max(a['max'][1] for a in ys)
    assert abs(lo) < 0.05, ('stands on the floor by its lowest step', lo)
    assert 1.0 < hi < 1.4, ('the flight is its own 1.2 high', hi)


if __name__ == '__main__':
    sys.exit(pytest.main([__file__, '-q', '-p', 'no:cacheprovider']))
