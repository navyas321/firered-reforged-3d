"""An added cave is fought in the cave's hall, whatever its name says it is (BUG-5e1a7bb0: the Tanoby chambers fought in a house)."""
import json

import arenas

TABLE = {'cave': 'btl_N_cave', 'ruins': 'btl_N_house', 'grass': 'btl_N_grass', 'pool': 'btl_N_pond', 'sea': 'btl_N_sea'}
CHAMBERS = ['tanoby_ruins_%s_chamber' % n for n in ('dilford', 'liptoo', 'monean', 'rixy', 'scufib', 'viapois', 'weepth')]


def test_every_tanoby_chamber_and_the_key_s_cave_are_fought_in_the_cave_s_hall(tmp_path):
    (tmp_path / 'zones').mkdir()
    for name in CHAMBERS + ['tanoby_key']:
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(kind='cave', floor_kinds={'c': 'cave'})), encoding='utf-8')
    (tmp_path / 'zones' / 'tanoby_ruins.json').write_text(json.dumps(dict(kind='route', floor_kinds={'g': 'grass'})), encoding='utf-8')
    arenas.name_zones(str(tmp_path), TABLE)
    said = {p.stem: json.loads(p.read_text(encoding='utf-8')) for p in (tmp_path / 'zones').iterdir()}
    for name in CHAMBERS + ['tanoby_key']:
        assert (said[name]['arena'], said[name]['arenas']['cave']) == ('btl_N_cave', 'btl_N_cave'), name
    assert said['tanoby_ruins']['arena'] == 'btl_N_house'
