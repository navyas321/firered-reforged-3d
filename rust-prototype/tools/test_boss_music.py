"""Gym Leaders, the Elite Four and the Champion have songs of their own, and Setup makes them (row "boss-battle-songs", 1.2.0).

FireRed plays MUS_VS_GYM_LEADER (296) for a LEADER and an ELITE_FOUR, MUS_VS_CHAMPION (299) for the CHAMPION (pokemon.c GetBattleBGM), and after the
win MUS_VICTORY_GYM_LEADER (312) for a LEADER and the CHAMPION (battle_main.c). Setup's music group renders them (import_music.py) and its table has
a row at 1.2.0 so an Update renders them for a game made before.
"""
import json
import os
import re
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import script_songs  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
ROWS = ROOT.parent / 'installer' / 'recipes'


class BossMusic(unittest.TestCase):
    def test_setup_renders_the_three_songs(self):
        got = script_songs.rendered()
        for n in (296, 299, 312):
            self.assertIn(n, got, f'import_music.py does not render song {n}')

    def test_the_three_numbers_are_the_decompilations(self):
        if not script_songs.REF.exists():
            if os.environ.get('CI'):
                raise AssertionError('CI: reference/pokefirered is missing')
            self.skipTest('needs reference/pokefirered')
        numbers = script_songs.song_numbers()
        self.assertEqual((numbers['MUS_VS_GYM_LEADER'], numbers['MUS_VS_CHAMPION'], numbers['MUS_VICTORY_GYM_LEADER']), (296, 299, 312))
        # And the rule the game follows is the decompilation's: the classes each case names.
        c = (script_songs.REF / 'src/pokemon.c').read_text(encoding='utf-8')
        body = c.split('static u16 GetBattleBGM(void)', 1)[1].split('void PlayBattleBGM', 1)[0]
        self.assertRegex(body, r'case TRAINER_CLASS_CHAMPION:\s*return MUS_VS_CHAMPION;')
        self.assertRegex(body, r'case TRAINER_CLASS_LEADER:\s*case TRAINER_CLASS_ELITE_FOUR:\s*return MUS_VS_GYM_LEADER;')
        m = (script_songs.REF / 'src/battle_main.c').read_text(encoding='utf-8')
        self.assertRegex(m, r'case TRAINER_CLASS_LEADER:\s*case TRAINER_CLASS_CHAMPION:\s*PlayBGM\(MUS_VICTORY_GYM_LEADER\);')

    def test_the_update_row_exists_at_1_2_0_and_names_the_music_group(self):
        path = ROWS / 'firered_music' / 'boss-battle-songs.json'
        self.assertTrue(path.exists(), 'no row file installer/recipes/firered_music/boss-battle-songs.json')
        row = json.loads(path.read_text(encoding='utf-8'))
        self.assertEqual((row['id'], row['at'], row['areas']), ('boss-battle-songs', '1.2.0', 'all'))
        self.assertTrue(row['changes'] and row['gains'])
        group = json.loads((ROWS / 'firered_music' / '_group.json').read_text(encoding='utf-8'))
        self.assertEqual(group['group'], 'firered_music')
        self.assertIn('import_music.py', group['stages'])
        # In the joined table the row sits in the music group.
        sys.path.insert(0, str(ROOT.parent / 'tools'))
        import join_recipes
        table = json.loads(join_recipes.join())
        music = [g for g in table['recipes'] if g['group'] == 'firered_music']
        self.assertEqual(len(music), 1)
        self.assertIn('boss-battle-songs', [r['id'] for r in music[0]['rows']])
        ids = [r['id'] for r in music[0]['rows']]
        # CHANGED at 1.3.3: the-teachy-tvs-song is a newer row of the group, so the every-song row is no longer the last; the order by version still holds.
        self.assertEqual(ids[-3:], ['boss-battle-songs', 'every-song-firered-can-reach', 'the-teachy-tvs-song'], 'the newest version is the last row of the group')


if __name__ == '__main__':
    unittest.main()
