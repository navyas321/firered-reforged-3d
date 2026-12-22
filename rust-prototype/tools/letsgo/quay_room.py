"""The harbour rooms made by rule (reports/design-harbour-rooms-1222.md, D-1389): a room with FireRed's `island_harbor` tileset is a quay hall. Its wall and window
stay with the gate model; the quay (floor, rails, sea, rocks, gangway, ferry) is Let's Go's own harbour, laid on FireRed's cells."""
import json
import math
import os
import shutil
import struct

# FireRed's island harbour (LAYOUT_ISLAND_HARBOR): the metatiles and the tones of its picture (0..255), read from the drawn tiles (tools/frdraw.py).
TILESET = 'secondary/island_harbor'
FLOOR_IDS, WALK_IDS, GANGWAY_ID = (0x281, 0x2C9), (0x282, 0x2CC, 0x2CE), 0x2AD
RIM_IDS = (0x120, 0x121, 0x123, 0x12A, 0x12C, 0x130, 0x131, 0x2AC, 0x2AE, 0x2AF)
RED, FOOT, CAP = (222, 106, 98), (222, 213, 123), (172, 172, 164)
FLOOR, WALK, RAIL, GANGWAY = (180, 189, 189), (148, 156, 156), (57, 156, 115), (148, 156, 156)
RAIL_KIND = 'quay rail'


def rail_lines(cells):
    """(bars, posts) of the rail over FireRed's `cells`: a bar between every two that touch along a side (first cell in reading order first), a post where the line
    ends or turns: every cell whose neighbours are not exactly two on opposite sides."""
    have = {tuple(c) for c in cells}
    order = lambda c: (c[1], c[0])
    bars = [(c, d) for c in sorted(have, key=order) for d in ((c[0] + 1, c[1]), (c[0], c[1] + 1)) if d in have]
    posts = []
    for x, z in sorted(have, key=order):
        near = [(dx, dz) for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)) if (x + dx, z + dz) in have]
        if not (len(near) == 2 and near[0][0] == -near[1][0] and near[0][1] == -near[1][1]):
            posts.append((x, z))
    return bars, posts


def bars_of(run, every):
    """The bars of one run among all rail cells: those whose first cell in reading order is the run's, so a bar to the next run is laid once."""
    mine = {tuple(c) for c in run}
    return [b for b in rail_lines(every)[0] if b[0] in mine]


def _glb(path):
    with open(path, 'rb') as f:
        data = f.read()
    n = struct.unpack('<I', data[12:16])[0]
    return json.loads(data[20:20 + n]), data[20 + n + 8:]


def _write(path, j, binary):
    text = json.dumps(j, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    binary = bytes(binary) + b'\0' * (-len(binary) % 4)
    with open(path, 'wb') as f:
        f.write(struct.pack('<4sII', b'glTF', 2, 12 + 8 + len(text) + 8 + len(binary)))
        f.write(struct.pack('<I4s', len(text), b'JSON') + text)
        f.write(struct.pack('<I4s', len(binary), b'BIN\0') + binary)


def placed(out, parts):
    """A glb of copies of other glbs, each at its own place: `parts` = [(path, (x, y, z), quarter turn about y[, scale])]. Each source is taken once (its meshes, pictures and
    materials) and stood as often as asked."""
    merged = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[])])
    lists = ('buffers', 'bufferViews', 'accessors', 'images', 'samplers', 'textures', 'materials', 'meshes', 'nodes')
    for key in lists:
        merged[key] = []
    binary, taken = bytearray(), {}
    for path, at, turned, *scale in parts:
        if path not in taken:
            j, blob = _glb(path)
            base = {key: len(merged[key]) for key in lists}
            while len(binary) % 4:
                binary.append(0)
            start = len(binary)
            binary += blob
            for v in j.get('bufferViews', []):
                merged['bufferViews'].append(dict(v, buffer=0, byteOffset=start + v.get('byteOffset', 0)))
            for a in j.get('accessors', []):
                merged['accessors'].append(dict(a, bufferView=a['bufferView'] + base['bufferViews']))
            for im in j.get('images', []):
                merged['images'].append(dict(im, bufferView=im['bufferView'] + base['bufferViews']) if 'bufferView' in im else dict(im))
            merged['samplers'] += j.get('samplers', [])
            for t in j.get('textures', []):
                t = dict(t, source=t['source'] + base['images'])
                if 'sampler' in t:
                    t['sampler'] += base['samplers']
                merged['textures'].append(t)
            for m in j.get('materials', []):
                m = json.loads(json.dumps(m))
                for holder in (m, m.get('pbrMetallicRoughness', {})):
                    for key, v in holder.items():
                        if key.endswith('Texture') and isinstance(v, dict):
                            v['index'] += base['textures']
                merged['materials'].append(m)
            for mesh in j.get('meshes', []):
                prims = []
                for p in mesh['primitives']:
                    p = dict(p, attributes={k: v + base['accessors'] for k, v in p['attributes'].items()})
                    if 'indices' in p:
                        p['indices'] += base['accessors']
                    if 'material' in p:
                        p['material'] += base['materials']
                    prims.append(p)
                merged['meshes'].append(dict(mesh, primitives=prims))
            taken[path] = (j, base['meshes'])
        j, mesh0 = taken[path]

        def copy(i):
            node = dict(j['nodes'][i])
            if 'mesh' in node:
                node['mesh'] += mesh0
            if node.get('children'):
                node['children'] = [copy(c) for c in node['children']]
            merged['nodes'].append(node)
            return len(merged['nodes']) - 1
        roots = [copy(i) for i in j['scenes'][j.get('scene', 0)]['nodes']]
        half = turned * math.pi / 4
        merged['nodes'].append(dict(name='placed', translation=list(at), rotation=[0.0, math.sin(half), 0.0, math.cos(half)], scale=[scale[0] if scale else 1.0] * 3,
                                    children=roots))
        merged['scenes'][0]['nodes'].append(len(merged['nodes']) - 1)
    merged['buffers'] = [dict(byteLength=len(binary) + (-len(binary) % 4))]
    for key in lists:
        if not merged[key]:
            del merged[key]
    _write(out, merged, binary)


# how the game turns a piece of each side (rooms.rs `Side::yaw`), in quarter turns
TURNS = dict(south=0, east=1, north=2, west=3)


def rail_file(out, run, side, every, bar, post):
    """The rail of one run of cells as one piece at its place: in the run's own frame (the game turns it by `side` and sets its middle on the run's middle). `bar`: one
    cell of handrail along x; `post`: its post. Returns the size to declare: the run's cells, width and depth in that frame."""
    mine = sorted((tuple(c) for c in run), key=lambda c: (c[1], c[0]))
    xs, zs = [c[0] for c in mine], [c[1] for c in mine]
    mid = ((min(xs) + max(xs)) / 2, (min(zs) + max(zs)) / 2)
    turn = TURNS[side]
    cos, sin = ((1, 0), (0, 1), (-1, 0), (0, -1))[turn]

    def local(x, z):
        x, z = x - mid[0], z - mid[1]
        return (x * cos - z * sin, 0.0, x * sin + z * cos)
    parts = [(bar, local((a[0] + b[0]) / 2, (a[1] + b[1]) / 2), ((0 if a[1] == b[1] else 1) - turn) % 4) for a, b in bars_of(mine, every)]
    posts = set(rail_lines(every)[1])
    parts += [(post, local(*c), -turn % 4) for c in mine if c in posts]
    placed(out, parts)
    w, d = max(xs) - min(xs) + 1, max(zs) - min(zs) + 1
    return [w, 1.1, d] if turn % 2 == 0 else [d, 1.1, w]


def floor_tile(sheet, tone, out, tiles):
    """The one tile of a sheet of `tiles` (across, down) whose mean colour is nearest `tone` (0..255), written to `out`."""
    from PIL import Image, ImageStat
    pic = Image.open(sheet).convert('RGB')
    w, h = pic.width // tiles[0], pic.height // tiles[1]
    cut = [pic.crop((i * w, k * h, (i + 1) * w, (k + 1) * h)) for k in range(tiles[1]) for i in range(tiles[0])]
    best = min(cut, key=lambda c: sum((a - b) ** 2 for a, b in zip(ImageStat.Stat(c).mean, tone)))
    best.save(out)
    return ImageStat.Stat(best).mean


def tinted(picture, tone, out):
    """`picture` with every pixel scaled so that its mean colour is `tone` (0..255), written to `out`."""
    from PIL import Image, ImageStat
    pic = Image.open(picture).convert('RGBA')
    mean = ImageStat.Stat(pic.convert('RGB')).mean
    bands = [band.point(lambda v, k=t / m if m else 1.0: min(255, int(v * k + 0.5))) for band, t, m in zip(pic.split()[:3], tone, mean)]
    Image.merge('RGBA', bands + [pic.split()[3]]).save(out)


def box_of(path):
    """(lo, hi) of a glb's triangles as they stand."""
    import world_fit
    pts = [v for _, _, t in world_fit.glb_triangles(path, materials=True) for v in t]
    return [min(p[i] for p in pts) for i in range(3)], [max(p[i] for p in pts) for i in range(3)]


def flat(out, quads, tone, picture):
    """Flat quads ((x0, z0, x1, z1, y0, y1): y0 at z0, y1 at z1) of one plain colour, the picture written to `picture`."""
    from PIL import Image

    import stand_in
    Image.new('RGB', (4, 4), tuple(tone)).save(picture)
    faces = [[(x0, y0, z0), (x0, y1, z1), (x1, y1, z1), (x1, y0, z0)] for x0, z0, x1, z1, y0, y1 in quads]
    stand_in.write_faces(out, dict(floor_a=faces), dict(floor_a=picture), dict(floor_a=1.0))


def rocks_file(out, rims, rocks):
    """All of a room's rim rocks in one file: at each rim sea cell, at its side toward the quay, one of the pier's sea rocks in turn, at most a cell long and half a
    cell deep, its top between the water (-0.3) and 0.05 under the floor. `rims`: [((x, z), (dx, dz) toward the quay)], in cells; the file's origin is cell (0, 0)."""
    parts = []
    for (x, z), (dx, dz) in sorted(rims, key=lambda r: (r[0][1], r[0][0])):
        src = rocks[(x + 3 * z) % len(rocks)]
        lo, hi = box_of(src)
        turn = 0 if dz else 1                      # long side along the quay's edge
        size = [hi[0] - lo[0], hi[2] - lo[2]]
        long, deep = max(size), min(size)
        if size[1] > size[0]:
            turn = (turn + 1) % 4
        k = min(1.0 / long, 0.5 / deep, 1.0)
        mid = ((lo[0] + hi[0]) / 2 * k, (lo[2] + hi[2]) / 2 * k)
        a = turn * math.pi / 2
        off = (mid[0] * math.cos(a) + mid[1] * math.sin(a), -mid[0] * math.sin(a) + mid[1] * math.cos(a))
        parts.append((src, (x + 0.25 * dx - off[0], -0.12 - hi[1] * k, z + 0.25 * dz - off[1]), turn, k))
    placed(out, parts)


def dress(entry, fr, plan, src, dest, stem, log=print):
    """A quay room's entry, made from the hall the importer already made: FireRed's floor tones, the red wall with its two bands, the rails as pieces at their places,
    the harbour sea with the quay's block as its bed, and the extras (dark walk, rocks, gangway, ferry). `src`: the Let's Go pieces (see `sources`)."""
    w, h = len(fr['tiles'][0]), len(fr['tiles'])
    ids = {(x, z): fr['cells'][z * w + x] & 0x3FF for z in range(h) for x in range(w)}
    wet = {(x, z) for z, row in enumerate(fr['tiles']) for x, ch in enumerate(row) if ch == 'W'}
    at = lambda name: os.path.join(dest, name)
    ref = lambda name: 'letsgo/rooms/' + name

    # floor, one tile; the darker walk the same tile darkened
    floor = stem + '_quay_floor.png'
    mean = floor_tile(src['tile_sheet'], FLOOR, at(floor), src['sheet_tiles'])
    entry['floor'] = dict(texture=ref(floor), cells=1.0, source='the harbour pier: its kerb tile, the one nearest FireRed\'s floor')
    extras = []

    def extra(name):
        extras.append(dict(path=ref(name), at=[0.5, 0.5], turn=0, scale=1.0))

    walk = sorted(c for c, i in ids.items() if i in WALK_IDS)
    if walk:
        dark = stem + '_quay_walk.png'
        flat(at(stem + '_quay_walk.glb'), [(x - 0.5, z - 0.5, x + 0.5, z + 0.5, 0.012, 0.012) for x, z in walk],
             [min(255, int(m * d / f)) for m, d, f in zip(mean, WALK, FLOOR)], at(dark))
        extra(stem + '_quay_walk.glb')

    # the wall: the hall's plaster in FireRed's red, the yellow foot and the grey cap
    wall = stem + '_quay_wall.png'
    shutil.copyfile(src['wall_picture'], at(wall))
    from PIL import Image, ImageStat
    with Image.open(at(wall)) as pic:
        own = ImageStat.Stat(pic.convert('RGB')).mean
    entry['wall'] = dict(texture=ref(wall), cells=src['wall_cells'], tint=[round(min(1.0, t / m), 3) for t, m in zip(RED, own)],
                         source='the gate\'s plain wall, in FireRed\'s red', trim=[])
    for band, tone, lo, hi in (('foot', FOOT, 0.0, 0.35), ('cap', CAP, 2.45, 2.8)):
        file = f'{stem}_quay_{band}.png'
        tinted(src['wall_picture'], tone, at(file))
        entry['wall']['trim'].append(dict(texture=ref(file), band=[lo, hi], cells=src['wall_cells']))

    # the rails, each run one file at its place
    runs = [p for p in plan if p['kind'] == RAIL_KIND]
    every = [tuple(c) for p in runs for c in p['cells']]
    if runs:
        tints = {}
        for part in ('rail_bar', 'rail_post'):
            tints[part] = at(f'{stem}_quay_{part}.glb')
            tint_glb(src[part], tints[part], RAIL, src['rail_pictures'])
        fitted = []
        for i, p in enumerate(runs):
            file = f'{stem}_quay_rail_{i}.glb'
            size = rail_file(at(file), p['cells'], p['side'], every, tints['rail_bar'], tints['rail_post'])
            cells = sorted((c[1], c[0]) for c in p['cells'])
            xs, zs = [c[0] for c in p['cells']], [c[1] for c in p['cells']]
            want = [max(xs) - min(xs) + 1, max(zs) - min(zs) + 1]
            if p['side'] in ('east', 'west'):
                want.reverse()
            fitted.append(dict(want=want, path=ref(file), size=size, at=[cells[0][1], cells[0][0]]))
        for part in tints.values():
            os.remove(part)
        old = entry.get('pieces', {}).get(RAIL_KIND)
        if old:      # the importer's stand-in bar, replaced
            for one in [old] + old.get('fitted', []):
                if one.get('path') and os.path.exists(at(os.path.basename(one['path']))) and '_quay_rail_' not in one['path']:
                    os.remove(at(os.path.basename(one['path'])))
        entry.setdefault('pieces', {})[RAIL_KIND] = dict(path=fitted[0]['path'], size=fitted[0]['size'], want=fitted[0]['want'], source='made:quay_rail', fitted=fitted)

    # the sea, its bed and the quay's face
    if src.get('sea'):
        sea = stem + '_quay_sea.png'
        shutil.copyfile(src['sea']['picture'], at(sea))
        bed = stem + '_quay_bed.png'
        shutil.copyfile(src['bed_picture'], at(bed))
        entry['water'] = dict(texture=ref(sea), cells=src['sea']['cells'], color=src['sea']['color'], net_color=src['sea']['net_color'], bed=ref(bed),
                              source='the harbour sea')
    else:
        log(f'rooms: {stem}: the harbour sea has not its two colours: no water')

    rims = []
    for c in sorted(wet):
        if ids[c] in RIM_IDS:
            toward = [(dx, dz) for dx, dz in ((0, -1), (-1, 0), (1, 0), (0, 1)) if (c[0] + dx, c[1] + dz) in ids and (c[0] + dx, c[1] + dz) not in wet]
            if toward:
                rims.append((c, toward[0]))
    if rims and src.get('rocks'):
        rocks_file(at(stem + '_quay_rocks.glb'), rims, src['rocks'])
        extra(stem + '_quay_rocks.glb')
    plank = [(x, z) for (x, z), i in ids.items() if i == GANGWAY_ID]
    if plank:
        slats = [(x - 0.45, z - 0.5 + k * 0.2, x + 0.45, z - 0.5 + k * 0.2 + 0.16, 0.012 + 0.04 * k / 5, 0.012 + 0.04 * (k + 1) / 5) for x, z in sorted(plank) for k in range(5)]
        flat(at(stem + '_quay_gangway.glb'), slats, GANGWAY, at(stem + '_quay_gangway.png'))
        extra(stem + '_quay_gangway.glb')
    boat = next((n for n in fr.get('npcs', []) if 'SEAGALLOP' in n.get('graphics', '')), None)
    if boat and src.get('ferry'):
        # FireRed's object cell, its long side east to west; one file for all nine rooms, its water line at -0.3
        name = 'island_harbor_ferry.glb'
        lo, hi = box_of(src['ferry'])
        k = 4.0 / max(hi[0] - lo[0], hi[2] - lo[2])
        turn = 1 if hi[2] - lo[2] > hi[0] - lo[0] else 0
        a = turn * math.pi / 2
        mid = ((lo[0] + hi[0]) / 2 * k, (lo[2] + hi[2]) / 2 * k)
        off = (mid[0] * math.cos(a) + mid[1] * math.sin(a), -mid[0] * math.sin(a) + mid[1] * math.cos(a))
        placed(at(name), [(src['ferry'], (-off[0], -0.3, -off[1]), turn, k)])
        extras.append(dict(path=ref(name), at=[boat['at'][0] + 0.5, boat['at'][1] + 0.5], turn=0, scale=1.0))
    entry['extras'] = entry.get('extras', []) + extras
    return entry


def tint_glb(src, dst, tone, pictures):
    """A glb with every material's colour brought to `tone` over its picture's mean (the base colour factor, in linear light): FireRed's green rail. The glb's own
    pictures are KTX2; the mean is read from the picture of the same name in `pictures`, the folder they were exported to."""
    from PIL import Image, ImageStat
    j, binary = _glb(src)

    def linear(v):
        v /= 255
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
    for m in j.get('materials', []):
        pbr = m.setdefault('pbrMetallicRoughness', {})
        mean = [255.0] * 3
        tex = pbr.get('baseColorTexture')
        if tex:
            name = j['images'][j['textures'][tex['index']]['source']].get('name', '')
            png = os.path.join(pictures, name + '.png')
            if os.path.exists(png):
                with Image.open(png) as pic:
                    mean = ImageStat.Stat(pic.convert('RGB')).mean
        pbr['baseColorFactor'] = [round(min(1.0, linear(t) / max(linear(a), 1e-4)), 4) for t, a in zip(tone, mean)] + [pbr.get('baseColorFactor', [1, 1, 1, 1])[3]]
    _write(dst, j, binary)


def sources(rooms, romfs, work, pier='area09/t006r0301_00'):
    """Let's Go's pieces a quay room is made of, converted once into `work`/quay: the harbour pier's kerb tiles, block and sea rocks, the harbour sea, the gate's plain
    wall picture, one cell of the S.S. Anne deck's handrail with its post, and the ship. `rooms`: the rooms importer (its model reader and piece writer)."""
    from PIL import Image

    import bntx
    import gf2glb
    import gfbmdl
    import gfpak
    import room_cover
    d = os.path.join(work, 'quay')
    os.makedirs(d, exist_ok=True)

    def pack(folder, name):
        entries = [b for _, b in gfpak.read(os.path.join(romfs, 'bin', 'archive', 'field', folder, name + '.gfpak'))]
        texdir = os.path.join(d, 'tex_' + folder)      # a model's pictures are its area's: the area pack's, as the field import reads them
        if not os.path.isdir(texdir):
            bntx.export_once([b for _, b in gfpak.read(os.path.join(romfs, 'bin', 'archive', 'field', folder + '.gfpak'))] + entries, texdir)
        return next(b for b in entries if b[:4] == b'\x20\x00\x00\x00' and gfbmdl.load(b)['groups']), texdir

    def across(tris):
        pts = [t[2][0][v] for t in tris for v in t[1]]
        return max(max(p[i] for p in pts) - min(p[i] for p in pts) for i in (0, 2))

    folder, name = pier.split('/')
    data, texdir = pack(folder, name)
    out = dict(rail_pictures=None)
    model = rooms.Model(romfs, pier, data=data)
    out['rocks'] = []
    for k in range(1, 5):
        bone = next((i for i, b in enumerate(model.m['bones']) if b['name'].endswith('sea_rock0%d_group' % k)), None)
        # one lump of the group (the group holds many rocks along the whole pier): the middle one by size
        lumps = sorted((model.triangles([o]) for o in (model.split(bone) or [bone])), key=len) if bone is not None else []
        lumps = [t for t in lumps if across(t) <= 6 * rooms.UNIT]      # (a group that does not part is a whole line of rocks: none of it is one lump)
        tris = lumps[len(lumps) // 2] if lumps else []
        if tris:
            pts = [t[2][0][v] for t in tris for v in t[1]]
            middle = [(min(p[i] for p in pts) + max(p[i] for p in pts)) / 2 for i in (0, 2)]
            path = os.path.join(d, 'rock%d.glb' % k)
            rooms.write_piece(model, texdir, tris, path, (middle[0], min(p[1] for p in pts), middle[1]))
            out['rocks'].append(path)
    with Image.open(os.path.join(texdir, 'tile03_01_area09.png')) as sheet:
        rows = os.path.join(d, 'white_tiles.png')
        sheet.crop((0, sheet.height * 11 // 32, sheet.width, sheet.height)).save(rows)      # the sheet's white row under its orange one
    out.update(tile_sheet=rows, sheet_tiles=(3, 1), bed_picture=os.path.join(texdir, 'block01_area09.png'))

    data, texdir = pack('area09', 'sea_00')
    sea = gfbmdl.load(data)
    out['sea'] = None
    for mat in sea['materials']:
        have = mat.get('colors', {})
        if 'Base_Color2' in have and 'WaterNetTex01_Color' in have:
            picture = gf2glb.tex_name(sea, mat, gf2glb.SLOTS[gf2glb.KIND_WATER][0])
            png = picture and os.path.join(texdir, picture + '.png')
            if png and os.path.exists(png):
                out['sea'] = dict(picture=png, cells=6.0, color=[round(float(v), 4) for v in have['Base_Color2'][:3]],
                                  net_color=[round(float(v), 4) for v in have['WaterNetTex01_Color'][:3]])
                break

    gate = rooms.textures_for(romfs, 't011g01', work)
    out.update(wall_picture=os.path.join(gate, 'wall01_com_gate.png'), wall_cells=2.0)

    deck = rooms.textures_for(romfs, 't006r0306', work)
    whole = os.path.join(d, 'deck.glb')
    gf2glb.convert(os.path.join(romfs, 'bin', 'field', 'model', 't006r0306', 't006r0306_00.gfbmdl'), deck, whole, root=(0.0, 0.0, 1.0 / rooms.UNIT))
    meshes = rooms.handrail_meshes(whole)
    box = room_cover.rail_box(whole, meshes, 1.0 / rooms.UNIT)
    bar, post = os.path.join(d, 'rail_bar.glb'), os.path.join(d, 'rail_post.glb')
    room_cover.straight_run(whole, bar, meshes=meshes, box=box, scale=1.0 / rooms.UNIT)
    room_cover.straight_run(whole, post, meshes=meshes, box=(box[0] + 0.4, box[0] + 0.6, box[2], box[3]), scale=1.0 / rooms.UNIT)
    out.update(rail_bar=bar, rail_post=post, rail_pictures=deck)

    demo = os.path.join(romfs, 'bin', 'demo', 'res', 'ev0440_ship', 'bg', 'model')
    ships = os.path.join(d, 'tex_ship')
    if not os.path.isdir(ships):
        for f in sorted(os.listdir(demo)):
            if f.endswith('.bntx'):
                with open(os.path.join(demo, f), 'rb') as fh:
                    bntx.export(fh.read(), ships)
    ferry = os.path.join(d, 'ferry.glb')
    gf2glb.convert(os.path.join(demo, 'ev0440_bg02_ship.gfbmdl'), ships, ferry, root=(0.0, 0.0, 1.0 / rooms.UNIT), place=((0.0, 0.0, 0.0), 0.0))
    out['ferry'] = ferry
    return out
