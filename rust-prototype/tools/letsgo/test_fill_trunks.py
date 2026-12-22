"""card forest-trunks (BUG-fe5e733b): a tree the fill plants is a copy of a model's tree, and the copy was converted whole: its trunk stood tiles over its own crown and ended
flat against the sky (Viridian Forest), while the model's own trees are cut at their crowns (viridian-canopy). The copy's trunk is cut at the same line."""
import os

import area_rules
import glb_merge
import import_letsgo_field as field
import test_fill_kept_meshes as kept
import test_tree_crowns as made_trees
import test_tall_trunk_cut as made
from test_area_rules import made_map


def tree(*parts):
    ps = [dict(p, key=(0, i), bbox=(-0.8, 0.8, -0.8, 0.8), low=min(v[1] for _, t in p['tris'] for v in t)) for i, p in enumerate(parts)]
    return dict(kind='tree', parts=ps, centre=(0.0, 0.0), bbox=(-0.8, 0.8, -0.8, 0.8))


def planted(thing):
    fm = made_map(['X'], tree_metatiles=[0])
    out = area_rules.fill(fm, [[0.0]], [('forest', [thing])], [])
    assert out and out[0]['source'], out
    return out[0]['source']


def test_a_planted_tree_whose_trunk_stands_over_its_crown_says_where_the_trunk_is_cut():
    src = planted(tree(made.trunk(9.0), made.crown(4.0, 5.5)))
    assert src['trunk_line'] == round(5.5 - area_rules.TRUNK_INSIDE, 3), src


def test_a_planted_tree_that_ends_in_its_crown_has_no_cut():
    assert 'trunk_line' not in planted(tree(made.trunk(5.0), made.crown(4.0, 5.5)))


def test_the_copy_the_importer_writes_cuts_the_trunk_at_that_line_and_never_a_leaf():
    clip = field.fill_tree_clip({'trunk_line': 5.2}, cave=False)
    line = 5.2 / field.SCALE
    over, under = (0.0, 0.0, 900.0, (), None), (0.0, 0.0, 300.0, (), None)
    assert clip('shadowtable02_t|wood01_forest', over) == line
    assert clip('shadowtable02_t|wood01_forest', under) is None, 'a trunk triangle under the line is drawn whole'
    assert clip('shadowtable01_t3|leaf02_forest', over) is None
    assert field.fill_tree_clip({}, cave=False) is None
    with open(os.path.join(os.path.dirname(os.path.abspath(field.__file__)), 'import_letsgo_field.py'), encoding='utf-8') as f:
        assert 'tree_clip=fill_tree_clip(src, cave)' in f.read(), 'the fill copy is converted with the cut'


def heights(path):
    """{material: (lowest, highest) y of the triangles drawn in it} of a written scene."""
    j, binary = glb_merge.read(path)
    out = {}
    for mesh in j['meshes']:
        for p in mesh['primitives']:
            flat, n, _ = glb_merge.accessor_values(j, binary, p['attributes']['POSITION'])
            used = [flat[i * n + 1] for i in glb_merge.accessor_values(j, binary, p['indices'])[0]]
            out[j['materials'][p['material']]['name']] = (min(used), max(used))
    return out


def test_the_converter_writes_the_kept_tree_of_a_fill_with_its_trunk_cut(tmp_path, monkeypatch):
    """The step the importer calls (gf2glb.convert with kept_only) on a made-up model: it refused `tree_clip`, which reads nothing taken away."""
    of_tree = kept.model()[3]
    clip = field.fill_tree_clip({'trunk_line': 15.0 * field.SCALE}, cave=False)      # the first tree stands from 5 to 35 in the model's units
    whole = heights(kept.converted(monkeypatch, tmp_path, 'whole.glb', of_tree[0], kept_only=True))
    cut = heights(kept.converted(monkeypatch, tmp_path, 'cut.glb', of_tree[0], kept_only=True, tree_clip=clip))
    trunk, crown = (next(n for n in whole if n.startswith(m)) for m in (made_trees.TRUNK, made_trees.CROWN))
    assert cut[trunk][1] - cut[trunk][0] < (whole[trunk][1] - whole[trunk][0]) * 0.5, (whole[trunk], cut[trunk])
    assert cut[crown] == whole[crown]
