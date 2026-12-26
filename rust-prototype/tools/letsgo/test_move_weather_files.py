"""Setup reads Brilliant Diamond in place and copies only the files its lists name: the weathers' effects and sequences must be
in them. Made-up game listings."""
import json
import os

from moves import bd, bd_particles, made

ASSETS = 'Data/StreamingAssets/AssetAssistant/'
PREFABS = ASSETS + 'Effects/effect/prefab/battle/'
STANDING = [stem for _, stem in made.WEATHERS]
SEQUENCES = ['et000', 'et001', 'et002', 'et003', 'et004']


class Game:
    def __init__(self, names):
        self.files = set(names)

    def list(self, folder):
        return sorted(n for n in self.files if n.startswith(folder))


def held():
    return Game([PREFABS + s for s in STANDING] + [PREFABS + 'ef_common_dust'] + [made.SEQUENCES + '/' + s for s in SEQUENCES])


def write(romfs, paths):
    for path in paths:
        to = os.path.join(romfs, *path.split('/'))
        os.makedirs(os.path.dirname(to), exist_ok=True)
        with open(to, 'wb') as f:
            f.write(b'x')


def test_setups_list_names_each_weathers_effect_and_sequence():
    want = set(made.needed_bd(held()))
    assert {PREFABS + s for s in STANDING} <= want
    assert {made.SEQUENCES + '/' + s for s in SEQUENCES} <= want


def test_what_a_weathers_sequence_names_beyond_its_own_is_asked_for(tmp_path):
    named = [{'Macro': {'Name': 'ParticleCreate', 'Values': [{'Name': 'file', 'Values': ['EF_Common_Dust.ptcl']}]}, 'IsActive': True,
              'StartFrame': 0, 'EndFrame': 1, 'group': 1}]
    assert made.needed_bd_worn(held(), str(tmp_path), lambda stem: named) == [PREFABS + 'ef_common_dust']


def test_the_files_on_the_list_are_enough_for_four_weathers_and_five_sequences(tmp_path, monkeypatch):
    romfs, out = str(tmp_path / 'romfs'), str(tmp_path / 'out')
    write(romfs, made.needed_bd(held()))
    os.makedirs(out)
    with open(os.path.join(out, 'effects.json'), 'w') as f:
        json.dump({'moves': {}}, f)
    monkeypatch.setattr(bd_particles, 'read', lambda *a, **k: [])
    monkeypatch.setattr(bd, 'load', lambda data: [])
    made.make_bd_from(romfs, out)
    with open(os.path.join(out, 'weather.json'), encoding='utf-8') as f:
        assert sorted(json.load(f)['effects']) == ['hail', 'rain', 'sand', 'sun']
    assert sorted(n for n in os.listdir(os.path.join(out, 'made')) if n.startswith('et')) == [s + '.json' for s in SEQUENCES]


def test_a_weather_or_sequence_that_is_not_made_says_so(tmp_path, capsys):
    def gone(*a):
        raise FileNotFoundError(a[0])

    made.make_weather(gone, str(tmp_path))
    made.make_weather_moves(gone, str(tmp_path))
    said = capsys.readouterr().out
    assert all(stem in said for stem in STANDING + SEQUENCES)
