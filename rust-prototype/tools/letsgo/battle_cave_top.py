"""A cave ring's top fades into the black over it (BUG-b441a76a). The ring's ceiling is Let's Go's own dome, black from 31 m up by its
vertex colours; the last wall stood as dim rock up to 27.6 m and ended in one hard curved edge against it, with the hanging rocks cut out
of the black above. Let's Go's picture of the same place is rock that darkens into flat black (reference/lookup-1227, a reading: no file
read holds a haze figure; the ring's own fog cards stand low and are drawn already). So the rock's vertex colour falls to 0 between the
top of the second cliff and the top of the last wall, and stays 0 above."""
import json
import struct

import numpy as np

ROCK = ('cliff', 'pointed_rock', 'rock_pillar')


def fade(height, low, high):
    """1 below `low`, 0 above `high`, smoothly between."""
    s = np.clip((height - low) / (high - low), 0.0, 1.0)
    return 1.0 - s * s * (3.0 - 2.0 * s)


def apply(glb, name, say=print):
    """Fades the rock of the arena file `glb` when `name` is a cave's ring; says so and leaves it when the two cliffs are not there."""
    if not name.startswith('btl_F_cave'):
        return
    data = open(glb, 'rb').read()
    n = struct.unpack('<I', data[12:16])[0]
    j, binary = json.loads(data[20:20 + n]), bytearray(data[28 + n:])

    def meshes(starts):
        for node in j['nodes']:
            if 'mesh' in node and node.get('name', '').startswith(starts):
                for p in j['meshes'][node['mesh']]['primitives']:
                    yield p['attributes']

    tops = sorted({j['accessors'][a['POSITION']]['max'][1] for a in meshes('cliff_sort_')}, reverse=True)
    if len(tops) < 2:
        say(f'{name}: no two cliffs to fade between, left as it is')
        return
    high, low = tops[0], tops[1]

    def values(index, width):
        a = j['accessors'][index]
        view = j['bufferViews'][a['bufferView']]
        assert a['componentType'] == 5126 and view.get('byteStride', 4 * width) == 4 * width, f'{name}: {a}'
        return np.frombuffer(binary, '<f4', a['count'] * width, view.get('byteOffset', 0) + a.get('byteOffset', 0)).reshape(-1, width)

    done = set()
    for attributes in meshes(ROCK):
        colour = attributes.get('COLOR_0')
        if colour is None or colour in done:
            continue
        done.add(colour)
        width = {'VEC3': 3, 'VEC4': 4}[j['accessors'][colour]['type']]
        values(colour, width)[:, :3] *= fade(values(attributes['POSITION'], 3)[:, 1], low, high)[:, None].astype(np.float32)
    text = data[20:20 + n]
    with open(glb, 'wb') as f:
        f.write(struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(binary)) + struct.pack('<II', len(text), 0x4E4F534A) + text
                + struct.pack('<II', len(binary), 0x004E4942) + bytes(binary))
