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
    assert small and small < 1.0e9 and gate.figure_for('world:altering_cave') > 1.6e9
