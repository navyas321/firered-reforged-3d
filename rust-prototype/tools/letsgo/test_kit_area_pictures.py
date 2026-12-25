"""The kit's models wear area02's pictures whether or not the field stage ran before it (a made world runs no field stage)."""
import json
import os

import import_letsgo_kit as kit


def test_the_kit_exports_area02_s_pictures_itself(tmp_path, monkeypatch):
    monkeypatch.setattr(kit.gfpak, 'read', lambda path: [('a', b'BNTX-made-up')])

    def export(data, folder):
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, 'grass.png'), 'wb') as f:
            f.write(data)

    monkeypatch.setattr(kit.bntx, 'export', export)
    work, texdir = str(tmp_path / 'work'), str(tmp_path / 'work' / 'tex' / 'buildmodel')
    os.makedirs(texdir)
    kit.area_pictures_beside('field', work, texdir)
    assert os.path.isfile(os.path.join(texdir, 'grass.png'))


def made_up_model(materials, long=()):
    """A model of the one bone and one three-corner mesh a material; a mesh of `long` runs far enough along x to be a fence section."""
    cols = lambda far: {0: [(0.0, 0.0, 0.0), (far, 0.0, 0.0), (0.0, 40.0, 10.0)], 3: [(0.25, 0.1), (0.75, 0.1), (0.25, 0.6)]}
    return dict(textures=['rock'], bones=[dict(name=materials[0])], groups=[dict(mesh=i) for i in range(len(materials))],
                meshes=[dict(cols=cols(400.0 if n in long else 60.0), polys=[dict(material=i, faces=[0, 1, 2])])
                        for i, n in enumerate(materials)],
                materials=[dict(name=n, shader='FieldObjectShader', maps=[('Texture01', 0)], values={}, colors={}, switches={})
                           for n in materials])


def test_the_kit_is_made_from_the_start_to_its_end(tmp_path, monkeypatch):
    # main() itself: it read the area's picture folder at seven places and nothing set it, so every Setup that made the kit stopped
    from PIL import Image
    pieces = ['enc_grass01', 'flower01', 'flowers03', 'iaigiri_tree01', 'kairiki_rock']
    models = {name: made_up_model([name]) for name in pieces}
    models['town001_00'] = made_up_model(['tree001_newsha1', 'area02_tree2_tree_miki', 'tree002_newsha', 'tree006_sha', 'fence01_01_area02'],
                                         long=['fence01_01_area02'])
    models['road001_00'] = made_up_model(['bm_signboard01_01'])
    models['r011d0102_00'] = made_up_model(['ladder001_r023d01'])
    models['road002_2_00'] = made_up_model(['cavegate01_01_com', 'cavegate01_02_com'])
    data = lambda name: b'\x20\x00\x00\x00' + name.encode()
    packs = {'buildmodel': [('p', b'BNTX-buildmodel')] + [(n, data(n)) for n in pieces], 'area02': [('p', b'BNTX-area02')],
             'r011d01': [('p', b'BNTX-r011d01')], 'area03': [('p', b'BNTX-area03')]}
    packs.update({n: [(n, data(n))] for n in models if n not in pieces})
    pictures = {b'BNTX-buildmodel': ['flower01_com'], b'BNTX-area02': ['grass01_com', 'soil01_com', 'cliff01_com', 'rock01_com', 'sea01_com_n']}

    def export(blob, folder):
        os.makedirs(folder, exist_ok=True)
        for name in pictures.get(blob, []):
            Image.new('RGBA', (2, 2), (200, 40, 40, 255)).save(os.path.join(folder, name + '.png'))

    monkeypatch.setattr(kit.gfpak, 'read', lambda path: packs[os.path.basename(path).split('.')[0]])
    monkeypatch.setattr(kit.bntx, 'export', export)
    monkeypatch.setattr(kit.gfbmdl, 'load', lambda d: models[d[4:].decode()])
    monkeypatch.setattr(kit, 'decode_vertices', lambda mesh: (3, mesh['cols']))
    monkeypatch.setattr(kit, '__file__', str(tmp_path / 'tools' / 'import_letsgo_kit.py'))   # its work folder
    out = str(tmp_path / 'out')
    kit.main('romfs', out)
    with open(os.path.join(out, 'kit', 'kit.json'), encoding='utf-8') as f:
        manifest = json.load(f)
    names = {'grass', 'flower', 'flowers', 'cut_tree', 'boulder', 'tree', 'tree2', 'tree3', 'signpost', 'fence', 'ladder', 'cave_mouth',
             'grass01_com', 'soil01_com', 'cliff01_com', 'rock01_com', 'sea01_com_n'}
    assert set(manifest) == names
    assert all(os.path.isfile(os.path.join(out, os.path.relpath(m['path'], 'letsgo'))) for m in manifest.values())
