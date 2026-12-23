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
OFF_M = floor_check.OFF_M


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
    assert 'stand and not (target_height or size_rule):' in src      # (with a size already measured, neither rule runs)
    import import_letsgo_pokemon
    assert 'stand=' not in inspect.getsource(import_letsgo_pokemon)


def made_up_walk(feet, part=None):
    """A made-up kind: 100 standing vertices, its feet at height `feet` at every moment of a 10-moment walk, and
    optionally its first `part[0]` of them at height part[1] instead (a drip, a tail tip)."""
    ys = np.full((10, 100), float(feet))
    if part:
        ys[:, :part[0]] = part[1]
    stand = np.ones(100, bool)
    meshes = ['mesh_Drip' if part and v < part[0] else 'mesh_Body' for v in range(100)]
    joints = ['Drip' if part and v < part[0] else 'Foot' for v in range(100)]
    return floor_check.standing_whole(ys, stand, meshes, joints)


def test_a_kind_whose_feet_are_all_under_the_floor_in_its_walk_is_sunk():
    whole, parts = made_up_walk(-0.05)
    assert whole < -OFF_M
    assert parts == [['mesh_Body', 'Foot', 100, -0.05]]


def test_a_small_part_far_under_the_floor_is_listed_not_sunk():
    whole, parts = made_up_walk(0.0, part=(10, -1.0))
    assert whole >= -OFF_M
    assert parts == [['mesh_Drip', 'Drip', 10, -1.0]]


def test_every_person_thing_and_kit_piece_stands_on_the_floor():
    """A person, a thing and a kit piece: the usual lowest point of its standing clip within 3 cm of the floor, and no
    moment of it more than 3 cm under."""
    res = imported()
    if not res or not any(r['kind'] != 'pokemon' for r in res.values()):
        return skip('no people imported in rust-prototype/assets')
    bad = ['%s %s: usual %+.3f, deepest %+.3f' % (k, c, u, d) for k, r in sorted(res.items()) if r['kind'] != 'pokemon'
           for c, (u, d) in r['clips'].items() if abs(u) > OFF_M or d < -OFF_M]
    assert not bad, 'off the floor by more than %d cm:\n' % (OFF_M * 100) + '\n'.join(bad)


def test_no_pokemon_stands_in_the_floor():
    """D-318 for Pokemon, no kind named:
    (a) at rest (world idle and battle idle) the usual lowest point is not more than 3 cm under the floor; a kind that
        floats or flies is above it by its own files, with no upper bound;
    (b) walking and running, what it stands on as a whole is not more than 3 cm under (D-327): each standing vertex
        (within 3 cm of its lowest point in the world idle's median moment) at its usual height over the clip, and the
        median of those (floor_check.standing_whole);
    (c) anything else under the floor (a deepest moment; standing vertices under while the whole is not, as a drip the
        walk parks under the ground or a tail tip that drags) is listed by floor_check, not failed: the ground hides it,
        as Let's Go's ground does."""
    res = imported()
    if not res or not any(r['kind'] == 'pokemon' for r in res.values()):
        return skip('no Pokemon imported in rust-prototype/assets')
    bad = []
    for k, r in sorted(res.items()):
        if r['kind'] != 'pokemon':
            continue
        for c, (u, d) in r['clips'].items():
            if c.split()[-1] not in ('Walk', 'Run') and u < -OFF_M:
                bad.append('%s %s at rest: usual %+.3f' % (k, c, u))
        for c, u in r['standing'].items():
            if u < -OFF_M:
                bad.append('%s %s, what it stands on: %+.3f' % (k, c, u))
    assert not bad, 'into the floor by more than %d cm:\n' % (OFF_M * 100) + '\n'.join(bad)


if __name__ == '__main__':
    for name, f in list(globals().items()):
        if name.startswith('test_'):
            try:
                f()
                print('ok', name)
            except AssertionError as e:
                print('FAIL', name, e)
