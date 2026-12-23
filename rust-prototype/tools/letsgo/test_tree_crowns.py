"""tree_crowns: which trunk each crown part hangs from (design/TREE-CROWN-SEAT.md). Batched meshes are built here as Let's Go stores them:
copies of one tree, each turned and moved, every coordinate rounded once to 32 bits. The real-model checks (road015_1 meshes 22 and 23, road013
meshes 16 and 21, a fill's seat read back) need your own Let's Go files (FIRERED_LETSGO_ROMFS) and are skipped without them.
"""
import math
from collections import Counter
import os
import struct
import sys
import tempfile

import numpy as np
import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import scenery_kinds  # noqa: E402
import standing_glb  # noqa: E402
import tree_crowns  # noqa: E402

TRUNK, TRUNK_SHADER = 'area02_tree2_tree_miki', 'FieldObjectShader'
CROWN, CROWN_SHADER = 'tree004_sha', 'FieldTreeShader02'
ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')


def f32(v):
    return float(np.float32(v))


def tree_shape(weld=False, joined=False):
    """One tree in its own frame: (trunk places, trunk keys, trunk triangles, crown places, crown keys, crown triangles). The trunk is a
    six-sided prism (every corner its own picture place); the crown is cards whose corners repeat picture places, two of them touching at a
    place with one key (as Let's Go's cards do). `weld`: the prism's top front corner is kept once where the others keep it twice. `joined`: the hanging card takes the first card's own
    vertex at the place they share, so the two cards are one part (a copy that joins its cards otherwise, road002_2 mesh 44)."""
    tp, tk, tt = [], [], []
    for i in range(6):
        a = 2 * math.pi * i / 6
        for y in (0.0, 30.0):
            tp.append((8.0 * math.cos(a), y, 8.0 * math.sin(a)))
            tk.append(((i / 6, y / 30), (0.0, 0.0), (128, 96, 64, 255)))
    for i in range(6):
        j = (i + 1) % 6
        tt += [(2 * i, 2 * j, 2 * i + 1), (2 * j, 2 * j + 1, 2 * i + 1)]
    if not weld:
        tp.append(tp[1])                     # the top of the seam: one place, two vertices, two picture places
        tk.append(((1.0, 1.0), (0.0, 0.0), (128, 96, 64, 255)))
        tt[-1] = (2 * 0, len(tp) - 1, 2 * 5 + 1)
    cp, ck, ct = [], [], []
    for c in range(5):
        a = 2 * math.pi * c / 5
        x, z, y = 20.0 * math.cos(a), 20.0 * math.sin(a), 40.0 + 6.0 * c
        base = len(cp)
        corners = [(-12, -10), (12, -10), (12, 10), (-12, 10)]
        for q, (u, w) in enumerate(corners):
            cp.append((x + u * math.cos(a + 1), y + w, z + u * math.sin(a + 1)))
            ck.append(((q % 2, q // 2), (0.25 * (q % 2), 0.25 * (q // 2)), (90, 140, 70, 255)))     # each card wears the same picture
        ct += [(base, base + 1, base + 2), (base, base + 2, base + 3)]
    # A card hanging under the first, sharing one of its places and that place's key (a different vertex).
    base = len(cp)
    hang = [(cp[0][0] + 5, cp[0][1] - 9, cp[0][2]), (cp[0][0] - 5, cp[0][1] - 9, cp[0][2])]
    hang_k = [((0.5, 0.5), (0.1, 0.1), (90, 140, 70, 255)), ((0.5, 0.0), (0.1, 0.0), (90, 140, 70, 255))]
    if joined:
        cp += hang
        ck += hang_k
        ct += [(0, base, base + 1)]
    else:
        cp += [cp[0]] + hang
        ck += [ck[0]] + hang_k
        ct += [(base, base + 1, base + 2)]
    return tp, tk, tt, cp, ck, ct


def place_tree(shape, yaw, at, scale=1.0):
    """The shape turned by `yaw` about y, scaled and moved to `at`, each coordinate rounded once to 32 bits."""
    c, s = math.cos(yaw), math.sin(yaw)

    def move(p):
        x, y, z = p
        return (f32(at[0] + scale * (c * x - s * z)), f32(at[1] + scale * y), f32(at[2] + scale * (s * x + c * z)))
    tp, tk, tt, cp, ck, ct = shape
    return [move(p) for p in tp], tk, tt, [move(p) for p in cp], ck, ct


def batch(trees, crowns_first=False):
    """One mesh of placed trees as gf2glb reads it: (tris [(material, shader, (a, b, c))], cols, {crown vertex: its own trunk's least vertex}).
    All trunks come first, then all crowns (Let's Go's order), unless crowns_first."""
    pos, keys, tris, truth = [], [], [], {}
    trunk_first = []
    for tp, tk, tt, _, _, _ in trees:
        base = len(pos)
        trunk_first.append(base)
        pos += tp
        keys += tk
        tris += [(TRUNK, TRUNK_SHADER, tuple(base + i for i in t)) for t in tt]
    crown_tris = []
    for n, (_, _, _, cp, ck, ct) in enumerate(trees):
        base = len(pos)
        pos += cp
        keys += ck
        crown_tris += [(CROWN, CROWN_SHADER, tuple(base + i for i in t)) for t in ct]
        for v in range(base, base + len(cp)):
            truth[v] = trunk_first[n]
    tris = crown_tris + tris if crowns_first else tris + crown_tris
    cols = {0: [p + (1.0,) for p in pos], 3: [k[0] for k in keys], 4: [k[1] for k in keys], 7: [k[2] for k in keys]}
    return tris, cols, truth


FOREST = [(0.3, (100.0, 5.0, 200.0)), (2.1, (400.0, -3.0, 250.0)), (4.0, (150.0, 12.0, 600.0)), (5.5, (-300.0, 0.0, -80.0))]


def test_each_crown_hangs_from_its_own_trunk_in_a_batched_mesh():
    trees = [place_tree(tree_shape(), yaw, at) for yaw, at in FOREST]
    tris, cols, truth = batch(trees)
    rep = tree_crowns.Report()
    assert tree_crowns.owners(tris, cols, 'forest', rep) == truth
    assert (rep.trees, rep.classes, rep.alone, rep.parts, rep.owned) == (4, 1, 0, 24, 24)
    assert rep.worst_pass['crown'][1] <= rep.worst_pass['crown'][2] and rep.best_fail['crown'][0] > 1.0


@pytest.mark.parametrize('at', [0, 3])
def test_a_copy_that_joins_two_cards_into_one_part_is_still_owned(at):
    # road002_2 mesh 44: one tree's copy keeps two of its cards as one part (they share a vertex), the others as two; the corners and
    # their keys are the same. As the class template (first) and as a member (last), every part has its own tree.
    trees = [place_tree(tree_shape(joined=(n == at)), yaw, pos) for n, (yaw, pos) in enumerate(FOREST)]
    tris, cols, truth = batch(trees)
    rep = tree_crowns.Report()
    assert tree_crowns.owners(tris, cols, 'joined', rep) == truth
    assert (rep.trees, rep.classes, rep.alone, rep.parts, rep.owned) == (4, 1, 0, 23, 23)


def test_a_crown_far_from_its_trunk_and_near_another_is_still_its_own():
    # Two trees placed close and turned so each one's crown reaches over the other's trunk: nearness would swap them, congruence does not.
    trees = [place_tree(tree_shape(), 0.0, (0.0, 0.0, 0.0)), place_tree(tree_shape(), math.pi, (30.0, 0.0, 0.0)),
             place_tree(tree_shape(), 1.0, (500.0, 0.0, 500.0))]
    tris, cols, truth = batch(trees)
    assert tree_crowns.owners(tris, cols) == truth


def test_the_template_is_the_trunk_with_the_most_places_even_when_the_first_trunk_is_the_smallest():
    trees = [place_tree(tree_shape(weld=True), 0.7, (0.0, 0.0, 0.0))] + [place_tree(tree_shape(), yaw, at) for yaw, at in FOREST[1:]]
    tris, cols, truth = batch(trees)
    rep = tree_crowns.Report()
    assert tree_crowns.owners(tris, cols, 'welded first', rep) == truth
    assert rep.classes == 1, 'the welded trunk joins the class of its unwelded copies'


def test_a_tree_alone_in_its_class_owns_the_parts_no_class_took():
    big = place_tree(tree_shape(), 0.0, (0.0, 0.0, 0.0), scale=1.0)
    other = tree_shape()
    tp = [(x * 1.5, y, z * 1.5) for x, y, z in other[0]]          # a different trunk: no similarity carries the prism onto it
    lone = place_tree((tp,) + other[1:], 2.0, (900.0, 0.0, 0.0))
    trees = [big, place_tree(tree_shape(), 1.3, (300.0, 0.0, 0.0)), lone]
    tris, cols, truth = batch(trees)
    rep = tree_crowns.Report()
    assert tree_crowns.owners(tris, cols, 'one alone', rep) == truth
    assert (rep.classes, rep.alone) == (2, 1)


def test_two_trees_alone_with_parts_left_fall_back_to_the_nearest_trunk():
    """D-1105: what the copies cannot decide (here TreeCrownUnmatched) no longer stops the import: the mesh's crowns hang from their nearest
    trunk, and the report names the mesh and why."""
    other = tree_shape()
    wide = place_tree(([(x * 1.5, y, z * 1.5) for x, y, z in other[0]],) + other[1:], 0.0, (0.0, 0.0, 0.0))
    tall = place_tree(([(x, y * 1.7, z) for x, y, z in other[0]],) + other[1:], 0.0, (600.0, 0.0, 0.0))
    tris, cols, truth = batch([wide, tall])
    rep = tree_crowns.Report()
    assert tree_crowns.owners(tris, cols, 'two alone', rep) == truth
    assert len(rep.fallback) == 1 and rep.fallback[0][0] == 'two alone' and 'TreeCrownUnmatched' in rep.fallback[0][1]


def test_one_crown_vertex_nudged_past_the_bound_falls_back_to_the_nearest_trunk():
    trees = [place_tree(tree_shape(), yaw, at) for yaw, at in FOREST]
    tris, cols, truth = batch(trees)
    v = max(truth)                                              # the last crown vertex of the last tree
    x, y, z, w = cols[0][v]
    cols[0][v] = (float(np.nextafter(np.float32(x), np.float32(1e9))) + 0.05, y, z, w)
    rep = tree_crowns.Report()
    assert tree_crowns.owners(tris, cols, 'nudged', rep) == truth      # the forest's trees stand apart: the nearest trunk is each crown's own
    assert [w_ for w_, _ in rep.fallback] == ['nudged'] and 'TreeCrownUnmatched' in rep.fallback[0][1]


def test_two_standing_pieces_of_one_part_set_down_by_different_heights_stop_with_standing_clash():
    trees = [place_tree(tree_shape(), yaw, at) for yaw, at in FOREST[:2]]
    tris, cols, truth = batch(trees)
    owner = tree_crowns.owners(tris, cols)
    pos = [tuple(c[:3]) for c in cols[0]]
    pieces = scenery_kinds.standing_pieces(tris, lambda v: pos[v], owner)
    # One more triangle joins the two trees' trunks into one part; the ground under the first tree's foot is 7 higher than its foot.
    second = len(trees[0][0])
    comps = gf2glb.components(len(pos), [t[2] for t in tris] + [(0, second, second + 1)])
    ground = {(pos[p['foot']][0], pos[p['foot']][2]): pos[p['foot']][1] + (7.0 if 0 in p['verts'] else 0.0) for p in pieces if p['foot'] is not None}
    _, _, clash = scenery_kinds.standing_seats(pieces, pos, comps, lambda x, z: ground[(x, z)])
    assert clash, "the part holds two pieces set down by different heights"
    with pytest.raises(scenery_kinds.StandingClash, match=r'StandingClash\(forest\): \d+ part\(s\) hold two standing pieces'):
        scenery_kinds.refuse_clash(clash, 'forest')
    scenery_kinds.refuse_clash(set(), 'forest')


def test_the_standing_clash_message_names_each_piece_its_foot_in_cells_and_its_seat():
    trees = [place_tree(tree_shape(), yaw, at) for yaw, at in FOREST[:2]]
    tris, cols, truth = batch(trees)
    owner = tree_crowns.owners(tris, cols)
    pos = [tuple(c[:3]) for c in cols[0]]
    pieces = scenery_kinds.standing_pieces(tris, lambda v: pos[v], owner)
    second = len(trees[0][0])
    comps = gf2glb.components(len(pos), [t[2] for t in tris] + [(0, second, second + 1)])
    ground = {(pos[p['foot']][0], pos[p['foot']][2]): pos[p['foot']][1] + (7.0 if 0 in p['verts'] else 0.0) for p in pieces if p['foot'] is not None}
    _, _, clash = scenery_kinds.standing_seats(pieces, pos, comps, lambda x, z: ground[(x, z)])
    with pytest.raises(scenery_kinds.StandingClash) as e:
        scenery_kinds.refuse_clash(clash, 'forest', root=(100.0, 200.0, 1.0))
    text = str(e.value)
    assert text.startswith('StandingClash(forest): 1 part(s) hold two standing pieces set down by different heights (C39)'), text
    assert text.count('trunk') == 2, 'each of the two pieces is named by its kind: ' + text
    for p in pieces:
        if p['foot'] is not None:
            x, y, z = pos[p['foot']]
            assert f'foot cell ({round(x + 100.0)}, {round(z + 200.0)})' in text, text
    assert 'seat +7' in text and 'seat +0' in text, 'and the height each would be set down by: ' + text


def test_a_crown_two_trees_of_one_class_fit_falls_back_to_the_nearest_trunk():
    # Two trees turned half a turn about the middle between them, each with a card on that middle that the half turn keeps: a's card fits
    # b as well as a.
    shape = tree_shape()
    tp, tk, tt, cp, ck, ct = shape
    mid = [(-5.0, 50.0, -40.0), (5.0, 50.0, -40.0), (0.0, 60.0, -40.0)]
    shape = (tp, tk, tt, cp + mid, ck + [((0.9, 0.9), (0.9, 0.9), (1, 2, 3, 255))] * 3, ct + [(len(cp), len(cp) + 1, len(cp) + 2)])
    a = place_tree(shape, 0.0, (0.0, 0.0, 0.0))
    b = place_tree(shape, math.pi, (0.0, 0.0, -80.0))
    tris, cols, truth = batch([a, b])
    rep = tree_crowns.Report()
    got = tree_crowns.owners(tris, cols, 'symmetric', rep)
    assert 'TreeCrownAmbiguous' in rep.fallback[0][1]
    # every crown vertex hangs from one of the two trunks, and each crown part (vertices joined by its cards) from one alone
    assert set(got) == set(truth) and set(got.values()) == set(truth.values())
    crown = [t for m_, _, t in tris if m_ == CROWN]
    j = {}
    for t in crown:
        for v in t:
            j.setdefault(t[0], set()).add(got[v])
    assert all(len(o) == 1 for o in j.values())


def test_crown_cards_with_no_trunk_own_nothing_and_stand_on_their_own():
    _, _, _, cp, ck, ct = place_tree(tree_shape(), 0.0, (0.0, 0.0, 0.0))
    tris = [(CROWN, CROWN_SHADER, t) for t in ct]
    cols = {0: [p + (1.0,) for p in cp], 3: [k[0] for k in ck], 4: [k[1] for k in ck], 7: [k[2] for k in ck]}
    rep = tree_crowns.Report()
    assert tree_crowns.owners(tris, cols, 'cards', rep) == {} and rep.trunkless == 1
    got = scenery_kinds.standing_pieces(tris, lambda v: tuple(cols[0][v][:3]), {})
    assert all(p['foot'] is not None for p in got)


def test_owner_runs_keep_every_owner():
    trees = [place_tree(tree_shape(), yaw, at) for yaw, at in FOREST]
    _, _, truth = batch(trees)
    runs = gf2glb.owner_runs(truth)
    assert len(runs) == 4
    assert {v: t for first, n, t in runs for v in range(first, first + n)} == truth


def test_one_tree_set_down_moves_its_own_crown_and_no_other():
    trees = [place_tree(tree_shape(), yaw, at) for yaw, at in FOREST]
    tris, cols, truth = batch(trees)
    owner = tree_crowns.owners(tris, cols)
    pos = [tuple(c[:3]) for c in cols[0]]
    comps = gf2glb.components(len(pos), [t[2] for t in tris])
    pieces = scenery_kinds.standing_pieces(tris, lambda v: pos[v], owner)
    # The ground under the first tree's foot is 7 higher than its foot; every other foot is on its ground already.
    ground = {(pos[p['foot']][0], pos[p['foot']][2]): pos[p['foot']][1] + (7.0 if 0 in p['verts'] else 0.0) for p in pieces if p['foot'] is not None}
    dy, exact, clash = scenery_kinds.standing_seats(pieces, pos, comps, lambda x, z: ground[(x, z)])
    part_of = {v: ci for ci, comp in enumerate(comps) for v in comp}
    moved = {v for v in truth if dy.get(part_of[v], 0.0) != 0.0}
    assert moved == {v for v, t in truth.items() if t == 0}, "only the first tree's crown moves, all of it"
    assert {dy[part_of[v]] for v in moved} == {7.0} and not clash



def test_a_tree_the_seat_does_not_apply_to_keeps_its_part_where_the_other_moves_put_it():
    # C39b (BUG-85342e11): on a map that keeps its own ground only a foot on ground the import reshaped is set down; stand(x, z) is None
    # elsewhere, and that tree and its crown keep the parts' other moves (no seat, no exact foot height).
    trees = [place_tree(tree_shape(), yaw, at) for yaw, at in FOREST]
    tris, cols, truth = batch(trees)
    owner = tree_crowns.owners(tris, cols)
    pos = [tuple(c[:3]) for c in cols[0]]
    comps = gf2glb.components(len(pos), [t[2] for t in tris])
    pieces = scenery_kinds.standing_pieces(tris, lambda v: pos[v], owner)
    first = {(pos[p['foot']][0], pos[p['foot']][2]) for p in pieces if p['foot'] is not None and 0 in p['verts']}
    stand = lambda x, z: (7.0 if (x, z) in first else None)
    dy, exact, clash = scenery_kinds.standing_seats(pieces, pos, comps, stand)
    part_of = {v: ci for ci, comp in enumerate(comps) for v in comp}
    seated = {v for v in truth if part_of[v] in dy}
    assert seated == {v for v, t in truth.items() if t == 0}, "only the first tree (its trunk and its crown) is set down"
    trunk = {v for p in pieces if p['foot'] is not None and 0 in p['verts'] for v in p['verts']}
    assert exact and set(exact) <= trunk and not clash, "the only foot set exactly is the first tree's"


def test_a_tree_the_seat_leaves_moves_whole_as_the_part_that_holds_its_foot():
    # Q1 (BUG-85342e11): the change under each part's middle differs part by part (a slope), and each crown card is a part of its own: moved
    # part by part, every tree was sheared. A piece the seat leaves moves as the part that holds its foot, its crown with it; the one the seat
    # sets down moves by its seat.
    trees = [place_tree(tree_shape(), yaw, at) for yaw, at in FOREST]
    tris, cols, truth = batch(trees)
    owner = tree_crowns.owners(tris, cols)
    pos = [tuple(c[:3]) for c in cols[0]]
    comps = gf2glb.components(len(pos), [t[2] for t in tris])
    pieces = scenery_kinds.standing_pieces(tris, lambda v: pos[v], owner)
    part_of = {v: ci for ci, comp in enumerate(comps) for v in comp}
    dy = {ci: 0.01 * sum(pos[v][0] for v in comp) / len(comp) - 0.02 * sum(pos[v][2] for v in comp) / len(comp) for ci, comp in enumerate(comps)}
    first = {(pos[p['foot']][0], pos[p['foot']][2]) for p in pieces if p['foot'] is not None and 0 in p['verts']}
    seats, _, _ = scenery_kinds.standing_seats(pieces, pos, comps, lambda x, z: 7.0 if (x, z) in first else None)
    whole, clash = scenery_kinds.whole_moves(pieces, comps, dy, set(seats))
    moved = dict(dy)
    moved.update(seats)
    moved.update(whole)
    assert not clash
    sheared = 0
    for i, p in enumerate(pieces):
        if p['foot'] is None:
            continue
        verts = set(p['verts']) | {v for q in pieces if q['follows'] == i for v in q['verts']}
        sheared += len({dy[part_of[v]] for v in verts}) > 1
        foot_part = part_of[p['foot']]
        want = seats[foot_part] if 0 in p['verts'] else dy[foot_part]
        assert {moved[part_of[v]] for v in verts} == {want}, 'every part of the tree, its crown too, moves as its foot does'
    assert sheared == len(FOREST), "part by part the slope moves each tree's parts differently"


def test_standing_pieces_stop_when_a_crown_has_no_owner():
    trees = [place_tree(tree_shape(), yaw, at) for yaw, at in FOREST[:2]]
    tris, cols, truth = batch(trees)
    pos = [tuple(c[:3]) for c in cols[0]]
    with pytest.raises(scenery_kinds.TreeCrownOwner):
        scenery_kinds.standing_pieces(tris, lambda v: pos[v], {})
    part = dict(truth)
    part.pop(max(truth))
    with pytest.raises(scenery_kinds.TreeCrownOwner):
        scenery_kinds.standing_pieces(tris, lambda v: pos[v], part)


def batched_model(tris, cols):
    """One batched tree mesh as area_rules.model_parts reads a model: its groups, meshes (polys by material), materials and bones."""
    mats = sorted({mt for mt, _, _ in tris})
    polys = [dict(material=i, faces=[v for mt, _, t in tris if mt == name for v in t]) for i, name in enumerate(mats)]
    return dict(groups=[dict(mesh=0, bone=0)], meshes=[dict(polys=polys)], materials=[dict(name=n) for n in mats],
                bones=[dict(name='trees', parent=-1)])


def test_model_parts_gives_each_part_its_tree_and_things_takes_each_tree_with_its_own_crown():
    # Through tree_crowns.trees and area_rules.model_parts (as the importer reads a model, with gf2glb.tree_ids over a real file): two
    # trees turned so each crown reaches over the other's trunk (and a third, so no placement is symmetric); every trunk and crown part carries its own tree, and area_rules.things
    # makes each tree one thing with its own crown, never the nearest trunk's.
    import area_rules
    trees = [place_tree(tree_shape(), 0.0, (0.0, 0.0, 0.0)), place_tree(tree_shape(), math.pi, (30.0, 0.0, 0.0)),
             place_tree(tree_shape(), 1.0, (500.0, 0.0, 500.0))]
    tris, cols, truth = batch(trees)
    m = batched_model(tris, cols)
    tree_of = lambda m_, mesh, mi: tree_crowns.trees(tris, cols, tree_crowns.owners(tris, cols))
    parts = area_rules.model_parts(m, (0.0, 0.0, 0.01), False, lambda mesh: (len(cols[0]), cols), tree_of=tree_of)
    trunk_of = {v: t for v, t in truth.items()}
    for p in parts:
        if p['kind'] != 'tree':
            continue
        assert p.get('tree') is not None, p['key']
    crowns = [p for p in parts if not any('miki' in n for n, _ in p['tris'])]
    assert crowns and all(p['tree'] == (0, trunk_of[p['first']]) for p in crowns), 'each crown part carries its own trunk'
    things = area_rules.things([p for p in parts if p['kind'] == 'tree'])
    assert len(things) == 3
    for t in things:
        assert len({p['tree'] for p in t['parts']}) == 1, 'one tree a thing'
        assert any('miki' in n for p in t['parts'] for n, _ in p['tris']), 'with its trunk'


def test_a_part_that_holds_two_trees_stops_with_its_name():
    import area_rules
    trees = [place_tree(tree_shape(), 0.0, (0.0, 0.0, 0.0)), place_tree(tree_shape(), 1.0, (300.0, 0.0, 0.0))]
    tris, cols, truth = batch(trees)
    m = batched_model(tris, cols)
    ids = tree_crowns.trees(tris, cols, tree_crowns.owners(tris, cols))
    one_crown = min(v for v, t in truth.items() if t == 0)
    ids[one_crown] = min(t for t in truth.values() if t != 0)          # one vertex of tree 0's crown said to be the other tree's
    with pytest.raises(tree_crowns.TreeCrownError, match='TreeCrownPartOfTwo'):
        area_rules.model_parts(m, (0.0, 0.0, 0.01), False, lambda mesh: (len(cols[0]), cols), tree_of=lambda m_, mesh, mi: ids)


# --- On the real models (your own Let's Go files) ---

def real_mesh(area, name, mi):
    import gfbmdl
    import gfpak
    files = gfpak.read(os.path.join(ROMFS, 'bin', 'archive', 'field', area, name + '.gfpak'))
    m = gfbmdl.load(max(files, key=lambda x: len(x[1]))[1])
    return m, m['meshes'][mi]


needs_romfs = pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS or ''), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")


@needs_romfs
@pytest.mark.parametrize('area,name,mi,trees,alone', [('area08', 'road015_1_00', 22, 20, 0), ('area08', 'road015_1_00', 23, 13, 1),
                                                       ('area08', 'road013_00', 16, 8, 0), ('area08', 'road013_00', 21, 12, 0),
                                                       ('area03', 'road002_2_00', 44, 7, 0), ('area06', 'town007_00', 67, 38, 1)])
def test_every_crown_part_of_the_real_meshes_has_one_owner(area, name, mi, trees, alone):
    # road002_2 mesh 44: tree 6784's copy joins six cards into two parts (the 38 parts the part-for-part rule left unowned).
    # town007 mesh 67: tree 6344, a reshaped trunk alone in its class, owns a crown that is its class 732's by key, not by index.
    m, mesh = real_mesh(area, name, mi)
    tris = [x[:3] for x in gf2glb.standing_tris(m, mesh, lambda pi, t: True)]
    rep = tree_crowns.Report()
    owner = tree_crowns.owners(tris, gf2glb.decode_vertices(mesh)[1], f'{name} mesh {mi}', rep)
    assert (rep.trees, rep.alone, rep.owned) == (trees, alone, rep.parts)
    crown_v = {v for mt, sh, t in tris if not scenery_kinds.is_foot_part('tree', mt, sh) for v in t}
    assert set(owner) == crown_v and len(set(owner.values())) == trees
    if (name, mi) in (('road015_1_00', 23), ('town007_00', 67)):
        assert [ok for _, _, ok in rep.reshaped] == [True], 'the reshaped trunk owns a template\'s crown, triangle for triangle by key'
    if (name, mi) == ('road002_2_00', 44):
        assert sorted(Counter(owner.values()).values()) == [700] * 6 + [731], 'each tree owns its whole crown (tree 6784 keeps 31 more vertices for the same corners)'
        trees_in_order = [owner[v] for v in sorted(owner)]
        assert trees_in_order == sorted(trees_in_order), 'each tree owns its own run of the crown vertices, in trunk order'
    if (name, mi) == ('town007_00', 67):
        assert sum(1 for v in owner.values() if v == 6344) == 807, 'tree 6344 owns its 807 crown vertices'

@needs_romfs
def test_route_17s_mesh_is_decided_from_the_files_own_places_and_a_lane_fit_does_not_change_its_owners():
    """Route 17 (a lane map, R17): its model's vertices are moved onto FireRed's rails (lane_fit's `_pos`), and the search, given those places,
    could not tell two trees apart (road017_00 mesh 5: TreeCrownAmbiguous stopped the 0.20.2 Setup candidate). From the file's own places
    every crown part has one tree with no fallback; gf2glb.crown_owners searches those places whatever `_pos` holds."""
    import gf2glb
    m, mesh = real_mesh('area05', 'road017_00', 5)
    slim = [x[:3] for x in gf2glb.standing_tris(m, mesh, lambda pi, t: True)]
    cols = gf2glb.decode_vertices(mesh)[1]
    rep = tree_crowns.Report()
    got = tree_crowns.owners(slim, cols, 'road017_00 mesh 5', rep)
    assert rep.fallback == []
    trunk_t, crown_t = tree_crowns._split(slim)
    assert set(got) == {v for t in crown_t for v in t}
    # a lane fit's places (here every vertex pushed sideways by a different amount) are never what the search reads
    moved = dict(mesh, _pos=[(c[0] + 0.37 * (i % 5), c[1], c[2]) + tuple(c[3:]) for i, c in enumerate(cols[0])])
    gf2glb.clear_caches()
    assert gf2glb.crown_owners(m, moved, 'moved') == got
    gf2glb.clear_caches()



@needs_romfs
def test_the_importer_s_parts_of_a_real_mesh_carry_their_trees_and_each_tree_is_one_thing():
    # area_rules.model_parts with gf2glb.tree_ids, as import_letsgo_field reads road015_1 (Route 15's model): every part of its batched
    # tree mesh 22 carries the tree tree_crowns.owners names for its crown vertices, and things makes 20 trees, each with its own crown.
    import area_rules
    m, mesh = real_mesh('area08', 'road015_1_00', 22)
    gi = next(i for i, g in enumerate(m['groups']) if g['mesh'] == 22)
    owner = gf2glb.crown_owners(m, mesh, 'road015_1_00 mesh 22')
    parts = [p for p in area_rules.model_parts(m, (0.0, 0.0, 0.01), False, gf2glb.decode_vertices,
                                               tree_of=lambda m_, ms, mi: gf2glb.tree_ids(m_, ms, f'road015_1_00 mesh {mi}'))
             if p['group'] == gi and p['kind'] == 'tree']
    assert parts and all(p.get('tree') is not None for p in parts)
    for p in parts:
        if p['first'] in owner:
            assert p['tree'] == (gi, owner[p['first']])
    things = [t for t in area_rules.things(parts)]
    assert len(things) == 20 and all(len({p['tree'] for p in t['parts']}) == 1 for t in things)


def forest_model():
    """The four made-up trees as one batched mesh of a model, the way gfbmdl.load gives one: trunks under the trunk's material, crowns under the crown's."""
    tris, cols, truth = batch([place_tree(tree_shape(), yaw, at) for yaw, at in FOREST])
    fmt = next(k for k, v in gf2glb.FS.items() if v[0] == 'f')
    data = b''.join(struct.pack('<11f', *cols[0][v][:3], *cols[3][v], *cols[4][v], *cols[7][v]) for v in range(len(cols[0])))
    attrs = [dict(type=0, fmt=fmt, count=3), dict(type=3, fmt=fmt, count=2), dict(type=4, fmt=fmt, count=2), dict(type=7, fmt=fmt, count=4)]
    names = [(TRUNK, TRUNK_SHADER), (CROWN, CROWN_SHADER)]
    polys = [dict(material=i, faces=[v for mt, _, tri in tris if mt == name for v in tri]) for i, (name, _) in enumerate(names)]
    mats = [dict(name=n, shader=s, switches={}, values=dict(BlendMode=0, UVSet01=1), textures=[], samplers=[], colors={}, maps=[]) for n, s in names]
    model = dict(groups=[dict(mesh=0, bone=0)], meshes=[dict(attrs=attrs, data=data, polys=polys)], materials=mats,
                 bones=[dict(name='x', parent=-1, trans=(0.0, 0.0, 0.0), rot=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0))], textures=[], shaders=[])
    return model, truth


def test_a_convert_with_a_seam_and_a_shift_writes_the_files_owners_and_the_glb_reads_them_back(tmp_path, monkeypatch):
    model, truth = forest_model()
    monkeypatch.setattr(gf2glb.gfbmdl, 'load', lambda *_: model)
    gf2glb.clear_caches()
    (tmp_path / 'm.gfbmdl').write_bytes(b'x')
    out = str(tmp_path / 'west.glb')
    xs = sorted(c[0] for c in gf2glb.decode_vertices(model['meshes'][0])[1][0])
    mid = xs[len(xs) // 2]
    # A seam through the middle of the mesh (each tree drawn whole by its foot's side), the first part of it moved, every foot stood at 0.
    gf2glb.convert(str(tmp_path / 'm.gfbmdl'), str(tmp_path), out, drop=lambda name, info: info[4] is not None and info[4][0] > mid,
                   shift={(0, 0): (3.0, 0.0)}, lift=lambda x, z: 0.0, stand=lambda x, z: 0.0, authored=lambda x, z: 0.0)
    g = standing_glb.Glb(out)
    got = {}
    for mesh_j in g.j['meshes']:
        ex = mesh_j.get('extras') or {}
        if 'lg_crowns' in ex:
            got[ex['lg_mesh']] = {v: tree for first, n, tree in ex['lg_crowns'] for v in range(first, first + n)}
    assert got == {0: truth}, 'every mesh drawn keeps the owners read from the file, before the seam and the shift'
    drawn = 0
    for path, _, mtx in g.mesh_nodes():
        pieces, _, _ = g.pieces(path[-1], mtx)
        assert all(p['foot'] is not None or p['follows'] is not None for p in pieces)
        drawn += sum(p['follows'] is not None for p in pieces)
    assert drawn > 0
    gf2glb.clear_caches()


def test_a_model_read_only_for_its_doors_never_pays_for_its_trees(monkeypatch):
    """Models.get makes a door's kind and a candidate's boxes from the parts WITHOUT the tree each crown hangs from (tree_ids is the cost of every mesh of
    every model of the table, read once per process by candidates); the parts with trees are made, once, when the model is drawn."""
    import import_letsgo_field as imp
    import area_rules
    import world_fit
    asked = []
    monkeypatch.setattr(area_rules, 'model_parts', lambda m, root, cave, decode, placed=None, tree_of=None: asked.append(tree_of) or [])
    monkeypatch.setattr(world_fit, 'doors', lambda wparts: [dict(kind='house', bbox=(0, 1, 0, 1), parts=[])])
    tmp = tempfile.mkdtemp()
    models = imp.Models.__new__(imp.Models)
    models.field, models.work, models.cache = tmp, tmp, {}
    monkeypatch.setattr(imp.Models, 'texdir', lambda self, area: tmp)
    monkeypatch.setattr(imp.Models, 'load', lambda self, rec: (rec.update(m={}, placed=None, wparts=[]), b'')[1])
    rec = models.get('area02', 'road001_00', (0.0, 0.0, 1.0))
    assert asked == [None], 'the door kind was made from parts with no trees: exactly one call, tree_of None'
    assert 'aparts' not in rec, "and they are not kept as the model's parts"
    models.boxes(rec)
    assert asked == [None, None]
    models.aparts(rec)
    assert len(asked) == 3 and asked[2] is not None, 'a drawn model gets its parts with trees, once'
    models.aparts(rec)
    assert len(asked) == 3


def test_the_parts_without_trees_are_the_parts_with_trees_but_for_the_tree_of_each_part():
    """The door kind (wall_kind) and the stand-in boxes read parts made WITHOUT trees (Models.aparts trees=False): on a made model with batched trees every part
    has the same key, kind, bbox, triangles, centre and everything else as with trees; only `tree` is the difference."""
    import area_rules
    trees = [place_tree(tree_shape(), 0.0, (0.0, 0.0, 0.0)), place_tree(tree_shape(), math.pi, (30.0, 0.0, 0.0)),
             place_tree(tree_shape(), 1.0, (500.0, 0.0, 500.0))]
    tris, cols, _ = batch(trees)
    m = batched_model(tris, cols)
    decode = lambda mesh: (len(cols[0]), cols)
    tree_of = lambda m_, mesh, mi: tree_crowns.trees(tris, cols, tree_crowns.owners(tris, cols))
    with_trees = area_rules.model_parts(m, (0.0, 0.0, 0.01), False, decode, tree_of=tree_of)
    without = area_rules.model_parts(m, (0.0, 0.0, 0.01), False, decode)
    assert len(with_trees) == len(without) and without
    assert any('tree' in p for p in with_trees) and not any('tree' in p for p in without)
    for a, b in zip(with_trees, without):
        assert {k: v for k, v in a.items() if k != 'tree'} == b


@needs_romfs
def test_a_tree_over_ground_that_changes_under_its_parts_is_drawn_whole():
    # Q1 (BUG-85342e11): road015_1 converted with a lift that changes across each tree (no seat) reads back with as many standing pieces as with
    # no lift: a trunk drawn as several parts (split at its picture's seams) stays one piece, so no sliver of it stands on its own.
    import import_letsgo_field as imp
    work = tempfile.mkdtemp()
    rec = imp.Models(ROMFS, work).get('area08', 'road015_1_00', (0.0, 0.0, 0.01))

    def footed(lift):
        out = os.path.join(work, 'lift.glb')
        gf2glb.convert(rec['tmp'], rec['texdir'], out, drop=lambda name, info: False, lift=lift)
        g = standing_glb.Glb(out)
        n = Counter()
        for path, names, mtx in g.mesh_nodes():
            pieces, _, _ = g.pieces(path[-1], mtx)
            n[names] += sum(p['foot'] is not None for p in pieces)
        return n
    flat = footed(lambda x, z: 0.0)
    assert sum(flat.values()) > 0
    assert footed(lambda x, z: 0.01 * x - 0.02 * z) == flat


@needs_romfs
def test_a_standing_triangle_is_told_the_middle_of_its_piece_as_well_as_its_foot():
    # Q1 (BUG-85342e11): a trunk can stand across the edge of two cells, its foot on one and its middle on the other. SF-5 judges a tree by its
    # middle, so drop is told it: info[4] = (foot x, foot z, middle x, middle z), a crown's those of its trunk's piece.
    import import_letsgo_field as imp
    work = tempfile.mkdtemp()
    rec = imp.Models(ROMFS, work).get('area08', 'road015_1_00', (0.0, 0.0, 0.01))
    told = []
    gf2glb.convert(rec['tmp'], rec['texdir'], os.path.join(work, 'told.glb'), drop=lambda name, info: told.append(info[4]) and False)
    told = [t for t in told if t is not None]
    assert told and all(len(t) == 4 for t in told)
    assert any((t[0], t[1]) != (t[2], t[3]) for t in told)
