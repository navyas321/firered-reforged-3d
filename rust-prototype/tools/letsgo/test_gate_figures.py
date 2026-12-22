"""setup-copy-rename (speed review 12-21, rec 6 and 9): each memory gate of the field importer keeps its own figure file, so the walls and the borders (units of
under 1 GB) no longer start from the wet rules' 19.4 GB and run one at a time, and a map gate no longer takes a walls worker's small peak as a map's figure.
Run: python -m pytest tools/letsgo/test_gate_figures.py"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import par  # noqa: E402


def gate_in(monkeypatch, tmp_path, name, base_figure=None):
    base = tmp_path / '.import-memory-import_letsgo_field.txt'
    if base_figure is not None:
        base.write_text(str(base_figure))
    monkeypatch.setenv(par.FIGURE_FILE_ENV, str(base))
    monkeypatch.delenv('FR3D_IMPORT_MEMORY', raising=False)
    return par.MemoryGate(name) if name else par.MemoryGate(), base


def test_a_named_gate_has_a_figure_file_of_its_own_beside_the_stage_file(monkeypatch, tmp_path):
    gate, base = gate_in(monkeypatch, tmp_path, 'walls')
    assert os.path.basename(gate.kept_file) == '.import-memory-import_letsgo_field-walls.txt'
    assert os.path.dirname(gate.kept_file) == os.path.dirname(str(base))


def test_a_gate_starts_from_its_own_figure_not_the_stage_file_or_another_gates(monkeypatch, tmp_path):
    (tmp_path / '.import-memory-import_letsgo_field-wet.txt').write_text(str(19_400_000_000))
    walls, base = gate_in(monkeypatch, tmp_path, 'walls', base_figure=19_400_000_000)
    assert walls.kept == 0, 'the wet rules\' 19.4 GB is not the walls\' figure'
    wet, _ = gate_in(monkeypatch, tmp_path, 'wet')
    assert wet.kept == 19_400_000_000


def test_a_gate_writes_only_its_own_file(monkeypatch, tmp_path):
    walls, base = gate_in(monkeypatch, tmp_path, 'walls')
    walls.measure(700_000_000)
    assert (tmp_path / '.import-memory-import_letsgo_field-walls.txt').read_text() == '700000000'
    assert not base.exists(), 'the stage file is left as it was'
    borders, _ = gate_in(monkeypatch, tmp_path, 'borders')
    assert borders.kept == 0


def test_a_gate_with_no_name_keeps_the_stage_file_as_before(monkeypatch, tmp_path):
    gate, base = gate_in(monkeypatch, tmp_path, None)
    assert gate.kept_file == str(base)


def test_the_field_importers_passes_name_their_gates():
    src = open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read()
    import re
    # (a pass runs bare, or wrapped in stopped.Guard so one map's failure is named and not fatal: either way it names its gate)
    for name, unit in (('walls', 'walls_unit'), ('borders', 'border_unit'), ('wet', 'wet_unit')):
        at = re.search(r"par\.run_ordered\((?:stopped\.Guard\('[a-z ]+', )?%s\b" % unit, src).start()
        assert f"gate='{name}'" in src[at:at + 500], name
    parts = open(os.path.join(HERE, 'field_parts.py'), encoding='utf-8').read()
    assert "par.MemoryGate('field-parts')" in parts
