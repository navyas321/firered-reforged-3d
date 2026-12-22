"""Setup speed (12-21, the wet pass): the steps of one map's wet rules each ask the ground of the map's files (GroundAt), and each asking read every file again. A
file that has not changed is now read once a map (wet_rules.holding_ground); what the steps see is the same."""
import collections
import hashlib
import json
import os
import sys
import tempfile

import wet_rules
import world_fit
from test_wet_rules import fm_of, ground_scene, water_scene


def run_pond():
    tiles = ['..WWW..']
    folder = tempfile.mkdtemp()
    grid = [[0.0] * 8 for _ in range(2)]
    ground = ground_scene(folder, range(7), grid)
    water = water_scene(folder, [2, 3, 4], -0.5)
    json.dump(dict(res=1, width=7, height=1, grid=grid, ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
    json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(q), sha256='x') for q in (ground, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
    wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None)


def test_a_file_that_has_not_changed_is_read_for_the_ground_once_a_map(monkeypatch):
    real = world_fit.glb_triangles
    read = collections.Counter()

    def counted(path, *a, **k):
        if sys._getframe(1).f_code is wet_rules.GroundAt.__init__.__code__:
            read[(os.path.basename(path), hashlib.sha256(open(path, 'rb').read()).hexdigest(), sys._getframe(1).f_locals['decks'])] += 1
        return real(path, *a, **k)

    monkeypatch.setattr(world_fit, 'glb_triangles', counted)
    run_pond()
    assert read, 'the step asks the ground'
    assert max(read.values()) == 1, read


def test_files_read_round_after_round_do_not_push_each_other_out_of_what_is_kept(tmp_path, monkeypatch):
    """A map's steps read its files in the same order, round after round. When they did not all fit, the oldest was dropped for the newest, so every round read every
    file again (celadon: each file 16 times). What was kept now stays; only what does not fit is read again."""
    paths = [str(tmp_path / ('%d.glb' % i)) for i in range(4)]
    for p in paths:
        open(p, 'wb').write(b'x')
        os.utime(p, (1, 1))
    parsed = collections.Counter()
    monkeypatch.setattr(world_fit, '_read_triangles', lambda path, *a, **k: parsed.update([path]) or [('n', [(0.0, 0.0, 0.0)] * 3)] * 10)
    monkeypatch.setattr(world_fit, 'CACHE_MAX', 30)      # three of the four fit
    with world_fit.kept_parses():
        for _ in range(3):
            for p in paths:
                world_fit.glb_triangles(p)
    assert [parsed[p] for p in paths] == [1, 1, 1, 3], parsed
