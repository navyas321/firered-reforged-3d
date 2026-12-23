import math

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
    assert [s.get('point') for s in move['steps']] == [None, [[5, 10, 0]], None, None]
