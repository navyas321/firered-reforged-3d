import json

import bed_row


def test_the_made_bedroom_s_layer_names_its_bed_s_cells(tmp_path):
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps({'zone': 'z', 'firered': 'bedroom'}), encoding='utf-8')
    (tmp_path / 'layers' / 'y.json').write_text(json.dumps({'zone': 'z', 'firered': 'some_house'}), encoding='utf-8')
    (tmp_path / 'zones' / 'z.json').write_text(json.dumps({'furniture': [
        {'name': 'z_obj/bm_bed01/bed01_mesh_01', 'cells': [[3, 6], [2, 5]]}, {'name': 'z_obj/bm_desk01', 'cells': [[9, 9]]}]}), encoding='utf-8')
    assert bed_row.lay(str(tmp_path)) == ['z: the bed on 2 cells']
    assert json.loads((tmp_path / 'layers' / 'z.json').read_text(encoding='utf-8'))['bed'] == [[2, 5], [3, 6]]
    assert 'bed' not in json.loads((tmp_path / 'layers' / 'y.json').read_text(encoding='utf-8'))
