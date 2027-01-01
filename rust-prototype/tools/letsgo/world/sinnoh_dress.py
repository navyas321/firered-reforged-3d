"""The second dress: Brilliant Diamond's pieces for a place whose layer says `dress2` (layers/dress2.py), written as the zone's own model
(models/<zone>.glb, which a place Let's Go lacks has not otherwise), so the game reads it as any zone's. What it stands in the place of leaves
models/<zone>.json; Let's Go's list is kept beside it (<zone>.letsgo.json). It writes neither zone nor layer. Made: every set of dress2. `villa` is a house front on the door that leads into the place marked so; the others but `ruin_room` are grade B (the set's floor and wall on the plan's shape). `ruin_room`
(the Tanoby chambers: one Sinnoh ruin room whole,
as the shell round FireRed's walked cells; where its floor is smaller than them, as FireRed's chambers are, its floor and wall pictures on the plan's
own shape). Not wired into Setup."""
import hashlib
import json
import math
import os
import numpy
import shutil
import struct
import tempfile

from PIL import Image

import made_buildings
import made_gates
import made_ground
import made_ice
import made_tiled
import made_water
import mips
import make_zone

# a set of dress2 -> its bundle (the zone table, plan-bdsp section 7); turnback: the room shape Turnback Cave repeats
SETS = {'ruin_room': 'prefab_map/d07r0103', 'turnback': 'prefab_map/d17r0102', 'stark': 'prefab_map/d16r0101', 'battle_tower': 'prefab_map/d31r0205',
        'ruin_hall': 'prefab_map/d07r0101', 'icefall': 'prefab_map/d20r0102', 'spear_pillar': 'prefab_map/d05r0114', 'legend_room': 'prefab_map/d10r0502',
        'villa': 'fields/area014'}
HOUSE = 'P_D_014_House_01'      # a Resort Area house: 4 squares wide from its mesh's x 0, 3 deep behind z 0, its door in the second square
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


def floor_of(zone, pieces, mesh_of):
    """(material, repeat) of the set's floor: its first floor piece with a picture, and in an icy place the made pale ice."""
    found = None
    for p in pieces:
        if role_of(p['name']) == 'floor' and not found:
            surface = mesh_of(p['mesh'])
            positions, _ = stood(surface, p['world'])
            for material, triangles in zip(p['materials'], surface['triangles']):
                if triangles and pictured(material) is not None:
                    found = material, repeat_of(surface, positions, triangles)
                    break
    if zone.get('zone', '').startswith(made_ice.SNOWED):      # FireRed draws its plain floor icy (no behaviour says so): a pale ice made by rule
        return dict(name='ice_floor', made_ice=True), made_ice.REPEAT
    if not found:
        raise ValueError('no floor piece with a picture')
    return found


def laid_over(quads, repeat):
    """(positions, normals, uvs, triangles) of a picture that goes `repeat` times over a cell, laid on the faces `quads` (3 or 4 corners)."""
    positions, normals, uvs, triangles = [], [], [], []
    for quad in quads:
        u, v = [quad[1][i] - quad[0][i] for i in range(3)], [quad[2][i] - quad[0][i] for i in range(3)]
        normal = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        length = math.sqrt(sum(n * n for n in normal)) or 1.0
        flat = len({p[1] for p in quad}) == 1
        along, top = 0 if quad[0][0] != quad[1][0] else 2, max(p[1] for p in quad)
        at = len(positions)
        positions += [tuple(p) for p in quad]
        normals += [tuple(n / length for n in normal)] * len(quad)
        uvs += [(repeat * p[0], repeat * p[2]) if flat else (repeat * p[along], repeat * (top - p[1])) for p in quad]
        triangles += [(at + a, at + b, at + c) for a, b, c in ((0, 1, 2), (0, 2, 3)) if c < len(quad)]
    return positions, normals, uvs, triangles


def state_floors(world, name, zone, pieces, mesh_of, picture_of):
    """{a first-dress floor row of a state (state()), as written: the row of the set's floor on its own faces, with its marks} of the zone
    `name` (tall-corners-design-2, rule B: the shut way's floor at Mt. Ember lay pale among the set's)."""
    listed = next((f for f in (os.path.join(world, 'models', name + end) for end in ('.letsgo.json', '.json')) if os.path.isfile(f)), None)
    if not listed:
        return {}
    with open(listed, encoding='utf-8') as f:
        kept = json.load(f)
    rows = [p for p in kept.get('pieces', []) + kept.get('shown', []) if p.get('dress') == make_zone.FLOOR and state(p)]
    if not rows:
        return {}
    import unseen
    material, repeat = floor_of(zone, pieces, mesh_of)
    if not material.get('made_ice'):
        material = dict(material, ground=True)
    out = {}
    for row in rows:
        faces = [[tuple(float(v) for v in p) for p in triangle] for _, t in unseen.parts(os.path.join(world, row['model'])) if len(t)
                 for triangle in unseen.stood(t, row)]
        folder = tempfile.mkdtemp()
        try:
            model, settings = as_model([(material, *laid_over(faces, repeat))], picture_of, folder)
            data, _ = make_zone.zone_glb(model, settings, make_zone.Pictures(world, folder), 'piece', {'piece': (0, 0, zone['width'], zone['height'])})
        finally:
            shutil.rmtree(folder, ignore_errors=True)
        uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
        make_zone.write(os.path.join(world, uri), data)
        out[json.dumps(row, sort_keys=True)] = dict(row, model=uri, at=[0, 0, 0], turn=0, scale=[1, 1, 1])
    return out


def laid_plan(zone, floored=(), things=(), free=()):
    """The first dress's ground (made_ground.laid): a cell furniture takes is floor, a stair down is open, and the cells `floored` by the
    first dress, the `things` stand on and the `free` ones a set's thing took are floor. dict(plan: the zone as given, zone: as laid,
    outdoor, laid: its cells opened, floor: its floor rows, shut: its shut cells)."""
    wells = make_zone.stairwells(zone)
    plan, outdoor = zone, zone.get('kind') in ('town', 'route') and bool(zone.get('walls'))
    if zone.get('boulders') and 'heights' in zone:      # a boulder's cell lies level with the floor beside it, as the first dress lays it (BUG-5e1a7c08)
        zone = dict(zone, heights=make_zone.boulder_heights(zone))
    zone = made_ground.laid(made_water.under_rocks(zone) if outdoor else zone, (), make_zone.furniture_cells(zone), wells)
    cells = zone['cells']
    near = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c not in '# '}
    shut = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '#']
    opened = set(free) | ((set(floored) | set(things)) & set(shut))
    laid = [''.join('.' if (x, z) in opened else c for x, c in enumerate(row)) for z, row in enumerate(cells)]
    floor = [list(row) for row in zone.get('floor', ())]
    for x, z in opened if floor else ():      # a shut cell names no floor: the one around it, so ice stays ice under a rock
        around = [floor[b][a] for a, b in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)) if (a, b) in near]
        if around:
            floor[z][x] = max(sorted(set(around)), key=around.count)
    return dict(plan=plan, zone=zone, outdoor=outdoor, laid=laid, floor=floor, shut=shut)


def plan_dict(plan):
    """The zone made_ground.faces and surface read for a place whose walls are not drawn here: its open cells opened."""
    floor = plan['floor']
    return dict(plan['zone'], **({'floor': [''.join(row) for row in floor]} if floor else {}), cells=plan['laid'],
                walls=[''.join('r' if c == '#' else ' ' for c in row) for row in plan['laid']])


def floored_apart(zone, first):
    """The shut cells the first dress floored at another height than the zone file's own for the cell (`first`: outdoor_floor()): the low
    floor filled in beside a cave's stair, level there or sloped. Opened as a floor cell it was laid at the file's height, a step with no front over the walk floor
    (BUG-5e1a7c83); left shut, the first dress's own faces floor it."""
    cells, heights = zone.get('cells', ()), zone.get('heights')
    out = set()
    for t in first if heights else ():
        x, z = (math.floor(sum(p[i] for p in t) / 3) for i in (0, 2))
        if not (0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] == '#'):
            continue
        if abs((t[1][0] - t[0][0]) * (t[2][2] - t[0][2]) - (t[2][0] - t[0][0]) * (t[1][2] - t[0][2])) < 1e-6:
            continue                              # upright: a face, no floor
        under = heights[z][x] / make_zone.UNITS - min(p[1] for p in t)
        if under > 0.05 or (under < -0.05 and max(p[1] for p in t) - min(p[1] for p in t) < 1e-3):
            out.add((x, z))
    return out


def tiled(zone, pieces, mesh_of, floored=(), things=(), first=(), log=print, apart=None):
    """Grade B: the set's floor picture under the plan's own open cells, the made ice where it is ice, the set's props on a room's free cells. No
    wall and no top (D-1665: those are the first dress's). `floored`: the cells the first dress floored (floored_by): each keeps a floor,
    a shut one too. `things`: the cells something stands on already (stood_by): floored, and given no second thing. `first`: the triangles of the
    first dress's floor (first_floor): out of doors the set's floor is drawn on those very faces, so no spot the first one covered is left open
    (laid again from the plan it left half cells of Mt. Ember bare). [(material, positions, normals, uvs, triangles)]; ValueError where the set has no floor
    picture."""
    worn = {'floor': floor_of(zone, pieces, mesh_of)}
    cells = zone['cells']
    zone_given = zone
    if zone.get('kind') == 'cave':
        floored = set(floored) - floored_apart(zone, first)
    plan = laid_plan(zone, floored, things)
    zone, outdoor, floor = plan['zone'], plan['outdoor'], plan['floor']
    cells, shut = zone['cells'], plan['shut']
    out = []
    free = inside(cells, shut) - set(things)
    # where the first dress's rock stands (a cave, the open air) a prop would be buried in it: only a room's block gives way to one
    own = props(pieces, mesh_of) if free and zone.get('kind') not in ('cave', 'route', 'town') else []
    if own:      # a shut cell standing free in the room wears one of the set's own things, not a block
        for n, (x, z) in enumerate(sorted(free, key=lambda c: (c[1], c[0]))):
            out += stood_on(own[n % len(own)], x, z, zone['heights'][z][x] / make_zone.UNITS if 'heights' in zone else 0.0)
    # the floor and the ice of the first dress's made ground (made_ground.py) in the set's picture; its walls and tops are Let's Go's own
    if own:      # the cells a set's thing took are floored too
        plan = laid_plan(zone_given, floored, things, free)
        floor = plan['floor']
    laid = plan['laid']
    if outdoor:      # the first dress's own rock under the kept walls: its letters and its kind's tops, or the floor floated over them (Mt. Ember)
        with open(make_zone.DRESS, encoding='utf-8') as f:
            row = json.load(f)['kinds'].get(make_zone.dress_kind(plan['plan'])) or {}
        shapes = made_ground.faces(zone, made_ground.tops_of(row))
    else:
        shapes = made_ground.faces(plan_dict(plan), {'r': 1.0})

    stepped = {(x, z) for x, z in set(things) if 0 <= z < len(zone.get('floor', ())) and 0 <= x < len(zone['floor'][z])
               and zone.get('floor_kinds', {}).get(zone['floor'][z][x]) == 'stairs'}
    ice = [r for r in ('ice', 'thin_ice') if r in shapes]      # no set has a sheet of its own: the one made ice (made_ice.py), as the first dress
    lawn = ('grass',) if make_zone.lawned(zone) else ()      # the first dress's lawn under its tufts stays
    for role, roles in (('floor', [r for r in shapes if r not in ('wall', 'lid', 'shore', 'frost', 'nose', 'waterfall', 'pit', 'growth', 'growth_edge', *ice, *lawn)]), ('ice', ice),
                        ('frost', [r for r in ('frost',) if r in shapes]),
                        ('growth', [r for r in ('growth',) if r in shapes]), ('growth_edge', [r for r in ('growth_edge',) if r in shapes])):
        if not roles:
            continue
        material, repeat = (dict(name='ice_made', made_ice=True), made_ice.REPEAT) if role == 'ice' else (
            (dict(name='ice_frost', made_ice=True), 1.0) if role == 'frost' else
            (dict(name='ice_' + role, made_ice=True), made_ice.REPEAT if role == 'growth' else 1.0) if role.startswith('growth') else worn[role])
        if role == 'floor' and not material.get('made_ice'):      # ground, not an object: a cast shadow darkened it all the way (BUG-5e1a7c07)
            material = dict(material, ground=True)
        quads = [q for r in roles for q in shapes[r]]
        if role == 'floor' and outdoor:      # nothing of its own: a floor laid from the zone file knows no gate (Mt. Ember)
            quads = list(first)
            if not quads:
                log('world: %s: the first dress has no floor face: the second draws none' % zone.get('zone'))
                continue
        if role == 'floor' and not outdoor and zone.get('kind') == 'cave':      # the ground at a round turn, in a cell the plan leaves shut
            quads = quads + [t for t in first if laid[int(sum(p[2] for p in t) / 3)][int(sum(p[0] for p in t) / 3)] == '#']
        under = apart if apart is not None else apart_cells(plan['plan'], floored, things)
        kept = [q for q in quads if tuple(int(sum(p[i] for p in q) / len(q)) for i in (0, 2)) not in (stepped | under if role == 'floor' else stepped)]      # the flight's own steps stand there: the ground's ramp cut up between them as brown slabs (BUG-5e1a7bdb)
        out.append((material, *laid_over(kept, repeat)))
    return out


def atlas(picture):
    """A set's picture of several pieces cut out of black: its top left corner holds none. Laid whole over a wall it showed them."""
    corner = picture.convert('RGB').crop((0, 0, max(1, picture.width // 32), max(1, picture.height // 32)))
    return max(high for _, high in corner.getextrema()) < 8


def whole_columns(picture):
    """(left, right) of the widest run of columns of a floor picture with no see-through texel; None where all are whole or the run is under a
    quarter of it. Such a picture is a sheet of several panels, and drawn solid its unused corner was a near-black sheet on the floor."""
    if 'A' not in picture.getbands():
        return None
    alpha, best, start = picture.getchannel('A'), (0, 0), None
    for x in range(picture.width + 1):
        if x < picture.width and alpha.crop((x, 0, x + 1, picture.height)).getextrema()[0] >= 250:
            start = x if start is None else start
        elif start is not None:
            best, start = max(best, (start, x), key=lambda run: run[1] - run[0]), None
    return best if picture.width // 4 <= best[1] - best[0] < picture.width else None


def shown(material, picture_of):
    """(a set's picture as it is laid, how many times over u, whether it goes twice over v) of the material `material`."""
    picture, times = picture_of(pictured(material)), 1
    panel = whole_columns(picture) if material.get('ground') else None
    if panel:      # as large on the floor as before: the picture goes over more cells less often
        times = picture.width / (panel[1] - panel[0])
        picture = picture.crop((panel[0], 0, panel[1], picture.height))
    if not atlas(picture):
        return picture, times, False
    return picture.crop((0, picture.height // 2, picture.width, picture.height)), times, True      # its straight courses alone, the lower half


def uv_rate(j, binary):
    """How many times over a cell the first pictures of a glb's first faces go (|du| / |dx| along its level edges); None where not said."""
    def read(i):
        a = j['accessors'][i]
        view = j['bufferViews'][a['bufferView']]
        n, code = dict(SCALAR=1, VEC2=2, VEC3=3, VEC4=4)[a['type']], {5121: 'B', 5123: 'H', 5125: 'I', 5126: 'f'}[a['componentType']]
        stride = view.get('byteStride') or n * struct.calcsize(code)
        first = view.get('byteOffset', 0) + a.get('byteOffset', 0)
        return [struct.unpack_from('<%d%s' % (n, code), binary, first + k * stride) for k in range(a['count'])]
    part = j['meshes'][0]['primitives'][0]
    points, uvs = read(part['attributes']['POSITION']), read(part['attributes']['TEXCOORD_0'])
    order = [i[0] for i in read(part['indices'])]
    rates = sorted(abs(uvs[b][0] - uvs[a][0]) / abs(points[b][0] - points[a][0]) for k in range(0, len(order), 3)
                   for a, b in ((order[k], order[k + 1]), (order[k + 1], order[k + 2]), (order[k + 2], order[k]))
                   if abs(points[b][0] - points[a][0]) > 0.05 and abs(points[b][2] - points[a][2]) < 1e-3)
    return rates[len(rates) // 2] if rates else None


def apart_floor(world, name, zone, pieces, mesh_of, picture_of, cells=None):
    """{a first-dress floor row of a ground apart, as written: the row with the set's floor picture as its FIRST ground} of the zone `name`
    (design cave-floor-kinds G3): the apart piece's band then ends in the floor the set lays round it. Let's Go's ground material holds two
    grounds, the first in its GrassTex pictures; a piece that wears another material stays as it is, and a made ice is left alone."""
    listed = next((f for f in (os.path.join(world, 'models', name + end) for end in ('.letsgo.json', '.json')) if os.path.isfile(f)), None)
    if not listed:
        return {}
    with open(listed, encoding='utf-8') as f:
        kept = json.load(f)
    cells = apart_cells(zone) if cells is None else cells
    rows = [part for p in kept.get('pieces', []) if p.get('dress') == make_zone.FLOOR and not state(p) for part in [kept_part(world, p, cells)] if part]
    if not rows:
        return {}
    material, repeat = floor_of(zone, pieces, mesh_of)
    if material.get('made_ice'):
        return {}
    picture, over_u, over_v = shown(dict(material, ground=True), picture_of)
    out = {}
    for row in rows:
        with open(os.path.join(world, row['model']), 'rb') as f:
            data = f.read()
        length = struct.unpack_from('<I', data, 12)[0]
        j, rest = json.loads(data[20:20 + length]), data[20 + length:]
        slots = [w for m in j.get('materials', []) if m.get('extras', {}).get('lg', {}).get('shader') == 'FieldGroundShader01'
                 for w in m['extras']['lg_world']['maps'] if w['slot'] in ('GrassTex01', 'GrassTex02')]
        if not slots:
            continue
        rate = uv_rate(j, rest[8:])
        # the piece keeps its own picture places: the set's picture is repeated within one picture till it goes as often as round it
        tiles = [max(1, round(repeat * over / rate)) if rate else 1 for over in (over_u, 2 if over_v else 1)]
        big = Image.new(picture.mode, (picture.width * tiles[0], picture.height * tiles[1]))
        for x in range(tiles[0]):
            for y in range(tiles[1]):
                big.paste(picture, (x * picture.width, y * picture.height))
        folder = tempfile.mkdtemp()
        try:
            big.save(os.path.join(folder, 'set_floor.png'))
            sampler = j['samplers'][j['textures'][slots[0]['texture']]['sampler']]
            uri = make_zone.Pictures(world, folder).uri('set_floor', sampler)
        finally:
            shutil.rmtree(folder, ignore_errors=True)
        source = len(j['images'])
        j['images'].append(dict(uri='../' + uri, mimeType=j['images'][0]['mimeType'], name='set_floor'))
        for w in slots:
            j['textures'][w['texture']]['source'], w['name'] = source, 'set_floor'
        head = json.dumps(j, separators=(',', ':')).encode()
        head += b' ' * (-len(head) % 4)
        data = data[:8] + struct.pack('<I', 20 + len(head) + len(rest)) + struct.pack('<I', len(head)) + data[16:20] + head + rest
        model = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
        make_zone.write(os.path.join(world, model), data)
        out[json.dumps(row, sort_keys=True)] = dict(row, model=model)
    return out


def lit_walls(world, name, zone, pieces, mesh_of, picture_of):
    """{a first-dress wall row, as written: the row with its wall picture lifted} of the zone `name`, where the set's floor leaves the walls
    under FireRed's own wall-over-floor ratio of the place's tileset (dress.json `wall_over_floor`) by more than a tenth: Tanoby Key's stood
    at 0.65 of its second floor where FireRed's is 0.96 (BUG-5e1a7c6d). No pixel goes past 255."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    # a cave with FireRed's own colours takes them over the set's floor (make_zone.cave_colours), not one number
    coloured = 'face' in table.get('cave_colours', {}).get(name, {})
    want = coloured or table['wall_over_floor'].get(zone.get('tileset'))
    listed = next((f for f in (os.path.join(world, 'models', name + end) for end in ('.letsgo.json', '.json')) if os.path.isfile(f)), None)
    if not want or zone.get('kind') != 'cave' or not listed:
        return {}
    with open(listed, encoding='utf-8') as f:
        rows = [p for p in json.load(f).get('pieces', []) if p.get('dress') == 'wall' and not state(p)]
    if not rows:
        return {}
    sand = None if coloured else make_zone.want_over_sand(zone)
    if sand:      # the floor seen is Let's Go's own sand, not the set's (BUG-5e1a7c6d: Tanoby Key's walls stood at half its sand)
        with open(listed, encoding='utf-8') as f:
            floor = make_zone.sand_light(world, json.load(f).get('pieces', []))
        if floor:
            return make_zone.lifted_walls(world, rows, floor, sand)
    try:
        material, _ = floor_of(zone, pieces, mesh_of)      # the walls against the set's floor
    except ValueError:      # no floor to measure the walls against: they stay (never a stop)
        return {}
    light = lambda rgb: 0.2126 * rgb[..., 0].mean() + 0.7152 * rgb[..., 1].mean() + 0.0722 * rgb[..., 2].mean()
    # the made ice of a snowed place names no picture of a set's: its own picture is read (BUG-5e1a7c6f: it stopped Icefall's four places)
    worn = made_ice.floor_picture() if material.get('made_ice') else shown(dict(material, ground=True), picture_of)[0]
    pixels = numpy.asarray(worn.convert('RGB'), float)
    if coloured:
        floor = [float(make_zone.in_light(pixels[..., c]).mean()) for c in range(3)]
        made = make_zone.cave_colours(world, dict(zone, zone=name), rows, floor)
        return {json.dumps(r, sort_keys=True): new for r, new in zip(rows, made) if new != r}
    return make_zone.lifted_walls(world, rows, light(pixels), want)


def as_model(drawn, picture_of, folder):
    """(model, settings) as gfbmdl.load and make_materials.settings give them, of `built`'s surfaces; its pictures written into `folder`."""
    names = list(dict.fromkeys(m['name'] for m, *_ in drawn))
    of = {m['name']: m for m, *_ in drawn}
    cropped, narrowed = set(), {}
    ice, ice_settings, ice_pictures = made_ice.material(snow=True)
    if any(of[name].get('made_ice') for name in names):
        made_ice.saved(ice_pictures, folder)
    for name in names:
        if of[name].get('made_ice'):
            continue
        picture, narrowed[name], half = shown(of[name], picture_of)
        if half:
            cropped.add(name)
        picture.save(os.path.join(folder, name + '.png'))
    # the set's own pictures on the plain shader; the made ice as made_ice.py says it, its pictures after theirs
    textures = [n for n in names if not of[n].get('made_ice')]
    materials, settings = {}, {}
    for i, n in enumerate(textures):
        shader = 'FieldBGShader' if of[n].get('ground') else 'FieldObjectShader'      # no object shading on a floor
        materials[n] = dict(name=n, shader=shader, maps=[('Texture01', i)], switches={}, values={}, colors={})
        settings[n] = dict(name=n, shader=shader, switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture=n, sampler={})])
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
            data += struct.pack('<8f', *[c * make_zone.UNITS for c in p], *n, u * narrowed.get(material['name'], 1), v * 2 if material['name'] in cropped else v)      # half as high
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


def state(row):
    """Whether a list's row is a state of the story (a gate's plug, what a flag shows): the dress leaves it whole."""
    return 'gate' in row or 'shown_when' in row


# the grounds FireRed draws apart from the floor round them that no set holds a piece of: Let's Go's own stays under the second dress (D-2137)
APART = ('sand', 'plank', 'pale')
# the sets whose one floor is brown earth, and the first dresses whose floor is stone: no such set lays its floor there (design
# cave-floor-kinds G3; D-2137: else Let's Go's). FireRed draws no earth in a pale or blue cave
EARTH = ('ruin_hall', 'turnback', 'stark', 'spear_pillar')
STONE = ('cave_seafoam', 'cave_navel', 'cave_dotted')


def apart_kinds(zone):
    """The APART grounds that do lie apart here: a kind with fewer cells than the rest of the named floor, or pale stone whatever its
    share (make_zone.APART_ANY_SHARE, BUG-5e1a7c22). The sand of Mt. Ember's summit is all the floor there is (BUG-5e1a7c5b)."""
    kinds = [zone.get('floor_kinds', {}).get(c) for row in zone.get('floor', ()) for c in row if c != ' ']
    return tuple(k for k in APART if k in zone.get('own_ground', ()) or k in make_zone.APART_ANY_SHARE and k in kinds
                 or 0 < kinds.count(k) < len(kinds) - kinds.count(k))


def own_ground(world, name, zone):
    """The APART grounds Let's Go holds a piece of its own for: every one of their cells lies on a floor piece that lies on no other ground.
    Such a ground stays though it is most of the place (Tanoby Key's sand, BUG-5e1a7c34: the set's brown floor was laid over it). A piece
    shared with other floor is not the ground's own (Mt. Ember's summit, BUG-5e1a7c5b)."""
    listed = next((f for f in (os.path.join(world, 'models', name + end) for end in ('.letsgo.json', '.json')) if os.path.isfile(f)), None)
    held = {kind: {(x, z) for z, row in enumerate(zone.get('floor', ())) for x, c in enumerate(row) if zone.get('floor_kinds', {}).get(c) == kind} for kind in APART}
    if not listed or not any(held.values()):
        return ()
    with open(listed, encoding='utf-8') as f:
        rows = [p for p in json.load(f)['pieces'] if p.get('dress') == make_zone.FLOOR and not state(p)]
    import unseen
    lain = [{(math.floor(sum(q[0] for q in t) / 3), math.floor(sum(q[2] for q in t) / 3))
             for _, part in unseen.parts(os.path.join(world, row['model'])) if len(part) for t in unseen.stood(part, row)} for row in rows]
    # walked cells only: at a round turn the ground runs on into the rock's cell (BUG-5e1a7c34)
    walked = {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c != '#'}
    lain = [under & walked for under in lain]
    out = [kind for kind, cells in held.items() if cells and cells <= set().union(*(under for under in lain if under <= cells))]
    return tuple(out)


def run_in(world, name, zone, cells):
    """The rock's cells a ground apart's own piece runs into (the ground at a round turn): they are kept with it, or the set drew its floor there."""
    listed = next((f for f in (os.path.join(world, 'models', name + end) for end in ('.letsgo.json', '.json')) if os.path.isfile(f)), None)
    if not listed or not cells:
        return set()
    with open(listed, encoding='utf-8') as f:
        rows = [p for p in json.load(f)['pieces'] if p.get('dress') == make_zone.FLOOR and not state(p)]
    import unseen
    rock = {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c == '#'}
    out = set()
    for row in rows:
        under = {(math.floor(sum(q[0] for q in t) / 3), math.floor(sum(q[2] for q in t) / 3))
                 for _, part in unseen.parts(os.path.join(world, row['model'])) if len(part) for t in unseen.stood(part, row)}
        if under - rock and under - rock <= set(cells):
            out |= under & rock
    return out


def apart_cells(zone, floored=(), things=()):
    """The cells of the grounds apart. In a cave they are read from the made ground itself as tiled() lays it, so a cell a thing stands on
    (`floored`, `things`) and a ladder's cell go with the ground under them."""
    apart = apart_kinds(zone)
    if apart and zone.get('kind') == 'cave':
        plan = laid_plan(zone, floored, things)
        half = made_ground.surface(plan_dict(plan), {'r': 1.0})
        return {(i // 2, j // 2) for (i, j), (_, role) in half.items() if role in apart}
    return {(x, z) for z, row in enumerate(zone.get('floor', ())) for x, c in enumerate(row) if zone.get('floor_kinds', {}).get(c) in apart}


def covered_cells(world, name, cells):
    """The cells a kept face of the first dress's floor covers, `cells` the grounds apart (kept_part's own test of a face): the set's
    floor lies on every other."""
    listed = next((f for f in (os.path.join(world, 'models', name + end) for end in ('.letsgo.json', '.json')) if os.path.isfile(f)), None)
    if not listed or not cells:
        return set()
    with open(listed, encoding='utf-8') as f:
        kept = json.load(f)
    import unseen
    rows = [part for p in kept.get('pieces', []) if p.get('dress') == make_zone.FLOOR and not state(p) for part in [kept_part(world, p, cells)] if part]
    return {(math.floor(sum(q[0] for q in t) / 3), math.floor(sum(q[2] for q in t) / 3)) for row in rows
            for _, part in unseen.parts(os.path.join(world, row['model'])) if len(part) for t in unseen.stood(part, row)} & set(cells)


def kept_part(world, row, cells):
    """The floor row `row` cut to its faces on `cells`, the grounds apart: the row itself where all lie there, None where most do not. One sand
    piece also runs under shut tops and steps (Mt. Ember), and taken whole for that the way was the set's brown floor."""
    if not cells:
        return None
    import unseen
    on = lambda t: (math.floor(sum(p[0] for p in t) / 3), math.floor(sum(p[2] for p in t) / 3)) in cells
    found = [on(t) for _, part in unseen.parts(os.path.join(world, row['model'])) if len(part) for t in unseen.stood(part, row)]
    if 2 * sum(found) <= len(found):      # another ground's piece: it only reaches in
        return None
    if all(found):
        return row
    with open(os.path.join(world, row['model']), 'rb') as f:
        data = f.read()
    size = struct.unpack_from('<I', data, 12)[0]
    head, binary = json.loads(data[20:20 + size]), bytearray(data[28 + size:])

    def values(index):
        a = head['accessors'][index]
        view = head['bufferViews'][a['bufferView']]
        kind = {5121: 'B', 5123: 'H', 5125: 'I', 5126: 'f'}[a['componentType']]
        n = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[a['type']]
        step = view.get('byteStride') or n * struct.calcsize(kind)
        start = view.get('byteOffset', 0) + a.get('byteOffset', 0)
        return [struct.unpack_from('<%d%s' % (n, kind), binary, start + i * step) for i in range(a['count'])]

    for node in head.get('nodes', []):
        if 'mesh' not in node:
            continue
        off, left = node.get('translation', (0, 0, 0)), []
        for prim in head['meshes'][node['mesh']]['primitives']:
            points = values(prim['attributes']['POSITION'])
            order = [v[0] for v in values(prim['indices'])] if 'indices' in prim else list(range(len(points)))
            tris = [order[i:i + 3] for i in range(0, len(order) // 3 * 3, 3)]
            keep = [i for t in tris if on(unseen.stood(numpy.array([[[points[v][k] + off[k] for k in range(3)] for v in t]], float), row)[0]) for i in t]
            if not keep:
                continue
            binary += bytes(-len(binary) % 4)
            head['bufferViews'].append(dict(buffer=0, byteOffset=len(binary), byteLength=4 * len(keep)))
            head['accessors'].append(dict(bufferView=len(head['bufferViews']) - 1, componentType=5125, count=len(keep), type='SCALAR'))
            binary += struct.pack('<%dI' % len(keep), *keep)
            prim['indices'] = len(head['accessors']) - 1
            left.append(prim)
        if left:
            head['meshes'][node['mesh']]['primitives'] = left
        else:
            del node['mesh']
    head['buffers'][0]['byteLength'] = len(binary)
    text = json.dumps(head, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    binary += bytes(-len(binary) % 4)
    data = (struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(binary)) + struct.pack('<II', len(text), 0x4E4F534A) + text
            + struct.pack('<II', len(binary), 0x004E4942) + bytes(binary))
    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
    make_zone.write(os.path.join(world, uri), data)
    return dict(row, model=uri)


def floored_by(world, name):
    """The cells the first dress floored in the zone `name` (its list as it was kept, else as it is): what undressed() takes the floor of."""
    listed = next((f for f in (os.path.join(world, 'models', name + end) for end in ('.letsgo.json', '.json')) if os.path.isfile(f)), None)
    if not listed:
        return set()
    with open(listed, encoding='utf-8') as f:
        rows = json.load(f)['pieces']
    out = set()
    for p in (p for p in rows if p.get('dress') == make_zone.FLOOR and not state(p)):
        if p['at'] != [0, 0, 0]:
            out.add((math.floor(p['at'][0]), math.floor(p['at'][2])))
            continue
        import unseen      # one model for the whole place: every cell whose middle it covers
        drawn = [(m, unseen.stood(t, p)) for m, t in unseen.parts(os.path.join(world, p['model'])) if len(t)]
        if not drawn:
            continue
        points = [c for _, t in drawn for c in t.reshape(-1, 3)]
        xs, zs = [c[0] for c in points], [c[2] for c in points]
        out |= set(unseen.tops(drawn, [(x, z) for x in range(math.floor(min(xs)), math.ceil(max(xs))) for z in range(math.floor(min(zs)), math.ceil(max(zs)))]))
    return out


def first_floor(world, name):
    """[three points] of every face of the first dress's floor pieces in the zone `name` (its list as it was kept, else as it is)."""
    listed = next((f for f in (os.path.join(world, 'models', name + end) for end in ('.letsgo.json', '.json')) if os.path.isfile(f)), None)
    if not listed:
        return []
    with open(listed, encoding='utf-8') as f:
        rows = [p for p in json.load(f)['pieces'] if p.get('dress') == make_zone.FLOOR and not state(p)]
    import unseen
    return [[tuple(float(v) for v in p) for p in triangle] for row in rows
            for _, t in unseen.parts(os.path.join(world, row['model'])) if len(t) for triangle in unseen.stood(t, row)]


def outdoor_floor(world, name, zone):
    """first_floor() of a place out of doors: there the set's floor is drawn on the first one's faces (tiled). Not on the grounds apart:
    the first floor's own piece is kept there (kept_part). In a cave the faces in the shut cells alone: the ground laid at a wall's round
    turn lies in a shut cell whose middle no face covers (rule R, D-2312), and the plan lays none there."""
    if zone.get('kind') not in ('town', 'route', 'cave'):
        return []
    apart = apart_cells(zone)
    cells = zone.get('cells', ())
    in_rock = lambda c: 0 <= c[1] < len(cells) and 0 <= c[0] < len(cells[c[1]]) and cells[c[1]][c[0]] == '#'
    out = [(t, (math.floor(sum(p[0] for p in t) / 3), math.floor(sum(p[2] for p in t) / 3))) for t in first_floor(world, name)]
    return [t for t, c in out if (in_rock(c) if zone['kind'] == 'cave' else c not in apart)]


def stood_by(world, name, zone):
    """The cells of the zone `name` something stands on already: the layout's own posts and counters (made_tiled), what the layer stands,
    and the things of its piece list that the dress leaves (not the floor, not the walls laid for the whole place)."""
    path, layer = os.path.join(world, 'layers', name + '.json'), {}
    if os.path.isfile(path):
        with open(path, encoding='utf-8') as f:
            layer = json.load(f)
    here = made_tiled.of_tiles(layer.get('tiles', ()), zone.get('tileset'))
    out = {(x, z) for x, z, _, _ in here['posts']} | here['counters'] | {tuple(c) for c in layer.get('stands', [])}
    listed = next((f for f in (os.path.join(world, 'models', name + end) for end in ('.letsgo.json', '.json')) if os.path.isfile(f)), None)
    if listed:
        with open(listed, encoding='utf-8') as f:
            rows = json.load(f)['pieces']
        out |= {(math.floor(p['at'][0]), math.floor(p['at'][2])) for p in rows if p.get('dress') not in (make_zone.FLOOR, 'wall') and p['at'] != [0, 0, 0]}
    return out


def undressed(world, name, door=None, facade=None, shell=True, restated=None, keep=frozenset()):
    """Takes from the zone's piece lists what the dress stands in the place of: the made floor (`dress`: make_zone.FLOOR) and walls ("wall"), or (the villa) the house on `door`; steps, edges and what stands stay.
    Let's Go's list is kept as <zone>.letsgo.json, and every run starts from it. Without `shell` (the dress is no room of its own) the first
    dress's walls (`dress`: "wall") stay."""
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
        left = []
        for p in listed['pieces']:
            floor = not door and not state(p) and p.get('dress') == make_zone.FLOOR
            if floor:
                part = kept_part(world, p, keep)
                if part:
                    left.append(part)
            elif not (p.get('house') == door['id'] if door else not state(p) and shell and p.get('dress') == 'wall'):
                left.append(p)
        listed['pieces'] = left
        for part in ('pieces', 'shown'):      # a state's floor in the set's picture (state_floors)
            if restated and part in listed:
                listed[part] = [restated.get(json.dumps(p, sort_keys=True), p) for p in listed[part]]
        for p in listed['pieces']:      # the door's own leaf stays and swings, in the front's doorway
            if door and p.get('door') == door['id']:
                p['at'] = [p['at'][0], p['at'][1], facade]
        make_zone.write(os.path.join(models, file), json.dumps(listed).encode())
        _recorded(world, name, 'models/' + file)


def _recorded(world, name, file):
    """The maker's record of the zone (goes_on) takes the size and the SHA-1 of the list the dress wrote: it is the finished place's own file."""
    record = os.path.join(world, '.made', name + '.json')
    if not os.path.isfile(record):
        return
    with open(record, encoding='utf-8') as f:
        kept = json.load(f)
    if file in kept.get('sizes', {}):
        kept['sizes'][file] = os.path.getsize(os.path.join(world, file))
        with open(os.path.join(world, file), 'rb') as f:
            kept.setdefault('sha1', {})[file] = hashlib.sha1(f.read()).hexdigest()
        make_zone.write(record, json.dumps(kept).encode())


def put_back(world, name):
    """The zone's piece lists as they were kept (<zone>[@form].letsgo.json) and no model of the set's: what an older Setup dressed here."""
    models = os.path.join(world, 'models')
    kept = [f for f in (os.listdir(models) if os.path.isdir(models) else []) if f.endswith('.letsgo.json') and f[:-len('.letsgo.json')].split('@')[0] == name]
    for file in kept:
        stem = file[:-len('.letsgo.json')]
        shutil.copyfile(os.path.join(models, file), os.path.join(models, stem + '.json'))
        _recorded(world, name, 'models/%s.json' % stem)
    if kept and os.path.isfile(os.path.join(models, name + '.glb')):
        os.remove(os.path.join(models, name + '.glb'))


def make(world, name, scene, log=print):
    """models/<name>.sinnoh.glb; False where the zone has no set made here. A set that cannot dress it raises ValueError (the caller names the map).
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
    if asked.get('set') in EARTH and zone.get('kind') == 'cave' and make_zone.dress_kind(zone) in STONE:
        put_back(world, name)
        log('world: %s: the Sinnoh dress: %s lays brown earth, and FireRed draws stone here: Let\'s Go\'s floor stays' % (name, asked['set']))
        return False
    if made_ground.pale_floor(zone):      # the band and its edge are one material and one picture only on the first dress's floor (BUG-5e1a7c4c)
        put_back(world, name)
        log('world: %s: the Sinnoh dress: a pale cave\'s floor and its darker band stay the first dress\'s' % name)
        return False
    pieces, mesh_of, picture_of = scene(bundle)
    zone = dict(zone, own_ground=own_ground(world, name, zone))
    facade, shell = None, False
    floored, things = floored_by(world, name), stood_by(world, name, zone)
    cells = apart_cells(zone, floored, things)      # one set for the floor the set lays, the piece that stays and the picture on it
    cells |= run_in(world, name, zone, cells)
    covered = covered_cells(world, name, cells)
    if door:
        drawn, facade = front(zone, door, pieces, mesh_of)
    elif asked.get('grade', '').startswith('B'):      # the set's floor and wall on FireRed's own shape, never the room whole
        drawn = tiled(zone, pieces, mesh_of, floored, things, outdoor_floor(world, name, zone), log=log, apart=covered)
    else:
        try:
            drawn = built(zone, pieces, mesh_of, log)
            shell = True
        except NoRoom as e:
            log('world: %s: the Sinnoh dress: %s' % (name, e))
            drawn = tiled(zone, pieces, mesh_of, floored, things, outdoor_floor(world, name, zone), log=log, apart=covered)
    folder = tempfile.mkdtemp()
    try:
        model, settings = as_model(drawn, picture_of, folder)
        data, _ = make_zone.zone_glb(model, settings, make_zone.Pictures(world, folder), 'piece', {'piece': (0, 0, zone['width'], zone['height'])})
        # all that reads the set is made before the place's model is written: a stop leaves the place in its first dress whole (BUG-5e1a7c6f)
        restated = {} if door else dict(state_floors(world, name, zone, pieces, mesh_of, picture_of),
                                        **({} if shell else dict(apart_floor(world, name, zone, pieces, mesh_of, picture_of, cells),
                                                                 **lit_walls(world, name, zone, pieces, mesh_of, picture_of))))
        make_zone.write(os.path.join(world, 'models', name + '.glb'), data)
        undressed(world, name, door, facade, shell, restated, keep=frozenset() if door or shell else cells)
    finally:
        shutil.rmtree(folder, ignore_errors=True)
    return True
