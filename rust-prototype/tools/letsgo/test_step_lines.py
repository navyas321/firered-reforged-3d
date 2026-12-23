"""The next run names its own causes: a room over two minutes says what each of its steps took."""
import import_letsgo_rooms as rooms


def test_a_long_room_says_each_step_and_a_short_one_nothing():
    ticks = iter([0.0, 10.0, 110.0, 130.5])
    clock = rooms.RoomClock(now=lambda: next(ticks))
    for step in ('the model', 'find plant', 'write plant'):
        clock.step(step)
    assert clock.lines('R') == ['rooms slowest: step R: the model: 10.0 s', 'rooms slowest: step R: find plant: 100.0 s', 'rooms slowest: step R: write plant: 20.5 s']
    ticks = iter([0.0, 119.0])
    short = rooms.RoomClock(now=lambda: next(ticks))
    short.step('the model')
    assert short.lines('R') == []
