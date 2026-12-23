"""2.0.0: one zone's model from Let's Go's own pieces (FORM.md: models/<zone>.glb and pictures/<hash>.ktx2).

The model is the source's, whole: nothing is moved to any other game's plan. Its vertices are written as positions in cells of the zone (1 unit =
1 cell, y up), every material keeps every setting (make_materials) in `extras.lg_world`, and every picture it names is written once in
`pictures/`, named by its content and the sampler it is read with, so two zones that wear a picture name one file.

An area's model holds several zones: each of its triangles goes to the one of them whose box its middle is in or nearest to, so none is lost
past a wall and none is drawn twice.
"""
import hashlib
import json
import os
import struct
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import bntx  # noqa: E402
import gf2glb  # noqa: E402
import gfbmdl  # noqa: E402
import gfpak  # noqa: E402
import goes_on  # noqa: E402
import make_materials  # noqa: E402
import mips  # noqa: E402

PICTURES = 'pictures'
UNITS = 100.0                                   # Let's Go units in one cell
SKIPPED = gf2glb.SKIP_SHADERS                   # pieces that only cast a shadow: not drawn
WRAP = {0: 10497, 1: 33071, 2: 33648}           # Let's Go's wrap: repeat, clamp, mirror
# A vertex attribute's kind in the source, and its name and width in the made file.
ATTRIBUTES = {1: ('NORMAL', 3), 3: ('TEXCOORD_0', 2), 4: ('TEXCOORD_1', 2), 5: ('_UV2', 2), 6: ('_UV3', 2), 7: ('COLOR_0', 4)}


def distance(box, x, z):
    """How far (x, z), in the area's cells, lies outside `box` (x0, z0, width, height); 0 inside."""
    x0, z0, w, h = box
    dx, dz = max(x0 - x, 0.0, x - (x0 + w)), max(z0 - z, 0.0, z - (z0 + h))
    return dx * dx + dz * dz


def owner(boxes, x, z):
    """The zone of `boxes` ({zone: box}) that takes a triangle whose middle is (x, z): inside or nearest; of two as near, the first by name."""
    return min(sorted(boxes), key=lambda name: distance(boxes[name], x, z))


def _turn(rx, ry, rz, p):
    x, y, z, w = gf2glb.quat_xyz(rx, ry, rz)
    tx, ty, tz = 2 * (y * p[2] - z * p[1]), 2 * (z * p[0] - x * p[2]), 2 * (x * p[1] - y * p[0])
    return (p[0] + w * tx + y * tz - z * ty, p[1] + w * ty + z * tx - x * tz, p[2] + w * tz + x * ty - y * tx)


def placed(bones, bone, p, direction=False):
    """`p`, given in the frame of part `bone`, in the model's own frame (each part's scale, turn and move, up to the root)."""
    seen = set()
    while 0 <= bone < len(bones) and bone not in seen:
        seen.add(bone)
        b = bones[bone]
        if not direction:
            p = tuple(c * s for c, s in zip(p, b['scale']))
        if any(b['rot']):
            p = _turn(*b['rot'], p)
        if not direction:
            p = tuple(c + t for c, t in zip(p, b['trans']))
        bone = b['parent']
    return tuple(p)


class Pictures:
    """The world's one folder of pictures: each written once under the name of its bytes and sampler."""

    def __init__(self, world, source):
        self.world, self.source, self.made = world, source, {}      # source(name) -> the PNG or KTX2 bytes, or None

    def uri(self, name, sampler):
        key = (name, json.dumps(sampler, sort_keys=True))
        if key not in self.made:
            data = self.source(name)
            if data is None:
                self.made[key] = None
            else:
                data = mips.picture(data, name)
                uri = '%s/%s.ktx2' % (PICTURES, hashlib.sha256(data + key[1].encode()).hexdigest()[:24])
                into = os.path.join(self.world, uri)
                if not os.path.isfile(into):
                    os.makedirs(os.path.dirname(into), exist_ok=True)
                    tmp = '%s.%d.part' % (into, os.getpid())
                    with open(tmp, 'wb') as f:
                        f.write(data)
                    os.replace(tmp, into)
                self.made[key] = uri
        return self.made[key]


def zone_glb(model, materials, pictures, zone, boxes):
    """(the bytes of models/<zone>.glb, the names of the pictures it could not find). `model`: gfbmdl.load's; `materials`: make_materials.settings
    of the same file; `boxes`: {zone: (x0, z0, width, height) in the area's cells} of every zone drawn from this model."""
    ox, oz = boxes[zone][:2]
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[])], nodes=[], meshes=[], materials=[], textures=[], images=[], samplers=[],
             accessors=[], bufferViews=[])
    binary, missing, textures, made = bytearray(), [], {}, {}

    def acc(values, width, comp=5126, target=None, minmax=False):
        flat = [v for row in values for v in row] if width > 1 else list(values)
        data = struct.pack('<%d%s' % (len(flat), 'f' if comp == 5126 else 'I'), *flat)
        view = dict(buffer=0, byteOffset=len(binary), byteLength=len(data))
        if target:
            view['target'] = target
        j['bufferViews'].append(view)
        binary.extend(data)
        a = dict(bufferView=len(j['bufferViews']) - 1, componentType=comp, count=len(values), type={1: 'SCALAR', 2: 'VEC2', 3: 'VEC3', 4: 'VEC4'}[width])
        if minmax:
            a['min'], a['max'] = [min(r[c] for r in values) for c in range(width)], [max(r[c] for r in values) for c in range(width)]
        j['accessors'].append(a)
        return len(j['accessors']) - 1

    def texture(name, params):
        wraps = [WRAP.get(params.get(str(i), 0), 10497) for i in (1, 2)]
        sampler = dict(wrapS=wraps[0], wrapT=wraps[1], magFilter=9729, minFilter=9987)
        uri = pictures.uri(name, sampler)
        if uri is None:
            if name not in missing:
                missing.append(name)
            return -1
        if (uri, *wraps) not in textures:
            if sampler not in j['samplers']:
                j['samplers'].append(sampler)
            j['images'].append(dict(uri='../' + uri, mimeType=mips.MIME, name=name))      # from models/<zone>.glb
            j['textures'].append(dict(source=len(j['images']) - 1, sampler=j['samplers'].index(sampler)))
            textures[(uri, *wraps)] = len(j['textures']) - 1
        return textures[(uri, *wraps)]

    def material(index):
        if index not in made:
            s = materials[index]
            maps = [dict(slot=m['slot'], name=m['picture'], sampler=m['sampler'], texture=texture(m['picture'], m['sampler']) if m['picture'] else -1)
                    for m in s['maps']]
            out = dict(name=s['name'], pbrMetallicRoughness=dict(metallicFactor=0.0, roughnessFactor=1.0), extras=dict(lg_world=dict(s, maps=maps)))
            first = next((m['texture'] for m in maps if m['texture'] >= 0), None)
            if first is not None:
                out['pbrMetallicRoughness']['baseColorTexture'] = dict(index=first)
            if s['switches'].get('DiscardEnable'):
                out['alphaMode'] = 'MASK'
            made[index] = len(j['materials'])
            j['materials'].append(out)
        return made[index]

    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        n, cols = gf2glb.decode_vertices(mesh)
        bones = model['bones']
        area = [placed(bones, group['bone'], v[:3]) for v in cols[0]]      # Let's Go units, the area's own frame
        pos = [(x / UNITS - ox, y / UNITS, z / UNITS - oz) for x, y, z in area]
        primitives = []
        for poly in mesh['polys']:
            if (model['materials'][poly['material']]['shader'] or '') in SKIPPED:
                continue
            f = poly['faces']
            kept = []
            for t in range(0, len(f) - 2, 3):
                tri = f[t:t + 3]
                mid = [sum(area[v][c] for v in tri) / 3 / UNITS for c in (0, 2)]
                if owner(boxes, *mid) == zone:
                    kept.append(tri)
            if not kept:
                continue
            order = sorted({v for tri in kept for v in tri})      # this primitive's own vertices alone
            at = {v: i for i, v in enumerate(order)}
            attributes = dict(POSITION=acc([pos[v] for v in order], 3, target=34962, minmax=True))
            for kind, (name, width) in ATTRIBUTES.items():
                if kind not in cols:
                    continue
                rows = [tuple(cols[kind][v][:width]) for v in order]
                if kind == 1:
                    rows = [placed(bones, group['bone'], r, direction=True) for r in rows]
                if kind == 7:
                    rows = [tuple(c / 255.0 for c in r) for r in rows]
                attributes[name] = acc(rows, width, target=34962)
            primitives.append(dict(attributes=attributes, material=material(poly['material']),
                                   indices=acc([at[v] for tri in kept for v in tri], 1, comp=5125, target=34963)))
        if primitives:
            j['meshes'].append(dict(primitives=primitives))
            j['nodes'].append(dict(name=bones[group['bone']]['name'] if group['bone'] < len(bones) else 'mesh', mesh=len(j['meshes']) - 1))
            j['scenes'][0]['nodes'].append(len(j['nodes']) - 1)
    j['buffers'] = [dict(byteLength=len(binary))]
    for key in [k for k, v in j.items() if v == []]:
        del j[key]
    text = json.dumps(j, separators=(',', ':'), sort_keys=True).encode()
    text += b' ' * (-len(text) % 4)
    binary.extend(bytes(-len(binary) % 4))
    head = struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(binary)) + struct.pack('<II', len(text), 0x4E4F534A)
    return head + text + struct.pack('<II', len(binary), 0x004E4942) + bytes(binary), missing


def read_source(romfs, source, work):
    """(model, materials, pictures' source) of a zone's `source`: {"pack": "<area>/<model>"} in the field's area packs, or {"room":
    "<folder>/<model>"} among the loose field models, with the pictures the pack or folder holds (decoded into `work`)."""
    if 'pack' in source:
        area, name = source['pack'].split('/')
        field = os.path.join(romfs, 'bin', 'archive', 'field')
        files = gfpak.read(os.path.join(field, area, name + '.gfpak'))
        data = max((d for _, d in files if d[:4] != b'BNTX'), key=len)      # the model is the pack's largest file that is no picture
        # The area's shared pictures, then the model's own.
        sheets = [d for _, d in gfpak.read(os.path.join(field, area + '.gfpak')) + files if d[:4] == b'BNTX']
    else:
        folder, name = source['room'].split('/')
        top = os.path.join(romfs, 'bin', 'field', 'model', folder)
        with open(os.path.join(top, name + '.gfbmdl'), 'rb') as f:
            data = f.read()
        pack = os.path.join(romfs, 'bin', 'archive', 'field', folder + '.gfpak')      # a room's pictures lie in the pack of its folder's name
        sheets = [d for _, d in gfpak.read(pack) if d[:4] == b'BNTX'] if os.path.isfile(pack) else []
        for f in sorted(os.listdir(top)):
            if f.endswith('.bntx'):
                with open(os.path.join(top, f), 'rb') as sheet:
                    sheets.append(sheet.read())
    out = tempfile.mkdtemp(dir=work)
    for sheet in sheets:
        bntx.export(sheet, out)

    def picture(wanted):
        path = os.path.join(out, wanted + '.png')
        if not os.path.isfile(path):
            return None
        with open(path, 'rb') as f:
            return f.read()
    return gfbmdl.load(data), make_materials.settings(data), picture


def zones_of(world):
    """{zone: its file} of the made world's zones folder."""
    top = os.path.join(world, 'zones')
    out = {}
    for f in sorted(os.listdir(top)):
        if f.endswith('.json'):
            with open(os.path.join(top, f), encoding='utf-8') as fh:
                out[f[:-len('.json')]] = json.load(fh)
    return out


def make_world(romfs, world, work, log=print):
    """models/<zone>.glb for every zone file that has a `source`. A zone a stopped run finished (its record in `.made`, every file at its size) is
    taken as it is (goes_on). Returns the zones made now."""
    zones = zones_of(world)
    sources = {}
    for name, zone in zones.items():
        if zone.get('source'):
            sources.setdefault(json.dumps(zone['source'], sort_keys=True), {})[name] = (*zone['origin'], zone['width'], zone['height'])
    made = []
    os.makedirs(os.path.join(world, 'models'), exist_ok=True)
    for key, boxes in sources.items():
        left = [z for z in boxes if not (goes_on.on() and goes_on.read_model(world, z))]
        if not left:
            continue
        model, materials, source = read_source(romfs, json.loads(key), work)
        pictures = Pictures(world, source)
        for name in left:
            data, missing = zone_glb(model, materials, pictures, name, boxes)
            path = os.path.join(world, 'models', name + '.glb')
            with open(path + '.part', 'wb') as f:
                f.write(data)
            os.replace(path + '.part', path)
            n = struct.unpack_from('<I', data, 12)[0]
            worn = [i['uri'][len('../'):] for i in json.loads(data[20:20 + n]).get('images', [])]
            if missing:
                log('world: %s names picture(s) its files do not hold: %s' % (name, ', '.join(missing)))
            if goes_on.on():
                goes_on.record_model(world, name, {}, ['models/%s.glb' % name] + worn)
            made.append(name)
            log('world: %s made (%d pictures)' % (name, len(worn)))
    return made
