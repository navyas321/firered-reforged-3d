"""cerulean-pieces: a made-up map with a long fence and many trees is drawn as few pieces, with every triangle where it was."""
import hashlib
import json
import math
import struct

import glb_join
import glb_merge
import low_over_walked
import scene_ground

LG = dict(lg=dict(kind=0, tex=[]))


def _thing(path, parts):
    """A thing as a fill is: one node a part under a root, each part (material, extras, alpha mode or None) one quad standing on its cell."""
    j = dict(asset=dict(version='2.0'), buffers=[dict(byteLength=0)], bufferViews=[], accessors=[], materials=[], meshes=[],
             nodes=[dict(name='root', children=[])], scenes=[dict(nodes=[0])], scene=0)
    blob = bytearray()
    flat = lambda vs: b''.join(struct.pack('<%df' % len(v), *v) for v in vs)
    for name, extras, alpha in parts:
        pos = [(-0.5, 0.0, 0.0), (0.5, 0.0, 0.0), (0.5, 1.0, 0.0), (-0.5, 1.0, 0.0)]
        mm = ([-0.5, 0.0, 0.0], [0.5, 1.0, 0.0])
        attrs = dict(POSITION=scene_ground._add(j, blob, flat(pos), 'VEC3', 5126, 34962, 4, mm),
                     NORMAL=scene_ground._add(j, blob, flat([(0.0, 0.0, 1.0)] * 4), 'VEC3', 5126, 34962, 4),
                     TEXCOORD_0=scene_ground._add(j, blob, flat([(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)]), 'VEC2', 5126, 34962, 4))
        ind = scene_ground._add(j, blob, struct.pack('<6H', 0, 1, 2, 0, 2, 3), 'SCALAR', 5123, 34963, 6)
        m = dict(name=name)
        if extras:
            m['extras'] = json.loads(json.dumps(extras))
        if alpha:
            m['alphaMode'] = alpha
        j['materials'].append(m)
        j['meshes'].append(dict(primitives=[dict(attributes=attrs, indices=ind, material=len(j['materials']) - 1)]))
        j['nodes'].append(dict(mesh=len(j['meshes']) - 1))
        j['nodes'][0]['children'].append(len(j['nodes']) - 1)
    scene_ground._write(str(path), j, blob)
    return str(path)


def _read(path):
    raw = open(path, 'rb').read()
    n = struct.unpack_from('<I', raw, 12)[0]
    return json.loads(raw[20:20 + n]), raw[28 + n:]


def _drawn(path):
    """(pieces drawn, the distinct mesh and material pairs, every triangle in the world with its material, normal and picture coordinates)."""
    j, b = _read(path)
    pieces, pairs, tris = 0, set(), []
    for i, m in low_over_walked._nodes(j):
        for p in j['meshes'][j['nodes'][i]['mesh']]['primitives']:
            pieces += 1
            pairs.add((j['nodes'][i]['mesh'], p['material']))
            rows = lambda a: (lambda v: [v[0][e:e + v[1]] for e in range(0, len(v[0]), v[1])])(glb_merge.accessor_values(j, b, a))
            pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in rows(p['attributes']['POSITION'])]
            cof, det = glb_join._turn(m)
            nor = [glb_join._unit(tuple(math.copysign(1, det) * sum(cof[r][k] * v[k] for k in range(3)) for r in range(3))) for v in rows(p['attributes']['NORMAL'])]
            uv = rows(p['attributes']['TEXCOORD_0'])
            idx = [k[0] for k in rows(p['indices'])]
            mirrored = det < 0
            for t in range(0, len(idx), 3):
                corners = [(tuple(round(c, 3) for c in pos[k]), tuple(round(c, 3) + 0.0 for c in nor[k]), tuple(uv[k])) for k in idx[t:t + 3]]
                if mirrored:
                    corners = [corners[0], corners[2], corners[1]]
                first = min(range(3), key=lambda k: corners[k])
                tris.append((j['materials'][p['material']]['name'], tuple(corners[first:] + corners[:first])))
    return pieces, pairs, sorted(tris)


def _map(tmp_path):
    fence = _thing(tmp_path / 'fence.glb', [('rail', LG, None)])
    tree = _thing(tmp_path / 'tree.glb', [('bark', LG, None), ('leaves', LG, 'MASK')])
    plain = _thing(tmp_path / 'plain.glb', [('paint', None, None), ('shade', LG, 'BLEND')])
    quarter = [0.0, math.sin(math.pi / 4), 0.0, math.cos(math.pi / 4)]
    path = str(tmp_path / 'm_fills.glb')
    glb_merge.merge([(fence, [(x + 0.5, 0.0, 0.5, 1.0, quarter) for x in range(64)]),
                     (tree, [(x + 0.5, 0.25, z + 0.5, (1.5, 2.0, 1.5) if x % 2 else (-1.0, 1.0, 1.0)) for x in range(32) for z in range(4, 12)]),
                     (plain, [(2.5, 0.0, 20.5), (3.5, 0.0, 20.5)])], path)
    return path


def test_a_long_fence_and_many_trees_are_a_piece_a_material_a_square(tmp_path):
    path = _map(tmp_path)
    before_pieces, _, tris = _drawn(path)
    assert before_pieces == 64 + 32 * 8 * 2 + 4
    assert glb_join.join(path) == (before_pieces, 4 + 2 + 2 + 4)
    pieces, pairs, after = _drawn(path)
    # the fence in four squares of 16 cells, the wood's bark and leaves in two each; the plain paint and the blended shade stay a piece a copy
    assert pieces == 4 + 2 * 2 + 4
    assert len(pairs) == 4 + 2 * 2 + 2
    assert after == tris


def test_the_entry_takes_the_joined_files_hash(tmp_path):
    path = _map(tmp_path)
    entry = dict(scenes=[dict(path='letsgo/m_fills.glb', fills=True, sha256='old')])
    said = []
    assert glb_join.apply(str(tmp_path), 'm', entry, log=said.append)
    assert entry['scenes'][0]['sha256'] == hashlib.sha256(open(path, 'rb').read()).hexdigest()
    assert said
