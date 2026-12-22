"""setup-memory-gate (speed review recs 1 to 3): the gate reserves each unit's OWN peak, a wet-rules map gets a process of its own, and the stages share one
budget. On made figures and made units; no game files. A pure speed-up: the files the units write are the same."""
import os
import sys
import tempfile

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_all  # noqa: E402
import par  # noqa: E402


@pytest.fixture(autouse=True)
def no_reserve(monkeypatch):
    """The made-up readings here weigh the figures alone; the reserve for other programs has its own test (test_memory_reserve)."""
    monkeypatch.setattr(par, 'RESERVE', 0)

GB = 1 << 30


class Held:
    def __init__(self, now, peak):
        self.now, self.peak = now, peak

    def read(self):
        return self.now, self.peak


def gate_with(units, tmp):
    """A gate that kept `units` ({name: bytes}) from an earlier run, and the largest of them as the old single figure."""
    path = os.path.join(tmp, '.import-memory-x.txt')
    par.write_figure(path, max(units.values()))
    par.write_units(path, units)
    old = os.environ.get(par.FIGURE_FILE_ENV)
    os.environ[par.FIGURE_FILE_ENV] = path
    try:
        return par.MemoryGate()
    finally:
        if old is None:
            os.environ.pop(par.FIGURE_FILE_ENV)
        else:
            os.environ[par.FIGURE_FILE_ENV] = old


def test_a_small_map_starts_beside_a_running_small_one_though_the_largest_ever_would_not_fit_twice(tmp_path):
    gate = gate_with({'small_a': int(0.8 * GB), 'small_b': int(0.8 * GB), 'route23': int(5.9 * GB)}, str(tmp_path))
    running = [Held(int(0.5 * GB), int(0.6 * GB))]
    free = 5 * GB
    assert not gate.may_start(1, running, free=free), 'the old rule: every map reserves the largest ever (5.9 GB): nothing starts beside the first'
    assert gate.may_start(1, running, free=free, figure=gate.figure_for('small_b'), running_figures=[gate.figure_for('small_a')], paired=True)


def test_a_big_map_still_waits_for_the_memory_its_own_figure_needs(tmp_path):
    gate = gate_with({'small_a': int(0.8 * GB), 'route23': int(5.9 * GB)}, str(tmp_path))
    running = [Held(int(0.5 * GB), int(0.6 * GB))]
    big = gate.figure_for('route23')
    assert big == int(5.9 * GB * par.MARGIN)
    assert not gate.may_start(1, running, free=5 * GB, figure=big, running_figures=[gate.figure_for('small_a')], paired=True)
    assert gate.may_start(1, running, free=8 * GB, figure=big, running_figures=[gate.figure_for('small_a')], paired=True)


def test_a_running_map_reserves_its_own_figure_not_the_largest(tmp_path):
    gate = gate_with({'small_a': int(0.8 * GB), 'mid': int(2 * GB), 'route23': int(5.9 * GB)}, str(tmp_path))
    own = gate.figure_for('route23')
    running = [Held(int(1 * GB), int(1 * GB))]
    # the running map is the big one: it may still take own - 1 GB, so a 1 GB map needs that much more free
    need = (own - GB) + gate.figure_for('small_a')
    assert not gate.may_start(1, running, free=need - 1, figure=gate.figure_for('small_a'), running_figures=[own], paired=True)
    assert gate.may_start(1, running, free=need, figure=gate.figure_for('small_a'), running_figures=[own], paired=True)


def test_a_part_with_a_map_of_no_kept_figure_takes_the_largest_as_before(tmp_path):
    gate = gate_with({'small_a': int(0.8 * GB), 'route23': int(5.9 * GB)}, str(tmp_path))
    assert gate.figure_for('small_a', 'new_map') is None
    assert gate.figure_for() is None
    assert not gate.may_start(1, [Held(0, 0)], free=5 * GB, figure=gate.figure_for('new_map')), 'no figure of its own: the kept largest (5.9 GB) applies'


def test_a_units_own_peak_is_kept_by_name_for_the_next_run(tmp_path):
    path = str(tmp_path / '.import-memory-y.txt')
    old = os.environ.get(par.FIGURE_FILE_ENV)
    os.environ[par.FIGURE_FILE_ENV] = path
    try:
        gate = par.MemoryGate()
        gate.measure(3 * GB, unit='celadon')
        gate.measure(5 * GB, unit='route23')
        again = par.MemoryGate()
    finally:
        if old is None:
            os.environ.pop(par.FIGURE_FILE_ENV)
        else:
            os.environ[par.FIGURE_FILE_ENV] = old
    assert again.own == {'celadon': 3 * GB, 'route23': 5 * GB}
    assert again.kept == 5 * GB, 'the single kept figure is still the largest'


def test_the_budget_follows_the_stages_still_running_and_a_stage_that_ends_gives_its_share_to_the_others(tmp_path, monkeypatch):
    both = ('import_letsgo_field.py', 'import_letsgo_rooms.py')
    files = import_all.write_shares(str(tmp_path), 20 * GB, both)
    read = lambda s: int(open(files[s]).read())
    assert read('import_letsgo_field.py') == int(20 * GB * 0.65) and read('import_letsgo_rooms.py') == int(20 * GB * 0.3)
    import_all.write_shares(str(tmp_path), 20 * GB, ('import_letsgo_rooms.py',))
    assert read('import_letsgo_rooms.py') == int(20 * GB * 0.6), 'the field is done: the rooms take the share a stage alone takes'
    monkeypatch.setenv('FR3D_IMPORT_MEMORY', str(int(20 * GB * 0.3)))
    monkeypatch.setenv('FR3D_IMPORT_MEMORY_FILE', files['import_letsgo_rooms.py'])
    assert par.MemoryGate().current_share() == int(20 * GB * 0.6), 'the gate reads the file at every start, not the figure it began with'
    monkeypatch.setenv('FR3D_IMPORT_MEMORY_FILE', str(tmp_path / 'none.txt'))
    assert par.MemoryGate().current_share() == int(20 * GB * 0.3), 'no file that reads: the figure at the start'


def make_file(unit):
    """A unit that writes a file of its own (deterministic bytes), as the importers' units do."""
    folder, name = unit
    with open(os.path.join(folder, name + '.bin'), 'wb') as f:
        f.write((name * 1000).encode())
    return name


def test_the_files_the_units_write_are_the_same_gated_by_their_own_figures_and_not(tmp_path, monkeypatch):
    names = ['m%02d' % i for i in range(12)]
    folders = []
    for kind in ('plain', 'keyed'):
        folder = tmp_path / kind
        folder.mkdir()
        folders.append(folder)
        monkeypatch.setenv('FR3D_IMPORT_WORKERS', '3')
        units = [(str(folder), n) for n in names]
        if kind == 'plain':
            got = par.run_ordered(make_file, units, memory=True)
        else:
            monkeypatch.setenv(par.FIGURE_FILE_ENV, str(tmp_path / '.import-memory-z.txt'))
            got = par.run_ordered(make_file, units, memory=True, unit_key=lambda u: 'wet:' + u[1], fresh=True)
        assert got == names, 'the results come back in the units\' order'
    assert sorted(os.listdir(folders[0])) == sorted(os.listdir(folders[1]))
    for n in names:
        assert (folders[0] / (n + '.bin')).read_bytes() == (folders[1] / (n + '.bin')).read_bytes()
    assert set(par.read_units(str(tmp_path / '.import-memory-z.txt'))) == {'wet:' + n for n in names}, 'each map\'s own peak was kept under its name'


@pytest.mark.skipif(sys.version_info < (3, 11), reason="max_tasks_per_child needs Python 3.11 (Setup's own is 3.12)")
def test_a_fresh_pool_gives_each_unit_a_process_of_its_own():
    assert par.pool(2, fresh=True)._max_tasks_per_child == 1
    assert par.pool(2)._max_tasks_per_child is None
