"""relfit (BUG-c7f94c15): the trees of a released map (Pallet Town, Route 1: files kept byte for byte from the released importer) get the same low-crown
cut as every other map's: the crown triangles that hang below head height over a cell one walks on are taken out of the file's index buffers. Nothing else of
the file changes. Pure bytes in, bytes out; the importer step that decides WHICH triangles is `released_tree_cut` in import_letsgo_field."""
import json
import struct


def released_ids(maps):
    """The maps whose files the released importer made and this importer keeps byte for byte: the rule's list for the Setup row."""
    return sorted(m for m, v in maps.items() if v.get('released'))


def cut_triangles(glb, doomed):
    """`glb` (bytes of a binary glTF) with every triangle of a FieldTreeShader04/05/02 material's primitive removed for which `doomed(((x, y, z) x3))` is true.
    Returns the new bytes; `glb` itself when nothing is cut."""
    return cut_by_primitive(glb, lambda tris: [doomed(t) for t in tris])


def cut_by_primitive(glb, decide):
    """`cut_triangles` with the decision made per primitive: `decide(tris)` gets a tree primitive's triangles (file units, in index order) and returns one flag
    per triangle, true for the ones to take out. The released maps' tree cut (1.3.1) decides on the FILE's own triangles by the rule, never by finding the model's
    triangle again: the released importer lifts and fits each tree on its own, so the model's place is not the file's."""
    n = struct.unpack_from('<I', glb, 12)[0]
    j = json.loads(glb[20:20 + n])
    size = struct.unpack_from('<I', glb, 20 + n)[0]
    binary = bytearray(glb[28 + n:28 + n + size])
    sizes = {5123: ('H', 2), 5125: ('I', 4)}
    changed = False
    seen = set()
    for mesh in j.get('meshes', []):
        for prim in mesh['primitives']:
            lg = ((j['materials'][prim['material']].get('extras') or {}).get('lg') or {}) if 'material' in prim else {}
            if not str(lg.get('shader', '')).startswith('FieldTreeShader') or 'indices' not in prim:
                continue
            ia = prim['indices']
            if ia in seen:
                continue
            seen.add(ia)
            acc = j['accessors'][ia]
            view = j['bufferViews'][acc['bufferView']]
            fmt, width = sizes[acc['componentType']]
            at = view.get('byteOffset', 0) + acc.get('byteOffset', 0)
            idx = struct.unpack_from('<%d%s' % (acc['count'], fmt), binary, at)
            pacc = j['accessors'][prim['attributes']['POSITION']]
            pview = j['bufferViews'][pacc['bufferView']]
            pat = pview.get('byteOffset', 0) + pacc.get('byteOffset', 0)
            pos = struct.unpack_from('<%df' % (3 * pacc['count']), binary, pat)
            tris = [tuple(tuple(pos[3 * i:3 * i + 3]) for i in idx[t:t + 3]) for t in range(0, len(idx) - 2, 3)]
            flags = decide(tris)
            keep = []
            for k, gone in enumerate(flags):
                if not gone:
                    keep += idx[3 * k:3 * k + 3]
            if len(keep) == len(idx):
                continue
            struct.pack_into('<%d%s' % (len(keep), fmt), binary, at, *keep)
            for k in range(at + len(keep) * width, at + len(idx) * width):
                binary[k] = 0
            acc['count'] = len(keep)
            changed = True
    if not changed:
        return glb
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * (-len(js) % 4)
    body = struct.pack('<I4s', len(js), b'JSON') + js + struct.pack('<I4s', len(binary), b'BIN\0') + bytes(binary)
    return b'glTF' + struct.pack('<II', 2, 12 + len(body)) + body
