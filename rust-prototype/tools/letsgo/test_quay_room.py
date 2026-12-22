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
