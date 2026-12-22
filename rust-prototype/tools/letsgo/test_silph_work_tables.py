"""BUG-0d2e0eb3: FireRed's white work tables of Silph Co. and the Rocket floors (the striped top, the clipboards on it) were named blinds and a notice on a wall,
so they stood as white blocks in the room's wall stripes."""
import json
import os

KINDS = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'room-kinds.json')


def test_the_work_tables_cells_are_office_desks():
    with open(KINDS, encoding='utf-8') as f:
        rows = json.load(f)['rows']
    kind = {i: r['kind'] for r in rows if r['tileset'] == 'secondary/silph_co' for i in r['ids']}
    assert {i: kind.get(i) for i in '2b8 2b9 2ba 397 398'.split()} == dict.fromkeys('2b8 2b9 2ba 397 398'.split(), 'office desk')
