"""A gate that a switch shuts is as shut as one that stands at rest: nothing is laid on a cell some switch state shuts."""
import gates


def test_nothing_is_laid_on_a_cell_a_gate_shuts_in_either_switch_state():
    zone = {"cells": ["........", "........"]}
    layer = {"cells": {"warp:0,0": [0, 0], "npc:1": [3, 0], "hidden:9,9": [5, 1]},
             "gates": [{"cells": [[3, 0], [3, 1]], "shut": True, "opens": [{"flag": 620, "set": True}]},
                       {"cells": [[5, 0], [5, 1]], "shut": False, "opens": [{"flag": 620, "set": False}]}]}
    place = {"npcs": [{"local_id": 1, "at": [20, 20]}], "hidden_items": [{"at": [9, 9]}]}
    assert sorted(i for i, _, _ in gates.off_gates(layer, place, zone)) == ["hidden:9,9", "npc:1"]
    shut = {tuple(c) for g in layer["gates"] for c in g["cells"]}
    assert not [i for i in ("npc:1", "hidden:9,9") if tuple(layer["cells"][i]) in shut]
