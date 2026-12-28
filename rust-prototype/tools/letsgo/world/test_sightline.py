"""BUG-5e1a7bf8: a wall of Let's Go's own ground south of Route 23's walk hid RED; those cells get a steeper camera (D-2069)."""
import math

from world import sightline


def level(z, height, x=0, width=3):
    a, b, c, d = (x, height, z), (x + width, height, z), (x + width, height, z + 1), (x, height, z + 1)
    return [[a, b, c], [a, c, d]]


CELLS = ['...', '###', '###', '###']
STRIP = level(0, 0.0) + level(1, 0.5) + level(2, 1.5) + level(3, 2.5)


def sees_feet(box, rows):
    _, y, z = box['eye']
    return all(height <= sightline.FEET + d * (y - sightline.FEET) / z for d, height in rows)


def test_a_walk_behind_let_s_go_s_rising_ground_gets_a_camera_that_sees_red_s_feet():
    cameras = sightline.of_zone(STRIP, CELLS, [[0] * 3] * 4, 'route', [])
    assert [c['box'] for c in cameras] == [[0, 0, 3, 1]], cameras
    rows = [(0.5, 0.5), (1.5, 1.5), (2.5, 2.5)]
    assert sees_feet(cameras[0], rows)
    _, y, z = cameras[0]['eye']
    pitch = math.degrees(math.atan2(y - sightline.TARGET, z))
    assert sightline.PITCH < pitch < sightline.STEEPEST and abs(math.hypot(y - sightline.TARGET, z) - sightline.BOOM) < 0.01, pitch


def test_flat_ground_a_low_step_a_room_and_let_s_go_s_own_camera_ask_for_none():
    flat = level(0, 0.0) + level(1, 0.0) + level(2, 0.0) + level(3, 0.0)
    step = level(0, 0.0) + level(1, 0.5) + level(2, 0.5) + level(3, 0.5)
    heights = [[0] * 3] * 4
    assert sightline.of_zone(flat, CELLS, heights, 'route', []) == []
    assert sightline.of_zone(step, CELLS, heights, 'route', []) == []
    assert sightline.of_zone(STRIP, CELLS, heights, 'room', []) == []
    assert sightline.of_zone(STRIP, CELLS, heights, 'route', [dict(box=[0, 0, 3, 1])]) == []


def test_a_cell_hidden_by_a_house_s_own_model_is_found_as_one_hidden_by_ground_is(tmp_path, monkeypatch):
    """BUG-5e1a7c0f, Six Island (18, 12): the roof of the house south of the Mart's street hid all of RED."""
    import json

    import make_zone
    cells = ['...', '...', '###', '###', '###']
    roof = [[[x, 3.5, z] for x, z in ((0, 3), (3, 3), (3, 5))], [[x, 3.5, z] for x, z in ((0, 3), (3, 5), (0, 5))]]
    heights = [[0] * 3 for _ in cells]
    got = sightline.of_houses([__import__('numpy').array(t, float) for t in roof], cells, heights)
    assert got and got[0]['box'][3] <= 2 and got[0]['eye'][1] > sightline.TARGET + sightline.BOOM * math.sin(math.radians(sightline.PITCH)), got
    assert sightline.of_houses([], cells, heights) == []
    (tmp_path / 'zones').mkdir()
    monkeypatch.setattr(make_zone.unseen, 'parts', lambda path: [('roof', __import__('numpy').array(roof, float))])
    zone = dict(zone='isle', cells=cells, heights=heights)
    house = dict(model='pieces/h.glb', at=[0, 0, 0], house='isle:door:0')
    out = make_zone.viewed_over_houses(str(tmp_path), 'isle', zone, [house], lambda line: None)
    assert out['cameras'] == got and json.loads((tmp_path / 'zones' / 'isle.json').read_text())['cameras'] == got
    ground = dict(got[0], box=[0, 0, 1, 1], eye=[0, 99, 1])
    kept = make_zone.viewed_over_houses(str(tmp_path), 'isle', dict(zone, cameras=[ground]), [house], lambda line: None)['cameras']
    assert kept == [ground] + got, 'the ground\'s camera stays, the higher eye first'
    assert make_zone.viewed_over_houses(str(tmp_path), 'isle', out, [house], lambda line: None) == out


def test_a_cell_behind_our_house_that_a_camera_box_reaches_stays_walked(tmp_path, monkeypatch):
    """D-2074: of the cells a house we stand hides, only those no camera can show RED on are shut."""
    import numpy as np

    import make_zone
    cells = ['.......'] * 5 + ['#######'] * 4
    roof = np.array([[[x, 3.0, z] for x, z in ((0, 5), (7, 5), (7, 9))], [[x, 3.0, z] for x, z in ((0, 5), (7, 9), (0, 9))]], float)
    monkeypatch.setattr(make_zone.unseen, 'parts', lambda path: [('roof', roof)])
    zone = dict(kind='town', cells=cells, heights=[[0] * 7 for _ in cells])
    house = dict(model='pieces/h.glb', at=[0, 0, 0], house='isle:door:0')
    shut = make_zone.behind_houses(str(tmp_path), 'isle', zone, [house])
    assert {(x, 4) for x in range(1, 6)} <= shut, 'no box sees RED a step north of the roof'
    assert not {c for c in shut if c[1] < 4}, shut
    under = np.array([[[x, 3.0, z] for x, z in ((0, 3), (7, 3), (7, 4))], [[x, 3.0, z] for x, z in ((0, 3), (7, 4), (0, 4))]], float)
    assert (3, 3) not in sightline.reached(under, [(3, 3)], zone['heights']), 'a roof over the cell itself'


def test_a_box_sees_red_from_the_chest_up_over_the_sloping_lip_of_let_s_go_s_rock():
    """Route 23 (18, 35): the rule read level ground alone and stopped at 55 degrees, and the rock's slope left only his cap."""
    cells = ['.', '#', '#', '#']
    lip = [[[0, 3.1, 1.75], [1, 3.1, 1.75], [1, 3.4, 2.25]], [[0, 3.1, 1.75], [1, 3.4, 2.25], [0, 3.4, 2.25]]]
    box, = sightline.boxes(sightline.pitches(sightline.rises(lip, [(0, 0)], [[0]] * len(cells))))
    pitch = math.radians(math.degrees(math.asin((box['eye'][1] - sightline.TARGET) / sightline.BOOM)))
    height = lambda d: sightline.CHEST + d * sightline.slope(math.degrees(pitch), sightline.CHEST)
    assert height(1.51) >= 3.1 + (2.01 - 1.75) * 0.6 - 0.01, box
