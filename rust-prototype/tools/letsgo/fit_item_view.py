"""Measure the view Let's Go's item icons are drawn in, from the icons themselves (0.19.0, D-592; reviewer-2 on #705: no invented camera or light numbers).

usage: python fit_item_view.py <Let's Go RomFS root>      (writes item_view.json beside this file)

Source: bin/app/icon_item/itemdummy.arc, the icons of the Poke, Great, Ultra and Master Ball (item_0004, 3, 2, 1), 32 x 32, each a ball seen from slightly
above with its button on the front. What is read off them:
  fill     the ball spans (width + height) / 2 of the icon's 32 pixels: its share of the picture.
  yaw, pitch   the button (the largest patch of the brightest level in the ball's lower half) is the model's front (+z of the ball models) seen at the
           disc's (x, y) offset (bx, by), in disc radii: bx = sin(yaw), by = -cos(yaw) sin(pitch).
The four icons must show the same view or the run stops. The icons are painted, not lit: there is no light to read off them, so the balls are drawn
unlit, in the model's own colours.
"""
import json
import math
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)


def icons(romfs):
    """{item name as the game keys it: RGBA array 32 x 32} of the balls."""
    import bntx
    import import_letsgo_items as I
    from import_letsgo_masters import messages
    names = messages(os.path.join(romfs, 'bin', 'message', 'English', 'common', 'itemname.dat'))
    files = I.sarc_files(open(os.path.join(romfs, 'bin', 'app', 'icon_item', 'itemdummy.arc'), 'rb').read())
    blob = next(v for k, v in files.items() if k.endswith('.bntx'))
    textures = {t['name']: t for t in bntx.textures(blob)}
    chosen = I.plan(names, list(textures))
    return {k: (np.asarray(bntx.to_image(textures[chosen[k][2]]).convert('RGBA'), dtype=np.float64), chosen[k][2])
            for k in ('pokeball', 'greatball', 'ultraball', 'masterball') if k in chosen}


def patches(mask):
    """The 4-connected patches of a boolean picture, each a list of (x, y)."""
    seen, out = set(), []
    for y, x in zip(*np.nonzero(mask)):
        if (x, y) in seen:
            continue
        stack, patch = [(x, y)], []
        seen.add((x, y))
        while stack:
            cx, cy = stack.pop()
            patch.append((cx, cy))
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                nx, ny = cx + dx, cy + dy
                if 0 <= ny < mask.shape[0] and 0 <= nx < mask.shape[1] and mask[ny, nx] and (nx, ny) not in seen:
                    seen.add((nx, ny))
                    stack.append((nx, ny))
        out.append(patch)
    return out


def read(icon):
    """The view one ball icon shows: dict(fill, yaw, pitch). The ball is the icon's opaque pixels; the button is the largest patch of the brightest
    level of the lower half of the ball."""
    h, w = icon.shape[:2]
    alpha = icon[..., 3] > 0       # (the icon's own transparency: a pixel is drawn or it is not)
    ys, xs = np.nonzero(alpha)
    cx, cy = (xs.min() + xs.max()) / 2, (ys.min() + ys.max()) / 2
    radius = ((xs.max() - xs.min() + 1) + (ys.max() - ys.min() + 1)) / 4
    luma = (icon[..., 0] * 0.299 + icon[..., 1] * 0.587 + icon[..., 2] * 0.114) / 255
    yy, xx = np.mgrid[:h, :w]
    lower = alpha & (yy > cy)
    button = max(patches(lower & (luma >= luma[lower].max())), key=len)
    bx = (np.mean([p[0] for p in button]) - cx) / radius
    by = -(np.mean([p[1] for p in button]) - cy) / radius
    yaw = math.degrees(math.asin(bx))
    pitch = math.degrees(math.asin(-by / math.cos(math.radians(yaw))))
    return dict(fill=round(2 * radius / w, 4), yaw=round(yaw, 2), pitch=round(pitch, 2))


def main(romfs):
    got = icons(romfs)
    base = read(got['pokeball'][0])
    seen = {k: read(v[0]) for k, v in sorted(got.items())}
    if len(got) < 2 or any(r != base for r in seen.values()):
        raise SystemExit('the ball icons do not show one view: %s' % seen)       # the icons are one view of one ball, or nothing is measured
    doc = dict(base, source="Let's Go bin/app/icon_item/itemdummy.arc, texture %s (Poke Ball), read by fit_item_view.py" % got['pokeball'][1],
               check=seen)
    with open(os.path.join(HERE, 'item_view.json'), 'w', encoding='utf-8') as f:
        json.dump(doc, f, indent=1)
    print(json.dumps(doc, indent=1))
    return doc


if __name__ == '__main__':
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
