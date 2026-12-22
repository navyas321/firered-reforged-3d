"""setup-speed: a fill's thing is converted from the sub-mesh of its kept parts (gf2glb `kept_only`), not from its whole model's mesh, and the map's merged
fills scene is byte for byte the same. A made-up model (trees with crowns that hang from their trunks, a wall, a fence, painted ground), no game file.

usage: python -m pytest tools/letsgo/test_fill_kept_meshes.py"""
import math
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gf2glb  # noqa: E402
import glb_merge  # noqa: E402
import test_tree_crowns as T  # noqa: E402

PLACES = [(0.3, (100.0, 5.0, 200.0)), (2.1, (190.0, -3.0, 230.0)), (4.0, (150.0, 12.0, 600.0)), (5.5, (-300.0, 0.0, -80.0))]


def model():
    """(m, mesh, cols): four trees (two close enough for one canopy's centre to read the other), two walls, two fences and a painted ground card."""
    trees = [T.place_tree(T.tree_shape(), yaw, at) for yaw, at in PLACES]
    tris, cols, _ = T.batch(trees)
    cols = {k: list(v) for k, v in cols.items()}
    n = len(cols[0])
    faces = {}
    for mat, _, t in tris:
        faces.setdefault(mat, []).extend(t)
    of_tree = []      # the vertices of each tree
    sizes = (len(trees[0][0]), len(trees[0][3]))
    for i in range(4):
        of_tree.append(set(range(i * sizes[0], (i + 1) * sizes[0])) | set(range(4 * sizes[0] + i * sizes[1], 4 * sizes[0] + (i + 1) * sizes[1])))
    quads = {}
    for name, x, z in (('wall01', 120.0, 260.0), ('wall01', 700.0, 700.0), ('fence01', 140.0, 180.0), ('fence01', -600.0, 40.0), ('ground01', 90.0, 190.0)):
        base = len(cols[0])
        for dx, dy in ((0, 0), (20, 0), (20, 10), (0, 10)):
            for k in cols:
                cols[k].append(cols[k][0])
            cols[0][-1] = (x + dx, 0.0 if name == 'ground01' else float(dy), z + (dy if name == 'ground01' else 0.0)) + tuple(cols[0][0][3:])
        faces.setdefault(name, []).extend(base + i for i in (0, 1, 2, 0, 2, 3))
        quads.setdefault(name, []).append(set(range(base, base + 4)))
    shaders = {T.TRUNK: T.TRUNK_SHADER, T.CROWN: T.CROWN_SHADER, 'wall01': 'FieldObjectShader', 'fence01': 'FieldObjectShader', 'ground01': 'FieldGroundShader01'}
    names = sorted(faces)
    mats = [dict(name=x, shader=shaders[x], maps=[], values={}, switches={}, colors={}) for x in names]
    mesh = dict(polys=[dict(material=i, faces=faces[x]) for i, x in enumerate(names)])
    bone = dict(name='things', parent=-1, trans=(0, 0, 0), rot=(0, 0, 0), scale=(1, 1, 1))
    m = dict(materials=mats, meshes=[mesh], groups=[dict(mesh=0, bone=0)], bones=[bone], textures=[])
    return m, mesh, cols, of_tree, quads


def converted(monkeypatch, tmp_path, name, keep_verts, **more):
    m, mesh, cols, _, _ = model()
    gf2glb.clear_caches()
    gf2glb._DECODED[id(mesh)] = (mesh, len(cols[0]), cols)
    monkeypatch.setattr(gf2glb, 'load_model', lambda path: m)
    monkeypatch.delenv('FR3D_CROWN_OWNERS', raising=False)
    skip = {(0, min(c)) for c in gf2glb.mesh_parts(mesh, len(cols[0])) if not keep_verts & set(c)}
    out = str(tmp_path / name)
    gf2glb.convert('made.gfbmdl', str(tmp_path), out, root=(3.0, 4.0, 0.01), skip_parts=skip, lift=lambda x, z: -2.5, stand=lambda x, z: 0.0,
                   authored=lambda x, z: 2.5, **more)
    return out


def positions(path):
    j, _ = glb_merge.read(path)
    return max(j['accessors'][p['attributes']['POSITION']]['count'] for mesh in j['meshes'] for p in mesh['primitives'])


@pytest.mark.parametrize('thing', ['a tree and its crown', 'two near trees', 'a wall', 'a fence', 'a tree, a wall and the painted ground'])
def test_a_thing_made_from_its_kept_parts_merges_the_same(tmp_path, monkeypatch, thing):
    _, _, cols, of_tree, quads = model()
    keep = {'a tree and its crown': of_tree[0], 'two near trees': of_tree[0] | of_tree[1], 'a wall': quads['wall01'][0], 'a fence': quads['fence01'][1],
            'a tree, a wall and the painted ground': of_tree[1] | quads['wall01'][1] | quads['ground01'][0]}[thing]
    whole = converted(monkeypatch, tmp_path, 'whole.glb', keep)
    kept = converted(monkeypatch, tmp_path, 'kept.glb', keep, kept_only=True)
    assert positions(whole) == len(cols[0]) and positions(kept) <= len(keep), 'only the kept parts\' vertices are written'
    merged = []
    for src in (whole, kept):
        glb_merge.trim(src)
        out = str(tmp_path / 'merged.glb')
        glb_merge.merge([(src, [(0.0, 0.0, 0.0), (3.0, 0.5, 2.0, 0.9)])], out)
        merged.append(open(out, 'rb').read())
    assert merged[0] == merged[1]


def test_kept_only_refuses_what_reads_the_parts_taken_away(tmp_path, monkeypatch):
    with pytest.raises(ValueError):
        converted(monkeypatch, tmp_path, 'x.glb', {0}, kept_only=True, band=lambda x, z: 0.0)
