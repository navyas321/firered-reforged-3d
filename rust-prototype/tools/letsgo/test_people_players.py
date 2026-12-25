"""2.0.0: the two players. The table names a second one, the girl (Let's Go's Green), and the people's step makes her model with the girl
player's riding motions; the boy's row is as it was."""
import json

import import_letsgo_trainers as trainers


def _table():
    with open(trainers.TABLE, encoding="utf8") as f:
        return json.load(f)


def test_the_people_step_makes_both_players():
    table = _table()
    made = trainers.wanted(table)
    assert made["red"]["pack"] == "tr0022_00_red"
    assert made["green"]["pack"] == "tr0089_00_blue", "the girl player's model"


def test_each_player_is_given_the_motions_of_its_own_riding_pack():
    table = _table()
    assert trainers.player_row(table, "red") == table["player"]
    her = trainers.player_row(table, "green")
    assert (her["key"], her["rider"]) == ("green", "tr0002_00_heroine")
    assert her["optional"], "a fault in her riding motions never stops the whole people's step"
    assert trainers.player_row(table, "tr0023_00_green") == table["player"], "the rival is no player"
    assert trainers.player_row({"player": table["player"]}, "green") == table["player"], "a table with no girl"


def test_one_who_only_sits_in_the_stands_is_made_too():
    made = trainers.wanted(_table())
    assert made["tr0059_00_youngm"]["pack"] == "tr0059_00_youngm"


def test_a_person_with_no_chair_clip_borrows_from_the_nearest_skeleton():
    bones = lambda *names: [{'name': n} for n in names]
    own = bones('Waist', 'Hips', 'LArm', 'RArm', 'Head', 'HairSkin', 'loc_x')
    donors = {'far': bones('Waist', 'Hips', 'Wing'), 'near': bones('Waist', 'Hips', 'LArm', 'RArm', 'Head', 'Tail'),
              'exact': bones('Waist', 'Hips', 'LArm', 'RArm', 'Head')}
    assert trainers.seat_donor(own, donors) == 'exact'
    del donors['exact']
    assert trainers.seat_donor(own, donors) == 'near'
    assert trainers.seat_donor(own, {'far': donors['far']}) is None
    assert trainers.seat_donor(own, {}) is None
