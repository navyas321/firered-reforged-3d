"""SF-9e (BUG-588436be): an area's water file goes down with the model it is the water of. Route 13's model was moved 2.15 down to meet its
neighbours and its bridge with it (CE-3), but its sea (area08's sea_00) stayed at Let's Go's level: the walkway at the seam with Route 12, the
model's own bridge, lay under the water with RED on it. With your own Let's Go files (FIRERED_LETSGO_ROMFS) the census reads Route 13's two
files; without them it says so and passes nothing there.
usage: python test_area_sea_level.py   (or pytest)
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as field  # noqa: E402


def test_a_sea_goes_down_with_its_model_and_stays_where_it_was_when_the_model_goes_up():
    assert field.area_sea_lift(-2.15) == -2.15, "Route 13: the sea goes down with road013_00"
    assert field.area_sea_lift(0.3) == 0.0, "Route 12: up, the sea stays under the model's ground (raised, it would lie on the model's own water)"
    assert field.area_sea_lift(0.0) == 0.0
    assert field.area_sea_lift(-2.8, laid=True) == 0.0, "a laid sea (SV-8, Route 19) keeps its own level"


def test_a_sea_that_went_down_leaves_the_models_own_water_to_it():
    cells, own = {(1, 0), (2, 0), (3, 0)}, {(3, 0)}
    assert field.sea_cells(cells, own, -2.15) == {(1, 0), (2, 0)}, 'the model\'s own water went down with it: one water a cell'
    assert field.sea_cells(cells, own, 0.0) == cells, 'a sea that stays is cut as it always was'


def test_census_route13s_walkway_stands_over_its_sea_wherever_the_map_moves_it():
    # The fault in numbers: road013_00's bridge (roadbrige01_area08, the walkway at (62..63, 0..)) stands on its deck 0.5 over sea_00's
    # surface in Let's Go's own frame; the map moved the bridge 2.15 down (CE-3) and left the sea: the deck lay 1.65 under the water.
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs or not os.path.isdir(romfs):
        print("skipped: FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        return
    import tempfile
    import scenery_kinds

    class Models(field.Models):
        def texdir(self, area):          # geometry only: no picture is exported
            return os.path.join(self.work, 'tex', area)
    row = field.plan()['route13'][0]
    root = (row['root'][0], row['root'][1], field.SCALE)
    walk = [(62, z) for z in range(5)] + [(63, z) for z in range(5)]
    with tempfile.TemporaryDirectory() as work:
        models = Models(romfs, work)
        road = models.get(row['area'], row['model'], root)
        sea = models.get(row['area'], 'sea_00', root)
        deck = max(v[1] for p in road['wparts'] if any(scenery_kinds.is_bridge(m) for m in p['mats'])
                   for v in p['verts'] if (round(v[0]), round(v[2])) in walk)
        level = max(v[1] for p in sea['wparts'] if 'sea_com' in p['mats'] for v in p['verts'])
    assert abs(deck - 0.0) < 0.01 and abs(level + 0.5) < 0.01, (deck, level)
    for offset in (-2.15, -0.07, 0.0):
        bridge_moved, sea_moved = offset, field.area_sea_lift(offset)
        assert deck + bridge_moved > level + sea_moved, (offset, deck + bridge_moved, level + sea_moved)
    # the rule before SF-9e: the sea stayed whatever the map did
    assert not deck - 2.15 > level


if __name__ == '__main__':
    for name, fn in list(globals().items()):
        if name.startswith('test_'):
            fn()
            print(name, 'ok')
