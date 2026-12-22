"""cerulean-pieces: a map's fills file holds one mesh node for every placed copy (a fence post, a tree, a tuft: thousands round Cerulean), and the game's frame time goes with the pieces drawn.
The last pass over a map joins them: one piece for each material in each CHUNK x CHUNK tiles (so what is off the screen is still left out), every copy's placement put
into its vertices. Pictures and materials are the file's own; `lg_crowns` runs move with their vertices. A mesh of more than SMALL triangles stays one mesh placed again
and again: copied into each place it would be tens of megabytes a map. So does a mesh with a material the field shader does not draw (no `lg` extras): the game hides such a
piece by itself when it stands between the camera and RED (`clear_near_eye`), while the field shader fades by the pixel, joined or not."""
import hashlib
import json
import math
import os
import struct

import glb_merge
import glb_stage
import world_fit

CHUNK = 16
SMALL = 1200     # triangles a mesh: the filler's trees, the fence, the tufts, flowers and stones that are most of the pieces
OUTDOOR = ('MAP_TYPE_TOWN', 'MAP_TYPE_CITY', 'MAP_TYPE_ROUTE', 'MAP_TYPE_OCEAN_ROUTE')


def _world(nodes, roots):
    """(node, matrix) of every node that holds a mesh."""
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in reversed(roots)]
    while stack:
        i, parent = stack.pop()
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nodes[i]))
        if 'mesh' in nodes[i]:
            yield nodes[i], m
        stack += [(c, m) for c in reversed(nodes[i].get('children', []))]


def _unit(v):
    length = math.sqrt(sum(c * c for c in v)) or 1.0
    return tuple(c / length for c in v)


def join(path, chunk=CHUNK, small=SMALL):
    """Join the pieces of one fills file in place. (pieces before, pieces after); a file with nothing to join is left as it is."""
    j, b = glb_merge.read(path)
    read = {}

    def rows(i):
        if i not in read:
            flat, width, ch = glb_merge.accessor_values(j, b, i)
            read[i] = [flat[k:k + width] for k in range(0, len(flat), width)]
        return read[i]
    same = {}      # materials that differ by name only are one; the name's first part (before '|') is what rules read
    for k, mat in enumerate(j.get('materials', [])):
        rest = {a: c for a, c in mat.items() if a != 'name'}
        same[k] = (mat.get('name', '').split('|')[0], json.dumps(rest, sort_keys=True))
    groups, before, kept = {}, 0, []

    def tris_of(mesh):
        return sum(j['accessors'][p.get('indices', p['attributes']['POSITION'])]['count'] // 3 for p in mesh['primitives'])
    for node, m in _world(j['nodes'], j['scenes'][j.get('scene', 0)]['nodes']):
        mesh = j['meshes'][node['mesh']]
        by_pixel = all('lg' in j['materials'][p['material']].get('extras', {}) if 'material' in p else False for p in mesh['primitives'])
        if tris_of(mesh) > small or not by_pixel:
            before += len(mesh['primitives'])
            kept.append((node['mesh'], m))
            continue
        at = (math.floor(m[0][3] / chunk), math.floor(m[2][3] / chunk))
        cof = [[m[(r + 1) % 3][(c + 1) % 3] * m[(r + 2) % 3][(c + 2) % 3] - m[(r + 1) % 3][(c + 2) % 3] * m[(r + 2) % 3][(c + 1) % 3] for c in range(3)] for r in range(3)]
        det = sum(m[0][c] * cof[0][c] for c in range(3))
        sign = -1.0 if det < 0 else 1.0
        for prim in mesh['primitives']:
            before += 1
            names = tuple(sorted(prim['attributes']))
            forms = tuple((n, j['accessors'][prim['attributes'][n]]['componentType'], j['accessors'][prim['attributes'][n]]['type'],
                           bool(j['accessors'][prim['attributes'][n]].get('normalized'))) for n in names)
            g = groups.setdefault((same.get(prim.get('material')), forms, prim.get('mode', 4), at),
                                  dict(material=prim.get('material'), attrs={n: [] for n in names}, index=[], crowns=[]))
            idx = [r[0] for r in rows(prim['indices'])] if 'indices' in prim else list(range(j['accessors'][prim['attributes']['POSITION']]['count']))
            used = sorted(set(idx))
            first = len(g['attrs']['POSITION'])
            new = {old: first + n for n, old in enumerate(used)}
            for name in names:
                got = rows(prim['attributes'][name])
                for v in used:
                    r = got[v]
                    if name == 'POSITION':
                        r = tuple(sum(m[a][c] * r[c] for c in range(3)) + m[a][3] for a in range(3))
                    elif name == 'NORMAL':
                        r = _unit(tuple(sign * sum(cof[a][c] * r[c] for c in range(3)) for a in range(3)))
                    elif name == 'TANGENT':
                        r = _unit(tuple(sum(m[a][c] * r[c] for c in range(3)) for a in range(3))) + (r[3] * sign,)
                    g['attrs'][name].append(r)
            tris = [idx[k:k + 3] for k in range(0, len(idx) - 2, 3)]
            g['index'] += [new[v] for t in tris for v in (t[::-1] if sign < 0 else t)]
            for start, count, trunk in (mesh.get('extras') or {}).get('lg_crowns', []):
                g['crowns'] += [(new[v], new[trunk]) for v in range(start, start + count) if v in new and trunk in new]
    stay = sum(len(j['meshes'][i]['primitives']) for i, _ in kept)
    if not groups or len(groups) + stay >= before:
        return before, before

    out = dict(j, nodes=[dict(name='fills', children=[])], meshes=[], accessors=[], bufferViews=[], scene=0, scenes=[dict(nodes=[0])])
    data = bytearray()

    def view(raw, target=None):
        data.extend(b'\0' * (-len(data) % 4))
        out['bufferViews'].append(dict(buffer=0, byteOffset=len(data), byteLength=len(raw), **({'target': target} if target else {})))
        data.extend(raw)
        return len(out['bufferViews']) - 1
    images = [dict(image, bufferView=view(b[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']]))
              for image in j.get('images', []) for v in (j['bufferViews'][image['bufferView']],)]
    if images:
        out['images'] = images

    def accessor(rows_, component, kind, normalized=False, box=False, target=34962):
        ch = glb_merge.COMPONENT[component]
        width = glb_merge.WIDTH[kind]
        size = struct.calcsize('<%d%s' % (width, ch))
        if size % 4 and target == 34962:      # a vertex column's elements lie on four-byte lines
            raise ValueError('%s: a vertex column of %d bytes an element' % (path, size))
        raw = struct.pack('<%d%s' % (len(rows_) * width, ch), *(c for r in rows_ for c in r))
        a = dict(bufferView=view(raw, target), componentType=component, count=len(rows_), type=kind)
        if normalized:
            a['normalized'] = True
        if box:
            a['min'] = [min(r[k] for r in rows_) for k in range(width)]
            a['max'] = [max(r[k] for r in rows_) for k in range(width)]
        out['accessors'].append(a)
        return len(out['accessors']) - 1
    for (_, forms, mode, _), g in groups.items():
        attrs = {n: accessor(g['attrs'][n], c, t, norm, box=n == 'POSITION') for n, c, t, norm in forms}
        prim = dict(attributes=attrs, indices=accessor([(i,) for i in g['index']], 5125, 'SCALAR', target=34963), mode=mode)
        if g['material'] is not None:
            prim['material'] = g['material']
        mesh = dict(name='fills', primitives=[prim])
        if g['crowns']:
            runs = []
            for v, trunk in sorted(g['crowns']):
                if runs and runs[-1][0] + runs[-1][1] == v and runs[-1][2] == trunk:
                    runs[-1][1] += 1
                else:
                    runs.append([v, 1, trunk])
            mesh['extras'] = dict(lg_crowns=runs)
        out['meshes'].append(mesh)
        out['nodes'].append(dict(name='fill', mesh=len(out['meshes']) - 1))
        out['nodes'][0]['children'].append(len(out['nodes']) - 1)
    copied = {}
    for index, m in kept:
        if index not in copied:
            mesh = json.loads(json.dumps(j['meshes'][index]))
            for prim in mesh['primitives']:
                for name, i in list(prim['attributes'].items()):
                    a = j['accessors'][i]
                    prim['attributes'][name] = accessor(rows(i), a['componentType'], a['type'], a.get('normalized', False), box=name == 'POSITION')
                if 'indices' in prim:
                    a = j['accessors'][prim['indices']]
                    prim['indices'] = accessor(rows(prim['indices']), a['componentType'], 'SCALAR', target=34963)
            out['meshes'].append(mesh)
            copied[index] = len(out['meshes']) - 1
        out['nodes'].append(dict(name='fill', mesh=copied[index], matrix=[m[r][c] for c in range(4) for r in range(4)]))
        out['nodes'][0]['children'].append(len(out['nodes']) - 1)
    data.extend(b'\0' * (-len(data) % 4))
    out['buffers'] = [dict(byteLength=len(data))]
    text = json.dumps(out, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    head = struct.pack('<II', len(text), 0x4E4F534A) + text
    glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, 12 + len(head) + 8 + len(data)) + head + struct.pack('<II', len(data), 0x004E4942) + bytes(data))
    return before, len(groups) + stay


def run(out, mids, maps_, log=print):
    """The pass over `mids` (None: every map of the folder): each outdoor map's fills file joined, its new hash in scenery.json. A file that cannot be joined is
    left as it was, with a line in the log: the map draws the same, only slower."""
    listing = os.path.join(out, 'scenery.json')
    if not os.path.exists(listing):
        return
    with open(listing, encoding='utf-8') as f:
        manifest = json.load(f)
    changed = False
    for mid, entry in manifest.items():
        fm = maps_.get(mid)
        if (mids is not None and mid not in mids) or fm is None or fm.get('map_type') not in OUTDOOR:
            continue
        for e in entry.get('scenes', []):
            path = os.path.join(out, os.path.basename(e['path']))
            if not e.get('fills') or not os.path.exists(path):
                continue
            try:
                before, after = join(path)
            except (ValueError, KeyError, IndexError, struct.error) as error:
                log('%s: fills not joined (%s: %s): the map keeps one piece a copy' % (mid, type(error).__name__, error))
                continue
            if after < before:
                with open(path, 'rb') as f:
                    e['sha256'] = hashlib.sha256(f.read()).hexdigest()
                changed = True
                log('%s: fills: %d pieces joined into %d' % (mid, before, after))
    if changed:
        with open(listing + '.part', 'w', encoding='utf-8') as f:
            json.dump(manifest, f, indent=1)
        os.replace(listing + '.part', listing)
