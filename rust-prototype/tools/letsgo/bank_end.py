"""pallet-bank-end: the torn end of a bank. The game's own end piece of a bank (Pallet's block05_area02: top 0.35 where the lip beside it is 0.5, its toe bent
diagonally) is cut a step lower than the lip and slanted at its toe, so the end shows as a torn corner. `square_toe` takes the triangles of that ONE end piece and
the lip's top height and returns them with the top raised to the lip's (when the lip is over it by no more than a step) and the toe's diagonal squared. Pure over
triangles ([(x, y, z)] * 3); Read on the 1.3.1 files: the rims of block05_area02 judge 'closed' (51), 'seam' (50) and open (2) with the skirt's lip rule too; the one end rim the rule moved ('inside the hill' to 'closed') gets no skirt either way, so the skirt reading changes nothing at Pallet and only this geometry pass is made."""

CENTRE_STEP = 0.25      # the step the rule calls a real one (riser_skirt.CENTRE_STEP): a lip further over the piece is a different thing, left alone
TOE_BAND = 0.25         # how far back from the toe's outermost line a vertex still belongs to the diagonal
EPS = 1e-6


def square_toe(tris, lip_top, axis=0):
    """The piece's triangles, top matched to `lip_top` and the toe (its end along `axis`, 0 = x, 2 = z, at the larger coordinate) squared."""
    tris = [list(t) for t in tris]
    top = max(v[1] for t in tris for v in t)
    raised = 0 < lip_top - top <= CENTRE_STEP
    far = max(v[axis] for t in tris for v in t)
    out = []
    for t in tris:
        nt = []
        for v in t:
            v = list(v)
            if raised and abs(v[1] - top) < EPS:
                v[1] = lip_top
            if far - TOE_BAND <= v[axis] < far - EPS:      # on the diagonal's near end: out to the toe's line
                v[axis] = far
            nt.append(tuple(v))
        out.append(nt)
    return out


# --- the glb edit (released map: Pallet Town's pallet_0.glb) ---------------------------------------------------------------------------------------------
# The end piece is found by place (the model has no part of its own for it): the triangles of the material whose three corners lie in `box` (x0, x1, z0, z1 in the
# file's tile units, after the node matrix). Its vertices are COPIED (the neighbour piece shares the corner at the box's edge; raising it in place would slope the
# neighbour's cap), the copies moved by `square_toe`, and the primitive points at new accessors that hold the old vertices then the copies. Bytes in, bytes out.
PALLET_END = dict(material='block05_area02', box=(4.1, 5.0, 14.95, 15.35), axis=0, lip_top=0.5)


def _inverse(m):
    """Inverse of an affine 4 x 4 (lists of rows)."""
    a = [[m[r][c] for c in range(3)] for r in range(3)]
    det = (a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0]) + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]))
    inv = [[(a[(c + 1) % 3][(r + 1) % 3] * a[(c + 2) % 3][(r + 2) % 3] - a[(c + 1) % 3][(r + 2) % 3] * a[(c + 2) % 3][(r + 1) % 3]) / det for c in range(3)] for r in range(3)]
    t = [m[r][3] for r in range(3)]
    return [inv[r] + [-sum(inv[r][c] * t[c] for c in range(3))] for r in range(3)] + [[0, 0, 0, 1]]


def square_glb(glb, material, box, axis, lip_top):
    """`glb` (bytes) with the end piece in `box` of the primitives wearing `material` (name up to the `|`) matched to `lip_top` and its toe squared (square_toe), on
    copies of its vertices. Returns the new bytes; `glb` itself when no triangle lies in the box."""
    import json
    import struct
    import world_fit
    n = struct.unpack_from('<I', glb, 12)[0]
    j = json.loads(glb[20:20 + n])
    size = struct.unpack_from('<I', glb, 20 + n)[0]
    binary = bytearray(glb[28 + n:28 + n + size])
    comp = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}
    width = {5126: 4, 5125: 4, 5123: 2, 5121: 1, 5120: 1, 5122: 2}
    fmt = {5126: 'f', 5125: 'I', 5123: 'H', 5121: 'B', 5120: 'b', 5122: 'h'}

    def elements(a):
        v = j['bufferViews'][a['bufferView']]
        w = comp[a['type']] * width[a['componentType']]
        stride = v.get('byteStride', w)
        at = v.get('byteOffset', 0) + a.get('byteOffset', 0)
        return [bytes(binary[at + k * stride:at + k * stride + w]) for k in range(a['count'])]

    def new_view(data):
        while len(binary) % 4:
            binary.append(0)
        j['bufferViews'].append(dict(buffer=0, byteOffset=len(binary), byteLength=len(data)))
        binary.extend(data)
        return len(j['bufferViews']) - 1

    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in roots]
    changed = False
    x0, x1, z0, z1 = box
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        stack += [(c, m) for c in nd.get('children', [])]
        for prim in (j['meshes'][nd['mesh']]['primitives'] if 'mesh' in nd else []):
            if 'material' not in prim or 'indices' not in prim or j['materials'][prim['material']].get('name', '').split('|')[0] != material:
                continue
            pa = j['accessors'][prim['attributes']['POSITION']]
            pos = [struct.unpack('<3f', e) for e in elements(pa)]
            world = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in pos]
            ia = j['accessors'][prim['indices']]
            idx = [struct.unpack('<' + fmt[ia['componentType']], e)[0] for e in elements(ia)]
            inside = [t for t in range(0, len(idx) - 2, 3) if all(x0 <= world[k][0] <= x1 and z0 <= world[k][2] <= z1 for k in idx[t:t + 3])]
            if not inside:
                continue
            tris = [[world[k] for k in idx[t:t + 3]] for t in inside]
            moved = square_toe(tris, lip_top, axis)
            copy_of, new_world = {}, {}
            for t, tri_old, tri_new in zip(inside, tris, moved):
                for q in range(3):
                    old = idx[t + q]
                    if old not in copy_of:
                        copy_of[old] = len(world) + len(copy_of)
                        new_world[old] = tri_new[q]
                    idx[t + q] = copy_of[old]
            inv = _inverse(m)
            order = sorted(copy_of, key=lambda o: copy_of[o])
            for name, ai in list(prim['attributes'].items()):
                a = j['accessors'][ai]
                els = elements(a)
                if name == 'POSITION':
                    els = els + [struct.pack('<3f', *[sum(inv[r][c] * v for c, v in enumerate(new_world[o] + (1.0,))) for r in range(3)]) for o in order]
                else:
                    els = els + [els[o] for o in order]
                b = dict(a)
                b.pop('byteOffset', None)
                b['bufferView'] = new_view(b''.join(els))
                b['count'] = len(els)
                if name == 'POSITION':
                    cols = [struct.unpack('<3f', e) for e in els]
                    b['min'] = [min(c[r] for c in cols) for r in range(3)]
                    b['max'] = [max(c[r] for c in cols) for r in range(3)]
                j['accessors'].append(b)
                prim['attributes'][name] = len(j['accessors']) - 1
            fm = fmt[5125]
            ib = dict(ia)
            ib.pop('byteOffset', None)
            ib.update(bufferView=new_view(struct.pack('<%d%s' % (len(idx), fm), *idx)), componentType=5125, count=len(idx))
            j['accessors'].append(ib)
            prim['indices'] = len(j['accessors']) - 1
            changed = True
    if not changed:
        return glb
    j['buffers'][0]['byteLength'] = len(binary)
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * (-len(js) % 4)
    body = struct.pack('<I4s', len(js), b'JSON') + js + struct.pack('<I4s', len(binary), b'BIN\0') + bytes(binary)
    return b'glTF' + struct.pack('<II', 2, 12 + len(body)) + body
