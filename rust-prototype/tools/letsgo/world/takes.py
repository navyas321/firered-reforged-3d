"""Which zones the game would refuse or choke on, found when the world is made and not when the game starts: a line at the end of every run.
The rules are the game's own (src/world_zone.rs): `read` and `taken` leave out a zone they cannot read, and `map_noting` draws one with a fault
(a door to no zone or outside the grid is dropped, a blocked door cell is opened, a door arriving past its zone and grass outside the grid are
not taken). Not held here: what the game leaves out of a zone's layer (src/world_layer.rs). A zone FireRed uses (it has a layers file)
must have a walked cell, its layer's opened cells counted. Every zone's start (the first `.` cell, else the first of `shut`) must be
walkable as the zone's file and its doors leave it: the game checks it before any layer applies (World::validate, "Blocked spawn"). This is
the one copy of these rules in the repository."""
import json
import os

import stopped

KINDS = ('town', 'route', 'wood', 'cave', 'room', 'gate')
SIDES = ('north', 'south', 'east', 'west')


def _read(path):
    with open(path, encoding='utf-8') as f:
        return json.load(f)


def _inside(zone, x, z):
    return 0 <= z < len(zone['cells']) and 0 <= x < len(zone['cells'][z])


def _cell(zone, x, z):
    return zone['cells'][z][x] if _inside(zone, x, z) else ' '


def _unformed(zone):
    """What of the file's form the game cannot read (the fields its `Zone` needs), or None."""
    need = [(zone, ('zone', 'kind', 'cells', 'heights'), 'the zone')]
    need += [(d, ('cells', 'to', 'arrive', 'face'), 'a door') for d in zone.get('doors', [])]
    need += [(j, ('to', 'side', 'offset'), 'a join') for j in zone.get('joins', [])]
    need += [(s, ('id', 'kind', 'cell'), 'a spot') for s in zone.get('spots', [])]
    for row, keys, what in need:
        lacks = [k for k in keys if row.get(k) is None]
        if lacks:
            return '%s has no %s' % (what, lacks[0])
    for row in list(zone.get('doors', [])) + list(zone.get('joins', [])) + list(zone.get('spots', [])):
        for key in ('face', 'dir', 'side', 'facing'):
            if row.get(key) is not None and row[key] not in SIDES:
                return 'no side is %r' % (row[key],)


def _left_out(zone, zones):
    """Why the game cannot read this zone at all, or None."""
    unformed = _unformed(zone)
    if unformed:
        return 'its file is not of the form: ' + unformed
    rows = zone.get('cells') or []
    wide = len(rows[0]) if rows else 0
    if not wide or any(len(r) != wide for r in rows):
        return 'rows of one width are needed'
    if len(zone.get('heights') or []) != len(rows) or any(len(r) != wide for r in zone['heights']):
        return 'a height for every cell is needed'
    if any(c not in '.# ~^v<>' for r in rows for c in r):
        return 'no cell is written so'
    if not any('.' in r for r in rows) and not any(_inside(zone, *c) for c in zone.get('shut', [])):
        return 'no cell of it is walked'
    if zone.get('kind') not in KINDS:
        return 'no kind of zone'
    for join in zone.get('joins', []):
        other = zones.get(join['to'])
        if other is None:
            continue
        dx, dz = join['offset']
        if not any(b['to'] == zone['zone'] and b['offset'] == [-dx, -dz] for b in other.get('joins', [])):
            return 'its join to %s is not written both ways' % join['to']
        if any(c != ' ' and _cell(other, x - dx, z - dz) != ' ' for z, r in enumerate(rows) for x, c in enumerate(r)):
            return 'its grid and that of %s hold one cell' % join['to']
    for name, form in (zone.get('forms') or {}).items():
        cells = form['cells']
        if len(cells) != len(rows) or any(len(r) != wide for r in cells):
            return 'its form %s is not of its size' % name
        why = _left_out(dict(zone, cells=cells, forms=None), zones)
        if why:
            return 'its form %s: %s' % (name, why)


def _faults(zone, zones, layer):
    out = []
    opened = set()
    if layer is not None:
        for part in [layer] + list(layer.get('also') or []):
            opened |= {tuple(c) for c in part.get('open') or []}
    walked = any('.' in r for r in zone['cells'])
    if not walked:
        start = next((tuple(c) for c in zone.get('shut', []) if _inside(zone, *c)), None)
        # (a door on a blocked cell is opened before the check)
        if start not in {tuple(c) for d in zone.get('doors', []) if d['to'] in zones for c in d['cells']}:
            out.append('its start is not walkable')
        if layer is not None and not opened:
            out.append('no walked cell')
    counts = dict.fromkeys(('door to no zone', 'door cell blocked', 'door outside it', 'door arriving past', 'grass cell outside it'), 0)
    counts['grass cell outside it'] = sum(1 for c in zone.get('grass', []) if not _inside(zone, *c))
    for door in zone.get('doors', []):
        other = zones.get(door['to'])
        if other is None:
            counts['door to no zone'] += 1
            continue
        counts['door outside it'] += sum(1 for c in door['cells'] if not _inside(zone, *c))
        counts['door cell blocked'] += sum(1 for c in door['cells'] if _inside(zone, *c) and _cell(zone, *c) not in '.~')      # (before any layer)
        if not _inside(other, *door['arrive']):
            counts['door arriving past'] += 1
    return out + ['%d %s' % (n, what) for what, n in counts.items() if n]


def report(world, say):
    """Says the one line; returns {zone: [its faults]}."""
    zones, found = {}, {}
    folder = os.path.join(world, 'zones')
    index = os.path.join(world, 'index.json')      # the game reads the zones it lists
    if os.path.isfile(index):
        names = _read(index)['zones']
    else:
        names = sorted(f[:-5] for f in os.listdir(folder) if f.endswith('.json')) if os.path.isdir(folder) else []
    for name in names:
        if name in zones or name in found:
            found[name] = ['left out, listed twice']      # (the game keeps the first and says the line all the same)
            continue
        try:
            zone = _read(os.path.join(folder, name + '.json'))
            if zone.get('zone', name) != name:
                found[name] = ['left out, its file names %s' % zone['zone']]
            else:
                zones[name] = zone
        except Exception as e:      # a count: it stops no run
            if stopped.not_the_maps(e):
                raise
            found[name] = ['left out, its file is not read: %s' % type(e).__name__]
    while True:      # one is left out at a time: what stays is judged again
        out = next(((n, why) for n, z in zones.items() for why in [_tried(_left_out, z, zones)] if why), None)
        if out is None:
            break
        zones.pop(out[0])
        found[out[0]] = ['left out, ' + out[1]]
    for name, zone in zones.items():
        path = os.path.join(world, 'layers', name + '.json')
        faults = _tried(lambda z, all_: _faults(z, all_, _read(path) if os.path.isfile(path) else None), zone, zones)
        if faults:
            found[name] = found.get(name, []) + (faults if isinstance(faults, list) else [faults])
    # (a zone with no layers file holds no place of FireRed's: left out, the game loses nothing by it, as its own count says)
    apart = sorted(n for n, f in found.items() if f[0].startswith('left out') and not os.path.isfile(os.path.join(world, 'layers', n + '.json')))
    for name in apart:
        del found[name]
    say('world: zones the game would refuse or choke on: %d%s%s' % (
        len(found), ' (%s)' % '; '.join('%s: %s' % (n, ', '.join(found[n])) for n in sorted(found)) if found else '',
        "; left out and no place of FireRed's: %d (%s)" % (len(apart), ', '.join(apart)) if apart else ''))
    return found


def _tried(rule, zone, zones):
    try:
        return rule(zone, zones)
    except Exception as e:
        if stopped.not_the_maps(e):
            raise
        return 'its file is not of the form: %s: %s' % (type(e).__name__, e)
