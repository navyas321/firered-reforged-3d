#!/usr/bin/env python3
"""The owner's photo of Oak's Lab, thing by thing: the room made to its end from the real file holds each of Let's Go's things, named by its picture's
material, in some file it writes; and none of them stands on a walked cell."""
import json
import os
import struct
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.join(HERE, '..', '..')
sys.path.insert(0, HERE)
import import_letsgo_rooms as R  # noqa: E402

ROOM = 'PalletTown_ProfessorOaksLab'
THINGS = {'blue desk chair': 'bm_chair08', 'framed sheets': 'poster01', 'dial scale': 'scale01', 'rail': 'fence01', 'sign': 'signboard01',
          'console': 'machine02', 'microscope': 'microscope01', 'white coats': 'bm_whitecoat01', 'side calendar': 'bm_calendar01',
          'desk paper': 'paper01', 'pens': 'bm_stationery02', 'kettle': 'kettle01', 'desk books': 'book01', 'cups': 'cup01', 'desk screen': 'pc01'}


def materials_written(folder):
    got = set()
    for f in os.listdir(folder):
        if f.endswith('.glb'):
            raw = open(os.path.join(folder, f), 'rb').read()
            j = json.loads(raw[20:20 + struct.unpack_from('<I', raw, 12)[0]])
            used = {p['material'] for m in j['meshes'] for p in m['primitives'] if 'material' in p}
            got |= {j['materials'][i].get('name', '') for i in used}
    return got


def test_every_thing_of_the_lab_is_written(tmp_path):
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS', '')
    if not romfs:
        pytest.skip("Let's Go's files are not here")
    out = str(tmp_path / 'o')
    os.makedirs(os.path.join(out, 'rooms'))
    run = R.RoomRun(romfs, out, PROTO, str(tmp_path / 'w'))
    entry = R.make_rooms(run, [next(r for r in run.rooms_data['rooms'] if r['map'] == ROOM)], log=lambda *_: None)['rooms'][ROOM]
    got = materials_written(os.path.join(out, 'rooms'))
    assert sorted(t for t, m in THINGS.items() if not any(g.startswith(m) for g in got)) == []
    world = run.world[ROOM]
    wide = len(world['tiles'][0])
    walked = {(i % wide, i // wide) for i, v in enumerate(world['cells']) if not (v >> 10) & 3}
    # (standing: from the floor up to more than a flat thing's height)
    in_the_way = [(e['source'].split(':')[-1][:24], e['at']) for e in entry.get('extras', []) for lo, hi in [bounds(os.path.join(out, 'rooms', os.path.basename(e['path'])))]
                  if lo < 0.3 and hi - lo > 0.3 and (int(e['at'][0]), int(e['at'][1])) in walked]
    assert in_the_way == []


def bounds(path):
    """(low, high) of a written file, in cells."""
    raw = open(path, 'rb').read()
    j = json.loads(raw[20:20 + struct.unpack_from('<I', raw, 12)[0]])
    ends = [j['accessors'][p['attributes']['POSITION']] for m in j['meshes'] for p in m['primitives']]
    return min(a['min'][1] for a in ends), max(a['max'][1] for a in ends)


def test_setup_makes_every_room_the_rule_reads_again():
    """The rule runs over every room made from a Let's Go model (the walked things of its plan and model), so the row names each of them."""
    with open(os.path.join(PROTO, 'rooms.json'), encoding='utf-8') as f:
        made = [r['map'] for r in json.load(f)['rooms'] if r.get('letsgo')]
    with open(os.path.join(PROTO, '..', 'installer', 'recipes', 'letsgo_rooms', 'rooms-keep-their-small-things.json'), encoding='utf-8') as f:
        assert sorted(json.load(f)['areas']) == sorted(made)
