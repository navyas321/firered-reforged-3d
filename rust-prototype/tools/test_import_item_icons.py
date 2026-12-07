"""FireRed's item icon importer finds a picture and a palette for every named item (D-592 step 3).
Where CI sets CI the data and the decomposition must be there; elsewhere the test skips without them."""
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_item_icons as ii


class Icons(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        core = ii.ROOT / 'data/core.json'
        if not core.exists() or not ii.REF.exists():
            if os.environ.get('CI'):
                raise AssertionError('CI: data/core.json or reference/pokefirered is missing')
            raise unittest.SkipTest('needs data/core.json and reference/pokefirered')
        cls.items = json.loads(core.read_text(encoding='utf-8'))['items']

    def test_every_named_item_gets_its_picture_in_its_palette(self):
        named = {k: v for k, v in self.items.items() if ii.key(v['english']) and v['itemId'] != 'ITEM_NONE' and 'UNUSED' not in v['itemId']}
        self.assertGreater(len(named), 300)
        with tempfile.TemporaryDirectory() as d:
            chosen = ii.run(d, ii.REF, self.items)
            folder = Path(d) / 'items' / 'icons'
            for it in named.values():
                self.assertTrue((folder / (ii.key(it['english']) + '.png')).is_file(), 'no icon for %s (%s)' % (it['itemId'], it['english']))
            # an item's own palette: the MASTER BALL's cap is not the POKE BALL's
            a, b = ii.key(self.items['1']['english']), ii.key(self.items['4']['english'])
            self.assertEqual((self.items['1']['itemId'], self.items['4']['itemId']), ('ITEM_MASTER_BALL', 'ITEM_POKE_BALL'))
            self.assertNotEqual((folder / (a + '.png')).read_bytes(), (folder / (b + '.png')).read_bytes())
        self.assertEqual(len({v[0] for v in chosen.values()}), len(chosen))


if __name__ == '__main__':
    unittest.main()
