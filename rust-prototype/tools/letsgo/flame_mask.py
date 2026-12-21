"""BUG-3e9810ab: a Pokemon's flame drawn where Let's Go's mask is (design/FIRE-MASK-1221.md).

Let's Go draws a flame in two passes: the FireMask meshes (alpha-tested mask pictures, skinned on the tail's bones) are the flame's shape, and the
FireCore shell fills it with the core's sliding pictures between two colours. The importer used to drop the masks and write the shell whole, a
bare shell. A model with a `PokeFireMask*` material and no `PokeSmokeMask*` material is a masked flame model: the masks are written as the
flame (kind 9, the two mask pictures in slots 4 and 5, the core's UV carried onto each mask corner as TEXCOORD_1) and the shell is left out.
Pure functions here (numpy and PIL only); char2glb.py wires them in."""
import os
import struct

import numpy as np

# The clip Let's Go loops the flames' material animation in (401 frames in the packs read): the masks' slide per second is read from it.
SLIDE_CLIP = 'loop01'
MASK_TRACKS = ('Mask0UVTranslateU', 'Mask0UVTranslateV', 'Mask1UVTranslateU', 'Mask1UVTranslateV')


def is_masked_flame(m):
    """The one rule: a model with a PokeFireMask* material and no PokeSmokeMask* material (the gas models do the reverse)."""
    shaders = [(x.get('shader') or '') for x in m['materials']]
    return any(s.startswith('PokeFireMask') for s in shaders) and not any(s.startswith('PokeSmokeMask') for s in shaders)


def linked_core(m, mat):
    """The PokeFireCore* material that goes with the mask `mat`: the one with its MatLinkID, else the first (as gas_extras does)."""
    cores = [x for x in m['materials'] if (x.get('shader') or '').startswith('PokeFireCore')]
    link = mat['values'].get('MatLinkID')
    return next((x for x in cores if x['values'].get('MatLinkID') == link), cores[0] if cores else None)


def cut_channel(rgba):
    """One grey picture from a mask picture (rows x columns x 4, uint8): its alpha channel where that varies, else its brightness."""
    a = np.asarray(rgba)
    alpha = a[..., 3]
    if int(alpha.min()) != int(alpha.max()):
        return alpha.astype(np.uint8)
    return np.rint(a[..., :3].astype(np.float32).mean(axis=-1)).astype(np.uint8)


def cut_picture(texdir, name, model, material):
    """The path of `<name>__cut.png` (the mask picture as one grey channel), made from the exported picture. A picture the export did not write raises,
    naming the model and the material: no quiet fall back to the bare shell."""
    from PIL import Image
    src = os.path.join(texdir, '%s.png' % name)
    if not name or not os.path.exists(src):
        raise ValueError('%s: the mask picture %r of the material %s is not in the exported pictures' % (model, name, material))
    out = os.path.join(texdir, '%s__cut.png' % name)
    if not os.path.exists(out):
        grey = cut_channel(np.asarray(Image.open(src).convert('RGBA')))
        tmp = '%s.%d.part' % (out, os.getpid())
        # The importers write only RGBA or RGB pictures: the grey in red, green and blue (the shader reads red), alpha full.
        Image.fromarray(np.dstack([grey, grey, grey, np.full_like(grey, 255)]), 'RGBA').save(tmp, format='PNG')
        os.replace(tmp, out)
    return out


def _closest(p, a, b, c):
    """For the point `p` and the triangles (a, b, c) (each t x 3): the squared distance to each triangle and the barycentric weights (t x 3) of its
    closest point (Ericson, Real-Time Collision Detection 5.1.5, over all triangles at once)."""
    ab, ac, ap = b - a, c - a, p - a
    d1, d2 = (ab * ap).sum(1), (ac * ap).sum(1)
    bp = p - b
    d3, d4 = (ab * bp).sum(1), (ac * bp).sum(1)
    cp = p - c
    d5, d6 = (ab * cp).sum(1), (ac * cp).sum(1)
    vc, vb, va = d1 * d4 - d3 * d2, d5 * d2 - d1 * d6, d3 * d6 - d5 * d4
    one, zero = np.ones_like(d1), np.zeros_like(d1)
    with np.errstate(divide='ignore', invalid='ignore'):
        v_ab = d1 / (d1 - d3)
        w_ac = d2 / (d2 - d6)
        w_bc = (d4 - d3) / ((d4 - d3) + (d5 - d6))
        denom = 1.0 / (va + vb + vc)
        v_in, w_in = vb * denom, vc * denom
    conds = [(d1 <= 0) & (d2 <= 0), (d3 >= 0) & (d4 <= d3), (vc <= 0) & (d1 >= 0) & (d3 <= 0),
             (d6 >= 0) & (d5 <= d6), (vb <= 0) & (d2 >= 0) & (d6 <= 0), (va <= 0) & ((d4 - d3) >= 0) & ((d5 - d6) >= 0)]
    v = np.select(conds, [zero, one, v_ab, zero, zero, 1 - w_bc], default=v_in)
    w = np.select(conds, [zero, zero, zero, one, w_ac, w_bc], default=w_in)
    v, w = np.nan_to_num(v), np.nan_to_num(w)
    bary = np.stack([1 - v - w, v, w], axis=1)
    point = bary[:, 0:1] * a + bary[:, 1:2] * b + bary[:, 2:3] * c
    return ((point - p) ** 2).sum(1), bary


def carry_core_uv(mask_pos, mask_faces, shell_pos, shell_uv, shell_faces, repeat_u, repeat_v):
    """The core shell's UV carried onto every corner of the mask mesh: one (u, v) per corner, in face order (3 per face). Each corner takes the UV
    of the nearest point on the shell's triangles (rest pose, both in the same space). Inside each mask triangle whole numbers are added on a
    repeating axis so its three corners lie within half a turn of each other: no backward smear across the shell's UV seam. A picture that does
    not repeat on an axis (`repeat_*` False) gets nothing added."""
    mask_pos, shell_pos, shell_uv = (np.asarray(x, dtype=np.float64) for x in (mask_pos, shell_pos, shell_uv))
    sf = np.asarray(shell_faces, dtype=np.int64).reshape(-1, 3)
    a, b, c = shell_pos[sf[:, 0]], shell_pos[sf[:, 1]], shell_pos[sf[:, 2]]
    ua, ub, uc = shell_uv[sf[:, 0]], shell_uv[sf[:, 1]], shell_uv[sf[:, 2]]
    corners = np.asarray(mask_faces, dtype=np.int64).reshape(-1)
    cache = {}
    out = np.zeros((len(corners), 2))
    for i, vi in enumerate(corners):
        if int(vi) not in cache:
            d2, bary = _closest(mask_pos[vi], a, b, c)
            k = int(np.argmin(d2))
            cache[int(vi)] = bary[k, 0] * ua[k] + bary[k, 1] * ub[k] + bary[k, 2] * uc[k]
        out[i] = cache[int(vi)]
    for axis, repeats in ((0, repeat_u), (1, repeat_v)):
        if not repeats:
            continue
        for t in range(0, len(out), 3):
            ref = out[t, axis]
            for k in (1, 2):
                out[t + k, axis] += np.round(ref - out[t + k, axis])
    return [(float(u), float(v)) for u, v in out]


def slide_rates(files, hashes, fps_default=30):
    """{mask material name: [u0, v0, u1, v1]}: how fast each mask picture slides, in picture units a second (Let's Go's own translate, before the
    importer's V flip), read from the pack's looping material clip (`loop01`). Only a material whose translate is keyed is listed; a pack with no
    such clip gives {}: its masks stand still."""
    import anim_names
    from gfbmdl import T
    index = anim_names.file_indexes(files, hashes).get(SLIDE_CLIP)
    if index is None:
        return {}
    d = files[index][1]
    root = T(d, struct.unpack_from('<I', d, 0)[0])
    mats = root.table(2)
    cfg = root.table(0)
    fps = (cfg.scalar(2, 'I') if cfg else 0) or fps_default
    out = {}
    for e in (mats.tables(0) if mats else []):
        name = e.string(0)
        tracks = {x.string(0): x for x in e.tables(2)}
        rate = []
        for axis in MASK_TRACKS:
            x = tracks.get(axis)
            r = 0.0
            if x is not None and x.scalar(1, 'B') == 2:
                t = x.table(2)
                vals = t.scalars(0, 'f') if t is not None else []
                if len(vals) > 1:
                    # The value climbs a step a frame and falls back to 0 where the clip loops: the usual step is the speed.
                    r = float(np.median(np.diff(vals))) * fps
            rate.append(r)
        if any(rate):
            out[name] = rate
    return out
