"""rooms-pictures-once: pictures move out of the room .glb files into one folder, and the rooms' records stay true."""
import json
import os
import struct

import goes_on
import pictures_once

MESH = bytes(range(36))


def glb(path, picture, wrap=10497):
    """A .glb of one mesh view and one picture, the picture's view first (so the mesh's view moves)."""
    binary = picture + b'\0' * (-len(picture) % 4) + MESH
    j = dict(asset=dict(version='2.0'), buffers=[dict(byteLength=len(binary))],
             bufferViews=[dict(buffer=0, byteOffset=0, byteLength=len(picture)), dict(buffer=0, byteOffset=len(binary) - 36, byteLength=36)],
             accessors=[dict(bufferView=1, componentType=5126, count=3, type='VEC3')], images=[dict(bufferView=0, mimeType='image/ktx2', name='p')],
             samplers=[dict(wrapS=wrap, wrapT=wrap)], textures=[dict(source=0, sampler=0)])
    text = json.dumps(j).encode()
    text += b' ' * (-len(text) % 4)
    with open(path, 'wb') as f:
        f.write(struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(binary)) + struct.pack('<II', len(text), 0x4E4F534A) + text)
        f.write(struct.pack('<II', len(binary), 0x004E4942) + binary)


def read(path):
    with open(path, 'rb') as f:
        data = f.read()
    n = struct.unpack_from('<I', data, 12)[0]
    j = json.loads(data[20:20 + n])
    v = j['bufferViews'][j['accessors'][0]['bufferView']]
    return j, data[28 + n + v['byteOffset']:][:v['byteLength']]


def made(name):
    return dict(name=name, rooms={name: {}}, scaled=[], walls=[], left=[], copies=[], unbound={})


def test_equal_pictures_are_one_file_and_the_record_stays_true(tmp_path):
    dest = str(tmp_path)
    for name, picture, wrap in (('a.glb', b'PICTURE' * 9, 10497), ('b.glb', b'PICTURE' * 9, 10497), ('c.glb', b'PICTURE' * 9, 33071)):
        glb(os.path.join(dest, name), picture, wrap)
    goes_on.record(dest, 'room', made('room'), {'a.glb', 'b.glb'})
    before = set(os.listdir(dest))
    assert pictures_once.share(dest) == 3
    uris = {name: read(os.path.join(dest, name))[0]['images'][0]['uri'] for name in ('a.glb', 'b.glb', 'c.glb')}
    assert uris['a.glb'] == uris['b.glb'] != uris['c.glb']      # the same bytes read with another sampler are another file
    assert len(os.listdir(os.path.join(dest, 'pictures'))) == 2
    assert before <= set(os.listdir(dest))      # no file is removed
    for name in uris:
        j, mesh = read(os.path.join(dest, name))
        assert mesh == MESH and len(j['bufferViews']) == 1 and 'bufferView' not in j['images'][0]
    got = goes_on.read(dest, 'room')
    assert got is not None and got[1] == {'a.glb', 'b.glb', uris['a.glb']}
    assert pictures_once.share(dest) == 0 and goes_on.read(dest, 'room') is not None


def test_a_missing_picture_makes_the_room_again(tmp_path):
    dest = str(tmp_path)
    glb(os.path.join(dest, 'a.glb'), b'PICTURE' * 9)
    goes_on.record(dest, 'room', made('room'), {'a.glb'})
    pictures_once.share(dest)
    os.remove(os.path.join(dest, read(os.path.join(dest, 'a.glb'))[0]['images'][0]['uri']))
    assert goes_on.read(dest, 'room') is None
