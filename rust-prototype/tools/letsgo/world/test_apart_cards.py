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
    # (a tiling first picture is no shape: its scale alone bakes, a slide is another matter: the last test)
    record, read, slots = _card(tmp_path, places=[{}, {'times': [0.5, 0.5]}], wrap=('repeat', 'repeat'))
    assert made_effects.laid_apart(made, 'fx', record, read, slots, {}, str(tmp_path)) is None


def _shifted(tmp_path, worn=True, repeat=(1, 1)):
    """A card whose program reads its first picture only to shift where its sheet (the second) is read."""
    (tmp_path / 'pictures').mkdir(exist_ok=True)
    (tmp_path / 'made' / 'pictures').mkdir(parents=True, exist_ok=True)
    slots = []
    for k, name in enumerate(('map', 'sheet', 'mask')):
        Image.new('RGBA', (8, 8), (100, 100, 100, 200)).save(tmp_path / 'pictures' / (name + '.png'))
        slots.append(dict(slot=k, picture=name, file=name, wrap=['repeat', 'repeat'], cells=4 if k == 1 else 1,
                          across=2 if k == 1 else 1, down=2 if k == 1 else 1, frames=2 if k == 1 else 1, repeat=list(repeat)))
    record = dict(name='mist', blend='over', picture=dict(file='pictures/sheet.png', across=2, down=2, frames=2))
    if worn:
        record.update(shift=[0.05, 0.05])
        record['picture']['second'] = dict(file='pictures/map.png', across=1, down=1, frames=1)
        record['picture']['third'] = dict(file='pictures/mask.png', across=1, down=1, frames=1)
    places = [{'slide': [0.0, 0.5], 'times': [3.0, 3.0]}, {}, {'slide': [0.0, 0.25]}]
    return record, dict(said={}, places=places, shift=[0.05, 0.05], bend_over=[[0.0, 1.0]]), slots, places


def test_a_shifting_card_takes_each_picture_s_place_in_the_order_it_wears_them(tmp_path):
    record, read, slots, places = _shifted(tmp_path)
    got = made_effects.laid_apart(made, 'fx', record, read, slots, {}, str(tmp_path))
    assert got['places'] == [places[1], places[0], places[2]], "the sheet is worn first, the map second: their places go with them"
    assert got['picture']['file'] == 'pictures/sheet.png', 'nothing is baked into the sheet: the player wears the third itself'


def test_a_shifting_card_whose_sheet_lies_in_another_file_is_built_the_same_way(tmp_path):
    record, read, slots, places = _shifted(tmp_path, worn=False)
    got = made_effects.laid_apart(made, 'fx', record, read, slots, {}, str(tmp_path))
    assert got['picture']['file'] == 'pictures/sheet.png' and got['shift'] == [0.05, 0.05]
    assert got['picture']['second']['file'] == 'pictures/map.png' and got['picture']['third']['file'] == 'pictures/mask.png'
    assert got['places'] == [places[1], places[0], places[2]]


def test_a_picture_drawn_twice_under_a_shift_is_left_as_it_was(tmp_path):
    record, read, slots, _places = _shifted(tmp_path, repeat=(2, 1))
    assert made_effects.laid_apart(made, 'fx', record, read, slots, {}, str(tmp_path)) is None


def test_any_card_of_two_pictures_with_a_slide_is_kept_apart(tmp_path):
    places = [{}, {'slide': [0.0, 0.5]}]
    record, read, slots = _card(tmp_path, places=places, wrap=('clamp', 'clamp'))
    slots = [slots[0], dict(slots[1], wrap=['mirror', 'mirror'])]
    got = made_effects.laid_apart(made, 'fx', record, read, slots, {}, str(tmp_path))
    assert got['places'] == places and got['picture']['second']['file'] == 'pictures/grain.png'


def test_every_sliding_card_of_a_made_up_list_comes_out_apart(tmp_path):
    kinds = {
        'a shape under a grain': _card(tmp_path, places=[{}, {'slide': [0.0, 0.5]}]),
        'a tiling first picture': _card(tmp_path, places=[{'slide': [0.5, 0.0]}, {}], wrap=('repeat', 'repeat')),
    }
    cards = {kind: (record, read, slots) for kind, (record, read, slots) in kinds.items()}
    for kind, worn in (('a shifted card', True), ('a shifted card with its sheet elsewhere', False)):
        record, read, slots, _places = _shifted(tmp_path, worn=worn)
        cards[kind] = (record, read, slots)
    for kind, (record, read, slots) in cards.items():
        got = made_effects.laid_apart(made, 'fx', record, read, slots, {}, str(tmp_path))
        assert got is not None and any('slide' in place for place in got['places']), kind
        assert 'second' in got['picture'], kind


def test_a_shifting_card_s_third_picture_joins_as_the_file_says(tmp_path):
    for worn in (True, False):
        record, read, slots, _places = _shifted(tmp_path, worn=worn)
        read['said'] = {'_ColorTexture2BlendType': 1, '_AlphaTexture2BlendType': 0, '_AlphaTexture2Channel': 1}
        third = made_effects.laid_apart(made, 'fx', record, read, slots, {}, str(tmp_path))['picture']['third']
        assert third['colour_join'] == 'add' and 'join' not in third, 'added where the file adds, not multiplied'
        with Image.open(tmp_path / third['file']) as img:
            assert img.convert('RGBA').getpixel((1, 1))[3] == 100, "its see-through by the file's own channel (red)"
