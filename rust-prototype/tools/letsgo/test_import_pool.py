"""Setup's import by every core (0.17.2): the pool and the one-core run give the same files, on made-up input (CI has no game files).

usage: python -I tools/letsgo/test_import_pool.py        (or pytest; the checks over the real files are the builders' own runs)
- par: results come back in the units' order whatever order they finish in; FR3D_IMPORT_WORKERS=1 is the one-core run.
- field_parts: the scenery parts (their split, what each waits for, and that several at once make the files one at a time make).
- import_all: a stage starts only when the stage it needs is made, and a failed stage ends the run.
- import_battle_art: the pictures by numpy and by several processes are the pictures of the loops it replaced, byte for byte.
- import_letsgo_pokemon.apply_made: what a kind does to the manifest, in order.
"""
import hashlib
import importlib.util
import json
import os
import random
import struct
import subprocess
import sys
import tempfile
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import par  # noqa: E402
import field_parts  # noqa: E402


def square_slowly(n):
    """A unit of work that finishes in the reverse of the order it is given (a pool must still return the units' order)."""
    time.sleep(0.05 * (5 - n % 5))
    return n * n


def test_the_pool_returns_the_units_in_their_own_order():
    units = list(range(12))
    seen = []
    pooled = par.run_ordered(square_slowly, units, 3, finished=lambda i, unit, result: seen.append(i))
    assert pooled == [n * n for n in units]
    assert sorted(seen) == units and seen != units, 'every unit reports as it comes back, in the order they finish'
    assert par.run_ordered(square_slowly, units, 1) == pooled


def test_one_worker_can_be_forced_and_the_count_is_capped():
    old = {k: os.environ.pop(k, None) for k in ('FR3D_IMPORT_WORKERS', 'FR3D_IMPORT_MEMORY')}
    try:
        assert par.workers() == max(1, (os.cpu_count() or 2) - 1)
        assert par.workers(2) <= 2 and par.workers(0) == 1
        os.environ['FR3D_IMPORT_WORKERS'] = '1'
        assert par.workers() == 1 and par.workers(50, memory_each=1) == 1
        os.environ['FR3D_IMPORT_WORKERS'] = '5'
        assert par.workers() == 5 and par.workers(3) == 3
        del os.environ['FR3D_IMPORT_WORKERS']
        os.environ['FR3D_IMPORT_MEMORY'] = str(3 << 30)
        assert par.workers(50, memory_each=1 << 30) <= 3, 'the memory a stage was given caps its workers'
        assert par.workers(50, memory_each=100 << 30) == 1
    finally:
        for k, v in old.items():
            os.environ.pop(k, None)
            if v is not None:
                os.environ[k] = v


def hold_a_while(mib):
    """A unit of work that holds `mib` MiB for a moment (its worker's peak memory rises by about that)."""
    held = bytearray(mib << 20)
    time.sleep(0.4)
    return len(held) >> 20


def test_the_first_unit_runs_alone_until_its_memory_is_measured_then_several_at_once():
    events = []
    free_commit = par.free_commit
    par.free_commit = lambda: 1 << 50      # a PC with room for every worker: what runs at once is then the gate's own order
    try:
        got = par.run_ordered(hold_a_while, [64, 8, 8, 8, 8, 8], 3, memory=True,
                              started=lambda i, unit: events.append(('start', i)),
                              finished=lambda i, unit, result: events.append(('end', i)))
    finally:
        par.free_commit = free_commit
    assert got == [64, 8, 8, 8, 8, 8], 'the results in the units order'
    assert events[:2] == [('start', 0), ('end', 0)], 'nothing else starts before the first unit has been measured: %s' % events
    assert events[2:5] == [('start', 1), ('start', 2), ('start', 3)], 'once measured, three run at once (n = 3): %s' % events
    assert sorted(events) == sorted([('start', i) for i in range(6)] + [('end', i) for i in range(6)])


def test_a_share_that_is_not_a_number_of_bytes_stops_the_run():
    old = os.environ.get('FR3D_IMPORT_MEMORY')
    os.environ['FR3D_IMPORT_MEMORY'] = '4GB'
    try:
        par.MemoryGate()
    except ValueError as e:
        assert 'FR3D_IMPORT_MEMORY' in str(e) and "'4GB'" in str(e), e
    else:
        raise AssertionError('FR3D_IMPORT_MEMORY=4GB was taken')
    finally:
        os.environ.pop('FR3D_IMPORT_MEMORY', None)
        if old is not None:
            os.environ['FR3D_IMPORT_MEMORY'] = old


class _Held:
    """A worker as the gate reads it: (what it holds now, the most it has held)."""

    def __init__(self, now, peak):
        self.now, self.peak = now, peak

    def read(self):
        return self.now, self.peak


def test_the_people_gate_lets_a_players_pc_make_several_people_at_once_and_a_busy_pc_one():
    """The trainers' step (80 people, a person's worker holds 0.66 GB at start and 0.83 GB after six people: the measured figure) under import_all's share of
    the memory free at the start (0.25): on a player's 16 GB PC with 10 GB free the step may take 2.5 GB, so three people at once and no fourth; on a busy
    32 GB PC (an import of eight workers beside it, the commit left below the figure) the second is held back and the people are made one at a time."""
    gb = 1 << 30
    figure = int(0.83 * gb)
    old = os.environ.get('FR3D_IMPORT_MEMORY')
    try:
        os.environ['FR3D_IMPORT_MEMORY'] = str(int(10 * gb * 0.25))
        player = par.MemoryGate()
        assert not player.may_start(1, [_Held(int(0.66 * gb), int(0.66 * gb))], free=12 * gb), 'nothing measured yet: the first person runs alone'
        player.measure(figure)
        for running in (1, 2):
            workers = [_Held(int(0.8 * gb), figure)] * running
            assert player.may_start(running, workers, free=12 * gb), '%d running: one more fits the 2.5 GB share' % running
        assert not player.may_start(3, [_Held(int(0.8 * gb), figure)] * 3, free=12 * gb), 'a fourth would pass the share'
        busy = par.MemoryGate()
        busy.measure(figure)
        assert busy.may_start(0, [], free=0), 'a person always starts while none runs'
        os.environ['FR3D_IMPORT_MEMORY'] = str(int(24 * gb * 0.25))
        busy = par.MemoryGate()
        busy.measure(figure)
        assert not busy.may_start(1, [_Held(int(0.8 * gb), figure)], free=int(0.8 * gb)), 'the other import holds the commit: the second person waits'
        assert busy.may_start(1, [_Held(int(0.8 * gb), figure)], free=int(1.0 * gb)), 'and starts when the commit is let go'
    finally:
        os.environ.pop('FR3D_IMPORT_MEMORY', None)
        if old is not None:
            os.environ['FR3D_IMPORT_MEMORY'] = old


def test_the_gate_counts_what_running_workers_may_still_take():
    # A real worker process that holds 96 MiB: ProcessMemory reads it, and the gate's figure is the most it has held.
    child = subprocess.Popen([sys.executable, '-I', '-c', 'import sys, time; b = bytearray(96 << 20); print("ready", flush=True); sys.stdin.read()'],
                             stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        assert child.stdout.readline().strip() == 'ready'
        memory = par.ProcessMemory(child.pid)
        now, peak = memory.read()
        assert peak >= now >= 96 << 20, (now, peak)
        old = os.environ.pop('FR3D_IMPORT_MEMORY', None)
        try:
            gate = par.MemoryGate()
            assert gate.may_start(0, [memory], free=0), 'a unit always starts while none runs'
            assert not gate.may_start(1, [memory], free=1 << 40), 'nothing measured yet: the first unit runs alone'
            figure = 2 * peak
            gate.measure(figure)
            still = figure - now                      # the running worker may grow from what it holds to the figure
            assert gate.may_start(1, [memory], free=still + figure)
            assert not gate.may_start(1, [memory], free=still + figure - 1), 'the new unit and the running one must both fit'
            # a unit handed to a worker not yet seen may take the whole figure
            assert not gate.may_start(2, [memory], free=still + figure)
            assert gate.may_start(2, [memory], free=still + 2 * figure)
            os.environ['FR3D_IMPORT_MEMORY'] = str(now + still + figure)
            assert par.MemoryGate().may_start(1, [memory], free=1 << 40) is False, 'nothing measured in a new gate'
            shared = par.MemoryGate()
            shared.measure(figure)
            assert shared.may_start(1, [memory], free=1 << 40), 'within the share import_all gives the stage'
            os.environ['FR3D_IMPORT_MEMORY'] = str(now + still + figure - 1)
            shared = par.MemoryGate()
            shared.measure(figure)
            assert not shared.may_start(1, [memory], free=1 << 40), 'never past the share, whatever the PC has free'
        finally:
            os.environ.pop('FR3D_IMPORT_MEMORY', None)
            if old is not None:
                os.environ['FR3D_IMPORT_MEMORY'] = old
            memory.close()
    finally:
        child.stdin.close()
        child.wait()


# ---- the scenery's parts ----
V1 = ('route5', 'vermilion', 'route6', 'route11')


ORDER = ['viridian', 'route22', 'route25', 'route5', 'vermilion', 'route9', 'route10', 'lavender', 'route8', 'route7', 'celadon', 'rock_tunnel_1f']


def test_the_older_cut_is_still_there_for_a_byte_comparison_with_size_four():
    assert field_parts.partition(ORDER, V1, 4) == [['viridian', 'route22', 'route25'], ['route5', 'vermilion'],
                                                  ['route9', 'route10', 'lavender', 'route8'], ['route7', 'celadon', 'rock_tunnel_1f']]
    assert field_parts.partition(['route9', 'route10'], V1, 4) == [['route9', 'route10']], 'with no Route 25 everything is the first part'
    assert field_parts.partition([], V1, 4) == []


def test_every_map_is_a_part_of_its_own_in_the_order_the_parts_always_held_them():
    parts = field_parts.partition(ORDER, V1)
    assert all(len(p) == 1 for p in parts), 'no part holds two maps'
    old = [m for p in field_parts.partition(ORDER, V1, 4) for m in p]
    assert [p[0] for p in parts] == old, 'the same maps in the same order as the older cut (the manifest and the waits follow it)'
    assert sorted(old) == sorted(ORDER)
    assert field_parts.partition(['route9', 'route10'], V1) == [['route9'], ['route10']] and field_parts.partition([], V1) == []


NEIGHBOURS = {'a1': {'a2', 'z0'}, 'a2': {'a1'}, 'b1': {'a2'}, 'b2': {'c1'}, 'c1': {'b2', 'd1'}, 'd1': {'c1'}, 'e1': set()}


def test_a_part_waits_only_for_the_earlier_parts_beside_it():
    parts = [['a1', 'a2'], ['b1', 'b2'], ['c1'], ['d1'], ['e1']]
    got = field_parts.dependencies(parts, NEIGHBOURS)
    # b1 is beside a2 (part 0); b2 and c1 are beside each other but c1 is LATER than b2's part: part 1 does not wait for it; part 2 waits for 1
    assert got == {0: set(), 1: {0}, 2: {1}, 3: {2}, 4: set()}


FAKE_PART = '''
import json, os, sys, time, hashlib
sys.path.insert(0, os.environ['FAKE_PAR'])
import par
out = sys.argv[2]
maps = sys.argv[3:]
neighbours = json.loads(os.environ['FAKE_NEIGHBOURS'])
path = os.path.join(out, 'scenery.json')
manifest = json.load(open(path)) if os.path.exists(path) else {}
made = {m: json.load(open(os.path.join(out, m + '_height.json'))) for m in manifest if os.path.exists(os.path.join(out, m + '_height.json'))}
for m in maps:
    print('field: %s (1 of 1)' % m, flush=True)
    time.sleep(0.05 * (len(m) % 3))
    seen = {n: made[n]['value'] for n in sorted(neighbours[m]) if n in made}      # a map is levelled to the neighbours made before it
    kept = {n: json.load(open(os.path.join(out, n + '_kept.json')))['of'] for n in sorted(neighbours[m]) if os.path.exists(os.path.join(out, n + '_kept.json'))}
    height = {'value': hashlib.sha256((m + json.dumps(seen) + json.dumps(kept)).encode()).hexdigest()[:12], 'saw': seen, 'kept': kept}
    json.dump(height, open(os.path.join(out, m + '_height.json'), 'w'))
    json.dump({'of': m}, open(os.path.join(out, m + '_kept.json'), 'w'))      # R1: what it kept standing, for the fills of the maps after it
    open(os.path.join(out, m + '_0.glb'), 'wb').write(b'glb' + m.encode() + json.dumps(seen).encode())
    made[m] = height
    manifest[m] = dict(scenes=[m + '_0.glb'], heights=m + '_height.json')
    json.dump(manifest, open(path, 'w'), indent=1)
    print('field memory: %s %d bytes at most' % (m, par.peak_memory()), flush=True)      # as import_letsgo_field says it
    print('field time: %s %.1f s, peak %d bytes, 1 model(s)' % (m, 0.1 * len(m), par.peak_memory()), flush=True)      # and its one line per map
    if m == os.environ.get('FAKE_HOLD'):      # stays running until another part has made a map: one started while this part runs
        parts_dir, t0 = os.path.dirname(os.path.dirname(out)), time.time()
        while not any(f.endswith('_height.json') and f[:-12] not in maps and f[:-12] not in manifest
                      for d in os.listdir(parts_dir) if os.path.isdir(os.path.join(parts_dir, d, 'out'))
                      for f in os.listdir(os.path.join(parts_dir, d, 'out'))):
            if time.time() - t0 > 30:
                sys.exit('no other part started while %s held its part open' % m)
            time.sleep(0.05)
'''


def run_fake(parts, capacity, root, hold='', first=()):
    out = os.path.join(root, 'out')
    work = os.path.join(root, 'work')
    os.makedirs(out)
    os.makedirs(work)
    script = os.path.join(root, 'fake_part.py')
    open(script, 'w').write(FAKE_PART)
    json.dump({'z0': {'height': 1}}, open(os.path.join(out, 'scenery.json'), 'w'))      # what the released importer made: one map, beside a1
    json.dump({'value': 'released'}, open(os.path.join(out, 'z0_height.json'), 'w'))
    lines = []

    def launch(index, part, part_out, part_work, base):
        return subprocess.Popen([sys.executable, '-I', '-u', script, 'romfs', part_out] + part, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                env=dict(os.environ, FAKE_PAR=os.path.dirname(os.path.abspath(par.__file__)), FAKE_HOLD=hold,
                                         FAKE_NEIGHBOURS=json.dumps({m: sorted(n) for m, n in NEIGHBOURS.items()})))
    field_parts.run_parts(parts, NEIGHBOURS, out, work, launch, say=lines.append, workers=capacity, released=['z0'], first=first)
    return {n: open(os.path.join(out, n), 'rb').read() for n in sorted(os.listdir(out))}, lines


def test_several_parts_at_once_make_the_files_one_at_a_time_make():
    parts = [['a1', 'a2'], ['b1', 'b2'], ['c1'], ['d1'], ['e1']]
    with tempfile.TemporaryDirectory() as one, tempfile.TemporaryDirectory() as many:
        alone, lines_alone = run_fake(parts, 1, one)
        together, lines_together = run_fake(parts, 4, many)
    assert alone == together
    assert sorted(alone) == sorted(['scenery.json', 'z0_height.json', 'z0_0.glb'][:2] + [m + s for m in 'a1 a2 b1 b2 c1 d1 e1'.split() for s in ('_0.glb', '_height.json', '_kept.json')])
    heights = {m: json.loads(alone[m + '_height.json']) for m in NEIGHBOURS}
    assert heights['a1']['saw'] == {'z0': 'released'}, 'a map is levelled to the released map beside it'
    assert heights['a2']['saw'] == {'a1': heights['a1']['value']}, 'and to the map of its own part made before it'
    assert heights['b1']['saw'] == {'a2': heights['a2']['value']}, 'and to a map of an earlier part, which a later part waits for'
    assert heights['b1']['kept'] == {'a2': 'a2'} and heights['a2']['kept'] == {'a1': 'a1'}, 'R1: with what that map kept standing, read from its file'
    assert heights['a1']['kept'] == {} and heights['b2']['kept'] == {}, 'a released map has no kept file; a later part is never read'
    assert heights['b2']['saw'] == {}, 'a map beside a map of a LATER part sees nothing of it'
    assert heights['c1']['saw'] == {'b2': heights['b2']['value']}
    # the manifest lists the maps in the parts' order, the released map first
    assert list(json.loads(alone['scenery.json'])) == ['z0', 'a1', 'a2', 'b1', 'b2', 'c1', 'd1', 'e1']
    # Setup's progress lines: numbered by the maps begun so far, of all of them
    numbered = [l for l in lines_together if l.startswith('field: ')]
    assert sorted(int(l.split('(')[1].split(' ')[0]) for l in numbered) == list(range(1, 8)) and all(l.endswith('of 7)') for l in numbered)


# The 12 maps of the whole field import of ticket 20261213-232215-9420 that had said their "steps (s): ... total N s" line (and their "field memory:" line)
# when it was read: (map, seconds, peak commit in bytes). Real figures, not made-up ones.
REAL_MAPS = [('viridian', 409.3, 4338614272), ('route21_north', 338.6, 3002114048), ('route21_south', 50.3, 1244741632), ('viridian_forest', 476.8, 3743604736),
             ('route7', 640.0, 4464754688), ('safari_zone_center', 774.9, 5730852864), ('digletts_cave_north_entrance', 202.0, 2328981504),
             ('digletts_cave_b1f', 9.5, 1418964992), ('pewter', 351.5, 3149070336), ('digletts_cave_south_entrance', 198.9, 2328539136),
             ('route3', 186.8, 2324217856), ('mt_moon_1f', 257.5, 2897215488)]


def test_each_map_says_one_time_line_and_the_run_ends_with_a_table_of_the_slowest():
    line = field_parts.time_line('safari_zone_center', 774.9, 5730852864, 31)
    assert line == 'field time: safari_zone_center 774.9 s, peak 5730852864 bytes, 31 model(s)'
    m = field_parts.TIME_LINE.match(line)
    assert (m.group(1), float(m.group(2)), int(m.group(3)), int(m.group(4))) == ('safari_zone_center', 774.9, 5730852864, 31)
    assert not field_parts.FIELD_LINE.match(line) and not field_parts.MEMORY_LINE.match(line), 'the progress and memory readers do not take it'
    assert not line.startswith('field: '), "Setup's progress reader (installer ToolOutput) takes only 'field: ' lines"
    rows = [(n, s, p, 1) for n, s, p in REAL_MAPS]
    table = field_parts.slowest_table(rows)
    assert len(table) == 10, 'ten lines'
    assert [l.split()[3] for l in table] == ['safari_zone_center', 'route7', 'viridian_forest', 'viridian', 'pewter', 'route21_north', 'mt_moon_1f', 'digletts_cave_north_entrance', 'digletts_cave_south_entrance', 'route3'], 'slowest first'
    assert table[0] == 'field slowest:  1. safari_zone_center 774.9 s, peak 5.34 GB, 1 model(s)'
    assert field_parts.slowest_table([]) == []
    # through the real run_parts: every part's line comes to the parent and the table is said at the end of the run (the fake part says 0.1 s a letter)
    parts = [['a1', 'a2'], ['b1', 'b2'], ['c1'], ['d1'], ['e1']]
    with tempfile.TemporaryDirectory() as root:
        _, lines = run_fake(parts, 2, root)
    said = [l for l in lines if l.startswith('field time: ')]
    table = [l for l in lines if l.startswith('field slowest: ')]
    assert len(said) == 7 and len(table) == 7, 'seven maps, each said once and each in the table (fewer than ten)'
    assert lines.index(table[0]) > max(lines.index(l) for l in said), 'the table comes after the last map'
    import_rooms = load('import_letsgo_rooms')
    rrow = import_rooms.time_line('SafariZone_Office', 12.3, 1073741824, 9)
    assert rrow == 'rooms time: SafariZone_Office 12.3 s, peak 1073741824 bytes, 9 piece(s)'
    made = dict(rooms={'SafariZone_Office': dict(pieces={'a': {}, 'b': {}, 'c': {}})}, seconds=12.3, peak=1073741824)
    assert import_rooms.timing_of(made, 'SafariZone_Office') == ('SafariZone_Office', 12.3, 1073741824, 3), 'the pieces are counted from the made room'
    assert import_rooms.timing_of(dict(rooms={}, stop='STOP x: y'), 'x') is None and import_rooms.timing_of(dict(rooms={}), 'x') is None
    rooms = [('r%d' % k, float(k), k << 20, 1) for k in range(1, 13)]
    t = import_rooms.slowest_table(rooms)
    assert len(t) == 10 and t[0].startswith('rooms slowest:  1. r12 12.0 s') and t[-1].startswith('rooms slowest: 10. r3 3.0 s')


def test_the_run_says_where_its_time_goes_and_the_files_are_the_same():
    """Row setup-takes-68-min-areas-stage-46, step 1 (measure, cut nothing by a guess): every part says when it began and how long it ran, and the run
    says how long a part was held for a free worker, by the memory gate, and for the parts it reads of. The lines are the log's only: the files are
    the files of the run without them (the same as one part at a time)."""
    import re
    parts = [['a1', 'a2'], ['b1', 'b2'], ['c1'], ['d1'], ['e1']]
    with tempfile.TemporaryDirectory() as one, tempfile.TemporaryDirectory() as many:
        alone, _ = run_fake(parts, 1, one)
        together, lines = run_fake(parts, 2, many)
    assert alone == together
    timing = [l for l in lines if l.startswith('field timing: ')]
    began = [l for l in timing if re.match(r'field timing: part \d+ \(.*\) began at \d+ s with \d+ part\(s\) already running$', l)]
    ran = [l for l in timing if re.match(r'field timing: part \d+ \(.*\) ran \d+ s$', l)]
    assert len(began) == 5 and len(ran) == 5
    assert sorted(re.match(r'field timing: part (\d+)', l).group(1) for l in began) == ['0', '1', '2', '3', '4']
    assert [l for l in began if 'part 0 (a1 a2)' in l] and [l for l in ran if 'part 4 (e1)' in l]
    summary = [l for l in timing if 'part(s) in' in l]
    assert len(summary) == 1
    nums = re.match(r'field timing: 5 part\(s\) in (\d+) s, (\d+\.\d\d) parts running on average; a part was held (\d+) s for a free worker, (\d+) s by the memory gate, (\d+) s for the parts it reads of', summary[0])
    assert nums, summary[0]
    assert 0.0 < float(nums.group(2)) <= 2.0, 'no more than the two workers were ever running'
    assert [l for l in timing if l.startswith('field timing: the longest parts: ')]


def test_the_timing_lines_count_each_moment_once_under_its_one_reason():
    """Row setup-takes-68-min-areas-stage-46: the time pending parts waited, counted by the reason no pending part could start (none ready: the parts it
    reads of; else every worker busy; else the memory gate), and the parts' own run times, exactly, on a clock that moves only by the scheduler's
    0.2 s steps (the processes are stand-ins that end after a set number of looks)."""
    import re

    class Clock:
        now = 0.0

    class Proc:
        pid = os.getpid()
        stdout = iter(())

        def __init__(self, looks):
            self.looks = looks

        def poll(self):
            self.looks -= 1
            return 0 if self.looks <= 0 else None

        def wait(self):
            return 0

        def kill(self):
            pass

    class Gate:
        def __init__(self, free_when_running):
            self.free_when_running = free_when_running

        # changed on purpose (speed review rec 1): the real gate also takes the unit figures and names the peak's unit; this stand-in has no figures
        def may_start(self, running, held, **figures):
            return running <= self.free_when_running

        def figure_for(self, *names):
            return None

        def measure(self, peak, unit=None):
            pass

        def release(self):      # one budget: the parts give their claim up when their pass is over
            pass

    def schedule(parts, neighbours, capacity, looks, gate):
        real = (field_parts.time.monotonic, field_parts.time.sleep, field_parts.par.MemoryGate)
        field_parts.time.monotonic = lambda: Clock.now
        field_parts.time.sleep = lambda seconds: setattr(Clock, 'now', Clock.now + seconds)
        # changed on purpose: the field parts ask for their own named gate (par.MemoryGate('field-parts')), so the stand-in takes the name
        field_parts.par.MemoryGate = lambda *name: gate
        Clock.now = 0.0
        lines = []
        try:
            with tempfile.TemporaryDirectory() as root:
                os.makedirs(os.path.join(root, 'out'))
                field_parts.run_parts(parts, neighbours, os.path.join(root, 'out'), os.path.join(root, 'work'),
                                      lambda index, part, out, work, base: Proc(looks[index]), say=lines.append, workers=capacity)
        finally:
            field_parts.time.monotonic, field_parts.time.sleep, field_parts.par.MemoryGate = real
        return [l for l in lines if l.startswith('field timing: ')]

    def held(lines):
        m = re.search(r'held (\d+) s for a free worker, (\d+) s by the memory gate, (\d+) s for the parts it reads of', ' '.join(lines))
        return tuple(int(g) for g in m.groups())

    # one worker, three parts of 10 looks (2 s) each: a pending part waits for the worker 4 s (the first two runs), nothing else; one part runs at a time
    lines = schedule([['a'], ['b'], ['c']], {}, 1, [10, 10, 10], Gate(1))
    assert held(lines) == (4, 0, 0)
    assert 'field timing: 3 part(s) in 6 s, 1.00 parts running on average; a part was held 4 s for a free worker, 0 s by the memory gate, 0 s for the parts it reads of (each moment counts once, under the one reason no pending part could start: none was ready = the parts it reads of; else a free worker, else the memory gate)' in lines
    assert [l for l in lines if ' ran ' in l] == ['field timing: part 0 (a) ran 2 s', 'field timing: part 1 (b) ran 2 s', 'field timing: part 2 (c) ran 2 s']
    # two workers, b reads of a: b waits for a, 2 s, for the part it reads of
    lines = schedule([['a'], ['b']], {'b': {'a'}}, 2, [10, 10], Gate(5))
    assert held(lines) == (0, 0, 2)
    assert 'field timing: part 1 (b) began at 2 s with 0 part(s) already running' in lines
    # two workers, two parts that read of nothing, a memory gate that lets a part start only when none runs: the second waits 2 s for the gate
    lines = schedule([['a'], ['b']], {}, 2, [10, 15], Gate(0))
    assert held(lines) == (0, 2, 0)
    assert [l for l in lines if l.startswith('field timing: the longest parts: ')] == ['field timing: the longest parts: b 3 s; a 2 s']


def test_with_one_map_a_part_the_files_are_those_of_parts_of_several_and_a_map_starts_after_every_earlier_map_it_reads():
    order = ['a1', 'a2', 'b1', 'b2', 'c1', 'd1', 'e1']
    several = [['a1', 'a2'], ['b1', 'b2'], ['c1'], ['d1'], ['e1']]
    single = field_parts.partition(order, ())
    assert single == [[m] for m in order]
    free_commit = par.free_commit
    par.free_commit = lambda: 1 << 50
    try:
        with tempfile.TemporaryDirectory() as one, tempfile.TemporaryDirectory() as many:
            files_several, _ = run_fake(several, 1, one)
            files_single, lines = run_fake(single, 4, many)
    finally:
        par.free_commit = free_commit
    assert files_single == files_several, 'one map a part makes the files a run of parts of several makes'
    # the schedule: a map starts only after every map it reads that comes before it in the order has been written (its "field memory" line follows its files)
    position = {}
    for i, l in enumerate(lines):
        if l.startswith('field: '):
            position[('start', l.split(' ')[1])] = i
        elif l.startswith('field memory: '):
            position[('end', l.split(' ')[2])] = i
    for m in order:
        for n in NEIGHBOURS[m]:
            if n in order[:order.index(m)]:
                assert position[('start', m)] > position[('end', n)], '%s started before %s was written: %s' % (m, n, lines)


def test_the_first_part_runs_alone_until_one_of_its_maps_is_made():
    parts = [['a1', 'a2'], ['c1'], ['e1']]      # no part waits for another, so part 0 is handed out first (ready parts go by longest chain)
    free_commit = par.free_commit
    par.free_commit = lambda: 1 << 50      # a PC with room: once part 0 has said its peak, the gate lets the others start
    try:
        with tempfile.TemporaryDirectory() as root:
            _, lines = run_fake(parts, 4, root, hold='a1')      # part 0 stays open after a1 until another part has made a map
    finally:
        par.free_commit = free_commit
    begun = [l.split(' ')[1] for l in lines if l.startswith('field: ')]
    assert sorted(begun) == sorted(m for p in parts for m in p)
    said = [l.split(' ')[2] for l in lines if l.startswith('field memory: ')]
    assert sorted(said) == sorted(begun), 'every part process says its own peak as each map is made, a part of one map too: %s' % lines
    first_measured = lines.index(next(l for l in lines if l.startswith('field memory: a1 ')))
    others = [i for i, l in enumerate(lines) if l.startswith('field: ') and l.split(' ')[1] in ('c1', 'd1', 'e1')]
    assert min(others) > first_measured, 'no other part starts before the first part has made a map and said its peak: %s' % lines
    assert min(others) < lines.index(next(l for l in lines if l.startswith('field memory: a2 '))),         'once part 0 has said its peak, another part starts while part 0 still runs: %s' % lines


def test_a_texture_folder_asked_for_at_once_is_whole_for_every_asker():
    # Two people sharing a pack ask for its textures together: the second must never read the folder while the first still fills it.
    import bntx
    seen = []
    def slow_export(d, outdir):
        os.makedirs(outdir, exist_ok=True)
        time.sleep(0.2)
        open(os.path.join(outdir, 'a.png'), 'wb').close()
        return ['a']
    old = bntx.export
    bntx.export = slow_export
    try:
        out = os.path.join(tempfile.mkdtemp(), 'tex')
        def ask():
            bntx.export_once([b'BNTX'], out)
            seen.append(sorted(os.listdir(out)))
        ts = [threading.Thread(target=ask) for _ in range(4)]
        for t in ts: t.start()
        for t in ts: t.join()
    finally:
        bntx.export = old
    assert seen == [['a.png']] * 4, seen


def test_a_part_that_fails_stops_the_run():
    with tempfile.TemporaryDirectory() as root:
        out, work = os.path.join(root, 'out'), os.path.join(root, 'work')
        os.makedirs(out)

        def launch(index, part, part_out, part_work, base):
            code = 'import sys, time; time.sleep(0.3); sys.exit(%d)' % (3 if index == 1 else 0)
            return subprocess.Popen([sys.executable, '-I', '-c', code], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        try:
            field_parts.run_parts([['x'], ['y'], ['z']], {}, out, work, launch, say=lambda line: None, workers=3)
        except subprocess.CalledProcessError as e:
            assert e.returncode == 3
        else:
            raise AssertionError('a failed part must stop the run')


def _three_parts(root, keep_going, monkeypatch):
    """Three one-map parts x, y, z; y exits 3 after a moment, z is beside y (so z waits for y). Each part that ends well leaves `<map>_0.glb`."""
    out, work = os.path.join(root, 'out'), os.path.join(root, 'work')
    os.makedirs(out)
    os.makedirs(work)
    lines = []

    def launch(index, part, part_out, part_work, base):
        code = ('import sys, time; time.sleep(0.3); open(%r + "/" + %r + "_0.glb", "wb").write(b"g"); sys.exit(%d)'
                % (part_out.replace('\\', '/'), part[0], 3 if part[0] == 'y' else 0))
        return subprocess.Popen([sys.executable, '-I', '-c', code], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    if keep_going:
        monkeypatch.setenv('FR3D_FIELD_KEEP_GOING', '1')
    else:
        monkeypatch.delenv('FR3D_FIELD_KEEP_GOING', raising=False)
    err = None
    try:
        field_parts.run_parts([['x'], ['y'], ['z']], {'y': {'z'}, 'z': {'y'}}, out, work, launch, say=lines.append, workers=3)
    except subprocess.CalledProcessError as e:
        err = e
    return out, work, lines, err


def test_keep_going_makes_the_other_parts_and_raises_once_at_the_end_naming_the_failed_map(monkeypatch):
    # FR3D_FIELD_KEEP_GOING=1 (the dev line import sets it; Setup never does): a failed part does not end the run
    with tempfile.TemporaryDirectory() as root:
        out, work, lines, err = _three_parts(root, True, monkeypatch)
        assert err is not None and err.returncode == 3 and 'y' in str(err.cmd)
        assert sorted(f for f in os.listdir(out) if f.endswith('_0.glb')) == ['x_0.glb', 'z_0.glb'], 'the other two parts are made (z waited for y and went on)'
        assert 'field: FAILED y rc 3' in lines
        assert json.load(open(os.path.join(work, 'field-failed.json'))) == ['y']


def test_without_keep_going_a_failed_part_stops_the_run_as_before(monkeypatch):
    with tempfile.TemporaryDirectory() as root:
        out, work, lines, err = _three_parts(root, False, monkeypatch)
        assert err is not None and err.returncode == 3
        assert not os.path.exists(os.path.join(work, 'field-failed.json'))
        assert not any(l.startswith('field: FAILED') for l in lines)
        assert 'z_0.glb' not in os.listdir(out), 'the part that waits for the failed one is never made'


# ---- the stages ----
def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name + '.py'))
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def test_a_stage_waits_for_the_stage_it_needs_and_a_failure_ends_the_run():
    all_ = load('import_all')
    stages = [s for s, _ in all_.STAGES]
    log, lock = [], threading.Lock()
    # The scenery stage ends only after the event the property is about has happened (a count of the log, not a sleep that a busy PC can outrun: 12-21 the kit
    # began 12 events in, after the field's end at 11, because a 1.5 s sleep ended before the kit's twice-a-second look): `field_waits_for` is that event, and
    # the stage gives up waiting after a minute so a stage that never gets it fails the assertion instead of hanging.
    field_waits_for = [('end', 'import_letsgo_spawns.py')]

    def seen(event):
        with lock:
            return event in log

    def runner(script, *args, started=None, env=None):
        with lock:
            log.append(('begin', script))
        if script == 'import_letsgo_field.py':
            give_up = time.time() + 60
            while not seen(field_waits_for[0]) and time.time() < give_up:
                time.sleep(0.01)
        else:
            time.sleep(0.02)
        with lock:
            log.append(('end', script))
    with tempfile.TemporaryDirectory() as root:
        mark = os.path.join(root, 'released.done')
        all_.run_together(stages, {s: [] for s in stages}, runner, mark)
        position = {event: i for i, event in enumerate(log)}
        for later, earlier in (('import_letsgo_trainers.py', 'import_letsgo_kit.py'),):
            assert position[('begin', later)] > position[('end', earlier)], f'{later} needs {earlier} made'
        assert position[('begin', 'import_letsgo_kit.py')] > position[('end', 'import_letsgo_field.py')], 'with no mark the kit waits for the whole scenery stage'
        assert position[('end', 'import_letsgo_spawns.py')] < position[('end', 'import_letsgo_field.py')], 'a stage that needs nothing runs beside the scenery'
        # the scenery importer's mark lets the kit begin before the stage ends (stages look for it twice a second)
        log.clear()
        field_waits_for[0] = ('begin', 'import_letsgo_kit.py')      # the scenery stage ends once the kit has begun: the mark let it begin early

        def marking(script, *args, started=None, env=None):
            runner(script, *args)
            if script == 'import_letsgo_field.py':
                pass
        threading.Timer(0.05, lambda: open(mark, 'w').close()).start()
        all_.run_together(stages, {s: [] for s in stages}, runner, mark)
        position = {event: i for i, event in enumerate(log)}
        assert position[('begin', 'import_letsgo_kit.py')] < position[('end', 'import_letsgo_field.py')]

        def failing(script, *args, started=None, env=None):
            if script == 'import_letsgo_kit.py':
                raise subprocess.CalledProcessError(2, script)
            runner(script, *args)
        log.clear()
        field_waits_for[0] = ('end', 'import_letsgo_spawns.py')      # the kit never begins here: the scenery stage waits for something that does
        try:
            all_.run_together(stages, {s: [] for s in stages}, failing, mark)
        except subprocess.CalledProcessError as e:
            assert e.returncode == 2
        else:
            raise AssertionError('a failed stage must stop the run')
        # the Pokemon are made beside the people since they no longer wait for them: they have begun, and the failure ends them like any running stage
        assert ('begin', 'import_letsgo_trainers.py') not in log


# ---- FireRed's battle pictures ----
def lz_random(rng, size):
    """An LZ77 (type 0x10) stream of `size` bytes made of literals and back references (some reaching further back than they are long, which
    copy what they have just written), and the bytes it holds, by the plain copy loop."""
    data = bytearray()
    flags, items = [], []
    while len(data) < size:
        if len(data) >= 4 and rng.random() < 0.6:
            length, back = rng.randint(3, 18), rng.randint(1, min(len(data), 4095) if rng.random() < 0.5 else min(len(data), 5))
            for _ in range(length):
                data.append(data[-back])
            flags.append(1)
            items.append(bytes([((length - 3) << 4) | ((back - 1) >> 8), (back - 1) & 255]))
        else:
            byte = rng.randint(0, 255)
            data.append(byte)
            flags.append(0)
            items.append(bytes([byte]))
    out = bytearray([0x10]) + size.to_bytes(3, 'little')
    for i in range(0, len(items), 8):
        group = flags[i:i + 8]
        out.append(sum(f << (7 - n) for n, f in enumerate(group)))
        for item in items[i:i + 8]:
            out.extend(item)
    return bytes(out), bytes(data[:size])


def fake_firered():
    """A made-up file: the pictures, palettes and icons of species 0 to 20 in tables a kind's number indexes, and the symbols naming them."""
    rng = random.Random(7)
    rom = bytearray(0x40000)
    symbols, at = {}, [0x100]

    def put(data, align=4):
        at[0] = (at[0] + align - 1) // align * align
        start = at[0]
        rom[start:start + len(data)] = data
        at[0] += len(data)
        return start

    def table(name, entries, stride):
        base = put(bytes(stride * len(entries)))
        symbols[name] = base
        for i, e in enumerate(entries):
            struct.pack_into('<I', rom, base + stride * i, e + 0x08000000)
    species = range(0, 21)
    for name, size in (('gMonFrontPicTable', 2048), ('gMonBackPicTable', 2048), ('gMonPaletteTable', 64), ('gMonShinyPaletteTable', 64)):
        table(name, [put(lz_random(rng, size)[0]) for _ in species], 8)
    table('gMonIconTable', [put(bytes(rng.randrange(256) for _ in range(0x400))) for _ in species], 4)
    symbols['gMonIconPaletteIndices'] = put(bytes(rng.randrange(3) for _ in range(512)))
    symbols['gMonIconPalettes'] = put(bytes(rng.randrange(256) for _ in range(96)))
    return bytes(rom), symbols


def folder_hashes(folder):
    return {n: hashlib.sha256(open(os.path.join(folder, n), 'rb').read()).hexdigest() for n in sorted(os.listdir(folder))}


def test_the_battle_pictures_are_the_same_by_numpy_and_by_the_loops_and_by_every_core():
    from pathlib import Path
    sys.path.insert(0, TOOLS)
    spec = importlib.util.spec_from_file_location('import_battle_art', os.path.join(TOOLS, 'import_battle_art.py'))
    iba = importlib.util.module_from_spec(spec)
    sys.modules['import_battle_art'] = iba      # the workers import it by this name
    spec.loader.exec_module(iba)
    rng = random.Random(3)
    for size in (40, 700, 2048):
        stream, expected = lz_random(rng, size)
        assert iba.lz(stream, 0) == expected, 'the copy of a back reference, overlapping or not'
    rom, symbols = fake_firered()
    kinds = [('kind%02d' % n, n) for n in range(1, 21)]
    with tempfile.TemporaryDirectory() as root:
        path = os.path.join(root, 'firered_usa.gba')
        open(path, 'wb').write(rom)
        results = {}
        for label, workers in (('one', '1'), ('many', '4')):
            os.environ['FR3D_IMPORT_WORKERS'] = workers
            out = Path(root) / label
            out.mkdir()
            records = iba.species_art_pooled(path, rom, symbols, out, kinds)
            results[label] = (folder_hashes(out), records)
        del os.environ['FR3D_IMPORT_WORKERS']
        loops = Path(root) / 'loops'
        loops.mkdir()
        saved, iba.np = iba.np, None            # the pixel loops the numpy step replaced
        try:
            plain = iba.species_art(rom, symbols, loops, kinds)
        finally:
            iba.np = saved
        assert len(results['one'][0]) > 100, 'every kind has its four pictures and its icon'
        assert results['one'] == results['many'], 'by one core and by several: the same files and the same records'
        assert (results['one'][0], results['one'][1]) == (folder_hashes(loops), plain), 'numpy and the pixel loops: the same files and records'


# ---- the Pokemon manifest ----
def test_what_a_kind_does_to_the_manifest_is_done_in_its_order():
    pokemon = load('import_letsgo_pokemon')
    manifest = [{'key': 'red'}, {'key': 'pidgey', 'height': 1, 'shiny_file': 'old', 'stride_speed': 9}]
    by_key = {e['key']: e for e in manifest}
    made = [
        dict(key='pidgey', error=None, ops=[('create', {'key': 'pidgey', 'file': 'models/pidgey/pidgey.glb'}), ('update', {'height': 2, 'x': 1}), ('pop', 'shiny_file'),
                                            ('pop', 'shiny_sha256'), ('pop', 'stride_speed'), ('update', {'stride_speed': 3})]),
        dict(key='abra', error=None, ops=[('create', {'key': 'abra', 'file': 'models/abra/abra.glb'}), ('update', {'height': 1})]),
        dict(key='bad', error='no idle animation', ops=[]),
        dict(key='ghost', error='half done', ops=[('create', {'key': 'ghost', 'file': 'f'}), ('update', {'height': 5})]),
    ]
    for m in made:
        pokemon.apply_made(manifest, by_key, m)
    assert [e['key'] for e in manifest] == ['red', 'pidgey', 'abra', 'ghost'], 'a new kind is added when it is first made; one that failed before its model is not'
    assert manifest[1] == {'key': 'pidgey', 'height': 2, 'x': 1, 'stride_speed': 3}
    assert list(manifest[1]) == ['key', 'height', 'x', 'stride_speed'], 'keys keep their places, new ones come after'
    assert manifest[3] == {'key': 'ghost', 'file': 'f', 'height': 5}, 'what was done before an error stays'


def make_romfs(root, all_, skip=(), pikachu=True):
    """A made-up Let's Go RomFS: every folder and file the stages read (import_all.READS), empty, but those named in `skip`; no game file is used."""
    for d in all_.ROOT_DIRS:
        if 'bin/archive/' + d not in skip:
            os.makedirs(os.path.join(root, 'bin', 'archive', d), exist_ok=True)
    for reads in all_.READS.values():
        for kind, what in reads:
            if kind == 'any':
                what = what[0] if pikachu else what[1]
            if what in skip or any(what.startswith(k + '/') for k in skip):   # a folder taken away takes what is inside it
                continue
            path = os.path.join(root, *what.split('/'))
            if kind == 'dir':
                os.makedirs(path, exist_ok=True)
            else:
                os.makedirs(os.path.dirname(path), exist_ok=True)
                open(path, 'wb').close()


def test_preflight_names_every_file_the_chosen_stages_read():
    all_ = load('import_all')
    stages = all_.chosen(None)
    with tempfile.TemporaryDirectory() as root:
        make_romfs(root, all_)
        assert all_.romfs_misses(root, stages) == [], all_.romfs_misses(root, stages)
    # each folder or file a stage reads, taken away alone: the miss names it and the stage that needs it
    wanted = sorted({(what, script) for script, reads in all_.READS.items() for kind, what in reads if kind != 'any'})
    assert len(wanted) >= 14, wanted
    roots = ['bin/archive/' + d for d in all_.ROOT_DIRS]
    for what, script in wanted:
        with tempfile.TemporaryDirectory() as root:
            make_romfs(root, all_, skip=(what,))
            miss = all_.romfs_misses(root, stages)
            assert len(miss) == 1 and what in miss[0] and "does not look like a Let's Go RomFS root" in miss[0], (what, miss)
            if what not in roots and what != 'bin/archive/field/buildmodel.gfpak':
                # a file two stages read is named once, for the first of them (the zones' name table: the spawns and the made world)
                first = next(st for st, _ in stages if any(w == what for _, w in all_.READS.get(st, [])))
                assert first in miss[0], (what, script, first, miss)
            if what not in roots:
                # a run of only the stages that never read it does not need it
                # a stage that reads a file inside this folder reads the folder too: taken away, it takes that file (make_romfs)
                others = [st for st in stages if not any(isinstance(w, str) and (w == what or w.startswith(what + '/')) for _, w in all_.READS.get(st[0], []))]
                assert all_.romfs_misses(root, others) == [], (what, all_.romfs_misses(root, others))


def test_preflight_takes_pikachus_or_eevees_spawns_file_and_names_both_when_neither_is_there():
    all_ = load('import_all')
    spawns = [('import_letsgo_spawns.py', True)]
    for pikachu in (True, False):
        with tempfile.TemporaryDirectory() as root:
            make_romfs(root, all_, pikachu=pikachu)
            assert all_.romfs_misses(root, spawns) == [], (pikachu, all_.romfs_misses(root, spawns))
    with tempfile.TemporaryDirectory() as root:
        make_romfs(root, all_)
        os.remove(os.path.join(root, 'bin', 'field', 'param', 'encount', 'encount_data_p.bin'))
        miss = all_.romfs_misses(root, spawns)
        assert len(miss) == 1 and 'encount_data_p.bin or bin/field/param/encount/encount_data_e.bin' in miss[0], miss


def test_a_dump_that_lacks_a_file_ends_main_with_a_named_sentence_before_any_stage_runs():
    all_ = load('import_all')
    with tempfile.TemporaryDirectory() as root:
        make_romfs(root, all_, skip=('bin/field/param/placement/table/ZoneNameHashTable.tbl',))
        try:
            all_.main(root, 'import_letsgo_spawns.py')
        except SystemExit as e:
            text = str(e)
        else:
            raise AssertionError('a dump with no name table was let through')
        assert 'ZoneNameHashTable.tbl' in text and 'import_letsgo_spawns.py' in text and 'does not look like' in text, text
        assert not os.path.exists(os.path.join(root, 'out')), 'nothing is written'


def test_preflight_names_the_first_miss_and_writes_nothing():
    all_ = load('import_all')
    with tempfile.TemporaryDirectory() as root:
        assert 'does not look like' in all_.preflight(root)[0], 'a folder with no bin/archive is not a RomFS root'
        make_romfs(root, all_)
        assert all_.preflight(root) == [], all_.preflight(root)
        assert 'no stage named' in all_.preflight(root, 'import_nothing.py')[0], 'an --only that names no stage is a miss'
        assert sorted(os.listdir(root)) == ['bin'], 'a preflight writes nothing'
    ran = subprocess.run([sys.executable, os.path.join(HERE, 'import_all.py'), '--preflight', os.path.join(tempfile.gettempdir(), 'no-such-romfs-xyz')],
                         capture_output=True, text=True)
    assert ran.returncode == 3 and ran.stdout.startswith('FAIL: '), (ran.returncode, ran.stdout)


if __name__ == '__main__':
    failed = 0
    for name, fn in sorted(globals().items()):
        if name.startswith('test_') and callable(fn):
            try:
                fn()
                print('ok  ', name)
            except Exception as e:  # noqa: BLE001
                failed += 1
                import traceback
                traceback.print_exc()
                print('FAIL', name, e)
    sys.exit(1 if failed else 0)


def test_a_quick_map_that_reads_no_earlier_map_runs_alone_first_and_the_files_are_the_same():
    order = ['a1', 'a2', 'b1', 'b2', 'c1', 'd1', 'e1']
    single = field_parts.partition(order, ())
    free_commit = par.free_commit
    par.free_commit = lambda: 1 << 50
    try:
        with tempfile.TemporaryDirectory() as plain, tempfile.TemporaryDirectory() as quick:
            files_plain, _ = run_fake(single, 4, plain)
            files_quick, lines = run_fake(single, 4, quick, first=('e1',))
    finally:
        par.free_commit = free_commit
    assert files_quick == files_plain, 'which part goes first changes no file'
    begun = [l.split(' ')[1] for l in lines if l.startswith('field: ')]
    assert begun[0] == 'e1', 'the quick map is the first to start: %s' % lines
    measured = lines.index(next(l for l in lines if l.startswith('field memory: e1 ')))
    assert min(i for i, l in enumerate(lines) if l.startswith('field: ') and l.split(' ')[1] != 'e1') > measured, 'nothing else starts before its peak is said: %s' % lines


def test_the_quick_map_is_not_taken_first_when_it_reads_an_earlier_map_or_an_update_asks():
    order = ['a1', 'a2', 'b1', 'b2', 'c1', 'd1', 'e1']
    single = field_parts.partition(order, ())
    with tempfile.TemporaryDirectory() as root:
        _, lines = run_fake(single, 1, root, first=('a2', 'e1'))      # a2 reads a1 (earlier): the next of the list, e1, is the first
    assert [l.split(' ')[1] for l in lines if l.startswith('field: ')][0] == 'e1'
    with tempfile.TemporaryDirectory() as root:
        _, lines = run_fake(single, 1, root, first=('a2',))      # none free: the table's order
    assert [l.split(' ')[1] for l in lines if l.startswith('field: ')][0] == 'a1'


def test_the_importer_names_the_quick_first_unit():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "FIRST_UNIT = ('route21_north',)" in src and 'first=FIRST_UNIT' in src
