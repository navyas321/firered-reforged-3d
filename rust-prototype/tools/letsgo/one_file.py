"""BUG-ca7e9d10: a room's equal things are one file placed many times. The rooms importer wrote every thing of a room anew (13,859 files,
each with its own copy of its picture; one machine placed 56 times was 56 files), and the game reads and holds every file it is named.
Done over a finished room, after everything that edits a thing's file: the entries then name one of the equal files and the others go."""
import hashlib
import json
import os
import struct

import goes_on

COMPONENT = {5120: 'b', 5121: 'B', 5122: 'h', 5123: 'H', 5125: 'I', 5126: 'f'}
WIDTH = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}
PLACES = 4      # a float is compared to this many places: a part cut at another spot of the room differs in the last bits only


def what_it_draws(path):
    """A digest of all a .glb draws: its materials, pictures and the values of every accessor; not its nodes' and meshes' names (they are
    the file's own name), nor where the bytes lie in it."""
    with open(path, 'rb') as f:
        data = f.read()
    n = struct.unpack_from('<I', data, 12)[0]
    j = json.loads(data[20:20 + n])
    binary = data[20 + n + 8:]
    views = j.get('bufferViews', [])
    h = hashlib.sha256()

    def view(i):
        v = views[i]
        return binary[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']]
    for a in j.get('accessors', []):
        kind, width = COMPONENT[a['componentType']], WIDTH[a['type']]
        one = struct.calcsize('<%d%s' % (width, kind))
        values = []
        if 'bufferView' in a:
            raw, stride = view(a['bufferView']), views[a['bufferView']].get('byteStride', one)
            for k in range(a['count']):
                values.extend(struct.unpack_from('<%d%s' % (width, kind), raw, a.get('byteOffset', 0) + k * stride))
        if kind == 'f':
            values = [round(v, PLACES) + 0.0 for v in values]
        h.update(repr((a['type'], a['componentType'], a.get('normalized', False), a['count'], values)).encode())
    for image in j.get('images', []):
        h.update(view(image['bufferView']) if 'bufferView' in image else image.get('uri', '').encode())
    drawn = dict(j, accessors=None, bufferViews=None, buffers=None,
                 images=[{k: v for k, v in i.items() if k != 'bufferView'} for i in j.get('images', [])],
                 meshes=[{k: v for k, v in m.items() if k != 'name'} for m in j.get('meshes', [])],
                 nodes=[{k: v for k, v in m.items() if k != 'name'} for m in j.get('nodes', [])])
    h.update(json.dumps(drawn, sort_keys=True).encode())
    return h.hexdigest()


def share(rooms, dest, names):
    """The extras of each room of `names` (rooms.json's `rooms`, files in `dest`): every one that draws what an earlier one of its room draws
    names that file, and its own file is removed. Only inside a room: an update remakes a room's files by its own numbering. A file that
    more than one room names (the ferry of the harbours) is left out of it. Returns how many files went."""
    rooms_of = {}
    for name, room in rooms.items():
        for e in (room or {}).get('extras', []):
            rooms_of.setdefault(e['path'], set()).add(name)
    gone = 0
    for name in names:
        first, spare, moved = {}, set(), {}
        for e in (rooms.get(name) or {}).get('extras', []):
            path = os.path.join(dest, os.path.basename(e['path']))
            if not path.endswith('.glb') or len(rooms_of[e['path']]) > 1 or not os.path.isfile(path):
                continue
            kept = first.setdefault(what_it_draws(path), e['path'])
            if kept != e['path']:
                spare.add(path)
                moved[e['path']] = kept
                e['path'] = kept
        if moved and goes_on.on():      # D-1489: the room's record is rewritten before a file it names goes
            goes_on.repointed(dest, name, moved)
        for path in spare:
            os.remove(path)
        gone += len(spare)
    return gone
