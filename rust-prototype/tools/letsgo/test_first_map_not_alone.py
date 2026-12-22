"""The line's and a first install's wet-rules and borders passes have no kept memory figure, so the pool ran their first (largest) map alone: Saffron's wet rules,
157 s with seven workers idle. Shipped figures stand in, as for the field parts."""
import pytest

import par


@pytest.mark.parametrize('gate', ['wet', 'borders'])
def test_a_second_map_starts_beside_the_first_where_nothing_is_kept(gate, monkeypatch):
    monkeypatch.delenv(par.FIGURE_FILE_ENV, raising=False)
    monkeypatch.delenv('FR3D_IMPORT_MEMORY', raising=False)
    monkeypatch.delenv('FR3D_IMPORT_MEMORY_FILE', raising=False)
    g = par.MemoryGate(gate)
    figure = g.figure_for(gate + ':saffron')
    assert figure and g.may_start(1, [], free=64 << 30, figure=g.figure_for(gate + ':cerulean'), running_figures=[figure])

