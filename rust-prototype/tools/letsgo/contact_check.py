"""Where a rider's hands and feet are against the mount in Let's Go's ride poses: the hero as authored, and the player's own model
after ride_rule.retarget (the proof behind "RED's hands touch SNORLAX as the hero's do": no contact rule is needed).

usage: python contact_check.py <Let's Go RomFS root> [dex,dex,...]      (default 143,78,59: SNORLAX, RAPIDASH, ARCANINE)
For each kind's ride-wait and ride-walk clip at two moments it prints, in centimetres at Let's Go's own size, the distance from
each hand and foot joint to the nearest vertex of the mount, for the hero and for the player's model. Run it with your own files;
the pull request quotes its output. Needs numpy and lz4 (the importers' own).
"""
import os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gfpak, gfbanm, gfbmdl, anim_names, char2glb, ride_rule
from gf2glb import quat_xyz, decode_vertices

JOINTS = ('LHand', 'RHand', 'LFoot', 'RFoot')


def load(path):
    files = gfpak.read(path)
    named = anim_names.resolve(files, gfpak.name_hashes(path))
    model = ride_rule.player_model(path)[1] if 'chara' in path.replace('\\', '/') else min(
        [gfbmdl.load(d) for _, d in files if d[:4] == b'\x20\x00\x00\x00'], key=lambda m: (sum('_rare' in n for n in m['textures']), -len(m['meshes'])))
    bones = model['bones']
    bind = [(tuple(b['trans']), tuple(quat_xyz(*b['rot'])), tuple(b['scale'])) for b in bones]
    ibm = [np.linalg.inv(x) for x in char2glb.world_matrices(bones, bind)]
    skin = [i for i, b in enumerate(bones) if not b['rigid']]
    groups = []
    for grp in model['groups']:
        mesh = model['meshes'][grp['mesh']]
        shaders = [(model['materials'][q['material']]['shader'] or '') for q in mesh['polys']]
        if any(s.startswith(('PokeFire', 'PokeSmoke')) for s in shaders):
            continue
        _, cols = decode_vertices(mesh)
        groups.append((np.array([v[:3] for v in cols[0]], dtype=float), cols, bones[grp['bone']]['name']))
    return dict(named=named, model=model, bones=bones, bind=bind, ibm=ibm, skin=skin, groups=groups)


def posed(L, anim, frame):
    """(vertices, {joint name: world position}) of the model posed at `frame` of `anim`."""
    locs = char2glb.pose_locals(L['bones'], L['bind'], anim, frame)
    world = char2glb.world_matrices(L['bones'], locs)
    index = {b['name']: i for i, b in enumerate(L['bones'])}
    out = []
    for pos, cols, bone in L['groups']:
        if 11 in cols and 12 in cols:
            out.append(char2glb.posed(pos, cols, L['bones'], L['bind'], L['ibm'], L['skin'], anim, frame))
        else:
            out.append((np.hstack([pos, np.ones((len(pos), 1))]) @ world[index[bone]].T)[:, :3])
    return np.vstack(out), {n: world[index[n]][:3, 3] for n in JOINTS if n in index}


def main(romfs, kinds):
    arc = os.path.join(romfs, 'bin', 'archive')
    tr = os.path.join(arc, 'chara', 'data', 'tr')
    hero = load(os.path.join(tr, 'tr0001_00_hero.gfpak'))
    red = load(os.path.join(tr, 'tr0022_00_red.gfpak'))
    lift = ride_rule.seat_depth(red['model']) - ride_rule.seat_depth(hero['model'])
    for dex in kinds:
        mount = load(os.path.join(arc, 'pokemon', 'pm%04d_00.gfpak' % dex))
        for kind in ('wait', 'walk'):
            name = 'ri%04d_%s01_loop' % (dex, kind)
            clip = hero['named'][name]
            retargeted = ride_rule.retarget(clip, hero['bones'], red['bones'], lift)
            for frame in (0, clip['frames'] // 3):
                mv, _ = posed(mount, mount['named'][name], frame)
                _, hj = posed(hero, clip, frame)
                _, rj = posed(red, retargeted, frame)
                row = ' | '.join('%s hero %.1f RED %.1f' % (j, np.min(np.linalg.norm(mv - hj[j], axis=1)), np.min(np.linalg.norm(mv - rj[j], axis=1))) for j in JOINTS)
                print('%d %s frame %d: %s' % (dex, name, frame, row))


if __name__ == '__main__':
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    main(sys.argv[1], [int(k) for k in sys.argv[2].split(',')] if len(sys.argv) > 2 else [143, 78, 59])
