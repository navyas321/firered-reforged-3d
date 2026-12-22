"""one-sea (BUG-18d92d0a): the game lays the sea as one sheet over FireRed's sea cells and past the sea borders, so a sea map's made files draw no
open sea of their own: the donor's sea sheets, frames and wave cards go, the shore's foam strips (`<map>_foam.glb`, rule W6) stay. `<map>_water.glb`
keeps one triangle of no area in the sea's material: the game takes the water's look from that file, and draws nothing of it."""
import collections
import hashlib
import json
import os
import struct

import glb_stage
import harbour_rules
import low_over_walked
import scenery_kinds
import wet_rules

SEA = -0.5          # tiles: the sea's level in a map's files
NEAR = 0.2          # a sheet or wave card this near it is the sea's; water higher or lower is inland


def block_is_water(maps, fm, block):
    """presentation's world_fill::block_is_water: every cell of `fm` showing the metatile is water; a block `fm` shows nowhere is judged by the other maps
    of its primary tileset."""
    def judge(m):
        wet = dry = False
        for c, ch in zip(m.get('cells') or (), ''.join(m['tiles'])):
            if c & 0x3ff == block:
                if ch == 'W':
                    wet = True
                else:
                    dry = True
        return wet and not dry if wet or dry else None
    got = judge(fm)
    if got is not None:
        return got
    primary = (fm.get('tilesets') or [None])[0]
    others = [judge(m) for m in maps.values() if (m.get('tilesets') or [None])[0] == primary and block < 0x280]
    others = [v for v in others if v is not None]
    return bool(others) and all(others)


def is_sea_map(maps, fm, entry):
    """A map the game's sea lies round: its border is water (all four blocks), or its manifest names sea edges."""
    border = fm.get('border') or []
    return bool(entry.get('sea_edges')) or (len(border) == 4 and all(block_is_water(maps, fm, b & 0x3ff) for b in border))


def _sea_water(material):
    return scenery_kinds.kind(material) == 'water' and not scenery_kinds.is_sea_rock(material)


def drop_file(path, carrier=False):
    """Takes the sea's water triangles out of one glb (`carrier`: one of them stays with no area, for the look); how many went."""
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    uses = collections.Counter(nd['mesh'] for nd in j['nodes'] if 'mesh' in nd)
    gone, kept = 0, False
    for i, m in list(low_over_walked._nodes(j)):
        nd = j['nodes'][i]
        prims, touched = [], False
        for p in j['meshes'][nd['mesh']]['primitives']:
            mat = j['materials'][p['material']].get('name', '').split('|')[0] if 'material' in p else ''
            if 'indices' not in p or not _sea_water(mat):
                prims.append(p)
                continue
            pos = harbour_rules._accessor(j, bytes(b), start, p['attributes']['POSITION'])
            idx = [k[0] for k in harbour_rules._accessor(j, bytes(b), start, p['indices'])]
            keep, out = [], 0
            for t in range(0, len(idx) - 2, 3):
                ks = idx[t:t + 3]
                if all(abs(m[1][0] * pos[k][0] + m[1][1] * pos[k][1] + m[1][2] * pos[k][2] + m[1][3] - SEA) <= NEAR for k in ks):
                    out += 1
                else:
                    keep += ks
            if not out:
                prims.append(p)
                continue
            gone += out
            touched = True
            if not keep and carrier and not kept:
                keep, kept = [idx[0]] * 3, True
            if keep:
                prims.append(dict(p, indices=wet_rules._append(j, b, start, [(k,) for k in keep], None, indices=True)))
        if not touched:
            continue
        mesh = dict(j['meshes'][nd['mesh']], primitives=prims)
        if not prims:
            uses[nd['mesh']] -= 1
            del nd['mesh']
        elif uses[nd['mesh']] > 1:
            uses[nd['mesh']] -= 1
            j['meshes'].append(mesh)
            nd['mesh'] = len(j['meshes']) - 1
        else:
            j['meshes'][nd['mesh']] = mesh
    if gone:
        b.extend(b'\0' * ((4 - (len(b) - start) % 4) % 4))
        j['buffers'][0]['byteLength'] = len(b) - start
        js = json.dumps(j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        binary = bytes(b[start:])
        head = struct.pack('<II', len(js), 0x4E4F534A) + js
        glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, 12 + len(head) + 8 + len(binary)) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return gone


def apply(out, entry, fm, maps, log=print, mid=''):
    """The step over one map's written scene files; `entry` is its scenery.json entry (hashes set). Returns how many triangles went."""
    if not is_sea_map(maps, fm, entry):
        return 0
    total = 0
    for e in entry.get('scenes', []):
        f = os.path.join(out, os.path.basename(e['path']))
        if f.endswith('_foam.glb') or not f.endswith('.glb') or not os.path.exists(f):
            continue
        n = drop_file(f, carrier=f.endswith('_water.glb'))
        if n:
            total += n
            with open(f, 'rb') as fh:
                e['sha256'] = hashlib.sha256(fh.read()).hexdigest()
    if total:
        log('%s: one sea: %d sea triangle(s) left to the game\'s one sheet' % (mid, total))
    return total
