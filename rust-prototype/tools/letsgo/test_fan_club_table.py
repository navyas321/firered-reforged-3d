"""fan-club-table-dark-block: the middle column of the Fan Club's long table is table, not wall."""
import json
import os

PROTO = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..')


def test_the_long_tables_middle_is_table():
    with open(os.path.join(PROTO, 'room-kinds.json'), encoding='utf-8') as f:
        rows = json.load(f)['rows']
    held = {(r['tileset'], i): r['kind'] for r in rows for i in r['ids']}
    for i in ('29d', '29e', '29f', '2a5', '2a6', '2a7'):
        assert held[('secondary/fan_club_daycare', i)] == 'table', i
