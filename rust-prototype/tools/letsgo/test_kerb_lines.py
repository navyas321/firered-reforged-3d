"""A railing, a hedge and a low stone wall of a town are what FireRed draws, never a grassy rock mound (kerb-mounds). usage: python -m pytest test_kerb_lines.py"""
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import area_rules  # noqa: E402

PRIMARY, SECONDARY = "primary/general", "secondary/fuchsia_city"
CASES = [("fence", "secondary/saffron_city", 0x320), ("fence", "secondary/fuchsia_city", 0x33F), ("hedge", SECONDARY, 0x294), ("hedge", PRIMARY, 0x13E),
         ("hedge", PRIMARY, 0x5), ("kerb", SECONDARY, 0x338), ("bare", "secondary/vermilion_city", 0x2D5), ("bare", PRIMARY, 0x1C1),
         ("fence", "secondary/saffron_city", 0x318), ("fence", "secondary/saffron_city", 0x347), ("hedge", "secondary/viridian_city", 0x28D),
         ("hedge", "secondary/lavender_town", 0x2E0), ("hedge", PRIMARY, 0x157)]


def town(secondary, metatile):
    """A made-up town: grass to walk on, one blocked cell of `metatile` in its middle."""
    tiles = ["...", ".X.", "..."]
    cells = [0] * 4 + [metatile] + [0] * 4
    return dict(tiles=tiles, cells=cells, behaviors=[0] * 9, tilesets=[PRIMARY, secondary], warps=[], stone_metatiles=[metatile], signs=[], props=[], connections=[])


@pytest.mark.parametrize("kind,tileset,metatile", CASES)
def test_a_line_takes_its_own_kind_and_no_mound(kind, tileset, metatile):
    fm = town(tileset if tileset != PRIMARY else SECONDARY, metatile)
    assert area_rules.line_kind(fm, 1, 1) == kind
    assert (1, 1) not in area_rules.mound_cells(fm)
    cover = [[0.0] * 3 for _ in range(3)]
    fill = area_rules.fill(fm, cover, [], [], mound=area_rules.mound_cells(fm))
    if kind == "bare":
        assert fill == [] and cover[1][1] == 1.0      # the floor FireRed draws: nothing stands there
        return
    assert len(fill) == 1 and fill[0]["cell"] == [1, 1]
    if kind == "fence":
        assert fill[0]["kind"] == "fence" and fill[0]["source"] is None      # no fence in the models read: the game's filler fence, never a rock
    else:
        assert fill[0]["source"]["made"] == kind


def test_the_game_stands_no_block_of_its_own_on_a_line_cell():
    """<map>_walls.json zeroes a cell's cover and the game then stands a stone block on a stone-listed metatile: a bare cell and a drawn line stay out of it."""
    bare = town("secondary/vermilion_city", 0x2D5)
    assert area_rules.line_no_cube(bare, []) == [(1, 1)]
    kerb = town(SECONDARY, 0x338)
    assert area_rules.line_no_cube(kerb, [dict(cell=[1, 1], drawn=True)]) == [(1, 1)] and area_rules.line_no_cube(kerb, [dict(cell=[1, 1])]) == []
    assert area_rules.line_no_cube(town(SECONDARY, 0x69), [dict(cell=[1, 1], drawn=True)]) == []


def test_a_rock_of_the_same_town_keeps_its_mound():
    fm = town(SECONDARY, 0x69)
    assert area_rules.line_kind(fm, 1, 1) is None and (1, 1) in area_rules.mound_cells(fm)


def test_the_same_number_in_another_tileset_is_not_a_line():
    assert area_rules.line_kind(town("secondary/pewter_city", 0x294), 1, 1) is None


def test_the_low_stone_run_is_low_in_its_cell(tmp_path):
    import import_letsgo_rooms as rooms
    size, ys = rooms.kerb_piece(str(tmp_path / "k.glb"), 1.0, 1.0)
    assert size[0] <= 1.0 and size[2] <= 1.0 and ys[1] <= 0.5


@pytest.mark.parametrize("made,tileset,metatile", [("hedge", SECONDARY, 0x294), ("kerb", SECONDARY, 0x338)])
def test_a_made_line_cell_is_written_and_seated_on_its_ground(made, tileset, metatile, tmp_path, monkeypatch):
    """The step to its end: the fill the plan gives is written as a model in the cell's colour and seated on the ground, as place_fills does it."""
    import json
    import import_letsgo_rooms as rooms
    import standing_glb
    fm = town(tileset, metatile)
    fill = area_rules.fill(fm, [[0.0] * 3 for _ in range(3)], [], [], mound=area_rules.mound_cells(fm))[0]
    proto = tmp_path / "proto"
    proto.mkdir()
    (proto / "tile-colours.json").write_text(json.dumps({"%s|%s" % (PRIMARY, tileset): {str(metatile): [0.5, 0.25, 0.125]}}), encoding="utf-8")
    monkeypatch.setattr(rooms, "PROTO", str(proto))
    out = str(tmp_path / "piece.glb")
    rooms.made_fill(fill["source"]["made"], out, fm, fill["cell"])
    path, height = standing_glb.seat_fill(out, (1.0, 1.0, 1.0, 1.0), lambda x, z: 2.0, str(tmp_path / "moved.glb"), held={})
    assert os.path.getsize(path) > 0 and abs(height - 2.0) < 0.01
    with open(path, "rb") as f:
        data = f.read()
    colours = [m["pbrMetallicRoughness"]["baseColorFactor"] for m in json.loads(data[20:20 + int.from_bytes(data[12:16], "little")])["materials"]]
    if made == "kerb":
        assert colours[0][:3] == pytest.approx([0.5, 0.25, 0.125], abs=0.01), colours


def test_the_colour_table_holds_every_outdoor_stone_thing():
    import game_data
    import json
    import tile_colour
    proto = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
    with open(game_data.data_file("world.json", proto), encoding="utf-8") as f:
        maps = json.load(f)["maps"]
    bare = [(m["id"], x, z) for m in maps if not m.get("indoor") for z, row in enumerate(m["tiles"]) for x, c in enumerate(row)
            if c == "X" and area_rules.line_kind(m, x, z) in area_rules.MADE_LINES and area_rules.line_kind(m, x, z) != "hedge" and tile_colour.cell_rgb(proto, m, (x, z)) is None]
    assert not bare, bare[:10]


def test_the_row_names_every_town_with_such_a_line():
    """By the rule, never by hand (FR3D_WRITE_ROW=1 writes it): every map the field importer makes that has a blocked line cell."""
    import json
    import game_data
    proto = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
    with open(game_data.data_file("world.json", proto), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    want = []
    for mid, fm in maps.items():
        if fm.get("indoor") or fm.get("map_type") == "MAP_TYPE_UNDERGROUND":
            continue
        # the League road's things, Sevii's things and the wooden posts have their own rows
        towns = {key: kind for key, kind in area_rules.LINE_METATILES.items() if key[0] != "secondary/indigo_plateau" and not key[0].startswith("secondary/sevii")
                 and kind not in area_rules.POSTS and key not in area_rules.LATER_RAILS | area_rules.EXIT_SAND}
        if any(c == "X" and area_rules.line_kind(fm, x, z) and (fm["tilesets"][0 if fm["cells"][z * len(row) + x] & 0x3ff < 640 else 1], fm["cells"][z * len(row) + x] & 0x3ff) in towns
               for z, row in enumerate(fm["tiles"]) for x, c in enumerate(row)):
            want.append(mid)
    path = os.path.join(proto, "..", "installer", "recipes", "letsgo_scenery", "a-towns-rails-hedges-and-low-walls.json")
    if os.environ.get("FR3D_WRITE_ROW"):
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(json.dumps({"id": "a-towns-rails-hedges-and-low-walls", "areas": sorted(want), "at": "1.3.2",
                                "changes": "The railings, hedges and low walls along the towns' streets are railings, hedges and walls, not grassy rock mounds",
                                "gains": "the towns' street lines as FireRed draws them"}, indent=2) + "\n")
    with open(path, encoding="utf-8") as f:
        assert json.load(f)["areas"] == sorted(want)
