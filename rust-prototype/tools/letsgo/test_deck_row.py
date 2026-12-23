"""All piers by one rule, 5: the Setup row's maps are the rule's own list, so no map with a deck is left as it was."""
import json
import os

import deck

ROW = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'one-rule-for-every-pier.json')


def test_the_row_names_every_map_with_a_deck():
    import import_letsgo_field
    import register_areas
    with open(ROW, encoding='utf-8') as f:
        areas = json.load(f)['areas']
    assert sorted(areas) == sorted(deck.maps(register_areas.world(), import_letsgo_field.HARBOURS))
