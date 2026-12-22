"""gate-1f-stair (BUG-b7b4652d, N5): a room with its own flight never borrows one. A flight too low for the height it leads to is raised to it, and stays inside
its cells. Made-up flight, no game file."""
import import_letsgo_rooms as rooms

U = rooms.UNIT


def flight(width, height, length):
    """Three steps of a flight `width` x `height` x `length` tiles going up to the north, as the maker's triangle tuples."""
    out = []
    for i in range(3):
        y, z0, z1 = height * U * (i + 1) / 3, length * U * (1 - (i + 1) / 3), length * U * (1 - i / 3)
        cols = rooms.CutColumns({0: [(0.0, y, z0), (0.0, y, z1), (width * U, y, z1), (width * U, y, z0)], 3: [(0.0, 0.0)] * 4})
        nr = [(0.0, 1.0, 0.0)] * 4
        out += [(0, (0, 1, 2), cols, nr), (0, (0, 2, 3), cols, nr)]
    return out


def span(tris, axis):
    got = [t[2][0][v][axis] for t in tris for v in t[1]]
    return min(got), max(got)


def test_a_low_flight_is_raised_to_the_reach_and_a_tall_one_is_left():
    low = flight(2.75, 1.70, 2.01)
    up = rooms.raised(low, rooms.STAIRS_REACH)
    lo, hi = span(up, 1)
    assert lo == span(low, 1)[0] and abs(hi - lo - rooms.STAIRS_REACH) < 1e-6, 'from its own foot'
    assert span(up, 0) == span(low, 0) and span(up, 2) == span(low, 2), 'only its height changes'
    assert all(abs(sum(c * c for c in n) - 1) < 1e-6 for t in up for n in t[3])
    tall = flight(1.0, 4.5, 2.0)
    assert rooms.raised(tall, rooms.STAIRS_REACH) is tall


def test_the_rooms_own_flight_is_the_piece_raised_and_inside_its_cells(monkeypatch):
    class Own:
        key, m = 'own', dict(bones=[dict(name='bm_stairs03_01')])
        def __init__(self):
            self.objects = {}
        def name(self, i):
            return 'bm_stairs03_01' if i == 0 else 'bm_stairs03_01#cut'
        def triangles(self, bones, drop=()):
            return self.objects[bones[0]][1] if bones[0] in self.objects else flight(2.75, 1.70, 2.01)
        def extent(self, bones):
            tris = self.triangles(bones)
            return tuple(span(tris, i) for i in range(3))
    own = Own()
    monkeypatch.setattr(rooms, 'plan_cells', lambda laid, kind: [(1, 2)])
    monkeypatch.setattr(rooms, 'own_flights', lambda o, words: ([(0, 'up')], []))
    monkeypatch.setattr(rooms, 'alike', lambda o, mine: True)
    monkeypatch.setattr(rooms, 'made', lambda m, bones, stairs, tris_wanted=True, leave=(): (m.triangles(bones), m.extent(bones), 0, None))
    monkeypatch.setattr(rooms, 'placed_way', lambda tris, e, q: 'up')
    found, record = rooms.cut_to_cells(own, 'Gate', 'stairs up', [], ['stair'])
    assert found[0] is own, "the room's own flight, never a borrowed one"
    (x0, x1), (y0, y1), (z0, z1) = found[2]
    assert (x1 - x0) / U <= 1 + 1e-6 and (z1 - z0) / U <= 2 + 1e-6 and abs((y1 - y0) - rooms.STAIRS_REACH) < 1e-6


def table():
    import json
    import os
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'rooms.json'), encoding='utf-8') as f:
        return json.load(f)


def test_no_row_forces_a_made_flight_on_a_gate_that_has_its_own():
    """A made_by_rule row is read before the own flight: the gate houses hold none, and are on the own-flight list."""
    t = table()
    for n in ('Route11_EastEntrance_1F', 'Route12_NorthEntrance_1F', 'Route15_WestEntrance_1F', 'Route16_NorthEntrance_1F', 'Route18_EastEntrance_1F'):
        assert rooms.made_how(t, n, 'stairs up') is None and rooms.STAIRS_CUT[n] == ('stairs up',), n


def test_a_store_floor_with_no_flight_of_its_own_takes_the_made_one():
    t = table()
    for i in range(1, 6):
        assert rooms.made_how(t, 'CeladonCity_DepartmentStore_%dF' % i, 'stairs up') == 'stairs_up'
