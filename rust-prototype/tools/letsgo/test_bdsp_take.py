"""bd-models-beside: what Brilliant Diamond made in a folder of its own beside Let's Go's import is moved into the game's models once Let's Go has ended.
usage: python -m pytest -q test_bdsp_take.py"""
import json

import bdsp_import


def put(assets, key, files, **entry):
    folder = assets / 'models' / key
    folder.mkdir(parents=True)
    for name in files:
        (folder / name).write_text(name + ' ' + str(assets.name))
    return dict(key=key, file='models/%s/%s.glb' % (key, key), **entry)


def manifest(assets, entries):
    (assets / 'models').mkdir(parents=True, exist_ok=True)
    (assets / 'models' / 'slice-models.json').write_text(json.dumps(entries))


def test_the_made_folders_are_moved_in_and_the_list_is_merged(tmp_path):
    made, game = tmp_path / 'made', tmp_path / 'game'
    new = [put(made, 'pm0152', ['pm0152.glb'], source='bdsp'), put(made, 'ball_net', ['ball_net.glb'], source='bdsp')]
    manifest(made, new)
    old = put(game, 'pm0152', ['pm0152.glb', 'pm0152_shiny.glb'], source='bdsp', stale=1)
    lg = put(game, 'pm0001', ['pm0001.glb'])
    manifest(game, [lg, old])
    assert bdsp_import.main(['--take-made', str(made), str(game)]) == 0
    got = json.loads((game / 'models' / 'slice-models.json').read_text())
    assert [e['key'] for e in got] == ['pm0001', 'ball_net', 'pm0152'] and 'stale' not in got[2]
    assert (game / 'models' / 'pm0152' / 'pm0152.glb').read_text() == 'pm0152.glb made'
    assert sorted(p.name for p in (game / 'models').iterdir()) == ['ball_net', 'pm0001', 'pm0152', 'slice-models.json']
    assert not (game / 'models' / 'pm0152' / 'pm0152_shiny.glb').exists(), "the kind's folder is replaced whole"


def test_a_first_install_without_a_list_takes_them(tmp_path):
    made, game = tmp_path / 'made', tmp_path / 'game'
    manifest(made, [put(made, 'pm0152', ['pm0152.glb'], source='bdsp')])
    assert bdsp_import.main(['--take-made', str(made), str(game)]) == 0
    assert (game / 'models' / 'pm0152' / 'pm0152.glb').exists()
    assert [e['key'] for e in json.loads((game / 'models' / 'slice-models.json').read_text())] == ['pm0152']


def test_nothing_made_changes_nothing(tmp_path):
    made, game = tmp_path / 'made', tmp_path / 'game'
    manifest(game, [put(game, 'pm0001', ['pm0001.glb'])])
    before = (game / 'models' / 'slice-models.json').read_text()
    assert bdsp_import.main(['--take-made', str(made), str(game)]) == 0
    assert (game / 'models' / 'slice-models.json').read_text() == before


def test_a_run_that_failed_some_kinds_hands_its_records_over_with_them(tmp_path):
    made, game = tmp_path / 'made', tmp_path / 'game'
    manifest(made, [put(made, 'bd0152', ['bd0152.glb'], source='bdsp')])
    (made / 'models' / '.made').mkdir()
    (made / 'models' / '.made' / 'bd-bd0152.json').write_text('{}')
    assert bdsp_import.main(['--take-made', str(made), str(game), '--keep-records']) == 0
    assert (game / 'models' / '.made' / 'bd-bd0152.json').exists()
