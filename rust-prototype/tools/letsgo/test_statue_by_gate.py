"""BUG-301412b0, first miss: Route 23's statues at (3,29) and (7,29) stand before the gate house, which reaches into their cells, so the fill (under half covered
gets a thing) passed them by. A statue stands wherever FireRed draws one."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402

STATUE = 0x29F


def before_a_gate():
    """A made-up map: a gate along the north row, its statue's cell below, grass round them."""
    return dict(tiles=["XXX", ".X.", "..."], cells=[0] * 4 + [STATUE] + [0] * 4, behaviors=[0] * 9, tilesets=["primary/general", "secondary/indigo_plateau"],
                warps=[], stone_metatiles=[STATUE], signs=[], props=[], connections=[])


def test_a_statue_the_gate_reaches_over_still_stands_on_its_cell():
    fm = before_a_gate()
    assert area_rules.line_kind(fm, 1, 1) == "statue"
    cover = [[1.0] * 3, [0.0, 0.62, 0.0], [0.0] * 3]
    got = [f for f in area_rules.fill(fm, cover, [], [], mound=set()) if f["cell"] == [1, 1]]
    assert [f["source"]["made"] for f in got] == ["statue"]


def test_the_indigo_plateaus_statues_are_the_same_lines():
    import game_data, json
    proto = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
    with open(game_data.data_file("world.json", proto), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    for mid in ("route23", "indigo_plateau"):
        fm = maps[mid]
        cells = [(x, z) for z, row in enumerate(fm["tiles"]) for x, c in enumerate(row) if c == "X" and area_rules.line_kind(fm, x, z) == "statue"]
        assert cells, mid
        covered = [[1.0] * len(fm["tiles"][0]) for _ in fm["tiles"]]
        stand = {tuple(f["cell"]) for f in area_rules.fill(fm, covered, [], [], mound=set()) if (f["source"] or {}).get("made") == "statue"}
        assert stand == set(cells), mid
