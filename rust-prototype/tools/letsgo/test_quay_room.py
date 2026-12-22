"""The harbour rooms made by rule (design-harbour-rooms-1222.md): the rails follow their cells, the gangway, the floor tile and the tints. Made-up cells, pictures and
pieces, no game file."""
import quay_room
import stand_in
import world_fit

from PIL import Image

# a U of rail cells round a pier mouth and a straight run apart from it
U = [(6, 4), (6, 5), (6, 6), (7, 6), (9, 6), (10, 6), (10, 5), (10, 4)]


def test_the_bars_are_exactly_the_pairs_of_touching_rail_cells_and_posts_stand_at_ends_and_turns():
    bars, posts = quay_room.rail_lines(U)
    assert sorted(bars) == sorted([((6, 4), (6, 5)), ((6, 5), (6, 6)), ((6, 6), (7, 6)), ((9, 6), (10, 6)), ((10, 4), (10, 5)), ((10, 5), (10, 6))])
    assert len(bars) == len(set(bars))
    assert sorted(posts) == sorted([(6, 4), (6, 6), (7, 6), (9, 6), (10, 6), (10, 4)])


def test_a_run_file_lies_on_its_own_cells_whichever_way_the_run_faces(tmp_path):
    pic = str(tmp_path / 'p.png')
    Image.new('RGB', (4, 4), (200, 200, 200)).save(pic)
    bar, post = str(tmp_path / 'bar.glb'), str(tmp_path / 'post.glb')
    # one cell of handrail along x, 0.345 deep, and a post
    stand_in.write_faces(bar, dict(floor_a=[[(-0.5, 1.0, -0.17), (-0.5, 1.0, 0.17), (0.5, 1.0, 0.17), (0.5, 1.0, -0.17)]]), dict(floor_a=pic), dict(floor_a=1.0))
    stand_in.write_faces(post, dict(floor_a=[[(-0.1, 1.1, -0.1), (-0.1, 1.1, 0.1), (0.1, 1.1, 0.1), (0.1, 1.1, -0.1)]]), dict(floor_a=pic), dict(floor_a=1.0))
    cells = [(2, 1), (2, 2), (2, 3), (3, 3)]
    for side, yaw in (('south', 0.0), ('east', 1.5707963), ('north', 3.1415927), ('west', -1.5707963)):
        out = str(tmp_path / (side + '.glb'))
        size = quay_room.rail_file(out, cells, side, cells, bar, post)
        pts = [v for _, _, t in world_fit.glb_triangles(out, materials=True) for v in t]
        import math
        c, s = math.cos(yaw), math.sin(yaw)
        # turned as the game turns a piece of that side and set on the run's middle
        world = [(x * c + z * s + 2.5, y, -x * s + z * c + 2.0) for x, y, z in pts]
        assert abs(min(p[0] for p in world) - (2 - 0.17)) < 0.02 and abs(max(p[0] for p in world) - (3 + 0.1)) < 0.02, side
        assert abs(min(p[2] for p in world) - (1 - 0.1)) < 0.02 and abs(max(p[2] for p in world) - (3 + 0.17)) < 0.02, side
        assert size[0] == (2 if side in ('south', 'north') else 3), 'declared size: the cells of the run, in its own frame'


def test_a_bar_to_the_next_runs_cell_belongs_to_the_run_of_its_first_cell(tmp_path):
    a, b = [(0, 0), (1, 0)], [(2, 0)]
    every = a + b
    assert quay_room.bars_of(a, every) == [((0, 0), (1, 0)), ((1, 0), (2, 0))] and quay_room.bars_of(b, every) == []


def test_the_floor_is_the_tile_of_the_sheet_nearest_firereds_colour(tmp_path):
    sheet = Image.new('RGB', (64, 32), (220, 140, 60))       # an orange tile and a white one
    sheet.paste((200, 200, 205), (32, 0, 64, 32))
    src, out = str(tmp_path / 'sheet.png'), str(tmp_path / 'tile.png')
    sheet.save(src)
    quay_room.floor_tile(src, (180, 180, 190), out, tiles=(2, 1))
    assert Image.open(out).size == (32, 32) and Image.open(out).convert('RGB').getpixel((3, 3)) == (200, 200, 205)


def test_a_tinted_picture_takes_firereds_tone_over_its_mean(tmp_path):
    src, out = str(tmp_path / 'a.png'), str(tmp_path / 'b.png')
    Image.new('RGB', (8, 8), (100, 200, 50)).save(src)
    quay_room.tinted(src, (50, 100, 100), out)
    assert Image.open(out).convert('RGB').getpixel((1, 1)) == (50, 100, 100)


def test_a_quay_room_is_dressed_to_its_end(tmp_path):
    """T1 on a made-up room 7 x 6 (wall, walk, a rail with a gap, a rim and sea, a plank, a ferry) and made-up Let's Go pieces."""
    src_dir, dest = tmp_path / 'src', tmp_path / 'out'
    src_dir.mkdir(), dest.mkdir()

    def pic(name, colour, size=(64, 32)):
        Image.new('RGB', size, colour).save(str(src_dir / name))
        return str(src_dir / name)

    def box(name, w, d, y):
        out = str(src_dir / (name + '.glb'))
        stand_in.write_faces(out, dict(floor_a=[[(-w / 2, y, -d / 2), (-w / 2, y, d / 2), (w / 2, y, d / 2), (w / 2, y, -d / 2)]]),
                             dict(floor_a=pic(name + '.png', (200, 200, 200), (8, 8))), dict(floor_a=1.0))
        return out
    src = dict(tile_sheet=pic('sheet.png', (200, 200, 205)), sheet_tiles=(2, 1), wall_picture=pic('wall.png', (230, 225, 210), (16, 16)), wall_cells=1.4,
               rail_bar=box('bar', 1.0, 0.345, 1.0), rail_post=box('post', 0.2, 0.2, 1.1), rail_pictures=str(src_dir), rocks=[box('rock', 2.0, 1.4, 0.8)], ferry=box('ship', 8.0, 2.0, 1.5),
               bed_picture=pic('block.png', (90, 90, 120), (8, 8)), sea=dict(picture=pic('sea.png', (40, 80, 200), (8, 8)), cells=6.0, color=[0, 0, 1], net_color=[1, 1, 1]))
    tiles = ['XXXXXXX', '.......', 'XX...XX', 'XXX.XXX', 'WWWWWWW', 'WWWWWWW']
    ids = [[0x298] * 7, [0x282] * 7, [0x28D, 0x28D, 0x281, 0x281, 0x281, 0x28D, 0x28D], [0x123, 0x123, 0x28C, 0x281, 0x28C, 0x123, 0x123],
           [0x12A] * 3 + [0x2AD] + [0x12A] * 3, [0x12B] * 7]
    fr = dict(tiles=tiles, cells=[i for row in ids for i in row], npcs=[dict(graphics='OBJ_EVENT_GFX_SEAGALLOP', at=[3, 5])])
    plan = [dict(kind='quay rail', cells=[[0, 2], [1, 2]], side='south'), dict(kind='quay rail', cells=[[5, 2], [6, 2]], side='south'),
            dict(kind='quay rail', cells=[[2, 3]], side='south'), dict(kind='window', cells=[[1, 0]], side='south')]
    entry = dict(floor={}, wall={}, pieces={})
    said = []
    quay_room.dress(entry, fr, plan, src, str(dest), 'h', log=said.append)
    on_disk = lambda ref: (dest / ref.split('/')[-1]).is_file()
    assert on_disk(entry['floor']['texture']) and len(entry['wall']['tint']) == 3 and entry['wall']['tint'][1] < entry['wall']['tint'][0]
    assert [t['band'] for t in entry['wall']['trim']] == [[0.0, 0.35], [2.45, 2.8]] and all(on_disk(t['texture']) for t in entry['wall']['trim'])
    assert on_disk(entry['water']['bed']) and on_disk(entry['water']['texture'])
    rail = entry['pieces']['quay rail']
    assert [f['at'] for f in rail['fitted']] == [[0, 2], [5, 2], [2, 3]] and all(on_disk(f['path']) for f in rail['fitted'])
    assert [e['path'].split('_')[-1] for e in entry['extras']] == ['walk.glb', 'rocks.glb', 'gangway.glb', 'ferry.glb'] and all(on_disk(e['path']) for e in entry['extras'])
    lo, hi = quay_room.box_of(str(dest / 'h_quay_rocks.glb'))
    assert hi[1] <= -0.05 and hi[1] >= -0.3, 'the rocks stand at the water line, under the floor'
    lo, hi = quay_room.box_of(str(dest / 'island_harbor_ferry.glb'))
    assert abs((hi[0] - lo[0]) - 4.0) < 0.01 and hi[2] - lo[2] < 1.1, 'four cells long, east to west'
    green, _ = quay_room._glb(str(dest / 'h_quay_rail_0.glb'))
    r, g, b, _ = green['materials'][0]['pbrMetallicRoughness']['baseColorFactor']
    assert g > r and g > b, 'FireRed\'s green over the picture'
    assert not said
    bare = dict(floor={}, wall={})
    quay_room.dress(bare, fr, plan, dict(src, sea=None), str(dest), 'i', log=said.append)
    assert 'water' not in bare and len(said) == 1, 'a sea without its colours does not stop the room'


def test_a_harbours_row_carries_quay_and_a_gates_does_not():
    import json
    import os
    with open(os.path.join(os.path.dirname(__file__), '..', '..', 'rooms.json'), encoding='utf-8') as f:
        rows = {r['map']: r for r in json.load(f)['rooms']}
    assert all(rows[n + '_Harbor'].get('quay') == 'area09/t006r0301_00' for n in ('OneIsland', 'SevenIsland', 'NavelRock', 'BirthIsland'))
    assert not any('quay' in r for n, r in rows.items() if 'Entrance' in n)
