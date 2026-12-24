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
# The 12 maps of the whole field import of ticket 20261213-232215-9420 that had said their "steps (s): ... total N s" line (and their "field memory:" line)
# when it was read: (map, seconds, peak commit in bytes). Real figures, not made-up ones.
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
