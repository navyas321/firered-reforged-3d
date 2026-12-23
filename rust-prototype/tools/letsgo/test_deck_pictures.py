"""All piers by one rule, 3c and 3d: wood wears the planks, stone the pier's stone, and no face the lawn: Vermilion's made deck took its sides from a part
named `block01_area09_grass01_com`, which wears leaves."""
from PIL import Image

import deck
import stand_in

COLOURS = {'roadbrige01_area09': (150, 90, 40), 'asphalt01_area02': (60, 60, 70), 'tile03_01_area09': (110, 110, 115),
           'block01_area09_grass01_com': (40, 200, 40)}


def test_no_face_wears_the_lawn_and_stone_wears_stone(tmp_path):
    pics, faces = {}, {}
    for n, (name, colour) in enumerate(sorted(COLOURS.items())):
        pics[name] = str(tmp_path / (name + '.png'))
        Image.new('RGB', (8, 8), colour).save(pics[name])
        faces[name] = [[(n, 0.0, 0.0), (n + 1, 0.0, 0.0), (n + 1, 0.0, 1.0), (n, 0.0, 1.0)]]
    model = stand_in.write_faces(str(tmp_path / 'm.glb'), faces, pics, {k: 1.0 for k in faces})
    (tmp_path / 'work').mkdir()
    png, _ = deck.pictures([model], str(tmp_path / 'work'))
    # (a picture may be the KTX2 the model holds, its colours a step or two off: each is named by the nearest of the four)
    near = lambda c: min(COLOURS.values(), key=lambda k: sum((a - b) ** 2 for a, b in zip(k, c)))
    got = {k: near(stand_in.picture_rgba(v).getpixel((0, 0))[:3]) for k, v in png.items()}
    assert got['floor_deck'] == COLOURS['roadbrige01_area09'] and got['floor_deck@stone'] == COLOURS['asphalt01_area02'], got
    assert got['deck_side'] == got['deck_kerb'] == COLOURS['tile03_01_area09'], got
