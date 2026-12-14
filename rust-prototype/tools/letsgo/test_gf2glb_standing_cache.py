"""gf2glb: the standing triangles of a mesh are listed once (`whole_standing`), the crown owners and tree ids are what they were, and no cache keeps a mesh past its map.

usage: python -m pytest tools/letsgo/test_gf2glb_standing_cache.py
The fixture is the batched forest of test_tree_crowns (Let's Go's own layout: trunks first, then crowns), as gf2glb reads a mesh."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gf2glb  # noqa: E402
import import_letsgo_field as imp  # noqa: E402
import scenery_kinds  # noqa: E402
import test_tree_crowns as T  # noqa: E402
import tree_crowns  # noqa: E402


def forest():
    """(m, mesh, cols): a mesh of four placed trees as gf2glb.standing_tris reads it, its decoded columns put where gf2glb.decoded finds them."""
    trees = [T.place_tree(T.tree_shape(), yaw, at) for yaw, at in T.FOREST]
    tris, cols, _ = T.batch(trees)
    names = sorted({t[0] for t in tris})
    shaders = {T.TRUNK: T.TRUNK_SHADER, T.CROWN: T.CROWN_SHADER}
    m = dict(materials=[dict(name=n, shader=shaders[n]) for n in names])
    mesh = dict(polys=[dict(material=i, faces=[v for mt, _, t in tris if mt == n for v in t]) for i, n in enumerate(names)])
    gf2glb.clear_caches()
    gf2glb._DECODED[id(mesh)] = (mesh, None, cols)
    return m, mesh, cols


def test_the_three_results_are_what_the_three_separate_listings_gave():
    m, mesh, cols = forest()
    old_tris = gf2glb.standing_tris(m, mesh, lambda pi, t: True)      # what crown_owners and tree_ids each made
    assert old_tris and all(scenery_kinds.standing_piece(x[0]) for x in old_tris)
    old_owner = tree_crowns.owners([x[:3] for x in old_tris], cols, 'w')
    old_trees = tree_crowns.trees([x[:3] for x in old_tris], cols, old_owner)
    assert old_owner and old_trees
    assert gf2glb.crown_owners(m, mesh, 'w') == old_owner
    assert gf2glb.tree_ids(m, mesh, 'w') == old_trees
    whole, slim = gf2glb.whole_standing(m, mesh)
    assert whole == old_tris and slim == [x[:3] for x in old_tris]
    # convert's own list: nothing taken away and nothing left out is the whole list; with parts taken away and a material left out it is what standing_tris gave then
    for gone0, leave_out in ((set(), None), ({0, 1, 2, 3, 4, 5}, None), (set(), lambda mat: mat['name'] == T.TRUNK), ({0, 3}, lambda mat: mat['name'] == T.CROWN)):
        want = gf2glb.standing_tris(m, mesh, lambda pi, t: mesh['polys'][pi]['faces'][t] not in gone0, leave_out)
        got, got_slim = gf2glb.narrowed_standing(m, mesh, gone0, leave_out)
        assert got == want and got_slim == [x[:3] for x in want], (sorted(gone0), leave_out)
    # the second mesh asked for replaces the first one's lists: one mesh's triangles at a time
    other = dict(polys=list(mesh['polys']))
    gf2glb._DECODED[id(other)] = (other, None, cols)
    gf2glb.whole_standing(m, other)
    assert len(gf2glb._WHOLE) == 1 and gf2glb._WHOLE[0][0] is other


def test_every_cache_is_empty_after_reset_process_state():
    m, mesh, cols = forest()
    gf2glb.crown_owners(m, mesh, 'w')
    gf2glb.tree_ids(m, mesh, 'w')
    assert gf2glb._OWNERS and gf2glb._WHOLE and gf2glb._DECODED, 'the fixture filled the caches'
    models = imp.Models(os.devnull, '.')
    imp.reset_process_state(models, {}, 'viridian', '.', stopped=True)
    for name in ('_FILES', '_MODELS', '_DECODED', '_COMPS', '_CANOPY', '_OWNERS', '_WHOLE'):
        assert not getattr(gf2glb, name), name + ' is empty after a map'


def test_a_battle_arena_is_converted_without_asking_for_crown_owners():
    """0.20.1's Setup stopped at the battle arenas: `convert` asked tree_crowns for the owners of every mesh of every file it made, and an arena's
    trees are not a field's batched forest (TreeCrownUnmatched, btl_N_grass mesh 18). No fill and no census reads an arena, so its importer says
    `crowns=False`, and `convert` asks only when `crowns` is set (its default, for the field's files)."""
    import ast
    import inspect
    assert inspect.signature(gf2glb.convert).parameters['crowns'].default is True
    src = open(os.path.join(HERE, 'import_letsgo_battle.py'), encoding='utf-8').read()
    calls = [c for c in ast.walk(ast.parse(src)) if isinstance(c, ast.Call) and getattr(c.func, 'attr', None) == 'convert']
    assert calls and all(any(k.arg == 'crowns' and getattr(k.value, 'value', None) is False for k in c.keywords) for c in calls)
    body = inspect.getsource(gf2glb.convert)
    assert 'if crowns else {}' in body, 'the owners written into the file are asked for only when `crowns` is set'
