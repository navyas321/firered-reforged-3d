"""Tests of tools/pc_lock.py (the machine lock, LG-19) with no game and no cargo. Plain asserts, exit code 1 on a failure.

    python -I tools/test_pc_lock.py

Real processes take the lock through a temporary file (FR3D_PC_LOCK): two starters (one wins, the other waits and then
enters), a dead holder dropped, a reused process id dropped, heavy and build side by side, two heavy not, the timeout,
the file never torn, a child of a holder sharing its slot. Not part of Setup's payload (it is not in tools/letsgo).
"""
import io
import json
import os
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import pc_lock  # noqa: E402

TMP = tempfile.mkdtemp(prefix='fr3d-pc-lock-py-')
LOCK = os.path.join(TMP, 'pc-heavy.lock')
os.environ['FR3D_PC_LOCK'] = LOCK
os.environ.pop('GITHUB_ACTIONS', None)
os.environ.pop('FR3D_PC_LOCK_HELD', None)
# These checks were written for one build slot; the two-slot rules are tested in test-pc-lock.ps1.
os.environ['FR3D_BUILD_SLOTS'] = '1'
os.environ.pop('CARGO_TARGET_DIR', None)
os.environ.pop('TGT', None)
failed = []
# What the lock says when a holder keeps it out. Not the word 'waiting' alone: a take that a full PC made last a second or more says
# 'took the slot after waiting N s' with no holder at all.
HELD_UP = 'waiting for the'
kids = []


def check(name, ok, detail=''):
    print(('PASS  ' if ok else 'FAIL  ') + name, detail)
    if not ok:
        failed.append(name)


def clear():
    try:
        os.remove(LOCK)
    except OSError:
        pass


def entries():
    fd = pc_lock._open_file(LOCK)
    try:
        os.lseek(fd, 0, 0)
        raw = b''
        while True:
            b = os.read(fd, 65536)
            if not b:
                break
            raw += b
    finally:
        os.close(fd)
    text = raw.decode('utf-8')
    return text, (json.loads(text)['entries'] if text.strip() else [])


CHILD = r'''
import os, sys, time
sys.path.insert(0, sys.argv[1])
from pc_lock import pc_lock
slot, hold, tag, log, rounds, pause = sys.argv[2], float(sys.argv[3]), sys.argv[4], sys.argv[5], int(sys.argv[6]), float(sys.argv[7])
for _ in range(rounds):
    with pc_lock(slot, tag, poll=0.03):
        open(log + '.' + tag, 'a').write('in %d\n' % time.time_ns())
        time.sleep(hold)
        while tag in ('a', 'c') and not os.path.exists(log + '.free.' + tag):      # these two hold until they are told to let go
            time.sleep(0.03)
        open(log + '.' + tag, 'a').write('out %d\n' % time.time_ns())
    time.sleep(pause)
'''
CHILD_PATH = os.path.join(TMP, 'child.py')
open(CHILD_PATH, 'w').write(CHILD)
LOG = os.path.join(TMP, 'log')


# Nothing here is judged by a clock: a full PC starts a process late. A holder lets go when it is told to, and a waiter is one that SAID it waits.
def free(tag):
    open(LOG + '.free.' + tag, 'w').close()


def start(slot, hold, tag, rounds=1, pause=0.0, err=None):
    p = subprocess.Popen([sys.executable, '-I', CHILD_PATH, HERE, slot, str(hold), tag, LOG, str(rounds), str(pause)], stderr=err)
    kids.append(p)
    return p


def wait_for(tag, what, seconds=600):
    path = LOG + '.' + tag
    end = time.time() + seconds
    while time.time() < end:
        if os.path.exists(path) and any(l.startswith(what + ' ') for l in open(path)):
            return True
        time.sleep(0.03)
    return False


def said_it_waits(path, seconds=600):
    end = time.time() + seconds
    while time.time() < end:
        if 'waiting for the' in open(path).read():
            return True
        time.sleep(0.03)
    return False


def ticks(tag, what, index=0):
    return [int(l.split()[1]) for l in open(LOG + '.' + tag) if l.startswith(what + ' ')][index]


def main():
    # Two starters: one wins, the other waits and enters after the first let go.
    clear()
    a = start('heavy', 0, 'a')
    check('starter A got heavy', wait_for('a', 'in'))
    with open(LOG + '.b.err', 'w') as err:
        b = start('heavy', 0.2, 'b', err=err)
    check('the second starter waits while the first holds', said_it_waits(LOG + '.b.err') and not os.path.exists(LOG + '.b'))
    free('a')
    a.wait(600)
    check('the second starter enters after the first left', wait_for('b', 'out'))
    check('B entered after A let go', ticks('b', 'in') >= ticks('a', 'out'))
    b.wait(600)
    check('no holder left in the file', entries()[1] == [])

    # A dead holder is dropped; a process id that is running but is another process is dropped.
    clear()
    dead = subprocess.Popen([sys.executable, '-I', '-c', 'pass'])
    started = pc_lock.process_start(dead.pid)
    dead.wait()
    json.dump({'entries': [{'slot': 'heavy', 'pid': dead.pid, 'job': 'a dead job', 'started': started or 'unknown', 'taken': started}]}, open(LOCK, 'w'))
    said_of = io.StringIO()
    h = pc_lock.enter('heavy', 'after the dead one', timeout_minutes=10, poll=0.03, out=said_of)
    check('a dead holder frees the slot at once', h.owned and HELD_UP not in said_of.getvalue())
    text, es = entries()
    check('the dead holder is gone from the file', 'a dead job' not in text and [e['job'] for e in es] == ['after the dead one'])
    pc_lock.exit_lock(h)
    check('exit leaves no entry', entries()[1] == [])
    sleeper = subprocess.Popen([sys.executable, '-I', '-c', 'import time; time.sleep(120)'])
    kids.append(sleeper)
    real = pc_lock.process_start(sleeper.pid)
    json.dump({'entries': [{'slot': 'heavy', 'pid': sleeper.pid, 'job': 'stale-4711', 'started': '2001-01-01T00:00:00.000Z', 'taken': ''}]}, open(LOCK, 'w'))
    h = pc_lock.enter('heavy', 'after the reused id', timeout_minutes=0.2, poll=0.03)
    check('an id that now belongs to another process is dropped', h.owned and 'stale-4711' not in entries()[0])
    pc_lock.exit_lock(h)
    json.dump({'entries': [{'slot': 'heavy', 'pid': sleeper.pid, 'job': 'the real holder', 'started': real, 'taken': ''}]}, open(LOCK, 'w'))
    try:
        pc_lock.enter('heavy', 'waiting', timeout_minutes=0.03, poll=0.03, out=open(os.devnull, 'w'))
        said = ''
    except TimeoutError as e:
        said = str(e)
    check('a live holder keeps the slot; the wait times out saying who holds it', 'still held by pid %d' % sleeper.pid in said, said)
    sleeper.kill()
    clear()

    # The build slot count: 2 by default; 1 to 8 as written; anything else (a superscript two, a minus, a decimal) is 2.
    wanted = {'1': 1, '3': 3, '8': 8, '0': 2, '9': 2, 'x': 2, '': 2, ' 4 ': 4, '-1': 2, '2.5': 2, '\u00b2': 2, '\u0662': 2}
    bad = [t for t, n in wanted.items() if pc_lock.slot_count('build', t) != n]
    check('FR3D_BUILD_SLOTS values give the right build slot count (a bad value is 2, never a crash)', not bad, str(bad))
    check('the heavy slot is always one', pc_lock.slot_count('heavy', '5') == 1)

    # Heavy and build side by side; two heavy not; the timeout.
    a = start('heavy', 0, 'c')
    check('a holder took heavy', wait_for('c', 'in'))
    said_of = io.StringIO()
    hb = pc_lock.enter('build', 'a compile', timeout_minutes=10, poll=0.03, out=said_of)
    check('a build starts beside a heavy job', hb.owned and HELD_UP not in said_of.getvalue())
    check('the file holds both slots', sorted(e['slot'] for e in entries()[1]) == ['build', 'heavy'])
    pc_lock.exit_lock(hb)
    try:
        pc_lock.enter('heavy', 'second heavy', timeout_minutes=0.03, poll=0.03, out=open(os.devnull, 'w'))
        said = ''
    except TimeoutError as e:
        said = str(e)
    check('two heavy jobs do not run together: the second times out', 'heavy slot' in said, said)
    free('c')
    a.wait(600)
    clear()

    # The file stays whole and never names two holders of one slot while four processes hammer it.
    four = [start('heavy', 0.05, 'h1', 5, 0.02), start('heavy', 0.05, 'h2', 5, 0.02),
            start('build', 0.05, 'b1', 5, 0.02), start('build', 0.05, 'b2', 5, 0.02)]
    reads = torn = double = 0
    while any(p.poll() is None for p in four):
        reads += 1
        try:
            text, es = entries()
            slots = [e['slot'] for e in es]
            if len(slots) != len(set(slots)):
                double += 1
        except ValueError:
            torn += 1
        time.sleep(0.02)
    check('the lock file was never torn (%d reads)' % reads, torn == 0)
    check('the lock file never named two holders of one slot', double == 0)
    for slot, tags in (('heavy', ('h1', 'h2')), ('build', ('b1', 'b2'))):
        spans = sorted((ticks(t, 'in', i), ticks(t, 'out', i)) for t in tags for i in range(5))
        overlap = sum(1 for i in range(1, len(spans)) if spans[i][0] < spans[i - 1][1])
        check('no two %s turns overlapped (%d turns)' % (slot, len(spans)), overlap == 0 and len(spans) == 10)
    check('the file is whole and empty at the end', entries()[1] == [])

    # A child of a holder shares its slot; the same process shares its own.
    clear()
    parent = pc_lock.enter('heavy', 'the parent', timeout_minutes=0.2, poll=0.03)
    check('the holder tells its children who it is', os.environ.get('FR3D_PC_LOCK_HELD') == str(os.getpid()))
    kid = start('heavy', 0.1, 'kid')
    check('a child of the holder is not made to wait for it', wait_for('kid', 'out', 120))
    check('the child did not take or drop the parent\'s entry', [e['job'] for e in entries()[1]] == ['the parent'])
    kid.wait(600)
    pc_lock.exit_lock(parent)
    check('exit removes it and clears the variable', entries()[1] == [] and 'FR3D_PC_LOCK_HELD' not in os.environ)
    outer = pc_lock.enter('heavy', 'twice', timeout_minutes=0.2, poll=0.03)
    nested = pc_lock.enter('heavy', 'twice, nested', timeout_minutes=0.2, poll=0.03)
    check('the same process taking the slot again shares it', not nested.owned)
    pc_lock.exit_lock(nested)
    check('the nested exit keeps the outer hold', [e['job'] for e in entries()[1]] == ['twice'])
    pc_lock.exit_lock(outer)
    check('and the outer one lets go', entries()[1] == [])

    # CI skips the lock.
    clear()
    os.environ['GITHUB_ACTIONS'] = 'true'
    h = pc_lock.enter('heavy', 'on CI')
    check('CI skips the lock and writes no file', not h.owned and not os.path.exists(LOCK))
    os.environ.pop('GITHUB_ACTIONS')


def import_all_layouts():
    """import_all.py in Setup's layout (no pc_lock.py, no .git: make_payload.py copies neither) does not lock at all;
    in a developer's checkout (both there) it takes the heavy slot. Run with a folder that is not a RomFS, so no importer starts."""
    import shutil
    clear()
    for layout, dev in (('setup', False), ('checkout', True)):
        repo = os.path.join(TMP, layout, 'repo')
        letsgo = os.path.join(repo, 'rust-prototype', 'tools', 'letsgo')
        os.makedirs(letsgo)
        shutil.copy(os.path.join(HERE, 'letsgo', 'import_all.py'), letsgo)
        shutil.copy(os.path.join(HERE, 'letsgo', 'par.py'), letsgo)      # import_all imports it
        if dev:
            os.makedirs(os.path.join(repo, '.git'))
            shutil.copy(os.path.join(HERE, 'pc_lock.py'), os.path.dirname(letsgo))
        r = subprocess.run([sys.executable, '-I', os.path.join(letsgo, 'import_all.py'), os.path.join(TMP, 'not-a-romfs')],
                           capture_output=True, text=True)
        said = 'does not look like a Let' in (r.stderr + r.stdout)
        check('import_all in the %s layout reaches its own RomFS check (exit %d)' % (layout, r.returncode), r.returncode == 1 and said, (r.stderr or r.stdout)[:120])
        check('import_all in the %s layout %s the lock' % (layout, 'takes' if dev else 'never touches'), os.path.exists(LOCK) == dev)
        clear()
    for layout in ('setup', 'checkout'):
        shutil.rmtree(os.path.join(TMP, layout))


try:
    main()
    import_all_layouts()
finally:
    for p in kids:
        if p.poll() is None:
            p.kill()
    for name in os.listdir(TMP):
        try:
            os.remove(os.path.join(TMP, name))
        except OSError:
            pass
    try:
        os.rmdir(TMP)
    except OSError:
        pass
if failed:
    print('%d check(s) failed: %s' % (len(failed), ', '.join(failed)))
    sys.exit(1)
print('All machine lock checks passed')
