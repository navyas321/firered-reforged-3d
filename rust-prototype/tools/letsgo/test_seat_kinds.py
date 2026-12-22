"""work/seat-kinds: every metatile whose picture is furniture has its kind in room-kinds.json, no rug or floor has one, nothing is named twice.
usage: python -m pytest test_seat_kinds.py"""
import json
import os

PROTO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
# (tileset folder -> metatiles) read from FireRed's pictures of all 252 rooms: furniture, or a part of it.
CENSUS = {
    "primary/building": "0c6 0c7 126 127 167 16f 173 047 057 08c 0f5 0f6 155 156 0d2 132 102 12e 240 241 038 03e 03f 0bb 0bc 0bd 11b 11c 11d 182 03b 03c 0be 11e 14d 14e 03d 0ba 11a 039 03a 0e8 0e9 148 149",
    "secondary/restaurant_hotel": "2c9 2cd 2ce 2e5 2e6 281 29f 2b0 2b8 2c0",
    "secondary/ss_anne": "303 334 33c 30c 30b 384 38c",
    "secondary/condominiums": "2b4 2c8 2c9 340 341 342 343",
    "secondary/generic_building_1": "282 290 297 28b 28d",
    "secondary/generic_building_2": "2e6 2e7 2c8 2c9 2e8 2e9 2ef 32e 331",
    "secondary/pokemon_center": "2f5 2fd 294 300 340 2cd 2ce 295 2f6 36b 36f",
    "secondary/department_store": "334 335 2be 2bf 31b 30b 30c",
    "secondary/fan_club_daycare": "307 309 322 2b0 2b1 2d1 2d2 2a8 2a9 328 329 2f0 2cf 2e7",
    "secondary/school": "288 281 282 290",
    "secondary/bike_shop": "283 294 28c",
    "secondary/burgled_house": "29a 29b 2a2 2a3 297",
    "secondary/museum": "295 29d 2df 2dc 2ae 2ca 296 2b5 2c6 2f8",
    "secondary/lab": "2ca 2d2 2cb 2d8 2f8 30c 310 2b0 2b1 2b2 293 294 2df 2b5 2b6 323 327 328 329 32a 32e 30b",
    "secondary/game_corner": "2aa 2ab 2b2 2b3 2ba 2bb 30f 317 2d5 2e9 2ea 2ca 2cb 2da 304 2a8 2a9 2d8 2d9 2de",
    "secondary/silph_co": "2e3 2e4 312 31a 386 345 34a 300 301 34d 34e 30d 30e 30f 37e 383 384 3f7",
    "secondary/safari_zone_building": "291 2a0 2c2 2df 2e3 2e8 2e9 2b2",
    "secondary/pokemon_mansion": "35b",
    "secondary/sea_cottage": "29b 2a8",
    "secondary/trainer_tower": "2d5 2d6 2cd 2cf",
    "secondary/pewter_gym": "2af",
    "secondary/cerulean_gym": "2d0 2d1",
    "secondary/vermilion_gym": "2b9 2b0",
    "secondary/celadon_gym": "2b8 2b3 2b6 2b7",
    "secondary/fuchsia_gym": "288",
    "secondary/saffron_gym": "296",
    "secondary/cinnabar_gym": "2af 2b4",
    "secondary/viridian_gym": "2a1",
}


def table():
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        return json.load(f)


def keys(entries):
    return [(e["tileset"], i) for e in entries for i in e["ids"]]


def test_every_metatile_of_the_census_has_its_kind_or_stands_as_unsettled():
    t = table()
    named = {(r["tileset"], i): r["kind"] for r in t["rows"] for i in r["ids"]}
    unsettled = set(keys(t["unsettled"]))
    missing = [(ts, i) for ts, ids in CENSUS.items() for i in ids.split() if (ts, i) not in named and (ts, i) not in unsettled]
    assert not missing, (len(missing), missing[:20])
    assert not sorted(unsettled & set(named)), "an unsettled metatile keeps no kind"


def test_no_census_metatile_is_a_rug_or_floor_and_every_kind_is_known():
    t = table()
    census = {(ts, i) for ts, ids in CENSUS.items() for i in ids.split()}
    wrong = [(r["tileset"], i, r["kind"]) for r in t["rows"] for i in r["ids"] if (r["tileset"], i) in census and r["kind"] in ("rug", "floor")]
    assert not wrong, wrong
    assert not {r["kind"] for r in t["rows"]} - set(t["kinds"])


def test_nothing_is_named_twice():
    t = table()
    rows = keys(t["rows"])
    assert len(rows) == len(set(rows)), sorted({k for k in rows if rows.count(k) > 1})
    things = [(x["tileset"], i) for x in t["things"] for row in x["ids"] for i in row]
    assert len(things) == len(set(things)), "a metatile in two things"
    parts = keys(t["parts"])
    assert len(parts) == len(set(parts)) and not set(parts) & set(things), "a part is in no thing that gets a piece of its own"


def test_each_thing_is_of_one_kind_and_the_kitchen_box_is_no_chair():
    t = table()
    named = {(r["tileset"], i): r["kind"] for r in t["rows"] for i in r["ids"]}
    for x in t["things"]:
        kinds = {named[(x["tileset"], i)] for row in x["ids"] for i in row}
        assert len({k.split(" ")[0] for k in kinds}) == 1, (x, kinds)
    assert named[("secondary/ss_anne", "304")] == "wall"      # seen beside FireRed's drawing: the back wall over the Captain's chair


def test_a_walked_seat_kind_says_which_lets_go_piece_to_take():
    kinds = table()["kinds"]
    for k in ("armchair", "settee", "lounger head", "lounger foot", "stool", "seat", "floor console", "floor bicycle"):
        assert kinds[k]["class"] == "cushion" and kinds[k]["letsgo"], k
