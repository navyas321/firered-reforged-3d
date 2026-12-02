"""The ride sheet (R5, design 0.13.0 RD-6): puts the pictures of `--model-sheet <dir> --ride` into one contact sheet.

usage: python tools/ride_sheet.py <pictures dir> <sheet.jpg> [kind,kind,...]

Each kind is a block of four columns (RideIdle, then RideWalk at the start, a third and two thirds of its clip) and two rows
(from the side, from three-quarters), about 400 px a tile, the kind's name and the pose under each tile; two kinds side by side.
Pictures stay local: never committed, never in CI.
"""
import os, sys
from PIL import Image, ImageDraw

TILE = 400
CAPTION = 22
POSES = [('ride_idle', 'RideIdle'), ('ride_walk_0', 'RideWalk 0'), ('ride_walk_1', 'RideWalk 1/3'), ('ride_walk_2', 'RideWalk 2/3')]
VIEWS = [('side', 'side'), ('three', '3/4')]


def sheet(pics, out, keys):
    cell = (TILE, TILE + CAPTION)
    cols_per_block, rows_per_block = len(POSES), len(VIEWS)
    blocks_per_row = 2
    rows = (len(keys) + blocks_per_row - 1) // blocks_per_row
    width = cols_per_block * blocks_per_row * cell[0]
    height = rows * rows_per_block * cell[1]
    img = Image.new('RGB', (width, height), (20, 24, 28))
    draw = ImageDraw.Draw(img)
    for n, key in enumerate(keys):
        bx = (n % blocks_per_row) * cols_per_block * cell[0]
        by = (n // blocks_per_row) * rows_per_block * cell[1]
        for r, (view, view_name) in enumerate(VIEWS):
            for c, (pose, pose_name) in enumerate(POSES):
                x, y = bx + c * cell[0], by + r * cell[1]
                path = os.path.join(pics, '%s_%s_%s.png' % (key, pose, view))
                if os.path.exists(path):
                    img.paste(Image.open(path).convert('RGB').resize((TILE, TILE), Image.LANCZOS), (x, y))
                draw.text((x + 6, y + TILE + 4), '%s  %s  %s' % (key.upper(), pose_name, view_name), fill=(255, 247, 215))
    img.save(out, quality=88)
    return width, height


if __name__ == '__main__':
    if len(sys.argv) < 3:
        raise SystemExit(__doc__)
    pics, out = sys.argv[1], sys.argv[2]
    keys = sys.argv[3].split(',') if len(sys.argv) > 3 else sorted({f.split('_ride_')[0] for f in os.listdir(pics) if '_ride_' in f})
    print('ride sheet: %d x %d px, %d kinds' % (*sheet(pics, out, keys), len(keys)))
