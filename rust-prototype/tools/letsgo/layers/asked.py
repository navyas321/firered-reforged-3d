"""Who a room draws and the cells he is spoken to or seen from, said in its layer (`bodies`) for the maker's cameras
(world/room_views.py, D-2123): the cells beside him, and a trainer's sight."""
import json
import os

from checks import FACES, SIDE_OF, _run

# FireRed's objects that are no body (a ball, a rock, a sign), and those that are a creature; every other is a person.
NO_BODY = ('ITEM_BALL', 'BOULDER', 'CUT_TREE', 'BREAKABLE_ROCK', 'PUSHABLE', 'FOSSIL', 'AMBER', 'BOOK', 'CLIPBOARD', 'TOWN_MAP', 'POKEDEX', 'METEORITE',
           'GYM_SIGN', 'SIGN', 'SEAGALLOP', 'TRUCK', 'SS_ANNE', 'RUBY', 'SAPPHIRE', 'LAPRAS_DOLL', 'INVISIBLE', 'CAMEO', 'VAR_')
CREATURES = ('POKEMON', 'PIKACHU', 'DODUO', 'JIGGLYPUFF', 'CLEFAIRY', 'PIDGEY', 'PIDGEOT', 'MEOWTH', 'SEEL', 'PSYDUCK', 'SPEAROW', 'FEAROW', 'NIDORAN',
             'NIDORINO', 'CUBONE', 'MACHOP', 'MACHOKE', 'VOLTORB', 'POLIWRATH', 'WIGGLYTUFF', 'CHANSEY', 'KABUTO', 'OMANYTE', 'SLOWPOKE', 'SLOWBRO',
             'LAPRAS', 'SNORLAX', 'ZAPDOS', 'MOLTRES', 'ARTICUNO', 'MEWTWO', 'MEW', 'DEOXYS', 'LUGIA', 'HO_OH')
ROUND = ((0, -1), (0, 1), (-1, 0), (1, 0))


def kind_of(graphics):
    name = graphics.replace('OBJ_EVENT_GFX_', '')
    if any(w in name for w in NO_BODY):
        return None
    return 'creature' if any(name == c or name.startswith(c + '_') for c in CREATURES) else 'person'


def bodies(place, layer, walked):
    """[{'cell', 'kind', 'ask'}] of the drawn people and creatures of the FireRed map `place` as `layer` stands them."""
    out = []
    for n, npc in enumerate(place.get('npcs', []), 1):
        cell, kind = layer.get('cells', {}).get('npc:%d' % n), kind_of(npc.get('graphics', ''))
        if not cell or not kind or npc.get('movement') == 'MOVEMENT_TYPE_INVISIBLE' or tuple(cell) not in walked:
            continue
        x, z = cell
        ask = [(x + dx, z + dz) for dx, dz in ROUND if (x + dx, z + dz) in walked]
        sight = int(npc.get('trainer_sight') or 0)
        if sight:      # one who turns has no facing of his own: every way he may look
            turned = {name: way for way, name in SIDE_OF.items()}.get(layer.get('faces', {}).get('npc:%d' % n))
            own = turned or FACES.get(npc.get('movement'))
            for side in [own] if own else ROUND:
                ask += [c for c in _run(walked, tuple(cell), side, sight) if c not in ask]
        out.append({'cell': list(cell), 'kind': kind, 'ask': [list(c) for c in ask]})
    return out


def lay(world, maps):
    """Writes `bodies` into the layer of every room that draws somebody."""
    said = 0
    folder = os.path.join(world, 'layers')
    for name in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
        zone_path = os.path.join(world, 'zones', name)
        if not name.endswith('.json') or not os.path.isfile(zone_path):
            continue
        with open(os.path.join(folder, name), encoding='utf-8') as f:
            layer = json.load(f)
        with open(zone_path, encoding='utf-8') as f:
            zone = json.load(f)
        place = maps.get(layer.get('firered'))
        if not place or zone.get('kind') != 'room' or not zone.get('cameras'):
            continue
        shut = {tuple(b['cell']) for b in layer.get('blocked', [])}
        walked = {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c == '.'} - shut
        found = bodies(place, layer, walked)
        if found:
            with open(os.path.join(folder, name), 'w', encoding='utf-8', newline='\n') as f:
                json.dump(dict(layer, bodies=found), f, separators=(',', ':'))
            said += 1
    return 'asked: %d rooms say who they draw' % said
