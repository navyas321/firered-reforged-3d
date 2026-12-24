"""What opens a gate, read from the map's on-load script (made-up script bytes)."""
import walks
from test_walks import build

NAMES_MORE = ("checkflag", "checktrainerflag", "addvar")


def test_a_gate_s_cells_are_open_by_the_on_load_script_s_condition():
    """A counter shut while a flag is unset, a door opened by a flag, a barrier shut until two trainers are beaten."""
    tile = lambda x, y, bit: ("setmetatile", (2, x), (2, y), (2, 0), (2, bit))
    field = build({
        "Made_OnLoad": [("checkflag", (2, 0x829)), ("call_if", (1, 0), (4, "Made_Hide")), ("checkflag", (2, 0x4B0)), ("call_if", (1, 1), (4, "Made_Door")),
                        ("setvar", (2, 0x4001), (2, 0)), ("checktrainerflag", (2, 7)), ("call_if", (1, 1), (4, "Made_Count")),
                        ("checktrainerflag", (2, 8)), ("call_if", (1, 1), (4, "Made_Count")),
                        ("compare_var_to_value", (2, 0x4001), (2, 2)), ("call_if", (1, 5), (4, "Made_Barrier")), ("end",)],
        "Made_Hide": [tile(1, 3, 1), ("return",)],
        "Made_Door": [("call", (4, "Made_DoorTiles")), ("return",)],
        "Made_DoorTiles": [tile(6, 5, 0), ("return",)],
        "Made_Count": [("addvar", (2, 0x4001), (2, 1)), ("return",)],
        "Made_Barrier": [tile(2, 2, 1), ("return",)],
    })
    got = walks.opened(field, "Made_OnLoad", {(1, 3), (2, 2)})
    assert got[(1, 3)] == {"flag": 0x829, "set": True}
    assert got[(6, 5)] == {"flag": 0x4B0, "set": True}
    assert got[(2, 2)] == {"trainers": [7, 8]}


def test_the_flag_that_stops_a_current_is_the_one_the_map_changes_its_layout_on():
    field = build({
        "Made_OnTransition": [("checkflag", (2, 0x2D2)), ("call_if", (1, 0), (4, "Made_Check")), ("checkflag", (2, 0x2D2)), ("call_if", (1, 1), (4, "Made_Stopped")), ("end",)],
        "Made_Check": [("setvar", (2, 0x4001), (2, 0)), ("return",)],
        "Made_Stopped": [("setmaplayoutindex", (2, 5)), ("return",)],
        "Other_OnTransition": [("end",)],
    })
    assert walks.stops(field, "Made_OnTransition") == 0x2D2
    assert walks.stops(field, "Other_OnTransition") is None and walks.stops(field, "None_OnTransition") is None
