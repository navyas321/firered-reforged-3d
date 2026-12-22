"""no-flat-strip (BUG-03882d61), rule P: a class's picture is data, and no up-facing face wears a strip (a picture three or more times wider than
high: a cliff's side picture laid flat reads as planks). Made-up faces and pictures, no game file."""
import os
import sys
import tempfile

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stand_in  # noqa: E402

SQUARE = [[(0.0, 0.0, 0.0), (0.0, 0.0, 1.0), (1.0, 0.0, 1.0), (1.0, 0.0, 0.0)]]


def picture(name, w, h):
    from PIL import Image
    path = os.path.join(tempfile.mkdtemp(), name + '.png')
    Image.new('RGBA', (w, h), (90, 70, 50, 255)).save(path)
    return path


@pytest.mark.parametrize('kind', ['floor_rock', 'top', 'ledge', 'floor'])
def test_a_strip_on_a_face_that_looks_up_is_refused_naming_the_kind(kind):
    out = os.path.join(tempfile.mkdtemp(), 'g.glb')
    with pytest.raises(stand_in.SeviiError, match=kind):
        stand_in.write_faces(out, {kind: SQUARE}, {kind: picture('cliff01_com', 512, 128)}, {kind: 1.0})


def test_a_square_picture_is_written():
    out = os.path.join(tempfile.mkdtemp(), 'g.glb')
    stand_in.write_faces(out, {'floor_rock': SQUARE}, {'floor_rock': picture('rock01_com', 128, 128)}, {'floor_rock': 1.0})
    assert os.path.exists(out)


def test_the_rocks_picture_is_named_not_searched():
    cliff = [(0.0, 0.0, 0.0), (0.0, 0.0, 4.0), (4.0, 0.0, 0.0)]
    got = stand_in.class_pictures([('m', cliff)], lambda m: ['cliff01_com'], 'isle', ['rock'])
    assert got['rock'][0] == 'rock01_com', got


def test_navel_rocks_passage_floor_is_rock_ground_so_rule_p_holds_it():
    """navel-rock-exterior-133: the brown plank patch before RED is the made floor of (8..10, 11): the rock class, whose strip write_faces refuses above."""
    import register_areas
    fm = register_areas.world()['navel_rock_exterior']
    assert [stand_in.cell_class(fm, x, 11) for x in (8, 9, 10)] == ['rock'] * 3


@pytest.mark.parametrize('w,h,strip', [(64, 16, True), (32, 32, False)])
def test_a_picture_taken_out_of_a_donors_glb_is_measured_too(w, h, strip):
    """A donor's own picture (material_picture) is the KTX2 the glb holds, not a PNG: the rule measures that too."""
    import mips
    path = os.path.join(tempfile.mkdtemp(), 'donor.png')
    open(path, 'wb').write(mips.picture(open(picture('p', w, h), 'rb').read(), 'p'))
    out = os.path.join(tempfile.mkdtemp(), 'g.glb')
    if strip:
        with pytest.raises(stand_in.SeviiError, match='strip'):
            stand_in.write_faces(out, {'top': SQUARE}, {'top': path}, {'top': 1.0})
    else:
        stand_in.write_faces(out, {'top': SQUARE}, {'top': path}, {'top': 1.0})
        assert os.path.exists(out)
