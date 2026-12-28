"""battle_cave_top: a cave ring's rock fades to black by the top of its last wall. A made-up ring. Run:
python -m pytest tools/letsgo/test_battle_cave_top.py"""
import json
import struct

import numpy as np

import battle_cave_top

PARTS = [('cliff_sort_04', [2.6, 16.4]), ('cliff_sort_01', [5.2, 16.4, 22.0, 27.6]), ('pointed_rock_sort_05', [33.0, 47.6]),
         ('rock_pillar_sort_0', [0.0, 43.0]), ('sky', [11.0, 49.0])]


def ring(path, parts):
    binary, j = bytearray(), dict(nodes=[], meshes=[], accessors=[], bufferViews=[])

    def accessor(array, kind):
        j['bufferViews'].append(dict(byteOffset=len(binary), byteLength=array.nbytes))
        binary.extend(array.tobytes())
        j['accessors'].append(dict(bufferView=len(j['bufferViews']) - 1, componentType=5126, type=kind, count=len(array),
                                   max=array.max(0).tolist()))
        return len(j['accessors']) - 1

    for name, heights in parts:
        position = np.array([[0.0, h, 0.0] for h in heights], np.float32)
        colour = np.array([[0.24, 0.2, 0.16, 1.0]] * len(heights), np.float32)
        j['meshes'].append(dict(primitives=[dict(attributes=dict(POSITION=accessor(position, 'VEC3'), COLOR_0=accessor(colour, 'VEC4')))]))
        j['nodes'].append(dict(name=name, mesh=len(j['meshes']) - 1))
    text = json.dumps(j).encode()
    text += b' ' * (-len(text) % 4)
    path.write_bytes(struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(binary)) + struct.pack('<II', len(text), 0x4E4F534A) + text
                     + struct.pack('<II', len(binary), 0x004E4942) + bytes(binary))


def colours(path):
    data = path.read_bytes()
    n = struct.unpack('<I', data[12:16])[0]
    j, binary = json.loads(data[20:20 + n]), data[28 + n:]
    out = {}
    for node in j['nodes']:
        a = j['accessors'][j['meshes'][node['mesh']]['primitives'][0]['attributes']['COLOR_0']]
        out[node['name']] = np.frombuffer(binary, '<f4', a['count'] * 4, j['bufferViews'][a['bufferView']]['byteOffset']).reshape(-1, 4)
    return out


def test_the_last_wall_fades_to_black_at_its_top_and_nothing_above_stands_out_of_the_black(tmp_path):
    glb = tmp_path / 'r.glb'
    ring(glb, PARTS)
    before = colours(glb)
    battle_cave_top.apply(str(glb), 'btl_F_cave')
    c = colours(glb)
    wall = c['cliff_sort_01'][:, 0]
    assert np.allclose(wall[:2], 0.24) and 0.0 < wall[2] < 0.24 and wall[3] == 0.0
    assert not c['pointed_rock_sort_05'][:, :3].any()
    assert np.allclose(c['rock_pillar_sort_0'][:, 0], [0.24, 0.0])
    assert np.array_equal(c['cliff_sort_04'], before['cliff_sort_04']) and np.array_equal(c['sky'], before['sky'])
    assert all((v[:, 3] == 1.0).all() for v in c.values())


def test_another_arena_and_a_ring_without_the_two_cliffs_are_left_byte_for_byte(tmp_path):
    glb, said = tmp_path / 'r.glb', []
    for name, parts in (('btl_F_mountain', PARTS), ('btl_F_caveH', PARTS[1:])):
        ring(glb, parts)
        data = glb.read_bytes()
        battle_cave_top.apply(str(glb), name, say=said.append)
        assert glb.read_bytes() == data
    assert len(said) == 1
