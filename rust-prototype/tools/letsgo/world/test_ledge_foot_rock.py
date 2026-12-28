"""A shut cell at the foot of a ledge's face takes no rock: the face over it is what is seen there (five_isle_meadow (17, 22))."""
import made_ground
import make_zone


class Pieces:
    made, low = {('dress', 'town'): (dict(wall='tree', edges=dict(b=dict(model='hedge', length=1, top=0))), set())}, {}

    def boulder(self, zone, which, skin=None, small=False):
        return 'pieces/boulder.glb', set(), 1, True

    def piece(self, *a, **k):
        return None


def stood(high):
    """A shut tree cell, a shut rock cell beside it, a walk: the tree cell's ground `high`, the rest at 31."""
    # (the far end of the rock run walks higher, so that the run takes its walk's height and is no lid of its own)
    zone = dict(zone='z', kind='route', cells=['##.'] * 3, walls=['tr '] * 3, heights=[[high, 31, 31], [31, 31, 31], [31, 31, 81]])
    made, _ = make_zone.made_blocked([dict(cell=[1, 0], what='wall')], zone, Pieces(), lambda line: None)
    return [p['model'] for p in made]


def test_no_rock_stands_under_a_higher_grounds_face():
    assert stood(81) == []


def test_rock_level_with_all_beside_it_still_takes_one():
    assert stood(31) == ['pieces/boulder.glb']


def test_the_face_over_fire_reds_cliff_cell_is_brown_and_over_any_other_ground_green():
    for letter, worn in (('r', 'course_bare'), (' ', 'course_grass')):
        zone = dict(zone='z', kind='route', cells=['#..', '#..'], walls=['t%s ' % letter] * 2, heights=[[81, 31, 31]] * 2)
        faces = made_ground.faces(zone, {'r': 1.0}, lambda role: 'bare' if role == 'rock' else 'grass')
        courses = {role for role in faces if role.startswith('course_')}
        assert courses == {worn}, (letter, courses)
