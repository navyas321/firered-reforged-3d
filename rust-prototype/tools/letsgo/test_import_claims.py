"""bd-models-beside: two importers at once (Setup runs Brilliant Diamond's beside Let's Go's) see each other's memory through one folder of
claims under a lock, and Brilliant Diamond takes few workers while Let's Go runs.
usage: python -m pytest -q test_import_claims.py"""
import os
import subprocess
import sys

import pytest

import import_all
import par

GB = 1 << 30


class Held:
    def __init__(self, now, peak):
        self.now, self.peak = now, peak

    def read(self):
        return self.now, self.peak


@pytest.fixture
def other():
    """A live process standing in for the other importer."""
    proc = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'])
    yield proc.pid
    proc.kill()
    proc.wait()


@pytest.fixture
def claims(monkeypatch, tmp_path):
    folder = tmp_path / 'claims'
    folder.mkdir()
    monkeypatch.setenv('FR3D_IMPORT_CLAIMS', str(folder))
    monkeypatch.delenv('FR3D_IMPORT_BESIDE', raising=False)
    monkeypatch.delenv('FR3D_IMPORT_MEMORY', raising=False)
    monkeypatch.delenv('FR3D_IMPORT_MEMORY_FILE', raising=False)
    monkeypatch.delenv('FR3D_IMPORT_RESERVE_GB', raising=False)
    return folder


def ask(gate, running=1, free=8 * GB, figure=4 * GB):
    return gate.may_start(running, [Held(figure, figure)] * running, free=free, figure=figure, running_figures=[figure] * running)


def test_what_the_other_importer_claims_is_not_counted_as_free(claims, other):
    assert ask(par.MemoryGate())
    (claims / ('claim-%d.txt' % other)).write_text(str(6 * GB))
    assert not ask(par.MemoryGate())


def test_a_start_is_claimed_and_let_go(claims):
    gate = par.MemoryGate()
    assert gate.may_start(1, [Held(1 * GB, 1 * GB)], free=64 * GB, figure=4 * GB, running_figures=[3 * GB])
    mine = claims / ('claim-%d.txt' % os.getpid())
    assert int(mine.read_text()) == (3 - 1) * GB + 4 * GB, 'what the running worker may still take, and the new unit'
    gate.release()
    assert not mine.exists()


def test_an_ended_process_claims_nothing(claims):
    proc = subprocess.Popen([sys.executable, '-c', 'pass'])
    proc.wait()
    left = claims / ('claim-%d.txt' % proc.pid)
    left.write_text(str(60 * GB))
    assert ask(par.MemoryGate())
    assert not left.exists()


def test_a_unit_starts_unmeasured_only_while_no_claim_is_open(claims, other):
    assert ask(par.MemoryGate(), running=0, free=GB), 'nothing claimed: one always starts, so the run cannot stand'
    open_claim = claims / ('claim-%d.txt' % other)
    open_claim.write_text(str(6 * GB))
    assert not ask(par.MemoryGate(), running=0), '8 GB free, 6 of them claimed: a 4 GB unit waits for the other importer'
    assert ask(par.MemoryGate(), running=0, free=11 * GB)
    open_claim.write_text('0')
    assert ask(par.MemoryGate(), running=0, free=GB), 'a claim of nothing is no claim'


def test_the_scenery_and_the_rooms_never_start_two_units_on_the_same_free_memory(claims):
    """Two importers' processes, each with one unit of 4 GB to start and 6 GB free: the first claims it, the second is held until the first lets go."""
    code = ('import sys, par\n'
            'gate = par.MemoryGate()\n'
            'print(gate.may_start(0, [], free=6 << 30, figure=4 << 30, running_figures=[]), flush=True)\n'
            'sys.stdin.readline()\n'
            'gate.release()\n')
    first = subprocess.Popen([sys.executable, '-c', code], cwd=os.path.dirname(os.path.abspath(par.__file__)), stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        assert first.stdout.readline().strip() == 'True'
        second = par.MemoryGate()
        assert not ask(second, running=0, free=6 * GB)
        first.communicate('go\n', timeout=60)
        assert ask(second, running=0, free=6 * GB)
    finally:
        first.kill()


def test_a_pooled_gate_without_figures_of_its_own_claims_what_it_starts(claims, monkeypatch):
    # the rooms' and the Pokemon's branch: one figure, the largest any worker has held
    gate = par.MemoryGate()
    gate.measure(2 * GB)
    assert gate.may_start(1, [Held(GB, 2 * GB), Held(GB, 2 * GB)], free=64 * GB)
    mine = claims / ('claim-%d.txt' % os.getpid())
    assert int(mine.read_text()) == 2 * GB, 'the running unit and the new one may each still grow by 1 GB'


def test_the_importers_stages_share_one_claims_folder_and_no_fixed_part_of_the_pc(monkeypatch, tmp_path):
    monkeypatch.delenv('FR3D_IMPORT_CLAIMS', raising=False)
    monkeypatch.delenv('FR3D_IMPORT_MEMORY', raising=False)
    monkeypatch.setattr(import_all.par, 'free_memory', lambda: 20 * GB)
    seen = []

    def runner(script, *args, started=None, env=None):
        assert 'FR3D_IMPORT_MEMORY' not in env and 'FR3D_IMPORT_MEMORY_FILE' not in env
        assert os.path.isdir(env['FR3D_IMPORT_CLAIMS'])
        seen.append(env['FR3D_IMPORT_CLAIMS'])

    scripts = ['import_letsgo_field.py', 'import_letsgo_battle.py']
    import_all.run_together(scripts, {s: [] for s in scripts}, runner=runner, mark=str(tmp_path / 'mark'))
    assert len(seen) == 2 and seen[0] == seen[1] and not os.path.exists(seen[0])
    # Setup's own folder (Brilliant Diamond beside) is the one used, and left to Setup
    monkeypatch.setenv('FR3D_IMPORT_CLAIMS', str(tmp_path))
    seen.clear()
    import_all.run_together(scripts, {s: [] for s in scripts}, runner=runner, mark=str(tmp_path / 'mark'))
    assert seen == [str(tmp_path)] * 2 and tmp_path.is_dir()


@pytest.mark.parametrize('total, most', [(16, 1), (32, 2)])
def test_beside_lets_go_few_units_run(claims, monkeypatch, tmp_path, total, most):
    marker = tmp_path / 'letsgo-runs'
    marker.write_text('x')
    monkeypatch.setenv('FR3D_IMPORT_BESIDE', str(marker))
    monkeypatch.setattr(par, 'total_memory', lambda: total * GB - GB // 2)
    gate = par.MemoryGate()
    for running in range(5):
        assert ask(gate, running, free=640 * GB, figure=GB) == (running < most), running
    marker.unlink()      # Let's Go has ended: all that memory allows
    assert ask(gate, 4, free=640 * GB, figure=GB)


def test_workers_beside_lets_go_run_at_idle_priority(monkeypatch, tmp_path):
    marker = tmp_path / 'letsgo-runs'
    monkeypatch.setenv('FR3D_IMPORT_BESIDE', str(marker))
    assert par.priority_class() == 0x4000, "Let's Go has ended: below normal, as every importer"
    marker.write_text('x')
    assert par.priority_class() == 0x40
