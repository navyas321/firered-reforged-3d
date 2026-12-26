"""Let's Go's own switch plates in a zone's model: the switch is the plate, and no square of ours is made on it."""
from world import plates


def test_the_cells_the_plates_lie_in_are_read_from_the_models_triangles():
    at = lambda x, z: [(x + 0.2, 0, z + 0.2), (x + 0.8, 0, z + 0.2), (x + 0.5, 0, z + 0.8)]
    triangles = [("switch01_r023d01", at(5, 32)), ("switch01_r023d01", at(17, 33)), ("floor01", at(1, 1))]
    assert plates.cells(triangles) == [[5, 32], [17, 33]]


def test_no_switch_of_ours_is_made_on_a_plate():
    asked = [("act", {"cell": [5, 32], "behavior": 0x20}), ("act", {"cell": [21, 25], "behavior": 0x20}), ("act", {"cell": [5, 32], "behavior": 0x66})]
    assert plates.unmade(asked, {(5, 32)}) == asked[1:]


def test_a_room_with_its_collision_alone_holds_no_plate(tmp_path):
    assert plates.of_zone(str(tmp_path), {"room": "a/room_of_no_model"}, [0, 0]) == []


def test_the_pass_after_the_reading_writes_each_zone_s_plates(tmp_path, monkeypatch):
    import json
    (tmp_path / "zones").mkdir()
    for name, origin in (("a", [1, 0]), ("b", [0, 0])):
        (tmp_path / "zones" / (name + ".json")).write_text(json.dumps({"zone": name, "origin": origin, "source": {}}), encoding="utf-8")
    monkeypatch.setattr(plates, "of_zone", lambda romfs, where, origin: [[5, 32]] if origin[0] else [])
    plates.write("romfs", str(tmp_path))
    read = lambda n: json.loads((tmp_path / "zones" / (n + ".json")).read_text(encoding="utf-8"))
    assert read("a")["plates"] == [[5, 32]] and "plates" not in read("b")


def test_an_update_s_world_holds_our_own_zones_and_the_pass_leaves_them(tmp_path, monkeypatch):
    import json
    (tmp_path / "zones").mkdir()
    zones = {"read": {"zone": "read", "origin": [1, 0], "source": {}}, "ours": {"zone": "ours", "kind": "cave"}}
    for name, zone in zones.items():
        (tmp_path / "zones" / (name + ".json")).write_text(json.dumps(zone), encoding="utf-8")
    monkeypatch.setattr(plates, "of_zone", lambda romfs, where, origin: [[5, 32]])
    plates.write("romfs", str(tmp_path))
    read = lambda n: json.loads((tmp_path / "zones" / (n + ".json")).read_text(encoding="utf-8"))
    assert read("read")["plates"] == [[5, 32]] and read("ours") == zones["ours"]
