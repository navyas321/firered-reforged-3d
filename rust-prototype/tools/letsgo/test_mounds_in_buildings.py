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
# BUG-d4e4501a: walls of a stone metatile: the front corner of Viridian's Mart, and the cells beside Route 5's south gate house
WALLS += [("viridian", (34, 19)), ("viridian", (34, 18)), ("route5", (22, 34)), ("route5", (22, 36))]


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


def test_no_rock_or_tree_stands_on_a_buildings_block_or_its_doorstep():
    """Over all maps, with nothing of a model over any cell: FireRed's own trees stand where it draws them; no other rock or tree on a building, nor before its door."""
    maps = real_maps()
    left = []
    for mid, m in maps.items():
        if m.get("indoor") or m.get("map_type") == "MAP_TYPE_UNDERGROUND":
            continue
        fill, walls = filled(m, maps)
        steps = set()
        for wp in m.get("warps", []):
            if maps.get(wp["map"], {}).get("indoor") and maps.get(wp["map"], {}).get("map_type") != "MAP_TYPE_UNDERGROUND":
                into = door_rule.way_in(m, tuple(wp["at"]))
                if into:
                    steps.add((wp["at"][0] - into[0], wp["at"][1] - into[1]))
        for c in sorted(walls | steps):
            f = fill.get(c)
            if f and f["kind"] in ("rock", "tree") and not area_rules.line_kind(m, *c) and not area_rules.own_tree(m, *c):
                left.append((mid, c, f["kind"]))
    assert not left, (len(left), left[:12])


def changed_fills(maps, made):
    """The maps whose fill list the rule changes: a fill of kind rock, made by no rule of its own, on a building's wall cell, in the height files of an import
    made without the rule (`made`: folders of assets/letsgo, the first that holds a map's file wins)."""
    out = []
    for mid, m in maps.items():
        walls = door_rule.building_wall_cells(m, maps)
        path = next((p for p in (os.path.join(d, mid + "_height.json") for d in made) if os.path.exists(p)), None)
        if not walls or not path:
            continue
        with open(path, encoding="utf-8") as f:
            fills = json.load(f).get("fill", [])
        if any(tuple(q["cell"]) in walls and q["kind"] == "rock" and not (q.get("source") or {}).get("made") and not area_rules.line_kind(m, *q["cell"]) for q in fills):
            out.append(mid)
    return sorted(out)


def test_the_row_names_only_maps_the_rule_changes():
    """FR3D_MADE_FILES (folders, `;` between them) writes the row from an import's files; without it the row is held to the rule over world.json."""
    maps = real_maps()
    made = [d for d in os.environ.get("FR3D_MADE_FILES", "").split(";") if d]
    if made:
        with open(ROW, "w", encoding="utf-8", newline="\n") as f:
            f.write(json.dumps({"id": "no-mound-on-a-buildings-wall", "areas": changed_fills(maps, made), "at": "1.3.3",
                                "changes": "Rock mounds no longer stand on the walls of buildings, beside Pokemon Centers, Gyms and the Museum",
                                "gains": "the towns' buildings without mounds in their walls"}, indent=2) + "\n")
    with open(ROW, encoding="utf-8") as f:
        areas = json.load(f)["areas"]
    may = {mid for mid, m in maps.items() if any(area_rules.fill_kind(m, *c) == "rock" and not area_rules.line_kind(m, *c) for c in door_rule.building_wall_cells(m, maps))}
    assert areas and set(areas) <= may and {"pewter", "viridian", "indigo_plateau"} <= set(areas)


def test_a_map_whose_rock_stands_elsewhere_is_not_named(tmp_path):
    maps = real_maps()
    for mid, cell in (("pewter", (23, 4)), ("route2", (15, 11))):
        with open(tmp_path / (mid + "_height.json"), "w", encoding="utf-8") as f:
            json.dump(dict(fill=[dict(cell=list(cell), kind="rock")]), f)
    assert changed_fills(maps, [str(tmp_path)]) == ["pewter"]
