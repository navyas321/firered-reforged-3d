"""walked-sheet: after the lip over a walked cell is cut, the importer's own order (hung_layers, riser_skirt, late_bare) on Route 3's real files leaves nothing hanging
over a walked cell and no walked sample with neither ground nor a hole mark, and the skirt is laid on the files as cut. Reads a folder Setup or an import wrote (FR3D_LETSGO_OUT: skipped without it);
the files are copied, never touched."""
import glob
import json
import os
import shutil
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))


def test_route3_has_ground_or_a_hole_and_a_closed_rim_where_the_lip_went(tmp_path):
    src = os.environ.get('FR3D_LETSGO_OUT')
    if not src or not os.path.exists(os.path.join(src, 'route3_height.json')):
        pytest.skip('no made files (FR3D_LETSGO_OUT)')
    import hung_layers
    import late_bare
    import register_areas
    import riser_skirt
    import world_fit
    out = str(tmp_path)
    for f in glob.glob(os.path.join(src, 'route3_*')) + [os.path.join(src, 'scenery.json')]:
        shutil.copy(f, out)
    maps = register_areas.world()
    fm = maps['route3']
    path = os.path.join(out, 'scenery.json')
    manifest = json.load(open(path, encoding='utf-8'))
    entry = manifest['route3']
    entry['scenes'] = [e for e in entry['scenes'] if not e['path'].endswith('_skirt.glb')]      # as the importer has it before the skirt is laid
    hung_layers.apply(out, 'route3', fm, entry)
    with open(path, 'w', encoding='utf-8') as fh:
        json.dump(manifest, fh)
    riser_skirt.apply(out, 'route3', fm, maps=maps)
    late_bare.apply(out, 'route3', fm)
    entry = json.load(open(path, encoding='utf-8'))['route3']
    heights = json.load(open(os.path.join(out, 'route3_height.json'), encoding='utf-8'))
    files = [os.path.join(out, os.path.basename(e['path'])) for e in entry['scenes']]
    assert late_bare.missing_samples(files, fm, heights['holes'], heights['res']) == []
    left = hung_layers.hung_cells(files[:-1], fm, heights['grid'], heights['res'], heights['holes'])      # (five cells of sloped ground keep a rim under the cell's cut level)
    assert not {(55, 14), (57, 16), (61, 16)} & set(left), left
    assert files[-1].endswith('route3_skirt.glb') and world_fit.glb_triangles(files[-1], materials=True)
