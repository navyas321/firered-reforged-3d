"""temp-leftovers (12-21): the tests and the code they call make temp folders (tempfile.mkdtemp) that nothing removed; 14,058 lay in Temp. conftest.py gives each test
a folder of its own that goes when it ends. These two run in this order."""
import os
import subprocess
import sys
import tempfile

_MADE = []


def test_1_what_a_test_makes_lies_in_a_folder_of_its_own():
    made = tempfile.mkdtemp()
    child = subprocess.run([sys.executable, '-c', 'import tempfile; print(tempfile.mkdtemp())'], capture_output=True, text=True, check=True).stdout.strip()
    open(os.path.join(made, 's.glb'), 'wb').close()
    home = os.path.basename(os.path.dirname(made))
    assert home.startswith('t') and os.path.basename(os.path.dirname(os.path.dirname(made))).startswith('fr3d-tests-'), made
    assert os.path.dirname(child) == os.path.dirname(made), 'a process the test starts makes its folders there too: ' + child
    _MADE.extend([made, child])


def test_2_and_they_are_gone_when_it_has_ended():
    assert _MADE, 'run after test_1'
    assert [p for p in _MADE if os.path.exists(p)] == []


def test_3_pytests_own_tmp_path(tmp_path):
    (tmp_path / 's.glb').write_bytes(b'')


def test_4_still_works_in_the_next_test(tmp_path):
    """pytest makes its own temp root the first time a test asks for tmp_path: it must not lie in that test's folder."""
    assert tmp_path.is_dir()


TOOLS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def child_run(folder, base):
    """A made-up test file that leaves a mkdtemp behind and fails, run as its own pytest with `base` for temp."""
    with open(os.path.join(folder, 'conftest.py'), 'w') as fh:
        fh.write('import sys\nsys.path.insert(0, %r)\nfrom temp_folders import _temp_of_its_own, pytest_configure, pytest_unconfigure\n' % TOOLS)
    with open(os.path.join(folder, 'test_leaves.py'), 'w') as fh:
        fh.write('import tempfile\nMODULE = tempfile.mkdtemp()\n\n\ndef test_leaves_and_fails():\n    open(tempfile.mkdtemp() + "/walk0.png", "wb").close()\n    assert False\n')
    env = dict(os.environ, TMP=base, TEMP=base, TMPDIR=base)
    env.pop('PYTEST_DEBUG_TEMPROOT', None)
    got = subprocess.run([sys.executable, '-B', '-m', 'pytest', '-q', '-p', 'no:cacheprovider', 'test_leaves.py'], cwd=folder, env=env, capture_output=True, text=True)
    assert got.returncode == 1 and '1 failed' in got.stdout, got.stdout + got.stderr


def test_5_a_failing_run_with_a_bare_mkdtemp_leaves_nothing():
    base, folder = tempfile.mkdtemp(), tempfile.mkdtemp()
    child_run(folder, base)
    assert os.listdir(base) == []


def test_6_the_folder_of_a_killed_session_goes_at_the_next_start_and_no_other():
    base, folder = tempfile.mkdtemp(), tempfile.mkdtemp()
    ended = subprocess.Popen([sys.executable, '-c', 'pass'])
    ended.wait()
    kept = ['fr3d-tests-%d' % os.getpid(), 'tmpabcdefgh', 'fr3d-tests-words']
    gone = ['fr3d-tests-%d' % ended.pid, 'fr3d-run-fixer9-1224040000-%d' % ended.pid]       # the second: tools/run-watch.sh's own
    for name in kept + gone:
        os.makedirs(os.path.join(base, name, 'x'))
    child_run(folder, base)
    assert sorted(os.listdir(base)) == sorted(kept)


def test_7_the_games_walk_and_stair_files_leave_no_folder_of_pictures():
    import harbour_rules
    here = tempfile.gettempdir()
    before = set(os.listdir(here))
    out = tempfile.mkdtemp()
    harbour_rules.write_walk(os.path.join(out, 'w.glb'), [((0, 0), 'm')], {}, [], [[0.0] * 8], 1)
    harbour_rules.write_stairs(os.path.join(out, 's.glb'), [((0, 0, 1, 1, 0.0), 'm')], [], {})
    assert set(os.listdir(here)) - before == {os.path.basename(out)}


def test_8_pytest_keeps_the_tmp_path_of_one_failed_run(request):
    assert str(request.config.getini('tmp_path_retention_count')) == '1'
    assert request.config.getini('tmp_path_retention_policy') == 'failed'
