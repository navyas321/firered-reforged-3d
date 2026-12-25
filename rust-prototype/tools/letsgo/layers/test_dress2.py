"""The second dress by rule: the family of the place's name; the places here are made up."""
import dress2
from added import make
from test_added import PLACE


def test_a_place_of_a_family_is_given_its_set_and_the_others_none():
    assert dress2.of({"id": "lost_cave_room9"}) == {"set": "turnback", "grade": "B"}
    assert dress2.of({"id": "tanoby_ruins_made_chamber"}) is None      # D-1760: the chambers are the Pokemon Tower's stone, floor and walls
    assert dress2.of({"id": "trainer_tower_8f"}) == {"set": "battle_tower", "grade": "B"}
    assert [dress2.of({"id": n}) for n in ("trainer_tower_roof", "trainer_tower_elevator", "navel_rock_1f", "made_house")] == [None] * 4


def test_the_ice_caves_grade_says_which_part_it_is_for():
    assert dress2.of({"id": "icefall_cave_made"}) == {"set": "icefall", "grade": "B slide, C rest"}


def test_the_layer_says_it_and_the_zone_does_not():
    tower = dict(PLACE, id="trainer_tower_1f")
    zone = make.zone(tower, {"floor": "f", "light": "l"})
    assert make.layer(tower, zone)["dress2"] == {"set": "battle_tower", "grade": "B"} and "dress2" not in zone
    assert "dress2" not in make.layer(PLACE, make.zone(PLACE, {"floor": "f", "light": "l"}))
