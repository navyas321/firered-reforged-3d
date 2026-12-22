"""Row scenery-textures-decoded: every picture the importers write carries its mip chain, and a light ramp its clamp.

Through the importer's own writer (gf2glb.GLB: image, material, save): a tree material's picture and its ramp, written as a file, read
back from the file's bytes. The game's test (letsgo_material.rs, chain_tests) has this file written by `python -I tools/letsgo/test_mips.py
--write <path>` (no picture file is ever committed: the push guard keeps every .glb out), loads it with Bevy's glTF reader and checks the
chain against the game's own `build_mips` and that the picture is GPU-only the frame it arrives.
"""
import json
import os
import struct
import sys
import tempfile

import numpy as np
import pytest
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb
import mips


def leaf():
    """A 48 x 20 leaf picture: colour noise, alpha a cut-out with soft edges (so the chain keeps its coverage) and odd sizes on the way down
    (20 -> 10 -> 5 -> 2 -> 1)."""
    rng = np.random.RandomState(7)
    px = rng.randint(0, 256, size=(20, 48, 4)).astype(np.uint8)
    y, x = np.mgrid[0:20, 0:48]
    d = np.hypot((x - 24) / 20.0, (y - 10) / 8.0)
    px[..., 3] = np.clip((1.0 - d) * 600.0, 0, 255).astype(np.uint8)
    return px


def ramp():
    """A 16 x 4 light ramp, dark to light."""
    px = np.zeros((4, 16, 4), np.uint8)
    px[..., :3] = (np.arange(16) * 16)[None, :, None]
    px[..., 3] = 255
    return px


def write_glb(path):
    d = tempfile.mkdtemp()
    for name, px in (('leaf', leaf()), ('ramp', ramp())):
        Image.fromarray(px, 'RGBA').save(os.path.join(d, name + '.png'))
    g = gf2glb.GLB()
    t_leaf = g.image(os.path.join(d, 'leaf.png'))
    t_ramp = g.image(os.path.join(d, 'ramp.png'))
    g.material('tree', os.path.join(d, 'leaf.png'), True, True,
               extras=dict(kind=gf2glb.KIND_TREE, tex=[t_leaf, t_ramp, -1, -1, -1, -1], cloud=-1))
    g.save(path)


def read_glb(path):
    d = open(path, 'rb').read()
    n = struct.unpack_from('<I', d, 12)[0]
    j = json.loads(d[20:20 + n])
    m = struct.unpack_from('<I', d, 20 + n)[0]
    return j, d[28 + n:28 + n + m]


def picture_bytes(j, b, texture):
    v = j['bufferViews'][j['images'][j['textures'][texture]['source']]['bufferView']]
    return b[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']]


def build_mips_plain(px):
    """letsgo_material.rs `build_mips`, line for line in plain Python over float32 (the game's own steps, written apart from mips.chain)."""
    f = np.float32
    h, w = px.shape[:2]
    a0 = px[..., 3].ravel()

    def coverage(alpha, scale):
        return f(sum(1 for v in alpha if f(v) * f(scale) >= f(127.5))) / f(max(len(alpha), 1))
    cut = any(8 < v < 247 for v in a0) or any(v < 128 for v in a0)
    target = coverage(a0, 1.0) if cut else f(1.0)
    levels = [px]
    lw, lh = w, h
    while lw > 1 or lh > 1:
        nw, nh = max(lw // 2, 1), max(lh // 2, 1)
        src = levels[-1]
        nxt = np.zeros((nh, nw, 4), np.uint8)
        for y in range(nh):
            for x in range(nw):
                for ch in range(4):
                    s = 0
                    for dx, dy in ((0, 0), (1, 0), (0, 1), (1, 1)):
                        s += int(src[min(y * 2 + dy, lh - 1), min(x * 2 + dx, lw - 1), ch])
                    nxt[y, x, ch] = s // 4
        if cut and f(0.0) < target < f(1.0):
            lo, hi = f(1.0), f(4.0)
            for _ in range(12):
                mid = f((lo + hi) / f(2.0))
                if coverage(nxt[..., 3].ravel(), mid) < target:
                    lo = mid
                else:
                    hi = mid
            for y in range(nh):
                for x in range(nw):
                    nxt[y, x, 3] = int(min(f(nxt[y, x, 3]) * hi, f(255.0)))
        levels.append(nxt)
        lw, lh = nw, nh
    return levels


def test_a_written_picture_is_ktx2_with_the_games_chain_and_a_ramp_is_clamped():
    path = os.path.join(tempfile.mkdtemp(), 'tree.glb')
    write_glb(path)
    j, b = read_glb(path)
    assert [im['mimeType'] for im in j['images']] == ['image/ktx2', 'image/ktx2']
    mat = j['materials'][0]
    t_leaf, t_ramp = mat['extras']['lg']['tex'][:2]
    # The picture: level 0 is the PNG's pixels, every level is the game's chain, sizes halving to 1 x 1.
    got = mips.levels_of(picture_bytes(j, b, t_leaf))
    want = build_mips_plain(leaf())
    assert [lv.shape[:2] for lv in got] == [(20, 48), (10, 24), (5, 12), (2, 6), (1, 3), (1, 1)]
    assert len(got) == len(want)
    for i, (g_, w_) in enumerate(zip(got, want)):
        assert (g_ == w_).all(), 'level %d differs from build_mips' % i
    # The coverage rule ran: alpha was scaled up in level 1 (a plain box filter alone would not give these texels).
    plain = (leaf()[0:20:2, 0:48:2, 3].astype(int) + leaf()[1:20:2, 0:48:2, 3] + leaf()[0:20:2, 1:48:2, 3] + leaf()[1:20:2, 1:48:2, 3]) // 4
    assert (got[1][..., 3] != plain).any()
    # The ramp: its own chain, sampled clamped on both axes; the leaf keeps the repeat sampler.
    assert (mips.levels_of(picture_bytes(j, b, t_ramp))[0] == ramp()).all()
    s_ramp = j['samplers'][j['textures'][t_ramp]['sampler']]
    s_leaf = j['samplers'][j['textures'][t_leaf]['sampler']]
    assert (s_ramp['wrapS'], s_ramp['wrapT']) == (33071, 33071)
    assert (s_leaf['wrapS'], s_leaf['wrapT']) == (10497, 10497)
    assert (s_ramp['magFilter'], s_ramp['minFilter']) == (s_leaf['magFilter'], s_leaf['minFilter'])


def test_a_file_from_before_written_again_is_byte_for_byte_what_the_writer_makes_now(monkeypatch):
    """rewrite_glb (the released importer's Pallet Town and Route 1 files, and the proof's copy of an install): the same writer as it was
    before this row (PNG pictures, no ramp clamp) makes the old file; written again, it is the file the writer makes now, byte for byte;
    and written again once more nothing changes."""
    new = os.path.join(tempfile.mkdtemp(), 'tree.glb')
    write_glb(new)
    old = os.path.join(tempfile.mkdtemp(), 'tree.glb')
    with monkeypatch.context() as m:
        m.setattr(mips, 'picture', lambda data, name='': data)
        m.setattr(mips, 'MIME', 'image/png')
        m.setattr(mips, 'clamp_ramps', lambda j: None)
        write_glb(old)
    j, b = read_glb(old)
    assert [im['mimeType'] for im in j['images']] == ['image/png', 'image/png']
    assert mips.rewrite_glb(old) == 2
    assert open(old, 'rb').read() == open(new, 'rb').read()
    assert mips.rewrite_glb(old) == 0
    assert open(old, 'rb').read() == open(new, 'rb').read()


def test_a_file_written_again_gets_its_new_hash_in_scenery_json(monkeypatch):
    """rehash_manifest: after rewrite_glb, the manifest's entry for the file holds the hash of the bytes now on disk (rule 19 found
    Pallet Town's and Route 1's entries left with the released bytes' hashes); an entry whose file did not change is left as it is,
    the file is written only when a hash changed, and a file the manifest names that is not there stops with its name."""
    import hashlib
    import json
    assets = tempfile.mkdtemp()
    os.makedirs(os.path.join(assets, 'letsgo'))
    old = os.path.join(assets, 'letsgo', 'pallet_0.glb')
    with monkeypatch.context() as m:
        m.setattr(mips, 'picture', lambda data, name='': data)
        m.setattr(mips, 'MIME', 'image/png')
        m.setattr(mips, 'clamp_ramps', lambda j: None)
        write_glb(old)
    same = os.path.join(assets, 'letsgo', 'pallet_height.bin')
    open(same, 'wb').write(b'kept')
    sha = lambda p: hashlib.sha256(open(p, 'rb').read()).hexdigest()
    manifest = os.path.join(assets, 'letsgo', 'scenery.json')
    entry = {'path': 'letsgo/pallet_0.glb', 'sha256': sha(old), 'cells': [1, 2]}
    kept = {'path': 'letsgo/pallet_height.bin', 'sha256': sha(same)}
    json.dump({'pallet': {'scenes': [entry], 'leaving': kept}}, open(manifest, 'w'), indent=1)
    assert mips.rehash_manifest(manifest, assets) == []
    assert mips.rewrite_glb(old) == 2
    assert mips.rehash_manifest(manifest, assets) == ['letsgo/pallet_0.glb']
    got = json.load(open(manifest, encoding='utf-8'))
    assert got['pallet']['scenes'][0] == dict(entry, sha256=sha(old))
    assert got['pallet']['leaving'] == kept
    assert open(manifest).read() == json.dumps(got, indent=1)
    assert mips.rehash_manifest(manifest, assets) == []
    os.remove(same)
    with pytest.raises(FileNotFoundError, match='letsgo/pallet_height.bin'):
        mips.rehash_manifest(manifest, assets)


def test_a_stage_hashes_what_it_wrote_and_the_released_maps_and_leaves_the_rest():
    """The released maps' stage read every file of 158 maps while its workers waited. With the folder's stamps from the stage's start,
    a file written since (or new) is hashed again and caught, a released map's is hashed whatever its stamp, the others keep their entry."""
    import hashlib
    import json
    assets = tempfile.mkdtemp()
    out = os.path.join(assets, 'letsgo')
    os.makedirs(out)
    files = ('pallet_0.glb', 'route10_0.glb', 'route2_0.glb', 'route2_1.glb')
    for n in files:
        open(os.path.join(out, n), 'wb').write(b'as made')
    sha = lambda n: hashlib.sha256(open(os.path.join(out, n), 'rb').read()).hexdigest()
    manifest = os.path.join(out, 'scenery.json')
    stale = '0' * 64      # an entry that would change if its file were read
    json.dump({'m': {'scenes': [{'path': 'letsgo/' + n, 'sha256': stale} for n in files]}}, open(manifest, 'w'), indent=1)
    began = mips.file_stamps(out)
    open(os.path.join(out, 'route2_1.glb'), 'wb').write(b'written in the stage')
    assert mips.rehash_manifest(manifest, assets, since=began, of=['pallet', 'route1']) == ['letsgo/pallet_0.glb', 'letsgo/route2_1.glb']
    got = {e['path']: e['sha256'] for e in json.load(open(manifest))['m']['scenes']}
    assert got['letsgo/route2_1.glb'] == sha('route2_1.glb') and got['letsgo/route10_0.glb'] == stale == got['letsgo/route2_0.glb']


def test_a_picture_written_again_keeps_its_bytes_and_a_grey_one_stops_the_import():
    k = mips.picture(_png(leaf()))
    assert mips.picture(k) == k
    with pytest.raises(ValueError, match='grey is L'):
        mips.picture(_png(leaf()[..., 0], 'L'), 'grey')


def test_a_picture_under_4_texels_keeps_its_one_level():
    lv = mips.levels_of(mips.picture(_png(leaf()[:3, :8])))
    assert len(lv) == 1 and lv[0].shape == (3, 8, 4)


def _png(px, mode='RGBA'):
    import io
    out = io.BytesIO()
    Image.fromarray(px, mode).save(out, 'PNG')
    return out.getvalue()


if __name__ == '__main__':
    # --write: the tree file as the importers write it now (letsgo_material.rs chain_tests); --write-old: as they wrote it before this
    # row (PNG pictures, one level, no ramp clamp in the file), the same writer with mips' three steps left out, as the test above.
    if len(sys.argv) != 3 or sys.argv[1] not in ('--write', '--write-old'):
        raise SystemExit('usage: python -I tools/letsgo/test_mips.py --write|--write-old <file.glb>')
    if sys.argv[1] == '--write-old':
        mips.picture = lambda data, name='': data
        mips.MIME = 'image/png'
        mips.clamp_ramps = lambda j: None
    write_glb(sys.argv[2])
