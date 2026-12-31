"""par.run_ordered's pool, run the way Setup runs a stage (installer install.rs python_cmd: `python -u -X utf8 -B <script>`), in a process
of its own, the script importing par from tools/letsgo itself and taking the folder off sys.path again before the pool runs (what
import_battle_art.py did, 12-09):
- every unit's result comes back, in order: par keeps its own folder on sys.path while its workers start;
- a unit that raises stops the run with that very exception;
- a worker that dies while units are left stops the run with par.WorkerDied naming its exit code, with small units and with large ones
  queued, and the stage ends;
- the same two with memory=True (run_ordered's memory-gated pool).
CI's Python is 3.12, as Setup's embedded one is (make_payload.py); 3.10's executor can wait for ever on the large-unit case (par.py)."""
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))

SCRIPT = r'''
import os, sys

def length(unit):
    return len(unit[0]) + unit[1]

def die(unit):
    os._exit(3)

def bad(unit):
    if unit[1] == 5:
        raise ValueError('unit 5 is bad')
    return unit[1]

if __name__ == '__main__':
    letsgo = sys.argv[1]
    sys.path.insert(0, letsgo)
    try:
        import par
    finally:
        sys.path.remove(letsgo)
    case, size = sys.argv[2], int(sys.argv[3])
    gated = len(sys.argv) > 4 and sys.argv[4] == 'gated'    # memory=True: the units handed out one by one as MemoryGate lets them start
    units = [('x' * size, i) for i in range(24)]
    try:
        got = par.run_ordered({'whole': length, 'die': die, 'bad': bad}[case], units, 3, memory=gated)
    except par.WorkerDied as e:
        print('WORKER DIED:', e, flush=True)
        sys.exit(7)
    except ValueError as e:
        print('VALUE ERROR:', e, flush=True)
        sys.exit(8)
    print('RESULTS', got == [size + i for i in range(24)], flush=True)
'''


def run(case, size, gated=False):
    with tempfile.TemporaryDirectory() as d:
        script = os.path.join(d, 'stage.py')
        with open(script, 'w', encoding='utf-8') as f:
            f.write(SCRIPT)
        env = dict(os.environ)
        env.pop('FR3D_IMPORT_WORKERS', None)
        return subprocess.run([sys.executable, '-u', '-X', 'utf8', '-B', script, HERE, case, str(size)] + (['gated'] if gated else []), cwd=d, env=env,
                              capture_output=True, text=True)


class RunOrdered(unittest.TestCase):
    def test_the_folder_taken_off_before_the_pool_still_gives_every_result(self):
        for size in (10, 4_000_000):
            r = run('whole', size)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            self.assertIn('RESULTS True', r.stdout)
            self.assertNotIn("No module named 'par'", r.stderr)

    def test_a_unit_that_raises_stops_the_run_with_its_own_error(self):
        r = run('bad', 10)
        self.assertEqual(r.returncode, 8, r.stdout + r.stderr)
        self.assertIn('VALUE ERROR: unit 5 is bad', r.stdout)

    def test_a_worker_that_dies_stops_the_run_by_name(self):
        for size in (10, 4_000_000):
            if size > 10 and sys.version_info < (3, 12):
                continue    # Python 3.10's executor waits for ever on a large queued unit (par.py); Setup embeds 3.12 and CI runs 3.12
            r = run('die', size)
            self.assertEqual(r.returncode, 7, r.stdout + r.stderr)
            self.assertIn('WORKER DIED: a worker process of the pool ended with units left (pid ', r.stdout)
            self.assertIn('exit code 3', r.stdout)

    def test_the_memory_gated_pool_gives_every_result_and_names_a_dead_worker_the_same_way(self):
        r = run('whole', 10, gated=True)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn('RESULTS True', r.stdout)
        self.assertNotIn("No module named 'par'", r.stderr)
        r = run('die', 10, gated=True)
        self.assertEqual(r.returncode, 7, r.stdout + r.stderr)
        self.assertIn('WORKER DIED: a worker process of the pool ended with units left (pid ', r.stdout)
        self.assertIn('exit code 3', r.stdout)


if __name__ == '__main__':
    unittest.main()


def test_a_unit_of_the_world_is_reserved_its_own_peak_on_a_first_install():
    """Every running unit was reserved the largest peak seen (1.9 GB) where half of them hold under 1.25 GB, so fewer ran than memory held."""
    import par
    gate = par.MemoryGate('world')
    small = gate.figure_for('world:gogo_play01')
    # (its own figure, under a large unit's: 2.3.0's Setup measured it at 1.62e9, no longer under 1.0e9)
    assert small and small < gate.figure_for('world:altering_cave') and gate.figure_for('world:altering_cave') > 1.6e9


def test_little_physical_memory_free_starts_no_further_unit_though_the_commit_is_large(monkeypatch):
    """BUG-5e1a7c6a: Setup's places ran fifteen workers of 1.2 GB into 31.7 GB of memory, 0.6 GB left free, while the commit (the
    page file adds to it) still said 30: a unit starts only when the physical memory free holds it too."""
    import par

    class Worker:
        def __init__(self, now, peak):
            self.got = (now, peak)

        def read(self):
            return self.got

    for name in ('FR3D_IMPORT_MEMORY', 'FR3D_IMPORT_MEMORY_FILE', 'FR3D_IMPORT_CLAIMS', 'FR3D_IMPORT_BESIDE', 'FR3D_IMPORT_KEEP_FREE_GB',
                 'FR3D_IMPORT_RESERVE_GB', 'FR3D_IMPORT_FIGURE_FILE'):
        monkeypatch.delenv(name, raising=False)
    gb = 1 << 30
    monkeypatch.setattr(par, 'free_commit', lambda: 100 * gb)
    workers = [Worker(gb, gb), Worker(gb, gb)]
    for free, fits in ((gb // 2, False), (40 * gb, True)):
        monkeypatch.setattr(par, 'free_memory', lambda: free)
        gate = par.MemoryGate()
        gate.measure(gb)
        assert gate.may_start(2, workers) is fits, 'one figure for all'
        assert gate.may_start(2, workers, figure=gb, running_figures=[gb, gb]) is fits, 'each unit its own'
        assert gate.may_start(0, workers), 'one unit always runs'
        assert gate.may_start(0, workers, figure=gb, running_figures=[])
    # an idle worker's held memory is not the running units' growth: they have their whole figure still to take
    idle = [Worker(0, 0), Worker(0, 0), Worker(4 * gb, 4 * gb)]
    monkeypatch.setattr(par, 'free_memory', lambda: 2 * gb + gb // 2)
    gate = par.MemoryGate()
    gate.measure(gb)
    assert not gate.may_start(2, idle, figure=gb, running_figures=[gb, gb]), 'two running units of 1 GB and one more do not fit 2.5 GB'


def test_a_full_pc_never_stands_still_one_unit_of_this_importer_always_runs(tmp_path, monkeypatch):
    """BUG-5e1a7c6a: with no physical memory free and another importer's claim open, the first unit starts by the commit's rule alone,
    so Setup on a full PC makes its places one at a time and ends."""
    import par
    gb = 1 << 30
    for name in ('FR3D_IMPORT_MEMORY', 'FR3D_IMPORT_MEMORY_FILE', 'FR3D_IMPORT_BESIDE', 'FR3D_IMPORT_KEEP_FREE_GB', 'FR3D_IMPORT_RESERVE_GB', 'FR3D_IMPORT_FIGURE_FILE'):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv('FR3D_IMPORT_CLAIMS', str(tmp_path))
    (tmp_path / ('claim-%d.txt' % os.getppid())).write_text(str(gb))
    monkeypatch.setattr(par, 'free_commit', lambda: 100 * gb)
    monkeypatch.setattr(par, 'free_memory', lambda: gb // 8)
    gate = par.MemoryGate()
    gate.measure(gb)
    assert gate.may_start(0, []), 'the first unit of this importer'
    assert not gate.may_start(1, []), 'and no second one'


def test_the_gate_s_three_figures_come_out_as_given():
    """BUG-5e1a7c6a: Setup's log held seconds only, so nobody could say how many places waited or how low the memory fell."""
    import par
    gb = 1 << 30
    figures = par.GateFigures()
    figures.refused(3, 10.0)
    figures.refused(3, 11.0)
    figures.started(3, 17.0)
    figures.started(4, 17.0)
    figures.refused(5, 20.0)
    figures.started(5, 22.0)
    for free in (8 * gb, 0, gb + gb // 2, 3 * gb):
        figures.free(free)
    figures.own = 2 * gb
    assert figures.said(0) == ('; 2 units waited at the gate, longest 7 s; lowest physical memory free 1.5 GB (the gate\'s floor 0.0 GB); '
                               'most one unit held 2.0 GB')
    assert 'lowest physical memory free not read' in par.GateFigures().said(0)


def test_a_small_unit_starts_while_a_large_one_waits_and_the_large_one_is_not_starved():
    """BUG-5e1a7c6a: the gate asked for the next unit only, so one large place held back every small one behind it (831 s on his install)."""
    import par
    figures = {0: 9, **{i: 1 for i in range(1, 30)}}
    queued, refused, taken = par.Queue(30), [], []

    def asks(i):
        return figures[i] <= 2 or (room[0] >= 9)
    room = [2]
    for _ in range(par.PASSED_OVER + 3):
        i = queued.take(figures.get, asks, refused.append)
        if i is not None:
            taken.append(i)
    assert taken == list(range(1, par.PASSED_OVER + 1)), 'small ones pass it, then it alone is asked'
    assert set(refused) == {0}
    room[0] = 9
    assert queued.take(figures.get, asks, refused.append) == 0
    assert queued.take(figures.get, asks, refused.append) == par.PASSED_OVER + 1


def test_a_refused_figure_is_not_asked_again_and_a_figure_not_known_stops_the_queue():
    import par
    asked = []
    queued = par.Queue(4)
    assert queued.take({0: 5, 1: 6, 2: 5, 3: 2}.get, lambda i: asked.append(i) or False, lambda i: None) is None
    assert asked == [0, 3]
    asked.clear()
    assert par.Queue(4).take(lambda i: None, lambda i: asked.append(i) or False, lambda i: None) is None
    assert asked == [0]


def test_a_unit_s_figure_is_its_own_and_is_read_back(tmp_path, monkeypatch):
    """BUG-5e1a7c6a: a small place after a large one in one worker was kept at the large one's figure."""
    import par
    monkeypatch.setenv('FR3D_IMPORT_FIGURE_FILE', str(tmp_path / 'figure.txt'))
    gate = par.MemoryGate('test')
    gate.measure(4 << 30, unit='world:small', own=1 << 30)
    again = par.MemoryGate('test')
    assert again.figure_for('world:small') == int((1 << 30) * par.MARGIN)
    assert again.kept == 4 << 30, 'the largest a worker held still starts a unit with no figure'


def test_the_kept_figures_stand_in_the_install_s_setup_cache(tmp_path):
    """BUG-5e1a7c6a: they were written into Setup's temporary assets folder, so every update started with none."""
    import import_all
    romfs = tmp_path / 'game' / '.setup-cache' / 'letsgo-romfs' / 'romfs'
    romfs.mkdir(parents=True)
    kept = import_all.figure_file('import_letsgo_world.py', [str(romfs), str(tmp_path / 'temp' / 'assets')])
    assert kept == os.path.join(str(tmp_path), 'game', '.setup-cache', 'memory', '.import-memory-import_letsgo_world.txt')
    assert os.path.isdir(os.path.dirname(kept))
    elsewhere = import_all.figure_file('import_letsgo_world.py', [str(tmp_path / 'romfs'), str(tmp_path / 'assets')])
    assert elsewhere == os.path.join(str(tmp_path / 'assets'), '.import-memory-import_letsgo_world.txt')


def test_a_unit_s_own_peak_is_not_carried_over_from_the_unit_ahead_of_it(monkeypatch):
    """BUG-5e1a7c6a: a worker's peak counter is its life's, so a small place after a large one was said to hold the large one's memory."""
    import par
    gb = 1 << 30
    reads = []

    class Memory:
        def __init__(self, pid):
            pass

        def read(self):
            return reads[0] if len(reads) == 1 else reads.pop(0)

        def close(self):
            pass

    monkeypatch.setattr(par, 'ProcessMemory', Memory)
    monkeypatch.setattr(par, 'SAMPLE_EVERY', 60)
    reads[:] = [(gb, 4 * gb), (gb + gb // 2, 4 * gb)]      # the unit ahead held 4 GB; this one stays under it
    assert par._measured(len, [1, 2]) == (2, 4 * gb, gb + gb // 2)
    reads[:] = [(gb, 4 * gb), (2 * gb, 5 * gb)]      # this unit raises the counter: the new figure is its own
    assert par._measured(len, [1]) == (1, 5 * gb, 5 * gb)


def test_a_gated_pass_says_its_figures_in_its_timing_line(capsys):
    """BUG-5e1a7c6a: Setup keeps a line with ' timing: ' in its log."""
    import par
    assert par.run_ordered(len, [[1], [2, 3], []], n=2, memory=True) == [1, 2, 0]
    [line] = [l for l in capsys.readouterr().out.splitlines() if ' timing: ' in l]
    assert 'units waited at the gate, longest ' in line and 'lowest physical memory free ' in line and 'most one unit held ' in line



def test_a_refused_start_says_the_physical_memory_it_waits_for(monkeypatch):
    """Owner 12-31 "Yes": Setup goes first. The developer's check leaves free what the refused unit and the running ones may still take."""
    import par
    monkeypatch.delenv('FR3D_IMPORT_CLAIMS', raising=False)
    monkeypatch.delenv('FR3D_IMPORT_KEEP_FREE_GB', raising=False)
    gb = 1 << 30

    class Worker:
        def read(self):
            return gb, gb

    gate = par.MemoryGate()
    assert not gate.may_start(1, [Worker()], free=gb, figure=3 * gb, running_figures=[2 * gb])
    assert gate.needs == 4 * gb, 'the running unit may still take 1 GB, the new one 3'
    assert gate.may_start(1, [Worker()], free=9 * gb, figure=3 * gb, running_figures=[2 * gb])
    assert gate.needs is None


def test_the_wait_file_stands_while_a_unit_waits_and_goes_at_the_end(tmp_path):
    import par
    said = par.SetupWait(str(tmp_path))
    file = tmp_path / ('gate-wait-%d.txt' % os.getpid())
    said.say(None)
    assert not file.exists()
    said.say(5 << 30)
    need, since = file.read_text().split()
    assert int(need) == 5 << 30 and int(since) > 0
    said.say(6 << 30)
    assert file.read_text().split() == [str(6 << 30), since], 'one wait, one start time'
    said.say(None)
    assert not file.exists() and not list(tmp_path.iterdir())
    par.SetupWait('').say(1)      # no folder named: nothing is written
    assert not list(tmp_path.iterdir())


def test_a_pass_that_waits_for_memory_writes_the_file_and_leaves_none(tmp_path, monkeypatch):
    import par
    monkeypatch.setenv(par.WAIT_ENV, str(tmp_path))
    said = []
    real = par.SetupWait.say
    monkeypatch.setattr(par.SetupWait, 'say', lambda self, need: (real(self, need), said.append((need, list(tmp_path.glob('gate-wait-*.txt')))))[0])
    asked = []

    def may_start(self, running, workers, **kw):
        asked.append(running)
        self.needs = None
        if running and len(asked) < 4:
            self.needs = 7 << 30
            return False
        return True

    monkeypatch.setattr(par.MemoryGate, 'may_start', may_start)
    assert par.run_ordered(len, [[1], [2, 3], [4]], n=2, memory=True) == [1, 2, 1]
    assert any(need == 7 << 30 and files for need, files in said), said
    assert not list(tmp_path.glob('gate-wait-*'))


def test_the_import_names_the_wait_folder_beside_the_kept_figures(tmp_path, monkeypatch):
    import import_all, par
    monkeypatch.setenv(par.WAIT_ENV, '')
    romfs = tmp_path / 'game' / '.setup-cache' / 'letsgo-romfs' / 'romfs'
    romfs.mkdir(parents=True)
    import_all.wait_folder([str(romfs)])
    assert os.environ[par.WAIT_ENV] == os.path.join(str(tmp_path), 'game', '.setup-cache', 'memory')


def test_diamonds_importer_names_the_same_wait_folder(tmp_path, monkeypatch):
    """Owner 12-31 "Yes": an install with Diamond's files is covered too; its models go into the install's assets, or beside into .setup-cache."""
    import bdsp_import, par
    install = tmp_path / 'game'
    monkeypatch.setenv(par.WAIT_ENV, '')
    bdsp_import.wait_beside(str(install / 'assets'))
    assert os.environ[par.WAIT_ENV] == '', 'no .setup-cache: nothing is named'
    (install / '.setup-cache').mkdir(parents=True)
    for assets in (install / 'assets', install / '.setup-cache' / 'bdsp-made' / 'assets'):
        monkeypatch.setenv(par.WAIT_ENV, '')
        bdsp_import.wait_beside(str(assets))
        assert os.environ[par.WAIT_ENV] == str(install / '.setup-cache' / 'memory')
