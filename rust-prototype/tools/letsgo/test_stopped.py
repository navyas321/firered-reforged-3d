"""stop-named-not-fatal: a map whose own rule raises stops only itself (stopped.py). Made-up folders, no game files.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_stopped.py"""
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glb_stage  # noqa: E402
import par  # noqa: E402
import stopped  # noqa: E402

MAPS = ('alpha', 'beta', 'gamma')


def step(unit):
    """A made-up step: writes the map's file in two stages (as the steps do: a new file put in the old one's place) and raises for beta between them."""
    out, mid = unit[0], unit[1]
    path = os.path.join(out, mid + '_0.glb')
    glb_stage.put(path, b'stage one of ' + mid.encode())
    open(os.path.join(out, mid + '_extra.glb'), 'w').write('made')
    if mid == 'beta':
        raise ValueError('a crown without its trunk')
    glb_stage.put(path, b'whole ' + mid.encode())
    return mid, ['said ' + mid]


def folder():
    out = tempfile.mkdtemp()
    for m in MAPS:
        open(os.path.join(out, m + '_0.glb'), 'w').write('before ' + m)
    return out


def run(guard, out):
    stopped.STOPPED.clear()
    return par.run_ordered(guard, [(out, m) for m in MAPS], n=1)


def test_1_one_map_of_three_raises_the_others_are_whole_and_it_has_the_earlier_files():
    out = folder()
    got = run(stopped.Guard('wet rules', step), out)
    assert [type(g).__name__ for g in got] == ['tuple', 'Stopped', 'tuple']
    read = lambda m: open(os.path.join(out, m + '_0.glb')).read()
    assert (read('alpha'), read('gamma')) == ('whole alpha', 'whole gamma')
    assert read('beta') == 'before beta', 'the earlier step\'s file is back'
    assert not os.path.exists(os.path.join(out, 'beta_extra.glb')), 'a file the stopped step made is gone'
    assert os.path.exists(os.path.join(out, 'alpha_extra.glb'))
    assert not os.path.exists(os.path.join(out, stopped.KEEP, 'wet_rules-beta')), 'no copy is left'


def test_2_the_others_equal_a_run_without_it():
    a, b = folder(), folder()
    run(stopped.Guard('wet rules', step), a)
    stopped.STOPPED.clear()
    par.run_ordered(stopped.Guard('wet rules', step), [(b, m) for m in ('alpha', 'gamma')], n=1)
    for m in ('alpha', 'gamma'):
        assert open(os.path.join(a, m + '_0.glb')).read() == open(os.path.join(b, m + '_0.glb')).read()


def test_3_the_parent_names_the_map_the_step_and_the_error_and_the_exit_is_3():
    out = folder()
    lines = []
    for r in run(stopped.Guard('wet rules', step), out):
        stopped.note(r)
    assert stopped.report(lines.append) == 1
    assert lines[0] == 'STOPPED MAP beta: step wet rules: ValueError: a crown without its trunk'
    assert 'beta' in lines[1]
    assert stopped.exit_code() == stopped.EXIT_STOPPED == 3
    stopped.STOPPED.clear()
    assert stopped.exit_code() == 0


def test_4_a_failure_that_is_no_maps_own_still_stops_the_run():
    out = folder()

    def full(unit):
        raise OSError(28, 'No space left on device')

    try:
        run(stopped.Guard('walls', full), out)
    except OSError:
        pass
    else:
        raise AssertionError('a full disk must stop the run')


def test_5_a_step_that_writes_nothing_before_it_can_raise_copies_nothing():
    out = folder()
    got = run(stopped.Guard('borders', step, whole=False), out)
    assert isinstance(got[1], stopped.Stopped)
    assert not os.path.exists(os.path.join(out, stopped.KEEP))


def test_6_the_files_put_back_are_not_copied_a_link_holds_them():
    out = folder()
    seen = []

    def look(unit):
        seen.append(os.stat(os.path.join(unit[0], unit[1] + '_0.glb')).st_nlink)
        return unit[1], []

    with stopped.keeping(out):
        par.run_ordered(stopped.Guard('wet rules', look), [(out, 'alpha')], n=1)
    assert seen == [2], 'the file has a second name (a hard link), no second copy of its bytes'
    assert not os.path.exists(os.path.join(out, stopped.KEEP))


def test_7_a_step_that_writes_a_file_in_place_cannot_be_put_back_so_the_run_stops():
    out = folder()

    def in_place(unit):
        open(os.path.join(unit[0], unit[1] + '_0.glb'), 'w').write('half')
        raise ValueError('late')

    try:
        run(stopped.Guard('wet rules', in_place), out)
    except RuntimeError as e:
        assert 'in place' in str(e)
    else:
        raise AssertionError('a map left half written must not be reported as put back')
