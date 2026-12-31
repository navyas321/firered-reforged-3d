"""Who FireRed seats keeps FireRed's side, and the chair turns to him (BUG-5e1a7c3d): the scientist of the ROCKET WAREHOUSE faces west, to his desk."""
import json
import struct

import make_zone

WAYS = make_zone.FACING


def _glb(backed=True):
    """A chair of one cell: a seat at 0.4, and (`backed`) a back on its south side up to 1.0."""
    tris = [((-0.3, 0.4, -0.3), (0.3, 0.4, -0.3), (0.3, 0.4, 0.3)), ((-0.3, 0.4, -0.3), (0.3, 0.4, 0.3), (-0.3, 0.4, 0.3))]
    if backed:
        tris += [((-0.3, 0.7, 0.3), (0.3, 1.0, 0.3), (0.3, 0.7, 0.3)), ((-0.3, 0.7, 0.3), (-0.3, 1.0, 0.3), (0.3, 1.0, 0.3))]
    points = [p for t in tris for p in t]
    data = b''.join(struct.pack('<3f', *p) for p in points)
    j = json.dumps({'nodes': [{'mesh': 0}], 'meshes': [{'primitives': [{'attributes': {'POSITION': 0}}]}],
                    'accessors': [{'bufferView': 0, 'componentType': 5126, 'type': 'VEC3', 'count': len(points)}],
                    'bufferViews': [{'byteOffset': 0, 'byteLength': len(data)}]}).encode()
    j += b' ' * (-len(j) % 4)
    body = struct.pack('<II', len(j), 0x4E4F534A) + j + struct.pack('<II', len(data), 0x004E4942) + data
    return struct.pack('<III', 0x46546C67, 2, 12 + len(body)) + body


class _Pieces:
    def __init__(self, world, backed=True):
        self.world, self.low, self.size = str(world), {}, {'chair.glb': (0.6, 0.6)}
        (world / 'chair.glb').write_bytes(_glb(backed))

    def part(self, zone, word):
        return 'chair.glb', set(), 0.6, False


def _room(monkeypatch, tmp_path, facing, backed=True, sits=True):
    monkeypatch.setattr(make_zone, 'furniture_rows', lambda zone: [{'cells': [1, 1, 1, 1], 'from': 'r', 'part': 'chair08_1'}])
    (tmp_path / 'layers').mkdir(exist_ok=True)
    (tmp_path / 'layers' / 'a.json').write_text(json.dumps({'sits': ['npc:6'] if sits else []}))
    zone = {'zone': 'a', 'cells': ['...', '...', '...'], 'spots': [{'event': 'npc:6', 'cell': [1, 1], 'facing': facing}]}
    out, _, _ = make_zone.furnished(zone, _Pieces(tmp_path, backed), print, sitting=make_zone.sitting_ways(zone, str(tmp_path), 'a'))
    return out[0]


def test_the_chair_s_back_is_behind_whoever_sits_on_it(monkeypatch, tmp_path):
    for facing, way in WAYS.items():
        row = _room(monkeypatch, tmp_path, facing)
        assert make_zone.chair_front(_glb(), row['turn']) == way, facing


def test_a_stool_and_an_empty_chair_keep_their_row_s_turn(monkeypatch, tmp_path):
    assert _room(monkeypatch, tmp_path, 'west', backed=False)['turn'] == 0
    assert _room(monkeypatch, tmp_path, 'west', sits=False)['turn'] == 0
