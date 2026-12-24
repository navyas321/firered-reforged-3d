"""SF-7: one table of material kinds for the whole game (letsgo_kinds.json).

The rule tests run anywhere. test_no_material_of_the_ten_areas_is_unclassified reads the models of the ten areas
(letsgo_roots.json) from your own Let's Go files (FIRERED_LETSGO_ROMFS) and is skipped without them.
usage: python test_scenery_kinds.py   (or pytest)
"""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import game_data, scenery_kinds  # noqa: E402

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


def test_the_maps_batch_1_and_kanto_rest_materials_take_the_kind_of_what_they_copy():
    """The 24 materials of maps batch 1 (Saffron) and scenery-kanto-rest (Cinnabar, Seafoam, Cerulean Cave) that no row covered: each takes
    the kind of the material it is drawn like, never a kind for all that are left."""
    k = scenery_kinds.kind
    # Saffron's houses wear the pictures of its house_ materials; its four gates Route 2's gate01 pictures; Silph Co.'s logo hangs on its wall.
    assert k('area07_minka01_wall01_01_area010') == k('house_area07_minka01_wall01_01_area010') == 'building'
    assert k('combldg_gate01_gate01_01_com') == k('gate01_01_com') == 'building'
    for n in ('area07_minka01_roof01_01_area07', 'area07_minka01_wall01_02_area08', 'area07_minka01_wall01_03_area07', 'area07_minka01_win01_01_area08',
              'combldg_gate01_gate01_03_com', 'combldg_gate01_gate01_04_com', 'combldg_gate01_gate01_05_com', 'combldg_gate01_window01_com',
              'rogo01_01_area07_2', 'base01_area02', 'base02_area02', 'brick01_area02'):
        assert k(n) == 'building', n
    # A litter bin and a mailbox stand on the street as a drum can does; a manhole cover, a road's white line and a doormat lie flat on the
    # paving and are walked over, as Victory Road's floor switch is.
    assert k('dustbox01_area07_2') == k('post01_01_area07_2') == k('drumcan01_t006gym01') == 'prop'
    assert k('manhole01_01_area07_2') == k('whiteline01_area07_2') == k('mat01_01_area07') == k('switch01_r023d01') == 'walk'
    assert k('poster01_area06') == 'building', 'a post is no poster'
    # Cinnabar's ground plane and blend group are every route's roadstone and rockmask under the library's name.
    assert k('common_land_komono_roadstone01_com') == k('roadstone01_com') == 'paving'
    assert k('common_land_komono_rockmask01_com') == k('rockmask01_com') == 'rock'
    # Seafoam's ceiling is drawn as Mt. Moon's is (rock); Cerulean Cave's crystals grow out of its walls and floor as Rock Tunnel's do (rock).
    for n in ('tenjo_01_r020d01_01', 'crystal_t004d01_02', 'crystal_t004d01_03'):
        assert k(n, cave=True) == k('cliff002_01_r020d01_grd003', cave=True) == 'rock', n
        assert scenery_kinds.is_standing(n, cave=True)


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
    rows = [{'id': 'letsgo_scenery-%d' % n, 'was': n, 'areas': 'all'} for n in (1, 2, 3, 4)] + [{'id': 'look-route-24-ledges', 'areas': ['route24']}]
    with tempfile.TemporaryDirectory() as d:
        assert scenery_kinds.import_note(d) is None and scenery_kinds.older_import(d, rows) is None
        # A local import by an older importer (0.7.6's): its maps lack the fills' scenes and the models.
        json.dump({'pallet': {'scenes': [], 'heights': 'letsgo/pallet_height.json'}}, open(os.path.join(d, 'scenery.json'), 'w'))
        line = scenery_kinds.older_import(d, rows)
        assert line and 'an older importer' in line and 'make the scenery again' in line
        # This importer's own output.
        json.dump({'pallet': {'scenes': [], 'models': [], 'fit': {'buildings': []}}}, open(os.path.join(d, 'scenery.json'), 'w'))
        assert scenery_kinds.older_import(d, rows) is None
        # Setup's note says what made it. A note from before the rows says a number: it holds the rows that were numbers up to it.
        json.dump([{'group': 'letsgo_scenery', 'recipe': 3}], open(os.path.join(d, 'import.json'), 'w'))
        line = scenery_kinds.older_import(d, rows)
        assert 'recipe 3' in line and 'lacks 2 row(s)' in line and 'letsgo_scenery-4, look-route-24-ledges' in line
        # The last number: the row added since has no number, so the number cannot hold it; the note's own list does.
        json.dump([{'group': 'letsgo_scenery', 'recipe': 4}], open(os.path.join(d, 'import.json'), 'w'))
        assert 'lacks 1 row(s)' in scenery_kinds.older_import(d, rows) and 'look-route-24-ledges' in scenery_kinds.older_import(d, rows)
        json.dump([{'group': 'letsgo_scenery', 'recipe': 4, 'rows': ['look-route-24-ledges']}], open(os.path.join(d, 'import.json'), 'w'))
        assert scenery_kinds.older_import(d, rows) is None
        # A note without a number is still the scenery's note: it holds only what it lists.
        json.dump([{'group': 'letsgo_people', 'recipe': 9}, {'group': 'letsgo_scenery', 'rows': ['letsgo_scenery-1']}], open(os.path.join(d, 'import.json'), 'w'))
        assert scenery_kinds.import_note(d) == (0, ['letsgo_scenery-1']) and 'lacks 4 row(s)' in scenery_kinds.older_import(d, rows)


def map_names():
    """Every map a row's `areas` may name: the maps of the Let's Go table (letsgo_roots.json), the field importer's own (MAPS,
    HARBOURS) and FireRed's (data/world.json, when the data steps have run here). D-1108: a letsgo_rooms row names the rooms it
    changes by their room names, the `map` of rust-prototype/rooms.json (SSAnne_2F_Corridor), the names Setup rebuilds rooms by."""
    names = {r['map'] for r in json.load(open(os.path.join(HERE, 'letsgo_roots.json'), encoding='utf-8'))['models']}
    names.update(r['map'] for r in json.load(open(os.path.join(HERE, '..', '..', 'rooms.json'), encoding='utf-8'))['rooms'])
    text = open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read()
    for start in ('MAPS = {', 'HARBOURS = {'):
        body = text[text.index(start):text.index('}\n', text.index(start))]
        names.update(re.findall(r"'(\w+)': dict\(", body))
    world = game_data.data_file('world.json', os.path.join(HERE, '..', '..'))
    if os.path.exists(world):
        names.update(m['id'] for m in json.load(open(world, encoding='utf-8'))['maps'])
    return names


def test_the_rows_are_setups():
    """Rows replaced the recipe numbers (design SETUP-BY-AREA 2.1): nobody types a number an importer and Setup must agree on.
    What holds instead: every row id is in the table once, and every `areas` entry names a map that exists (or kit, battle,
    spawns, "all")."""
    maps = map_names()
    assert {'pallet', 'route1', 'vermilion', 'ssanne_exterior', 'SSAnne_2F_Corridor', 'SilphCo_4F'} <= maps
    # The check itself, on a table that is sound and on three that are not.
    good = {'recipes': [{'group': 'a', 'rows': [{'id': 'a-1', 'was': 1, 'areas': 'all'}, {'id': 'look-route-1', 'areas': ['route1', 'kit']}]},
                        {'group': 'b', 'rows': [{'id': 'b-1', 'was': 1, 'areas': ['battle', 'spawns']}]}]}
    assert scenery_kinds.row_faults(good, maps) == []
    twice = {'recipes': [{'group': 'a', 'rows': [{'id': 'look-route-1', 'areas': 'all'}]}, {'group': 'b', 'rows': [{'id': 'look-route-1', 'areas': 'all'}]}]}
    assert len(scenery_kinds.row_faults(twice, maps)) == 1 and 'twice' in scenery_kinds.row_faults(twice, maps)[0]
    nowhere = {'recipes': [{'group': 'a', 'rows': [{'id': 'x', 'areas': ['route1', 'route99']}]}]}
    assert len(scenery_kinds.row_faults(nowhere, maps)) == 1 and "'route99'" in scenery_kinds.row_faults(nowhere, maps)[0]
    assert len(scenery_kinds.row_faults({'recipes': [{'group': 'a', 'rows': [{'id': 'x', 'areas': []}, {'id': 'y'}]}]}, maps)) == 2
    # Brilliant Diamond's words and kinds are legal for its group only.
    bd = lambda group: {'recipes': [{'group': group, 'rows': [{'id': 'x-none', 'areas': 'none'}, {'id': 'x-num', 'areas': ['numbers']}, {'id': 'x-kinds', 'areas': ['282', '351']}, {'id': 'x-moves', 'areas': ['moves']}]}]}
    assert scenery_kinds.row_faults(bd('bdsp_pokemon'), maps) == []
    assert len(scenery_kinds.row_faults(bd('letsgo_scenery'), maps)) == 5, 'no other group may name them'
    # The made world's zone codes are legal for its group only.
    zones = lambda group: {'recipes': [{'group': group, 'rows': [{'id': 'x-zones', 'areas': ['road001', 'town001', 't001r0101', 'r003pc01', 't009gym01']}]}]}
    assert scenery_kinds.row_faults(zones('letsgo_world'), maps) == []
    assert len(scenery_kinds.row_faults(zones('letsgo_scenery'), maps)) == 5, 'no other group may name them'
    # The other forms Let's Go's zones have: a part of a zone, the champion's rooms and the zones named by a word.
    more = {'recipes': [{'group': 'letsgo_world', 'rows': [{'id': 'x-more', 'areas': ['road002_2', 'r020d0104_1', 't010champ01', 'gogo_park01', 'forest001', 'underground01']}]}]}
    assert scenery_kinds.row_faults(more, maps) == []
    # Setup's own table.
    table = scenery_kinds.recipe_table()
    if table is None:
        if skip('no installer/recipes beside these tools (a staged copy)'):
            return
    assert scenery_kinds.row_faults(table, maps) == []
    rows = scenery_kinds.scenery_rows()
    assert rows and rows[0]['id'] == 'letsgo_scenery-1' and all('id' in r and 'areas' in r for r in rows)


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
    test_the_maps_batch_1_and_kanto_rest_materials_take_the_kind_of_what_they_copy()
    test_door_nodes_and_kinds()
    test_an_older_import_is_named_in_one_line()
    test_the_rows_are_setups()
    test_no_material_of_the_ten_areas_is_unclassified()
    print('ok')


def test_a_shadow_decal_is_blended_not_cut():
    # BUG-37debd39: shadow01_01_2 as a 0.5 cut-out was a hard outline square; the cave floors' shadowtable is no decal
    assert scenery_kinds.is_shadow_decal('shadow01_01_2') and scenery_kinds.is_shadow_decal('shadow01_forest')
    assert not scenery_kinds.is_shadow_decal('shadowtable02_t') and not scenery_kinds.is_shadow_decal('roadfence01_com1')



def test_fill_things_blend_a_shadow_decal_outdoors_and_a_light_card_in_a_cave():
    # the fills (trees, signs) were written without the test, so their shadow01 stayed a cut-out at one half: black squares round a tree's foot
    assert scenery_kinds.soft_of(False)('shadow01_01_2') and not scenery_kinds.soft_of(False)('bm_comlight01')
    assert scenery_kinds.soft_of(True)('bm_comlight01') and not scenery_kinds.soft_of(True)('shadow01_01_2')


def test_a_fence_nodes_house_material_is_a_fence():
    """pewter-own-fence: Pewter's fence wears a house material (t01_house015) under the node fence_all, so it was taken for one long building with no door."""
    import area_rules
    post = lambda x: [('t01_house015', ((x, 0.0, 0.5), (x + 1.0, 0.0, 0.5), (x + 1.0, 0.6, 0.5))), ('t01_house015', ((x, 0.0, 0.5), (x + 1.0, 0.6, 0.5), (x, 0.6, 0.5)))]
    p = dict(path='town003_00_obj/fence_all/fence_a', tris=post(0.0))
    assert area_rules.part_kind(p, False) == 'fence'
    assert area_rules.part_kind(dict(p, path='town003_00_obj/house_a/wall'), False) == 'building', 'the material elsewhere is still a house'
    fm = dict(id='m', tiles=['X', '.'], cells=[0, 0], behaviors=[0, 0], warps=[], connections=[], props=[])
    part = dict(p, kind=area_rules.part_kind(p, False), key=(0, 0), group=0, first=0, bbox=(0.0, 1.0, 0.45, 0.55), centre=(0.5, 0.5), low=0.0, high=0.6)
    gone, kept, n = area_rules.cull([part], fm, lambda x, z: 0.0)
    assert not gone and [t['kind'] for t in kept] == ['fence']
