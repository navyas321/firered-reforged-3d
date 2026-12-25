"""A run of named places writes those places and the places their borders touch, never the rest (tools/world_run.py): the reading, the layers and
the added places are made in a folder of their own, and of what they made only these places' files are laid into the world. Every other place
stays byte for byte as it stands, so a run of an older copy cannot take another seat's place back."""
import json
import os
import shutil


def _load(path):
    try:
        with open(path, encoding='utf-8') as f:
            return json.load(f)
    except (OSError, ValueError):
        return {}


def _save(path, data):
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        json.dump(data, f, separators=(',', ':'))


def _layers(folder):
    """{file name: its zone} of the layers under `folder`."""
    top = os.path.join(folder, 'layers')
    names = sorted(os.listdir(top)) if os.path.isdir(top) else []
    return {n: _load(os.path.join(top, n)).get('zone') for n in names if n.endswith('.json')}


def touching(made, world, names):
    """`names` and every place a border of one of them joins, as made now or as it stood."""
    out = set(names)
    for name in names:
        for folder in (made, world):
            out.update(j['to'] for j in _load(os.path.join(folder, 'zones', name + '.json')).get('joins', []) if j.get('to'))
    return out


def lead_to(made, world, places):
    """Another place's door into one of `places` takes where it now arrives (made rooms may move their way in); nothing else of that place is
    written."""
    folder = os.path.join(world, 'zones')
    for file in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
        name = file[:-5]
        if not file.endswith('.json') or name in places:
            continue
        fresh = {d.get('id'): d for d in _load(os.path.join(made, 'zones', file)).get('doors', []) if d.get('to') in places}
        if not fresh:
            continue
        stands, changed = _load(os.path.join(folder, file)), False
        for door in stands.get('doors', []):
            new = fresh.get(door.get('id'))
            if new and (door.get('to'), door.get('arrive')) != (new.get('to'), new.get('arrive')):
                door.update(to=new['to'], arrive=new['arrive'])
                changed = True
        if changed:
            _save(os.path.join(folder, file), stands)


# what the maker's own step lays on a town it makes, over what the reader reads (make_zone.drawn_water)
DRAWN = ('cells', 'width', 'height', 'floor_kinds', 'heights', 'floor')


def keep_water(new, old):
    """A town that is only beside a named place is read again and not made: one that stood with water and is read with none keeps the
    cells it stood with."""
    fresh, stood = _load(new), _load(old)
    wet = lambda zone: any('~' in row for row in zone.get('cells', ()))
    if fresh.get('kind') == 'town' and wet(stood) and not wet(fresh):
        fresh.update((k, stood[k]) for k in DRAWN if k in stood)
        _save(new, fresh)


def whole(made, places):
    """The zones whose layers a run that writes `places` has to write: every zone of each FireRed place laid on one of them. A place is laid as a
    whole (its cut, its people, its currents), so half of it written anew is half of it lost."""
    top = os.path.join(made, 'layers')
    laid = [(_load(os.path.join(top, n)), n) for n in _layers(made)]
    theirs = {layer.get('firered') for layer, _ in laid if layer.get('zone') in places} - {None}
    return places | {layer.get('zone') for layer, _ in laid if layer.get('firered') in theirs}


def lay(made, world, names):
    """Lays of `made` into `world` the zones and layers of `names` and of the places their borders touch, and their rows of the index and the
    lights."""
    places = touching(made, world, names)
    os.makedirs(os.path.join(world, 'zones'), exist_ok=True)
    os.makedirs(os.path.join(world, 'layers'), exist_ok=True)
    lights = set()
    for name in places:
        new, old = (os.path.join(folder, 'zones', name + '.json') for folder in (made, world))
        if os.path.isfile(new):
            if name not in names:
                keep_water(new, old)
            shutil.copy2(new, old)
            lights.add(_load(new).get('light'))
        elif os.path.isfile(old):
            os.remove(old)
    lead_to(made, world, places)
    layered = whole(made, places)
    for name, zone in _layers(world).items():
        if zone in layered:
            os.remove(os.path.join(world, 'layers', name))
    for name, zone in _layers(made).items():
        if zone in layered:
            shutil.copy2(os.path.join(made, 'layers', name), os.path.join(world, 'layers', name))
    index, fresh = (_load(os.path.join(folder, 'index.json')) for folder in (world, made))
    if index and fresh:
        here = {n for n in places if os.path.isfile(os.path.join(world, 'zones', n + '.json'))}
        index['zones'] = sorted((set(index.get('zones', [])) - places) | here)
        for area, zones in fresh.get('areas', {}).items():
            if places & set(zones):
                index.setdefault('areas', {})[area] = zones
        _save(os.path.join(world, 'index.json'), index)
    old, new = (_load(os.path.join(folder, 'lights.json')) for folder in (world, made))
    if new:
        old.setdefault('sets', {}).update({k: v for k, v in new.get('sets', {}).items() if k in lights or k not in old.get('sets', {})})
        _save(os.path.join(world, 'lights.json'), dict(new, **old))
