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
        t['_fence_nodes'] = [re.compile(p) for p in t.get('fence_nodes', [])]
        t['_floor_patches'] = [re.compile(p) for p in t.get('floor_patches', [])]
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


def is_fence_node(path):
    """A node whose name starts `fence` (letsgo_kinds.json `fence_nodes`): all it holds is a fence, whatever material it wears."""
    return any(p.search(seg) for p in table()['_fence_nodes'] for seg in (path or '').lower().split('/'))


def is_floor_patch(material):
    """A patch of ground laid on a cave's floor whose soft edge is a mask the game does not read (letsgo_kinds.json `floor_patches`):
    a cave leaves it out and the floor under it shows."""
    n = (material or '').lower()
    return any(p.search(n) for p in table()['_floor_patches'])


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


def is_stepping_stone(material):
    """maps-one-by-one-ground: a road's flat stone slabs (letsgo_kinds.json `stepping_stones`): paving that is part of the picture, not of the sheet under it."""
    n = (material or '').lower()
    return any(re.search(p, n) for p in table()['stepping_stones'])


def is_encounter_grass(material):
    """Let's Go's encounter grass (SF-8): shown only on FireRed's tall-grass cells."""
    n = (material or '').lower()
    return any(re.search(p, n) for p in table()['encounter_grass'])


def is_water(material):
    return kind(material) == 'water'


def is_sea_rock(material):
    """Let's Go's searock02_com ('^sea'): water-kind by its name, but a rock that stands out of the water, so nothing of it stays in a cell one walks."""
    return 'searock' in (material or '').lower()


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


_node_memo = {}


def _node_says(which, path, names):
    """Whether one of the names of a node path (joined by '/') holds one of `names`: what is_sign_node and is_door_node ask. Asked about the same
    paths millions of times in one import (a part's path for each of its parts), so each answer is kept, for as long as the table's list of names is
    the same list (a table read again or replaced starts the answers over)."""
    held = _node_memo.get(which)
    if held is None or held[0] is not names:
        held = _node_memo[which] = (names, {})
    seen = held[1]
    r = seen.get(path)
    if r is None:
        segs = [s.lower() for s in path.split('/')]
        r = seen[path] = any(k in s for s in segs for k in names)
    return r


def is_sign_node(path):
    """MC-4: a node path (names joined by '/') one of whose names is a sign's (`sign_nodes`): every part under it is the
    sign's, whatever its material (a sign's glass is named `bldg_*`)."""
    return _node_says('sign', path, table()['sign_nodes'])


def is_statue_stone(path, material):
    """0.17.1 (Route 23): Let's Go's stone paving and its stone statues are drawn with the same materials (stone01_area01). A part of such a
    material under a node of a statue (road023_00_statue_group) is a statue, a prop standing on the ground: it is no ground, whatever its material."""
    return (material or '').lower().startswith('stone') and 'statue' in (path or '').lower()


def is_door_node(path):
    """A node path (names joined by '/') one of whose names marks a doorway, gate or cave mouth."""
    return _node_says('door', path, table()['door_nodes'])


DOOR_SHEETS = ('door', 'gate')     # doorway01_com, cavegate01_01_com, gate01_03_com, bldg_pc_door01_com, road022_door01_01 ...


def is_door_sheet(material):
    """BUG-c8f5c8c9: a door, a doorway's dark sheet, a gate leaf or a cave's gate is one sheet with no back. Let's Go draws it from the
    side one walks up to; the field camera also sees it from behind (a gate's back, a doorway from inside its cut-away building), where
    culled it showed nothing. Such a material is drawn from both sides (gf2glb.convert)."""
    name = (material or '').lower()
    return any(w in name for w in DOOR_SHEETS)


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


def is_glass(name):
    """G18: a glass material of a room's model or of a piece cut from one (glass01_t001r0301, glass03_t011r04, glass02_t007r08)."""
    return bool(re.match(r'^glass\d', (name or '').lower()))


def is_see_through_glass(mat):
    """G18 (decided for the owner 12-21): a glass material whose own blend state is BlendMode 5 (the Emission and room shaders' glass of a machine's tube)
    is written see-through (glTF alphaMode BLEND, which the game reads as extras.lg.blend5 on a plain card). Glass the shader gives BlendMode 0 (a window's
    FieldWindowShader) stays as it was. `mat`: a gfbmdl material ({'name', 'values'})."""
    return is_glass(mat.get('name')) and (mat.get('values') or {}).get('BlendMode', 0) == 5


def soft_of(cave):
    """The test for a material written blended by its own alpha: a cave's light cards, outdoors a ground shadow's picture. One place, so a map's
    scenes and the fill things made from its models cannot differ (the fills were cut at one half: black squares round a tree's foot)."""
    return is_soft_card if cave else is_shadow_decal


def is_shadow_decal(name):
    """BUG-37debd39: a shadow decal (shadow01_01_2, shadow01_forest; not the cave floors' shadowtable) is a soft shadow picture: blended by its own alpha,
    as a cut-out at 0.5 it was a thin hard outline square on the grass (Saffron and its connection)."""
    n = (name or '').lower()
    return n.startswith('shadow') and not n.startswith('shadowtable')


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


# Brilliant Diamond's rows name kinds (whole numbers) or one of three words, as installer/src/notes.rs reads them: "moves" (only the moves played as that game
# made them), "none" (the change touches nothing already
# made) and "numbers" (written on the models already made, no game file opened). They are legal for that group only.
BD_GROUP = 'bdsp_pokemon'
BD_WORDS = ('none', 'numbers', 'moves')
# A Let's Go Pokemon row may name the kinds it covers by their keys ("snorlax"): Setup makes those alone.
POKEMON_GROUP, KIND_KEY = 'letsgo_pokemon', re.compile(r'[a-z][a-z0-9_]*')
# The made world's rows name its places as Let's Go does (road001, town001, t001r0101), besides FireRed's map ids.
WORLD_GROUP, ZONE_CODE = 'letsgo_world', re.compile(r'((town|road)\d{3}|[a-z]\d{3}[a-z]{1,5}\d{2,4})(_\d{1,2})?|(forest|gogo_park|gogo_play|safari|underground)\d{2,3}(_\d{2})?')


def row_faults(table, maps):
    """What is wrong with the rows of a recipe table (the parsed installer/recipes.json), one plain line each; empty when it
    is sound. A row's id is in the whole table once (it is a board piece's id, so two branches cannot pick the same one), and
    every `areas` entry is "all", "kit", "battle", "spawns" or a map in `maps` (the bdsp_pokemon group: also kinds, "none", "numbers", "moves"; the letsgo_world group: also Let's Go's zone codes)."""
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
                if group['group'] == BD_GROUP and (a in BD_WORDS or a.isdigit()):
                    continue
                if group['group'] == WORLD_GROUP and ZONE_CODE.fullmatch(a):
                    continue
                if group['group'] == POKEMON_GROUP and a not in (*AREA_WORDS, *BD_WORDS) and a not in maps and KIND_KEY.fullmatch(a):
                    continue
                if a not in AREA_WORDS and a not in maps:
                    faults.append('%s: row %s names %r, which is no map and none of %s' % (group['group'], rid, a, ', '.join(AREA_WORDS)))
    return faults


def unclassified(materials):
    """The materials of a list that no row covers."""
    return sorted({m for m in materials if kind(m) is None})

# C39: what stands on the ground and the one vertex it stands on, one rule for the importer (gf2glb.convert `stand`, which sets that vertex on
# FireRed's ground) and the census (float_census.py, which checks it is there), so both measure the same point. Read from the Let's Go
# material's own name and shader, which the importer has and the made scene keeps (the material's name before '|', `extras.lg.shader`).
_HEDGE = re.compile(r'plant|hedge', re.I)
_BOULDER = re.compile(r'(^|[|_])rock\d', re.I)


def standing_piece(material):
    """'tree', 'hedge' or 'boulder' for a Let's Go material (its own name) of a piece that stands on the ground, else None."""
    k = kind(material)
    if k == 'tree':
        return 'tree'
    if k == 'prop' and _HEDGE.search(material or ''):
        return 'hedge'
    if k == 'rock' and _BOULDER.search(material or ''):
        return 'boulder'
    return None


def is_foot_part(piece, material, shader):
    """Whether a part (one material) of a standing piece is what it stands on: a tree's trunk (the parts no FieldTreeShader draws: the
    crown's cards hang from the trunk and touch nothing), a boulder's rock (not the grass blended round it), all of a hedge."""
    if piece == 'tree':
        return not (shader or '').startswith('FieldTreeShader')
    if piece == 'boulder':
        return kind(material) == 'rock'
    return True


def foot(vertices):
    """The vertex a piece stands on: its lowest, and of the lowest the one of least x, then z."""
    return min(vertices, key=lambda v: (v[1], v[0], v[2]))


def standing_pieces(tris, place, owner=None):
    """The standing pieces of one mesh, one rule for the importer (gf2glb: the seam and the seat; a fill's seat) and the census.

    `tris`: [(Let's Go material, shader, (u, v, w))] the mesh's triangles of a standing material (standing_piece not None), as drawn; u, v, w
    are vertex keys and `place(key)` is a vertex's (x, y, z). A piece is the triangles joined by a shared vertex or a shared place (a trunk
    split at its picture's seams is one piece). Its foot (`foot` key) is the lowest vertex of its foot parts (is_foot_part; of the lowest the
    one of least x, then z, then the least key). A tree piece with no foot part is a crown. When the mesh has a trunk, each crown part (crown
    triangles joined by a shared vertex only: two trees' cards can touch) hangs from the trunk `owner` names (tree_crowns.owners: {crown
    vertex key: a vertex key of its trunk}, decided from the file's own places): `follows` is that trunk's piece index, and the crown has no
    foot. With no trunk in the mesh (a small tree drawn by its crown shader alone) any piece without a foot part stands on its own lowest
    vertex. A crown vertex `owner` does not name, or a trunk not among the pieces, stops with TreeCrownOwner.
    Returns [dict(kind, foot, verts, follows, card)] in the order the triangles first meet each piece; `card` is True for a tree piece of a mesh
    with no trunk (a grove of cards: nothing says which cards are one tree)."""
    parent = {}

    def find(a):
        while parent.setdefault(a, a) != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    def crown(material, shader):
        return standing_piece(material) == 'tree' and not is_foot_part('tree', material, shader)
    has_trunk = any(standing_piece(m) == 'tree' and not crown(m, s) for m, s, _ in tris)
    first_at = {}
    for material, shader, t in tris:
        if not (has_trunk and crown(material, shader)):
            for k in t:
                o = first_at.setdefault(place(k), k)
                parent[find(k)] = find(o)
        parent[find(t[1])] = find(t[0])
        parent[find(t[2])] = find(t[0])
    groups = {}
    for material, shader, t in tris:
        kind = standing_piece(material)
        g = groups.setdefault(find(t[0]), dict(kind=kind, feet=set(), verts=set()))
        g['verts'].update(t)
        if is_foot_part(g['kind'], material, shader):
            g['feet'].update(t)

    def lowest(keys):
        return min(keys, key=lambda k: (place(k)[1], place(k)[0], place(k)[2], k))
    out = [dict(kind=g['kind'], foot=lowest(g['feet']) if g['feet'] else None, verts=g['verts'], follows=None, card=False) for g in groups.values()]
    trunk_at = {}
    for i, p in enumerate(out):
        if p['kind'] == 'tree' and p['foot'] is not None:
            for v in p['verts']:
                trunk_at[v] = i
    for p in out:
        if p['foot'] is not None:
            continue
        if p['kind'] == 'tree' and trunk_at:
            if owner is None:
                raise TreeCrownOwner(f'a crown of {len(p["verts"])} vertices and no owners (tree_crowns.owners) to hang it from')
            got = set()
            for v in p['verts']:
                if v not in owner:
                    raise TreeCrownOwner(f'crown vertex {v} has no owner trunk')
                if owner[v] not in trunk_at:
                    raise TreeCrownOwner(f'crown vertex {v} hangs from trunk vertex {owner[v]}, which no drawn trunk holds')
                got.add(trunk_at[owner[v]])
            if len(got) != 1:
                raise TreeCrownOwner(f'one crown part (vertex {min(p["verts"])}) hangs from {len(got)} trunks')
            p['follows'] = got.pop()
        else:
            p['foot'] = lowest(p['verts'])
            p['card'] = p['kind'] == 'tree'      # a tree of a mesh with no trunk: one card (or a few joined) of a grove, standing_seats keeps its height over the ground
    return out


def trunk_pieces(pieces):
    """{vertex: piece index} of the trunks among `standing_pieces`' pieces."""
    return {v: i for i, p in enumerate(pieces) if p['kind'] == 'tree' and p['foot'] is not None for v in p['verts']}


def owners_on(owner, trunk_of, corners):
    """`owner` ({crown vertex: a corner of its trunk}) over a trunk that lost faces: a crown whose trunk corner is not among `corners` (the vertices
    the trunks still draw or keep) is handed to the least of them on the same trunk (`trunk_of`, trunk_pieces). A trunk with none left keeps its corner."""
    stays = {}
    for v in corners:
        if v in trunk_of and (trunk_of[v] not in stays or v < stays[trunk_of[v]]):
            stays[trunk_of[v]] = v
    return {v: t if t in corners or t not in trunk_of else stays.get(trunk_of[t], t) for v, t in owner.items()}


class TreeCrownOwner(Exception):
    """A crown that standing_pieces cannot hang from its trunk: no owner, or an owner trunk that is not drawn."""


class CardNoGround(Exception):
    """A card of a trunkless tree mesh with no authored ground under its lowest vertex (the scene draws none there, or the caller gave none):
    standing_seats cannot keep its height over the ground. `x`, `z`: its lowest vertex (model units)."""

    def __init__(self, x, z, why, where=''):
        super().__init__(f'CardNoGround: a card of a mesh with no trunk has {why} under its lowest vertex at model place ({x:.3f}, {z:.3f}){where}')
        self.x, self.z, self.why = x, z, why


FOLDED = [0]      # C39c: the card fragments the last standing_seats joined into one seat (the caller zeroes it before, reads it after)

class StandingClash(Exception):
    """Two standing pieces of one part set down by different heights (standing_seats' third value): the part cannot follow both."""


def refuse_clash(clash, where, root=None):
    """The importers' answer to standing_seats' clash: a named stop, never a print and on. `clash` from standing_seats is {part: [(kind, (x, z) of the
    piece's foot in model units, the seat it would get)]}: the message names each piece (card, trunk, or its own kind), its foot as a map cell when
    `root` (tx, tz, scale) is given (model units otherwise) and the height it would be set down by, so the next failure says what it is."""
    if clash:
        text = f'StandingClash({where}): {len(clash)} part(s) hold two standing pieces set down by different heights (C39)'
        if isinstance(clash, dict):
            parts = []
            for r, pieces in sorted(clash.items()):
                names = []
                for kind, (x, z), dy in pieces:
                    at = f'cell ({round(x * root[2] + root[0])}, {round(z * root[2] + root[1])})' if root else f'model place ({x:.3f}, {z:.3f})'
                    names.append(f'{kind} foot {at} seat {dy:+.3f}')
                parts.append(f'part {r}: ' + ', '.join(names))
            text += ': ' + '; '.join(parts[:6]) + (f'; and {len(parts) - 6} more' if len(parts) > 6 else '')
        raise StandingClash(text)


def piece_feet(pieces):
    """{vertex: the foot vertex its piece stands on} (a crown's: its trunk's foot) for scenery_kinds.standing_pieces' list."""
    out = {}
    for p in pieces:
        f = p['foot'] if p['foot'] is not None else pieces[p['follows']]['foot']
        for v in p['verts']:
            out[v] = f
    return out


def standing_seats(pieces, pos, comps, stand, authored=None):
    """C39: where the standing pieces of one mesh (scenery_kinds.standing_pieces over its drawn triangles, `pos` their places) are set down:
    each piece's foot goes onto the ground the game draws, stand(x, z) in model units, and the parts its triangles are in move with it (a
    crown by its trunk's foot). Returns ({part index: dy}, {vertex: y}, {parts two pieces moved differently}): the vertices of a piece at its
    foot's height are given stand's own value, so the scene keeps the foot on the ground to the last bit; every other vertex moves by its
    part's dy. A card (a tree piece of a mesh with no trunk, `card`) is not set down by its foot: it keeps its authored height over the scene's own
    ground, so its part moves by stand(x, z) less `authored(x, z)`, the height (model units) of the ground the model itself has under the card's
    lowest vertex (None where it draws none: stops with CardNoGround, and so does a call that gives no `authored`); the bottom cards of a grove land
    on the ground the game draws and the cards above them keep their place over them. Where stand(x, z) is None the piece is not set down: it, and
    a crown that hangs from it, keep what the caller's other moves give their parts (C39b: on a map that keeps its own ground, only a foot on
    ground the import reshaped is set down)."""
    owner = {}
    for ci, comp in enumerate(comps):
        for v in comp:
            owner[v] = ci
    seat = {}
    for i, p in enumerate(pieces):
        if p['foot'] is not None:
            x, y, z = pos[p['foot']]
            g = stand(x, z)
            if g is None:
                continue
            if p['card']:
                a = None if authored is None else authored(x, z)
                if a is None:
                    raise CardNoGround(x, z, 'no authored ground' if authored is not None else 'no authored ground given')
                seat[i] = (g - a, None, None)
            else:
                seat[i] = (g - y, y, g)
    dy, exact, clash, setter = {}, {}, {}, {}
    # Cards of one part (Route 2): the part is one tree whose cards the crown cut (SF-15) left apart in the DRAWN list, so
    # its pieces are fragments of one tree and not two standing things: the part takes the seat of its lowest card (the lowest foot, then the
    # first piece) and the fragments move with it. A card against a trunk, or two trunks, still clash.
    lowest_card, other_in_part, cards_in = {}, set(), {}
    for i, p in enumerate(pieces):
        own = i if p['foot'] is not None else p['follows']
        if own not in seat:
            continue
        for v in p['verts']:
            r = owner[v]
            if not p['card']:
                other_in_part.add(r)
            elif i in seat:
                cards_in.setdefault(r, set()).add(i)
                key = (pos[p['foot']][1], i)
                if r not in lowest_card or key < lowest_card[r][0]:
                    lowest_card[r] = (key, seat[i][0])
    FOLDED[0] += sum(len(c) - 1 for r, c in cards_in.items() if r not in other_in_part)
    for i, p in enumerate(pieces):
        own = i if p['foot'] is not None else p['follows']
        if own not in seat:
            continue
        for v in p['verts']:
            r = owner[v]
            d = lowest_card[r][1] if p['card'] and r not in other_in_part else seat[own][0]
            who = (('card' if p['card'] else 'trunk' if pieces[own]['kind'] == 'tree' else pieces[own]['kind']), tuple(pos[pieces[own]['foot']][i] for i in (0, 2)), d)
            if dy.setdefault(r, d) != d:
                clash.setdefault(r, [setter[r]])
                if who not in clash[r]:
                    clash[r].append(who)
            setter.setdefault(r, who)
        if p['foot'] is not None and not p['card']:
            _, y, g = seat[i]
            for v in p['verts']:
                if pos[v][1] == y:
                    exact[v] = g
    return dy, exact, clash


def whole_moves(pieces, comps, dy, seated=()):
    """Q1 (BUG-85342e11): a tree, hedge or boulder moves whole. A piece the seat does not set down (`seated`: the parts standing_seats moved)
    moves as the part that holds its foot, and its crown with it, whatever the change under each other part's own middle: a trunk is drawn as
    several parts (split at its picture's seams) and its crown's cards are parts of their own, so a lift measured part by part sheared one tree
    into pieces (after the seat, 278 trees and 5 boulders on 25 maps stood a median 0.88 and up to 2.6 higher over the ground than Let's Go has
    them: a crown part or a sliver of trunk read as a piece standing on its own). `pieces`: standing_pieces over the triangles drawn; `comps`: the mesh's parts; `dy`: {part
    index: the move the caller's other rules give it}. Returns ({part index: dy}, {parts two pieces would move differently})."""
    owner = {}
    for ci, comp in enumerate(comps):
        for v in comp:
            owner[v] = ci
    out, clash = {}, set()
    for i, p in enumerate(pieces):
        own = i if p['foot'] is not None else p['follows']
        if own is None:
            continue
        f = owner[pieces[own]['foot']]
        if f in seated or f not in dy:
            continue
        d = dy[f]
        for v in p['verts']:
            r = owner[v]
            if r in seated:
                continue
            if out.setdefault(r, d) != d:
                clash.add(r)
    return out, clash
