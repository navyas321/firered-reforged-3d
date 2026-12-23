#!/usr/bin/env python3
"""A telephone is a hand's size by the cuts its runs take: where every run's cut is one, the room's telephones get a stand on each cell, though the piece's own
size is the whole row of phones the model holds (Silph Co. 3F)."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as R  # noqa: E402


def entry(art):
    return {'pieces': {'telephone': art}}


def test_a_row_of_phones_cut_a_hand_to_each_run_gets_stands(tmp_path):
    cut = {'size': [0.173, 0.464, 0.367], 'want': [0.92, 1.92]}
    e = entry({'path': 'letsgo/rooms/x_telephone.glb', 'size': [9.867, 0.464, 0.173], 'fitted': [dict(cut), dict(cut)]})
    assert R.phones_on_stands('x', [], e, {(0, 0): ('telephone', 0.0)}, str(tmp_path), lambda *_: None)
    art = e['pieces']['telephone']
    assert art['repeat'] and max(art['size'][0], art['size'][2]) <= 1.0 and 'fitted' not in art, art


def test_a_phone_that_fills_its_run_keeps_its_own(tmp_path):
    e = entry({'path': 'letsgo/rooms/x_telephone.glb', 'size': [0.3, 0.4, 0.2], 'fitted': [{'size': [0.9, 0.8, 1.9], 'want': [0.92, 1.92]}]})
    assert not R.phones_on_stands('x', [], e, {(0, 0): ('telephone', 0.0)}, str(tmp_path), lambda *_: None)
