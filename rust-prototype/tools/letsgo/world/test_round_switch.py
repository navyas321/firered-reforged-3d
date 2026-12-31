"""FireRed's switch in a place Let's Go lacks is its round mark in the floor, no square plate in a frame (BUG-5e1a7c76: TANOBY KEY's seven)."""
import made_gates
import make_zone


class Pieces:
    def __init__(self, plate=None):
        self.cut = plate

    def plate(self, zone):
        return self.cut

    def by_rule(self, kind):
        return kind


def test_an_added_place_marks_its_switch_round_and_a_zone_of_let_s_go_s_keeps_its_plate():
    assert make_zone.switch_piece(Pieces(), {'zone': 'tanoby_key', 'floor': ['s']}) == 'round_mark'
    assert make_zone.switch_piece(Pieces('theirs'), {'zone': 'victory', 'source': {'zone': 'd'}}) == 'theirs'
    assert make_zone.switch_piece(Pieces(), {'zone': 'victory', 'source': {'zone': 'd'}}) == 'floor_switch'


def test_the_mark_is_one_flat_face_in_sand_s_colour_cut_round_and_inside_its_cell():
    (name, box), = made_gates.parts('round_mark', 1)
    assert name == 'sand_mark' and box[2] == box[3] and -0.5 < box[0] < box[1] < 0.5 and -0.5 < box[4] < box[5] < 0.5
    picture = made_gates.SOFT[name]()
    wide, high = picture.size
    assert picture.getpixel((0, 0))[3] == 0 and picture.getpixel((wide // 2, high // 2)) == made_gates.OWN[name]
