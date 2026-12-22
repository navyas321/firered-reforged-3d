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
