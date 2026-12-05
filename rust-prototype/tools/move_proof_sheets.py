"""0.26.0 step O1 PROOF (design MOVES-animation-overhaul.md MO-38): the 18 per-type contact sheets and the "weak to strong" sheet, made
ON THE DEV PC from the game's own hidden picture runs. NOT run by CI, never run on a build host, and the pictures and sheets stay on
the dev PC (never committed, never in CI, MO-38).

    python tools/move_proof_sheets.py <new game exe> <out dir> [--before <today's game exe>] [--foe CATERPIE] [--only FIRE,WATER]

1. For each of the new exe (and the `--before` one, today's look) it runs  `<exe> --battle-looks-sheet`  once: every move once,
   one still at its hit, written as looks-<move>-<foe>-<side>-1-1.png next to the exe (looks_smoke.rs), and moves them into
   <out dir>/new and <out dir>/before.
2. contact-<TYPE>.png, 18 of them: every move of that type (from move-o1.json), a tile each, the move's name and step under it;
   with `--before`, today's still sits to the left of the new one.
3. weak-to-strong.png: for six types (FIRE WATER ELECTRIC GRASS PSYCHIC FIGHTING) a step 1, a step 3 and a step 5 move, side by side,
   the steps in order, so a reader sees the same type's language grow (MO-14 to MO-17).
Needs Pillow. It starts the game once or twice and waits for it; no other process of the dev PC's is touched.
"""
import argparse
import json
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TILE = 400
LABEL = 44
WEAK_TO_STRONG = ['FIRE', 'WATER', 'ELECTRIC', 'GRASS', 'PSYCHIC', 'FIGHTING']


def run_sheet(exe, out, foe):
    """One hidden run of the game that stills every move once; the pictures are moved from beside the exe to `out`."""
    exe = Path(exe).resolve()
    out.mkdir(parents=True, exist_ok=True)
    subprocess.run([str(exe), '--battle-looks-sheet', '--battle-looks-foe', foe], cwd=exe.parent, check=True, timeout=3 * 3600)
    n = 0
    for p in exe.parent.glob('looks-*-1-1.png'):
        shutil.move(str(p), out / p.name)
        n += 1
    if n < 536:
        sys.exit(f'{exe}: only {n} pictures for 536 moves')


def still(folder, mid, foe):
    name = mid.removeprefix('MOVE_').lower()
    for side in (0, 1):
        p = folder / f'looks-{name}-{foe.lower()}-{side}-1-1.png'
        if p.exists():
            return p
    return None


def tile(Image, ImageDraw, path):
    img = Image.new('RGB', (TILE, TILE + LABEL), (24, 24, 28))
    if path is not None:
        pic = Image.open(path).convert('RGB')
        pic.thumbnail((TILE, TILE))
        img.paste(pic, ((TILE - pic.width) // 2, 0))
    return img


def sheet(Image, ImageDraw, cells, columns, out):
    """cells: [(picture or None, caption)]; one tile each, the caption under it."""
    rows = (len(cells) + columns - 1) // columns
    canvas = Image.new('RGB', (columns * TILE, rows * (TILE + LABEL)), (24, 24, 28))
    d = ImageDraw.Draw(canvas)
    for i, (pic, caption) in enumerate(cells):
        x, y = (i % columns) * TILE, (i // columns) * (TILE + LABEL)
        canvas.paste(tile(Image, ImageDraw, pic), (x, y))
        d.text((x + 6, y + TILE + 6), caption, fill=(230, 230, 230))
    canvas.save(out)


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument('exe')
    ap.add_argument('out')
    ap.add_argument('--before')
    ap.add_argument('--foe', default='CATERPIE')
    ap.add_argument('--only', default='')
    a = ap.parse_args(argv)
    from PIL import Image, ImageDraw
    out = Path(a.out)
    new, before = out / 'new', out / 'before'
    run_sheet(a.exe, new, a.foe)
    if a.before:
        run_sheet(a.before, before, a.foe)
    rows = json.loads((ROOT / 'move-o1.json').read_text(encoding='utf-8'))['moves']
    types = [t for t in sorted({r['type'] for r in rows.values()}) if not a.only or t in a.only.upper().split(',')]
    for t in types:
        cells = []
        for mid, r in sorted(rows.items(), key=lambda kv: (kv[1]['step'], kv[0])):
            if r['type'] != t:
                continue
            cap = f'{mid.removeprefix("MOVE_")}  step {r["step"]}'
            if a.before:
                cells.append((still(before, mid, a.foe), 'today: ' + cap))
            cells.append((still(new, mid, a.foe), cap))
        sheet(Image, ImageDraw, cells, 4 if a.before else 5, out / f'contact-{t}.png')
    cells = []
    for t in WEAK_TO_STRONG:
        for step in (1, 3, 5):
            pick = sorted(m for m, r in rows.items() if r['type'] == t and r['step'] == step)
            mid = pick[len(pick) // 2] if pick else None
            cells.append((still(new, mid, a.foe) if mid else None, f'{t} step {step}: ' + (mid.removeprefix('MOVE_') if mid else 'none')))
    sheet(Image, ImageDraw, cells, 3, out / 'weak-to-strong.png')
    print('wrote', len(types), 'contact sheets and weak-to-strong.png in', out)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
