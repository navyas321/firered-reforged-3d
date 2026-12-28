"""The layers' faster ways give what the slow ones gave: the anchoring in worker processes, a walk over pads, the script's bytes read once, and the
ground's open distances held while a blocker's cells are tried."""
import os

import anchors
import close
import lines
import plan
import walks
from test_plan import firered, made_zone, put


def written(tmp_path, out, got):
    plan.write(got, str(tmp_path / out))
    folder = tmp_path / out / "layers"
    return {name: (folder / name).read_bytes() for name in sorted(os.listdir(folder))}


def test_places_anchored_in_workers_are_the_places_anchored_here(tmp_path, monkeypatch):
    for zone, name, come in (("made001", "made_town", "made_house"), ("made002", "made_house", "made_town")):
        put(tmp_path / "rows" / (zone + ".json"), {"zone": zone, "firered": name, "from": come, "rows": []})
    put(tmp_path / "lg" / "zones" / "made001.json", made_zone("made001", "made002", [2, 2]))
    put(tmp_path / "lg" / "zones" / "made002.json", made_zone("made002", "made001", [2, 2]))
    maps = {m["id"]: m for m in [firered("made_town", "made_house"), firered("made_house", "made_town")]}
    here = plan.run(str(tmp_path / "lg"), maps, str(tmp_path / "rows"))
    monkeypatch.setattr(plan, "SIDE_BY_SIDE", 0)
    monkeypatch.setenv("FR3D_IMPORT_WORKERS", "2")
    apart = plan.run(str(tmp_path / "lg"), maps, str(tmp_path / "rows"))
    assert written(tmp_path, "here", here) == written(tmp_path, "apart", apart) and written(tmp_path, "here", here)


def test_a_walk_takes_a_pad_from_its_first_cell():
    floor = {(0, 0), (1, 0), (5, 0), (6, 0)}
    assert close._walk(floor, {(0, 0)}, {(6, 0)}, (), [((1, 0), (5, 0))]) == {(0, 0), (1, 0), (5, 0), (6, 0)}
    assert close._walk(floor, {(0, 0)}, {(6, 0)}, (), [((5, 0), (1, 0))]) == set()


def test_the_script_s_bytes_are_those_of_the_field_asked():
    one, two = dict(bytes=[1, 2], handlers=["ScrCmd_end"]), dict(bytes=[3], handlers=["ScrCmd_nop"])
    assert walks._code(one) == (b"\x01\x02", ["end"]) and walks._code(two) == (b"\x03", ["nop"]) and walks._code(one) == (b"\x01\x02", ["end"])


def test_a_blocker_s_cell_parts_the_same_with_the_open_distances_held():
    walked = {(x, 0) for x in range(8)} | {(3, 1)}
    cells = {"a": (7, 0), "b": (1, 0)}
    held = anchors.distances(walked, (0, 0), None)
    assert lines._parted(walked, None, {(4, 0)}, (0, 0), cells) == lines._parted(walked, None, {(4, 0)}, (0, 0), cells, held) == {"a"}


def test_what_setup_hands_the_anchoring_workers_crosses_to_them(tmp_path, monkeypatch):
    """Setup's own rows' reading and a field's scripts (field.json) go to workers started afresh: nothing of them may be a function made inside
    another, and the step runs to its end with them."""
    import pickle

    import alias
    from test_plan import world
    from test_walks import FIELD
    pickle.dumps(alias.read(alias.ROWS))
    here = world(tmp_path / "a", field=FIELD, coords=[{"at": [1, 2], "type": "trigger", "script": "Made_EventScript_Trigger"}])
    monkeypatch.setattr(plan, "SIDE_BY_SIDE", 0)
    monkeypatch.setenv("FR3D_IMPORT_WORKERS", "2")
    apart = world(tmp_path / "b", field=FIELD, coords=[{"at": [1, 2], "type": "trigger", "script": "Made_EventScript_Trigger"}])
    assert written(tmp_path, "here", here) == written(tmp_path, "apart", apart)
