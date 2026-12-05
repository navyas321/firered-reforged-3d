"""0.26.0 step O3 PROOF (design MOVES-animation-overhaul.md MO-38): the sheets of bodies, the added moves, the six signature moves and the Mega
scene, made ON THE DEV PC from the game's own hidden picture runs. NOT run by CI, never run on a build host; the pictures and sheets stay
on the dev PC (never committed, never in CI, MO-38).

    python tools/move_body_sheets.py <game exe> <out dir> [--only bodies,added,signature,mega] [--foe ONIX]

1. bodies.png: twelve Pokemon (rows) each doing a tail, a horn, a foot, a jaw and a wing move (columns): one still at the hit of
   IRON TAIL, MEGAHORN, HI JUMP KICK, CRUNCH and WING ATTACK. (MO-7: the model's own clip where the Let's Go pack has one.)
2. added-<TYPE>.png, one for each type: the 182 added moves of that type, a still at the hit each, the move, the FireRed move it started
   from (MO-6) and its step under it. It runs `<exe> --battle-looks-sheet` once (every move once).
3. signature-<MOVE>.png, six: 12 frames of the move used by its own legendary (above) and by SMEARGLE (under), BATTLE SCENES FULL, each
   labelled with its length (MO-28: the move is the event whoever uses it, the first shot on the face is the legendary's).
4. mega.png: 12 frames of the Mega scene (CHARIZARD X) at FULL: the quarter circle, the light and the ring of wind on the ground, the 0.3 s
   still as the sphere breaks.
Needs Pillow. It starts the game once for each run and waits for it; no other process of the dev PC's is touched.
"""
import argparse
import json
import shutil
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import move_proof_sheets as ps

ROOT = Path(__file__).resolve().parents[1]
FRAMES = 12
TILE = 220
LABEL = 40
BODY_MOVES = [('tail', 'MOVE_IRON_TAIL'), ('horn', 'MOVE_MEGAHORN'), ('foot', 'MOVE_HI_JUMP_KICK'), ('jaw', 'MOVE_CRUNCH'), ('wing', 'MOVE_WING_ATTACK')]
TWELVE = ['CHARIZARD', 'BLASTOISE', 'VENUSAUR', 'PIKACHU', 'SNORLAX', 'ONIX', 'GYARADOS', 'DRAGONITE', 'PIDGEOT', 'NIDOKING', 'RAPIDASH', 'MACHAMP']
SIGNATURE_USERS = {'MOVE_AEROBLAST': 'LUGIA', 'MOVE_SACRED_FIRE': 'HO_OH', 'MOVE_DOOM_DESIRE': 'JIRACHI', 'MOVE_PSYCHO_BOOST': 'DEOXYS',
                   'MOVE_LUSTER_PURGE': 'LATIOS', 'MOVE_MIST_BALL': 'LATIAS'}
MEGA_KEY = 'charizard_mega_x'


def play(exe, args, name, count, out_dir, tag):
    """One hidden run; the `count` stills it wrote (looks-<name>-*.png next to the exe) are moved to out_dir in time order and returned."""
    exe = Path(exe).resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    subprocess.run([str(exe)] + args, cwd=exe.parent, check=True, timeout=3600)
    got = sorted(exe.parent.glob(f'looks-{name}-*.png'), key=lambda p: int(p.stem.rsplit('-', 1)[1]))
    if len(got) < count:
        sys.exit(f'{tag}: only {len(got)} pictures for {count}')
    kept = []
    for i, p in enumerate(got[:count]):
        dest = out_dir / f'{tag}-{i + 1:02d}.png'
        shutil.move(str(p), dest)
        kept.append(dest)
    for p in got[count:]:
        p.unlink()
    return kept


def look_secs(mid):
    row = json.loads((ROOT / 'move-looks.json').read_text(encoding='utf-8'))['moves'][mid]
    return row['length'] / 60.0, row['hit'] / 60.0


def times_over(secs):
    return [round(secs * (i + 0.5) / FRAMES, 3) for i in range(FRAMES)]


def bodies(a, Image, ImageDraw, out):
    cells = []
    for species in TWELVE:
        for part, mid in BODY_MOVES:
            _, hit = look_secs(mid)
            name = mid.removeprefix('MOVE_').lower()
            got = play(a.exe, ['--battle-looks-pictures', mid, '--battle-looks-lead', species, '--battle-looks-user', '0', '--battle-looks-foe', a.foe,
                               '--battle-looks-scenes', 'plain', '--battle-looks-times', str(round(hit, 3))], name, 1, out / 'bodies', f'{species}-{part}')
            cells.append((got[0], f'{species} {part}: {name}'))
    ps.sheet(Image, ImageDraw, cells, len(BODY_MOVES), out / 'bodies.png')


def added(a, Image, ImageDraw, out):
    ps.run_sheet(a.exe, out / 'added-stills', a.foe)
    rows = json.loads((ROOT / 'move-o1.json').read_text(encoding='utf-8'))['moves']
    for t in sorted({r['type'] for r in rows.values()}):
        cells = []
        for mid, r in sorted(rows.items(), key=lambda kv: (kv[1]['step'], kv[0])):
            if r['type'] == t and r.get('like'):
                cells.append((ps.still(out / 'added-stills', mid, a.foe), f'{mid.removeprefix("MOVE_")} (like {r["like"].removeprefix("MOVE_")}) step {r["step"]}'))
        if cells:
            ps.sheet(Image, ImageDraw, cells, 5, out / f'added-{t}.png')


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


def signature(a, Image, ImageDraw, out):
    for mid, own in SIGNATURE_USERS.items():
        full, _ = look_secs(mid)
        rows = []
        for user in (own, 'SMEARGLE'):
            name = mid.removeprefix('MOVE_').lower()
            got = play(a.exe, ['--battle-looks-pictures', mid, '--battle-looks-lead', user, '--battle-looks-user', '0', '--battle-looks-foe', a.foe,
                               '--battle-looks-scenes', 'full', '--battle-looks-times', ','.join(str(t) for t in times_over(full))], name, FRAMES,
                       out / 'signature', f'{name}-{user}')
            rows.append((f'{name} by {user} {full:.2f}s', got))
        strip(Image, ImageDraw, rows, out / f'signature-{mid.removeprefix("MOVE_").lower()}.png')


def mega(a, Image, ImageDraw, out):
    secs = 5.0
    got = play(a.exe, ['--battle-looks-pictures', f'MEGA:{MEGA_KEY}', '--battle-looks-foe', a.foe, '--battle-looks-scenes', 'full',
                       '--battle-looks-times', ','.join(str(t) for t in times_over(secs))], f'mega-{MEGA_KEY}', FRAMES, out / 'mega', 'mega')
    strip(Image, ImageDraw, [(f'MEGA {MEGA_KEY} {secs:.1f}s', got)], out / 'mega.png')


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument('exe')
    ap.add_argument('out')
    ap.add_argument('--only', default='bodies,added,signature,mega')
    ap.add_argument('--foe', default='ONIX')
    a = ap.parse_args(argv)
    from PIL import Image, ImageDraw
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    todo = set(a.only.split(','))
    for name, fn in (('bodies', bodies), ('added', added), ('signature', signature), ('mega', mega)):
        if name in todo:
            fn(a, Image, ImageDraw, out)
            print('wrote', name, 'in', out)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
