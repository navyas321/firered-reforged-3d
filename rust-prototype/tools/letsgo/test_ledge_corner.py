"""pewter-ledge-corner (1.3.1, ledge_corner.py): two runs of Let's Go's cliff that stop short of each other are closed: a corner by a mitre, a straight gap
from both ends to the middle; a gap too wide, or two ends that do not face each other, stay as they are. Made-up runs written as a glb, no game files.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_ledge_corner.py"""
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glb_merge  # noqa: E402
import ledge_corner  # noqa: E402
import world_fit  # noqa: E402

PROFILE = [(0.0, 0.0), (0.02, 0.05), (0.05, 0.17), (0.07, 0.22), (0.1, 0.35), (0.13, 0.4), (0.25, 0.48)]     # sideways, height: the foot to the lip


def run(a, b, base, along='z'):
    """One straight run of the cliff from `a` to `b` along z (or x): its profile at `base` across; triangles as ledge_corner reads them."""
    tris = []
    for (o1, y1), (o2, y2) in zip(PROFILE, PROFILE[1:]):
        pt = (lambda pos, o, y: (base + o, y, pos)) if along == 'z' else (lambda pos, o, y: (pos, y, base + o))
        v = lambda pos, o, y: pt(pos, o, y) + (0.0, 1.0, 0.0, pos * 0.1, o, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0)
        q = [v(a, o1, y1), v(a, o2, y2), v(b, o2, y2), v(b, o1, y1)]
        tris += [(0, (q[0], q[1], q[2])), (0, (q[0], q[2], q[3]))]
    return tris


def glb(path, tris, scale=0.01, shift=(0.75, 0.0, -0.25)):
    """The triangles `tris` as the importer's file: letsgo_root (scale, shift) / cliff01 / cliff01_01, one primitive of the material cliff01_com_grass01_com."""
    pos = [tuple((v[c] - shift[c]) / scale for c in range(3)) for _, t in tris for v in t]
    blob = bytearray()
    views, acc = [], []

    def add(values, width, kind, comp=5126, mm=False):
        while len(blob) % 4:
            blob.append(0)
        fmt = '<%d%s' % (len(values) * width, 'f' if comp == 5126 else 'I')
        data = struct.pack(fmt, *[c for r in values for c in (r if width > 1 else (r,))])
        views.append(dict(buffer=0, byteOffset=len(blob), byteLength=len(data)))
        blob.extend(data)
        a = dict(bufferView=len(views) - 1, componentType=comp, count=len(values), type=kind)
        if mm:
            a['min'] = [min(r[c] for r in values) for c in range(width)]
            a['max'] = [max(r[c] for r in values) for c in range(width)]
        acc.append(a)
        return len(acc) - 1
    flat = [v for _, t in tris for v in t]
    att = dict(POSITION=add(pos, 3, 'VEC3', mm=True), NORMAL=add([v[3:6] for v in flat], 3, 'VEC3'), TEXCOORD_0=add([v[6:8] for v in flat], 2, 'VEC2'),
               TEXCOORD_1=add([v[8:10] for v in flat], 2, 'VEC2'), COLOR_0=add([v[10:14] for v in flat], 4, 'VEC4'))
    idx = add(list(range(len(flat))), 1, 'SCALAR', 5125)
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])],
             nodes=[dict(name='letsgo_root', scale=[scale] * 3, translation=list(shift), children=[1]), dict(name='cliff01', children=[2]), dict(name='cliff01_01', mesh=0)],
             meshes=[dict(primitives=[dict(attributes=att, indices=idx, material=0, mode=4)])], materials=[dict(name='cliff01_com_grass01_com|cliff01_com')],
             accessors=acc, bufferViews=views, buffers=[dict(byteLength=len(blob))])
    js = json.dumps(j).encode()
    js += b' ' * ((4 - len(js) % 4) % 4)
    while len(blob) % 4:
        blob.append(0)
    open(path, 'wb').write(struct.pack('<III', 0x46546C67, 2, 28 + len(js) + len(blob)) + struct.pack('<II', len(js), 0x4E4F534A) + js + struct.pack('<II', len(blob), 0x004E4942) + bytes(blob))


def corner():
    """A north-south run (foot at x 0, ending at z 0) and an east-west run (foot at z 0.7, starting at x 0.6, its lip toward -z): the upland is east of the first and north of the second."""
    first = run(-5.0, 0.0, 0.0, 'z')
    second = [(p, tuple(v[:2] + (0.7 - (v[2] - 0.7),) + v[3:] for v in t)) for p, t in run(0.6, 5.0, 0.7, 'x')]
    return first + second


def test_two_runs_that_turn_meet_in_a_mitre_with_the_height_of_each_point():
    tris = corner()
    new = ledge_corner.bridge(tris)
    assert len(new) == 24, len(new)           # two ends face each other: 6 segments, 2 triangles, 2 sides
    corners = {tuple(round(c, 3) for c in v[:3]) for _, t in new for v in t}
    for o, y in PROFILE:                      # the point at each height: the first run's sideways place across, the second run's down the line of the corner
        assert (round(o, 3), round(y, 3), round(0.7 - o, 3)) in corners, (o, y)


def test_a_straight_gap_is_closed_from_both_ends_to_the_middle_and_a_wide_one_is_not():
    near = run(-5.0, 0.0, 0.0, 'z') + run(1.0, 5.0, 0.0, 'z')
    new = ledge_corner.bridge(near)
    assert len(new) == 24
    zs = sorted({round(v[2], 3) for _, t in new for v in t})
    assert zs == [0.0, 0.5, 1.0], zs
    far = run(-5.0, 0.0, 0.0, 'z') + run(2.0, 5.0, 0.0, 'z')
    assert ledge_corner.bridge(far) == []


def test_ends_that_face_the_same_way_or_lie_far_to_the_side_are_left_alone():
    same = run(-5.0, 0.0, 0.0, 'z') + run(-6.0, 0.4, 3.0, 'z')               # a second run beside it, both ending at the same side: nothing faces
    assert ledge_corner.bridge(same) == []
    aside = run(-5.0, 0.0, 0.0, 'z') + run(0.8, 5.0, 4.0, 'z')               # facing, but 4 tiles to the side
    assert ledge_corner.bridge(aside) == []


def test_the_bridge_is_written_as_a_file_the_fills_merge_takes_in_the_file_frame(tmp_path):
    src, out, merged = str(tmp_path / 'm.glb'), str(tmp_path / 'b.glb'), str(tmp_path / 'f.glb')
    glb(src, run(-5.0, 0.0, 0.0, 'z') + run(1.0, 5.0, 0.0, 'z'))
    assert ledge_corner.write(src, out) == 24
    glb_merge.merge([(out, [(0.0, 0.0, 0.0, 1.0)])], merged)
    rows = world_fit.glb_triangles(merged, materials=True)
    assert len(rows) == 24 and {m for _, m, _ in rows} == {'cliff01_com_grass01_com'}
    zs = {round(v[2], 2) for _, _, t in rows for v in t}
    assert min(zs) == 0.0 and max(zs) == 1.0
    glb(src, run(-5.0, 0.0, 0.0, 'z') + run(3.0, 5.0, 0.0, 'z'))
    assert ledge_corner.write(src, out) == 0
