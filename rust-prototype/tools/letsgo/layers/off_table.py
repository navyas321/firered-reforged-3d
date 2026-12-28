"""Blind spot 6 of the story proof: a thing moved off its table. A reading of made files (nothing is refused or changed by it):
`python -I off_table.py <world folder>` (holds assets/letsgo/world and data/world.json) lists what is to be looked at."""
import glob
import json
import os
import re
import sys


# the last word of a part that holds a thing: `balltable7` is a table (acts.py HOLDERS names whole words only)
# FireRed's small things (a person or a Pokemon on a shut cell is not one: a clerk, a sleeper, one in a tree line)
THINGS = ('ITEM_BALL', 'POKEDEX', 'TOWN_MAP', 'SAPPHIRE', 'RUBY', 'OLD_AMBER', 'FOSSIL', 'CLIPBOARD', 'BOOK')
HOLDS = ('table', 'desk', 'counter', 'kitchen', 'kitchenset', 'shelf', 'showcase', 'machine')


def off(place, layer, zone):
    """[(local id, graphics, made cell)] of what FireRed has on a shut cell beside floor and the made zone on no part that holds it."""
    tiles = place['tiles']
    floor = lambda x, y: 0 <= y < len(tiles) and 0 <= x < len(tiles[y]) and tiles[y][x] == '.'
    held = {tuple(c) for f in zone.get('furniture', []) if any(w.endswith(HOLDS) for w in re.findall('[a-z]+', f['name'].lower().split('/')[-1]))
            for c in f['cells']}
    out = []
    for n in place.get('npcs', []):
        x, y = n['at']
        if not str(n['graphics']).endswith(THINGS) or floor(x, y) or not any(floor(x + dx, y + dy) for dx, dy in ((0, 1), (0, -1), (1, 0), (-1, 0))):
            continue
        cell = layer.get('cells', {}).get('npc:%d' % n['local_id'])
        if cell is not None and tuple(cell) not in held:
            out.append((n['local_id'], n['graphics'], tuple(cell)))
    return out


LIES_ON = 'what the thing lies on'      # layers/plan.py's word for a cell the maker stands a table in (make_zone.LIES_ON)
STEPS = ((1, 0), (-1, 0), (0, 1), (0, -1))
TOPS = {'stone_stand': 0.26}      # how high the thing lies on its stand, over the floor (made_gates.parts 'stone_socket')
# What FireRed's own picture shows under a thing: (the place's second tileset, the metatile on the thing's cell) -> the kind of stand the maker
# lays (make_zone.STANDS). Read from the tiles: the Museum's amber on its display stand, the clipboards on their tables, the two gems on a
# flat stone.
KINDS = {('museum', 688): 'display_stand', ('pokemon_center', 669): 'round_table', ('generic_building_1', 297): 'table',
         ('generic_building_1', 200): 'table', ('mt_ember', 852): 'stone_stand', ('navel_rock', 839): 'stone_stand'}


def kind_of(place, ident):
    """The kind of stand FireRed shows under person `ident` of `place`, or None."""
    for n in place.get('npcs', []):
        if n['local_id'] == ident and len(place.get('tilesets') or ()) > 1:
            x, y = n['at']
            return KINDS.get((place['tilesets'][1].split('/')[-1], place['cells'][y * len(place['tiles'][0]) + x] & 0x3FF))
    return None


def _whole(floor, cell):
    """Whether the floor without `cell` stays joined among the cells beside it."""
    rest = floor - {cell}
    beside = [(cell[0] + dx, cell[1] + dy) for dx, dy in STEPS if (cell[0] + dx, cell[1] + dy) in rest]
    if not beside:
        return False
    reached, todo = {beside[0]}, [beside[0]]
    while todo:
        x, y = todo.pop()
        for dx, dy in STEPS:
            to = (x + dx, y + dy)
            if to in rest and to not in reached:
                reached.add(to)
                todo.append(to)
    return set(beside) <= reached


def _read_from(layer):
    """[(the cells a thing is read or pressed from)] of a layer: what answers A from the south alone, and every sign."""
    import acts
    import cells      # (late: the reading above runs alone, under -I)
    out = []
    for a in layer.get('acts', []):
        if a['behavior'] in cells.ANSWERS:
            x, y = a['cell']
            out.append([(x, y + 1)] if a['behavior'] in acts.FACING_NORTH else [(x + dx, y + dy) for dx, dy in STEPS])
    for key, (x, y) in layer.get('cells', {}).items():
        if key.startswith('sign:'):
            out.append([(x + dx, y + dy) for dx, dy in STEPS])
    return out


def stand_under(world, maps):
    """A thing off() names that would lie on the made floor: its cell is shut and the maker stands a table there, unless the floor would part, or a thing would
    be left with no cell to be read from.
    (On a shut cell it is drawn on the top of what stands there.) -> [report line]."""
    said = []
    for name in sorted(os.listdir(os.path.join(world, 'layers'))):
        path = os.path.join(world, 'layers', name)
        if not name.endswith('.json'):
            continue
        with open(path, encoding='utf-8') as f:
            data = json.load(f)
        count = len(said)
        for layer in [data] + data.get('also', []):
            zone_path = os.path.join(world, 'zones', '%s.json' % layer.get('zone'))
            place = maps.get(layer.get('firered'))
            if not place or not place.get('tiles') or not os.path.exists(zone_path):
                continue
            with open(zone_path, encoding='utf-8') as f:
                zone = json.load(f)
            walked = {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c == '.'}
            stood = []
            for ident, _, cell in off(place, layer, zone):
                rows = layer.setdefault('blocked', [])
                here = [b for b in rows if tuple(b['cell']) == cell]
                kind = kind_of(place, ident)
                if (cell not in walked and not kind) or any(b['what'] not in ('under',) for b in here):
                    continue
                left = walked - {tuple(b['cell']) for b in rows}
                if cell in walked and not here and (not _whole(left, cell) or any(cell in r and not left.intersection(r) - {cell} for r in _read_from(layer))):
                    continue
                layer['blocked'] = [b for b in rows if tuple(b['cell']) != cell] + [dict({'cell': list(cell), 'what': LIES_ON}, **({'piece': kind} if kind else {}))]
                stood.append('npc:%d' % ident)
            if stood:
                said.append('%s: a stand is made under %s' % (layer['firered'], ', '.join(stood)))
        if len(said) > count:
            with open(path, 'w', encoding='utf-8', newline='\n') as f:
                json.dump(data, f, separators=(',', ':'))
    return said


def main(folder):
    made = os.path.join(folder, 'assets', 'letsgo', 'world')
    with open(os.path.join(folder, 'data', 'world.json'), encoding='utf-8') as f:
        places = {m['id']: m for m in json.load(f)['maps']}
    count = 0
    for path in sorted(glob.glob(os.path.join(made, 'layers', '*.json'))):
        with open(path, encoding='utf-8') as f:
            layer = json.load(f)
        zone_path = os.path.join(made, 'zones', os.path.basename(path))
        if not os.path.exists(zone_path):
            continue
        with open(zone_path, encoding='utf-8') as f:
            zone = json.load(f)
        for one in [layer] + layer.get('also', []):
            if one.get('firered') in places:
                for ident, graphics, cell in off(places[one['firered']], one, zone):
                    count += 1
                    print('%s person %d (%s) stands on %s,%s: no part that holds it' % (one['firered'], ident, graphics, cell[0], cell[1]))
    print('%d to be looked at' % count)


if __name__ == '__main__':
    main(sys.argv[1])
