"""import-memory-stop: the gate leaves FR3D_IMPORT_RESERVE_GB for other programs beside each unit it starts; unset, nothing."""
import par

GB = 1 << 30


class Held:
    def __init__(self, now, peak):
        self.now, self.peak = now * GB, peak * GB

    def read(self):
        return self.now, self.peak


def test_a_unit_starts_only_with_the_reserve_left_over(monkeypatch):
    monkeypatch.delenv('FR3D_IMPORT_MEMORY', raising=False)
    monkeypatch.delenv('FR3D_IMPORT_FIGURE_FILE', raising=False)
    monkeypatch.setenv('FR3D_IMPORT_RESERVE_GB', '6')
    gate = par.MemoryGate()
    gate.measure(3 * GB)
    workers = [Held(1, 3)]      # may still take 2 GB
    assert not gate.may_start(1, workers, free=10 * GB, figure=3 * GB), '10 less 2 less 3 leaves 5'
    assert gate.may_start(1, workers, free=11 * GB, figure=3 * GB), '6 are left'
    assert gate.may_start(0, [], free=1 * GB), 'with nothing running a unit always starts'
    monkeypatch.delenv('FR3D_IMPORT_RESERVE_GB')
    assert gate.may_start(1, workers, free=10 * GB, figure=3 * GB), 'a player has no reserve set'


def test_a_second_unit_leaves_the_physical_memory_asked_for(monkeypatch):
    """The page file adds to the commit: 24 GB of it were free with 1 GB of memory left to the games and compiles beside a world run (12-28)."""
    monkeypatch.delenv('FR3D_IMPORT_MEMORY', raising=False)
    monkeypatch.delenv('FR3D_IMPORT_FIGURE_FILE', raising=False)
    monkeypatch.delenv('FR3D_IMPORT_RESERVE_GB', raising=False)
    monkeypatch.setattr(par, 'free_memory', lambda: 10 * GB)
    gate = par.MemoryGate()
    gate.measure(3 * GB)
    workers = [Held(1, 3)]      # may still take 2 GB
    for figure in (3 * GB, None):      # with a figure of its own, and with the one figure for all
        monkeypatch.setenv('FR3D_IMPORT_KEEP_FREE_GB', '6')
        assert not gate.may_start(1, workers, free=60 * GB, figure=figure), '10 less 2 less 3 leaves 5'
        assert gate.may_start(0, [], free=60 * GB, figure=figure), 'with nothing running a unit always starts'
        monkeypatch.setenv('FR3D_IMPORT_KEEP_FREE_GB', '5')
        assert gate.may_start(1, workers, free=60 * GB, figure=figure), '5 are left'
        monkeypatch.delenv('FR3D_IMPORT_KEEP_FREE_GB')
        monkeypatch.setattr(par, 'free_memory', lambda: 0)
        assert gate.may_start(1, workers, free=60 * GB, figure=figure), 'a player has none set'
        monkeypatch.setattr(par, 'free_memory', lambda: 10 * GB)
