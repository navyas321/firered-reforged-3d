"""A way out of a cave room through its west, east or south side shows: a dark doorway in the rock at a side way, the rock cut there,
and a strip of light on the floor at a south way. All places made up."""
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
    light = [r for r in rows if r['model'] == 'pieces/way_light.glb']
    assert [(r['way'], r['at']) for r in light] == [('made_up:door:2', [4.5, 0.0, 3.0])], 'light on the floor at the wall\'s foot'
    assert {'pieces/dark.glb', 'pieces/way_light.glb'} <= files and not taken

    cut = []
    monkeypatch.setattr(make_zone.made_edges, 'hollowed', lambda model, placed, boxes, grow=0.02: cut.extend(boxes) or model)
    make_zone.clear_of_gates({}, zone)
    west, east = sorted(cut)
    assert west[0] == 0.0 and 1.0 < west[1] <= 1.5 and (west[4], west[5]) == (2.0, 3.0), west
    assert 8.5 <= east[0] < 9.0 and east[1] == 10.0, east


def test_a_cave_way_with_firereds_stair_beyond_it_keeps_the_stair():
    zone = room()
    zone['floor'] = ['          ', '          ', 's         ', '          ']
    zone['floor_kinds'] = {'s': 'stairs'}
    rows, _, _ = make_zone.buildings(zone, {}, Pieces())
    assert not any(r.get('way') == 'made_up:door:0' for r in rows)
