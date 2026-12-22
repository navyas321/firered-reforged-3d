"""Sheets over stairs (BUG-028f73a1, Cerulean's steps by the water, cells (9..10,15)): where the model has its own stairs under a cell, the model is not cut and no sheet or
quad of ours is laid there; a real hole in a cell beside the stair still gets its ground. Made-up model and cells: no game file.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_model_stairs.py"""
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ground_cut  # noqa: E402
import terrain  # noqa: E402
import wet_rules  # noqa: E402

RES = 4


def model(quads):
    """quads: [(material, x0, x1, z0, z1, y)], each two flat triangles facing up."""
    pts, polys, mats = [], [], []
    for k, (name, x0, x1, z0, z1, y) in enumerate(quads):
        base = len(pts)
        pts += [(x0, y, z0), (x0, y, z1), (x1, y, z0), (x1, y, z1)]
        polys.append(dict(material=k, faces=[base + i for i in (0, 1, 2, 2, 1, 3)]))
        mats.append(dict(name=name))
    data = b''.join(struct.pack('<3f', *p) for p in pts)
    mesh = dict(attrs=[dict(type=0, fmt=0, count=3)], data=data, polys=polys)
    return dict(groups=[dict(mesh=0, bone=0)], meshes=[mesh], materials=mats, bones=[dict(name='x', parent=-1)])


def test_a_stair_over_part_of_a_cell_makes_it_the_models_cell_and_leaves_the_one_beside_it():
    # Cerulean (9,15): a stair over the cell's left half; grass on the cell beside it
    m = model([('stairs01_03_area04', -0.25, 0.0, -0.5, 0.4, 0.2), ('grass01_com_soil01_com', 0.5, 1.5, -0.5, 0.5, 0.0)])
    assert terrain.stair_cells(m, (0.0, 0.0, 1.0), 2, 1, RES) == {(0, 0)}


def test_the_stair_cell_is_neither_cut_nor_drawn_and_the_hole_beside_it_stays():
    mark = [[True] * (2 * RES) for _ in range(RES)]
    walk = {(1, 1), (5, 1)}
    out, left = ground_cut.leave_cells(mark, walk, {(0, 0)}, RES)
    assert all(row == [False] * RES + [True] * RES for row in out), out
    assert left == {(5, 1)}
    assert mark[0][0] and (1, 1) in walk      # the arguments are not changed


def test_no_walked_quad_is_laid_on_a_stair_cell():
    layers = {(j, i): [(0.0, 'land', 'grass01_com_soil01_com')] for j in range(RES) for i in range(2 * RES)}
    layers[(1, 1)].append((0.2, 'land', 'stairs01_03_area04|0'))
    assert wet_rules.stair_layer_cells(layers, RES) == {(0, 0)}
