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

    cut = []
    monkeypatch.setattr(make_zone.made_edges, 'hollowed', lambda model, placed, boxes, grow=0.02: cut.extend(boxes) or model)
    make_zone.clear_of_gates({}, zone)
    west, east = sorted(cut)
    assert west[0] == 0.0 and 1.0 < west[1] <= 1.5 and 2.0 < west[4] < west[5] < 3.0, west
    assert 8.5 <= east[0] < 9.0 and east[1] == 10.0, east
    # BUG-5e1a7c11, the second look: a hole IN the wall's face, not a board over it. The wall's first course is one cell high: the black
    # ends under it, with rock left over it and beside it, inside the way's own cell
    shape = [box for _, box in made_gates.parts('side_niche', 1)]
    for way in dark.values():
        assert way['scale'] == [1, 1, 1] and way['at'][1] + max(b[3] for b in shape) <= 0.85, 'the dark ends at the wall\'s upper edge'
    assert min(b[0] for b in shape) >= -0.425 and max(b[1] for b in shape) <= 0.425, 'rock stands at both sides of the opening'
    for x0, x1, y0, y1, z0, z1 in (west, east):
        assert y1 <= 0.85 and z0 > 2.05 and z1 < 2.95, 'the cut is the opening\'s own: %s' % [x0, x1, y0, y1, z0, z1]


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


def test_a_side_way_is_a_dark_opening_set_in_the_wall_not_a_black_cut_out():
    """BUG-5e1a7c50, Lost Cave: Let's Go's doorway drawn black in every corner read as a flat black figure with a step and a long point. By
    rule: a dark back, sides, floor and roof shaded apart from it, an even rectangle, nothing that reaches out along the floor."""
    shape = made_gates.parts('side_niche', 1)
    names = {name for name, _ in shape}
    assert names == {'niche_back', 'niche_side', 'niche_floor', 'niche_roof'}
    bright = {name: sum(made_gates.OWN[name][:3]) for name in names}
    assert bright['niche_back'] < bright['niche_roof'] < bright['niche_side'] < bright['niche_floor'] < 150, 'dark toward the back'
    assert all(-0.425 <= box[0] < box[1] <= 0.425 and 0.0 <= box[2] < box[3] <= 0.8 and -0.5 <= box[4] < box[5] <= 0.5 for _, box in shape)


def test_every_picture_a_pale_rock_wears_is_one_the_skin_paints():
    """BUG-5e1a7c4c: the boulders of the cave's donor wear cliff002, the rocks in a line cliff001: unpainted, a white rock stood navy."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        painted = {over for row in json.load(f)['skins']['pale'] if row['picture'] == 'cliff01_01_area03' for over in row['over']}
    worn = {'cliff001_%02d_t004d01' % n for n in (1, 2, 3)} | {'cliff002_%02d_t004d01' % n for n in (1, 2, 3, 4)}
    assert worn <= painted, sorted(worn - painted)
