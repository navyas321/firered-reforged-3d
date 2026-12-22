"""top-strip: a mountain whose Let's Go cliff-top picture is a strip (route7, Road007's cliff top is 512 by 128) stopped the import: rule P refuses a strip on a face
that looks up, and nothing chose another picture."""
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import cliff_mesh                        # noqa: E402
import glb_merge                         # noqa: E402
import import_letsgo_field as field      # noqa: E402
import stand_in                          # noqa: E402
from test_area_rules import made_map     # noqa: E402

UV = ((0.0, 0.0),) * 3
WALL = [((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (1.0, 2.0, 0.0)), ((0.0, 0.0, 0.0), (1.0, 2.0, 0.0), (0.0, 2.0, 0.0))]
TOP = ((0.0, 2.0, 0.0), (0.0, 2.0, 1.0), (1.0, 2.0, 0.0))
GROUND = ((0.0, 0.0, 0.0), (0.0, 0.0, 3.0), (3.0, 0.0, 0.0))


def mountain(tmp_path, monkeypatch, sizes):
    """mountain_step over a made-up mountain to its end, its model's materials in pictures of `sizes`; the made file's picture sizes by mesh."""
    from PIL import Image
    faces = [('ground01', GROUND, UV), ('cliff02_top', TOP, UV)] + [('cliff01_com', t, UV) for t in WALL]

    def picture(glb, material, dest):
        Image.new('RGBA', sizes[material], (90, 70, 50, 255)).save(dest, 'PNG')
        return dest
    monkeypatch.setattr(field.gf2glb, 'convert', lambda tmp, texdir, dst, **kw: open(dst, 'wb').write(b'model'))
    monkeypatch.setattr(stand_in, 'glb_faces', lambda path, detail=False: faces)
    monkeypatch.setattr(stand_in, 'material_picture', picture)
    monkeypatch.setattr(stand_in, 'picture_rate', lambda f, mat: 1.0)
    monkeypatch.setattr(cliff_mesh, 'band_templates', lambda f: {})
    fm = made_map(['......', '.XXXX.', '.XXXX.', '.XXXX.', '......'])
    fm['tilesets'] = ['primary/general', 'secondary/x']
    fm['cells'] = [113 if ch == 'X' else 1 for row in fm['tiles'] for ch in row]
    heights = dict(fill=[], cover=[[0.0] * 6 for _ in range(5)])
    md = dict(area='area01', row=dict(model='road'), rec=dict(tmp='t', texdir='x'))
    got = field.mountain_step(str(tmp_path), 'made', fm, heights, lambda x, z: 0.0, [], [md], str(tmp_path), None, lambda *a: None)
    assert got['path'] == 'letsgo/made_cliffs.glb'
    j, binary = glb_merge.read(str(tmp_path / 'made_cliffs.glb'))
    import io
    out = {}
    for mesh in j['meshes']:
        material = j['materials'][mesh['primitives'][0]['material']]
        view = j['bufferViews'][j['images'][j['textures'][material['pbrMetallicRoughness']['baseColorTexture']['index']]['source']]['bufferView']]
        data = binary[view.get('byteOffset', 0):view.get('byteOffset', 0) + view['byteLength']]
        probe = tmp_path / ('probe_' + mesh['name'])
        probe.write_bytes(data)
        out[mesh['name']] = stand_in.picture_size(str(probe))
    return out


def looks_up(sizes):
    return {k: v for k, v in sizes.items() if k in ('top', 'ledge')}


def test_a_mountain_whose_cliff_top_is_a_strip_is_made_with_a_whole_picture(tmp_path, monkeypatch):
    got = mountain(tmp_path, monkeypatch, dict(ground01=(128, 128), cliff02_top=(512, 128), cliff01_com=(256, 256)))
    assert 'top' in got and all(w < 3 * h for w, h in looks_up(got).values()), got


def test_where_every_picture_is_a_strip_the_top_takes_a_square_of_its_own(tmp_path, monkeypatch):
    got = mountain(tmp_path, monkeypatch, dict(ground01=(512, 128), cliff02_top=(512, 128), cliff01_com=(512, 128)))
    assert got['top'] == (128, 128) and all(w < 3 * h for w, h in looks_up(got).values()), got


def test_no_kanto_mountain_s_top_is_a_strip(tmp_path):
    """Over the owner's files: every model a Kanto map with a mountain takes its cliffs from."""
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs or not os.path.isdir(romfs):
        pytest.skip("needs Let's Go's files (FIRERED_LETSGO_ROMFS)")
    import json

    import game_data
    with open(game_data.data_file('world.json', field.PROTO), encoding='utf-8') as f:
        maps = {m['id']: m for m in json.load(f)['maps']}
    import area_rules
    models = field.Models(romfs, str(tmp_path / 'work'))
    os.makedirs(models.work, exist_ok=True)
    seen = set()
    for mid, rows in sorted(field.plan().items()):
        if mid not in maps or not area_rules.mountain_cells(maps[mid]) or (rows[0]['area'], rows[0]['model']) in seen:
            continue
        area, name = rows[0]['area'], rows[0]['model']
        seen.add((area, name))
        rec = models.get(area, name, (0.0, 0.0, field.SCALE))
        own = str(tmp_path / ('%s_%s.glb' % (area, name)))
        field.gf2glb.convert(rec['tmp'], rec['texdir'], own, root=(0.0, 0.0, field.SCALE))
        faces = stand_in.glb_faces(own)
        try:
            looks = stand_in.donor_looks([(m, t) for m, t, _ in faces], cliffs=True)
        except stand_in.SeviiError:
            continue      # the mountain keeps its stones
        looks.update(stand_in.terrace_looks([(m, t) for m, t, _ in faces], looks))
        for kind in ('top', 'ledge'):
            if kind in looks:
                path, _ = stand_in.up_picture(own, faces, looks, kind, str(tmp_path / ('%s_%s.png' % (name, kind))))
                assert not stand_in.is_strip(path), (mid, name, kind)
    assert seen
