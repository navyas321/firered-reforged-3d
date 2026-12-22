"""every-thing-has-maker: Saffron's handrails, its one mailbox and the sign boards with no sign event stand; their cells took a mound or nothing.
usage: python -m pytest tools/letsgo/test_outdoor_makers.py"""
import json
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, ".."))
import area_rules  # noqa: E402

PRIMARY, SAFFRON = "primary/general", "secondary/saffron_city"
PROTO = os.path.abspath(os.path.join(HERE, "..", ".."))


def town(metatile):
    """A made-up town: grass to walk on, one blocked cell of `metatile` in its middle."""
    return dict(tiles=["...", ".X.", "..."], cells=[0] * 4 + [metatile] + [0] * 4, behaviors=[0] * 9, tilesets=[PRIMARY, SAFFRON], warps=[],
                stone_metatiles=[metatile], signs=[], props=[], connections=[])


def filled(fm):
    cover = [[0.0] * 3 for _ in range(3)]
    return area_rules.fill(fm, cover, [], [], mound=area_rules.mound_cells(fm))


@pytest.mark.parametrize("kind,metatile", [("fence", 0x312), ("fence", 0x313), ("fence", 0x31F), ("sign", 0x002), ("sign", 0x003), ("sign", 0x30C), ("sign", 0x33C)])
def test_a_handrail_takes_a_rail_and_a_sign_board_a_sign_never_a_mound(kind, metatile):
    fm = town(metatile)
    assert area_rules.fill_kind(fm, 1, 1) == kind and (1, 1) not in area_rules.mound_cells(fm)
    fill = filled(fm)
    assert [f["cell"] for f in fill] == [[1, 1]] and fill[0]["kind"] == kind


def test_the_same_number_of_another_tileset_is_no_sign():
    assert area_rules.fill_kind(dict(town(0x30C), tilesets=[PRIMARY, "secondary/pewter_city"]), 1, 1) == "rock"


def test_the_mailbox_is_made_in_its_colour_and_seated(tmp_path, monkeypatch):
    """The step to its end: the fill the plan gives is written as a model in its own pale blue, FireRed's postbox (the thin box's tile average is grass, BUG-023393bd), and seated."""
    import import_letsgo_rooms as rooms
    import standing_glb
    fm = town(0x32F)
    fill = filled(fm)
    assert len(fill) == 1 and fill[0]["source"]["made"] == "mailbox" and (1, 1) not in area_rules.mound_cells(fm)
    proto = tmp_path / "proto"
    proto.mkdir()
    (proto / "tile-colours.json").write_text(json.dumps({"%s|%s" % (PRIMARY, SAFFRON): {str(0x32F): [0.5, 0.25, 0.125]}}), encoding="utf-8")
    monkeypatch.setattr(rooms, "PROTO", str(proto))
    out = str(tmp_path / "piece.glb")
    rooms.made_fill(fill[0]["source"]["made"], out, fm, fill[0]["cell"])
    path, height = standing_glb.seat_fill(out, (1.0, 1.0, 1.0, 1.0), lambda x, z: 2.0, str(tmp_path / "moved.glb"), held={})
    assert os.path.getsize(path) > 0 and abs(height - 2.0) < 0.01
    with open(path, "rb") as f:
        data = f.read()
    materials = json.loads(data[20:20 + int.from_bytes(data[12:16], "little")])["materials"]
    colours = {m["name"]: m["pbrMetallicRoughness"]["baseColorFactor"][:3] for m in materials}
    assert colours["mailbox"] == pytest.approx([0.68, 0.80, 0.92], abs=0.01), colours


def test_a_sign_water_alone_holds_covered_stands():
    fm = dict(town(0x32), signs=[dict(at=[1, 1])])
    wet, rock, none = [[1.0] * 3 for _ in range(3)], [[1.0] * 3 for _ in range(3)], [[0.0] * 3 for _ in range(3)]
    assert area_rules.signs_under_water(fm, wet, none) == [(1, 1)]
    assert area_rules.signs_under_water(fm, wet, rock) == [] and area_rules.signs_under_water(dict(fm, signs=[]), wet, none) == []
    wet[1][1] = 0.49
    fill = area_rules.fill(fm, wet, [], [], mound=set())
    assert [(f['cell'], f['kind']) for f in fill] == [([1, 1], 'sign')]


def test_a_mailbox_a_house_covers_stands_before_it(tmp_path):
    """Saffron (40, 38), BUG-165d6e27: Let's Go's house reaches over FireRed's mailbox cell (wall pieces to 0.47 south of its middle), so the fill
    planted nothing. The fill still gives the mailbox, and its written piece stands at the cell's front edge, clear of the wall."""
    import import_letsgo_rooms as rooms
    import glb_merge
    fm = town(0x32F)
    cover = [[0.0] * 3 for _ in range(3)]
    cover[1][1] = 1.0
    fill = area_rules.fill(fm, cover, [], [], mound=area_rules.mound_cells(fm))
    assert [f["source"]["made"] for f in fill] == ["mailbox"]
    out = str(tmp_path / "piece.glb")
    rooms.made_fill("mailbox", out, fm, [1, 1])
    j, b = glb_merge.read(out)
    zs = []
    for mesh in j["meshes"]:
        for prim in mesh["primitives"]:
            vals, width, _ = glb_merge.accessor_values(j, b, prim["attributes"]["POSITION"])
            zs += [vals[i + 2] for i in range(0, len(vals), 3)]
    assert 0.47 <= min(zs) and max(zs) <= 0.75, (min(zs), max(zs))


def world():
    import game_data
    with open(game_data.data_file("world.json", PROTO), encoding="utf-8") as f:
        return json.load(f)["maps"]


def made_cells(m):
    """The blocked cells of `m` this rule makes something for."""
    w = len(m["tiles"][0])
    for z, row in enumerate(m["tiles"]):
        for x, c in enumerate(row):
            metatile = m["cells"][z * w + x] & 0x3FF
            tilesets = m.get("tilesets") or []
            if c != "X" or len(tilesets) < 2:
                continue
            key = (tilesets[0 if metatile < 640 else 1], metatile)
            evented = any(tuple(s.get("at", ())) == (x, z) for s in m.get("signs", []))      # a sign event made it a sign before this rule
            if (key == ('secondary/fuchsia_city', 825) and evented) or (key in area_rules.SIGN_METATILES and not evented) or (key[0] == SAFFRON and metatile in (0x312, 0x313, 0x31F, 0x32F)):
                yield x, z


def test_the_row_names_every_map_with_such_a_cell():
    """By the rule, never by hand (FR3D_WRITE_ROW=1 writes it)."""
    want = sorted(m["id"] for m in world() if not m.get("indoor") and m.get("map_type") != "MAP_TYPE_UNDERGROUND" and any(made_cells(m)))
    path = os.path.join(PROTO, "..", "installer", "recipes", "letsgo_scenery", "saffrons-handrails-mailbox-and-sign-boards-stand.json")
    if os.environ.get("FR3D_WRITE_ROW"):
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(json.dumps({"id": "saffrons-handrails-mailbox-and-sign-boards-stand", "areas": want, "at": "1.3.3",
                                "changes": "Saffron City's handrails, its mailbox and the sign boards beside the roads stand where FireRed draws them",
                                "gains": "handrails, a mailbox and sign boards"}, indent=2) + "\n")
    with open(path, encoding="utf-8") as f:
        assert json.load(f)["areas"] == want
