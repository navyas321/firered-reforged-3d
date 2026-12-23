"""bd-models-beside: two importers at once (Setup runs Brilliant Diamond's beside Let's Go's) see each other's memory through one folder of
claims under a lock, and Brilliant Diamond takes few workers while Let's Go runs.
usage: python -m pytest -q test_import_claims.py"""
import subprocess
import sys

import pytest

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
    mine = claims / ('claim-%d.txt' % par.os.getpid())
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


def test_an_importer_with_nothing_running_starts_one_whatever_is_claimed(claims, other):
    (claims / ('claim-%d.txt' % other)).write_text(str(600 * GB))
    assert ask(par.MemoryGate(), running=0)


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
