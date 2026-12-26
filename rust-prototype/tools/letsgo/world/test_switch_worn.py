"""A STRENGTH switch of ours wears Let's Go's own switch picture, so all three of Victory Road's look alike."""
import made_gates


def test_a_floor_switch_wears_the_zone_s_own_switch_material():
    model = {'materials': [{'name': 'rock_a'}, {'name': 'switch01_plate'}]}
    triangles = lambda model, at: [(0, None, [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)]), (1, None, [(0.25, 0.25), (0.5, 0.25), (0.5, 0.75)])]
    got = made_gates.worn_of(model, 'floor_switch', triangles)
    assert got == (1, (0.25, 0.25, 0.5, 0.75))


def test_a_switch_of_ours_is_asked_in_the_zone_s_switch_picture(tmp_path):
    """Only where Let's Go's model has no switch material is it our own colours."""
    import make_zone
    asked = []

    class Pieces:
        low, tall, size = {}, {}, {}

        def worn_rule(self, kind, zone, material, length=1):
            asked.append((kind, zone, material))
            return 'pieces/a.glb', set(), 0, True

        def by_rule(self, kind, length=1):
            raise AssertionError('our own colours where the zone has the picture')

    zone = dict(zone='z', cells=['...', '...', '...'])
    out, files = make_zone.make_things([('act', dict(cell=[1, 1], behavior=32))], zone, None, None, None, Pieces(), str(tmp_path), lambda s: None)
    assert asked == [('floor_switch', 'z', 'switch01')] and [r['model'] for r in out] == ['pieces/a.glb']
