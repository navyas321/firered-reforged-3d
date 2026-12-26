"""A trainer is turned to floor by what every pass of the maker has shut: road 17's and the Hideout's faced a wall a later pass laid."""
import json

import close


def test_the_written_layers_are_turned_once_more_at_the_end(tmp_path):
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'zones').mkdir()
    maps = {'p': {'npcs': [{'local_id': 1, 'at': [2, 2], 'movement': 'MOVEMENT_TYPE_FACE_LEFT', 'trainer_sight': '3'}], 'tiles': ['.....'] * 5}}
    zone = {'cells': ['.....'] * 5}
    layer = {'zone': 'z', 'firered': 'p', 'cells': {'npc:1': [2, 2]}, 'faces': {'npc:1': 'north'}, 'blocked': [{'cell': [2, 1]}]}
    (tmp_path / 'zones' / 'z.json').write_text(json.dumps(zone), encoding='utf-8')
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(layer), encoding='utf-8')
    assert close.turned_world(str(tmp_path), maps)
    assert json.loads((tmp_path / 'layers' / 'z.json').read_text(encoding='utf-8'))['faces'] == {'npc:1': 'west'}
