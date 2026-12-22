"""back-doorway-not-drawn: FireRed's doorway in a back wall with no warp is drawn: the Day Care's and the Two Island Game Corner's were a bare wall."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as R  # noqa: E402

PROTO = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..')


def test_the_two_dead_doorways_are_a_kind_hung_on_the_wall():
    with open(os.path.join(PROTO, 'room-kinds.json'), encoding='utf-8') as f:
        table = json.load(f)
    assert table['kinds']['back doorway'] == {'class': 'wall', 'letsgo': [], 'made': 'doorway'}
    held = {(r['tileset'], i): r['kind'] for r in table['rows'] for i in r['ids']}
    for i in ('314', '315', '31c', '31d'):
        assert held[('secondary/fan_club_daycare', i)] == 'back doorway'
    for i in ('2ff', '308', '310'):
        assert held[('secondary/game_corner', i)] == 'back doorway'
    assert held[('secondary/game_corner', '307')] == 'doorway'


def test_the_doorway_is_made_as_wide_as_its_cells(tmp_path):
    assert R.MAKERS['doorway'] is R.doorway_piece
    path = str(tmp_path / 'd.glb')
    R.doorway_piece(path, 2.0, 2.0)
    with open(path, 'rb') as f:
        raw = f.read()
    j = json.loads(raw[20:20 + int.from_bytes(raw[12:16], 'little')])
    boxes = [j['accessors'][p['attributes']['POSITION']] for m in j['meshes'] for p in m['primitives']]
    assert 1.9 < max(b['max'][0] for b in boxes) - min(b['min'][0] for b in boxes) < 2.1
    assert 2.0 < max(b['max'][1] for b in boxes) < 2.2


def test_the_doorway_reads_as_an_opening_with_depth(tmp_path):
    """BUG-ea96b250: against a made-up back wall (z = 0, the room toward +z) the doorway was a flat pale panel: its inside is dark (the glb's colours are
    linear light: FireRed's (82, 81, 106) is under 0.15) and lies deep behind the face of its frame."""
    path = str(tmp_path / 'd.glb')
    R.doorway_piece(path, 2.0, 2.0)
    with open(path, 'rb') as f:
        raw = f.read()
    j = json.loads(raw[20:20 + int.from_bytes(raw[12:16], 'little')])
    part = {}
    for m in j['meshes']:
        for p in m['primitives']:
            mat = j['materials'][p['material']]
            part[mat['name']] = (mat['pbrMetallicRoughness']['baseColorFactor'][:3], j['accessors'][p['attributes']['POSITION']])
    (dark, inside), (_, frame) = part['dark'], part['frame']
    assert max(dark) < 0.15, dark
    assert frame['max'][2] - inside['max'][2] >= 0.15, 'the frame stands out well before the dark'
