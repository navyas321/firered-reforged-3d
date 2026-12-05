"""0.26.0 step O2 PROOF (design MOVES-animation-overhaul.md MO-38): for every big move, a strip of 12 frames at BATTLE SCENES FULL above
one at PLAIN, each labelled with its length. Made ON THE DEV PC from the game's own hidden runs. NOT run by CI, never run on a build
host, and the strips stay on the dev PC (never committed, MO-38).

    python tools/move_big_strips.py <game exe> <out dir> [--foe ONIX] [--only MOVE_HYPER_BEAM,MOVE_EARTHQUAKE]

For each big move in move-big.json (46 in FireRed's 354: the six named, the other big ones, the one-hit knock-outs and the two blasts)
it runs  `<exe> --battle-looks-pictures <move> --battle-looks-times t1,...,t12 --battle-looks-scenes full|plain`  and strings the 12
stills into one row each (FULL on top, PLAIN under), the length of each version printed at the left (the row's length is FULL's; PLAIN is that less move-big.json's
windup and aftermath). The critical hit, the faint and the hit that ends a battle are moments of the battle and are
checked by looking at the same strips of a move that crits or ends the fight (play them by hand; the strips cover the moves).
Needs Pillow. It starts the game twice per move and waits for it; no other process of the dev PC's is touched.
"""
import argparse
import json
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FRAMES = 12
TILE = 200
LABEL = 40


def lengths(mid):
    """(plain seconds, full seconds): the row's own length is FULL's; PLAIN takes the big row's wind-up and aftermath out (as the game does)."""
    looks = json.loads((ROOT / 'move-looks.json').read_text(encoding='utf-8'))['moves'][mid]
    big = json.loads((ROOT / 'move-big.json').read_text(encoding='utf-8'))['moves'][mid]
    full = looks['length'] / 60.0
    return max(0.25, full - big['windup'] - big['aftermath']), full


def times_for(full_secs):
    """12 moments spread over the longer (FULL) version, so both strips show the same clock."""
    return [round(full_secs * (i + 0.5) / FRAMES, 3) for i in range(FRAMES)]


def run(exe, mid, foe, scenes, times, out):
    exe = Path(exe).resolve()
    cmd = [str(exe), '--battle-looks-pictures', mid, '--battle-looks-foe', foe, '--battle-looks-scenes', scenes,
           '--battle-looks-times', ','.join(str(t) for t in times)]
    subprocess.run(cmd, cwd=exe.parent, check=True, timeout=3600)
    got = sorted(exe.parent.glob(f'looks-{mid.removeprefix("MOVE_").lower()}-*.png'), key=lambda p: int(p.stem.rsplit('-', 1)[1]))
    if len(got) < FRAMES:
        sys.exit(f'{mid} {scenes}: only {len(got)} pictures for {FRAMES} moments')
    folder = out / scenes
    folder.mkdir(parents=True, exist_ok=True)
    kept = []
    for p in got[:FRAMES]:
        kept.append(folder / f'{mid}-{p.name}')
        shutil.move(str(p), kept[-1])
    return kept


def strip(Image, ImageDraw, rows, path):
    """rows: [(label, [12 picture paths])] one above the other."""
    img = Image.new('RGB', (LABEL * 5 + TILE * FRAMES, (TILE + LABEL) * len(rows)), (24, 24, 28))
    d = ImageDraw.Draw(img)
    for r, (label, pics) in enumerate(rows):
        y = r * (TILE + LABEL)
        d.text((6, y + 6), label, fill=(235, 235, 235))
        for i, p in enumerate(pics):
            pic = Image.open(p).convert('RGB')
            pic.thumbnail((TILE, TILE))
            img.paste(pic, (LABEL * 5 + i * TILE, y + LABEL))
    img.save(path)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('exe')
    ap.add_argument('out')
    ap.add_argument('--foe', default='ONIX')
    ap.add_argument('--only', default='')
    a = ap.parse_args()
    from PIL import Image, ImageDraw
    big = json.loads((ROOT / 'move-big.json').read_text(encoding='utf-8'))['moves']
    only = {m for m in a.only.split(',') if m}
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    for mid in sorted(big):
        if only and mid not in only:
            continue
        plain, full = lengths(mid)
        times = times_for(full)
        full_pics = run(a.exe, mid, a.foe, 'full', times, out)
        plain_pics = run(a.exe, mid, a.foe, 'plain', times, out)
        strip(Image, ImageDraw, [(f'{mid} FULL {full:.2f}s', full_pics), (f'{mid} PLAIN {plain:.2f}s', plain_pics)], out / f'strip-{mid}.png')
        print(f'{mid}: FULL {full:.2f}s above PLAIN {plain:.2f}s')


if __name__ == '__main__':
    main()
