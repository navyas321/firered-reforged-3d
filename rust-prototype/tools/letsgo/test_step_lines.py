"""The next run names its own causes: a room over two minutes says what each of its steps took, a Brilliant Diamond piece says the most it held, and every
loop that reads the models of every building for one kind asks the part names first."""
import ast

import import_letsgo_rooms as rooms
import par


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


def test_each_piece_says_the_most_it_held(capsys):
    got = par.run_ordered(len, ['ab', 'c'], n=1, memory=True, peak_line=lambda u: 'bdsp:' + u)
    said = [line.split() for line in capsys.readouterr().out.splitlines()]
    assert got == [2, 1] and [x[:3] for x in said] == [['field', 'memory:', 'bdsp:ab'], ['field', 'memory:', 'bdsp:c']]
    assert all(int(x[3]) > 0 and x[4:] == ['bytes', 'at', 'most'] for x in said)


def test_every_search_over_the_buildings_models_asks_the_part_names_first():
    """A kind that no part is named for is never searched by reading models: a new loop `for key in keys: model(key)` must ask `may_hold` too."""
    tree = ast.parse(open(rooms.__file__, encoding='utf-8').read())
    loops = [n for n in ast.walk(tree) if isinstance(n, ast.For) and ast.unparse(n.target) == 'key' and ast.unparse(n.iter) == 'keys'
             and 'model(key)' in ast.unparse(n)]
    assert len(loops) == 3
    for loop in loops:
        assert 'may_hold' in ast.unparse(loop), 'line %d' % loop.lineno
