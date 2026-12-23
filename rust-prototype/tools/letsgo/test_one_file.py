"""BUG-ca7e9d10: equal things of a room are one file placed many times. Made-up files, no game files.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_one_file.py"""
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import goes_on  # noqa: E402
import import_letsgo_rooms  # noqa: E402
import one_file  # noqa: E402


def glb(path, points, picture=b'picture'):
    binary = b''.join(struct.pack('<3f', *p) for p in points)
    name = os.path.basename(path)[:-4]
    j = dict(asset=dict(version='2.0'), meshes=[dict(name=name, primitives=[dict(attributes=dict(POSITION=0), material=0)])],
             nodes=[dict(name=name, mesh=0)], materials=[dict(name='wood')], images=[dict(bufferView=1, mimeType='image/ktx2')],
             accessors=[dict(bufferView=0, componentType=5126, count=len(points), type='VEC3')],
             bufferViews=[dict(buffer=0, byteOffset=0, byteLength=len(binary)), dict(buffer=0, byteOffset=len(binary), byteLength=len(picture))],
             buffers=[dict(byteLength=len(binary) + len(picture))])
    text = json.dumps(j).encode()
    body = binary + picture
    with open(path, 'wb') as f:
        f.write(struct.pack('<4sII', b'glTF', 2, 28 + len(text) + len(body)) + struct.pack('<I4s', len(text), b'JSON') + text + struct.pack('<I4s', len(body), b'BIN\0') + body)


def test_equal_things_of_a_room_are_one_file(tmp_path):
    dest = str(tmp_path)
    box = [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0)]
    for i, (points, picture) in enumerate([(box, b'picture'), ([(x + 0.0000001, y, z) for x, y, z in box], b'picture'), (box, b'another'),
                                           ([(x * 2, y, z) for x, y, z in box], b'picture')]):
        glb(os.path.join(dest, f'hall_extra_{i}.glb'), points, picture)
    glb(os.path.join(dest, 'attic_extra_0.glb'), box)
    rooms = {'Hall': {'extras': [{'path': f'letsgo/rooms/hall_extra_{i}.glb', 'at': [i, 0]} for i in range(4)]},
             'Attic': {'extras': [{'path': 'letsgo/rooms/attic_extra_0.glb', 'at': [0, 0]}]}}
    assert one_file.share(rooms, dest, ['Hall', 'Attic']) == 1
    assert [e['path'][-6:] for e in rooms['Hall']['extras']] == ['_0.glb', '_0.glb', '_2.glb', '_3.glb']
    assert [e['at'] for e in rooms['Hall']['extras']] == [[0, 0], [1, 0], [2, 0], [3, 0]], 'each stands where it stood'
    assert sorted(os.listdir(dest)) == ['attic_extra_0.glb', 'hall_extra_0.glb', 'hall_extra_2.glb', 'hall_extra_3.glb']
    assert one_file.share(rooms, dest, ['Hall']) == 0, 'done again it changes nothing'


def test_a_file_that_another_room_names_too_is_left_where_it_is(tmp_path):
    """One ferry stands in every harbour: it may draw what an earlier thing of one harbour draws, and the other harbours still need it."""
    dest = str(tmp_path)
    box = [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0)]
    for name in ('one_extra_0', 'ferry'):
        glb(os.path.join(dest, name + '.glb'), box)
    rooms = {'One': {'extras': [{'path': 'letsgo/rooms/one_extra_0.glb'}, {'path': 'letsgo/rooms/ferry.glb'}]},
             'Two': {'extras': [{'path': 'letsgo/rooms/ferry.glb'}]}}
    assert one_file.share(rooms, dest, ['One']) == 0
    assert sorted(os.listdir(dest)) == ['ferry.glb', 'one_extra_0.glb']
    assert [e['path'][-9:] for r in rooms.values() for e in r['extras']][1:] == ['ferry.glb', 'ferry.glb']


def test_a_room_whose_things_were_shared_is_still_whole_for_the_run_that_goes_on(tmp_path, monkeypatch):
    """D-1489: the room's record is written as soon as the room is made, the files are shared when all rooms are. A Setup that stops after the rooms reads
    the records again: a record that still names a removed file makes its room again."""
    dest = str(tmp_path)
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    box = [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0)]
    for i in range(3):
        glb(os.path.join(dest, f'hall_extra_{i}.glb'), box)
    entry = {'extras': [{'path': f'letsgo/rooms/hall_extra_{i}.glb', 'at': [i, 0]} for i in range(3)]}
    made = dict(rooms={'Hall': entry}, scaled=[], walls=[], left=[], unbound={}, copies=[])
    goes_on.record(dest, 'Hall', made, import_letsgo_rooms.files_of(made['rooms']))
    assert one_file.share(json.loads(json.dumps(made['rooms'])), dest, ['Hall']) == 2
    got = goes_on.read(dest, 'Hall')
    assert got is not None, 'the room is kept'
    assert [e['path'][-6:] for e in got[0]['rooms']['Hall']['extras']] == ['_0.glb'] * 3 and got[1] == {'hall_extra_0.glb'}
