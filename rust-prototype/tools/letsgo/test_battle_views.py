"""The battle's send-out and entrance cameras: one track of frames from an event's camera clip and its `camera_to` steps (made up)."""
import math

import battle_views


def clip(n, x):
    return dict(position=[[x + i, 1.0, 2.0] for i in range(n)], rotation=[[0.0, 0.0, 0.0, 1.0]] * n, fov=0.8)


def test_the_clip_plays_from_its_frame_then_the_camera_goes_where_the_event_says():
    # Two frames of clip from frame 3, then from frame 6 to 8 to a place 2 m along +x looking back along -x, to the end at 10.
    got = battle_views.bake(clip(2, 0.0), 3, [(6, 8, [2.0, 1.0, 2.0], [0.0, 1.0, 2.0], 0.5)], 10)
    assert got['fps'] == 60 and len(got['position']) == len(got['rotation']) == len(got['fov']) == 11
    assert got['position'][0] == got['position'][3] == [0.0, 1.0, 2.0], 'before the clip its first frame is held'
    assert got['position'][4] == got['position'][6] == [1.0, 1.0, 2.0], 'its last frame is held until the camera moves'
    assert got['position'][7] == [1.5, 1.0, 2.0] and got['fov'][7] == 0.65, 'half way, eased'
    assert got['position'][8] == got['position'][10] == [2.0, 1.0, 2.0] and got['fov'][10] == 0.5
    # Looking along -x is a quarter turn to the left about the upright.
    assert all(math.isclose(a, b, abs_tol=1e-4) for a, b in zip(got['rotation'][10], [0.0, math.sin(math.pi / 4), 0.0, math.cos(math.pi / 4)]))


def test_a_look_up_tips_the_camera_back():
    q = battle_views.aim([0.0, 0.0, 1.0], [0.0, 1.0, 0.0])
    assert all(math.isclose(a, b, abs_tol=1e-4) for a, b in zip(q, [math.sin(math.pi / 8), 0.0, 0.0, math.cos(math.pi / 8)]))


def test_each_moment_is_made_from_its_event_and_the_balls_clip_of_the_pokemons_shape():
    def event(number):
        return dict(stem='ball/ee%d_ball_SM_CAM_01' % number, start=0, moves=[], end=4, throw=1, appear=3)

    asked = []

    def camera(stem):
        asked.append(stem)
        return clip(2, 0.0)

    got = {c['name']: c for c in battle_views.views(event, camera)}
    assert sorted(got) == ['legend', 'out_ours_2', 'out_ours_L', 'out_ours_MM', 'out_ours_SM', 'out_ours_SS', 'out_theirs', 'out_theirs_2']
    assert 'ball/ee410_ball_SS_CAM_01' in asked and (got['out_ours_SS']['throw'], got['out_ours_SS']['appear']) == (1, 3)
    assert got['legend']['anchor'] == 2 and got['out_theirs']['anchor'] == 0


def test_a_catch_has_the_catching_screens_own_cameras():
    asked = []

    def read(stem):
        asked.append(stem)
        if stem.endswith('05_success'):
            raise KeyError(stem)
        return dict(clip(3, 1.0), fps=60, fov=[0.4, 0.45, 0.5])

    got = battle_views.capture(read)
    assert asked == ['cap_cam_01_fall', 'cap_cam_02_yure01', 'cap_cam_03_yure02', 'cap_cam_04_yure03', 'cap_cam_05_success']
    assert [v['name'] for v in got] == ['catch_fall', 'catch_rock1', 'catch_rock2', 'catch_rock3'], 'one that does not read is left out'
    assert got[0]['fps'] == 60 and got[0]['avoid'] == [] and got[0]['fov'] == [0.4, 0.45, 0.5]
    assert got[0]['position'] == [[1.0, 1.0, 2.0], [2.0, 1.0, 2.0], [3.0, 1.0, 2.0]] and len(got[0]['rotation']) == 3
