"""Made-up maps with a gate in a rock face, one of each kind of piece that opens one: a cave's gate (a town's, a route's, one with the rock
a level higher than the walk, two side by side) and a way through that an arrow door walks (the dark doorway alone). Shared by the gate's
tests; all places made up."""
import pytest

import make_zone

WIDE, FACE = 11, 4      # the maps' width, and the row the doors stand in (the face's foot)


def face(*doors, kind='route', above=0):
    """(zone, zones): a face of shut rock five rows deep over a walked sand beach, a door at each column of `doors` ({column: 'cave' or
    'way'}), the rock's ground `above` levels (in FireRed's units, 100 a cell) over the beach."""
    at = dict(doors[0])
    cells = ['#' * WIDE] * FACE + [''.join('.' if x in at else '#' for x in range(WIDE))] + ['.' * WIDE] * 2
    walls = ['r' * WIDE] * FACE + [''.join(' ' if x in at else 'r' for x in range(WIDE))] + [' ' * WIDE] * 2
    heights = [[31 + above] * WIDE for _ in range(FACE)] + [[31] * WIDE for _ in range(len(cells) - FACE)]
    floor = [' ' * WIDE] * FACE + [''.join('s' if x in at else ' ' for x in range(WIDE))] + ['s' * WIDE] * 2
    listed = [dict(id='isle:door:%d' % n, cells=[[x, FACE]], to='isle_cave%d' % n, **({} if how == 'cave' else {'dir': 'north'}))
              for n, (x, how) in enumerate(sorted(at.items()))]
    zone = dict(zone='isle', kind=kind, width=WIDE, height=len(cells), cells=cells, walls=walls, heights=heights, floor=floor,
                floor_kinds={'s': 'sand'}, doors=listed)
    zones = {'isle': zone, **{d['to']: dict(kind='cave') for d in listed}}
    return zone, zones


MAPS = {
    'route_gate': lambda: face({5: 'cave'}),
    'town_gate': lambda: face({5: 'cave'}, kind='town'),
    'gate_under_a_level': lambda: face({5: 'cave'}, above=100),
    'two_gates': lambda: face({3: 'cave', 7: 'cave'}),
    'way_through': lambda: face({5: 'way'}),
}


class Gates:
    """The pieces a gate is made of, without Let's Go's files: the sizes are the gate's own as measured (make_zone's figures)."""

    def building(self, source, to, *cut):
        return 'pieces/gate.glb', set(), (-2.16, -3.16, 2.16, 0.72), 0.0, None

    def doorway(self, *a, black=False, dim=1.0):
        # (a gate's and a mound's dark is asked at the cave mouth's shade, not flat black)
        return 'pieces/%s.glb' % ('dark' if dim == make_zone.GATE_SHADE and not black else 'pale'), {'pictures/dark.ktx2'}, -1.05

    def piece(self, *a, **k):
        return None

    def triangles(self, uri):      # asked by the low-house rule of the doors a building hides
        return []


@pytest.mark.parametrize('name', sorted(MAPS))
def test_each_made_up_map_stands_its_gates(name):
    zone, zones = MAPS[name]()
    rows, _, _ = make_zone.buildings(zone, zones, Gates())
    models = sorted(r['model'] for r in rows)
    caves = sum('dir' not in d for d in zone['doors'])
    assert models.count('pieces/gate.glb') == models.count('pieces/dark.glb') == caves == len(zone.get('mouths', ()))
    assert models.count('pieces/pale.glb') == len(zone['doors']) - caves
