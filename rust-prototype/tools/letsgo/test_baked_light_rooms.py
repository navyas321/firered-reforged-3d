"""kitchen-stove-tops (BUG-76f6efa9): the rooms whose own things the floor-light rule threw out are named in a row, and with your own Let's Go files each
keeps a standing thing whose material bakes a floor light."""
import json
import os

import pytest

import import_letsgo_rooms as R

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.join(HERE, "..", "..")


def load(*at):
    with open(os.path.join(PROTO, *at), encoding="utf-8") as f:
        return json.load(f)


def areas():
    return load("..", "installer", "recipes", "letsgo_rooms", "things-a-baked-light-hid.json")["areas"]


def test_the_row_names_own_rooms_with_a_model():
    own = {r["map"] for r in load("rooms.json")["rooms"] if r.get("letsgo") and not r.get("rule")}
    assert len(areas()) == 24 and set(areas()) <= own


@pytest.mark.parametrize("room", areas())
def test_each_named_room_keeps_a_lit_thing_that_stands(room):
    romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
    if not os.path.isdir(os.path.join(romfs, "bin", "field", "model")):
        pytest.skip("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
    row = next(r for r in load("rooms.json")["rooms"] if r["map"] == room)
    mdl = R.Model(romfs, row["letsgo"])
    kinds = load("room-kinds.json")["kinds"]
    wanted = set().union(*(set(R.scoped(kinds.get(p["kind"], {}), room).get("letsgo") or ()) for p in load("room-plans.json")["rooms"][room]))
    kept = [bone for bone, e, words in R.own_things(mdl, wanted, [(2.0, 1.0)]) if "floorlight" in words and e[1][1] - e[1][0] > 0.1 * R.UNIT]
    assert kept, f"{room}: no lit thing kept"
