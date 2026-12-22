"""The songs the game's own code asks for by number (a `const MUS_..` or `.._SONG` in src/*.rs): Setup's music group renders each, or the game is silent there
and the map's song goes on (music.rs script_song_file). The scripts' songs are test_script_songs.py's."""
import re
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import script_songs  # noqa: E402

CONST = re.compile(r'const (MUS_[A-Z_0-9]+|[A-Z_0-9]*_SONG(?:_NUMBER)?): u16 = (\d+);')


def asked_by_the_game():
    """name -> song number, of every such constant; 0 is no song."""
    found = {}
    for path in (script_songs.ROOT / 'src').glob('*.rs'):
        found.update({n: int(v) for n, v in CONST.findall(path.read_text(encoding='utf-8')) if int(v)})
    return found


class GameSongs(unittest.TestCase):
    def test_every_song_the_games_code_names_is_rendered(self):
        asked = asked_by_the_game()
        self.assertIn('MUS_TEACHY_TV_MENU', asked)
        missing = {n: v for n, v in asked.items() if v not in script_songs.rendered()}
        self.assertEqual(missing, {}, f'songs the game asks for that Setup renders no file for: {missing}')


if __name__ == '__main__':
    unittest.main()
