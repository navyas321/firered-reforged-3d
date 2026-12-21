"""Brilliant Diamond's importer step that reads the game files in place (bdsp_import.read_in_place): on a made-up reader, it writes only what the
kinds read, says it plainly, never writes or prints the keys, and fails with one plain sentence when the reader cannot open the files.
Run: python -m pytest -q -p no:cacheprovider tools/letsgo -k "bdsp or payload"."""
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_import as bi

A = 'Data/StreamingAssets/AssetAssistant/'
KEYTEXT = 'header_key = 00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff'


class NspError(Exception):
    pass


class FakeGame:
    def __init__(self, names):
        self.files = {n: (0, len(n)) for n in names}
        self.read_calls = []

    def list(self, prefix=''):
        return sorted(p for p in self.files if p.startswith(prefix))

    def materialize(self, paths, folder):
        total = 0
        for p in paths:
            assert p in self.files, p
            dest = os.path.join(folder, *p.split('/'))
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            with open(dest, 'wb') as f:
                f.write(b'x' * 7)
            total += 7
        return total


def whole_game():
    names = [A + 'Dpr/masterdatas', A + 'Dpr/shaders', A + 'Battle/battle_masterdatas', A + 'Pokemon Database/pokemons/pm0152/a',
             A + 'Pokemon Database/pokemons/pm0152/b', A + 'Characters/objects/ob0205_00', A + 'Characters/objects/ob0211_00',
             A + 'Characters/objects/ob0299_00', A + 'Movie/huge.bin', A + 'Characters/people/not-needed']
    names += [A + 'Battle/btlv/waza/sequence/' + s for s in ('ee101', 'ee102', 'ee103', 'ee104', 'ee105', 'ee106', 'ee110', 'other')]
    names += [A + 'Battle/other/huge']
    return FakeGame(names)


def test_it_writes_only_the_files_the_kinds_read(tmp_path):
    game = whole_game()
    folder = bi.read_in_place('g.nsp', 'k', str(tmp_path), None, opener=lambda *a, **k: game, error=NspError)
    assert folder == os.path.join(str(tmp_path), 'romfs')
    written = sorted(os.path.relpath(os.path.join(d, f), folder).replace(os.sep, '/') for d, _, fs in os.walk(folder) for f in fs)
    assert A + 'Movie/huge.bin' not in written and A + 'Battle/other/huge' not in written and A + 'Characters/people/not-needed' not in written
    assert A + 'Characters/objects/ob0299_00' not in written and A + 'Battle/btlv/waza/sequence/other' not in written
    assert A + 'Dpr/masterdatas' in written and A + 'Battle/battle_masterdatas' in written and A + 'Characters/objects/ob0205_00' in written
    assert A + 'Pokemon Database/pokemons/pm0152/a' in written and A + 'Battle/btlv/waza/sequence/ee110' in written


def test_it_says_plainly_what_it_did_and_the_key_text_is_nowhere(tmp_path, capsys):
    game = whole_game()
    bi.read_in_place('g.nsp', KEYTEXT, str(tmp_path), None, opener=lambda *a, **k: game, error=NspError)
    assert 'read in place' in capsys.readouterr().out
    for d, _, fs in os.walk(str(tmp_path)):
        for f in fs:
            with open(os.path.join(d, f), 'rb') as h:
                assert KEYTEXT.encode() not in h.read()


def test_a_reader_that_cannot_open_the_files_fails_with_its_sentence(tmp_path):
    def broken(*a, **k):
        raise NspError('the keys file does not fit this game')
    with pytest.raises(bi.InPlaceError) as e:
        bi.read_in_place('g.nsp', KEYTEXT, str(tmp_path), None, opener=broken, error=NspError)
    assert 'the keys file does not fit this game' in str(e.value) and KEYTEXT not in str(e.value)


def test_a_game_without_the_two_tables_fails_instead_of_half_a_folder(tmp_path):
    game = FakeGame([A + 'Dpr/masterdatas'])
    with pytest.raises(bi.InPlaceError):
        bi.read_in_place('g.nsp', 'k', str(tmp_path), None, opener=lambda *a, **k: game, error=NspError)


def test_main_in_this_mode_prints_one_bdsp_line_and_ends_1_on_failure(tmp_path, capsys, monkeypatch):
    monkeypatch.setattr(bi, 'unitypy_ready', lambda: None)      # this test is about the reader's failure, not the PC's python packages
    monkeypatch.setattr(bi, 'read_in_place', lambda *a, **k: (_ for _ in ()).throw(bi.InPlaceError('the files are cut short')))
    code = bi.main(['--read-in-place', '--nsp=g.nsp', '--keys=k', '--work=' + str(tmp_path)])
    out = capsys.readouterr().out.strip().splitlines()
    assert code == 1 and out == ['bdsp: the files are cut short']


def test_a_missing_unity_reader_stops_before_any_game_file_is_opened(tmp_path, capsys, monkeypatch):
    opened = []
    monkeypatch.setattr(bi, 'read_in_place', lambda *a, **k: opened.append('read'))
    import bdsp_romfs as rf
    monkeypatch.setattr(rf, 'unpack', lambda *a, **k: opened.append('unpack'))
    monkeypatch.setitem(sys.modules, 'UnityPy', None)      # `import UnityPy` raises ImportError
    for argv in (['--read-in-place', '--nsp=g.nsp', '--keys=k', '--work=' + str(tmp_path)],
                 [str(tmp_path / 'out'), '--nsp=g.nsp', '--keys=k', '--work=' + str(tmp_path)]):
        code = bi.main(argv)
        out = capsys.readouterr().out.strip().splitlines()
        assert code == 1 and len(out) == 1 and out[0].startswith('bdsp: Brilliant Diamond import needs UnityPy'), (argv, out)
    assert opened == []


def test_a_present_unity_reader_lets_the_step_go_on(tmp_path, monkeypatch):
    monkeypatch.setattr(bi, 'unitypy_ready', lambda: None)
    called = []
    monkeypatch.setattr(bi, 'read_in_place', lambda *a, **k: called.append(1))
    assert bi.main(['--read-in-place', '--nsp=g.nsp', '--keys=k', '--work=' + str(tmp_path)]) == 0 and called == [1]


def test_every_file_the_balls_open_is_written_by_the_read_in_place_list(tmp_path, monkeypatch):
    """The seven balls and their sequences are made after the in-place step from the folder it wrote: every path bdsp_balls opens (its own
    ball_path, and the path read_sequence loads for each of its sequences) must be a file the step wrote. The game here holds all seven ball
    bundles and every sequence, named by bdsp_balls itself, so a ball or a sequence the list misses fails here."""
    import bdsp_balls as bb
    import bdsp_unity
    game = whole_game()
    for n, _ in bb.BALLS:
        game.files[A + 'Characters/objects/ob02%02d_00' % n] = (0, 1)
    for s in bb.SEQUENCES:
        game.files[A + 'Battle/btlv/waza/sequence/' + s] = (0, 1)
    folder = bi.read_in_place('g.nsp', 'k', str(tmp_path), None, opener=lambda *a, **k: game, error=NspError)
    opened = []

    class StandIn:
        @staticmethod
        def load(path):
            opened.append(path)
            return type('Env', (), {'objects': []})()
    monkeypatch.setattr(bdsp_unity, '_unitypy', lambda: (StandIn, None))
    for s in bb.SEQUENCES:
        bb.read_sequence(folder, s)
    wanted = [bb.ball_path(folder, n) for n, _ in bb.BALLS] + opened
    assert len(wanted) == len(bb.BALLS) + len(bb.SEQUENCES) == 14
    assert [p for p in wanted if not os.path.isfile(p)] == []
