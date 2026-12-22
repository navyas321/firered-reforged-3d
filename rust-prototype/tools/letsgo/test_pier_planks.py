"""BUG-fa7eb05c: a harbour's pier on a made Sevii map wears planks, not the lawn. Made-up cells and picture; no game files."""
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stand_in  # noqa: E402


def fm(tileset, metatiles, behaviour=0):
    return dict(id='m', tiles=['.' * len(metatiles)], cells=list(metatiles), behaviors=[behaviour] * len(metatiles),
                tilesets=['primary/general', 'secondary/' + tileset])


def classes(m):
    return [stand_in.cell_class(m, x, 0) for x in range(len(m['tiles'][0]))]


def test_a_piers_metatiles_are_planks_each_in_its_own_tileset():
    assert classes(fm('sevii_islands_123', [454, 692, 694, 1])) == ['plank', 'plank', 'plank', 'grass']
    assert classes(fm('sevii_islands_45', [446, 761])) == ['plank', 'plank']
    assert classes(fm('sevii_islands_67', [453, 740, 692])) == ['plank', 'plank', 'grass']
    assert classes(fm('sevii_islands_123', [693], behaviour=0x65)) == ['plank'], 'the harbour door cell'
    assert list(stand_in.class_quads(fm('sevii_islands_123', [692, 693]), lambda x, z: 0.0)) == ['plank']


def test_the_plank_class_has_a_picture_and_it_is_the_upper_half_twice():
    from PIL import Image
    assert stand_in.PIER_CLASSES == ('plank',) and 'plank' in dict(stand_in.CLASS_PICTURES) and 'plank' in stand_in.CLASS_DONORS
    with tempfile.TemporaryDirectory() as d:
        src = os.path.join(d, 'a.png')
        im = Image.new('RGBA', (4, 4), (9, 9, 9, 255))
        im.paste((200, 100, 50, 255), (0, 0, 4, 2))
        im.save(src)
        with Image.open(stand_in.plank_picture(src, os.path.join(d, 'b.png'))) as out:
            assert out.size == (4, 4) and set(out.getdata()) == {(200, 100, 50, 255)}
