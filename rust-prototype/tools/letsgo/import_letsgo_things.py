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
import os
import shutil
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bntx, gfbmdl, gfpak, import_letsgo_kit

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

# The things made: (the table's name for it, the first bone's name of its model in field/buildmodel).
THINGS = [
    ('fossil', 'obj_fossil01'),
    ('amber', 'obj_amber01'),
]
# The Pewter Museum's exhibits, parts of its room model (field/model/t003r01/t003r0101_00.gfbmdl, textures in
# archive/field/t003r01.gfpak), cut by their material: (the table's name, the material). The people table's `exhibits` names them
# by the species FireRed's script shows (AERODACTYL, KABUTOPS).
EXHIBITS = [
    ('museum_aerodactyl', 'objpm01_t003r01'),
    ('museum_kabutops', 'objpm02_t003r01'),
]


def model_key(name):
    """The catalog key of a thing: the rule of src/people_models.rs (parse)."""
    return 'thing_' + name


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
        def make(name, source, make_piece):
            key = model_key(name)
            entry = entries.get(key) or {'key': key, 'file': 'models/%s/%s.glb' % (key, key)}
            dst = os.path.join(models, entry['file'].split('/', 1)[1])
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            tmp = dst + '.new'
            try:
                info = make_piece(tmp)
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
            made.append(key)
            print(key, 'size', info['size'])
        for name, bone in THINGS:
            if bone not in by_bone:
                failed.append((model_key(name), 'no model %s in field/buildmodel' % bone))
                continue
            make(name, 'bin/archive/field/buildmodel.gfpak', lambda tmp, bone=bone: import_letsgo_kit.whole_model(by_bone[bone], texdir, tmp))
        room = os.path.join(romfs, 'bin', 'field', 'model', 't003r01', 't003r0101_00.gfbmdl')
        room_pack = os.path.join(romfs, 'bin', 'archive', 'field', 't003r01.gfpak')
        if os.path.exists(room) and os.path.exists(room_pack):
            room_tex = tempfile.mkdtemp(prefix='museum_')
            try:
                for _, d in gfpak.read(room_pack):
                    if d[:4] == b'BNTX':
                        bntx.export(d, room_tex)
                room_model = open(room, 'rb').read()
                for name, material in EXHIBITS:
                    make(name, 'bin/field/model/t003r01/t003r0101_00.gfbmdl', lambda tmp, material=material: import_letsgo_kit.cut_material(room_model, room_tex, tmp, material))
            finally:
                shutil.rmtree(room_tex, ignore_errors=True)
        else:
            failed.extend((model_key(n), 'no Pewter Museum room in this RomFS') for n, _ in EXHIBITS)
    finally:
        shutil.rmtree(texdir, ignore_errors=True)
    keys = [e['key'] for e in manifest] + [k for k in entries if k not in {e['key'] for e in manifest}]
    json.dump([entries[k] for k in keys], open(manifest_path, 'w', encoding='utf8'), indent=2)
    for key, why in failed:
        print(key, 'not imported (drawn as a small post):', why)
    print('things: %d of %d models made' % (len(made), len(THINGS) + len(EXHIBITS)))
    return len(made)


if __name__ == '__main__':
    main(sys.argv[1])
