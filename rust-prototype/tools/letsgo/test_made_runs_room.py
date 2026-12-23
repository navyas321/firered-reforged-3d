"""A made-up room whose only furniture is a kind made by rule, on runs of several sizes: the rooms step goes to its end. A kind of which every run is a made piece has no
plain file, so nobody asks for one (the Silph lobby's fountains stopped SilphCo_1F on the line)."""
import json
import os
import types

import pytest

import import_letsgo_rooms as R

PROTO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
NAME = "MadeUp_Lobby"


class NoModel:
    """Stands in for the room's Let's Go model: it has no part at all, so everything in the room is what the rules make."""
    folder, m = "r000", {"materials": []}

    def __init__(self, romfs, key):
        self.key = key

    def surface(self, what):
        return None


@pytest.mark.parametrize("kind, rule", (("fountain", ""), ("rail", ""), ("conveyor unit", ""), ("fountain", "lift")))
def test_a_room_of_made_runs_is_made_to_the_end(tmp_path, monkeypatch, kind, rule):
    monkeypatch.setattr(R, "Model", NoModel)
    monkeypatch.setattr(R, "textures_for", lambda romfs, folder, work: str(tmp_path))
    for none in ("ground_texture", "base_texture", "floor_texture", "water_texture"):
        monkeypatch.setattr(R, none, lambda *a, **k: (None, None))
    monkeypatch.setattr(R, "wall_texture", lambda *a, **k: (None, None, 0.0))
    monkeypatch.setattr(R, "pillar_records", lambda own: [])
    os.makedirs(tmp_path / "romfs" / "bin" / "field" / "model")
    os.makedirs(tmp_path / "out" / "rooms")
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        table = json.load(f)
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        rooms_data = json.load(f)
    plan = [{"kind": kind, "cells": [[1, 1], [2, 1], [3, 1]], "size": [3.0, 1.0], "side": "south"},
            {"kind": kind, "cells": [[5, 2]], "size": [1.0, 1.0], "side": "south"}]
    world = {"source": NAME, "tiles": ["XXXXXXX", "XXXXXXX", "XXXXXXX", "......."], "cells": [1000 if rule else 0] * 28, "behaviors": [0] * 28, "metatiles": [0] * 28,
             "tilesets": ["primary/building", "secondary/silph_co"], "warps": []}
    run = types.SimpleNamespace(romfs=str(tmp_path / "romfs"), proto=PROTO, rooms_data=rooms_data, plans={NAME: plan}, pinned={}, table=table, world={NAME: world},
                                work=str(tmp_path / "work"), dest=str(tmp_path / "out" / "rooms"), folders=[], cache={})
    made = R.make_rooms(run, [{"map": NAME, "building": "silph", "letsgo": "r000/room", "rule": rule}], log=lambda *_: None)["rooms"][NAME]
    if rule == "lift":
        assert made["floor"]["source"].startswith("FireRed") and "shell" not in made, made
    entry = made["pieces"][kind]
    assert [f["want"] for f in entry["fitted"]] == [[3.0, 1.0], [1.0, 1.0]]
    for f in entry["fitted"]:
        assert os.path.isfile(tmp_path / "out" / "rooms" / os.path.basename(f["path"]))
