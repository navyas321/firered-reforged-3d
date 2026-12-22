"""A house's roof window is a wall window's picture laid on the roof slope, with nothing lit behind it: its glass drew black, a hole in the roof (Four Island,
reel 2's sevii-dusk). FireRed's houses have no roof window, so the pane takes the roof's own tile; a wall window keeps its glass."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402

MATERIALS = [{'name': 'window01_com|window01_com'}, {'name': 'rooftile04_01_area02|rooftile04_01_area02'}, {'name': 'house03_01_area02|house03_01_area02'}]
POS = [(0, 0, 0), (1, 0, 0), (0, 1, 0),            # a wall window: upright
       (2, 0, 0), (3, 0.9, 0), (2, 0.9, 1),         # a roof window: laid on a slope
       (5, 0, 0), (6, 0, 0), (5, 0.1, 1),           # a pane under the 0.5 mark: nearly level is a slope too
       (8, 0, 0), (9, 0, 0), (8, 1, 0)]


def scene(faces):
    return {'materials': MATERIALS}, {'polys': [dict(material=0, faces=list(faces)), dict(material=1, faces=[9, 10, 11]), dict(material=2, faces=[])]}


def test_a_window_on_the_slope_is_the_roofs_and_a_wall_window_stays():
    m, mesh = scene([0, 1, 2, 3, 4, 5])
    assert gf2glb.close_roof_panes(m, mesh, POS) == 1
    assert mesh['polys'][0]['faces'] == [0, 1, 2], 'the wall window keeps its glass'
    assert mesh['polys'][1]['faces'] == [9, 10, 11, 3, 4, 5], 'the roof window is drawn in the roof tile'


def test_a_second_call_changes_nothing():
    m, mesh = scene([0, 1, 2, 3, 4, 5])
    gf2glb.close_roof_panes(m, mesh, POS)
    before = [list(p['faces']) for p in mesh['polys']]
    assert gf2glb.close_roof_panes(m, mesh, POS) == 0
    assert [list(p['faces']) for p in mesh['polys']] == before


def test_a_mesh_with_no_roof_tile_keeps_its_windows():
    """A glass roof of a building that has no `rooftile` (a ship's skylights, a department store) is that building's own."""
    m = {'materials': [MATERIALS[0], MATERIALS[2]]}
    mesh = {'polys': [dict(material=0, faces=[3, 4, 5]), dict(material=1, faces=[])]}
    assert gf2glb.close_roof_panes(m, mesh, POS) == 0 and mesh['polys'][0]['faces'] == [3, 4, 5]


def test_convert_closes_the_panes_of_every_mesh_it_draws():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'gf2glb.py'), encoding='utf-8').read()
    convert = src[src.index('def convert('):]
    assert 'close_roof_panes(m, mesh, pos)' in convert
