"""A crown whose trunk lost faces (BUG-2601b098's building cut, the clip under the crown): Route 10 and Celadon stopped with TreeCrownOwner, the
crown hanging from a trunk corner no drawn triangle holds."""
import os
import tempfile

import area_rules
import gf2glb
import standing_glb
import test_tree_crowns as made
import wet_rules

TRUNK, CROWN = made.TRUNK, made.CROWN


def top_corner_first():
    """made.tree_shape with the trunk's first two corners changed round: the corner its crown hangs from (the least) is at the top."""
    tp, tk, tt, cp, ck, ct = made.tree_shape()
    swap = {0: 1, 1: 0}
    tp = [tp[swap.get(i, i)] for i in range(len(tp))]
    tk = [tk[swap.get(i, i)] for i in range(len(tk))]
    return tp, tk, [tuple(swap.get(i, i) for i in t) for t in tt], cp, ck, ct


def made_model(shape=made.tree_shape):
    """Two trees as convert reads a model."""
    trees = [made.place_tree(shape(), 0.0, (0.0, 0.0, 0.0)), made.place_tree(shape(), 1.0, (500.0, 0.0, 0.0))]
    tris, cols, _ = made.batch(trees)
    m = made.batched_model(tris, cols)
    shaders = {TRUNK: made.TRUNK_SHADER, CROWN: made.CROWN_SHADER}
    for mat in m['materials']:
        mat.update(shader=shaders[mat['name']], switches={}, values={}, colors={}, textures={}, maps=[])
    m['bones'][0].update(trans=(0.0, 0.0, 0.0), rot=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0))
    return m, tris, cols


def pieces_of(out):
    """The file read as take_trees reads it: (its trunk pieces, the crowns that follow one)."""
    g = standing_glb.Glb(out)
    got = [p for path, _, mtx in g.mesh_nodes() for p in g.pieces(path[-1], mtx)[0]]
    return [p for p in got if p['foot'] is not None], [p for p in got if p['follows'] is not None]


def read_back(monkeypatch, drop, tree_clip=None, shape=made.tree_shape, water_at=None):
    """convert (and take_trees of the tree standing on the water at `water_at`), then pieces_of the file."""
    m, tris, cols = made_model(shape)
    work = tempfile.mkdtemp()
    mdl = os.path.join(work, 'trees.mdl')
    monkeypatch.setattr(gf2glb, 'load_model', lambda path: m)
    monkeypatch.setattr(gf2glb, 'decoded', lambda mesh: (len(cols[0]), cols))
    monkeypatch.setattr(gf2glb, '_columns', lambda mesh: cols)
    out = os.path.join(work, 'trees.glb')
    gf2glb.convert(mdl, work, out, drop=drop, tree_clip=tree_clip, lift=lambda x, z: 0.0, stand=lambda x, z: 0.0, authored=lambda x, z: 0.0)
    if water_at is not None:
        taken, _ = wet_rules.take_trees(out, {area_rules.cell_of(*water_at): -1000.0}, lambda x, z: [])
        assert taken
    return pieces_of(out)


def near_first(info):
    return abs(info[0]) < 100.0


def first_corner_cut(name, info):
    """The faces of the first tree's trunk that hold its least corner (the one its crown hangs from) are inside a building."""
    return name == TRUNK and any(abs(x - 8.0) < 0.01 and abs(z) < 0.01 for x, z in info[3])


def whole_trunk_cut(name, info):
    return name == TRUNK and near_first(info)


def test_a_crown_is_handed_to_a_corner_of_its_trunk_that_stays(monkeypatch):
    trunks, crowns = read_back(monkeypatch, first_corner_cut)
    assert len(trunks) == 2 and len(crowns) == 12


def test_a_tree_one_sees_keeps_its_trunk_and_crown(monkeypatch):
    trunks, crowns = read_back(monkeypatch, whole_trunk_cut)
    assert len(trunks) == 2 and len(crowns) == 12


def test_a_tree_taken_whole_goes_whole(monkeypatch):
    trunks, crowns = read_back(monkeypatch, lambda name, info: near_first(info))
    assert len(trunks) == 1 and len(crowns) == 6


def test_a_trunk_clipped_under_its_crown_keeps_the_crown(monkeypatch):
    trunks, crowns = read_back(monkeypatch, lambda name, info: False, tree_clip=lambda name, info: 15.0 if name == TRUNK else None,
                                shape=top_corner_first)
    assert len(trunks) == 2 and len(crowns) == 12


def test_take_trees_takes_a_handed_on_crown_with_its_trunk(monkeypatch):
    tp = made.place_tree(made.tree_shape(), 0.0, (0.0, 0.0, 0.0))[0]
    foot = min(tp, key=lambda v: (v[1], v[0], v[2]))
    trunks, crowns = read_back(monkeypatch, first_corner_cut, water_at=(foot[0], foot[2]))
    assert len(trunks) == 1 and len(crowns) == 6
