"""center-stairs-look (decided 12-21): every Pokemon Center lays the SAME escalator-up piece, one look for one kind of building. Vermilion's and
Cerulean's Center had hand rows (RC-27, RC-28) that put Red's house's plain brown stairs piece there, with no rail, where the other sixteen Centers
take the stairs piece the importer finds for the kind (the Route 11 gatehouse's bm_stairs03). No row of rooms.json names a piece for a Center's
escalator, so none is a list of places."""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))


def rows():
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        return json.load(f)


def test_no_center_has_a_hand_row_for_its_escalator_piece():
    centers = {r["map"] for r in rows()["rooms"] if r.get("building") == "center"}
    assert "VermilionCity_PokemonCenter_1F" in centers and "CeruleanCity_PokemonCenter_1F" in centers
    by_hand = [(c["map"], c["at"]) for c in rows()["corrections"] if c["map"] in centers and "stairs" in str(c.get("piece", ""))]
    assert by_hand == [], by_hand
