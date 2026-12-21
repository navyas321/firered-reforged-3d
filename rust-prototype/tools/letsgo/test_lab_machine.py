"""D-1285 (Oak's Lab, G18): the Lab's machine was another laboratory's (t011r04 machine_anm_03), pinned as the release shipped it, because the Lab's own
`anm_machine` (1.3 wide for 1.92 cells, squeezed to 0.68) is not within RC-11c's quarter. The glass of either machine is blended already (extras.lg.blend5,
which the game draws as a blend): the fault is only whose machine it is. A hand row with `over_pin` takes a released room's piece by hand over its pin.
The first test needs no game file; the second makes the Lab from your own Let's Go files (FIRERED_LETSGO_ROMFS).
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
ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
LAB = 'PalletTown_ProfessorOaksLab'


def load(name):
    with open(os.path.join(PROTO, name), encoding='utf-8') as f:
        return json.load(f)


def test_the_only_hand_rows_that_take_a_piece_over_a_pin_are_the_labs_own_machine_and_window():
    rows = [(c['map'], c['piece']) for c in load('rooms.json')['corrections'] if c.get('over_pin')]
    assert rows == [(LAB, 't001r03/t001r0301_00:anm_machine'), (LAB, 't001r03/t001r0301_00:window#outline1')], rows   # D-1290: the window is the second
    assert load('room-plans-released.json')['rooms'][LAB]['pieces']['lab machine']['source'].startswith('t011r04/'), 'the pin it takes the piece from'


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_oaks_lab_is_made_with_its_own_machine(tmp_path):
    assert not rooms.ONLY
    row = next(r for r in load('rooms.json')['rooms'] if r['map'] == LAB)
    run = rooms.RoomRun(ROMFS, str(tmp_path / 'out'), PROTO, str(tmp_path / 'work'))
    made = rooms.make_rooms(run, [row], log=lambda *a: None)
    piece = made['rooms'][LAB]['pieces']['lab machine']
    assert piece['source'] == 't001r03/t001r0301_00:anm_machine', piece['source']
    assert piece.get('worst', 1.0) >= 0.5, piece


if __name__ == '__main__':
    sys.exit(pytest.main([__file__, '-q', '-p', 'no:cacheprovider']))
