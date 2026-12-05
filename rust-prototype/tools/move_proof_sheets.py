"""0.26.0 step O1 PROOF (design MOVES-animation-overhaul.md MO-38): the 18 per-type contact sheets, the "weak to strong" sheet and
(with --moves) one sheet of a few named moves, made ON THE DEV PC from the game's own hidden picture runs. NOT run by CI, never run on
a build host, and the pictures and sheets stay on the dev PC (never committed, never in CI, MO-38).

    python tools/move_proof_sheets.py <new game exe> <out dir> [--before <old game exe>] [--foe CATERPIE]
        [--only FIRE,WATER] [--moves EMBER,SURF,...] [--at route1:10:6] [--no-crop] [--own-view]

1. For each exe it runs  `<exe> --battle-looks-sheet`  once (with `--battle-looks-only` when --moves names some): the player's own
   Pokemon uses every move once and the game writes TWO stills of each, looks-<move>-<foe>-0-1-1.png at the hit and ...-1-2.png at 70
   percent of the look, each with a looks-....png.box beside it (the two Pokemon's box in the picture, as four fractions: left top
   right bottom). They are moved into <out dir>/new and <out dir>/before. BOTH runs take the same view, the game's wide shot (the old
   exe has no other); `--own-view` (the director's own camera, as a player sees a move) is for a run with no --before.
2. THE VERDICT is judged on the WHOLE frames (the sheets with no suffix: the picture a player sees). Beside each, with the suffix
   `-crop`, is the same sheet with every still CROPPED to the two Pokemon: their box, padded by a part of its size so the move's effect
   round them stays in, then widened or heightened to the tile's 4:3 and kept inside the picture. A still with no box of its own (the
   old exe writes none) shows whole. `--no-crop` writes the whole-frame sheets only.
3. contact-<TYPE>.png, 18 of them: every move of that type (from move-o1.json), a row each: the hit and 70 percent, the move's name and
   step under them; with `--before`, today's (the old exe's) still sits to the left of the new one in each pair.
4. weak-to-strong.png: for six types (FIRE WATER ELECTRIC GRASS PSYCHIC FIGHTING) a step 1, a step 3 and a step 5 move, side by side,
   the hit stills, the steps in order, so a reader sees the same type's language grow (MO-14 to MO-17).
5. With --moves: moves-look.png only (a row for each named move, with the same pairs), and no type sheets.
Needs Pillow. It starts the game once or twice and waits for it; no other process of the dev PC's is touched.
"""
import argparse
import json
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TILE_W = 480
TILE_H = 360
LABEL = 44
PAD = 0.35
WEAK_TO_STRONG = ['FIRE', 'WATER', 'ELECTRIC', 'GRASS', 'PSYCHIC', 'FIGHTING']
STILLS = (1, 2)  # at the hit, at 70 percent of the look


def full_id(name):
    name = name.strip().upper()
    return name if name.startswith('MOVE_') else 'MOVE_' + name


def run_sheet(exe, out, foe, moves, at, own_view):
    """One hidden run of the game that stills every move (or `moves`) twice; the pictures and their boxes are moved from beside the
    exe to `out`."""
    exe = Path(exe).resolve()
    out.mkdir(parents=True, exist_ok=True)
    cmd = [str(exe), '--battle-looks-sheet', '--battle-looks-foe', foe]
    if moves:
        cmd += ['--battle-looks-only', ','.join(moves)]
    if at:
        cmd += ['--battle-looks-at', at]
    if own_view:
        cmd += ['--battle-looks-own-view']
    subprocess.run(cmd, cwd=exe.parent, check=True, timeout=3 * 3600)
    n = 0
    for p in list(exe.parent.glob('looks-*-1-1.png')) + list(exe.parent.glob('looks-*-1-2.png')) + list(exe.parent.glob('looks-*.png.box')):
        shutil.move(str(p), out / p.name)
        n += 1
    want = (len(moves) if moves else 536)
    got = len(list(out.glob('looks-*-1-1.png')))
    if got < want:
        sys.exit(f'{exe}: only {got} hit pictures for {want} moves')


def still(folder, mid, foe, n):
    name = mid.removeprefix('MOVE_').lower()
    for side in (0, 1):
        p = folder / f'looks-{name}-{foe.lower()}-{side}-1-{n}.png'
        if p.exists():
            return p
    return None


def box_of(path):
    """The two Pokemon's box beside a still, as (left, top, right, bottom) fractions, or None."""
    if path is None:
        return None
    b = Path(str(path) + '.box')
    if not b.exists():
        return None
    try:
        v = [float(x) for x in b.read_text().split()]
    except ValueError:
        return None
    return tuple(v) if len(v) == 4 and v[0] < v[2] and v[1] < v[3] else None


def crop_window(size, box):
    """The pixel window (x0, y0, x1, y1) of a picture of `size`: the box padded by PAD of its size each way, grown to the tile's
    4:3 about its middle, then slid back inside the picture (and cut down to it when it is bigger)."""
    w, h = size
    x0, y0, x1, y1 = box[0] * w, box[1] * h, box[2] * w, box[3] * h
    bw, bh = (x1 - x0) * (1 + 2 * PAD), (y1 - y0) * (1 + 2 * PAD)
    ratio = TILE_W / TILE_H
    if bw / bh < ratio:
        bw = bh * ratio
    else:
        bh = bw / ratio
    bw, bh = min(bw, w), min(bh, h)
    # (After the cut to the picture the window may be off 4:3: shrink the other side to match.)
    if bw / bh > ratio:
        bw = bh * ratio
    else:
        bh = bw / ratio
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    left = min(max(cx - bw / 2, 0), w - bw)
    top = min(max(cy - bh / 2, 0), h - bh)
    return (round(left), round(top), round(left + bw), round(top + bh))


def tile(Image, path, box):
    img = Image.new('RGB', (TILE_W, TILE_H + LABEL), (24, 24, 28))
    if path is not None:
        pic = Image.open(path).convert('RGB')
        if box is not None:
            pic = pic.crop(crop_window(pic.size, box))
        pic.thumbnail((TILE_W, TILE_H))
        img.paste(pic, ((TILE_W - pic.width) // 2, (TILE_H - pic.height) // 2))
    return img


def sheet(Image, ImageDraw, cells, columns, out):
    """cells: [(picture or None, box or None, caption)]; one tile each, the caption under it."""
    rows = (len(cells) + columns - 1) // columns
    canvas = Image.new('RGB', (columns * TILE_W, rows * (TILE_H + LABEL)), (24, 24, 28))
    d = ImageDraw.Draw(canvas)
    for i, (pic, box, caption) in enumerate(cells):
        x, y = (i % columns) * TILE_W, (i // columns) * (TILE_H + LABEL)
        canvas.paste(tile(Image, pic, box), (x, y))
        d.text((x + 6, y + TILE_H + 6), caption, fill=(230, 230, 230))
    canvas.save(out)


def pair_cells(new, before, mid, foe, caption, crop):
    """The cells of one move: for the hit and for 70 percent, today's (when there is one) then the new; with `crop`, each cropped by
    its own still's box, and a still with none shows whole."""
    cells = []
    for n in STILLS:
        when = 'hit' if n == 1 else '70%'
        mine = still(new, mid, foe, n)
        if before is not None:
            old = still(before, mid, foe, n)
            cells.append((old, box_of(old) if crop else None, f'today, {when}: {caption}'))
        cells.append((mine, box_of(mine) if crop else None, f'{when}: {caption}'))
    return cells


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument('exe')
    ap.add_argument('out')
    ap.add_argument('--before')
    ap.add_argument('--foe', default='CATERPIE')
    ap.add_argument('--only', default='')
    ap.add_argument('--moves', default='')
    ap.add_argument('--at', default='')
    ap.add_argument('--no-crop', action='store_true')
    ap.add_argument('--own-view', action='store_true')
    a = ap.parse_args(argv)
    from PIL import Image, ImageDraw
    out = Path(a.out)
    new, before = out / 'new', out / 'before'
    if a.own_view and a.before:
        sys.exit('--own-view cannot be used with --before: the old exe has no such view, so the two would not show the same thing')
    moves = [full_id(m) for m in a.moves.split(',') if m.strip()]
    run_sheet(a.exe, new, a.foe, moves, a.at, a.own_view)
    if a.before:
        run_sheet(a.before, before, a.foe, moves, a.at, False)
    old = before if a.before else None
    rows = json.loads((ROOT / 'move-o1.json').read_text(encoding='utf-8'))['moves']
    columns = 4 if a.before else 2
    variants = [('', False)] + ([] if a.no_crop else [('-crop', True)])
    if moves:
        for suffix, crop in variants:
            cells = []
            for mid in moves:
                r = rows.get(mid, {})
                cells += pair_cells(new, old, mid, a.foe, f'{mid.removeprefix("MOVE_")}  step {r.get("step", "?")}', crop)
            sheet(Image, ImageDraw, cells, columns, out / f'moves-look{suffix}.png')
        print('wrote moves-look.png (whole frames, the verdict) and moves-look-crop.png for', len(moves), 'moves in', out)
        return 0
    types = [t for t in sorted({r['type'] for r in rows.values()}) if not a.only or t in a.only.upper().split(',')]
    for t in types:
        for suffix, crop in variants:
            cells = []
            for mid, r in sorted(rows.items(), key=lambda kv: (kv[1]['step'], kv[0])):
                if r['type'] != t:
                    continue
                cells += pair_cells(new, old, mid, a.foe, f'{mid.removeprefix("MOVE_")}  step {r["step"]}', crop)
            sheet(Image, ImageDraw, cells, columns, out / f'contact-{t}{suffix}.png')
    for suffix, crop in variants:
        cells = []
        for t in WEAK_TO_STRONG:
            for step in (1, 3, 5):
                pick = sorted(m for m, r in rows.items() if r['type'] == t and r['step'] == step)
                mid = pick[len(pick) // 2] if pick else None
                mine = still(new, mid, a.foe, 1) if mid else None
                cells.append((mine, box_of(mine) if crop else None, f'{t} step {step}: ' + (mid.removeprefix('MOVE_') if mid else 'none')))
        sheet(Image, ImageDraw, cells, 3, out / f'weak-to-strong{suffix}.png')
    print('wrote', len(types), 'contact sheets and weak-to-strong.png in', out)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
