"""Riding, from the player's own Let's Go files (BL-3250, design 0.13.0 RD-1 and RD-6).

Which kinds can be ridden is read from the files, never from a list: a Pokemon pack whose animation config names a state
`ride_default` (and a player pack whose config names `ri<dex>_move` / `ride<dex>_move` states) holds the ride clips
`ri<dex>_wait01_loop`, `ri<dex>_walk01_loop` and, for one kind, `ri<dex>_jump01`.

- The Pokemon keeps them as RideIdle, RideWalk and RideJump (pokemon_ride_clips).
- The player's model gets the rider's motions of every kind the player pack has, as Ride<dex>Idle, Ride<dex>Walk and
  Ride<dex>Jump (rider_clips), carried over by BONE NAME from the pack that holds them (the hero's) to the player's own
  skeleton (retarget), because the two skeletons have the same joints and parents but not the same lengths.
- A kind is rideable when its made model carries RideIdle and RideWalk and the player's made model carries that
  kind's rider motions (mark_rideable): data the game reads.

Facts (research/ride-motions-facts-2026-12-01.md): a ride clip keys the translation of about sixty bones at the SOURCE
skeleton's own bind value, whatever the bone does, and keys rotations on every bone; the one translation that moves is
the pelvis (Waist), which is how the rider is placed on the mount (there is no seat node: the clip is authored in the
Pokemon's root space).
"""
import os, re, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gfpak, gfbmdl, anim_names, char2glb
from gf2glb import quat_xyz, decode_vertices

# A ride clip's own name, and the states of the animation config it is found under.
RIDE_CLIP = re.compile(r'^ri(\d{4})_(wait|walk|jump)\d*(?:_loop)?$')
RIDE_STATE = re.compile(r'^(?:ride_default|ri(?:de)?\d{4}_move|ri\d{4}_jump\d+)$')
KIND_NAME = {'wait': 'Idle', 'walk': 'Walk', 'jump': 'Jump'}
# The joint a rider's pelvis is keyed on (every Let's Go person rig names it so): the one translation of a ride clip
# that really moves, which puts the rider on the mount.
SEAT_BONE = 'Waist'
ROOT_BONE = 'Origin'
EPS = 1e-3


def ride_clips(files, named, dex=None):
    """{(dex, kind of clip): parsed clip} for the ride clips of a pack: a clip named ri<dex>_wait / _walk / _jump that its
    animation config lists under a ride state. `named` is anim_names.resolve of the same files; `dex` limits it to one
    kind's own clips (a Pokemon pack)."""
    out = {}
    for _, d in files:
        if d[:4] != anim_names.CONFIG:
            continue
        for m in re.finditer(rb'[A-Za-z0-9_./]{3,}', d):
            parts = m.group(0).decode().split('/')
            hit = RIDE_CLIP.match(parts[-1])
            # A jump is a state of its own (the clip's own name) in the player's config.
            if hit and (any(RIDE_STATE.match(p) for p in parts[:-1]) or RIDE_STATE.match(parts[-1])) and parts[-1] in named:
                n = int(hit.group(1))
                if dex is None or n == dex:
                    out[(n, KIND_NAME[hit.group(2)])] = named[parts[-1]]
    return out


def pokemon_ride_clips(files, named, dex):
    """{'RideIdle': clip, 'RideWalk': clip, 'RideJump': clip} of the Pokemon's own ride state; empty without one."""
    return {'Ride' + kind: a for (_, kind), a in sorted(ride_clips(files, named, dex).items())}


def _same(a, b):
    return all(abs(x - y) <= EPS for x, y in zip(a, b))


def _quat_same(a, b):
    """Two rotations (quaternions) alike: q and -q are one rotation."""
    return _same(a, b) or _same(a, [-x for x in b])


def _bind_quat(bone):
    return quat_xyz(*bone['rot'])


def retarget(anim, src, dst, seat_lift=0.0):
    """The clip `anim`, made for the skeleton `src` (gfbmdl bones), carried by bone name onto `dst`.
    - A bone the other skeleton has not (the hero's bag and hair) is left out; a bone only `dst` has stays as it is.
    - A track that only repeats the source's own bind pose (every key equal to it) is dropped: the bone keeps `dst`'s own.
    - A rotation that moves is carried as it is (the two skeletons turn their joints alike).
    - A translation that moves is carried as the source's key plus the difference of the two bind translations, so a
      bone that is only a little longer stays a little longer; the pelvis (SEAT_BONE) instead moves by `seat_lift` (see
      seat_depth): where it sits is the mount's, only how far it hangs below it is the rider's.
    - The root keeps its own keys (the travel the importer takes out)."""
    s_by = {b['name']: b for b in src}
    d_by = {b['name']: b for b in dst}
    bones = {}
    for name, tr in anim['bones'].items():
        if name not in s_by or name not in d_by:
            continue
        sb, db = s_by[name], d_by[name]
        new = dict(scale=None, rot=None, trans=None)
        if tr['rot'] and not all(_quat_same(v, _bind_quat(sb)) for _, v in tr['rot']):
            new['rot'] = tr['rot']
        if tr['scale'] and not all(_same(v, sb['scale']) for _, v in tr['scale']):
            new['scale'] = tr['scale']
        if tr['trans']:
            if name == ROOT_BONE:
                new['trans'] = tr['trans']
            elif not all(_same(v, sb['trans']) for _, v in tr['trans']) or name == SEAT_BONE:
                delta = (0.0, seat_lift, 0.0) if name == SEAT_BONE else tuple(d - s for d, s in zip(db['trans'], sb['trans']))
                new['trans'] = [(f, tuple(x + y for x, y in zip(v, delta))) for f, v in tr['trans']]
        if new['rot'] or new['trans'] or new['scale']:
            bones[name] = new
    return dict(frames=anim['frames'], fps=anim['fps'], bones=bones, visible={}, events=[])


def seat_depth(model):
    """How far the lowest vertex the pelvis owns (a vertex whose strongest joint is the Waist or the Hips) hangs below the
    Waist joint in the bind pose, in the model's own units: where a rider's seat is under his pelvis. `model` is a
    gfbmdl.load of the model."""
    bones = model['bones']
    bind = [(tuple(b['trans']), tuple(quat_xyz(*b['rot'])), tuple(b['scale'])) for b in bones]
    worlds = char2glb.world_matrices(bones, bind)
    idx = {b['name']: i for i, b in enumerate(bones)}
    if SEAT_BONE not in idx:
        return 0.0
    skin_list = [i for i, b in enumerate(bones) if not b['rigid']]
    owners = {SEAT_BONE, 'Hips'}
    low = None
    for grp in model['groups']:
        _, cols = decode_vertices(model['meshes'][grp['mesh']])
        if 11 not in cols or 12 not in cols:
            continue
        for v, ids, ws in zip(cols[0], cols[11], cols[12]):
            top = max(range(len(ids)), key=lambda k: ws[k])
            joint = skin_list[ids[top]] if ids[top] < len(skin_list) else 0
            if bones[joint]['name'] in owners and (low is None or v[1] < low):
                low = v[1]
    return 0.0 if low is None else float(worlds[idx[SEAT_BONE]][1, 3] - low)


def player_model(pack):
    """The model of a Let's Go person's pack, as char2glb takes it."""
    files = gfpak.read(pack)
    cands = [gfbmdl.load(d) for _, d in files if d[:4] == b'\x20\x00\x00\x00']
    return files, min(cands, key=lambda c: (sum('_rare' in n for n in c['textures']), -len(c['meshes'])))


def rider_clips(rider_pack, player_pack):
    """{'Ride<dex>Idle'...: clip} for the player's model: every ride clip the rider's pack holds under a ride state, carried
    onto the player's skeleton (retarget). `rider_pack`, `player_pack`: paths of the two packs."""
    files, hero = player_model(rider_pack)
    named = anim_names.resolve(files, gfpak.name_hashes(rider_pack))
    _, own = player_model(player_pack)
    lift = seat_depth(own) - seat_depth(hero)
    return {'Ride%04d%s' % (dex, kind): retarget(a, hero['bones'], own['bones'], lift)
            for (dex, kind), a in sorted(ride_clips(files, named).items())}


def mark_rideable(manifest, player_key):
    """Sets `rideable` on every Pokemon entry of the manifest (a list of dicts): true when its made model carries RideIdle
    and RideWalk and the player's made model carries that kind's rider motions (Ride<dex>Idle and Ride<dex>Walk). Called by
    both importers over the manifest they write, so the answer is right whichever of them ran last. Returns the number of
    rideable kinds."""
    player = next((e for e in manifest if e.get('key') == player_key), None)
    has = set(player.get('clips', [])) if player else set()
    count = 0
    for e in manifest:
        if not e.get('dex'):
            continue
        clips = set(e.get('clips', []))
        ok = {'RideIdle', 'RideWalk'} <= clips and {'Ride%04dIdle' % e['dex'], 'Ride%04dWalk' % e['dex']} <= has
        e['rideable'] = ok
        count += ok
    return count
