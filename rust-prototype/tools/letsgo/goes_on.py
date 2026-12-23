"""Setup goes on after a stop (D-1426). Setup keeps what a stopped run made and hands it to the next one, and says so with FR3D_LETSGO_GOES_ON=1.
Without that word nothing here reads or writes anything: a developer's import into a folder that is used again makes everything, as ever.

Rooms: a room is whole once its record is written, after all its files, by a temporary name and a rename. The record holds what the room adds to
rooms.json and each file's size; a file that is gone or of another size means the room is made again.
Maps: the keys the field importer already writes as each map's files are whole (map_keys.py)."""
import json
import os

import map_keys

RECORDS = '.made'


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
