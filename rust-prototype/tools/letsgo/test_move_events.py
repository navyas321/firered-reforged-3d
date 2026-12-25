"""The send-out, the recall and the faint (Let's Go's ee4xx and ee6xx) read and made as moves are (moves/events.py). The tests of
the game's own files run where they are; the made-up ones everywhere."""
import os
import struct

import pytest

from moves import form, lg
from test_move_lg import f, record, timeline

WAZA = os.path.join(os.environ.get('FIRERED_LG_ROMFS', r'C:\Users\navya\Downloads\workspace\firered-build\lg-work\romfs'), 'bin', 'battle', 'waza')
there = pytest.mark.skipif(not os.path.isdir(WAZA), reason="Let's Go's files are not here")


def of(stem):
    with open(os.path.join(WAZA, 'sequence', stem + '.bseq'), 'rb') as h:
        return lg.read(h.read(), int(stem[2:]))


def lowest(move, do):
    return [s for s in move['steps'] if s['do'] == do and s.get('variant', 0) in (0, 110)]


def test_the_beams_three_commands_are_named_from_made_up_records():
    name = struct.unpack('<11I', b'Waist'.ljust(44, b'\0'))
    move = lg.read(timeline(record(12, 22, 1, 0x43, (0, 15, f(50.0), 0, 1, 1, 0)),
                            record(39, 84, 2, 0x3d, (4,) + name + (1, 1, 12)),
                            record(0, 0, 3, 0xa2, (4, 0, 0, f(250), f(0), f(-500), 100) + (0,) * 9)), 610)
    length, joint, place = (next(s for s in move['steps'] if s['do'] == do) for do in ('particle_length', 'particle_to_joint', 'trainer_place'))
    assert (length['who'], length['node'], length['base'], length['handle']) == (0, 15, 50.0, 1)
    assert (joint['trainer'], joint['joint'], joint['frames'], joint['handle']) == (4, 'Waist', 12, 2)
    assert (place['trainer'], place['who'], place['pos']) == (4, 0, [250.0, 0.0, -500.0])


@there
def test_the_returns_files_hold_their_beam_steps():
    for stem, length, joints in (('ee610', (12, 22), [(11, 11, 0), (39, 84, 12)]), ('ee620', (69, 79), [(68, 68, 0), (98, 150, 12)])):
        move = of(stem)
        assert [(s['at'], s['to'], s['node'], s['base']) for s in lowest(move, 'particle_length')] == [length + (15, 50.0)]
        assert [(s['at'], s['to'], s['frames']) for s in lowest(move, 'particle_to_joint')] == joints
        assert {(s['trainer'], s['joint']) for s in lowest(move, 'particle_to_joint')} == {(4, 'Waist')}
        assert [s['pos'] for s in lowest(move, 'trainer_place')] == [[250.0, 0.0, -500.0]]
        assert not {'0x3d', '0x43', '0xa2'} & {u['code'] for u in move['unread']}


def test_the_records_with_nothing_to_show_are_named():
    from moves import made
    assert {'0xa4', '0xba', '0xcc'} <= made.NOTHING
    assert form.BY_OP[0xb9].command == 'SpecialTameVisible'
