"""Pieces that were seen beside FireRed's own drawing and were not the same thing: each is made by rule or takes the right part, by the rooms table."""
import json
import os

import import_letsgo_rooms as R

PROTO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")


def rooms():
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        return json.load(f)


def test_the_wrong_picks_are_made_by_rule():
    data = rooms()
    for name, kind, how in (("OneIsland_PokemonCenter_1F", "network machine", "network"), ("SilphCo_8F", "machine", "machine"),
                            ("CeladonCity_DepartmentStore_5F", "counter", "counter"), ("CeladonCity_GameCorner", "shelf", "shelf"),
                            ("CeladonCity_GameCorner", "machine", "machine")):
        assert R.made_how(data, name, kind) == how, (name, kind)
        assert how in R.MAKERS


def test_celadon_gyms_statue_is_a_statue_and_not_a_bare_plinth():
    row = [c for c in rooms()["corrections"] if c["map"] == "CeladonCity_Gym" and c.get("piece", "").endswith("statue_set#lumps0")]
    assert len(row) == 1 and row[0]["over_pin"], row


def test_the_network_machine_is_tall(tmp_path):
    size, _ = R.MAKERS["network"](str(tmp_path / "network.glb"), 7.0, 5.0)
    assert size[1] > 2.0 and size[0] > 6.0, size
