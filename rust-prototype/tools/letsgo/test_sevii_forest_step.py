"""Berry Forest and Pattern Bush, their step run to its end on the real forest donor (the donor's sea, then the class pictures, then the ground made
from them). Tests of the tables alone passed while the step could not run. Needs Let's Go's files (FIRERED_LETSGO_ROMFS); skips without them.
usage: python -m pytest test_sevii_forest_step.py"""
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as field  # noqa: E402
import stand_in  # noqa: E402

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
pytestmark = pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="needs Let's Go's files (FIRERED_LETSGO_ROMFS)")


@pytest.fixture(scope='module')
def models(tmp_path_factory):
    return field.Models(ROMFS, str(tmp_path_factory.mktemp('work')))


@pytest.mark.parametrize('mid', ['berry_forest', 'pattern_bush'])
def test_the_step_runs_to_its_end(mid, models, tmp_path):
    maps = field.world()
    fm = maps[mid]
    area, name = stand_in.donor(fm)
    assert area == 'forest'
    sea, root = field.sevii_sea(mid, fm, models, area)
    rec = models.get(area, name, root)
    said = []
    scene = field.sevii_ground(mid, fm, models, rec, lambda x, z: 0.0, str(tmp_path), log=lambda *a: said.append(' '.join(str(v) for v in a)), maps=maps)
    assert os.path.getsize(os.path.join(str(tmp_path), mid + '_ground.glb')) > 1000 and scene['path'] == 'letsgo/%s_ground.glb' % mid
    line = next(s for s in said if 'ground by class' in s)
    assert ' cells in grass01_com' in line, line      # the forest floor shows grass01_com; greenblend01_com is the blend's grey map, never a ground colour
    assert bool(sea) == any('W' in row for row in fm['tiles'])
