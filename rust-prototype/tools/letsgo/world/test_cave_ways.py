"""A way out of a cave room through its west, east or south side shows: a dark doorway in the rock at a side way, the rock cut there,
and a strip of light on the floor at a south way. All places made up."""
import json

import made_gates
import make_zone
from world import made_edges


class Pieces:
    def doorway(self, black=False):
        return ('pieces/dark.glb' if black else 'pieces/lit.glb', set(), 0.0)

    def by_rule(self, kind):
        return ('pieces/%s.glb' % kind, set(), 0, True)


def room():
    rows = ['##########', '#........#', '#........#', '##########']
    doors = [dict(id='made_up:door:%d' % n, cells=[cell], dir=way, to='made_up') for n, (cell, way) in
             enumerate((([1, 2], 'west'), ([8, 2], 'east'), ([4, 2], 'south')))]
    return dict(zone='made_up', kind='cave', width=10, height=4, cells=rows, doors=doors)


def test_a_caves_side_ways_are_open_and_dark_in_the_rock(monkeypatch):
    zone = room()
    rows, files, taken = make_zone.buildings(zone, {}, Pieces())
    dark = {r['way']: r for r in rows if r['model'] == 'pieces/side_niche.glb'}
    assert set(dark) == {'made_up:door:0', 'made_up:door:1'}
    turns = {side: turn for side, turn in made_edges.SIDES}
    assert dark['made_up:door:0']['at'][0] == 0.5 and dark['made_up:door:0']['turn'] == turns[(1, 0)], 'in the rock west, open to the room'
    assert dark['made_up:door:1']['at'][0] == 9.5 and dark['made_up:door:1']['turn'] == turns[(-1, 0)]
    assert not [r for r in rows if r['model'] == 'pieces/way_light.glb'], 'no light lies on the floor of a south way'
    assert 'pieces/side_niche.glb' in files and not taken

    assert 'side_boxes' not in zone, 'the rock is not cut: the opening lies in the wall\'s own face'


def test_a_south_way_wears_let_s_go_s_light_lying_on_its_floor_and_nothing_hangs():
    """BUG-5e1a7c4c: Let's Go's way out is a pale light on the floor, soft at its inner side, under RED's feet; our plate hung before his legs."""
    class Sheets(Pieces):
        low = {'pieces/sheet.glb': 0.005}
        def way_sheet(self):
            return 'pieces/sheet.glb', {'pieces/sheet.png'}, 5.0, 3.0
    zone = room()
    zone['heights'] = [[50] * 10 for _ in range(4)]
    assert make_zone.way_lights(zone) == [[4, 3, 'way_light']]
    rows, files = make_zone.way_sheets(zone, Sheets())
    # its north edge one cell north of the way's cell (4, 2), on that cell's floor, as wide as the way
    assert rows == [dict(model='pieces/sheet.glb', at=[4.5, 0.505, 2.5], turn=0, scale=[0.2, 1, 1])], rows
    assert files == {'pieces/sheet.glb', 'pieces/sheet.png'}
    zone['doors'][2]['cells'] = [[4, 2], [5, 2]]
    (row,), _ = make_zone.way_sheets(zone, Sheets())
    assert row['at'][0] == 5.0 and row['scale'][0] == 0.4, 'one sheet for the whole way: %s' % row
    assert not made_gates.parts.__code__.co_consts.count('way_light'), 'no plate of ours is left to stand or hang'


def test_a_cave_way_with_firereds_stair_beyond_it_keeps_the_stair():
    zone = room()
    zone['floor'] = ['          ', '          ', 's         ', '          ']
    zone['floor_kinds'] = {'s': 'stairs'}
    rows, _, _ = make_zone.buildings(zone, {}, Pieces())
    assert not any(r.get('way') == 'made_up:door:0' for r in rows)


def test_a_side_way_is_four_even_sides_of_one_black_lying_in_the_wall_s_face():
    """BUG-5e1a7c50 (12-31): the niche set in a box on the leaning wall showed six sides, a second face running to a point at the floor.
    FireRed's: a small dark opening, rock above and beside it, its foot level at the floor. One patch of the wall's own face, one black."""
    blocks = made_gates.parts('side_niche', 1)
    assert [name for name, _ in blocks] == ['niche_back'], 'one black, no second face'
    quads = blocks[0][1].quads
    corners = [c for _, four in quads for c in four]
    assert {round(c[0], 4) for c in corners} == {-0.3, 0.3}, 'two even upright sides'
    assert min(c[1] for c in corners) == -0.02 and 0.5 <= max(c[1] for c in corners) <= 0.75, 'its foot at the floor, its top under the wall\'s'
    # the made cave's wall runs back from its line (z 0.5 here, the room to +z): 0.2 at 0.37 up, 0.39 at 0.9, 0.5 at 1.0
    face = lambda y: 0.5 - (0.2 * y / 0.37 if y < 0.37 else 0.2 + 0.19 * (y - 0.37) / 0.53)
    for normals, four in quads:
        assert all(n[0] == 0 and n[2] > 0 for n in normals), 'every face looks into the room'
        for _, y, z in four:
            assert abs(z - face(max(y, 0.0)) - 0.025) < 1e-6, (y, z)
    assert made_gates.own('side_niche', 1)[0]['meshes'][0]['polys'], 'the step to its end: the piece is made'


def test_every_picture_a_pale_rock_wears_is_one_the_skin_paints():
    """BUG-5e1a7c4c: the boulders of the cave's donor wear cliff002, the rocks in a line cliff001: unpainted, a white rock stood navy."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        painted = {over for row in json.load(f)['skins']['pale'] if row['picture'] == 'cliff01_01_area03' for over in row['over']}
    worn = {'cliff001_%02d_t004d01' % n for n in (1, 2, 3)} | {'cliff002_%02d_t004d01' % n for n in (1, 2, 3, 4)}
    assert worn <= painted, sorted(worn - painted)
