"""one-sea (BUG-18d92d0a): the S.S. ANNE's dock is under the game's one sheet as every sea map is: its harbour sea, the waves on it and the sheet
past its rectangle leave the files. Made-up dock, no game files."""
import json
import os
import tempfile

import import_letsgo_field
from test_one_sea_key import fm, write

DOCK = fm(['WWW', 'W.W'], 1)


def test_the_harbours_files_keep_no_open_sea():
    out = tempfile.mkdtemp()
    with open(os.path.join(out, 'd_height.json'), 'w', encoding='utf-8') as f:
        json.dump(dict(res=2, width=3, height=2, grid=[[-1.5] * 6] * 4, water=-0.5, ponds=[]), f)
    write(os.path.join(out, 'd_sea.glb'), [(0, 0), (1, 0), (2, 0)])
    write(os.path.join(out, 'd_sea_apron.glb'), [(-3, 0)])
    entry = dict(scenes=[dict(path='letsgo/%s' % n, sha256='old') for n in ('d_sea.glb', 'd_sea_apron.glb')], heights='letsgo/d_height.json',
                 sea_edges=['down', 'left', 'right', 'up'])
    got = import_letsgo_field.harbour_one_sea(out, entry, DOCK, {'d': DOCK}, 'd', log=lambda s: None)
    assert got is entry
    with open(os.path.join(out, 'd_height.json'), encoding='utf-8') as f:
        sea = json.load(f)['sea']
    assert sea['open'] and sea['level'] == -0.5 and [0, 1] in sea['cells']
    assert all(e['sha256'] != 'old' for e in entry['scenes']), entry['scenes']
