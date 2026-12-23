"""rooms-pictures-once (D-1496): each distinct picture of the rooms is one file that every .glb drawing it names by uri.

Every room .glb carried its own copy of each picture it draws (28,242 copies of 1,196 pictures), and the game reads and holds what each file
carries. Run over the finished rooms' folder: a picture inside a .glb moves to `pictures/<name>` beside it and the file names it there. Bevy
loads a path once, with the settings of the first file to ask, so a picture's name is made of its bytes AND of the sampler and colour use it is
read with. No file is removed; a room's record (`.made`, goes_on.py) is written again with the new sizes and the pictures its files name.
"""
import hashlib
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import goes_on  # noqa: E402

FOLDER = 'pictures'
EXTENSION = {'image/ktx2': '.ktx2', 'image/png': '.png'}
LINEAR = ('normalTexture', 'occlusionTexture')      # and metallicRoughnessTexture: the slots Bevy reads as linear, not sRGB


def _linear(j):
    found = set()
    for m in j.get('materials', []):
        for slot in [m.get(k) for k in LINEAR] + [m.get('pbrMetallicRoughness', {}).get('metallicRoughnessTexture')]:
            if slot:
                found.add(slot['index'])
    return found


def _whole(path, data):
    """`data` at `path` by a temporary name and a rename (the kits hard-link these files: none is written in place)."""
    tmp = '%s.%d.part' % (path, os.getpid())
    with open(tmp, 'wb') as f:
        f.write(data)
    os.replace(tmp, path)


def converted(path):
    """(the .glb at `path` with its pictures named, or None when it carries none; the pictures it names). The picture files are written here."""
    with open(path, 'rb') as f:
        data = f.read()
    n = struct.unpack_from('<I', data, 12)[0]
    j = json.loads(data[20:20 + n])
    images = j.get('images', [])
    if not any('bufferView' in i for i in images):
        return None, [i['uri'] for i in images if i.get('uri', '').startswith(FOLDER + '/')]
    binary = data[28 + n:]
    views = j.get('bufferViews', [])

    def view(i):
        v = views[i]
        return binary[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']]
    top = os.path.join(os.path.dirname(path), FOLDER)
    os.makedirs(top, exist_ok=True)
    linear, named, at = _linear(j), [], {}
    for t, texture in enumerate(j.get('textures', [])):
        image = images[texture['source']]
        if 'bufferView' in image:
            bytes_ = view(image['bufferView'])
            read_as = json.dumps([j['samplers'][texture['sampler']] if 'sampler' in texture else {}, t in linear], sort_keys=True)
            uri = '%s/%s%s' % (FOLDER, hashlib.sha256(bytes_ + read_as.encode()).hexdigest()[:24], EXTENSION[image['mimeType']])
            into = os.path.join(os.path.dirname(path), uri)
            if not os.path.isfile(into):
                _whole(into, bytes_)
            entry = dict(uri=uri, mimeType=image['mimeType'], name=image.get('name', ''))
        else:
            entry = image
        if entry['uri'] not in at:
            at[entry['uri']] = len(named)
            named.append(entry)
        texture['source'] = at[entry['uri']]
    gone = {i['bufferView'] for i in images if 'bufferView' in i}
    out, kept, moved = bytearray(), [], {}
    for i, v in enumerate(views):
        if i in gone:
            continue
        piece = view(i)
        out += b'\0' * (-len(out) % 4)
        moved[i] = len(kept)
        kept.append(dict(v, byteOffset=len(out)))
        out += piece
    out += b'\0' * (-len(out) % 4)
    for a in j.get('accessors', []):
        for holder in [a] + [a.get('sparse', {}).get(k, {}) for k in ('indices', 'values')]:
            if 'bufferView' in holder:
                holder['bufferView'] = moved[holder['bufferView']]
    j['images'], j['bufferViews'] = named, kept
    j['buffers'] = [dict(byteLength=len(out))]
    text = json.dumps(j, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    glb = struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(out)) + struct.pack('<II', len(text), 0x4E4F534A) + text
    glb += struct.pack('<II', len(out), 0x004E4942) + bytes(out)
    return glb, [i['uri'] for i in named]


def share(dest):
    """Every .glb of the rooms' folder `dest`, room by room: a room's files are written again, then its record. A stop in between leaves that
    room's record disagreeing with its files, so it alone is made again. Returns how many files were written again."""
    records = {}
    made = os.path.join(dest, goes_on.RECORDS)
    for name in sorted(os.listdir(made)) if os.path.isdir(made) else []:
        if name.endswith('.json'):
            try:
                with open(os.path.join(made, name), encoding='utf-8') as f:
                    got = json.load(f)
                got['sizes']
                records[os.path.join(made, name)] = got
            except (OSError, ValueError, KeyError, TypeError):      # no record to keep true: its room is made again as before
                pass
    of = {}
    for record, got in records.items():
        for f in got['sizes']:
            of.setdefault(f, []).append(record)
    left = {f for f in os.listdir(dest) if f.endswith('.glb')}
    groups = [sorted(left & set(got['sizes'])) for got in records.values()] + [sorted(left)]
    written = 0
    for group in groups:
        new = {}
        for f in [f for f in group if f in left]:
            left.remove(f)
            glb, uris = converted(os.path.join(dest, f))
            if glb is not None:
                new[f] = (glb, uris)
        for f, (glb, _) in new.items():
            _whole(os.path.join(dest, f), glb)
        written += len(new)
        for record in {r for f in new for r in of.get(f, [])}:
            sizes = records[record]['sizes']
            for f in [f for f in new if f in sizes]:
                sizes[f] = len(new[f][0])
                for uri in new[f][1]:
                    sizes[uri] = os.path.getsize(os.path.join(dest, uri))
            _whole(record, json.dumps(records[record]).encode())
    return written


if __name__ == '__main__':
    if len(sys.argv) != 2:
        raise SystemExit('usage: python -I tools/letsgo/pictures_once.py <rooms folder>')
    print('%d file(s) written again' % share(sys.argv[1]))
