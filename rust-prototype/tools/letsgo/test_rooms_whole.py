"""design/ROOMS-WHOLE-1222.md section 3: the rooms' plans hold every FireRed thing. Reads checked-in files alone.

T1 b, floor drawings: among the cells one walks on whose metatile has no row in room-kinds.json, every 4-joined group of 6 or more whose FireRed colour lies far from the
room's commonest walked metatile is a drawing on the floor, and is named: `rug` (then it gets its row), `floor mark` or `floor`."""
import collections
import json
import os

import game_data

PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PRIMARY = 0x280
FAR = 48 / 255.0          # the distance the cave walls use
EXCEPTIONS = os.path.join(PROTO, 'tools', 'letsgo', 'rooms_whole_exceptions.json')


def _read(*path):
    with open(os.path.join(PROTO, *path), encoding='utf-8') as f:
        return json.load(f)


def _far(a, b):
    return sum((x - y) ** 2 for x, y in zip(a, b)) ** 0.5 > FAR


def floor_drawings():
    """{room: [(sorted metatiles as '123', sorted cells)]} of every group T1 b reports."""
    rows = {(r['tileset'], int(i, 16)) for r in _read('room-kinds.json')['rows'] for i in r['ids']}
    colours = _read('tile-colours.json')
    rooms = {r['map'] for r in _read('rooms.json')['rooms']}
    out = {}
    with open(game_data.data_file('world.json', PROTO), encoding='utf-8') as f:
        maps = json.load(f)['maps']
    for m in maps:
        if m.get('source') not in rooms or not m.get('indoor'):
            continue
        w = len(m['tiles'][0])
        table = colours.get('|'.join(m['tilesets']), {})
        walked = {}
        for i, v in enumerate(m['cells']):
            if m['behaviors'][i] == 0 and (v >> 10) & 3 == 0:
                walked[(i % w, i // w)] = v & 0x3FF
        if not walked:
            continue
        common = collections.Counter(walked.values()).most_common(1)[0][0]
        base = table.get(str(common))

        def drawn(cell):
            mid = walked[cell]
            tileset = m['tilesets'][1 if mid >= PRIMARY else 0]
            return (tileset, mid) not in rows and base is not None and table.get(str(mid)) is not None and _far(table[str(mid)], base)
        left = {c for c in walked if drawn(c)}
        while left:
            group, todo = set(), [left.pop()]
            while todo:
                x, z = todo.pop()
                group.add((x, z))
                for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                    if n in left:
                        left.remove(n)
                        todo.append(n)
            if len(group) >= 6:
                out.setdefault(m['source'], []).append((sorted({'%03x' % walked[c] for c in group}), sorted(group)))
    return out


def test_every_drawing_on_a_rooms_floor_is_named():
    named = _read('tools', 'letsgo', 'rooms_whole_exceptions.json')['floor_drawings']
    assert all(e['is'] in ('floor mark', 'floor') and e['why'] for e in named), 'a rug gets its row in room-kinds-names.txt, never an exception'
    found = floor_drawings()
    held = {(room, mid) for e in named for room, mids in e['rooms'].items() for mid in mids}
    unnamed = {}
    for room, groups in found.items():
        for mids, cells in groups:
            rest = [mid for mid in mids if (room, mid) not in held]
            if rest:
                unnamed.setdefault(' '.join(rest), []).append('%s (%d cells from %s)' % (room, len(cells), list(cells[0])))
    assert not unnamed, 'floor drawings nobody named:\n' + '\n'.join('%s: %s' % (k, ', '.join(v)) for k, v in sorted(unnamed.items()))
    seen = {(room, mid) for room, groups in found.items() for mids, _ in groups for mid in mids}
    assert held <= seen, 'named and no longer found, put away: %s' % sorted(held - seen)


def test_a_rug_no_model_holds_is_made_with_its_border_in_firereds_colours(tmp_path):
    """ROOMS-WHOLE rule 3, the step run to its end: the nine metatiles of a house's rug round a table are the rug's cells, and with no carpet of Let's Go's the piece is made."""
    import import_letsgo_rooms as R
    import room_cover
    table = _read('room-kinds.json')
    info = table['kinds']['rug']
    ring = [0x123, 0x124, 0x125, 0x12b, 0x128, 0x12d, 0x133, 0x134, 0x135]
    floor = 0x109
    rows = [[floor] * 5] + [[floor, *ring[k:k + 3], floor] for k in (0, 3, 6)] + [[floor] * 5]
    world = dict(source='Made_Up', tiles=['.....', '.....', '..X..', '.....', '.....'], cells=[c for row in rows for c in row], behaviors=[0] * 25,
                 tilesets=['primary/building', 'secondary/generic_building_1'])
    kinds, _ = R.room_kinds(world, table, [])
    assert 'rug' in kinds
    assert R.made_when_unfound(info, 'rug', False) and R.maker_for(info, 'rug') == 'rug'
    assert R.made_instead_of_anywhere('rug', 'anywhere', 'cover', False, False) and not R.made_instead_of_anywhere('rug', 'anywhere', 'cover', False, True)
    assert 'rug' in R.COLOURED
    out = str(tmp_path / 'rug.glb')
    size, ys = R.MAKERS['rug'](out, 3.0, 2.0, colour=(0.2, 0.3, 0.6), centre=(0.5, 0.6, 0.9))
    assert os.path.exists(out) and abs(size[0] - 3.0) < 1e-6 and abs(size[2] - 2.0) < 1e-6 and ys[1] <= 0.013
    j = room_cover._glb_prims(out)[0]
    assert [m['name'] for m in j['materials']] == ['border', 'field']


def test_the_rugs_middle_colour_is_the_cell_nearest_its_middle():
    import import_letsgo_rooms as R
    cells = [(x, z) for x in range(3, 9) for z in range(3, 7) if not (5 <= x <= 6 and 4 <= z <= 5)]
    assert R.middle_cell(cells) == min(cells, key=lambda c: ((c[0] - 5.5) ** 2 + (c[1] - 4.5) ** 2, c))
    assert R.middle_cell([(2, 2)]) == (2, 2)


def test_one_islands_network_machine_is_made_as_firereds_tall_machine():
    """ROOMS-WHOLE rule 6: Let's Go has no such machine (its stand-in read as a white tub), so that one room's is made; other rooms' are searched as before."""
    import import_letsgo_rooms as R
    kind = _read('room-kinds.json')['kinds']['network machine']
    here = R.scoped(kind, 'OneIsland_PokemonCenter_1F')
    assert here.get('made') == 'network' and here['made'] in R.MADE_KINDS and 'network' in R.MAKERS
    assert 'made' not in R.scoped(kind, 'SilphCo_1F')
