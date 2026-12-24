"""The kit's models wear area02's pictures whether or not the field stage ran before it (a made world runs no field stage)."""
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
