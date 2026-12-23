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


def test_the_moves_only_reading_takes_the_moves_files_and_nothing_else(tmp_path):
    stem = 'ew%03d' % made.BD_MOVES[0]
    moves = [ASSETS + 'Battle/btlv/waza/sequence/' + stem, ASSETS + 'Effects/effect/prefab/battle/%s_fire' % stem, ASSETS + 'Effects/effmodel/wheel',
             ASSETS + 'Effects/effect_common']
    game = Game(moves + [ASSETS + 'Dpr/masterdatas', ASSETS + 'Pokemon Database/x'])
    bdsp_import.read_in_place('n', 'k', str(tmp_path), opener=lambda *a, **k: game, error=OSError, moves_only=True)
    assert sorted(game.asked) == sorted(moves)
