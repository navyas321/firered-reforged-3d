"""The steps between the last map and the end of a run that stood bare: an error in one is named (stopped.py) and the run goes on to the wet rules, the walls
and scenery.json; a run whose keys cannot be written keeps none that claims a map is current. Made-up folders, no game files."""
import json

import import_letsgo_field as field
import same_town
import stopped
import wet_rules


def run(tmp_path, monkeypatch, **broken):
    (tmp_path / 'scenery.json').write_text(json.dumps({'a': {'scenes': [], 'sevii': True}}), encoding='utf-8')
    (tmp_path / 'a_height.json').write_text('{}', encoding='utf-8')
    monkeypatch.setattr(stopped, 'STOPPED', [])
    monkeypatch.setattr(field, 'world', lambda: {'a': {}, 'saffron_connection': {}})
    monkeypatch.setattr(field, 'over_neighbour_pass', lambda *a, **k: None)
    monkeypatch.setattr(field, 'one_level_per_body', lambda *a, **k: None)
    monkeypatch.setattr(wet_rules, 'freeze_sevii_donor', lambda *a, **k: None)
    monkeypatch.setattr(field.par, 'run_ordered', lambda *a, **k: [])
    monkeypatch.setattr(same_town, 'apply', lambda *a, **k: [])
    for name, fn in broken.items():
        monkeypatch.setattr(wet_rules if name == 'freeze_sevii_donor' else field, name, fn)
    said = []
    field.water_pass(str(tmp_path), log=said.append, mids={'a'})
    # no name that is no map stands among the stopped maps: the updater would hand it back to the importer as a map to make
    stopped.report(said.append)
    assert [m for m, _, _ in stopped.STOPPED if m not in field.world()] == []
    assert not any(line.startswith('STOPPED MAP') for line in said) and stopped.exit_code() == 0
    return [line.split(' over the whole run')[0].split('the step ')[1] for line in said if line.startswith('field: FAILED')]


def boom(*a, **k):
    raise KeyError('lake_levels')


def test_an_error_in_the_one_water_level_step_does_not_end_the_run(tmp_path, monkeypatch):
    assert run(tmp_path, monkeypatch, one_level_per_body=boom) == ['water level']


def test_an_error_in_freezing_the_sevii_foam_does_not_end_the_run(tmp_path, monkeypatch):
    assert run(tmp_path, monkeypatch, freeze_sevii_donor=boom) == ['sevii foam']


def test_keys_that_cannot_be_written_are_all_forgotten_and_the_run_goes_on(tmp_path, monkeypatch):
    forgotten = []
    monkeypatch.setattr(stopped, 'STOPPED', [])
    monkeypatch.setattr(field, 'key_globals', boom)
    monkeypatch.setattr(field.map_keys, 'load', lambda out: {'a': 'old'})
    monkeypatch.setattr(field.map_keys, 'forget', lambda out, mids: forgotten.extend(mids))
    field.finish_keys(str(tmp_path), 'romfs', {}, ['a'])
    assert forgotten == ['a']


def test_the_maps_are_put_in_order_in_a_new_file(tmp_path):
    (tmp_path / 'scenery.json').write_text(json.dumps({'b': 1, 'a': 2}), encoding='utf-8')
    field.in_whole_order(str(tmp_path), ['a', 'b'])
    assert list(json.loads((tmp_path / 'scenery.json').read_text(encoding='utf-8'))) == ['a', 'b']
    with open(field.__file__, encoding='utf-8') as fh:
        assert "glb_stage.again(os.replace, path + '.order', path)" in fh.read()
