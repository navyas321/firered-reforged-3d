"""Route 23: Let's Go draws a lawn terrace half a cell over ground its collision still calls walked; a ledge face stands at its edge and RED
walked shin deep under it, round Victory Road's cave (route23-walk-under-lawn, BUG-5e1a7bf8)."""
from world import meshes, terrace


def flat(x0, x1, z0, z1, y):
    a, b, c, d = (x0, y, z0), (x1, y, z0), (x0, y, z1), (x1, y, z1)
    return [(a, b, c), (b, d, c)]


def test_a_walked_cell_with_ground_drawn_half_a_cell_over_its_own_ground_is_under_a_terrace():
    drawn = flat(0, 6, 0, 2, 0.0) + flat(0, 3, 0, 2, 0.5)
    assert terrace.under(drawn, ['......', '......'], [[0] * 6, [0] * 6]) == {(x, z) for x in range(3) for z in range(2)}
    assert terrace.under(drawn, ['#~....', '......']) == {(2, 0), (0, 1), (1, 1), (2, 1)}      # only walked cells are shut


def test_a_cell_covered_in_part_raised_ground_alone_a_high_cliff_and_a_door_are_left():
    cells, ground = ['......', '......'], flat(0, 6, 0, 2, 0.0)
    assert terrace.under(ground + flat(0, 0.6, 0, 2, 0.5), cells) == set()
    assert terrace.under(flat(0, 6, 0, 2, 0.5), cells) == set()      # the walk's height is wrong there, not this
    assert terrace.under(ground + flat(0, 3, 0, 2, 1.5), cells) == set()      # a bridge or a cliff's top is walked under
    assert (0, 0) not in terrace.under(ground + flat(0, 3, 0, 2, 0.5), cells, doors=[dict(cells=[[0, 0]])])


def test_only_level_ground_of_the_model_counts(monkeypatch):
    model = dict(materials=[dict(shader='FieldGroundShader01'), dict(shader='FieldObjectShader'), dict(shader=None)])
    level, sloped = ((0, 0.5, 0), (1, 0.5, 0), (0, 0.5, 1)), ((0, 0, 0), (1, 0.5, 0), (0, 0.5, 1))
    monkeypatch.setattr(meshes, 'triangles', lambda m, origin: [(0, level, None), (1, level, None), (2, level, None), (0, sloped, None)])
    assert terrace.flat_ground(model, [0, 0]) == [level]
    assert terrace.of_zone('nowhere', dict(room='a/b'), [0, 0], ['.'], None, []) == set()


def parts(rows):
    """The pieces of walked ground as the game steps: straight, or a slant whose two straight steps are walked too."""
    left, out = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == '.'}, []
    while left:
        todo = [left.pop()]
        got = set(todo)
        while todo:
            x, z = todo.pop()
            for c in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if c in left:
                    left.remove(c)
                    got.add(c)
                    todo.append(c)
        out.append(got)
    return out


def test_the_south_part_and_the_leagues_part_of_the_two_roads_meet_no_more():
    """The shape of Route 23's north end: the way from the south (west column) and the League's (east column) joined by a strip under lawn."""
    rows = ['...##...', '........', '........', '...##...']
    assert len(parts(rows)) == 1
    shut = terrace.under(flat(0, 8, 0, 4, 0.0) + flat(3, 5, 0, 4, 0.5), rows)
    cut = [''.join('#' if (x, z) in shut else c for x, c in enumerate(row)) for z, row in enumerate(rows)]
    west, east = sorted(parts(cut), key=min)
    assert all(x < 3 for x, _ in west) and all(x > 4 for x, _ in east)


def test_reading_a_zone_s_ground_keeps_none_of_its_meshes(monkeypatch):
    """Every town's and route's ground is read in one process: 125 to 460 MB stayed after each zone, 19 GB in all."""
    import gf2glb

    from world import meshes, searocks, terrace
    mesh = dict(polys=[dict(material=0, faces=[0, 1, 2])])
    model = dict(groups=[dict(mesh=0, bone=0)], meshes=[mesh], materials=[dict(shader='FieldGroundShader04')], bones=[])
    cols = {0: [(0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (0.0, 0.0, 100.0)], 3: [(0.0, 0.0)] * 3}
    monkeypatch.setattr(searocks, 'models', lambda romfs, where: [(model, ['grass'])])
    monkeypatch.setattr(gf2glb, 'decode_vertices', lambda m: (3, cols))
    monkeypatch.setattr(meshes, 'stood_all', lambda bones, bone, vertices, direction=False: list(vertices))
    gf2glb._DECODED.clear()
    assert len(terrace.ground('romfs', dict(pack='area/zone'), [0, 0])) == 1
    assert not gf2glb._DECODED
