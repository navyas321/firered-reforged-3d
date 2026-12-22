"""setup-remake-named: a Setup row's `areas` name real things, or the update falls back to making the whole group (1.3.1's update remade all 252 rooms because one rooms row named
the map id `ssanne_deck` where the room is `SSAnne_Deck`). Every area of a letsgo_rooms row is a room of rooms.json (the names the rooms importer takes); every area of a
letsgo_scenery row is a map the field importer makes or a stage of the scenery (kit, battle, spawns); "all" and "none" are the words notes.rs knows.
Run from rust-prototype: python -m pytest tools/letsgo/test_recipe_areas.py"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
PROTO = os.path.dirname(os.path.dirname(HERE))
RECIPES = os.path.join(os.path.dirname(PROTO), "installer", "recipes")
WORDS = {"all", "none", "kit", "battle", "spawns"}


def rows(group):
    folder = os.path.join(RECIPES, group)
    for f in sorted(os.listdir(folder)):
        with open(os.path.join(folder, f), encoding="utf-8") as fh:
            d = json.load(fh)
            d.setdefault("id", f)
            yield d


def named(row):
    a = row.get("areas")
    return [a] if isinstance(a, str) else list(a or [])


def current(row):
    """A row of the 1.x line (rows older than 1.0.0 name areas by their old words and only an install of 0.20 lacks them; they make the whole group for it, as written)."""
    at = row.get("at")
    return isinstance(at, str) and at.split(".")[0].isdigit() and int(at.split(".")[0]) >= 1


def test_every_areas_of_a_rooms_row_is_a_room():
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        rooms = {r["map"] for r in json.load(f)["rooms"]}
    bad = {r["id"]: [a for a in named(r) if a not in rooms and a not in ("all", "none")] for r in rows("letsgo_rooms") if current(r)}
    bad = {k: v for k, v in bad.items() if v}
    assert not bad, f"rows naming no room (the update would make every room): {bad}"


def test_every_areas_of_a_scenery_row_is_a_map_or_a_stage():
    import import_letsgo_field as field
    maps = set(field.MAPS) | set(field.field_order(None)[1])      # the released maps are rows' areas too
    bad = {r["id"]: [a for a in named(r) if a not in maps and a not in WORDS] for r in rows("letsgo_scenery") if current(r)}
    bad = {k: v for k, v in bad.items() if v}
    assert not bad, f"rows naming no map or stage (the update would make every map): {bad}"
