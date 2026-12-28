import json
import shutil
import struct

import made_gates
import make_zone


def test_the_floor_s_ball_lies_with_its_dark_half_north(tmp_path):
    """FireRed's ball on a floor: its line runs from west to east, the dark half north; ours lay a quarter turn round (BUG-5e1a7b85)."""
    shape, settings, folder = made_gates.own('ball_mark', 1)
    data, _ = make_zone.zone_glb(shape, settings, make_zone.Pictures(str(tmp_path), folder), 'piece', {'piece': (0, 0, 1, 1)})
    shutil.rmtree(folder, ignore_errors=True)
    n = struct.unpack_from('<I', data, 12)[0]
    j, body = json.loads(data[20:20 + n]), data[28 + n:]

    def read(at, width):
        a = j['accessors'][at]
        view = j['bufferViews'][a['bufferView']]
        start = view.get('byteOffset', 0) + a.get('byteOffset', 0)
        return [struct.unpack_from('<%df' % width, body, start + i * view.get('byteStride', 4 * width)) for i in range(a['count'])]
    attributes = j['meshes'][0]['primitives'][0]['attributes']
    corners = list(zip(read(attributes['POSITION'], 3), read(attributes['TEXCOORD_0'], 2)))
    top = [(p, t) for p, t in corners if abs(p[1] - max(c[0][1] for c in corners)) < 1e-6][:4]
    north, west = min(p[2] for p, _ in top), min(p[0] for p, _ in top)
    assert all((t[1] > 0.5) == (p[2] < north + 0.1) for p, t in top), 'the picture\'s top (the game reads v from the bottom: letsgo_field.wgsl), the dark half, lies north: %s' % top
    assert all((t[0] < 0.5) == (p[0] < west + 0.1) for p, t in top), top
