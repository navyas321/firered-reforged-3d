"""C37: every bridge is drawn as one piece (bridge_census.py).

The first tests run anywhere, on made-up decks. test_every_imported_bridge_is_one_piece reads your own import
(FIRERED_LETSGO_ASSETS: the folder that holds letsgo/scenery.json) and is skipped without it.
usage: python test_bridge_census.py   (or pytest)
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import bridge_census as bc  # noqa: E402

ASSETS = os.environ.get('FIRERED_LETSGO_ASSETS')


def rect(x0, x1, z0, z1, y=1.0):
    a, b, c, d = (x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)
    return [(a, b, c), (a, c, d)]


def faults(deck, rails=()):
    found = bc.census(deck, list(rails))
    return [kind for b in found for kind, _ in b['faults']], len(found)


def test_one_straight_deck_is_one_piece():
    assert faults(rect(10, 13.5, 0, 12) + rect(10, 13.5, 12, 24)) == ([], 1)


def test_two_halves_registered_a_cell_and_a_half_apart_are_a_fault():
    # Nugget Bridge before C37: the second model's bridge stood 1.5 cells to the side of the first's, the two overlapping by a cell.
    kinds, n = faults(rect(10, 13.5, 0, 13) + rect(8.5, 12.0, 12, 24))
    assert n == 1 and 'jump' in kinds


def test_a_strip_of_ground_down_the_deck_is_a_fault():
    kinds, _ = faults(rect(10, 11.5, 0, 24) + rect(12.2, 13.5, 0, 24))
    assert 'gap' in kinds


def test_a_railing_inside_the_deck_is_a_fault_and_one_at_the_edge_is_not():
    deck = rect(10, 13.5, 0, 24)
    inside = [((11.7, 1.5, 8.0), (11.8, 2.0, 8.0), (11.8, 1.5, 9.0))]
    edge = [((10.1, 1.5, 8.0), (10.2, 2.0, 8.0), (10.2, 1.5, 9.0))]
    assert 'inner' in faults(deck, inside)[0]
    assert faults(deck, edge)[0] == []


def test_the_bridge_of_route_24_takes_its_frame_from_one_model():
    src = open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf8').read()
    assert "'route24': dict(north=True, bridge_frame='road024_00', bridge_shift=(-0.75, 0.0))" in src
    assert "'cerulean': dict(bridge_shift=(0.75, 1.25))" in src      # Cerulean's copy of the bridge's south half, drawn beyond its cells, takes the same root


def test_every_imported_bridge_is_one_piece():
    if not ASSETS:
        try:
            import pytest
            pytest.skip('FIRERED_LETSGO_ASSETS is not set')
        except ImportError:
            print('skipped: FIRERED_LETSGO_ASSETS is not set')
            return
    assert bc.main(['bridge_census.py', ASSETS]) == 0


if __name__ == '__main__':
    for name, fn in list(globals().items()):
        if name.startswith('test_') and callable(fn):
            try:
                fn()
                print('ok', name)
            except BaseException as e:      # pytest's Skipped is not an Exception
                if type(e).__name__ != 'Skipped':
                    raise
                print('skipped', name)
