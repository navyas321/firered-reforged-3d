"""A way out of a cave room through its west, east or south side shows: a dark doorway in the rock at a side way, the rock cut there,
and a strip of light on the floor at a south way. All places made up."""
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


def test_the_light_at_a_south_way_lies_on_the_wall_s_north_edge_where_firered_draws_it():
    """FireRed draws the light spot on the wall's tile, never on the floor (Lost Cave 12)."""
    assert make_zone.way_lights(room()) == [[4, 3, 'way_light']]
    [(_, (x0, x1, y0, y1, z0, z1))] = made_gates.parts('way_light', 1)
    (row,), _ = make_zone.ground_marks(room(), make_zone.way_lights(room()), {'r': 1.0}, Pieces())
    assert row['at'][2] + z0 == 3.0 and z1 <= 0.0 and x1 - x0 >= 0.8 and row['at'][1] > 0.9, (row, z0, z1)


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
