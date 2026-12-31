"""The free ladder (second reader 12-31 12:46, ICEFALL CAVE B1F (10,12)): FireRed draws a rock behind some ways up, the maker floored that
rock's cell and stood a rock half a cell high on it, and Let's Go's ladder leaned on nothing. Let's Go's stand at a wall's or a ledge's
edge: the cell behind a way up stays wall, and FireRed's rock stands on it."""
import make_zone


class Pieces:
    low = {}

    def boulder(self, source, n, skin=None, small=False):
        return 'pieces/b.glb', set(), 1.0, False

    def part(self, source, name):
        return 'pieces/b.glb', set(), 1.0, False


def _zone(under):
    cells = ['######', '##...#', '#.#..#', '#....#', '######']
    return dict(zone='z', kind='cave', width=6, height=5, cells=cells, boulders=[[2, 2, 1, 1]], heights=[[50] * 6] * 5,
                floor=['ffffff', 'ffffff', 'ffxfff', 'ff' + under + 'fff', 'ffffff'], floor_kinds={'f': 'cave', 'x': 'rock', 'u': 'ladder_up'})


def test_the_cell_behind_a_way_up_stays_wall_with_firered_s_rock_on_it():
    zone = _zone('u')
    assert make_zone.under_boulders(zone)[2] == 'ffxfff' and make_zone.boulder_heights(zone)[2][2] == 50
    rows, _, taken = make_zone.mounds(zone, 'cave_seafoam', Pieces(), lambda line: None)
    rocks = [r for r in rows if r['at'][0] == 2.5 and r['at'][2] == 2.5]
    assert (2, 2) not in taken and rocks and all(r['at'][1] == 1.5 for r in rocks), (rows, taken)


def test_a_rock_with_no_way_up_before_it_stands_on_the_floor_as_it_did():
    zone = _zone('f')
    assert make_zone.under_boulders(zone)[2] == 'ffffff'
    rows, _, taken = make_zone.mounds(zone, 'cave_seafoam', Pieces(), lambda line: None)
    assert (2, 2) in taken and [r['at'][1] for r in rows if r['at'][0] == 2.5 and r['at'][2] == 2.5] == [0.5]


def test_firered_s_own_lump_behind_a_way_up_stands_on_the_wall_too(monkeypatch):
    """Icefall's lumps are of its own ice (dress.json `stone`): that rock is stood by another branch."""
    import json
    with open(make_zone.DRESS, encoding='utf-8') as f:
        stone = json.load(f)['kinds']['cave_seafoam']['stone']
    zone = dict(_zone('u'), tileset=stone['sets'][0])
    rows, _, taken = make_zone.mounds(zone, 'cave_seafoam', Pieces(), lambda line: None)
    assert (2, 2) not in taken and [r['at'][1] for r in rows if r['at'][0] == 2.5 and r['at'][2] == 2.5] == [1.5]
