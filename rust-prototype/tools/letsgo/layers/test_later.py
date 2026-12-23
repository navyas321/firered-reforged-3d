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
