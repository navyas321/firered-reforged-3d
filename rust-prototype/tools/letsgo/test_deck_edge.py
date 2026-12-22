"""BUG-eb16ea34: the sea of the S.S. Anne's deck was a sheet that ended in a straight edge with sky beside it: it reaches the horizon on every side."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import scene_ground  # noqa: E402
import world_fit  # noqa: E402


def made_deck(path, quads):
    """A made scene: `quads` is [(node name, material name, four corners)]."""
    g = gf2glb.GLB()
    corners_cm = lambda c: [(x * 100, y * 100, z * 100) for x, y, z in c]      # as a converted scene holds them, under a root that scales them to cells
    for name, material, corners in quads:
        mat = g.material(material, None, False, True, (1, 1, 1, 1))
        g.j["meshes"].append(dict(name=name, primitives=[dict(attributes=dict(POSITION=g.acc(corners_cm(corners), "VEC3", minmax=True),
                                                                              TEXCOORD_0=g.acc([(c[0] / 10, c[2] / 10) for c in corners], "VEC2")),
                                                              indices=g.acc([0, 1, 2, 0, 2, 3], "SCALAR", comp=5125, target=34963), material=mat)]))
        g.j["nodes"].append(dict(name=name, mesh=len(g.j["meshes"]) - 1))
    g.j["nodes"].append(dict(name="letsgo_root", scale=[0.01, 0.01, 0.01], children=list(range(len(g.j["nodes"])))))
    g.j["scenes"][0]["nodes"] = [len(g.j["nodes"]) - 1]
    for k in ("textures", "images"):
        del g.j[k]
    g.save(path)


def flat(x0, x1, z0, z1, y=0.0):
    return [(x0, y, z0), (x0, y, z1), (x1, y, z1), (x1, y, z0)]


def points(path, name):
    return [v for n, _, t in world_fit.glb_triangles(path, materials=True) if name in n for v in t]


def test_the_sea_reaches_the_horizon_on_every_side(tmp_path):
    path = str(tmp_path / "s.glb")
    made_deck(path, [("umi_panel", "sea_com|None", flat(-20, 10, -30, 22, -7.0)), ("umi_panel3", "sea_com|None", flat(10, 70, -30, 22, -7.0)), ("floor", "floor", flat(0, 10, 0, 10))])
    scene_ground.sea_to_horizon(path)
    pts = points(path, "umi_")
    assert min(v[0] for v in pts) <= -400 and max(v[0] for v in pts) >= 400 and min(v[2] for v in pts) <= -400 and max(v[2] for v in pts) >= 400
    assert {round(v[1], 3) for v in pts} == {-7.0}
    assert any(abs(v[0] - 10) < 1e-6 for v in pts), "the seam between two panels stays"
    assert max(v[0] for v in points(path, "floor")) == 10, "only the sea moves"
