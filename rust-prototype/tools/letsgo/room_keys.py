"""A key for each room's made files, kept beside them (rooms.keys.json): an update makes a named room again only when its key moved (design 3.2).

The key is coarse on purpose: the text of EVERY function `make_one_room` can reach (not only what ran: a worker makes many rooms and keeps what it
read, so a trace of one room would miss functions), the constants of their modules, the data files the code names, the room's own rows, the game's
files and the Python. A change in any of them makes every room again; a change outside the rooms (the maps, the water, the walls) makes none.
An equal key never overrules a row that names the room (rooms_to_make)."""
import hashlib
import json
import os
import sys

import step_reach

HERE = os.path.dirname(os.path.abspath(__file__))
FILE = 'rooms.keys.json'
VERSION = 1
ROOT = ('import_letsgo_rooms', 'make_one_room')
# What a room is drawn from that no reached function names: the tables a run reads before its rooms (RoomRun) and FireRed's maps.
TABLES = ('room-plans.json', 'room-plans-released.json', 'room-kinds.json')


def global_digest(folder=HERE, proto=None, romfs=None):
    """What every room's make reads. None when it cannot be told: then no room is kept."""
    h = hashlib.sha256(('v%d python %d.%d\n' % ((VERSION,) + sys.version_info[:2])).encode())
    try:
        h.update(step_reach.digest([ROOT, ('import_letsgo_rooms', 'RoomRun.__init__')], folder).encode())
        h.update(step_reach.constants_digest([ROOT], folder).encode())
        for name in step_reach.literals([ROOT], folder, suffixes=('.json', '.tbl', '.txt')):
            for base in (folder, proto):
                path = os.path.join(base, name) if base else None
                if path and os.path.isfile(path) and name != 'rooms.json':      # rooms.json: each room's own rows are in its own key
                    h.update(name.encode() + b'\n')
                    h.update(open(path, 'rb').read())
        req = os.path.join(folder, '..', '..', '..', 'installer', 'requirements.txt')
        if os.path.exists(req):
            h.update(open(req, 'rb').read())
        if proto:
            import game_data
            for path in [os.path.join(proto, n) for n in TABLES] + [game_data.data_file('world.json', proto)]:
                h.update(os.path.basename(path).encode() + b'\n')
                h.update(open(path, 'rb').read())      # a table that is not there: no keys
        if romfs:
            import import_cache
            h.update(import_cache.romfs_identity(romfs).encode())
    except Exception as e:  # noqa: BLE001
        print(f'rooms: no keys: {type(e).__name__}: {e}', flush=True)
        return None
    return h.hexdigest()


def room_key(everyones, row, rows_of_room):
    """The room's key: the global digest, its row and the rows of the tables that are its own."""
    own = json.dumps([row, rows_of_room], sort_keys=True, default=str)
    return hashlib.sha256(('%s\n%s' % (everyones, own)).encode()).hexdigest()


def load(dest):
    try:
        with open(os.path.join(dest, FILE), encoding='utf-8') as f:
            d = json.load(f)
        return dict(d['rooms']) if d['version'] == VERSION else {}
    except (OSError, ValueError, KeyError, TypeError):
        return {}


def save(dest, keys):
    path = os.path.join(dest, FILE)
    with open(path + '.part', 'w', encoding='utf-8') as f:
        json.dump({'version': VERSION, 'rooms': keys}, f, indent=1, sort_keys=True)
    os.replace(path + '.part', path)


def rooms_to_make(named, stood, log):
    """A row that names a room ALWAYS makes it again: it is the release's own word that the room changed, and a room kept wrongly costs more than one
    made again. A key that stands is only said, never acted on."""
    if stood:
        log(f'rooms: {len(stood)} named rooms have the key they were made from; a row names them, so they are made again')
    return set(named)


def stand(dest, names, now, old_entries, files_of):
    """The rooms of `names` whose key stands: the key is the one kept, the game has the room's entry and every file the entry names."""
    held = load(dest)
    return {n for n in names if n in now and held.get(n) == now[n] and n in old_entries
            and all(os.path.isfile(os.path.join(dest, f)) for f in files_of({n: old_entries[n]}))}
