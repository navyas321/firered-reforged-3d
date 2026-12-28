"""LORELEI's house, Three Island's and Seven Island's: FireRed draws one red-brown wooden chair at their tables. We seated Bill's blue
office chair there (BUG-5e1a7b85, seen 12-28)."""
import json
import os

with open(os.path.join(os.path.dirname(__file__), 'dress.json'), encoding='utf-8') as f:
    ROWS = json.load(f)['furnished']


def test_a_house_table_has_lets_go_s_wooden_chairs_facing_it():
    for room in ('four_island_lorelei_house', 'three_island_house1', 'seven_island_house_room1'):
        table = next(r for r in ROWS[room] if r.get('part') == 'bm_table03' and r['cells'][0] == 5)
        seats = [r for r in ROWS[room] if 'chair' in str(r.get('part'))]
        assert seats, room
        for r in seats:      # Let's Go's t002r0201: _4 has its back to the west (it faces east), _1 to the east
            want = 'bm_chair02_4' if r['cells'][0] < table['cells'][0] else 'bm_chair02_1'
            assert (r['from'], r['part']) == ('t002r0201', want), (room, r)
