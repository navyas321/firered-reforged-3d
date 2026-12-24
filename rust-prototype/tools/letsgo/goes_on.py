"""Setup goes on after a stop (D-1426). Setup keeps what a stopped run made and hands it to the next one, and says so with FR3D_LETSGO_GOES_ON=1.
Without that word nothing here reads or writes anything: a developer's import into a folder that is used again makes everything, as ever.

A piece (a model, an effect, an item) is whole once its record is written, after all its files, by a temporary name and a rename. The record
holds what the piece adds to its list and each file's size; a file that is gone or of another size means the piece is made again."""
import json
import os


RECORDS = '.made'


def on():
    return os.environ.get('FR3D_LETSGO_GOES_ON') == '1'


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
