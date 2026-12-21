"""stop-named-not-fatal: a map's own stop in a part is always collected (Setup too): said as "STOP <map>: <message>", the run goes on, and the parent hands the
list to stopped.py (exit 3 after the last passes). No memory and a full disk still stop the run. The tests run anywhere (no game files): they drive field_parts'
own functions, which import_letsgo_field.py's per-map loops and its part runner call.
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


def test_a_map_own_stop_is_said_as_one_line_and_the_run_goes_on_with_no_switch():
    with Switch(None):
        said = []
        assert p.attempt('route1', stops(SystemExit('field: a map stops')), said.append) == (False, None)
        assert p.attempt('route2', stops(ValueError('a named error')), said.append) == (False, None)
        assert said == ['STOP route1: SystemExit: field: a map stops', 'STOP route2: ValueError: a named error']
        assert p.attempt('route3', lambda: 'made', said.append) == (True, 'made') and len(said) == 2


def test_no_memory_and_a_full_disk_are_no_maps_own_and_still_stop_the_run():
    with Switch(None):
        for kind in (MemoryError(), OSError(28, 'No space left on device')):
            said = []
            try:
                p.attempt('route1', stops(kind), said.append)
            except (MemoryError, OSError):
                pass
            else:
                raise AssertionError('the run must stop')
            assert said == []


def test_the_parent_hands_the_stops_of_its_parts_to_the_list_of_stopped_maps():
    with Switch(None):
        for line in ('field: route1 (1 of 3)', 'STOP route2: ValueError: a named error', 'field memory: route2 100 bytes at most', 'STOP route3: another'):
            p.note(line)
        assert p.STOPS == ['STOP route2: ValueError: a named error', 'STOP route3: another']
        got = []
        p.finish_collecting(lambda mid, text: got.append((mid, text)))
        assert got == [('route2', 'ValueError: a named error'), ('route3', 'another')]
    with Switch(None):
        got = []
        p.finish_collecting(lambda mid, text: got.append(mid))      # no map stopped: nothing handed over
        assert got == []


def test_a_part_run_collects_its_stop_lines_and_a_failed_part_still_stops_the_run():
    say = 'import sys; print("field: a (1 of 1)"); print("STOP a: boom", flush=True); sys.exit(%d)'
    with Switch(None):
        p.run_part([sys.executable, '-c', say % 0], dict(os.environ))
        assert p.STOPS == ['STOP a: boom']
        try:
            p.run_part([sys.executable, '-c', say % 1], dict(os.environ))
        except subprocess.CalledProcessError as failed:
            assert failed.returncode == 1
        else:
            raise AssertionError('a part that exits 1 must stop the run')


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
