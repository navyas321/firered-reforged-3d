"""The songs the scripts ask for (playbgm, savebgm, fadenewbgm) against what Setup's music group renders (import_music.py).

The asked list is derived from the decompilation's scripts by script_songs.py.  A song no walked map asks for may be missing, but it is
NAMED here (with the maps that ask, derived: printed by `python tools/script_songs.py`), so a map added to the game cannot start asking
for a song that is silent without this test saying so.
"""
import os
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import script_songs  # noqa: E402
import test_script_coverage as cov  # noqa: E402

# Songs a script asks for that Setup does not render yet: Seven Island's (267). The Champion's room's scene song (312) was named here until Setup began
# to render it (import_music.py, row "boss-battle-songs": MUS_VICTORY_GYM_LEADER is also the song after a Gym Leader's and the Champion's battle), so it
# leaves this list. Render one (import_music.py: MAP_SONGS, recipe up) before its script is walked.
NOT_RENDERED_YET = set()      # 267 (MUS_SCHOOL) is rendered since 1.3.2 (import_music.py, row "every-song-firered-can-reach")


class ScriptSongs(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not script_songs.REF.exists():
            if os.environ.get('CI'):
                raise AssertionError('CI: reference/pokefirered is missing, so the songs the scripts ask for cannot be checked')
            raise unittest.SkipTest('needs reference/pokefirered')
        cls.asked = script_songs.asked()
        cls.rendered = script_songs.rendered()

    def test_every_asked_song_is_rendered_or_named_as_not_yet(self):
        missing = {n: v['asks'] for n, v in self.asked.items() if n not in self.rendered}
        self.assertEqual(sorted(missing), sorted(NOT_RENDERED_YET),
                         f'songs scripts ask for that no file is rendered for, and are not named in NOT_RENDERED_YET: {missing}')

    def test_the_songs_the_game_reaches_without_a_script_are_rendered_too(self):
        """AUDIO-CENSUS rule 2: every song FireRed can reach is rendered: the title (278), the Hall of Fame (286), DEOXYS's battle (339) and the Sevault Canyon school (267),
        and the intro film's two (277, 321)."""
        for n, why in ((267, 'MUS_SCHOOL'), (278, 'MUS_TITLE'), (286, 'MUS_HALL_OF_FAME'), (339, 'MUS_VS_DEOXYS'),
                       (277, 'MUS_INTRO_FIGHT'), (321, 'MUS_GAME_FREAK')):
            self.assertIn(n, self.rendered, f'{why} ({n}) is not rendered by import_music.py')

    def test_a_song_of_a_walked_map_is_always_rendered(self):
        walked = [p for p in (cov.FIRST_PART, cov.STRETCH)]
        for n, v in self.asked.items():
            maps = [a for a in v['asks'] if any(p.match(a) for p in walked)]
            if maps:
                self.assertIn(n, self.rendered, f"{v['name']} ({n}) is asked on {maps} and no file is rendered for it")


if __name__ == '__main__':
    unittest.main()
