"""The ground under a flight's first and last step is the walk's own: lawn under a stair between sand and sand showed as a green line at its foot
(BUG-5e1a7bd1, Mt. Ember)."""
import made_ground

KINDS = {'r': 'rock', 's': 'sand', 'x': 'stairs', 'g': 'grass'}


def zone(head, foot):
    return dict(kind='route', cells=['#.#', '#.#', '#.#', '#.#'], floor=[' %s ' % head, ' x ', ' x ', ' %s ' % foot], floor_kinds=KINDS,
                walls=['r r'] * 4, heights=[[200] * 3, [200] * 3, [100] * 3, [100] * 3])


def roles(z, x=1):
    half = made_ground.surface(z, {})
    return [half[2 * x, j][1] for j in range(2, 6)]      # the flight's two cells, north to south


def test_a_flight_between_two_walks_of_rock_lies_on_rock():
    assert roles(zone('r', 'r')) == ['rock'] * 4


def test_each_end_of_a_flight_wears_the_ground_of_its_own_walk():
    assert roles(zone('g', 's')) == ['grass', 'sand', 'grass', 'sand']


def test_a_flight_that_ends_on_a_dirt_path_or_on_planks_wears_them_at_that_end():
    for letter in 'pk':
        z = zone('g', letter)
        z['floor_kinds'] = dict(KINDS, p='path', k='plank')
        assert roles(z) == ['grass', {'p': 'path', 'k': 'plank'}[letter]] * 2


def test_a_flight_on_the_lawn_stays_on_the_lawn():
    assert roles(zone('g', 'g')) == ['grass'] * 4
