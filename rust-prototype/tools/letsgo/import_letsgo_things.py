"""Import the field objects Let's Go has for things FireRed places that are not people (0.10.5, BL-3184), and the Museum's two
fossil exhibits for the close look at them (exhibit.rs).

usage: python import_letsgo_things.py <Let's Go RomFS root>      (import_letsgo_trainers.py runs it after the balls)

Let's Go's field/buildmodel archive holds the fossil (obj_fossil01) and the amber (obj_amber01) it shows in its Pewter
Museum. Each becomes assets/models/thing_<name>/thing_<name>.glb, centred on its cell with its base on y=0 at the
Let's Go scenery's 0.01 scale (import_letsgo_kit.whole_model, the way the kit's cut tree and boulder are made), and an entry of
assets/models/slice-models.json with moves "static". Which FireRed picture is drawn by which is the people table's
(people-models.json: a row {"object": "fossil"}; src/people_models.rs makes the key thing_fossil, the same rule as model_key
below). Let's Go's files are read in place; only the models made here are written.
"""
import hashlib
import json
import math
import os
import shutil
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bike_rule, bntx, gf2glb, gfbmdl, gfpak, import_letsgo_kit, model_records
from gf2glb import decode_vertices

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

# The things made: (the table's name for it, the first bone's name of its model in field/buildmodel).
THINGS = [
    ('fossil', 'obj_fossil01'),
    ('amber', 'obj_amber01'),
]
TABLE = os.path.join(ROOT, 'people-models.json')

# Let's Go's one ship, the hull of the S.S. ANNE's leaving (a demo's model, bow at -x), made twice: (name, length in cells, turn in
# radians, height of its water line under the piece's ground). The liner is the two screens' (the crossing, the ANNE's leaving: bow west).
# The ferry is the SEAGALLOP's object, which turns as it walks, so its bow is at the front of a model (+z).
SHIP = ('demo', 'res', 'ev0440_ship', 'bg', 'model')
SHIP_MODEL = 'ev0440_bg02_ship.gfbmdl'
SHIPS = [('ferry', 4.0, math.pi / 2, -0.12), ('liner', 8.0, 0.0, 0.0)]


def ship_model(path, texdir, out, length, turn, sink):
    """The ship as a piece: `length` cells on its long side, its middle on the piece's cell, turned by `turn`, its water line `sink`
    under the ground."""
    with open(path, 'rb') as f:
        m = gfbmdl.load(f.read())
    points = [p for mesh in m['meshes'] for p in decode_vertices(mesh)[1][0]]
    low, high = [min(p[i] for p in points) for i in range(3)], [max(p[i] for p in points) for i in range(3)]
    scale = length / (high[0] - low[0])
    cx, cz = (low[0] + high[0]) / 2, (low[2] + high[2]) / 2
    # the whole model is turned about its origin, then moved: its middle goes back onto the piece's cell
    place = ((-(cx * math.cos(turn) + cz * math.sin(turn)), sink / scale, -(-cx * math.sin(turn) + cz * math.cos(turn))), turn)
    gf2glb.convert(path, texdir, out, root=(0.0, 0.0, scale), place=place, shade=True)
    return dict(size=[round((high[i] - low[i]) * scale, 2) for i in range(3)])


def exhibits():
    """The exhibits a close look shows (exhibit.rs), from the people table's `exhibits` rows and nowhere else: [(name, room, part)], each
    a part of a Let's Go room model (bin/field/model/<room>.gfbmdl, textures in bin/archive/field/<folder>.gfpak) cut by its material."""
    rows = json.load(open(TABLE, encoding='utf8')).get('exhibits', {})
    return sorted({(r['name'], r['room'], r['part']) for r in rows.values()})


def model_key(name):
    """The catalog key of a thing: the rule of src/people_models.rs (parse)."""
    return 'thing_' + name


BICYCLE_KEY = 'thing_bicycle'


def bicycle(romfs, models, entries, failed):
    """Let's Go's bicycle (RD-7, bike_rule.py) as the model RED rides when he has no Pokemon to ride: its own parts (frame, wheels, crank,
    pedals) with the clips Idle, RideIdle and RideWalk. Made only where the people importer baked RED's motions on it (his entry's
    `bicycle`): a bicycle without its rider is not a bicycle the game may offer. Returns the number of models made (0 or 1)."""
    red = entries.get('red', {})
    facts = red.get('bicycle')
    entry = entries.get(BICYCLE_KEY)
    if not facts or not {'Ride0000Idle', 'Ride0000Walk'} <= set(red.get('clips', [])):
        if entry:
            for k in ('rideable', 'bicycle'):
                entry.pop(k, None)
        print("things: no bicycle look (RED's motions on it were not made): the BICYCLE keeps FireRed's refusal line")
        return 0
    try:
        parts, mesh, room = bike_rule.read_bicycle(romfs, ROOT)
        folder = room.split('/')[0]
        pack = os.path.join(romfs, 'bin', 'archive', 'field', folder + '.gfpak')
        tex = tempfile.mkdtemp(prefix='bike_')
        try:
            for _, d in gfpak.read(pack):
                if d[:4] == b'BNTX':
                    bntx.export(d, tex)
            dst = os.path.join(models, BICYCLE_KEY, BICYCLE_KEY + '.glb')
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            info = model_records.alone(BICYCLE_KEY, bike_rule.write_glb, parts, mesh, tex, dst + '.new')
        finally:
            shutil.rmtree(tex, ignore_errors=True)
        os.replace(dst + '.new', dst)
    except MemoryError:
        raise
    except Exception as e:
        failed.append((BICYCLE_KEY, e))
        if entry:
            for k in ('rideable', 'bicycle'):
                entry.pop(k, None)
        return 0
    entry = entries.get(BICYCLE_KEY) or {'key': BICYCLE_KEY, 'file': 'models/%s/%s.glb' % (BICYCLE_KEY, BICYCLE_KEY)}
    seconds = info['loop'] / float(bike_rule.FPS)
    entry.update(letsgo_pack='bin/field/model/%s.gfbmdl' % room, clip_speed=[0, 0, 0], moves='static', bicycle=True, rideable=True,
                 ride_scale=1.0, ride_speed=round(info['speed'], 3), ride_top_m=round(info['top'], 3), lift_m=0.0,
                 ride_s={'RideIdle': 1.0, 'RideWalk': round(seconds, 4)}, clips=['Idle', 'RideIdle', 'RideWalk'],
                 sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), extent=max(info['size']), size_m=info['size'])
    entry.pop('height', None)
    entry.pop('scale', None)
    entries[BICYCLE_KEY] = entry
    print(BICYCLE_KEY, 'size', info['size'], 'speed %.2f m/s, one crank turn %.3f s' % (info['speed'], seconds))
    return 1


def main(romfs):
    models = os.path.join(ROOT, 'assets', 'models')
    manifest_path = os.path.join(models, 'slice-models.json')
    manifest = json.load(open(manifest_path, encoding='utf8')) if os.path.exists(manifest_path) else []
    entries = {e['key']: e for e in manifest}
    source = os.path.join(romfs, 'bin', 'archive', 'field', 'buildmodel.gfpak')
    if not os.path.exists(source):
        print('things: no field/buildmodel in this RomFS; the fossil and the amber stay drawn as small posts')
        return 0
    files = gfpak.read(source)
    texdir = tempfile.mkdtemp(prefix='things_')
    made, failed = [], []
    try:
        for _, d in files:
            if d[:4] == b'BNTX':
                bntx.export(d, texdir)
        by_bone = {}
        for _, d in files:
            if d[:4] != b'\x20\x00\x00\x00':
                continue
            m = gfbmdl.load(d)
            if m['bones']:
                by_bone[m['bones'][0]['name']] = d
        def make(name, source, piece, before, after=()):
            key = model_key(name)
            held = model_records.kept(models, 'lg-' + key)
            if held:
                entries[key] = held
                made.append(key)
                print(key)
                return
            entry = entries.get(key) or {'key': key, 'file': 'models/%s/%s.glb' % (key, key)}
            dst = os.path.join(models, entry['file'].split('/', 1)[1])
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            tmp = dst + '.new'
            try:
                info = model_records.alone(key, piece, *before, tmp, *after)
            except MemoryError:
                raise
            except Exception as e:
                failed.append((key, e))
                if os.path.exists(tmp):
                    os.remove(tmp)
                return
            os.replace(tmp, dst)
            entry.update(letsgo_pack=source, clip_speed=[0, 0, 0], moves='static',
                         sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), extent=max(info['size']), size_m=info['size'])
            entry.pop('height', None)
            entry.pop('scale', None)
            entries[key] = entry
            model_records.keep(models, 'lg-' + key, entry, [os.path.relpath(dst, models)])
            made.append(key)
            print(key, 'size', info['size'])
        for name, bone in THINGS:
            if bone not in by_bone:
                failed.append((model_key(name), 'no model %s in field/buildmodel' % bone))
                continue
            make(name, 'bin/archive/field/buildmodel.gfpak', import_letsgo_kit.whole_model, (by_bone[bone], texdir))
        for room_name in sorted({r for _, r, _ in exhibits()}):
            folder = room_name.split('/')[0]
            room = os.path.join(romfs, 'bin', 'field', 'model', *room_name.split('/')) + '.gfbmdl'
            room_pack = os.path.join(romfs, 'bin', 'archive', 'field', folder + '.gfpak')
            mine = [(n, p) for n, r, p in exhibits() if r == room_name]
            if not (os.path.exists(room) and os.path.exists(room_pack)):
                failed.extend((model_key(n), 'no room %s in this RomFS' % room_name) for n, _ in mine)
                continue
            room_tex = tempfile.mkdtemp(prefix='room_')
            try:
                for _, d in gfpak.read(room_pack):
                    if d[:4] == b'BNTX':
                        bntx.export(d, room_tex)
                room_model = open(room, 'rb').read()
                for name, material in mine:
                    make(name, 'bin/field/model/%s.gfbmdl' % room_name, import_letsgo_kit.cut_material, (room_model, room_tex), (material,))
            finally:
                shutil.rmtree(room_tex, ignore_errors=True)
        demo = os.path.join(romfs, 'bin', *SHIP)
        if os.path.exists(os.path.join(demo, SHIP_MODEL)):
            ship_tex = tempfile.mkdtemp(prefix='ship_')
            try:
                for name in sorted(os.listdir(demo)):
                    if name.endswith('.bntx'):
                        with open(os.path.join(demo, name), 'rb') as f:
                            bntx.export(f.read(), ship_tex)
                for name, length, turn, sink in SHIPS:
                    make(name, 'bin/%s/%s' % ('/'.join(SHIP), SHIP_MODEL), ship_model, (os.path.join(demo, SHIP_MODEL), ship_tex), (length, turn, sink))
            finally:
                shutil.rmtree(ship_tex, ignore_errors=True)
        else:
            failed.extend((model_key(n), 'no ship model in this RomFS') for n, _, _, _ in SHIPS)
    finally:
        shutil.rmtree(texdir, ignore_errors=True)
    bikes = bicycle(romfs, models, entries, failed)
    keys = [e['key'] for e in manifest] + [k for k in entries if k not in {e['key'] for e in manifest}]
    with open(manifest_path + '.tmp', 'w', encoding='utf8') as f:
        json.dump([entries[k] for k in keys], f, indent=2)
    os.replace(manifest_path + '.tmp', manifest_path)
    for key, why in failed:
        print(key, 'not imported (drawn as a small post):', why)
    print('things: %d of %d models made%s' % (len(made), len(THINGS) + len(exhibits()), ' and the bicycle' if bikes else ''))
    return len(made) + bikes


if __name__ == '__main__':
    main(sys.argv[1])
