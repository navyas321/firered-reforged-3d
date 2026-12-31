"""An escalator is its steps and banisters, never the shaft's box alone, which stands as a tall black slab in the room (BUG-5e1a7c7c)."""
import json
import os

import make_zone

HERE = os.path.dirname(os.path.abspath(__file__))
# Let's Go's lobby stair group (t007r0801): 001 the steps, 003 the banisters, 002 the shaft's walls alone.
BONES = [{'name': 'base', 'parent': -1}, {'name': 'stairs_01_02', 'parent': 0}] + [{'name': 'stairs_01_02_00%d' % n, 'parent': 1} for n in (1, 2, 3)]
MODEL = {'bones': BONES, 'groups': [{'bone': i} for i in (2, 3, 4)]}


def _rows():
    with open(os.path.join(HERE, 'dress.json'), encoding='utf-8') as f:
        for rows in json.load(f)['furnished'].values():
            yield from (() if isinstance(rows, str) else rows)
    yield from (e[2] for rows in make_zone.made_tiled.SETS.values() for e in rows if isinstance(e[2], dict))


def test_every_stair_up_is_its_steps_and_banisters_without_the_shaft():
    words = {str(r['part']) for r in _rows() if 'stairs_01_02' in str(r.get('part'))}
    assert words
    for word in words:
        got = {BONES[g['bone']]['name'][-3:] for g in make_zone.made_furniture.part_of(MODEL, word)['groups']}
        assert got == {'001', '003'}, word
