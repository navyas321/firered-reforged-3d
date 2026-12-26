"""A field card of a shape and sliding grain is drawn as three pictures apart, each by its own place (moves/FORM.md, `places`)."""
from PIL import Image

from world import made_effects
from moves import made

WORDS = {'_ColorTexture1BlendType': 0, '_AlphaTexture1BlendType': 0, '_ColorTexture2BlendType': 1, '_AlphaTexture2BlendType': 0}
PLACES = [{}, {'slide': [0.0, -0.5], 'times': [0.25, 0.25]}, {'slide': [0.125, 0.0], 'times': [3.0, 3.0]}]


def _card(tmp_path, places=PLACES, wrap=('clamp', 'clamp')):
    (tmp_path / 'pictures').mkdir(exist_ok=True)
    slots = []
    for k, name in enumerate(('shape', 'grain', 'light')):
        Image.new('RGBA', (8, 8), (100, 100, 100, 200)).save(tmp_path / 'pictures' / (name + '.png'))
        slots.append(dict(slot=k, picture=name, file=name, wrap=list(wrap) if k == 0 else ['repeat', 'repeat'], cells=1))
    record = dict(name='beam', blend='add', picture=dict(file='pictures/shape.png', across=1, down=1, frames=1))
    return record, dict(said=WORDS, places=places), slots


def test_the_grain_keeps_the_file_s_scale_and_the_third_picture_its_slide(tmp_path):
    record, read, slots = _card(tmp_path)
    got = made_effects.laid_apart(made, 'fx', record, read, slots, {}, str(tmp_path))
    assert got['places'] == PLACES, "the grain's scale and the third picture's slide go to the player as the file has them"
    assert got['picture']['second']['file'] == 'pictures/grain.png' and got['picture']['third']['file'] == 'pictures/light.png'
    assert got['picture']['third']['colour_join'] == 'add'


def test_a_card_that_neither_slides_nor_scales_and_one_whose_first_picture_tiles_stay_baked(tmp_path):
    record, read, slots = _card(tmp_path, places=[{}, {}, {}])
    assert made_effects.laid_apart(made, 'fx', record, read, slots, {}, str(tmp_path)) is None
    record, read, slots = _card(tmp_path, wrap=('repeat', 'repeat'))
    assert made_effects.laid_apart(made, 'fx', record, read, slots, {}, str(tmp_path)) is None
