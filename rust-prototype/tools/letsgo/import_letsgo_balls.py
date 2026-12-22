"""Import Let's Go's own Poke Ball models and their capture clips, from the player's local Let's Go RomFS (0.11.0 W-2).

usage: python import_letsgo_balls.py <Let's Go RomFS root>      (import_letsgo_trainers.py runs it after the people)

Five ball packs of bin/archive/chara/data/ob have a model: ob0204 the POKE BALL (it also holds the capture clips),
ob0201 MASTER, ob0202 ULTRA, ob0203 GREAT, ob0212 PREMIER. Each becomes assets/models/ball_<kind>/ball_<kind>.glb with
the original skeleton (char2glb) and the ball's clips, named for what the battle shows (BALL_CLIPS below, every name
a clip of the POKE BALL's pack). All five balls share one skeleton (Waist, LowerParts, UpperParts), so every ball
plays the POKE BALL's clips on its own model. A ball with no pack of its own (SAFARI, NET, DIVE, NEST, REPEAT, TIMER,
LUXURY) is made from the pack nearest its colours with the colours of FireRed's own ball on its one colour picture (OWN_BALLS below); the game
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
import anim_names, bntx, char2glb, gfbanm, gfpak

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
    'safari': (5, 'poke', 'cap', (0.42, 0.50, 0.20)),       # the camouflage green
    'net': (6, 'great', 'cap', (0.10, 0.30, 0.32)),         # dark with a teal middle
    'dive': (7, 'great', 'cap', (0.50, 0.80, 0.95)),        # pale blue
    'nest': (8, 'poke', 'cap', (0.45, 0.78, 0.22)),         # green
    'repeat': (9, 'poke', 'cap', (0.95, 0.50, 0.12)),       # orange
    'timer': (10, 'premier', 'cap', (0.92, 0.40, 0.25)),    # white with a red-orange top
    'luxury': (11, 'ultra', 'chroma', (0.90, 0.35, 0.15)),  # black with a red-gold mark
}
CAP_CHROMA = 0.35       # a pixel of the POKE BALL's picture this far from grey is its cap (the disc and its square)
LOOK_SHADE = 0.8        # how much of the source's light and shade the new colour keeps


def cap_mask(poke_rgb):
    """The cap's pixels of the common layout: where the POKE BALL's picture (floats 0..1, h x w x 3) is coloured."""
    return (poke_rgb.max(axis=2) - poke_rgb.min(axis=2)) > CAP_CHROMA


def recolour(src_rgb, mask, target):
    """`src_rgb` (floats 0..1, h x w x 3) with the pixels of `mask` in `target`'s colour, each at its own light relative to the masked pixels' mean (the picture's
    shading stays); the rest of the picture is untouched."""
    import numpy as np
    lum = src_rgb @ np.array([0.299, 0.587, 0.114])
    ref = max(float(lum[mask].mean()), 1e-3) if mask.any() else 1.0
    shade = np.power(np.clip(lum / ref, 0.0, 4.0), LOOK_SHADE)
    out = src_rgb.copy()
    out[mask] = np.clip(np.array(target)[None, :] * shade[mask][:, None], 0.0, 1.0)
    return out


def own_picture(kind, pictures):
    """The colour picture (floats 0..1, h x w x 3) of OWN_BALLS[kind]: `pictures` = {kind: that kind's picture} of the five packs."""
    _, source, mode, target = OWN_BALLS[kind]
    src = pictures[source]
    mask = cap_mask(pictures['poke']) if mode == 'cap' else cap_mask(src)
    return recolour(src, mask, target)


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
            entry = entries.get(key) or {'key': key, 'file': 'models/%s/%s.glb' % (key, key)}
            dst = os.path.join(models, entry['file'].split('/', 1)[1])
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            tmp = dst + '.new'
            texdir = os.path.join(work, 'own-' + kind)
            shutil.copytree(folders[source], texdir)
            png = os.path.join(texdir, colour_name(packs[source]) + '.png')
            Image.fromarray((own_picture(kind, pictures) * 255 + 0.5).astype(np.uint8)).save(png)
            try:
                info = char2glb.convert(pack_path(romfs, packs[source]), tmp, texdir=texdir, clips=dict(clips), stand=True)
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
        entry = entries.get(key) or {'key': key, 'file': 'models/%s/%s.glb' % (key, key)}
        dst = os.path.join(models, entry['file'].split('/', 1)[1])
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        tmp = dst + '.new'
        try:
            # A thing: it stands on its origin (stand), and plays the clips above on its own skeleton.
            info = char2glb.convert(src, tmp, clips=dict(clips), stand=True)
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
        made.append(key)
        print(key, 'clips', info['clips'])
    made_own = own_balls(romfs, models, entries, clips, failed)
    made += made_own
    # Keep the manifest's order: the entries already there first, the balls after.
    keys = [e['key'] for e in manifest] + [k for k in entries if k not in {e['key'] for e in manifest}]
    json.dump([entries[k] for k in keys], open(manifest_path, 'w', encoding='utf8'), indent=2)
    for key, why in failed:
        print(key, 'not imported (drawn as the POKE BALL):', why)
    print('balls: %d of %d ball models made' % (len(made), len(BALLS) + len(OWN_BALLS)))
    return len(made)


if __name__ == '__main__':
    main(sys.argv[1])
