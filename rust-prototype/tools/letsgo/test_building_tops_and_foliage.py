"""D-862 (#828): the importer gives each Let's Go building its roof height, and marks leaves.

Runs anywhere, on made-up triangles and made-up material names: a building box carries the top of its highest triangle (the game's
camera boom takes the building as solid up to it), touching parts merge into one box with the highest top, a small part (a mailbox)
is no building, and the leaves mark covers a tree, a hedge row and a plant but no building, ground or lamp.
usage: python test_building_tops_and_foliage.py   (or pytest)
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import scenery_kinds  # noqa: E402
import world_fit  # noqa: E402


def tri(x0, x1, z0, z1, y):
    return ((x0, 0.0, z0), (x1, y, z0), (x1, y, z1))


def test_a_building_box_carries_its_highest_point():
    boxes = world_fit.building_boxes([('n', 'house01_wall', tri(10, 14, 20, 24, 3.0)), ('n', 'house01_roof', tri(10, 14, 20, 24, 4.5))])
    assert boxes == [(10.0, 14.0, 20.0, 24.0, 4.5)]


def test_touching_parts_are_one_box_with_the_highest_top():
    boxes = world_fit.building_boxes([('n', 'wall_a', tri(0, 3, 0, 3, 2.0)), ('n', 'rooftile_b', tri(3, 6, 0, 3, 5.0))])
    assert boxes == [(0.0, 6.0, 0.0, 3.0, 5.0)]


def test_apart_buildings_keep_their_own_tops():
    boxes = world_fit.building_boxes([('n', 'wall_a', tri(0, 3, 0, 3, 2.0)), ('n', 'wall_b', tri(20, 23, 0, 3, 6.0))])
    assert sorted(boxes) == [(0.0, 3.0, 0.0, 3.0, 2.0), (20.0, 23.0, 0.0, 3.0, 6.0)]


def test_a_small_part_and_a_non_building_make_no_box():
    assert world_fit.building_boxes([('n', 'wall_a', tri(0, 0.5, 0, 0.5, 2.0)), ('n', 'grass_s01', tri(0, 9, 0, 9, 1.0))]) == []


def test_leaves_are_marked_and_nothing_else():
    for name in ('tree05', 'tree06', 'miki_tree', 'plant02', 'bm_plant01'):
        assert scenery_kinds.is_foliage(name), name
    for name in ('house01_wall', 'streetlamp01', 'grass_s01', 'fence01', 'signboard01', None):
        assert not scenery_kinds.is_foliage(name), name




def _released_map(tmp_path, boxes):
    import json
    (tmp_path / 'scenery.json').write_text(json.dumps({'pallet': {'scenes': [{'path': 'letsgo/pallet_0.glb'}]}}))
    (tmp_path / 'pallet_height.json').write_text(json.dumps({'buildings': boxes}))


def test_a_released_maps_boxes_get_their_roof_height_and_keep_their_footprints(tmp_path, monkeypatch):
    import json
    import import_letsgo_field as field
    _released_map(tmp_path, [[10.0, 14.0, 20.0, 24.0]])
    monkeypatch.setattr(world_fit, 'glb_triangles', lambda path, materials=False, pictures=False: [('n', 'house01_roof', tri(10, 14, 20, 24, 4.5))])
    field.add_roof_heights(str(tmp_path), 'pallet')
    assert json.loads((tmp_path / 'pallet_height.json').read_text())['buildings'] == [[10.0, 14.0, 20.0, 24.0, 4.5]]
    # Run again on a file that has its roof heights: left as it is.
    field.add_roof_heights(str(tmp_path), 'pallet')
    assert json.loads((tmp_path / 'pallet_height.json').read_text())['buildings'] == [[10.0, 14.0, 20.0, 24.0, 4.5]]


def test_a_released_map_whose_footprints_differ_from_its_models_stops_by_name(tmp_path, monkeypatch):
    import import_letsgo_field as field
    _released_map(tmp_path, [[10.0, 14.0, 20.0, 24.0]])
    monkeypatch.setattr(world_fit, 'glb_triangles', lambda path, materials=False, pictures=False: [('n', 'house01_roof', tri(10, 15, 20, 24, 4.5))])
    try:
        field.add_roof_heights(str(tmp_path), 'pallet')
    except ValueError as e:
        assert 'pallet' in str(e) and 'footprints' in str(e)
    else:
        raise AssertionError('a footprint that is not the released importer\'s must stop the import')


if __name__ == '__main__':
    # (the tests that take pytest's tmp_path and monkeypatch run under pytest)
    for name, fn in list(globals().items()):
        if name.startswith('test_') and callable(fn) and not fn.__code__.co_argcount:
            fn()
            print('ok', name)
