"""A thing FireRed keeps off the way is off the way here: a ball laid where our floor is one cell wide shut what lay behind it (the Power
Plant's Thunder Stone before ZAPDOS). It moves to the nearest free cell the floor does not need. Writes only the layers."""
import json
import os

from off_table import STEPS, _whole


def clear(world, maps):
    """-> [report line]."""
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
            wide = len(place['tiles'][0])
            theirs = {(i % wide, i // wide) for i, c in enumerate(place['cells']) if not c & 0xC00}
            floor = {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c == '.'}
            floor -= {tuple(b['cell']) for b in layer.get('blocked', [])}
            moved = []
            for n in place.get('npcs', []):
                key = 'npc:%d' % n['local_id']
                cell = tuple(layer.get('cells', {}).get(key, ()))
                if not str(n.get('graphics', '')).endswith('ITEM_BALL') or cell not in floor or not _whole(theirs, tuple(n['at'])) or _whole(floor, cell):
                    continue
                held = {tuple(c) for c in layer['cells'].values()}
                seen, todo = {cell}, [cell]
                for x, z in todo:      # breadth first: the nearest one walks to
                    if (x, z) not in held and _whole(floor, (x, z)):
                        layer['cells'][key] = [x, z]
                        moved.append(key)
                        break
                    for dx, dz in STEPS:
                        to = (x + dx, z + dz)
                        if to in floor and to not in seen:
                            seen.add(to)
                            todo.append(to)
            if moved:
                said.append('%s: a thing is off the way: %s' % (layer['firered'], ', '.join(moved)))
        if len(said) > count:
            with open(path, 'w', encoding='utf-8', newline='\n') as f:
                json.dump(data, f, separators=(',', ':'))
    return said
