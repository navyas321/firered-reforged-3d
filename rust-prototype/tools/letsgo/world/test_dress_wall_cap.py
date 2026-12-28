import made_gates
import make_zone


def test_a_wall_block_s_top_wears_the_dress_s_cap_material():
    """The Tanoby chambers' wall tops wore their faces' picture: top and face of one teal (BUG-5e1a7bb9)."""
    blocks = [(0, b, (0.0, 0.0, 1.0, 1.0)) for _, b in made_gates.parts('dress_wall', 1)]
    plain = made_gates.built('dress_wall', blocks, [], [{}, {}])
    assert [p['material'] for p in plain['meshes'][0]['polys']] == [0]
    capped = made_gates.built('dress_wall', blocks, [], [{}, {}], top=(1, (0.0, 0.0, 1.0, 1.0)))
    faces = {p['material']: len(p['faces']) // 6 for p in capped['meshes'][0]['polys']}
    assert faces == {0: 4, 1: 1}, 'four faces wear the wall, the top the cap'


def test_the_cap_is_the_dress_s_own_or_none(monkeypatch):
    monkeypatch.setattr(make_zone, 'triangles', lambda *a: [])
    monkeypatch.setattr(make_zone, 'repeat_of', lambda *a: 2.0)
    index = {'wall': 0, 'pale': 1}
    assert make_zone.wall_top({}, index, {'cap': 'pale'}) == (1, (0.0, 0.0, 2.0, 2.0))
    assert make_zone.wall_top({}, index, {}) is None
    assert make_zone.wall_top({}, index, {'cap': 'absent'}) is None
