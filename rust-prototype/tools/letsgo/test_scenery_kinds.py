"""SF-7: one table of material kinds for the whole game (letsgo_kinds.json).

The rule tests run anywhere. test_no_material_of_the_ten_areas_is_unclassified reads the models of the ten areas
(letsgo_roots.json) from your own Let's Go files (FIRERED_LETSGO_ROMFS) and is skipped without them.
usage: python test_scenery_kinds.py   (or pytest)
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import scenery_kinds  # noqa: E402

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')


def skip(why):
    try:
        import pytest
        pytest.skip(why)
    except ImportError:
        print('skipped:', why)
        return True


def test_the_design_rows():
    k = scenery_kinds.kind
    # SF-7's named cases: Pewter's tile01 paving is ground; bldg, roof and wall are buildings; the forest's and the
    # cave's own tree and wall meshes are trees and walls.
    assert k('tile01_00_area03') == 'paving' and scenery_kinds.is_ground('tile01_00_area03')
    for n in ('bldg_gym_roof01_com', 'roof01_00_area03', 'wall01_00_area03', 'house01_00_area02', 'doorway01_com'):
        assert k(n) == 'building', n
    assert k('shadowtable01_t') == 'tree' and k('area02_tree01_tree_miki') == 'tree'
    assert k('cliff01_00_r004d01_grd01') == 'rock'
    assert scenery_kinds.is_ground('cliff01_com') and not scenery_kinds.is_ground('cliff01_com', cave=True)
    assert scenery_kinds.is_standing('rockmask01_r004d01', cave=True)
    assert k('grass_s03') == 'walk' and k('flower01_com') == 'walk' and k('area02_tree01_shadow01') == 'walk'
    assert k('grass01_com_rock01_00area02') == 'ground'
    assert k('sea_com') == 'water' and k('water01r004d01') == 'water'
    assert k('bm_signboard01_00') == 'sign' and k('roadfence01_com') == 'fence' and k('lamp01_town02_area02_00') == 'prop'
    assert k('no such thing') is None


def test_door_nodes_and_kinds():
    assert scenery_kinds.is_door_node('root/town001/inndoor')
    assert scenery_kinds.is_door_node('root/doorway_01_pc') and scenery_kinds.door_kind('doorway_01_pc') == 'pc'
    assert scenery_kinds.door_kind('com_doorway_shop') == 'shop' and scenery_kinds.door_kind('doorway_02_minka01') == 'house'
    assert scenery_kinds.door_kind('road002_2_00_gate01_00_entrance_00') == 'gate'
    assert scenery_kinds.door_kind('road004_2_00_cave_gate_00_00') == 'cave'
    assert scenery_kinds.door_kind('viridian_center') == 'pc' and scenery_kinds.door_kind('pewter_mart') == 'shop'
    assert scenery_kinds.door_kind('route2_gate_north') == 'gate' and scenery_kinds.door_kind('lab') == 'house'
    assert not scenery_kinds.is_door_node('root/forest001_00_gate01_group')


def test_an_older_import_is_named_in_one_line():
    import tempfile
    with tempfile.TemporaryDirectory() as d:
        assert scenery_kinds.import_recipe(d) is None and scenery_kinds.older_import(d) is None
        # A local import by an older importer (0.7.6's): its maps lack the fills' scenes and the models.
        json.dump({'pallet': {'scenes': [], 'heights': 'letsgo/pallet_height.json'}}, open(os.path.join(d, 'scenery.json'), 'w'))
        line = scenery_kinds.older_import(d)
        assert line and 'needs recipe %d' % scenery_kinds.SCENERY_RECIPE in line and 'make the scenery again' in line
        # This importer's own output.
        json.dump({'pallet': {'scenes': [], 'models': [], 'fit': {'buildings': []}}}, open(os.path.join(d, 'scenery.json'), 'w'))
        assert scenery_kinds.older_import(d) is None
        # Setup's note says which recipe made it.
        json.dump([{'group': 'letsgo_scenery', 'recipe': 3}], open(os.path.join(d, 'import.json'), 'w'))
        assert 'recipe 3' in scenery_kinds.older_import(d)


def test_the_recipe_is_setups():
    recipes = os.path.join(HERE, '..', '..', '..', 'installer', 'recipes.json')
    if not os.path.exists(recipes):
        if skip('no installer/recipes.json beside these tools (a staged copy)'):
            return
    row = next(r for r in json.load(open(recipes, encoding='utf-8'))['recipes'] if r['group'] == 'letsgo_scenery')
    assert row['recipe'] == scenery_kinds.SCENERY_RECIPE


def test_no_material_of_the_ten_areas_is_unclassified():
    if not ROMFS or not os.path.isdir(ROMFS):
        if skip("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files"):
            return
    import register_areas
    rows = json.load(open(register_areas.TABLE, encoding='utf-8'))['models']
    loose = {}
    for r in rows:
        m = register_areas.load_model(ROMFS, r['area'], r['model'])
        bad = scenery_kinds.unclassified(register_areas.materials(m))
        if bad:
            loose[r['model']] = bad
    print('unclassified materials:', sum(len(v) for v in loose.values()), 'in', len(rows), 'models')
    assert not loose, loose


if __name__ == '__main__':
    test_the_design_rows()
    test_door_nodes_and_kinds()
    test_an_older_import_is_named_in_one_line()
    test_the_recipe_is_setups()
    test_no_material_of_the_ten_areas_is_unclassified()
    print('ok')
