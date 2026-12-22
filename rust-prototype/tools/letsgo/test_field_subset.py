"""SETUP-BY-AREA: an update that names some maps makes exactly those maps over what the game has.

Setup copies what the game has into the importer's output folder and sets FR3D_LETSGO_FIELD_MAPS to the maps its rows name. The importer
starts those maps empty (clear_maps: what its rules write for the map, and what the map's scenery.json entry names), leaves every other map's
files alone, and stops at a name it makes no map of. The tests run anywhere (a folder of made files stands for the game's).
usage: python test_field_subset.py   (or pytest)
"""
import json
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as f  # noqa: E402


def made_folder(d):
    """Files as a whole import leaves them for four maps whose names begin alike."""
    names = {
        'route2': ['route2_0.glb', 'route2_1.glb', 'route2_fills.glb', 'route2_height.json', 'route2_kept.json', 'route2_walls.json'],
        'route24': ['route24_0.glb', 'route24_fills.glb', 'route24_height.json', 'route24_kept.json', 'route24_walls.json'],
        'viridian': ['viridian_0.glb', 'viridian_height.json', 'viridian_walls.json'],
        'viridian_forest': ['viridian_forest_0.glb', 'viridian_forest_height.json', 'viridian_forest_things.glb'],
    }
    manifest = {}
    for mid, files in names.items():
        for n in files:
            open(os.path.join(d, n), 'w').write(n)
        manifest[mid] = {'scenes': [{'path': 'letsgo/' + n} for n in files if n.endswith('.glb') and n[len(mid) + 1].isdigit()],
                         'heights': 'letsgo/' + mid + '_height.json', 'kept': 'letsgo/' + mid + '_kept.json'}
    json.dump(manifest, open(os.path.join(d, 'scenery.json'), 'w'))
    open(os.path.join(d, 'rooms.json'), 'w').write('not a map')
    return names


def test_a_maps_files_are_its_own_and_no_other_maps_with_the_same_beginning():
    with tempfile.TemporaryDirectory() as d:
        names = made_folder(d)
        for mid, files in names.items():
            assert f.map_files(d, mid) == sorted(files), mid


def test_clear_maps_removes_the_named_maps_and_leaves_every_other_file():
    with tempfile.TemporaryDirectory() as d:
        names = made_folder(d)
        gone = f.clear_maps(d, ['route2', 'viridian'])
        assert sorted(gone) == sorted(names['route2'] + names['viridian'])
        assert sorted(os.listdir(d)) == sorted(names['route24'] + names['viridian_forest'] + ['scenery.json', 'rooms.json'])
        # the manifest is the importer's to write: clearing does not touch it
        assert set(json.load(open(os.path.join(d, 'scenery.json')))) == set(names)


def test_a_file_the_entry_names_goes_with_its_map_even_if_the_rules_do_not_write_it_any_more():
    with tempfile.TemporaryDirectory() as d:
        made_folder(d)
        open(os.path.join(d, 'route24_old_name.glb'), 'w').write('x')
        manifest = json.load(open(os.path.join(d, 'scenery.json')))
        manifest['route24']['scenes'].append({'path': 'letsgo/route24_old_name.glb'})
        json.dump(manifest, open(os.path.join(d, 'scenery.json'), 'w'))
        assert 'route24_old_name.glb' in f.clear_maps(d, ['route24'])
        assert not os.path.exists(os.path.join(d, 'route24_old_name.glb'))


def test_a_border_glb_of_an_update_from_1_3_0_goes_with_its_maps_files_and_leaves_the_entry_to_the_new_run():
    """held-stack-2: no rule writes <map>_border.glb now (riser_skirt.apply faces every border once), but a 1.3.0 folder has one, named in its scenery.json entry.
    The update clears it with the map's other files, whether the entry names it or not; the entry is the new run's to write."""
    with tempfile.TemporaryDirectory() as d:
        names = made_folder(d)
        open(os.path.join(d, 'route24_border.glb'), 'w').write('x')
        open(os.path.join(d, 'route2_border.glb'), 'w').write('x')
        manifest = json.load(open(os.path.join(d, 'scenery.json')))
        manifest['route24']['scenes'].append({'path': 'letsgo/route24_border.glb'})      # route2's is not named: the file name alone takes it
        json.dump(manifest, open(os.path.join(d, 'scenery.json'), 'w'))
        gone = f.clear_maps(d, ['route24', 'route2'])
        assert 'route24_border.glb' in gone and 'route2_border.glb' in gone
        assert not os.path.exists(os.path.join(d, 'route24_border.glb')) and not os.path.exists(os.path.join(d, 'route2_border.glb'))
        assert os.path.exists(os.path.join(d, 'viridian_0.glb'))


def test_a_name_that_is_no_map_of_the_importer_stops_the_run():
    try:
        f.field_order('route24,not_a_map')
    except SystemExit as e:
        assert 'not_a_map' in str(e)
    else:
        raise AssertionError('a name no map answers to must stop the run')


def test_a_manifest_after_some_maps_keeps_the_others_entries_in_their_order():
    base = {'pallet': 1, 'route1': 1, 'route2': 1, 'route24': 1}
    after = f.keep_entries(base, {'pallet': 2, 'route1': 2, 'route24': 3, 'brand_new': 3})
    assert list(after) == ['pallet', 'route1', 'route2', 'route24', 'brand_new']
    assert after == {'pallet': 2, 'route1': 2, 'route2': 1, 'route24': 3, 'brand_new': 3}


def test_the_maps_that_read_a_named_map_are_made_again_with_it():
    maps = {m: {'connections': [{'map': n} for n in c]} for m, c in {'a': [], 'b': ['a'], 'c': ['b'], 'd': [], 'e': ['d']}.items()}
    real = f.fill_sources
    f.fill_sources = lambda mid, maps_, order=None: []
    try:
        assert f.with_dependents(['a'], ['a', 'b', 'c', 'd', 'e'], maps) == ['a', 'b', 'c'], 'b reads a, c reads b'
        assert f.with_dependents(['d'], ['a', 'b', 'c', 'd', 'e'], maps) == ['d', 'e']
        assert f.with_dependents(['c'], ['a', 'b', 'c', 'd', 'e'], maps) == ['c'], 'nothing reads c'
        assert f.with_dependents(['pallet'], ['a', 'b'], maps) == ['pallet'], 'a released map outside the order is kept as named'
    finally:
        f.fill_sources = real


def test_only_the_maps_after_a_named_map_that_read_it_are_added_not_the_ones_before():
    maps = {m: {'connections': [{'map': n} for n in c]} for m, c in {'a': ['b'], 'b': ['a', 'c'], 'c': ['b']}.items()}
    real = f.fill_sources
    f.fill_sources = lambda mid, maps_, order=None: []
    try:
        assert f.with_dependents(['b'], ['a', 'b', 'c'], maps) == ['b', 'c'], 'a is before b: made against nothing of b'
    finally:
        f.fill_sources = real


def test_maps_not_made_whose_files_the_game_lacks_are_made_too():
    with tempfile.TemporaryDirectory() as d:
        json.dump({'a': {'kept': 'letsgo/a_kept.json'}, 'b': {}}, open(os.path.join(d, 'scenery.json'), 'w'))
        open(os.path.join(d, 'a_height.json'), 'w').write('{}')
        open(os.path.join(d, 'a_kept.json'), 'w').write('{}')
        assert f.unmade_without_files(d, ['a', 'b', 'c'], ['c']) == ['b'], 'b has an entry but no height file; a is whole; c is named'
        assert f.unmade_without_files(d, ['a', 'c'], []) == ['c'], 'c has no entry'
        os.remove(os.path.join(d, 'a_kept.json'))
        assert f.unmade_without_files(d, ['a'], []) == ['a'], 'a has its entry and height but not the kept file its entry names: the fills of the maps after it would take nothing from it'
        open(os.path.join(d, 'b_height.json'), 'w').write('{}')
        assert f.unmade_without_files(d, ['b'], []) == [], 'b names no kept file (a Sevii cave or the harbour): whole with its entry and height'


def test_a_game_without_the_released_maps_entries_is_named_not_made_by_area():
    released = sorted(m for m, v in f.MAPS.items() if v.get('released'))
    assert released, 'the table has released maps'
    with tempfile.TemporaryDirectory() as d:
        assert f.released_without_entries(d) == released, 'no scenery.json: every released map lacks its entry'
        json.dump({m: {} for m in released[1:]}, open(os.path.join(d, 'scenery.json'), 'w'))
        assert f.released_without_entries(d) == released[:1]
        json.dump({m: {} for m in released}, open(os.path.join(d, 'scenery.json'), 'w'))
        assert f.released_without_entries(d) == []


def test_scenery_json_is_written_in_a_whole_runs_order():
    with tempfile.TemporaryDirectory() as d:
        json.dump({'pallet': 1, 'route2': 1, 'route3': 2, 'route24': 1, 'brand_new': 3}, open(os.path.join(d, 'scenery.json'), 'w'))
        f.in_whole_order(d, ['brand_new', 'route2', 'route3', 'route24'])
        assert list(json.load(open(os.path.join(d, 'scenery.json')))) == ['pallet', 'brand_new', 'route2', 'route3', 'route24']


def test_the_named_maps_are_cleared_after_the_released_importer_has_hashed_every_file_the_manifest_names():
    """The released importer's rehash_manifest reads every file scenery.json names: a map cleared before it stops the run (a row naming pallet)."""
    src = open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read()
    main = src[src.index('def main(romfs, out, work'):]
    assert main.index('mips.rehash_manifest(') < main.index('clear_maps(out')


def test_every_area_a_scenery_row_names_is_a_map_the_importer_makes():
    """Setup passes the areas of the rows it makes as FR3D_LETSGO_FIELD_MAPS; a row naming something else would stop an update. A row that
    names one of the group's other stages ("kit", "battle", "spawns") or "all" makes the whole group, with no areas passed (installer
    notes.rs, areas_to_make), so those words stand beside its maps."""
    known = set(f.MAPS) | set(f.HARBOURS) | set(f.sevii_made(f.world()))   # a missing data/world.json stops the test by name (FileNotFoundError), never skips it
    import scenery_kinds
    known |= set(scenery_kinds.AREA_WORDS)
    table = scenery_kinds.recipe_table()      # the join of installer/recipes by tools/join_recipes.py, as the build makes it (D-1039: no recipes.json in a commit)
    assert table is not None, 'installer/recipes and tools/join_recipes.py are not beside the importer tools: the recipe table cannot be made'
    scenery = next(r for r in table['recipes'] if r['group'] == 'letsgo_scenery')
    bad = {r['id']: [a for a in r['areas'] if a not in known] for r in scenery['rows'] if isinstance(r['areas'], list)}
    bad = {k: v for k, v in bad.items() if v}
    assert not bad, bad


if __name__ == '__main__':
    test_a_maps_files_are_its_own_and_no_other_maps_with_the_same_beginning()
    test_clear_maps_removes_the_named_maps_and_leaves_every_other_file()
    test_a_file_the_entry_names_goes_with_its_map_even_if_the_rules_do_not_write_it_any_more()
    test_a_name_that_is_no_map_of_the_importer_stops_the_run()
    test_a_manifest_after_some_maps_keeps_the_others_entries_in_their_order()
    test_the_maps_that_read_a_named_map_are_made_again_with_it()
    test_only_the_maps_after_a_named_map_that_read_it_are_added_not_the_ones_before()
    test_maps_not_made_whose_files_the_game_lacks_are_made_too()
    test_scenery_json_is_written_in_a_whole_runs_order()
    test_the_named_maps_are_cleared_after_the_released_importer_has_hashed_every_file_the_manifest_names()
    test_every_area_a_scenery_row_names_is_a_map_the_importer_makes()
    print('ok')


def test_a_file_held_open_for_a_moment_is_removed_when_it_is_let_go(monkeypatch):
    """12-22: a reader had one height file open while its map was cleared (WinError 32): the run of 160 maps ended there."""
    asked, real = [], os.remove

    def held(path):
        asked.append(path)
        if len(asked) < 4:
            raise PermissionError(13, 'held by another program', path)
        real(path)

    with tempfile.TemporaryDirectory() as d:
        path = os.path.join(d, 'a_height.json')
        open(path, 'w').close()
        monkeypatch.setattr(f.os, 'remove', held)
        f.remove_when_free(path, pause=0)
        assert len(asked) == 4 and not os.path.exists(path)
        monkeypatch.setattr(f.os, 'remove', lambda p: held_for_good(p))
        try:
            f.remove_when_free(path, tries=3, pause=0)
        except PermissionError:
            pass
        else:
            raise AssertionError('a file held for good is an error')
        monkeypatch.setattr(f.os, 'remove', real)


def held_for_good(path):
    raise PermissionError(13, 'held by another program', path)
