"""kitchen-stove-tops (BUG-76f6efa9): a thing whose material bakes a floor light's picture is still a thing; only a flat glow is none. A made-up model."""
import import_letsgo_rooms as R
from test_own_room_end import U, Study, box

PARTS = [("table01", "table01_a", (1.0, 3.0, 0.0, 0.65, 1.0, 4.4)), ("glow01", "table02_a", (5.0, 7.0, 0.0, 0.02, 1.0, 3.0))]


class Galley(Study):
    def __init__(self):
        super().__init__("", "t000/galley")
        self.m = {"bones": [{"name": n, "parent": -1} for n, _, _ in PARTS], "textures": ["floorlight01"],
                  "materials": [{"name": m, "shader": "s", "maps": [("light", 0)]} for _, m, _ in PARTS]}
        self.shapes = [box(*b) for _, _, b in PARTS]
        self.meshes = {0: 1, 1: 1}

    def candidates(self, *a, **k):
        return []

    def extent(self, bones):
        v = [p for b in bones for p in self.shapes[b][0]]
        return tuple((min(p[i] for p in v), max(p[i] for p in v)) for i in range(3))

    def lump_groups(self, bone, size):
        return []


def test_a_table_lit_by_a_baked_floor_light_is_a_thing_and_a_flat_glow_is_not():
    got = R.own_things(Galley(), {"table"}, [(2.0, 3.0)])
    assert [bone for bone, _, _ in got] == [0]
