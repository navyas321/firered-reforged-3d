"""Let's Go's own switch plates in a zone's model: the switch is the plate, and no square of ours is made on it."""
import json
import struct

from world import plates


def glb(corners):
    blob = b"".join(struct.pack("<3f", *c) for c in corners)
    j = {"asset": {"version": "2.0"}, "nodes": [{"mesh": 0}], "materials": [{"name": "switch01_r023d01", "extras": {"shader": "FieldObjectShader"}}],
         "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "material": 0}]}], "buffers": [{"byteLength": len(blob)}],
         "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": len(blob)}],
         "accessors": [{"bufferView": 0, "componentType": 5126, "count": len(corners), "type": "VEC3"}]}
    text = json.dumps(j).encode()
    text += b" " * (-len(text) % 4)
    return struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob


def test_the_cells_the_plates_lie_in_are_read_from_the_model():
    data = glb([(5.2, 0, 32.2), (5.8, 0, 32.2), (5.5, 0, 32.8), (17.2, 0, 33.2), (17.8, 0, 33.2), (17.5, 0, 33.8)])
    assert plates.cells(data) == {(5, 32), (17, 33)}


def test_a_model_that_is_no_glb_holds_no_plate(tmp_path):
    (tmp_path / "models").mkdir()
    (tmp_path / "models" / "z.glb").write_bytes(b"model of z")
    assert plates.of(str(tmp_path), "z") == set()


def test_no_switch_of_ours_is_made_on_a_plate():
    asked = [("act", {"cell": [5, 32], "behavior": 0x20}), ("act", {"cell": [21, 25], "behavior": 0x20}), ("act", {"cell": [5, 32], "behavior": 0x66})]
    assert plates.unmade(asked, {(5, 32)}) == asked[1:]
