"""water-speed-3 (import speed, no change to any made file): harbour_rules.triangles_uv reads its accessors as arrays and must give the very floats
the per-element reading (triangles_uv_reference) gives; wet_rules keeps what one file gives the foam test for the length of a map's step and reads
a file again when its bytes have changed."""
import json
import os
import struct
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import harbour_rules as hr  # noqa: E402
import wet_rules  # noqa: E402


def write_glb(path, nodes, verts, uvs, idx, material='sea_com|pic', kind=None, stride=0):
    """One mesh node tree. verts/uvs float32; `stride` > 12 interleaves the positions with padding to prove strides are honoured."""
    pos = b''.join(struct.pack('<3f', *v) + (b'\0' * (stride - 12) if stride > 12 else b'') for v in verts)
    uv = b''.join(struct.pack('<2f', *u) for u in uvs)
    ix = struct.pack('<%dI' % len(idx), *idx)
    blob = pos + uv + ix
    views = [dict(buffer=0, byteOffset=0, byteLength=len(pos)), dict(buffer=0, byteOffset=len(pos), byteLength=len(uv)), dict(buffer=0, byteOffset=len(pos) + len(uv), byteLength=len(ix))]
    if stride > 12:
        views[0]['byteStride'] = stride
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=nodes,
             meshes=[dict(primitives=[dict(attributes=dict(POSITION=0, TEXCOORD_0=1), indices=2, material=0)])],
             materials=[dict(name=material, extras=dict(lg=dict(kind=kind)) if kind is not None else {})],
             accessors=[dict(bufferView=0, componentType=5126, count=len(verts), type='VEC3'), dict(bufferView=1, componentType=5126, count=len(uvs), type='VEC2'),
                        dict(bufferView=2, componentType=5125, count=len(idx), type='SCALAR')],
             bufferViews=views, buffers=[dict(byteLength=len(blob))])
    js = json.dumps(j).encode()
    js += b' ' * (-len(js) % 4)
    blob += b'\0' * (-len(blob) % 4)
    total = 12 + 8 + len(js) + 8 + len(blob)
    open(path, 'wb').write(b'glTF' + struct.pack('<II', 2, total) + struct.pack('<I', len(js)) + b'JSON' + js + struct.pack('<I', len(blob)) + b'BIN\0' + blob)


def test_the_array_reading_gives_the_same_floats_as_the_per_element_one():
    d = tempfile.mkdtemp()
    nodes = [dict(children=[1], translation=[0.1, 0.2, 0.3], rotation=[0.0, 0.3826834, 0.0, 0.9238795], scale=[1.1, 0.9, 1.3]),
             dict(mesh=0, translation=[-3.7, 0.01, 2.2])]
    verts = [(0.1, 0.2, 0.3), (1.7, 0.2, 0.31), (0.1, 3.3, 1.9), (2.2, 2.2, 2.2), (-5.5, 0.07, 9.1)]
    uvs = [(0.0, 0.0), (1.0, 0.1), (0.3, 0.7), (0.9, 0.9), (0.123, 4.56)]
    idx = [0, 1, 2, 2, 1, 3, 4, 3, 0]
    for stride in (0, 16):
        p = os.path.join(d, 'a%d.glb' % stride)
        write_glb(p, nodes, verts, uvs, idx, stride=stride)
        new, old = hr.triangles_uv(p), hr.triangles_uv_reference(p)
        assert len(new) == 3 and new == old, stride


def test_a_per_file_result_is_made_once_and_again_when_the_file_changes():
    wet_rules._PER_FILE.clear()
    d = tempfile.mkdtemp()
    p = os.path.join(d, 'f.glb')
    open(p, 'wb').write(b'one')
    calls = []
    make = lambda: calls.append(1) or len(calls)
    assert wet_rules._per_file('k', p, None, make) == 1 and wet_rules._per_file('k', p, None, make) == 1 and len(calls) == 1
    open(p, 'wb').write(b'a longer second state')
    assert wet_rules._per_file('k', p, None, make) == 2 and len(calls) == 2
    assert wet_rules._per_file('k', p, 'other', make) == 3     # another extra is another entry
    wet_rules._PER_FILE.clear()


def test_the_water_sheet_function_is_what_the_files_hold_after_a_rewrite():
    wet_rules._PER_FILE.clear()
    d = tempfile.mkdtemp()
    p = os.path.join(d, 's.glb')
    flat = [(0, 0, 0), (4, 0, 0), (0, 0, 4)]
    write_glb(p, [dict(mesh=0)], flat, [(0, 0)] * 3, [0, 1, 2], kind=gf2glb.KIND_WATER)
    sheet = wet_rules._water_sheets([p])
    assert sheet(1.0, 1.0) and not sheet(3.5, 3.5)
    before = os.stat(p).st_mtime_ns
    write_glb(p, [dict(mesh=0)], [(10, 0, 10), (14, 0, 10), (10, 0, 14)], [(0, 0)] * 3, [0, 1, 2], kind=gf2glb.KIND_WATER)
    # the file's state is (path, size, mtime_ns): two writes of the same size inside one clock tick (Windows' coarse file time) look the same, so the test makes the
    # second write's time differ, as a real rewrite minutes later does (flaked once in #1481's suite)
    os.utime(p, ns=(before + 10_000_000, before + 10_000_000))
    sheet = wet_rules._water_sheets([p])
    assert sheet(11.0, 11.0) and not sheet(1.0, 1.0)
    wet_rules._PER_FILE.clear()
