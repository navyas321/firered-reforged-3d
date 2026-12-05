"""Import Let's Go's own Poke Ball models and their capture clips, from the player's local Let's Go RomFS (0.11.0 W-2).

usage: python import_letsgo_balls.py <Let's Go RomFS root>      (import_letsgo_trainers.py runs it after the people)

Five ball packs of bin/archive/chara/data/ob have a model: ob0204 the POKE BALL (it also holds the capture clips),
ob0201 MASTER, ob0202 ULTRA, ob0203 GREAT, ob0212 PREMIER. Each becomes assets/models/ball_<kind>/ball_<kind>.glb with
the original skeleton (char2glb) and the ball's clips, named for what the battle shows (BALL_CLIPS below, every name
a clip of the POKE BALL's pack). All five balls share one skeleton (Waist, LowerParts, UpperParts), so every ball
plays the POKE BALL's clips on its own model. A ball with no pack of its own (SAFARI, NET, DIVE, NEST, REPEAT, TIMER,
LUXURY) is drawn with the model nearest its colours: the game does that by key (src/battle_stage.rs ball_key). Each model is an
entry of assets/models/slice-models.json (moves "static", like every thing).

Let's Go's files are read in place and only the models and clips made here are written; nothing of the game is copied
or printed.
"""
import hashlib
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import anim_names, char2glb, gfbanm, gfpak

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

# The balls that have a model: (the game's key, the pack). The key is what src/battle_stage.rs ball_key looks up.
BALLS = [
    ('poke', 'ob0204_00_monsterball'),
    ('master', 'ob0201_00_masterball'),
    ('ultra', 'ob0202_00_ultraball'),
    ('great', 'ob0203_00_greatball'),
    ('premier', 'ob0212_00_premierball'),
]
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
    # Keep the manifest's order: the entries already there first, the balls after.
    keys = [e['key'] for e in manifest] + [k for k in entries if k not in {e['key'] for e in manifest}]
    json.dump([entries[k] for k in keys], open(manifest_path, 'w', encoding='utf8'), indent=2)
    for key, why in failed:
        print(key, 'not imported (drawn as the POKE BALL):', why)
    print('balls: %d of %d ball models made' % (len(made), len(BALLS)))
    return len(made)


if __name__ == '__main__':
    main(sys.argv[1])
