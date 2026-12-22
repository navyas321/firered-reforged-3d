"""FireRed's rocks in the sea are drawn (BUG-9f8873ae): each is pictured over four water cells, and stands at their common corner, its foot under the water and its top over it.
usage: python -m pytest test_sea_rocks.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import area_rules  # noqa: E402


def sea(*quads):
    """A made-up 6 x 4 sea (metatile 0x12B) with the given (TL x, TL z, metatiles) rocks in it."""
    cells = [0x12B | (1 << 10)] * 24
    for x, z, ids in quads:
        for n, t in enumerate(ids):
            cells[(z + n // 2) * 6 + x + n % 2] = t | (1 << 10)
    return dict(tiles=["WWWWWW"] * 4, cells=cells)


def test_each_rock_is_one_at_the_corner_of_its_four_cells():
    fm = sea((0, 0, (0x110, 0x111, 0x118, 0x119)), (3, 1, (0x1CB, 0x1CC, 0x1D3, 0x1D4)))
    assert area_rules.sea_rocks(fm) == [(0.5, 0.5), (3.5, 1.5)]


def test_open_water_and_a_quarter_alone_are_no_rock():
    assert area_rules.sea_rocks(sea()) == []
    fm = sea((2, 2, (0x119,)))
    assert area_rules.sea_rocks(fm) == []


def test_the_step_writes_one_rock_and_places_it_in_the_water(tmp_path):
    fm = sea((0, 0, (0x212, 0x213, 0x21A, 0x21B)))
    path, places = area_rules.sea_rock_source(fm, -0.25, str(tmp_path / "rock.glb"))
    assert os.path.getsize(path) > 0 and places == [(0.5, -0.25, 0.5, 1.0)]
    import import_letsgo_rooms as rooms
    size, ys = rooms.sea_rock_piece(str(tmp_path / "again.glb"), 1.0, 1.0)
    assert ys[0] <= -0.3 and ys[1] >= 0.25 and size[0] <= 1.0 and size[2] <= 1.0      # foot under the water, top over it
    assert area_rules.sea_rock_source(sea(), -0.25, str(tmp_path / "none.glb")) is None


def test_the_row_names_every_map_with_a_sea_rock():
    """By the rule, never by hand (FR3D_WRITE_ROW=1 writes it)."""
    import json
    import game_data
    proto = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
    with open(game_data.data_file("world.json", proto), encoding="utf-8") as f:
        want = sorted(m["id"] for m in json.load(f)["maps"] if not m.get("indoor") and m.get("map_type") != "MAP_TYPE_UNDERGROUND" and area_rules.sea_rocks(m))
    path = os.path.join(proto, "..", "installer", "recipes", "letsgo_scenery", "the-rocks-in-the-sea-stand.json")
    if os.environ.get("FR3D_WRITE_ROW"):
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(json.dumps({"id": "the-rocks-in-the-sea-stand", "areas": want, "at": "1.3.3",
                                "changes": "The rocks FireRed draws in the sea stand out of the water", "gains": "the sea's rocks"}, indent=2) + "\n")
    with open(path, encoding="utf-8") as f:
        assert json.load(f)["areas"] == want


def part(mat, key, w, d, h=0.8):
    return dict(mats=[mat], key=key, verts=[(0.0, 0.0, 0.0), (w, h, d), (w, 0.0, 0.0), (0.0, 0.0, d)])


def test_lets_go_s_own_rock_is_the_part_nearest_two_cells_by_two_and_scaled_to_it():
    parts = [part('sea_com', (0, 0), 2.0, 2.0), part('searock02_com', (1, 0), 6.0, 1.0), part('searock02_com', (2, 0), 1.0, 1.1), part('m/searock02_com|x', (3, 0), 1.6, 1.5)]
    assert area_rules.sea_rock_part(parts)['key'] == (3, 0)
    assert area_rules.sea_rock_part(parts[:1]) is None
    fm = sea((0, 0, (0x110, 0x111, 0x118, 0x119)))
    file, places = area_rules.sea_rock_source(fm, -0.5, "unused.glb", ("own.glb", 1.6, 0.8))
    assert file == "own.glb" and places == [(0.5, -0.5 - 0.45 * 0.8 * 1.25, 0.5, 1.25)]
