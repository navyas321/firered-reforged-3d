"""Import Let's Go's own Poke Ball models and their capture clips, from the player's local Let's Go RomFS (0.11.0 W-2).

usage: python import_letsgo_balls.py <Let's Go RomFS root>      (import_letsgo_trainers.py runs it after the people)

Five ball packs of bin/archive/chara/data/ob have a model: ob0204 the POKE BALL (it also holds the capture clips),
ob0201 MASTER, ob0202 ULTRA, ob0203 GREAT, ob0212 PREMIER. Each becomes assets/models/ball_<kind>/ball_<kind>.glb with
the original skeleton (char2glb) and the ball's clips, named for what the battle shows (BALL_CLIPS below, every name
a clip of the POKE BALL's pack). All five balls share one skeleton (Waist, LowerParts, UpperParts), so every ball
plays the POKE BALL's clips on its own model. A ball with no pack of its own (SAFARI, NET, DIVE, NEST, REPEAT, TIMER,
LUXURY) is the POKE BALL's shape with the colours and marks of FireRed's own ball on its one colour picture (OWN_BALLS below); the game
draws a Brilliant Diamond model of the same key where Setup has one (it replaces the file), else the nearest-coloured ball by key (src/battle_stage.rs ball_key). Each model is an
entry of assets/models/slice-models.json (moves "static", like every thing).

Let's Go's files are read in place and only the models and clips made here are written; nothing of the game is copied
or printed.
"""
import hashlib
import json
import os
import shutil
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import anim_names, bntx, char2glb, gfbanm, gfpak, model_records, par

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

# The balls that have a model: (the game's key, the pack). The key is what src/battle_stage.rs ball_key looks up.
BALLS = [
    ('poke', 'ob0204_00_monsterball'),
    ('master', 'ob0201_00_masterball'),
    ('ultra', 'ob0202_00_ultraball'),
    ('great', 'ob0203_00_greatball'),
    ('premier', 'ob0212_00_premierball'),
]
# balls-own-colours: the seven FireRed balls Let's Go has no pack for. Every pack has ONE colour picture (`<pack>_obj_col`), the same layout in all five: the cap's disc and
# its square on the left (the POKE BALL's is the red one). Each ball: (its item number, the kind whose pack it is made from, how its colours go on that picture, FireRed's own
# colour of it). The colours are the dominant ones of FireRed's own icons (graphics/items/icons/<name>_ball.png), read once: 'cap' puts the colour on the cap, its light and
# shade kept; 'chroma' puts it where the source picture has colour (the ULTRA BALL's yellow mark). No two are alike (test_ball_own_colours.py).
OWN_BALLS = {
    'safari': (5, 'poke', 'cap', (0.29, 0.55, 0.39)),       # green under camouflage patches
    'net': (6, 'poke', 'cap', (0.29, 0.70, 0.77)),          # teal under a dark net
    'dive': (7, 'poke', 'cap', (0.55, 0.82, 1.00)),         # pale blue, a light crown and a white wave
    'nest': (8, 'poke', 'cap', (0.48, 0.78, 0.21)),         # leaf green with a pale band
    'repeat': (9, 'poke', 'cap', (1.00, 0.58, 0.23)),       # orange with a yellow ring round a grey eye
    'timer': (10, 'poke', 'cap', (0.97, 0.95, 0.98)),       # white, grey behind, a red-orange stripe over the top
    'luxury': (11, 'poke', 'cap', (0.32, 0.32, 0.36)),      # black with a red and a gold band
}
# BUG-08145ec0: the marks of FireRed's own ball pictures, painted by where a pixel sits on the ball: `d` = its direction from the middle (x right, y up, z to the button).
SPOTS = [(0.0, 0.95, 0.3), (0.7, 0.6, 0.4), (-0.65, 0.55, 0.5), (0.3, 0.45, 0.85), (-0.9, 0.35, -0.2), (0.85, 0.3, -0.45), (0.1, 0.55, -0.83), (-0.45, 0.75, -0.5),
         (-0.25, 0.2, 0.95), (0.55, 0.15, -0.8)]


def marks(kind, d):
    """The marks of a ball as [(mask, colour)], laid in this order over its cap colour. `d`: h x w x 3 unit directions (NaN where the picture is on no part of the ball)."""
    import numpy as np
    x, y, z = d[..., 0], d[..., 1], d[..., 2]
    with np.errstate(invalid='ignore'):
        def near(c):
            c = np.array(c) / np.linalg.norm(c)
            return np.arccos(np.clip(d @ c, -1.0, 1.0))
        if kind == 'safari':
            return [(near(c) < (0.34 if i % 2 else 0.26), (0.70, 0.65, 0.20) if i % 2 else (0.42, 0.38, 0.02)) for i, c in enumerate(SPOTS)]
        if kind == 'net':
            return [((np.abs(np.sin(5.0 * x)) < 0.22) | (np.abs(np.sin(5.0 * z)) < 0.22), (0.20, 0.26, 0.26))]
        if kind == 'dive':
            return [(y > 0.86, (0.86, 0.82, 0.98)), (np.abs(y - 0.48 - 0.08 * np.sin(6.0 * np.arctan2(x, z))) < 0.07, (1.0, 1.0, 1.0))]
        if kind == 'nest':
            return [((y > 0.42) & (y < 0.66), (0.91, 0.91, 0.52))]
        if kind == 'repeat':
            eye = near((0.0, 0.75, 0.66))
            return [(eye < 0.58, (1.00, 0.93, 0.25)), (eye < 0.30, (0.60, 0.60, 0.68))]
        if kind == 'timer':
            return [(z < -0.2, (0.50, 0.50, 0.55)), (np.abs(x) < 0.2, (0.95, 0.45, 0.18))]
        return [((y > 0.24) & (y < 0.36), (0.75, 0.30, 0.20)), ((y >= 0.36) & (y < 0.54), (0.93, 0.66, 0.20))]


def places(path, size):
    """h x w x 3: for each pixel of the model's picture, the direction from the ball's middle of the point that wears it (NaN where none does). `path`: the ball's glb."""
    import struct
    import numpy as np
    data = open(path, 'rb').read()
    if data[:4] != b'glTF':
        raise ValueError('%s is no glb' % path)
    n = struct.unpack_from('<I', data, 12)[0]
    head, blob = json.loads(data[20:20 + n]), data[28 + n:]

    def read(i):
        a = head['accessors'][i]
        v = head['bufferViews'][a['bufferView']]
        kind = np.dtype({5126: '<f4', 5125: '<u4', 5123: '<u2', 5121: 'u1'}[a['componentType']])
        width = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3}[a['type']]
        start, step = v.get('byteOffset', 0) + a.get('byteOffset', 0), v.get('byteStride') or kind.itemsize * width
        return np.array([np.frombuffer(blob, kind, width, start + k * step) for k in range(a['count'])])

    parts = []
    for mesh in head['meshes']:
        for prim in mesh['primitives']:
            pos, uv = read(prim['attributes']['POSITION']), read(prim['attributes']['TEXCOORD_0'])
            idx = read(prim['indices']).ravel() if 'indices' in prim else np.arange(len(pos))
            parts.append((pos, uv, idx))
    every = np.concatenate([p[0] for p in parts])
    middle = (every.max(axis=0) + every.min(axis=0)) / 2
    h, w = size
    out = np.full((h, w, 3), np.nan)
    for pos, uv, idx in parts:
        for tri in idx.reshape(-1, 3):
            a, b, c = uv[tri] * (w, h)
            den = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
            if abs(den) < 1e-9:
                continue
            lo, hi = np.floor(uv[tri].min(axis=0) * (w, h)).astype(int), np.ceil(uv[tri].max(axis=0) * (w, h)).astype(int)
            px, py = np.meshgrid(np.arange(lo[0], hi[0] + 1) + 0.5, np.arange(lo[1], hi[1] + 1) + 0.5)
            l1 = ((b[1] - c[1]) * (px - c[0]) + (c[0] - b[0]) * (py - c[1])) / den
            l2 = ((c[1] - a[1]) * (px - c[0]) + (a[0] - c[0]) * (py - c[1])) / den
            inside = (l1 >= -0.02) & (l2 >= -0.02) & (1 - l1 - l2 >= -0.02)
            q = pos[tri] - middle
            point = l1[inside][:, None] * q[0] + l2[inside][:, None] * q[1] + (1 - l1 - l2)[inside][:, None] * q[2]
            out[py[inside].astype(int) % h, px[inside].astype(int) % w] = point / np.maximum(np.linalg.norm(point, axis=1, keepdims=True), 1e-9)
    return out


CAP_CHROMA = 0.35       # a pixel of the POKE BALL's picture this far from grey is its cap (the disc and its square)
LOOK_SHADE = 0.8        # how much of the source's light and shade the new colour keeps


def cap_mask(poke_rgb):
    """The cap's pixels of the common layout: where the POKE BALL's picture (floats 0..1, h x w x 3) is coloured."""
    return (poke_rgb.max(axis=2) - poke_rgb.min(axis=2)) > CAP_CHROMA


def recolour(src_rgb, mask, target, painted=()):
    """`src_rgb` (floats 0..1, h x w x 3) with the pixels of `mask` in `target`'s colour, each at its own light relative to the masked pixels' mean (the picture's
    shading stays); the rest of the picture is untouched."""
    import numpy as np
    lum = src_rgb @ np.array([0.299, 0.587, 0.114])
    ref = max(float(lum[mask].mean()), 1e-3) if mask.any() else 1.0
    shade = np.power(np.clip(lum / ref, 0.0, 4.0), LOOK_SHADE)
    out = src_rgb.copy()
    out[mask] = np.clip(np.array(target)[None, :] * shade[mask][:, None], 0.0, 1.0)
    for where, colour in painted:
        on = mask & where
        out[on] = np.clip(np.array(colour)[None, :] * shade[on][:, None], 0.0, 1.0)
    return out


def own_picture(kind, pictures, directions=None):
    """The colour picture (floats 0..1, h x w x 3) of OWN_BALLS[kind]: `pictures` = {kind: that kind's picture} of the five packs; `directions` (places()) lays its marks."""
    _, source, mode, target = OWN_BALLS[kind]
    src = pictures[source]
    mask = cap_mask(pictures['poke']) if mode == 'cap' else cap_mask(src)
    return recolour(src, mask, target, marks(kind, directions) if directions is not None else ())


# The clips the battle plays, by the name the game looks up, and the clip of the POKE BALL's pack each one is:
#   Absorb  the lid opens on the Pokemon that goes into the ball (the throw's hit, a recall)
#   Open    the lid opens and the Pokemon comes out (a send-out, a break-out: Let's Go's "failure")
#   Fall    the ball falls to the ground and settles (85 frames at 60 a second)
#   Rock1..3  one shake of the ball; the game plays the first for the first shake, and so on round
#   Close   the lid closes on the Pokemon that went in (11 frames)
#   Click   the ball is caught: it closes and glints (25 frames)
#   Wait    the ball resting on the ground (161 frames)
BALL_CLIPS = {
    'Absorb': 'capture01_absorb',
    'Open': 'capture01_failure',
    'Fall': 'capture01_fall',
    'Rock1': 'capture01_yure01',
    'Rock2': 'capture01_yure02',
    'Rock3': 'capture01_yure03',
    'Close': 'capture01_close',
    'Click': 'capture01_success',
    'Wait': 'capture01_waitB',
}


def pack_path(romfs, pack):
    return os.path.join(romfs, 'bin', 'archive', 'chara', 'data', 'ob', pack + '.gfpak')


def ball_clips(poke_pack):
    """{the game's clip name: parsed clip} from the POKE BALL's pack. The capture clips are written under two
    file headers (04 and 0c root offsets): gfbanm reads both, so each is tried by name, whatever its header."""
    files = gfpak.read(poke_pack)
    index = anim_names.file_indexes(files, gfpak.name_hashes(poke_pack))
    out = {}
    for name, source in BALL_CLIPS.items():
        if source not in index:
            raise ValueError('the POKE BALL pack has no clip %s' % source)
        out[name] = gfbanm.load(files[index[source]][1])
    return out


def exported_textures(romfs, pack, folder):
    """The pack's pictures as png files in `folder`; returns the folder."""
    os.makedirs(folder, exist_ok=True)
    for _, data in gfpak.read(pack_path(romfs, pack)):
        if data[:4] == b'BNTX':
            bntx.export(data, folder)
    return folder


def colour_name(pack):
    """The pack's colour picture's name: ob0203_00_greatball -> ob0203_00_obj_col."""
    return pack[:pack.index('_00') + 3] + '_obj_col'


def made_alone(make, unit):
    """make(unit), unit[0] the ball: out of memory, it is made once more in a process of its own; again, a MemoryError that names it."""
    return par.run_ordered(make, [unit], n=1, gate='balls', again_alone=True)[0]


def _ball(unit):
    """A ball with its own pack. A thing: it stands on its origin (stand), and plays the clips on its own skeleton."""
    _, src, tmp, clips = unit
    return char2glb.convert(src, tmp, clips=dict(clips), stand=True)


def _own_ball(unit):
    """A ball made from another's pack: once in its plain colour, for where each pixel sits on the ball; then with its marks."""
    import numpy as np
    from PIL import Image
    _, kind, src, tmp, texdir, clips, png, pictures, source = unit
    char2glb.convert(src, tmp, texdir=texdir, clips=dict(clips), stand=True)
    directions = places(tmp, pictures[source].shape[:2])
    Image.fromarray((own_picture(kind, pictures, directions) * 255 + 0.5).astype(np.uint8)).save(png)
    return char2glb.convert(src, tmp, texdir=texdir, clips=dict(clips), stand=True)


def own_balls(romfs, models, entries, clips, failed):
    """balls-own-colours: the seven balls with no pack are made from the nearest pack with FireRed's own colours (OWN_BALLS). Returns the keys made; `entries` is the manifest's."""
    import tempfile
    import numpy as np
    from PIL import Image
    packs = dict(BALLS)
    work = tempfile.mkdtemp(prefix='balls-own-')
    folders, pictures = {}, {}
    try:
        for kind in {'poke'} | {v[1] for v in OWN_BALLS.values()}:
            if not os.path.exists(pack_path(romfs, packs[kind])):
                return []
            folders[kind] = exported_textures(romfs, packs[kind], os.path.join(work, kind))
            pictures[kind] = np.asarray(Image.open(os.path.join(folders[kind], colour_name(packs[kind]) + '.png')).convert('RGB'), dtype=np.float32) / 255.0
        made = []
        for kind, (_, source, _, _) in sorted(OWN_BALLS.items()):
            key = 'ball_' + kind
            held = model_records.kept(models, 'lg-' + key)
            if held:
                entries[key] = held
                made.append(key)
                print(key, 'in its own colours')
                continue
            entry = entries.get(key) or {'key': key, 'file': 'models/%s/%s.glb' % (key, key)}
            dst = os.path.join(models, entry['file'].split('/', 1)[1])
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            tmp = dst + '.new'
            texdir = os.path.join(work, 'own-' + kind)
            shutil.copytree(folders[source], texdir)
            png = os.path.join(texdir, colour_name(packs[source]) + '.png')
            Image.fromarray((own_picture(kind, pictures) * 255 + 0.5).astype(np.uint8)).save(png)
            try:
                info = made_alone(_own_ball, (key, kind, pack_path(romfs, packs[source]), tmp, texdir, clips, png, pictures, source))
            except MemoryError:
                raise      # out of memory twice: the run ends naming the ball, never a ball left out
            except Exception as e:
                failed.append((key, e))
                if os.path.exists(tmp):
                    os.remove(tmp)
                continue
            os.replace(tmp, dst)
            entry.update(letsgo_pack='bin/archive/chara/data/ob/%s.gfpak' % packs[source], clip_speed=[0, 0, 0], moves='static',
                         sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest())
            entry.pop('height', None)
            entry.pop('scale', None)
            entries[key] = entry
            model_records.keep(models, 'lg-' + key, entry, [os.path.relpath(dst, models)])
            made.append(key)
            print(key, 'in its own colours, clips', info['clips'])
        return made
    finally:
        shutil.rmtree(work, ignore_errors=True)


def main(romfs):
    models = os.path.join(ROOT, 'assets', 'models')
    manifest_path = os.path.join(models, 'slice-models.json')
    manifest = json.load(open(manifest_path, encoding='utf8')) if os.path.exists(manifest_path) else []
    entries = {e['key']: e for e in manifest}
    poke = pack_path(romfs, BALLS[0][1])
    if not os.path.exists(poke):
        print('balls: no POKE BALL pack in this RomFS; the balls stay drawn by the game')
        return 0
    clips = ball_clips(poke)
    made, failed = [], []
    for kind, pack in BALLS:
        src = pack_path(romfs, pack)
        key = 'ball_' + kind
        if not os.path.exists(src):
            failed.append((key, 'no pack %s' % pack))
            continue
        held = model_records.kept(models, 'lg-' + key)
        if held:
            entries[key] = held
            made.append(key)
            print(key)
            continue
        entry = entries.get(key) or {'key': key, 'file': 'models/%s/%s.glb' % (key, key)}
        dst = os.path.join(models, entry['file'].split('/', 1)[1])
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        tmp = dst + '.new'
        try:
            info = made_alone(_ball, (key, src, tmp, clips))
        except MemoryError:
            raise
        except Exception as e:
            failed.append((key, e))
            if os.path.exists(tmp):
                os.remove(tmp)
            continue
        os.replace(tmp, dst)
        entry.update(letsgo_pack='bin/archive/chara/data/ob/%s.gfpak' % pack, clip_speed=[0, 0, 0], moves='static',
                     sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest())
        entry.pop('height', None)
        entry.pop('scale', None)
        entries[key] = entry
        model_records.keep(models, 'lg-' + key, entry, [os.path.relpath(dst, models)])
        made.append(key)
        print(key, 'clips', info['clips'])
    made_own = own_balls(romfs, models, entries, clips, failed)
    made += made_own
    # Keep the manifest's order: the entries already there first, the balls after.
    keys = [e['key'] for e in manifest] + [k for k in entries if k not in {e['key'] for e in manifest}]
    with open(manifest_path + '.tmp', 'w', encoding='utf8') as f:
        json.dump([entries[k] for k in keys], f, indent=2)
    os.replace(manifest_path + '.tmp', manifest_path)
    for key, why in failed:
        print(key, 'not imported (drawn as the POKE BALL):', why)
    print('balls: %d of %d ball models made' % (len(made), len(BALLS) + len(OWN_BALLS)))
    return len(made)


if __name__ == '__main__':
    main(sys.argv[1])
