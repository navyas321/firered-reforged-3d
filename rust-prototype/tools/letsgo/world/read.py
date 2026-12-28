"""The world's reader, its one entry point: make(romfs, out) writes index.json, lights.json and zones/<zone>.json (FORM.md).

    python -m world.read <out folder> [zone ... | --all]      (from tools/letsgo; Let's Go's folder from FIRERED_LETSGO_ROMFS)"""
import json
import os
import re
import sys

import numpy as np

from . import furniture, gfbcol, grid, haze, moved, placing, searocks, sightline, source, spots, terrace, zones

WAVE0 = ('town001', 'road001', 't001r0101', 't001r0102', 't001r0201', 't001r0301')
START = 't001r0102'                                     # the bedroom: a walk of the world alone begins here
LISTS = tuple(spots.KINDS) + (placing.EFFECTS, placing.FOG, placing.SOUNDS, placing.CAMERAS)


def kind_of(zone, where):
    """What a zone is, from how Let's Go names it."""
    for stem, kind in (('town', 'town'), ('forest', 'wood'), ('road', 'route'), ('sea', 'route'), ('safari', 'route'), ('gogo', 'route')):
        if zone.startswith(stem):
            return kind
    letter = re.match(r'[a-z]\d{3}(gym|fs|pc|champ|[a-z])', zone)
    return {'d': 'cave', 'g': 'gate'}.get(letter.group(1) if letter else None, 'room')


def all_zones(romfs):
    """Every zone of Let's Go's name table that the files hold a zone box for."""
    out = []
    for name in sorted(source.zone_names(romfs).values()):
        if name.startswith('test_'):                    # the game's own test rooms
            continue
        try:
            source.locate(romfs, name)
        except zones.WorldError:
            continue
        out.append(name)
    return out


def light_of(kind):
    return {'room': 'room', 'gate': 'room', 'cave': 'dungeon'}.get(kind, 'default')


def directions(light_set):
    """Where a light set's lights travel, as the zone's file says them."""
    return {'directed': [d['toward'] for d in light_set['directed']], 'shadow': light_set['shadow']['toward']}


# The share of full daylight a kind of place is drawn at (`light_level`). Let's Go's three light sets are all white and no file of it dims a cave:
# no ambient, colour or fog. Its own picture does (Mt. Moon's floor 97,83,64 against ours lit whole, 165,143,111: 0.30 of the light in each channel).
LEVELS = {'cave': 0.3}


# Zones Let's Go's name numbers as a room that lie under the open sky: Vermilion's dock, where the S.S. Anne is moored.
OPEN_AIR = ('t006r0301',)


def light_keys(kind, sets, zone=None):
    """What a zone's file says of its light: the set's name, its directions and how much of full daylight the place has."""
    light = 'default' if zone in OPEN_AIR else light_of(kind)
    return {'light': light, 'toward': directions(sets[light]), 'light_level': LEVELS.get(kind, 1.0)}


def _write(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path + '.part', 'w', encoding='utf-8', newline='\n') as f:
        json.dump(data, f, separators=(',', ':'))
    os.replace(path + '.part', path)


def _reaches(floor, frame):
    """Whether any of the floor's triangles lies over the frame."""
    x0, z0 = frame['origin'][0] * zones.CELL, frame['origin'][1] * zones.CELL
    x1, z1 = x0 + frame['width'] * zones.CELL, z0 + frame['height'] * zones.CELL
    return any(((t[:, :, 0].max(1) > x0) & (t[:, :, 0].min(1) < x1) & (t[:, :, 2].max(1) > z0) & (t[:, :, 2].min(1) < z1)).any()
               for _, t in floor)


def water_of(floor):
    """The water of a zone's collision by Let's Go's name (a pool of its own before the sea), or None: the zone's kind then says which arena."""
    named = {kind for kind, _ in floor}
    return next((k for k in ('poolhanada', 'poolice', 'sea') if 'col_' + k in named), None)


def shut(name, g, walked):
    """A gym's cells that are free in the collision and are not come to: behind walls its story may open. So are GO Park's: its files give no way
    in, and the layer that makes it the Safari's first field opens it."""
    if not re.match(r'[a-z]\d{3}gym|gogo_park', name):
        return []
    return [[x, z] for z, row in enumerate(g['free']) for x, free in enumerate(row) if free and (x, z) not in walked]


def _furniture(unit):
    """(the furniture of a zone, the wall faces of a room): its own model alone is read, so several processes take the zones side by side
    and the reading is the same."""
    romfs, where, origin, width, height, heights, room = unit
    parts = furniture.model_parts(romfs, where)
    if not parts:
        return [], []
    return furniture.of(parts, origin, width, height, heights), furniture.walls(parts, origin) if room else []


def _side_by_side(units, n=None):
    import par
    return par.run_ordered(_furniture, units, n=par.workers(len(units), memory_each=1 << 29) if n is None else n)


def make(romfs, out, zones_wanted=None, say=print, start=START):
    """Reads `zones_wanted` (wave 0's six when None) from `romfs` and writes them into `out`. Returns the index. Raises
    zones.WorldError naming the zone."""
    wanted = list(zones_wanted or WAVE0)
    # the whole world is read whatever is asked for: a zone's walked ground, doors and borrowed floor come from its neighbours
    every = sorted(set(all_zones(romfs)) | set(wanted))
    frames, where = {}, {}
    for name in every:
        folder, where[name] = source.locate(romfs, name)
        origin, w, h = zones.frame(source.box(romfs, name, folder, where[name]))
        frames[name] = dict(area=folder, origin=origin, width=w, height=h, joins='pack' in where[name])
    warps = source.warps(romfs)
    lists = {}
    for name, b, record in source.records(romfs):
        if name in frames:
            mine = lists.setdefault(name, {})
            for number in LISTS:
                mine.setdefault(number, []).extend(source.rows(b, record, number))
    built = source.buildmodel(romfs)
    dex = source.species(romfs)
    people = source.person_models(romfs)

    def patch_of_zone(folder):
        """The meshes of a patch's collision file: a zone's own, else a shared one."""
        def patch(file):
            loose = os.path.join(romfs, 'bin', 'field', 'model', folder, file)
            data = open(loose, 'rb').read() if os.path.exists(loose) else built(file)
            return gfbcol.load(data) if data else None
        return patch

    grids, meshes = {}, {}
    for name in every:
        meshes[name] = source.collision(romfs, name, where[name])
    for name in every:
        floor, walls = meshes[name]
        f = frames[name]
        grass = spots.patches(lists.get(name, {}), f['origin'], patch_of_zone(f['area']))
        grids[name] = grid.cells(f['origin'], f['width'], f['height'], floor, walls, np.array(grass) if grass else ())
        if name in wanted:
            say('%s: collision read' % name)

    for name in every:                                      # ground that lies in the pack beside a zone's own
        f = frames[name]
        if not f['joins']:
            continue
        for other in every:
            if other != name and frames[other]['joins'] and frames[other]['area'] == f['area'] and _reaches(meshes[other][0], f):
                grid.fill(grids[name], grid.cells(f['origin'], f['width'], f['height'], *meshes[other]))

    # one cell, one zone: where boxes lie over one another, each cell stays in one grid
    origins = {k: f['origin'] for k, f in frames.items()}
    floor = {n: {(x + origins[n][0], z + origins[n][1]) for z, row in enumerate(g['floor']) for x, k in enumerate(row) if k}
             for n, g in grids.items()}
    for name, cells in sorted(zones.own(frames, floor).items()):
        if cells:
            grid.blank(grids[name], [(x - origins[name][0], z - origins[name][1]) for x, z in cells])
            heard_of = name in wanted
            if heard_of:
                say('%s: %d cells of its box are a neighbour\'s' % (name, len(cells)))
    joined = zones.joins(frames)
    beside_all = {n: [j['to'] for j in ways] for n, ways in joined.items()}
    # where Let's Go sets one down: before each door, from the warps that lead there
    there = [(zones.arrived(w, frames), w['arrive']) for rows_ in warps.values() for w in rows_ if w['to'] in grids]
    seeds = [(z, at[0] / zones.CELL - frames[z]['origin'][0], at[1] / zones.CELL - frames[z]['origin'][1]) for z, at in there]
    walked = grid.reach(grids, frames, seeds)
    # a story Pokemon's own island that only a surfer comes to (grid.landed)
    stood = [(name, r['at'][0] / zones.CELL - frames[name]['origin'][0], r['at'][2] / zones.CELL - frames[name]['origin'][1])
             for name in every for r in lists.get(name, {}).get(1, [])
             if r and r.get('who') and r.get('mark') != spots.EEVEE_ONLY and dex.get(r['who'][1]) in spots.STORY]
    for name, cells in grid.landed(grids, frames, walked, stood).items():
        walked[name] |= cells

    def can(name, x, z):
        return (x, z) in walked[name] and (x, z) not in grids[name]['ledges']

    def surfed(name, x, z):
        g = grids[name]
        return 0 <= z < len(g['water']) and 0 <= x < len(g['water'][z]) and g['water'][z][x]

    # what concerns no zone asked for is not said
    heard = lambda m: say(m) if any(n in m for n in wanted) else None  # noqa: E731
    doors = zones.doors(every, warps, origins, can, frames, heard, surfed)
    doors = {name: [d for d in ways if d['to'] in wanted] for name, ways in doors.items()}
    joined = {name: [j for j in ways if j['to'] in wanted] for name, ways in joined.items()}
    lights = source.lights(romfs)
    hazes = haze.rows()
    inside = dict(zip(wanted, _side_by_side([(romfs, where[n], frames[n]['origin'], frames[n]['width'], frames[n]['height'], grids[n]['heights'],
                                              kind_of(n, where[n]) == 'room') for n in wanted])))
    for name in wanted:
        g, f = grids[name], frames[name]
        cells, kinds, floor_rows = grid.write_rows(g, walked[name])

        def grass_of(row, f=f, on=g['grass'] & walked[name]):
            placed = spots.patches({5: [row]}, f['origin'], patch_of_zone(f['area']))
            return sorted(list(c) for c in grid.grass(f['origin'], f['width'], f['height'], np.array(placed)) & on)
        kind = kind_of(name, where[name])
        made = moved.spots(name, spots.spots(name, lists.get(name, {}), f['origin'], f['width'], f['height'], grass_of, dex, people))
        cells = spots.shut_under(cells, made)
        under = terrace.of_zone(romfs, where[name], f['origin'], cells, g['heights'], doors[name])
        if under:
            cells = [''.join('#' if (x, z) in under else c for x, c in enumerate(row)) for z, row in enumerate(cells)]
            say('%s: %d cells under a terrace closed' % (name, len(under)))
        lawn = set()      # what a neighbour's ground lies over too: shut only where FireRed can do without it (make_zone, D-2106)
        if kind in ('town', 'route') and beside_all.get(name):
            lawn = terrace.of_neighbours(romfs, [where[name]] + [where[n] for n in beside_all[name]], f['origin'], cells, g['heights'], doors[name])
        views = placing.cameras(lists.get(name, {}).get(placing.CAMERAS, []), f['origin'], walked[name] | {tuple(c) for c in shut(name, g, walked[name])})
        if kind in ('town', 'route') and (added := sightline.of_zone([t for n in [name] + beside_all.get(name, []) for t in terrace.ground(romfs, where[n], f['origin'], level=False)], cells, g['heights'], kind, views)):
            say('%s: %d camera boxes over walked cells its ground hides' % (name, len(added)))
            views = views + added
        _write(os.path.join(out, 'zones', name + '.json'), {
            'format': 1, 'zone': name, 'area': f['area'], 'kind': kind, 'origin': f['origin'], 'width': f['width'], 'height': f['height'],
            'cells': cells, 'floor_kinds': kinds, 'floor': floor_rows, 'heights': g['heights'],
            **({'middle_shut': held} if kind == 'room' and (held := [[x, z] for z, row in enumerate(cells) for x, c in enumerate(row) if c == '.' and g['samples'][z * 4 + 1:z * 4 + 3, x * 4 + 1:x * 4 + 3].sum() < 4]) else {}),
            'grass': grid.met_grass(g['grass'], walked[name], under, cells),
            **({'water_kind': water} if (water := water_of(meshes[name][0])) else {}),      # whose arena a battle on its water takes (arenas.py)
            **({'effects': found} if (found := placing.effects(lists.get(name, {}).get(placing.EFFECTS, []), f['origin'])) else {}),
            **({'fog': fog} if (fog := haze.zone_fog(placing.fog(lists.get(name, {}).get(placing.FOG, []), f['origin']), name, f['width'], f['height'], hazes)) else {}),
            **({'sounds': heard} if (heard := placing.sounds(lists.get(name, {}).get(placing.SOUNDS, []), f['origin'])) else {}),
            **({'cameras': views} if views else {}),
            'doors': doors[name], 'joins': joined[name], **({'under_neighbour': sorted(list(c) for c in lawn)} if lawn else {}), **({'shut': closed} if (closed := shut(name, g, walked[name])) else {}),
            'spots': made,
            **({'furniture': inside[name][0]} if inside[name][0] else {}),
            **({'wall_faces': inside[name][1]} if inside[name][1] else {}),
            **light_keys(kind, lights['sets'], name),
            **({'rocks': found} if any(map(any, g['water'])) and (found := searocks.of_zone(romfs, where[name], f['origin'], g['water'], g['heights'])) else {}),
            'model': 'models/%s.glb' % name, 'source': where[name]})
    areas = {}
    for name in wanted:
        areas.setdefault(frames[name]['area'], []).append(name)
    index = {'format': 1, 'zones': wanted, 'areas': areas}
    begin = start if start in grids else wanted[0]
    ways = doors[begin]
    beside = ways[0]['cells'][0] if ways else [frames[begin]['width'] // 2, frames[begin]['height'] // 2]
    at = zones.nearest_walked(beside, lambda x, z: can(begin, x, z) and all([x, z] not in d['cells'] for d in ways), reach=8)
    if at is None:
        raise zones.WorldError('%s: no walked cell to begin on' % begin)
    index['start'] = {'zone': begin, 'cell': at}
    _write(os.path.join(out, 'lights.json'), lights)
    _write(os.path.join(out, 'index.json'), index)
    say('%d zones written' % len(wanted))
    return index


def main(argv):
    if not argv:
        print(__doc__)
        return 2
    romfs = os.environ['FIRERED_LETSGO_ROMFS']
    make(romfs, argv[0], all_zones(romfs) if argv[1:] == ['--all'] else argv[1:] or None)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
