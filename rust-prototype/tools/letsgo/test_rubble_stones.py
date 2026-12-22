"""BUG-05ef721b, first miss: the Mansion's heap looked like crumpled paper: the rock shared normals across its hard edges (white to near black inside one face)
and carried a wall's picture. Each face of a stone has its own normal, turned outward, and the stones carry one stone picture."""
import json
import math
import os
import struct

import gf2glb
import room_cover

CORNERS = [(x, y, z) for x in (-0.5, 0.5) for y in (0.0, 1.0) for z in (-0.25, 0.25)]
FACES = ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (1, 5, 7, 3), (0, 2, 6, 4))      # each wound outward


def smooth_box(path):
    """A block whose corners carry one normal for all three faces (pointing from its middle), one face wound inward: what the rock does."""
    g = gf2glb.GLB()
    nrm = []
    for x, y, z in CORNERS:
        n = (x, y - 0.5, z)
        nrm.append(tuple(a / math.sqrt(sum(b * b for b in n)) for a in n))
    idx = []
    for k, (a, b, c, d) in enumerate(FACES):
        quad = [a, b, c, a, c, d]
        idx += quad[::-1] if k == 0 else quad
    mat = g.material("wall", None, False, True, (1, 1, 1, 1))
    g.j["meshes"].append(dict(name="m", primitives=[dict(attributes=dict(POSITION=g.acc(CORNERS, "VEC3", minmax=True), NORMAL=g.acc(nrm, "VEC3"),
                                                                           COLOR_0=g.acc([(0.7, 0.7, 0.6, 1.0)] * 8, "VEC4")), indices=g.acc(idx, "SCALAR", comp=5125, target=34963), material=mat)]))
    g.j["nodes"].append(dict(name="m", mesh=0))
    g.j["scenes"][0]["nodes"] = [0]
    for k in ("textures", "images"):
        del g.j[k]
    g.save(path)


def test_each_face_of_a_stone_has_its_own_outward_normal_and_one_stone_picture(tmp_path):
    src, dst = str(tmp_path / "src.glb"), str(tmp_path / "heap.glb")
    smooth_box(src)
    room_cover.heap_piece(src, dst, (0.92, 0.92))
    j, _, prims = room_cover._glb_prims(dst)
    assert len(j["materials"]) == 1 and "baseColorTexture" in j["materials"][0]["pbrMetallicRoughness"] and len(j["images"]) == 1
    seen = 0
    for _, _, names, comps, tris in prims:
        assert "COLOR_0" not in names and "TEXCOORD_0" in names
        for t in tris:
            a, b, c = (v[:3] for v in t)
            u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
            g = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
            length = math.sqrt(sum(x * x for x in g))
            for vert in t:
                assert sum(x / length * y for x, y in zip(g, vert[3:6])) > 0.999, "the face's own normal, wound the same way"
            seen += 1
        # outward: of every stone's twelve triangles, each normal points away from the stone's middle
        for s in range(0, len(tris), 12):
            stone = tris[s:s + 12]
            mid = [sum(v[i] for t in stone for v in t) / 36 for i in range(3)]
            for t in stone:
                assert sum((sum(v[i] for v in t) / 3 - mid[i]) * t[0][3 + i] for i in range(3)) > 0, "turned inside out"
    assert seen > 0 and seen % 12 == 0
