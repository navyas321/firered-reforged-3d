"""0.26.0 step O4 PROOF (design MOVES-animation-overhaul.md MO-38, MO-39): twenty well-known moves, each as two strips of 12 frames: FireRed
alone above, with Let's Go below, and the frame-time table for both. Made ON THE DEV PC from the game's own hidden runs. NOT run by CI, never
run on a build host; the pictures and strips stay on the dev PC (never committed, MO-38), and no file of the owner's install is read: Let's Go's
pictures and models come from the assets Setup made for the build under test.

    python tools/move_letsgo_strips.py --firered <exe whose folder has no assets/letsgo_effects> --letsgo <exe whose folder has them> <out dir>

Two copies of the same build, one run folder each: the FireRed-alone one has no assets/letsgo_effects folder (so no row is dressed, MO-39), the
other has the folder Setup made from Let's Go. For each move it runs
`<exe> --battle-looks-pictures <move> --battle-looks-times t1,...,t12 --battle-looks-scenes full`, strings the stills into two rows, and
labels the lengths. Then it runs `--battle-looks-smoke` for each exe and prints the frame-time table (mean, 95th percentile, worst of the
frames while a look played; materials made while looks played, which must be 0). Needs Pillow.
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
TWENTY = ['MOVE_EMBER', 'MOVE_FLAMETHROWER', 'MOVE_WATER_GUN', 'MOVE_SURF', 'MOVE_THUNDERBOLT', 'MOVE_THUNDER_WAVE', 'MOVE_VINE_WHIP', 'MOVE_RAZOR_LEAF',
          'MOVE_ICE_BEAM', 'MOVE_PSYCHIC', 'MOVE_SHADOW_BALL', 'MOVE_TACKLE', 'MOVE_QUICK_ATTACK', 'MOVE_BITE', 'MOVE_EARTHQUAKE', 'MOVE_HYPER_BEAM',
          'MOVE_SOLAR_BEAM', 'MOVE_FIRE_BLAST', 'MOVE_SLUDGE_BOMB', 'MOVE_DRAGON_RAGE']


def length_secs(mid):
    row = json.loads((ROOT / 'move-looks.json').read_text(encoding='utf-8'))['moves'][mid]
    return row['length'] / 60.0


def stills(exe, mid, out, tag, foe):
    exe = Path(exe).resolve()
    name = mid.removeprefix('MOVE_').lower()
    secs = length_secs(mid)
    times = [round(secs * (i + 0.5) / FRAMES, 3) for i in range(FRAMES)]
    subprocess.run([str(exe), '--battle-looks-pictures', mid, '--battle-looks-foe', foe, '--battle-looks-scenes', 'full',
                    '--battle-looks-times', ','.join(str(t) for t in times)], cwd=exe.parent, check=True, timeout=3600)
    got = sorted(exe.parent.glob(f'looks-{name}-*.png'), key=lambda p: int(p.stem.rsplit('-', 1)[1]))
    if len(got) < FRAMES:
        sys.exit(f'{mid} {tag}: only {len(got)} pictures for {FRAMES} moments')
    folder = out / tag
    folder.mkdir(parents=True, exist_ok=True)
    kept = []
    for i, p in enumerate(got[:FRAMES]):
        dest = folder / f'{name}-{i + 1:02d}.png'
        shutil.move(str(p), dest)
        kept.append(dest)
    for p in got[FRAMES:]:
        p.unlink()
    return kept


def strip(Image, ImageDraw, rows, path):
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


def smoke(exe):
    exe = Path(exe).resolve()
    result = exe.parent / 'battle-looks-smoke-result.json'
    if result.exists():
        result.unlink()
    subprocess.run([str(exe), '--battle-looks-smoke'], cwd=exe.parent, check=True, timeout=4 * 3600)
    return json.loads(result.read_text(encoding='utf-8'))


def table(firered, letsgo):
    rows = [('', 'frames', 'mean ms', 'p95 ms', 'p99 ms', 'worst ms', 'materials made during looks')]
    for name, data in (('FireRed alone', firered), ("with Let's Go", letsgo)):
        f = data['frame_times_while_a_look_played_ms']
        rows.append((name, f['frames'], f'{f["mean"]:.2f}', f'{f["p95"]:.2f}', f['p99'] and f'{f["p99"]:.2f}', f'{f["max"]:.2f}', data['materials_made_during_looks']))
    return '\n'.join(' | '.join(str(c) for c in r) for r in rows)


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument('out')
    ap.add_argument('--firered', required=True)
    ap.add_argument('--letsgo', required=True)
    ap.add_argument('--foe', default='ONIX')
    ap.add_argument('--only', default='')
    a = ap.parse_args(argv)
    from PIL import Image, ImageDraw
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    only = {m for m in a.only.split(',') if m}
    for mid in TWENTY:
        if only and mid not in only:
            continue
        name = mid.removeprefix('MOVE_').lower()
        secs = length_secs(mid)
        rows = [(f'{name} FireRed alone {secs:.2f}s', stills(a.firered, mid, out, 'firered', a.foe)),
                (f"{name} with Let's Go {secs:.2f}s", stills(a.letsgo, mid, out, 'letsgo', a.foe))]
        strip(Image, ImageDraw, rows, out / f'strip-{name}.png')
        print('wrote', name)
    text = table(smoke(a.firered), smoke(a.letsgo))
    (out / 'frame-times.txt').write_text(text + '\n', encoding='utf-8')
    print(text)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
