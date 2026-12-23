"""Setup goes on after a stop (D-1426). Setup keeps what a stopped run made and hands it to the next one, and says so with FR3D_LETSGO_GOES_ON=1.
Without that word nothing here reads or writes anything: a developer's import into a folder that is used again makes everything, as ever.

Rooms: a room is whole once its record is written, after all its files, by a temporary name and a rename. The record holds what the room adds to
rooms.json and each file's size; a file that is gone or of another size means the room is made again.
Maps: the keys the field importer already writes as each map's files are whole (map_keys.py).
The steps after the maps (water, borders, walls) change the finished maps' files, so before them the whole made folder is copied into `.whole`
beside them; a run that stopped inside those steps gets the copy back and runs them again.
Models: record_model and read_model, the same record as a room's."""
import json
import os
import shutil

import map_keys

RECORDS = '.made'
WHOLE = '.whole'
REMAKE = '.remake.json'
LISTS = ('scenery.json', map_keys.FILE, map_keys.UNPASSED)


def on():
    return os.environ.get('FR3D_LETSGO_GOES_ON') == '1'


def standing_maps(carried, keys, remade):
    """The maps a stopped run finished that this run takes as they are: `carried` its maps.unpassed.json names, `keys` the maps with a key,
    `remade` those the keys say to make again."""
    return sorted(m for m in carried if m in keys and m not in remade)


def stage_done(carried, covered, keys, remade):
    """The field stage of the stopped run ran to its end (its passes too): nothing is listed as not passed, and every map the keys cover has a
    key that stands. Passes are never run a second time over passed files, so anything less makes every map."""
    return not carried and bool(covered) and all(m in keys and m not in remade for m in covered)


def _path(dest, name):
    return os.path.join(dest, RECORDS, name + '.json')


def record_model(folder, name, held, files):
    """The record of one piece (a model, an effect, an item) whose files are all written. `held`: JSON of all it adds to its list, so the run that goes
    on needs neither the game's files nor the work folder. `files`: every file it wrote, paths inside `folder`."""
    try:
        sizes = {f: os.path.getsize(os.path.join(folder, f)) for f in sorted(files)}
    except OSError:      # a file it names that is not there: no record, so it is made again
        return
    os.makedirs(os.path.join(folder, RECORDS), exist_ok=True)
    path = _path(folder, name)
    with open(path + '.part', 'w', encoding='utf-8') as f:
        json.dump({'made': held, 'sizes': sizes}, f)
    os.replace(path + '.part', path)


def read_model(folder, name):
    """(held, its files) of a piece a run before finished, or None when its record is missing or unreadable, or a file does not agree with it."""
    try:
        with open(_path(folder, name), encoding='utf-8') as f:
            got = json.load(f)
        if any(os.path.getsize(os.path.join(folder, f)) != size for f, size in got['sizes'].items()):
            return None
        return got['made'], set(got['sizes'])
    except (OSError, ValueError, KeyError, TypeError, AttributeError):
        return None


def _files(top, maps):
    """The files under `top` that the steps after the maps change: the maps' own and the three lists. The other stages write into the same folder
    while those steps run (the rooms, the arenas, the spawns, the kit), and their files are never touched."""
    heads = tuple(m + '_' for m in maps)
    return [f for f in os.listdir(top) if (f in LISTS or (heads and f.startswith(heads))) and os.path.isfile(os.path.join(top, f))]


def _maps(folder):
    with open(os.path.join(folder, 'scenery.json'), encoding='utf-8') as f:
        return list(json.load(f))


def snapshot(dest):
    """The made folder as it is, copied into `.whole`; the list of the copies and their sizes is written last, so a copy that stops is none."""
    root = os.path.join(dest, WHOLE)
    drop_snapshot(dest)
    try:
        sizes = {}
        os.makedirs(os.path.join(root, 'files'))
        for f in _files(dest, _maps(dest)):
            into = os.path.join(root, 'files', f)
            shutil.copyfile(os.path.join(dest, f), into)      # a copy, not a link: some steps write a file in place
            sizes[f] = os.path.getsize(into)
        listed = os.path.join(root, 'sizes.json')
        with open(listed + '.part', 'w', encoding='utf-8') as fh:
            json.dump(sizes, fh)
        os.replace(listed + '.part', listed)
    except (OSError, ValueError) as e:      # no room for it: the steps run as ever, and a stop inside them makes the maps again
        print(f'field: no copy of the maps kept: {e}', flush=True)
        drop_snapshot(dest)


def forget_rows(dest):
    """D-1457: a newer Setup handed this folder back and named the maps its new recipe rows touch (`.remake.json`, `*` is every map): their keys
    are forgotten, so they are made again. Called after `restore`, which would bring the keys back."""
    path = os.path.join(dest, REMAKE)
    try:
        with open(path, encoding='utf-8') as f:
            names = json.load(f)
    except (OSError, ValueError):
        return []
    if '*' in names:
        names = sorted(set(map_keys.load(dest)) | set(map_keys.unpassed(dest)['maps']))
    map_keys.forget(dest, names, fragments=False)
    os.remove(path)
    return names


def restore(dest):
    """Puts the made folder back as `snapshot` saw it. False, with nothing changed, when there is no copy or it does not agree with its list."""
    root = os.path.join(dest, WHOLE, 'files')
    try:
        with open(os.path.join(dest, WHOLE, 'sizes.json'), encoding='utf-8') as fh:
            sizes = json.load(fh)
        if any(os.path.getsize(os.path.join(root, f)) != size for f, size in sizes.items()):
            return False
        maps = _maps(root)
    except (OSError, ValueError, AttributeError):
        return False
    for f in [f for f in _files(dest, maps) if f not in sizes]:
        os.remove(os.path.join(dest, f))
    # the list of maps not passed yet says 'passing' until it is put back, so it goes last: a stop in here puts everything back again
    for f in sorted(sizes, key=lambda f: (f == map_keys.UNPASSED, f)):
        into = os.path.join(dest, f)
        shutil.copyfile(os.path.join(root, f), into + '.part')
        os.replace(into + '.part', into)
    return True


def drop_snapshot(dest):
    shutil.rmtree(os.path.join(dest, WHOLE), ignore_errors=True)


# passes-own-key: each map's files as the parts wrote them, kept after a run that ends well, so that a change in the passes alone runs the passes over
# them and makes no map again. BEFORE/<map>/ holds the files, entry.json (the map's scenery.json entry) and sizes.json (the map's key and each file's size),
# written last. A copy is of one make: it is taken only while the map's key is the one written in it, and goes when the key is forgotten.
BEFORE = '.before'


def _own(names, mid, maps):
    """The files of `names` that are `mid`'s: the longest map name that heads a file owns it ('route1' is not the owner of 'route1_gate_x')."""
    return [f for f in names if max((m for m in maps if f.startswith(m + '_')), key=len, default=None) == mid]


def drop_before(dest, mids):
    for mid in mids:
        shutil.rmtree(os.path.join(dest, BEFORE, mid), ignore_errors=True)


def keep_before(dest, mids, maps=()):
    """Moves the files of `mids` out of the copy from before the passes (`snapshot`) to BEFORE, when the passes have ended and the keys
    are written: a map with no key keeps no copy. `maps`: the game's map names, to tell whose a file is."""
    root = os.path.join(dest, WHOLE, 'files')
    try:
        with open(os.path.join(root, 'scenery.json'), encoding='utf-8') as fh:
            manifest = json.load(fh)
        held = os.listdir(root)
    except (OSError, ValueError):
        return
    entries, names = map_keys.load(dest), set(manifest) | set(maps)
    for mid in mids:
        drop_before(dest, [mid])
        if mid not in manifest or not entries.get(mid, {}).get('key'):
            continue
        into = os.path.join(dest, BEFORE, mid)
        try:
            os.makedirs(os.path.join(into, 'files'))
            sizes = {}
            for f in _own(held, mid, names):
                sizes[f] = os.path.getsize(os.path.join(root, f))
                os.replace(os.path.join(root, f), os.path.join(into, 'files', f))
            with open(os.path.join(into, 'entry.json'), 'w', encoding='utf-8') as fh:
                json.dump(manifest[mid], fh)
            listed = os.path.join(into, 'sizes.json')
            with open(listed + '.part', 'w', encoding='utf-8') as fh:
                json.dump({'key': entries[mid]['key'], 'files': sizes}, fh)
            os.replace(listed + '.part', listed)
        except OSError as e:      # no room for it: the next change in the passes makes this map again
            print(f'field: {mid}: no copy from before the passes kept: {e}', flush=True)
            drop_before(dest, [mid])


def put_before(dest, mids, entries, maps=()):
    """The maps of `mids` put back as they were before the passes: those whose kept copy is whole and is of the make `entries` (maps.keys.json) holds
    the key of. Returns their names."""
    try:
        with open(os.path.join(dest, 'scenery.json'), encoding='utf-8') as fh:
            manifest = json.load(fh)
    except (OSError, ValueError):
        return []
    got, names = [], set(manifest) | set(maps)
    for mid in mids:
        kept = os.path.join(dest, BEFORE, mid)
        try:
            with open(os.path.join(kept, 'sizes.json'), encoding='utf-8') as fh:
                held = json.load(fh)
            sizes = held['files']
            if held['key'] != entries[mid]['key']:
                continue
            with open(os.path.join(kept, 'entry.json'), encoding='utf-8') as fh:
                entry = json.load(fh)
            if any(os.path.getsize(os.path.join(kept, 'files', f)) != size for f, size in sizes.items()):
                continue
        except (OSError, ValueError, AttributeError, KeyError, TypeError):
            continue
        for f in _own(os.listdir(dest), mid, names):
            if f not in sizes and os.path.isfile(os.path.join(dest, f)):
                os.remove(os.path.join(dest, f))
        for f in sizes:
            into = os.path.join(dest, f)
            shutil.copyfile(os.path.join(kept, 'files', f), into + '.part')
            os.replace(into + '.part', into)
        manifest[mid] = entry
        got.append(mid)
    if got:
        with open(os.path.join(dest, 'scenery.json.part'), 'w', encoding='utf-8') as fh:
            json.dump(manifest, fh, indent=1)
        os.replace(os.path.join(dest, 'scenery.json.part'), os.path.join(dest, 'scenery.json'))
    return got


def record(dest, name, made, files):
    """The record of a room whose files are all written. `files`: paths inside the rooms' folder."""
    os.makedirs(os.path.join(dest, RECORDS), exist_ok=True)
    held = {k: made[k] for k in ('rooms', 'scaled', 'walls', 'left', 'copies')}
    held['copies'] = []      # done before the record; their sources are in a work folder the next run does not have
    held['unbound'] = [[room, kind, scale] for (room, kind), scale in made['unbound'].items()]
    try:
        sizes = {f: os.path.getsize(os.path.join(dest, f)) for f in sorted(files)}
    except OSError:      # a file the entry names that is not there: no record, so the room is made again
        return
    path = _path(dest, name)
    with open(path + '.part', 'w', encoding='utf-8') as f:
        json.dump({'made': held, 'sizes': sizes}, f)
    os.replace(path + '.part', path)


def repointed(dest, name, moved):
    """A room's record after some of its files have given way to equal ones (`moved`: {path the entry named: path it names now}): the run that goes on
    finds the room whole."""
    path = _path(dest, name)
    try:
        with open(path, encoding='utf-8') as f:
            got = json.load(f)
    except (OSError, ValueError):      # no record to mend: the room is made again as before
        return
    for e in got['made']['rooms'].get(name, {}).get('extras', []):
        e['path'] = moved.get(e['path'], e['path'])
    for old in moved:
        got['sizes'].pop(old.removeprefix('letsgo/rooms/'), None)
    with open(path + '.part', 'w', encoding='utf-8') as f:
        json.dump(got, f)
    os.replace(path + '.part', path)


def read(dest, name):
    """(made, its files) of a room a run before finished, or None when its record is missing or unreadable, or a file does not agree with it."""
    try:
        with open(_path(dest, name), encoding='utf-8') as f:
            got = json.load(f)
        if any(os.path.getsize(os.path.join(dest, f)) != size for f, size in got['sizes'].items()):
            return None
        made = got['made']
        made['unbound'] = {(room, kind): scale for room, kind, scale in made['unbound']}
        made['name'] = name
        return made, set(got['sizes'])
    except (OSError, ValueError, KeyError, TypeError):
        return None


def keeps(standing):
    """The field parts' `keep`: a part whose maps were all finished by the stopped run is not made."""
    return lambda part, made, snaps=None: 'finished by the run that stopped' if all(m in standing for m in part) else None
