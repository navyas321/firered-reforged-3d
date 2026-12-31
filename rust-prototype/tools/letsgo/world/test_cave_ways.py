import json
"""A way out of a cave room through its west, east or south side shows: a dark doorway in the rock at a side way, the rock cut there,
and a strip of light on the floor at a south way. All places made up."""
import shutil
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
    dark = {r['way']: r for r in rows if r['model'] == 'pieces/dark.glb'}
    assert set(dark) == {'made_up:door:0', 'made_up:door:1'}
    turns = {side: turn for side, turn in made_edges.SIDES}
    assert dark['made_up:door:0']['at'][0] == 0.5 and dark['made_up:door:0']['turn'] == turns[(1, 0)], 'in the rock west, open to the room'
    assert dark['made_up:door:1']['at'][0] == 9.5 and dark['made_up:door:1']['turn'] == turns[(-1, 0)]
    assert not [r for r in rows if r['model'] == 'pieces/way_light.glb'], 'no light lies on the floor of a south way'
    assert 'pieces/dark.glb' in files and not taken

    cut = []
    monkeypatch.setattr(make_zone.made_edges, 'hollowed', lambda model, placed, boxes, grow=0.02: cut.extend(boxes) or model)
    make_zone.clear_of_gates({}, zone)
    west, east = sorted(cut)
    assert west[0] == 0.0 and 1.0 < west[1] <= 1.5 and 2.0 < west[4] < west[5] < 3.0, west
    assert 8.5 <= east[0] < 9.0 and east[1] == 10.0, east
    # BUG-5e1a7c11, the second look: a hole IN the wall's face, not a board over it. The wall's first course is one cell high: the black
    # ends under it, with rock left over it and beside it, inside the way's own cell
    for way in dark.values():
        top = way['at'][1] + make_zone.DARK_TALL * way['scale'][1]
        assert top <= 0.85, 'the black ends at the wall\'s upper edge: %s' % top
        assert way['scale'][0] <= 0.85, 'rock stands at both sides of the opening: %s' % way['scale'][0]
    for x0, x1, y0, y1, z0, z1 in (west, east):
        assert y1 <= 0.85 and z0 > 2.05 and z1 < 2.95, 'the cut is the opening\'s own: %s' % [x0, x1, y0, y1, z0, z1]


def test_the_light_at_a_south_way_lies_on_the_wall_s_north_edge_where_firered_draws_it():
    """FireRed draws the light spot on the wall's tile, never on the floor (Lost Cave 12)."""
    assert make_zone.way_lights(room()) == [[4, 3, 'way_light']]
    [(_, (x0, x1, y0, y1, z0, z1))] = made_gates.parts('way_light', 1)
    (row,), _ = make_zone.ground_marks(room(), make_zone.way_lights(room()), {'r': 1.0}, Pieces())
    # the wall's face slopes over its cell's north half: the light lies flat on the level top past it, never over the way's own cell
    assert row['at'][2] + z0 >= 3.5 and row['at'][2] + z1 <= 4.0 and x1 - x0 >= 0.8 and row['at'][1] > 0.9 and y1 - y0 < 0.02, (row, z0, z1)


def test_the_light_at_a_south_way_in_a_room_with_a_low_sill_lies_on_the_sill():
    """The Tanoby chambers' south wall is a sill a quarter cell high: the light hung three quarters of a cell over it."""
    sills = make_zone.way_sills(room(), {'room_wall': ['a_zone', 'a_material', 1.0]})
    assert sills == {(4, 3): 0.24}
    assert make_zone.way_sills(room(), {}) == {}
    (row,), _ = make_zone.ground_marks(room(), make_zone.way_lights(room()), {'r': 1.0}, Pieces(), sills)
    assert row['at'][1] == 0.244, row


def test_the_light_at_a_south_way_is_soft_all_round_and_wider_towards_the_way():
    picture = made_gates.light_picture()
    alpha = picture.getchannel('A')
    wide, deep = alpha.size      # the picture's left end lies north (towards the way), its top west
    edges = [alpha.getpixel((x, y)) for x in range(wide) for y in (0, deep - 1)] + [alpha.getpixel((x, y)) for y in range(deep) for x in (0, wide - 1)]
    assert max(edges) <= 8 and alpha.getextrema()[1] >= 150, (max(edges), alpha.getextrema())
    across = lambda x: sum(alpha.getpixel((x, y)) > 20 for y in range(deep))
    assert across(wide // 4) > across(wide * 3 // 4) > 0
    model, _, folder = made_gates.own('way_light', 1)
    shutil.rmtree(folder, ignore_errors=True)
    assert [m['values'] for m in model['materials']] == [{'BlendMode': 5}]


def test_a_cave_way_with_firereds_stair_beyond_it_keeps_the_stair():
    zone = room()
    zone['floor'] = ['          ', '          ', 's         ', '          ']
    zone['floor_kinds'] = {'s': 'stairs'}
    rows, _, _ = make_zone.buildings(zone, {}, Pieces())
    assert not any(r.get('way') == 'made_up:door:0' for r in rows)


def test_every_picture_a_pale_rock_wears_is_one_the_skin_paints():
    """BUG-5e1a7c4c: the boulders of the cave's donor wear cliff002, the rocks in a line cliff001: unpainted, a white rock stood navy."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        painted = {over for row in json.load(f)['skins']['pale'] if row['picture'] == 'cliff01_01_area03' for over in row['over']}
    worn = {'cliff001_%02d_t004d01' % n for n in (1, 2, 3)} | {'cliff002_%02d_t004d01' % n for n in (1, 2, 3, 4)}
    assert worn <= painted, sorted(worn - painted)
