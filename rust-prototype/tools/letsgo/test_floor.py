"""D-318: no one stands in the floor. The game stands every model's origin on the ground (floor_check.py says
how); the people's import stands a person's or a thing's usual lowest point in its standing clip on that origin
(char2glb.convert(stand=True)). The checks over the import need an import of your own Let's Go files in
rust-prototype/assets (import_letsgo_trainers.py, import_letsgo_pokemon.py) and are skipped without one.
Run: python -m pytest tools/letsgo/test_floor.py (or run the file)."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import char2glb, floor_check

ASSETS = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), 'assets')
OFF_M = 0.03


def imported():
    path = os.path.join(ASSETS, 'models', 'slice-models.json')
    if not os.path.exists(path):
        return None
    return floor_check.check(ASSETS)


def skip(why):
    try:
        import pytest
        pytest.skip(why)
    except ImportError:
        print('skipped:', why)


def test_the_usual_lowest_point_of_a_thing_without_a_clip_is_its_lowest_vertex():
    pos = np.array([[0.0, -4.2, 0.0], [0.0, 4.2, 0.0], [1.0, 0.0, 0.0]])
    assert char2glb.usual_lowest([(pos, {0: pos.tolist()})], [], [], [], [], None) == -4.2


def test_a_pokemon_is_never_stood_by_the_people_rule():
    # MR-8: the Pokemon import passes size_rule, under which the people's rule does not run.
    import inspect
    src = inspect.getsource(char2glb.convert)
    assert 'if stand and not (target_height or size_rule):' in src
    import import_letsgo_pokemon
    assert 'stand=' not in inspect.getsource(import_letsgo_pokemon)


def off(res, kinds):
    bad = []
    for key, r in sorted(res.items()):
        if r['kind'] not in kinds:
            continue
        for clip, (usual, deepest) in r['clips'].items():
            if deepest < -OFF_M or (r['kind'] != 'pokemon' and abs(usual) > OFF_M):
                bad.append('%s %s: usual %+.3f, deepest %+.3f' % (key, clip, usual, deepest))
    return bad


def test_every_person_thing_and_kit_piece_stands_on_the_floor():
    res = imported()
    if not res or not any(r['kind'] != 'pokemon' for r in res.values()):
        return skip('no people imported in rust-prototype/assets')
    bad = off(res, ('person', 'object', 'kit'))
    assert not bad, 'off the floor by more than %d cm:\n' % (OFF_M * 100) + '\n'.join(bad)


def test_no_pokemon_goes_into_the_floor():
    """A flyer or a floater stands where its own clips hold it (above the floor is allowed); no part of any Pokemon may
    go under the floor at any moment of its world idle, walk, run or battle idle."""
    res = imported()
    if not res or not any(r['kind'] == 'pokemon' for r in res.values()):
        return skip('no Pokemon imported in rust-prototype/assets')
    bad = off(res, ('pokemon',))
    assert not bad, 'into the floor by more than %d cm:\n' % (OFF_M * 100) + '\n'.join(bad)


if __name__ == '__main__':
    for name, f in list(globals().items()):
        if name.startswith('test_'):
            try:
                f()
                print('ok', name)
            except AssertionError as e:
                print('FAIL', name, e)
