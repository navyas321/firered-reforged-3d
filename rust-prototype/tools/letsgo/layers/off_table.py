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
