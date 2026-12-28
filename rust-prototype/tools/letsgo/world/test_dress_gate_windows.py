"""Route 16's gate house (an added place): FireRed's top wall holds two windows, each over two cells; the maker drew plain wall."""
import json
import os

DRESS = os.path.join(os.path.dirname(__file__), 'dress.json')


def test_the_gate_wall_s_two_windows_stand_on_firered_s_cells():
    with open(DRESS, encoding='utf-8') as f:
        rows = json.load(f)['furnished']['route16_gate_1f']
    windows = [r for r in rows if str(r.get('part', '')).startswith('window') and r.get('wall')]
    # metatiles 0x298 0x299 0x2A1 at (3,0) (4,0) (4,1), and 0x2FE 0x2FF 0x306 at (8,0) (9,0) (8,1)
    assert sorted((r['cells'][0], r['cells'][2]) for r in windows) == [(3, 2), (8, 2)]
