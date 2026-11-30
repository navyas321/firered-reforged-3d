"""SF-7: the kind of every Let's Go field material and node, read from letsgo_kinds.json (one table for the whole
game, not a list per area). Kinds:

- ground, paving: the ground one walks on (the heightmap is made of these, and of rock outside a cave);
- rock: cliffs and rocks (ground outdoors, where they are the terrain's steps; walls in a cave, never ground, SF-10);
- tree, building, fence, sign, prop: things that stand (SF-5 takes them off cells one walks on);
- walk: things one walks through (encounter grass, flowers): they stay and never show a cell blocked;
- water.

Door nodes are named by their node (`door_nodes`); a door's kind (house, pc, shop, gym, museum, gate, cave) and a
FireRed entry's kind come from `door_kinds`, so a FireRed entry with no Let's Go door gets a building of its kind.
"""
import json
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
TABLE = os.path.join(HERE, 'letsgo_kinds.json')
STANDING = ('tree', 'building', 'fence', 'sign', 'prop')
_table = None
_cache = {}


def table():
    global _table
    if _table is None:
        t = json.load(open(TABLE, encoding='utf-8'))
        t['_rows'] = [(r['kind'], [re.compile(p) for p in r['patterns']]) for r in t['materials']]
        t['_doors'] = [(r['kind'], [re.compile(p) for p in r['patterns']]) for r in t['door_kinds']]
        _table = t
    return _table


def kind(material):
    """The kind of a material, or None when no row covers it."""
    n = (material or '').lower()
    if n not in _cache:
        _cache[n] = next((k for k, pats in table()['_rows'] if any(p.search(n) for p in pats)), None)
    return _cache[n]


def is_ground(material, cave=False):
    """Part of the ground one walks on (the heightmap): ground and paving; rock too outside a cave."""
    k = kind(material)
    return k in ('ground', 'paving') or (k == 'rock' and not cave)


def is_standing(material, cave=False):
    """A thing that stands in the way (SF-5): trees, buildings, fences, signs, props; and rock in a cave."""
    k = kind(material)
    return k in STANDING or (k == 'rock' and cave)


def is_walk(material):
    return kind(material) == 'walk'


def is_encounter_grass(material):
    """Let's Go's encounter grass (SF-8): shown only on FireRed's tall-grass cells."""
    n = (material or '').lower()
    return any(re.search(p, n) for p in table()['encounter_grass'])


def is_water(material):
    return kind(material) == 'water'


def is_door_node(path):
    """A node path (names joined by '/') one of whose names marks a doorway, gate or cave mouth."""
    segs = [s.lower() for s in path.split('/')]
    return any(k in s for s in segs for k in table()['door_nodes'])


def door_node(path):
    """The name of the door node in a node path (the deepest one), or None."""
    segs = path.split('/')
    for s in reversed(segs):
        if any(k in s.lower() for k in table()['door_nodes']):
            return s
    return None


def door_kind(name):
    """The kind of a door node name or of a FireRed map an entry leads to: house, pc, shop, gym, museum, gate, cave."""
    n = (name or '').lower()
    return next((k for k, pats in table()['_doors'] if any(p.search(n) for p in pats)), None)


def unclassified(materials):
    """The materials of a list that no row covers."""
    return sorted({m for m in materials if kind(m) is None})
