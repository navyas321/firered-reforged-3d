"""saffron-from-the-routes: the town's houses are put into the piece after every map is made, as the last step ahead of scenery.json. Its own error stops
that map alone: the list of the maps the run made is on the disk, the piece keeps the files it had, and the run names it (stopped.py)."""
import json

import import_letsgo_field as field
import same_town
import stopped


def run(tmp_path, monkeypatch, apply):
    (tmp_path / 'scenery.json').write_text(json.dumps({'saffron': {'scenes': []}, 'saffron_connection': {'scenes': []}}), encoding='utf-8')
    (tmp_path / 'saffron_connection_height.json').write_text('{"as": "it was"}', encoding='utf-8')
    monkeypatch.setattr(stopped, 'STOPPED', [])
    monkeypatch.setattr(field, 'over_neighbour_pass', lambda *a, **k: None)
    monkeypatch.setattr(field, 'one_level_per_body', lambda *a, **k: None)
    monkeypatch.setattr(same_town, 'apply', apply)
    field.water_pass(str(tmp_path), log=lambda line: None, mids=set())
    assert not (tmp_path / stopped.KEEP).exists()      # nothing of the guard is left in the game's folder
    return json.loads((tmp_path / 'scenery.json').read_text(encoding='utf-8'))


def test_an_error_in_the_towns_houses_stops_the_piece_alone(tmp_path, monkeypatch):
    def broken(out, manifest, maps, log=print):
        manifest['saffron_connection']['scenes'].append({'path': 'half'})
        (tmp_path / 'saffron_connection_height.json').write_text('half', encoding='utf-8')
        (tmp_path / 'saffron_connection_town_0.glb').write_bytes(b'half')
        raise KeyError('min')
    left = run(tmp_path, monkeypatch, broken)
    assert left == {'saffron': {'scenes': []}, 'saffron_connection': {'scenes': []}}
    assert (tmp_path / 'saffron_connection_height.json').read_text(encoding='utf-8') == '{"as": "it was"}'
    assert not (tmp_path / 'saffron_connection_town_0.glb').exists()
    assert [(mid, step) for mid, step, _ in stopped.STOPPED] == [('saffron_connection', 'same town')]


def test_the_towns_houses_are_in_the_list_when_the_step_ends(tmp_path, monkeypatch):
    def good(out, manifest, maps, log=print):
        manifest['saffron_connection']['scenes'].append({'path': 'letsgo/saffron_connection_town_0.glb'})
        return ['saffron_connection']
    left = run(tmp_path, monkeypatch, good)
    assert left['saffron_connection']['scenes'] == [{'path': 'letsgo/saffron_connection_town_0.glb'}]
    assert stopped.STOPPED == []
