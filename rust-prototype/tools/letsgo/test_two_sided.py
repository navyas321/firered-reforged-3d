"""lab-shelf-and-picture (BUG-40e0ebd7): Let's Go's bookcase is blank behind; one standing free in a room is seen from there."""
import json
import struct

import import_letsgo_rooms as rooms


def write(path, pos, nor, idx):
    blob = b"".join(struct.pack("<3f", *p) for p in pos + nor) + struct.pack("<%dH" % len(idx), *idx)
    n = 12 * len(pos)
    head = json.dumps({"asset": {"version": "2.0"}, "buffers": [{"byteLength": len(blob)}],
                       "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": n}, {"buffer": 0, "byteOffset": n, "byteLength": n}, {"buffer": 0, "byteOffset": 2 * n, "byteLength": 2 * len(idx)}],
                       "accessors": [{"bufferView": 0, "componentType": 5126, "count": len(pos), "type": "VEC3"}, {"bufferView": 1, "componentType": 5126, "count": len(nor), "type": "VEC3"},
                                     {"bufferView": 2, "componentType": 5123, "count": len(idx), "type": "SCALAR"}],
                       "materials": [{"name": "front"}], "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1}, "indices": 2, "material": 0}]}]}).encode()
    head += b" " * (-len(head) % 4)
    blob += b"\0" * (-len(blob) % 4)
    path.write_bytes(struct.pack("<3I", 0x46546C67, 2, 28 + len(head) + len(blob)) + struct.pack("<2I", len(head), 0x4E4F534A) + head + struct.pack("<2I", len(blob), 0x004E4942) + blob)


def read(path):
    raw = path.read_bytes()
    n = struct.unpack_from("<I", raw, 12)[0]
    j, blob = json.loads(raw[20:20 + n]), raw[28 + n:]

    def vec(i):
        a = j["accessors"][i]
        at = j["bufferViews"][a["bufferView"]]["byteOffset"]
        return [struct.unpack_from("<3f", blob, at + 12 * k) for k in range(a["count"])]

    return [(p["material"], vec(p["attributes"]["POSITION"]), vec(p["attributes"]["NORMAL"])) for p in j["meshes"][0]["primitives"]]


def test_a_free_case_has_a_front_on_each_face(tmp_path):
    path = tmp_path / "case.glb"
    # one triangle on the front face (+z) of a case 4 wide and 0.6 deep, one vertex at the back to give the box its depth
    write(path, [(-2.0, 0.0, 0.3), (1.0, 0.0, 0.3), (-2.0, 1.0, -0.3)], [(0.0, 0.0, 1.0)] * 3, [0, 1, 2])
    rooms.two_sided(str(path))
    (m0, front, up), (m1, back, down) = read(path)
    assert m0 == m1 == 0
    assert [round(v, 4) for p in front for v in p] == [-2.0, 0.0, 0.3, 1.0, 0.0, 0.3, -2.0, 1.0, 0.0]
    assert [round(v, 4) for p in back for v in p] == [1.0, 0.0, -0.3, -2.0, 0.0, -0.3, 1.0, 1.0, 0.0]
    assert up[0] == (0.0, 0.0, 1.0) and down[0] == (0.0, 0.0, -1.0)


def test_only_a_case_walked_behind_is_seen_from_behind():
    laid = [{"kind": "bookshelf", "cells": [[0, 8], [1, 8]]}, {"kind": "desk", "cells": [[5, 5]]}]
    assert rooms.seen_from_behind(laid, "bookshelf", {(0, 8), (1, 8)})
    assert rooms.seen_from_behind(laid, "bookshelf", {(0, 7), (0, 8), (1, 8)}), "one cell walked behind shows the back"
    assert not rooms.seen_from_behind(laid, "bookshelf", {(0, 7), (1, 7), (0, 8), (1, 8)})
    assert not rooms.seen_from_behind(laid, "shelf", set())
