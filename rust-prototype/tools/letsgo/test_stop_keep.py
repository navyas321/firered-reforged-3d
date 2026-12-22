"""stop-keep-race: the folder of the copies a guarded step may put back is shared by every map's unit. A unit that ends took it away while another was making its own
folder in it, and Windows answered "access denied": the guard itself stopped an import at the end of its water pass. No unit takes the shared folder away: the parent
makes it for the pass and takes it away after. Made-up files."""
import os
import shutil
import sys
import tempfile
import threading

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stopped  # noqa: E402


def folder(maps):
    out = tempfile.mkdtemp()
    for m in maps:
        with open(os.path.join(out, m + '_0.glb'), 'w') as f:
            f.write('before ' + m)
    return out


def nothing(unit):
    return unit[1], []


def raises(unit):
    os.remove(os.path.join(unit[0], unit[1] + '_0.glb'))
    with open(os.path.join(unit[0], unit[1] + '_0.glb'), 'w') as f:
        f.write('half')
    raise ValueError('a crown without its trunk')


def test_many_units_that_start_and_end_at_once_are_never_stopped_by_the_guard():
    maps = ['map%02d' % k for k in range(24)]
    out = folder(maps)
    guard = stopped.Guard('wet rules', nothing)
    failed = []

    def worker(m):
        for _ in range(150):
            try:
                guard((out, m))
            except OSError as e:
                failed.append('%s: %s' % (m, e))
                return

    threads = [threading.Thread(target=worker, args=(m,)) for m in maps]
    with stopped.keeping(out):
        for t in threads:
            t.start()
        for t in threads:
            t.join()
    assert failed == []
    assert not os.path.exists(os.path.join(out, stopped.KEEP)), 'the parent takes the folder away after the last unit'


def test_a_unit_leaves_the_shared_folder_and_the_parent_takes_it_away_also_on_a_stop():
    out = folder(['alpha'])
    try:
        with stopped.keeping(out):
            stopped.Guard('wet rules', nothing)((out, 'alpha'))
            assert os.path.isdir(os.path.join(out, stopped.KEEP)), 'no unit takes the shared folder away'
            raise KeyboardInterrupt
    except KeyboardInterrupt:
        pass
    assert not os.path.exists(os.path.join(out, stopped.KEEP))


def test_a_unit_runs_when_the_parents_folder_is_gone():
    out = folder(['alpha'])
    with stopped.keeping(out):
        shutil.rmtree(os.path.join(out, stopped.KEEP))
        assert stopped.Guard('wet rules', nothing)((out, 'alpha')) == ('alpha', [])


def test_a_unit_whose_folder_cannot_be_made_runs_with_its_copies_elsewhere_and_still_puts_the_files_back():
    out = folder(['alpha'])
    with open(os.path.join(out, stopped.KEEP), 'w') as f:      # a FILE of that name: no folder can ever be made under it
        f.write('x')
    got = stopped.Guard('wet rules', raises)((out, 'alpha'))
    assert isinstance(got, stopped.Stopped)
    with open(os.path.join(out, 'alpha_0.glb')) as f:
        assert f.read() == 'before alpha'


def test_what_an_interrupted_run_left_in_a_units_folder_is_cleared_first():
    out = folder(['alpha'])
    keep = os.path.join(out, stopped.KEEP, 'wet_rules-alpha')
    os.makedirs(keep)
    os.link(os.path.join(out, 'alpha_0.glb'), os.path.join(keep, 'alpha_0.glb'))      # the link a killed unit left
    assert stopped.Guard('wet rules', nothing)((out, 'alpha')) == ('alpha', [])


def test_the_three_passes_that_copy_keep_the_folder_for_the_whole_pass():
    here = os.path.dirname(os.path.abspath(__file__))
    with open(os.path.join(here, 'import_letsgo_field.py'), encoding='utf-8') as f:
        src = f.read()
    with open(os.path.join(here, 'late_bare.py'), encoding='utf-8') as f:
        late = f.read()
    assert src.count('with stopped.keeping(out):') == 4 and late.count('with stopped.keeping(out):') == 1      # the walls, the wet rules, and round all three passes


def test_the_folder_opened_and_closed_many_times_in_a_row_stops_no_pass(monkeypatch):
    # Windows holds a folder just taken away as going away for a moment, and answers "access denied" to whoever makes it again: the next pass of the same run
    out = folder(['alpha'])
    real = os.makedirs
    refused = []

    def going_away(path, *a, **k):
        if os.path.basename(path) == stopped.KEEP and len(refused) < 3:
            refused.append(path)
            raise PermissionError(13, 'Access is denied', path)
        return real(path, *a, **k)

    monkeypatch.setattr(os, 'makedirs', going_away)
    for _ in range(50):
        with stopped.keeping(out):
            assert stopped.Guard('wet rules', nothing)((out, 'alpha')) == ('alpha', [])
    assert len(refused) == 3 and not os.path.exists(os.path.join(out, stopped.KEEP))


def test_a_pass_goes_on_when_the_shared_folder_can_never_be_made():
    out = folder(['alpha'])
    with open(os.path.join(out, stopped.KEEP), 'w') as f:
        f.write('x')
    with stopped.keeping(out):
        assert stopped.Guard('wet rules', nothing)((out, 'alpha')) == ('alpha', [])


def test_a_keeping_inside_a_keeping_leaves_the_folder_to_the_outer_one():
    out = folder(['alpha'])
    path = os.path.join(out, stopped.KEEP)
    with stopped.keeping(out):
        with stopped.keeping(out):
            pass
        assert os.path.isdir(path), 'no moment between two passes of one run in which the folder is being taken away'
    assert not os.path.exists(path)


def test_a_folder_that_is_not_there_gets_no_folder_of_copies():
    out = os.path.join(tempfile.mkdtemp(), 'none')
    with stopped.keeping(out):
        pass
    assert not os.path.exists(out)

