"""The second dress: Brilliant Diamond's pieces for a place whose layer says `dress2` (layers/dress2.py), written as the zone's own model
(models/<zone>.glb, which a place Let's Go lacks has not otherwise), so the game reads it as any zone's. What it stands in the place of leaves
models/<zone>.json; Let's Go's list is kept beside it (<zone>.letsgo.json). It writes neither zone nor layer. Made: every set of dress2. `villa` is a house front on the door that leads into the place marked so; the others but `ruin_room` are grade B (the set's floor and wall on the plan's shape). `ruin_room`
(the Tanoby chambers: one Sinnoh ruin room whole,
as the shell round FireRed's walked cells; where its floor is smaller than them, as FireRed's chambers are, its floor and wall pictures on the plan's
own shape). Not wired into Setup."""
import json
import math
import os
import shutil
import struct
import tempfile

import made_buildings
import made_gates
import made_ground
import made_ice
import make_zone

# a set of dress2 -> its bundle (the zone table, plan-bdsp section 7); turnback: the room shape Turnback Cave repeats
SETS = {'ruin_room': 'prefab_map/d07r0103', 'turnback': 'prefab_map/d17r0102', 'stark': 'prefab_map/d16r0101', 'battle_tower': 'prefab_map/d31r0205',
        'ruin_hall': 'prefab_map/d07r0101', 'icefall': 'prefab_map/d20r0102', 'spear_pillar': 'prefab_map/d05r0114', 'legend_room': 'prefab_map/d10r0502',
        'villa': 'fields/area014'}
HOUSE = 'P_D_014_House_01'      # a Resort Area house: 4 squares wide from its mesh's x 0, 3 deep behind z 0, its door in the second square
SNOWED = 'icefall_cave_'      # the places whose floor is snow (made_ice.snow_picture)
PICTURE = ('_MainTex', '_LayerTex')      # a material's picture; Sinnoh's floors and walls bind only their second layer's


def pictured(material):
    return next((material['pictures'][slot] for slot in PICTURE if slot in material['pictures']), None) if material else None
# seam rule 2: nothing built for a body (a stair, a door); water, light cards and shadows are ours
ROLES = (('floor', ('floor', 'ground')), ('wall', ('wall', 'cliff')), ('rock', ('rock',)), ('column', ('piller', 'pillar')), ('thing', ('statue', 'partition')))
NOT_TAKEN = ('stair', 'water', 'gradlight', 'blackfloor', 'landing', 'entrance', 'wallhole', 'landmark', 'shadow')


def role_of(name):
    """'floor', 'wall', 'rock', 'column' or 'thing' of a piece by its object's name; None for what is not taken."""
    word = name.lower()
    if any(w in word for w in NOT_TAKEN):
        return None
    return next((role for role, words in ROLES if any(w in word for w in words)), None)


def stood(surface, world):
    """(positions, normals) of a mesh's surfaces (x mirrored, bdsp_place.surfaces) where `world` (Unity's axes) stands it, x mirrored."""
    def turned(v, w):
        u = (-v[0], v[1], v[2])
        r = [sum(world[i][k] * u[k] for k in range(3)) + w * world[i][3] for i in range(3)]
        return (-r[0], r[1], r[2])
    normals = [turned(n, 0) for n in surface['normals']]
    return ([turned(p, 1) for p in surface['positions']],
            [tuple(c / (math.sqrt(sum(a * a for a in n)) or 1.0) for c in n) for n in normals])


def box(points):
    return [min(p[i] for p in points) for i in range(3)], [max(p[i] for p in points) for i in range(3)]


def built(zone, pieces, mesh_of, log):
    """[(material, positions, normals, uvs, triangles)] of the dress in the zone's cells; ValueError where the room cannot hold the plan."""
    walked = [(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c not in '# ~']
    stands = []      # (piece, role, surface, positions, normals)
    for p in pieces:
        role = role_of(p['name'])
        if role:
            surface = mesh_of(p['mesh'])
            stands.append((p, role, surface, *stood(surface, p['world'])))
    floor = [q for _, role, _, positions, _ in stands if role == 'floor' for q in positions]
    if not floor or not walked:
        raise ValueError('no floor piece or no walked cell')
    low, high = box(floor)
    want = [min(x for x, _ in walked), min(z for _, z in walked)], [max(x for x, _ in walked) + 1, max(z for _, z in walked) + 1]
    if want[1][0] - want[0][0] > high[0] - low[0] + 0.01 or want[1][1] - want[0][1] > high[2] - low[2] + 0.01:
        raise NoRoom('the room\'s floor (%.1f x %.1f) does not fit the plan\'s walked cells (%d x %d): grade B'
                         % (high[0] - low[0], high[2] - low[2], want[1][0] - want[0][0], want[1][1] - want[0][1]))
    move = [(want[0][0] + want[1][0] - low[0] - high[0]) / 2, -high[1], (want[0][1] + want[1][1] - low[2] - high[2]) / 2]
    out = []
    for p, role, surface, positions, normals in stands:
        positions = [tuple(q[i] + move[i] for i in range(3)) for q in positions]
        if role in ('rock', 'column', 'thing'):
            (x0, _, z0), (x1, _, z1) = box(positions)
            if any(x0 < x + 0.5 < x1 and z0 < z + 0.5 < z1 for x, z in walked):
                log('world: %s: the piece %s would stand on a walked cell: left out' % (zone['zone'], p['name']))
                continue
        for material, triangles in zip(p['materials'], surface['triangles']):
            if triangles and pictured(material) is not None:
                out.append((material, positions, normals, surface['uvs'], triangles))
    return out


class NoRoom(ValueError):
    """The room cannot hold the plan's walked cells: the place is grade B."""


def repeat_of(surface, positions, triangles):
    """How often the picture goes over one cell on these triangles (the middle of their ratios), 1 where none says."""
    said = []
    for a, b, c in triangles:
        e, f = ([positions[v][i] - positions[a][i] for i in range(3)] for v in (b, c))
        area = math.sqrt((e[1] * f[2] - e[2] * f[1]) ** 2 + (e[2] * f[0] - e[0] * f[2]) ** 2 + (e[0] * f[1] - e[1] * f[0]) ** 2)
        (p, q), (r, s), (t, u) = (surface['uvs'][v] for v in (a, b, c))
        picture = abs((r - p) * (u - q) - (t - p) * (s - q))
        if area > 1e-9 and picture > 1e-9:
            said.append(math.sqrt(picture / area))
    return sorted(said)[len(said) // 2] if said else 1.0


def tiled(zone, pieces, mesh_of):
    """Grade B: the plan's own shape in the set's floor and wall pictures, a tile on every dry open cell and a block on every '#' cell beside one.
    [(material, positions, normals, uvs, triangles)]; ValueError where the set has no floor or no wall picture."""
    worn = {}
    for p in pieces:
        role = role_of(p['name'])
        if role in ('floor', 'wall') and role not in worn:
            surface = mesh_of(p['mesh'])
            positions, _ = stood(surface, p['world'])
            for material, triangles in zip(p['materials'], surface['triangles']):
                if triangles and pictured(material) is not None:
                    worn[role] = material, repeat_of(surface, positions, triangles)
                    break
    if zone.get('zone', '').startswith(SNOWED):      # FireRed draws its plain floor icy (no behaviour says so): snow made by rule, not the set's floor
        worn['floor'] = dict(name='ice_snow', made_ice=True), made_ice.REPEAT
    for role in ('floor', 'wall'):
        if role not in worn:
            raise ValueError('no %s piece with a picture' % role)
    cells = zone['cells']
    open_ = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c not in '# ~']
    near = set(open_) | {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '~'}
    walls = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row)
             if c == '#' and any((x + dx, z + dz) in near for dx in (-1, 0, 1) for dz in (-1, 0, 1))]      # by a corner too: the tops close
    shut = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '#'} - set(walls)
    while True:      # a shut cell with drawn cells on two sides is a pocket in the walls' top, not past the outline
        more = {(x, z) for x, z in shut if sum(n in near or n in walls for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))) > 1}
        if not more:
            break
        walls, shut = walls + sorted(more), shut - more
    out = []
    free = inside(cells, walls)
    own = props(pieces, mesh_of) if free else []
    if own:      # a shut cell standing free in the room wears one of the set's own things, not a block
        walls = [c for c in walls if c not in free]
        for n, (x, z) in enumerate(sorted(free, key=lambda c: (c[1], c[0]))):
            out += stood_on(own[n % len(own)], x, z, zone['heights'][z][x] / make_zone.UNITS if 'heights' in zone else 0.0)
    # the first dress's made ground (made_ground.py) in the set's two pictures: a level's floor under the walked cells, a mass on every shut
    # cell that is no prop's, every side between two heights
    laid = [''.join('.' if (x, z) in free and own else c for x, c in enumerate(row)) for z, row in enumerate(cells)]
    floor = [list(row) for row in zone.get('floor', ())]
    for x, z in free if own and floor else ():      # a prop's cell names no floor: the one around it, so ice stays ice under a rock
        around = [floor[b][a] for a, b in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)) if (a, b) in near]
        if around:
            floor[z][x] = max(sorted(set(around)), key=around.count)
    shapes = made_ground.faces(dict(zone, **({'floor': [''.join(row) for row in floor]} if floor else {}), cells=laid, walls=[''.join('r' if c == '#' else ' ' for c in row) for row in laid]), {'r': 1.2})
    drawn = set(walls) | near | (set(free) if own else set())      # past the outline nothing is drawn (black, as before); under a prop, its floor

    def beside(quad):
        x, z = (sum(p[i] for p in quad) / 4 for i in (0, 2))
        flat = len({p[1] for p in quad}) == 1
        ways = [(0, 0)] if flat else [(-0.2, 0), (0.2, 0)] if quad[0][0] == quad[1][0] else [(0, -0.2), (0, 0.2)]
        return any((math.floor(x + dx), math.floor(z + dz)) in drawn for dx, dz in ways)
    ice = [r for r in ('ice', 'thin_ice') if r in shapes]      # no set has a sheet of its own: the one made ice (made_ice.py), as the first dress
    for role, roles in (('floor', [r for r in shapes if r not in ('wall', 'lid', 'shore', 'frost', 'nose', 'waterfall', *ice)]), ('ice', ice),
                        ('frost', [r for r in ('frost',) if r in shapes]), ('wall', [r for r in ('wall', 'lid', 'shore') if r in shapes])):
        if not roles:
            continue
        material, repeat = (dict(name='ice_made', made_ice=True), made_ice.REPEAT) if role == 'ice' else (
            (dict(name='ice_frost', made_ice=True), 1.0) if role == 'frost' else worn[role])
        positions, normals, uvs, triangles = [], [], [], []
        for quad in (q for r in roles for q in shapes[r] if beside(q)):
            u, v = [quad[1][i] - quad[0][i] for i in range(3)], [quad[2][i] - quad[0][i] for i in range(3)]
            normal = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
            length = math.sqrt(sum(n * n for n in normal)) or 1.0
            flat = len({p[1] for p in quad}) == 1
            along, top = 0 if quad[0][0] != quad[1][0] else 2, max(p[1] for p in quad)
            at = len(positions)
            positions += [tuple(p) for p in quad]
            normals += [tuple(n / length for n in normal)] * 4
            uvs += [(repeat * p[0], repeat * p[2]) if flat else (repeat * p[along], repeat * (top - p[1])) for p in quad]
            triangles += [(at, at + 1, at + 2), (at, at + 2, at + 3)]
        out.append((material, positions, normals, uvs, triangles))
    return out


def atlas(picture):
    """A set's picture of several pieces cut out of black: its top left corner holds none. Laid whole over a wall it showed them."""
    corner = picture.convert('RGB').crop((0, 0, max(1, picture.width // 32), max(1, picture.height // 32)))
    return max(high for _, high in corner.getextrema()) < 8


def as_model(drawn, picture_of, folder):
    """(model, settings) as gfbmdl.load and make_materials.settings give them, of `built`'s surfaces; its pictures written into `folder`."""
    names = list(dict.fromkeys(m['name'] for m, *_ in drawn))
    of = {m['name']: m for m, *_ in drawn}
    cropped = set()
    ice, ice_settings, ice_pictures = made_ice.material(snow=True)
    if any(of[name].get('made_ice') for name in names):
        made_ice.saved(ice_pictures, folder)
    for name in names:
        if of[name].get('made_ice'):
            continue
        picture = picture_of(pictured(of[name]))
        if atlas(picture):      # its straight courses alone, the lower half
            picture = picture.crop((0, picture.height // 2, picture.width, picture.height))
            cropped.add(name)
        picture.save(os.path.join(folder, name + '.png'))
    # the set's own pictures on the plain shader; the made ice as made_ice.py says it, its pictures after theirs
    textures = [n for n in names if not of[n].get('made_ice')]
    materials, settings = {}, {}
    for i, n in enumerate(textures):
        materials[n] = dict(name=n, shader='FieldObjectShader', maps=[('Texture01', i)], switches={}, values={}, colors={})
        settings[n] = dict(name=n, shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture=n, sampler={})])
    for n in names:
        if of[n].get('made_ice'):
            at = [m['name'] for m in ice['materials']].index(n)
            maps = [(slot, ice['textures'][t]) for slot, t in ice['materials'][at]['maps']]
            textures += [picture for _, picture in maps if picture not in textures]
            materials[n] = dict(ice['materials'][at], maps=[(slot, textures.index(picture)) for slot, picture in maps])
            settings[n] = ice_settings[at]
    materials, settings = [materials[n] for n in names], [settings[n] for n in names]
    meshes = []
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    for material, positions, normals, uvs, triangles in drawn:
        data = bytearray()
        for p, n, (u, v) in zip(positions, normals, uvs):
            data += struct.pack('<8f', *[c * make_zone.UNITS for c in p], *n, u, v * 2 if material['name'] in cropped else v)      # half as high
        meshes.append(dict(polys=[dict(material=names.index(material['name']), faces=[v for t in triangles for v in t])], attrs=attrs, data=bytes(data)))
    model = dict(textures=textures, materials=materials, bones=[made_gates.BONE], meshes=meshes, groups=[dict(bone=0, mesh=i) for i in range(len(meshes))])
    return model, settings


def read_bundle(open_bundle):
    """The `scene` of make() from the game's files: `open_bundle(bundle)` -> (bdsp_unity.Bundles, its cab)."""
    import bdsp_place

    def scene(bundle):
        B, cab = open_bundle(bundle)
        return (bdsp_place.pieces(B, cab), lambda mesh: bdsp_place.read_mesh(B, cab, mesh), lambda picture: B.idx[(cab, picture)].read().image)
    return scene


def set_of(world, name):
    """The layer's `dress2` row of a zone, {} where none."""
    path = os.path.join(world, 'layers', name + '.json')
    if not os.path.isfile(path):
        return {}
    with open(path, encoding='utf-8') as f:
        return json.load(f).get('dress2') or {}


def front(zone, door, pieces, mesh_of):
    """The villa's house front (grade C) on FireRed's `door` cell, where it stands on no walked cell (made_buildings.fit): [built's rows]."""
    house = next((p for p in pieces if p['name'].startswith(HOUSE)), None)
    if not house:
        raise ValueError('no %s in the area' % HOUSE)
    surface = mesh_of(house['mesh'])
    x, z = door['cells'][0]
    others = {tuple(c) for other in zone.get('doors', []) if other is not door for c in other.get('cells', [])}
    size, south = made_buildings.fit(zone['cells'], (x, z), (-1, -3, 3, 0), -0.5, others)
    height = zone['heights'][z][x] / make_zone.UNITS if 'heights' in zone else 0.0
    at = (x - size, height, z + south)      # its own place in the area is Sinnoh's: the mesh alone is taken
    positions = [tuple(at[i] + size * q[i] for i in range(3)) for q in surface['positions']]
    return [(m, positions, surface['normals'], surface['uvs'], t) for m, t in zip(house['materials'], surface['triangles']) if t and pictured(m) is not None], round(z + south, 4)


def inside(cells, walls):
    """The cells of `walls` that stand free of the room's outline: no chain of shut cells joins them to the grid's edge."""
    outline = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '#' and (x in (0, len(row) - 1) or z in (0, len(cells) - 1))]
    seen = set(outline)
    while outline:
        x, z = outline.pop()
        for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
            if n not in seen and 0 <= n[1] < len(cells) and 0 <= n[0] < len(cells[n[1]]) and cells[n[1]][n[0]] == '#':
                seen.add(n)
                outline.append(n)
    return set(walls) - seen


def props(pieces, mesh_of):
    """The set's own columns, things and rocks, one of each mesh: [[(material, positions, normals, uvs, triangles)]]."""
    out, seen = [], set()
    for p in pieces:
        if role_of(p['name']) not in ('column', 'thing', 'rock') or p['mesh'] in seen:
            continue
        seen.add(p['mesh'])
        surface = mesh_of(p['mesh'])
        positions, normals = stood(surface, p['world'])
        parts = [(m, positions, normals, surface['uvs'], t) for m, t in zip(p['materials'], surface['triangles']) if t and pictured(m) is not None]
        if parts:
            out.append(parts)
    return out


def stood_on(prop, x, z, floor=0.0):
    """A prop on the cell (x, z): its middle on the cell's, its foot on the floor, shrunk to the cell where it is wider."""
    positions = prop[0][1]
    low, high = box(positions)
    k = min(1.0, 1.0 / max(high[0] - low[0], high[2] - low[2], 1e-9))
    mid = (low[0] + high[0]) / 2, low[1], (low[2] + high[2]) / 2
    at = x + 0.5, floor, z + 0.5
    moved = [tuple(at[i] + k * (q[i] - mid[i]) for i in range(3)) for q in positions]
    return [(m, moved, normals, uvs, triangles) for m, _, normals, uvs, triangles in prop]


def undressed(world, name, door=None, facade=None):
    """Takes from the zone's piece lists what the dress stands in the place of: the made floor and walls, or (the villa) the house on `door`.
    Let's Go's list is kept as <zone>.letsgo.json, and every run starts from it."""
    models = os.path.join(world, 'models')
    for file in os.listdir(models):
        stem, ext = os.path.splitext(file)
        if ext != '.json' or not (stem == name or stem.startswith(name + '@') and '.letsgo' not in stem):
            continue
        kept = os.path.join(models, stem + '.letsgo.json')
        if not os.path.isfile(kept):
            shutil.copyfile(os.path.join(models, file), kept)
        with open(kept, encoding='utf-8') as f:
            listed = json.load(f)
        listed['pieces'] = [p for p in listed['pieces'] if not (p.get('house') == door['id'] if door else p.get('dress'))]
        for p in listed['pieces']:      # the door's own leaf stays and swings, in the front's doorway
            if door and p.get('door') == door['id']:
                p['at'] = [p['at'][0], p['at'][1], facade]
        make_zone.write(os.path.join(models, file), json.dumps(listed).encode())
        _recorded(world, name, 'models/' + file)


def _recorded(world, name, file):
    """The maker's record of the zone (goes_on) takes the size of the list the dress wrote: it is the finished place's own file."""
    record = os.path.join(world, '.made', name + '.json')
    if not os.path.isfile(record):
        return
    with open(record, encoding='utf-8') as f:
        kept = json.load(f)
    if file in kept.get('sizes', {}):
        kept['sizes'][file] = os.path.getsize(os.path.join(world, file))
        make_zone.write(record, json.dumps(kept).encode())


def make(world, name, scene, log=print):
    """models/<name>.sinnoh.glb; False where the zone has no set made here or the set cannot dress it (said why).
    `scene(bundle)` -> (bdsp_place.pieces, mesh id -> surfaces, picture id -> PIL image)."""
    asked = set_of(world, name)
    with open(os.path.join(world, 'zones', name + '.json'), encoding='utf-8') as f:
        zone = json.load(f)
    # the villa's row stands on the house's inside, which is Let's Go's room: what is made is the front, on the door that leads there
    door = next((d for d in zone.get('doors', []) if d.get('cells') and set_of(world, d.get('to', '')).get('set') == 'villa'), None)
    bundle = SETS['villa'] if door else SETS.get(asked.get('set')) if asked.get('set') != 'villa' else None
    if not bundle:
        return False
    if zone.get('source'):      # Let's Go's own model: no second dress is made for such a place
        return False
    pieces, mesh_of, picture_of = scene(bundle)
    facade = None
    try:
        if door:
            drawn, facade = front(zone, door, pieces, mesh_of)
        elif asked.get('grade', '').startswith('B'):      # the set's floor and wall on FireRed's own shape, never the room whole
            drawn = tiled(zone, pieces, mesh_of)
        else:
            try:
                drawn = built(zone, pieces, mesh_of, log)
            except NoRoom as e:
                log('world: %s: the Sinnoh dress: %s' % (name, e))
                drawn = tiled(zone, pieces, mesh_of)
    except ValueError as e:
        log('world: %s: the Sinnoh dress: %s' % (name, e))
        return False
    folder = tempfile.mkdtemp()
    try:
        model, settings = as_model(drawn, picture_of, folder)
        data, _ = make_zone.zone_glb(model, settings, make_zone.Pictures(world, folder), 'piece', {'piece': (0, 0, zone['width'], zone['height'])})
        make_zone.write(os.path.join(world, 'models', name + '.glb'), data)
        undressed(world, name, door, facade)
    finally:
        shutil.rmtree(folder, ignore_errors=True)
    return True
