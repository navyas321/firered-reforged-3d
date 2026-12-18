"""BUG-36ea3b24: Viridian Forest's canopy was a flat grey sheet with the sky showing through it: the model's `shadow01_forest` shadow card, 95 x 95 tiles at y 8.2,
which Let's Go's forest shader projects on the floor, drawn where the model has it. A shadow decal standing more than a tile over the drawn ground is not drawn.
Made-up parts, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
from test_stage2_rules import rows_map  # noqa: E402


def card(key, y, name='shadow01_forest', box=(0.0, 8.0, 0.0, 8.0)):
    x0, x1, z0, z1 = box
    a, b, c, d = (x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)
    return dict(key=key, kind='walk', tris=[(name, (a, b, c)), (name, (a, c, d))], bbox=box, low=y, path='forest/x', centre=((x0 + x1) / 2, (z0 + z1) / 2))


def test_a_shadow_decal_standing_over_a_tile_above_the_ground_is_not_drawn():
    ground = lambda x, z: 0.0
    assert area_rules.overhead_decals([card((1, 0), 8.18)], ground) == {(1, 0)}, 'the forest card at y 8.2'
    assert area_rules.overhead_decals([card((1, 0), 0.02)], ground) == set(), 'a decal lying on the ground stays'
    assert area_rules.overhead_decals([card((1, 0), 0.9)], ground) == set(), 'under a tile over it: still ground shade'
    assert area_rules.overhead_decals([card((1, 0), 8.18, name='grass01_com')], ground) == set(), 'a card that is no shadow decal is not this rule\'s'
    assert area_rules.overhead_decals([card((1, 0), 8.18, name='shadowtable01_t3')], ground) == set(), 'a cave floor\'s shadow table is no decal'
    rising = lambda x, z: 0.0 if x < 4 else 10.0
    assert area_rules.overhead_decals([card((1, 0), 8.18)], rising) == set(), 'over ground that rises to meet it: part of it lies on the ground'


def test_the_cull_names_the_overhead_decal_among_the_parts_it_takes():
    fm = rows_map('viridian_forest', ['.' * 8 for _ in range(8)])
    fm['cells'] = [0] * 64
    gone, kept, n = area_rules.cull([card((86, 0), 8.18)], fm, lambda x, z: 0.0)
    assert (86, 0) in gone


def test_the_setup_row_names_viridian_forest_the_only_map_with_a_forest_shadow_material():
    import json
    row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'viridian-forest-canopy-shade-card-is-not-drawn.json'), encoding='utf-8'))
    assert row['areas'] == ['viridian_forest'] and row['at'] == '1.2.0'
