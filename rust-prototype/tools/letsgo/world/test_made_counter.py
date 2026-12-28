"""BUG-5e1a7bd9: a counter we stand from a Mart's is bare on top, and lengths of one counter leave no floor between them."""
import json
import os
import struct

from . import made_furniture, make_zone


def mesh_of(points):
    """A model of one mesh: (x, y, z, grey) a point, as the reader holds places (floats) and colours (bytes)."""
    data = b''.join(struct.pack('<3f4B', x, y, z, g, g, g, 255) for x, y, z, g in points)
    mesh = dict(attrs=[dict(type=0, fmt=0, count=3), dict(type=7, fmt=3, count=4)], data=data, polys=[])
    return dict(meshes=[mesh], groups=[dict(mesh=0, bone=0)])


def read(model):
    return [struct.unpack_from('<3f4B', model['meshes'][0]['data'], i) for i in range(0, len(model['meshes'][0]['data']), 16)]


# a top with the painted shadow, a grey foot (the file's own shade, kept), and the rounded end past the straight side
POINTS = [(4.0, 0.0, 1.0, 140), (4.4, 0.65, 2.0, 140), (4.8, 0.65, 3.4, 255), (4.6, 0.65, 3.7, 255), (4.0, 0.65, 3.8, 255)]


def test_a_stood_counter_s_top_has_no_painted_shadow():
    model = mesh_of(POINTS)
    out = read(made_furniture.counter_as_placed(model, make_zone.gf2glb))
    assert [p[3] for p in out] == [140, 255, 255, 255, 255]
    assert [round(p[2], 2) for p in out] == [1.0, 2.0, 3.4, 3.7, 3.8], 'an end of a counter stays rounded'
    assert read(model)[1][3] == 140, 'the room\'s own model is left as it is'


def test_a_length_of_a_counter_that_goes_on_ends_square():
    out = read(made_furniture.counter_as_placed(mesh_of(POINTS), make_zone.gf2glb, run=True))
    assert [round(p[2], 2) for p in out] == [1.0, 2.0, 3.4, 3.4, 3.4]


def test_the_prize_room_s_counter_runs_from_wall_to_wall():
    """FireRed's is one counter along row 3, cells 1 to 7: three lengths that meet, each filling its cells."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        rows = [r for r in json.load(f)['furnished']['celadon_prize_room'] if r.get('part') == 'counter_01' and r['cells'][1] == 3]
    assert all(r.get('run') for r in rows)
    spans = sorted((r['cells'][0], r['cells'][0] + r['cells'][2]) for r in rows)
    assert spans == [(1, 4), (4, 6), (6, 8)]


def test_the_lobby_s_counter_under_its_post_is_counter_and_its_flap_is_not():
    """FireRed's cell with the post's foot drawn on the counter (2C1) has no counter behaviour: it stood grey with a white front in the middle
    of the red counter. The flap two cells east (2B4) stays as it is (BUG-5e1a7b85)."""
    import made_tiled
    assert made_tiled.of_tiles([[0x2B6, 0x2C1, 0x2B7, 0x2B4]], 'trainer_tower')['counters'] == {(1, 0)}


def test_the_lobby_s_white_thing_north_of_the_counter_is_a_partition_on_the_counter_s_own_arm(monkeypatch):
    """BUG-5e1a7b85: FireRed draws a short arm of the red counter up to the wall with a white upright partition on it (2B9); a domed post with
    an orange ring stood there on bare floor."""
    import made_gates
    import made_tiled
    import make_zone
    got = made_tiled.of_tiles([[0x281, 0x2B9, 0x281], [0x2B6, 0x2C1, 0x2B7]], 'trainer_tower')
    assert got['posts'] == [] and {(1, 0), (1, 1)} <= got['counters']
    row, = [r for r in got['rows'] if r.get('rule') == 'partition']
    assert row['cells'] == [1, 0, 1, 1] and row['on'] == 'counter'
    parts = made_gates.parts('partition', 1)
    low, high = sorted(parts, key=lambda p: p[1][2])
    assert low[0] == 'post_band' and high[0] == 'post_cap' and made_gates.OWN[high[0]][0] > 200 > made_gates.OWN[low[0]][0]
    assert all(b[4] == -0.5 and b[5] == 0.5 and b[1] - b[0] <= 0.4 for _, b in parts) and low[1][2] == 0.0 and high[1][3] >= 0.5

    asked = []

    class Pieces:
        size, low = {}, {}

        def by_rule(self, kind, length):
            asked.append(('own', kind))
            return 'pieces/p.glb', set(), None, False

        def worn_rule(self, kind, *of, length):
            asked.append(('worn', kind))
            return 'pieces/p.glb', set(), None, False
    monkeypatch.setattr(make_zone, 'furniture_rows', lambda zone: [row])
    zone = dict(zone='trainer_tower_lobby', kind='room', cells=['#.#', '###'])
    out, _, taken = make_zone.furnished(zone, Pieces(), lambda line: None)
    assert asked == [('own', 'partition')] and out[0]['at'] == [1.5, 0.74, 0.5] and not taken, (asked, out)
