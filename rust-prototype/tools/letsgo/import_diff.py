"""MR-8 (BL-3116, D-307): what an importer change changed, file by file, over every imported model.

usage: python -I tools/letsgo/import_diff.py <old folder> <new folder> [--allow name,name] [--json out.json]

The folders are two imports of the same files: an install's or a build's `assets` (or its `assets/models`). Every
file under them is hashed (SHA-256) and reported as the same, differing, or on one side only, grouped by the kind of
pack it was made from: a Pokemon (its row in models/slice-models.json has a Pokedex number), a person (a Let's Go
trainer pack, tr...), an object (an ob... pack), scenery (assets/letsgo), or other. For every differing .glb it
prints each material that differs: alpha mode and cutoff, double-sided, and each picture by its content hash with its
sampler's wrap modes; and the counts of meshes, nodes, animations and pictures when they differ.

--allow names the models (folder names under models/, e.g. gastly,koffing) or whole kinds (pokemon, person, object,
scenery, other) that the change is meant to touch. Exit code 1 when any file outside them differs or is on one side
only; 0 otherwise. Reads both folders only; writes nothing but the optional JSON report.
"""
import argparse
import hashlib
import json
import os
import struct
import sys

KINDS = ('pokemon', 'person', 'object', 'scenery', 'other')


def models_root(folder):
    """The folder that holds the model folders (`models`), whether given `assets` or `assets/models`."""
    if os.path.exists(os.path.join(folder, 'slice-models.json')):
        return folder
    return os.path.join(folder, 'models')


def manifest(folder):
    """Each model key's kind from slice-models.json (either side's)."""
    path = os.path.join(models_root(folder), 'slice-models.json')
    out = {}
    try:
        rows = json.load(open(path, encoding='utf-8'))
    except (OSError, ValueError):
        return out
    for row in rows:
        key = row.get('key')
        if not key:
            continue
        pack = str(row.get('letsgo_pack') or row.get('source') or '')
        if row.get('dex'):
            out[key] = 'pokemon'
        elif os.path.basename(pack).startswith('ob'):
            out[key] = 'object'
        else:
            out[key] = 'person'
    return out


def files(folder):
    """Every file under the folder, by its path relative to it ('/' separated)."""
    out = {}
    for root, _, names in os.walk(folder):
        for n in names:
            full = os.path.join(root, n)
            out[os.path.relpath(full, folder).replace(os.sep, '/')] = full
    return out


def sha(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            h.update(block)
    return h.hexdigest()


def group(rel, kinds, base_is_models):
    """(kind, model name) of a file path relative to the compared folder."""
    parts = rel.split('/')
    if not base_is_models:
        if parts[0] == 'letsgo':
            return 'scenery', parts[1] if len(parts) > 2 else parts[-1]
        if parts[0] != 'models':
            return 'other', parts[0]
        parts = parts[1:]
    if len(parts) >= 2:
        return kinds.get(parts[0], 'other'), parts[0]
    return 'other', parts[0]


def glb(path):
    """The JSON and binary chunks of a .glb (None when it is not one)."""
    b = open(path, 'rb').read()
    if len(b) < 20 or b[:4] != b'glTF':
        return None
    total = struct.unpack_from('<I', b, 8)[0]
    off, chunks = 12, []
    while off + 8 <= min(total, len(b)):
        ln, _ = struct.unpack_from('<II', b, off)
        chunks.append(b[off + 8:off + 8 + ln])
        off += 8 + ln
    if not chunks:
        return None
    return json.loads(chunks[0].decode('utf-8')), (chunks[1] if len(chunks) > 1 else b'')


def picture(g, binb, index):
    """A texture by the content hash of its picture and its sampler's wraps."""
    if index is None:
        return None
    t = g.get('textures', [])[index]
    im = g.get('images', [])[t['source']]
    data = b''
    if 'bufferView' in im:
        bv = g['bufferViews'][im['bufferView']]
        data = binb[bv.get('byteOffset', 0):bv.get('byteOffset', 0) + bv['byteLength']]
    s = g['samplers'][t['sampler']] if 'sampler' in t and g.get('samplers') else {}
    return dict(picture=hashlib.sha256(data).hexdigest()[:12] if data else im.get('uri'), wrapS=s.get('wrapS', 10497), wrapT=s.get('wrapT', 10497))


def materials(path):
    """Each material's drawing state, by name, and the file's counts."""
    loaded = glb(path)
    if loaded is None:
        return None, {}
    g, binb = loaded
    out = {}
    for i, m in enumerate(g.get('materials', [])):
        pbr = m.get('pbrMetallicRoughness', {})
        state = dict(alpha=m.get('alphaMode', 'OPAQUE'), cutoff=m.get('alphaCutoff') if m.get('alphaMode') == 'MASK' else None,
                     double=bool(m.get('doubleSided', False)),
                     base=picture(g, binb, pbr.get('baseColorTexture', {}).get('index')),
                     emissive=picture(g, binb, m.get('emissiveTexture', {}).get('index')))
        out[m.get('name') or f'#{i}'] = state
    counts = {k: len(g.get(k, [])) for k in ('meshes', 'nodes', 'animations', 'images', 'materials')}
    return out, counts


def glb_differences(old, new):
    """Lines naming what differs between two .glb files' materials and counts."""
    a, ca = materials(old)
    b, cb = materials(new)
    if a is None or b is None:
        return ['not both glTF binaries']
    lines = []
    for name in sorted(set(a) | set(b)):
        x, y = a.get(name), b.get(name)
        if x == y:
            continue
        if x is None or y is None:
            lines.append(f'material {name}: only in the {"new" if x is None else "old"} file')
            continue
        changed = [f'{k} {x[k]} -> {y[k]}' for k in x if x[k] != y[k]]
        lines.append(f'material {name}: ' + '; '.join(changed))
    for k in ca:
        if ca[k] != cb.get(k):
            lines.append(f'{k}: {ca[k]} -> {cb.get(k)}')
    if not lines:
        lines.append('same materials and counts (geometry, animation or other data differ)')
    return lines


def compare(old, new, allow=()):
    """The report: per kind, the files the same, differing and on one side only; and whether any change lies outside
    `allow` (model names or kinds)."""
    kinds = {**manifest(old), **manifest(new)}
    base_is_models = os.path.exists(os.path.join(old, 'slice-models.json')) or os.path.exists(os.path.join(new, 'slice-models.json'))
    fa, fb = files(old), files(new)
    report = {k: dict(same=[], differ={}, only_old=[], only_new=[]) for k in KINDS}
    outside = []
    for rel in sorted(set(fa) | set(fb)):
        kind, name = group(rel, kinds, base_is_models)
        r = report[kind]
        if rel not in fb:
            r['only_old'].append(rel)
        elif rel not in fa:
            r['only_new'].append(rel)
        elif sha(fa[rel]) == sha(fb[rel]):
            r['same'].append(rel)
            continue
        else:
            r['differ'][rel] = glb_differences(fa[rel], fb[rel]) if rel.endswith('.glb') else []
        if name not in allow and kind not in allow:
            outside.append(rel)
    return report, outside


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument('old')
    ap.add_argument('new')
    ap.add_argument('--allow', default='')
    ap.add_argument('--json')
    a = ap.parse_args(argv)
    allow = tuple(x for x in a.allow.split(',') if x)
    report, outside = compare(a.old, a.new, allow)
    for kind in KINDS:
        r = report[kind]
        n = len(r['same']) + len(r['differ']) + len(r['only_old']) + len(r['only_new'])
        if not n:
            continue
        print(f'{kind}: {n} files: {len(r["same"])} the same, {len(r["differ"])} differ, '
              f'{len(r["only_old"])} only in the old, {len(r["only_new"])} only in the new')
        for rel, lines in r['differ'].items():
            print(f'  DIFFERS {rel}')
            for line in lines:
                print(f'      {line}')
        for rel in r['only_old']:
            print(f'  ONLY OLD {rel}')
        for rel in r['only_new']:
            print(f'  ONLY NEW {rel}')
    if a.json:
        json.dump(dict(report=report, outside=outside, allow=list(allow)), open(a.json, 'w', encoding='utf-8'), indent=1)
    if outside:
        print(f'{len(outside)} file(s) changed outside --allow {",".join(allow) or "(nothing)"}')
        return 1
    print('no change outside --allow' if allow else 'no change')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
