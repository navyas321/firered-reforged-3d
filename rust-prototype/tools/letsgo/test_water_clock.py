"""The water pass says when each of its steps began and ended (the whole step took 31 minutes of a run and no line said which part of it did)."""
import json

import import_letsgo_field as field


def test_every_step_of_the_water_pass_says_its_clock(tmp_path, monkeypatch, capsys):
    (tmp_path / 'scenery.json').write_text('{}', encoding='utf-8')
    for name in ('under_neighbour_buildings', 'over_neighbour_pass', 'one_level_per_body', 'write_walls'):
        monkeypatch.setattr(field, name, lambda *a, **k: None)
    monkeypatch.setattr(field, 'world', lambda: {})
    monkeypatch.setattr(field.late_bare, 'run', lambda *a, **k: None)
    monkeypatch.setattr(field.far_reach, 'run', lambda *a, **k: None)
    field.water_then_walls(str(tmp_path), None, log=print)
    lines = capsys.readouterr().out.splitlines()
    said = [x.split('field clock: water: ')[1].split(' began')[0].split(' ended')[0] for x in lines if x.startswith('field clock: water: ')]
    assert said == [s for s in ('neighbour buildings', 'borders', 'level', 'wet rules', 'late bare', 'far reach') for _ in 'be']
    assert json.loads((tmp_path / 'scenery.json').read_text()) == {}
