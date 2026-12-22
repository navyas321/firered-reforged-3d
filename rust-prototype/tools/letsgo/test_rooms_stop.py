"""stop-named-not-fatal for the rooms' pool: a room's own stop comes back as a result with its STOP line and nothing made; no memory and a full disk stop the run.
Made-up rooms, no game files. Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_rooms_stop.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as rooms  # noqa: E402


def with_make(raises, room):
    was = rooms.make_rooms

    def fake(run, rows, log, said=None):
        if raises is not None and rows[0]['map'] == raises[0]:
            raise raises[1]
        return dict(rooms={rows[0]['map']: {}}, scaled=[], walls=[], left=[], unbound={}, copies=[])
    rooms.make_rooms = fake
    try:
        return rooms.make_one_room(None, room, [])
    finally:
        rooms.make_rooms = was


def test_one_room_of_three_raises_the_others_are_made_and_it_has_nothing_made():
    boom = ('Room_B', SystemExit('rooms: Room_B: a stair that goes nowhere'))
    got = [with_make(boom, {'map': m}) for m in ('Room_A', 'Room_B', 'Room_C')]
    assert [bool(g.get('stop')) for g in got] == [False, True, False]
    assert got[1]['stop'] == 'STOP Room_B: rooms: Room_B: a stair that goes nowhere'
    assert got[1]['rooms'] == {} and got[1]['why'].startswith('SystemExit: ')
    assert list(got[0]['rooms']) == ['Room_A'] and list(got[2]['rooms']) == ['Room_C']


def test_no_memory_and_a_full_disk_stop_the_run():
    for kind in (MemoryError(), OSError(28, 'No space left on device')):
        try:
            with_make(('Room_A', kind), {'map': 'Room_A'})
        except (MemoryError, OSError):
            pass
        else:
            raise AssertionError('the run must stop')
