"""BUG-268a6413 (D-1152): scene_ground.cut_over_cells cuts a placed building's glb by pieces over the cells it still covers: what stands between a quarter tile
and 2.0 over them goes, what is under and over stays, the cut edge against a cell FireRed blocks is closed with a quad in the part's own material. Made scene."""
import math
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb
import scene_fit
import scene_ground as G


def made_building(tris, scale=1.0, at=(0.0, 0.0)):
    """A glb of one part `wall` (material `wall`, picture coordinates) of the triangles `tris` (tile units), under a `letsgo_root` node of `scale` at `at`."""
    g = gf2glb.GLB()
    g.j["materials"].append(dict(name="wall"))
    g.j["nodes"] += [dict(name="letsgo_root", translation=[at[0], 0, at[1]], scale=[scale] * 3, children=[1]), dict(name="wall", mesh=0)]
    pos, uv, nor, idx = [], [], [], []
    for tri in tris:
        for v in tri:
            idx.append(len(pos))
            pos.append(((v[0] - at[0]) / scale, v[1] / scale, (v[2] - at[1]) / scale))
            uv.append((v[0], v[1]))
            nor.append((0.0, 0.0, 1.0))
    g.j["meshes"].append(dict(name="wall", primitives=[dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True), NORMAL=g.acc(nor, "VEC3"), TEXCOORD_0=g.acc(uv, "VEC2")),
                                                               indices=g.acc(idx, "SCALAR", 5125, 34963), material=0)]))
    g.j["scenes"][0]["nodes"] = [0]
    for k in ("textures", "images"):
        if not g.j[k]:
            del g.j[k]
    path = os.path.join(tempfile.mkdtemp(), "building.glb")
    g.save(path)
    return path


def read_tris(path):
    j, blob = G._read(path)
    root = next(n for n in j["nodes"] if n.get("name") == "letsgo_root")
    tx, _, tz = root["translation"]
    sc = root["scale"][0]
    out = []
    for mesh in j["meshes"]:
        for prim in mesh["primitives"]:
            pos = scene_fit._accessor(j, bytes(blob), prim["attributes"]["POSITION"])
            idx = [i[0] for i in scene_fit._accessor(j, bytes(blob), prim["indices"])]
            for t in range(0, len(idx), 3):
                out.append([(tx + sc * pos[i][0], sc * pos[i][1], tz + sc * pos[i][2]) for i in idx[t:t + 3]])
    return out


def pieces_over(path, cell, lo, hi):
    """The triangles (middle in the band lo..hi over cell) that are left."""
    n = 0
    for t in read_tris(path):
        cx, cy, cz = (sum(v[k] for v in t) / 3 for k in range(3))
        if (math.floor(cx + 0.5), math.floor(cz + 0.5)) == cell and lo <= cy < hi and scene_fit._area([list(v) for v in t]) > 1e-6 and not G._on_cell_border(t):
            n += 1
    return n


# a wall in the plane z = 0, along x from -0.5 to 1.5 (cells 0 and 1 of row 0), 3 high
WALL = [[(-0.5, 0.0, 0.0), (1.5, 0.0, 0.0), (1.5, 3.0, 0.0)], [(-0.5, 0.0, 0.0), (1.5, 3.0, 0.0), (-0.5, 3.0, 0.0)]]


def test_a_wall_over_a_walkable_cell_is_cut_between_a_quarter_and_two_and_closed_against_the_rock():
    path = made_building(WALL, scale=2.0, at=(0.3, -0.2))
    gone, closed = G.cut_over_cells(path, {(1, 0)}, {(0, 0)}, lambda x, z: 0.0)
    assert gone.get("wall", 0) > 0 and closed == {"wall": 1}, (gone, closed)
    assert pieces_over(path, (1, 0), 0.25, 2.0) == 0, 'nothing stands in the walk band over the cell'
    assert pieces_over(path, (1, 0), 2.0, 3.01) > 0, 'what stands over 2.0 stays (D-617: eaves)'
    assert pieces_over(path, (1, 0), -1.0, 0.25) > 0, 'what is under a quarter stays'
    assert pieces_over(path, (0, 0), 0.25, 2.0) > 0, 'the cell beside it, which FireRed blocks, keeps its wall'
    # the closing quad stands MARGIN into the blocked cell beside it (x = 0.5 - MARGIN, so no sample of the walk measure falls in the cell), from the ground up to the top of what was cut (2.0)
    quad = [t for t in read_tris(path) if all(abs(v[0] - (0.5 - G.MARGIN)) < 1e-4 for v in t) and max(v[2] for v in t) - min(v[2] for v in t) > 0.9]
    assert quad and abs(max(v[1] for t in quad for v in t) - 2.0) < 1e-4, quad


def test_cutting_twice_cuts_nothing_more_and_a_cell_nobody_stands_in_changes_nothing():
    path = made_building(WALL)
    assert G.cut_over_cells(path, {(5, 5)}, set(), lambda x, z: 0.0) == ({}, {})
    G.cut_over_cells(path, {(1, 0)}, {(0, 0)}, lambda x, z: 0.0)
    assert G.cut_over_cells(path, {(1, 0)}, {(0, 0)}, lambda x, z: 0.0) == ({}, {})


def test_the_band_is_read_over_the_ground_there():
    path = made_building(WALL)
    G.cut_over_cells(path, {(1, 0)}, {(0, 0)}, lambda x, z: 1.0)      # the ground is 1.0 up: the band is 1.25 to 3.0
    assert pieces_over(path, (1, 0), 1.25, 3.0) == 0 and pieces_over(path, (1, 0), 0.0, 1.25) > 0


def test_a_cut_edge_against_a_walkable_neighbour_is_not_closed():
    path = made_building(WALL)
    gone, closed = G.cut_over_cells(path, {(1, 0)}, set(), lambda x, z: 0.0)       # cell (0, 0) is not blocked: one walks there
    assert gone.get("wall", 0) > 0 and closed == {}, (gone, closed)
    assert not [t for t in read_tris(path) if all(abs(v[0] - (0.5 - G.MARGIN)) < 1e-4 for v in t) and max(v[2] for v in t) - min(v[2] for v in t) > 0.9], 'no quad on the walkable side'
