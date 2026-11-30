"""Tests for people_facts.py on made-up inputs. Run: python -I tools/test_people_facts.py"""
import json
import pathlib
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import people_facts as p

MODELS = '''pub(super) fn npc_key(graphics: &str) -> Option<&'static str> {
    Some(match graphics {
        "OBJ_EVENT_GFX_RIVAL" | "OBJ_EVENT_GFX_BLUE" => "blue",
        "OBJ_EVENT_GFX_YOUNGSTER" => "youngster",
        "OBJ_EVENT_GFX_PIDGEY" => "pidgey",
        _ => return None,
    })
}'''
TOOL = """PACKS = {
    'blue': 'tr0023_00_green', 'youngster': 'tr0027_00_shortpants',
}"""


def test_the_two_tables():
    assert p.npc_keys(MODELS) == {"OBJ_EVENT_GFX_RIVAL": "blue", "OBJ_EVENT_GFX_BLUE": "blue", "OBJ_EVENT_GFX_YOUNGSTER": "youngster", "OBJ_EVENT_GFX_PIDGEY": "pidgey"}
    assert p.packs(TOOL) == {"blue": "tr0023_00_green", "youngster": "tr0027_00_shortpants"}


def test_counts_leave_clones_out_and_the_stand_ins_are_listed():
    with tempfile.TemporaryDirectory() as d:
        root = pathlib.Path(d)
        objs = {"A": [{"graphics_id": "OBJ_EVENT_GFX_YOUNGSTER"}, {"graphics_id": "OBJ_EVENT_GFX_NURSE"}, {"type": "clone", "graphics_id": "OBJ_EVENT_GFX_NURSE"}],
                "B": [{"graphics_id": "OBJ_EVENT_GFX_YOUNGSTER"}, {"graphics_id": "OBJ_EVENT_GFX_PIDGEY"}]}
        for m, o in objs.items():
            (root / "data/maps" / m).mkdir(parents=True)
            (root / "data/maps" / m / "map.json").write_text(json.dumps({"object_events": o}), encoding="utf-8")
        by = p.people(root, ["A", "B", "C"])
        assert {k: sum(v.values()) for k, v in by.items()} == {"OBJ_EVENT_GFX_YOUNGSTER": 2, "OBJ_EVENT_GFX_NURSE": 1, "OBJ_EVENT_GFX_PIDGEY": 1}
        text = p.report(by, p.npc_keys(MODELS), p.packs(TOOL), "how")
        assert "| YOUNGSTER |  | 2 | 2 | youngster | tr0027_00_shortpants |" in text
        assert "| PIDGEY |  | 1 | 1 | pidgey | (not a trainer pack" in text
        assert "- NURSE (1) - the nurse: A" in text
        assert "drawn as the stand-in figure: 1 pictures, 1 objects" in text
    text = "X\nNAMES = {\n    'PalletTown': 'pallet', 'Route1': 'route1',\n}\n"
    assert p.names_in(text) == ["PalletTown", "Route1"]


if __name__ == "__main__":
    for name, f in list(globals().items()):
        if name.startswith("test_"):
            f()
            print("ok", name)
