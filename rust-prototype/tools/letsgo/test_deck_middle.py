"""BUG-5090cd94: a walked cell whose middle has a bridge's deck over it takes the deck's top, the whole cell."""
import import_letsgo_field as ilf

FM = dict(id='made_up', tiles=['..'], behaviors=[0, 0], cells=[0, 0], map_type='MAP_TYPE_ROUTE', connections=[], warps=[])


def deck(x0, x1):
    """A made-up bridge: one flat deck of the deck's material from x0 to x1, over the row, 2.0 up."""
    a, b, c, d = (x0, 2.0, -0.5), (x1, 2.0, -0.5), (x1, 2.0, 0.5), (x0, 2.0, 0.5)
    return [dict(kind='bridge', tris=[('bridge02_area04', (a, c, b)), ('bridge02_area04', (a, d, c))])]


def test_the_end_cell_of_a_bridge_is_the_decks_from_edge_to_edge():
    top = ilf.deck_surface(deck(0.0, 1.5), FM, 4)
    assert all(top.get((j, i)) == 2.0 for j in range(4) for i in range(4)), 'the deck over the first cell\'s middle: its west samples too'
    assert all(top.get((j, i)) == 2.0 for j in range(4) for i in range(4, 8))


def test_a_cell_the_deck_only_touches_keeps_its_own_samples():
    top = ilf.deck_surface(deck(0.25, 1.5), FM, 4)
    assert (0, 3) in top and (0, 0) not in top, 'its middle is not under the deck: only the samples under it'
