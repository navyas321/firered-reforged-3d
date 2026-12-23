"""BUG (broken .glb): the lips and wall feet left an accessor with only its type beside each one they wrote, and the game refuses the whole
file ("missing field count"). The two passes the importer runs, on made-up maps; every written file is read back."""
import glob
import json
import os
import struct

import building_foot
import lip_close
from test_building_foot import FM, building
from test_lip_close import step


def assert_whole(folder):
    files = glob.glob(os.path.join(folder, '*.glb'))
    assert files
    for path in files:
        with open(path, 'rb') as f:
            data = f.read()
        j = json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])
        used = set()
        for mesh in j['meshes']:
            for p in mesh['primitives']:
                used.update(p['attributes'].values())
                used.add(p.get('indices'))
        for i, a in enumerate(j['accessors']):
            assert 'count' in a and 'bufferView' in a, '%s: accessor %d is %s' % (os.path.basename(path), i, a)
            assert i in used, '%s: accessor %d is used by nothing' % (os.path.basename(path), i)


def test_a_closed_lip_leaves_no_accessor_without_count(tmp_path):
    step(str(tmp_path / 'g.glb'), 0.47)
    assert lip_close.apply(str(tmp_path), 't', dict(scenes=[dict(path='letsgo/g.glb')]), log=lambda s: None)
    assert_whole(str(tmp_path))


def test_a_wall_foot_leaves_no_accessor_without_count(tmp_path):
    entry = building(tmp_path, [(0.0, 1.0, 0.0, 1.0, 3.0)])
    assert building_foot.apply(str(tmp_path), 't', FM, entry, log=lambda s: None)
    assert_whole(str(tmp_path))
