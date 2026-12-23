"""indigo-plank-stacks (BUG-c5c797c2): FireRed's gate pillars at the League have flat caps. Let's Go's `pillar01` carries a stub of its roof-tile shaft above the
stone cap, which read as a stack of planks. The stub goes and the cap is closed flat.

Tiles throughout; the file carries them through its `letsgo_root` node."""
import re
import struct

import scene_fit
import scene_ground

PILLAR = re.compile(r'pillar01_\d\d')
NEAR = 0.02       # a triangle that starts this near the cap's top is above it
BLOCK = 0.35      # the cap block: the stone this far under its top


def _cap(name):
    return 'build01' in name


def _stub(name):
    return 'rooftile' in name


def cut(path, log=print, name=''):
    """Every pillar of the file ends at the top of its stone: its shaft's triangles above go and a flat lid covers the stone's block. True when changed."""
    j, blob = scene_ground._read(path)
    if not any(PILLAR.search(n.get('name', '')) for n in j.get('nodes', [])):
        return False
    root = next((n for n in j['nodes'] if n.get('name') == 'letsgo_root'), None)
    if root is None:
        return False
    tx, _, tz = root.get('translation', [0.0, 0.0, 0.0])
    sc = root.get('scale', [1.0])[0]
    body = bytes(blob)
    pillars = {}      # the pillar's name: its primitives, as (primitive, material name, attribute names, widths, vertices in the file's units, indices)
    for node in j['nodes']:
        got = PILLAR.search(node.get('name', ''))
        if not got or 'mesh' not in node:
            continue
        for prim in j['meshes'][node['mesh']]['primitives']:
            attrs = prim['attributes']
            keys = ['POSITION'] + [k for k in sorted(attrs) if k != 'POSITION']
            cols = {k: scene_fit._accessor(j, body, attrs[k]) for k in keys}
            widths = [len(cols[k][0]) for k in keys]
            verts = [[c for k in keys for c in cols[k][i]] for i in range(len(cols['POSITION']))]
            idx = [i[0] for i in scene_fit._accessor(j, body, prim['indices'])] if 'indices' in prim else list(range(len(verts)))
            pillars.setdefault(got.group(0), []).append((prim, j['materials'][prim['material']].get('name', ''), keys, widths, verts, idx))
    done = []
    for pillar, prims in sorted(pillars.items()):
        stone = [verts[i] for _, mat, _, _, verts, idx in prims if _cap(mat) for i in idx]      # (the drawn ones: a list of vertices may be shared)
        if not stone:
            continue
        top = max(v[1] * sc for v in stone)
        block = [v for v in stone if v[1] * sc >= top - BLOCK]
        x0, x1 = min(v[0] for v in block), max(v[0] for v in block)
        z0, z1 = min(v[2] for v in block), max(v[2] for v in block)
        gone, lid_on = 0, next(p for p in prims if _cap(p[1]))
        for p in prims:
            prim, mat, keys, widths, verts, idx = p
            out = []
            for t in range(0, len(idx) - 2, 3):
                tri = idx[t:t + 3]
                if _stub(mat) and min(verts[i][1] * sc for i in tri) >= top - NEAR:
                    gone += 1
                else:
                    out += tri
            p_idx = out or [0, 0, 0]
            if p is lid_on:
                continue
            if len(out) != len(idx):
                prim['indices'] = scene_ground._add(j, blob, struct.pack('<%dI' % len(p_idx), *p_idx), 'SCALAR', 5125, 34963, len(p_idx))
        if not gone:
            continue
        prim, mat, keys, widths, verts, idx = lid_on
        new, out = [list(v) for v in verts], list(idx)
        base = len(new)
        for (x, z), uv in zip(((x0, z0), (x0, z1), (x1, z1), (x1, z0)), ((0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0))):
            v = list(verts[0])
            v[0], v[1], v[2] = x, top / sc, z
            at = 3
            for k, wd in zip(keys[1:], widths[1:]):
                if k == 'NORMAL':
                    v[at:at + 3] = [0.0, 1.0, 0.0]
                elif k.startswith('TEXCOORD'):
                    v[at:at + 2] = uv
                at += wd
            new.append(v)
        out += [base, base + 1, base + 2, base, base + 2, base + 3]      # (wound to face up)
        pos = 0
        for k, wd in zip(keys, widths):
            raw = b''.join(struct.pack('<%df' % wd, *v[pos:pos + wd]) for v in new)
            mm = ([min(v[c] for v in new) for c in range(3)], [max(v[c] for v in new) for c in range(3)]) if k == 'POSITION' else None
            prim['attributes'][k] = scene_ground._add(j, blob, raw, {2: 'VEC2', 3: 'VEC3', 4: 'VEC4'}[wd], 5126, 34962, len(new), mm)
            pos += wd
        prim['indices'] = scene_ground._add(j, blob, struct.pack('<%dI' % len(out), *out), 'SCALAR', 5125, 34963, len(out))
        done.append(pillar)
    if not done:
        return False
    scene_ground._write(path, j, blob)
    log(f'flat_caps: {name}: {", ".join(done)}: the shaft above the stone cap is gone (BUG-c5c797c2)')
    return True
