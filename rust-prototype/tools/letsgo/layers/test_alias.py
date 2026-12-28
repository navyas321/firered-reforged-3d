"""The alias table and the rows files: one small file a zone."""
import json
import os

import pytest

import alias


def write(folder, zone, firered, from_, rows=()):
    with open(os.path.join(folder, zone + ".json"), "w", encoding="utf-8") as f:
        json.dump({"zone": zone, "firered": firered, "from": from_, "rows": list(rows)}, f)


def test_the_table_is_read_from_the_zones_files(tmp_path):
    write(tmp_path, "made001", "made_town", "made_house")
    write(tmp_path, "made002", "made_house", "made_town", [{"event": "npc:1", "cell": [1, 1]}])
    table = alias.read(str(tmp_path))
    assert table.zone_of == {"made_town": "made001", "made_house": "made002"}
    assert table.files["made002"]["rows"] == [{"event": "npc:1", "cell": [1, 1]}]
    assert alias.hand_rows(table) == 1


def test_a_place_named_twice_or_a_file_under_another_name_is_refused(tmp_path):
    write(tmp_path, "made001", "made_town", "made_house")
    write(tmp_path, "made002", "made_town", "made_house")
    with pytest.raises(ValueError, match="made_town"):
        alias.read(str(tmp_path))
    os.remove(os.path.join(tmp_path, "made002.json"))
    os.rename(os.path.join(tmp_path, "made001.json"), os.path.join(tmp_path, "made009.json"))
    with pytest.raises(ValueError, match="made009"):
        alias.read(str(tmp_path))


def test_wave_0s_table_is_six_places():
    table = alias.read(alias.ROWS)
    six = ["bedroom", "home", "lab", "pallet", "rival_home", "route1"]
    assert all(table.files[table.zone_of[name]]["from"] in table.zone_of for name in six), "wave 0's six say where they are entered from"
    assert len(table.zone_of) == 225, "every place the rule decides (make_rows.py), the Safari gate house, GO Park building by D-1507 and the Celadon Mansion roof (t007r0104, by its three ways); not Route 16's gate house nor its upper floor, made of FireRed's cells as added places"


def test_wave_0s_hand_rows_are_the_labs_and_under_the_stop_point():
    table = alias.read(alias.ROWS)
    lab = table.files["t001r0301"]["rows"]
    assert [r["event"] for r in lab if "event" in r] == ["npc:5", "npc:6", "npc:7", "npc:9", "npc:10"], "the three balls at the table, the two POKeDEXes on the desk (D-1528)"
    assert [r["walk"] for r in lab if "walk" in r] == ["PalletTown_ProfessorOaksLab_Movement_OakEnter"]
    # The design's stop point is for wave 0's six places; waves 2 and 3 have their own rows, counted per wave.
    six = ["bedroom", "home", "lab", "pallet", "rival_home", "route1"]
    assert sum(len(table.files[table.zone_of[name]]["rows"]) for name in six) == 7 <= 10          # the lab's opened cell is the seventh


def test_route_11_is_cut_in_two_by_lets_gos_gate():
    """D-1577: Let's Go's own passage from Route 11 to Route 12 goes through the gate: its east door comes out on road011_2, which joins road012."""
    table = alias.read(alias.ROWS)
    assert table.zones_of["route11"] == ["road011_1", "road011_2"]
    assert all(table.files[zone].get("cut") for zone in table.zones_of["route11"])


def test_route_12s_tm_ball_lies_on_lets_gos_own_item_spot():
    """The spot is on a rock in the sea, no floor under it, so the match dropped it and gave the ball the next item spot, 80 cells south,
    the far side of the Snorlax. It is picked up from the water beside it."""
    rows = alias.read(alias.ROWS).files["road012"]["rows"]
    assert {"event": "npc:10", "cell": [18, 37]} in rows


def test_route_10s_pocket_behind_the_power_plant_is_walked_into():
    """(Changed: a ledge was asked here, as FireRed drops south from the plant's back door. The back door leads to the front here, so the
    ledge shut the pocket, and the MAX ETHER hidden in it, for good: the corridor is its only way in.)"""
    rows = alias.read(alias.ROWS).files["road010_2"]["rows"]
    assert not [row for row in rows if "ledge" in row]


def test_silph_7fs_rival_stands_a_step_from_the_line_he_walks_up_to():
    """FireRed has him two cells below the step line, on the player's side of the shutter; laid seven off, his one step up went into a wall."""
    rows = alias.read(alias.ROWS).files["t011r0407"]["rows"]
    assert {"event": "npc:1", "cell": [6, 8]} in rows
    assert {"event": "npc:2", "cell": [4, 9]} in rows  # the LAPRAS giver, two left of him as in FireRed, not behind the shutter


def test_no_place_of_the_table_is_cut_off_from_it():
    """A place whose every way leads out of the table (to places made of FireRed's cells) is never laid, so it has no layer and a door
    to it finds no zone: Route 16's gate upstairs, once its ground floor left the rows. Such a place is made of FireRed's cells too."""
    table = alias.read(alias.ROWS)
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "data", "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    ways = lambda p: [w["map"] for w in p.get("warps", [])] + [c["map"] for c in p.get("connections", [])]
    cut = [name for name, zones in table.zones_of.items()
           if ways(maps[name]) and not any(w in table.zone_of for w in ways(maps[name])) and not any(table.files[z].get("from") for z in zones)]
    assert cut == []


def test_the_pieces_one_walked_through_are_shut():
    """The Museum's case (but the cell the journal is read from), Cinnabar Lab's counter, the deck's piece, the Gym's greenery, the Mansion's shelf."""
    shut = lambda z: {tuple(c) for r in alias.read().files[z]["rows"] if "block" in r for c in r["block"]}
    assert {(20, 4), (20, 5), (21, 5)} <= shut("t003r0101") and (21, 4) not in shut("t003r0101")
    assert {(12, 12), (13, 12), (12, 15)} <= shut("t009r0101") and (13, 4) in shut("t006r0306")
    assert {(39, 13), (6, 17), (39, 20), (12, 22), (19, 27), (19, 28), (41, 8), (41, 9), (41, 24), (41, 25)} <= shut("t007gym01") and (6, 4) in shut("t009r0203")
