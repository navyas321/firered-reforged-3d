"""vermilion-gym-machines (census R6): a piece taken from ANOTHER building's model is cut from a whole scene. The Silph Co. machine the Vermilion Gym wears has
a second unit hung from its ceiling rig (a disc 1.54 cells over the floor with nothing under it): it floated over the lower machines. A unit of such a piece
that hangs (its lowest point 1.5 cells or more over the piece's floor, nothing within half a cell under it) is left out.
usage: python -m pytest test_room_hung.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402


def box(cols, x0, x1, y0, y1, z0, z1):
    """Twelve triangles of a box as the room importer holds them: (mesh, (a, b, c) vertex numbers, columns, normals)."""
    base = len(cols[0])
    cols[0].extend((x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1))
    quads = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    return [(0, (base + a, base + b, base + c), cols, None) for q in quads for a, b, c in ((q[0], q[1], q[2]), (q[0], q[2], q[3]))]


def piece(units):
    cols = rooms.CutColumns({0: []})
    tris = []
    for u in units:
        tris += box(cols, *u)
    return tris


def tops(tris):
    """The heights the triangles' vertices stand at."""
    return sorted({round(t[2][0][v][1]) for t in tris for v in t[1]})


def test_a_unit_hung_over_the_floor_is_left_out_and_the_rest_stays():
    # the base 0..96 high, a tray on it (the real gap is 0.58), the disc hung at 154..222 over the same footprint (Silph 8F's machine_08)
    tris = piece([(-80, 80, 0, 96, -60, 60), (-20, 20, 96, 100, -20, 20), (-110, 40, 154, 222, -80, 70)])
    kept, left = rooms.without_hanging(tris, 0.0)
    assert tops(kept) == [0, 96, 100] and len(left) == 1 and round(left[0]) == 154


def test_a_poster_a_monitor_and_a_unit_with_something_under_it_stay():
    poster = (-50, 50, 120, 180, -2, 2)      # on a wall, 1.2 cells up: under the 1.5 mark
    monitor = (-30, 30, 106, 176, -20, 20)
    shelf_base = (-80, 80, 0, 90, -60, 60)
    kept, left = rooms.without_hanging(piece([poster, monitor]), 0.0)
    assert len(kept) == 24 and left == []
    kept, left = rooms.without_hanging(piece([shelf_base, (-80, 80, 90, 150, -60, 60), (-70, 70, 150, 230, -50, 50)]), 0.0)
    assert left == [] and len(kept) == 36, 'a unit stacked on the one under it (touching, 1.5 high) is not hung'


def test_the_floor_is_the_pieces_own():
    tris = piece([(-80, 80, 300, 396, -60, 60), (-110, 40, 454, 522, -80, 70)])      # the same machine lifted 3 cells (a piece on a platform): relative to its floor
    kept, left = rooms.without_hanging(tris, 300.0)
    assert len(left) == 1 and tops(kept) == [300, 396]


def test_only_a_borrowed_machine_is_cut_so():
    assert rooms.HANGING_KINDS == ('machine',)      # a vent's cowl and a flight's upper treads are high over nothing by design (the shipped pieces of 12-21 show it)


def test_the_row_names_the_rooms_whose_machine_hangs():
    """The four rooms that wear the Silph Co. machine (t011r04: machine_08 / machine_body_03 / machine_body_06): the pieces of the shipped import of 12-21 that hold a
    unit 1.54 over the floor; read from their made files, the rooms with a borrowed (anywhere) machine and such a unit are exactly these."""
    import json
    here = os.path.dirname(os.path.abspath(__file__))
    row = json.load(open(os.path.join(here, '..', '..', '..', 'installer', 'recipes', 'letsgo_rooms', 'a-machine-borrowed-from-another-building-has-no-hanging-unit.json'), encoding='utf-8'))
    assert row['areas'] == ['FiveIsland_RocketWarehouse', 'RocketHideout_B1F', 'RocketHideout_B3F', 'VermilionCity_Gym'] and row['at'] == '1.3.1'


# --- the dark slabs on the gym's walls (census R6, the second fault) ---
def _picture(path, dark=None, size=64):
    from PIL import Image
    im = Image.new('RGB', (size, size))
    px = im.load()
    for y in range(size):
        for x in range(size):
            px[x, y] = (230 - (x % 8), 190 - (y % 5), 90)
    if dark:
        x0, y0, x1, y1 = dark
        for y in range(y0, y1):
            for x in range(x0, x1):
                px[x, y] = (110, 90, 60)
    im.save(path)


def test_a_wall_picture_with_a_dark_backing_panel_is_made_plain(tmp_path):
    """t006gym01's wall picture has a dark rectangle in its lower left corner for a machine to stand in front of; drawn on every wall, the rooms showed it as a dark
    slab where no machine stands. The panel is filled from the plain wall above it."""
    from PIL import Image
    src, dst = str(tmp_path / 'a.png'), str(tmp_path / 'b.png')
    _picture(src, dark=(0, 40, 24, 64))
    rooms.plain_wall(src, dst)
    got, was = Image.open(dst).convert('RGB'), Image.open(src).convert('RGB')
    assert min(sum(got.getpixel((x, y))) for x in range(24) for y in range(40, 64)) > 3 * 150, 'no dark pixel is left where the panel was'
    assert all(got.getpixel((x, y)) == was.getpixel((x, y)) for x in range(24, 64) for y in range(64)), 'the rest of the picture is as it was'


def test_a_plain_wall_picture_is_copied_as_it_is(tmp_path):
    src, dst = str(tmp_path / 'a.png'), str(tmp_path / 'b.png')
    _picture(src)
    rooms.plain_wall(src, dst)
    assert open(src, 'rb').read() == open(dst, 'rb').read()
    _picture(src, dark=(10, 10, 14, 14))      # a few dark rivets are not a panel
    rooms.plain_wall(src, dst)
    assert open(src, 'rb').read() == open(dst, 'rb').read()


def test_a_skirting_along_the_whole_picture_stays(tmp_path):
    src, dst = str(tmp_path / 'a.png'), str(tmp_path / 'b.png')
    _picture(src, dark=(0, 54, 64, 64))
    rooms.plain_wall(src, dst)
    assert open(src, 'rb').read() == open(dst, 'rb').read(), "Celadon's condominiums' wall picture has its dark skirting"


def test_the_wall_row_names_the_rooms_whose_picture_has_a_panel():
    """From the wall pictures of the shipped import of 12-21 (137 pictures; read once to name the rooms): one has a dark backing panel, the gym's."""
    import json
    here = os.path.dirname(os.path.abspath(__file__))
    row = json.load(open(os.path.join(here, '..', '..', '..', 'installer', 'recipes', 'letsgo_rooms', 'a-wall-picture-has-no-dark-backing-panel.json'), encoding='utf-8'))
    assert row['areas'] == ['VermilionCity_Gym'] and row['at'] == '1.3.1'
