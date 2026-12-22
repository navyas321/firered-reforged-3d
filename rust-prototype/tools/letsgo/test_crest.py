"""indoor-wall-details (BUG-6804e1f8): Pewter Gym's badge sign is round, as FireRed draws it, not a blank square panel; the Fighting Dojo's windows are round."""
import json
import os

import import_letsgo_rooms as R

with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "room-kinds.json"), encoding="utf-8") as f:
    TABLE = json.load(f)


def kind_of(tileset, mid):
    return next(r["kind"] for r in TABLE["rows"] if r["tileset"] == tileset and mid in r["ids"])


def test_the_gym_crest_is_a_round_badge(monkeypatch, tmp_path):
    made = []
    monkeypatch.setattr(R, "_made_parts", lambda out, parts: made.extend(parts))
    how = TABLE["kinds"]["gym crest"]["made"]
    R.MAKERS[how](str(tmp_path / "crest.glb"), 1.0, 1.0)
    assert made and all(shape[0] == "disc" for _, _, shapes in made for shape in shapes), made


def test_the_dojos_windows_are_round():
    assert kind_of("secondary/pewter_gym", "2c6") == kind_of("secondary/pewter_gym", "2ce") == "round window"
    assert TABLE["kinds"]["round window"]["made"] == "porthole"
