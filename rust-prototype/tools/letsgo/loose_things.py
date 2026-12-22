"""One rule (batch 6 beside FireRed, L3 L5 L8 L9): a small thing of the model stands only where FireRed has a thing of its kind. A boulder, a board, a bench or a
lamp whose whole foot lies on ground one walks on, or along a post fence, is nothing of FireRed's: it is not drawn. The rocks were never cut outdoors (the
walk-through census counts no rock), and a thing covering less than half a walked cell was left."""
import collections
import json
import struct

import area_rules
import glb_stage
import harbour_rules
import low_over_walked
import scenery_kinds
import wet_rules
import world_fit

SMALL = 3.0      # tiles: a piece wider or deeper than this is a cliff or a wall, never a loose thing
UP = 0.3         # tiles: a piece not this tall is paving or a patch
PROPS = ('lamp', 'roadbench')      # the props the model strews along a way (a potted plant or a board keeps its own rules)


def may_go(material):
    kind = scenery_kinds.kind(material)
    if any(k in material.lower() for k in ('stair', 'step', 'kaidan')):
        return False
    return kind == 'rock' or (kind == 'prop' and any(k in material.lower() for k in PROPS))


def free_cells(fm, doors=()):
    """The cells FireRed has no rock, board or lamp on: grass, paving and tall grass one walks on, and its fences' cells."""
    w, cells = len(fm['tiles'][0]), fm.get('cells') or []
    fences = set(fm.get('fence_metatiles') or ())
    return {(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row)
            if (x, z) not in doors and (c in '.gp' or (c == 'X' and cells and cells[z * w + x] & 0x3ff in fences))}


def loose(pos, idx, free):
    """The first indices of the triangles of every loose piece: small, standing up, and no cell under it but `free` ones."""
    out = set()
    for g in low_over_walked._pieces(pos, idx):
        ps = [pos[idx[t + q]] for t in g for q in range(3)]
        x0, x1 = min(p[0] for p in ps), max(p[0] for p in ps)
        z0, z1 = min(p[2] for p in ps), max(p[2] for p in ps)
        if x1 - x0 > SMALL or z1 - z0 > SMALL or max(p[1] for p in ps) - min(p[1] for p in ps) < UP:      # (by its own height: the height map takes a rock's top for ground)
            continue
        under = {(x, z) for x in range(area_rules.cell_of(x0 + 0.05, z0)[0], area_rules.cell_of(x1 - 0.05, z0)[0] + 1)
                 for z in range(area_rules.cell_of(x0, z0 + 0.05)[1], area_rules.cell_of(x0, z1 - 0.05)[1] + 1)}
        if under and under <= free:
            out |= set(g)
    return out


def drop_file(path, free):
    """The file without its loose rocks and props; the number of triangles taken."""
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    taken = 0
    uses = collections.Counter(nd['mesh'] for nd in j['nodes'] if 'mesh' in nd)
    for i, m in list(low_over_walked._nodes(j)):
        nd = j['nodes'][i]
        prims = [dict(p, attributes=dict(p['attributes'])) for p in j['meshes'][nd['mesh']]['primitives']]
        before = taken
        for p in prims:
            mat = j['materials'][p['material']].get('name', '') if 'material' in p else ''
            if 'indices' not in p or not may_go(mat):
                continue
            pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in harbour_rules._accessor(j, bytes(b), start, p['attributes']['POSITION'])]
            idx = [k[0] for k in harbour_rules._accessor(j, bytes(b), start, p['indices'])]
            gone = loose(pos, idx, free)
            if not gone:
                continue
            keep = [k for t in range(0, len(idx) - 2, 3) if t not in gone for k in idx[t:t + 3]]
            taken += len(gone)
            keep = keep or idx[:1] * 3      # (an emptied primitive keeps one triangle of no size)
            p['indices'] = wet_rules._append(j, b, start, [(k,) for k in keep], None, indices=True)
        if taken == before:
            continue
        mesh = dict(j['meshes'][nd['mesh']], primitives=prims)
        if uses[nd['mesh']] > 1:      # one thing drawn at several places: only this one loses it
            uses[nd['mesh']] -= 1
            j['meshes'].append(mesh)
            nd['mesh'] = len(j['meshes']) - 1
        else:
            j['meshes'][nd['mesh']] = mesh
    if taken:
        b.extend(b'\0' * ((4 - (len(b) - start) % 4) % 4))
        j['buffers'][0]['byteLength'] = len(b) - start
        js = json.dumps(j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        binary = bytes(b[start:])
        head = struct.pack('<II', len(js), 0x4E4F534A) + js
        glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, 12 + len(head) + 8 + len(binary)) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return taken
