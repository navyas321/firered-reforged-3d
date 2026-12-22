"""setup-speed: a fill's thing file is written with its whole model's vertex lists and read again by every later step; trimmed to the vertices it uses, the map's
merged fills scene is byte for byte the same. A made-up file of many unused vertices, no game file."""
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glb_merge  # noqa: E402

VERTICES = 300
USED = [7, 250, 90, 91]


def made(path):
    """One mesh of one primitive: two triangles over four of 300 vertices, with a crown vertex hanging from a trunk vertex and a crown vertex nothing draws."""
    out = glb_merge.Out()

    def acc(data, comp, count, kind, **more):
        out.j['accessors'].append(dict(bufferView=out.view(data, {}), componentType=comp, count=count, type=kind, **more))
        return len(out.j['accessors']) - 1
    pos = [(v * 0.5, v % 3 * 1.0, -v * 0.25) for v in range(VERTICES)]
    p = acc(struct.pack('<%df' % (3 * VERTICES), *[c for x in pos for c in x]), 5126, VERTICES, 'VEC3', min=[0.0, 0.0, -74.75], max=[149.5, 2.0, 0.0])
    idx = [USED[0], USED[1], USED[2], USED[2], USED[1], USED[3]]
    i = acc(struct.pack('<6I', *idx), 5125, 6, 'SCALAR')
    out.j['meshes'] = [dict(name='thing', primitives=[dict(attributes=dict(POSITION=p), indices=i)], extras=dict(lg_crowns=[[90, 2, 7], [200, 1, 7]]))]
    out.j['nodes'] = [dict(mesh=0)]
    out.j['scenes'] = [dict(nodes=[0])]
    out.save(path)


def test_the_trimmed_thing_holds_only_its_own_vertices_and_merges_the_same(tmp_path):
    whole, trimmed = str(tmp_path / 'whole.glb'), str(tmp_path / 'trimmed.glb')
    made(whole)
    made(trimmed)
    glb_merge.trim(trimmed)
    j, b = glb_merge.read(trimmed)
    pos = j['meshes'][0]['primitives'][0]['attributes']['POSITION']
    assert j['accessors'][pos]['count'] == len(USED), 'the vertices held are the ones drawn'
    assert os.path.getsize(trimmed) < os.path.getsize(whole) / 3
    merged = []
    for src in (whole, trimmed):
        out = str(tmp_path / 'merged.glb')
        glb_merge.merge([(src, [(0.0, 0.0, 0.0), (3.0, 0.5, 2.0, 0.9)])], out)
        merged.append(open(out, 'rb').read())
    assert merged[0] == merged[1]
