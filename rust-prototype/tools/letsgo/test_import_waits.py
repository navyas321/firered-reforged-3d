"""Waits of the importers that must end (import-waits): each test makes REAL processes and runs the step under a time limit in a child process of its own,
so a wait without an end fails the test instead of hanging the suite.
usage: python -I -m pytest -q test_import_waits.py"""
import os
import subprocess
import sys
import tempfile
import textwrap

HERE = os.path.dirname(os.path.abspath(__file__))
LIMIT = 120      # a hang runs to this and fails; a busy PC (spawned workers importing gf2glb) took 33 s of the old 30 s, so the headroom is large


def run_limited(body):
    """`body` run as a script (with this folder on the path) in a child process; (exit code, output), or (None, output) when it was still going after LIMIT s."""
    code = 'import sys; sys.path.insert(0, %r)\n' % HERE + textwrap.dedent(body)
    path = os.path.join(tempfile.mkdtemp(prefix='waits-'), 'child.py')      # (a file: a spawned pool worker imports the script's own module by its path)
    with open(path, 'w', encoding='utf-8') as f:
        f.write(code)
    proc = subprocess.Popen([sys.executable, '-I', '-u', path], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    try:
        out, _ = proc.communicate(timeout=LIMIT)
        return proc.returncode, out
    except subprocess.TimeoutExpired:
        subprocess.run(['taskkill', '/PID', str(proc.pid), '/T', '/F'], capture_output=True) if os.name == 'nt' else proc.kill()
        out, _ = proc.communicate()
        return None, out


def test_a_part_that_ended_leaves_no_wait_on_a_helper_that_holds_its_pipe():
    # the part prints, starts a helper that keeps the part's output open until a release file exists, and ends at once: run_part must end with the part. The
    # property is an event, not a clock: the helper is never released before run_part returns, so a run_part that waited for the helper never returns and the
    # child hits LIMIT (a hang); a busy PC only makes it slower, never wrong. (It was a 40 s sleep against a 30 s limit: 33 s on a busy PC, 12-21.)
    code, out = run_limited('''
        import os, subprocess, sys, tempfile
        os.environ['FR3D_FIELD_COLLECT'] = '1'
        import field_parts
        release = os.path.join(tempfile.mkdtemp(prefix='release-'), 'release')
        helper = "import os, sys, time; t = time.time()\\nwhile not os.path.exists(%r) and time.time() - t < 120: time.sleep(0.05)" % release
        part = "import subprocess, sys; subprocess.Popen([sys.executable, '-c', %r], stdout=sys.stdout); print('part says hi', flush=True)" % helper
        field_parts.run_part([sys.executable, '-c', part], dict(os.environ))
        print('ENDED helper_released=%s' % os.path.exists(release))
        open(release, 'w').close()      # the helper (if the part's end left it) can end now
    ''')
    assert code == 0 and 'ENDED helper_released=False' in out and 'part says hi' in out, (code, out)


def test_a_worker_that_dies_ends_the_run_with_workerdied_and_a_stage_that_fails_ends_its_waiters():
    for gated in (False, True):
        code, out = run_limited('''
            import os, sys, time
            import par
            def unit(n):
                if n == 2:
                    os._exit(3)
                time.sleep(1)
                return n
            if __name__ == "__main__":
                try:
                    par.run_ordered(unit, list(range(6)), 3, memory=%r)
                except par.WorkerDied as e:
                    print("WORKERDIED")
        ''' % gated)
        assert code == 0 and 'WORKERDIED' in out, (gated, code, out)


def test_a_worker_that_starts_helpers_ends_with_its_unit_where_a_pool_is_asked_for():
    # gf2glb's crown helpers asked for inside a pool worker (FR3D_CROWN_OWNERS and FR3D_CROWN_WORKERS set) are not started: the worker ends at once
    code, out = run_limited('''
        import os
        os.environ['FR3D_CROWN_WORKERS'] = '2'
        os.environ['FR3D_CROWN_OWNERS'] = os.path.join(os.getcwd(), 'x')
        import par

        def unit(n):
            import gf2glb
            return gf2glb._prefetch_pool() is None
        if __name__ == "__main__":
            print("RESULT", par.run_ordered(unit, [1, 2], 2))
    ''')
    assert code == 0 and 'RESULT [True, True]' in out, (code, out)
