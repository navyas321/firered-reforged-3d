"""lorelei-glass-walls, again: the Safari rest houses' walls wore pale bands. Their second picture is a sheet (a window frame's parts side by side); Let's Go's walls
show only some of its rows, and the game lays all of them up the wall. The rows no upright wall face of the room shows take the nearest one that is shown."""
import os
import tempfile

import import_letsgo_rooms as rooms


def face(y0, y1, v0, v1, turned=False):
    pos = [(0.0, y0, 0.0), (100.0, y0, 0.0), (100.0, y1, 0.0)]
    uv = [(0.0, v0), (1.0, v0), (1.0, v1)] if not turned else [(v0, 0.0), (v0, 1.0), (v1, 1.0)]
    return pos, uv


def test_the_rows_shown_are_those_of_faces_that_carry_the_picture_upright():
    got = rooms.shown_rows([face(0, 100, 0.0, 0.25), face(100, 200, 0.5, 0.75, turned=True)], 100)
    assert len(got) == 100 and all(got[75:]) and not any(got[:75]), [i for i, v in enumerate(got) if v]      # v 0..0.25 is the picture's bottom quarter
    assert rooms.shown_rows([face(0, 100, -1.0, 0.0)], 8) == [True] * 8, 'a whole repeat shows every row'
    assert not any(rooms.shown_rows([face(0, 100, 0.1, 0.9, turned=True)], 8))


def test_a_row_never_shown_takes_the_nearest_shown_one():
    from PIL import Image
    d = tempfile.mkdtemp()
    src, dst = os.path.join(d, 'a.png'), os.path.join(d, 'b.png')
    im = Image.new('RGB', (4, 8))
    for y in range(8):
        for x in range(4):
            im.putpixel((x, y), (y * 30, 0, 0))
    im.save(src)
    shown = [False, False, True, False, False, False, True, True]
    assert rooms.paint_unshown(src, dst, shown)
    with Image.open(dst) as out:
        assert [out.getpixel((1, y))[0] // 30 for y in range(8)] == [7, 2, 2, 2, 2, 6, 6, 7]      # (the picture repeats: row 0 lies beside row 7; row 4 half way takes the upper one)
    assert not rooms.paint_unshown(src, dst, [True] * 8) and not rooms.paint_unshown(src, dst, [False] * 8), 'nothing to mend, nothing to go by'


def test_the_importer_mends_a_rooms_second_picture():
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_rooms.py'), encoding='utf-8') as f:
        src = f.read()
    assert 'paint_unshown(os.path.join(texdir, trim["texture"] + ".png")' in src


def test_a_sheets_thin_light_line_is_not_laid_along_the_wall():
    """The Safari's frame sheet has its window border's light line among the rows its walls show: laid along the wall it was the pale band."""
    from PIL import Image
    d = tempfile.mkdtemp()
    src, dst = os.path.join(d, 'a.png'), os.path.join(d, 'b.png')
    im = Image.new('RGB', (8, 128), (70, 190, 200))
    for y in (60, 61, 62):
        for x in range(8):
            im.putpixel((x, y), (150, 215, 222))
    for y in range(90, 128):      # a second colour, as wide as a board: kept
        for x in range(8):
            im.putpixel((x, y), (40, 40, 60))
    im.save(src)
    assert rooms.paint_unshown(src, dst, [y >= 20 for y in range(128)])
    with Image.open(dst) as out:
        col = [out.getpixel((3, y)) for y in range(128)]
    assert set(col[20:90]) == {(70, 190, 200)} and set(col[90:]) == {(40, 40, 60)}, sorted(set(col))
