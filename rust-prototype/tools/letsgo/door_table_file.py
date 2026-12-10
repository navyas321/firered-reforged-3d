"""The door table of the world table's models (import_letsgo_field.hand_over_doors), written by a whole run's parent and read by its part
processes. It is plain data (tuples, floats, strings), kept exactly as made: pickle. It holds no map's state (test_couplings), only what
the game's own files and the table say, the same for every part.
"""
import pickle


def write(path, table):
    with open(path, 'wb') as f:
        pickle.dump(table, f, protocol=4)


def read(path):
    with open(path, 'rb') as f:
        return pickle.load(f)
