"""SF-7: the kind of every Let's Go field material and node, read from letsgo_kinds.json (one table for the whole
game, not a list per area). Kinds:

- ground, paving: the ground one walks on (the heightmap is made of these, and of rock outside a cave);
- rock: cliffs and rocks (ground outdoors, where they are the terrain's steps; walls in a cave, never ground, SF-10);
- tree, building, fence, sign, prop: things that stand (SF-5 takes them off cells one walks on);
- ladder: a cave floor's ladder (MC-3): kept only where it stands on a FireRed warp to another floor, never in STANDING
  (it stands on a cell one walks on on purpose);
- walk: things one walks through (encounter grass, flowers): they stay and never show a cell blocked;
- bridge: a bridge's deck, rails and pillars (CE-3): neither ground nor standing: never taken away, and its deck is the
  ground of the cells one walks on over it (`bridge_deck`);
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
        t['_cave_rows'] = [(r['kind'], [re.compile(p) for p in r['patterns']]) for r in t.get('cave_materials', [])]
        t['_doors'] = [(r['kind'], [re.compile(p) for p in r['patterns']]) for r in t['door_kinds']]
        t['_deck'] = [re.compile(p) for p in t.get('bridge_deck', [])]
        t['_fountains'] = [re.compile(p) for p in t.get('fountains', [])]
        t['_foliage_props'] = [re.compile(p) for p in t['foliage_props']]
        t['_building_signs'] = [re.compile(p) for p in t.get('building_signs', [])]
        _table = t
    return _table


def kind(material, cave=False):
    """The kind of a material, or None when no row covers it. In a cave (`cave`) the table's `cave_materials` rows come first: a cave
    has no trees, and the shadow table that is a tree's shade outdoors is a cave's floor there."""
    n = (material or '').lower()
    key = (n, bool(cave))
    if key not in _cache:
        rows = (table()['_cave_rows'] if cave else []) + table()['_rows']
        _cache[key] = next((k for k, pats in rows if any(p.search(n) for p in pats)), None)
    return _cache[key]


def is_ground(material, cave=False):
    """Part of the ground one walks on (the heightmap): ground and paving; rock too outside a cave."""
    k = kind(material, cave)
    return k in ('ground', 'paving') or (k == 'rock' and not cave)


FLOOR_NORMAL = 0.65   # gf2glb's own: a triangle of a cliff or rock material whose normal points up this much lays the ground's picture


def is_floor_face(material, ny, cave=False):
    """MC-2: a triangle that is floor: ground, paving, and in a cave also an up-facing triangle (normal y `ny` above
    FLOOR_NORMAL) of a rock material: a cave's floor is drawn with cliff materials wearing the ground's picture, and
    its walls are the steep ones."""
    return is_ground(material, cave) or (cave and kind(material, cave) == 'rock' and ny > FLOOR_NORMAL)


def is_floor_or_wall(material, cave=False):
    """MC-10: a cave's floor and walls: ground, paving and rock of any slope (a part made only of these is bent to the levelled floor)."""
    return is_ground(material, cave) or (cave and kind(material, cave) == 'rock')


def is_grass(material, cave=False):
    """0.17.1: the grass of the ground (kind ground, a grass or blended-grass material): never a path's soil, paving or rock, so an area's
    ground colour (world_fit.area_ground_tint) is the colour of its lawn."""
    return kind(material) == 'ground' and (material or '').lower().startswith(('grass', 'greenblend'))


def is_standing(material, cave=False):
    """A thing that stands in the way (SF-5): trees, buildings, fences, signs, props; and rock in a cave."""
    k = kind(material, cave)
    return k in STANDING or (k == 'rock' and cave)


def is_foliage(material):
    """D-862 (#828): leaves: a tree (its crown, trunk and hedge rows: Pewter's tree05/tree06 hedges) or a potted or bedded plant
    (`foliage_props`, props of leaves). The importer marks their materials `foliage`; the game clears them whole in front of the lens
    at any height (the camera is never inside a wall of leaves), while the ground under the eye is never cleared."""
    n = (material or '').lower()
    return kind(material) == 'tree' or (kind(material) == 'prop' and any(p.search(n) for p in table()['_foliage_props']))


def is_walk(material):
    return kind(material) == 'walk'


def is_encounter_grass(material):
    """Let's Go's encounter grass (SF-8): shown only on FireRed's tall-grass cells."""
    n = (material or '').lower()
    return any(re.search(p, n) for p in table()['encounter_grass'])


def is_water(material):
    return kind(material) == 'water'


def is_bridge(material):
    return kind(material) == 'bridge'


def is_bridge_deck(material):
    """CE-3: a material of a bridge's deck (what one walks on, its end ramps included), not its rails and pillars."""
    n = (material or '').lower()
    return any(p.search(n) for p in table()['_deck'])


def is_fountain(material):
    """CE-5: a material of a fountain (a prop): the water inside its box is its own."""
    n = (material or '').lower()
    return any(p.search(n) for p in table()['_fountains'])


def is_building_sign(material):
    """CE-6: a signboard material that is part of its building (the Bike Shop's big sign): it moves with its building and is
    never a FireRed sign cell's sign."""
    n = (material or '').lower()
    return any(p.search(n) for p in table()['_building_signs'])


def is_sign_node(path):
    """MC-4: a node path (names joined by '/') one of whose names is a sign's (`sign_nodes`): every part under it is the
    sign's, whatever its material (a sign's glass is named `bldg_*`)."""
    segs = [s.lower() for s in path.split('/')]
    return any(k in s for s in segs for k in table()['sign_nodes'])


def is_statue_stone(path, material):
    """0.17.1 (Route 23): Let's Go's stone paving and its stone statues are drawn with the same materials (stone01_area01). A part of such a
    material under a node of a statue (road023_00_statue_group) is a statue, a prop standing on the ground: it is no ground, whatever its material."""
    return (material or '').lower().startswith('stone') and 'statue' in (path or '').lower()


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


def is_soft_card(name):
    """A light card (bm_comlight) is blended by its vertex alpha: as a cut-out its soft edge became a pale hard rectangle."""
    return bool(re.search(r'^bm_comlight', (name or '').lower()))


def door_kind(name):
    """The kind of a door node name or of a FireRed map an entry leads to: house, pc, shop, gym, museum, gate, cave."""
    n = (name or '').lower()
    return next((k for k, pats in table()['_doors'] if any(p.search(n) for p in pats)), None)


RECIPE_ROWS = os.path.join(HERE, '..', '..', '..', 'installer', 'recipes')   # Setup's row files; the copy of these tools Setup carries has none beside it
AREA_WORDS = ('all', 'kit', 'battle', 'spawns')   # what a row's `areas` may name besides a map


def recipe_table(rows=None):
    """Setup's recipe table (parsed), joined from its row files by tools/join_recipes.py (D-1039: the joined file is in no commit). None when
    the row files or the script are not beside these tools (the copy of them Setup carries)."""
    rows = rows or RECIPE_ROWS
    script = os.path.join(HERE, '..', '..', '..', 'tools', 'join_recipes.py')
    if not (os.path.isdir(rows) and os.path.isfile(script)):
        return None
    import importlib.util
    spec = importlib.util.spec_from_file_location('join_recipes', script)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return json.loads(module.join(rows))


def scenery_rows(rows=None):
    """The rows of the letsgo_scenery group in Setup's table (the join of installer/recipes), oldest first: every change to what the
    scenery import makes, one row each. A row's id is its board piece's id; the rows that were recipe numbers are
    `letsgo_scenery-<n>` and carry the number in `was`. None when the table is not beside these tools."""
    table = recipe_table(rows)
    if table is None:
        return None
    return next(r['rows'] for r in table['recipes'] if r['group'] == 'letsgo_scenery')


def import_note(letsgo_dir):
    """What Setup's own note (letsgo/import.json) says made a Let's Go scenery import: (the frozen recipe number, the ids of the
    rows it lists). A note without a number says 0. None when there is no note for the scenery."""
    note = os.path.join(letsgo_dir, 'import.json')
    if os.path.exists(note):
        try:
            for n in json.load(open(note, encoding='utf-8')):
                if n.get('group') == 'letsgo_scenery':
                    recipe = n.get('recipe')
                    return (recipe if isinstance(recipe, int) else 0, [i for i in n.get('rows') or [] if isinstance(i, str)])
        except (ValueError, AttributeError, TypeError):
            pass
    return None


def missing_rows(note, rows):
    """The rows of the table an import's note lacks, in the table's order. A note with recipe R holds every row with `was` up
    to R, and every row it lists by id."""
    recipe, ids = note
    return [r for r in rows if not (r.get('was') is not None and r['was'] <= recipe) and r['id'] not in ids]


def older_import(letsgo_dir, rows=None):
    """One line when the import here lacks a row of the table (which rows, what to do), else None: a tool that reads an import
    says this instead of failing on a field the old import lacks. With Setup's note: the rows of the table the note does not
    hold. Without one (an importer run by hand): read from what the import wrote (every map with its fills' scenes and its
    models, else older)."""
    again = 'make the scenery again (Setup, or tools/letsgo/import_letsgo_field.py).'
    note = import_note(letsgo_dir)
    if note is not None:
        rows = scenery_rows() if rows is None else rows
        lacks = missing_rows(note, rows) if rows is not None else []
        if not lacks:
            return None
        ids = [r['id'] for r in lacks]
        named = ', '.join(ids) if len(ids) <= 4 else '%s, %s ... %s' % (ids[0], ids[1], ids[-1])
        made = 'recipe %d' % note[0] if not note[1] else 'the %d rows its note lists' % len(note[1])
        return (f"The Let's Go scenery in {letsgo_dir} was made by {made} and lacks {len(ids)} row(s) of installer/recipes.json "
                f"this tool needs ({named}): {again}")
    path = os.path.join(letsgo_dir, 'scenery.json')
    if not os.path.exists(path):
        return None
    manifest = json.load(open(path, encoding='utf-8'))
    if manifest and all('models' in e and 'buildings' in e.get('fit', {}) for e in manifest.values()):
        return None
    return (f"The Let's Go scenery in {letsgo_dir} was made by an older importer (its maps lack the fills' scenes or the models "
            f"this tool reads): {again}")


def row_faults(table, maps):
    """What is wrong with the rows of a recipe table (the parsed installer/recipes.json), one plain line each; empty when it
    is sound. A row's id is in the whole table once (it is a board piece's id, so two branches cannot pick the same one), and
    every `areas` entry is "all", "kit", "battle", "spawns" or a map in `maps`."""
    faults, seen = [], set()
    for group in table['recipes']:
        for row in group.get('rows', []):
            rid = row.get('id')
            if not rid or rid in seen:
                faults.append('%s: row id %r is %s' % (group['group'], rid, 'in the table twice' if rid else 'missing'))
            seen.add(rid)
            areas = row.get('areas')
            areas = [areas] if isinstance(areas, str) else areas
            if not areas:
                faults.append('%s: row %s names no areas' % (group['group'], rid))
            for a in areas or []:
                if a not in AREA_WORDS and a not in maps:
                    faults.append('%s: row %s names %r, which is no map and none of %s' % (group['group'], rid, a, ', '.join(AREA_WORDS)))
    return faults


def unclassified(materials):
    """The materials of a list that no row covers."""
    return sorted({m for m in materials if kind(m) is None})
