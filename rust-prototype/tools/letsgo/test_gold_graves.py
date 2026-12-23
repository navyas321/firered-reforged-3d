"""rooms-causes row 19: FireRed draws the Pokemon Tower's graves gold or purple; the tile says which. The gold ones are their own kind, made gold on their cells."""
import json
import os
import struct

import import_letsgo_rooms as rooms

PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
GOLD = ('289', '2dc', '2dd')


def kinds_of(table):
    return {i: r['kind'] for r in table['rows'] if r['tileset'] == 'secondary/pokemon_tower' for i in r['ids']}


def test_firereds_gold_grave_tiles_are_the_gold_kind_and_the_purple_ones_are_not():
    with open(os.path.join(PROTO, 'room-kinds.json'), encoding='utf-8') as f:
        table = json.load(f)
    got = kinds_of(table)
    assert {got[i] for i in GOLD} == {'gold gravestone'}
    assert got['291'] == got['2d8'] == got['2a6'] == 'gravestone'
    assert table['kinds']['gold gravestone']['made'] == 'gold_grave'


def test_a_gold_grave_is_a_gold_stone_on_each_of_its_cells(tmp_path):
    path = str(tmp_path / 'g.glb')
    size, _ = rooms.MAKERS['gold_grave'](path, 3.0, 1.0)
    with open(path, 'rb') as f:
        data = f.read()
    j = json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])
    tone = {m['name']: m['pbrMetallicRoughness']['baseColorFactor'] for m in j['materials']}
    r, g, b, _ = tone['stone']
    assert r > g > b and r > 0.8 and b < 0.4, tone
    assert 2.3 < size[0] <= 3.0 and size[2] <= 1.0 and 0.8 < size[1] < 1.6, size
