"""BUG-5e1a7c4c, second reader 12-31 12:52: ALTERING CAVE's round marks were lighter than its floor (1.23; FireRed's are darker, 0.81), and
a boulder on a wall's top stood black. A blot darkens the floor under it by FireRed's share; a boulder on a cave's top wears the walls'
rock, taken as many times."""
import json

import make_zone
import made_gates

# FireRed's blot over its floor, shown brightness: ALTERING CAVE 0.77, DOTTED HOLE 0.81 (its tiles)
LEAST, MOST = 0.74, 0.84


def _over_floor(x, y, picture):
    """The blot's pixel over a floor, its shown brightness over the floor's: the pieces are blended in linear light."""
    r, g, b, a = picture.getpixel((x, y))
    assert (r, g, b) == (0, 0, 0), 'a shade over the floor, whatever the floor: %s' % ((r, g, b),)
    return (1 - a / 255) ** (1 / 2.2)


def test_a_blot_darkens_the_floor_by_firereds_share():
    picture = made_gates.blot_picture(128)
    for x, y, _, _ in made_gates.BLOTS:
        ratio = _over_floor(int(x * 128), int(y * 128), picture)
        assert LEAST <= ratio <= MOST, ratio
    assert picture.getpixel((0, 0))[3] == 0


def test_a_boulder_on_a_top_wears_the_walls_rock():
    """Where a cave's walls are taken brighter than Let's Go's own (the kind's rock skin), the boulder standing on their top is too."""
    asked = []

    class Pieces:
        low = {}

        def boulder(self, donor, k, *skin, small=False):
            asked.append((donor, *skin))
            return 'pieces/x.glb', [], 1.0, False

    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    cells = ['#########'] * 6 + ['....#####']
    zone = dict(zone='made', kind='cave', width=9, height=7, cells=cells)
    for kind, skin in (('cave', 'tunnel_rock'), ('cave_altering', 'altering_rock')):
        asked.clear()
        make_zone.top_rocks(zone, kind, Pieces(), {'r': 1.0}, set())
        assert asked and set(asked) == {('r010d0101', skin)}, (kind, asked[:3])
        over = {p for r in table['skins'][skin] for p in r['over']}
        assert {'cliff002_%02d_r010d01' % n for n in (1, 2, 3)} <= over, (skin, over)
    asked.clear()      # a kind whose walls are Let's Go's own keeps its boulders so
    make_zone.top_rocks(zone, 'cave_moon', Pieces(), {'r': 1.0}, set())
    assert set(asked) == {('r004d0101',)}, asked[:3]
