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


# ---- the scenery's parts ----
V1 = ('route5', 'vermilion', 'route6', 'route11')


def test_the_parts_are_the_parts_they_always_were():
    order = ['viridian', 'route22', 'route25', 'route5', 'vermilion', 'route9', 'route10', 'lavender', 'route8', 'route7', 'celadon', 'rock_tunnel_1f']
    assert field_parts.partition(order, V1) == [['viridian', 'route22', 'route25'], ['route5', 'vermilion'],
                                                ['route9', 'route10', 'lavender', 'route8'], ['route7', 'celadon', 'rock_tunnel_1f']]
    assert field_parts.partition(['route9', 'route10'], V1) == [['route9', 'route10']], 'with no Route 25 everything is the first part'
    assert field_parts.partition([], V1) == []


NEIGHBOURS = {'a1': {'a2', 'z0'}, 'a2': {'a1'}, 'b1': {'a2'}, 'b2': {'c1'}, 'c1': {'b2', 'd1'}, 'd1': {'c1'}, 'e1': set()}


def test_a_part_waits_only_for_the_earlier_parts_beside_it():
    parts = [['a1', 'a2'], ['b1', 'b2'], ['c1'], ['d1'], ['e1']]
    got = field_parts.dependencies(parts, NEIGHBOURS)
    # b1 is beside a2 (part 0); b2 and c1 are beside each other but c1 is LATER than b2's part: part 1 does not wait for it; part 2 waits for 1
    assert got == {0: set(), 1: {0}, 2: {1}, 3: {2}, 4: set()}


FAKE_PART = '''
import json, os, sys, time, hashlib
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
    height = {'value': hashlib.sha256((m + json.dumps(seen)).encode()).hexdigest()[:12], 'saw': seen}
    json.dump(height, open(os.path.join(out, m + '_height.json'), 'w'))
    open(os.path.join(out, m + '_0.glb'), 'wb').write(b'glb' + m.encode() + json.dumps(seen).encode())
    made[m] = height
    manifest[m] = dict(scenes=[m + '_0.glb'], heights=m + '_height.json')
    json.dump(manifest, open(path, 'w'), indent=1)
'''


def run_fake(parts, capacity, root):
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
                                env=dict(os.environ, FAKE_NEIGHBOURS=json.dumps({m: sorted(n) for m, n in NEIGHBOURS.items()})))
    field_parts.run_parts(parts, NEIGHBOURS, out, work, launch, say=lines.append, workers=capacity, released=['z0'])
    return {n: open(os.path.join(out, n), 'rb').read() for n in sorted(os.listdir(out))}, lines


def test_several_parts_at_once_make_the_files_one_at_a_time_make():
    parts = [['a1', 'a2'], ['b1', 'b2'], ['c1'], ['d1'], ['e1']]
    with tempfile.TemporaryDirectory() as one, tempfile.TemporaryDirectory() as many:
        alone, lines_alone = run_fake(parts, 1, one)
        together, lines_together = run_fake(parts, 4, many)
    assert alone == together
    assert sorted(alone) == sorted(['scenery.json', 'z0_height.json', 'z0_0.glb'][:2] + [m + s for m in 'a1 a2 b1 b2 c1 d1 e1'.split() for s in ('_0.glb', '_height.json')])
    heights = {m: json.loads(alone[m + '_height.json']) for m in NEIGHBOURS}
    assert heights['a1']['saw'] == {'z0': 'released'}, 'a map is levelled to the released map beside it'
    assert heights['a2']['saw'] == {'a1': heights['a1']['value']}, 'and to the map of its own part made before it'
    assert heights['b1']['saw'] == {'a2': heights['a2']['value']}, 'and to a map of an earlier part, which a later part waits for'
    assert heights['b2']['saw'] == {}, 'a map beside a map of a LATER part sees nothing of it'
    assert heights['c1']['saw'] == {'b2': heights['b2']['value']}
    # the manifest lists the maps in the parts' order, the released map first
    assert list(json.loads(alone['scenery.json'])) == ['z0', 'a1', 'a2', 'b1', 'b2', 'c1', 'd1', 'e1']
    # Setup's progress lines: numbered by the maps begun so far, of all of them
    numbered = [l for l in lines_together if l.startswith('field: ')]
    assert sorted(int(l.split('(')[1].split(' ')[0]) for l in numbered) == list(range(1, 8)) and all(l.endswith('of 7)') for l in numbered)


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


def test_a_planned_map_is_waited_for_by_nothing():
    # After the plan pass every map of the first part has its height: its own part, and the parts beside it, wait for none of them.
    parts = [['a'], ['b'], ['c'], ['d']]
    near = {'a': {'b'}, 'b': {'a', 'c'}, 'c': {'b', 'd'}, 'd': {'c'}}
    assert field_parts.dependencies(parts, near) == {0: set(), 1: {0}, 2: {1}, 3: {2}}
    assert field_parts.dependencies(parts, near, planned={'a', 'b', 'c'}) == {0: set(), 1: set(), 2: set(), 3: set()}


def test_a_part_of_one_map_is_counted_smaller_than_a_part_of_four():
    gib = 1 << 30
    assert field_parts.part_memory(['a']) == 3 * gib // 2
    assert field_parts.part_memory(['a', 'b']) == 2 * gib
    assert field_parts.part_memory(['a', 'b', 'c', 'd']) == field_parts.PART_MEMORY == 4 * gib
    assert field_parts.part_memory(['a'] * 9) == field_parts.PART_MEMORY, 'never over the largest part'
    assert field_parts.part_memory([]) == field_parts.PART_FLOOR


def test_a_part_is_counted_by_the_size_it_measures_with_a_margin_and_no_4_gib_limit():
    gib = 1 << 30
    cells = {'small': 1024, 'ref': 4096, 'big': 16384, 'huge': 40000}
    assert field_parts.part_memory(['ref'], cells) == field_parts.PART_FLOOR == 3 * gib // 2     # 1.25 GiB measured, under the floor
    assert field_parts.part_memory(['big'], cells) == 5 * gib > field_parts.PART_MEMORY
    assert field_parts.part_memory(['ref'] * 4, cells) == 5 * gib, 'four maps of the reference size: 4 GiB measured, 1.25 over'
    assert field_parts.part_memory(['ref'] * 2, cells) == 5 * gib // 2, 'a part that measures smaller is held to it'
    assert field_parts.part_memory(['huge'], cells) == field_parts.PART_CEILING
    assert field_parts.part_memory(['small'], cells) == field_parts.PART_FLOOR, 'never under the floor'
    assert field_parts.part_memory(['ref', 'nowhere'], cells) == 2 * gib, 'a map not measured: counted by its maps, as before'


def test_the_memory_budget_holds_parts_back_by_their_own_size():
    """Parts of one map (1.5 GiB each) run four at once in 6 GiB; parts of four maps (4 GiB each) one at a time: the budget, not a flat
    4 GiB a part, decides (and one part always runs)."""
    gib = 1 << 30
    for part_maps, budget, most in ((1, 6 * gib, 4), (4, 6 * gib, 1), (4, 8 * gib, 2), (1, 1 * gib, 1)):
        parts = [['p%d_%d' % (i, j) for j in range(part_maps)] for i in range(6)]
        with tempfile.TemporaryDirectory() as root:
            out, work = os.path.join(root, 'out'), os.path.join(root, 'work')
            os.makedirs(out)
            live, peak = [0], [0]

            def launch(index, part, part_out, part_work, base):
                code = 'import time; time.sleep(0.4)'
                live[0] += 1
                peak[0] = max(peak[0], live[0])
                return subprocess.Popen([sys.executable, '-I', '-c', code], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
            real_poll = subprocess.Popen.poll

            def counting_poll(self):
                code = real_poll(self)
                if code is not None and getattr(self, '_counted', False) is False:
                    self._counted = True
                    live[0] -= 1
                return code
            subprocess.Popen.poll = counting_poll
            try:
                field_parts.run_parts(parts, {}, out, work, launch, say=lambda line: None, workers=6, budget=budget)
            finally:
                subprocess.Popen.poll = real_poll
        assert peak[0] == most, (part_maps, budget, peak[0])


def test_the_real_parts_of_an_order_run_as_many_at_once_as_the_free_memory_holds():
    """Through the real path of a run: the parts come from `partition` (as the importer makes them), `run_parts` starts them (each in a process of
    its own), and in 8 GiB the small parts run beside the big ones where a flat 4 GiB a part would have let two run: all four parts are made."""
    gib = 1 << 30
    order = ['viridian', 'route22', 'route25', 'route5', 'vermilion', 'route9', 'route10', 'lavender', 'route8', 'route7']
    parts = field_parts.partition(order, V1)
    assert [len(p) for p in parts] == [3, 2, 4, 1], parts
    assert [field_parts.part_memory(p) for p in parts] == [3 * gib, 2 * gib, 4 * gib, 3 * gib // 2]
    with tempfile.TemporaryDirectory() as root:
        out, work = os.path.join(root, 'out'), os.path.join(root, 'work')
        os.makedirs(out)
        made, live, peak = [], [0], [0]

        def launch(index, part, part_out, part_work, base):
            made.append(index)
            live[0] += 1
            peak[0] = max(peak[0], live[0])
            return subprocess.Popen([sys.executable, '-I', '-c', 'import time; time.sleep(0.4)'], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        real_poll = subprocess.Popen.poll

        def counting_poll(self):
            code = real_poll(self)
            if code is not None and getattr(self, '_counted', False) is False:
                self._counted = True
                live[0] -= 1
            return code
        subprocess.Popen.poll = counting_poll
        try:
            field_parts.run_parts(parts, {}, out, work, launch, say=lambda line: None, workers=4, budget=8 * gib)
        finally:
            subprocess.Popen.poll = real_poll
    assert sorted(made) == [0, 1, 2, 3], made
    assert peak[0] == 3, 'the three that fit (3 + 2 + 1.5 GiB) run together, the 4 GiB one after them: %d' % peak[0]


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
    field_seconds = [0.2]

    def runner(script, *args, started=None, env=None):
        with lock:
            log.append(('begin', script))
        time.sleep(field_seconds[0] if script == 'import_letsgo_field.py' else 0.02)
        with lock:
            log.append(('end', script))
    with tempfile.TemporaryDirectory() as root:
        mark = os.path.join(root, 'released.done')
        all_.run_together(stages, {s: [] for s in stages}, runner, mark)
        position = {event: i for i, event in enumerate(log)}
        for later, earlier in (('import_letsgo_trainers.py', 'import_letsgo_kit.py'), ('import_letsgo_pokemon.py', 'import_letsgo_trainers.py')):
            assert position[('begin', later)] > position[('end', earlier)], f'{later} needs {earlier} made'
        assert position[('begin', 'import_letsgo_kit.py')] > position[('end', 'import_letsgo_field.py')], 'with no mark the kit waits for the whole scenery stage'
        assert position[('end', 'import_letsgo_rooms.py')] < position[('end', 'import_letsgo_field.py')], 'a stage that needs nothing runs beside the scenery'
        # the scenery importer's mark lets the kit begin before the stage ends (stages look for it twice a second)
        log.clear()
        field_seconds[0] = 1.5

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
        try:
            all_.run_together(stages, {s: [] for s in stages}, failing, mark)
        except subprocess.CalledProcessError as e:
            assert e.returncode == 2
        else:
            raise AssertionError('a failed stage must stop the run')
        assert ('begin', 'import_letsgo_trainers.py') not in log and ('begin', 'import_letsgo_pokemon.py') not in log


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
