"""A rule that shuts a place for good must not reach the line: the head's own layers, laid on the built zones of this PC where they are
(FIRERED_LAYER_WORLDS: folders split by os.pathsep, the zones' first, then the added places'; skipped where unset), walked whole. The
counts only go down: a head that raises them gets no READY."""
import glob
import json
import os
import shutil

import pytest

import held
import lay
import walks

# what is reached later than FireRed or never today (places, things); lower both when a rule brings one home
PLACES, THINGS = 7, 28
DATA = os.path.join(os.path.dirname(__file__), "..", "..", "..", "data")


def read(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def test_nothing_more_is_reached_late_or_never(tmp_path):
    worlds = [w for w in os.environ.get("FIRERED_LAYER_WORLDS", "").split(os.pathsep) if w]
    if not worlds or not all(os.path.isdir(os.path.join(w, "zones")) for w in worlds):
        pytest.skip("no built zones here")
    ours = str(tmp_path / "world")
    shutil.copytree(os.path.join(worlds[0], "zones"), os.path.join(ours, "zones"))
    open(os.path.join(ours, "index.json"), "w").close()
    lay.lay(ours, DATA, lambda w: None)
    zones, layers = {}, []
    maps = {m["id"]: m for m in read(os.path.join(DATA, "world.json"))["maps"]}
    for world in [ours] + worlds[1:]:
        for path in glob.glob(os.path.join(world, "zones", "*.json")):
            zone = read(path)
            zones[zone["zone"]] = zone
        for path in sorted(glob.glob(os.path.join(world, "layers", "*.json"))):
            top = read(path)
            layers += [x for x in [top] + top.get("also", []) if x["firered"] in maps]
    assert held.starts(maps, layers) == ([], []), "a gate starts as FireRed's does"
    assert [(l["place"], l["line"]) for l in held.story_leaks(maps, zones, layers)] == [], "a story line is walked round"
    assert held.refused(zones, layers) == [], "a zone the game refuses"
    assert held.lost_doors(zones, layers) == [], "a door the game drops or that lands in a wall"
    assert held.puzzles(maps, zones, layers) == [], "a boulder puzzle cannot be solved"
    late = held.late(maps, zones, layers)
    places = sorted({p for p, _ in late})
    assert len(places) <= PLACES and len(late) <= THINGS, "%d places, %d things late: %s" % (len(places), len(late), places)


# the story people who stood far from their own scene (w8, card story-people-by-box): (place, FireRed local id)
BY_THEIR_BOX = [("pewter", 5), ("cerulean", 8), ("cerulean", 2), ("viridian", 3), ("viridian", 4), ("viridian", 5), ("vermilion", 6),
                ("ssanne_2f_corridor", 1), ("silph_co_7f", 1)]


def test_story_people_stand_by_their_step_boxes(tmp_path):
    """Pewter's gym guide spoke from 50 cells away."""
    worlds = [w for w in os.environ.get("FIRERED_LAYER_WORLDS", "").split(os.pathsep) if w]
    if not worlds or not os.path.isdir(os.path.join(worlds[0], "zones")):
        pytest.skip("no built zones here")
    ours = str(tmp_path / "world")
    shutil.copytree(os.path.join(worlds[0], "zones"), os.path.join(ours, "zones"))
    open(os.path.join(ours, "index.json"), "w").close()
    lay.lay(ours, DATA, lambda w: None)
    maps = {m["id"]: m for m in read(os.path.join(DATA, "world.json"))["maps"]}
    with open(os.path.join(DATA, "field.json"), encoding="utf-8") as f:
        field = json.load(f)
    layers = {}
    for path in glob.glob(os.path.join(ours, "layers", "*.json")):
        top = read(path)
        for layer in [top] + top.get("also", []):
            layers.setdefault(layer["firered"], []).append(layer)
    steps = lambda a, b: abs(a[0] - b[0]) + abs(a[1] - b[1])
    far, seen = [], 0
    for place, person in BY_THEIR_BOX:
        scenes = walks.addressed(maps[place], field)
        at = next(tuple(n["at"]) for n in maps[place]["npcs"] if n["local_id"] == person)
        for layer in layers.get(place, []):
            ours_at = layer["cells"].get("npc:%d" % person)
            boxes = [tuple(c["at"]) for c in maps[place]["coords"] if "trigger:%d,%d" % tuple(c["at"]) in layer["cells"]]
            mine = [b for b in boxes if person in scenes.get(b, ())] or [b for b in boxes if steps(b, at) <= 4]
            if ours_at is None or not mine:
                continue
            seen += 1
            box = min(mine, key=lambda b: (steps(b, at), b))
            if steps(layer["cells"]["trigger:%d,%d" % box], ours_at) > steps(box, at) + 8:
                far.append((place, person))
    assert far == [] and (seen >= 7 or not layers), (far, seen)
