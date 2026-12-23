"""Every picture the importers write into a .glb carries its own mip chain (row scenery-textures-decoded, 0.19.0).

The game used to build each picture's chain on the CPU after loading it (letsgo_material.rs `images`, `build_mips`): two at a time,
while every other loaded picture waited in a queue with its full-size pixels in main memory (2.03 GB of scenery pictures in the
Vermilion bike smoke, 782 MB still held at the end of #732's growth run). A picture written here is a KTX2 file (Khronos KTX 2.0,
`image/ktx2`; Bevy reads it with its `ktx2` and `zlib` features) holding level 0 and every smaller level, each level zlib-compressed
(supercompression scheme 3). Bevy loads it with its chain, the game makes it GPU-only the frame it arrives, and nothing is queued.

The chain is the game's own: `chain` is `build_mips` (letsgo_material.rs) step for step, in float32 where the game works in f32, so
the levels are the bytes the game built before (box filter over 2 x 2 texels, the last row or column repeated on an odd size; a picture
with cut-out alpha keeps level 0's alpha coverage in every level by scaling its alpha, found by 12 halvings between 1 and 4). The game
mipped only RGBA8 pictures of at least 4 x 4 texels: a smaller one is written with its one level, as it was drawn.
"""
import hashlib
import io
import json
import os
import struct
import zlib

import numpy as np

KTX2_MAGIC = b'\xabKTX 20\xbb\r\n\x1a\n'
VK_FORMAT_R8G8B8A8_UNORM = 37
SUPERCOMPRESSION_ZLIB = 3
MIME = 'image/ktx2'


def _coverage(alpha, scale):
    """The share of texels whose alpha times `scale` is at least half (letsgo_material.rs `build_mips`, `coverage`), in float32."""
    covered = np.count_nonzero(alpha.astype(np.float32) * np.float32(scale) >= np.float32(127.5))
    return np.float32(covered) / np.float32(max(alpha.size, 1))


def _half(level):
    """The next level: each texel the integer mean of a 2 x 2 block, the last row or column repeated when the size is odd or 1."""
    h, w = level.shape[:2]
    nh, nw = max(h // 2, 1), max(w // 2, 1)
    y0 = np.arange(nh) * 2
    y1 = np.minimum(y0 + 1, h - 1)
    x0 = np.arange(nw) * 2
    x1 = np.minimum(x0 + 1, w - 1)
    wide = level.astype(np.uint16)
    total = wide[y0][:, x0] + wide[y0][:, x1] + wide[y1][:, x0] + wide[y1][:, x1]
    return (total // 4).astype(np.uint8)


def chain(rgba):
    """Every level of `rgba` (height x width x 4, uint8), level 0 first, as the game's `build_mips` made them."""
    rgba = np.ascontiguousarray(rgba, dtype=np.uint8)
    alpha = rgba[..., 3]
    cut = bool(np.any((alpha > 8) & (alpha < 247)) or np.any(alpha < 128))
    target = _coverage(alpha, 1.0) if cut else np.float32(1.0)
    levels = [rgba]
    while levels[-1].shape[0] > 1 or levels[-1].shape[1] > 1:
        nxt = _half(levels[-1])
        if cut and np.float32(0.0) < target < np.float32(1.0):
            lo, hi = np.float32(1.0), np.float32(4.0)
            for _ in range(12):
                mid = np.float32((lo + hi) / np.float32(2.0))
                if _coverage(nxt[..., 3], mid) < target:
                    lo = mid
                else:
                    hi = mid
            nxt[..., 3] = np.minimum(nxt[..., 3].astype(np.float32) * hi, np.float32(255.0)).astype(np.uint8)
        levels.append(nxt)
    return levels


def _dfd():
    """The data format descriptor of R8G8B8A8_UNORM (Khronos Data Format 1.3, one basic block, four 8-bit samples R, G, B, A)."""
    samples = b''.join(struct.pack('<HBB4BII', bit, 7, channel, 0, 0, 0, 0, 0, 255)
                       for bit, channel in ((0, 0), (8, 1), (16, 2), (24, 15)))
    block = struct.pack('<IHH4B4B8B', 0, 2, 24 + len(samples), 1, 1, 1, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0) + samples
    return struct.pack('<I', 4 + len(block)) + block


def ktx2(levels):
    """A KTX2 file of `levels` (level 0 first, each height x width x 4 uint8), each level zlib-compressed. The level index lists
    level 0 first; the levels' bytes follow the descriptor smallest first, as the format lays them out."""
    h, w = levels[0].shape[:2]
    dfd = _dfd()
    packed = [zlib.compress(np.ascontiguousarray(lv).tobytes(), 9) for lv in levels]
    dfd_at = 80 + 24 * len(levels)
    at = dfd_at + len(dfd)
    offsets = [0] * len(levels)
    for i in reversed(range(len(levels))):
        offsets[i] = at
        at += len(packed[i])
    head = KTX2_MAGIC + struct.pack('<9I', VK_FORMAT_R8G8B8A8_UNORM, 1, w, h, 0, 0, 1, len(levels), SUPERCOMPRESSION_ZLIB)
    head += struct.pack('<4I2Q', dfd_at, len(dfd), 0, 0, 0, 0)
    index = b''.join(struct.pack('<3Q', offsets[i], len(packed[i]), levels[i].nbytes) for i in range(len(levels)))
    return head + index + dfd + b''.join(packed[i] for i in reversed(range(len(levels))))


def is_ktx2(data):
    return data[:12] == KTX2_MAGIC


def picture(data, name=''):
    """What a .glb holds for the picture `data` (a PNG the importer made, or a picture already written by this module): a KTX2 file
    with its chain. A PNG must be 8-bit RGBA or RGB (the game draws RGB as RGBA with full alpha, as Bevy's PNG reader made it); any
    other kind stops the import, named, since the game had no chain for it."""
    if is_ktx2(data):
        return data
    from PIL import Image
    im = Image.open(io.BytesIO(data))
    if im.mode not in ('RGBA', 'RGB'):
        raise ValueError('picture %s is %s: the importers write only 8-bit RGBA or RGB pictures' % (name, im.mode))
    rgba = np.asarray(im.convert('RGBA'))
    h, w = rgba.shape[:2]
    return ktx2(chain(rgba) if w >= 4 and h >= 4 else [rgba])


def levels_of(data):
    """The levels of a KTX2 file written by `ktx2`, level 0 first, each height x width x 4 uint8."""
    if not is_ktx2(data):
        raise ValueError('not a KTX2 file')
    fmt, _, w, h, _, _, _, count, scheme = struct.unpack_from('<9I', data, 12)
    if fmt != VK_FORMAT_R8G8B8A8_UNORM or scheme != SUPERCOMPRESSION_ZLIB:
        raise ValueError('KTX2 format %d, supercompression %d: not one this module writes' % (fmt, scheme))
    out = []
    for i in range(count):
        at, length, raw = struct.unpack_from('<3Q', data, 80 + 24 * i)
        px = zlib.decompress(data[at:at + length])
        if len(px) != raw:
            raise ValueError('level %d holds %d bytes, its index says %d' % (i, len(px), raw))
        out.append(np.frombuffer(px, dtype=np.uint8).reshape(max(h >> i, 1), max(w >> i, 1), 4))
    return out


# The light ramps among a material's Let's Go texture slots, by kind: a tree's (gf2glb.KIND_TREE, 3) and a person's (char2glb.KIND_CHAR, 8),
# as the game's letsgo_material.rs reads them (`glb_info`, `swap`).
RAMP_SLOTS = {3: (1, 3, 4), 8: (3,)}
CLAMP_TO_EDGE = 33071


def clamp_ramps(j):
    """Every light ramp of the glTF JSON `j` is sampled clamped to its edge, written in its texture's sampler. The game used to set that
    clamp on the decoded picture of the ramp's texture when it built the chain (letsgo_material.rs `images`), so every material sampling
    that texture saw it clamped; the texture's own sampler is the same thing, and a picture that comes with its chain is never changed on
    the CPU after it arrives. A material's extras are a JSON object, or a string holding one (as `glb_info` reads them)."""
    tex = j.get('textures', [])
    ramps = set()
    for m in j.get('materials', []):
        extras = m.get('extras')
        if isinstance(extras, str):
            extras = json.loads(extras)
        lg = (extras or {}).get('lg')
        if not isinstance(lg, dict):
            continue
        slots = lg.get('tex', [])
        for i in RAMP_SLOTS.get(lg.get('kind', 0), ()):
            if i < len(slots) and slots[i] >= 0:
                ramps.add(slots[i])
    for t in sorted(ramps):
        s = dict(j['samplers'][tex[t]['sampler']]) if 'sampler' in tex[t] else {}
        s['wrapS'] = s['wrapT'] = CLAMP_TO_EDGE
        if s not in j['samplers']:
            j['samplers'].append(s)
        tex[t]['sampler'] = j['samplers'].index(s)


def rewrite_glb(path):
    """Writes the .glb at `path` again with every picture carrying its chain (`picture`) and its light ramps clamped (`clamp_ramps`):
    what gf2glb.GLB writes now, for a file written by an importer from before (Pallet Town's and Route 1's, made by the released importer,
    tools/letsgo_released). The other bytes of the file are kept, each view at its own 4-byte boundary. Returns how many pictures were
    written again; a file whose pictures all carry their chain and whose ramps are clamped is left as it is."""
    data = open(path, 'rb').read()
    if data[:4] != b'glTF':
        raise ValueError('%s is not a binary glTF file' % path)
    n = struct.unpack_from('<I', data, 12)[0]
    j = json.loads(data[20:20 + n])
    m = struct.unpack_from('<I', data, 20 + n)[0]
    binary = data[28 + n:28 + n + m]
    views = j.get('bufferViews', [])
    new = {}
    for im in j.get('images', []):
        if 'bufferView' not in im:
            raise ValueError('%s: picture %s is not in the file' % (path, im.get('name', '')))
        v = views[im['bufferView']]
        old = binary[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']]
        if not is_ktx2(old):
            new[im['bufferView']] = picture(old, '%s (in %s)' % (im.get('name', ''), path))
            im['mimeType'] = MIME
    before = json.dumps(j.get('samplers', []), sort_keys=True), json.dumps(j.get('textures', []), sort_keys=True)
    clamp_ramps(j)
    if not new and before == (json.dumps(j.get('samplers', []), sort_keys=True), json.dumps(j.get('textures', []), sort_keys=True)):
        return 0
    out = bytearray()
    for i, v in enumerate(views):
        b = new.get(i)
        if b is None:
            b = binary[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']]
        while len(out) % 4:
            out.append(0)
        v['byteOffset'] = len(out)
        v['byteLength'] = len(b)
        out += b
    while len(out) % 4:
        out.append(0)
    j['buffers'] = [dict(byteLength=len(out))]
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * (-len(js) % 4)
    blob = struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(out)) + struct.pack('<II', len(js), 0x4E4F534A) + js
    blob += struct.pack('<II', len(out), 0x004E4942) + bytes(out)
    tmp = path + '.part'
    with open(tmp, 'wb') as f:
        f.write(blob)
    os.replace(tmp, path)
    return len(new)


def file_stamps(folder):
    """{file name: (size, modified time)} of the files of `folder`: what rehash_manifest's `since` compares with."""
    with os.scandir(folder) as found:
        return {e.name: (e.stat().st_size, e.stat().st_mtime_ns) for e in found if e.is_file()}


def rehash_manifest(manifest_path, assets, known=None, since=None, of=()):
    """Puts each file's sha256 in a manifest (scenery.json) in place again after `rewrite_glb` wrote files of it: every entry with a
    `path` (from the assets folder `assets`, e.g. letsgo/pallet_0.glb) and a `sha256` whose file now hashes otherwise gets the file's
    hash. Written as the released importer writes it (json.dump, indent=1) and only when a hash changed. Returns the paths changed. A
    path the manifest names whose file is not there stops with its name. `known` (developers' trial imports: import_cache.HashMemory) answers
    the hash of a file whose size and time are those it saw when it hashed it, so only a file that changed is read; None hashes every file.
    `since` (file_stamps of the folder when a stage began): only the files of the maps `of`, and those written since (another size or time,
    or a new file), are read; the other entries stay (the released maps' stage read every file of 158 maps while its workers waited)."""
    manifest = json.load(open(manifest_path, encoding='utf-8'))
    changed = []

    def walk(node):
        if isinstance(node, dict):
            if isinstance(node.get('path'), str) and 'sha256' in node:
                f = os.path.join(assets, node['path'])
                if not os.path.exists(f):
                    raise FileNotFoundError('%s names %s, which is not in %s' % (manifest_path, node['path'], assets))
                name = os.path.basename(f)
                st = os.stat(f) if since is not None else None
                if st is None or any(name.startswith(m + '_') for m in of) or since.get(name) != (st.st_size, st.st_mtime_ns):
                    h = known.sha256(f) if known is not None else hashlib.sha256(open(f, 'rb').read()).hexdigest()
                    if h != node['sha256']:
                        node['sha256'] = h
                        changed.append(node['path'])
            for v in node.values():
                walk(v)
        elif isinstance(node, list):
            for v in node:
                walk(v)
    walk(manifest)
    if known is not None:
        known.save()
    if changed:
        tmp = manifest_path + '.part'
        with open(tmp, 'w') as f:
            json.dump(manifest, f, indent=1)
        os.replace(tmp, manifest_path)
    return changed


def rgba(data):
    """Level 0 of a .glb's picture (KTX2 from this module, or a PNG from before it), height x width x 4 uint8."""
    if is_ktx2(data):
        return levels_of(data)[0]
    from PIL import Image
    return np.asarray(Image.open(io.BytesIO(data)).convert('RGBA'))
