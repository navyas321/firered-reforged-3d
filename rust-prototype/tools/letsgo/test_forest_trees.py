"""sevii-forest-trees: Berry Forest and Pattern Bush are made by rule, and the trees on FireRed's tree cells there are Viridian Forest's. A map with no row of the
table takes no neighbour's kept things (fill_sources), so its fills come from the other models of its donor's area, and the forest area's one model is
Viridian Forest's. A neighbour's island trees must never come in first."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as field  # noqa: E402
import stand_in  # noqa: E402

MAPS = ('berry_forest', 'pattern_bush')


def test_the_two_forests_take_no_neighbours_things():
    maps = field.world()
    for mid in MAPS:
        assert stand_in.is_sevii(maps[mid]) and field.fill_sources(mid, maps) == []


def test_their_donor_is_the_forest_area_and_its_one_model_is_viridian_forests():
    for mid in MAPS:
        assert stand_in.donor(field.world()[mid]) == ('forest', 'forest001_00')
    models = [(r['map'], r['model']) for rows in field.plan().values() for r in rows if r['area'] == 'forest' and not r['cave'] and not r.get('pending')]
    assert models == [('viridian_forest', 'forest001_00')]
