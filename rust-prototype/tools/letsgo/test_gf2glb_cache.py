"""S-9: the caches in gf2glb.convert change no byte of what it writes (needs your own Let's Go files: FIRERED_LETSGO_ROMFS, or skipped)."""
import hashlib
import os
import sys
import tempfile

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb, import_letsgo_field as imp  # noqa: E402

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_a_warm_convert_writes_the_bytes_a_cold_one_does():
    work = tempfile.mkdtemp()
    models = imp.Models(ROMFS, work)
    rec = models.get('area02', 'town001_00', (-8.86, 0.09, 0.01))
    parts = sorted((p['group'], p['first']) for p in rec['wparts'])
    lift = lambda x, z: 0.0 if x < 0 else 3.0     # parts lifted by different amounts
    outs = []
    for k in range(3):
        if k == 0:
            for c in (gf2glb._FILES, gf2glb._MODELS, gf2glb._DECODED, gf2glb._COMPS, gf2glb._CANOPY):
                c.clear()
        dst = os.path.join(work, 'x%d.glb' % k)
        gf2glb.convert(rec['tmp'], rec['texdir'], dst, root=rec['root'], lift=lift, skip_parts=set(parts[: len(parts) // 2]))
        outs.append(hashlib.sha256(open(dst, 'rb').read()).hexdigest())
    assert outs[0] == outs[1] == outs[2]


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_a_lightened_model_reads_back_the_same_parts_and_buildings():
    """Models.lighten (a stand-in candidate's model): its vertices are dropped and read again when asked, the same as the first read,
    and its buildings (building_of, building_area, read from the kept boxes) are the ones the whole record gives."""
    work = tempfile.mkdtemp()
    models = imp.Models(ROMFS, work)
    row = imp.plan()['viridian'][0]     # Viridian's model: doors of every kind, all called town002_00_doorway
    key = (row['area'], row['model'], (row['root'][0], row['root'][1], imp.SCALE))
    whole = models.get(*key)
    assert whole['doors'], 'the model has doors'
    imp._BUILDINGS.clear()
    want = [(sorted(imp.building_of(models, whole, d)), imp.building_area(models, whole, d)) for d in whole['doors']]
    wparts, aparts, doors = whole['wparts'], models.aparts(whole), [dict(d) for d in whole['doors']]
    models.lighten(whole)
    assert models.light(whole) and models.get(*key) is whole, 'the same record, light'
    assert whole['boxes'] == [dict(key=p['key'], kind=p['kind'], bbox=p['bbox'], path=p.get('path')) for p in aparts]
    imp._BUILDINGS.clear()
    assert [(sorted(imp.building_of(models, whole, d)), imp.building_area(models, whole, d)) for d in whole['doors']] == want
    assert models.light(whole), 'its buildings are read from the boxes alone'
    assert whole['wparts'] == wparts and models.aparts(whole) == aparts and whole['doors'] == doors
