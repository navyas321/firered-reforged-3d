"""mounds-in-buildings: a cell FireRed draws a building on, beside Let's Go's narrower one, takes no rock mound; the cliff round a cave mouth keeps its rock.
usage: python -m pytest test_mounds_in_buildings.py"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
import area_rules  # noqa: E402
import door_rule  # noqa: E402
import game_data  # noqa: E402

ROW = os.path.join(PROTO, "..", "installer", "recipes", "letsgo_scenery", "no-mound-on-a-buildings-wall.json")
# read in the 1.3.2 files: a rock stood here, on FireRed's Museum, Pokemon Center or Gym wall beside the narrower building
WALLS = [("pewter", (23, 4)), ("pewter", (27, 4)), ("pewter", (15, 25)), ("viridian", (24, 26)), ("viridian", (28, 26))]
CLIFF = [("route2", (15, 11)), ("route11", (5, 7))]


def real_maps():
    with open(game_data.data_file("world.json", PROTO), encoding="utf-8") as f:
        return {m["id"]: m for m in json.load(f)["maps"]}


def filled(m, maps):
    """area_rules.fill as the import calls it, on a map as world.json holds it, with nothing of a model over it."""
    w, h = len(m["tiles"][0]), len(m["tiles"])
    walls = door_rule.building_wall_cells(m, maps)
    fill = area_rules.fill(dict(m, line_cells=set(), wall_cells=walls), [[0.0] * w for _ in range(h)], [], [], mound=area_rules.mound_cells(m))
    return {tuple(f["cell"]): f for f in fill}, walls


def test_no_fill_stands_on_a_buildings_wall():
    maps = real_maps()
    for mid, cell in WALLS:
        fill, walls = filled(maps[mid], maps)
        assert cell in walls and cell not in fill, (mid, cell, fill.get(cell))


def test_the_cliff_round_a_cave_mouth_keeps_its_rock():
    maps = real_maps()
    for mid, cell in CLIFF:
        fill, walls = filled(maps[mid], maps)
        assert cell not in walls and fill[cell]["kind"] == "rock", (mid, cell)


def test_the_row_names_the_maps_with_a_wall_cell_a_rock_would_take():
    maps = real_maps()
    want = sorted(mid for mid, m in maps.items() if any(area_rules.fill_kind(m, *c) == "rock" and not area_rules.line_kind(m, *c) for c in door_rule.building_wall_cells(m, maps)))
    if os.environ.get("FR3D_WRITE_ROW"):
        with open(ROW, "w", encoding="utf-8", newline="\n") as f:
            f.write(json.dumps({"id": "no-mound-on-a-buildings-wall", "areas": want, "at": "1.3.3",
                                "changes": "Rock mounds no longer stand on the walls of buildings, beside Pokemon Centers, Gyms and the Museum",
                                "gains": "the towns' buildings without mounds in their walls"}, indent=2) + "\n")
    with open(ROW, encoding="utf-8") as f:
        assert json.load(f)["areas"] == want
