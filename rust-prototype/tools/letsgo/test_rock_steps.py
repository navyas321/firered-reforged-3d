"""sevii-rock-steps (BUG-9f535b9a): FireRed's rock steps (behaviour 0x2A) on a Sevii island were a flat brown floor. Each such cell gets two stone
treads with a low front edge; on level ground the treads lie on the walked height, on a climb they follow it. Made-up cells, no game file."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stand_in  # noqa: E402

FM = dict(id='isle', tiles=['...', '...', '...'], behaviors=[0, 0, 0, 0, 0x2A, 0, 0, 0, 0])


def ys(quads):
    return [{round(p[1], 3) for p in q} for q in quads]


def test_a_level_stairs_cell_gets_two_treads_with_a_low_front_edge():
    treads, fronts = stand_in.rock_steps(FM, lambda x, z: 1.0)
    assert len(treads) == 2 and ys(treads) == [{1.05}, {1.05}], treads
    assert sorted((min(p[2] for p in q), max(p[2] for p in q)) for q in treads) == [(0.5, 1.0), (1.0, 1.5)]
    assert len(fronts) == 2 and all(s == {1.0, 1.05} for s in ys(fronts)), fronts
    assert sorted(q[0][2] for q in fronts) == [1.0, 1.5], 'each tread\'s edge faces south, the way one comes'


def test_on_a_climb_the_treads_follow_the_ground():
    treads, fronts = stand_in.rock_steps(FM, lambda x, z: 2.0 - 0.5 * z)      # higher to the north
    assert [round(min(p[1] for p in q), 3) for q in sorted(treads, key=lambda q: q[0][2])] == [1.675, 1.425]
    assert len(fronts) == 2 and all(max(s) - min(s) > 0.1 for s in ys(fronts)), fronts
    treads, fronts = stand_in.rock_steps(FM, lambda x, z: 0.5 * x)      # higher to the east: the steps run east to west
    assert all(q[0][0] in (0.5, 1.0) for q in fronts) and len(fronts) == 2, fronts


def test_no_stairs_no_steps_and_the_islands_ground_lays_them():
    assert stand_in.rock_steps(dict(FM, behaviors=[0] * 9), lambda x, z: 0.0) == ([], [])
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8') as f:
        assert 'stand_in.rock_steps(fm, ground)' in f.read()


def test_firereds_white_edged_step_tiles_get_grey_treads_with_a_white_edge(tmp_path):
    """kindle-road-steps (BUG-26a22704): metatiles 0x89 and 0x91 are white-edged grey steps in FireRed; the other stairs tiles stay rock."""
    fm = dict(FM, cells=[0] * 4 + [0x91] + [0] * 4)
    faces, pictures, rates = stand_in.step_faces(fm, lambda x, z: 1.0, str(tmp_path / 'rock.png'), 0.5, str(tmp_path))
    assert set(faces) == {'floor_greystep', 'greyfront', 'floor_nose'}
    assert len(faces['floor_nose']) == 2 and ys(faces['floor_nose']) == [{1.054}, {1.054}]
    assert sorted(max(p[2] for p in q) for q in faces['floor_nose']) == [1.0, 1.5], 'on the edge that looks down the stairs'
    assert sorted(min(p[2] for p in q) for q in faces['floor_nose']) == [0.88, 1.38]
    from PIL import Image
    assert Image.open(pictures['floor_nose']).getpixel((0, 0))[0] > 220 > Image.open(pictures['floor_greystep']).getpixel((0, 0))[0]
    faces, pictures, _ = stand_in.step_faces(dict(FM, cells=[0] * 9), lambda x, z: 1.0, 'rock.png', 0.5, str(tmp_path))
    assert set(faces) == {'floor_step', 'stepfront'} and pictures['floor_step'] == 'rock.png'
    assert stand_in.step_faces(dict(FM, behaviors=[0] * 9), lambda x, z: 0.0, 'rock.png', 0.5, str(tmp_path)) == ({}, {}, {})
