"""The door table of the world table's models (import_letsgo_field.hand_over_doors), written by a whole run's parent and read by its part
processes. It is plain data (tuples, floats, strings), kept exactly as made: pickle. It holds no map's state (test_couplings), only what
the game's own files and the table say, the same for every part.
"""
import pickle
import struct

TAIL = struct.Struct('<Q')      # the last 8 bytes: where the index starts


def write(path, table):
    """One pickle per model (so a part can read only the models it needs), then the index {key: (offset, length)}, then where the index starts."""
    index = {}
    with open(path, 'wb') as f:
        for key, value in table.items():
            blob = pickle.dumps(value, protocol=4)
            index[key] = (f.tell(), len(blob))
            f.write(blob)
        at = f.tell()
        f.write(pickle.dumps(index, protocol=4))
        f.write(TAIL.pack(at))


def read(path, keys=None):
    """The table, or only `keys` of it (every key must be in the file: a KeyError names the first that is not)."""
    with open(path, 'rb') as f:
        f.seek(-TAIL.size, 2)
        end = f.tell()
        (at,) = TAIL.unpack(f.read(TAIL.size))
        f.seek(at)
        index = pickle.loads(f.read(end - at))
        out = {}
        for key in (index if keys is None else sorted(keys)):
            offset, length = index[key]
            f.seek(offset)
            out[key] = pickle.loads(f.read(length))
        return out
