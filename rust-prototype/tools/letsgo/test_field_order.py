"""FR3D_LETSGO_FIELD_MAPS (a developer's few maps) also cuts the Sevii maps made by rule; unset, the order is the whole run's, as before.

usage: python -I tools/letsgo/test_field_order.py        (or pytest; the real-order checks run where data/world.json exists, as in a builder's tree, and are skipped without it)
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as f  # noqa: E402


def old_order():
    """The expression the importer held before field_order existed, on the real tables."""
    only = [m for m, v in f.MAPS.items() if not v.get('released')]
    return only, [m for m in f.plan() if m in only] + [m for m in f.HARBOURS if m in only] + f.sevii_made(f.world())


def real_world_or_skip():
    import pytest
    import game_data
    path = game_data.data_file('world.json', os.path.join(HERE, '..', '..'))
    if not os.path.exists(path):
        pytest.skip('data/world.json is made by the import; not in a clean tree')


def test_on_made_up_tables_unset_keeps_everything_and_named_cuts_the_sevii_list():
    saved = (f.MAPS, f.plan, f.HARBOURS, f.sevii_made, f.world)
    try:
        f.MAPS = {'a': {}, 'b': {}, 'r': {'released': True}}
        f.plan = lambda: ['b', 'a']
        f.HARBOURS = ['h']
        f.sevii_made = lambda w: ['s1', 's2']
        f.world = lambda: {}
        assert f.field_order(None) == (['a', 'b'], ['b', 'a', 's1', 's2'])
        assert f.field_order('') == (['a', 'b'], ['b', 'a', 's1', 's2'])
        assert f.field_order('a,s2') == (['a'], ['a', 's2'])
        assert f.field_order('a') == (['a'], ['a'])
    finally:
        f.MAPS, f.plan, f.HARBOURS, f.sevii_made, f.world = saved


def with_fixture_sevii():
    """The repo's own unreleased rows, row table and harbours, and a small world with rule-made Sevii maps in it (a cave and two islands),
    so CI, which has no data/world.json, runs the same order code on real tables."""
    import stand_in
    sky = stand_in.ISLAND_TILESETS
    world = {
        'zz_cave': {'region_section': sorted(stand_in.SEVII_MAPSECS)[0], 'tilesets': ['primary/x', 'secondary/cave']},
        'zz_island_b': {'region_section': sorted(stand_in.SEVII_MAPSECS)[0], 'tilesets': ['primary/x', sky[1]]},
        'zz_island_a': {'region_section': sorted(stand_in.SEVII_MAPSECS)[0], 'tilesets': ['primary/x', sky[0]]},
    }
    saved = f.world
    f.world = lambda: world
    return saved


def test_in_ci_unset_or_empty_is_the_old_order_on_the_repos_tables_with_sevii_maps():
    saved = with_fixture_sevii()
    try:
        sevii = f.sevii_made(f.world())
        assert sevii == ['zz_cave', 'zz_island_a', 'zz_island_b'], sevii
        for wanted in (None, ''):
            got = f.field_order(wanted)
            assert got == old_order()
            assert got[1][-3:] == sevii
        assert len(got[1]) > 3 and 'route22' in got[1]
        assert f.field_order('route22')[1] == [m for m in old_order()[1] if m == 'route22']
        assert f.field_order('route22,zz_island_a')[1] == [m for m in old_order()[1] if m in ('route22', 'zz_island_a')]
    finally:
        f.world = saved


def test_unset_or_empty_the_order_is_what_it_was():
    real_world_or_skip()
    for wanted in (None, ''):
        assert f.field_order(wanted) == old_order()
    assert len(f.sevii_made(f.world())) > 0     # the real order holds Sevii maps, so the test sees them


def test_named_maps_cut_the_sevii_list_too():
    real_world_or_skip()
    only, order = f.field_order('route22,route15,route13,route2,celadon')
    assert order == [m for m in old_order()[1] if m in ('route22', 'route15', 'route13', 'route2', 'celadon')]
    assert not set(order) & set(f.sevii_made(f.world()))


def test_a_sevii_map_named_is_kept():
    real_world_or_skip()
    sevii = f.sevii_made(f.world())
    assert f.field_order(sevii[0] + ',route22')[1].count(sevii[0]) == 1


def test_setup_sets_the_field_maps_variable_only_for_an_updates_areas():
    """SETUP-BY-AREA: Setup passes the maps of an update's rows and removes the variable from every other run, so one the player's
    environment holds cannot narrow a whole import."""
    text = open(os.path.join(HERE, '..', '..', '..', 'installer', 'src', 'install.rs'), encoding='utf-8').read()
    assert text.count('cmd.env("FR3D_LETSGO_FIELD_MAPS", maps)') == 1
    assert text.count('cmd.env_remove("FR3D_LETSGO_FIELD_MAPS")') == 1


if __name__ == '__main__':
    for name, fn in sorted(globals().items()):
        if name.startswith('test_'):
            fn()
    print('ok')
