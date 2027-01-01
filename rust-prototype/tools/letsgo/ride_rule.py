"""Riding, from the player's own Let's Go files (BL-3250, design 0.13.0 RD-1 and RD-6).

Which kinds can be ridden is read from the files, never from a list: a Pokemon pack whose animation config names a state
`ride_default` (and a player pack whose config names `ri<dex>_move` / `ride<dex>_move` states) holds the ride clips
`ri<dex>_wait01_loop`, `ri<dex>_walk01_loop` and, for one kind, `ri<dex>_jump01`.

- The Pokemon keeps them as RideIdle, RideWalk and RideJump (pokemon_ride_clips).
- The player's model gets the rider's motions of every kind the player pack has, as Ride<dex>Idle, Ride<dex>Walk and
  Ride<dex>Jump (rider), carried over by BONE NAME from the pack that holds them (the hero's) to the player's own
  skeleton (retarget), because the two skeletons have the same joints and parents but not the same lengths.
- A kind whose rider state has a sea-jump sub-state (`searidejump`) in the player pack's config is a WATER rider (sea_kinds);
  every other rideable kind is a land rider. The field reads that from the manifest (`ride_medium`), nothing is listed.
- A kind is rideable when its made model carries RideIdle and RideWalk and the player's made model carries that
  kind's rider motions (mark_rideable): data the game reads.

Facts (research/ride-motions-facts-2026-12-01.md): a ride clip keys the translation of about sixty bones at the SOURCE
skeleton's own bind value, whatever the bone does, and keys rotations on every bone; the one translation that moves is
the pelvis (Waist), which is how the rider is placed on the mount (there is no seat node: the clip is authored in the
mount's root space, at its native size).
"""
import math
import os, re, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gfpak, gfbmdl, anim_names, char2glb
from gf2glb import quat_xyz, decode_vertices

# A ride clip's own name, and the states of the animation config it is found under.
RIDE_CLIP = re.compile(r'^ri(\d{4})_(wait|walk|jump)\d*(?:_loop)?$')
RIDE_STATE = re.compile(r'^(?:ride_default|ri(?:de)?(\d{4})_move|ri(\d{4})_jump\d+)$')
# A state of the kind's own ride state that is a jump from the sea.
SEA_STATE = re.compile(r'^searidejump\d*$')
KIND_NAME = {'wait': 'Idle', 'walk': 'Walk', 'jump': 'Jump'}
# The joint a rider's pelvis is keyed on (every Let's Go person rig names it so): the one translation of a ride clip
# that really moves, which puts the rider on the mount.
SEAT_BONE = 'Waist'
ROOT_BONE = 'Origin'
EPS = 1e-3
# A rider's pack must hold at least this share of the player's own body bones, or its motions are not for his skeleton.
SAME_SKELETON = 0.8


def _paths(files):
    """Every state path (the strings of the configs that hold a '/'), split into its parts."""
    for _, d in files:
        if d[:4] != anim_names.CONFIG:
            continue
        for m in re.finditer(rb'[A-Za-z0-9_./]{3,}', d):
            parts = m.group(0).decode().split('/')
            if len(parts) > 1:
                yield parts


def ride_clips(files, named, dex=None):
    """{(dex, kind of clip): parsed clip} for the ride clips of a pack: a clip named ri<dex>_wait / _walk / _jump that its
    animation config lists under a ride state, whose own number (`ride<dex>_move`) is the clip's. `named` is
    anim_names.resolve of the same files; `dex` limits it to one kind's own clips (a Pokemon pack). A pack with two clips of one
    kind (ri0059_wait01_loop and ri0059_wait02_loop) gives the first by name in sorted order: the plain wait loop is 01."""
    found = {}
    for parts in _paths(files):
        hit = RIDE_CLIP.match(parts[-1])
        if not hit or parts[-1] not in named:
            continue
        n = int(hit.group(1))
        states = [RIDE_STATE.match(p) for p in parts[:-1] + [parts[-1]] if RIDE_STATE.match(p)]
        # A state that names a kind must name this clip's kind.
        if not states or any(num and int(num) != n for s in states for num in s.groups() if num):
            continue
        if dex is None or n == dex:
            found[(n, KIND_NAME[hit.group(2)], parts[-1])] = named[parts[-1]]
    out = {}
    for (n, kind, name) in sorted(found, key=lambda k: (k[0], k[1], k[2])):
        out.setdefault((n, kind), found[(n, kind, name)])
    return out


def sea_kinds(files):
    """The kinds whose ride state in the pack's config has a sea-jump sub-state: {dex}."""
    out = set()
    for parts in _paths(files):
        for i, p in enumerate(parts):
            hit = RIDE_STATE.match(p)
            num = hit and (hit.group(1) or hit.group(2))
            if num and any(SEA_STATE.match(q) for q in parts[i + 1:]):
                out.add(int(num))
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


def rider(rider_pack, player_pack):
    """({'Ride<dex>Idle'...: clip}, {dex of the water riders}) for the player's model: every ride clip the rider's pack holds
    under a ride state, carried onto the player's skeleton (retarget). `rider_pack`, `player_pack`: paths of the two packs.
    Raises ValueError, in plain words, when the pack holds no riding motions or is not made for this skeleton."""
    files, hero = player_model(rider_pack)
    named = anim_names.resolve(files, gfpak.name_hashes(rider_pack))
    _, own = player_model(player_pack)
    body = {b['name'] for b in own['bones'] if not b['name'].endswith('Skin') and not b['name'].startswith(('loc_', 'CamTgt'))}
    shared = len(body & {b['name'] for b in hero['bones']}) / max(1, len(body))
    if shared < SAME_SKELETON:
        raise ValueError('%s shares only %.0f%% of the bones of %s: its riding motions are not for this skeleton' % (
            os.path.basename(rider_pack), 100 * shared, os.path.basename(player_pack)))
    found = ride_clips(files, named)
    if not found:
        raise ValueError('%s holds no riding motions' % os.path.basename(rider_pack))
    lift = seat_depth(own) - seat_depth(hero)
    clips = {'Ride%04d%s' % (dex, kind): retarget(a, hero['bones'], own['bones'], lift) for (dex, kind), a in sorted(found.items())}
    return clips, sea_kinds(files)


# The floating motion of the player's pack (treading water): the swimmers' packs hold none of their own, and theirs is the same
# skeleton by name (reports/swimmers-design-1225.md step 4).
FLOAT = 'fi0160_float01_loop'


def _same_skeleton(source, own, source_pack, own_pack):
    """Raises ValueError, in plain words, where the two skeletons share too few body bones for a motion to be carried."""
    body = {b['name'] for b in own['bones'] if not b['name'].endswith('Skin') and not b['name'].startswith(('loc_', 'CamTgt'))}
    shared = len(body & {b['name'] for b in source['bones']}) / max(1, len(body))
    if shared < SAME_SKELETON:
        raise ValueError('%s shares only %.0f%% of the bones of %s: its motions are not for this skeleton' % (
            os.path.basename(source_pack), 100 * shared, os.path.basename(own_pack)))


def float_clips(source_pack, own_pack, lines):
    """{'Float': clip} for a swimmer's pack, nothing for any other: the floating motion of `source_pack` (the player's) carried
    onto the swimmer's skeleton (retarget), its pelvis moved by the difference of the two standing pelvises. A swimmer it
    cannot be made for is said in `lines` and is made without it."""
    if 'swimmer' not in os.path.basename(own_pack):
        return {}
    try:
        files, hero = player_model(source_pack)
        clip = anim_names.resolve(files, gfpak.name_hashes(source_pack)).get(FLOAT)
        if clip is None:
            raise ValueError('%s holds no floating motion' % os.path.basename(source_pack))
        _, own = player_model(own_pack)
        _same_skeleton(hero, own, source_pack, own_pack)
        at = lambda m: next(b['trans'][1] for b in m['bones'] if b['name'] == SEAT_BONE)
        return {'Float': retarget(clip, hero['bones'], own['bones'], at(own) - at(hero))}
    except MemoryError:
        raise
    except Exception as e:
        lines.append('people: no floating motion for %s (%s)' % (os.path.basename(own_pack), str(e) or type(e).__name__))
        return {}


def float_waist(clip, lift_m, scale=0.01):
    """The mean height (metres) of the waist over the model's own floor through `clip`: the game sets a floating body by it."""
    keys = clip['bones'][SEAT_BONE]['trans']
    heights = [char2glb.sample(keys, f)[1] for f in range(clip['frames'])]
    return round(sum(heights) / len(heights) * scale + (lift_m or 0.0), 3)


def waist_aside(clip, scale=0.01, least=0.15):
    """[x, z] (metres, z forward) the chair loop `clip` holds the waist off the model's own axis through it, where that is more than
    a small lean (`least`); else None. The game takes a sitter back by it, so his hips are over his seat (BUG-5e1a7c80)."""
    keys = clip['bones'][SEAT_BONE]['trans']
    at = [char2glb.sample(keys, f) for f in range(clip['frames'])]
    x, z = (sum(p[i] for p in at) / len(at) * scale for i in (0, 2))
    return [round(x, 3), round(z, 3)] if math.hypot(x, z) > least else None


def mark_rideable(manifest, player_key):
    """Sets `rideable` on every Pokemon entry of the manifest (a list of dicts): true when its made model carries RideIdle
    and RideWalk and the player's made model carries that kind's rider motions (Ride<dex>Idle and Ride<dex>Walk); and for a
    rideable kind `ride_medium`, 'water' when the player's entry lists it in `ride_sea` (the files' sea states), else 'land'.
    Called by both importers over the manifest they write, so the answer is right whichever of them ran last. Returns the
    number of rideable kinds."""
    player = next((e for e in manifest if e.get('key') == player_key), None)
    has = set(player.get('clips', [])) if player else set()
    sea = set(player.get('ride_sea', [])) if player else set()
    count = 0
    for e in manifest:
        if not e.get('dex'):
            continue
        clips = set(e.get('clips', []))
        ok = {'RideIdle', 'RideWalk'} <= clips and {'Ride%04dIdle' % e['dex'], 'Ride%04dWalk' % e['dex']} <= has
        e['rideable'] = ok
        e.pop('ride_medium', None)
        if ok:
            e['ride_medium'] = 'water' if e['dex'] in sea else 'land'
        count += ok
    return count
