"""All piers by one rule, 3i: the other steps ask deck.py what a deck is. The walk surface lays nothing on a deck cell no model has drawn yet; CE-3 keeps the
sea under it."""
import os

import harbour_rules


def test_the_walk_surface_lays_nothing_on_a_deck_cell(tmp_path):
    cells = [0x12B, 0x1C5, 0x12B]
    fm = dict(tiles=['W.W'], cells=cells, behaviors=[0] * 3, tilesets=['primary/general'])
    decks = set()
    harbour_rules.plan_walk(fm, [], [[0.0] * 12 for _ in range(4)], None, 4, dry=True, decks=decks)
    assert decks == {(j, i) for j in range(4) for i in range(4, 8)}


def test_the_sea_under_a_deck_is_kept_by_ce_3():
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8') as f:
        assert 'bridge_cells |= deck.cells(fm)' in f.read()
