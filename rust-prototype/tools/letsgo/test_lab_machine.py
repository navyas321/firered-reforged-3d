"""The machines of Oak's Lab and Silph Co. 2F (BUG-c0f42b3f, over D-1285's hand pick of the Lab's `anm_machine`: that part is panes and a moving picture, with
no body of its own), and the hand rows that take a released room's piece over its pin. No game file is needed.
usage: python -m pytest test_lab_machine.py
"""
import json
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

PROTO = os.path.normpath(os.path.join(HERE, '..', '..'))
LAB = 'PalletTown_ProfessorOaksLab'


def load(name):
    with open(os.path.join(PROTO, name), encoding='utf-8') as f:
        return json.load(f)


def test_the_only_hand_rows_that_take_a_piece_over_a_pin_are_the_labs_window_and_the_museums_counter_and_chair():
    rows = [(c['map'], c['piece']) for c in load('rooms.json')['corrections'] if c.get('over_pin')]
    # D-1290: the window is the second; G22 (the Pewter Museum, 12-21): its counter and its chair are taken over their pins the same way (the pin check holds a released room's piece sizes, and both pieces change size by decision)
    # pieces-beside-firered: the Celadon Gym's statue and the Trainer Tower lobby's, a gym's own over its pin
    assert rows == [('TrainerTower_Lobby', 't006gym/t006gym01_00:statue_set#lumps0'), ('CeladonCity_Gym', 't006gym/t006gym01_00:statue_set#lumps0'), (LAB, 't001r03/t001r0301_00:window#outline1'),
                    ('PewterCity_Museum_1F', 't007r05/t007r0502_00:r0502_counter'), ('PewterCity_Museum_1F', 't003r01/t003r0101_00:bm_chair08_1#lumps0')], rows


def test_oaks_labs_and_silph_co_2fs_machines_are_made_by_rule_as_one_thing(tmp_path):
    """BUG-c0f42b3f: the parts the release took drew loose panes; each room's machine is one made piece on its cells (R15)."""
    data = load('rooms.json')
    assert rooms.made_how(data, LAB, 'lab machine') == 'lab_machine' and rooms.made_how(data, 'SilphCo_2F', 'machine') == 'machine'
    size, ys = rooms.MAKERS['lab_machine'](str(tmp_path / 'lab.glb'), 2.0, 2.0)
    assert 1.2 < size[0] <= 2.0 and 1.2 < size[2] <= 2.0 and ys == [0.0, 1.17], (size, ys)


def test_the_labs_machine_is_a_white_drum_with_a_red_lid_and_a_tray_in_lets_gos_own_colours(tmp_path):
    from PIL import Image
    pic = Image.new('RGBA', (64, 64), (240, 240, 244, 255))
    pic.paste((210, 40, 60, 255), (0, 0, 64, 16))
    pic.save(str(tmp_path / 'machine01.png'))
    white, red = rooms.machine_shades(str(tmp_path / 'machine01.png'))
    assert [round(c * 255) for c in white[:3]] == [240, 240, 244] and [round(c * 255) for c in red[:3]] == [210, 40, 60]
    assert rooms.machine_shades(None) == (rooms.LAB_DRUM, rooms.LAB_RED)
    made = {}
    whole = rooms._made_parts
    rooms._made_parts = lambda out, parts, *a, **k: made.update({p[0]: (p[1], p[2]) for p in parts}) or whole(out, parts, *a, **k)
    try:
        rooms.MAKERS['lab_machine'](str(tmp_path / 'lab.glb'), 2.0, 2.0, shades=(white, red))
    finally:
        rooms._made_parts = whole
    assert made['drum'][0] == white and made['lid'][0] == red and made['drum'][1][0][0] == 'body', 'a round white drum under a red lid'
    assert 'tray' in made and 'ball_red' in made and 'tank' not in made


if __name__ == '__main__':
    sys.exit(pytest.main([__file__, '-q', '-p', 'no:cacheprovider']))
