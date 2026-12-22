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
