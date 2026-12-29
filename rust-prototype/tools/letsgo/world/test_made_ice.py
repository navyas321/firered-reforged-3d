"""The made ice's pictures."""
import json
import os
import struct

import made_ice
import make_zone


def test_no_vein_of_the_sheet_reads_as_a_dark_streak():
    """Icefall B1F: the darker veins, laid large over four cells, stood as short black-blue strokes on the pale ice."""
    greys = list(made_ice.sheet_picture().convert('L').getdata())
    ground = sorted(greys)[len(greys) // 2]
    assert ground - min(greys) <= 24, (ground, min(greys))
    assert max(greys) - min(greys) >= 40, 'the sheet still has its light streaks and its grain'


def test_icefall_s_high_ground_is_snow_and_its_walked_floor_a_paler_ice(tmp_path):
    """FireRed lays white snow on Icefall's high ground, his snow lumps on it, and a pale lavender floor where RED walks: ours laid the snow
    below and bare rock above (BUG-5e1a7c4b). The thin ice is told from both."""
    world = str(tmp_path)
    (tmp_path / 'pieces').mkdir()
    rows = ['#####', '#....', '#####']
    zone = dict(zone='icefall_cave_1f', kind='cave', width=5, height=3, origin=[0, 0], cells=rows, walls=[''.join('r' if c == '#' else ' ' for c in r) for r in rows],
                heights=[[0] * 5] * 3, floor_kinds={'c': 'cave', 'n': 'thin_ice'}, floor=['     ', ' cncc', '     '])
    model, settings, pictures = made_ice.material()
    donor = (model, settings, make_zone.Pictures(world, made_ice.saved(pictures)))
    dress = dict(r=1.0, ground=[(donor, {role: (0, None, 0.25) for role in ('ground', 'wall', 'lid', 'thin_ice', 'frost')})])
    for name, high, floor in (('icefall_cave_1f', 'ice_snow', 'ice_floor'), ('rock_tunnel_1f', 'ice_made', 'ice_made')):
        found = {}      # material -> the heights its level faces lie at
        for piece in make_zone.ground_of_place(world, dict(zone, zone=name), dress)[0]:
            for material, heights in level_faces(os.path.join(world, piece['model'])):
                found.setdefault(material, set()).update(heights)
        assert any(y > 0.5 for y in found.get(high, ())), (name, found)
        assert any(abs(y) < 0.01 for y in found.get(floor, ())), (name, found)
    snow, floor, sheet = (p.convert('RGB').resize((1, 1)).getpixel((0, 0)) for p in (made_ice.snow_picture(), made_ice.floor_picture(), made_ice.sheet_picture()))
    assert snow[0] - floor[0] >= 30 and sum(abs(a - b) for a, b in zip(floor, sheet)) >= 30, (snow, floor, sheet)


def level_faces(path):
    """[(material, the heights of its level triangles)] of a piece's file."""
    with open(path, 'rb') as f:
        data = f.read()
    length = struct.unpack_from('<I', data, 12)[0]
    doc, blob = json.loads(data[20:20 + length]), data[28 + length:]
    out = []
    for mesh in doc['meshes']:
        for part in mesh['primitives']:
            def read(number):
                accessor = doc['accessors'][number]
                view = doc['bufferViews'][accessor['bufferView']]
                code, size = {5121: ('B', 1), 5123: ('H', 2), 5125: ('I', 4), 5126: ('f', 4)}[accessor['componentType']]
                wide = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[accessor['type']]
                start, step = view.get('byteOffset', 0) + accessor.get('byteOffset', 0), view.get('byteStride') or size * wide
                return [struct.unpack_from('<%d%s' % (wide, code), blob, start + i * step) for i in range(accessor['count'])]
            points, order = read(part['attributes']['POSITION']), [i[0] for i in read(part['indices'])]
            heights = [points[a][1] for a, b, c in zip(order[::3], order[1::3], order[2::3]) if points[a][1] == points[b][1] == points[c][1]]
            out.append((doc['materials'][part['material']].get('name'), heights))
    return out
