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


# ---- counter: a tray sheet and its shadow quad are no part of a counter (G22; decided for the owner 12-21) ----
SHEETED = ['PewterCity_Museum_1F', 'CeladonCity_DepartmentStore_2F', 'CeladonCity_DepartmentStore_4F', 'UndergroundPath_NorthEntrance',
           'UndergroundPath_SouthEntrance', 'UndergroundPath_EastEntrance', 'UndergroundPath_WestEntrance']
# Read from every counter piece the 1.2.1 rooms shipped (160 files): these 7 carry a trayset sheet AND its _shadow quad over the counter top;
# Celadon 1F carries a small tray sheet alone; Fuchsia's Warden's House (a poster's shadow) and Indigo's 2F (the counter's own shadowed top) are
# counter bodies. Those three keep every material.
KEPT = {'CeladonCity_DepartmentStore_1F': 'trayset01', 'FuchsiaCity_WardensHouse': 'poster01', 'IndigoPlateau_PokemonCenter_2F': 'counter11'}


def test_a_tray_sheet_is_dropped_only_with_its_shadow_quad():
    names = {0: 'counter02_t007r05', 1: 'trayset01_t007r05', 2: 'trayset01_t007r05_shadow', 3: 'poster01_t003r01', 4: 'poster01_t003r01_shadow',
             5: 'counter11_t010champ', 6: 'counter11_t010champ_shadow'}
    tris = [(m, (0, 1, 2), None, None) for m in names]
    kept = [t[0] for t in rooms.without_tray_sheets(tris, lambda m: names[m])]
    assert kept == [0, 3, 4, 5, 6], kept
    lone = [(1, (0, 1, 2), None, None), (0, (0, 1, 2), None, None)]
    assert rooms.without_tray_sheets(lone, lambda m: names[m]) == lone   # a small tray with no shadow quad stays (Celadon 1F)


def counter_materials(out, piece):
    b = open(os.path.join(out, piece['path'][len('letsgo/'):]), 'rb').read()
    n = struct.unpack('<I', b[12:16])[0]
    j = json.loads(b[20:20 + n])
    return {j['materials'][p['material']].get('name', '') for me in j['meshes'] for p in me['primitives']}


@needs_files
def test_only_the_seven_rooms_with_a_tray_sheet_and_shadow_quad_lose_them(tmp_path):
    assert not rooms.ONLY
    all_rows = {r['map']: r for r in load('rooms.json')['rooms']}
    maps = SHEETED + sorted(KEPT)
    run = rooms.RoomRun(ROMFS, str(tmp_path / 'out'), PROTO, str(tmp_path / 'work'))
    made = rooms.make_rooms(run, [all_rows[m] for m in maps], log=lambda *a: None)
    for m in maps:
        pieces = {k: v for k, v in made['rooms'][m]['pieces'].items() if k.startswith('counter')}
        assert pieces, m
        for k, piece in pieces.items():
            mats = counter_materials(str(tmp_path / 'out'), piece)
            if m in SHEETED:
                assert not [x for x in mats if 'tray' in x], (m, k, mats)
            else:
                assert any(x.startswith(KEPT[m]) for x in mats), (m, k, mats)


def test_the_chair_has_a_hand_row_for_the_museum_only():
    rows = [r for r in load('rooms.json')['corrections'] if r.get('piece', '').endswith(':bm_chair08_1#lumps0')]
    assert [(r['map'], r['quarter']) for r in rows] == [(MUSEUM, 1)], rows


@needs_files
def test_museum_chair_faces_south_its_back_to_the_north(tmp_path):
    import numpy as np
    assert not rooms.ONLY
    row = next(r for r in load('rooms.json')['rooms'] if r['map'] == MUSEUM)
    run = rooms.RoomRun(ROMFS, str(tmp_path / 'out'), PROTO, str(tmp_path / 'work'))
    made = rooms.make_rooms(run, [row], log=lambda *a: None)
    piece = made['rooms'][MUSEUM]['pieces']['chair']
    b = open(os.path.join(str(tmp_path / 'out'), piece['path'][len('letsgo/'):]), 'rb').read()
    n = struct.unpack('<I', b[12:16])[0]
    j = json.loads(b[20:20 + n])
    pts = []
    for me in j['meshes']:
        for p in me['primitives']:
            a = j['accessors'][p['attributes']['POSITION']]
            bv = j['bufferViews'][a['bufferView']]
            pts.append(np.frombuffer(b[20 + n + 8:], dtype='<f4', count=a['count'] * 3, offset=bv.get('byteOffset', 0) + a.get('byteOffset', 0)).reshape(-1, 3))
    P = np.vstack(pts)
    back, seat = P[P[:, 1] > 0.6], P[(P[:, 1] > 0.2) & (P[:, 1] < 0.43)]
    assert back[:, 2].mean() < seat[:, 2].mean() - 0.1, (back[:, 2].mean(), seat[:, 2].mean())   # +z is south: the back is north of the seat


if __name__ == '__main__':
    sys.exit(pytest.main([__file__, '-q', '-p', 'no:cacheprovider']))


class _Cols:
    """A stub of the importer's Columns: positions in column 0, `moved` makes a copy with other ones."""
    def __init__(self, pos):
        self.pos = pos

    def __getitem__(self, k):
        return self.pos

    def moved(self, pos):
        return _Cols(pos)


def test_a_counters_flap_a_hair_over_its_top_is_lifted_to_one_level():
    # BUG-00b2c402: Indigo's counter has 88 triangles at 0.646 and 40 flaps at 0.688 (cells), a second sheet over the top. Units of 100 to a cell: the top at 64.6, a flap at 68.8
    # (0.042 over, under FLAT_TOP_BAND 0.05) and a front panel standing up (not an up-facing triangle).
    pos = [(0, 64.6, 0), (100, 64.6, 0), (0, 64.6, 100), (200, 68.8, 0), (300, 68.8, 0), (200, 68.8, 100), (0, 0, 0), (100, 0, 0), (0, 64.6, 0)]
    cols = _Cols(pos)
    tris = [(0, (0, 2, 1), cols, None), (0, (3, 5, 4), cols, None), (0, (6, 7, 8), cols, None)]
    out = rooms.flat_counter_top(tris, 100.0)
    ys = sorted({round(out[0][2][0][v][1], 2) for v in (0, 1, 2)} | {round(out[1][2][0][v][1], 2) for v in (3, 4, 5)})
    assert ys == [68.8], ys    # the 0.646 layer is lifted under the flap: one level
    assert [t[1] for t in out] == [t[1] for t in tris]
    assert pos[0][1] == 64.6, 'the source columns are not changed'


def test_a_real_step_in_a_counters_top_is_left_and_a_flat_one_is_untouched():
    cols = _Cols([(0, 64.6, 0), (100, 64.6, 0), (0, 64.6, 100), (200, 80.0, 0), (300, 80.0, 0), (200, 80.0, 100)])
    tris = [(0, (0, 2, 1), cols, None), (0, (3, 5, 4), cols, None)]
    assert rooms.flat_counter_top(tris, 100.0) is tris, 'a step of 0.15 is a raised part, not a flap'
    flat = [(0, (0, 2, 1), cols, None)]
    assert rooms.flat_counter_top(flat, 100.0) is flat
