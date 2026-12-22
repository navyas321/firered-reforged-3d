"""safari-hill-lumps-133: one big tree for each FireRed draws in the Safari Zone, its trunk on a blocked cell, its crown never under 2 tiles over a walked one."""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

import area_rules  # noqa: E402
import game_data  # noqa: E402
import import_letsgo_field as field  # noqa: E402
import released_trees  # noqa: E402


def safari():
    with open(game_data.data_file('world.json', PROTO), encoding='utf-8') as f:
        world = json.load(f)['maps']
    return [m for m in (world.values() if isinstance(world, dict) else world) if m['id'].startswith('safari_zone') and area_rules.big_tree_cells(m)]


def test_every_safari_map_stands_one_tree_a_crown_on_no_walked_cell():
    maps = safari()
    assert len(maps) == 4
    for fm in maps:
        w = len(fm['tiles'][0])
        crowns = [(x, z) for x, z in area_rules.big_tree_cells(fm) if fm['cells'][z * w + x] & 0x3ff == 766]
        trees = area_rules.big_trees(fm)
        assert sorted(a for a, _ in trees) == sorted(crowns) and crowns, fm['id']
        for (x, z), trunk in trees:
            assert trunk in ((x, z), (x, z + 1)) and not area_rules.walkable(fm, *trunk), (fm['id'], trunk)
        for x, z in area_rules.big_tree_cells(fm):
            assert area_rules.fill_kind(fm, x, z) == 'tree', (fm['id'], x, z)      # 772 and 780 stood rocks


def crown_tri(x, z, y):
    return ((100.0 * x, 100.0 * y, 100.0 * z), (100.0 * x + 10, 100.0 * y, 100.0 * z), (100.0 * x, 100.0 * y + 10, 100.0 * z + 10))


def test_the_stood_tree_keeps_no_leaf_low_over_a_walked_cell(tmp_path, monkeypatch):
    cells = [766, 1, 758, 1]
    fm = dict(id='s', tiles=['X.', 'X.'], cells=cells, tilesets=['primary/general', 'secondary/fuchsia_city'])
    assert area_rules.big_trees(fm) == [((0, 0), (0, 0))]      # the cell below is the next crown's: the trunk stays in the crown's cell
    low, high, inside = crown_tri(1, 0, 1.0), crown_tri(1, 0, 2.5), crown_tri(0, 1, 0.5)
    made = []

    def merge(placed, path):
        made.extend(placed)
        open(path, 'wb').write(b'glb')

    def cut(data, doomed):
        return json.dumps([doomed(t) for t in (low, high, inside)]).encode()

    monkeypatch.setattr(field.glb_merge, 'merge', merge)
    monkeypatch.setattr(released_trees, 'cut_triangles', cut)
    thing = dict(centre=(0, 0), parts=[dict(key=(0, 0), bbox=(0.0, 1.0, 0.0, 1.0), tris=[('t', ((0, 0, 0), (1, 2, 0), (0, 0, 1)))])])
    places = area_rules.big_trees(fm)
    scene = field.big_tree_scene(str(tmp_path), 's', fm, [('m', thing)], places, lambda x, z: 0.0, str(tmp_path), lambda m, t: 'p.glb')
    assert json.load(open(tmp_path / 's_bigtrees.glb')) == [True, False, False] and scene['path'] == 'letsgo/s_bigtrees.glb'
    (x, y, z, (kx, ky, kz)), = made[0][1]
    assert (x, z) == (0.0, 0.0) and kx == 3.0 and 2.0 * ky >= 2.6 - 1e-6
