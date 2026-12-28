"""A Let's Go child emitter that takes its parent's colour wears it in place of its own (moves/lg_particles.py, `takes_colour`):
from made-up records, nothing is from a game."""
from moves import lg_particles


def test_a_child_that_takes_its_parents_colour_is_not_darkened_by_its_own():
    """ROCK THROW's chunks (BUG-5e1a7be9): their own tan times the boulder's tan was drawn nearly black."""
    parent = {'colour': [[0.0, 0.4, 0.2, 0.1]], 'alpha': [[0.0, 1.0]]}
    child = {'colour': [[0.0, 0.2, 0.1, 0.05]], 'colour_2': [[0.0, 0.1, 0.05, 0.01]],
             'born_of': {'emitter': 0, 'at': 1.0, 'inherit': ['rotation', 'colour', 'size']}}
    lg_particles.takes_colour(child, parent)
    assert child['colour'] == [[0.0, 0.4, 0.2, 0.1]]
    assert child['colour_2'] == [[0.0, 0.1, 0.05, 0.01]]
    assert child['born_of']['inherit'] == ['rotation', 'size']


def test_the_colour_taken_is_the_parents_at_the_birth_with_its_alpha():
    parent = {'colour': [[0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 1.0, 0.0]], 'alpha': [[0.0, 1.0], [1.0, 0.0]], 'bright': 2.0}
    child = {'alpha': [[0.0, 1.0], [1.0, 0.5]], 'born_of': {'emitter': 0, 'at': 0.5, 'inherit': ['colour']}}
    lg_particles.takes_colour(child, parent)
    assert child['colour'] == [[0.0, 1.0, 1.0, 0.0]]
    assert child['alpha'] == [[0.0, 0.5], [1.0, 0.25]]


def test_a_child_that_takes_no_colour_keeps_its_own():
    child = {'colour': [[0.0, 0.2, 0.1, 0.05]], 'born_of': {'emitter': 0, 'at': 1.0, 'inherit': ['rotation']}}
    lg_particles.takes_colour(child, {'colour': [[0.0, 0.4, 0.2, 0.1]]})
    assert child['colour'] == [[0.0, 0.2, 0.1, 0.05]]
