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
