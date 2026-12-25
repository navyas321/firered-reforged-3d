"""Setup's moves-only run of the Brilliant Diamond stage, on a made-up folder: the moves are made and no Pokemon is read or written."""
import bdsp_import
from moves import made

ASSETS = 'Data/StreamingAssets/AssetAssistant/'


class Game:
    def __init__(self, names):
        self.files, self.asked = set(names), []

    def list(self, folder):
        return sorted(n for n in self.files if n.startswith(folder))

    def materialize(self, paths, dest):
        self.asked = list(paths)
        return 0


def test_the_moves_only_run_makes_the_moves_and_touches_no_pokemon(tmp_path, monkeypatch):
    called = []
    monkeypatch.setattr(made, 'make_bd_from', lambda romfs, out: called.append((romfs, out)) or [172])
    assert bdsp_import.main(['--moves', str(tmp_path / 'romfs'), str(tmp_path / 'assets')]) == 0
    assert called == [(str(tmp_path / 'romfs'), str(tmp_path / 'assets' / 'letsgo_effects'))]
    assert not (tmp_path / 'assets' / 'models').exists()


def test_the_run_beside_lets_go_ends_well_with_no_list_of_lets_gos_moves(tmp_path, monkeypatch, capsys):
    # main() whole, models and then moves, into the folder of its own that Setup gives the run beside Let's Go: no Let's Go stage wrote
    # effects.json there, and the run ended in a traceback.
    import bdsp_reader
    import bdsp_unity
    monkeypatch.setattr(bdsp_unity, 'read_catalog', lambda romfs: [])
    monkeypatch.setattr(bdsp_reader, 'choose_rows', lambda catalog, kinds: {})
    monkeypatch.setattr(bdsp_import, 'finish', lambda *a, **k: 0)
    made_folder = tmp_path / 'bdsp-made' / 'assets'
    assert bdsp_import.main([str(tmp_path / 'romfs'), str(made_folder)]) == 0
    assert 'moves left' in capsys.readouterr().out and not (made_folder / 'letsgo_effects' / 'made').exists()


def test_the_moves_only_reading_takes_the_moves_files_and_nothing_else(tmp_path):
    stem = 'ew%03d' % made.BD_MOVES[0]
    moves = [ASSETS + 'Battle/btlv/waza/sequence/' + stem, ASSETS + 'Effects/effect/prefab/battle/%s_fire' % stem, ASSETS + 'Effects/effmodel/wheel',
             ASSETS + 'Effects/effect_common']
    game = Game(moves + [ASSETS + 'Dpr/masterdatas', ASSETS + 'Pokemon Database/x'])
    bdsp_import.read_in_place('n', 'k', str(tmp_path), opener=lambda *a, **k: game, error=OSError, moves_only=True)
    assert sorted(game.asked) == sorted(moves)


def test_where_setup_brings_the_decoder_the_banks_and_the_moves_own_waves_are_read_too(tmp_path, monkeypatch):
    from moves import wwise
    from test_move_wwise import action, bank, event, sound
    folder = made.BD_BANKS + '/'
    names = [folder + 'a.bnk', folder + '7.wem', folder + '8.wem']
    command = {'Macro': {'Name': 'Sound3DPostEvent', 'Values': [{'Name': 'event', 'Values': ['one']}]}, 'IsActive': True,
               'StartFrame': 4, 'EndFrame': 4, 'group': 1}

    class Sounds(Game):
        def materialize(self, paths, dest):
            for p in paths:
                out = tmp_path.joinpath('romfs', *p.split('/'))
                out.parent.mkdir(parents=True, exist_ok=True)
                out.write_bytes(bank(event('one', 10), action(10, 20), sound(20, 7)) if p.endswith('.bnk') else b'w')
            return 0

    game = Sounds(names)
    exe = tmp_path / 'decoder.exe'
    exe.write_bytes(b'')
    # The one move this is about: once widened, Setup lists moves by the sequence files a game holds, and this made-up one holds none.
    monkeypatch.setattr(made, 'SETUP_MOVES', 'three')
    monkeypatch.delenv(wwise.DECODER, raising=False)
    assert made.needed_bd(game) == [] and made.needed_bd_waves(game, str(tmp_path / 'romfs'), lambda n: [command]) == []
    monkeypatch.setenv(wwise.DECODER, str(exe))
    assert made.needed_bd(game) == [folder + 'a.bnk']
    game.materialize(made.needed_bd(game), None)
    assert made.needed_bd_waves(game, str(tmp_path / 'romfs'), lambda n: [command]) == [folder + '7.wem']


def test_a_system_a_move_wears_from_another_move_or_the_common_ones_is_read_too(tmp_path, monkeypatch):
    # The one move this is about: once widened, Setup lists moves by the sequence files a game holds, and this made-up one holds none.
    monkeypatch.setattr(made, 'SETUP_MOVES', 'three')
    stem = 'ew%03d' % made.BD_MOVES[0]
    prefab = ASSETS + 'Effects/effect/prefab/battle/'
    held = [prefab + stem + '_fire', prefab + 'ew999_df_hit', prefab + 'ef_common_smoke', prefab + 'ew999_unused']

    def command(name):
        return {'Macro': {'Name': 'ParticleCreate', 'Values': [{'Name': 'file', 'Values': [name]}]}, 'IsActive': True,
                'StartFrame': 2, 'EndFrame': 20, 'group': 1}

    # The names as the commands spell them: other letters than the file's, and one the game does not hold.
    named = [command('a/%s_fire.ptcl' % stem), command('a/ew999_df_Hit.ptcl'), command('a/ef_common_smoke.ptcl'), command('a/ew999_gone.ptcl')]
    assert made.needed_bd_worn(Game(held), str(tmp_path), lambda number: named) == [prefab + 'ef_common_smoke', prefab + 'ew999_df_hit']
