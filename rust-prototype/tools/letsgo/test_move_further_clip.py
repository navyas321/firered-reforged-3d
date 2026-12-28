"""PAYBACK's wind-up and a second blow after an attack are clips of the user's own, asked by an attack's number at another
frame than the attack step's (made_move.rs `again_clip`)."""
from moves import made


def held(*steps):
    move = {'steps': [dict(do=do, who=0, motion=motion, at=at) for do, motion, at in steps], 'unread': []}
    return made.lacks(move, {}, {})


def test_a_users_clip_at_another_frame_than_its_attack_is_played():
    assert held(('motion', 30, 1), ('attack_motion', 30, 42)) == []
    assert held(('attack_motion', 32, 56), ('motion', 30, 77)) == []


def test_one_at_the_attacks_own_frame_stays_held():
    assert held(('attack_motion', 31, 0), ('motion', 31, 0)) == ['step motion']
