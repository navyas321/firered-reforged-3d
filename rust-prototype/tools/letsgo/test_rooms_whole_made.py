#!/usr/bin/env python3
"""The made rooms (design ROOMS-WHOLE-1222, T3): read from the rooms.json of a made `letsgo` folder named in FR3D_MADE_ROOMS; skipped without one.

e: every thing taken is whole. g: every plan piece has a piece or a fill of its own kind. h: no released pin of another building's stands where
the room has its own.
"""
import json
import os

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.join(HERE, '..', '..')


def parts_lacking(entry):
    return [(kind, v['want'], v['whole_tris']) for kind, p in entry.get('pieces', {}).items() for v in p.get('fitted', [])
            if 'whole_tris' in v and v['whole_tris'][0] < v['whole_tris'][1]]


def kinds_not_drawn(entry, plan):
    got = set(entry.get('pieces', {})) | {f['kind'] for f in entry.get('fill', [])}
    return sorted({p['kind'] for p in plan if not p['kind'].startswith(('wall', 'walked ')) and p['kind'] not in got})


def foreign_pins(entry):
    return sorted(k for k, p in entry.get('pieces', {}).items()
                  if p.get('own_has') and str(p.get('found', '')).startswith('pinned') and p.get('source', '').split(':')[0] != entry.get('letsgo'))


def test_the_three_readings_find_what_they_are_for():
    entry = {'letsgo': 'a/a_00', 'pieces': {'table': {'source': 'b/b_00:t', 'found': 'pinned: as the release shipped it', 'own_has': True},
                                            'desk': {'source': 'a/a_00:d', 'fitted': [{'want': [1, 1], 'whole_tris': [8, 10]}]}},
             'fill': [{'at': [0, 0], 'kind': 'shelf'}]}
    plan = [{'kind': k} for k in ('table', 'desk', 'shelf', 'plant', 'wall', 'walked stool')]
    assert parts_lacking(entry) == [('desk', [1, 1], [8, 10])]
    assert kinds_not_drawn(entry, plan) == ['plant']
    assert foreign_pins(entry) == ['table']


def test_the_made_rooms_are_whole():
    folder = os.environ.get('FR3D_MADE_ROOMS')
    if not folder:
        pytest.skip('FR3D_MADE_ROOMS names no made letsgo folder')
    made = json.load(open(os.path.join(folder, 'rooms', 'rooms.json'), encoding='utf-8'))
    made = made.get('rooms', made)
    plans = json.load(open(os.path.join(PROTO, 'room-plans.json'), encoding='utf-8'))['rooms']
    faults = []
    for name, entry in sorted(made.items()):
        faults += [f'e {name}: {x}' for x in parts_lacking(entry)]
        faults += [f'g {name}: {x}' for x in kinds_not_drawn(entry, plans.get(name, []))]
        faults += [f'h {name}: {x}' for x in foreign_pins(entry)]
    assert not faults, '\n'.join(faults)
