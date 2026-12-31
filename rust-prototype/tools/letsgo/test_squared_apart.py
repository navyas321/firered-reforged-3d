"""BUG-5e1a7c3e, what was left of it: a card worn as two or three pictures lost what its program squares. Laid apart it kept the
words and squared nothing; shifting, the squares of the seen picture (slot 1) went to the map (slot 0)."""
from PIL import Image

from moves import made
from test_move_made import _shifting, _sky

GREY, SQUARE = (128, 128, 128, 128), (64, 64, 64, 64)


def _grey(folder, *names):
    (folder / 'pictures').mkdir(exist_ok=True)
    for name in names:
        Image.new('RGBA', (8, 8), GREY).save(folder / 'pictures' / name)


def _pixel(folder, one):
    with Image.open(folder / one['file']) as img:
        return img.convert('RGBA').getpixel((4, 4))


def test_a_card_laid_apart_keeps_its_program_s_squares(tmp_path):
    for words, first, second in (({'colour_squared': [1]}, GREY, SQUARE[:3] + (128,)),
                                 ({'squared': True, 'squared_slots': [0]}, SQUARE, GREY),
                                 ({'colour_squared': [0, 1]}, SQUARE[:3] + (128,), SQUARE[:3] + (128,))):
        files, before, manifest, infos = _sky(tmp_path, **words)
        _grey(tmp_path, 'flow.png', 'shut.png')
        made.apart(files, before, manifest, infos, str(tmp_path))
        e = files['f.ptcl'][0]
        assert (_pixel(tmp_path, e['picture']), _pixel(tmp_path, e['picture']['second'])) == (first, second), words
        assert not {'squared', 'squared_slots', 'colour_squared'} & set(e), words


def test_a_shifting_card_squares_the_pictures_its_program_squares_each_in_its_own_place(tmp_path):
    colour = SQUARE[:3] + (128,)
    for slots, seen, map_ in (([1], colour, GREY), ([0], GREY, colour), ([0, 1], colour, colour)):
        e = _shifting()[0]
        _grey(tmp_path, 'flame.png', 'map.png')
        e['colour_squared'] = slots
        made.lay({'f.ptcl': [e]}, {'f.ptcl': {}}, str(tmp_path))
        assert (_pixel(tmp_path, e['picture']), _pixel(tmp_path, e['picture']['second'])) == (seen, map_), slots
