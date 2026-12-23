"""The world's reader, its one entry point: make(romfs, out) writes index.json, lights.json and zones/<zone>.json (FORM.md).

    python -m world.read <out folder> [zone ...]      (from tools/letsgo; Let's Go's folder from FIRERED_LETSGO_ROMFS)"""
import json
import os
import sys

import numpy as np

from . import gfbcol, grid, source, spots, zones

WAVE0 = ('town001', 'road001', 't001r0101', 't001r0102', 't001r0201', 't001r0301')
START = 't001r0102'                                     # the bedroom: a walk of the world alone begins here
LISTS = tuple(spots.KINDS)


def kind_of(zone, where):
    if 'room' in where:
        return 'gate' if zone[4:5] == 'g' else 'cave' if zone[4:5] == 'd' else 'room'
    for stem, kind in (('town', 'town'), ('road', 'route'), ('sea', 'route'), ('forest', 'wood')):
        if zone.startswith(stem):
            return kind
    return 'cave' if 'd' in where['pack'].split('/')[0] else 'route'


def light_of(kind):
    return {'room': 'room', 'gate': 'room', 'cave': 'dungeon'}.get(kind, 'default')


def _write(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path + '.part', 'w', encoding='utf-8', newline='\n') as f:
        json.dump(data, f, separators=(',', ':'))
    os.replace(path + '.part', path)


def make(romfs, out, zones_wanted=None, say=print, start=START):
    """Reads `zones_wanted` (wave 0's six when None) from `romfs` and writes them into `out`. Returns the index. Raises
    zones.WorldError naming the zone."""
    wanted = list(zones_wanted or WAVE0)
    frames, where = {}, {}
    for name in wanted:
        folder, where[name] = source.locate(romfs, name)
        origin, w, h = zones.frame(source.box(romfs, name, folder))
        frames[name] = dict(area=folder, origin=origin, width=w, height=h)
    joined = zones.joins(frames)
    warps = source.warps(romfs)
    lists = {}
    for name, b, record in source.records(romfs):
        if name in frames:
            mine = lists.setdefault(name, {})
            for number in LISTS:
                mine.setdefault(number, []).extend(source.rows(b, record, number))
    built = source.buildmodel(romfs)

    grids = {}
    for name in wanted:
        floor, walls = source.collision(romfs, name, where[name])
        f = frames[name]
        def patch(file, folder=f['area']):
            loose = os.path.join(romfs, 'bin', 'field', 'model', folder, file)        # a zone's own, else a shared one
            data = open(loose, 'rb').read() if os.path.exists(loose) else built(file)
            return gfbcol.load(data) if data else None
        grass = spots.patches(lists.get(name, {}), f['origin'], patch)
        grids[name] = grid.cells(f['origin'], f['width'], f['height'], floor, walls, np.array(grass) if grass else ())
        say('%s: collision read' % name)

    # where Let's Go sets one down: before each door, from the warps that lead there
    seeds = [(w['to'], w['arrive'][0] / zones.CELL - frames[w['to']]['origin'][0], w['arrive'][1] / zones.CELL - frames[w['to']]['origin'][1])
             for rows_ in warps.values() for w in rows_ if w['to'] in grids]
    walked = grid.reach(grids, frames, seeds)
    origins = {k: f['origin'] for k, f in frames.items()}

    def can(name, x, z):
        return (x, z) in walked[name] and (x, z) not in grids[name]['ledges']

    for name in wanted:
        g, f = grids[name], frames[name]
        cells, kinds, floor_rows = grid.write_rows(g, walked[name])
        kind = kind_of(name, where[name])
        _write(os.path.join(out, 'zones', name + '.json'), {
            'format': 1, 'zone': name, 'area': f['area'], 'kind': kind, 'origin': f['origin'], 'width': f['width'], 'height': f['height'],
            'cells': cells, 'floor_kinds': kinds, 'floor': floor_rows, 'heights': g['heights'],
            'grass': sorted([list(c) for c in g['grass'] if c in walked[name]]),
            'doors': zones.doors(name, warps, origins, can), 'joins': joined[name],
            'spots': spots.spots(name, lists.get(name, {}), f['origin'], f['width'], f['height']),
            'light': light_of(kind), 'model': 'models/%s.glb' % name, 'source': where[name]})
    areas = {}
    for name in wanted:
        areas.setdefault(frames[name]['area'], []).append(name)
    index = {'format': 1, 'zones': wanted, 'areas': areas}
    begin = start if start in grids else wanted[0]
    doors = zones.doors(begin, warps, origins, can)
    beside = doors[0]['cells'][0] if doors else [frames[begin]['width'] // 2, frames[begin]['height'] // 2]
    at = zones.nearest_walked(beside, lambda x, z: can(begin, x, z) and all([x, z] not in d['cells'] for d in doors), reach=8)
    if at is None:
        raise zones.WorldError('%s: no walked cell to begin on' % begin)
    index['start'] = {'zone': begin, 'cell': at}
    _write(os.path.join(out, 'lights.json'), source.lights(romfs))
    _write(os.path.join(out, 'index.json'), index)
    say('%d zones written' % len(wanted))
    return index


def main(argv):
    if not argv:
        print(__doc__)
        return 2
    make(os.environ['FIRERED_LETSGO_ROMFS'], argv[0], argv[1:] or None)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
