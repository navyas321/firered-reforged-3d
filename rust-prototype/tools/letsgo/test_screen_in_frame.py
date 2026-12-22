"""nurse-dark-frame (BUG-a6e672b4): the Center's monitor comes from Let's Go as its frame alone (its screen is another part), so behind the nurse stood an
empty dark outline with the wall seen through it. FireRed draws a dark screen there. Made-up frames; no game file."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as R  # noqa: E402

BARS = [((-2.0, 0.6, -0.1), (-1.8, 2.8, 0.1)), ((1.8, 0.6, -0.1), (2.0, 2.8, 0.1)), ((-1.8, 2.6, -0.1), (1.8, 2.8, 0.1)), ((-1.8, 0.6, -0.1), (1.8, 0.8, 0.1))]


def parts(path):
    with open(path, 'rb') as f:
        raw = f.read()
    j = json.loads(raw[20:20 + int.from_bytes(raw[12:16], 'little')])
    out = {}
    for m in j['meshes']:
        for p in m['primitives']:
            mat = j['materials'][p['material']]
            out[mat['name']] = (mat['pbrMetallicRoughness']['baseColorFactor'][:3], j['accessors'][p['attributes']['POSITION']])
    return out


def test_an_empty_frame_gets_a_dark_screen_behind_its_bars(tmp_path):
    path = str(tmp_path / 'm.glb')
    R._made_parts(path, [('frame', (0.5, 0.5, 0.5, 1.0), BARS)])
    assert R.screen_in_frame(path)
    colour, box = parts(path)['screen']
    assert max(colour) < 0.2, colour
    assert box['min'][0] <= -1.8 and box['max'][0] >= 1.8 and box['min'][1] <= 0.8 and box['max'][1] >= 2.6, box
    assert box['max'][2] < 0.0, 'behind the front of the frame'
    assert 'frame' in parts(path)


def test_a_screen_that_is_there_already_is_left(tmp_path):
    path = str(tmp_path / 'm.glb')
    R._made_parts(path, [('frame', (0.5, 0.5, 0.5, 1.0), BARS), ('picture', (0.2, 0.6, 0.2, 1.0), [((-1.8, 0.8, 0.0), (1.8, 2.6, 0.02))])])
    before = open(path, 'rb').read()
    assert not R.screen_in_frame(path)
    assert open(path, 'rb').read() == before
