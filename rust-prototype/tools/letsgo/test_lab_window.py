"""D-1290 (Oak's Lab, G16): the Lab's window was the Champion's room's (a blue panelled shutter beside dark glass), pinned as released. The Lab's own
`window` part holds two separate things (the back wall's band of glass, 9 wide, and the east wall's bm_window04 window, 0.95 wide): as one part it is
9.56 wide and RC-11b passes it over for the one-cell window, and Model.split wants three or more like objects. A hand row with `over_pin` takes the
east window by its outline over the pin. (A rule that offered every wall kind's own objects would change 27 more rooms: not built.)
The first tests need no game file; the last makes the Lab from your own Let's Go files (FIRERED_LETSGO_ROMFS).
usage: python -m pytest test_lab_window.py
"""
import json
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

PROTO = os.path.normpath(os.path.join(HERE, '..', '..'))
ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
LAB = 'PalletTown_ProfessorOaksLab'
OWN = 't001r03/t001r0301_00:window#outline1'


def load(name):
    with open(os.path.join(PROTO, name), encoding='utf-8') as f:
        return json.load(f)


def test_the_lab_has_a_hand_row_for_its_own_east_window_over_the_pin():
    rows = [c for c in load('rooms.json')['corrections'] if c['map'] == LAB and c.get('piece') == OWN]
    assert len(rows) == 1 and rows[0].get('over_pin'), rows
    assert load('room-plans-released.json')['rooms'][LAB]['pieces']['window']['source'].startswith('t010champ/'), 'the pin it takes the piece from'


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_the_labs_window_part_has_two_outlines_the_east_window_one_cell_wide():
    mdl = rooms.Model(ROMFS, 't001r03/t001r0301_00')
    bone = next(i for i, b in enumerate(mdl.m['bones']) if b['name'] == 'window')
    names = [mdl.name(i) for i in mdl.outlines(bone)]
    assert names == ['window#outline0', 'window#outline1'], names
    e = mdl.extent([mdl.outlines(bone)[1]])
    assert (e[2][1] - e[2][0]) / rooms.UNIT < 1.0 and (e[0][1] - e[0][0]) / rooms.UNIT < 0.2, e


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_oaks_lab_is_made_with_its_own_window(tmp_path):
    assert not rooms.ONLY
    row = next(r for r in load('rooms.json')['rooms'] if r['map'] == LAB)
    run = rooms.RoomRun(ROMFS, str(tmp_path / 'out'), PROTO, str(tmp_path / 'work'))
    made = rooms.make_rooms(run, [row], log=lambda *a: None)
    piece = made['rooms'][LAB]['pieces']['window']
    assert piece['source'] == OWN, piece['source']
    assert 0.5 < piece['size'][0] + piece['size'][2] < 1.5, piece['size']


if __name__ == '__main__':
    sys.exit(pytest.main([__file__, '-q', '-p', 'no:cacheprovider']))
