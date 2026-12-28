"""Let's Go battle stages (bin/archive/background) -> assets/letsgo/battle/<stage>.glb

usage: python import_letsgo_battle.py <Let's Go RomFS root> <out assets dir> [stage ...]
Stages are centred on the battle origin at 0.01 scale; battle.json lists them with the
FireRed map ids that use each one. btl_N_* are the arenas, 20 m round the battle; btl_F_* are their far rings (17.5 to
106 m: firs, hills, forest), listed as `far` of the arena of the same ground and drawn where the sky is. That Let's Go draws the one
round the other is a reading.

Made: the arenas of STAGES, and every other arena Let's Go's ground names (arenas.py): a place of the made world is fought in its own.
One of those others that cannot be made is said and left out; the rest are made.
"""
import os, sys, json, hashlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import arenas, battle_cave_top, battle_floor, battle_layers, battle_shade, battle_waiting, gfbmdl, gfpak, bntx, gf2glb, stopped

STAGES = {
    'btl_N_grass': ['route1', 'route2', 'route22', 'viridian_forest'],
    'btl_N_road': ['pallet'],
    'btl_N_tokiwa': ['viridian'],
    'btl_N_nibi': ['pewter'],
    'btl_sky': [],
}

# The far ring that is not the one of the arena's own name: behind the grass arena Let's Go's picture of Route 22's battle has firs and rocky
# hills, which are the mountain ring's. (Which ring goes with which arena is in no table read so far.)
FAR = {'btl_N_grass': 'btl_F_mountain'}

def convert_stage(romfs, name, dst):
    src = os.path.join(romfs, 'bin', 'archive', 'background')
    work = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'work')
    files = gfpak.read(os.path.join(src, name + '.gfpak'))
    texdir = os.path.join(work, 'tex', name)
    if not os.path.isdir(texdir):
        for _, d in files:
            if d[:4] == b'BNTX':
                bntx.export(d, texdir)
    mdl = max((d for _, d in files if d[:4] == b'\x20\x00\x00\x00'), key=len)
    tmp = os.path.join(work, name + '.gfbmdl')
    open(tmp, 'wb').write(mdl)
    info = gf2glb.convert(tmp, texdir, dst, root=(0.0, 0.0, 0.01), sky=True, crowns=False)
    model = gfbmdl.load(mdl)
    battle_floor.apply(dst, texdir, {m['name']: {slot: gf2glb.tex_name(model, m, slot) for slot, _ in m['maps']}
                                     for m in model['materials'] if m['shader'] == battle_floor.SHADER})
    battle_floor.own_coordinates(dst)
    battle_layers.apply(dst, texdir, {m['name']: m for m in model['materials']}, lambda m, slot: gf2glb.tex_name(model, m, slot))
    battle_shade.apply(dst, texdir, {m['name']: m for m in model['materials']}, lambda m, slot: gf2glb.tex_name(model, m, slot))
    battle_cave_top.apply(dst, name)
    return info

# The files of this folder that shape an arena's file: a change of one makes every arena again. battle_cave_top shapes a cave's far ring alone.
CODE = ('import_letsgo_battle', 'gfpak', 'bntx', 'gfbmdl', 'gf2glb', 'mips', 'scenery_kinds', 'tree_crowns', 'step_clock', 'battle_floor',
        'battle_layers', 'battle_shade')
MADE = 'made.json'      # {arena: the key it was made from, its file's sha256, what convert_stage said}


def key_of(romfs, name):
    """What `name`'s file is made of: Let's Go's own pack and the code that reads it."""
    here = os.path.dirname(os.path.abspath(__file__))
    seen = hashlib.sha256()
    for path in [os.path.join(here, m + '.py') for m in CODE + (('battle_cave_top',) if name.startswith('btl_F_cave') else ())] + [
            os.path.join(romfs, 'bin', 'archive', 'background', name + '.gfpak')]:
        with open(path, 'rb') as f:
            seen.update(hashlib.sha256(f.read()).digest())
    return seen.hexdigest()


def sha_of(path):
    with open(path, 'rb') as f:
        return hashlib.sha256(f.read()).hexdigest()


def kept_or_made(romfs, name, dst, before, made):
    """convert_stage(), or what it said last time where `dst` stands as it was left and nothing it is made of changed."""
    try:
        key = key_of(romfs, name)
    except OSError:      # no pack to read: convert_stage says so
        key = None
    last = before.get(name)
    if key and last and last['key'] == key and os.path.isfile(dst) and sha_of(dst) == last['sha256']:
        made[name] = last
        return dict(last['info'])
    info = convert_stage(romfs, name, dst)
    if key and os.path.isfile(dst):
        made[name] = dict(key=key, sha256=sha_of(dst), info=info)
    return info


def main(romfs, out, only=()):
    dst_dir = os.path.join(out, 'battle')
    os.makedirs(dst_dir, exist_ok=True)
    if only:
        for name in only:
            print(name, convert_stage(romfs, name, os.path.join(dst_dir, name + '.glb')))
        return
    manifest, made = {}, {}
    try:
        with open(os.path.join(dst_dir, MADE), encoding='utf-8') as f:
            before = json.load(f)
    except (OSError, ValueError):
        before = {}
    named = sorted(set(arenas.read(romfs).values()) - set(STAGES))
    for name, maps in list(STAGES.items()) + [(name, []) for name in named]:
        dst = os.path.join(dst_dir, name + '.glb')
        try:
            info = kept_or_made(romfs, name, dst, before, made)
        except Exception as e:
            if name in STAGES or stopped.not_the_maps(e):
                raise
            print('battle: %s not made: %s: %s' % (name, type(e).__name__, e))
            continue
        manifest[name] = dict(path='letsgo/battle/%s.glb' % name, maps=maps,
                              sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info)
        there = lambda ring: ring != name and os.path.isfile(os.path.join(romfs, 'bin', 'archive', 'background', ring + '.gfpak'))
        ring = FAR.get(name, '')
        if not (ring and there(ring)):
            ring = name.replace('btl_N_', 'btl_F_')
        if there(ring):
            try:
                kept_or_made(romfs, ring, os.path.join(dst_dir, ring + '.glb'), before, made)
                manifest[name]['far'] = 'letsgo/battle/%s.glb' % ring
            except Exception as e:
                if stopped.not_the_maps(e):
                    raise
                print('battle: %s not made: %s: %s' % (ring, type(e).__name__, e))
        print(name, info)
    json.dump(manifest, open(os.path.join(dst_dir, 'battle.json'), 'w'), indent=1)
    with open(os.path.join(dst_dir, MADE), 'w', encoding='utf-8') as f:
        json.dump(made, f)
    battle_waiting.write(romfs, dst_dir)

if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2], sys.argv[3:])
