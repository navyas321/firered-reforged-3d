"""outdoor-things groups 2 and 3: Sevii's pillars and stall are made things, and the wooden posts stand where nothing showed them.
usage: python -m pytest test_sevii_things.py"""
import json
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
import area_rules  # noqa: E402
import import_letsgo_rooms as rooms  # noqa: E402
import standing_glb  # noqa: E402

GENERAL = "primary/general"
THINGS = [("obelisk", "sevii_islands_67", 0x32E), ("memorial", "sevii_islands_45", 0x2D0), ("awning", "sevii_islands_123", 0x2A9), ("pole", "sevii_islands_123", 0x2B8),
          ("crate", "sevii_islands_123", 0x2B3), ("pot", "sevii_islands_123", 0x2B9), ("basket", "sevii_islands_123", 0x2BB), ("post", "fuchsia_city", 0x308),
          ("post column", "viridian_forest", 0x2A6)]
ROWS = os.path.join(PROTO, "..", "installer", "recipes", "letsgo_scenery")


def one(secondary, metatile):
    """A made-up map: grass to walk on round one blocked cell of `metatile`."""
    return dict(tiles=["...", ".X.", "..."], cells=[1] * 4 + [metatile] + [1] * 4, behaviors=[0] * 9, tilesets=[GENERAL, "secondary/" + secondary], warps=[],
                stone_metatiles=[metatile], signs=[], props=[], connections=[])


def plan(fm, cover=0.0):
    c = [[cover] * 3 for _ in range(3)]
    return area_rules.fill(fm, c, [], [], mound=area_rules.mound_cells(fm)), c


@pytest.mark.parametrize("kind,secondary,metatile", THINGS)
def test_each_thing_is_made_and_seated_inside_its_place(kind, secondary, metatile, tmp_path):
    fm = one(secondary, metatile)
    assert area_rules.line_kind(fm, 1, 1) == kind and (1, 1) not in area_rules.mound_cells(fm)
    fill, _ = plan(fm)
    assert [f["source"]["made"] for f in fill] == [kind]
    out = str(tmp_path / "p.glb")
    rooms.made_fill(kind, out, fm, fill[0]["cell"])
    path, height = standing_glb.seat_fill(out, (1.0, 1.0, 1.0, 1.0), lambda x, z: 2.0, str(tmp_path / "m.glb"), held={})
    lo, hi = rooms.glb_box(path)
    assert abs(height - 2.0) < 0.01 and hi[1] <= 3.0
    if kind == "memorial":      # two cells by three, from its middle left cell
        assert (lo[0], hi[0], lo[2], hi[2]) == pytest.approx((-0.45, 1.45, -1.45, 1.45), abs=0.01)
    else:
        assert hi[0] - lo[0] <= 1.001 and hi[2] - lo[2] <= 1.001


def test_the_memorials_other_cells_take_nothing():
    fill, cover = plan(one("sevii_islands_45", 0x2D9))
    assert fill == [] and cover[1][1] == 1.0


def test_posts_stand_under_a_crown_but_not_where_a_fence_or_a_house_is_drawn():
    fm = one("fuchsia_city", 0x308)
    assert plan(fm, cover=1.0)[0] == []      # without the import's own list of drawn lines a covered cell is left alone
    fill, _ = plan(dict(fm, line_cells=set()), cover=1.0)
    assert [f["source"]["made"] for f in fill] == ["post"]
    assert plan(dict(fm, line_cells={(1, 1)}), cover=1.0)[0] == []
    fenced, _ = plan(dict(fm, fence_metatiles=[0x308]))      # an open cell the map's own fence takes keeps it
    assert [f["kind"] for f in fenced] == ["fence"] and not (fenced[0]["source"] or {}).get("made")


def game_maps():
    import game_data
    with open(game_data.data_file("world.json", PROTO), encoding="utf-8") as f:
        return [m for m in json.load(f)["maps"] if not m.get("indoor") and m.get("map_type") != "MAP_TYPE_UNDERGROUND"]


def maps_with(want):
    return sorted(m["id"] for m in game_maps() if any(c == "X" and want(m, x, z) for z, row in enumerate(m["tiles"]) for x, c in enumerate(row)))


def sevii_thing(m, x, z):
    return m["tilesets"][1].startswith("secondary/sevii") and area_rules.line_kind(m, x, z) not in (None, "fence") + area_rules.POSTS


def rails(m, x, z):
    v = m["cells"][z * len(m["tiles"][0]) + x] & 0x3ff
    return (m["tilesets"][0 if v < 640 else 1], v) in area_rules.LATER_RAILS


@pytest.mark.parametrize("secondary,metatile", sorted((t.split("/")[1], m) for t, m in area_rules.LATER_RAILS if t != GENERAL))
def test_a_white_railing_takes_the_fence_and_no_mound(secondary, metatile):
    fm = one(secondary, metatile)
    assert area_rules.line_kind(fm, 1, 1) == "fence" and (1, 1) not in area_rules.mound_cells(fm)
    fill, _ = plan(fm)
    assert [f["kind"] for f in fill] == ["fence"]


@pytest.mark.parametrize("row,want", [("the-white-railings-stand", rails),
                                      ("the-pillars-and-the-stall-of-the-sevii-islands", sevii_thing),
                                      ("the-wooden-posts-stand", lambda m, x, z: area_rules.line_kind(m, x, z) in area_rules.POSTS)])
def test_the_rows_name_the_maps_by_the_rule(row, want):
    path = os.path.join(ROWS, row + ".json")
    if os.environ.get("FR3D_WRITE_ROW"):
        with open(path, encoding="utf-8") as f:
            got = json.load(f)
        got["areas"] = maps_with(want)
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(json.dumps(got, indent=2) + "\n")
    with open(path, encoding="utf-8") as f:
        assert json.load(f)["areas"] == maps_with(want)
