"""The kind table's rows that were seen beside FireRed's own drawing: each (tileset, metatiles) keeps the kind of what FireRed draws there."""
import json
import os

import import_letsgo_rooms as R

PROTO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")

SEEN = [
    ("secondary/pokemon_center", "2a7 2af", "walked sofa"),
    ("secondary/lab", "2de 2e6 2e5 2e3 2eb 2e4", "walked sofa"),
    ("secondary/condominiums", "2cb 304 2d3", "walked sofa"),
    ("secondary/condominiums", "2cd 2cf 2d5 2d6 2d7 2dd 2de 2df", "table"),
    ("secondary/trainer_tower", "2ac 28d 2a1 2ad 2ce 2a2", "counter"),
    ("secondary/pokemon_center", "338 331", "counter"),
    ("secondary/pokemon_mansion", "2f8 2f9 2fa", "shutter"),
    ("secondary/safari_zone_building", "2f1", "bed"),
    ("secondary/lab", "304", "PC"),
    ("secondary/game_corner", "2fc", "PC"),
    ("secondary/museum", "2b0", "display case"),
    ("secondary/museum", "2df", "walked display case"),
    ("primary/building", "038 0bb 11b", "dresser"),
    ("secondary/burgled_house", "297", "dresser"),
    ("primary/building", "172 17a", "table"),
    ("secondary/pewter_gym", "2e3", "flower vase"),
    ("secondary/burgled_house", "2b0", "rubble"),
    ("secondary/ss_anne", "397", "crates"),
    ("secondary/ss_anne", "304", "wall"),
    ("secondary/restaurant_hotel", "29f", "walked blue stool"),
    ("secondary/silph_co", "3ef", "PC"),
    ("secondary/silph_co", "3f4", "desk"),
    ("secondary/vermilion_gym", "2b0", "floor mark"),
    ("secondary/game_corner", "2df", "machine"),
    ("secondary/game_corner", "2e7", "wall"),
    ("secondary/condominiums", "31c 32c 32d 324 352 353 354 355 351 323", "wall"),
    ("secondary/condominiums", "344 345 34c 34d", "window"),
    ("secondary/trainer_tower", "392 393 394 395 396 397 398 399 39a 39b 39c 39d 39e 39f", "button panel"),
    ("secondary/fuchsia_gym", "29f", "gym crest"),
    ("secondary/cerulean_gym", "294", "gym crest"),
    ("secondary/saffron_gym", "2a5", "gym crest"),
    ("secondary/island_harbor", "28d 2a5", "quay rail"),      # (the harbours' own rooms, D-1389)
    ("secondary/condominiums", "33c 33d 33e", "rail"),
    ("secondary/fan_club_daycare", "302 304 2ff 2f6 2f2 2fc 2f5", "rail"),
    ("secondary/department_store", "339 341 349 34a 352 35a 350 35d 358 351", "rail"),
]


def table():
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        return json.load(f)


def test_each_metatile_keeps_the_kind_of_what_firered_draws():
    kinds = {(r["tileset"], int(i, 16)): r["kind"] for r in table()["rows"] for i in r["ids"]}
    wrong = [(ts, i, kinds.get((ts, int(i, 16))), want) for ts, ids, want in SEEN for i in ids.split() if kinds.get((ts, int(i, 16))) != want]
    assert not wrong, wrong


def test_a_rail_is_made_low_and_along_its_cells(tmp_path):
    info = table()["kinds"]["rail"]
    assert (info["class"], info["made"], info["letsgo"]) == ("piece", "rail", []), info
    assert "rail" in R.MADE_KINDS and "rail" in R.APART_KINDS
    for w, d in ((4.0, 1.0), (1.0, 3.0)):
        R.MAKERS["rail"](str(tmp_path / ("rail%d.glb" % int(w))), w, d)


def test_the_pieces_that_were_another_thing_are_made_as_firereds():
    """pieces-another-thing: the rooms whose picked part read as another thing are made by rule, in FireRed's shape and colour."""
    import import_letsgo_rooms as R
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "rooms.json"), encoding="utf-8") as f:
        data = json.load(f)
    pins = [("CeladonCity_Condominiums_1F", "machine", "table_computer"), ("CeladonCity_Condominiums_2F", "machine", "table_computer"), ("SilphCo_3F", "machine", "console"), ("SilphCo_4F", "machine", "console"), ("SilphCo_5F", "machine", "console"), ("SilphCo_6F", "machine", "console"), ("SilphCo_9F", "machine", "console"), ("RocketHideout_B4F", "machine", "console"), ("SaffronCity_CopycatsHouse_2F", "machine", "game_box"), ("SilphCo_11F", "counter", "table"), ("PokemonMansion_1F", "shelf", "rack"), ("PokemonMansion_B1F", "shelf", "rack"), ("CeruleanCity_BikeShop", "shelf", "rack"), ("CeladonCity_DepartmentStore_3F", "display case", "console"), ("Route12_NorthEntrance_1F", "counter", "counter"), ("Route5_SouthEntrance", "counter", "counter"), ("Route6_NorthEntrance", "counter", "counter"), ("CeladonCity_Hotel", "counter", "counter"), ("CeruleanCity_BikeShop", "counter", "counter"), ("CinnabarIsland_PokemonLab_Entrance", "counter", "counter"), ("PewterCity_Museum_2F", "counter", "counter")]
    pins += [("PewterCity_Museum_1F", "notice", "plaque"), ("PewterCity_Museum_1F", "chair", "plinth")]  # BUG-c35956a7
    for name, kind, how in pins:
        assert R.made_how(data, name, kind) == how and how in R.MAKERS, (name, kind, how)
    assert R.made_how(data, "TrainerTower_Lobby", "statue") is None, "the Lobby takes a Pokemon statue"
    assert R.made_colour(data, "ViridianCity_PokemonCenter_2F", "counter")[0] > 0.6
