"""What Setup tells a player when the PC may be too small for the scenery step, and the stop a MemoryError gives (row setup-says-too-little-memory-before-fiel).

usage: python -I tools/letsgo/test_memory_note.py        (or pytest)
The peaks are the REAL ones: the "field memory:" lines of the whole field import of ticket 20261213-232215-9420 (a part's peak commit, one map to
a part; the first 44 maps it measured), not made-up figures.
"""
import contextlib
import importlib.util
import io
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import par  # noqa: E402
import field_parts  # noqa: E402

GB = 1 << 30
REAL_PEAKS = [
    ("viridian", 4338614272),
    ("ssanne_exterior", 1645199360),
    ("altering_cave", 1440407552),
    ("dotted_hole_1f", 1457131520),
    ("dotted_hole_b1f", 1426194432),
    ("dotted_hole_b2f", 1426313216),
    ("dotted_hole_b3f", 1430425600),
    ("dotted_hole_b4f", 1429962752),
    ("dotted_hole_sapphire_room", 1455878144),
    ("icefall_cave_1f", 1329176576),
    ("icefall_cave_b1f", 1329614848),
    ("icefall_cave_back", 1329786880),
    ("icefall_cave_entrance", 1330483200),
    ("kindle_road_ember_spa", 1269211136),
    ("route21_north", 3002114048),
    ("lost_cave_entrance", 1444966400),
    ("lost_cave_room1", 1444929536),
    ("lost_cave_room10", 1440190464),
    ("lost_cave_room11", 1439289344),
    ("route21_south", 1244741632),
    ("lost_cave_room12", 1439510528),
    ("lost_cave_room13", 1440690176),
    ("lost_cave_room14", 1439526912),
    ("lost_cave_room2", 1445658624),
    ("lost_cave_room3", 1444626432),
    ("lost_cave_room4", 1444052992),
    ("lost_cave_room5", 1445244928),
    ("lost_cave_room6", 1445801984),
    ("viridian_forest", 3743604736),
    ("lost_cave_room7", 1444212736),
    ("lost_cave_room8", 1444605952),
    ("lost_cave_room9", 1445822464),
    ("mt_ember_ruby_path_1f", 1272946688),
    ("mt_ember_ruby_path_b1f", 1270116352),
    ("mt_ember_ruby_path_b1f_stairs", 1268813824),
    ("mt_ember_ruby_path_b2f", 1269518336),
    ("mt_ember_ruby_path_b2f_stairs", 1270730752),
    ("route7", 4464754688),
    ("safari_zone_center", 5730852864),
    ("digletts_cave_north_entrance", 2328981504),
    ("digletts_cave_b1f", 1418964992),
    ("pewter", 3149070336),
    ("digletts_cave_south_entrance", 2328539136),
    ("route3", 2324217856),
]
# The largest map of the whole run of 1.3.2 (runs/line-1.3.2/log.txt), the line FIELD_LARGEST_PEAK stands for.
LARGEST_LINE = 'field memory: route23 6148087808 bytes at most'


def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name + '.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Held:
    """What par.ProcessMemory gives for one running worker: (holds now, the most it has held)."""

    def __init__(self, now, peak):
        self.now, self.peak = now, peak

    def read(self):
        return self.now, self.peak


def test_the_biggest_map_figure_is_the_largest_real_peak():
    assert len(REAL_PEAKS) == 44
    # changed 12-21: the figure was the largest of these (safari_zone_center, 5.73 GB); the run of 1.3.2 measured more, so it is read from that run's own line
    name, peak = field_parts.MEMORY_LINE.match(LARGEST_LINE).groups()
    assert (name, int(peak)) == ('route23', par.FIELD_LARGEST_PEAK)
    assert max(p for _, p in REAL_PEAKS) < par.FIELD_LARGEST_PEAK


def test_setup_says_so_when_the_share_of_free_memory_is_under_the_biggest_map():
    share = 0.65
    # 8 GB free: 5.2 GB of it is the share, under the 5.73 GiB the biggest map needs: the note says how much is free, what it needs and what to do
    note = par.memory_note(8 * GB, share)
    assert note is not None and note.startswith('memory: ')
    assert '8.0 GB of memory free' in note and 'about 5.7 GB at its peak' in note and 'Close other programs' in note and 'Setup goes on' in note
    # 3 GB free (an 8 GB PC in use): said too
    assert par.memory_note(3 * GB, share) is not None
    # 10 GB free: 6.5 GB is enough for the biggest map: nothing is said; 64 GB too; and memory that could not be read (0) says nothing
    assert par.memory_note(10 * GB, share) is None
    assert par.memory_note(64 * GB, share) is None
    assert par.memory_note(0, share) is None
    # the line between the two is exactly the biggest map's peak over the share
    edge = int(par.FIELD_LARGEST_PEAK / share)
    assert par.memory_note(edge - 2, share) is not None and par.memory_note(edge + 2, share) is None


def test_the_gate_with_the_real_peaks_runs_one_big_map_at_a_time_in_a_16_gb_share_and_many_in_none():
    os.environ.pop('FR3D_IMPORT_MEMORY', None)
    smallest = sorted(p for _, p in REAL_PEAKS)[:4]
    biggest = max(p for _, p in REAL_PEAKS)
    # a 16 GB PC with 10 GB free: the field share is 0.65 of that
    os.environ['FR3D_IMPORT_MEMORY'] = str(int(10 * GB * 0.65))
    try:
        gate = par.MemoryGate()
        assert gate.may_start(0, [])                                   # a lone unit always starts
        assert not gate.may_start(1, [Held(1 * GB, 1 * GB)])           # nothing measured yet: the first runs alone
        for p in smallest:
            gate.measure(p)
        assert gate.may_start(1, [Held(smallest[0], smallest[0])], free=40 * GB)        # small maps measured: a second starts
        gate.measure(biggest)                                          # then the biggest is measured
        assert not gate.may_start(1, [Held(biggest, biggest)], free=40 * GB), 'with the biggest peak measured no second map starts in a 6.5 GB share'
        assert not gate.may_start(1, [Held(1 * GB, 1 * GB)], free=40 * GB)
    finally:
        del os.environ['FR3D_IMPORT_MEMORY']
    # our own proof job: no share, 64 GB PC: the real peaks let several start (the 27.6 GB seen in the job)
    gate = par.MemoryGate()
    for _, p in REAL_PEAKS:
        gate.measure(p)
    running = [Held(biggest, biggest)] * 5
    assert gate.may_start(5, running, free=50 * GB)
    # and with only 5 GB of commit left (under the biggest peak) the gate refuses a second
    assert not gate.may_start(1, [Held(biggest, biggest)], free=5 * GB)


def test_a_memory_error_in_a_map_ends_with_a_named_cause():
    def out_of_memory():
        raise MemoryError()
    os.environ.pop('FR3D_FIELD_COLLECT', None)
    try:
        field_parts.attempt('safari_zone_center', out_of_memory)
        raise AssertionError('a MemoryError must stop the run')
    except MemoryError as e:
        text = str(e)
        assert text.startswith('field: safari_zone_center ran out of memory'), text
        assert 'close other programs' in text and 'run Setup again' in text
    # stop-named-not-fatal: collecting is always on, but a MemoryError is no map's own: it stops the run with or without the old switch (a test of the old switch's listing is gone)


def test_a_room_that_runs_out_of_memory_is_named_not_bare():
    rooms = load('import_letsgo_rooms')

    def broken(run, room, lines):
        raise MemoryError()
    rooms.make_one_room = broken
    made = rooms._make_one({'map': 'SafariZone_Office'})
    assert made['short'], 'once, beside the others: it is made again alone'
    try:
        rooms.again_alone([{'map': 'SafariZone_Office'}], [made], rooms._make_one, lambda line: None)
        raise AssertionError('a MemoryError alone must stop the run')
    except MemoryError as e:
        assert str(e).startswith('rooms: SafariZone_Office ran out of memory'), str(e)


def test_run_together_says_the_note_once_before_the_field_stage_and_goes_on():
    all_ = load('import_all')
    ran = []

    def runner(script, *args, started=None, env=None):
        ran.append(script)
    free = par.free_memory
    par.free_memory = lambda: 8 * GB
    try:
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            all_.run_together(['import_letsgo_rooms.py', 'import_letsgo_field.py'], {s: [] for s in ('import_letsgo_rooms.py', 'import_letsgo_field.py')}, runner, os.path.join(HERE, 'no-such-mark'))
        assert out.getvalue().count('memory: this PC has about 8.0 GB of memory free') == 1
        assert sorted(ran) == ['import_letsgo_field.py', 'import_letsgo_rooms.py'], 'Setup goes on'
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            all_.run_together(['import_letsgo_rooms.py'], {'import_letsgo_rooms.py': []}, runner, os.path.join(HERE, 'no-such-mark'))
        assert 'memory:' not in out.getvalue(), 'no scenery step, no note'
        par.free_memory = lambda: 64 * GB
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            all_.run_together(['import_letsgo_field.py'], {'import_letsgo_field.py': []}, runner, os.path.join(HERE, 'no-such-mark'))
        assert 'memory:' not in out.getvalue(), 'enough memory, nothing said'
    finally:
        par.free_memory = free


def test_a_heavy_stage_alone_takes_the_others_share_too():
    # speed review 12-14 (owner's OK): an update that remakes only named rooms ran them one at a time under the rooms' 0.3 share.
    all_ = load('import_all')
    field, rooms, kit = 'import_letsgo_field.py', 'import_letsgo_rooms.py', 'import_letsgo_kit.py'
    assert all_.share_of(rooms, [rooms]) == all_.ALONE_SHARE == 0.6, 'the rooms alone: twice their 0.3'
    assert all_.share_of(field, [field, kit]) == 0.65, 'the scenery alone keeps its own larger share; the kit is no heavy stage'
    assert all_.share_of(rooms, [field, rooms]) == 0.3 and all_.share_of(field, [field, rooms]) == 0.65, 'both: the split as before'
    assert all_.share_of(kit, [field, kit]) == 0.25
    assert all_.figure_file(rooms, ['romfs', os.path.join('assets', 'letsgo')]) == os.path.join('assets', 'letsgo', '.import-memory-import_letsgo_rooms.txt')
    assert all_.figure_file('import_letsgo_trainers.py', ['romfs']) is None, 'a stage that takes no folder keeps no figure'
    given = {}

    def runner(script, *args, started=None, env=None):
        given[script] = env
    free = par.free_memory
    par.free_memory = lambda: 20 * GB
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            all_.run_together([rooms], {rooms: ['romfs', 'out']}, runner, os.path.join(HERE, 'no-such-mark'))
    finally:
        par.free_memory = free
    assert given[rooms]['FR3D_IMPORT_MEMORY'] == str(int(20 * GB * 0.6))
    assert given[rooms][par.FIGURE_FILE_ENV] == os.path.join('out', '.import-memory-import_letsgo_rooms.txt')


def test_a_kept_figure_lets_the_second_unit_start_before_this_run_measures_one():
    import tempfile
    folder = tempfile.mkdtemp()
    path = os.path.join(folder, '.import-memory-import_letsgo_field.txt')
    old = {k: os.environ.pop(k, None) for k in ('FR3D_IMPORT_MEMORY', par.FIGURE_FILE_ENV)}
    try:
        running = [Held(1 * GB, 1 * GB)]
        assert not par.MemoryGate().may_start(1, running, free=64 * GB), 'no kept figure: the first unit runs alone, as before'
        os.environ[par.FIGURE_FILE_ENV] = path
        gate = par.MemoryGate()
        assert gate.kept == 0 and not gate.may_start(1, running, free=64 * GB), 'no file yet: as before'
        gate.measure(3 * GB)
        assert par.read_figure(path) == 3 * GB, 'the most a unit held is kept for the next run'
        gate.measure(2 * GB)
        assert par.read_figure(path) == 3 * GB, 'only ever the largest'
        nxt = par.MemoryGate()
        assert nxt.kept == 3 * GB
        assert nxt.may_start(1, running, free=64 * GB), 'the kept figure stands in until this run measures a unit'
        assert not nxt.may_start(1, running, free=(3 * GB - 1 * GB) + 3 * GB - 1), 'the kept figure is checked against the free commit'
        nxt.measure(1 * GB)
        # once measured, this run's own figure decides (1 GB here, not the kept 3 GB)
        assert nxt.may_start(1, [Held(1 * GB, 1 * GB)], free=1 * GB), 'this run measured 1 GB a unit: 1 GB free lets one more start'
        assert par.read_figure(path) == 3 * GB, 'a smaller run keeps the larger figure'
        with open(path, 'w') as f:
            f.write('not a number')
        assert par.MemoryGate().kept == 0, 'an unreadable file is no figure'
    finally:
        for k, v in old.items():
            os.environ.pop(k, None)
            if v is not None:
                os.environ[k] = v


if __name__ == '__main__':
    for name, fn in sorted(globals().items()):
        if name.startswith('test_') and callable(fn):
            fn()
            print('ok', name)


def test_the_world_stage_that_stops_beside_other_stages_waits_for_them_and_runs_once_more(tmp_path):
    """Its guard stops it while the other stages hold the PC's memory; a failed stage ends every other, and the whole part was lost."""
    import subprocess
    import threading
    import time
    import pytest
    all_ = load('import_all')
    world, rooms = 'import_letsgo_world.py', 'import_letsgo_rooms.py'
    log, stopped_once, always = [], threading.Event(), []

    def runner(script, *args, started=None, env=None):
        if script == world:
            log.append('world')
            if always or log.count('world') == 1:
                stopped_once.set()
                raise subprocess.CalledProcessError(1, script)
        else:
            assert stopped_once.wait(10)
            time.sleep(0.2)      # still running when the world stopped
            log.append('rooms made')

    def go():
        all_.run_together([world, rooms], {world: [], rooms: []}, runner, str(tmp_path / 'mark'))
    go()
    assert log == ['world', 'rooms made', 'world']
    log.clear()
    stopped_once.clear()
    always.append(True)
    with pytest.raises(subprocess.CalledProcessError):      # alone it still stops: the run does
        go()
    assert log == ['world', 'rooms made', 'world']
