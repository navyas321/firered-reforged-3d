"""saffron-from-the-routes: the piece of a town seen from the routes draws the town's own houses where the same cells stand, with no mound under them.
usage: python -m pytest test_same_town.py"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import glb_merge  # noqa: E402
import import_letsgo_rooms as rooms  # noqa: E402
import same_town  # noqa: E402
import scene_ground  # noqa: E402

DX, DZ = 2, 1


def grid_map(cells, width, blocked=()):
    h = len(cells) // width
    return dict(cells=cells, tiles=[''.join('X' if (x, z) in blocked else '.' for x in range(width)) for z in range(h)])


def pair():
    """A town of 8 x 6 cells with a house on (4,3) (5,3), and the piece of it cut at (2,1), 5 x 4 cells."""
    town = list(range(48))
    piece = [town[(z + DZ) * 8 + x + DX] for z in range(4) for x in range(5)]
    return {'saffron': grid_map(town, 8, {(4, 3), (5, 3)}), 'saffron_connection': grid_map(piece, 5, {(2, 2), (3, 2), (0, 0)})}


def made(tmp_path):
    out = str(tmp_path)
    block = os.path.join(out, 'block.glb')
    rooms.hedge_piece(block, 1.0, 1.0)
    house = os.path.join(out, 'saffron_0.glb')
    glb_merge.merge([(block, [(4.0, 0.5, 3.0), (5.0, 0.5, 3.0)])], house)
    far = os.path.join(out, 'saffron_1.glb')
    glb_merge.merge([(block, [(0.0, 0.0, 0.0)])], far)      # a house the piece does not reach
    fills = os.path.join(out, 'saffron_connection_fills.glb')
    glb_merge.merge([(block, [(2.0, 0.0, 2.0), (3.0, 0.0, 2.0), (0.0, 0.0, 0.0)])], fills)
    for mid, width, height, level in (('saffron', 8, 6, 0.0), ('saffron_connection', 5, 4, 2.5)):
        with open(os.path.join(out, mid + '_height.json'), 'w', encoding='utf-8') as f:
            json.dump(dict(res=1, grid=[[level] * width for _ in range(height)], cover=[[0.0] * width for _ in range(height)],
                           fill=[dict(cell=[2, 2], kind='rock'), dict(cell=[3, 2], kind='tree'), dict(cell=[0, 0], kind='rock')] if mid == 'saffron_connection' else []), f)
    manifest = {'saffron': dict(scenes=[dict(path='letsgo/saffron_0.glb', building=True), dict(path='letsgo/saffron_1.glb', building=True)]),
                'saffron_connection': dict(scenes=[dict(path='letsgo/saffron_connection_fills.glb', fills=True)])}
    return out, manifest


def fill_cells(path):
    j, _ = scene_ground._read(path)
    return sorted((round(j['nodes'][i]['translation'][0]), round(j['nodes'][i]['translation'][2])) for i in j['scenes'][0]['nodes'])


def test_the_piece_is_found_in_its_town():
    maps = pair()
    assert same_town.offset(maps['saffron_connection'], maps['saffron']) == (DX, DZ)
    assert same_town.offset(grid_map([99] * 20, 5), maps['saffron']) is None


def test_the_towns_house_stands_in_the_piece_with_no_mound_under_it(tmp_path):
    maps = pair()
    out, manifest = made(tmp_path)
    assert same_town.apply(out, manifest, maps, log=lambda *a: None) == ['saffron_connection']
    scenes = manifest['saffron_connection']['scenes']
    copies = [e for e in scenes if e.get('same_town')]
    assert [e['building'] for e in copies] == [True]      # the near house, not the one the piece does not reach
    j, _ = scene_ground._read(os.path.join(out, os.path.basename(copies[0]['path'])))
    x0, z0, x1, z1 = same_town.box(j)
    assert (round((x0 + x1) / 2, 1), round((z0 + z1) / 2, 1)) == (2.5, 2.0)
    assert [round(j['nodes'][i]['translation'][1], 2) for i in j['scenes'][0]['nodes']] == [3.0, 3.0]      # lifted by the 2.5 the piece's ground stands higher
    with open(os.path.join(out, 'saffron_connection_height.json'), encoding='utf-8') as f:
        h = json.load(f)
    assert [f['cell'] for f in h['fill']] == [[0, 0]] and h['cover'][2][2] == 1.0 and h['cover'][2][3] == 1.0 and h['cover'][0][0] == 0.0
    assert fill_cells(os.path.join(out, 'saffron_connection_fills.glb')) == [(0, 0)]
    # the town's own files are untouched
    assert fill_cells(os.path.join(out, 'saffron_0.glb')) == [(4, 3), (5, 3)]
    # run again: the same entry, no second copy
    before = json.dumps(manifest, sort_keys=True)
    same_town.apply(out, manifest, maps, log=lambda *a: None)
    assert json.dumps(manifest, sort_keys=True) == before


def test_the_real_saffron_pieces_are_one_town():
    import game_data
    proto = os.path.abspath(os.path.join(HERE, '..', '..'))
    with open(game_data.data_file('world.json', proto), encoding='utf-8') as f:
        maps = {m['id']: m for m in json.load(f)['maps']}
    assert same_town.offset(maps['saffron_connection'], maps['saffron']) == (10, 7)
