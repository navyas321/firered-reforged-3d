"""Step 3 of the made world (import_letsgo_world.py): the places FireRed has and Let's Go lacks. A file of its own: it is in the key of the
kept layers (read_cache.LAID), and the stage's own file, edited at nearly every push of a world tool, is in no key."""
import json
import os


# FireRed's maps that are no place of the world: a Center's upper floor (the owner's design: nothing is made of it), and Saffron_Connection,
# the city's edge as routes 5, 7 and 8 show it past their gate houses: no warp, nobody on it, and no walk reaches it (the gates stand between,
# and their far doors open into Saffron itself, which Let's Go has)
NO_PLACE = ('saffron_connection',)


def added(world, data, say):
    """The places FireRed has and Let's Go lacks (layers/added/make.py `write`), a room Let's Go has a twin of as a copy of that room."""
    import alias
    import wall_kinds
    from added import copy, make as maker_of_added
    from world import added_cells, skirt
    from world.read import light_keys
    with open(os.path.join(data, 'world.json'), encoding='utf-8') as f:
        game = json.load(f)
    with open(os.path.join(data, 'field.json'), encoding='utf-8') as f:
        field = json.load(f)
    maps, table, zones = {m['id']: m for m in game['maps']}, alias.read(), {}
    for name in table.files:
        path = os.path.join(world, 'zones', name + '.json')
        if os.path.isfile(path):
            with open(path, encoding='utf-8') as f:
                zones[name] = json.load(f)
    lacking = [name for name in maps if name not in table.zone_of and not name.endswith('_center_2f') and name not in NO_PLACE]
    known = {name: maps[name] for name in table.zone_of if name in maps}
    rooms = {}
    for name in lacking:
        source = copy.source_of(maps[name], known, table.zones_of, zones)
        if source and not name.endswith('_elevator'):
            rooms[name] = zones[source]
    heals = {r['map']: (r['x'], r['y']) for r in game.get('respawns', [])}
    faults = maker_of_added.write(world, [maps[name] for name in lacking], {'floor': 'ground', 'light': 'room'}, field, rooms, heals)
    with open(os.path.join(world, 'lights.json'), encoding='utf-8') as f:
        sets = json.load(f)['sets']
    open_air = []
    for name in lacking:
        path = os.path.join(world, 'zones', name + '.json')
        if name not in rooms and os.path.isfile(path):
            with open(path, encoding='utf-8') as f:
                if json.load(f)['kind'] in ('town', 'route'):
                    open_air.append(maps[name])
    topped = wall_kinds.tops(open_air)      # the tiles of a mass of rock's flat top, by these places' own cells
    for name in lacking:      # each added place: the light of its kind, and what FireRed draws on each blocked cell of an open-air one (the maker's edges)
        path = os.path.join(world, 'zones', name + '.json')
        if not os.path.isfile(path):
            continue
        with open(path, encoding='utf-8') as f:
            zone = json.load(f)
        zone.update(light_keys(zone['kind'], sets))
        if name not in rooms and zone['kind'] in ('town', 'route'):
            zone['walls'] = wall_kinds.of(maps[name], zone['cells'])
            zone['tops'] = wall_kinds.top_rows(maps[name], zone['cells'], topped)
        if name not in rooms and zone['kind'] in skirt.OUTDOOR and (block := wall_kinds.border(maps[name], game['metatile_attributes'])):
            zone['border'] = block      # what FireRed draws past its edge (world/skirt.py past)
        if name not in rooms:      # its ground's kind, its heights and a cave's walls, by FireRed's own cells (world/added_cells.py)
            zone = added_cells.applied(maps[name], zone)
        with open(path, 'w', encoding='utf-8') as f:
            json.dump(zone, f)
    say('world: %d places Let\'s Go lacks made (%d of them copies of its rooms), %d with a fault' % (len(lacking), len(rooms), len(faults)))
    for name, found in faults.items():
        say('world: %s: %s' % (name, found[0]))
