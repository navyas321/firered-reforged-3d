"""One world for a new install and an updated one: the whole layers' step, laid through Setup's world stage into an empty folder and into one
that holds an earlier run's files, writes the same rows and reads none of what that run made."""
import builtins
import json
import os
import sys

import import_letsgo_world as stage

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'layers'))
import lay  # noqa: E402
from test_plan import firered, made_zone, put  # noqa: E402

MADE = ('models', 'pieces', '.made')      # what only the maker and the dress write, after the layers


def run(tmp_path, monkeypatch, name, earlier):
    game, rows = tmp_path / name, tmp_path / name / 'rows'
    out, data = game / 'assets' / 'letsgo', game / 'data'
    out.mkdir(parents=True)
    for zone, here, come in (('made001', 'made_town', 'made_house'), ('made002', 'made_house', 'made_town')):
        put(rows / (zone + '.json'), {'zone': zone, 'firered': here, 'from': come, 'rows': []})
    put(data / 'world.json', {'maps': [firered('made_town', 'made_house'), firered('made_house', 'made_town')]})
    put(data / 'field.json', {'bytes': [], 'labels': {}, 'handlers': []})
    world = out / 'world'
    if earlier:
        for zone in ('made001', 'made002'):
            put(world / 'layers' / (zone + '.json'), {'zone': zone, 'firered': 'made_town', 'cells': {'npc:9': [1, 1]}, 'blocked': [{'cell': [2, 1], 'what': 'rock'}]})
            put(world / 'models' / (zone + '.json'), {'pieces': [{'model': 'pieces/old.glb', 'at': [1, 0, 1]}], 'solid': [[1, 1, 1]]})
            (world / 'models' / (zone + '.glb')).write_bytes(b'the last run s model')
            put(world / '.made' / (zone + '.json'), {'made': 'old'})

    def read(romfs, folder, say):
        put(world / 'index.json', {'zones': []})
        put(world / 'zones' / 'made001.json', made_zone('made001', 'made002', [2, 2]))
        put(world / 'zones' / 'made002.json', made_zone('made002', 'made001', [2, 2]))

    def laid(folder, data_):
        read_of_the_last_run, really = [], builtins.open

        def watched(path, mode='r', *a, **k):
            if isinstance(path, (str, os.PathLike)) and 'w' not in mode:
                parts = os.path.relpath(os.path.abspath(path), str(world)).split(os.sep)
                if parts[0] in MADE:
                    read_of_the_last_run.append(os.sep.join(parts))
            return really(path, mode, *a, **k)

        monkeypatch.setattr(builtins, 'open', watched)
        try:
            said = lay.lay(folder, data_, None, str(rows))
        finally:
            monkeypatch.setattr(builtins, 'open', really)
        assert read_of_the_last_run == []
        return said

    nothing = lambda *a, **k: []
    stage.make('romfs', str(out), say=lambda line: None, steps=(read, laid, nothing, nothing, nothing))
    return {f: json.loads((world / 'layers' / f).read_text(encoding='utf-8')) for f in sorted(os.listdir(world / 'layers'))}


def test_the_layers_of_an_updated_install_are_a_new_one_s(tmp_path, monkeypatch):
    new = run(tmp_path, monkeypatch, 'new', earlier=False)
    assert set(new) == {'made001.json', 'made002.json'}
    assert run(tmp_path, monkeypatch, 'updated', earlier=True) == new
