"""route17-lamps (BUG-17d24401): the red street lamps FireRed draws along the Cycling Road. Each lamp is three cells high on FireRed's sheet; its foot
(secondary/celadon_city 0x333 with the head to the east, 0x335 with the head to the west) takes Let's Go's own road light (road017_00, `roadlight01`) in
FireRed's red. Let's Go's own stand every ten rows at two other columns. The fence run of the lamp's column stays as it is."""
import hashlib
import json
import math
import os
import struct

import gf2glb
import glb_merge
import glb_stage

FEET = {0x333: 1, 0x335: -1}      # secondary/celadon_city: the foot's metatile -> the way its head reaches (x)
RED = (197 / 255, 74 / 255, 65 / 255, 1.0)      # FireRed's lamp
MODEL = 'road017_00'
MATERIAL = 'roadlight01'


def lamp_cells(fm):
    """[(x, z, way)]: the cells FireRed draws a lamp's foot on, and the way (+1 east, -1 west) its head reaches."""
    if 'secondary/celadon_city' not in (fm.get('tilesets') or []):
        return []
    w = len(fm['tiles'][0])
    return [(i % w, i // w, FEET[v & 0x3ff]) for i, v in enumerate(fm['cells']) if v & 0x3ff in FEET]


def one_lamp(wparts):
    """(parts, (x, z) of its post, way its head reaches) of ONE of a model's road lights (`wparts`): the one whose foot plate lies furthest east."""
    ends = lambda p, i: (min(v[i] for v in p['verts']), max(v[i] for v in p['verts']))
    feet = [p for p in wparts if ends(p, 1)[0] < 0.02 and ends(p, 1)[1] < 0.2]
    if not feet:
        return [], None, 0
    east = max(feet, key=lambda p: (sum(ends(p, 0)), -sum(ends(p, 2))))
    at = tuple(sum(ends(east, i)) / 2 for i in (0, 2))
    parts = [p for p in wparts if all(abs(v[0] - at[0]) <= 1.0 and abs(v[2] - at[1]) <= 0.6 for v in p['verts'])]
    top = max((v for p in parts for v in p['verts']), key=lambda v: (v[1], abs(v[0] - at[0])))
    head = [v[0] for p in parts for v in p['verts'] if v[1] > top[1] - 0.6]
    return parts, at, 1 if (min(head) + max(head)) / 2 > at[0] else -1


def lets_go_road_lamp(models, row, scale, work):
    """(file, way): Let's Go's own road light of `row`'s model, its post's foot at the origin; None when the model has none."""
    rec = models.get(row['area'], row['model'], (row['root'][0], row['root'][1], scale))
    mine = [p for p in rec['wparts'] if any(MATERIAL in (m or '') for m in p['mats'])]
    parts, at, way = one_lamp(mine)
    if not parts:
        return None
    skip = {(q['group'], q['first']) for q in rec['wparts']} - {(p['group'], p['first']) for p in parts}
    out = os.path.join(work, 'road_lamp_letsgo.glb')
    gf2glb.convert(rec['tmp'], rec['texdir'], out, root=(rec['root'][0] - at[0], rec['root'][1] - at[1], scale), skip_parts=skip)
    return out, way


def read_json(path):
    with open(path, 'rb') as f:
        data = f.read()
    return json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])


def _paint(path):
    """Every material of the file in FireRed's red, without its picture."""
    with open(path, 'rb') as f:
        data = f.read()
    n = struct.unpack_from('<I', data, 12)[0]
    j = json.loads(data[20:20 + n])
    for m in j.get('materials', []):
        pbr = m.setdefault('pbrMetallicRoughness', {})
        pbr.pop('baseColorTexture', None)
        pbr['baseColorFactor'] = list(RED)
    body = json.dumps(j, separators=(',', ':')).encode()
    body += b' ' * (-len(body) % 4)
    rest = data[20 + n:]
    glb_stage.put(path, struct.pack('<4sII', b'glTF', 2, 20 + len(body) + len(rest)) + struct.pack('<I4s', len(body), b'JSON') + body + rest)


def scenes(out, mid, fm, ground, lamp):
    """The map's lamps in one file, `<map>_lamps.glb`: `lamp` = (file, way) of one lamp with its post's foot at the origin, `ground(x, z)` the height
    there. [] on a map that draws none, or without a lamp."""
    feet = lamp_cells(fm)
    if not feet or not lamp:
        return []
    raw, way = lamp
    turned = os.path.join(out, '%s_lamp_turned.glb' % mid)
    from import_letsgo_field import wrap_glb
    wrap_glb(raw, turned, (0.0, 0.0, 0.0), math.pi, name='road_lamp_turned')
    sources = [(file, [(float(x), round(ground(x, z), 3), float(z)) for x, z, w in feet if w == its]) for file, its in ((raw, way), (turned, -way))]
    dst = os.path.join(out, '%s_lamps.glb' % mid)
    glb_merge.merge([s for s in sources if s[1]], dst)
    os.remove(turned)
    _paint(dst)
    with open(dst, 'rb') as f:
        sha = hashlib.sha256(f.read()).hexdigest()
    return [dict(path='letsgo/%s' % os.path.basename(dst), source="%s's own road light in FireRed's red at the %d feet FireRed draws" % (MODEL, len(feet)), sha256=sha)]
