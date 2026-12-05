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

# Songs a script asks for that Setup does not render yet: Seven Island's (267), Birth Island's (343) and two scene songs of the Indigo
# Plateau and the Champion's room (290, 312: their scripts are not walked yet; 0.21.0 renders the maps' own songs, 295 and 345).  Render one
# (import_music.py: MAP_SONGS, recipe up) before its script is walked.
NOT_RENDERED_YET = {267, 312, 343}  # 290 (MUS_CREDITS) is rendered since stretch 8 (import_music.py)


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

    def test_a_song_of_a_walked_map_is_always_rendered(self):
        walked = [p for p in (cov.FIRST_PART, cov.STRETCH)]
        for n, v in self.asked.items():
            maps = [a for a in v['asks'] if any(p.match(a) for p in walked)]
            if maps:
                self.assertIn(n, self.rendered, f"{v['name']} ({n}) is asked on {maps} and no file is rendered for it")


if __name__ == '__main__':
    unittest.main()
