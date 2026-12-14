"""FR3D_FIELD_COLLECT=1: a proof job's switch for the field importer. Each map's stop is said as "STOP <map>: <message>" and the run goes on, so one run
lists every map that stops, and ends with exit code 4; without the switch the first stop ends the run as Setup needs. The tests run anywhere (no game files):
they drive field_parts' own functions, which import_letsgo_field.py's per-map loops and its part runner call.
usage: python test_field_collect.py   (or pytest)
"""
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import field_parts as p  # noqa: E402
import import_letsgo_field as f  # noqa: E402


class Switch:
    """FR3D_FIELD_COLLECT set to `value` (None: unset) for a block, and the parent's list of stops emptied before and after."""
    def __init__(self, value):
        self.value = value

    def __enter__(self):
        self.was = os.environ.get('FR3D_FIELD_COLLECT')
        if self.value is None:
            os.environ.pop('FR3D_FIELD_COLLECT', None)
        else:
            os.environ['FR3D_FIELD_COLLECT'] = self.value
        p.STOPS.clear()

    def __exit__(self, *exc):
        if self.was is None:
            os.environ.pop('FR3D_FIELD_COLLECT', None)
        else:
            os.environ['FR3D_FIELD_COLLECT'] = self.was
        p.STOPS.clear()


def stops(kind):
    def make():
        raise kind
    return make


def test_without_the_switch_the_first_stop_is_raised_as_always():
    with Switch(None):
        for kind in (SystemExit('field: a map stops'), ValueError('a named error')):
            said = []
            try:
                p.attempt('route1', stops(kind), said.append)
            except (SystemExit, ValueError) as raised:
                assert raised is kind
            else:
                raise AssertionError('the stop was swallowed without the switch')
            assert said == []
        assert p.attempt('route1', lambda: 7, []) == (True, 7)


def test_with_the_switch_a_stop_is_said_as_one_line_and_the_run_goes_on():
    with Switch('1'):
        said = []
        assert p.attempt('route1', stops(SystemExit('field: a map stops')), said.append) == (False, None)
        assert p.attempt('route2', stops(ValueError('a named error')), said.append) == (False, None)
        assert said == ['STOP route1: SystemExit: field: a map stops', 'STOP route2: ValueError: a named error']
        assert p.attempt('route3', lambda: 'made', said.append) == (True, 'made') and len(said) == 2
    with Switch('0'):
        try:
            p.attempt('route1', stops(ValueError('x')), [].append)
        except ValueError:
            pass
        else:
            raise AssertionError('only 1 turns the switch on')


def test_the_parent_lists_the_stops_of_its_parts_and_ends_with_exit_4():
    with Switch('1'):
        for line in ('field: route1 (1 of 3)', 'STOP route2: a named error', 'field memory: route2 100 bytes at most', 'STOP route3: another'):
            p.note(line)
        assert p.STOPS == ['STOP route2: a named error', 'STOP route3: another']
        said = []
        try:
            p.finish_collecting(said.append)
        except SystemExit as end:
            assert end.code == 4
        else:
            raise AssertionError('maps stopped and the run did not end with exit 4')
        assert said[:2] == p.STOPS and 'field: 2 map(s) stop' in said[2]
    with Switch('1'):
        p.finish_collecting([].append)      # no map stopped: nothing happens


def test_a_part_run_collects_its_stop_lines_and_a_failed_part_still_stops_the_run():
    say = 'import sys; print("field: a (1 of 1)"); print("STOP a: boom", flush=True); sys.exit(%d)'
    with Switch('1'):
        p.run_part([sys.executable, '-c', say % 0], dict(os.environ))
        assert p.STOPS == ['STOP a: boom']
        try:
            p.run_part([sys.executable, '-c', say % 1], dict(os.environ))
        except subprocess.CalledProcessError as failed:
            assert failed.returncode == 1
        else:
            raise AssertionError('a part that exits 1 must stop the run')
    with Switch(None):
        p.run_part([sys.executable, '-c', say % 0], dict(os.environ))
        p.note('STOP a: boom')
        assert p.STOPS == []      # without the switch the lines are not collected (the run would have stopped in the part itself)


def test_a_stopped_map_is_reset_without_reading_a_height_file_it_never_wrote():
    class Models:
        cache = {}
    made = {'route1': {'old': 1}, 'route2': {'kept': 1}}
    f.reset_process_state(Models(), made, 'route1', os.path.join(HERE, 'no-such-folder'), stopped=True)
    assert 'route1' not in made and made['route2'] == {'kept': 1}
    try:
        f.reset_process_state(Models(), made, 'route2', os.path.join(HERE, 'no-such-folder'))
    except FileNotFoundError:
        pass
    else:
        raise AssertionError('a map that did not stop must still name a missing height file as a fault')


if __name__ == '__main__':
    for name, fn in sorted(globals().items()):
        if name.startswith('test_') and callable(fn):
            fn()
            print('ok', name)
