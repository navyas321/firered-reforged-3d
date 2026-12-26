"""A STRENGTH switch of ours is Let's Go's own switch plate, so all three of Victory Road's look alike."""
import made_gates


def test_a_floor_switch_wears_the_zone_s_own_switch_material():
    model = {'materials': [{'name': 'rock_a'}, {'name': 'switch01_plate'}]}
    triangles = lambda model, at: [(0, None, [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)]), (1, None, [(0.25, 0.25), (0.5, 0.25), (0.5, 0.75)])]
    got = made_gates.worn_of(model, 'floor_switch', triangles)
    assert got == (1, (0.25, 0.25, 0.5, 0.75))


def test_a_switch_of_ours_is_a_cut_of_the_zone_s_own_plate(tmp_path):
    """Only where Let's Go's model has no switch plate is it our own colours. (It was asked in the plate's picture on a block of ours:
    that showed the whole sheet of it, a flat grey square, BUG-5e1a7ba8.)"""
    import make_zone
    asked = []

    class Pieces:
        low, tall, size = {}, {}, {}

        def plate(self, zone):
            asked.append(zone)
            return 'pieces/a.glb', set(), 0, False

        def by_rule(self, kind, length=1):
            raise AssertionError('our own colours where the zone has a plate')

    zone = dict(zone='z', cells=['...', '...', '...'])
    out, files = make_zone.make_things([('act', dict(cell=[1, 1], behavior=32))], zone, None, None, None, Pieces(), str(tmp_path), lambda s: None)
    assert asked == ['z'] and [r['model'] for r in out] == ['pieces/a.glb']
