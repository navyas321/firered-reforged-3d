"""BUG-18d92d0a: the building at a cave's way out stands in the wall's row and over no cell one walks on. FireRed's own Cerulean Cave through the importer's readers
(skipped without the map data), a made gatehouse with a flat top, the importer's step run over the written file."""
import os
import sys
import tempfile

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import import_letsgo_field as imp  # noqa: E402
import low_over_walked  # noqa: E402
import register_areas  # noqa: E402
import world_fit  # noqa: E402
from test_low_over_walked import write  # noqa: E402

GATE = 'cavegate01_02_com'


def test_the_way_outs_building_keeps_off_the_floor_and_its_arch_stays():
    try:
        maps = register_areas.world()
    except FileNotFoundError as e:
        pytest.skip(str(e))
    fm = maps['cerulean_cave_1f']
    caves = {m for m, rs in imp.plan().items() if any(r['cave'] for r in rs)}
    entry = world_fit.cave_exits(fm, maps, caves)[0]
    x, z = entry['at']
    path = os.path.join(tempfile.mkdtemp(), 't_0.glb')
    write(path, [(GATE, [(x - 2.2, x + 2.2, 0.3, 2.6, z - 3.4, z + 0.5)])])      # as deep as Let's Go's cave gate: four cells into the room

    def over_floor():
        out = set()
        for _, _, t in world_fit.glb_triangles(path, materials=True):
            mid = [sum(v[i] for v in t) / 3 for i in (0, 2)]
            c = area_rules.cell_of(*mid)
            if area_rules.walkable(fm, *c):
                out.add(c)
        return out
    assert over_floor()
    assert low_over_walked.clear_floor(path, fm, log=lambda s: None) > 0
    assert not over_floor(), over_floor()
    left = [v for _, _, t in world_fit.glb_triangles(path, materials=True) for v in t]
    assert left and max(v[1] for v in left) > 2.0, 'the arch in the wall row stays'


def test_the_importer_runs_it_on_a_caves_way_out():
    src = open(imp.__file__, encoding='utf-8').read()
    at = src.index('info = convert_pl(dict(pl, dy=jp')
    assert "low_over_walked.clear_floor(dst, fm, log=log)" in src[at:at + 500]
