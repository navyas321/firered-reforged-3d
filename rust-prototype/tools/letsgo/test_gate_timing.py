"""D-1466/D-1467: setup-log.txt must say why a stage was slow: what each memory-gated pool did (how many at once, what held it back), the
share a run is held to by hand, and no half clock lines from the processes of single maps."""
import re

import par
import step_clock

GB = 1 << 30


def nothing(unit):
    import time
    time.sleep(0.2)
    return unit


def test_a_gated_pool_says_how_many_ran_at_once_and_what_held_it(monkeypatch, capsys, tmp_path):
    monkeypatch.setenv(par.FIGURE_FILE_ENV, str(tmp_path / 'figure.txt'))
    monkeypatch.setenv('FR3D_IMPORT_MEMORY', '1')      # a share nothing fits: one unit at a time, held by the memory gate
    monkeypatch.delenv('FR3D_IMPORT_MEMORY_FILE', raising=False)
    assert par.run_ordered(nothing, [1, 2, 3], n=2, memory=True, gate='rooms') == [1, 2, 3]
    line, = [l for l in capsys.readouterr().out.splitlines() if ' timing: ' in l]
    m = re.fullmatch(r'rooms timing: 3 units, (\d+\.\d) at once on average, held (\d+) s for a free worker, (\d+\.\d) s by the memory gate; '
                     r'largest unit \d+\.\d GB, share 0\.0 GB', line.replace('held 0.0 s for', 'held 0 s for'))
    assert m and float(m.group(1)) <= 1.0 and float(m.group(3)) > 0, line


def test_a_pool_with_no_gate_name_is_named_by_its_unit(monkeypatch, capsys, tmp_path):
    monkeypatch.setenv(par.FIGURE_FILE_ENV, str(tmp_path / 'figure.txt'))
    monkeypatch.delenv('FR3D_IMPORT_MEMORY', raising=False)
    monkeypatch.delenv('FR3D_IMPORT_MEMORY_FILE', raising=False)
    par.run_ordered(nothing, [1, 2], n=2, memory=True)
    assert 'nothing timing: 2 units, ' in capsys.readouterr().out


def test_a_single_maps_process_prints_no_clock_lines(monkeypatch, capsys):
    monkeypatch.delenv('FR3D_LETSGO_FIELD_BASE', raising=False)
    step_clock.run_timeline().to('update plan')
    assert capsys.readouterr().out.startswith('field clock: update plan began ')
    monkeypatch.setenv('FR3D_LETSGO_FIELD_BASE', 'x')      # field_parts sets it for the process that makes one part of a run
    part = step_clock.run_timeline()
    part.to('door pictures')
    part.to('update plan')
    part.end()
    assert capsys.readouterr().out == ''
