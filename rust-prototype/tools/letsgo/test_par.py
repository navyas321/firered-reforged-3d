"""par.run_ordered's pool, run the way Setup runs a stage (installer install.rs python_cmd: `python -u -X utf8 -B <script>`, the script
importing par from tools/letsgo itself), in a process of its own as Setup's stage is:
- a script that puts tools/letsgo on sys.path, imports par and takes the folder off again before the pool runs (what
  import_battle_art.py did, 12-09) still gets every unit's result: par keeps its own folder on sys.path while its workers start;
- a worker that dies while units are left, with a large unit in the pool's queue (the case where Python's executor alone waited for
  ever at no CPU), stops the run with par.WorkerDied naming the process and its exit code, and the script ends.
No time limit: a regression waits, as the stage did, and the run's own limit names it."""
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

if __name__ == '__main__':
    letsgo = sys.argv[1]
    sys.path.insert(0, letsgo)
    try:
        import par
    finally:
        sys.path.remove(letsgo)
    big = 'x' * 4_000_000
    units = [(big, i) for i in range(24)]
    func = length if sys.argv[2] == 'whole' else die
    try:
        got = par.run_ordered(func, units, 3)
    except par.WorkerDied as e:
        print('WORKER DIED:', e, flush=True)
        sys.exit(7)
    print('RESULTS', got == [4_000_000 + i for i in range(24)], flush=True)
'''


def run(case):
    with tempfile.TemporaryDirectory() as d:
        script = os.path.join(d, 'stage.py')
        with open(script, 'w', encoding='utf-8') as f:
            f.write(SCRIPT)
        env = dict(os.environ)
        env.pop('FR3D_IMPORT_WORKERS', None)
        return subprocess.run([sys.executable, '-u', '-X', 'utf8', '-B', script, HERE, case], cwd=d, env=env,
                              capture_output=True, text=True)


class RunOrdered(unittest.TestCase):
    def test_the_folder_taken_off_before_the_pool_still_gives_every_result(self):
        r = run('whole')
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn('RESULTS True', r.stdout)
        self.assertNotIn("No module named 'par'", r.stderr)

    def test_a_worker_that_dies_stops_the_run_by_name(self):
        r = run('die')
        self.assertEqual(r.returncode, 7, r.stdout + r.stderr)
        self.assertIn('WORKER DIED: a worker process of the pool ended with units left (pid ', r.stdout)
        self.assertIn('exit code 3', r.stdout)


if __name__ == '__main__':
    unittest.main()
