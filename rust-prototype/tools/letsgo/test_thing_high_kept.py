"""A thing's height is asked once a map (Saffron: the fill walked every triangle of every thing for every cell), and the answer is the same."""
import random

import area_rules


def thing(n):
    return dict(parts=[dict(tris=[('m', tuple((random.random(), random.uniform(-2, 5), random.random()) for _ in range(3))) for _ in range(n)])])


def test_the_kept_height_is_the_walked_one_at_every_scale():
    random.seed(1)
    things = [thing(random.randrange(0, 6)) for _ in range(60)]
    kept = {}
    for _ in range(3):
        for t in things:
            for k in (1.0, 0.75, 0.33):
                assert area_rules._thing_high(t, k, kept) == area_rules._thing_high(t, k)
    assert len(kept) == len(things)


def test_a_thing_already_asked_is_not_walked_again():
    random.seed(2)
    t, kept = thing(4), {}
    was = area_rules._thing_high(t, 1.0, kept)
    t['parts'] = None      # a second walk would stop here
    assert area_rules._thing_high(t, 1.0, kept) == was
