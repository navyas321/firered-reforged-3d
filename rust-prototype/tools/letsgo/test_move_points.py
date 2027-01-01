import math

from moves import bd_model
from moves import points as move_points


def bone(name, parent=-1, trans=(0, 0, 0), rot=(0, 0, 0), scale=(1, 1, 1)):
    return dict(name=name, parent=parent, trans=trans, rot=rot, scale=scale)


def near(a, b):
    return all(abs(x - y) < 1e-6 for x, y in zip(a, b))


MADE = [bone('top'), bone('turner', 0, (0, 10, 0)), bone('tip', 1, (5, 0, 0))]


def test_a_point_aside_stands_aside_with_its_parents():
    assert near(move_points.place(MADE, {}, 'tip', 0), (5, 10, 0))
    assert near(move_points.place(MADE, {}, 'top', 7), (0, 0, 0))


def test_a_turning_parent_carries_the_point_round():
    half = math.sqrt(0.5)
    tracks = {'turner': {'rot': [(0, (0, 0, 0, 1)), (30, (0, half, 0, half))]}}
    assert near(move_points.place(MADE, tracks, 'tip', 29), (5, 10, 0))
    assert near(move_points.place(MADE, tracks, 'tip', 30), (0, 10, -5))


def test_a_bind_turn_and_a_parents_scale_move_the_point():
    bones = [bone('top', scale=(2, 2, 2), rot=(0, 0, math.pi / 2)), bone('tip', 0, (5, 0, 0))]
    assert near(move_points.place(bones, {}, 'tip', 0), (0, 10, 0))


def test_no_such_point_is_none():
    assert move_points.place(MADE, {}, 'nothing', 0) is None


def test_a_path_is_as_short_as_what_it_says():
    half = math.sqrt(0.5)
    tracks = {'turner': {'rot': [(0, (0, 0, 0, 1)), (2, (0, half, 0, half))]}}
    assert move_points.path(MADE, {}, 'top', 0, 0, 3) == []
    assert move_points.path(MADE, {}, 'tip', 0, 0, 3) == [[5, 10, 0]]
    assert move_points.path(MADE, tracks, 'tip', 10, 11, 13) == [[5, 10, 0], [0, 10, -5], [0, 10, -5]]


def test_bake_puts_the_named_points_places_on_the_follow_step(tmp_path, monkeypatch):
    folder = tmp_path / 'model' / 'made'
    folder.mkdir(parents=True)
    (folder / 'made.gfbmdl').write_bytes(b'x')
    monkeypatch.setattr(move_points.gfbmdl, 'load', lambda data: {'bones': MADE})
    move = {'steps': [{'do': 'model', 'handle': 4, 'at': 2, 'to': 9, 'file': 'made.gfbmdl'},
                      {'do': 'particle_follow_model', 'handle': 1, 'model': 4, 'at': 3, 'to': 3, 'point_of': 'tip'},
                      {'do': 'particle_follow_model', 'handle': 2, 'model': 4, 'at': 3, 'to': 3, 'point_of': 'top'},
                      {'do': 'particle_follow_model', 'handle': 3, 'model': -1, 'at': 8, 'to': 8}]}
    move_points.bake(move, str(tmp_path))
    assert [s.get('point') for s in move['steps']] == [None, [[5, 10, 0]], [], None]


def test_a_brilliant_diamond_follower_takes_the_place_of_the_node_its_number_names():
    """'#2' is the third node of the model's own order; its place follows its parent and the clip, in the game's units (100 to a
    metre) and in the space the model is drawn in (x mirrored)."""
    one = (1.0, 1.0, 1.0)
    still = (0.0, 0.0, 0.0, 1.0)
    nodes = [dict(name='root', parent=None, t=(0.0, 1.0, 0.0), q=still, s=one),
             dict(name='arm', parent=0, t=(0.5, 0.0, 0.0), q=still, s=one),
             dict(name='tip', parent=1, t=(0.0, 0.0, 2.0), q=still, s=one)]
    clip = ([0.0, 1.0 / 30], {1: {'translation': [(-0.5, 0.0, 0.0), (-0.5, 0.5, 0.0)]}})
    move = {'rate': 30, 'steps': [
        {'at': 4, 'to': 6, 'do': 'model', 'handle': 9, 'file': 'm'},
        {'at': 4, 'to': 6, 'do': 'particle_follow_model', 'handle': 1, 'model': 9, 'point_of': '#2'},
        {'at': 4, 'to': 6, 'do': 'particle_follow_model', 'handle': 2, 'model': 9, 'point_of': '#7'}]}
    move_points.bake_glb(move, {'m': bd_model.glb(nodes, [], tracks=clip)})
    assert move['steps'][1]['point'] == [[-50.0, 100.0, 200.0], [-50.0, 150.0, 200.0], [-50.0, 150.0, 200.0]]
    assert 'point' not in move['steps'][2]


def _node(name, parent=None, t=(0.0, 0.0, 0.0)):
    return dict(name=name, parent=parent, t=t, q=(0.0, 0.0, 0.0, 1.0), s=(1.0, 1.0, 1.0))


def _followed(nodes, names, meshes=()):
    """Where each numbered point of a made model stands."""
    move = {'rate': 30, 'steps': [{'at': 0, 'to': 0, 'do': 'model', 'handle': 9, 'file': 'm'}]
            + [{'at': 0, 'to': 0, 'do': 'particle_follow_model', 'handle': k, 'model': 9, 'point_of': '#%d' % n} for k, n in enumerate(names)]}
    move_points.bake_glb(move, {'m': bd_model.glb(nodes, list(meshes))})
    return [s.get('point', [None])[0] for s in move['steps'][1:]]


def test_a_points_number_counts_from_the_skeleton_root_0_origin_1_then_down_the_tree():
    """BUG-5e1a7cc2, WEATHER BALL's ew311_rotLoc: a dummy and the export's nodes are not counted, so 3, 5, 7, 9 are the four arms out
    from their pivots, a quarter turn apart."""
    nodes = [_node('x_rotLoc'), _node('x_rotLoc:dummy', 0), _node('x_rotLoc:Origin', 0)]
    for arm, at in zip('abcd', ((0.0, 0.0, 0.5), (0.5, 0.0, 0.0), (0.0, 0.0, -0.5), (-0.5, 0.0, 0.0))):
        nodes += [_node('x_rotLoc:pivot_' + arm, 2), _node('x_rotLoc:' + arm, len(nodes), at)]
    nodes += [_node('ExportOptionsRoot', 0)]
    got = _followed(nodes, [3, 5, 7, 9])
    assert [[abs(v) for v in p] for p in got] == [[0, 0, 50], [50, 0, 0], [0, 0, 50], [50, 0, 0]]
    assert len({tuple(p) for p in got}) == 4


def test_a_points_number_passes_over_a_mesh_and_counts_down_each_branch_first():
    """246's rocks: each rock, then what hangs on it (a mesh is no point), then the next rock."""
    nodes = [_node('x'), _node('x:ExportOptionsRoot', 0), _node('x:Origin', 0)]
    for rock, at in enumerate((1.0, 2.0, 3.0, 4.0)):
        nodes += [_node('x:rock%d' % rock, 2, (0.0, at, 0.0)), _node('x:huta%d' % rock, len(nodes), (0.0, 0.0, 0.0))]
    mesh = dict(name='m', node=3, pos=[(0, 0, 0), (1, 0, 0), (0, 1, 0)], uv=[(0, 0)] * 3, tris=[(0, 1, 2)], png=None, bones=None)
    assert [p[1] for p in _followed(nodes, [2, 4, 6, 8], [mesh])] == [100.0, 200.0, 300.0, 400.0]


def test_a_points_number_is_the_nodes_own_where_the_model_has_no_origin_and_where_origin_comes_first():
    nodes = [_node('x'), _node('x:rot', 0, (0.0, 1.0, 0.0)), _node('x:effpoint1', 1, (0.0, 1.0, 0.0))]
    assert _followed(nodes, [1, 2]) == [[0.0, 100.0, 0.0], [0.0, 200.0, 0.0]]
    nodes = [_node('x'), _node('x:Origin', 0), _node('x:rot', 1, (0.0, 1.0, 0.0)), _node('x:effpoint1', 2, (0.0, 1.0, 0.0))]
    assert _followed(nodes, [3]) == [[0.0, 200.0, 0.0]]
