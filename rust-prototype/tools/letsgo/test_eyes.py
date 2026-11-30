"""EY-9 a (BL-2947, D-259): over every pack with the iris case (Layer1Enable and SwitchPriority), the eye baked by
char2glb.eye_layered must leave no clear texel where the eye's triangles read, and the eye's frame must hold
texels that differ from the frame's border colour (an iris is there).

It needs your own Let's Go RomFS: set FIRERED_LETSGO_ROMFS to its root. Without it the test is skipped, as the
other tests that need the owner's files are. Run: python -m pytest tools/letsgo/test_eyes.py (or run the file).
"""
import os, sys, tempfile
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')


def normal_model(pack):
    """The pack's normal model (not the shiny one), as char2glb.convert takes it."""
    import gfpak, gfbmdl
    files = gfpak.read(pack)
    cands = [gfbmdl.load(d) for _, d in files if d[:4] == b'\x20\x00\x00\x00']
    return min(cands, key=lambda c: (sum('_rare' in n for n in c['textures']), -len(c['meshes']))) if cands else None


def iris_materials(m):
    """(index, material) of each material with a real second picture, Layer1Enable and SwitchPriority."""
    from gf2glb import tex_name
    out = []
    for i, mat in enumerate(m['materials']):
        layer = tex_name(m, mat, 'LyCol0Tex')
        sw = mat['switches']
        if layer and not layer.startswith('dummy') and sw.get('Layer1Enable') and sw.get('SwitchPriority'):
            out.append((i, mat))
    return out


def eye_texels(m, mi, mat, size, flip_v):
    """Texel (x, y) positions the material's triangles read: every vertex and the centre and edge middles of
    every triangle, through the colour UV transform and the colour sampler's wrap mode."""
    from gf2glb import decode_vertices
    from char2glb import _wrap
    v = mat['values']
    cs = (v.get('ColorUVScaleU', 1.0), v.get('ColorUVScaleV', 1.0))
    wraps = mat.get('wraps', {})
    cw = wraps.get('L0ColTex') or wraps.get('Col0Tex') or (0, 0)
    W, H = size
    pts = []
    for mesh in m['meshes']:
        _, cols = decode_vertices(mesh)
        if 3 not in cols:
            continue
        uv = cols[3]
        for p in mesh['polys']:
            if p['material'] != mi:
                continue
            f = p['faces']
            for t in range(0, len(f) - 2, 3):
                a, b, c = (np.array(uv[f[t + k]][:2]) for k in range(3))
                pts += [a, b, c, (a + b + c) / 3, (a + b) / 2, (b + c) / 2, (a + c) / 2]
    pts = np.array(pts)
    from char2glb import eye_rest_translate
    ct = eye_rest_translate(mat, [tuple(x) for x in pts])
    u = _wrap(pts[:, 0] * cs[0] + ct[0], cw[0])
    w = _wrap(pts[:, 1] * cs[1] + ct[1], cw[1])
    if flip_v:
        w = 1.0 - w
    return np.clip((u * W).astype(int), 0, W - 1), np.clip((w * H).astype(int), 0, H - 1)


def check_pack(pack_path, work):
    """The failures for one pack's iris-case materials (an empty list when it passes)."""
    import gfpak, bntx
    from PIL import Image
    from gf2glb import tex_name, decode_vertices
    from char2glb import eye_layered
    m = normal_model(pack_path)
    texdir = os.path.join(work, os.path.basename(pack_path)[:-6])
    if not os.path.isdir(texdir):
        for _, d in gfpak.read(pack_path):
            if d[:4] == b'BNTX':
                bntx.export(d, texdir)
    failures = []
    for mi, mat in iris_materials(m):
        base, layer = tex_name(m, mat, 'L0ColTex') or tex_name(m, mat, 'Col0Tex'), tex_name(m, mat, 'LyCol0Tex')
        raw = []
        for mesh in m['meshes']:
            _, cols = decode_vertices(mesh)
            for p in mesh['polys']:
                if p['material'] == mi and 3 in cols:
                    raw += [cols[3][x] for x in set(p['faces'])]
        if not raw or not os.path.exists(os.path.join(texdir, base + '.png')):
            continue
        # Pokemon UVs run bottom-up in the files: char2glb.convert flips V (flip_v=True), and so does this.
        name = eye_layered(texdir, base, layer, mat, raw, True)
        out = np.asarray(Image.open(os.path.join(texdir, name + '.png')).convert('RGBA'))
        H, W = out.shape[:2]
        xs, ys = eye_texels(m, mi, mat, (W, H), True)
        clear = int((out[ys, xs, 3] < 128).sum())
        if clear:
            failures.append('%s %s: %d clear texels where the eye reads' % (os.path.basename(pack_path), mat['name'], clear))
        # The eye's own frame: the square cell its texels fall in most; an iris shows as texels unlike its border.
        cells_u = max(1, int(round(mat['values'].get('ColorUVScaleU', 1.0))))
        side = max(1, W // cells_u)
        cx, cy = np.bincount(xs // side).argmax(), np.bincount(ys // side).argmax()
        cell = out[cy * side:(cy + 1) * side, cx * side:(cx + 1) * side, :3].astype(int)
        border = np.median(np.concatenate([cell[0], cell[-1], cell[:, 0], cell[:, -1]]), axis=0)
        # Every texel in the rectangle the eye reads (its corners and middles alone can miss a small iris).
        read = out[ys.min():ys.max() + 1, xs.min():xs.max() + 1, :3].astype(int).reshape(-1, 3)
        if not (np.abs(read - border).max(axis=1) > 40).any():
            failures.append('%s %s: no texel unlike the frame border where the eye reads (no iris)' % (os.path.basename(pack_path), mat['name']))
    return failures


# Named on the owner's face sheet and in the faults ledger, not hidden: neither resting translate keeps Gastly's
# left eye inside one frame (EY-4), and Mega Gengar's "Yuka" (floor) is a floor plane with both switches, not an eye.
KNOWN = {('pm0092_00.gfpak', 'EyeL'), ('pm0094_51.gfpak', 'Yuka')}


def iris_packs():
    folder = os.path.join(ROMFS, 'bin', 'archive', 'pokemon')
    return sorted(n for n in os.listdir(folder) if n.endswith('.gfpak') and (lambda m: m and iris_materials(m))(normal_model(os.path.join(folder, n))))


def test_every_iris_eye_is_whole():
    if not ROMFS or not os.path.isdir(ROMFS):
        try:
            import pytest
            pytest.skip('FIRERED_LETSGO_ROMFS is not set: needs your own Let\'s Go files')
        except ImportError:
            print('skipped: FIRERED_LETSGO_ROMFS is not set')
            return
    folder = os.path.join(ROMFS, 'bin', 'archive', 'pokemon')
    with tempfile.TemporaryDirectory() as work:
        failures = []
        packs = iris_packs()
        for name in packs:
            failures += [f for f in check_pack(os.path.join(folder, name), work) if (f.split(' ')[0], f.split(' ')[1].rstrip(':')) not in KNOWN]
    assert packs, 'no pack with the iris case was found'
    assert not failures, '\n'.join(failures)


if __name__ == '__main__':
    test_every_iris_eye_is_whole()
    print('ok')
