"""The made ice's pictures."""
import json
import math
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

# Icefall 1F as FireRed's map has it, and the 52 cells it draws as white snow (W).
ICE_1F = dict(
    doors=[dict(cells=[c], dir=d) for c, d in (([3, 17], 'south'), ([2, 8], None), ([12, 12], None), ([12, 3], None), ([15, 16], None), ([3, 6], None))],
    cells=['####################',
        '####################',
        '#############..#####',
        '#######..###....####',
        '#######...###...####',
        '#######....###..####',
        '###.##..######..####',
        '###..#.#....##...###',
        '##...#.#.#..###...##',
        '##...#......###...##',
        '##...###..##########',
        '##...###..<..#######',
        '##...###..<..#######',
        '##vvv###..<..#######',
        '##...###.###########',
        '##........<.....####',
        '##........<.....####',
        '##........<.....####',
        '####################',
        '####################'],
    walls=['rrrrrrrrrrrrrrrrrrrr',
        'rrrrrrrrrrrrrrrrrrrr',
        'rrrrrrrrrrrrr  rrrrr',
        'rrrrrrr  rrr    rrrr',
        'rrrrrrr   rrr   rrrr',
        'rrrrrrr    rrr  rrrr',
        'rrr rr  rrrrrr  rrrr',
        'rrr  r r    rr   rrr',
        'rr   r r r  rrr   rr',
        'rr   r      rrr   rr',
        'rr   rrr  rrrrrrrrrr',
        'rr   rrr     rrrrrrr',
        'rr   rrr     rrrrrrr',
        'rr   rrr     rrrrrrr',
        'rr   rrr rrrrrrrrrrr',
        'rr              rrrr',
        'rr              rrrr',
        'rr              rrrr',
        'rrrrrrrrrrrrrrrrrrrr',
        'rrrrrrrrrrrrrrrrrrrr'],
    floor=['                    ',
        '                    ',
        '             cc     ',
        '       cn   lccc    ',
        '       ccc   ccc    ',
        '       cccn   cn    ',
        '   c  cc      cc    ',
        '   cc c cccc  ccc   ',
        '  ucc c c cc   ccc  ',
        '  ccc ccnncc   cnc  ',
        '  ccc   nn          ',
        '  ccc   ccccc       ',
        '  ccc   ccccl       ',
        '  ccc   ccccc       ',
        '  ccc   n           ',
        '  cccccccccccccc    ',
        '  cccccccccccccl    ',
        '  cccccccccccccc    ',
        '                    ',
        '                    '],
    heights=[[50, 50, 50, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [50, 50, 50, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [50, 50, 50, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [50, 50, 50, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [50, 50, 50, 50, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [50, 50, 50, 50, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [50, 50, 50, 50, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [50, 50, 50, 50, 50, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [50, 50, 50, 50, 50, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [50, 50, 50, 50, 50, 50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [50, 50, 50, 50, 50, 50, 0, 0, 0, 0, 50, 50, 50, 50, 0, 0, 0, 0, 0, 0],
        [50, 50, 50, 50, 50, 50, 50, 0, 0, 0, 50, 50, 50, 50, 50, 0, 0, 0, 0, 0],
        [50, 50, 50, 50, 50, 50, 50, 0, 0, 0, 50, 50, 50, 50, 50, 50, 0, 0, 0, 0],
        [50, 50, 50, 50, 50, 50, 50, 0, 0, 0, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50]])
SNOW_1F = ['WWWWW.W..........WWW',
           'WWWWW....W.........W',
           'WWW.W.............WW',
           'W.WWW.............W.',
           'WWWW..............W.',
           '...................W',
           '....................',
           '....................',
           '....................',
           '....................',
           '....................',
           '....................',
           '......W........WWWWW',
           '......W...........W.',
           '..................WW',
           '..................WW',
           '..................WW',
           '..................WW',
           '...................W',
           '..................WW']


def test_on_icefall_1f_s_own_cells_the_high_ground_is_snow_and_the_walked_cells_pale_ice(tmp_path):
    """BUG-5e1a7c4b on the map itself: every shut cell's top wears the snow, every walked cell the pale floor, a thin cell neither."""
    world = str(tmp_path)
    (tmp_path / 'pieces').mkdir()
    zone = dict(ICE_1F, zone='icefall_cave_1f', kind='cave', width=20, height=20, origin=[0, 0], floor_kinds={'c': 'cave', 'n': 'thin_ice', 'l': 'ladder'})
    model, settings, pictures = made_ice.material()
    donor = (model, settings, make_zone.Pictures(world, made_ice.saved(pictures)))
    dress = dict(r=1.0, ground=[(donor, {role: (0, None, 0.25) for role in ('ground', 'wall', 'lid', 'thin_ice', 'frost', 'ladder')})])
    top = {}      # cell -> (height, material) of its highest level face
    low = {}
    for piece in make_zone.ground_of_place(world, zone, dress)[0]:
        for material, faces in level_faces(os.path.join(world, piece['model']), places=True):
            for x, z, y in faces:
                if material != 'ice_frost':
                    top[x, z] = max(top.get((x, z), (y, material)), (y, material))
                    low[x, z] = min(low.get((x, z), (y, material)), (y, material))
    cells = [(x, z) for z in range(20) for x in range(20)]
    white = [c for c in cells if SNOW_1F[c[1]][c[0]] == 'W']
    walked = [c for c in cells if zone['walls'][c[1]][c[0]] == ' ' and zone['floor'][c[1]][c[0]] == 'c']
    thin = [c for c in cells if zone['floor'][c[1]][c[0]] == 'n']
    assert len(white) == 52 and (7, 3) in walked and thin
    assert not [(c, top[c]) for c in white if c in top and top[c][1] != 'ice_snow']
    assert sum(c in top for c in white) >= 40, 'the high ground has its tops'
    assert not [(c, low.get(c)) for c in walked if low.get(c, (0, None))[1] != 'ice_floor']
    assert all(low[c][1] not in ('ice_snow', 'ice_floor') for c in thin)


def level_faces(path, places=False):
    """[(material, the heights of its level triangles; with `places` the cell and height of each)] of a piece's file."""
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
            level = [[points[n] for n in three] for three in zip(order[::3], order[1::3], order[2::3]) if points[three[0]][1] == points[three[1]][1] == points[three[2]][1]]
            heights = [t[0][1] for t in level]
            over = [(x, z, t[0][1]) for t in level for x, z in covered(t)]      # by the cell's middle: a face may span several cells
            out.append((doc['materials'][part['material']].get('name'), over if places else heights))
    return out


def covered(triangle):
    """The cells whose middle lies under the level `triangle`."""
    xs, zs = [p[0] for p in triangle], [p[2] for p in triangle]
    for x in range(math.floor(min(xs)), math.ceil(max(xs))):
        for z in range(math.floor(min(zs)), math.ceil(max(zs))):
            px, pz = x + 0.5, z + 0.5
            turns = [(b[0] - a[0]) * (pz - a[2]) - (b[2] - a[2]) * (px - a[0]) for a, b in zip(triangle, triangle[1:] + triangle[:1])]
            if all(t >= -1e-9 for t in turns) or all(t <= 1e-9 for t in turns):
                yield x, z


def test_icefall_s_growth_is_a_pale_green_floor_with_a_ragged_edge_on_the_ice_beside_it():
    """BUG-5e1a7c4b: the growth FireRed draws stands in Seafoam's pale green, both dresses' materials, a ragged strip of it on the floor beside."""
    model, _, pictures = made_ice.material(snow=True)
    assert {'ice_growth', 'ice_growth_edge'} <= {m['name'] for m in model['materials']}
    mean = pictures['ice_growth'].convert('RGB').resize((1, 1)).getpixel((0, 0))
    assert mean[1] - mean[0] >= 20 and mean[1] - mean[2] >= 10, mean
    alpha = pictures['ice_growth_edge'].getchannel('A')
    assert alpha.getpixel((made_ice.SIZE // 2, made_ice.SIZE // 2)) == 0 and alpha.getpixel((made_ice.SIZE // 2, 1)) == 255
    zone = dict(zone='icefall_cave_1f')
    chosen, folder = make_zone.snowed('world', zone, {})
    donor, (number, rows, repeat) = chosen['growth']
    assert donor[0]['materials'][number]['name'] == 'ice_growth'
    donor, (number, rows, repeat) = chosen['growth_edge']
    assert donor[0]['materials'][number]['name'] == 'ice_growth_edge'


def test_the_cave_floor_is_a_grey_blue_ice_not_violet():
    """BUG-5e1a7c4b: (188,190,226) read strong violet under the cave's light; FireRed's floor is a pale grey-blue with a breath of lilac."""
    r, g, b = made_ice.floor_picture().convert('RGB').resize((1, 1)).getpixel((0, 0))
    assert b > g > r and b - r <= 34 and g - r >= 8, (r, g, b)


def test_the_growth_s_edge_reaches_out_in_round_blobs_as_fire_red_s():
    """BUG-5e1a7cbe: a tooth of a sixteenth of a cell read as a straight line from play's eye. FireRed's edge is blobs: along each side
    the growth reaches from under 0.15 of a cell to over 0.28, changing smoothly, never past the strip it is drawn on."""
    import numpy as np
    alpha = np.array(made_ice.growth_edge_picture().getchannel('A')) > 127
    size = made_ice.SIZE
    for turn in range(4):
        side = np.rot90(alpha, turn)      # depth from the top edge, along it
        deep = np.array([int(np.argmin(column)) for column in side[:size // 2].T])[size // 4:3 * size // 4] / size
        deep = np.minimum(deep, made_ice.GROWTH)      # (the strip ends there)
        assert deep.min() < 0.17 and deep.max() > 0.28, (turn, deep.min(), deep.max())
        assert np.abs(np.diff(deep)).mean() * size < 2.5, 'round, not teeth'
    assert not alpha[size // 2, size // 2]

