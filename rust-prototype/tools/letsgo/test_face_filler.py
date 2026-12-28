"""face_filler: a face cell on the sheet's plain filler is not written. Made-up pictures and parts. Run:
python -m pytest tools/letsgo/test_face_filler.py"""
import numpy as np

import face_filler

# A sheet of one column, four rows, the last one plain red; the eye rests on the first row.
SHEET = np.full((64, 16, 3), 180, np.uint8)
SHEET[48:] = (255, 0, 0)
EYE = ([(0.1, 0.02), (0.9, 0.02), (0.5, 0.22)], [0, 1, 2], 'eye.png', (0, 0))


def block(blink, hurt):
    return dict(blink=blink, clips=dict(Hurt=dict(tracks=dict(Eye=hurt))),
                expressions=dict(eye={'1': [0.0, 0.0], '2': [0.0, -0.25], '3': [0.0, -0.5]}))


def pruned(b, step=None):
    materials = [dict(name='Eye__blend', extras=dict(lg=dict(eye_closed=step or [0.0, -0.5])))]
    face_filler.prune(materials, b, dict(Eye=[EYE]), load=lambda path: SHEET)
    return materials[0]['extras']['lg'].get('eye_closed')


def test_the_one_cell_on_filler_is_taken_out_and_no_other():
    b = block([[0.0, -0.5, 2], [0.0, -0.25, 1]], [[0, 0.0, -0.25], [10, 0.0, -0.5]])
    assert pruned(b) == [0.0, -0.5] and b['blink'] == [[0.0, -0.5, 2]]
    assert b['clips']['Hurt']['tracks']['Eye'] == [[0, 0.0, 0.0], [10, 0.0, -0.5]]
    assert sorted(b['expressions']['eye']) == ['1', '3']


def test_a_blink_on_drawn_cells_stays():
    b = block([[0.0, -0.5, 2], [0.0, 0.25, 1]], [[0, 0.0, -0.5]])
    assert pruned(b) == [0.0, -0.5] and len(b['blink']) == 2


def test_a_shut_step_on_filler_and_a_track_of_nothing_else_are_taken_out():
    b = block([], [[0, 0.0, -0.25]])
    assert pruned(b, [0.0, -0.25]) is None
    assert b['clips']['Hurt']['tracks'] == {}


def test_a_part_that_is_white_at_rest_keeps_its_cells():
    white = np.full((64, 16, 3), 255, np.uint8)
    b = block([[0.0, -0.5, 2]], [[0, 0.0, -0.25]])
    materials = [dict(name='Eye', extras=dict(lg=dict(eye_closed=[0.0, -0.5])))]
    face_filler.prune(materials, b, dict(Eye=[EYE]), load=lambda path: white)
    assert materials[0]['extras']['lg']['eye_closed'] == [0.0, -0.5] and len(b['blink']) == 1
