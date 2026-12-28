"""A face cell on the sheet's filler is not written (BUG-5e1a7bca: GRIMER's half-shut blink cell is the sheet's plain red, and the top
of its head turned red as it blinked). A sheet's cells nobody drew are one flat red (or white); a shift of an eye's or a mouth's picture
coordinates that lands there would show that red on the face, so it is left out: the eyes stay as they rest.

`seen`: {material: [(uv, faces, picture path, (wrap u, wrap v))]}, the picture coordinates each face part is written with."""
import numpy as np

# the share of a part's samples on plain filler over which a cell is filler, and under which its rest is not (a white eye)
ON, AT_REST = 0.5, 0.3


def _wrap(c, mode):
    """0 repeat, 1 clamp, 2 mirror, as the sampler the model is written with (gf2glb.wrapped)."""
    if mode == 1:
        return np.clip(c, 0.0, 0.9999)
    if mode == 2:
        c = np.mod(c, 2.0)
        return np.minimum(np.where(c > 1.0, 2.0 - c, c), 0.9999)
    return np.mod(c, 1.0)


def share(picture, uv, faces, wraps, shift):
    """How much of a part (its triangles' middles and three points near their corners) reads plain red or white of `picture`
    (height x width x 3 or 4) with its coordinates moved by `shift`."""
    tri = np.asarray(uv, float)[np.asarray(faces, int).reshape(-1, 3)] + np.asarray(shift, float)
    points = np.concatenate([tri[:, 0] * a + tri[:, 1] * b + tri[:, 2] * c
                             for a, b, c in ((1 / 3, 1 / 3, 1 / 3), (.6, .2, .2), (.2, .6, .2), (.2, .2, .6))])
    h, w = picture.shape[:2]
    x = (_wrap(points[:, 0], wraps[0]) * w).astype(int)
    y = (_wrap(points[:, 1], wraps[1]) * h).astype(int)
    px = picture[y, x].astype(int)
    red = (px[:, 0] >= 250) & (px[:, 1] <= 5) & (px[:, 2] <= 5)
    white = (px[:, :3] >= 254).all(1)
    return float(max(red.mean(), white.mean()))


def _reader(load):
    pictures = {}

    def read(path):
        if path not in pictures:
            pictures[path] = load(path)
        return pictures[path]
    return read


def _load_png(path):
    from PIL import Image
    with Image.open(path) as im:
        return np.asarray(im.convert('RGB'))


def prune(materials, block, seen, load=_load_png):
    """Takes out of `block` (lg_motion, or None) and of the glTF `materials`' `eye_closed` every shift that lands on filler, that ONE
    cell and no other; returns [(material or layer, shift)] of those taken out. `load` reads a picture. By Let's Go's own place
    (face-cells-design-1227.md) none should: one that does says a reading fault has come back."""
    read = _reader(load)
    out = []

    def bad(name, shift):
        if not (shift[0] or shift[1]):
            return False
        hit = any(share(read(path), uv, faces, wraps, shift) > ON and share(read(path), uv, faces, wraps, (0, 0)) < AT_REST
                  for uv, faces, path, wraps in seen.get(name, []) if path)
        if hit and (name, list(shift)) not in out:
            out.append((name, list(shift)))
        return hit

    for m in materials:
        name = m['name'].removesuffix('__blend')
        lg = m.get('extras', {}).get('lg', {})
        if 'eye_closed' in lg and bad(name, lg['eye_closed']):
            del lg['eye_closed']
    if not block:
        return out
    for n in [n for n in seen if 'eye' in n.lower()]:
        block['blink'] = [cell for cell in block['blink'] if not bad(n, cell[:2])]
    for clip in block['clips'].values():
        for name, keys in list(clip['tracks'].items()):
            kept = []
            for f, du, dv in keys:
                if bad(name, (du, dv)):
                    du, dv = 0.0, 0.0
                if not kept or kept[-1][1:] != [du, dv]:
                    kept.append([f, du, dv])
            if any(k[1] or k[2] for k in kept):
                clip['tracks'][name] = kept
            else:
                del clip['tracks'][name]
    for layer, cells in block.get('expressions', {}).items():
        parts = [n for n in seen if layer in n.lower()]
        for number, shift in list(cells.items()):
            if any([bad(n, shift) for n in parts]):
                del cells[number]
    return out
