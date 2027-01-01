"""2.0.0: one zone's model from Let's Go's own pieces (FORM.md: models/<zone>.glb and pictures/<hash>.ktx2).

The model is the source's, whole: nothing is moved to any other game's plan. Its vertices are written as positions in cells of the zone (1 unit =
1 cell, y up), every material keeps every setting (make_materials) in `extras.lg_world`, and every picture it names is written once in
`pictures/`, named by its content and the sampler it is read with, so two zones that wear a picture name one file.

A material also carries `extras.lg`, the description the game's field shader draws from today (gf2glb.lg_extras, the one the scenery is made with),
so a made zone is drawn with all the game draws already; `lg_world` holds every setting, drawn or not yet.

An area's model holds several zones: each of its triangles goes to the one of them whose box its middle is in or nearest to, so none is lost
past a wall and none is drawn twice.
"""
import collections
import ast
import functools
import hashlib
import json
import math
import os
import re
import shutil
import struct
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import added_cells  # noqa: E402
from bones import placed  # noqa: E402  (the reader places points by the same rule, and by no more of this file)
import bntx  # noqa: E402
import char2glb  # noqa: E402
import gf2glb  # noqa: E402
import gfbanm  # noqa: E402
import gfbmdl  # noqa: E402
import numpy as np
from PIL import Image, ImageChops
import tile_clip  # noqa: E402
import gfpak  # noqa: E402
import goes_on  # noqa: E402
import import_letsgo_pokemon  # noqa: E402
from import_letsgo_kit import leaf_bone  # noqa: E402
import hidden_feet  # noqa: E402
import made_buildings  # noqa: E402
import made_ice  # noqa: E402
import floor_chunks  # noqa: E402
import placed_chunks  # noqa: E402
import made_edges  # noqa: E402
import made_gates  # noqa: E402
import made_helpers  # noqa: E402
import moved  # noqa: E402
import made_land  # noqa: E402
import made_water  # noqa: E402
import made_ground  # noqa: E402
import fourth_wall
import made_rooms
import made_tiled  # noqa: E402
import par  # noqa: E402
import skirt  # noqa: E402
import make_materials  # noqa: E402
from world import made_furniture, plates, through  # noqa: E402
from world.meshes import UNITS, stood_all, triangles  # noqa: E402
from world import behind, room_views, sightline, under_crowns, unseen  # noqa: E402
from world import stood  # noqa: E402
from world import source as source_  # noqa: E402
import material_anim  # noqa: E402
import mips  # noqa: E402
import scenery_kinds  # noqa: E402
import sea_carried  # noqa: E402
import stand  # noqa: E402
import stopped  # noqa: E402

PICTURES = 'pictures'
# What this maker makes, counted: raised when what it writes changes, so a later Setup makes finished zones again (their records hold it).
# Raising it makes EVERY place again (about 28 minutes of a player's update). A change that shows only in some places names them in its row
# instead (installer/recipes/letsgo_world, FORM.md "Recipe rows") and leaves this number.
MADE = 56
COUNTER_BEHAVIOUR = 0x80      # FireRed's counter cell (a layer's act)
ROOM_COUNTER = {'from': 't007r0601', 'material': 'bm_counter02_01'}      # a counter where the room's kind names none: the Game Corner's
ROOMS = 4      # the walls and things made by rule for a room Let's Go lacks (made_rooms.py): raised, only those rooms are made again
ADDED = 34      # the made ground and dress of a place Let's Go lacks (made_ground.py, dressed()): raised, only those places are made again
FLOOR = 'floor'      # the `dress` mark of the first dress's floor: all a second dress takes out (BUG-5e1a7bf0)


@functools.lru_cache(maxsize=None)
def maker_code(root=None):
    """A hash of the maker's own code: every file of world/ and layers/ but their tests, and every file of these tools they import, however far."""
    root = root or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    named, todo = {}, []
    for base, _, names in os.walk(root):
        for n in names:
            if not n.endswith('.py') or n.startswith('test_') or n in ('conftest.py', 'par.py'):      # par.py: the queue, no made file
                continue
            path = os.path.join(base, n)
            stem = os.path.basename(base) if n == '__init__.py' else n[:-3]
            named.setdefault(stem, []).append(path)
            if os.path.relpath(path, root).split(os.sep)[0] in ('world', 'layers'):
                todo.append(path)
    texts = {}
    while todo:
        path = todo.pop()
        if path in texts:
            continue
        with open(path, 'rb') as f:
            texts[path] = f.read().replace(b'\r', b'')
        for node in ast.walk(ast.parse(texts[path])):
            if isinstance(node, ast.Import):
                names = [part for a in node.names for part in a.name.split('.')]
            elif isinstance(node, ast.ImportFrom):
                names = (node.module or '').split('.') + [a.name for a in node.names]
            else:
                continue
            todo += [found for name in names for found in named.get(name, ())]
    total = hashlib.sha256()
    for path in sorted(texts, key=lambda p: os.path.relpath(p, root).replace(os.sep, '/')):
        total.update(os.path.relpath(path, root).replace(os.sep, '/').encode() + b'\0' + texts[path] + b'\0')
    return total.hexdigest()[:16]


def record_of(zone, asked):
    """What a place's record holds (its models are made again when it differs): the maker's number, its zone file, what the layers ask of
    it, and the number of each part of the maker it alone uses (0 adds nothing, so no record changes until a part is raised)."""
    added = not zone.get('source')
    parts = [['rooms', ROOMS]] if ROOMS and added and zone.get('kind') == 'room' else []
    parts += [['added', ADDED]] if ADDED and added else []
    if os.environ.get('FR3D_LETSGO_MADE_BY_CODE'):      # the developer's standing world (tools/world_step.py): never a player's update
        parts += [['code', maker_code()]]
    return hashlib.sha256(json.dumps([MADE, zone, asked] + parts, sort_keys=True).encode()).hexdigest()[:16]


def read_of(table, zone, kind):
    """dress.json's shared tables as `zone` (dressed as `kind`) reads them, so that a new entry no cell of it wears remakes nothing (2.2.9
    made every place again for two new keys of `ground_from`). Read by key: `ground_from` (the grounds of its floor's kinds, the kind a
    kind is laid as, and its mass's rock; a room has no made ground), `room_sets` and `cave_sets` (its tileset's entry) and `made` (its
    kind). Every other table is taken whole: its reads cannot be told from the place."""
    shared = {k: v for k, v in table.items() if k not in ('about', 'second', 'kinds', 'skins', 'places', 'furnished')}
    worn = set()
    if not str(kind).startswith('room'):
        worn = set((zone.get('floor_kinds') or {}).values()) | {'rock'}
        worn |= {'ice'} if worn & {'thin_ice', 'frost'} else set()
        worn |= {'plank'} if 'pier' in worn or zone.get('hall_deck') else set()
    if 'ground_from' in shared:
        shared['ground_from'] = {k: v for k, v in shared['ground_from'].items() if k in worn}
    name = zone.get('tileset') or ''
    for sets in ('room_sets', 'cave_sets'):
        if sets in shared:
            key = '_gym' if name.endswith('_gym') else name
            shared[sets] = {key: shared[sets][key]} if sets == '%s_sets' % zone.get('kind') and key in shared[sets] else {}
    if 'made' in shared:
        shared['made'] = kind in shared['made']
    return shared


def dressed_of(zone, whole=False):
    """A hash of what of dress.json dresses this place: its kind's row and the skins it names, the place's own rows, and what it reads of
    the tables every kind shares (read_of; `whole`: those tables as they stand, as records were hashed up to 2.2.9). It is kept beside
    record_of's hash (the Tanoby chambers kept Pokemon Tower's stone through a whole run)."""
    with open(DRESS, encoding='utf-8') as f:
        table = json.load(f)
    kind = dress_kind(zone)
    row = table['kinds'].get(kind) or {}
    skins = [row.get('skin'), (row.get('lone') or {}).get('skin'), (row.get('stone') or {}).get('skin')]
    name = zone.get('zone')
    own = [row, [table['skins'][s] for s in skins if s], table.get('places', {}).get(name), table.get('furnished', {}).get(name)]
    shared = {k: v for k, v in table.items() if k not in ('about', 'second', 'kinds', 'skins', 'places', 'furnished')} if whole else read_of(table, zone, kind)
    return hashlib.sha256(json.dumps([own, shared], sort_keys=True).encode()).hexdigest()[:16]


def dress_stale(zone, then):
    """(the hash a record of `zone` holds from now on, whether the place is made again) for one that held `then`. A record hashed the whole
    way, its tables as they stand, is kept and takes the new hash: the change of hashing itself remakes nothing."""
    today = dressed_of(zone)
    return today, then not in (None, today) and then != dressed_of(zone, whole=True)


def dressed_then(record):
    """The dressed_of hash a record of `.made` holds; None for one from before dresses were noted."""
    got = record[0] if record else None
    return got[3] if isinstance(got, list) and len(got) > 3 else None
# pieces that only cast a shadow are not drawn (Viridian Forest's shade card is written, marked to cast alone: `SHADE_CARD`)
SKIPPED = gf2glb.SKIP_SHADERS
SHADE_CARD = 'FieldForestShadowShader'      # a cut-out over the trees: its holes are the sun's flecks on the forest's floor
WRAP = {0: 10497, 1: 33071, 2: 33648}           # Let's Go's wrap: repeat, clamp, mirror
OBJECT_SHADERS = gf2glb.OBJECT_SHADERS
# A vertex attribute's kind in the source, and its name and width in the made file.
ATTRIBUTES = {3: ('TEXCOORD_0', 2), 4: ('TEXCOORD_1', 2), 5: ('_UV2', 2), 6: ('_UV3', 2)}


def distance(box, x, z):
    """How far (x, z), in the area's cells, lies outside `box` (x0, z0, width, height); 0 inside."""
    x0, z0, w, h = box
    dx, dz = max(x0 - x, 0.0, x - (x0 + w)), max(z0 - z, 0.0, z - (z0 + h))
    return dx * dx + dz * dz


def owner(boxes, x, z):
    """The zone of `boxes` ({zone: box}) that takes a triangle whose middle is (x, z): inside or nearest; of two as near, the first by name."""
    return min(sorted(boxes), key=lambda name: distance(boxes[name], x, z))


def takes(boxes, name, x, z):
    """Whether `name` has the triangle: it is owner()'s, or a zone of the very same box is (a room copied under another name: both have it all)."""
    return boxes[owner(boxes, x, z)] == boxes[name]


# (world folder, a source picture's bytes, its sampler) -> the file written for them: the places of one area wear the same pictures, and
# encoding one (its chain, deflated) took most of the minutes the models are made in
WRITTEN = {}
# the pictures already handed to the packers, and the packers: deflating releases the interpreter's lock, so four are packed at once
PACKED = set()
PACKERS = ThreadPoolExecutor(4)


class Pictures:
    """The world's one folder of pictures: each written once under the name of its bytes and sampler."""

    def __init__(self, world, texdir):
        self.world, self.texdir, self.made = world, texdir, {}      # texdir: the source's pictures as <name>.png
        self.packing = {}      # name -> the picture being packed

    def ahead(self, names):
        """Starts packing each picture of `names` that no place has packed yet; `uri` takes what comes out."""
        for name in names:
            data = name not in self.packing and self.source(name)
            seen = data and (self.world, hashlib.sha256(data).digest())
            if data and seen not in PACKED:
                PACKED.add(seen)
                self.packing[name] = PACKERS.submit(mips.picture, data, name)

    def source(self, name):
        path = os.path.join(self.texdir, name + '.png')
        if not os.path.isfile(path):
            return None
        with open(path, 'rb') as f:
            return f.read()

    def uri(self, name, sampler):
        key = (name, json.dumps(sampler, sort_keys=True))
        if key not in self.made:
            data = self.source(name)
            seen = data and (self.world, hashlib.sha256(data).digest(), key[1])
            if data is None:
                self.made[key] = None
            elif seen in WRITTEN and os.path.isfile(os.path.join(self.world, WRITTEN[seen])):
                self.made[key] = WRITTEN[seen]
            else:
                data = self.packing[name].result() if name in self.packing else mips.picture(data, name)
                uri = '%s/%s.ktx2' % (PICTURES, hashlib.sha256(data + key[1].encode()).hexdigest()[:24])
                into = os.path.join(self.world, uri)
                if not os.path.isfile(into):
                    os.makedirs(os.path.dirname(into), exist_ok=True)
                    tmp = '%s.%d.part' % (into, os.getpid())
                    with open(tmp, 'wb') as f:
                        f.write(data)
                    os.replace(tmp, into)
                self.made[key] = WRITTEN[seen] = uri
        return self.made[key]


def said(s, key):
    """A material's `switches` or `values` as it means them: what it sets itself over what its common block sets (as gfbmdl.load reads them).
    Let's Go's files keep most of them in the common block."""
    return dict((s.get('common') or {}).get(key, {}), **s[key])


def blends(name):
    """A cut-out that is blended by its own alpha and not cut: glass, a light card, a shadow picture (the scenery's and the rooms' rules)."""
    return scenery_kinds.is_glass(name) or scenery_kinds.is_soft_card(name) or scenery_kinds.is_shadow_decal(name)


def soft_card(path):
    """Whether what a picture draws is hardly anywhere whole: under a fifth of its pixels with any alpha are solid (Route 2's stones: 2%)."""
    if not os.path.exists(path):
        return False
    from PIL import Image
    with Image.open(path) as im:
        counts = im.convert('RGBA').getchannel('A').histogram()
    drawn = sum(counts[1:])
    return drawn > 0 and sum(counts[250:]) * 5 < drawn


def shade_picture(path):
    """Whether a picture is a shade: black wherever it draws, its alpha saying how dark (the Viridian gym's gradient of darkness)."""
    if not os.path.exists(path):
        return False
    from PIL import Image
    with Image.open(path) as im:
        rgba = im.convert('RGBA')
    soft = sum(rgba.getchannel('A').histogram()[1:250]) > 0
    return soft and all(high <= 2 for _, high in rgba.convert('RGB').getextrema())


NO_FRINGE = -0.04      # a face with no edge band has the third coordinate u at -0.05 on every corner
NO_BAND = -0.05


def tint_sheet(path):
    """Whether a second picture is a sheet of tints: solid all over, many colours and mostly no white (Silph's floor swatches; a dirt sheet is
    mostly white)."""
    if not os.path.exists(path):
        return False
    from PIL import Image
    with Image.open(path) as im:
        pixels = list(im.convert('RGBA').resize((64, 64), Image.NEAREST).getdata())
    return all(p[3] >= 250 for p in pixels) and len(set(pixels)) >= 16 and sum(min(p[:3]) >= 250 for p in pixels) * 2 < len(pixels)


def twice(texdir, name):
    """The name of `name`'s picture multiplied by itself, written beside it."""
    from PIL import Image, ImageChops
    made = name + '__twice'
    with Image.open(os.path.join(texdir, name + '.png')) as im:
        rgb = im.convert('RGB')
        out = ImageChops.multiply(rgb, rgb)
        out.putalpha(im.convert('RGBA').getchannel('A'))
    out.save(os.path.join(texdir, made + '.png'))
    return made


def flat_white(path):
    """Whether a ramp picture is white all over (False where there is none to read)."""
    if not os.path.exists(path):
        return False
    from PIL import Image
    with Image.open(path) as im:
        return all(low >= 250 for low, _high in im.convert('RGB').getextrema())


def has_clear_part(path):
    """Whether the picture at `path` is see-through somewhere: only such a second picture says by itself where it covers the first."""
    from PIL import Image
    if not os.path.isfile(path):
        return False
    with Image.open(path) as image:
        return image.convert('RGBA').getchannel('A').getextrema()[0] < 16


def is_light_patch(path):
    """Whether the picture at `path` is light on black: every point opaque, its top row and both sides black. Such a picture says nothing where
    it is black only when it is added (the Mansion's window light); a screen's or a pane's picture is not black all about."""
    if not os.path.isfile(path):
        return False
    with Image.open(path) as image:
        image = image.convert('RGBA')
    wide, high = image.size
    edge = [image.getpixel((x, 0)) for x in range(wide)] + [image.getpixel((x, y)) for y in range(high) for x in (0, wide - 1)]
    bright = max(top for _, top in image.getextrema()[:3]) > 128
    return bright and image.getchannel('A').getextrema()[0] >= 250 and sum(max(p[:3]) <= 12 for p in edge) >= 0.95 * len(edge)


# The render state a material keeps in its own fields (make_materials.RENDER), by the setting that says the same.
RENDER_NAMES = {2: 'Priority', 3: 'DepthWrite', 4: 'DepthTest', 5: 'LightSetNo', 6: 'BlendMode', 7: 'CullMode', 8: 'shader numbers',
                9: 'shader numbers', 10: 'shader numbers', 15: 'ReceiveShadow', 16: 'CastShadow', 18: 'TextureAlphaTestEnable'}
# THE ONE LIST: settings read, not written for the game, because. Every one is carried raw in the made file (extras.lg_world); a name that is
# neither here nor turned into something the game reads fails test_read_not_written.py. What the game could draw of them: drawn.py.
_PICTURE = 'switches a picture the game does not sample yet'
_OWN_UV = 'which coordinates a picture the game does not sample yet is read by'
_BLEND = 'how a second picture the game does not sample yet is laid'
NOT_WRITTEN = dict(
    {name: _PICTURE for name in 'EmissionMap Highlight HighlightMap LightDir_Hilight ParallaxMap ParallaxMapEnable ReflectionMap TextureBlend TextureLight'.split()},
    **{name: _OWN_UV for name in 'Emission_UV ReflectionMap_UV Tex00_UV Tex02_UV Tex03_UV UV UVSet0 UVSet01 UV_tex0 UV_tex01 UV_tex02 UV_tex03 UVset'.split()},
    **{name: _BLEND for name in 'GroundBlend ParallaxTexBlendType PreMultiplieMode TexAlpha TexBlendType TextureBlendType'.split()},
    DepthWrite='on in every material, as the game draws', DepthTest='on in every material, as the game draws',
    LightSetNo='the game lights every material alike until it draws Let\'s Go\'s own lights',
    AutoShadow='what it switches is not found out', ShadowMapPrevEnable='what it switches is not found out', ShaderType='what it chooses is not found out',
    CloudEnable='the cloud picture is drawn whenever named', VertexColor='vertex colours are always taken', FogEnable='the game has its own air',
    Overlay='what it switches is not found out', MayaPreviewEnable='the tool Let\'s Go was built in', Wireframe='the tool Let\'s Go was built in',
    **{'shader numbers': 'the game has its own shaders'})


class Textures:
    """What gf2glb.lg_extras asks of the file it writes (`image(path)` and `img_index`), answered with the zone file's own textures."""

    def __init__(self, texdir, texture):
        self.texture, self.img_index = texture, {}

    def image(self, path):
        at = self.texture(os.path.splitext(os.path.basename(path))[0])
        if at >= 0:
            self.img_index[path] = at
        return at


SHEET = 2.1      # model units: a ground this little above another lies on it


def laid_on(model):
    """{ground material: the ground it lies on}: a sheet of ground just over another one wherever it goes (Mt. Moon's paths, Rock Tunnel's),
    where that one is soil (its vertex weight, red)."""
    tris = {}      # ground material -> [(corners, the corners' soil weights)]
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        if not any((model['materials'][p['material']]['shader'] or '').startswith('FieldGroundShader') for p in mesh['polys']):
            continue
        _, cols = gf2glb.decode_vertices(mesh)
        area = stood_all(model['bones'], group['bone'], cols[0])
        for poly in mesh['polys']:
            if (model['materials'][poly['material']]['shader'] or '').startswith('FieldGroundShader') and 7 in cols:
                f = poly['faces']
                tris.setdefault(poly['material'], []).extend(([area[v] for v in f[t:t + 3]], [cols[7][v][0] / 255.0 for v in f[t:t + 3]])
                                                             for t in range(0, len(f) - 2, 3))
    if len(tris) < 2:
        return {}
    grid = {}      # (cell x, cell z) -> [(material, corners, weights)]
    for index, of_it in tris.items():
        for c, w in of_it:
            for x in range(int(min(p[0] for p in c) // UNITS), int(max(p[0] for p in c) // UNITS) + 1):
                for z in range(int(min(p[2] for p in c) // UNITS), int(max(p[2] for p in c) // UNITS) + 1):
                    grid.setdefault((x, z), []).append((index, c, w))

    def within(x, z, c):
        side = [(c[(i + 1) % 3][0] - c[i][0]) * (z - c[i][2]) - (c[(i + 1) % 3][2] - c[i][2]) * (x - c[i][0]) for i in range(3)]
        return min(side) >= -1e-6 or max(side) <= 1e-6

    out = {}
    for index, of_it in tris.items():
        sample = of_it[::max(1, len(of_it) // 60)]
        under = {}      # the other material -> [samples lying on it, their soil weights' sum]
        for c, _ in sample:
            x, y, z = (sum(p[i] for p in c) / 3 for i in range(3))
            found = {other: sum(w) / 3 for other, o, w in grid.get((int(x // UNITS), int(z // UNITS)), ())
                     if other != index and 0.05 <= y - max(p[1] for p in o) <= SHEET and within(x, z, o)}
            for other, weight in found.items():
                got = under.setdefault(other, [0, 0.0])
                got[0] += 1
                got[1] += weight
        best = max(under, key=lambda k: under[k][0], default=None)
        if best is not None and under[best][0] > 0.9 * len(sample) and under[best][1] > 0.5 * under[best][0]:
            out[index] = best
    return out


# The shaders whose picture the game itself reads from the bottom (letsgo_material::turned_family, on kinds 0, TREE and BLEND2).
KIND_FIRE = 9                                   # letsgo_material::KIND_FIRE
GAME_TURNED = ('FieldObjectShader', 'FieldDefaultShader', 'FieldWindowShader', 'FieldTreeShader', 'FieldGrassShader', 'FieldEncGrassShader')


def game_turns(made):
    """Whether the made material `made` has its picture's V turned by the game (letsgo_material::picture_turn): then the maker writes the
    file's V as it is. A baked card (`__cards`, `__tufts`) is turned by nobody: its picture was turned as it was baked."""
    lg = made.get('extras', {}).get('lg', {})
    baked = made['name'].partition('|')[2].endswith(('__cards', '__tufts'))
    return baked or ((lg.get('shader') or '').startswith(GAME_TURNED) and lg.get('kind', 0) in (0, gf2glb.KIND_TREE, gf2glb.KIND_BLEND2, gf2glb.KIND_SKY))


def game_blends(lg, made):
    """The blend the game gives a material whatever its file says, written into the file too (letsgo_material: water is never cut into holes;
    BlendMode 5 blends the laid-on cards, water, foam and flame): one answer."""
    if (lg['kind'] == gf2glb.KIND_WATER and made.get('alphaMode') == 'MASK'
            or lg.get('blend5') and lg['kind'] in (gf2glb.KIND_BLEND2, gf2glb.KIND_WATER, gf2glb.KIND_WAVE, KIND_FIRE)):
        made['alphaMode'] = 'BLEND'
        made.pop('alphaCutoff', None)


# The healing machine's screen pane, by its material's name.
PANE = 'disp_sha'
# OUR READING, not the file's: the pane's streak picture is read from the top (1 - v), as the first set is. False takes it back.
STREAK_FROM_TOP = True
BALL = 'ball_sha'      # and its balls' material, whose program adds a rim to the picture and mixes that by its emission

# What makes ground; how near its cell's height a face is the ground walked on, and how far above it one hides the player. Cells.
GROUND_SHADERS = ('FieldGroundShader', 'FieldCliffShader', 'FieldRockShader')
AT_WALK, OVERHEAD = 0.3, 0.9


def walk_of(zones, zone):
    """{(x, z) in the area's cells: height in Let's Go units}: the walked cells of every zone of `zone`'s area."""
    return {(z['origin'][0] + x, z['origin'][1] + y): z['heights'][y][x] for z in zones.values() if z.get('area') == zone.get('area') and 'heights' in z
            for y, row in enumerate(z.get('cells', [])) for x, c in enumerate(row) if c not in '# '}


def lip_over_water(corners, banks):
    """Whether the whole triangle (zone cells) keeps within LIP of a side of its cell beyond which no bank is left out: a rock's lip that
    leans over the water from beside it, which stays."""
    cell = tuple(math.floor(sum(p[i] for p in corners) / 3) for i in (0, 2))
    for n, axis in enumerate((0, 2)):
        across = [p[axis] - cell[n] for p in corners]
        for held, step in ((max(across) <= LIP + 1e-6, -1), (min(across) >= 1 - LIP - 1e-6, 1)):
            beyond = (cell[0] + step, cell[1]) if n == 0 else (cell[0], cell[1] + step)
            if held and beyond not in banks:
                return True
    return False


def bank_cut(model, origin, banks):
    """(the ground triangles zone_glb leaves out over `banks`, those of ground it keeps), in the zone's cells."""
    cut, kept = [], []
    for material, corners, _ in triangles(model, origin):
        if not (model['materials'][material]['shader'] or '').startswith(GROUND_SHADERS):
            continue
        cell = tuple(math.floor(sum(p[i] for p in corners) / 3) for i in (0, 2))
        over = [(banks.get(cell), sum(p[1] for p in corners) / 3)] + [(banks[c], h) for c, h in heights_at(*corners, banks)]
        under = any(water is not None and h - water > UNDER_BANK for water, h in over) and not lip_over_water(corners, banks)
        (cut if under else kept).append([tuple(p) for p in corners])
    return cut, kept


def middle_of(area, tri):
    """(the walk cell under the triangle's middle, the middle's height) in Let's Go units and cells."""
    mid = [sum(area[v][c] for v in tri) / 3 for c in range(3)]
    return (math.floor(mid[0] / UNITS), math.floor(mid[2] / UNITS)), mid[1]


# A neighbour's rock leans a little over the walked cell beside it: a face that keeps this near one side of the cell hides nobody, and left out
# it was a square hole (Mt. Moon's way out: a fifth of a cell).
LIP = 0.25


def along_a_side(area, tri, cell):
    """Whether the whole triangle (Let's Go units) keeps within LIP of one side of the walk cell."""
    for axis, at in ((0, cell[0]), (2, cell[1])):
        across = [area[v][axis] / UNITS - at for v in tri]
        if min(across) >= 1 - LIP - 1e-6 or max(across) <= LIP + 1e-6:
            return True
    return False


def ground_at_walk(model, walk, fits=lambda over: abs(over) <= AT_WALK * UNITS):
    """The walked cells whose ground the model draws at their height: a ground, cliff or rock face covers the cell's middle there. `fits` asks
    another height over the walk."""
    found = set()
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        polys = [p for p in mesh['polys'] if (model['materials'][p['material']]['shader'] or '').startswith(GROUND_SHADERS)]
        if not polys:
            continue
        area = stood_all(model['bones'], group['bone'], gf2glb.decode_vertices(mesh)[1][0])
        for poly in polys:
            for t in range(0, len(poly['faces']) - 2, 3):
                (ax, ay, az), (bx, by, bz), (cx, cy, cz) = (area[v] for v in poly['faces'][t:t + 3])
                d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
                if not d:
                    continue
                for x in range(math.ceil(min(ax, bx, cx) / UNITS - 0.5), math.floor(max(ax, bx, cx) / UNITS - 0.5) + 1):
                    for z in range(math.ceil(min(az, bz, cz) / UNITS - 0.5), math.floor(max(az, bz, cz) / UNITS - 0.5) + 1):
                        if (x, z) not in walk:
                            continue
                        px, pz = (x + 0.5) * UNITS, (z + 0.5) * UNITS
                        u = ((bz - cz) * (px - cx) + (cx - bx) * (pz - cz)) / d
                        v = ((cz - az) * (px - cx) + (ax - cx) * (pz - cz)) / d
                        if u >= -1e-6 and v >= -1e-6 and u + v <= 1 + 1e-6 and fits(u * ay + v * by + (1 - u - v) * cy - walk[x, z]):
                            found.add((x, z))
    return found


def owners_ground(model, walk, zones, name, read):
    """The walked cells `model` draws raised ground over without ground of its own there, whose own zone's model draws it (road020's under
    road020_2's cliffs): `read(source)` gives that model. A neighbour is read only when such a cell is its."""
    bare_ = ground_at_walk(model, walk, lambda over: over > OVERHEAD * UNITS) - ground_at_walk(model, walk)
    found = set()
    for other, z in sorted(zones.items()):
        if not bare_ - found or other == name or z.get('area') != zones[name].get('area') or 'pack' not in (z.get('source') or {}) or z['source'] == zones[name].get('source'):
            continue
        theirs = {(z['origin'][0] + x, z['origin'][1] + y) for y, row in enumerate(z.get('cells', [])) for x, c in enumerate(row) if c not in '# '}
        if theirs & (bare_ - found):
            found |= ground_at_walk(read(z['source']), {c: walk[c] for c in theirs & bare_})
    return found


WATER_SHADERS = 'FieldWaterShader'
UNDER_BANK = 0.3      # cells: ground this far over a water cell's surface is a bank a surfer would go into


def heights_at(a, b, c, cells):
    """(cell, height) for each of `cells` whose middle the face of corners a, b, c (x, height, z in cells) covers."""
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = a, b, c
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if not d:
        return
    for x in range(math.ceil(min(ax, bx, cx) - 0.5), math.floor(max(ax, bx, cx) - 0.5) + 1):
        for z in range(math.ceil(min(az, bz, cz) - 0.5), math.floor(max(az, bz, cz) - 0.5) + 1):
            if (x, z) in cells:
                u = ((bz - cz) * (x + 0.5 - cx) + (cx - bx) * (z + 0.5 - cz)) / d
                v = ((cz - az) * (x + 0.5 - cx) + (ax - cx) * (z + 0.5 - cz)) / d
                if u >= -1e-6 and v >= -1e-6 and u + v <= 1 + 1e-6:
                    yield (x, z), u * ay + v * by + (1 - u - v) * cy


def under_a_bank(zone, faces, model, surfaces=None):
    """The water cells ('~') of `zone` with ground drawn more than UNDER_BANK over their water's surface (0 where the model draws no water
    there). `faces`: triangles() of the model drawn for it, in the zone's cells. `surfaces` takes each one's water height."""
    wet = {(x, z) for z, row in enumerate(zone.get('cells', ())) for x, c in enumerate(row) if c == '~'}
    water, land = {}, {}
    for material, corners, _ in faces:
        shader = model['materials'][material]['shader'] or ''
        into = water if shader.startswith(WATER_SHADERS) else land if shader.startswith(GROUND_SHADERS) else None
        if into is None:
            continue
        for cell, high in heights_at(*corners, wet):
            into[cell] = max(into.get(cell, -1e9), high)
    under = {c for c, high in land.items() if high - water.get(c, 0.0) > UNDER_BANK}
    if surfaces is not None:
        surfaces.update({c: water.get(c, 0.0) for c in under})
    return under


SEA_REACH = 10      # cells past a town's box its drawn sea is looked for
SHORE = 6           # at most this much beach between the last walked cell and the water


def drawn_water(zone, faces, model):
    """A town whose floor data names no sea has no water cell, yet its model draws a water sheet (Fuchsia's ponds, the sea south of Cinnabar):
    nothing to surf or fish in. -> `zone` with water where the sheet lies on top: a run of shut cells beside a walked one, and past a side with no
    way out the beach down from the walked cells (walked) and the sea beyond it (the box grown south). `faces`: triangles() of its model."""
    if zone.get('kind') != 'town' or any('~' in row for row in zone.get('cells', ())):
        return zone
    width, height = zone['width'], zone['height']
    reach = 0 if any(j['side'] == 'south' for j in zone.get('joins', [])) else SEA_REACH
    every = {(x, z) for x in range(width) for z in range(height + reach)}
    water, land = {}, {}
    for material, corners, _ in faces:
        shader = model['materials'][material]['shader'] or ''
        into = water if shader.startswith(WATER_SHADERS) else land if shader.startswith(GROUND_SHADERS) else None
        if into is None:
            continue
        for cell, high in heights_at(*corners, every):
            into[cell] = max(into.get(cell, -1e9), high)
    wet = {c for c, high in water.items() if land.get(c, -1e9) <= high}
    rows = [list(row) for row in zone['cells']] + [[' '] * width for _ in range(reach)]
    for run in joined_cells({(x, z) for x, z in wet if z < height and rows[z][x] == '#'}):
        if any(0 <= u < width and 0 <= v < height and zone['cells'][v][u] == '.' for x, z in run for u, v in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))):
            for x, z in run:
                rows[z][x] = '~'
    sea = set()
    for x in range(width):
        if not reach or rows[height - 1][x] != '.':
            continue
        first = next((z for z in range(height, height + SHORE) if (x, z) in wet), None)
        if first is None or any((x, z) not in land for z in range(height, first)):
            continue
        for z in range(height, first):
            rows[z][x] = '.'
        sea.add((x, first))
    # the sea itself: every wet cell past the box that joins where a beach reaches it
    for run in joined_cells({(x, z) for x, z in wet if z >= height and rows[z][x] == ' '}):
        if run & sea:
            for x, z in run:
                rows[z][x] = '~'
    rows = [''.join(row) for row in rows]
    while len(rows) > height and not rows[-1].strip():
        rows.pop()
    if rows == zone['cells']:
        return zone
    kinds = dict(zone.get('floor_kinds') or {})
    letter = next((k for k, v in kinds.items() if v == 'sea'), None)
    if letter is None:
        letter = next(k for k in 'abcdefghijklmnopqrstuvwxyz' if k not in kinds)
        kinds[letter] = 'sea'
    floor = [list(row) for row in zone['floor']] + [[' '] * width for _ in rows[height:]]
    heights = [list(row) for row in zone['heights']] + [[0] * width for _ in rows[height:]]
    for z, row in enumerate(rows):
        for x, c in enumerate(row):
            if c == '~':
                floor[z][x], heights[z][x] = letter, round(water[(x, z)] * 100)
            elif z >= height and c == '.':
                floor[z][x], heights[z][x] = floor[z - 1][x], round(land[(x, z)] * 100)
    return dict(zone, cells=rows, floor=[''.join(row) for row in floor], heights=heights, floor_kinds=kinds, height=len(rows))


# what `drawn_water` lays on a town
DRAWN = ('cells', 'width', 'height', 'floor_kinds', 'heights', 'floor')


def recorded(record):
    """-> (the zone file's hash it was made of, the rows the maker shut, what it drew on a town) of a record of `.made`; None where it holds none."""
    got = record[0] if record else None
    return tuple((got + [None, None])[:3]) if isinstance(got, list) else (got, None, None)


def lay_again(world, name, zone, rows, drawn):
    """The reader writes every zone file anew, and the layers step every layer: what only the maker's step lays on them (a town's drawn water,
    black cells and banks shut; nobody left in a tree's leaves) is done again when the zone is not made in this run."""
    new = dict(zone, **(drawn or {}))
    if rows:
        new['cells'] = rows
    if not new.get('source') and new.get('cells'):      # a place Let's Go lacks: its path to each way out, as make() lays it
        new = way_open(new)
    if new != zone:
        write(os.path.join(world, 'zones', name + '.json'), json.dumps(new).encode())
    if new.get('kind') in skirt.OUTDOOR and new.get('cells'):
        # its pieces as the maker listed them: the second dress keeps that list beside the one it wrote
        listed = next((f for f in (os.path.join(world, 'models', name + end) for end in ('.letsgo.json', '.json')) if os.path.isfile(f)), None)
        pieces = []
        if listed:
            with open(listed, encoding='utf-8') as f:
                pieces = json.load(f)['pieces']
        under_crowns.clear_layers(world, name, new, pieces, own=bool(new.get('source')))


def joined_cells(cells):
    """The runs of cells next to one another in `cells` (a set)."""
    left, out = set(cells), []
    while left:
        todo = [left.pop()]
        run = set(todo)
        while todo:
            x, z = todo.pop()
            for c in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if c in left:
                    left.discard(c)
                    run.add(c)
                    todo.append(c)
        out.append(run)
    return out


def shut_water(cells, under, named):
    """(the cell rows with the water cells `under` shut, the runs of them left open): a cell stays open where shutting it would cut the ways by
    its cells (two cells joined before and no longer, or a stretch of an edge of the grid with no way off it any more). A run of them that
    cuts none is shut whole; of one that does, each cell that cuts none."""
    open_ = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c not in '# '}
    wide, deep = max((len(r) for r in cells), default=0), len(cells)
    edges = [lambda c: c[0] == 0, lambda c: c[0] == wide - 1, lambda c: c[1] == 0, lambda c: c[1] == deep - 1]
    shut, kept = set(), set()

    def cuts(run):
        now, then = open_ - shut, open_ - shut - run
        if any(len([p for p in joined_cells(then) if p <= whole]) > 1 for whole in joined_cells(now)):
            return True
        return any(not stretch - run for side in edges for stretch in joined_cells({c for c in now if side(c)}))

    for run in sorted(joined_cells(set(under) - set(named)), key=min):
        if not cuts(run):
            shut |= run
            continue
        for cell in sorted(run):
            (kept if cuts({cell}) else shut).add(cell)
    kept = sorted(sorted(run) for run in joined_cells(kept))
    return [''.join('#' if (x, z) in shut else c for x, c in enumerate(row)) for z, row in enumerate(cells)], kept


def is_shape(texdir, name):
    """Whether the picture `name` is a card's shape and no grass: white all over, its alpha what is cut."""
    from PIL import Image
    path = os.path.join(texdir, (name or '') + '.png')
    if not os.path.exists(path):
        return False
    with Image.open(path) as img:
        image = img.convert('RGBA')
    return image.getchannel('A').getextrema()[0] < 255 and image.convert('RGB').getextrema() == ((255, 255), (255, 255), (255, 255))


def tangents(positions, normals, uvs, corners, turned=False):
    """glTF tangents (x, y, z, w) of a triangle list: along the picture's width in the surface's plane; w says which side of it is up in the
    picture (toward smaller v), as a normal map is painted. `turned`: the game reads the picture with v turned over, so up is the other side."""
    across = [[0.0] * 3 for _ in positions]
    down = [[0.0] * 3 for _ in positions]
    for t in range(0, len(corners) - 2, 3):
        a, b, c = corners[t:t + 3]
        e1 = [positions[b][k] - positions[a][k] for k in range(3)]
        e2 = [positions[c][k] - positions[a][k] for k in range(3)]
        u1, v1 = uvs[b][0] - uvs[a][0], uvs[b][1] - uvs[a][1]
        u2, v2 = uvs[c][0] - uvs[a][0], uvs[c][1] - uvs[a][1]
        area = u1 * v2 - u2 * v1
        if abs(area) < 1e-12:
            continue
        for k in range(3):
            du, dv = (e1[k] * v2 - e2[k] * v1) / area, (e2[k] * u1 - e1[k] * u2) / area
            for i in (a, b, c):
                across[i][k] += du
                down[i][k] += dv
    out = []
    for n, t, d in zip(normals, across, down):
        along = sum(n[k] * t[k] for k in range(3))
        t = [t[k] - n[k] * along for k in range(3)]
        length = sum(x * x for x in t) ** 0.5
        if length < 1e-12:      # no picture to follow: any direction in the plane
            t = [1.0 - n[0] * n[0], -n[0] * n[1], -n[0] * n[2]] if abs(n[0]) < 0.9 else [-n[1] * n[0], 1.0 - n[1] * n[1], -n[1] * n[2]]
            length = sum(x * x for x in t) ** 0.5
        t = [x / length for x in t]
        side = (n[1] * t[2] - n[2] * t[1], n[2] * t[0] - n[0] * t[2], n[0] * t[1] - n[1] * t[0])
        out.append((*t, -1.0 if (sum(side[k] * d[k] for k in range(3)) > 0) != turned else 1.0))
    return out


LOOSE_ROCK = 3.0      # cells: a piece of rock smaller than this across, and standing up, is a loose rock
LOOSE_RISE = 0.2      # of its width: flatter is a patch of ground


def loose_rocks(model, mesh, area):
    """The vertices of the mesh's loose rocks: the pieces of FieldRockShader's faces, joined where corners meet, small and standing up.
    Let's Go's loose rocks are their own stone all over; the ground lies over the top of a broad rock floor or ledge only."""
    faces = [p['faces'][t:t + 3] for p in mesh['polys'] if (model['materials'][p['material']]['shader'] or '').startswith('FieldRockShader')
             for t in range(0, len(p['faces']) - 2, 3)]
    joined = {}

    def root(x):
        while joined.setdefault(x, x) != x:
            joined[x] = joined[joined[x]]
            x = joined[x]
        return x

    spot = {v: tuple(round(c * 20 / UNITS) for c in area[v]) for f in faces for v in f}
    for a, b, c in faces:
        joined[root(spot[b])] = root(spot[a])
        joined[root(spot[c])] = root(spot[a])
    pieces = {}
    for v, k in spot.items():
        pieces.setdefault(root(k), []).append(v)
    loose = set()
    for vertices in pieces.values():
        x, y, z = (max(area[v][c] for v in vertices) / UNITS - min(area[v][c] for v in vertices) / UNITS for c in range(3))
        if max(x, z) < LOOSE_ROCK and y >= LOOSE_RISE * max(x, z):
            loose.update(vertices)
    return loose


def scroll_of(values):
    """A water sheet's six numbers, (u, v) of its three nets, as its file holds them: distances of one moment of the loop."""
    return [values.get(k, 0.0) for k in ('tex01_U', 'tex01_V', 'tex02_U', 'tex02_V', 'tex03_U', 'tex03_V')]


def current_rates(materials):
    """{material: its six rates} of the sheets that run their own way (a current): a sheet of the sea's family holds (-3, -3, -2, -2, +2, +2)
    of one amount a, so the file's moment is 80 s x a; another sheet's numbers over it are what it runs a second."""
    sheets = {m['name']: scroll_of(m.get('values', {})) for m in materials}
    family = lambda n: n[5] and all(abs(v - k * n[5] / 2) <= 1e-3 * abs(n[5]) for v, k in zip(n, (-3, -3, -2, -2, 2, 2)))
    moment = next((80 * n[5] / 2 for _, n in sorted(sheets.items()) if family(n)), None)
    if not moment:
        return {}
    return {name: [round(v / moment, 6) for v in n] for name, n in sheets.items() if any(n) and not family(n)}


def sister_of(source):
    """The source of the other half of a floor kept as two (_1 and _2), else None."""
    pack = (source or {}).get('pack', '')
    head, mark, tail = pack.rpartition('_')
    head, _, half = head.rpartition('_')
    return dict(pack='%s_%s_%s' % (head, '2' if half == '1' else '1', tail)) if mark and half in ('1', '2') else None


def leaves(name, maps):
    """Whether the source material `name` with its `maps` is leaves (scenery_kinds.is_foliage). A surface that lays ground pictures
    (GroundTex01) is none: a cave's floor under its tall grass wears the name of a tree's shade (`shadowtable02_t`), was lit as leaves
    beside the floor lit flat, and stood as a paler square round every grass (BUG-5e1a7bdf)."""
    return scenery_kinds.is_foliage(name) and not any(m['slot'] == 'GroundTex01' and m.get('picture') for m in maps)


def one_soil_order(j):
    """In a made file's JSON: a ground whose soil pair another of its grounds lays as its grass pair the other way round takes that
    order. Both are read by one blend picture (Let's Go's own program), so turned round they are two floors beside each other: a
    grass floor's quads stood on a cave's floor with straight edges (BUG-5e1a7bdf). The floor under tall grass (Let's Go's `shadowtable`)
    is read against every ground: where it lies on a cliff's top there is no other floor beside it."""
    picture = lambda i: j['images'][j['textures'][i]['source']]['uri'] if i >= 0 else None
    grounds = [m for m in j['materials'] if m.get('extras', {}).get('lg', {}).get('mix') == 6]
    grass = {(picture(m['extras']['lg']['tex'][0]), picture(m['extras']['lg']['tex'][1])) for m in grounds}
    pair = lambda m: (picture(m['extras']['lg']['tex'][0]), picture(m['extras']['lg']['tex'][1]))
    every = grass | {pair(m) for m in j['materials'] if m.get('extras', {}).get('lg', {}).get('tex') and m not in grounds}
    for m in grounds:
        lg = m['extras']['lg']
        t = lg['tex']
        soil = (picture(t[2]), picture(t[3]))
        floors = every if m.get('name', '').startswith('shadowtable') else grass
        if soil[::-1] in floors and soil not in floors:
            m['extras'] = dict(m['extras'], lg=dict(lg, tex=[t[0], t[1], t[3], t[2], *t[4:]]))


LEVEL_TOP = 0.99      # a face this level is a top (the shader's lawn_top)
NO_SIDE = -0.2        # the side set's u on a face that has no side picture


def zone_glb(model, materials, pictures, zone, boxes, motion=None, v_from_bottom=False, walk=None, below=(), banks=None, currents=None, cave=False):
    """(the bytes of models/<zone>.glb, the names of the pictures it could not find). `model`: gfbmdl.load's; `materials`: make_materials.settings
    of the same file; `boxes`: {zone: (x0, z0, width, height) in the area's cells} of every zone drawn from this model. `motion` ({clip name:
    gfbanm.load of one of the model's own motion files}): the triangles go to one node per joint they are bound to, standing at the joint, and
    each file's clip is written as the animation of that name. `v_from_bottom`: the model's picture coordinates count V from the bottom of its
    pictures (every model of the placed pack, buildmodel.gfpak), so each V of the first set is written as 1 - V, as glTF counts it, of every
    material the game does not turn itself (`game_turns`). `walk` (walk_of): the area's walked cells and their heights: ground drawn
    overhead of one that has its ground at the walk is left out (`ground_at_walk`; `below`: cells whose own zone's model has it, `owners_ground`). `banks` ({(x, z) in the zone's cells: the water's
    height}): water cells left open under a bank (`shut_water`): the ground over them is left out, so whoever surfs there is seen."""
    ox, oz = boxes[zone][:2]
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[])], nodes=[], meshes=[], materials=[], textures=[], images=[], samplers=[],
             accessors=[], bufferViews=[])
    binary, missing, textures, made = bytearray(), [], {}, {}
    worn_ = {poly['material'] for group in model['groups'] for poly in model['meshes'][group['mesh']]['polys'] if poly['faces']}
    # a sheet whose own numbers are all nothing takes the other half's: r020d0105_1's sea_com2
    still = {m.get('name') for m in materials if not any(scroll_of(m.get('values', {})))}
    rates = {**{name: rate for name, rate in (currents or {}).items() if name in still}, **current_rates(materials)}
    pictures.ahead(m['picture'] for i in sorted(worn_) for m in materials[i]['maps'] if m['picture'])

    def acc(values, width, comp=5126, target=None, minmax=False):
        flat = [v for row in values for v in row] if width > 1 else list(values)
        data = struct.pack('<%d%s' % (len(flat), 'f' if comp == 5126 else 'I'), *flat)
        view = dict(buffer=0, byteOffset=len(binary), byteLength=len(data))
        if target:
            view['target'] = target
        j['bufferViews'].append(view)
        binary.extend(data)
        a = dict(bufferView=len(j['bufferViews']) - 1, componentType=comp, count=len(values), type={1: 'SCALAR', 2: 'VEC2', 3: 'VEC3', 4: 'VEC4'}[width])
        if minmax:
            a['min'], a['max'] = [min(r[c] for r in values) for c in range(width)], [max(r[c] for r in values) for c in range(width)]
        j['accessors'].append(a)
        return len(j['accessors']) - 1

    def read_back(accessor):
        a = j['accessors'][accessor]
        view, width = j['bufferViews'][a['bufferView']], int(a['type'][-1])
        return list(struct.iter_unpack('<%df' % width, bytes(binary[view['byteOffset']:view['byteOffset'] + view['byteLength']])))

    def texture(name, wraps, linear=False):
        sampler = dict(wrapS=wraps[0], wrapT=wraps[1], magFilter=9729, minFilter=9987)
        # A picture read as numbers (a normal map) is a file of its own: the game loads one path once, with one colour use.
        uri = pictures.uri(name, dict(sampler, linear=True) if linear else sampler)
        if uri is None:
            if name not in missing:
                missing.append(name)
            return -1
        if (uri, *wraps, linear) not in textures:
            if sampler not in j['samplers']:
                j['samplers'].append(sampler)
            j['images'].append(dict(uri='../' + uri, mimeType=mips.MIME, name=name))      # from models/<zone>.glb
            j['textures'].append(dict(source=len(j['images']) - 1, sampler=j['samplers'].index(sampler)))
            textures[(uri, *wraps, linear)] = len(j['textures']) - 1
        return textures[(uri, *wraps, linear)]

    def wraps_of(params):
        return tuple(WRAP.get(params.get(str(i), 0), 10497) for i in (1, 2))

    def material(index, sampler):
        """The made material of source material `index` drawn with `sampler` as its first picture (gf2glb.choose)."""
        if (index, sampler) in made:
            return made[index, sampler]
        s, source = materials[index], model['materials'][index]
        shader = source['shader'] or ''
        worn = {m['picture']: wraps_of(m['sampler']) for m in s['maps'] if m['picture']}
        maps = [dict(slot=m['slot'], name=m['picture'], sampler=m['sampler'], texture=texture(m['picture'], wraps_of(m['sampler'])) if m['picture'] else -1)
                for m in s['maps']]
        shim = Textures(pictures.texdir, lambda name: texture(name, worn.get(name, (10497, 10497))))
        if cards.get(index) and sampler == cards[index][0]:
            first = sampler      # a baked picture, not a slot of the material's
        elif sampler == 'TREE':
            first = gf2glb.tree_texture(model, source, pictures.texdir)
        else:
            first = gf2glb.tex_name(model, source, sampler) if sampler else None
        lg = gf2glb.lg_extras(shim, model, source, shader, pictures.texdir, first)
        # LightProjMap is the drifting cloud's picture, but the lamps' globes name the light table, black nearly all over: laid as a
        # cloud it shaded them dark grey all day.
        if lg['cloud'] >= 0 and not (gf2glb.tex_name(model, source, 'LightProjMap') or '').startswith('cloud'):
            lg['cloud'] = -1
        ground = shader.startswith('FieldGroundShader')
        if ground and lg['tex'][1] >= 0 and lg['tex'][4] >= 0:
            lg['mix'] = 1      # Let's Go lays GrassTex02 over the first grass by GrassBlendTex (the game: letsgo_material::ground_mix)
        # A grass card names the lawn's two pictures and its blend picture (green_blend): the second lies over it as over the ground.
        # (a second picture that is a mask is the card's shape, not a grass)
        if shader.startswith('FieldGrassShader') and lg['kind'] == gf2glb.KIND_BLEND2 and lg['tex'][1] >= 0 and lg['tex'][4] >= 0 \
                and not is_shape(pictures.texdir, gf2glb.tex_name(model, source, 'TextureMap02')):
            lg['mix'] = 1
        if leaves(source['name'], s['maps']):
            lg['foliage'] = 1
        if sampler == 'GroundTex01' and lg['kind'] == gf2glb.KIND_CLIFF and lg['tex'][1] >= 0 and lg['tex'][4] >= 0:
            lg['mix'] = 1      # a cliff's top is the lawn again: GroundTex02 over GroundTex01 by BlendTex (GroundBlend 2)
        for slot in mips.RAMP_SLOTS.get(lg['kind'], ()):      # a light ramp is read clamped: a texture of its own, the picture's other wearers keep theirs
            if lg['tex'][slot] >= 0:
                lg['tex'][slot] = texture(j['images'][j['textures'][lg['tex'][slot]]['source']]['name'], (mips.CLAMP_TO_EDGE,) * 2)
        pane = glass_picture(source, pictures.texdir, first)
        base = texture(pane, worn.get(first, (10497, 10497))) if pane else -1
        switches, values = said(s, 'switches'), said(s, 'values')
        mask = bool(shader == SHADE_CARD or switches.get('DiscardEnable') or switches.get('TextureAlphaTestEnable') or values.get('BlendMode', 0) == 5)
        ramp = next((m for m in s['maps'] if m['slot'] == 'ShadowToonTable' and m['picture']), None)
        shines = (shader == 'FieldObjectShader_Emission' and any((s['colors'].get('EmissionColor') or [0, 0, 0])[:3])      # a lamp's globe: the flat
                  and any(m['slot'] == 'EmissionMap' and m['picture'] for m in s['maps']))      # shading reads no glow, and it stood black
        if (ramp and not shines and shader not in OBJECT_SHADERS and 'foliage' not in lg and lg['kind'] in (gf2glb.KIND_PLAIN, gf2glb.KIND_GROUND, gf2glb.KIND_CLIFF, gf2glb.KIND_BLEND2)
                and flat_white(os.path.join(pictures.texdir, ramp['picture'] + '.png'))):
            lg['flat'] = 1      # the ramp darkens no face (letsgo_field.wgsl, flat_shading). A card takes it as the ground under it does.
            # A rock's or cliff's light ramp goes in slot 2 and its light colour in `deep`: black where the file adds none.
            glow = next((m for m in s['maps'] if m['slot'] == 'lightToonTable' and m['picture']), None)
            light = s['colors'].get('lightColor') if said(s, 'switches').get('LightDir_Hilight') else None
            lg['deep_color'] = [0.0, 0.0, 0.0]
            if lg['kind'] == gf2glb.KIND_CLIFF:
                lg['tex'][2] = -1      # the game clamps slot 2 as the ramp: the wall's own side picture left there drew its last column along the wall
            if glow and light and lg['kind'] == gf2glb.KIND_CLIFF:
                lg['tex'][2] = texture(glow['picture'], (mips.CLAMP_TO_EDGE,) * 2)
                lg['deep_color'] = list(light[:3])
        shine = next((m for m in s['maps'] if m['slot'] in ('HighlightMap', 'HightlightMap') and m['picture']), None)
        light = s['colors'].get('lightColor')
        # With the highlight from the light's direction on, its colour lies where the light catches (no light ramp: nowhere to say).
        if shine and light and not switches.get('LightDir_Hilight') and lg['kind'] in (gf2glb.KIND_PLAIN, gf2glb.KIND_CLIFF):      # slot 3 of a cliff or a rock, 5 of the rest (letsgo_field.wgsl, gleam)
            at = texture(shine['picture'], wraps_of(shine['sampler']))
            if at >= 0:
                lg['tex'][3 if lg['kind'] == gf2glb.KIND_CLIFF else 5] = at
                lg['gleam'] = [*light[:3], values.get('HighrightMap_Val', values.get('Hilight_Strength', 1.0))]
        # The healing machine's ball and pane, by name: what their own programs read, as the file has it (letsgo_field.wgsl).
        own = {m['slot']: m for m in s['maps'] if m['picture']}
        if s['name'] == BALL and 'HighlightMap' in own:
            lg['tex'][5] = texture(own['HighlightMap']['picture'], wraps_of(own['HighlightMap']['sampler']))
            lg['ball'] = [round(values.get('Emissive_Intensity', 1.0), 4), *(round(v, 4) for v in s['colors']['EmissionColor'][:3])]
        if s['name'] == PANE and 'HighlightMap' in own and 'Reflection_tex' in own:
            lg['tex'][1] = texture(own['Reflection_tex']['picture'], wraps_of(own['Reflection_tex']['sampler']))
            lg['tex'][5] = texture(own['HighlightMap']['picture'], wraps_of(own['HighlightMap']['sampler']))
            lg['pane'] = [round(values.get('Reflection_Level', 1.0), 4), round(values.get('Reflection_tex_size', 1.0), 4)]
            if STREAK_FROM_TOP:      # our reading (above)
                lg['streak_from_top'] = 1
        if values.get('MipMapBias'):      # how much sharper the material's pictures are read (the game: `mip_bias`)
            lg['mip_bias'] = values['MipMapBias']
        pbr = dict(metallicFactor=0.0, roughnessFactor=1.0)
        if base >= 0:
            pbr['baseColorTexture'] = dict(index=base)
        elif 'Base_Color2' in s['colors']:      # lift the deep base colour towards the bright in-game surface tone (gf2glb)
            pbr['baseColorFactor'] = [min(1.0, 0.35 + 0.6 * v) for v in s['colors']['Base_Color2']] + [1.0]
        # A still material that moves its first picture along the width (a screen is one column of a blue-to-orange picture): Let's Go
        # takes the move from the coordinate. Whole turns come back to the same place. A reading; the height is left alone (not read).
        moved = values.get('Tex01_Translate_U', 0.0) % 1.0
        if base >= 0 and shader.startswith('FieldObjectShader') and min(moved, 1.0 - moved) > 1e-3:
            pbr['baseColorTexture']['extensions'] = {'KHR_texture_transform': {'offset': [-round(moved, 6), 0.0]}}
            j['extensionsUsed'] = sorted({*j.get('extensionsUsed', []), 'KHR_texture_transform'})
        # a baked card picture is already turned: the material says so by name, as the importer's does (letsgo_material `baked_upside_down`)
        name = '%s|%s' % (s['name'], first) if cards.get(index) and first == cards[index][0] else s['name']
        out = dict(name=name, pbrMetallicRoughness=pbr, doubleSided=gf2glb.two_sided(source, mask),
                   extras=dict(lg=lg, lg_world=dict(s, maps=maps)))
        ramps = {m_['slot']: m_ for m_ in s['maps'] if m_['slot'] in ('ShadowToonTable', 'lightToonTable') and m_['picture']}
        if shader == SHADE_CARD:
            lg['caster'] = 1
        if 'Shadow_Color' in s['colors']:      # the file's own shade tint, not the colour lg_extras fills in
            lg['tint'] = 1
        # Let's Go's own object shading (letsgo_material: `toon`): slot 3 the shadow ramp, 4 the light ramp; neither need be named. The emission
        # shader is an object too where nothing of it glows (the Center's counter); a glowing one keeps the lighting that draws its glow.
        gf2glb.object_toon(lg, shader, switches, s['colors'],
                           {slot: lambda p=r['picture']: texture(p, (mips.CLAMP_TO_EDGE,) * 2) for slot, r in ramps.items()})
        glow = s['colors'].get('EmissionColor')      # Let's Go's emission (the Center's golden screen, crystals, lamps): its picture and colour
        lamp = next((m for m in s['maps'] if m['slot'] == 'EmissionMap' and m['picture']), None)
        if shader == 'FieldObjectShader_Emission' and lamp and glow and any(glow[:3]):
            at = texture(lamp['picture'], wraps_of(lamp['sampler']))
            if at >= 0:      # its colour, and its strength as the file says it: over 1 (a lamp's globe: 10) in glTF's own word for it
                strength = values.get('Emissive_Intensity', 1.0)
                out.update(emissiveTexture=dict(index=at), emissiveFactor=[round(min(1.0, v) * min(1.0, strength), 4) for v in glow[:3]])
                if strength > 1:
                    out.setdefault('extensions', {})['KHR_materials_emissive_strength'] = dict(emissiveStrength=round(strength, 4))
                    j['extensionsUsed'] = sorted({*j.get('extensionsUsed', []), 'KHR_materials_emissive_strength'})
                if values.get('Emission_UV') == 1:      # placed by the model's second coordinates (Victory Road's columns)
                    out['emissiveTexture']['texCoord'] = 1
        second = next((m for m in s['maps'] if m['slot'] == 'Texture02' and m['picture']), None)
        if (second and lg['kind'] == gf2glb.KIND_PLAIN and shader.startswith('FieldObjectShader') and switches.get('TextureBlend')
                and values.get('TextureBlendType', 0) == 0 and values.get('Tex02_UV') == 1 and has_clear_part(os.path.join(pictures.texdir, second['picture'] + '.png'))):
            lg['tex'][1] = texture(second['picture'], wraps_of(second['sampler']))
            lg['mix'] = 3      # laid over the first by its own alpha at the second coordinates (the Center counter's gold ball)
        # A second picture at slot 2 (letsgo_field.wgsl), at the second coordinates, as strongly as its own alpha says. Type 2 multiplies the
        # first (dirt and shadow sheets, white where they say nothing); type 1 is light on black and is added (`mix` 4: a gate house's window
        # light, the Mansion carpet's glow). Both are readings of the types.
        trim = next((m for m in s['maps'] if m['slot'] == 'Texture02' and m['picture']), None)
        if (trim and shader.startswith('FieldObjectShader') and lg['kind'] == gf2glb.KIND_PLAIN and switches.get('TextureBlend')
                and values.get('TextureBlendType') in (1, 2) and values.get('Tex02_UV') == 1):
            picture = trim['picture']
            # a room's sheet of tints shows twice as strong in Let's Go as one multiply of it (Silph's slate, read off its pictures)
            if values['TextureBlendType'] == 2 and shader == 'FieldObjectShader_room' and tint_sheet(os.path.join(pictures.texdir, picture + '.png')):
                picture = twice(pictures.texdir, picture)
            lg['tex'][2] = texture(picture, wraps_of(trim['sampler']))
            if values['TextureBlendType'] == 1:
                lg['mix'] = 4
        normal = next((m for m in s['maps'] if m['slot'] == 'NormalMap' and m['picture']), None)
        if normal and switches.get('NormalMap') and lg['kind'] != gf2glb.KIND_WATER:      # water reads its own through extras.lg
            at = texture(normal['picture'], wraps_of(normal['sampler']), linear=True)
            if at >= 0:
                out['normalTexture'] = dict(index=at)
        if lg['kind'] == gf2glb.KIND_WATER and {'Base_Color1', 'Base_Color2'} <= set(s['colors']):
            lg['water_own'] = 1      # the shader draws the deep and the shallow water in these two (letsgo_material::own_water)
        if lg['kind'] == gf2glb.KIND_WATER:      # the sheet's own numbers: its two nets' strength, its light, the crests' band and the third speed
            colors = s['colors']
            lg['net_color'] = [colors.get('WaterNetTex0%d_Color' % n, (0.0,))[0] for n in (1, 2)]
            lg['light_color'] = list(colors.get('WaterLight_Color', (0.0, 0.0, 0.0))[:3])
            lg['fleck'] = [values.get(k, 0.0) for k in ('Min', 'Max', 'Strength')]
            lg['scroll'][4:6] = [values.get('tex03_U', 0.0), values.get('tex03_V', 0.0)]
            if s.get('rate') or rates.get(s.get('name')):
                lg['rate'] = s.get('rate') or rates[s.get('name')]
        # A switch the material sets off (one it does not name keeps the game's way: it casts and receives).
        if switches.get('CastShadow') is False:
            lg['no_cast'] = 1
        if switches.get('ReceiveShadow') is False:
            lg['no_receive'] = 1
        if values.get('Priority'):
            lg['priority'] = int(values['Priority'])      # which of two surfaces in one place is drawn over (letsgo_material::priority_bias)
        light = (shader.startswith('FieldObjectShader') and values.get('BlendMode', 0) == 5 and first
                 and is_light_patch(os.path.join(pictures.texdir, first + '.png')))
        if light:      # light laid over the room: added (letsgo_material::lg_blend), its black adds nothing; it casts no shadow
            lg.update(blend='add', blend5=False, no_cast=1)
            out['alphaMode'] = 'BLEND'
        elif mask and (blends(s['name']) or shader.startswith('FieldObjectShader') and values.get('BlendMode', 0) == 5 and first
                       and (soft_card(os.path.join(pictures.texdir, first + '.png')) or shade_picture(os.path.join(pictures.texdir, first + '.png')))):
            out['alphaMode'] = 'BLEND'
            if shader.startswith('FieldObjectShader') and first and shade_picture(os.path.join(pictures.texdir, first + '.png')):
                lg['shade'] = 1
        elif mask:
            out['alphaMode'] = 'MASK'
            # the game's own height for a cut (letsgo_material: the file's discard value between 0.35 and 0.6)
            out['alphaCutoff'] = min(max(lg['discard'], 0.35), 0.6) if lg['discard'] > 0 else 0.5
        game_blends(lg, out)
        made[index, sampler] = len(j['materials'])
        j['materials'].append(out)
        return made[index, sampler]

    def fringed(index):
        """A cliff or rock material with an edge band to lay: its second ground's kind of shader and a BorderTex picture."""
        return (model['materials'][index]['shader'] or '').startswith(('FieldCliffShader', 'FieldRockShader')) and any(
            m_['slot'] == 'BorderTex' and m_['picture'] for m_ in materials[index]['maps'])

    def paving(index):
        """A rock ground whose BorderTex is its Rock_tex picture's own mask (flagstonesmask01 beside flagstones01): stones under a masked ground."""
        named = {m_['slot']: m_['picture'] for m_ in materials[index]['maps']}
        return fringed(index) and bool(named.get('Rock_tex')) and named['BorderTex'].replace('mask', '') == named['Rock_tex']

    cards = {}      # source material -> (the baked picture of its shape, the mask's reader for a soft edge) or None

    def card(index):
        """A grass card's shape is in a second picture, read by the second coordinates (gf2glb.decoration_texture, the released importer's
        rule): the grass picture itself has no alpha, so without it every tuft and fringe is a solid flat card."""
        if index not in cards:
            source = model['materials'][index]
            bake = None
            if (source['shader'] or '') in gf2glb.GRASS_CARD_SHADERS:
                bake = gf2glb.decoration_texture(model, source, pictures.texdir)
            soft = bake and bake.endswith('__maskmean')
            cards[index] = bake and (bake, gf2glb.mask_alpha_at(os.path.join(pictures.texdir, bake + '.png')) if soft else None)
        return cards[index]

    on = laid_on(model)
    floored_ = ground_at_walk(model, walk) | set(below) if walk else set()
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        n, cols = gf2glb.decode_vertices(mesh)
        bones = model['bones']
        area = stood_all(bones, group['bone'], cols[0])      # Let's Go units, the area's own frame
        pos = [(x / UNITS - ox, y / UNITS, z / UNITS - oz) for x, y, z in area]
        normals = stood_all(bones, group['bone'], cols[1], direction=True) if 1 in cols else [(0.0, 1.0, 0.0)] * n
        colours = [tuple(c / 255.0 for c in v[:4]) for v in cols[7]] if 7 in cols else None
        tree = {v for p in mesh['polys'] if (model['materials'][p['material']]['shader'] or '').startswith('FieldTreeShader') for v in p['faces']}
        if tree:      # BUG-557b7d3c: the crown keeps the file's own normals (they already point out from it); only its colours are looked at
            if colours:      # D-505: a tree's black vertex with alpha 0 paints nothing; S-27: a ramp-drawn tree takes no vertex colour
                ramp = {v for p in mesh['polys'] if (model['materials'][p['material']]['shader'] or '') in ('FieldTreeShader04', 'FieldTreeShader05')
                        for v in p['faces']}
                colours = [(1.0, 1.0, 1.0, 1.0) if v in ramp or (v in tree and c[3] < 0.02 and max(c[:3]) < 0.02) else c for v, c in enumerate(colours)]
        jointed = bool(motion) and 11 in cols
        stands = lambda joint: (lambda x, y, z: (x / UNITS - ox, y / UNITS, z / UNITS - oz))(*placed(bones, joint, (0, 0, 0)))
        rocks = loose_rocks(model, mesh, area)
        # Let's Go lays a ground's grass over its soil by the alpha of BlendTex, read by the third coordinates (UV_tex02 = 2) counted from the
        # picture's bottom: its holes are the brown patches and the paths. The soil layer carries them (the game: letsgo_material::soil_mask).
        opened_by = lambda index: 5 in cols and any(m_[0] == 'BlendTex' for m_ in model['materials'][index]['maps']) and model['materials'][index]['values'].get('UV_tex02') == 2
        def whole(index):
            """A ground its blend picture opens, with all of Let's Go's pictures: its one program lays grass, soil and mask (the game: ground_whole)."""
            names = {m_['slot'] for m_ in materials[index]['maps'] if m_['picture']}
            return colours is not None and opened_by(index) and names >= set(gf2glb.SLOTS[gf2glb.KIND_GROUND])

        # (source material, first picture, soil layer, joint) -> the corners of its triangles
        prims = {}
        for poly in mesh['polys']:
            source = model['materials'][poly['material']]
            shader = source['shader'] or ''
            if shader in SKIPPED:
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                tri = f[t:t + 3]
                mid = [sum(area[v][c] for v in tri) / 3 / UNITS for c in (0, 2)]
                if not takes(boxes, zone, *mid):
                    continue
                if banks and shader.startswith(GROUND_SHADERS):
                    a_, b_, c_ = ((area[v][0] / UNITS - ox, area[v][1] / UNITS, area[v][2] / UNITS - oz) for v in tri)
                    cell_, high = middle_of(area, tri)
                    over = [(banks.get((cell_[0] - ox, cell_[1] - oz)), high / UNITS)] + [(banks[c], h) for c, h in heights_at(a_, b_, c_, banks)]
                    if any(water is not None and h - water > UNDER_BANK for water, h in over) and not lip_over_water((a_, b_, c_), banks):
                        continue
                if floored_ and shader.startswith(GROUND_SHADERS):      # ground overhead of a walked cell hides who walks it
                    cell_, high = middle_of(area, tri)
                    if cell_ in floored_ and high - walk[cell_] > OVERHEAD * UNITS and not along_a_side(area, tri, cell_):
                        continue
                up = sum(normals[v][1] for v in tri) / 3
                ground = shader.startswith('FieldGroundShader')
                loose = tri[0] in rocks and shader.startswith('FieldRockShader')
                # In a cave (where Let's Go's own picture says so; out of doors not looked at) a sloped face of a cliff that the file lays by its side set wears the side picture whatever its slope: the level tops alone
                # carry the set's no-side mark (BUG-5e1a7c86: Mt. Moon's low stone course drawn as flat soil).
                # Out of doors (BUG-5e1a7c87) the mark is another (u -0.05 v 0.95) and a cliff's lips lie apart on its picture: a face whose side
                # corners are not one point is laid by it. A rock's tops carry no mark out of doors, so the file does not say for them.
                sided = up < LEVEL_TOP and 4 in cols and source['values'].get('Tex01_UV', 0) == 1
                laid_aside = sided and (shader.startswith(('FieldCliffShader', 'FieldRockShader')) and any(abs(cols[4][v][0] - NO_SIDE) > 0.005 for v in tri)
                                        if cave else shader.startswith('FieldCliffShader') and len({tuple(round(c, 4) for c in cols[4][v][:2]) for v in tri}) > 1)
                first = gf2glb.choose(shader, source, model, up, 0.0, rock_all=loose or laid_aside)[0]      # the ground: the grass under every face
                shape = card(poly['material']) if 4 in cols else None
                if shape and not shape[1]:
                    first = shape[0]      # (a soft card is its own soil all over: its mask is its corners' alpha, below)
                joint = leaf_bone(cols, tri) if jointed else None
                # BUG-69834ce4: paving's stones lie on the flat where the third coordinates lay their mask; the ground is the layer over them
                # A paving's mask repeats, so its coordinates may all lie below zero (Lavender's side path was bare ground): a face has no band
                # only where u is NO_BAND on every corner. A cliff's edge band keeps its own reading (NO_FRINGE).
                banded = 5 in cols and (max(cols[5][v][0] for v in tri) > NO_FRINGE
                                        or paving(poly['material']) and any(abs(cols[5][v][0] - NO_BAND) > 0.005 for v in tri))
                paved = up > 0.65 and banded and paving(poly['material'])
                if paved:
                    first = 'Rock_tex'
                whole_ = not paved and ground and whole(poly['material'])
                prims.setdefault((poly['material'], first, 'paved' if paved else 'whole' if whole_ else False, joint), []).extend(tri)
                if not loose and fringed(poly['material']) and banded:
                    prims.setdefault((poly['material'], 'GroundTex01', 'edge', joint), []).extend(tri)
                if ground and not whole_ and colours and max(colours[v][0] for v in tri) > 0.02:      # D-505: the soil over it, by the soil weight at each vertex
                    prims.setdefault((poly['material'], gf2glb.choose(shader, source, model, up, 1.0)[0], True, joint), []).extend(tri)
        primitives = {}      # joint (None: the group's own part, standing at the model's origin) -> its primitives
        for (index, first, soil, joint), corners in prims.items():
            off = (0.0, 0.0, 0.0) if joint is None else stands(joint)
            order = sorted(set(corners))      # this primitive's own vertices alone
            at = {v: i for i, v in enumerate(order)}
            edge, paved, one = soil == 'edge', soil == 'paved', soil == 'whole'
            soil = soil is True
            lift = gf2glb.SOIL_LIFT / UNITS if soil else 0.0
            out_by = gf2glb.SOIL_LIFT / UNITS if edge else 0.0      # off its own face, along the face's normal (a side's is level)
            worn_here = j['materials'][material(index, first)]
            turns = v_from_bottom and not game_turns(worn_here)
            # A shade over a room is read as its picture is stored (Viridian Gym's darkness stood solid black over the player, where Let's Go
            # shows him whole): its V is written turned, which the game's own turn takes back.
            if worn_here.get('extras', {}).get('lg', {}).get('shade'):
                turns = game_turns(worn_here)
            attributes = dict(POSITION=acc([tuple(pos[v][c] + normals[v][c] * out_by + (lift if c == 1 else 0.0) - off[c] for c in range(3)) for v in order],
                                           3, target=34962, minmax=True),
                              NORMAL=acc([normals[v] for v in order], 3, target=34962))
            for kind, (name, width) in ATTRIBUTES.items():
                if kind in cols:
                    values = [tuple(cols[kind][v][:width]) for v in order]
                    if turns and kind == 3:      # the second set stays the file's: the game's shader turns it where it reads it
                        values = [(u, 1.0 - w) for u, w in values]
                    attributes[name] = acc(values, width, target=34962)
            soft = card(index)[1] if 4 in cols and card(index) else None
            if soft:      # one soil all over, as see-through at each corner as the mask says: a second picture for the rim showed the inside's shape
                attributes['COLOR_0'] = acc([(*(colours[v][:3] if colours else (1.0, 1.0, 1.0)), (colours[v][3] if colours else 1.0) * soft(*cols[4][v][:2]) / 255.0)
                                             for v in order], 4, target=34962)
            elif colours:
                attributes['COLOR_0'] = acc([(*colours[v][:3], max(0.0, min(1.0, colours[v][0])) if soil else colours[v][3]) for v in order], 4,
                                            target=34962)
            # The healing machine's screen pane (its material by name): the file's blend word is BlendMode 5 and its corners are three
            # tenths there, so the cut left none of its dots. It is blended.
            worn_ = j['materials'][material(index, first)]
            if model['materials'][index]['name'] == PANE and worn_.get('alphaMode') == 'MASK':
                worn_['alphaMode'] = 'BLEND'
                del worn_['alphaCutoff']
            if card(index) and first == card(index)[0]:
                attributes['TEXCOORD_0'] = attributes['TEXCOORD_1']
            source = model['materials'][index]
            if (first in ('CliffTex01', 'Rock_tex') and (source['shader'] or '').startswith(('FieldCliffShader', 'FieldRockShader'))
                    and source['values'].get('Tex01_UV', 0) == 1 and 4 in cols):
                # BUG-b9977181: a wall's picture is laid by the side set at every corner (turned over, as the game reads it), never by the ground's
                attributes['TEXCOORD_0'] = acc([(cols[4][v][0], 1.0 - cols[4][v][1]) for v in order], 2, target=34962)
            if paved:      # the stones by their mask's own coordinates
                attributes['TEXCOORD_0'] = acc([(cols[5][v][0], 1.0 - cols[5][v][1]) for v in order], 2, target=34962)
            mid_ = material(index, first)
            if edge:
                attributes['TEXCOORD_1'] = acc([(cols[5][v][0], 1.0 - cols[5][v][1]) for v in order], 2, target=34962)
                if (mid_, 'edge') not in made:
                    layer = dict(j['materials'][mid_], name='edge_' + j['materials'][mid_]['name'], alphaMode='BLEND')
                    layer.pop('alphaCutoff', None)
                    # seen only where the shader reads the fringe's alpha (`edge`): until then the base alpha keeps it away
                    layer['pbrMetallicRoughness'] = dict(layer['pbrMetallicRoughness'], baseColorFactor=[1.0, 1.0, 1.0, 0.0])
                    layer['extras'] = dict(layer['extras'], lg=dict(layer['extras']['lg'], edge=1, side_uv=0, no_cast=1))
                    made[mid_, 'edge'] = len(j['materials'])
                    j['materials'].append(layer)
                mid_ = made[mid_, 'edge']
            if soil is False and not edge and not one and index in on:      # BUG-1d1559bc: under a sheet's cut soil is the floor's soil, as round it
                low = model['materials'][on[index]]
                mid_ = material(on[index], gf2glb.choose(low['shader'], low, model, 1.0, 1.0)[0])
                if (mid_, 'under') not in made:
                    lg = {k: v for k, v in j['materials'][mid_]['extras']['lg'].items() if k != 'mix'}
                    if lg['tex'][3] >= 0 and lg['tex'][4] >= 0:
                        lg['mix'] = 2
                    made[mid_, 'under'] = len(j['materials'])
                    j['materials'].append(dict(j['materials'][mid_], name=j['materials'][mid_]['name'] + '_under',
                                               extras=dict(j['materials'][mid_]['extras'], lg=lg)))
                mid_ = made[mid_, 'under']
            if one:      # one layer: the mask at the third coordinates, the second coordinates are not read
                attributes['TEXCOORD_1'] = acc([(cols[5][v][0], 1.0 - cols[5][v][1]) for v in order], 2, target=34962)
                if (mid_, 'whole') not in made:
                    lg = dict(j['materials'][mid_]['extras']['lg'], mix=6)
                    light = model['materials'][index]['colors'].get('Alpha_light') or [0.0, 0.0, 0.0]
                    lg['deep_color'] = list(light[:3])
                    mask_at = next(m_['texture'] for m_ in j['materials'][mid_]['extras']['lg_world']['maps'] if m_['slot'] == 'BlendTex')
                    lg['tex'] = list(lg['tex'][:5]) + [mask_at]
                    made[mid_, 'whole'] = len(j['materials'])
                    j['materials'].append(dict(j['materials'][mid_], extras=dict(j['materials'][mid_]['extras'], lg=lg)))
                mid_ = made[mid_, 'whole']
            if soil and opened_by(index):
                attributes['TEXCOORD_1'] = acc([(cols[5][v][0], 1.0 - cols[5][v][1]) for v in order], 2, target=34962)
            if soil:
                if (mid_, 'soil') not in made:
                    layer = dict(j['materials'][mid_], name=j['materials'][mid_]['name'] + '_soil', alphaMode='BLEND')
                    layer.pop('alphaCutoff', None)
                    lg = {k: v for k, v in layer['extras']['lg'].items() if k != 'mix'}
                    if lg['tex'][3] >= 0 and lg['tex'][4] >= 0:
                        lg['mix'] = 2      # the soil's own second picture, GroundTex02
                    layer['extras'] = dict(layer['extras'], lg=lg)
                    if opened_by(index):
                        lg = layer['extras']['lg']
                        mask_at = next(m_['texture'] for m_ in layer['extras']['lg_world']['maps'] if m_['slot'] == 'BlendTex')
                        if mask_at >= 0:
                            layer['extras'] = dict(layer['extras'], lg=dict(lg, soil_mask=1, tex=list(lg['tex'][:5]) + [mask_at]))
                    made[mid_, 'soil'] = len(j['materials'])
                    j['materials'].append(layer)
                mid_ = made[mid_, 'soil']
            if 'normalTexture' in j['materials'][mid_] and 'TEXCOORD_0' in attributes:      # without tangents the game drops the normal map
                attributes['TANGENT'] = acc(tangents(read_back(attributes['POSITION']), read_back(attributes['NORMAL']),
                                                     read_back(attributes['TEXCOORD_0']), [at[v] for v in corners], game_turns(j['materials'][mid_])),
                                            4, target=34962)
            primitives.setdefault(joint, []).append(dict(attributes=attributes, material=mid_,
                                                         indices=acc([at[v] for v in corners], 1, comp=5125, target=34963)))
        for joint, of_it in primitives.items():
            bone = group['bone'] if joint is None else joint
            j['meshes'].append(dict(primitives=of_it))
            node = dict(name=bones[bone]['name'] if bone < len(bones) else 'mesh', mesh=len(j['meshes']) - 1)
            if joint is not None:
                node['translation'] = list(stands(joint))
            j['nodes'].append(node)
            j['scenes'][0]['nodes'].append(len(j['nodes']) - 1)
    if motion:
        opening(j, motion, acc, bones)
    one_soil_order(j)
    j['buffers'] = [dict(byteLength=len(binary))]
    for key in [k for k, v in j.items() if v == []]:
        del j[key]
    text = json.dumps(j, separators=(',', ':'), sort_keys=True).encode()
    text += b' ' * (-len(text) % 4)
    binary.extend(bytes(-len(binary) % 4))
    head = struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(binary)) + struct.pack('<II', len(text), 0x4E4F534A)
    return head + text + struct.pack('<II', len(binary), 0x004E4942) + bytes(binary), missing


def opening(j, motions, acc, bones):
    """An animation per motion file, by its clip name: each node whose name the file moves turns and shifts as the file's keys say (nothing is
    made up between them), from the pose of its first key, which is the pose the model is written in. The file's keys are in the frame of the
    joint's parent (`bones`): they are turned into the model's, where the nodes stand."""
    animations, parent = [], {b['name']: b['parent'] for b in bones}
    for name in sorted(motions):
        motion, channels, samplers = motions[name], [], []
        fps = motion['fps']

        def channel(node, path, keys, values, width):
            times = [f / fps for f, _ in keys]
            given = acc(times, 1)
            j['accessors'][given].update(min=[min(times)], max=[max(times)])
            samplers.append(dict(input=given, output=acc(values, width), interpolation='LINEAR'))
            channels.append(dict(sampler=len(samplers) - 1, target=dict(node=node, path=path)))

        for n, node in enumerate(j.get('nodes', [])):
            bone = motion['bones'].get(node['name'])
            if not bone:
                continue
            turns, shifts = bone['rot'] or [], bone['trans'] or []
            upright = lambda v: placed(bones, parent.get(node['name'], -1), v, direction=True)
            if len({tuple(q) for _, q in turns}) > 1:
                x0, y0, z0, w0 = turns[0][1]
                x0, y0, z0 = -x0, -y0, -z0      # the first key's turn taken off (its inverse on the right)
                values = [(w * x0 + x * w0 + y * z0 - z * y0, w * y0 - x * z0 + y * w0 + z * x0, w * z0 + x * y0 - y * x0 + z * w0,
                           w * w0 - x * x0 - y * y0 - z * z0) for _, (x, y, z, w) in turns]
                values = [(*upright(q[:3]), q[3]) for q in values]
                channel(n, 'rotation', turns, values, 4)
            if len({tuple(v) for _, v in shifts}) > 1:
                at = node.get('translation', [0.0, 0.0, 0.0])
                moved = [upright(tuple(v[c] - shifts[0][1][c] for c in range(3))) for _, v in shifts]
                channel(n, 'translation', shifts, [[at[c] + v[c] / UNITS for c in range(3)] for v in moved], 3)
        if channels:
            animations.append(dict(name=name, channels=channels, samplers=samplers))
    if animations:
        j['animations'] = animations


def motions_of(romfs, model):
    """{clip name: the motion file's content} of a placed model: `<model>.gfbanm` is the clip `open` (a door's leaf), and one beside it for a
    step of a machine takes its suffix (`_l`, `_r`, `_s`, `01`, and `start` or `end` for `_anime01_start`, `_anime01_end`)."""
    folder = os.path.join(romfs, 'bin', 'field', 'model', 'anm')
    stem, out = model.rsplit('.', 1)[0], {}
    for f in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
        m = re.fullmatch(re.escape(stem) + r'(?:_(l|r|s)|(0[1-9])|_anime01_(start|end))?\.gfbanm', f)
        if m:
            with open(os.path.join(folder, f), 'rb') as fh:
                out[m.group(1) or m.group(2) or m.group(3) or 'open'] = gfbanm.load(fh.read())
    return out


def glass_picture(source, shim_dir, picture):
    """The name of a window pane's baked picture, or `picture` itself. Let's Go's window shader colours the glass with the material's Color02
    and lays its picture (a pale streak and rim on black) over that as light; the picture alone is a black pane."""
    colour = source['colors'].get('Color02')
    path = os.path.join(shim_dir, (picture or '') + '.png')
    if source['shader'] != 'FieldWindowShader' or colour is None or not os.path.isfile(path):
        return picture
    rgb = tuple(round(max(0.0, min(1.0, v)) * 255) for v in colour[:3])
    name = '%s__%02x%02x%02x__glass' % (picture, *rgb)
    if not os.path.isfile(os.path.join(shim_dir, name + '.png')):
        with Image.open(path) as pane:
            pane = pane.convert('RGBA')
        out = ImageChops.add(Image.new('RGB', pane.size, rgb), pane.convert('RGB')).convert('RGBA')
        out.putalpha(pane.getchannel('A'))
        gf2glb.save_picture(out, os.path.join(shim_dir, name + '.png'))
    return name


# (work folder, a sheet's bytes) -> the folder its pictures were decoded into: an area's shared sheets serve every place of it
SHEETS = {}


def sheets_into(sheets, out, work, wanted=None):
    """The pictures of the BNTX `sheets` in the folder `out`, a later sheet's over an earlier one's: those named in `wanted` (the model's
    own list), or all. A picture is decoded once in a run."""
    for sheet in sheets:
        key = (work, hashlib.sha256(sheet).digest())
        folder = SHEETS.get(key)
        if folder is None or not os.path.isdir(folder):
            folder = SHEETS[key] = tempfile.mkdtemp(dir=work)
            if wanted is None:
                bntx.export(sheet, folder)
        if wanted is not None:
            for t in bntx.textures(sheet):
                path = os.path.join(folder, t['name'] + '.png')
                if t['name'] in wanted and t['fmt'] >> 8 in bntx.FMTS and not os.path.isfile(path):
                    bntx.written(t).save(path + '.part', format='PNG')
                    os.replace(path + '.part', path)
        for name in os.listdir(folder):      # (copied, not linked: `out` is the caller's own to change)
            if wanted is None or name[:-len('.png')] in wanted:
                shutil.copyfile(os.path.join(folder, name), os.path.join(out, name))


def read_source(romfs, source, work):
    """(model, materials, the folder of pictures) of a zone's `source`: {"pack": "<area>/<model>"} in the field's area packs, or {"room":
    "<folder>/<model>"} among the loose field models, with the pictures the pack or folder holds (decoded into a folder under `work`)."""
    if 'pack' in source:
        area, name = source['pack'].split('/')
        field = os.path.join(romfs, 'bin', 'archive', 'field')
        files = gfpak.read(os.path.join(field, area, name + '.gfpak'))
        data = max((d for _, d in files if d[:4] != b'BNTX'), key=len)      # the model is the pack's largest file that is no picture
        # The area's shared pictures, then the model's own.
        sheets = [d for _, d in gfpak.read(os.path.join(field, area + '.gfpak')) + files if d[:4] == b'BNTX']
    else:
        folder, name = source['room'].split('/')
        top = os.path.join(romfs, 'bin', 'field', 'model', folder)
        with open(os.path.join(top, name + '.gfbmdl'), 'rb') as f:
            data = f.read()
        pack = os.path.join(romfs, 'bin', 'archive', 'field', folder + '.gfpak')      # a room's pictures lie in the pack of its folder's name
        sheets = [d for _, d in gfpak.read(pack) if d[:4] == b'BNTX'] if os.path.isfile(pack) else []
        for f in sorted(os.listdir(top)):
            if f.endswith('.bntx'):
                with open(os.path.join(top, f), 'rb') as sheet:
                    sheets.append(sheet.read())
    out = tempfile.mkdtemp(dir=work)
    model, materials = gfbmdl.load(data), make_materials.settings(data)
    model = moved.model(model, source.get('room'))
    sheets_into(sheets, out, work, wanted=set(model['textures']))
    for part in source.get('more', ()):      # a long zone is several packs (source.py `locate`): all of them are its model, as all are its collision
        other, settings, theirs = read_source(romfs, dict(pack=part), work)
        model, materials = joined(model, materials, out, other, settings, theirs, [(g['bone'], other['meshes'][g['mesh']]) for g in other['groups']])
    return model, materials, out


def joined(model, materials, texdir, other, settings, theirs, groups):
    """(model, materials) with `groups` [(bone, mesh)] of the model `other` added: its materials, bones and pictures (copied into `texdir`) come
    along."""
    for name in os.listdir(theirs):
        if not os.path.exists(os.path.join(texdir, name)):
            shutil.copyfile(os.path.join(theirs, name), os.path.join(texdir, name))
    pictures, worn_, meshes, bones = len(model['textures']), len(model['materials']), len(model['meshes']), len(model['bones'])
    model = dict(
        model, textures=list(model['textures']) + list(other['textures']),
        materials=list(model['materials']) + [dict(m, maps=[(slot, at + pictures) for slot, at in m['maps']]) for m in other['materials']],
        bones=list(model['bones']) + [dict(b, parent=b['parent'] + bones if b['parent'] >= 0 else -1) for b in other['bones']],
        meshes=list(model['meshes']) + [dict(mesh, polys=[dict(p, material=p['material'] + worn_) for p in mesh['polys']]) for _, mesh in groups],
        groups=list(model['groups']) + [dict(bone=bone + bones, mesh=meshes + i) for i, (bone, _) in enumerate(groups)])
    return model, list(materials) + list(settings)


def water_of(romfs, area, work):
    """The area's water packs as read_source gives them: a pack no zone names whose model wears Let's Go's water (the water design's W4)."""
    out = []
    for name in source_.area_packs(romfs, area):
        model, materials, texdir = read_source(romfs, dict(pack='%s/%s' % (area, name)), work)
        if any((m['shader'] or '').startswith('FieldWaterShader') for m in model['materials']):
            out.append((model, materials, texdir))
    return out


def lights_ended(model, settings, texdir, ends):
    """`model` with the light it lays flat on the floor cut where the floor ends southward: `ends` {column: edge} in cells of the area's frame.
    What reached past the front wall lay over the dark outside (the Mansion's window light); a column with no floor keeps its light. `model`
    itself where no light reaches that far."""
    def lays_light(index):
        source, said_ = model['materials'][index], settings[index]
        first = next((m['picture'] for m in said_['maps'] if m['slot'] == 'Texture01' and m['picture']), None)
        return ((source['shader'] or '').startswith('FieldObjectShader') and said(said_, 'values').get('BlendMode', 0) == 5 and first
                and is_light_patch(os.path.join(texdir, first + '.png')))
    meshes, groups, changed = list(model['meshes']), [], False
    for group in model['groups']:
        mesh, bone = model['meshes'][group['mesh']], group['bone']
        lit, rest, cols = [], [], None
        for poly in mesh['polys']:
            if poly['faces'] and lays_light(poly['material']):
                cols = cols or gf2glb.decoded(mesh)[1]
                at = [tuple(c / UNITS for c in placed(model['bones'], bone, cols[0][v][:3])) for v in poly['faces']]
                across = range(math.floor(min(p[0] for p in at)), math.ceil(max(p[0] for p in at)))
                south = max(p[2] for p in at)
                if max(p[1] for p in at) < 0.1 and any(south > ends.get(x, south) for x in across):
                    lit.append((poly, across, south))
                    continue
            rest.append(poly)
        if not lit:
            groups.append(group)
            continue
        changed = True
        if rest:
            meshes.append(dict(mesh, polys=rest))
            groups.append(dict(group, mesh=len(meshes) - 1))
        for poly, across, south in lit:
            for x in across:
                cut = cut_to_box(dict(mesh, polys=[poly]), model['bones'], bone, (x, -10000.0, 1, ends.get(x, south) + 10000.0))
                if cut:
                    meshes.append(cut)
                    groups.append(dict(group, mesh=len(meshes) - 1))
    return dict(model, meshes=meshes, groups=groups) if changed else model


def cut_to_box(mesh, bones, bone, box):
    """`mesh` with its triangles cut at `box` (x0, z0, width, height in cells, as part `bone` stands them): what lies inside stays, a
    triangle that crosses a side is cut there, its new corners' attributes between the two they lie between. None when nothing is inside."""
    fmt = '<' + ''.join(gf2glb.FS[a['fmt']][0] * a['count'] for a in mesh['attrs'])
    rows = list(struct.iter_unpack(fmt, memoryview(mesh['data'])[:len(mesh['data']) // struct.calcsize(fmt) * struct.calcsize(fmt)]))
    _, cols = gf2glb.decoded(mesh)
    at = [tuple(c / UNITS for c in placed(bones, bone, p[:3])) for p in cols[0]]
    x0, z0, width, height = box
    sides = ((0, x0, 1), (0, x0 + width, -1), (2, z0, 1), (2, z0 + height, -1))
    made = {}

    def between(i, j, axis, edge):
        key = (min(i, j), max(i, j), axis, edge)
        if key not in made:
            i, j = key[:2]
            t = (edge - at[i][axis]) / (at[j][axis] - at[i][axis])
            values = (u + (v - u) * t for u, v in zip(rows[i], rows[j]))
            made[key] = len(rows)
            rows.append(tuple(v if ch in 'fe' else round(v) for ch, v in zip(fmt[1:], values)))
            at.append(tuple(edge if k == axis else at[i][k] + (at[j][k] - at[i][k]) * t for k in range(3)))
        return made[key]

    polys = []
    for poly in mesh['polys']:
        faces = []
        for t in range(0, len(poly['faces']) - 2, 3):
            shape = list(poly['faces'][t:t + 3])
            for axis, edge, way in sides:
                cut = []
                for i, j in zip(shape, shape[1:] + shape[:1]):
                    here, there = (at[i][axis] - edge) * way, (at[j][axis] - edge) * way
                    if here >= 0:
                        cut.append(i)
                    if (here > 0 > there) or (here < 0 < there):
                        cut.append(between(i, j, axis, edge))
                shape = cut
                if not shape:
                    break
            for i, j in zip(shape[1:], shape[2:]):
                a, b, c = at[shape[0]], at[i], at[j]
                if abs((b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])) > 1e-6:      # flat on the box's side: nothing of it is inside
                    faces += [shape[0], i, j]
        if faces:
            polys.append(dict(poly, faces=faces))
    if not polys:
        return None
    return dict(mesh, polys=polys, data=b''.join(struct.pack(fmt, *row) for row in rows))


def with_water(model, materials, texdir, waters, box, more=()):
    """(model, materials) with what of every triangle of `waters` lies in `box` (x0, z0, width, height in the area's cells; cut_to_box) or in
    one of the boxes `more`: sheet, band and bed as the pack holds them, each with its own materials, bones and pictures (copied beside the
    zone's)."""
    for water, settings, theirs in waters:
        bones, kept = water['bones'], []
        for group in water['groups']:
            for each in (box, *more):
                mesh = cut_to_box(water['meshes'][group['mesh']], bones, group['bone'], each)
                if mesh:
                    kept.append((group['bone'], mesh))
        if kept:
            model, materials = joined(model, materials, texdir, water, settings, theirs, kept)
    return model, materials


def water_boxes(zones, name, margin=skirt.BORDER_REACH):
    """[(x0, z0, width, height)] whose water the zone `name` draws of its area's packs: its own box, then its share of the cells no open-air
    zone of the area covers, `margin` cells round them all, each cell the nearest zone's (owner())."""
    area = lambda z: (z.get('source') or {}).get('pack', '').split('/')[0]
    boxes = {n: (*z['origin'], z['width'], z['height']) for n, z in zones.items()
             if n == name or (area(z) == area(zones[name]) and z.get('kind') in skirt.OUTDOOR and 'width' in z)}
    x0, z0 = min(b[0] for b in boxes.values()) - margin, min(b[1] for b in boxes.values()) - margin
    x1, z1 = max(b[0] + b[2] for b in boxes.values()) + margin, max(b[1] + b[3] for b in boxes.values()) + margin
    covered = {(x, z) for bx, bz, w, h in boxes.values() for x in range(bx, bx + w) for z in range(bz, bz + h)}
    out, open_runs = [], {}      # (x, width) -> [z0, height] of a run that goes on row by row
    for z in range(z0, z1 + 1):
        mine = [x for x in range(x0, x1) if z < z1 and (x, z) not in covered and takes(boxes, name, x + 0.5, z + 0.5)]
        runs = []
        for x in mine:
            if runs and runs[-1][0] + runs[-1][1] == x:
                runs[-1][1] += 1
            else:
                runs.append([x, 1])
        runs = {tuple(r) for r in runs}
        for run in [r for r in open_runs if r not in runs]:
            top, high = open_runs.pop(run)
            out.append((run[0], top, run[1], high))
        for run in runs:
            open_runs.setdefault(run, [z, 0])[1] += 1
    return [boxes[name], *sorted(out, key=lambda b: (b[1], b[0]))]


SPA_DEPTH = 0.08      # a hot spring lies this far over its floor (our choice: the ankles)


def water_source(romfs, work, kind, lakes):
    """(model, settings, pictures' folder) of Let's Go's water of a place of `kind` (a zone's `water_kind`; made_water.FROM)."""
    if kind not in lakes:
        where = made_water.FROM[kind]
        source = where if isinstance(where, dict) else source_.locate(romfs, where)[1]
        lakes[kind] = read_source(romfs, source, work)
    return lakes[kind]


def water_at_hand(romfs, work, zone, lakes):
    """Whether the zone's kind of water can be read and has a sheet: where it cannot, a fall keeps its ground (water_piece says why)."""
    try:
        model = water_source(romfs, work, zone.get('water_kind') if zone.get('water_kind') in made_water.FROM else 'sea', lakes)[0]
    except Exception as e:
        if stopped.not_the_maps(e):
            raise
        return False
    return made_water.worn(model, made_water.SHEET) is not None


def pool_rock(zone, dress, housed):
    """{cell: the height of its top} of a made cave's rock, for water that meets it, else None."""
    if not coursed_cave(zone, dress):
        return None
    surface = made_ground.surface(made_ground.laid(made_water.under_rocks(zone), housed), made_ground.tops_of(dress))
    return {(i // 2, j // 2): h for (i, j), (h, role) in surface.items() if role == 'lid'}


def pool_turns(zone, dress, housed):
    """{cell: (a, b)} of a made cave's rock corners that turn round in water (rule W), for the water's part of them; else None."""
    if not coursed_cave(zone, dress):
        return None
    found = {}
    made_ground.faces(made_ground.laid(made_water.under_rocks(zone), housed), made_ground.tops_of(dress), lambda role: 'cave', found)
    return found


def water_piece(romfs, world, work, zone, cells, lakes, log, lies=None, rock=None, turns=None):
    """(piece, its files) of the sheet and band made for the water cells `cells` of `zone` (made_water), in Let's Go's materials for the zone's
    kind of water, or None where they cannot be had (named in a line: the game keeps its own sheet)."""
    kind = zone.get('water_kind') if zone.get('water_kind') in made_water.FROM else 'sea'
    try:
        model, settings, texdir = water_source(romfs, work, kind, lakes)
        sheet, band = made_water.worn(model, made_water.SHEET), made_water.worn(model, made_water.BAND)
        if sheet is None:
            raise ValueError('its model has no water sheet')
        falling = []
        pools, bank = made_water.shapes(zone, cells, lies, rock, fall=falling, turns=turns)
        if falling and band is None:
            log('world: the fall of %s wears no foam: its water s model has no %s' % (zone.get('zone'), made_water.BAND))
        parts = [(pools, sheet), (bank, band)]
        if falling:      # a fall's own sheet: the zone's, at the current's pace
            named = settings[sheet]['name'] + made_water.FALL_SHEET
            model = dict(model, materials=model['materials'] + [dict(model['materials'][sheet], name=named)])
            settings = settings + [dict(settings[sheet], name=named, rate=made_water.FALL_RATE)]
            parts.append((falling, len(settings) - 1))
        parts = [(corners, at) for corners, at in parts if corners and at is not None]
        shaped, wears = made_water.model_of(parts, (model, settings))
        data, _ = zone_glb(shaped, wears, Pictures(world, texdir), 'piece', {'piece': (0, 0, len(zone['cells'][0]), len(zone['cells']))})
    except Exception as e:
        if stopped.not_the_maps(e):
            raise
        log('world: the water of %s is not made: %s: %s' % (zone.get('zone'), type(e).__name__, e))
        return None
    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
    write(os.path.join(world, uri), data)
    return uri, {uri, *worn(data)}


def moving(romfs, source, glb, log, carried=False):
    """A room's own material animation (the .gfbanm beside its model) as `<zone>.anim.json` beside the zone's model, the file the game already
    plays for a scene (scene_anim.rs): the materials the zone's meshes wear. Returns its path in the world folder, in a list, or an empty list.
    What is not written is named in a line: a clip that moves bones the model does not carry (`carried`: it does, room_motion) or hides parts,
    one that does not decode or does not repeat."""
    side = glb[:-len('.glb')] + '.anim.json'
    if os.path.isfile(side):
        os.remove(side)      # an earlier making's
    if 'room' not in source:
        return []      # the area packs hold no animation of their own
    folder, name = source['room'].split('/')
    anm = os.path.join(romfs, 'bin', 'field', 'model', folder, name + '.gfbanm')
    if not os.path.isfile(anm):
        return []
    try:
        if material_anim.write_sidecar(anm, glb, log) and material_anim.keep_drawn(side, glb, log):
            return ['models/' + os.path.basename(side)]
    except material_anim.MaterialAnimError as e:
        bones = isinstance(e.__cause__, material_anim.NoMaterialTable)
        if not (bones and carried):
            log('world: %s: its animation is not written: %s' % (source['room'], 'it moves bones only, which no made model carries' if bones else e))
    return []


def room_motion(romfs, source):
    """{'loop': the clip} of a room whose own motion file (beside its model) turns or shifts a joint (a fan, a machine's arm), else {}."""
    if 'room' not in source:
        return {}
    path = os.path.join(romfs, 'bin', 'field', 'model', *source['room'].split('/')) + '.gfbanm'
    if not os.path.isfile(path):
        return {}
    with open(path, 'rb') as f:
        data = f.read()
    try:
        motion = gfbanm.load(data)
    except (struct.error, IndexError, ValueError, TypeError, AttributeError):      # not a layout read: moving() names what it does not write
        return {}
    moves = any(len({tuple(v) for _, v in track[kind] or []}) > 1 for track in motion['bones'].values() for kind in ('rot', 'trans'))
    return {'loop': motion} if moves else {}


def read_placed(romfs, work):
    """The placed objects' models (bin/archive/field/buildmodel.gfpak): `get(name)` -> (model, materials) or None, and the folder of their pictures."""
    path = os.path.join(romfs, 'bin', 'archive', 'field', 'buildmodel.gfpak')
    files, keys = gfpak.read(path), gfpak.name_hashes(path)
    out = tempfile.mkdtemp(dir=work)
    for _, d in files:
        if d[:4] == b'BNTX':
            bntx.export(d, out)

    def get(name):
        k = keys.get(gfpak.fnv1a64(name))
        return None if k is None else (gfbmdl.load(files[k][1]), make_materials.settings(files[k][1]))

    return get, out


# an added place's cut tree and boulder (layers/added/make.py MODELS) -> the placed model of the files that is one (dress.json `props`)
KIND_MODELS = {'iaigiri_tree': 'iaigiri_tree01.gfbmdl', 'kairiki_rock': 'kairiki_rock.gfbmdl'}


def shaded_by_mask(data, texdir, black=False, dim=1.0):
    """The .glb `data` with each corner's colour as dark as Let's Go's doorway is there: its `LightMask_uv1` picture, laid by the second
    coordinates, is the light that does not reach (gf2glb.light_mask's rule: bright at the opening, dark inside). Without it the piece's first
    picture alone, pale grey, stood as a slab. `black`: no corner is lit (a gate's mouth: its lit front was a pale box in the gateway). `dim`: how much
    of that light is kept."""
    out, size = bytearray(data), struct.unpack_from('<I', data, 12)[0]
    j, base = json.loads(data[20:20 + size]), 28 + size

    def at(number, n, wide):
        a = j['accessors'][number]
        view = j['bufferViews'][a['bufferView']]
        assert a['componentType'] == 5126, 'numbers that are not floats'
        step = view.get('byteStride') or wide * 4
        return base + view.get('byteOffset', 0) + a.get('byteOffset', 0) + n * step

    for mesh in j['meshes']:
        for part in mesh['primitives']:
            maps = j['materials'][part['material']]['extras']['lg_world']['maps']
            mask = next((m for m in maps if m['slot'].startswith('LightMask')), None)
            if mask is None:
                continue
            with Image.open(os.path.join(texdir, mask['name'] + '.png')) as picture:
                img = picture.convert('L')
            w, h = img.size
            colour, second = part['attributes']['COLOR_0'], part['attributes']['TEXCOORD_1']
            for n in range(j['accessors'][colour]['count']):
                u, v = struct.unpack_from('<2f', out, at(second, n, 2))
                lit = 0.0 if black else dim * (1.0 - img.getpixel((min(int((u % 1.0) * w), w - 1), min(int((v % 1.0) * h), h - 1))) / 255.0)
                start = at(colour, n, 4 if j['accessors'][colour]['type'] == 'VEC4' else 3)
                struct.pack_into('<3f', out, start, *[c * lit for c in struct.unpack_from('<3f', out, start)])
    return bytes(out)


class Pieces:
    """Every placed object's model once, as pieces/<its content>.glb: its own frame, in cells, its pictures in the folder all models share."""

    def __init__(self, romfs, world, work):
        self.romfs, self.world, self.work, self.made, self.source = romfs, world, work, {}, None
        self.wide = {}      # (name, parts): the made model's widest ground extent, in cells
        self.low = {}       # a part's piece: how high its foot is in the room it is cut from
        self.tall = {}      # a part's piece: its height in cells
        self.size = {}      # a part's piece: its (x, z) extents in cells

    def by_rule(self, kind, length=1):
        """A thing of our own making (made_gates.parts), as part() gives one: it hangs at its wall."""
        key = ('by rule', kind) if length == 1 else ('by rule', kind, length)
        if key not in self.made:
            shape, settings, folder = made_ice.own(kind) if kind == 'ice_cracked' else made_gates.own(kind, length)
            data, _ = zone_glb(shape, settings, Pictures(self.world, folder), 'piece', {'piece': (0, 0, 1, 1)})
            shutil.rmtree(folder, ignore_errors=True)
            uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
            write(os.path.join(self.world, uri), data)
            self.made[key] = uri, worn(data), 0, True
        return self.made[key]

    def snowed(self, uri, deep, scale):
        """The snow on the rock piece `uri` (made_gates.Skin, `deep`: a name of SNOW_DEEP) as it stands at `scale`: in the rock's own
        frame, so the rock's own row stands both (BUG-5e1a7c4b)."""
        key = ('snowed', uri, deep, scale)
        if key not in self.made:
            triangles = [t for part in self.triangles(uri) if len(part) for t in part]
            block = made_gates.Skin(triangles, made_gates.SNOW_DEEP[deep], made_gates.SNOW_THICK / scale, made_gates.SNOW_BAND / scale)
            shape, settings, folder = made_gates.own('snow', 1, [('snow', block)])
            data, _ = zone_glb(shape, settings, Pictures(self.world, folder), 'piece', {'piece': (0, 0, 1, 1)})
            shutil.rmtree(folder, ignore_errors=True)
            out = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
            write(os.path.join(self.world, out), data)
            self.made[key] = out, worn(data), 0, True
        return self.made[key]

    def tilted(self, kind, a, b):
        """by_rule()'s `kind`, laid along a face that rises `a` a cell east and `b` a cell south."""
        key = ('tilted', kind, a, b)
        if key not in self.made:
            shape, settings, folder = made_gates.own(kind, 1)
            made_gates.tilt(shape, a, b)
            data, _ = zone_glb(shape, settings, Pictures(self.world, folder), 'piece', {'piece': (0, 0, 1, 1)})
            shutil.rmtree(folder, ignore_errors=True)
            uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
            write(os.path.join(self.world, uri), data)
            self.made[key] = uri, worn(data), 0, True
        return self.made[key]

    def worn_rule(self, kind, zone, material, length=1):
        """A thing of our own shape (made_gates.parts) in the material `material` of the Let's Go zone `zone`, as part() gives one; None where
        the world or the model holds none."""
        key = ('worn by rule', kind, zone, material) + ((length,) if length != 1 else ())
        if key not in self.made:
            self.made[key] = None
            path = os.path.join(self.world, 'zones', zone + '.json')
            source = None
            if os.path.isfile(path):
                with open(path, encoding='utf-8') as f:
                    source = json.load(f).get('source')
            if source:
                model, settings, texdir = read_source(self.romfs, source, self.work)
                index = {m['name']: i for i, m in enumerate(model['materials'])}.get(material, material_of(model, material))      # the whole name, else its beginning
                if index is not None:
                    k = repeat_of(triangles(model, (0, 0)), index)
                    blocks = [(index, b, (0.0, 0.0, k, k)) for _, b in made_gates.parts(kind, length)]
                    # BUG-5e1a7b72: and its corners' tint, which shades Let's Go's cliffs; without it our block stood pale beside them
                    shaped = made_gates.built(kind, blocks, model['textures'], model['materials'], colours=face_colours(model, index) if (model['materials'][index]['shader'] or '').startswith('FieldCliffShader') else None)
                    data, _ = zone_glb(shaped, settings,
                                       Pictures(self.world, texdir), 'piece', {'piece': (0, 0, 1, 1)})
                    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
                    write(os.path.join(self.world, uri), data)
                    self.made[key] = uri, worn(data), 0, True
        return self.made[key]

    def plate(self, zone):
        """One of Let's Go's own switch plates cut from the zone's model (the faces of its `switch` materials that stand together), as part()
        gives one, its foot's height in `low`; None where the world or the model holds none. (BUG-5e1a7ba8: a block of ours in the plate's
        picture showed the whole sheet of it, a flat grey square.)"""
        key = ('plate', zone)
        if key not in self.made:
            self.made[key] = None
            path = os.path.join(self.world, 'zones', zone + '.json')
            source = None
            if os.path.isfile(path):
                with open(path, encoding='utf-8') as f:
                    source = json.load(f).get('source')
            if source:
                model, materials, texdir = read_source(self.romfs, source, self.work)
                own = {i for i, m in enumerate(model['materials']) if m['name'].startswith(plates.PLATE)}
                only = dict(model, meshes=[dict(m, polys=[p for p in m['polys'] if p['material'] in own]) for m in model['meshes']])
                faces, runs = runs_of(only, [g for g in only['groups'] if only['meshes'][g['mesh']]['polys']])
                if runs:
                    middle = lambda run: [sum(p[i] for n in run for p in faces[n][3]) / (3 * len(run)) for i in (0, 2)]
                    at = middle(runs[0])      # the runs within a cell of the first are one plate: its rim and its top
                    cut, (mx, mz), low = alone(only, faces, set().union(*[r for r in runs if max(abs(a - b) for a, b in zip(middle(r), at)) < 0.6]))
                    data, _ = zone_glb(cut, materials, Pictures(self.world, texdir), 'piece', {'piece': (mx, mz, 1, 1)})
                    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
                    write(os.path.join(self.world, uri), data)
                    self.made[key] = uri, worn(data), 0, False
                    self.low[uri] = low
        return self.made[key]

    def added(self, uri):
        """The piece `uri` again with every material's colour added over what lies behind it (the game's `lg.blend` "add")."""
        with open(os.path.join(self.world, uri), 'rb') as f:
            data = f.read()
        size = struct.unpack_from('<I', data, 12)[0]
        j = json.loads(data[20:20 + size])
        for m in j.get('materials', ()):
            m.setdefault('extras', {}).setdefault('lg', {})['blend'] = 'add'
        text = json.dumps(j, separators=(',', ':')).encode()
        text += b' ' * (-len(text) % 4)
        rest = data[20 + size:]
        out = struct.pack('<4sII', b'glTF', 2, 20 + len(text) + len(rest)) + struct.pack('<I4s', len(text), b'JSON') + text + rest
        made = 'pieces/%s.glb' % hashlib.sha256(out).hexdigest()[:24]
        write(os.path.join(self.world, made), out)
        self.low[made] = self.low.get(uri, 0)
        return made

    def way_sheet(self):
        """(uri, pictures, wide, deep in cells) of the floor of the light Let's Go lays at a cave's way out (material `bm_comlight`, Mt.
        Moon's), its height in `low`; None where the world or the model holds none. The faces that climb are a skin on Mt. Moon's own mouth
        rock and are left out: pressed into one cell of a flat floor they stood as torn curls (BUG-5e1a7c4c). `wide` is the floor's at its
        far edge, between the walls' feet at the way itself; the floor is cut there on both sides, for the points Let's Go runs out past it at
        the inner end are the foot of a lit wall, and lay on an open floor as barbs (design cave-light-rocks-2, L5)."""
        key = ('way sheet',)
        if key not in self.made:
            self.made[key] = None
            path = os.path.join(self.world, 'zones', 'r004d0101.json')
            source = None
            if os.path.isfile(path):
                with open(path, encoding='utf-8') as f:
                    source = json.load(f).get('source')
            if source:
                model, materials, texdir = read_source(self.romfs, source, self.work)
                index = next((i for i, m in enumerate(model['materials']) if m['name'].startswith('bm_comlight')), None)
                faces, runs = runs_of(model, model['groups'], index) if index is not None else ([], [])
                flat, rim = set(), []
                if runs:
                    every = set().union(*runs)
                    foot = min(p[1] for n in every for p in faces[n][3])
                    flat = {n for n in every if all(p[1] <= foot + 0.02 for p in faces[n][3])}      # the lowest climber is 0.095 higher
                    corners = [p for n in flat for p in faces[n][3]]
                    rim = [p[0] for p in corners if p[2] >= max(q[2] for q in corners) - 0.2]
                if rim and max(rim) > min(rim):
                    cut, (_, mz), low = alone(model, faces, flat)
                    west, east, mx = min(rim), max(rim), round((min(rim) + max(rim)) / 2, 4)
                    in_cells = lambda bone, point, normal=False: list(point) if normal else [v / UNITS for v in placed(cut['bones'], bone, point)]
                    cut = made_edges.clipped(cut, made_edges.faced(cut, in_cells, ''), (0, 2), ((0, west, True), (0, east, False)))
                    data, _ = zone_glb(cut, materials, Pictures(self.world, texdir), 'piece', {'piece': (mx, mz, 1, 1)})
                    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
                    write(os.path.join(self.world, uri), data)
                    wide, deep = round(max(rim) - min(rim), 4), round(max(p[2] for p in corners) - min(p[2] for p in corners), 4)
                    self.made[key] = uri, worn(data), wide, deep
                    self.low[uri] = low
        return self.made[key]

    def boulder(self, zone, which, skin=None, small=False):
        """One of the boulders of a Let's Go cave zone (`boulders`), as part() gives one; None where the world or the model holds none."""
        key = ('boulders', zone, skin, small)
        if key not in self.made:
            self.made[key] = []
            path = os.path.join(self.world, 'zones', zone + '.json')
            source = None
            if os.path.isfile(path):
                with open(path, encoding='utf-8') as f:
                    source = json.load(f).get('source')
            if source:
                model, materials, texdir = read_source(self.romfs, source, self.work)
                skinned(self.romfs, self.world, self.work, texdir, skin)
                for cut, (mx, mz), low in boulders(model, small):
                    data, _ = zone_glb(cut, materials, Pictures(self.world, texdir), 'piece', {'piece': (mx, mz, 1, 1)})
                    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
                    write(os.path.join(self.world, uri), data)
                    self.made[key].append((uri, worn(data), footprint(cut), False))
                    self.low[uri] = low
        return self.made[key][which % len(self.made[key])] if self.made[key] else None

    def sea_rock(self, zone, material):
        """The donor zone's one whole sea rock (whole_rock) as (path, its pictures, its reach over the water, its foot, its ring), about the
        middle of what shows; None where the world or the model holds none. The ring: (path, pictures, the height of the donor's water) of
        the white foam Let's Go lays about that rock's foot, a piece of the area's own sea model (BUG-5e1a7bd0), or None."""
        key = ('sea rock', zone, material)
        if key not in self.made:
            self.made[key] = None
            path = os.path.join(self.world, 'zones', zone + '.json')
            source = None
            if os.path.isfile(path):
                with open(path, encoding='utf-8') as f:
                    source = json.load(f).get('source')
            if source:
                model, materials, texdir = read_source(self.romfs, source, self.work)
                index = {m['name']: i for i, m in enumerate(model['materials'])}.get(material, material_of(model, material))
                faces, runs = runs_of(model, model['groups'], index) if index is not None else ([], [])
                found = whole_rock(faces, runs)
                if found is not None:
                    cut, _, low = alone(model, faces, runs[found])
                    up = over_water(faces, runs[found])
                    ends = [(min(p[i] for p in up), max(p[i] for p in up)) for i in (0, 2)]
                    data, _ = zone_glb(cut, materials, Pictures(self.world, texdir), 'piece', {'piece': tuple((a + b) / 2 for a, b in ends) + (1, 1)})
                    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
                    write(os.path.join(self.world, uri), data)
                    middle = tuple((a + b) / 2 for a, b in ends) + (1, 1)
                    self.made[key] = uri, worn(data), max(b - a for a, b in ends), low, self._ring(source, up, middle)
        return self.made[key]

    def _ring(self, source, rock, middle):
        """sea_rock's ring for the rock whose corners over the water are `rock`, about the same `middle`; None where the area holds none."""
        area = source.get('pack', '').split('/')[0]
        if not area:
            return None
        try:
            sea, materials, texdir = read_source(self.romfs, dict(pack=area + '/sea_00'), self.work)
        except FileNotFoundError:
            return None
        of = lambda shader: [f for i, m in enumerate(sea['materials']) if (m.get('shader') or '').startswith(shader)
                             for f in runs_of(sea, sea['groups'], i)[0]]
        band, water = ring_round(rock, of(made_water.BAND)), water_at(rock, of(made_water.SHEET))
        if not band or water is None:
            return None
        cut = alone(sea, band, range(len(band)))[0]

        def laid(model):
            data, _ = zone_glb(model, materials, Pictures(self.world, texdir), 'piece', {'piece': middle})
            uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
            write(os.path.join(self.world, uri), data)
            return uri, worn(data)
        uri, used = laid(cut)
        # our rock is drawn small, and its ring with it: the outer row is as wide on the water as Let's Go's rock of that size wears it
        sized, table = {}, ring_widths(sea)
        line, _ = ring_rows(sea, band, range(len(band)))
        if table and line:
            donor = max(max(p[k] for e in line for p in e) - min(p[k] for e in line for p in e) for k in (0, 1))
            wide = max(max(p[i] for p in rock) - min(p[i] for p in rock) for i in (0, 2))
            for side in (1, 2):
                size = side / wide
                sized[side], theirs = laid(widened(cut, band, range(len(band)), strip_of(table, donor * size) / size))
                used = [*used, *(u for u in theirs if u not in used)]
        return (uri, used, water, sized) if sized else (uri, used, water)

    def part(self, zone, word, one=False, run=False):
        """(the piece's path, its pictures, its width in cells, whether it hangs) of the part named `word` of a Let's Go zone's room model,
        about its own middle at the height it has there; None where the world or the model holds none."""
        word = word if isinstance(word, str) else tuple(word)
        key = ('part', zone, word, one, run)
        if key not in self.made:
            self.made[key] = None
            path = os.path.join(self.world, 'zones', zone + '.json')
            source = None
            if os.path.isfile(path):
                with open(path, encoding='utf-8') as f:
                    source = json.load(f).get('source')
            if source:
                model, materials, texdir = read_source(self.romfs, source, self.work)
                cut = made_furniture.part_of(model, word)
                if one:
                    cut = one_thing(cut)
                if isinstance(word, str) and word.startswith('counter'):      # a counter we stand is bare (BUG-5e1a7bd9)
                    cut = made_furniture.counter_as_placed(cut, gf2glb, run)
                self.made[key] = self._stands(cut, materials, texdir)
        return self.made[key]

    def _stands(self, cut, materials, texdir):
        """The piece of a `cut` model about its own middle, as part() gives one; None where it holds nothing."""
        points = [c for _, corners, _ in triangles(cut, (0, 0)) for c in corners]
        if not points:
            return None
        low = [min(p[i] for p in points) for i in range(3)]
        high = [max(p[i] for p in points) for i in range(3)]
        box = ((low[0] + high[0]) / 2, (low[2] + high[2]) / 2, 1, 1)
        data, _ = zone_glb(cut, materials, Pictures(self.world, texdir), 'piece', {'piece': box})
        uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
        write(os.path.join(self.world, uri), data)
        self.low[uri] = low[1]
        self.tall[uri] = high[1] - low[1]
        self.size[uri] = high[0] - low[0], high[2] - low[2]
        return uri, worn(data), footprint(cut), low[1] > 0.5

    def way_ladder(self, donor, down):
        """The ladder of a way down or up: the kind's donor's, else that of a cave that holds one of that kind."""
        return self.ladder(donor, down) or self.ladder(LADDER_DOWN_FROM if down else LADDER_FROM, down)

    def ladder(self, zone, down=False):
        """Let's Go's ladder of a cave's model, as part() gives one: it is a material of the room's one mesh, not a part with a name. `down`: the
        short one Let's Go stands in a hole, else the tall one up a wall. None where the world or the model holds none of that kind."""
        key = ('ladder', zone, down)
        if key not in self.made:
            source = edge_source(self.romfs, self.world, self.work, {'from': zone})
            self.made[key] = None
            if source:
                model, materials, texdir, here = source
                found = made_edges.faced(model, here, LADDER)
                if found:
                    got = self._stands(one_thing(made_edges.only(model, found), tall=not down), materials, texdir)
                    if got and (self.tall[got[0]] <= LADDER_SHORT) == down:
                        self.made[key] = got
                let_go(source)
        return self.made[key]

    def building(self, zone, to, cut=made_buildings.cut):
        """(the piece of the whole building whose door in `zone` leads to `to`, its pictures, what it covers about the door cell
        (made_buildings.cut), its lift above the ground in cells, its door's leaf as (model, offset from the door cell's middle, turn) or None),
        its middle the door cell's middle; None where the world or the model has none."""
        key = ('building', zone, to, cut.__name__)
        if key not in self.made:
            self.made[key] = None
            path = os.path.join(self.world, 'zones', zone + '.json')
            said_ = {}
            if os.path.isfile(path):
                with open(path, encoding='utf-8') as f:
                    said_ = json.load(f)
            door = next((d for d in said_.get('doors', []) if d.get('to') == to and d.get('cells')), None)
            if door and said_.get('source'):
                model, materials, texdir = read_source(self.romfs, said_['source'], self.work)
                (ox, oz), (x, z) = said_['origin'], door['cells'][0]
                ground = said_['heights'][z][x] / UNITS if 'heights' in said_ else 0.0

                def here(bone, point):
                    at = placed(model['bones'], bone, point)
                    return [at[0] / UNITS - ox, at[1] / UNITS, at[2] / UNITS - oz]
                found = cut(model, here, (x, z), ground)
                if found:
                    house, covers = found
                    data, _ = zone_glb(house, materials, Pictures(self.world, texdir), 'piece', {'piece': (ox + x + 0.5, oz + z + 0.5, 1, 1)})
                    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
                    write(os.path.join(self.world, uri), data)
                    leaf = door.get('leaf')
                    if leaf:
                        leaf = leaf['model'], [leaf['at'][0] - x - 0.5, leaf['at'][1] - ground, leaf['at'][2] - z - 0.5], leaf['turn']
                    self.made[key] = uri, worn(data), covers, -ground, leaf
        return self.made[key]

    def triangles(self, uri):
        """The triangles, in cells, of the piece `uri` of this world."""
        return [t for _, t in unseen.parts(os.path.join(self.world, uri))]

    def doorway(self, zone='road002_2', material='doorway01_com', black=False, dim=1.0):
        """(the piece of one of Let's Go's dark doorways, its pictures, the lift that stands its foot on the ground): open to the south as it
        lies; None where the world or the model has none."""
        key = ('doorway', zone, material, black, dim)
        if key not in self.made:
            self.made[key] = None
            path = os.path.join(self.world, 'zones', zone + '.json')
            source = None
            if os.path.isfile(path):
                with open(path, encoding='utf-8') as f:
                    source = json.load(f).get('source')
            if source:
                model, materials, texdir = read_source(self.romfs, source, self.work)
                found = one_piece(model, material)
                if found:
                    cut, (mx, mz), low = found
                    data, _ = zone_glb(cut, materials, Pictures(self.world, texdir), 'piece', {'piece': (mx, mz, 1, 1)})
                    data = shaded_by_mask(data, texdir, black, dim)
                    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
                    write(os.path.join(self.world, uri), data)
                    self.made[key] = uri, worn(data), -low
        return self.made[key]

    def pokemon(self, name):
        """A placed Pokemon as piece() gives one: the model the game's own import makes of it, its pictures inside it, still in its wait (made_helpers);
        None where the files hold no such pack."""
        pack = os.path.join(self.romfs, 'bin', 'archive', 'pokemon', name + '.gfpak')
        if not os.path.isfile(pack):
            return None
        files = gfpak.read(pack)
        clips = import_letsgo_pokemon.clips_for(pack, files=files)
        folder = tempfile.mkdtemp(dir=self.work)
        out = os.path.join(folder, name + '.glb')
        char2glb.convert(pack, out, clips={'Idle': clips['Idle']}, size_rule=import_letsgo_pokemon.drawn_height, texdir=os.path.join(folder, 'pictures'), files=files)      # not there yet: it is made whole
        with open(out, 'rb') as f:
            data = made_helpers.still(f.read())
        shutil.rmtree(folder, ignore_errors=True)
        uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
        write(os.path.join(self.world, uri), data)
        return uri, worn(data), []

    def heal(self):
        """What the healing machine's piece says of the heal, from the piece's own origin in cells: the six places its model names for the balls
        (bones `poke01_posi` to `poke06_posi`), where each of the six cards of `pc_poke`'s own clips ends up before the screen, and the screen's
        slides (screen_tracks)."""
        found = self.source[0]('pc_machine.gfbmdl')
        bones = found[0]['bones'] if found else []
        at = {b['name']: placed(bones, i, (0, 0, 0)) for i, b in enumerate(bones)}
        balls = [[round(c / UNITS, 2) for c in at[n]] for n in ('poke%02d_posi' % k for k in range(1, 7)) if n in at]
        cards = []
        motions = motions_of(self.romfs, 'pc_poke.gfbmdl')
        for k in range(1, 7):
            keys = (motions.get('%02d' % k, {}).get('bones', {}).get('joint%d' % k) or {}).get('trans')
            if keys:
                cards.append([round(c / UNITS, 2) for c in keys[-1][1]])
        return dict(balls=balls, cards=cards, screen=screen_tracks(self.romfs))

    def piece(self, name, parts=None, opens=False):
        """(the piece's path in the world folder, the pictures it names, the pictures it misses), or None when the files hold no model `name`.
        `parts`: the beginnings of the names of the parts taken, all when None. `opens`: with the model's own motion files, where the files hold
        them (a door's leaf, a machine)."""
        name = KIND_MODELS.get(name, name)      # an added place names the kind; the files hold the model under its own name
        key = (name, parts, opens) if parts or opens else name
        if key in self.made:
            return self.made[key]
        if re.fullmatch(r'pm\d{4}_\d\d', name):      # a placed Pokemon (a Center's Chansey)
            self.made[key] = self.pokemon(name)
            return self.made[key]
        if self.source is None:      # read when the first zone places something
            get, texdir = read_placed(self.romfs, self.work)
            self.source = get, Pictures(self.world, texdir)
        get, pictures = self.source
        found = get(name)
        if found is not None and parts:
            model = found[0]
            found = dict(model, groups=[g for g in model['groups'] if model['bones'][g['bone']]['name'].startswith(parts)]), found[1]
        if found is None or not found[0]['groups']:
            self.made[key] = None
            return None
        self.wide[name, parts] = footprint(found[0])
        motion = motions_of(self.romfs, name) if opens else None
        data, missing = zone_glb(*found, pictures, 'piece', {'piece': (0, 0, 1, 1)}, motion=motion, v_from_bottom=True)
        uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
        write(os.path.join(self.world, uri), data)
        self.made[key] = uri, worn(data), missing
        return self.made[key]


def screen_tracks(romfs):
    """The heal's screen: of the healing machine's clip `_s`, the slides of the first pictures across (`Tex01_Translate_U`), as the game plays a
    material's clip (scene_anim.rs): {frames, fps, materials}; None where the files hold no such clip."""
    folder = os.path.join(romfs, 'bin', 'field', 'model', 'anm')
    if not os.path.isdir(folder):
        print('world: no folder bin/field/model/anm in the Let\'s Go files: the healing machine\'s screen slides nothing')
    path = os.path.join(folder, 'pc_machine_s.gfbanm')
    if not os.path.isfile(path):
        return None
    with open(path, 'rb') as f:
        read = material_anim.decode(f.read())
    kept = {m: {t: v for t, v in tracks.items() if re.fullmatch(r'Tex01_Translate_U|EmissionColor|RimColor', t)} for m, tracks in read['materials'].items()}
    # A still material's move is taken from the coordinate (its made offset is minus the file's value): the clip is handed over the same way.
    for tracks in kept.values():
        for name, track in tracks.items():
            if name == 'Tex01_Translate_U':
                track['keys'] = [[k[0], -k[1], *k[2:]] for k in track['keys']]
    return dict(frames=read['frames'], fps=read['fps'], materials={m: t for m, t in kept.items() if t})


WRITE_WAITS = (0, 0.05, 0.1, 0.2, 0.4, 0.8, 1.6, 3.2)      # seconds ahead of each try: about 6 s in all


def write(path, data):
    """`data` at `path`, whole or not at all. Places are made side by side and name pieces and pictures by their content: a file already there
    with these bytes is left alone, and a replace or a read refused because another worker is just replacing it is asked again."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    part = '%s.%d.part' % (path, os.getpid())      # each writer its own
    for n, wait in enumerate(WRITE_WAITS):
        time.sleep(wait)
        try:
            if os.path.isfile(path):
                with open(path, 'rb') as f:
                    if f.read() == data:
                        break
            with open(part, 'wb') as f:
                f.write(data)
            os.replace(part, path)
            return
        except PermissionError:
            if n == len(WRITE_WAITS) - 1:
                raise
    if os.path.exists(part):
        os.remove(part)


def worn(data):
    """The pictures a made model names, as paths in the world folder."""
    n = struct.unpack_from('<I', data, 12)[0]
    return [i['uri'][len('../'):] for i in json.loads(data[20:20 + n]).get('images', []) if 'uri' in i]      # one inside the model is no file


ONE_THING = 0.25      # cells: a part's triangles no farther apart than this over the ground are one thing


def one_thing(model, tall=None):
    """The biggest thing alone of a part cut by name: the word may name two signs across a town, or one mesh every shelf of a room, and cut
    together they were many cells wide and shrunk to a speck. With `tall`, the tallest of them (True) or the lowest (False) goes first.
    The model given is not changed."""
    found = []      # [x0, x1, z0, z1, [(group, poly, face corners)]]
    ys = {}
    for g, group in enumerate(model['groups']):
        mesh = model['meshes'][group['mesh']]
        _, cols = gf2glb.decoded(mesh)
        if 0 not in cols or 3 not in cols:
            continue
        stood_ = stood_all(model['bones'], group['bone'], cols[0])
        at = [(x / UNITS, z / UNITS) for x, _, z in stood_]
        ys[g] = [y / UNITS for _, y, _ in stood_]
        for k, poly in enumerate(mesh['polys']):
            for t in range(0, len(poly['faces']) - 2, 3):
                face = poly['faces'][t:t + 3]
                xs, zs = [at[v][0] for v in face], [at[v][1] for v in face]
                box, faces = [min(xs), max(xs), min(zs), max(zs)], [(g, k, list(face))]
                while True:
                    near = [o for o in found if o[0] - ONE_THING <= box[1] and box[0] - ONE_THING <= o[1]
                            and o[2] - ONE_THING <= box[3] and box[2] - ONE_THING <= o[3]]
                    if not near:
                        break
                    for o in near:
                        found.remove(o)
                        box = [min(box[0], o[0]), max(box[1], o[1]), min(box[2], o[2]), max(box[3], o[3])]
                        faces = o[4] + faces
                found.append(box + [faces])
    if len(found) < 2:
        return model
    kept = {}
    def high(o):
        every = [ys[g][v] for g, _, face in o[4] for v in face]
        return round(max(every) - min(every), 1)
    for g, k, face in max(found, key=lambda o: (0 if tall is None else high(o) if tall else -high(o), len(o[4])))[4]:
        kept.setdefault(g, {}).setdefault(k, []).extend(face)
    meshes, groups = list(model['meshes']), []
    for g, polys in sorted(kept.items()):
        mesh = model['meshes'][model['groups'][g]['mesh']]
        groups.append(dict(model['groups'][g], mesh=len(meshes)))
        meshes.append(dict(mesh, polys=[dict(p, faces=polys[k]) for k, p in enumerate(mesh['polys']) if k in polys]))
    return dict(model, meshes=meshes, groups=groups)


# A thing FireRed has in a cell and Let's Go lacks there (R15, the layers' keys): ONE RULE. It is made of Let's Go's own: its model of that
# thing when it has one (THINGS: the model, and which of its parts), stood on the middle of the cell's floor, its own size unless that is wider
# than the cell, then shrunk evenly to fit; when it has none (the stand), built by rule in the material of what stands beside it (stand.py).
THINGS = {'door': ('town008_door03.gfbmdl', None)}                       # a door one cell wide (`doors_made`), its back to the wall north
# FireRed's computer (`pc`, and every one a room's furniture lacks) is the PC Let's Go's Centers wore before, whole and at its own size: its
# monitor on its low desk, two parts of one room (owner 12-24: "Why wasn't the previous pc in pkmn centers used?"; D-1288). Never shrunk to the
# cell (the Center's healing machine, shrunk to a quarter, was a thin frame at the floor with no screen).
COMPUTER_ROOM = 'r025r0101'
COMPUTER = 'pc01_1|bm_desk02_1'


UNDER_COMPUTER = 'under the computer'
THEIRS = "let's go's own"      # a row's word: a thing of Let's Go's stands there (a statue); shut, nothing drawn over it
QUIZ_DESK_ROW = 'quiz desk'      # two cells side by side: Let's Go's own quiz desk, low (D-1876, Cinnabar's machines)
QUIZ_DESK = 'Respondents_seat/seat|Respondents_seat/mount_seat'      # its parts no higher than made_gates.DESK_TOP
BEHIND_ROCKS = 'water behind the rocks'      # layers/added/make.py's word: shut, nothing drawn


def beside_free(model, zone, x, z, floor):
    """(left, right): from where to where along x the cell's row is free at a desk's height: a shut cell beside, and whatever the room draws
    into it (the Center's counter reaches past its own cells)."""
    rows = zone.get('cells') or []
    wall = lambda c: z < len(rows) and 0 <= c < len(rows[z]) and rows[z][c] in '# '
    shut = lambda c: wall(c) and not wall(x)      # (a PC in the back wall's own row stands in the wall like its neighbours)
    left, right = x if shut(x - 1) else x - 2, x + 1 if shut(x + 1) else x + 3
    for corners in furniture_faces(model, zone['origin']) if model else ():
        xs, ys, zs = zip(*corners)
        if max(ys) < floor + 0.2 or min(ys) > floor + 1.4 or max(zs) < z + 0.15 or min(zs) > z + 0.85:
            continue
        if min(xs) < x + 0.5:
            left = max(left, min(max(xs), x + 0.5))
        if max(xs) > x + 0.5:
            right = min(right, max(min(xs), x + 0.5))
    return left, right


def computer(pieces, x, z, floor, turn=0, beside=None, rows=()):
    """(the pieces of a computer on the cell's floor, their files), or None where Let's Go's room is not at hand. `beside`: beside_free()'s;
    a desk that would stand in something is moved off it by as much as it takes (it is wider than one cell); with no room for it, off the left.
    A desk turned to face east or west (`turn` 90 or 270) runs along z: it keeps its column (it is shallower than a cell) and takes the
    shut cell of `rows` south of its own, else the one north of it, else it is centred (BUG-5e1a7bd8: Silph 7F's stood in a sofa)."""
    stood = pieces.part(COMPUTER_ROOM, COMPUTER)
    if not stood:
        return None
    left, right = beside if beside and turn % 180 == 0 else (x - 2, x + 3)
    half = stood[2] / 2
    if turn % 180:
        shut = lambda c: 0 <= c < len(rows) and x < len(rows[c]) and rows[c][x] in '# '
        at = [x + 0.5, z + half if shut(z + 1) else z + 1 - half if shut(z - 1) else z + 0.5]
    else:
        at = [max(left + half, min(x + half, right - half)), z + 0.5]      # its west edge on the cell's: over this cell and the next
    return [dict(model=stood[0], at=[round(at[0], 2), round(floor, 4), round(at[1], 2)], turn=turn, scale=[1, 1, 1])], {stood[0], *stood[1]}


SIGN = 0x87      # FireRed's behaviour of a sign that is read (made_furniture.FROM: its board)


def things_in(world, zone, cell):
    """Where layers/<zone>.json draws FireRed's things (`shown`) within `cell`."""
    path = os.path.join(world, 'layers', str(zone) + '.json')
    if not (world and os.path.isfile(path)):
        return []
    with open(path, encoding='utf-8') as f:
        layer = json.load(f)
    return [at for each in [layer] + layer.get('also', []) for at in each.get('shown', {}).values() if (int(at[0]), int(at[2])) == cell]


def asked_of(world, zone):
    """[(what, cell)] that layers/<zone>.json asks to be made: `stands` (cells), `doors_made` ({cell, to, event}), `pc` ({cell, from}
    or null), `gates`, and of the zone's every place (`also`) its `acts`, `blocked` ({cell, what}), `grass` (cells) and `land` (cells of water to be made ground) rows."""
    path = os.path.join(world, 'layers', zone + '.json')
    if not os.path.isfile(path):
        return []
    with open(path, encoding='utf-8') as f:
        layer = json.load(f)
    pc = [('pc', layer['pc']['cell'])] if layer.get('pc') else []
    pc += [('healer', layer['healer'])] if layer.get('healer') else []
    doors = [('door', d['cell']) for d in layer.get('doors_made', []) if d.get('mark', True)]
    gates = [('gate', g) for g in layer.get('gates', [])]
    answers = [('act', a) for each in [layer] + layer.get('also', []) for a in each.get('acts', [])]
    shut = [b for each in [layer] + layer.get('also', []) for b in each.get('blocked', [])]
    # A shut cell where FireRed's sign stands is that sign's (Vermilion's gym sign stood as a full fir): Pallet's signboard, nothing else.
    signs = {tuple(cell) for name, cell in layer.get('cells', {}).items() if name.startswith('sign')}
    boards = {tuple(b['cell']) for b in shut if tuple(b['cell']) in signs and b['what'] not in (QUIZ_DESK_ROW, THEIRS)}      # (a sign a thing of its own shows)
    answers += [('act', dict(cell=list(cell), behavior=SIGN)) for cell in sorted(boards)]
    shut = [b for b in shut if tuple(b['cell']) not in boards]
    lain = [('stand:' + b['piece'] if b.get('piece') else 'stand', b['cell']) for b in shut if b['what'] == LIES_ON]      # the table a thing lies on
    shut = [('blocked', b) for b in shut if b['what'] != LIES_ON]
    grass = [('grass', c) for each in [layer] + layer.get('also', []) for c in each.get('grass', [])]
    grass += [('land', c) for each in [layer] + layer.get('also', []) for c in each.get('land', [])]
    ledges = [('ledge', r) for r in layer.get('ledges', [])]
    moved = [('moved', r) for each in [layer] + layer.get('also', []) for r in each.get('moved', [])]
    return grass + [('stand', c) for c in layer.get('stands', [])] + doors + pc + gates + answers + lain + shut + ledges + moved


def moved_parts(model, rows):
    """`model` (a room of Let's Go's) with the parts each `moved` row names moved by its whole cells ({"part": [names], "by": [dx, dz]}):
    a part of the room's own that stands where FireRed does not have it. A name the room has not, or a part hung under a turned or scaled
    one (its move would not be the room's), stops the maker by name. The model given is not changed."""
    if not rows:
        return model
    bones = list(model['bones'])
    named = {b['name']: i for i, b in enumerate(bones)}
    for row in rows:
        for name in row['part']:
            i = named.get(name)
            up = bones[i]['parent'] if i is not None else -1
            while 0 <= up and not any(bones[up]['rot']) and tuple(bones[up]['scale']) == (1, 1, 1):
                up = bones[up]['parent']
            if i is None or up >= 0:
                raise ValueError('the room has no part %s that can be moved' % name)
            x, y, z = bones[i]['trans']
            bones[i] = dict(bones[i], trans=(x + row['by'][0] * UNITS, y, z + row['by'][1] * UNITS))
    return dict(model, bones=bones)


# FireRed's way hopped -> (the zone's own ledge mark, the hop's behaviour: its lip and turn are a hop's)
LEDGE_WAYS = {'south': ('v', 0x3B), 'north': ('^', 0x3A), 'east': ('>', 0x38), 'west': ('<', 0x39)}


def flat_ledges(zone, made):
    """The `ledges` rows a place Let's Go lacks asks for itself: FireRed's ledge with no lower ground beyond it (under trees no walk above it
    was raised: SIX ISLAND's between the Center and the Mart, BUG-5e1a7c73) wears the lip a hop wears, else nothing was drawn there. `made`: the
    rows the layers ask already."""
    if zone.get('source') or zone.get('kind') not in ('town', 'route', 'cave'):
        return []
    ways = {mark: way for way, (mark, _) in LEDGE_WAYS.items()}
    held = {tuple(r['cell']) for r in made}
    return [dict(cell=[x, z], way=ways[c]) for z, row in enumerate(zone.get('cells', [])) for x, c in enumerate(row)
            if c in ways and (x, z) not in held and not steps_down(zone, (x, z), HOPS[LEDGE_WAYS[ways[c]][1]][0])]


def switch_piece(pieces, zone):
    """FireRed's switch in the floor: Let's Go's own plate where the zone has one, ours where it has none; a place Let's Go lacks draws the
    round mark FireRed does (BUG-5e1a7c76)."""
    if not zone.get('source') and zone.get('floor'):      # its floor is FireRed's own, painted by us
        return pieces.by_rule('round_mark')
    return pieces.plate(zone['zone']) or pieces.by_rule('floor_switch')


def ledged(zone, asked):
    """The zone's rows with a made ledge marked on each `ledges` row of its layer whose ground is flat (a step of Let's Go's own is its
    ledge already, and a cell that is not plain ground is left as it is)."""
    rows = [list(row) for row in zone.get('cells', ())]
    for what, row in asked:
        if what != 'ledge':
            continue
        x, z = row['cell']
        mark, behavior = LEDGE_WAYS[row['way']]
        if 0 <= z < len(rows) and 0 <= x < len(rows[z]) and rows[z][x] == '.' and not steps_down(zone, (x, z), HOPS[behavior][0]):
            rows[z][x] = mark
    return [''.join(row) for row in rows]


# Let's Go's own gates built into an area's model (the hideout's, the Mansion's, Silph's shutters, the League's gate): their floor strips are floor.
BUILT_GATE = re.compile(r'^(?!.*(floor|shadow)).*(shutter|^gate\d)')


def built_gates(model, origin):
    """(the model without Let's Go's own gates, [(a model of one gate alone, the zone cells it shuts)]). A gate built into the area's model
    could not be hidden, so each is a piece; triangles that touch or nearly touch are one gate. The model given is not changed."""
    ox, oz = origin
    found = []      # [x0, x1, z0, z1, {(mesh, poly): [face corners]}]
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        names = [model['materials'][p['material']]['name'] for p in mesh['polys']]
        if not any(BUILT_GATE.search(n) for n in names):
            continue
        _, cols = gf2glb.decoded(mesh)
        for k, poly in enumerate(mesh['polys']):
            if not BUILT_GATE.search(names[k]):
                continue
            for t in range(0, len(poly['faces']) - 2, 3):
                face = poly['faces'][t:t + 3]
                at = [placed(model['bones'], group['bone'], cols[0][v][:3]) for v in face]
                box = [min(p[0] for p in at) / UNITS - ox, max(p[0] for p in at) / UNITS - ox, min(p[2] for p in at) / UNITS - oz, max(p[2] for p in at) / UNITS - oz]
                faces = {(group['mesh'], k): list(face)}
                for o in [o for o in found if o[0] - 0.3 <= box[1] and box[0] - 0.3 <= o[1] and o[2] - 0.3 <= box[3] and box[2] - 0.3 <= o[3]]:
                    found.remove(o)
                    box = [min(box[0], o[0]), max(box[1], o[1]), min(box[2], o[2]), max(box[3], o[3])]
                    for key, corners in o[4].items():
                        faces[key] = corners + faces.get(key, [])
                found.append(box + [faces])

    def only(keep):
        meshes = [dict(mesh, polys=[dict(p, faces=keep(i, k, p)) for k, p in enumerate(mesh['polys']) if keep(i, k, p)]) for i, mesh in enumerate(model['meshes'])]
        return dict(model, meshes=meshes)

    def cells(box):
        x0, x1, z0, z1 = box[:4]
        span = lambda a, b: range(math.floor(a + 0.05), math.floor(b - 0.05) + 1) if b - a > 0.1 else [math.floor((a + b) / 2)]
        return [[x, z] for z in span(z0, z1) for x in span(x0, x1)]

    rest = only(lambda i, k, p: None if BUILT_GATE.search(model['materials'][p['material']]['name']) else p['faces'])
    gates = [(only(lambda i, k, p, f=faces: f.get((i, k))), cells(box)) for *box, faces in sorted(found, key=lambda o: (o[2], o[0]))]
    return rest, gates


def block_from(cells, start):
    """The blocked cells ('#') joined to `start`, or nothing where it is not blocked."""
    shut = lambda c: 0 <= c[1] < len(cells) and 0 <= c[0] < len(cells[c[1]]) and cells[c[1]][c[0]] == '#'
    found, todo = set(), [start] if shut(start) else []
    while todo:
        c = todo.pop()
        if c not in found:
            found.add(c)
            todo += [(c[0] + dx, c[1] + dz) for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)) if shut((c[0] + dx, c[1] + dz))]
    return found


def free_place(cells, covers, want, taken, from_z=None):
    """((x, z) of the door cell of a building of Let's Go's full size, the cells under it, how many of them are walked): the place near the
    cells `want` with no walked cell under it (water and blocked cells are free), then none `taken`, then the most of `want`; `from_z`: no cell
    under it is north of that row. A building is never shrunk under Let's Go's own to fit."""
    walked = lambda c: 0 <= c[1] < len(cells) and 0 <= c[0] < len(cells[c[1]]) and cells[c[1]][c[0]] not in '# ~'
    mx, mz = (sum(c[i] for c in want) / len(want) for i in (0, 1))
    wide, deep = int(covers[2] - covers[0]) + 1, int(covers[3] - covers[1]) + 1
    best = None
    for x in (n / 2 for n in range(2 * (int(mx) - wide), 2 * (int(mx) + wide) + 1)):      # half cells: it needs no cell of its own
        for z in (n / 2 for n in range(2 * (int(mz) - deep), 2 * (int(mz) + deep) + 5)):
            under = made_buildings.covered((x, z), covers)
            if not under or from_z is not None and min(c[1] for c in under) < from_z:
                continue
            score = (sum(map(walked, under)), len(under & taken), -len(under & want),
                     abs(x + (covers[0] + covers[2]) / 2 - 0.5 - mx) + abs(z + (covers[1] + covers[3]) / 2 - 0.5 - mz))
            if best is None or score < best[0]:
                best = score, (x, z), under
    return best[1], best[2], best[0][0]


FERRY_LEAST = 0.6      # the ferry house is never drawn smaller than this of Let's Go's own (SIZES' least)
FERRY_SINK = 3.2       # and stands this far under the water (cells at its full size): its roof alone above, FireRed's roof over the sea,
                       # low enough that it covers no more than the shins of who walks the pier north of it (32 degrees down)
WAYS = dict(north=(0, -1), south=(0, 1), west=(-1, 0), east=(1, 0))      # the way an arrow door is walked through


def stair_beyond(zone, x, z):
    """Whether the zone's floor at cell (x, z) is a stair lying there."""
    floor = zone.get('floor') or ()
    return 0 <= z < len(floor) and 0 <= x < len(floor[z]) and zone.get('floor_kinds', {}).get(floor[z][x]) == 'stairs'


def kept_open(zone, blind):
    """`blind` (the shut cells nobody sees, to be walled) without a way out between trees and without a stair lying past a way out: nothing
    stands there (BUG-5e1a7bc4, BUG-5e1a7bc7)."""
    open_ = way_cleared(zone) | made_ground.shut_flights(zone) | made_ground.shut_sand(zone)
    return [c for c in blind if tuple(c) not in open_]


def behind_houses(world, name, zone, rows):
    """The walked cells of `zone` to close behind the houses among its placed pieces `rows` (behind.py): those no camera box can
    show RED on (D-2074; viewed_over_houses gives the others theirs)."""
    houses = [unseen.stood(t, row) for row in rows if row.get('house') and not row.get('turn')
              for _, t in unseen.parts(os.path.join(world, row['model']))]
    if not houses or zone.get('kind') not in ('town', 'route'):
        return set()
    heights = zone.get('heights')
    walked = {(x, z) for z, row in enumerate(zone.get('cells', ())) for x, c in enumerate(row) if c == '.'}
    with open(DRESS, encoding='utf-8') as f:
        pitch = json.load(f)['views']['open'][0]
    hid = behind.hidden(houses, walked, lambda x, z: heights[z][x] / 100 if heights else 0.0, pitch)
    hid -= sightline.reached([tri for part in houses for tri in part], sorted(hid), heights)
    return behind_closed(world, name, zone, hid)


def behind_closed(world, name, zone, hid):
    """Those of the cells `hid` that FireRed can do without and whose shutting cuts no way (behind.closed, on what the layers ask walked)."""
    path = os.path.join(world, 'layers', name + '.json')
    layers = []
    if os.path.isfile(path):
        with open(path, encoding='utf-8') as f:
            layer = json.load(f)
        layers = [layer] + layer.get('also', [])
    people = {tuple(c) for layer in layers for k, c in layer.get('cells', {}).items() if k.startswith('npc:')}
    return behind.closed(zone['cells'], set(hid), behind.needed(zone, layers), people)


# Inside Let's Go's cave gate, cells about its middle as it stands: (its middle across, the width, the height, from how far in, to how near)
GATE_MOUTH = (-0.5, 1.74, 1.76, -2.3, -1.25)
GATE_EAST = -GATE_MOUTH[0]      # cells, at size 1: what puts the gate's mouth on its door cell (BUG-5e1a7bc5)
# Of the light Let's Go lays in its doorway (0.81 at the mouth, none at the back), what a gate's dark keeps: its picture is pale grey and
# undimmed stood as a pale slab (BUG-5e1a7c50); this much of it is shade, falling to black (BUG-5e1a7c82).
GATE_SHADE = 0.15
DARK_TALL, DARK_DEEP = 1.8, 1.02      # cells: Let's Go's dark doorway, one wide
def dark_on_the_way(zone, door):
    """Whether FireRed draws a warp of a cave as a black opening in the wall behind it: a way up (`face` north) on plain cave floor with a
    shut cell north of it (BUG-5e1a7c5c: Icefall Cave (10,21), Lost Cave's rooms, the summit path's; a ladder or a pit is no such way)."""
    x, z = door['cells'][0]
    floor = zone.get('floor')
    return bool(door.get('face') == 'north' and floor and z > 0 and zone.get('floor_kinds', {}).get(floor[z][x]) == 'cave' and zone['cells'][z - 1][x] == '#')


def cave_ways(zone, pieces, log=print):
    """(no rows, no files, the rock cells laid as floor) of a cave room's ways out up, west and east (BUG-5e1a7c11, BUG-5e1a7c82): each is a
    round gap in the wall going dark and nothing else (design cave-way-out-anew). The zone's `notches` [x, z of the gap's cell, dx, dz into
    the rock, the door's id, its height, x, z of the door's cell] tell made_ground and way_darks: a way up's gap is its door cell, a side
    way's the rock cell beyond it, laid as floor at the door's height in its floor (`gate_floors`) while the walk keeps it shut. A south
    way, which the camera looks away from, takes Let's Go's light on its floor (way_sheets)."""
    notches, taken = [], set()
    for door in zone.get('doors', []):
        way, cells = door.get('dir'), door.get('cells')
        if not cells:
            continue
        if way is None and dark_on_the_way(zone, door):
            (x, z), dx, dz = cells[0], 0, -1
            notches.append([x, z, dx, dz, door['id'], zone['heights'][z][x] if zone.get('heights') else 0, x, z])
        if way not in ('west', 'east'):
            continue
        dx, dz = WAYS[way]
        if all(stair_beyond(zone, x + dx, z + dz) for x, z in cells):
            continue      # FireRed's stair runs on there
        for x, z in cells:
            u, v = x + dx, z + dz
            height = zone['heights'][z][x] if zone.get('heights') else 0
            notches.append([u, v, dx, dz, door['id'], height, x, z])
            if 0 <= v < len(zone['cells']) and 0 <= u < len(zone['cells'][v]) and zone['cells'][v][u] == '#':
                taken.add((u, v))
                under = [u, v, height, zone['floor'][z][x] if zone.get('floor') else ' ']
                if under not in zone.setdefault('gate_floors', []):
                    zone['gate_floors'].append(under)
    if notches:
        zone['notches'] = notches
    return [], set(), taken


NOTCH_LIFT = 0.01      # cells: how far off a face the black skin of a way out lies


def cut_off(polygon, side):
    """The part of `polygon` [(x, y, z, ...)] where `side(point)` is not under 0; a corner made on the cut is read along its edge."""
    out = []
    for n, p in enumerate(polygon):
        q = polygon[(n + 1) % len(polygon)]
        a, b = side(p), side(q)
        if a >= 0:
            out.append(p)
        if (a < 0) != (b < 0):
            out.append(tuple(i + (j - i) * a / (a - b) for i, j in zip(p, q)))
    return out


def way_darks(zone, tops, triangles):
    """[(the door's id, [triangles of corners (x, y, z, alpha) in cells])] of the dark of each way out of `zone` (laid; its `notches`): a
    black copy of every face of the made ground's `triangles` in the gap's cell widened a cell on its three rock sides and below the rock
    beside it, lifted off the face, clear at the gap's open edge and full a cell in (design cave-way-out-anew, W5). Past half a cell
    beyond the gap's sides it fades out, gone where the copy ends; a corner two faces share is lifted once, by one normal for both, so
    they do not part."""
    half = made_ground.surface(zone, tops) if zone.get('notches') else {}
    faces, turned, at = [], {}, lambda p: tuple(round(v, 4) for v in p)
    for triangle in triangles if zone.get('notches') else ():
        corners = [tuple(float(v) for v in p) for p in triangle]
        u, v = [corners[1][i] - corners[0][i] for i in range(3)], [corners[2][i] - corners[0][i] for i in range(3)]
        normal = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        length = math.sqrt(sum(n * n for n in normal))
        if length < 1e-9:
            continue
        normal = tuple(n / length for n in normal)
        faces.append((corners, normal))
        for p in corners:      # one say a direction: a level quad is two triangles looking one way
            turned.setdefault(at(p), {})[tuple(round(n, 2) for n in normal)] = normal

    def lifted(p, own):
        total = [sum(n[i] for n in turned[at(p)].values()) for i in range(3)]
        length = math.sqrt(sum(t * t for t in total))
        by = [t / length for t in total] if length > 1e-6 else own
        return tuple(p[i] + NOTCH_LIFT * by[i] for i in range(3))
    faces = [[lifted(p, normal) for p in corners] for corners, normal in faces]
    out = []
    for notch in zone.get('notches', ()):
        x, z, dx, dz, way = notch[:5]
        high = made_ground.notch_top(zone, half, notch)
        if high is None:
            continue
        into = lambda p: (p[0] - x - 0.5) * dx + (p[2] - z - 0.5) * dz + 0.5
        across = lambda p: (p[2] - z - 0.5) * dx - (p[0] - x - 0.5) * dz
        cuts = (into, lambda p: 2.0 - into(p), lambda p: 1.5 - across(p), lambda p: 1.5 + across(p), lambda p: high - 0.001 - p[1])
        # (the alpha bends at a cell in and half a cell beyond a side: the faces are cut there)
        bands = [(lambda p: 1.0 - into(p),), (lambda p: into(p) - 1.0,)]
        lanes = [(lambda p: -1.0 - across(p),), (lambda p: across(p) + 1.0, lambda p: 1.0 - across(p)), (lambda p: across(p) - 1.0,)]
        shade = lambda p: min(max(into(p), 0.0), 1.0) * min(max((1.5 - abs(across(p))) / 0.5, 0.0), 1.0)
        skin = []
        for corners in faces:
            for band in bands:
                for lane in lanes:
                    part = corners
                    for side in (*cuts, *band, *lane):
                        part = cut_off(part, side)
                    laid = [(*p[:3], shade(p)) for p in part]
                    skin += [(laid[0], laid[n], laid[n + 1]) for n in range(1, len(laid) - 1)]
        out.append((way, skin))
    return out


def dark_pieces(world, zone, dress, under, rows, pieces):
    """(rows, files): way_darks() over the ground the dress rows `rows` draw, one piece a way."""
    if not zone.get('notches'):
        return [], set()
    tops = made_ground.tops_of(dress)
    out, files = [], set()
    for way, skin in way_darks(made_ground.laid(made_water.under_rocks(zone), under), tops, drawn_ground(rows, pieces)):
        if not skin:
            continue
        model, settings, folder = made_gates.dark_skin(skin)
        row, theirs = made_piece(world, model, (model, settings, Pictures(world, folder)), zone)
        shutil.rmtree(folder, ignore_errors=True)
        out.append(dict(row, way=way))
        files |= theirs
    return out, files


def way_lights(zone):
    """[[x, z, 'way_light']]: the wall cell south of each cell of a cave's south way, where FireRed draws its spot of light."""
    cells, walls, out = zone.get('cells') or (), zone.get('walls'), []
    if zone.get('kind') != 'cave':
        return out
    for door in zone.get('doors', []):
        if door.get('dir') != 'south':
            continue
        for x, z in door.get('cells', ()):
            if stair_beyond(zone, x, z + 1) or not (z + 1 < len(cells) and cells[z + 1][x] == '#') or walls and walls[z + 1][x] == ' ':
                continue
            out.append([x, z + 1, 'way_light'])
    return out


def way_sheets(zone, pieces, log=print):
    """(rows, files): Let's Go's own light of a way out, lying on the floor of each south way of a cave (BUG-5e1a7c4c): one sheet as wide as
    the way, its soft edge a cell north of the way's own cells, running on south past the floor's edge as Let's Go's does."""
    runs = []
    for x, z, _ in sorted(way_lights(zone), key=lambda c: (c[1], c[0])):
        if runs and runs[-1][-1] == (x - 1, z):
            runs[-1].append((x, z))
        else:
            runs.append([(x, z)])
    made = pieces.way_sheet() if runs else None
    if not made:
        if runs:
            log('world: %s: no light lies at its way out: Let\'s Go\'s sheet is not in the world' % zone['zone'])
        return [], set()
    uri, used, wide, deep = made
    rows, models = [], set()
    for run in runs:
        x, z = run[0]      # the wall's cell; the way's own is north of it
        floor = zone['heights'][z - 1][x] / UNITS if zone.get('heights') else 0.0
        # FireRed's worn earth (made_gates 'worn_patch', x+0.4..x+2.6 by z+0.45..z+2.05 at 0.012 above the floor) is seen through the light
        worn = any(px + 0.4 < x + len(run) and px + 2.6 > x and pz + 2.05 > z - 2 and pz + 0.45 < z - 2 + deep
                   for px, pz in zone.get('worn_patches', ()))
        model = pieces.added(uri) if worn else uri
        models.add(model)
        rows.append(dict(model=model, at=[x + len(run) / 2, round(floor - pieces.low.get(model, 0) + (0.02 if worn else 0.01), 4),
                                          round(z - 2 + deep / 2, 4)], turn=0, scale=[round(len(run) / wide, 4), 1, 1]))
    return rows, {*models, *used}


def buildings(zone, zones, pieces, log=print, warps=(), shuts=None, rock_ways=None):
    """(the piece rows of the added town's or route's buildings, their files, the cells they cover): one for each door that leads into a room,
    of the kind the room is (made_buildings.kind_of, dress.json's `buildings`). `warps`: the cells of FireRed's warps (the layers'); one in a
    roof group that has no door in the zone's file (the Rocket Warehouse's, shut until the passwords) is where that building's door stands.
    `shuts`: {cell: the `opens` of the layers' gate on it}; a cave's way FireRed draws as rock (the zone's `shut_ways`) shows its gate only
    then (the row's `shown_when`); `rock_ways` (a list) takes each such way as (door, its gate's `opens`, the cells under its gate) for the
    ground of the two states (grounds_of)."""
    rows, files, cells = [], set(), set()
    if zone.get('kind') == 'cave':
        return cave_ways(zone, pieces, log)
    if zone.get('kind') not in ('town', 'route'):
        return rows, files, cells
    with open(DRESS, encoding='utf-8') as f:
        said = json.load(f)
    table, pitch = said.get('buildings', {}), said['views']['open'][0]
    heights = zone.get('heights')
    # the doors of this place's buildings: no house south of one may hide it from play's camera
    entries = {door['id']: tuple(door['cells'][0]) for door in zone.get('doors', []) if door.get('cells') and door.get('dir') in (None, 'north') and
               (made_buildings.kind_of(door.get('to', ''), zones.get(door.get('to'))) or zones.get(door.get('to'), {}).get('kind') == 'cave')}

    def hides(uri, row, own=None):
        """The doors, but `own`, that the piece `uri` stood as `row` hides."""
        others = {c for name, c in entries.items() if name != own}
        if not others or 'house_low' not in table:
            return set()
        return behind.hidden([unseen.stood(t, row) for t in pieces.triangles(uri)], others,
                             lambda x, z: heights[z][x] / UNITS if heights else 0.0, pitch)

    def low_house(uri, row, own=None):
        """Let's Go's one-storey house where `uri` stood as `row` is a house that hides a door, else None."""
        hidden = hides(uri, row, own)
        return pieces.building(table['house_low']['from'], table['house_low']['door']) if hidden else None

    def still(uri, row, own=None):
        for x, z in sorted(hides(uri, row, own)):
            log('world: %s: the one-storey house still hides the door at %d, %d: that place wants a design' % (zone['zone'], x, z))

    for door in zone.get('doors', []):
        dest = zones.get(door.get('to'))
        kind = door.get('dir') in (None, 'north') and door.get('cells') and made_buildings.kind_of(door.get('to', ''), dest)
        # FireRed's cave door has no arrow (an arrow warp is a way through: nothing stands there)
        cave = door.get('dir') is None and door.get('cells') and dest and dest.get('kind') == 'cave'
        kind = 'cave' if cave else kind
        x, z = door['cells'][0] if door.get('cells') else (0, 0)
        foot, ends = set(), set()
        # a harbour is walked into going south: its hall (FireRed's red roof over the water) fills the blocked cells below the door
        if door.get('dir') == 'south' and door.get('to', '').endswith('_harbor') and door.get('cells'):
            foot, ends = hall_cells(zone.get('cells', []), x, z)
            if foot:
                kind = 'ferry'
        front = next((f for f in zone.get('fronts', ()) if f[:2] == [x, z]), None) if cave else None
        if front:      # FireRed builds it of brick: no gatehouse
            theirs, used, posted = temple_front(zone, door, front[3], pieces)
            rows += theirs
            files |= used
            cells |= posted
            continue
        if cave and [x, z, 'door'] in zone.get('shut_ways', ()):      # a door of its own in FireRed's mound: no gatehouse in either state
            theirs, used, posted = mound_door(zone, door, pieces)
            rows += theirs
            files |= used
            cells |= posted
            continue
        if not kind or kind not in table:
            continue
        found = pieces.building(table[kind]['from'], table[kind]['door'], *([made_buildings.gate] if cave else []))
        if not found:
            log('world: %s: no %s is cut from %s: the door %s stands in the trees' % (zone['zone'], kind, table[kind]['from'], door['id']))
            continue
        uri, pictures, covers, lift, leaf = found
        if foot:      # FireRed's ferry house: a low house as wide as its cells, turned so its front is at FireRed's door north of it
            row = [c[0] for c in foot | ends]
            size = max(FERRY_LEAST, min(1, round((max(row) + 1 - min(row)) / (covers[2] - covers[0]), 4)))
            at_x = (min(row) + max(row) + 1) / 2 + size * ((covers[0] + covers[2]) / 2 - 0.5)
            south = {j['to']: j['offset'][1] for j in zone.get('joins', []) if j['side'] == 'south'}      # in the hall's other map, rows count from there
            rows_of = {v + south.get(name, 0) for name, block in hall_block(zones, zone, door).items() for _, v in block}
            deep = round(len(rows_of) / (covers[3] - covers[1]), 4)      # both ways FireRed's cells: its depth too
            at_z = z + 1 + deep * (covers[3] - 0.5)
            # on the water, not at the pier's height: the cells under it are water (sunk)
            height = heights[max(c[1] for c in foot)][x] / UNITS if heights else 0.0
            # two cells round, as rocks and the pier's end cells can lie between the hall and the water (One Island)
            sea = [heights[v][u] for a, b in foot for u, v in ((a + i, b + j) for i in range(-2, 3) for j in range(0, 3))
                   if 0 <= v < len(zone.get('cells', [])) and 0 <= u < len(zone['cells'][v]) and zone['cells'][v][u] == '~'] if heights else []
            height = min(sea) / UNITS if sea else height
            rows.append(dict(model=uri, at=[round(at_x, 4), round(height + (lift - FERRY_SINK) * size, 4), round(at_z, 4)], turn=180, scale=[size, size, deep], house=door['id']))
            files |= {uri, *pictures}
            cells |= foot      # (FireRed's roof there is this house: no second one for it)
            continue
        height = heights[z][x] / UNITS if heights else 0.0
        ways = {tuple(c) for other in zone.get('doors', []) if other is not door for c in other.get('cells', [])}

        mound = made_ground.mound_of(zone, (x, z)) if cave else None

        def stood_at(covers, lift, leaf, uri):
            sizes = made_buildings.SIZES
            if mound:      # a rock column of the mound stays at each side of the gate's cells
                low, high = min(c[0] for c in mound), max(c[0] for c in mound)
                sizes = [s for s in sizes if (covers[2] - covers[0]) * s <= high - low - 1] or sizes[-1:]
            size, south = made_buildings.fit(zone.get('cells', []), (x, z), covers, leaf[1][2] if leaf else -0.5, cells | ways, sizes)
            return size, south, dict(model=uri, at=[x + 0.5, round(height + lift * size, 4), round(z + 0.5 + south, 4)], turn=0, scale=[size, size, size], house=door['id'])
        size, south, row = stood_at(covers, lift, leaf, uri)
        shut = cave and [x, z, 'rock'] in zone.get('shut_ways', ())
        when = (shuts or {}).get((x, z)) if shut else None
        if shut and not when:
            log('world: %s: the way at %d, %d is drawn as rock and has no gate in the layers: the cave gate stands open' % (zone.get('zone'), x, z))
        own = len(rows)
        low = kind == 'house' and low_house(uri, row, door['id'])
        if low:      # the same plot and door cell, a storey less
            uri, pictures, covers, lift, leaf = low
            size, south, row = stood_at(covers, lift, leaf, uri)
        # Let's Go's gate has its mouth half a cell west of its door cell, FireRed's hole is on it: the gate and its dark move east
        east = GATE_EAST * size if cave else 0
        row['at'][0] = round(row['at'][0] + east, 4)
        rows.append(row)
        files |= {uri, *pictures}
        stands = made_buildings.covered((x + east, z + south), [v * size for v in covers])
        # the floor under it lies at its door's height, in the door's ground (made_ground.gate_floored: only its shut cells): FireRed's rock
        # north of a tower's base lies at 0 in the file and was a pit beside the floor (BUG-5e1a7bc1)
        letter = zone['floor'][z][x] if zone.get('floor') else ' '
        under_it = [[a, b, zone['heights'][z][x] if zone.get('heights') else None, letter] for a, b in sorted(stands)]
        if not cave:
            zone.setdefault('gate_floors', []).extend(under_it)
            zone.setdefault('lot_rock', []).extend(made_buildings.bare_by_rock(zone, stands))
        if cave:
            # its back stands in the rock, as Let's Go's gate stands in its cliff: only its front two rows are free of it
            stands = {c for c in stands if c[1] >= z - 1}
            zone.setdefault('mouths', []).append([x, z])      # the rock behind and beside it stands as tall (made_ground)
            zone.setdefault('mounds', []).append(sorted(mound) if mound else None)
            way = {c for c in stands if abs(c[0] - x) <= 1.5 * size}      # its floor is as wide as Let's Go cuts it: the way through
            zone.setdefault('gate_legs', []).extend(sorted([a, b, zone['heights'][z][x] if zone.get('heights') else 0] for a, b in stands - way))
            zone.setdefault('gate_floors', []).extend([c for c in under_it if (c[0], c[1]) in way])
            middle, wide, high, far, near = GATE_MOUTH
            read = getattr(pieces, 'triangles', None)
            found = made_buildings.passage(read(uri), (middle, high / 2, (far + near) / 2)) if read else None
            if found is None:
                log('world: %s: the gate at %s says no way through of its own: the hand figures stand' % (zone.get('zone'), door['id']))
                found = (middle - wide / 2, middle + wide / 2, high, far, near)
            x0, x1, tall, back, arch = found
            at_x, at_z = row['at'][0], row['at'][2]
            zone.setdefault('mouth_boxes', []).append([round(v, 4) for v in (at_x + size * x0, at_x + size * x1, height, height + size * tall, at_z + size * back, at_z + size * arch)])
            zone.setdefault('mouth_darks', []).append(round(at_z + size * far, 4))      # how far in the eye sees: our dark's back
            zone.setdefault('mouth_bodies', []).append([round(at_x + size * (covers[0] - 0.5), 4), round(at_x + size * (covers[2] - 0.5), 4), round(at_z + size * (covers[1] - 0.5), 4),
                                                        round(at_z + size * arch, 4), size, x, z])      # the rock rises round it (made_ground)
            dark = pieces.doorway(dim=GATE_SHADE)
            if dark:      # inside it Let's Go's dark from the arch in, at a cave mouth's shade: floor, walls and roof, where lawn and the rock's foot showed
                rows.append(dict(model=dark[0], at=[round(x + 0.5 + middle * size + east, 4), round(height + (dark[2] * high / DARK_TALL + 0.02) * size, 4), round(z + 0.5 + south + (far + near) / 2 * size, 4)],
                                 turn=0, scale=[round(wide * size, 4), round(high / DARK_TALL * size, 4), round((near - far) / DARK_DEEP * size, 4)], way=door['id']))
                files |= {dark[0], *dark[1]}
        cells |= stands
        made = leaf and pieces.piece(leaf[0], opens=True)
        if made:
            at = [round(x + 0.5 + leaf[1][0] * size + east, 4), round(height + leaf[1][1] * size, 4), round(z + 0.5 + south + leaf[1][2] * size, 4)]
            rows.append(dict(model=made[0], at=at, turn=leaf[2], scale=[size, size, size], door=door['id']))
            files |= {made[0], *made[1]}
        if when:
            rows[own:] = [dict(r, shown_when=when) for r in rows[own:]]
            if rock_ways is not None:
                rock_ways.append(((x, z), when, set(stands)))
    # a way through nothing else stands at (an arrow door): Let's Go's dark doorway beyond each of its cells, open to the cell
    housed = {row.get('house') for row in rows}
    for door in zone.get('doors', []):
        if door.get('dir') not in WAYS or door['id'] in housed or not door.get('cells'):
            continue
        if zone.get('kind') in ('town', 'route') and zones.get(door.get('to'), {}).get('kind') in ('town', 'route'):
            continue      # a path out into the next place: no wall stands round a doorway there, and from behind it is a white slab
        if door['dir'] == 'south':
            continue      # it opens north: the camera, which looks north, would see only that slab, in front of the player
        found = pieces.doorway()
        if not found:
            log('world: %s: no doorway is cut: the way through %s stands bare' % (zone['zone'], door['id']))
            continue
        uri, pictures, lift = found
        dx, dz = WAYS[door['dir']]
        if all(stair_beyond(zone, x + dx, z + dz) for x, z in door['cells']):
            continue      # FireRed's stair runs on there (BUG-5e1a7bc7): a doorway would stand upright across it
        turn = next(t for side, t in made_edges.SIDES if side == (-dx, -dz))
        for x, z in door['cells']:
            height = heights[z][x] / UNITS if heights else 0.0
            rows.append(dict(model=uri, at=[x + 0.5 + dx, round(height + lift, 4), z + 0.5 + dz], turn=turn, scale=[1, 1, 1], way=door['id']))
        files |= {uri, *pictures}
    # FireRed's roof and house-wall cells no door's building covers are a building too, one with no door: scenery
    walls = zone.get('walls') or []
    roof = {(x, z) for z, row in enumerate(walls) for x, c in enumerate(row) if c == 'h'}
    while roof:
        group, todo = set(), [min(roof)]
        while todo:
            c = todo.pop()
            if c in roof:
                roof.discard(c)
                group.add(c)
                todo += [(c[0] + dx, c[1] + dz) for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))]
        xs, zs = sorted(c[0] for c in group), sorted(c[1] for c in group)
        wide, deep = xs[-1] - xs[0] + 1, zs[-1] - zs[0] + 1
        if group & cells or wide < 2:      # a door's building holds it, or it is too narrow for one: dressed() hedges what stays bare
            continue
        kind = 'hall' if wide >= 5 else 'house'
        found = kind in table and pieces.building(table[kind]['from'], table[kind]['door'])
        if not found:
            continue
        uri, pictures, covers, lift, leaf = found
        way = next((c for c in map(tuple, warps) if c in group and leaf), None)
        if kind == 'house':
            if way:
                size, south = made_buildings.fit(zone.get('cells', []), way, covers, leaf[1][2], cells)
                at = [way[0] + 0.5, round((heights[way[1]][way[0]] / UNITS if heights else 0.0) + lift * size, 4), round(way[1] + 0.5 + south, 4)]
            else:
                (at_x, at_z), _, _ = free_place(zone.get('cells', []), covers, group, cells)
                size, at = 1, [at_x + 0.5, round((heights[zs[-1]][xs[0]] / UNITS if heights else 0.0) + lift, 4), at_z + 0.5]
            low = low_house(uri, dict(at=at, scale=[size, size, size]))
            if low:
                uri, pictures, covers, lift, leaf = low
                way = way if leaf else None
        if way:
            size, south = made_buildings.fit(zone.get('cells', []), way, covers, leaf[1][2], cells)
            height = heights[way[1]][way[0]] / UNITS if heights else 0.0
            rows.append(dict(model=uri, at=[way[0] + 0.5, round(height + lift * size, 4), round(way[1] + 0.5 + south, 4)], turn=0, scale=[size, size, size]))
            files |= {uri, *pictures}
            cells |= made_buildings.covered((way[0], way[1] + south), [v * size for v in covers])
            made = pieces.piece(leaf[0], opens=True)
            if made:
                at = [round(way[0] + 0.5 + leaf[1][0] * size, 4), round(height + leaf[1][1] * size, 4), round(way[1] + 0.5 + south + leaf[1][2] * size, 4)]
                rows.append(dict(model=made[0], at=at, turn=leaf[2], scale=[size, size, size]))
                files |= {made[0], *made[1]}
            continue
        (at_x, at_z), under, on_walked = free_place(zone.get('cells', []), covers, group, cells)
        if on_walked:      # no free ground for it: dressed() hedges FireRed's cells
            continue
        height = heights[zs[-1]][xs[0]] / UNITS if heights else 0.0
        rows.append(dict(model=uri, at=[at_x + 0.5, round(height + lift, 4), at_z + 0.5], turn=0, scale=[1, 1, 1]))
        files |= {uri, *pictures}
        cells |= under
    small = 'house_low' in table and entries and pieces.building(table['house_low']['from'], table['house_low']['door'])
    for row in rows:
        if small and row['model'] == small[0]:
            still(row['model'], row, row.get('house'))
    return rows, files, cells


def boards_on_fronts(zone, asked):
    """The building cells ('h' in the zone's walls) where a sign's board is stood: no hedge grows on them (BUG-5e1a7c73)."""
    walls = zone.get('walls') or []
    signs = [a for what, a in asked if what == 'act' and a['behavior'] in made_furniture.SIGNS]
    return {(x, z) for (x, z), _ in made_furniture.lacking(signs, zone) if z < len(walls) and x < len(walls[z]) and walls[z][x] == 'h'}


def busy_of(world, zone):
    """The cells of an added place where FireRed's own things are: every event layers/<zone>.json lays, and what it asks to stand."""
    path = os.path.join(world, 'layers', zone + '.json')
    if not os.path.isfile(path):
        return set()
    with open(path, encoding='utf-8') as f:
        cells = json.load(f).get('cells', {})
    return {tuple(c) for c in cells.values()} | {tuple(c) for what, c in asked_of(world, zone) if what.split(':')[0] == 'stand'}


QUAY = 1.22      # a wall block (1.2 high) sunk this far stands under the floor tile's underside

PROUD, PROUD_CORNER = 0.15, 0.1      # cells a cave's cut (straight, corner) stands in front of the made slope behind it
RAISE, TALL = 1.25, 2.0      # a face that would draw a cut longer than RAISE takes its raised one (made_edges.raised), TALL cells high
FITS = (0.75, 2.0)      # a cliff length is stretched no further than this to reach a side's height; else the made face shows


def foot_sink(side, cut, wet):
    """Cells a cliff length of height `cut` stands under the low side of a face `side` high: over water far enough that its grass fringe (0.17
    of the cut), stretched with it, lies under the sea's sheet, 0.12 under the ground."""
    return (0.12 + 0.17 * side / cut) / (1 - 0.17 / cut) if wet else FOOT_SINK


OPEN = ('town', 'route')      # the zone kinds whose made sides are Let's Go's courses (made_ground.banded)
WALL_OUT, WALL_TALL = made_ground.WALL_OUT, 1.0      # cells: how far out from its cell's line a side in water stands, and how high the wall's cut is
STAIR_X = {'left': 0.5, 'middle': 0.5, 'right': 0.5, 'narrow_left': 0.25, 'narrow_right': 0.75}      # where each cut's middle lies over its cell
# the donor's stair is 0.93 of a cell deep, and its treads' back corners lie up to 0.025 under a straight slope: filled to the cell, and proud
# of the slope the made ground lays under it, whose lawn else showed through as green stripes
STAIR_DEEP, STAIR_PROUD, STAIR_HIGH = 1.0753, 0.035, 0.5      # cells the donor's stair climbs


def cliff_cuts(romfs, world, work, asked):
    """(dress['stairs'], files) cut from Let's Go's own stair as dress.json `cliffs` names it."""
    want = asked.get('stair')
    from_ = want and edge_source(romfs, world, work, {k: want[k] for k in ('from', 'skin') if k in want})
    stairs, files = {}, set()

    def kept(found):
        uri, theirs, own = edge_model(world, from_, found)
        files.update(theirs)
        return uri, round(own, 4)
    if from_:
        model, placed_at = from_[0], from_[3]
        faces = made_edges.faced(model, placed_at, want['material'])
        if faces:
            points = [p for f in faces for p in f[6]]
            x0, x1 = min(p[0] for p in points), max(p[0] for p in points)
            level, mz = min(p[1] for p in points), (min(p[2] for p in points) + max(p[2] for p in points)) / 2
            middle = (x0 + x1) / 2
            # the source is two cells wide with a cheek past each side, which is left out: a stair is as wide as its flight
            over = (x1 - x0 - 2) / 2
            for part, (a, b) in (('left', (x0 + over, middle)), ('right', (middle, x1 - over)), ('middle', (middle - 0.5, middle + 0.5)),
                                 ('narrow_left', (x0 + over, x0 + over + 0.5)), ('narrow_right', (x1 - over - 0.5, x1 - over))):
                piece = made_edges.clipped(model, faces, (0, 2), ((0, a, True), (0, b, False)))
                stairs[part] = kept((piece, ((a + b) / 2, level, mz)))
        let_go(from_)
    return stairs, files


# the heights of the rows of Let's Go's courses over their foot, cells: the whole course, the half course and the wall in water
CLIFF_ROWS = {'whole': (0.0, 0.17, 0.39, 0.63, 0.88, 1.0), 'half': (0.0, 0.17, 0.35, 0.48), 'wall': (0.0, 0.15, 1.0),
              'cave': (0.0, 0.37, 0.90, 1.0)}      # a cave's course: its foot, the seam of its two bands, where the rim starts, the crest


def cliff_profiles(romfs, world, work, asked):
    """(the wear of the made ground's banded sides, {row: its parts}) from dress.json `cliffs` `rows`: of each row the profiles of the whole
    course, the half course and the wall, each read from one cut of its donor. Wear as ground_wear(): [(donor, {'course_<row>' | 'bank_<row>':
    (None, profiles, 1.0)})]."""
    sources, donors, rows = {}, {}, {}
    for row, parts in asked.get('rows', {}).items():
        for part, want in parts.items():
            name = want['from']
            if name not in sources:
                sources[name] = edge_source(romfs, world, work, {'from': name})
            if not sources[name]:
                continue
            model, settings, texdir, placed_at = sources[name]
            high = want.get('high', 0.5 if part == 'half' else 1.0)
            heights = CLIFF_ROWS[part] if part != 'wall' or high == 1.0 else (0.0, 0.15 * high, high)
            got = made_edges.profile(model, placed_at, want['material'], high, heights, part == 'wall')
            material = got and material_of(model, want['material'])
            if material is None:
                continue
            donors.setdefault(name, (dict(textures=model['textures'], materials=model['materials']), settings, Pictures(world, texdir)))
            rows.setdefault(row, {})[part] = dict(got, material=material, donor=name)
    wear = {}      # donor's name -> {role: its wear}
    for row, parts in rows.items():
        courses = {part: p for part, p in parts.items() if part != 'wall'}
        if courses:
            name = next(iter(courses.values()))['donor']
            wear.setdefault(name, {})['course_' + row] = None, {part: p for part, p in courses.items() if p['donor'] == name}, 1.0
        if 'wall' in parts:
            wear.setdefault(parts['wall']['donor'], {})['bank_' + row] = None, dict(wall=parts['wall']), 1.0
    for source in sources.values():
        let_go(source)
    return [(donors[name], roles) for name, roles in wear.items()], {row: sorted(parts) for row, parts in rows.items()}


def top_gain(want, floor, top):
    """What a cave's top picture's tones are taken times, so that its mean over the floor picture's mean is `want`, FireRed's ratio for the
    place (dress.json `cave_top_ratio`, BUG-5e1a7c4c). `floor`, `top`: the two pictures' mean colours; a black top is left as it is."""
    dark = sum(top)
    return want * sum(floor) / dark if dark else 1


GROUNDS = ('GroundTex01', 'GroundTex02')      # the two pictures a ground or a cliff's top mixes


def ground_mean(found):
    """The mean colour of the ground pictures of the dress's row `found` ((donor, how it is worn)); None where it has none."""
    (_, settings, pictures), worn = found
    colours = []
    for m in settings[worn[0]].get('maps', ()):
        path = m.get('picture') and os.path.join(pictures.texdir, m['picture'] + '.png')
        if m['slot'] in GROUNDS and path and os.path.isfile(path):
            with Image.open(path) as picture:
                colours.append(picture.convert('RGB').resize((1, 1), Image.BOX).getpixel((0, 0)))
    return [sum(c) / len(colours) for c in zip(*colours)] if colours else None


def lit_tops(zone, chosen, half):
    """`chosen` with a cave's tops ('rock') wearing a copy of their material whose ground pictures are taken times top_gain: over the floor
    most of the place wears they stand as FireRed's do (dress.json `cave_top_ratio`, BUG-5e1a7c4c). The donor's own pictures stay."""
    with open(DRESS, encoding='utf-8') as f:
        want = json.load(f)['cave_top_ratio'].get(zone.get('zone'))
    if not want or 'rock' not in chosen:
        return chosen
    floors = collections.Counter(role for _, role in half.values() if role != 'rock' and wear_of(chosen, role))
    if not floors:
        return chosen
    under, top = ground_mean(wear_of(chosen, floors.most_common(1)[0][0])), ground_mean(chosen['rock'])
    if not under or not top:
        return chosen
    gain = top_gain(want, under, top)
    (donor, settings, pictures), (number, *how) = chosen['rock']
    textures, materials, told = donor['textures'], donor['materials'], settings
    again = number
    for slot in GROUNDS:
        picture = next((m.get('picture') for m in told[again].get('maps', ()) if m['slot'] == slot), None)
        path = picture and os.path.join(pictures.texdir, picture + '.png')
        if not path or not os.path.isfile(path):
            continue
        name = '%s_tops%d' % (picture, round(gain * 100))
        with Image.open(path) as theirs:
            theirs.convert('RGBA').point([min(255, round(v * gain)) for _ in range(3) for v in range(256)] + list(range(256))).save(
                os.path.join(pictures.texdir, name + '.png'))
        textures, materials, told, again = made_gates.repictured(textures, materials, told, again, name, '_tops', (slot,))
    return dict(chosen, rock=((dict(textures=textures, materials=materials), told, pictures), (again, *how)))


def cliff_row(role, zone, sets):
    """Which row of dress.json `cliffs` a side wears: by the ground on top of it, then by the place, then FireRed's tileset (`cliff_sets`)."""
    if role == 'sand':
        return 'sand'
    if role == 'rock':
        return 'bare'
    return sets.get(zone.get('zone')) or sets.get(zone.get('tileset')) or 'grass'


def stair_pieces(zone, cuts):
    """Let's Go's stone stair (`cuts`: {'left' | 'middle' | 'right' | 'narrow_left' | 'narrow_right': (path, lift)}) on each cell of a flight,
    on the slope the made ground lays there, its width cut to the flight's: never squeezed. A shut flight past a way out is one of them."""
    flights = made_ground.flights(zone)
    every = set(flights)
    out = []
    for (x, z) in sorted(every, key=lambda f: (f[1], f[0])):
        west, east = (x - 1, z) in every, (x + 1, z) in every
        worn_ = ['middle'] if west and east else ['left'] if east else ['right'] if west else ['narrow_left', 'narrow_right']
        for part in worn_:
            uri, lift = cuts[part]
            middle, rise = flights[x, z]
            high = max(abs(rise) / STAIR_HIGH, 1)      # a climb of a whole cell in one: the stair as high as it
            out.append(dict(model=uri, at=[round(x + STAIR_X[part], 4), round(middle - abs(rise) / 2 + STAIR_PROUD + lift * high, 4), z + 0.5],
                            turn=0 if rise >= 0 else 180, scale=[1, round(high, 4), STAIR_DEEP], dress=True))
    return out


def rock_on_sides(zone, dress, edge, letter, letters, under):
    """The rows of an edge's lengths on the upright sides of the made ground whose high cell is its letter (`letters` {cell: letter})."""
    laid = made_ground.laid(zone, under)
    past = made_ground.carried(laid)      # a cave's rock past its grid

    def ours(s):
        x, z = s['cell']
        inside = 0 <= z < len(laid['cells']) and 0 <= x < len(laid['cells'][z])
        if not (inside or (x, z) in past) or s['low_role'] == 'out' or (inside and laid['cells'][z][x] != '#'):
            return False
        own = letters.get((x, z)) if inside and zone['cells'][z][x] == '#' else 'r'
        return own == letter and ('faces' not in edge or s['turn'] in edge['faces'])
    heights = edge.get('heights', {})
    every = edge.get('lengths') or {edge['length']: [(edge['model'], edge.get('lift', 0))]}

    def stretched(uri, foot, high, wet):
        cut = heights.get(uri, edge['top'])
        low = foot + made_ground.BED if wet else foot      # a face in water drops to the bed; the cut stands on the water's own height
        sink = foot_sink(high - low, cut, wet)
        return low - sink, (high - TOP_UNDER - low + sink) / cut

    def fits(cuts, foot, high, wet):
        cuts = [edge['raised'][cut[0]] if cut[0] in edge.get('raised', ()) and stretched(cut[0], foot, high, wet)[1] > RAISE else cut for cut in cuts]
        return [(uri, lift) for uri, lift in cuts if FITS[0] - 1e-6 <= stretched(uri, foot, high, wet)[1] <= FITS[1] + 1e-6]
    # a side that leans (a cave's) takes its piece on the back line: moved into the rock, away from the way it faces
    into = {0: (0, -1), 90: (-1, 0), 180: (0, 1), 270: (1, 0)}
    # PROUD in front of it: on the back line itself the cut's face lay in the made slope and only its bulges showed
    back = lambda s: s['lean'] and s['lean'] - PROUD
    sides = [dict(s, line=round(s['line'] + sum(into[s['turn']]) * back(s), 4), edge=s['line'], lean=back(s)) for s in made_ground.sides(laid, made_ground.tops_of(dress)) if ours(s)]
    lengths = lambda foot, high, wet: [n for n, cuts in every.items() if fits(cuts, foot, high, wet)]
    out = []
    inside = edge.get('inside') or {}
    turned, whole = bool(edge.get('corner')), bool(edge.get('boxed'))      # a cave's rock: no corner that does not fit, nothing squeezed
    if turned and whole:
        turned = lambda foot, high, wet: bool(fits([edge['corner']], foot, high, wet))
    for (x, z), turn, scale, which, foot, high, wet, ends in made_edges.on_sides(sides, lengths, turned, bool(inside), whole=whole):
        cuts = fits([edge['corner']] if which == 'corner' else every[which], foot, high, wet)
        west, east = ends if turn in (0, 270) else ends[::-1]      # the piece's own ends
        if (west or east) and which == 1:
            cuts = fits(inside.get('both' if west and east else 'west' if west else 'east') or [], foot, high, wet) or cuts
        if not cuts:
            continue
        uri, lift = cuts[(int(x * 2) * 7 + int(z * 2) * 3 + turn // 90) % len(cuts)]
        if which == 'corner':      # it stands on its cell's middle and leans from the cell's edges already: only proud of the made slope
            outs = [into[s['turn']] for s in sides if s['cell'] == (int(x // 1), int(z // 1)) and s['high'] == high and s['lean']]
            x, z = (round(v - PROUD_CORNER * max((d[n] for d in outs), key=abs, default=0), 4) for n, v in enumerate((x, z)))
        base, up = stretched(uri, foot, high, wet)
        out.append(dict(model=uri, at=[x, round(base + lift * up, 4), z], turn=turn, scale=[scale, round(up, 4), 1], dress='wall'))
    return out


def lone_trees(timber):
    """[(cells, x, z)] of the lone groups of tree cells that are one tree of FireRed's (BUG-5e1a7c48: Birth Island's seven cells stood four
    firs): joined by their sides, at most three columns and three rows, not a whole two-by-two or two-by-three (those are tree_blocks' and
    tree_feet's). At least two rows deep, as FireRed's picture is; the fir stands at the middle of its columns, on the north edge of its south row."""
    out, left = [], set(timber)
    for start in sorted(left, key=lambda c: (c[1], c[0])):
        if start not in left:
            continue
        group, ahead = {start}, [start]
        left.discard(start)
        while ahead:
            x, z = ahead.pop()
            for c in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if c in left:
                    left.discard(c)
                    group.add(c)
                    ahead.append(c)
        xs, zs = sorted({x for x, _ in group}), sorted({z for _, z in group})
        wide, deep = xs[-1] - xs[0] + 1, zs[-1] - zs[0] + 1
        if deep < 2 or wide > 3 or deep > 3 or (wide == 2 and len(group) == wide * deep):      # a line one deep is not FireRed's two-cell-high picture
            continue
        out.append((frozenset(group), (xs[0] + xs[-1] + 1) / 2, float(zs[-1])))
    return out


def tree_blocks(timber):
    """The north-west cells of the two-by-two blocks that part a wood's cells, taken row by row: FireRed's tree is two cells by two, and stands once."""
    blocks, left = [], set(timber)
    for x, z in sorted(left, key=lambda c: (c[1], c[0])):
        four = {(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)}
        if four <= left:
            blocks.append((x, z))
            left -= four
    return blocks


MOUTH = 2.0 / 1.5      # a fir beside a way's dark is this much larger: two cells wide on its two-by-two block (the others are 1.5)
STUB = 0.125      # cells of trunk a wood's fir shows under its lowest bough, the rest of its foot under the ground (BUG-5e1a7c00)


def way_walked(zone):
    """{(x, z)}: the walked cells of every way out between trees: the door's cells and the open rows straight back from them, three in all."""
    cells, out = zone.get('cells') or (), set()
    for d, _, _ in way_runs(zone):
        dx, dz = WAY[d['dir']]
        for k in range(3):
            row = [(x - dx * k, z - dz * k) for x, z in d['cells']]
            if not all(0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] not in '#~ ' for x, z in row):
                break
            out.update(row)
    return out


def hides(rows, profile, pitch, cell, floors):
    """The trees of `rows` with a part between play's camera (south of them, `pitch` degrees down) and someone on `cell`. `profile`: [(height
    over its foot, radius)] of the tree at scale 1; `floors(x, z)`: the floor's height."""
    cx, cz = cell[0] + 0.5, cell[1] + 0.5
    widest, slope = max(r for _, r in profile), math.tan(math.radians(pitch))
    out = []
    for row in rows:
        (ax, _, az), size = row['at'], row['scale'][0]
        d = az - cz
        if d > 0 and abs(ax - cx) < widest * size + 0.3 and any(floors(int(ax), int(az)) + y * size > floors(*cell) + (d - r * size) * slope + 1e-6 for y, r in profile):
            out.append(row)
    return out


CROWNS_APART = 0.25      # cells: Let's Go's own closed woods stand nine trees in ten within 0.10 to 0.24 of a neighbour


def crown_gaps(rows, seen):
    """For each tree of `rows`, the lawn to its nearest other: their distance less the two seen half-widths (`seen` of the piece, times
    each tree's scale)."""
    at = [(r['at'][0], r['at'][2], r['scale'][0] * seen) for r in rows]
    return [min(math.hypot(x - a, z - b) - wide - other for j, (a, b, other) in enumerate(at) if j != i)
            for i, (x, z, wide) in enumerate(at) if len(at) > 1]


def covered(rows, profile, pitch, point, floors):
    """Whether a tree of `rows` shows over the ground `point` (x, z) to play's camera: at `pitch` degrees down a part at height y shows over
    the ground y / tan(pitch) north of the tree's foot, so a crown's edge on the plan says nothing of what is seen (BUG-5e1a7bc4). `profile`
    and `floors` as hides() takes them; the lines are taken as parallel."""
    px, pz = point
    ground, slope = floors(int(px), int(pz)), math.tan(math.radians(pitch))
    for row in rows:
        (ax, _, az), size = row['at'], row['scale'][0]
        foot = floors(int(ax), int(az))
        for (y0, r0), (y1, r1) in zip(profile, profile[1:]):
            for k in range(9):
                y, r = y0 + (y1 - y0) * k / 8, r0 + (r1 - r0) * k / 8
                if math.hypot(px - ax, pz - (az - (foot + y * size - ground) / slope)) <= r * size:
                    return True
    return False


WAY_LEAST = 0.3      # a tree that would fall under this share of its size is not stood at all


def tree_feet(timber, blocks):
    """The blocks with one more row of wood under them and none under that: FireRed's tree is drawn three tiles high (crown, middle, base), so
    that row is its base, no tree of its own."""
    parted = {(x + i, z + k) for x, z in blocks for i in (0, 1) for k in (0, 1)}
    row = lambda x, z: {(x, z), (x + 1, z)}
    return {(x, z) for x, z in blocks if row(x, z + 2) <= set(timber) - parted and not row(x, z + 3) & set(timber)}


FLOWER_SIZE = 2.4      # Let's Go's patch is 0.37 of a cell, FireRed's bush fills its cell


def coursed_cave(zone, dress):
    """Whether this is a cave whose made slope wears its own rock's course (design 12-25, step 2): it stands no cuts of that rock."""
    return zone.get('kind') == 'cave' and any('course_cave' in wear for _, wear in dress.get('ground') or ())


WAY = dict(north=(0, -1), south=(0, 1), east=(1, 0), west=(-1, 0))
PLANTS = 'tb'      # the walls' letters that wear a tree or a bush
TRODDEN = ('path', 'sand', 'rock', 'plank', 'greystone')


def way_cells(zone):
    """{(x, z)}: the cells of every way out of `zone` (a door with a `dir`) and the one past each: no plant stands there."""
    out = set()
    for d in zone.get('doors', ()):
        if d.get('dir'):
            dx, dz = WAY[d['dir']]
            out.update((x + dx * k, z + dz * k) for x, z in d['cells'] for k in (0, 1))
    return out


WAY_REACH = 6      # how far from a way out its path is looked for


WOODS = ('berry_forest', 'viridian_forest')      # FireRed's tilesets of a wood: the inside of a way, not its mouth


def drawn_around(world, name, zone, placed):
    """[(material, triangles)] of everything drawn at the zone `name`: its ground's model, the joined neighbours' and every placed piece."""
    def read(path, row=None):
        return [(m, t if row is None else unseen.stood(t, row)) for m, t in unseen.parts(path)]

    out = []
    model = os.path.join(world, 'models', name + '.glb')
    if os.path.isfile(model):
        out += read(model)
    for join in zone.get('joins', []):
        near = os.path.join(world, 'models', join['to'] + '.glb')
        if os.path.isfile(near):
            out += read(near, dict(at=[join['offset'][0], 0, join['offset'][1]]))
    return out + [part for p in placed for part in read(os.path.join(world, p['model']), p)]


def viewed_over_walls(world, name, zone, log):
    """`zone`, a room with cameras of Let's Go's, with a box for each one its layer draws whom the room's own wall hides from every cell
    he is asked from (world/room_views.py); written where there is one."""
    path = os.path.join(world, 'layers', name + '.json')
    model = os.path.join(world, 'models', name + '.glb')
    if not os.path.isfile(path) or not os.path.isfile(model) or not zone.get('cells'):
        return zone
    with open(path, encoding='utf-8') as f:
        layer = json.load(f)
    bodies = layer.get('bodies')
    if not bodies:
        return zone
    ours = room_views.raised_rows(zone['cameras'])      # made again from Let's Go's own rows: an earlier row of ours is none of them
    theirs = [row for row in zone['cameras'] if row not in ours]
    rows = room_views.of_room(theirs, zone['cells'], zone.get('heights'), bodies, sightline.drawn_of(unseen.parts(model)),
                              log=lambda line: log('world: %s: %s' % (name, line)),
                              people=[c for who, c in layer.get('cells', {}).items() if who.startswith('npc:')])
    new = [row for row in rows if row not in zone['cameras']]
    if theirs + rows == zone['cameras']:
        return zone
    out = dict(zone, cameras=theirs + rows)
    write(os.path.join(world, 'zones', name + '.json'), json.dumps(out).encode())
    log('world: %s: the view rises in %d places for one behind a wall' % (name, len(new)))
    return out


LAWN = (0.1, 1.5)      # cells: a lawn this far over a walked cell's height lies over who walks there (the Safari meadow's stands 0.94)
LAWN_POINTS = tuple((a, b) for a in (0.32, 0.5, 0.68) for b in (0.32, 0.5, 0.68))      # the cell's middle: a next cell's lip is not it
LAWN_MOST = 5      # of those points


def stood_on_lawn(world, name, zone, log):
    """`zone` with each walked cell whose middle a level lawn is drawn over (its own or a joined neighbour's) stood on that lawn: a walked
    cell's own ground is what one sees (BUG-5e1a7c3a, Route 23's lawn over RED's and the guard's legs). No cell is shut or opened. The zone
    is written when a height moves."""
    heights = zone.get('heights')
    ground = []
    for material, t in drawn_around(world, name, zone, []):
        if 'grass' not in material.lower() or any(word in material.lower() for word in sightline.UNDRAWN) or not len(t):
            continue
        t = np.array(t, float)
        normal = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
        ground.append((material, t[np.abs(normal[:, 1]) > 0.7 * (np.linalg.norm(normal, axis=1) + 1e-12)]))      # level, no face
    if not heights or not ground:
        return zone
    walked = sightline.walked_of(zone['cells'])
    path = os.path.join(world, 'layers', name + '.json')
    if os.path.isfile(path):      # a cell the layer opens is walked too
        with open(path, encoding='utf-8') as f:
            walked = sorted(set(walked) | {tuple(c) for c in json.load(f).get('open', [])})
    over = {c: [] for c in walked}
    for point in LAWN_POINTS:
        for c, (_, y) in unseen.tops(ground, walked, point).items():
            if LAWN[0] < y - heights[c[1]][c[0]] / 100 <= LAWN[1]:
                over[c].append(y)
    stood = {c: ys for c, ys in over.items() if len(ys) >= LAWN_MOST}
    if not stood:
        return zone
    out = [list(row) for row in heights]
    for (x, z), ys in stood.items():
        out[z][x] = round(sorted(ys)[len(ys) // 2] * 100)
    zone = dict(zone, heights=out)
    log('world: %s: %d walked cells stood on the ground drawn over them' % (name, len(stood)))
    write(os.path.join(world, 'zones', name + '.json'), json.dumps(zone).encode())
    return zone


def viewed_over_houses(world, name, zone, placed, log):
    """`zone` with the camera boxes it needs against everything drawn there (sightline.settle): the ground's model, the joined neighbours'
    and every placed piece. The cells asking are those of the boxes its ground laid, those the houses we stood hide from play's eye and those
    hidden past a box's side or corner (sightline.beside); a
    cell no eye shows is shut where FireRed can do without it, else said in the log (world/hidden_walks.json)."""
    houses = [(m, unseen.stood(t, p)) for p in placed if p.get('house') for m, t in unseen.parts(os.path.join(world, p['model']))]
    cameras = zone.get('cameras', [])
    ours = [c for c in cameras if c.get('look') == [sightline.TARGET, 0.0] and c.get('fov') == sightline.FOV and c['eye'][0] == 0.0]
    theirs = [c for c in cameras if c not in ours]
    heights = zone.get('heights')
    walked = sightline.walked_of(zone['cells'])
    opened = []
    path = os.path.join(world, 'layers', name + '.json')
    if os.path.isfile(path):      # a cell the layer opens is walked too (the Safari meadow's pens)
        with open(path, encoding='utf-8') as f:
            opened = sorted({tuple(c) for c in json.load(f).get('open', [])} - set(walked))
    walked = walked + [c for c in opened if zone['cells'][c[1]][c[0]] != ' ']
    asking = {c for c in walked if any(sightline.holds(b, c) for b in ours) and not any(sightline.holds(b, c) for b in theirs)}
    if opened:      # nothing asked for a box over them when the zone was read
        over = sightline.drawn_of(drawn_around(world, name, zone, placed))
        asking |= set(sightline.hidden_at_play(over, [c for c in walked if c in set(opened) and not any(sightline.holds(b, c) for b in theirs)], heights))
    if houses:
        hid = sightline.drawn_of(houses)
        asking |= set(sightline.hidden_at_play(hid, [c for c in walked if not any(sightline.holds(b, c) for b in theirs)], heights))
    if not asking and not theirs:
        return zone
    drawn = sightline.Drawn(sightline.drawn_of(drawn_around(world, name, zone, placed)))
    boxed = {c for c in walked if c in asking or any(sightline.holds(b, c) for b in theirs)}
    asking |= sightline.beside(drawn, boxed, walked, heights)      # past a box's side and round its corner
    if not asking:
        return zone
    views, unseen_ = sightline.settle(drawn, asking, walked, heights, theirs, log=lambda line: log('world: %s: %s' % (name, line)))
    out = zone
    if unseen_:
        shut = behind_closed(world, name, zone, unseen_ - set(opened))      # (an opened cell is the layer's to shut)
        if shut:
            out = dict(out, cells=[''.join('#' if (x, z) in shut else c for x, c in enumerate(row)) for z, row in enumerate(out['cells'])])
            log('world: %s: %d cells no camera shows closed' % (name, len(shut)))
        if unseen_ - shut:
            log('world: %s: %d walked cells no camera shows stay walked: %s' % (name, len(unseen_ - shut), sorted(unseen_ - shut)))
    both = sorted(theirs + views, key=lambda v: -v['eye'][1])
    if both != cameras or out is not zone:
        out = dict(out, cameras=both)
        if views:
            log('world: %s: %d camera boxes against everything drawn' % (name, len(views)))
        write(os.path.join(world, 'zones', name + '.json'), json.dumps(out).encode())
    return out


def way_shades(zone, pieces):
    """(rows, their files) of the dark between the trees at each way out that runs between trees: FireRed shades the ground there towards the
    map's edge, and that gap says one can walk in (BUG-5e1a7bc4). From the way's cells outward while no tree stands on them."""
    walls = zone.get('walls')
    rows, files = [], set()
    if not walls or zone.get('tileset') in WOODS:      # out of a wood FireRed draws a bright path, never a dark gap
        return rows, files
    # the dark is a soft shade from the door row's middle to one cell past the foot row, a cell and a half past the way at each side: its
    # edges run in under the three firs' crowns and end on no lawn the camera sees
    for d, _, run in way_runs(zone):
        if not run:
            continue
        dx, dz = WAY[d['dir']]
        xs, zs = [c[0] for c in d['cells']], [c[1] for c in d['cells']]
        x0, x1, z0, z1 = min(xs), max(xs), min(zs), max(zs)
        dark = min(len(run) - 1, 2)
        long = dark + 2.5
        wide = x1 - x0 + 1 if dz else z1 - z0 + 1
        uri, used, _, _ = pieces.by_rule('way_shade', wide + 3)
        height = zone['heights'][z0][x0] / 100 if 'heights' in zone else 0.0
        x = (x0 + x1 + 1) / 2 if dz else x0 + 0.5 + dx * long / 2
        z = (z0 + z1 + 1) / 2 if dx else z0 + 0.5 + dz * long / 2
        rows.append(dict(model=uri, at=[x, round(height + 0.02, 4), z], turn=next(t for side, t in made_edges.SIDES if side == (-dx, -dz)), scale=[1, 1, round(long / made_gates.SHADE_DEEP, 4)]))
        files |= {uri, *used}
    return rows, files


def way_runs(zone):
    """[(the way's door, its side cells, [its cells outward, row by row])] of every way out that runs between trees: from the door's own row
    to the map's edge, or to a tree across it (BUG-5e1a7bc4)."""
    walls, out = zone.get('walls'), []
    if not walls:
        return out
    inside = lambda x, z: 0 <= z < len(walls) and 0 <= x < len(walls[z])
    for d in zone.get('doors', ()):
        if not d.get('dir') or not d.get('cells'):
            continue
        dx, dz = WAY[d['dir']]
        xs, zs = [c[0] for c in d['cells']], [c[1] for c in d['cells']]
        sides = [(min(xs) - 1, min(zs)), (max(xs) + 1, min(zs))] if dz else [(min(xs), min(zs) - 1), (min(xs), max(zs) + 1)]
        if not all(inside(x, z) and walls[z][x] == 't' for x, z in sides):
            continue
        rows, k = [], 0
        while True:
            row = [(x + dx * k, z + dz * k) for x, z in d['cells']]
            if not all(inside(x, z) and walls[z][x] != 't' for x, z in row):
                break
            rows.append(row)
            k += 1
        out.append((d, sides, rows))
    return out


def mouth_feet(zone):
    """[(x, z)]: where FireRed's three firs of a mouth stand, at every way north between trees from outside a wood: the middle of the base row
    of the fir at each side and of the fir behind the dark that closes the way (BUG-5e1a7bc4)."""
    if zone.get('tileset') in WOODS:
        return []
    out = []
    for d, _, run in way_runs(zone):
        if d['dir'] != 'north' or not run:
            continue
        xs, door = [c[0] for c in d['cells']], d['cells'][0][1]
        x0, x1 = min(xs), max(xs)
        out += [(x0 - 1.0, door + 0.5), (x1 + 2.0, door + 0.5), ((x0 + x1 + 1) / 2, door - (len(run) - 1) - 0.5)]
    return out


def way_cleared(zone):
    """{(x, z)}: the cells a way out between trees runs over: nothing stands there, so the way never reads as shut."""
    return {c for _, _, rows in way_runs(zone) for row in rows for c in row}


def way_flanked(zone):
    """`zone` with a fir on each side of every way out that runs between trees, all the way to the map's edge: where FireRed's side cells
    were left open rock the gap read wider than one tree (BUG-5e1a7bc4)."""
    walls, cells = zone.get('walls'), zone.get('cells')
    if not walls or not cells:
        return zone
    rows = [list(r) for r in walls]
    for d, sides, run in way_runs(zone):
        dx, dz = WAY[d['dir']]
        for k in range(1, len(run)):
            for x, z in ((x + dx * k, z + dz * k) for x, z in sides):
                if 0 <= z < len(rows) and 0 <= x < len(rows[z]) and cells[z][x] == '#' and walls[z][x] in '? g':
                    rows[z][x] = 't'
        for row in run[1:]:      # FireRed draws the closing fir's foot on the row before the trees: it is wood, not way
            past = [(x + dx, z + dz) for x, z in row]
            if all(walls[z][x] == '?' and cells[z][x] == '#' for x, z in row) and all(0 <= z < len(walls) and 0 <= x < len(walls[z]) and walls[z][x] == 't' for x, z in past):
                for x, z in row:
                    rows[z][x] = 't'
    out = [''.join(r) for r in rows]
    return zone if out == list(walls) else dict(zone, walls=out)


def way_open(zone):
    """`zone` with its path run on to every way out: a way's cell of lawn takes the trodden ground nearest it over walked cells, and so does the
    lawn between. Two round bushes across Berry Forest's way in, the path ending short of it, read as shut; Green Path's lay three cells
    beside its ways into Pattern Bush (BUG-5e1a7bc4)."""
    zone = way_flanked(zone)
    floor, kinds, cells = zone.get('floor'), zone.get('floor_kinds', {}), zone.get('cells')
    if not floor:
        return zone
    rows = [list(r) for r in floor]

    def at(x, z):
        return 0 <= z < len(rows) and 0 <= x < len(rows[z])

    for d in zone.get('doors', ()):
        for door in d['cells'] if d.get('dir') else ():
            dx, dz = WAY[d['dir']]
            start = tuple(door)
            if not at(*start) or kinds.get(floor[start[1]][start[0]]) != 'grass':
                continue
            seen, queue, found = {start: None}, [(start, 0)], None
            for (x, z), far in queue:      # (the queue grows as it is read: nearest first, straight back from the way before sideways)
                for near in ((x - dx, z - dz), (x - dz, z - dx), (x + dz, z + dx), (x + dx, z + dz)):
                    if near in seen or not at(*near) or (cells and cells[near[1]][near[0]] != '.'):
                        continue
                    kind = kinds.get(floor[near[1]][near[0]])
                    if kind in TRODDEN:
                        found = (x, z), floor[near[1]][near[0]]
                        break
                    if kind == 'grass' and far + 1 < WAY_REACH:
                        seen[near] = (x, z)
                        queue.append((near, far + 1))
                if found:
                    break
            cell, ground = found or (None, None)
            while cell:
                rows[cell[1]][cell[0]] = ground
                cell = seen[cell]
    kinds_, cleared = dict(kinds), way_cleared(zone) if zone.get('tileset') in WOODS else set()
    if cleared:      # out of a wood FireRed draws a sand path to the map's edge
        letter = next((k for k, v in kinds_.items() if v == 'path'), 'p')
        kinds_[letter] = 'path'
        for x, z in cleared:
            rows[z][x] = letter
    out = [''.join(r) for r in rows]
    return zone if out == list(floor) else dict(zone, floor=out, floor_kinds=kinds_)


def house_fronts(zone):
    """`zone` with a house's own front beside its door read as one: a cell FireRed draws there that no list names ('?'), with house wall
    ('h') past it, is house wall, hedged as the rest of it, not a fir before the Pokemon Center's window (BUG-5e1a7be1)."""
    walls = zone.get('walls')
    if not walls or zone.get('kind') not in ('town', 'route'):
        return zone
    rows = [list(r) for r in walls]
    for d in zone.get('doors', ()):
        if d.get('dir') not in (None, 'north'):
            continue
        door = {tuple(c) for c in d.get('cells', ())}
        for x, z in door:
            for side in (-1, 1):
                near, past = x + side, x + 2 * side
                if (near, z) not in door and 0 <= z < len(walls) and 0 <= min(near, past) and max(near, past) < len(walls[z]) and walls[z][near] == '?' and walls[z][past] == 'h':
                    rows[z][near] = 'h'
    out = [''.join(r) for r in rows]
    return zone if out == list(walls) else dict(zone, walls=out)


def floor_phases(shaped, repeat):
    """The floor tile `shaped` (made_gates' one-cell block, its picture `repeat` times over a cell) for each place in the picture, where the
    picture goes over a whole number of cells above one: [tile of phase (x, z), row by row]; else []. One tile alone began the picture anew
    in every cell. The corners are worded as the made ground words them (across, then down), from the cell's own place."""
    cells = round(1 / repeat) if repeat else 0
    if cells < 2 or abs(1 / repeat - cells) > 0.1:
        return []
    out = []
    for j in range(cells):
        for i in range(cells):
            meshes = []
            for mesh in shaped['meshes']:
                stride = struct.calcsize(''.join(gf2glb.FS[a['fmt']][0] * a['count'] for a in mesh['attrs']).join(('<', '')))
                data = bytearray(mesh['data'])
                for at in range(0, len(data), stride):
                    x, _, z, _, up = struct.unpack_from('<5f', data, at)
                    if up > 0.5:
                        struct.pack_into('<2f', data, at + 24, (x / made_ground.UNITS + 0.5 + i) / cells, (z / made_ground.UNITS + 0.5 + j) / cells)
                meshes.append(dict(mesh, data=bytes(data)))
            out.append(dict(shaped, meshes=meshes))
    return out


def phased(rows, dress):
    """`rows` with each floor tile that has phases (the dress's `floor_phases`) told the one of its cell."""
    phases = dress.get('floor_phases') or {}
    out = []
    for row in rows:
        tiles = phases.get(row['model'])
        if tiles:
            cells = math.isqrt(len(tiles))
            row = dict(row, model=tiles[math.floor(row['at'][2]) % cells * cells + math.floor(row['at'][0]) % cells])
        out.append(row)
    return out


WALK_STEPS = dict(up=(0, -1), down=(0, 1), left=(-1, 0), right=(1, 0))


def walked_over(zone, walks, firs, profile):
    """[[x, z, hundredths]]: each shut cell a script walks somebody across under the crown of one of `firs` (its middle within the crown's
    widest radius of the foot), with the crown's top over that cell's floor. FireRed draws such a walker over the tree (D-2172: DEOXYS)."""
    out = {}
    for walk in walks:
        for end in walk.get('ends', ()):
            x, z = end['from']
            for step in [None] + list(walk.get('steps', ())):
                if step is not None:
                    dx, dz = WALK_STEPS.get(step, (0, 0))
                    x, z = x + dx, z + dz
                if not (0 <= z < len(zone['cells']) and 0 <= x < len(zone['cells'][z])) or zone['cells'][z][x] != '#':
                    continue
                for fir in firs:
                    size = fir['scale'][0]
                    if math.hypot(x + 0.5 - fir['at'][0], z + 0.5 - fir['at'][2]) <= max(r for _, r in profile) * size:
                        out[x, z] = max(out.get((x, z), 0), round(max(y for y, _ in profile) * size * 100))
    return [[x, z, h] for (x, z), h in sorted(out.items())]


def walk_over_trees(world, name, zone, placed, dress, log):
    """`zone` with `over` (walked_over) for the walks its layers hold across its own stood firs; written where the key changes."""
    path = os.path.join(world, 'layers', name + '.json')
    walks = []
    if os.path.isfile(path):
        with open(path, encoding='utf-8') as f:
            said = json.load(f)
        walks = [w for layer in [said] + said.get('also', []) for w in layer.get('walks', [])]
    firs = [p for p in placed if p['model'] == dress.get('wall')]
    rows = walked_over(zone, walks, firs, dress['wall_profile']) if dress.get('wall_profile') else []
    if rows == zone.get('over', []):
        return zone
    out = dict({k: v for k, v in zone.items() if k != 'over'}, **({'over': rows} if rows else {}))
    write(os.path.join(world, 'zones', name + '.json'), json.dumps(out).encode())
    log('world: %s: a script walks somebody over a tree on %d cells' % (name, len(rows)))
    return out


def dressed(zone, dress, taken=(), busy=(), ground=True, under=()):
    """(FORM.md, "Added zones") The pieces of a place Let's Go lacks: a floor piece in every cell that is not '#' or water, its floor kind's,
    and a wall piece in every '#' cell beside one by a side that is not `taken` (a building stands there). `dress`: {"floor": {floor kind: piece}, "wall": piece}.
    `busy`: cells where something stands or answers, which take no litter (`litter`). Without `ground` the place wears a made ground
    (made_ground.py): no floor piece and no lid; a path's cells that meet grass keep their edge tile, laid a hair over the made one."""
    zone = made_ground.shut_ground(zone)      # a ledge or a shut cell on sand or rock grows what that ground grows: no tuft (BUG-5e1a7bd1)
    zone = house_fronts(zone)
    cells, out = zone.get('cells', []), []
    # a way out takes no plant, neither the kind's own length nor its block: its cell and the one past it stay open lawn or path
    open_ways = {(x, z) for x, z in way_cells(zone) if zone.get('walls') and 0 <= z < len(zone['walls']) and 0 <= x < len(zone['walls'][z]) and zone['walls'][z][x] in PLANTS}
    cleared = way_cleared(zone) | made_ground.shut_sand(zone)
    taken = set(taken) | open_ways | cleared | made_ground.pier_heads(zone) | made_ground.shut_flights(zone) | {(x, z) for x, z, _ in zone.get('hall_deck', ())}      # (a harbour hall's deck is pier: no wall piece)
    open_ = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c not in '# ~'}
    wet = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '~'}
    height = lambda x, z: zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
    sand = made_ground.shut_sand(zone)      # path as far as the side strips go; nothing else of the dress is laid on it (BUG-5e1a7bc4)
    for x, z in sorted(open_ | sand, key=lambda c: (c[1], c[0])):
        kind = 'path' if (x, z) in sand else zone.get('floor_kinds', {}).get(zone['floor'][z][x]) if 'floor' in zone else None
        model = dress['floor'].get(kind) or next(iter(dress['floor'].values()))
        if kind == 'path' and dress.get('path_sides'):      # its strips on the sides that meet grass: a neighbour in the zone that is no path and no water
            sides = sum(1 << i for i, (dx, dz) in enumerate(made_land.PATH_SIDES)
                        if 0 <= z + dz < len(cells) and 0 <= x + dx < len(cells[z + dz]) and cells[z + dz][x + dx] != '~'
                        and (x + dx, z + dz) not in sand and zone['floor_kinds'].get(zone['floor'][z + dz][x + dx]) != 'path')
            model = dress['path_sides'].get(sides, model)
        if ground and (x, z) not in sand or model in dress.get('path_sides', {}).values():
            out.append(dict(model=model, at=[x + 0.5, height(x, z) if ground else round(height(x, z) + 0.01, 4), z + 0.5], turn=0, scale=[1, 1, 1], dress=FLOOR))
    if dress.get('litter'):
        kept = set(busy) | {tuple(c) for d in zone.get('doors', []) for c in d.get('cells', [])} | {tuple(t['cell']) for t in zone.get('spots', [])}
        out += litter(zone, dress['litter'], open_, kept, height)
    if dress.get('flower'):
        uri, lift = dress['flower']
        big = FLOWER_SIZE
        out += [dict(model=uri, at=[x + 0.5, round(height(x, z) + 0.014 + (lift - 0.014) * big, 4), z + 0.5], turn=(x * 3 + z) % 4 * 90, scale=[big] * 3, dress=True)
                for x, z in zone.get('flowers', ())]
    if dress.get('tuft'):      # two to a grass cell, apart and turned by the cell
        uri, lift = dress['tuft']
        kinds, floor = zone.get('floor_kinds', {}), zone.get('floor', ())
        out += [dict(model=uri, at=[x + dx, round(height(x, z) + lift, 4), z + dz], turn=(x * 3 + z + n) % 4 * 90, scale=[1, 1, 1], dress=True)
                for z, row in enumerate(floor) for x, c in enumerate(row) if kinds.get(c) == 'grass' and cells[z][x] not in '#~ '
                for n, (dx, dz) in enumerate(((0.3, 0.35), (0.7, 0.7)))]
    edges, walls = dress.get('edges', {}), zone.get('walls')
    if not walls and dress.get('rock') and edges:      # a cave: every shut cell is rock
        walls = [''.join('r' if c == '#' else ' ' for c in row) for row in cells]
        faces = edges.get('r', {}).get('faces')
        if faces:      # a room's walls: those of its outline, on the sides it has walls; what stands free in it keeps the low block
            outline = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '#' and (x in (0, len(row) - 1) or z in (0, len(cells) - 1))]
            seen = set(outline)
            while outline:
                x, z = outline.pop()
                for (dx, dz), _ in made_edges.SIDES:
                    n = x + dx, z + dz
                    if n not in seen and 0 <= n[1] < len(cells) and 0 <= n[0] < len(cells[n[1]]) and cells[n[1]][n[0]] == '#':
                        seen.add(n)
                        outline.append(n)
            walls = [''.join('r' if (x, z) in seen and any((x + dx, z + dz) in open_ for (dx, dz), turn in made_edges.SIDES if turn in faces) else ' '
                             for x in range(len(row))) for z, row in enumerate(cells)]
    # a roof cell no building stands on (buildings()) wears a hedge: nothing blocks unseen
    letter_of = lambda x, z: 'b' if walls[z][x] == 'h' and edges.get('b', {}).get('model') else walls[z][x]
    worn_as = {(x, z): letter_of(x, z) for z, row in enumerate(cells) for x, c in enumerate(row)
               if walls and c == '#' and letter_of(x, z) in edges and (x, z) not in taken}
    floor = next(iter(dress['floor'].values()))
    every = {(x, z) for z, row in enumerate(cells) for x in range(len(row))}
    for letter, edge in edges.items():
        mine = sorted((c for c, k in worn_as.items() if k == letter), key=lambda c: (c[1], c[0]))
        if ground:
            out += [dict(model=floor, at=[x + 0.5, round(height(x, z) + edge['top'], 4), z + 0.5], turn=0, scale=[1, 1, 1], dress=True) for x, z in mine]
        # a raised length shows wherever its kind ends; one at the ground, only to the floor and the water
        low = every - set(mine) if edge['top'] else open_ | wet
        if not ground and letter == 'r' and dress.get('cliffs') and zone.get('kind') in OPEN:      # a town's rock: the courses of its sides, below
            continue
        if not edge['model'] or edge.get('lengths') == {}:      # no cut of this cliff fits the side: the made wall shows
            continue
        if not ground and edge['top'] and 'foot' not in edge and not edge.get('line'):      # rock only where the made ground has a side
            if coursed_cave(zone, dress):
                continue
            out += rock_on_sides(zone, dress, edge, letter, worn_as, under)
            continue
        heights, lengths, corner_ = edge.get('heights', {}), edge.get('lengths'), edge.get('corner')
        rises = {}
        if heights and edge['top'] and 'foot' not in edge:      # a kind with no made ground: a mass 1 high, the cuts near its height
            near = lambda uri: 0.75 * edge['top'] - 1e-6 <= heights.get(uri, 0) <= 1.25 * edge['top'] + 1e-6
            rises = {uri: edge['top'] / h for uri, h in heights.items() if h}
            lengths = lengths and {n: kept for n, cuts in lengths.items() if (kept := [c for c in cuts if near(c[0])])}
            corner_ = corner_ if corner_ and near(corner_[0]) else None
            if edge.get('lengths') and not lengths:
                continue
        if lengths:      # the run's shape chooses: corners, and the longest length that fits, a different cut from place to place
            stood = []
            for (x, z), turn, scale, which in made_edges.shaped(mine, low, list(lengths), bool(corner_)):
                cuts = [corner_] if which == 'corner' else lengths[which]
                uri, lift = cuts[(int(x * 2) * 7 + int(z * 2) * 3 + turn // 90) % len(cuts)]
                stood.append(((x, z), turn, scale, uri, lift))
        else:
            stood = [((x, z), turn, scale, edge['model'], edge.get('lift', 0)) for (x, z), turn, scale in
                     (made_edges.through(mine, edge['length']) if edge.get('line') else made_edges.along(mine, low, edge['length']))]
        for (x, z), turn, scale, uri, lift in stood:
            if 'faces' in edge and turn not in edge['faces']:
                continue
            h = height(min(int(x), len(cells[0]) - 1), min(int(z), len(cells) - 1))
            up = rises.get(uri, 1)
            dx, dz = next(side for side, t in made_edges.SIDES if t == turn)
            sink = foot_sink(edge['top'], edge['top'] or 1.0, True) if (math.floor(x + 0.5 * dx), math.floor(z + 0.5 * dz)) in wet and edge['top'] else FOOT_SINK
            if edge['top'] and 'foot' not in edge:      # a cliff's flat foot goes under the floor and the sea: it stood out of the water in teeth
                h, up = h - sink, up * (edge['top'] + sink - TOP_UNDER) / edge['top']
            out.append(dict(model=uri, at=[x, round(h + lift * up, 4), z], turn=turn, scale=[scale, round(up, 4), 1], dress=True))
    if not ground and (zone.get('kind') in OPEN or zone.get('sky')):      # a summit is a cave under the open sky: a smooth ramp without them (BUG-5e1a7bdb)
        if dress.get('stairs'):
            out += stair_pieces(made_ground.laid(zone, under), dress['stairs'])
    if ground and zone.get('kind') == 'room':      # a floor that ends over water: the wall's block under it, the quay's face
        size = dress.get('wall_scale', 1)
        out += [dict(model=dress['wall'], at=[x + 0.5, round(height(x, z) - QUAY * size, 4), z + 0.5], turn=0, scale=[size, size, size], dress=True)
                for x, z in sorted(open_) if any((x + dx, z + dz) in wet and height(x + dx, z + dz) < height(x, z) for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)))]
    around = globals()['outline'](cells) if zone.get('kind') == 'room' else None      # a room's shut cells inside it stand, whatever is beside them
    wood = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if 'wall_big' in dress and walls and c == '#' and walls[z][x] == 't'} - set(worn_as) - taken
    # a forest's cover (design 12-25): the camera looks down from the south, and Let's Go's own forest keeps its trees back from that side of a path
    low = {(x, z) for x, z in wood if dress.get('cover') and any((x + dx, z - k) in open_ for dx in (-1, 0, 1) for k in range(1, TREES_BACK + 1))}
    firs, saplings = forest_rooms(wood, max(map(len, cells), default=0), len(cells), low)
    timber = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if walls and c == '#' and walls[z][x] == 't' and 'wall_scale' in dress and zone.get('zone')} - wood - set(worn_as) - taken      # (the ring past an edge keeps its own)
    lone = lone_trees(timber)
    lone_cells = {c for cells_, _, _ in lone for c in cells_}
    timber -= lone_cells
    blocks, fours = tree_blocks(timber), set(lone_cells)
    feet = tree_feet(timber, blocks)
    for x, z in blocks:
        fours |= {(x + i, z + k) for i in (0, 1) for k in range(3 if (x, z) in feet else 2)}
    dark = {(x, z) for x, z in way_cleared(zone) if cells[z][x] == '#'}
    # the mouth of a way between trees: its three firs on FireRed's feet, and every rank behind them full (BUG-5e1a7bc4)
    mouth = mouth_feet(zone)
    behind = [(min(a for a, _ in mouth[i:i + 2]) - 1, max(a for a, _ in mouth[i:i + 2]), int(mouth[i][1])) for i in range(0, len(mouth), 3)]
    left = list(mouth)

    def fir(at_x, ground, at_z, grow, sunk=True):      # sunk: a wood's fir stands with its boughs to the ground, as FireRed draws its tree
        down = max(0.0, dress.get('wall_bare', 0) * dress['wall_scale'] * grow - STUB) if sunk else 0.0
        out.append(dict(model=dress['wall'], at=[at_x, round(ground + dress.get('wall_lift', 0) * grow - down, 4), at_z], turn=0,
                        scale=[round(dress['wall_scale'] * grow, 4)] * 3, dress=True))

    # where FireRed draws blocks of trees beside one another or row on row the crowns meet (BUG-5e1a7c00): a block that touches another
    # stands a fir of the mouth's size, unless that one would hide a walked cell the small one leaves seen
    footprint_of = {(x, z): {(x + i, z + k) for i in (0, 1) for k in range(3 if (x, z) in feet else 2)} for x, z in blocks}
    floor_at = lambda a, b: height(min(max(a, 0), len(cells[0]) - 1), min(max(b, 0), len(cells) - 1))

    def full(x, z, stand):
        if not any((u + du, v + dv) in fours - footprint_of[x, z] for u, v in footprint_of[x, z] for du, dv in ((1, 0), (-1, 0), (0, 1), (0, -1))):
            return False
        if not dress.get('wall_profile'):
            return True
        small, large = (dict(at=[stand[0], 0, stand[1]], scale=[dress['wall_scale'] * grow]) for grow in (1, MOUTH))
        near_by = [(a, b) for a, b in open_ if 0 < stand[1] - b - 0.5 < 8 and abs(stand[0] - a - 0.5) < 2]
        return not any(hides([large], dress['wall_profile'], dress['pitch'], c, floor_at) and not hides([small], dress['wall_profile'], dress['pitch'], c, floor_at)
                       for c in near_by)

    for group, at_x, at_z in lone:      # one tree for one picture of FireRed's, the size a block's is
        south = max(b for _, b in group)
        near = any(max(abs(a - u), abs(b - v)) <= 2 for a, b in group for u, v in dark)
        fir(at_x, min(height(a, b) for a, b in group if b == south), at_z, MOUTH if near else 1, sunk=False)
    fulls = set()      # the cells of the blocks whose fir is the full one: their rim wears the feet (design 3)
    for x, z in blocks:      # the firs at a way's mouth fill their two cells (BUG-5e1a7bc4)
        near = any(max(abs(x + i - a), abs(z + k - b)) <= 2 for i in (0, 1) for k in range(3 if (x, z) in feet else 2) for a, b in dark)
        grow = MOUTH if near or any(x <= x1 and x + 1 >= x0 and z < door for x0, x1, door in behind) else 1
        stand = x + 1.0, z + (2.0 if (x, z) in feet else 1.0)
        foot = next((f for f in left if f[0] == stand[0] and 0 <= f[1] - stand[1] <= 0.75), None)
        if foot:
            left.remove(foot)
            fir(foot[0], height(int(foot[0]), int(foot[1])), foot[1], MOUTH)
            fulls |= footprint_of[x, z]
        else:
            row = z + (2 if (x, z) in feet else 1)      # the ground it stands on, not the block's corner: a foot lay half a cell under it
            if grow != MOUTH and full(x, z, stand):
                grow = MOUTH
            if grow == MOUTH:
                fulls |= footprint_of[x, z]
            fir(stand[0], min(height(x, row), height(x + 1, row)), stand[1], grow)
    for a, b in left if 'wall_scale' in dress else ():      # a foot no block stood on has its own fir
        fir(a, height(int(a), int(b)), b, MOUTH)
    for z, row in enumerate(cells):
        for x, c in enumerate(row):
            if (x, z) in wood:      # a forest of firs: a tree stands by its room, not one to every cell
                if (x, z) in firs or (x, z) in saplings:
                    size, lift = (dress['wall_big']['scale'], dress['wall_big']['lift']) if (x, z) in firs else (dress['wall_scale'], dress.get('wall_lift', 0))
                    out.append(dict(model=dress['wall'], at=[x + 0.5, round(height(x, z) + lift, 4), z + 0.5], turn=0, scale=[size, size, size], dress=True))
                if (x, z) in low:
                    out += [dict(model=uri, at=[round(x + dx, 4), round(height(x, z) + up, 4), round(z + dz, 4)], turn=turn, scale=[1, 1, 1], dress=True)
                            for uri, up, dx, dz, reach, turn in cover_at(dress['cover'], x, z)
                            if not any((u, v) in open_ or (u, v) in cleared for u in range(math.floor(x + dx - reach), math.floor(x + dx + reach) + 1)
                                       for v in range(math.floor(z + dz - reach), math.floor(z + dz + reach) + 1) if (u, v) != (x, z))]
                continue
            deep = 'wall_scale' in dress and walls and walls[z][x] == 't'      # a wood: a tree on every cell of it, not only its edge
            deep = deep or around is not None and c == '#' and (x, z) not in around
            if c == '#' and (x, z) not in worn_as and (x, z) not in taken and (x, z) not in fours and (deep or any((x + dx, z + dz) in open_ | wet for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)))):
                size = dress.get('wall_scale', 1)
                down = max(0.0, dress.get('wall_bare', 0) * size - STUB) if (x, z) in timber else 0.0      # a wood's single tree, as its firs
                out.append(dict(model=dress['wall'], at=[x + 0.5, round(height(x, z) + dress.get('wall_lift', 0) - down, 4) if 'wall_lift' in dress else height(x, z), z + 0.5],
                                turn=0, scale=[size, size, size], dress=True))
                # a room's low block wears the wall cut's skirting and top, as low as the block, a hair outside the faces one can see
                cut = edges.get('r', {})
                for (dx, dz), turn in made_edges.SIDES if 'low' in cut else ():
                    if turn in cut['faces'] and (x + dx, z + dz) in open_:
                        uri, lift = cut['lengths'][min(cut['lengths'])][0]
                        out.append(dict(model=uri, at=[round(x + 0.5 + 0.54 * dx, 4), round(height(x, z) + lift * cut['low'], 4), round(z + 0.5 + 0.54 * dz, 4)],
                                        turn=turn, scale=[1, cut['low'], 1], dress=True))
    # the feet of a wood (design 3): Let's Go's ledge growth on a full block's rim, none before the feet of who walks north of it
    if 'wall_big' not in dress and 'wall_scale' in dress and dress.get('cover'):
        inside = lambda a, b: 0 <= b < len(cells) and 0 <= a < len(cells[b])
        tree = lambda a, b: bool(walls) and walls[b][a] == 't'
        for x, z in sorted(fulls):
            if not inside(x, z) or (x, z - 1) in open_ or not any(inside(a, b) and not tree(a, b) for a, b in ((x, z + 1), (x + 1, z + 1), (x - 1, z + 1), (x + 1, z), (x - 1, z))):
                continue
            out += [dict(model=uri, at=[round(x + dx, 4), round(height(x, z) + up, 4), round(z + dz, 4)], turn=turn, scale=[1, 1, 1], dress=True)
                    for uri, up, dx, dz, reach, turn in cover_at(dress['cover'], x, z)
                    if not any((u, v) in open_ or (u, v) in cleared for u in range(math.floor(x + dx - reach), math.floor(x + dx + reach) + 1)
                               for v in range(math.floor(z + dz - reach), math.floor(z + dz + reach) + 1) if (u, v) != (x, z))]
    walked = way_walked(zone) if dress.get('wall_profile') else set()
    if walked:      # nothing stands between play's camera and who walks a way between trees (BUG-5e1a7bc4)
        floor = lambda a, b: height(min(max(a, 0), len(cells[0]) - 1), min(max(b, 0), len(cells) - 1))
        slope = math.tan(math.radians(dress['pitch']))
        kept_ = []
        for row in out:
            if row['model'] == dress['wall']:
                (ax, up, az), size = row['at'], row['scale'][0]
                foot = floor(int(ax), int(az))
                least = size
                for c in walked:
                    if hides([row], dress['wall_profile'], dress['pitch'], c, floor):
                        fit = ((az - c[1] - 0.5) * slope - (foot - floor(*c))) / max(y + r * slope for y, r in dress['wall_profile'])
                        least = min(least, math.floor(fit * 10000) / 10000)
                if least < WAY_LEAST * size:
                    continue
                if least < size:
                    row = dict(row, at=[ax, round(foot + (up - foot) * least / size, 4), az], scale=[least] * 3)
            kept_.append(row)
        out = kept_
    return phased(out, dress)


def litter(zone, pieces, open_, kept, height):
    """A cave's litter (dress.json `litter`), placed by a fixed number of the cell, so the same every run: `patch` (piece, lift, its (width,
    depth) in cells) on some inner floor its whole footprint is free on. Flat on the ground; no cell's walking changes. (Let's Go's floor-rock
    spot is not laid: it is a cut-out card whose picture is half a mark, scraps with a knife-straight edge, BUG-5e1a7c2c.)"""
    cells, out = zone['cells'], []
    shut = lambda c: any(0 <= c[1] + dz < len(cells) and 0 <= c[0] + dx < len(cells[0]) and cells[c[1] + dz][c[0] + dx] == '#'
                         for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)))
    number = lambda x, z: int(hashlib.sha256(b'litter %d %d' % (x, z)).hexdigest()[:8], 16)
    # where FireRed draws a ground of its own apart, a patch of another floor reads as more of it, cut in pieces (BUG-5e1a7c2c)
    kinds = zone.get('floor_kinds', {})
    apart = any(kinds.get(c) in ('sand', 'pale') for row in zone.get('floor', ()) for c in row)
    inner = set() if apart else {c for c in open_ - kept if not shut(c)}
    lain = set()
    for x, z in sorted(open_ - kept, key=lambda c: (c[1], c[0])):
        n = number(x, z)
        if shut((x, z)):
            continue
        uri, lift, (wide, deep) = pieces['patch']
        x0, z0 = x - wide // 2, z - deep // 2
        under = {(cx, cz) for cx in range(x0, x0 + wide) for cz in range(z0, z0 + deep)}
        if n % 12 == 0 and under <= inner - lain and len({height(*c) for c in under}) == 1:
            lain |= under
            out.append(dict(model=uri, at=[x0 + wide / 2, round(height(x, z) + lift, 4), z0 + deep / 2], turn=0, scale=[1, 1, 1], dress=FLOOR))
    return out


def litter_pieces(romfs, world, work, asked):
    """(dress.json `litter` as dressed() takes it, its files): one of Let's Go's own floor patches, the smallest of its material in the
    named zone's model; (None, set()) where the world or the model lacks one."""
    path = os.path.join(world, 'zones', asked['from'] + '.json')
    if not os.path.isfile(path):
        return None, set()
    with open(path, encoding='utf-8') as f:
        source = json.load(f).get('source')
    if not source:
        return None, set()
    model, settings, texdir = read_source(romfs, source, work)
    pictures, made, files = Pictures(world, texdir), {}, set()
    found = one_piece(model, asked['patch'])
    if not found:
        return None, set()
    cut, (mx, mz), low = found
    data, _ = zone_glb(cut, settings, pictures, 'piece', {'piece': (mx, mz, 1, 1)})
    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
    write(os.path.join(world, uri), data)
    points = [c for _, corners, _ in triangles(cut, (0, 0)) for c in corners]
    wide, deep = (math.ceil(round(max(p[i] for p in points) - min(p[i] for p in points), 2)) for i in (0, 2))
    made['patch'] = uri, round(0.012 - low, 4), (wide, deep)      # its foot a hair above the floor piece
    files |= {uri, *worn(data)}
    return made, files


def flower_piece(romfs, world, work, asked):
    """((uri, lift), its files) of one of Let's Go's own flower patches (dress.json `flower`): the run of its material about a cell wide with
    the most faces; (None, set()) where the world or the model lacks one."""
    source = edge_source(romfs, world, work, asked)
    if not source:
        return None, set()
    model, settings, texdir = source[:3]
    index = next((i for i, m in enumerate(model['materials']) if m['name'] == asked['material']), None)
    if index is None:
        return None, set()
    faces, runs = runs_of(model, model['groups'], index)
    across = lambda run, k: (lambda at: max(at) - min(at))([p[k] for n in run for p in faces[n][3]])
    fits = [r for r in runs if across(r, 0) <= 1.1 and across(r, 2) <= 1.1]
    if not fits:
        return None, set()
    cut, (mx, mz), low = alone(model, faces, max(fits, key=lambda r: (len(r), across(r, 0) * across(r, 2))))
    data, _ = zone_glb(cut, settings, Pictures(world, texdir), 'piece', {'piece': (mx, mz, 1, 1)})
    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
    write(os.path.join(world, uri), data)
    let_go(source)
    return (uri, round(0.014 - low, 4)), {uri, *worn(data)}


# A market stall's goods (`walls`): the letter -> Let's Go's own thing that looks like FireRed's tile (a room zone, its part), one object on the
# floor about a cell wide; Let's Go has no thin post, so the awning's pole is made by rule (made_gates).
GOODS = {'m': ('t005r0101', 'box01_1'), 'o': ('t004r0101', 'pot_01'), 'n': ('r005r0101', 'plant01_bowl01'), 'i': ('by rule', 'stall_pole')}


def south_face(cells, x, z, stood=()):
    """The line where the wall that a thing hung at cell (x, z) hangs on shows its south face: the first cell at or south of it that is walked,
    or that a piece of furniture takes (`stood`)."""
    while z < len(cells) and cells[z][x] not in '.~' and (x, z) not in stood:
        z += 1
    return z


def furniture_rows(zone):
    """The furniture rows of `zone`: dress.json `furnished`'s, and those its tiles name (made_tiled.py, `tiled_rows`)."""
    with open(DRESS, encoding='utf-8') as f:
        furnishing = json.load(f).get('furnished', {})
    rows = furnishing.get(zone.get('zone'), [])
    rows = furnishing[rows] if isinstance(rows, str) else rows      # a room FireRed draws on another's layout (the harbours, the lifts)
    scripted = {cell for cell, kind, _ in APPEARS.get(zone.get('zone'), ()) if kind == 'floor_arrow'}      # shown_pieces lays these
    return list(rows) + [r for r in zone.get('tiled_rows', ()) if not (r.get('rule') == 'floor_arrow' and tuple(r['cells'][:2]) in scripted)]


def given_way(zone, asked):
    """`asked` (the layers' answers for the zone) without the ones a row of `zone` marked `replaces` stands for: FireRed's one cabinet over two
    cells was two of the behaviour's shelves, each squeezed into its cell, and the row's own piece was dropped for them (BUG-5e1a7b85)."""
    cells = {(cx, cz) for row in furniture_rows(zone) if row.get('replaces') for x, z, w, d in [row['cells']] for cx in range(x, x + w) for cz in range(z, z + d)}
    return [a for a in asked if not (a[0] == 'act' and tuple(a[1]['cell']) in cells)]


ON_FURNITURE = frozenset((0x96, 0x8C, 0x90, 0x99, 0x9B))      # a telephone, dishes, a board, a cup, a kettle: they stand on what a row stands


def held_by_layers(zone, asked):
    """The cells the layers' answers take, where no row of dress.json stands its furniture (one maker for one thing). FireRed's computer in a
    room takes none: its desk and computer are the row's (made_furniture.source), and held here they stood in neither (BUG-5e1a7bf3)."""
    theirs = furnished_cells(zone)
    stands = lambda a: (a['behavior'] != made_furniture.acts.COMPUTER
                        or made_furniture.source(a['behavior'], tuple(a['cell']), zone, theirs, bool(a.get('hang'))) is not None)
    answers = {(tuple(a['cell']), a['behavior']) for what, a in asked if what == 'act'}
    folded = lambda a: a['behavior'] in made_furniture.acts.HUNG and ((a['cell'][0] - 1, a['cell'][1]), a['behavior']) in answers
    held = {tuple(a['cell']) for what, a in given_way(zone, asked) if what == 'act' and a['behavior'] != COUNTER_BEHAVIOUR
            and a['behavior'] not in ON_FURNITURE and not folded(a) and stands(a)}
    held |= {tuple(c) for what, c in asked if what == 'pc'}
    return held | {(c[0] + k, c[1]) for what, c in asked if what == 'healer' for k in (0, 1)}


def clear_of_columns(at, wide, low, high, columns):
    """The middle of a flat thing `wide` across that hangs on a north wall, within its cells `low` to `high`: where it stands, else the nearest place
    at which it covers no column of the wall's picture (`columns` (from, to, repeat): the column's place in the picture, which goes `repeat` times
    over a cell, its left edge at x 0). No such place: where it stands."""
    first, last, repeat = columns
    spans = [((k + first) / repeat - wide / 2, (k + last) / repeat + wide / 2) for k in range(int(high * repeat) + 2)]
    clear = lambda x: low + wide / 2 - 1e-6 <= x <= high - wide / 2 + 1e-6 and not any(a + 1e-6 < x < b - 1e-6 for a, b in spans)
    if clear(at):
        return at
    near = sorted((x for span in spans for x in span if clear(x)), key=lambda x: abs(x - at))
    return round(near[0], 4) if near else at


def furnished(zone, pieces, log, solid=None, held=(), columns=None, sitting=None):
    """(pieces, files, shut cells they stand in) for an added room FireRed furnishes and Let's Go has no copy of (dress.json `furnished`): Let's Go's own things
    of the nearest rooms on FireRed's plan (R15). A row: `cells` [x, z, w, d], the FireRed cells the thing stands on (made no wider or deeper
    than they are); `takes`, the shut cells that are floored under it in place of a wall block (else `cells`); `wall`: a flat thing on the
    wall face along the north edge of `cells`. A row with `rule` in place of `from` and `part` is a kind Let's Go has no part of, made by rule
    (made_gates.parts): `length` cells of it, else one; the rug is stretched over its cells."""
    rows = furniture_rows(zone)
    out, files, taken = [], set(), set()
    cells = zone.get('cells', [])
    height = lambda x, z: zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
    for row in rows:
        x, z, w, d = row['cells']
        turn = row.get('turn', 0)
        if any((cx, cz) in held for cx in range(x, x + w) for cz in range(z, z + max(d, 1))):      # one maker for one thing
            continue
        if not (row.get('rule') or row.get('wall') or row.get('sunk') or row.get('on')):      # FireRed lets its furniture's front be walked: it stands behind that
            back = d
            while back > 1 and all(cells[z + back - 1][cx] == '.' for cx in range(x, x + w)):
                back -= 1
            if all(cells[cz][cx] == '#' for cz in range(z, z + back) for cx in range(x, x + w)):      # a stair or a seat walked through stays
                d = back
        if 'rule' in row and 'of' not in row and row['rule'] not in FLAT + OWN_COLOURED and str(zone.get('zone')).startswith('trainer_tower'):
            row = dict(row, of=['t002pc01', 'counter02_com_pc'])      # never our flat colour in the Tower (its lift's panel and rail)
        if row.get('rule') == 'case_rock':      # a round rock of Let's Go's own on a low stand, on the cabinet (BUG-5e1a7c2e)
            stand, rock = pieces.by_rule('case_stand'), pieces.boulder(*CASE_ROCK, small=True)
            if not rock:
                log('world: %s: no rock of %s, its display case holds nothing' % (zone['zone'], CASE_ROCK[0]))
                continue
            at, scale = [x + 0.5, height(x, z), z + 0.5], round(CASE_ROCK_WIDE / rock[2], 4)
            out.append(dict(model=stand[0], at=at, turn=0, scale=[1, 1, 1]))
            solid_at = len(out) - 1
            out.append(dict(model=rock[0], at=[at[0], round(at[1] + CASE_STAND_TOP - pieces.low.get(rock[0], 0) * scale, 4), at[2]],
                            turn=0, scale=[scale] * 3))
            files |= {stand[0], rock[0], *stand[1], *rock[1]}
            if solid is not None:
                solid[solid_at] = (w, d)
            taken |= {(x, z)} if cells[z][x] == '#' else set()
            continue
        if 'rule' in row:
            kind = row['rule']
            length = row.get('length', (d if turn in (90, 270) else w) if kind in made_gates.LONG else 1)
            made = pieces.worn_rule(kind, *row['of'], length=length) if 'of' in row else pieces.by_rule(kind, length)
        else:
            made = pieces.part(row['from'], row['part'], run=True) if row.get('run') else pieces.part(row['from'], row['part'])
        if not made:
            log('world: %s: no %s of %s, its cells stay wall' % (zone['zone'], row.get('part') or row.get('rule'), row.get('from') or row['of'][0]))
            continue
        uri, used, _, _ = made
        room = (99 if row.get('wall') else d, w) if turn in (90, 270) else (w, 99 if row.get('wall') else d)      # for its own x and z
        way = (sitting or {}).get((x, z))
        if way and w == d == 1 and 'chair' in str(row.get('part')):      # who sits keeps FireRed's side: the chair turns to him (BUG-5e1a7c3d)
            with open(os.path.join(pieces.world, uri), 'rb') as f:
                turn = chair_turn(f.read(), way, turn)
            room = (d, w) if turn in (90, 270) else (w, d)
        if 'rule' in row:
            sx, sz = (w, d) if kind == 'rug' else (min(w, d) * 0.85,) * 2 if kind == 'ball_mark' else (1, 1)
        else:
            # (a length of a counter that goes on fills its cells: a shorter one left floor seen between two)
            sx, sz = (min(9 if row.get('run') else 1, round(have / size, 4)) if size else 1 for have, size in zip(room, pieces.size[uri]))
        face = south_face(cells, x, z, furnished_cells(zone)) if row.get('wall') and zone.get('kind') == 'room' else z
        foot = height(x, z)
        if row.get('on') == 'counter':      # its foot on the counter's top, never hung over it or sunk in it
            foot = round(foot + made_rooms.COUNTER - pieces.low.get(uri, 0), 4)
        at = [round(x + w / 2 + row.get('over', 0), 4), foot, face + 0.06 if row.get('wall') else z + d / 2]      # `over`: cells east, to meet the piece beside
        if columns and row.get('wall') and zone.get('kind') == 'room' and w > 1:
            own = 1 if turn in (90, 270) else 0
            at[0] = clear_of_columns(at[0], pieces.size[uri][own] * (sz if own else sx), x, x + w, columns)
        out.append(dict(model=uri, at=at, turn=turn, scale=[sx, 1, sz]))
        files |= {uri, *used}
        if solid is not None and not (row.get('wall') or row.get('sunk') or row.get('rule') in FLAT):      # what a walker would pass through
            if 'rule' in row:      # made by rule in its own cells; only a part cut from Let's Go says a size of its own
                solid[len(out) - 1] = (w, d)
            else:
                long_, deep = pieces.size[uri][0] * sx, pieces.size[uri][1] * sz
                solid[len(out) - 1] = (deep, long_) if turn in (90, 270) else (long_, deep)
        if row.get('wall') or row.get('sunk') or row.get('on'):      # a stair down takes no floor (stairwells()); a counter stays one
            continue
        x, z, w, d = row.get('takes', row['cells'])
        for cz in range(z, z + d):
            taken |= {(cx, cz) for cx in range(x, x + w) if cells[cz][cx] == '#'}
    return out, files, taken


SIT_BACK = 0.75      # cells: what of a chair stands this high is its back (the game's seat_front, models.rs: its seat's top 0.4 and 0.35 over it)
FACING = {'north': (0, -1), 'south': (0, 1), 'east': (1, 0), 'west': (-1, 0)}


def chair_front(data, turn=0):
    """The way one sits on the chair `data` (a piece's .glb) stood at `turn`: away from its back; None for a seat without one."""
    high = [[sum(p[i] for p in three) / 3 for i in (0, 2)] for _, three in made_triangles(data, turn=turn) if sum(p[1] for p in three) / 3 >= SIT_BACK]
    if not high:
        return None
    x, z = (sum(c[i] for c in high) / len(high) for i in (0, 1))
    if max(abs(x), abs(z)) < 0.1:
        return None
    return (-1 if x > 0 else 1, 0) if abs(x) > abs(z) else (0, -1 if z > 0 else 1)


def chair_turn(data, facing, turn):
    """The turn of the chair `data` under one who faces `facing`: its back behind him; a seat without one keeps its row's `turn`."""
    return next((t for t in (turn, 0, 90, 180, 270) if chair_front(data, t) == FACING.get(facing)), turn)


def sitting_ways(zone, world, name):
    """{cell: FireRed's facing} of those the layers seat in the added place `name`."""
    path = os.path.join(world, 'layers', name + '.json')
    if not os.path.isfile(path):
        return {}
    with open(path, encoding='utf-8') as f:
        sits = json.load(f).get('sits', ())
    return {tuple(t['cell']): t['facing'] for t in zone.get('spots', []) if t.get('event') in sits and t.get('facing')}


CASE_ROCK = ('r004d0101', 1)      # the display case's rock: a small round boulder of Mt. Moon's
CASE_ROCK_WIDE, CASE_STAND_TOP = 0.6, 0.83      # cells: within the cabinet's 0.69 wide top; the stand's top (made_gates case_stand)
FLAT = ('rug', 'ball_mark', 'floor_arrow', 'floor_switch', 'tower_face')      # made by rule, and walked over (or never met: a wall below)
OWN_COLOURED = ('partition',)      # made by rule in its own colours where the Tower's others wear its counter
WELL = 1.2      # cells: how deep the stair that goes down stands (its well is closed from there)


def seated(zone, room, solid, world, name, log):
    """(the room's rows, the zone's cells, the cells floored under a moved thing) with no thing of `room` in a walked cell (through.py). `solid`:
    {row: (wide, deep)} of the rows that stand (furnished())."""
    cells = list(zone.get('cells', ()))
    path = os.path.join(world, 'layers', name + '.json')
    layer = {}
    if os.path.isfile(path):
        with open(path, encoding='utf-8') as f:
            layer = json.load(f)
    doors = {tuple(c) for d in zone.get('doors', []) for c in d.get('cells', [])}
    needed = busy_of(world, name) | doors | {tuple(t['cell']) for t in zone.get('spots', [])}
    needed |= {(x, z) for x0, z0, x1, z1 in layer.get('named', []) for x in range(x0, x1 + 1) for z in range(z0, z1 + 1)}
    order = sorted(solid)
    boxes = [(room[i]['at'][0], room[i]['at'][2], *solid[i]) for i in order]
    # who FireRed seats keeps his seat under him: moved off his walked cell it stood in the table and he sat in the air (BUG-5e1a7c51)
    sat = {tuple(t['cell']) for t in zone.get('spots', []) if t.get('event') in layer.get('sits', ())}
    stays = {k for k, (x, z, _, _) in enumerate(boxes) if (math.floor(x), math.floor(z)) in sat}
    moves, shut, left = through.clear(cells, boxes, needed, outline(cells), doors, stays)
    room, floored_ = list(room), set()
    for k, (dx, dz) in moves.items():
        i = order[k]
        x, y, z = room[i]['at']
        room[i] = dict(room[i], at=[x + dx, y, z + dz])
        floored_ |= {c for c in through.stands_in(x + dx, z + dz, *solid[i]) if cells[c[1]][c[0]] == '#'}
    for x, z in shut:
        cells[z] = cells[z][:x] + '#' + cells[z][x + 1:]
    for k, on in left:
        log('world: %s: a thing stands where FireRed walks and needs to: %s' % (name, sorted(on)))
    return room, cells, floored_ | shut


def hall_cells(cells, x, z):
    """(the blocked cells of the hall below the harbour door at (x, z), the cells beside them that are marked walked but have only water and
    wall round them): together what FireRed's roof covers."""
    foot = block_from(cells, (x, z + 1))
    at = lambda u, v: cells[v][u] if 0 <= v < len(cells) and 0 <= u < len(cells[v]) else '#'
    beside = {(u + d, v) for u, v in foot for d in (1, -1)}
    return foot, {(u, v) for u, v in beside - foot if at(u, v) == '.'
                  and all(at(u + du, v + dv) in '#~' for du, dv in ((1, 0), (-1, 0), (0, 1), (0, -1)))}


def hall_block(zones, zone, door):
    """{zone's name: cells}: FireRed's whole shut block of the hall below the harbour door `door` of `zone`, with its end cells, followed
    down its own columns over the south join into the next place's shut cells (One Island: two of its three rows lie in Treasure Beach)."""
    foot, ends = hall_cells(zone.get('cells', []), *door['cells'][0])
    out = {zone['zone']: foot | ends}
    if not foot:
        return out
    top = min(z for _, z in foot)
    for join in zone.get('joins', []):
        other = zones.get(join['to'])
        if join['side'] != 'south' or not other:
            continue
        ox, oz = join['offset']
        more = set()
        for x in sorted({x for x, _ in foot | ends}):
            if (x, zone['height'] - 1) not in foot | ends:
                continue
            for z in range(zone['height'], top + HALL_DEEP):
                u, v = x - ox, z - oz
                if not (0 <= v < len(other['cells']) and 0 <= u < len(other['cells'][v]) and other['cells'][v][u] == '#'):
                    break
                more.add((u, v))
        if more:
            out[join['to']] = more
    return out


def harbour_feet(zone):
    """The cells a harbour's hall fills, south of its door (buildings()): FireRed draws its roof over the sea there. The walked cells beside it
    that nobody can reach were lawn at the pier's corners."""
    feet = set()
    for door in zone.get('doors', []):
        if door.get('dir') == 'south' and door.get('to', '').endswith('_harbor') and door.get('cells'):
            feet |= set().union(*hall_cells(zone.get('cells', []), *door['cells'][0]))
    return feet | {tuple(c) for c in zone.get('hall_over', ())}


HALL_DEEP = 4      # rows from the hall's first: Let's Go's ferry house is deeper than FireRed's cells (3.4 of them)


def hall_over(zones):
    """Marks on the place south of a harbour (`hall_over`) its cells that the hall stands over past the shared edge: they are sea, and no
    rock stands in them (One Island: Treasure Beach's rocks came up through the ferry's deck). `zones` is changed."""
    for zone in list(zones.values()):
        for door in zone.get('doors', []):
            if not (door.get('dir') == 'south' and door.get('to', '').endswith('_harbor') and door.get('cells')):
                continue
            foot, _ = hall_cells(zone.get('cells', []), *door['cells'][0])
            if not foot:
                continue
            x, z = door['cells'][0]
            high = zone['heights'][z][x] if 'heights' in zone else 0      # FireRed's hall is a deck at the door's height, in both places
            for name, block in hall_block(zones, zone, door).items():
                zones[name] = dict(zones[name], hall_deck=[[u, v, high] for u, v in sorted(block, key=lambda c: (c[1], c[0]))])
                if 'walls' in zones[name]:      # planks alone: no rock or wall piece of FireRed's shut cells stands on the deck
                    zones[name]['walls'] = [''.join(' ' if (u, v) in block else c for u, c in enumerate(row)) for v, row in enumerate(zones[name]['walls'])]
                if 'searocks' in zones[name]:
                    zones[name]['searocks'] = [c for c in zones[name]['searocks'] if tuple(c) not in block]
            across, top = [x for x, _ in foot], min(z for _, z in foot)
            for join in zone.get('joins', []):
                other = zones.get(join['to'])
                if join['side'] != 'south' or not other:
                    continue
                ox, oz = join['offset']
                cells = [[x - ox, z - oz] for z in range(max(top, zone['height']), top + HALL_DEEP) for x in range(min(across) - 1, max(across) + 2)
                         if 0 <= x - ox < other['width'] and 0 <= z - oz < other['height']]
                if cells:
                    zones[join['to']] = dict(other, hall_over=cells)


def sunk(laid, wet):
    """`laid` with the flooded cells `wet` as low as the water beside them and wearing its floor: they were walked or walled ground, and kept
    that height, a square of lawn standing in the sea."""
    if not wet or not laid.get('heights'):
        return laid
    cells = laid['cells']
    heights = [list(row) for row in laid['heights']]
    floor = [list(row) for row in laid.get('floor', [])]
    sea = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '~' and (x, z) not in wet]
    for x, z in wet:
        if not sea or not (0 <= z < len(cells) and 0 <= x < len(cells[z])):
            continue
        u, v = min(sea, key=lambda c: (abs(c[0] - x) + abs(c[1] - z), c[1], c[0]))
        heights[z][x] = laid['heights'][v][u]
        if floor:
            floor[z][x] = laid['floor'][v][u]
    out = dict(laid, heights=heights)
    if floor:
        out['floor'] = [''.join(row) for row in floor]
    return out


def flooded(cells, wet):
    """`cells` with the cells `wet` as water, for the ground that is laid."""
    return [''.join('~' if (x, z) in wet else c for x, c in enumerate(row)) for z, row in enumerate(cells)]


def halls_wet(zone):
    """`zone` with the cells under a harbour's hall as sea: the water's sheet is made from this, as the ground is (harbour_feet)."""
    feet = harbour_feet(zone)
    return sunk(dict(zone, cells=flooded(zone.get('cells', []), feet)), feet) if feet else zone


def boulder_blocks(zone):
    """[(cells, x, z, side)] of the rock ('r', with 'w' of the rocky shore) of a town or a route that stands free as one cell or a block of two by
    two, floor or water on every side and floor on one. A cell of the sea's rock ('w') on land (floor beside it, no water round it) is one too,
    whatever it touches."""
    cells, walls = zone.get('cells', []), zone.get('walls')
    if zone.get('kind') == 'cave':      # a cave: FireRed's drawn boulders alone, one beside the wall too (BUG-5e1a7c05)
        walked = lambda x, z: 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] not in '# ~'
        sides = ((1, 0), (-1, 0), (0, 1), (0, -1))
        left = [({(x + i, z + k) for i in range(wide) for k in range(deep)}, x, z, wide)
                for x, z, wide, deep in zone.get('boulders', ()) if cells[z][x] == '#']
        by_cell = {c: rock for rock in left for c in rock[0]}
        found = [rock for rock in left if any(walked(x + a, z + b) for x, z in rock[0] for a, b in sides)]
        for rock in found:      # and one behind it, in a corner of the wall (grows as it goes; BUG-5e1a7c2b): nearest the floor first
            for a, b in sides:
                for x, z in sorted(rock[0]):
                    other = by_cell.get((x + a, z + b))
                    if other and other not in found:
                        found.append(other)
        return found
    if not walls or zone.get('kind') not in ('town', 'route'):
        return []
    shut = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '#'}
    walked = lambda x, z: 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] not in '# ~'
    water = lambda x, z: 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] == '~'
    drawn = [({(x + i, z + k) for i in range(wide) for k in range(deep)}, x, z, wide) for x, z, wide, deep in zone.get('boulders', ())]
    found, seen = [], set()
    shut -= set().union(set(), *(group for group, _, _, _ in drawn))
    for start in sorted(shut, key=lambda c: (c[1], c[0])):
        if start in seen:
            continue
        group, todo = set(), [start]
        while todo:
            x, z = todo.pop()
            if (x, z) in shut and (x, z) not in group:
                group.add((x, z))
                todo += [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]
        seen |= group
        x0, z0 = start
        side = 1 if len(group) == 1 else 2
        letters = {walls[z][x] for x, z in group}
        if group != {(x0 + i, z0 + k) for i in range(side) for k in range(side)} or 'r' not in letters or letters - {'r', 'w'}:
            continue
        beside = [n for x, z in group for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)) if n not in group]
        if any(walked(*n) for n in beside) and all(walked(*n) or water(*n) for n in beside):
            found.append((group, x0, z0, side))
    taken = {c for group, _, _, _ in found for c in group}
    for x, z in sorted(shut - taken, key=lambda c: (c[1], c[0])):      # half a shell on a lawn (Memorial Pillar's five)
        if (walls[z][x] == 'w' and any(walked(x + a, z + b) for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)))
                and not any(water(x + a, z + b) for a in (-1, 0, 1) for b in (-1, 0, 1))):
            found.append(({(x, z)}, x, z, 1))
    posts = {(x + a, z) for x, z, way in zone.get('shut_ways', ()) if way == 'door' for a in (-1, 1)}      # a post stands there (mound_door)
    return [d for d in drawn + found if d[0] <= {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '#'} and not d[0] & posts]


def plate_cells(zone):
    """[the cells of each braille plate that lies in a floor]."""
    return [{(x + i, z) for i in range(wide)} for x, z, wide in zone.get('slabs', ())]


def under_boulders(zone):
    """The zone's `floor` with a lone boulder's cells wearing the floor beside it: their own letter is FireRed's rock, laid as lawn."""
    cells, floor = zone.get('cells', []), [list(row) for row in zone.get('floor', [])]
    laid = set()
    for group in [g for g, _, _, _ in boulder_blocks(zone)] + plate_cells(zone):
        beside = sorted(n for x, z in group for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)) if n not in group)
        worn = [floor[z][x] for x, z in beside if 0 <= z < len(cells) and 0 <= x < len(cells[z]) and (cells[z][x] not in '# ~' or (x, z) in laid)]
        for x, z in group if worn else ():
            floor[z][x] = max(sorted(set(worn)), key=worn.count)
            laid.add((x, z))
    return [''.join(row) for row in floor]


def boulder_heights(zone):
    """The zone's `heights` with a lone boulder's cells level with the walked ground beside them, the highest of it."""
    cells, heights = zone.get('cells', []), [list(row) for row in zone.get('heights', [])]
    if not heights:
        return heights
    laid = set()
    for group in [g for g, _, _, _ in boulder_blocks(zone)] + plate_cells(zone):
        high = max((heights[z + b][x + a] for x, z in group for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1))
                    if 0 <= z + b < len(cells) and 0 <= x + a < len(cells[z + b]) and (cells[z + b][x + a] not in '# ~' or (x + a, z + b) in laid)),
                   default=None)
        for x, z in group if high is not None else ():
            heights[z][x] = high
            laid.add((x, z))
    return heights


RUBBLE = ((0.56, 0.42, 0.62), (0.21, 0.2, 0.32), (0.2, 0.8, 0.32), (0.73, 0.8, 0.42))      # tile 0x283's four stones: (across, down, width) in cells


def mounds(zone, kind, pieces, log):
    """(pieces, files, shut cells they stand in) for the lone shut cells of a place whose dress names rocks for them (dress.json `lone`:
    Icefall's mounds, Seafoam's rocks): a shut cell with walked floor on all four sides wears one rock, shrunk to the cell, on the floor."""
    with open(DRESS, encoding='utf-8') as f:
        lone = json.load(f)['kinds'].get(kind, {}).get('lone')
    out, files, taken = [], set(), set()
    blocks = boulder_blocks(zone)      # outdoors: FireRed's lone boulder is one rock, no mass with a lawn on it
    if lone:      # the place's own rocks stand in its mounds; what FireRed draws as a boulder is one all the same, against a wall too
        drawn = {(x, z) for x, z, _, _ in zone.get('boulders', ())}
        blocks = [] if zone.get('kind') == 'cave' else [b for b in blocks if (b[1], b[2]) in drawn]      # a cave's: below
    for group, x0, z0, side in blocks:
        deep = max(z for _, z in group) - z0 + 1      # a tall boulder is one rock drawn out
        made = pieces.boulder(land_boulder(zone), x0 + z0, small=side == 1 and deep == 1)
        if not made:
            continue
        uri, used, wide, _ = made
        scale = round(side / wide, 4) if wide else 1
        floor = boulder_heights(zone)[z0][x0] / 100 if 'heights' in zone else 0.0
        out.append(dict(model=uri, at=[x0 + side / 2, round(floor - pieces.low.get(uri, 0) * scale, 4), z0 + deep / 2], turn=0,
                        scale=[scale, scale, round(scale * deep / side, 4)]))
        files |= {uri, *used}
        taken |= group
    for x, z, wide in zone.get('slabs', ()):      # FireRed's braille plates lying in a floor (BUG-5e1a7c22, 5e1a7c2a)
        uri, used, _, _ = pieces.by_rule('braille_slab', wide)
        floor = boulder_heights(zone)[z][x] / 100 if 'heights' in zone else 0.0
        out.append(dict(model=uri, at=[x + wide / 2, floor, z + 0.5], turn=0, scale=[1, 1, 1]))
        files |= {uri, *used}
        taken |= {(x + i, z) for i in range(wide)}
    for x, z in zone.get('worn_patches', ()):      # FireRed's worn earth on the sand: the middle of its three by two cells (BUG-5e1a7c34)
        uri, used, _, _ = pieces.by_rule('worn_patch')
        floor = zone['heights'][z + 1][x + 1] / 100 if 'heights' in zone else 0.0
        out.append(dict(model=uri, at=[x + 1.5, floor, z + 1.25], turn=0, scale=[1, 1, 1]))
        files |= {uri, *used}
    for x, z in zone.get('wall_pools', ()):      # Ruby Path's half-round pools, their straight side on the wall north of them (BUG-5e1a7c34)
        uri, used, _, _ = pieces.by_rule('wall_pool')
        floor = zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
        out.append(dict(model=uri, at=[x + 1.0, floor, float(z)], turn=0, scale=[1, 1, 1]))
        files |= {uri, *used}
    for x, z, wide in zone.get('wall_slabs', ()):      # and on a wall's face, at its foot; the wall stays
        uri, used, _, _ = pieces.by_rule('wall_braille' + ('_sapphire' if zone.get('zone') == 'dotted_hole_sapphire_room' else ''), wide)
        floor = zone['heights'][z + 1][x] / 100 if 'heights' in zone else 0.0
        out.append(dict(model=uri, at=[x + wide / 2, floor, z + 1.0], turn=0, scale=[1, 1, 1]))
        files |= {uri, *used}
    with open(DRESS, encoding='utf-8') as f:
        stone = json.load(f)['kinds'].get(kind, {}).get('stone')      # FireRed's own lumps, where they are not the kind's mound rock
    stone = stone if stone and zone.get('tileset') in stone['sets'] else None      # (Icefall's lumps are of its own ice)
    drawn = {(x, z) for x, z, _, _ in zone.get('boulders', ())} if stone else set()
    rubble = {tuple(c) for c in zone.get('rubble', ())}
    slate = {tuple(c) for c in zone.get('slate', ())}
    cells = zone.get('cells', []) if lone else []
    open_at = lambda x, z: 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] not in '# ~'
    stones = {(b[1], b[2]): b for b in boulder_blocks(zone)} if lone and zone.get('kind') == 'cave' else {}
    first_rock = len(out)
    for z, row in enumerate(cells):
        for x, c in enumerate(row):
            if (x, z) in taken or c != '#' or (x, z) not in stones and not all(open_at(x + dx, z + dz) for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                continue
            if zone.get('kind') == 'cave' and (x, z) not in stones and ledge_corner(cells, x, z):      # the ledge draws its own end (BUG-5e1a7c67)
                continue
            small = (x, z) in rubble
            if (x, z) in drawn or small and lone.get('boulder'):      # FireRed's rubble is four small stones of the place's own rock (R2)
                floor = boulder_heights(zone)[z][x] / 100 if 'heights' in zone else 0.0
                donor, skin = (stone['from'], [stone.get('skin')]) if (x, z) in drawn else (lone['from'], rock_skin(lone, (x, z) in slate))
                for k, (across, down, size) in enumerate(RUBBLE if small else ((0.5, 0.5, 1),)):
                    made = pieces.boulder(donor, x + z + k, *skin, small=small)
                    if not made:
                        log('world: %s: no boulder of %s, the lump at %s stays wall' % (zone['zone'], donor, [x, z]))
                        break
                    uri, used, wide, _ = made
                    scale = round(min(1, size / wide), 4) if wide else size
                    out.append(dict(model=uri, at=[x + across, round(floor - pieces.low.get(uri, 0) * scale, 4), z + down], turn=(x + z + k) % 4 * 90, scale=[scale] * 3))
                    files |= {uri, *used}
                    taken.add((x, z))
                continue
            group, side = stones[x, z][0::3] if (x, z) in stones else ({(x, z)}, 1)      # a block of two by two is one rock (BUG-5e1a7c44)
            word = 'boulder' if lone.get('boulder') else lone['parts'][(x + z) % len(lone['parts'])]
            if side > 1 and not lone.get('boulder'):      # a great peak: the tallest of the place's rocks
                word = max(lone['parts'], key=lambda part: pieces.tall.get((pieces.part(lone['from'], part) or [None])[0], 0))
            made = pieces.boulder(lone['from'], x + z, *rock_skin(lone, (x, z) in slate)) if lone.get('boulder') else pieces.part(lone['from'], word)
            if not made:
                log('world: %s: no %s of %s, the mound at %s stays wall' % (zone['zone'], word, lone['from'], [x, z]))
                continue
            uri, used, wide, _ = made
            scale = min(side, round(side / wide, 4)) if wide else side
            floor = boulder_heights(zone)[z][x] / 100 if 'heights' in zone else 0.0
            out.append(dict(model=uri, at=[x + side / 2, round(floor - pieces.low.get(uri, 0) * scale, 4), z + side / 2], turn=0, scale=[scale, scale, scale]))
            files |= {uri, *used}
            taken |= group
    lumps = {tuple(c) for c in zone.get('snow_lumps_on_floor', ())}
    snow, snow_files = snow_on(zone, out[first_rock:], pieces, lumps)
    out += snow
    files |= snow_files
    return out, files, taken


def snow_on(zone, rocks, pieces, lumps):
    """(pieces, files) of the snow on the rock rows `rocks` of a place FireRed draws icy (made_ice.SNOWED), else none: each rock's own
    top pushed out, stood by the rock's own row. A rock on a cell of `lumps` (FireRed's white lump with a blue foot; every rock on the
    snow) is white further down than a capped one (BUG-5e1a7c4b)."""
    out, files = [], set()
    if not zone.get('zone', '').startswith(made_ice.SNOWED):
        return out, files
    for row in rocks:
        deep = 'lump' if (math.floor(row['at'][0]), math.floor(row['at'][2])) in lumps else 'cap'
        uri, used, _, _ = pieces.snowed(row['model'], deep, row['scale'][0])
        out.append(dict(model=uri, at=list(row['at']), turn=row['turn'], scale=list(row['scale'])))
        files |= {uri, *used}
    return out, files


def rock_skin(lone, slate):
    """The skin argument, if any, a rock of the kind's own asks: `slate`, its cell is one FireRed draws slate (wall_kinds.slate), and the
    kind's grey stays there (BUG-5e1a7c4c: Navel Rock's base is dark on purpose)."""
    skin = lone.get('slate' if slate and 'slate' in lone else 'skin')
    return [skin] if skin else []


def top_rocks(zone, kind, pieces, tops, taken, marks=()):
    """(pieces, files) of the boulders on a made cave's tops: a shut cell three steps from the nearest cell that is not shut takes one of
    the kind's own (dress.json `lone`) where x + z is even, one farther in where x and z both are, sunk a tenth into its top; none where
    `taken`, nor on a cell of `marks` (marks_of(): FireRed draws a flat thing there, which keeps its cell, R15)."""
    with open(DRESS, encoding='utf-8') as f:
        row = json.load(f)['kinds'].get(kind, {})
    lone = row.get('lone')
    if not lone or zone.get('kind') != 'cave':
        return [], set()
    # a top's boulder wears the walls' rock where the kind takes it brighter than Let's Go's own (it stood black, BUG-5e1a7c4c)
    walls = [s for s in [(row.get('rock') or {}).get('skin')] if s]
    cells = zone['cells']
    walked = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c != '#']
    half = made_ground.surface(zone, tops)
    edge = made_ground.summit_edge(zone)
    slate = {tuple(c) for c in zone.get('slate', ())}
    out, files = [], set()
    snowy = zone.get('zone', '').startswith(made_ice.SNOWED)
    taken = set(taken) | {(x, z) for x, z, _ in marks}
    taken |= {tuple(c) for c in zone.get('fall_shut', ())}      # a fall's shut cells are water: a rock hung in it (BUG-5e1a7be2)
    for z, row in enumerate(cells):
        for x, c in enumerate(row):
            if c != '#' or (x, z) in taken or edge is not None and z > edge:      # no rock stands on a summit's flank
                continue
            steps = min((abs(x - a) + abs(z - b) for a, b in walked), default=0)
            if steps < 3 or (x + z) % 2 or (steps > 3 and x % 2):
                continue
            own = half[2 * x, 2 * z][0]
            # an outer turn's corner cell (lower ground on two sides that meet) is a round slope (rule R): its middle holds no rock
            lower = lambda a, b: half.get((2 * a, 2 * b), (own,))[0] < own
            if (lower(x - 1, z) or lower(x + 1, z)) and (lower(x, z - 1) or lower(x, z + 1)):
                continue
            # in the snow a lump stands on a whole top: the slope to lower ground beside takes half the cell, and the lump hung in the air
            if snowy and any(half.get((2 * a, 2 * b), (own,))[0] < own for a, b in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))):
                continue
            made = pieces.boulder(lone['from'], len(out), *(rock_skin(lone, (x, z) in slate) or walls)) if lone.get('boulder') else pieces.part(lone['from'], lone['parts'][len(out) % len(lone['parts'])])
            if not made:
                continue
            uri, used, wide, _ = made
            scale = min(1, round(1 / wide, 4)) if wide else 1
            out.append(dict(model=uri, at=[x + 0.5, round(half[2 * x, 2 * z][0] - 0.1 - pieces.low.get(uri, 0) * scale, 4), z + 0.5],
                            turn=(x + z) % 4 * 90, scale=[scale] * 3))
            files |= {uri, *used}
    # a rock on the snow is white down to its blue foot
    snow, snow_files = snow_on(zone, out, pieces, {(math.floor(r['at'][0]), math.floor(r['at'][2])) for r in out})
    return out + snow, files | snow_files


STRETCHED_MARKS = ('door_mat', 'blue_carpet', 'floor_blot', 'pebble_heap')      # one piece over a run of cells; every other mark is one a cell
ON_WALL = ('way_light',)      # laid on the wall north of its cell's edge, not on the cell's floor: never fitted into a level face


def marks_of(world, name):
    """[[x, z, mark]] of the place's cells FireRed draws a flat thing on, as layers/<name>.json holds them (layers/added/make.py, MARKS)."""
    path = os.path.join(world, 'layers', name + '.json')
    if not os.path.isfile(path):
        return []
    with open(path, encoding='utf-8') as f:
        return json.load(f).get('marks', [])


def level_box(faces, x, z, w, d, top, half_w, half_d, step=16):
    """(x0, z0, x1, z1) of the box inside the cells (x..x+w, z..z+d) over level `faces` at the height `top` that holds the largest share of a
    mark `2 * half_w` by `2 * half_d`, the largest such box, or None."""
    grid = [[False] * (w * step) for _ in range(d * step)]
    for face in faces:
        if any(abs(p[1] - top) > 0.03 for p in face):
            continue
        xs, zs, n = [p[0] for p in face], [p[2] for p in face], len(face)
        for j in range(max(0, int((min(zs) - z) * step)), min(d * step, math.ceil((max(zs) - z) * step))):
            pz = z + (j + 0.5) / step
            for i in range(max(0, int((min(xs) - x) * step)), min(w * step, math.ceil((max(xs) - x) * step))):
                px, inside = x + (i + 0.5) / step, False
                for k in range(n):
                    a, b = face[k], face[(k + 1) % n]
                    if (a[2] > pz) != (b[2] > pz) and px < a[0] + (pz - a[2]) / (b[2] - a[2]) * (b[0] - a[0]):
                        inside = not inside
                if inside:
                    grid[j][i] = True
    best, tall = None, [0] * (w * step)
    for j, row in enumerate(grid):
        tall = [h + 1 if g else 0 for h, g in zip(tall, row)]
        stack = []
        for i, h in enumerate(tall + [0]):
            start = i
            while stack and stack[-1][1] >= h:
                start, high = stack.pop()
                wide, deep = (i - start) / step, high / step
                score = min(1.0, wide / (2 * half_w), deep / (2 * half_d)), wide * deep
                if best is None or score > best[0]:
                    best = score, (x + start / step, z + (j + 1 - high) / step, x + i / step, z + (j + 1) / step)
            stack.append((start, h))
    if best is None:
        return None
    x0, z0, x1, z1 = best[1]
    return best[1] if min(x1 - x0, z1 - z0) >= LEVEL_LEAST else None


MARK_IN = 0.0625      # cells (one step of level_box's raster): how far a raised mark stands in from an edge of its level top


def level_at(faces, px, pz, top):
    """Whether a level face at the height `top` lies under the point (px, pz)."""
    for face in faces:
        if any(abs(p[1] - top) > 0.03 for p in face):
            continue
        inside = False
        for k in range(len(face)):
            a, b = face[k], face[(k + 1) % len(face)]
            if (a[2] > pz) != (b[2] > pz) and px < a[0] + (pz - a[2]) / (b[2] - a[2]) * (b[0] - a[0]):
                inside = not inside
        if inside:
            return True
    return False


def drawn_in(faces, box, top):
    """`box` (x0, z0, x1, z1) drawn in by MARK_IN on each side that is an edge: the ground just past it is not level at `top` (a brink,
    or a higher wall's foot)."""
    x0, z0, x1, z1 = box
    spots = [(k + 0.5) / 5 for k in range(5)]
    edge = lambda points: not all(level_at(faces, px, pz, top) for px, pz in points)
    west = edge([(x0 - 0.03, z0 + (z1 - z0) * t) for t in spots])
    east = edge([(x1 + 0.03, z0 + (z1 - z0) * t) for t in spots])
    north = edge([(x0 + (x1 - x0) * t, z0 - 0.03) for t in spots])
    south = edge([(x0 + (x1 - x0) * t, z1 + 0.03) for t in spots])
    return x0 + MARK_IN * west, z0 + MARK_IN * north, x1 - MARK_IN * east, z1 - MARK_IN * south


LEVEL_LEAST = 0.25      # cells: a level strip narrower than this holds no mark (the cell's ground is a ridge)


def largest_face(faces, x, z):
    """(box, (a, b), y) of the face of cell (x, z) with the most area seen from above, the highest of equals: its box, its slope (y rises a
    a cell east and b a cell south) and its height at the box's middle; None where the cell has no face."""
    found = None
    for face in faces:
        if not all(x - 0.001 <= p[0] <= x + 1.001 and z - 0.001 <= p[2] <= z + 1.001 for p in face):
            continue
        area = abs(sum(face[i][0] * face[(i + 1) % len(face)][2] - face[(i + 1) % len(face)][0] * face[i][2] for i in range(len(face)))) / 2
        rank = (round(area, 3), sum(p[1] for p in face) / len(face))
        if area > 0.01 and (found is None or rank > found[0]):
            found = rank, face
    if found is None:
        return None
    face = found[1]
    at = np.array([[p[0], p[2], 1.0] for p in face])
    a, b, c = np.linalg.lstsq(at, np.array([p[1] for p in face]), rcond=None)[0]
    xs, zs = [p[0] for p in face], [p[2] for p in face]
    box = (min(xs), min(zs), max(xs), max(zs))
    lift = max(p[1] - (a * p[0] + b * p[2] + c) for p in face)
    return box, (round(float(a), 3), round(float(b), 3)), float(a * (box[0] + box[2]) / 2 + b * (box[1] + box[3]) / 2 + c + max(0.0, lift))


def drawn_ground(rows, pieces):
    """The triangles of the ground as the dress rows of `rows` draw it, each stood where its row stands it."""
    return [t for r in rows if r.get('dress') and 'shown_when' not in r for part in pieces.triangles(r['model']) for t in unseen.stood(part, r)]


def ground_marks(zone, marks, tops, pieces, drawn=None):
    """(pieces, files) of the marks `marks`, each on the top of what its cell is drawn with (a rock's top or the floor): made by rule, walked
    over, in FireRed's own colours (R15). A mat a furnished rug already covers a cell of is that rug."""
    covered = {(cx, cz) for row in furniture_rows(zone) if row.get('rule') in ('rug', 'ball_mark')
               for x, z, w, d in [row['cells']] for cx in range(x, x + w) for cz in range(z, z + d)}
    kinds = {}
    for x, z, mark in marks:
        kinds.setdefault(mark, set()).add((x, z))
    if not kinds:
        return [], set()
    half = made_ground.surface(zone, tops)
    faces = [f for fs in made_ground.faces(zone, tops).values() for f in fs] if set(kinds) - set(STRETCHED_MARKS) else []
    out, files = [], set()
    for mark, cells in sorted(kinds.items()):
        if mark in STRETCHED_MARKS:      # FireRed's mat is wider than its door: the cell between two of its tiles is part of it
            filled = lambda c: c | {(x + 1, z) for x, z in c if (x + 2, z) in c} | {(x, z + 1) for x, z in c if (x, z + 2) in c}
            if mark == 'door_mat':      # FireRed's mat lies half below the room, where ours has no floor: it is laid on the row above
                floor, rows, laid = zone['cells'], len(zone['cells']), set()
                for run in made_tiled._touching(filled(cells)):      # a wall's end anywhere on a row of it takes that whole row up
                    walled = {z for x, z in run if 0 < z < rows and floor[z][x] == '#' and floor[z - 1][x] != '#'}
                    laid |= {(x, z - 1 if z in walled else z) for x, z in run}
                cells = laid
            if mark not in ('floor_blot', 'pebble_heap'):      # two blotches (or heaps of pebbles) a cell apart are two
                cells = filled(cells)
            runs = made_tiled._touching(cells)
        else:
            runs = [{c} for c in sorted(cells)]
        runs = [r for r in runs if not r & covered]      # a furnished rug stands for the whole mat
        plain_uri, used, _, _ = pieces.by_rule(mark)
        files |= {plain_uri, *used}
        for run in runs:
            uri = plain_uri
            xs, zs = [x for x, _ in run], [z for _, z in run]
            x, z, w, d = min(xs), min(zs), max(xs) - min(xs) + 1, max(zs) - min(zs) + 1
            top = max((half[i, j][0] for cx, cz in run for i in (2 * cx, 2 * cx + 1) for j in (2 * cz, 2 * cz + 1) if (i, j) in half), default=0.0)
            at, scale = [x + w / 2, round(top + 0.004, 4), z + d / 2], [w, 1, d]
            if mark not in STRETCHED_MARKS + ON_WALL:      # S3: never hanging over a rim: shrunk evenly into the level part of its own cells
                boxes = [b for _, b in made_gates.parts(mark, 1)]
                half_w = w * max(abs(v) for b in boxes for v in b[:2])
                half_d = d * max(abs(v) for b in boxes for v in b[4:])
                on = faces      # `drawn`: the triangles of the ground as drawn, whose courses lean over what the made faces call level
                if drawn:
                    on = [f for f in drawn if min(p[0] for p in f) < x + w and max(p[0] for p in f) > x and min(p[2] for p in f) < z + d and max(p[2] for p in f) > z]
                box = level_box(on, x, z, w, d, top, half_w, half_d)
                if box:
                    raised = any(isinstance(b, made_gates.Heap) for b in boxes)      # a lump stands in from the edge; a flat mark fills
                    x0, z0, x1, z1 = drawn_in(on, box, top) if raised else box
                    shrink = min(1.0, (x1 - x0) / (2 * half_w), (z1 - z0) / (2 * half_d))
                    if shrink < 1 or raised and (x0, z0, x1, z1) != (x, z, x + w, z + d):
                        at = [round((x0 + x1) / 2, 4), at[1], round((z0 + z1) / 2, 4)]
                    if shrink < 1:
                        scale = [round(w * shrink, 4), round(shrink, 4), round(d * shrink, 4)]
                elif lies := largest_face(faces, x, z):      # no level ground at all: it lies along the cell's largest face
                    (x0, z0, x1, z1), slope, height = lies
                    shrink = min(1.0, (x1 - x0) / (2 * half_w), (z1 - z0) / (2 * half_d))
                    at = [round((x0 + x1) / 2, 4), round(height + 0.006, 4), round((z0 + z1) / 2, 4)]
                    scale = [round(shrink, 4)] * 3
                    uri, used, _, _ = pieces.tilted(mark, *slope)
                    files |= {uri, *used}
            out.append(dict(model=uri, at=at, turn=0, scale=scale))
    return out, files


def stairwells(zone):
    """The cells under a stair that goes down (dress.json `furnished` rows with `sunk`): dressed() lays no floor and stands no wall there, so
    the steps below the floor are seen."""
    rows = furniture_rows(zone)
    return {(cx, cz) for row in rows if row.get('sunk') for x, z, w, d in [row['cells']] for cx in range(x, x + w) for cz in range(z, z + d)}


def furniture_cells(zone):
    """The shut cells furniture stands in (dress.json `furnished`: what hangs on a wall and a stair down take none), which are floor."""
    rows = furniture_rows(zone)
    cells = zone.get('cells', [])
    return {(cx, cz) for row in rows if not (row.get('wall') or row.get('sunk') or row.get('on')) for x, z, w, d in [row.get('takes', row['cells'])]
            for cz in range(z, z + d) for cx in range(x, x + w) if 0 <= cz < len(cells) and 0 <= cx < len(cells[cz]) and cells[cz][cx] == '#'}


def floored(cells, taken):
    """`cells` with the shut cells `taken` by furniture open: dressed() floors them and walls what lies behind them."""
    return [''.join('.' if (x, z) in taken else c for x, c in enumerate(row)) for z, row in enumerate(cells)]


def goods(zone, pieces, log):
    """(pieces, files, cells taken) for a market stall's goods: GOODS' thing on each cell, shrunk to the cell where wider (R15). Without the
    part the cells stay to dressed()'s wall block."""
    out, files, taken = [], set(), set()
    height = lambda x, z: zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
    for letter, asked in GOODS.items():
        cells = [(x, z) for z, row in enumerate(zone.get('walls') or []) for x, c in enumerate(row) if c == letter]
        made = cells and (pieces.by_rule(asked[1]) if asked[0] == 'by rule' else pieces.part(*asked))
        if not made:
            if cells:
                log('world: %s: no %s of %s for the stall\'s goods' % (zone.get('zone'), asked[1], asked[0]))
            continue
        uri, used, wide, _ = made
        scale = min(1, round(1 / wide, 4)) if wide else 1
        out += [dict(model=uri, at=[x + 0.5, height(x, z), z + 0.5], turn=0, scale=[scale, scale, scale]) for x, z in cells]
        files |= {uri, *used}
        taken |= set(cells)
    # two poles in a row carry the stall's cloth over the two rows behind them (FireRed's awning); it takes no cell
    poles = sorted((z, x) for z, row in enumerate(zone.get('walls') or []) for x, c in enumerate(row) if c == 'i')
    for (z, x), (other_z, other_x) in zip(poles[::2], poles[1::2]):
        if z != other_z:
            continue
        uri, used, _, _ = pieces.by_rule('awning', other_x - x + 1)
        out.append(dict(model=uri, at=[(x + other_x + 1) / 2, height(x, z), z - 0.25], turn=0, scale=[1, 1, 1]))
        files |= {uri, *used}
    return out, files, taken


def ring_rock(rises, beside):
    """{'rock': plates, 'wall': faces} of the rock past an edge: a plate on every cell of `rises` {(x, z): its height} and an upright face on every
    side whose neighbour (`beside(x, z)`: its height, None over water) lies lower, looking at it."""
    shapes = {'rock': [], 'wall': []}
    for (x, z), high in sorted(rises.items(), key=lambda i: (i[0][1], i[0][0])):
        shapes['rock'].append(((x, high, z), (x, high, z + 1), (x + 1, high, z + 1), (x + 1, high, z)))
        for n, left, right in (((x, z + 1), (x, z + 1), (x + 1, z + 1)), ((x, z - 1), (x + 1, z), (x, z)),
                               ((x + 1, z), (x + 1, z + 1), (x + 1, z)), ((x - 1, z), (x, z), (x, z + 1))):
            low = beside(*n)
            if low is not None and n not in rises:      # toward the zone: past a top the lean of the side beside it leaves a notch
                along = ((n[0] - 1, n[1]), (n[0] + 1, n[1])) if n[0] == x else ((n[0], n[1] - 1), (n[0], n[1] + 1))
                low = min([low] + [v for c in along if c not in rises and (v := beside(*c)) is not None])
            if low is not None and low < high - made_ground.EDGE:
                shapes['wall'].append(((left[0], low, left[1]), (right[0], low, right[1]), (right[0], high, right[1]), (left[0], high, left[1])))
    return {role: quads for role, quads in shapes.items() if quads}


BACKDROP_REACH = 12      # cells along a north edge: how far to each side play's camera sees past it


def backdrop(cells, tops):
    """The ring `cells` [(x, z, letter, height)] with the rock past the north edge raised to the highest of `tops` (the edge's floor height,
    column by column) within BACKDROP_REACH: the camera looks north, and from a mountain's terrace sky showed over the ring behind its low
    part (BUG-5e1a7bc7)."""
    w = len(tops)
    near = lambda x: max(tops[max(0, min(x - BACKDROP_REACH, w - 1)):max(0, min(x + BACKDROP_REACH, w - 1)) + 1])
    return [(x, z, letter, max(height, near(x)) if letter == 'r' and z < 0 else height) for x, z, letter, height in cells]


def bordered(zone, tile, zones, dress, housed=(), world=None, files=None):
    """(pieces, the sides that are water) past an added place's open edges: FireRed's border block (skirt.past), each cell of it dressed as a shut
    cell of its letter inside the place (dressed), over its own ground."""
    edge = made_ground.summit_edge(zone)      # south of a summit's floor the flank falls (surface) and no ring stands on it
    cells = [c for c in skirt.past(zone, zones) if edge is None or c[1] <= edge]
    reach = skirt.BORDER_REACH
    wide, deep = zone['width'] + 2 * reach, zone['height'] + 2 * reach
    grid, walls, heights = [['~'] * wide for _ in range(deep)], [[' '] * wide for _ in range(deep)], [[0] * wide for _ in range(deep)]
    sea = set()
    tops_, faced = made_ground.rock_field(made_ground.laid(zone, housed)) if zone.get('kind') in OPEN else ({}, {})
    w, h = zone['width'], zone['height']
    worn = {role: (donor, how) for donor, wear in dress.get('ground') or () for role, how in wear.items() if role in ('rock', 'wall')}
    own = bool(world) and {'rock', 'wall'} <= set(worn) and zone.get('kind') in OPEN      # the rock past an edge is a ground of its own
    if own:
        floor_of = lambda x: zone['heights'][0][x] / 100 if 'heights' in zone else 0.0
        cells = backdrop(cells, [max(floor_of(x), (tops_[x, 0] if (x, 0) in tops_ else faced[x, 0][0] if (x, 0) in faced else 0.0) - 1.0) for x in range(w)])
    sand, lane = made_ground.shut_sand(zone), set()
    for x, z, letter, height in cells:
        i, k = x + reach, z + reach
        near = min(max(x, 0), w - 1), min(max(z, 0), h - 1)
        if near in sand and (x == near[0] or z == near[1]):      # straight past a way out its sand runs on, with no plant (BUG-5e1a7bc4)
            letter = 'g'
            lane.add((x, z))
        if letter == 'r':      # past a top or a face the edge cell's height goes on (the ring's block stands a cell high)
            edge = min(max(x, 0), w - 1), min(max(z, 0), h - 1)
            last = tops_[edge] if edge in tops_ else faced[edge][0] if edge in faced else None
            if last is not None:
                height = max(last - 1.0, height)
        heights[k][i] = round(height * 100)
        if letter == '~':
            sea |= {side for side, past_it in (('west', x < 0), ('east', x >= zone['width']), ('north', z < 0), ('south', z >= zone['height'])) if past_it}
        else:
            grid[k][i], walls[k][i] = ('.', ' ') if letter == '.' else ('#', letter)
    ring = dict(kind=zone.get('kind'), width=wide, height=deep, cells=[''.join(r) for r in grid], walls=[''.join(r) for r in walls], heights=heights)
    # it wears no cut beside its own sides: the grass cliff's lengths stood on them with their fringe torn over the face (BUG-5e1a7bc1)
    faced_off = {(x + reach, z + reach) for x, z, letter, _ in cells if letter == 'r'} if own else set()
    if lane:      # (dressed() lays the side strips of a path by the floor's letters)
        ring.update(floor=[' ' * wide] * deep, floor_kinds={})
    stood = dressed(ring, dict(dress, wall_scale=dress.get('wall_scale', 1)), taken=faced_off)      # `wall_scale`: a tree on every cell of a wood
    moved = [dict(p, at=[round(p['at'][0] - reach, 4), p['at'][1], round(p['at'][2] - reach, 4)]) for p in stood]
    made, rock = [], set()      # one plate a cell and its sides
    if own:
        lift = lambda letter: dress.get('edges', {}).get(letter, {}).get('top', 0)
        ring_of = {(x, z): (letter, heights[z + reach][x + reach] / 100) for x, z, letter, _ in cells}
        rises = {c: round(high + 1.0, 4) for c, (letter, high) in ring_of.items() if letter == 'r'}
        laid = made_ground.laid(zone, housed)

        def beside(x, z):
            if (x, z) in ring_of:
                letter, high = ring_of[x, z]
                return None if letter == '~' else rises.get((x, z), high + lift(letter))
            if not (0 <= x < w and 0 <= z < h) or laid['cells'][z][x] == '~':
                return None
            if (x, z) in tops_ or (x, z) in faced:
                return tops_[x, z] if (x, z) in tops_ else faced[x, z][0]
            return laid['heights'][z][x] / 100 if 'heights' in laid else 0.0
        shapes = ring_rock(rises, beside)
        by_donor = {}
        for role in shapes:
            by_donor.setdefault(id(worn[role][0]), (worn[role][0], {}))[1][role] = worn[role][1]
        for donor, wear in by_donor.values():
            model = made_ground.model_of({role: shapes[role] for role in wear}, wear, donor[0])
            piece, theirs = made_piece(world, model, donor, zone)
            made.append(dict(piece, dress=True))
            if files is not None:
                files |= theirs
        rock = set(rises)
    floors = set(dress.get('floor', {}).values()) | {tile_ for tiles in (dress.get('floor_phases') or {}).values() for tile_ in tiles}
    moved = [p for p in moved if not (p['model'] in floors and (math.floor(p['at'][0]), math.floor(p['at'][2])) in rock)]
    path = dress.get('floor', {}).get('path', tile)
    plate, theirs, plated = ring_ground(world, zone, dress, [(x, z, 'path' if (x, z) in lane else added_cells.PLAIN.get(zone.get('kind'), 'ground'), y)
                                                             for x, z, letter, y in cells if letter != '~' and (x, z) not in rock])
    if files is not None:
        files |= theirs
    moved = [p for p in moved if not (p['model'] in floors and (math.floor(p['at'][0]), math.floor(p['at'][2])) in plated)] + plate
    under = [dict(model=path if (x, z) in lane else tile, at=[x + 0.5, y, z + 0.5], turn=0, scale=[1, 1, 1], dress=FLOOR) for x, z, letter, y in cells
             if letter not in '.~' and (x, z) not in rock and (x, z) not in plated]
    return phased(under, dress) + made + moved, [side for side in skirt.SIDES if side in sea]


def ring_ground(world, zone, dress, ring):
    """(the pieces, their files, the cells they cover) of the ground past an outdoor place's open edges, `ring` [(x, z, kind, height)], made by
    the maker of the place's own ground: its pictures go by the place in the zone, so no seam shows where the two meet (a tile a cell starts
    its pictures anew in each: BUG-5e1a7bfc). ([], set(), set()) where the dress wears no ground for a cell's kind: that cell keeps its tile."""
    if not world or zone.get('kind') not in OPEN:
        return [], set(), set()
    chosen = {}
    for donor, wear in dress.get('ground') or ():
        chosen.update({role: (donor, how) for role, how in wear.items()})
    by_donor, plated = {}, set()
    for x, z, kind, y in ring:
        found = wear_of(chosen, kind)
        if found:
            shapes, wear = by_donor.setdefault(id(found[0]), (found[0], {}, {}))[2], by_donor[id(found[0])][1]
            wear[kind] = found[1]
            # (a way's cells in halves, so the earth is whole inside its rim)
            step = 0.5 if kind == 'path' else 1
            shapes.setdefault(kind, []).extend([(a, y, b), (a, y, b + step), (a + step, y, b + step), (a + step, y, b)]
                                               for a in ((x, x + 0.5) if kind == 'path' else (x,)) for b in ((z, z + 0.5) if kind == 'path' else (z,)))
            plated.add((x, z))
    # the rim of the zone's own ground and of the ground past it together: a way runs on over the edge
    half = made_ground.surface(made_ground.laid(zone), made_ground.tops_of(dress))
    for x, z, kind, y in ring:
        for i in (2 * x, 2 * x + 1):
            for j in (2 * z, 2 * z + 1):
                half[i, j] = round(y, 4), kind
    rim = made_ground.path_rim(half)
    pieces_, files = [], set()
    for donor, wear, shapes in by_donor.values():
        piece, theirs = made_piece(world, made_ground.model_of(shapes, wear, donor[0], rim), donor, zone)
        pieces_.append(dict(piece, dress=FLOOR))
        files |= theirs
    return pieces_, files, plated


def carried(zone, under, tile, zones=None, dress=None, housed=(), world=None, files=None):
    """(pieces, the sides that are water) of an outdoor zone's ground carried past its open edges (skirt.py); `under`: the cells its own model's
    ground covers, `tile`: the piece of one cell of ground, `housed`: the cells a building stands on, floor where the ground was laid."""
    if 'width' not in zone or 'height' not in zone:
        return [], []
    if zone.get('border') and dress:
        return bordered(zone, tile, zones, dress, housed, world, files)
    cells, sea = skirt.skirt(zone, skirt.open_sides(zone, under, zones), zones=zones)
    return [dict(model=tile, at=[x + 0.5, y, z + 0.5], turn=0, scale=[1, 1, 1]) for x, z, y in cells], sea


STEP_FACE = 1.2      # cells a piece of carried ground hangs down its sides: more than one level of the ground, so no step shows the sky


FOOT_SINK = 0.2      # cells a cliff length stands under its floor: the sea's sheet lies 0.12 under the ground


TOP_UNDER = 0.005      # cells a cliff length's top stays under the ground laid on the rock: at one height the two fought


def ground_tile(own, materials, pictures, world):
    """(the piece's path, its files) of one cell of the zone's own ground, about its middle; (None, set()) where it has none."""
    flat = dict(cells=['...'] * 3, heights=[[0] * 3] * 3)
    model = made_land.islet(own, [(1, 1)], flat, deep=STEP_FACE)
    if not model:
        return None, set()
    data, _ = zone_glb(model, materials, pictures, 'piece', {'piece': (1.5, 1.5, 1, 1)})
    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
    write(os.path.join(world, uri), data)
    return uri, {uri, *worn(data)}


def plain_dress(world):
    """(the dress made by rule, its files): a flat floor tile and a wall block of one cell in colours of ours, until a kind's dress names Let's Go's."""
    uris, files = {}, set()
    for kind in ('dress_floor', 'dress_wall'):
        shape, settings, folder = made_gates.own(kind, 1)
        data, _ = zone_glb(shape, settings, Pictures(world, folder), 'piece', {'piece': (0, 0, 1, 1)})
        shutil.rmtree(folder, ignore_errors=True)
        uris[kind] = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
        write(os.path.join(world, uris[kind]), data)
        files |= {uris[kind], *worn(data)}
    return dict(floor={'ground': uris['dress_floor']}, wall=uris['dress_wall']), files


DRESS = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'dress.json')      # which of Let's Go's pieces each kind of added place wears


def repeat_of(triangles_, material):
    """How many times `material`'s picture goes over one cell (the middle of its faces' ratios), 1 where none says."""
    said_ = []
    for m, (a, b, c), (p, q, r) in triangles_:
        if m == material:
            e, f = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
            area = math.sqrt((e[1] * f[2] - e[2] * f[1]) ** 2 + (e[2] * f[0] - e[0] * f[2]) ** 2 + (e[0] * f[1] - e[1] * f[0]) ** 2)
            picture = abs((q[0] - p[0]) * (r[1] - p[1]) - (r[0] - p[0]) * (q[1] - p[1]))
            if area > 1e-6 and picture > 1e-9:
                said_.append(math.sqrt(picture / area))
    return round(sorted(said_)[len(said_) // 2], 4) if said_ else 1.0


BOUGH_ROOT = 0.5      # cells: a bough is of the trunk its nearest corner is nearest to, and lies this near it (Route 1's fir: within 0.10)
TRUNK_TALL = 3.0      # cells: in a forest of one material, a cluster this high and twice as high as it is wide is a trunk
LEAF_LOW = 0.4      # of a trunk's height: a tree whose lowest leaf starts higher is a pole with a tuft


def clusters_of(faces):
    """[the faces of each cluster (triangles that share a corner)] of `faces` (as one_tree() lists them)."""
    at, root = {}, list(range(len(faces)))

    def find(n):
        while root[n] != n:
            root[n] = root[root[n]]
            n = root[n]
        return n
    for n, f in enumerate(faces):
        for p in f[4]:
            key = tuple(round(c, 2) for c in p)
            if key in at:
                root[find(n)] = find(at[key])
            else:
                at[key] = n
    clusters = {}
    for n, f in enumerate(faces):
        clusters.setdefault(find(n), []).append(f)
    return list(clusters.values())


def cluster_size(cluster):
    return tuple(round(max(p[i] for f in cluster for p in f[4]) - min(p[i] for f in cluster for p in f[4]), 1) for i in range(3))


def whole_tree(faces):
    """The faces of one tree of a forest merged into one material (Viridian Forest's tree08_01: trunks and leaf clusters, none joined): a trunk of
    the commonest shape with every cluster of leaves that is its own (no other trunk's axis lies nearer the cluster's middle, and it lies within half
    the trunk's height), each taken whole, as (faces, the axis x, z). A trunk with no leaf from LEAF_LOW of its height down is bare below its tuft and
    is not taken; None where no trunk is."""
    clusters = clusters_of(faces)
    span = lambda c, i: (min(p[i] for f in c for p in f[4]), max(p[i] for f in c for p in f[4]))
    middle = lambda c: (sum(span(c, 0)) / 2, sum(span(c, 2)) / 2)
    trunks, shapes = [], {}
    for n, c in enumerate(clusters):
        w, h, d = cluster_size(c)
        if h >= TRUNK_TALL and h >= 2 * max(w, d):
            trunks.append(n)
            shapes[w, h, d] = shapes.get((w, h, d), 0) + 1
    own = {n: [] for n in trunks}
    for m, c in enumerate(clusters):
        if trunks and m not in own:
            mx, mz = middle(c)
            off, n = min((math.hypot(middle(clusters[n])[0] - mx, middle(clusters[n])[1] - mz), n) for n in trunks)
            foot, top = span(clusters[n], 1)
            if off <= (top - foot) / 2:
                own[n].append(c)
    for n in sorted(trunks, key=lambda n: -shapes[cluster_size(clusters[n])]):
        foot, top = span(clusters[n], 1)
        if own[n] and min(span(c, 1)[0] for c in own[n]) <= foot + LEAF_LOW * (top - foot):
            return (clusters[n] + [f for c in own[n] for f in c], *middle(clusters[n]))
    return None


TREES_BACK = 4      # cells south of a walked cell that stand no tree, only the forest's cover


def cover_at(cover, x, z):
    """[(piece, lift, dx, dz, half its width, turn)] of a forest's low cover (forest_cover) on the wood cell (x, z): the patch of Let's Go's
    repeats every `period` cells, each repeat a quarter turn or more round."""
    n = cover['period']
    quarters = (x // n * 3 + z // n) % 4
    i, j = x % n, z % n
    for _ in range(quarters):
        i, j = j, n - 1 - i
    out = []
    for uri, up, dx, dz, reach in cover['cells'].get((i, j), ()):
        for _ in range(quarters):
            dx, dz = 1 - dz, dx
        out.append((uri, up, dx, dz, reach, quarters * 90))
    return out


# the lamps of a Trainer Tower floor's stand, a floor: how many in FireRed's upper and lower row of dots
TOWER_LAMPS = {1: (0, 1), 2: (0, 2), 3: (1, 2), 4: (2, 2), 5: (3, 2), 6: (3, 3), 7: (4, 3), 8: (4, 4)}
STAND_FRONT = 0x382      # the middle of the stand's front row (FireRed's trainer_tower tiles)


def tower_lamps(world, zone, tiles):
    """(the orange lamps on a Trainer Tower floor's stand, their files): as many as its floor, on the counter's top in the row behind its front
    (FireRed draws 1 to 8 dots there; BUG-5e1a7b85)."""
    named = re.fullmatch(r'trainer_tower_([1-8])f', str(zone.get('zone')))
    front = [(x, z) for z, row in enumerate(tiles or ()) for x, tile in enumerate(row) if tile == STAND_FRONT]
    if not named or not front:
        return [], set()
    shape, settings, folder = made_gates.own('floor_lamp', 1)
    data, _ = zone_glb(shape, settings, Pictures(world, folder), 'piece', {'piece': (0, 0, 1, 1)})
    shutil.rmtree(folder, ignore_errors=True)
    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
    write(os.path.join(world, uri), data)
    x, z = front[0]
    out = [dict(model=uri, at=[round(x + 0.5 + (i - (many - 1) / 2) * 0.45, 4), made_rooms.COUNTER, z - 1 + down], turn=0, scale=[1, 1, 1], ours=True)      # not `dress`: a second dress takes those out
           for many, down in zip(TOWER_LAMPS[int(named[1])], (0.3, 0.7)) for i in range(many)]
    return out, {uri, *worn(data)}


def shapeless(data):
    """Whether every corner of the .glb `data` reads one point of its second coordinates: a card that takes its shape from a picture has none
    there and is drawn as the flat polygon it is."""
    n = struct.unpack_from('<I', data, 12)[0]
    j, body = json.loads(data[20:20 + n]), data[28 + n:]
    spans = []
    for mesh in j.get('meshes', ()):
        for primitive in mesh['primitives']:
            at = primitive['attributes'].get('TEXCOORD_1')
            if at is None:
                return False
            a = j['accessors'][at]
            view = j['bufferViews'][a['bufferView']]
            start = view.get('byteOffset', 0) + a.get('byteOffset', 0)
            points = [struct.unpack_from('<2f', body, start + i * view.get('byteStride', 8)) for i in range(a['count'])]
            spans.append(max(max(p[i] for p in points) - min(p[i] for p in points) for i in (0, 1)))
    return bool(spans) and max(spans) < 0.01


def forest_cover(romfs, world, work, asked):
    """(the low cover of a forest as Let's Go lays it, its files) from `asked` (dress.json `cover`): every clump of `materials` no taller than
    `low` cells in the `window` [x, z, cells a side] of the zone `from`, each a piece of its own at its own place in its cell, set on the floor.
    ({"period", "cells": {(i, j): [(piece, lift, dx, dz, half its width)]}}, files); None where the world or the model holds none."""
    source = edge_source(romfs, world, work, dict(asked, material=asked['materials'][0]))
    if not source:
        return None, set()
    model, settings, texdir = source[:3]
    x0, z0, n = asked['window']
    with open(os.path.join(world, 'zones', asked['from'] + '.json'), encoding='utf-8') as f:
        ox, oz = json.load(f).get('origin') or (0, 0)      # the window is in the zone's own cells; the model's lie at its origin
    x0, z0 = x0 + ox, z0 + oz
    pictures, cells, files = Pictures(world, texdir), {}, set()
    for material in asked['materials']:
        index = next((i for i, m in enumerate(model['materials']) if m['name'] == material), None)
        if index is None:
            continue
        faces, runs = runs_of(model, model['groups'], index)
        for run in sorted(runs, key=min):
            points = [p for k in run for p in faces[k][3]]
            span = [(min(p[a] for p in points), max(p[a] for p in points)) for a in range(3)]
            mx, mz = sum(span[0]) / 2, sum(span[2]) / 2
            i, j = math.floor(mx) - x0, math.floor(mz) - z0
            if not (0 <= i < n and 0 <= j < n) or span[1][1] - span[1][0] > asked['low']:
                continue
            cut, (cx, cz), bottom = alone(model, faces, run)
            data, _ = zone_glb(cut, settings, pictures, 'piece', {'piece': (cx, cz, 1, 1)})
            if shapeless(data):      # a flat green polygon with straight edges on the lawn under a fir (BUG-5e1a7bef)
                continue
            uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
            write(os.path.join(world, uri), data)
            files |= {uri, *worn(data)}
            half = max(span[0][1] - span[0][0], span[2][1] - span[2][0]) / 2
            cells.setdefault((i, j), []).append((uri, round(0.014 - bottom, 4), round(mx - math.floor(mx), 4), round(mz - math.floor(mz), 4), round(half, 4)))
    let_go(source)
    return (dict(period=n, cells=cells) if cells else None), files


def forest_rooms(wood, wide, deep, low=frozenset()):
    """(the cells of a wood that stand a big tree, those that stand a small one). A cell's room is the steps (a diagonal counts one) to the nearest
    cell that is no tree cell; the grid's edge is none. Big trees stand where the room is 2 or more, never beside each other; every other tree cell with no big trunk within
    one cell stands a small one. No tree stands on a cell of `low`."""
    around = lambda x, z, reach: ((x + dx, z + dz) for dx in range(-reach, reach + 1) for dz in range(-reach, reach + 1))
    roomy = [c for c in sorted(wood - low, key=lambda c: (c[1], c[0])) if all(n in wood for n in around(*c, 1) if 0 <= n[0] < wide and 0 <= n[1] < deep)]
    big = set()
    for reach in (2, 1):
        for c in roomy:
            if not any(n in big for n in around(*c, reach)):
                big.add(c)
    return big, {c for c in wood - low if not any(n in big for n in around(*c, 1))}


def commonest_cluster(faces):
    """The faces of one cluster of `faces`, of the shape most often found among those low and at least a cell wide (a bush: not a stray leaf,
    not a column of them)."""
    shapes = {}
    for cluster in clusters_of(faces):
        shapes.setdefault(cluster_size(cluster), []).append(cluster)
    bushes = [v for k, v in shapes.items() if k[1] <= 1.5 and max(k[0], k[2]) >= 1] or list(shapes.values())      # low and a cell wide
    return max(bushes, key=len)[0]


def one_tree(model, trunk, crown):
    """(a model of one tree alone, the middle of its trunk in cells (x, z), its lowest height) from a forest merged into one mesh: the first trunk
    (triangles that share a corner) of material `trunk`, with every whole bough of `crown` (faces that share a corner) that is its own; None where there is none."""
    index = {m['name']: i for i, m in enumerate(model['materials'])}
    faces = []      # (mesh, poly, face corners, material, points in cells)
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        if not any(p['material'] in (index.get(trunk), index.get(crown)) for p in mesh['polys']):
            continue
        _, cols = gf2glb.decoded(mesh)
        for k, poly in enumerate(mesh['polys']):
            if poly['material'] not in (index.get(trunk), index.get(crown)):
                continue
            for t in range(0, len(poly['faces']) - 2, 3):
                face = poly['faces'][t:t + 3]
                points = [[c / UNITS for c in placed(model['bones'], group['bone'], cols[0][v][:3])] for v in face]
                faces.append((group['mesh'], k, list(face), poly['material'], points))
    trunks = [f for f in faces if f[3] == index.get(trunk)]
    if not trunks:
        return None
    near = lambda p: tuple(round(c, 2) for c in p)
    at = {}
    for n, f in enumerate(trunks):
        for p in f[4]:
            at.setdefault(near(p), []).append(n)
    crowns = [f for f in faces if f[3] == index.get(crown)]
    # a forest of one material takes its tree below (whole_tree); else each bough goes whole to the trunk nearest its nearest corner
    boughs = [] if trunk == crown else clusters_of(crowns)
    middles = [tuple((min(p[i] for f in c for p in f[4]) + max(p[i] for f in c for p in f[4])) / 2 for i in (0, 2)) for c in clusters_of(trunks)]
    far = lambda bough, m: min(math.hypot(p[0] - m[0], p[2] - m[1]) for f in bough for p in f[4])
    nearest = [(*min((far(bough, m), n) for n, m in enumerate(middles)), bough) for bough in boughs]
    # a crown wider than that wears its leaf cards out to its own half width (the Safari's round tree: a shell three cells wide, its cards a
    # cell off the trunk; without them it was a smooth green egg, BUG-5e1a7c52)
    reach = {}
    for away, at_, bough in nearest:
        if away <= BOUGH_ROOT:
            wide = max(max(p[i] for f in bough for p in f[4]) - min(p[i] for f in bough for p in f[4]) for i in (0, 2))
            reach[at_] = max(reach.get(at_, BOUGH_ROOT), wide / 2)
    rooted = [(middles[at_], bough) for away, at_, bough in nearest if away <= reach.get(at_, BOUGH_ROOT)]
    first, left = None, set(range(len(trunks)))
    for start in sorted(left, key=lambda n: (trunks[n][4][0][2], trunks[n][4][0][0])):      # trunk by trunk, until one wears the crown
        if start not in left:
            continue
        seen, todo = {start}, [start]
        while todo:
            for p in trunks[todo.pop()][4]:
                for n in at[near(p)]:
                    if n not in seen:
                        seen.add(n)
                        todo.append(n)
        left -= seen
        one = [trunks[n] for n in seen]
        points = [p for f in one for p in f[4]]
        mx, mz = ((min(p[i] for p in points) + max(p[i] for p in points)) / 2 for i in (0, 2))
        worn_ = [f for m, bough in rooted if math.hypot(m[0] - mx, m[1] - mz) < 0.05 for f in bough]
        if trunk == crown:
            first = first or (one + worn_, mx, mz)
        # a tree is a trunk with its crown over it: what reaches no higher than the trunk is a sprig at its foot
        if worn_ and (trunk == crown or max(p[1] for f in worn_ for p in f[4]) > max(p[1] for p in points)):
            first = (one + worn_, mx, mz)
            break
    if not first:
        return None
    one, mx, mz = first
    found = whole_tree(trunks) if trunk == crown else None
    if found:
        one, mx, mz = found
    elif trunk == crown:      # one material with no trunk among its clusters: one cluster, of the commonest shape
        one = commonest_cluster(trunks)
        points = [p for f in one for p in f[4]]      # stood by its own middle, not the first cluster's
        mx, mz = ((min(p[i] for p in points) + max(p[i] for p in points)) / 2 for i in (0, 2))
    kept = {}
    for mesh_, poly, face, *_ in one:
        kept.setdefault((mesh_, poly), []).extend(face)
    meshes = [dict(mesh, polys=[dict(p, faces=kept[i, k]) for k, p in enumerate(mesh['polys']) if (i, k) in kept]) for i, mesh in enumerate(model['meshes'])]
    return dict(model, meshes=meshes, whole=bool(found)), (mx, mz), min(p[1] for f in one for p in f[4])


def runs_of(model, groups, material=None):
    """(the faces of `groups` of `model` (of the material numbered `material` alone, where given) as (mesh, poly, face corners, points in
    cells), [the runs of them that share corners, each a set of their numbers])."""
    faces = []
    for group in groups:
        mesh = model['meshes'][group['mesh']]
        if material is not None and not any(p['material'] == material for p in mesh['polys']):
            continue
        _, cols = gf2glb.decoded(mesh)
        for k, poly in enumerate(mesh['polys']):
            if material is None or poly['material'] == material:
                for t in range(0, len(poly['faces']) - 2, 3):
                    face = poly['faces'][t:t + 3]
                    faces.append((group['mesh'], k, list(face), [[c / UNITS for c in placed(model['bones'], group['bone'], cols[0][v][:3])] for v in face]))
    near = lambda p: tuple(round(c, 2) for c in p)
    at = {}
    for n, f in enumerate(faces):
        for p in f[3]:
            at.setdefault(near(p), []).append(n)
    runs, seen = [], set()
    for start in range(len(faces)):
        if start in seen:
            continue
        run, todo = {start}, [start]
        while todo:
            for p in faces[todo.pop()][3]:
                for n in at[near(p)]:
                    if n not in run:
                        run.add(n)
                        todo.append(n)
        seen |= run
        runs.append(run)
    return faces, runs


def alone(model, faces, run):
    """(the faces `run` of `faces` as a model of their own, its middle (x, z) in cells, its lowest height)."""
    one = [faces[n] for n in sorted(run)]
    points = [p for f in one for p in f[3]]
    mx, mz = ((min(p[i] for p in points) + max(p[i] for p in points)) / 2 for i in (0, 2))
    kept = {}
    for mesh_, poly, face, _ in one:
        kept.setdefault((mesh_, poly), []).extend(face)
    meshes = [dict(mesh, polys=[dict(p, faces=kept[i, k]) for k, p in enumerate(mesh['polys']) if (i, k) in kept]) for i, mesh in enumerate(model['meshes'])]
    return dict(model, meshes=meshes), (round(mx, 4), round(mz, 4)), round(min(p[1] for p in points), 4)


def one_piece(model, material):
    """(the faces of the smallest run of `material`'s triangles that share corners, as a model of their own, its middle (x, z) in cells, its
    lowest height), from a model with many such in one mesh; None where it has none."""
    index = next((i for i, m in enumerate(model['materials']) if m['name'] == material), None)
    if index is None:
        return None
    faces, runs = runs_of(model, model['groups'], index)
    return alone(model, faces, min(runs, key=len)) if runs else None


BOULDER_WIDE, BOULDER_HIGH = (0.6, 1.6), (0.45, 2.0)      # cells: what stands as one rock
SEA_ROCK_OVER = (2.0, 3.5)      # cells: how far the donor's one whole sea rock of middle size reaches over the water


def over_water(faces, run):
    """The corners of the run that stand out of the water (the donor's water is at height 0)."""
    return [p for n in run for p in faces[n][3] if p[1] > -0.02]


def whole_rock(faces, runs):
    """The number of the tallest free-standing sea rock of middle size among `runs` (runs_of()), by what shows over the water; None."""
    best = None
    for k, run in enumerate(runs):
        up = over_water(faces, run)
        if not up or not SEA_ROCK_OVER[0] <= max(max(p[i] for p in up) - min(p[i] for p in up) for i in (0, 2)) <= SEA_ROCK_OVER[1]:
            continue
        top = max(p[1] for p in up)
        if best is None or top > best[0]:
            best = top, k
    return best and best[1]


def water_at(rock, sheet):
    """The height of the donor's water about the rock: the middle height of the `sheet` faces with a corner within its reach, or None."""
    reach = [(min(p[i] for p in rock) - RING_REACH, max(p[i] for p in rock) + RING_REACH) for i in (0, 2)]
    near = sorted(p[1] for f in sheet if any(all(low <= p[i] <= high for i, (low, high) in zip((0, 2), reach)) for p in f[3]) for p in f[3])
    return near[len(near) // 2] if near else None


def _plan(p):
    return p[0], p[2]


def ring_rows(model, faces, run):
    """A foam ring's rows by the band's own v: ([the waterline row's edges, (x, z) ends], {(mesh, corner): point} of the outer row)."""
    line, outer = [], {}
    for n in run:
        mesh, _, ids, points = faces[n]
        if mesh >= len(model['meshes']):
            continue
        _, cols = gf2glb.decoded(model['meshes'][mesh])
        rows = [(i, _plan(p), p, cols[3][i][1]) for i, p in zip(ids, points)]
        outer.update({(mesh, i): p for i, _, p, v in rows if v < 0.35})
        on = [at for _, at, _, v in rows if 0.45 < v < 0.7]
        line += [(a, b) for a, b in zip(on, on[1:] + on[:1]) if a != b]
    return line, outer


def _from_line(point, line):
    """(how far `point` lies from the nearest of the edges `line` across the water, the nearest place on them)."""
    px, pz = _plan(point)
    best = None
    for (ax, az), (bx, bz) in line:
        dx, dz = bx - ax, bz - az
        t = max(0.0, min(1.0, ((px - ax) * dx + (pz - az) * dz) / (dx * dx + dz * dz)))
        at = ax + dx * t, az + dz * t
        far = math.hypot(px - at[0], pz - at[1])
        if best is None or far < best[0]:
            best = far, at
    return best


def ring_widths(model):
    """{how far a ring of Let's Go's sea model lies across at the waterline: how wide its strip is on the water}, over its rings round a
    rock (a shore's open strip is none)."""
    found = {}
    for i, material in enumerate(model['materials']):
        if not (material.get('shader') or '').startswith(made_water.BAND):
            continue
        faces, runs = runs_of(model, model['groups'], i)
        for run in runs:
            line, outer = ring_rows(model, faces, run)
            if not line or not outer:
                continue
            xs, zs = ([p[k] for edge in line for p in edge] for k in (0, 1))
            middle, across = ((min(xs) + max(xs)) / 2, (min(zs) + max(zs)) / 2), max(max(xs) - min(xs), max(zs) - min(zs))
            turns = sorted(math.atan2(p[2] - middle[1], p[0] - middle[0]) for p in outer.values())
            if across > 6 or max(b - a for a, b in zip(turns, turns[1:] + [turns[0] + 2 * math.pi])) > 1.7:
                continue
            found.setdefault(round(across, 2), []).append(sorted(_from_line(p, line)[0] for p in outer.values())[len(outer) // 2])
    return {across: round(sorted(wide)[len(wide) // 2], 2) for across, wide in found.items()}


def strip_of(table, across):
    """The strip of Let's Go's smallest rock no smaller than `across` (ring_widths' table; the largest where ours is larger), the middle
    one of the rings of that size. Not simply the nearest: Let's Go's little rock of about 1 cell wears a thinner strip (0.16) than its
    1.3 one (0.28), and a single of ours (1.17) is to wear the latter (design section 9.2)."""
    near = min((size for size in table if size >= across), default=max(table))
    wide = sorted(w for size, w in table.items() if near <= size <= near + 0.25)
    return wide[len(wide) // 2]


def widened(model, faces, run, wide):
    """`model` (`alone`'s cut of the ring `run`) with the outer row lying `wide` cells out from the waterline row; no other corner moves."""
    line, outer = ring_rows(dict(model, meshes=model['meshes']), faces, run)
    meshes = list(model['meshes'])
    for m in {mesh for mesh, _ in outer}:
        _, cols = gf2glb.decoded(meshes[m])
        moved = [list(p[:3]) for p in cols[0]]
        for (mesh, i), point in outer.items():
            if mesh != m:
                continue
            far, at = _from_line(point, line)
            if far > 1e-6:
                moved[i][0] += (at[0] + (point[0] - at[0]) * wide / far - point[0]) * UNITS
                moved[i][2] += (at[1] + (point[2] - at[1]) * wide / far - point[2]) * UNITS
        meshes[m] = dict(meshes[m], _pos=[tuple(p) for p in moved])
    return dict(model, meshes=meshes)


RING_REACH = 0.6      # cells: how far out of a sea rock's own reach its white ring lies (Let's Go's lies 0.2 m out)


def ring_round(rock, band):
    """The faces of `band` (runs_of's form) that lie wholly within RING_REACH of the reach of the points `rock`, across the water."""
    reach = [(min(p[i] for p in rock) - RING_REACH, max(p[i] for p in rock) + RING_REACH) for i in (0, 2)]
    return [f for f in band if all(low <= p[i] <= high for p in f[3] for i, (low, high) in zip((0, 2), reach))]


def sea_rocks(zone, dress, pieces, log):
    """(pieces, their files): FireRed's rocks in the sea (`searocks`), each block of two by two and each single cell one whole rock of the
    donor's. A rock is not a side: the two corners of a side that stood there had no back and no top."""
    left = {(x, z) for x, z in zone.get('searocks', ())} - {tuple(c) for c in zone.get('hall_over', ())}
    out, files = [], set()
    if not left or 'w' not in dress.get('edges', {}):
        return out, files
    with open(DRESS, encoding='utf-8') as f:
        row = json.load(f)['edges']['w']      # the donor is the table's row: the made dress (kind_dress) holds the cut pieces alone
    made = pieces.sea_rock(row['from'], row['material'])
    if not made:
        log('world: %s: no whole sea rock in %s' % (zone['zone'], row['from']))
    lies = made_water.levels(made_water.under_rocks(zone)) if made else {}
    for x, z in sorted(left, key=lambda c: (c[1], c[0])) if made else ():
        if (x, z) not in left:
            continue
        square = {(x + i, z + k) for i in (0, 1) for k in (0, 1)}
        side = 2 if square <= left else 1
        left -= square if side == 2 else {(x, z)}
        uri, used, wide, _, *more = made
        ring = more[0] if more else None
        height = zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
        size = round(side / wide, 4)
        if ring:      # the ring is at the water: rock and ring stand with the donor's water at this cell's
            height = round(lies.get((x, z), height) - ring[2] * size, 4)
        row = dict(model=uri, at=[x + side / 2, height, z + side / 2], turn=(x * 7 + z * 3) % 4 * 90, scale=[size] * 3, dress=True)
        out.append(row)
        files |= {uri, *used}
        if ring:
            of_size = ring[3][side] if len(ring) > 3 else ring[0]
            out.append(dict(row, model=of_size))
            files |= {of_size, *ring[1]}
    return out, files


SKIRT = 0.13      # cells: a boulder's lowest band, painted with its donor's own ground


def without_skirt(faces, run):
    """`run` of `faces` less the band round a boulder's foot: that band wears the donor's ground, a square of another picture on FireRed's
    floor, where FireRed draws the same sand under a boulder as round it (BUG-5e1a7c08)."""
    low = min(p[1] for n in run for p in faces[n][3])
    return [n for n in run if not low + 1e-3 < max(p[1] for p in faces[n][3]) <= low + SKIRT]      # (a flat underside stays)


def boulders(model, small=False):
    """Up to two of Let's Go's own boulders out of a cave model's merged rock meshes (parts named iwa or stone), as `alone` gives one, the
    tallest first, no two of one size: a run of faces sharing corners, about a cell wide, that stands up. `small`: the two that stand
    lowest for their width, for FireRed's small round boulder of one cell (a tall one is drawn over two cells)."""
    found, flat = {}, {}
    for group in model['groups']:
        name = made_furniture.furniture.name_of(model['bones'], group['bone'])
        if 'iwa' not in name and 'stone' not in name:
            continue
        faces, runs = runs_of(model, [group])
        for run in runs:
            points = [p for n in run for p in faces[n][3]]
            wide, high, deep = (max(p[i] for p in points) - min(p[i] for p in points) for i in range(3))
            if BOULDER_WIDE[0] <= wide <= BOULDER_WIDE[1] and BOULDER_WIDE[0] <= deep <= BOULDER_WIDE[1] and BOULDER_HIGH[0] <= high <= BOULDER_HIGH[1]:
                key = (round(high, 1), round(wide, 1), len(run))
                found.setdefault(key, (faces, run))
                flat.setdefault(key, high / max(wide, deep))
    keys = sorted(found, key=flat.get)[:2] if small else sorted(found, reverse=True)[:2]
    return [alone(model, found[key][0], without_skirt(*found[key])) for key in keys]      # (stood on the floor by what is kept)


def own_dress(zone):
    """The dress of the one place the design names a set of its own for (dress.json `places`), else None."""
    with open(DRESS, encoding='utf-8') as f:
        return json.load(f).get('places', {}).get(zone.get('zone'))


def lawned(zone):
    """Whether the zone's kind lays a lawn of its own under its grass cells (dress.json `lawn`)."""
    with open(DRESS, encoding='utf-8') as f:
        return 'lawn' in json.load(f)['kinds'].get(dress_kind(zone), {})


def dress_kind(zone):
    """Which row of dress.json's `kinds` an added place wears: a room or a cave by FireRed's second tileset (`tileset`, tables `room_sets` and
    `cave_sets`), else its kind."""
    kind = zone.get('kind')
    if own_dress(zone):
        return own_dress(zone)
    if kind == 'route' and zone.get('zone', '').startswith('safari'):
        return 'safari'
    if kind not in ('room', 'cave') or not zone.get('tileset'):
        return kind
    with open(DRESS, encoding='utf-8') as f:
        sets = json.load(f)['%s_sets' % kind]
    name = zone['tileset']
    return sets.get('_gym' if name.endswith('_gym') else name, kind)


def pictured(model, settings, index, texdir, material, picture):
    """(model, settings, number): `material` of the donor once more in `picture` (made_gates.repictured); None where the row names no
    picture or the skin wrote none."""
    if not picture or not os.path.isfile(os.path.join(texdir, picture + '.png')):
        return None
    textures, materials, said, number = made_gates.repictured(model['textures'], model['materials'], settings, index[material], picture)
    return dict(model, textures=textures, materials=materials), said, number


def kind_dress(romfs, world, work, kind):
    """(the dress of `kind` of added place, its files) from dress.json: a floor tile and a wall block wearing the named Let's Go zone's own
    materials; None where the table makes no dress for the kind or the world lacks what it names."""
    with open(DRESS, encoding='utf-8') as f:
        table = json.load(f)
    entry = table['kinds'].get(kind) if kind in table['made'] else None
    path = entry and os.path.join(world, 'zones', entry['from'] + '.json')
    if not path or not os.path.isfile(path):
        return None
    with open(path, encoding='utf-8') as f:
        source = json.load(f).get('source')
    if not source:
        return None
    model, settings, texdir = read_source(romfs, source, work)
    skinned(romfs, world, work, texdir, entry.get('skin'))
    index = {m['name']: i for i, m in enumerate(model['materials'])}
    wanted = [entry['floor']] + ([entry['wall']] if 'wall' in entry else list(entry['tree'].values()))
    if any(name not in index for name in wanted):
        return None
    pictures, uris, files, extra = Pictures(world, texdir), {}, set(), {}
    for part, block in (('floor', 'dress_floor'),) + ((('path', 'dress_floor'),) if entry.get('path') in index else ()) + ((('wall', 'dress_wall'),) if 'wall' in entry else ()):
        material = index[entry[part]]
        k = repeat_of(triangles(model, (0, 0)), material)
        blocks = [(material, b, (0.0, 0.0, k, k)) for _, b in made_gates.parts(block, 1)]
        # a wall's top in a picture of its own (`top`): without it the Tanoby chambers' tops were as dark as their faces (BUG-5e1a7bb9)
        pale = part == 'wall' and pictured(model, settings, index, texdir, entry['wall'], entry.get('top'))
        worn_by, said = pale[:2] if pale else (model, settings)
        if pale and entry.get('studs'):      # FireRed's studs, blue in a violet ring (BUG-5e1a7bb9)
            for stud in ('stud_ring', 'stud_blue'):
                made_gates.stud_picture(stud).save(os.path.join(texdir, stud + '.png'))
                textures, materials, said, number = made_gates.repictured(worn_by['textures'], worn_by['materials'], said, index[entry['wall']], stud, '_' + stud)
                worn_by = dict(worn_by, textures=textures, materials=materials)
                blocks += [(number, b, (0.0, 0.0, 1.0, 1.0)) for m, b in made_gates.parts('dress_studs', 1) if m == stud]
        shaped = made_gates.built(block, blocks, worn_by['textures'], worn_by['materials'], **({'top': (pale[2], (0.0, 0.0, k, k))} if pale else {}))
        tiles = []
        for shaped_ in (floor_phases(shaped, k) if block == 'dress_floor' else []) or [shaped]:
            data, _ = zone_glb(shaped_, said, pictures, 'piece', {'piece': (0, 0, 1, 1)})
            tiles.append('pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24])
            write(os.path.join(world, tiles[-1]), data)
            files |= {tiles[-1], *worn(data)}
        uris[part] = tiles[0]
        if len(tiles) > 1:
            extra.setdefault('floor_phases', {})[tiles[0]] = tiles
    road = index[entry['floor']]
    source = model['materials'][road]
    if 'path' in uris and (source.get('shader') or '').startswith('FieldGroundShader') and any(m_[0] == 'BlendTex' for m_ in source['maps']) \
            and source['values'].get('UV_tex02') == 2:      # the path's edges: the floor's own two layers, the soil opened along each grass side
        k = repeat_of(triangles(model, (0, 0)), road)
        sides = {}
        for mask in range(1, 16):
            tile = made_land.path_tile(road, model['textures'], model['materials'], mask, k)
            data, _ = zone_glb(tile, settings, pictures, 'piece', {'piece': (0, 0, 1, 1)})
            sides[mask] = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
            write(os.path.join(world, sides[mask]), data)
            files |= {sides[mask], *worn(data)}
        extra['path_sides'] = sides
    if 'tree' in entry:
        found = one_tree(model, entry['tree']['trunk'], entry['tree']['crown'])
        if not found:
            return None
        tree, (mx, mz), low = found
        data, _ = zone_glb(tree, settings, pictures, 'piece', {'piece': (mx, mz, 1, 1)})
        uris['wall'] = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
        write(os.path.join(world, uris['wall']), data)
        files |= {uris['wall'], *worn(data)}
        forest = entry['tree']['trunk'] == entry['tree']['crown']
        # a tree of a trunk and a crown is measured as it is seen, its leaf picture's holes left out; a crown may lean a quarter cell
        # over its neighbours. A forest of one material keeps its widest ground extent.
        seen = [] if forest else tree_seen(tree, (mx, mz), leaf_alpha(model, entry['tree']['crown'], texdir))
        wide = 2 * max(w for _, w in seen) if seen else footprint(tree)
        scale = min(1, round(1.5 / wide, 4)) if wide else 1
        extra.update(wall_scale=scale, wall_lift=round(-low * scale, 4))
        if seen:
            extra['wall_seen'] = round(wide / 2, 4)
        if not forest:
            extra['wall_bare'] = crown_from(tree, entry['tree']['crown'])
        if 'views' in table:      # what the camera pass reads (hides)
            extra.update(wall_profile=seen or tree_profile(tree, (mx, mz)), pitch=table['views']['open'][0])
        if forest and tree.get('whole'):      # a fir of the forest: a second, big size
            big = min(1, round(3.5 / wide, 4)) if wide else 1
            extra['wall_big'] = dict(scale=big, lift=round(-low * big, 4))
        edges = {}
        for letter, asked in table.get('edges', {}).items():
            if 'from' not in asked:      # ground alone: what stands there is another rule's (a building's front)
                edges[letter] = dict(model=None, length=1, top=asked['top'])
                continue
            if 'lengths' in asked:      # pieces by the run's shape
                made, theirs = edge_shapes(romfs, world, work, asked)
                if made:
                    edges[letter] = dict(made, top=asked['top'])
                    files |= theirs
                continue
            found = edge_piece(romfs, world, work, asked)
            if found:
                uri, theirs, level = found
                edges[letter] = dict(model=uri, length=asked['length'], top=asked['top'], lift=-level, line=asked.get('line', False))
                files |= theirs
        extra['edges'] = edges
    if 'rock' in entry:      # a cave's own rock along its shut cells, by the run's shape; the block stays where none is cut
        made, theirs = edge_shapes(romfs, world, work, entry['rock'], boxed=entry['rock'].get('foot') is None)      # a room's wall stands on its floor
        if made:
            extra.update(edges={'r': dict(made, top=entry['rock']['top'], **({'faces': entry['rock']['faces']} if 'faces' in entry['rock'] else {}),
                                               **({'low': entry['rock']['low']} if 'low' in entry['rock'] else {}))}, rock=True)
            files |= theirs
    if 'litter' in entry:
        made, theirs = litter_pieces(romfs, world, work, entry['litter'])
        if made:
            extra['litter'] = made
            files |= theirs
    if 'cover' in entry:
        made, theirs = forest_cover(romfs, world, work, entry['cover'])
        if made:
            extra['cover'] = made
            files |= theirs
    if 'tuft' in entry:
        made, theirs = flower_piece(romfs, world, work, entry['tuft'])
        if made:
            extra['tuft'] = made
            files |= theirs
    if not kind.startswith('room') and 'flower' in table:
        made, theirs = flower_piece(romfs, world, work, table['flower'])
        if made:
            extra['flower'] = made
            files |= theirs
    if not kind.startswith('room'):
        extra['ground'] = ground_wear(romfs, world, work, entry, table)
        if 'lawn' in entry:
            extra['lawn'] = True
        if 'sand_of' in entry:      # the FireRed tiles whose sand the floor's own second ground is (ground_wear)
            extra['sand_of'] = entry['sand_of']
        if table.get('cliffs'):
            stairs, theirs = cliff_cuts(romfs, world, work, table['cliffs'])
            wear, rows = cliff_profiles(romfs, world, work, table['cliffs'])
            if any({'whole', 'half'} & set(parts) and 'wall' in parts for parts in rows.values()):      # a course to lie and a wall under it
                extra.update(cliffs=rows, cliff_sets=table.get('cliff_sets', {}))
                extra['ground'] = extra['ground'] + wear
            if stairs:
                extra['stairs'] = stairs
            files |= theirs
    elif 'rock' in entry or 'wall' in entry:      # D-1665: every made room has its full walls, in its wall's material where no cut is named
        own = {'from': entry['from'], **({'skin': entry['skin']} if 'skin' in entry else {})}      # each read is the donor's pictures anew: skinned too
        extra['room_wall'] = room_wear(romfs, world, work, entry.get('rock') or dict(own, material=entry['wall']))
        if entry.get('wall_bands'):
            extra['room_bands'] = entry['wall_bands']
        if entry.get('wall_loop'):      # BUG-5e1a7cb6: the part of the wall's sheet that meets itself
            extra['room_loop'] = entry['wall_loop']
        sill = pictured(model, settings, index, texdir, entry.get('wall'), entry.get('sill'))
        if sill:      # the top of a low wall in the wall's own material and a picture of its own
            donor = dict(textures=sill[0]['textures'], materials=sill[0]['materials'])
            extra['room_cap'] = (donor, sill[1], pictures), sill[2], repeat_of(triangles(model, (0, 0)), index[entry['wall']])
        elif 'cap' in entry:      # the top of a low wall; our own colour where the donor has no such material
            extra['room_cap'] = room_wear(romfs, world, work, dict(own, material=entry['cap']))
        extra['room_counter'] = room_wear(romfs, world, work, entry.get('counter', ROOM_COUNTER))
        if entry.get('wall_columns'):      # the columns painted in the wall's picture, which what hangs on the wall keeps clear of
            extra['room_columns'] = entry['wall_columns']
        if entry.get('north'):      # a north wall of its own look, in pictures made by rule in the wall's material
            worn_by = {}
            for part in ('brick', 'pillar'):
                made_gates.north_picture(part).save(os.path.join(texdir, 'north_%s.png' % part))
                made = pictured(model, settings, index, texdir, entry['wall'], 'north_' + part)
                donor = dict(textures=made[0]['textures'], materials=made[0]['materials'])
                worn_by[part] = (donor, made[1], pictures), made[2], 1.0
            extra['room_north'] = dict(worn_by, pillars=entry['north']['pillars'])
    return dict(floor={'ground': uris['floor'], **({'path': uris['path']} if 'path' in uris else {})}, wall=uris['wall'], **extra), files


def worn_of(world, model, settings, texdir, material):
    """What a made model needs of a donor to wear one of its materials: (textures and materials alone, settings, pictures), the material's
    number and its picture's repeat over a cell. The donor's meshes are not held."""
    donor = dict(textures=model['textures'], materials=model['materials'])
    return (donor, settings, Pictures(world, texdir)), material, repeat_of(triangles(model, (0, 0)), material)


def material_of(model, prefix):
    """The number of the material of `model` whose name begins `prefix` (a name, or a list of names) that has the most triangles; None where
    none does."""
    prefix = tuple([prefix] if isinstance(prefix, str) else prefix)
    counts = {}
    for material, _, _ in triangles(model, (0, 0)):
        if model['materials'][material]['name'].startswith(prefix):
            counts[material] = counts.get(material, 0) + 1
    return max(counts, key=counts.get) if counts else None


def top_of(model, prefix):
    """The number of the material of `model` whose name begins `prefix` that lies flat over the most ground: a cliff's top wears its upper
    picture, not its foot's. None where none lies flat (or `prefix` is a list of names)."""
    areas = {}
    for material, (a, b, c), _ in triangles(model, (0, 0)) if isinstance(prefix, str) else ():
        u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        if model['materials'][material]['name'].startswith(prefix) and abs(n[1]) > 0.97 * math.hypot(*n):
            areas[material] = areas.get(material, 0) + abs(n[1])
    return max(areas, key=areas.get) if areas else None


def kind_ground(romfs, world, work, entry, table):
    """[(donor, {role: (material, rows, repeat)})] of the ground kinds Let's Go lays itself (sand, plank, mountain rock, ice): the material under
    the kind's own donor's cells of that floor kind, else dress.json `ground_from`'s. Ice with no sheet of its own (the same material as the
    cave's floor) is made from the rock's picture and named in a line."""
    out, stairs = [], None
    for kind, asked in table.get('ground_from', {}).items():
        if asked.get('made'):      # a ground Let's Go has no part for, of our own making
            made, made_settings, folder_ = made_land.pale_floor(os.path.join(work, kind))
            out.append(((made, made_settings, Pictures(world, folder_)), {kind: (0, None, made_ice.REPEAT)}))
            continue
        sheet, found = asked.get('sheet'), None
        for name in (entry['from'], asked['from']):
            source = edge_source(romfs, world, work, dict(asked, **{'from': name}))
            if not source:
                continue
            model, settings, texdir = source[:3]
            with open(os.path.join(world, 'zones', name + '.json'), encoding='utf-8') as f:
                zone = json.load(f)
            found = made_land.under_cells(triangles(model, zone['origin']), zone, kind) if zone.get('floor') else None
            if found is not None and sheet and model['materials'][found]['name'] == entry.get('floor'):      # that is the plain floor
                found = None
            if found is None and name == asked['from']:
                found = material_of(model, asked['material'])
                if found is not None and sheet:
                    made, made_settings, folder_ = made_land.ice_sheet(settings[found], texdir, print)
                    donor = (made, made_settings, Pictures(world, folder_))
                    out.append((donor, {'ice': (0, None, made_ice.REPEAT), 'thin_ice': (0, None, made_ice.REPEAT), 'frost': (1, None, 1.0)}))
                    let_go(source)
                    break
            if found is None:
                let_go(source)
                continue
            said = made_land.sample(model, lambda m, wanted=model['materials'][found]['name']: m['name'] == wanted)
            donor, material, repeat = worn_of(world, model, settings, texdir, found)
            worn_ = material, said and said[1], repeat
            roles = (kind, 'thin_ice') if sheet else (kind,)
            out.append((donor, {role: worn_ for role in roles}))
            let_go(source)
            break
    return out


def table_sand(romfs, world, work, table, ground, texdir, found):
    """((the floor's donor, the copy `<floor>_sand` its number)): the floor material once more, its second ground the two pictures of the
    sand Let's Go's own zone lays (dress.json `ground_from.sand`, BUG-5e1a7c2c: FireRed's cave sand is yellow, the floor's own second ground
    is Rock Tunnel's grey); None, with one line, where the donor or a picture is not found."""
    asked = table.get('ground_from', {}).get('sand')
    source = asked and edge_source(romfs, world, work, asked)
    wanted = None
    if source:
        model, settings, theirs = source[:3]
        number = material_of(model, asked['material'])
        maps = {m['slot']: m.get('picture') for m in settings[number].get('maps', ())} if number is not None else {}
        pictures = [maps.get('GroundTex01'), maps.get('GroundTex02')]
        files = [p and os.path.join(theirs, p + '.png') for p in pictures]
        if all(f and os.path.isfile(f) for f in files):
            for f in files:
                shutil.copy(f, texdir)
            textures, materials, told, a = made_gates.repictured(ground[0]['textures'], ground[0]['materials'], ground[1], found, pictures[0], '_sand', ('GroundTex01',))
            textures, materials, told, b = made_gates.repictured(textures, materials, told, a, pictures[1], '', ('GroundTex02',))
            ground[0]['textures'], ground[0]['materials'] = textures, materials      # in place: the roles keep this donor
            wanted = (ground[0], told, ground[2]), b
        let_go(source)
    if wanted is None:
        print("world: no sand of Let's Go's for a cave: its sand stays the floor's own second ground")
    return wanted


def ground_wear(romfs, world, work, entry, table):
    """[(donor, {role: (material, rows, repeat)})] of a kind's made ground: the floor's and the path's from the kind's own zone, the walls,
    lids and shores from the zone its rock (else the rows of `edges`) is cut from."""
    out = []
    source = edge_source(romfs, world, work, dict(entry, **{'from': entry['from']}))
    if source:
        model, settings, texdir = source[:3]
        ground, roles, floor_at = None, {}, None
        for role, name in (('ground', entry['floor']), ('path', entry.get('path'))):
            found, soil = name and material_of(model, name), False
            if found is None and role == 'path' and name:      # Let's Go has no road material: its road is the floor's own second layer, opened whole
                found = material_of(model, entry['floor'])
                soil = found is not None and model['materials'][found].get('values', {}).get('UV_tex02') == 2
                found = found if soil else None
            if found is None:
                continue
            said = made_land.sample(model, lambda m, name=model['materials'][found]['name']: m['name'] == name)
            ground, material, repeat = worn_of(world, model, settings, texdir, found)
            roles[role] = material, said and (made_land.soil_rows(said[1]) if soil else said[1]), repeat
            if role == 'ground' and said and 5 in said[1] and (entry.get('rock') or {}).get('top'):      # a cave's floor of two grounds
                floor_at = found, material, said[1], repeat
        if floor_at and model['materials'][floor_at[0]].get('values', {}).get('UV_tex02') == 2:
            # a ground FireRed lays apart in a cave is the floor material's second ground (sand), or our pale stone in a copy of it
            found, material, said, repeat = floor_at
            roles['apart_sand_own'] = material, made_land.apart_rows(said), repeat
            sand = table_sand(romfs, world, work, table, ground, texdir, found)
            if sand is not None:
                ground, number = sand
            roles['apart_sand'] = (number if sand is not None else material), made_land.apart_rows(said), repeat
            made_ice.saved(dict(pale_ground=made_ice.pale_picture()), texdir)
            textures, materials, told, number = made_gates.repictured(ground[0]['textures'], ground[0]['materials'], ground[1], found, 'pale_ground',
                                                                      '_pale', ('GroundTex01', 'GroundTex02'))
            ground[0]['textures'], ground[0]['materials'] = textures, materials      # in place: the roles above keep this donor
            ground = ground[0], told, ground[2]
            roles['apart_pale'] = number, made_land.apart_rows(said), repeat
            # where the pale stone is the floor (made_ground.pale_floor) its band fades into FireRed's darker band: that one as its first ground
            made_ice.saved(dict(band_ground=made_ice.band_picture()), texdir)
            textures, materials, told, number = made_gates.repictured(ground[0]['textures'], ground[0]['materials'], ground[1], number, 'band_ground',
                                                                      '_band', ('GrassTex01', 'GrassTex02'))
            ground[0]['textures'], ground[0]['materials'] = textures, materials
            ground = ground[0], told, ground[2]
            roles['apart_pale_floor'] = number, made_land.apart_rows(said), repeat
            # and the band's middle is the same material with the band under every layer: a flat picture of another shader stood as a grey
            # bar with a hard edge inside the soft one (BUG-5e1a7c4c)
            textures, materials, told, number = made_gates.repictured(ground[0]['textures'], ground[0]['materials'], ground[1], number, 'band_ground',
                                                                      '_whole', ('GroundTex01', 'GroundTex02'))
            ground[0]['textures'], ground[0]['materials'] = textures, materials
            ground = ground[0], told, ground[2]
            roles['band_floor'] = number, made_land.apart_rows(said), repeat
        if roles:
            out.append((ground, roles))
        let_go(source)
    asked = entry.get('rock') or table.get('edges', {}).get('r')
    source = asked and edge_source(romfs, world, work, asked)
    if source:
        model, settings, texdir = source[:3]
        found = material_of(model, asked['material'])
        if found is not None:
            donor, material, repeat = worn_of(world, model, settings, texdir, found)
            roles = {role: (material, None, repeat) for role in ('wall', 'lid', 'shore', 'pit')}
            # the top of a mass wears the upper picture of a cave's course (`rock`), and its own flat pictures where the donor has some
            top = top_of(model, asked['material']) if entry.get('rock') else None
            name = model['materials'][found if top is None else top]['name']
            said = made_land.sample(model, lambda m: m['name'] == name)
            over = (material, repeat) if top is None or top == found else (top, repeat_of(triangles(model, (0, 0)), top))
            roles['lid'] = over[0], said and said[1], over[1]
            rock = entry.get('rock')
            if rock and rock.get('top') and 'foot' not in rock:      # a cave's rock, never a room's wall: its course's own rows
                got = made_edges.profile(model, source[3], asked['material'], 1.0, CLIFF_ROWS['cave'], worn_by_row=True)
                if got:
                    roles['course_cave'] = None, {'whole': dict(got, material=found, donor=asked.get('from', entry['from']))}, 1.0
                else:
                    print('world: no whole cut of the course in %s: the walls of its kind stay as they are' % asked.get('from', entry['from']))
            if rock and rock.get('slate'):      # the wall's materials once more, reading the slate picture (rule W3)
                reads = lambda number: {m['slot']: m.get('picture') for m in donor[1][number].get('maps', ())}.get('CliffTex01')
                wall, twins = reads(found), {}
                for number in [n for n in range(len(donor[0]['materials'])) if wall and reads(n) == wall]:
                    textures, materials, told, twins[number] = made_gates.repictured(donor[0]['textures'], donor[0]['materials'], donor[1],
                                                                                     number, rock['slate'], '_slate', ('CliffTex01',))
                    donor[0]['textures'], donor[0]['materials'], donor[1][:] = textures, materials, told      # in place: the roles keep this donor
                roles['slate_twins'] = twins, None, 1.0
            out.append((donor, roles))
        let_go(source)
    out += kind_ground(romfs, world, work, entry, table)
    source = 'beach' in entry and edge_source(romfs, world, work, entry['beach'])
    if source:      # Let's Go's own lawn-to-sand material: the sand is its second layer, opened whole as a road's soil is
        model, settings, texdir = source[:3]
        found = material_of(model, entry['beach']['material'])
        if found is not None and model['materials'][found].get('values', {}).get('UV_tex02') == 2:
            said = made_land.sample(model, lambda m, name=model['materials'][found]['name']: m['name'] == name)
            donor, material, repeat = worn_of(world, model, settings, texdir, found)
            out.append((donor, {'beach': (material, said and made_land.soil_rows(said[1]), repeat)}))
        let_go(source)
    if 'lawn' in entry:      # FireRed draws these grass cells as lawn, not bare stone: Let's Go's lawn, and the tufts stand on it
        source = edge_source(romfs, world, work, entry['lawn'])
        if source:
            model, settings, texdir = source[:3]
            found = material_of(model, entry['lawn']['material'])
            if found is not None:
                said = made_land.sample(model, lambda m, name=model['materials'][found]['name']: m['name'] == name)
                donor, material, repeat = worn_of(world, model, settings, texdir, found)
                out.append((donor, {'grass': (material, said and said[1], repeat)}))
            let_go(source)
    return out + rim_wear(out)


def rim_wear(out):
    """[(donor, {'rim_way' | 'rim_beach': (material, rows, repeat)})] for ground_wear()'s rows `out` (BUG-5e1a7c25, rule B2): the way's own
    material once more, its lawn pictures the rock top's ground pictures. None where the way is not a soil opened over a lawn layer."""
    worn = {role: (donor, row) for donor, wear in out for role, row in wear.items()}
    if 'rock' not in worn or not {'path', 'beach'} & set(worn):
        return []
    (_, said, stone), (number, _, _) = worn['rock']
    ground = {m['slot']: m.get('picture') for m in said[number].get('maps', ())}
    pictures = [ground.get('GroundTex01'), ground.get('GroundTex02')]
    added = []
    for way, role in (('path', 'rim_way'), ('beach', 'rim_beach')):
        if way not in worn:
            continue
        (model, settings, theirs), (material, rows, repeat) = worn[way]
        if 7 not in (rows or {}) or not {'GrassTex01', 'GrassTex02'} <= {m['slot'] for m in settings[material].get('maps', ())}:
            continue
        found = [name and os.path.join(stone.texdir, name + '.png') for name in pictures]
        if not all(path and os.path.isfile(path) for path in found):
            print('world: no ground pictures of the rock: the rim beside a way stays the rock')
            return added
        for path in found:
            shutil.copy(path, theirs.texdir)
        textures, materials, told, again = made_gates.repictured(model['textures'], model['materials'], settings, material, pictures[0], '_rim', ('GrassTex01',))
        textures, materials, told, again = made_gates.repictured(textures, materials, told, again, pictures[1], '_soft', ('GrassTex02',))
        added.append(((dict(textures=textures, materials=materials), told, theirs), {role: (again, rows, repeat)}))
    return added


def plain_patch(picture, side):
    """(u, v) of the corner of the plainest square of `picture`, `side` of it wide: where its colours vary least."""
    a = np.asarray(picture.convert('RGB'), dtype=float)
    high, wide = a.shape[:2]
    across, down, step = max(1, round(wide * side)), max(1, round(high * side)), max(1, wide // 32)
    _, v, u = min((a[y:y + down, x:x + across].std(axis=(0, 1)).sum(), y, x)
                  for y in range(0, high - down + 1, step) for x in range(0, wide - across + 1, step))
    return u / wide, v / high


PLAIN_SPREAD = 8      # of 255, the three colours' spread summed: more in a patch and it shows the wall's painting, stretched


def plain_side(picture, side):
    """`side`, halved (to a quarter of it at the least) while the plainest square that wide still holds painting."""
    a = np.asarray(picture.convert('RGB'), dtype=float)
    for part in (side, side / 2):
        u, v = plain_patch(picture, part)
        x, y = round(u * a.shape[1]), round(v * a.shape[0])
        if a[y:y + round(a.shape[0] * part), x:x + round(a.shape[1] * part)].std(axis=(0, 1)).sum() <= PLAIN_SPREAD:
            return part
    return side / 4


def counter_patch(worn, pick=None, small=False):
    """(u, v, side) of the part of a counter's picture its made top wears, or None where its picture cannot be read. Let's Go paints the
    shadows of what stood on its own counter into that picture; ours stands bare."""
    if not worn:
        return None
    (_, settings, pictures), number, repeat = worn
    maps = [m for m in settings[number].get('maps', ()) if m.get('picture')]
    # its colour picture, never a toon table or the depth buffer: the Tower's cap lists those first, and its top wore the shadow table's bands
    maps = [m for m in maps if not m['slot'].endswith('ToonTable') and m['slot'] != 'DepthBuffer']
    name = next((m['picture'] for slot in ('Col0Tex', 'Texture01') for m in maps if m['slot'] == slot), maps[0]['picture'] if maps else None)
    path = name and os.path.join(pictures.texdir, name + '.png')
    if not (path and os.path.isfile(path)):
        return None
    side = min(repeat, 0.25) if pick is None else min(repeat, 0.25) / 4      # a stripe is narrow
    with Image.open(path) as picture:
        if small:      # a low wall's top: its picture may be painted all over
            side = plain_side(picture, side)
        found = (pick or plain_patch)(picture, side)
    if not found:
        return None
    u, v = found
    # the game turns an object shader's picture (v read from the foot): written as found, the Tower's orange ring sampled the grey strip
    # under it (BUG-5e1a7b85)
    if (settings[number].get('shader') or '').startswith(GAME_TURNED):
        v = 1.0 - v - side
    return u, v, side


def room_wear(romfs, world, work, asked):
    """(donor, material, repeat) of the donor room's wall, or None."""
    source = edge_source(romfs, world, work, asked)
    if not source:
        return None
    model, settings, texdir = source[:3]
    named = [asked['material']] if isinstance(asked['material'], str) else asked['material']      # the wallpaper first, then the trim
    found = next((i for i in (material_of(model, name) for name in named) if i is not None), None)
    out = worn_of(world, model, settings, texdir, found) if found is not None else None
    let_go(source)
    return out


def made_piece(world, model, donor, zone):
    """(the placed piece, its files) of a model made for the whole of an added zone."""
    _, settings, pictures = donor
    data, _ = zone_glb(model, settings, pictures, 'piece', {'piece': (0, 0, len(zone['cells'][0]), len(zone['cells']))})
    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
    write(os.path.join(world, uri), data)
    return dict(model=uri, at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress=True), {uri, *worn(data)}


def clear_of_gates(model, zone):
    """The ground's `model` with nothing in a cave gate's own way through (the zone's `mouth_boxes`, from buildings())."""
    boxes = zone.get('mouth_boxes', ())
    if not boxes:
        return model
    return made_edges.hollowed(model, lambda bone, point, normal=False: list(point) if normal else [v / made_ground.UNITS for v in point], boxes)


def wear_of(chosen, role):
    """The dress's row a face's `role` wears (`chosen`: {role: row}): its own, a pier's planks, the wall's for a pit, the pool bed's for
    the ground under a fall, and the floor's for a kind with no row of its own."""
    if chosen.get(role) or role == 'pier' and chosen.get('plank'):
        return chosen.get(role) or chosen.get('plank')
    if role == 'waterfall':      # a fall's ground is a bed under its water: what the pool's bed wears, never a cliff's rock or wall
        return wear_of(chosen, 'bed')
    if role == 'pit':
        return chosen.get('wall')
    return None if role in ('wall', 'lid', 'shore', 'frost', 'growth_edge') else chosen.get('ground')


SLAB_TALL = 1.48      # cells: the height of the slab (Let's Go's kairiki_wall, one cell wide) that shuts a door in its mound
MOUTH_PROUD = 0.02      # cells: how far the mouth's cut and a brick front reach past the mound's face, which lies on the door row's north edge


def mound_door(zone, door, pieces, posts=True):
    """(rows, files, the cells the posts stand in) of a way FireRed draws as a door of its own in a mound: Let's Go's dark doorway, the slab's
    size, in the cell north of the door cell (its mouth on the door cell's north edge), and a post on each cell beside it that FireRed draws
    one (`walls` w). The layers' slab stands in the mouth until the gate opens; the zone says the box the ground is cut by."""
    x, z = door['cells'][0]
    height = zone['heights'][z][x] / UNITS if zone.get('heights') else 0.0
    rows, files, posted = [], set(), set()
    dark = pieces.doorway(dim=GATE_SHADE)
    if dark:
        rows.append(dict(model=dark[0], at=[x + 0.5, round(height + dark[2] * SLAB_TALL / DARK_TALL + 0.02, 4), z - 0.5], turn=0,
                         scale=[1.0, round(SLAB_TALL / DARK_TALL, 4), round(1 / DARK_DEEP, 4)], way=door['id']))
        files |= {dark[0], *dark[1]}
    zone.setdefault('mouth_boxes', []).append([float(x), x + 1.0, height, round(height + SLAB_TALL, 4), z - 1.0, z + MOUTH_PROUD])
    zone.setdefault('mouth_darks', []).append(z - 1.0)
    zone.setdefault('mound_doors', []).append([x, z])
    for a in (-1, 1):
        if posts and 0 <= x + a < len(zone['walls'][z]) and zone['walls'][z][x + a] == 'w':
            uri, used, _, _ = pieces.by_rule('stone_post')
            rows.append(dict(model=uri, at=[x + a + 0.5, height, z + 0.65], turn=0, scale=[1, 1, 1]))
            files |= {uri, *used}
            posted.add((x + a, z))
    return rows, files, posted


def temple_front(zone, door, pillars, pieces):
    """(rows, files, the pillar cells) of a brick temple's front (Tanoby, BUG-5e1a7c0b): the dark doorway of a door in a mound, FireRed's
    brick face on the door row's north edge round it and a pillar on each cell of `pillars`, which lie at the door's height."""
    x, z = door['cells'][0]
    height = zone['heights'][z][x] / UNITS if zone.get('heights') else 0.0
    letter = zone['floor'][z][x] if zone.get('floor') else ' '
    rows, files, posted = mound_door(zone, door, pieces, posts=False)
    # each pillar stands in the inner half of its cell, its north side on the face
    stands = [('temple_front', (x + 0.5, z + MOUTH_PROUD)), ('temple_steps', (x + 0.5, z))] + [('temple_pillar', (x + 0.5 + 0.75 * (a - x), b + 0.25)) for a, b in pillars]
    for kind, at in stands:
        uri, used, _, _ = pieces.by_rule(kind)
        rows.append(dict(model=uri, at=[at[0], height, at[1]], turn=0, scale=[1, 1, 1]))
        files |= {uri, *used}
    for a, b in pillars:
        posted.add((a, b))
        zone.setdefault('gate_floors', []).append([a, b, zone['heights'][z][x] if zone.get('heights') else None, letter])
    return rows, files, posted


def on_slate(model, twins, cells):
    """`model` with each upright face of a material of `twins` {number: its twin} whose rock cell is in `cells` laid in the twin: its rock
    cell is the one a quarter of a cell behind the face's middle, against its normal (design cave-light-rocks-2, W3)."""
    in_cells = lambda bone, point, normal=False: list(point) if normal else [v / made_ground.UNITS for v in point]
    moved = {}      # (mesh, poly) -> the faces that go to the twin
    for mesh, poly, face, middle, _, _, (a, b, c), said in made_edges.faced(model, in_cells, ''):
        if model['meshes'][mesh]['polys'][poly]['material'] not in twins:
            continue
        u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
        if not any(n):      # a quad's first three corners in one line: what it stores says where it looks
            n = list(said)
        elif sum(x * y for x, y in zip(n, said)) < 0:
            n = [-x for x in n]
        level = math.hypot(n[0], n[2])
        if not level or n[1] > 0.9 * math.hypot(*n):
            continue
        if (math.floor(middle[0] - 0.25 * n[0] / level), math.floor(middle[2] - 0.25 * n[2] / level)) in cells:
            moved.setdefault((mesh, poly), []).append(face)
    meshes = []
    for i, mesh in enumerate(model['meshes']):
        polys = []
        for k, p in enumerate(mesh['polys']):
            gone = moved.get((i, k))
            if not gone:
                polys.append(p)
                continue
            left = [p['faces'][t:t + 3] for t in range(0, len(p['faces']) - 2, 3)]
            left = [n for face in left if list(face) not in gone for n in face]
            polys += ([dict(p, faces=left)] if left else []) + [dict(p, material=twins[p['material']], faces=[n for face in gone for n in face])]
        meshes.append(dict(mesh, polys=polys))
    return dict(model, meshes=meshes)


def within(model, rect):
    """`model` cut to the cells `rect` (x0, x1, z0, z1)."""
    x0, x1, z0, z1 = rect
    placed = lambda bone, point, normal=False: list(point) if normal else [v / made_ground.UNITS for v in point]
    return made_edges.clipped(model, made_edges.faced(model, placed, ''), (0, 2), ((0, x0, True), (0, x1, False), (1, z0, True), (1, z1, False)))


def beyond(model, rect):
    """`model` less what lies over the cells `rect` (x0, x1, z0, z1): the rest, cut along its lines."""
    x0, x1, z0, z1 = rect
    far = 1e9
    placed = lambda bone, point, normal=False: list(point) if normal else [v / made_ground.UNITS for v in point]
    found = made_edges.faced(model, placed, '')
    parts = (((0, -far, True), (0, x0, False)), ((0, x1, True), (0, far, False)), ((0, x0, True), (0, x1, False), (1, -far, True), (1, z0, False)),
             ((0, x0, True), (0, x1, False), (1, z1, True), (1, far, False)))
    return made_edges.built(model, [(f, tile_clip.clip([(p[0], p[2]) for p in f[6]], bounds)) for bounds in parts for f in found])


def grounds_of(world, zone, dress, under=(), ways=()):
    """ground_of_place(), and for each way of `ways` (buildings(): door, its gate's `opens`, the cells under its gate) the two states of
    the ground (tall-corners-design-2, rule A): the shut ground is this place's own with that door never opened (made_ground.shut_face)
    and nothing laid under its gate. Where the two are the same one ground stands; inside their box (made_ground.unlike_box) the open
    ground's pieces are drawn while the way is open (rows with `shown_when`), the shut ground's while it is shut (`gate`)."""
    parted = []
    for door, when, stands in ways if dress.get('ground') else ():
        shut, spare = made_ground.shut_face(zone, door), set(under) - set(stands)
        box = made_ground.unlike_box(ground_shapes(world, zone, dress, under)[3], ground_shapes(world, shut, dress, spare)[3])
        if box:
            parted.append((door, when, shut, spare, box))
    placed_, files = ground_of_place(world, zone, dress, under, beyond_=[way[4] for way in parted])
    for door, when, shut, spare, box in parted:
        opened, theirs = ground_of_place(world, zone, dress, under, cut=box)
        closed, more = ground_of_place(world, shut, dress, spare, cut=box)
        placed_ += [dict(r, shown_when=when) for r in opened] + [dict(r, gate=[list(door)]) for r in closed]
        files |= theirs | more
    return placed_, files


def ground_shapes(world, zone, dress, under=()):
    """(the zone as the made ground takes it, the dress's tops, its faces' rows, the faces) of an added place's made ground."""
    tops = made_ground.tops_of(dress)
    zone = made_ground.laid(made_water.under_rocks(zone), under)
    stood = stood_of(world, zone.get('zone')) if world and zone.get('kind') in OPEN + ('cave',) else set()
    if stood:      # no made rock between the camera and somebody
        with open(DRESS, encoding='utf-8') as f:
            views = json.load(f)['views']
        zone = dict(zone, stood=sorted(stood), pitch=views['cave' if zone.get('kind') == 'cave' and not zone.get('sky') else 'open'][0])
    cliffs = dress.get('cliffs') or {}

    def cliff(role):      # the side's row, where its courses and the wall under them were read
        name = cliff_row(role, zone, dress.get('cliff_sets', {}))
        course, bank = ('bare', name) if name == 'sand' else (name, name)
        return name if {'whole', 'half'} & set(cliffs.get(course, ())) and 'wall' in cliffs.get(bank, ()) else None
    row = (lambda role: 'cave') if coursed_cave(zone, dress) else cliff if cliffs else None
    return zone, tops, row, made_ground.faces(zone, tops, row) if dress.get('ground') else {}


def snowed(world, zone, chosen):
    """(`chosen`, the folder of the made pictures or None). Icefall: FireRed lays white snow on the high ground, the level tops of its mass,
    and a pale icy floor where RED walks (BUG-5e1a7c4b); both dresses, the second dress's floor by sinnoh_dress.floor_of."""
    if not world or not zone.get('zone', '').startswith(made_ice.SNOWED):
        return chosen, None
    model, settings, pictures = made_ice.material(snow=True)
    folder = made_ice.saved(pictures)
    donor = (model, settings, Pictures(world, folder))
    at = {m['name']: n for n, m in enumerate(model['materials'])}
    wear = {role: (donor, (at[name], None, made_ice.REPEAT)) for role, name in (('lid', 'ice_snow'), ('cave', 'ice_floor'), ('growth', 'ice_growth'))}
    wear['growth_edge'] = donor, (at['ice_growth_edge'], None, 1.0)
    return dict(chosen, **wear), folder


# FireRed's pale ground in a cave: no set and no floor of Let's Go's holds it, so it is a ground apart whatever its share of the cells
APART_ANY_SHARE = ('pale',)


LIGHT = lambda rgb: 0.2126 * rgb[..., 0].mean() + 0.7152 * rgb[..., 1].mean() + 0.0722 * rgb[..., 2].mean()


def sand_floored(zone):
    """Whether the floor a player sees in a cave is mostly its sand (Tanoby Key: 38 of 52 walked cells), Let's Go's own sand piece, not the
    dress's floor, which lies only round it."""
    if zone.get('kind') != 'cave' or not zone.get('floor'):
        return False
    kinds = [zone.get('floor_kinds', {}).get(c) for row in zone['floor'] for c in row if c != ' ']
    return 2 * kinds.count('sand') > len(kinds)


def want_over_sand(zone):
    """FireRed's own wall over its sand floor of the zone's tileset (dress.json `wall_over_sand`), where its floor is sand; else None."""
    if not sand_floored(zone):
        return None
    with open(DRESS, encoding='utf-8') as f:
        return json.load(f).get('wall_over_sand', {}).get(zone.get('tileset'))


def sand_light(world, rows):
    """The light of the sand picture (GroundTex01 named sand*) of the floor rows among `rows`, or None where none wears sand."""
    for row in rows:
        if row.get('dress') != FLOOR:
            continue
        with open(os.path.join(world, row['model']), 'rb') as f:
            data = f.read()
        j = json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])
        for m in j.get('materials', []):
            for w in m.get('extras', {}).get('lg_world', {}).get('maps', ()):
                if w['slot'] == 'GroundTex01' and w.get('texture', -1) >= 0:
                    texture = j['textures'][w['texture']]
                    image = j['images'][texture.get('source', next(iter(texture.get('extensions', {}).values()), {}).get('source'))]
                    if image.get('name', '').startswith('sand'):
                        with open(os.path.normpath(os.path.join(world, 'pieces', image['uri'])), 'rb') as f:
                            return LIGHT(mips.rgba(f.read()).astype(float))
    return None


def lifted_walls(world, rows, floor, want):
    """{a wall row, as written: the row with its wall picture (CliffTex01) lifted} for the rows whose picture stands over a tenth under `want`
    of the floor's light `floor`. No pixel goes past 255."""
    light = LIGHT
    out = {}
    for row in rows:
        with open(os.path.join(world, row['model']), 'rb') as f:
            data = f.read()
        length = struct.unpack_from('<I', data, 12)[0]
        j, rest = json.loads(data[20:20 + length]), data[20 + length:]
        slots = [w for m in j.get('materials', []) for w in m.get('extras', {}).get('lg_world', {}).get('maps', ())
                 if w['slot'] == 'CliffTex01' and w.get('texture', -1) >= 0]
        changed = {}      # texture -> the lifted picture's image
        for w in slots:
            texture = j['textures'][w['texture']]
            if w['texture'] in changed:
                continue
            source = texture.get('source', next(iter(texture.get('extensions', {}).values()), {}).get('source'))
            with open(os.path.normpath(os.path.join(world, 'pieces', j['images'][source]['uri'])), 'rb') as f:
                pixels = mips.rgba(f.read()).astype(float)
            now = light(pixels) / floor
            if now >= want - 0.1:
                continue
            gain = min(want * floor / light(pixels), 255 / pixels[..., :3].max())
            pixels[..., :3] *= gain
            folder = tempfile.mkdtemp()
            try:
                Image.fromarray(np.round(pixels).clip(0, 255).astype(np.uint8), 'RGBA').save(os.path.join(folder, 'lit_wall.png'))
                uri = Pictures(world, folder).uri('lit_wall', j['samplers'][texture['sampler']])
            finally:
                shutil.rmtree(folder, ignore_errors=True)
            changed[w['texture']] = len(j['images'])
            j['images'].append(dict(uri='../' + uri, mimeType=j['images'][source]['mimeType'], name='lit_wall'))
        if not changed:
            continue
        for number, image in changed.items():
            texture = j['textures'][number]
            if 'source' in texture:
                texture['source'] = image
            for extension in texture.get('extensions', {}).values():
                extension['source'] = image
        head = json.dumps(j, separators=(',', ':')).encode()
        head += b' ' * (-len(head) % 4)
        data = data[:8] + struct.pack('<I', 20 + len(head) + len(rest)) + struct.pack('<I', len(head)) + data[16:20] + head + rest
        model = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
        write(os.path.join(world, model), data)
        out[json.dumps(row, sort_keys=True)] = dict(row, model=model)
    return out


def sand_lit(world, zone, rows):
    """`rows` with the walls of a sand-floored cave lifted to FireRed's own ratio over that sand (BUG-5e1a7c6d: Tanoby Key's first dress)."""
    want, floor = want_over_sand(zone), None
    if want:
        floor = sand_light(world, rows)
    if not floor:
        return rows
    changed = lifted_walls(world, [r for r in rows if r.get('dress') == 'wall' and 'shown_when' not in r], floor, want)
    return [changed.get(json.dumps(r, sort_keys=True), r) for r in rows]


FLOOR_SLOTS = ('GrassTex01', 'GroundTex01')      # a floor's own picture: the lawn where it names one
WALL_SLOTS = dict(top=('GroundTex01', 'GroundTex02'), face=('CliffTex01', 'Rock_tex'))      # a wall piece's level faces and its sides
HUE_SLOTS = ('GrassTex01', 'GrassTex02', 'GroundTex01', 'GroundTex02', 'Rock_tex')      # a floor's or a rock's colour pictures
HUED = 1.3      # a wall's corner colours whose mean channels stand this far apart are another cave's paint (ALTERING's navy foot)


def in_light(channel):
    """sRGB 0..255 -> linear light 0..1."""
    v = np.asarray(channel, float) / 255
    return np.where(v <= 0.04045, v / 12.92, ((v + 0.055) / 1.055) ** 2.4)


def from_light(v):
    v = np.clip(v, 0, 1)
    return np.round(np.where(v <= 0.0031308, v * 12.92, 1.055 * v ** (1 / 2.4) - 0.055) * 255)


def to_colour(pixels, want):
    """`pixels` (rgba) with each colour's mean, in linear light, brought to `want` [r, g, b]; no pixel past white."""
    out = pixels.copy()
    for c in range(3):
        light, gain = in_light(pixels[..., c]), 1.0
        for _ in range(8):      # (a pixel cut at white takes less than its share: the rest take it)
            now = float(np.minimum(light * gain, 1).mean())
            if now <= 0:
                break
            gain *= want[c] / now
        out[..., c] = from_light(light * gain)
    return out


def _piece(world, row):
    with open(os.path.join(world, row['model']), 'rb') as f:
        data = f.read()
    length = struct.unpack_from('<I', data, 12)[0]
    return data, json.loads(data[20:20 + length]), data[20 + length:]


def _image(j, texture):
    t = j['textures'][texture]
    return t.get('source', next(iter(t.get('extensions', {}).values()), {}).get('source'))


def _pixels(world, j, texture):
    with open(os.path.normpath(os.path.join(world, 'pieces', j['images'][_image(j, texture)]['uri'])), 'rb') as f:
        return mips.rgba(f.read()).astype(float)


def _slots(j):
    for number, m in enumerate(j.get('materials', [])):
        for w in m.get('extras', {}).get('lg_world', {}).get('maps', ()):
            if w.get('texture', -1) >= 0:
                yield number, w['slot'], w['texture']


def _repicture(world, j, wants):
    """Each texture of `wants` of the piece `j` wears its picture brought to the mean its function says of the pixels; what changed."""
    changed = {}
    for texture, want in wants.items():
        pixels = _pixels(world, j, texture)
        pixels = to_colour(pixels, want(pixels))
        folder = tempfile.mkdtemp()
        try:
            Image.fromarray(pixels.astype(np.uint8), 'RGBA').save(os.path.join(folder, 'cave_colour.png'))
            uri = Pictures(world, folder).uri('cave_colour', j['samplers'][j['textures'][texture]['sampler']])
        finally:
            shutil.rmtree(folder, ignore_errors=True)
        changed[texture] = len(j['images'])
        j['images'].append(dict(j['images'][_image(j, texture)], uri='../' + uri))
    for number, image in changed.items():
        texture = j['textures'][number]
        if 'source' in texture:
            texture['source'] = image
        for extension in texture.get('extensions', {}).values():
            extension['source'] = image
    return changed


def _written(world, data, j, rest):
    head = json.dumps(j, separators=(',', ':')).encode()
    head += b' ' * (-len(head) % 4)
    data = data[:8] + struct.pack('<I', 20 + len(head) + len(rest)) + struct.pack('<I', len(head)) + data[16:20] + head + rest
    model = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
    write(os.path.join(world, model), data)
    return model


def cave_colours(world, zone, rows, floor=None):
    """`rows` with the walls of an added cave in FireRed's colours: its tops and its faces each keep the hue of FireRed's own tiles and stand
    over the floor's LIGHT as those do over FireRed's floor tile (dress.json `cave_colours`: the tile's colour in linear light over that
    floor's luminance, BUG-5e1a7c4c). Only the light comes from the floor: FireRed's rock over a floor of another hue stays its own colour,
    where the quotient colour by colour laid on our floor stood pink. Only the wall pieces' pictures change;
    a wall model's own hued corner colours, another cave's paint, are not worn. `floor`: the floor's colour in linear light where it is not
    the rows' own (a second dress's set floor)."""
    with open(DRESS, encoding='utf-8') as f:
        want = json.load(f).get('cave_colours', {}).get(zone.get('zone'))
    if not want:
        return rows

    for row in (r for r in rows if not floor and r.get('dress') == FLOOR):
        _, j, _ = _piece(world, row)
        found = {slot: texture for _, slot, texture in _slots(j)}
        # (a made floor that names no slots: its first picture is the floor's own)
        own = next((m['pbrMetallicRoughness']['baseColorTexture']['index'] for m in j.get('materials', [])
                    if 'baseColorTexture' in m.get('pbrMetallicRoughness', {})), None)
        texture = next((found[s] for s in FLOOR_SLOTS if s in found), own)
        if texture is not None:
            pixels = _pixels(world, j, texture)
            floor = [float(in_light(pixels[..., c]).mean()) for c in range(3)]
            break
    if not floor:
        return rows
    light = 0.2126 * floor[0] + 0.7152 * floor[1] + 0.0722 * floor[2]
    made, out = {}, []
    for row in rows:
        if row.get('dress') == FLOOR or 'model' not in row:
            out.append(row)
            continue
        if row['model'] not in made:
            data, j, rest = _piece(world, row)
            wants = {}
            for kind, names in WALL_SLOTS.items():
                for _, slot, texture in _slots(j):
                    if kind in want and slot in names:
                        wants.setdefault(texture, lambda pixels, k=kind: [want[k][c] * light for c in range(3)])
            changed = _repicture(world, j, wants)
            rest, painted = unpainted(j, rest, {number for number, slot, _ in _slots(j) if slot in WALL_SLOTS['face']})
            model = _written(world, data, j, rest) if changed or painted else row['model']
            made[row['model']] = model
        out.append(dict(row, model=made[row['model']]))
    return out


def cave_hues(world, zone, rows):
    """`rows` with an added cave's floors and loose rocks in the hue of FireRed's own tiles, each picture as bright as it was (dress.json
    `cave_hues`, D-2377). A floor is a row marked FLOOR; a loose rock is an unmarked row's material with a rock picture (`Rock_tex`)."""
    with open(DRESS, encoding='utf-8') as f:
        want = json.load(f).get('cave_hues', {}).get(zone.get('zone'))
    if not want:
        return rows
    weights = (0.2126, 0.7152, 0.0722)

    def hued(hue):
        theirs = [float(in_light(v)) for v in hue]
        theirs_light = sum(w * v for w, v in zip(weights, theirs))

        def of(pixels):
            own = sum(w * float(in_light(pixels[..., c]).mean()) for c, w in enumerate(weights))
            return [v / theirs_light * own for v in theirs]
        return of

    made, out = {}, []
    for row in rows:
        kind = 'floor' if row.get('dress') == FLOOR else 'stone' if not row.get('dress') else None
        if 'model' not in row or kind not in want or not row['model'].endswith('.glb'):
            out.append(row)
            continue
        key = (row['model'], kind)
        if key not in made:
            data, j, rest = _piece(world, row)
            rocks = {number for number, slot, _ in _slots(j) if slot == 'Rock_tex'}
            wants = {texture: hued(want[kind]) for number, slot, texture in _slots(j)
                     if slot in HUE_SLOTS and (kind == 'floor' or number in rocks)}
            made[key] = _written(world, data, j, rest) if _repicture(world, j, wants) else row['model']
        out.append(dict(row, model=made[key]))
    return out


def cave_files(world, zone, rows):
    """An added cave's pieces and the pictures they wear: a piece coloured again (`cave_colours`, `cave_hues`) names new ones, which the
    place's made record must hold. Nothing for another place."""
    with open(DRESS, encoding='utf-8') as f:
        dress = json.load(f)
    if zone.get('zone') not in dress.get('cave_colours', {}) and zone.get('zone') not in dress.get('cave_hues', {}):
        return set()
    out = set()
    for model in {r['model'] for r in rows if r.get('model', '').endswith('.glb')}:
        out |= {model, *worn(_piece(world, dict(model=model))[0])}
    return out


def unpainted(j, rest, walls):
    """(the binary chunk with the corner colours of the materials `walls` white where their mean is hued, whether any was)."""
    rest, painted = bytearray(rest), False
    for mesh in j.get('meshes', []):
        for part in mesh['primitives']:
            number = part.get('attributes', {}).get('COLOR_0')
            if part.get('material') not in walls or number is None:
                continue
            a = j['accessors'][number]
            view, width = j['bufferViews'][a['bufferView']], int(a['type'][-1])
            kind, size, one = {5121: ('B', 1, 255), 5123: ('H', 2, 65535), 5126: ('f', 4, 1.0)}[a['componentType']]
            step, start = view.get('byteStride') or size * width, 8 + view.get('byteOffset', 0) + a.get('byteOffset', 0)
            values = [struct.unpack_from('<3' + kind, rest, start + k * step) for k in range(a['count'])]
            mean = [sum(v[c] for v in values) / len(values) for c in range(3)]
            if max(mean) > HUED * min(mean):
                for k in range(a['count']):
                    struct.pack_into('<3' + kind, rest, start + k * step, *([type(values[0][0])(one)] * 3))
                painted = True
    return bytes(rest), painted


def banded(world, zone, chosen):
    """(`chosen`, the folder of the made picture or None). FireRed's pale cave (made_ground.pale_floor): the rest of its floor wears the made
    pale stone as dark as FireRed's band, and the pale stone's apart piece fades into it (BUG-5e1a7c22)."""
    if not made_ground.pale_floor(zone):
        return chosen, None
    folder = None
    if 'band_floor' in chosen:
        out = dict(chosen, cave=chosen['band_floor'])
    else:      # a floor laid without the two-ground material: the made stone at the band's tone
        model, settings, pictures = made_ice.pale_material(made_ice.BAND)
        folder = made_ice.saved(pictures)
        out = dict(chosen, cave=((model, settings, Pictures(world, folder)), (0, None, made_ice.REPEAT)))
    if 'apart_pale_floor' in out:
        out['apart_pale'] = out['apart_pale_floor']
    return out, folder


def ground_of_place(world, zone, dress, under=(), cut=None, beyond_=()):
    """(the pieces of an added place's made ground, their files); ([], set()) where its kind has none. `cut`: the cells (x0, x1, z0, z1) it is
    cut to; `beyond_`: boxes of cells it keeps nothing over."""
    placed_, files = [], set()
    zone, tops, row, shapes = ground_shapes(world, zone, dress, under)
    chosen = {}      # role -> (donor, how it is worn): a later row of the dress says more than an earlier one
    for donor, wear in dress.get('ground') or ():
        chosen.update({role: (donor, worn_) for role, worn_ in wear.items()})
    chosen, pictured_in = snowed(world, zone, chosen)
    chosen, banded_in = banded(world, zone, chosen)
    half = made_ground.surface(zone, tops) if shapes else {}
    apart = set()
    if zone.get('kind') == 'cave':      # a kind of floor laid apart: fewer half cells than the plain floor (G1)
        count = collections.Counter(role for _, role in half.values())
        apart = {r for r in ('sand', 'pale') if count[r] and (r in APART_ANY_SHARE or count[r] < count['cave'] + count['ground']) and 'apart_' + r in chosen}
        worn_as = {r: 'apart_' + r for r in apart}
        if 'sand' in apart and zone.get('tileset') == dress.get('sand_of') and 'apart_sand_own' in chosen:      # FireRed's sand here is Rock Tunnel's
            worn_as['sand'] = 'apart_sand_own'
        chosen.update({r: chosen[w] for r, w in worn_as.items()})
    if zone.get('kind') == 'cave':
        chosen = lit_tops(zone, chosen, half)
    beach = made_ground.beaches(half) if 'beach' in chosen else set()      # sand against lawn wears the lawn's leaf rim (BUG-5e1a7c26)
    shapes = made_ground.beach_faces(shapes, beach)
    way = {}
    if zone.get('kind') in OPEN and {'rim_way', 'rim_beach'} & set(chosen):      # the cliff's rim beside a way (BUG-5e1a7c25)
        made_ground.rock_field(zone, way)
    shapes, soft = made_ground.way_rim(shapes, half, {c: r for c, g in way.items() if (r := 'rim_beach' if g == 'sand' else 'rim_way') in chosen})
    rim = made_ground.path_rim(half, beach) if 'path' in shapes or beach else set()
    band = {}
    if apart:      # a soft band inside its own cells, corners round (G2)
        kinds = zone.get('floor_kinds', {})
        shut = {(x, z) for z, row in enumerate(zone.get('floor', ())) for x, c in enumerate(row) if kinds.get(c) in ('pit', 'ladder', 'ladder_up', 'stairs')}
        shut |= {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c != '.'}      # a shut cell: a wall or a thing
        rim, band = made_ground.apart_rim(half, apart, shut), dict(band=made_land.CAVE_BAND)
    by_donor = {}
    for role in shapes:
        found = wear_of(chosen, role)
        if found:
            by_donor.setdefault(id(found[0]), (found[0], {}))[1][role] = found[1]
    standing = lambda role: role in ('wall', 'lid', 'shore', 'nose', 'pit', 'waterfall', 'pier') or role.startswith(made_ground.COURSED)
    lawn = {'grass'} if dress.get('lawn') else set()      # the lawn under grass cells stands on a second dress's floor: the tufts grow from it
    for donor, wear in by_donor.values():      # the walls and the floor in pieces of their own: a second dress takes the floor's alone
        parts = {}
        for r, w in wear.items():      # a ground apart in a piece of its own: a second dress keeps it (sinnoh_dress.APART); so it keeps the
            # sand under the lawn's leaf rim, which is a lawn's edge and no floor of its own (BUG-5e1a7c39)
            parts.setdefault('wall' if standing(r) else True if r in lawn or r == 'beach' else 'apart' if r in apart else FLOOR, {})[r] = w
        for mark, part in sorted(parts.items(), key=lambda p: ('wall', FLOOR, 'apart', True).index(p[0])):      # walls first
            mark = FLOOR if mark == 'apart' else mark
            if not part:
                continue
            model = clear_of_gates(made_ground.model_of({role: shapes[role] for role in part}, part, donor[0], rim, **band,
                                                      **({'own': soft} if soft else {})), zone)
            slate = chosen.get('slate_twins')
            if slate and donor is slate[0] and zone.get('slate'):
                model = on_slate(model, slate[1][0], {tuple(c) for c in zone['slate']})
            if cut or beyond_:
                model = within(model, cut) if cut else model
                for box in beyond_:
                    model = beyond(model, box)
                if not any(p['faces'] for m in model['meshes'] for p in m['polys']):
                    continue
            piece, theirs = made_piece(world, model, donor, zone)
            piece['dress'] = mark
            placed_.append(piece)
            files |= theirs
    for folder in (pictured_in, banded_in):
        if folder:
            shutil.rmtree(folder, ignore_errors=True)
    return placed_, files


LADDER_SHORT = 2.0      # cells: a ladder no taller is one Let's Go stands in a hole (1.47; up a wall 3.22)
LADDER_DOWN_FROM = 'r010d0101'      # Victory Road holds only the tall one
LADDER, LADDER_FROM = 'ladder001', 'r023d0101'      # D-1665: Let's Go's own ladder; Victory Road's where the kind's donor has none


def cell_things(zone, pieces):
    """(pieces, `shown` rows, files) of an added place's cells that are more than ground: a ladder's opening, a pit, thin ice's states
    (the game shows the row its cell's ice is in)."""
    placed_, shown, files = [], [], set()
    kinds = zone.get('floor_kinds', {})

    def ladder(x, z, down):
        """Let's Go's ladder in the cell's north half: down, its foot at the bottom of the pit (made_ground.PIT); up, at the wall's foot."""
        with open(DRESS, encoding='utf-8') as f:
            donor = json.load(f)['kinds'].get(dress_kind(zone), {}).get('from', LADDER_FROM)
        found = pieces.way_ladder(donor, down)
        if not found:
            return None
        uri, used = found[:2]
        files.update([uri], used)
        floor = zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
        return dict(model=uri, at=[x + 0.5, round(floor - (made_ground.PIT if down else 0) - pieces.low[uri], 4), round(z + pieces.size[uri][1] / 2, 4)],
                    turn=0, scale=[1, 1, 1])

    def stand(kind, x, z, **more):
        uri, used, _, _ = pieces.by_rule(kind)
        files.update([uri], used)
        floor = zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
        return dict(model=uri, at=[x + 0.5, floor, z + 0.5], turn=0, scale=[1, 1, 1], **more)
    for z, row in enumerate(zone.get('floor', ())):
        for x, letter in enumerate(row):
            kind = kinds.get(letter)
            if zone['cells'][z][x] in '#~ ':
                continue
            if kind in ('ladder', 'ladder_up'):
                placed_ += [row for row in [ladder(x, z, kind == 'ladder')] if row]
            elif kind == 'pit':
                placed_.append(stand('floor_hole', x, z))
            elif kind == 'thin_ice':
                shown += [stand(piece, x, z, shown_when=[dict(cell=[x, z], ice=state)])
                          for piece, state in (('ice_cracked', 'cracked'), ('floor_hole', 'broken'))]      # whole: the sheet itself
    return placed_, shown, files


def outline(cells):
    """The shut cells of a room's outline: those joined to the zone's edge."""
    seen = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '#' and (x in (0, len(row) - 1) or z in (0, len(cells) - 1))]
    found = set(seen)
    while seen:
        x, z = seen.pop()
        for (dx, dz), _ in made_edges.SIDES:
            n = x + dx, z + dz
            if n not in found and 0 <= n[1] < len(cells) and 0 <= n[0] < len(cells[n[1]]) and cells[n[1]][n[0]] == '#':
                found.add(n)
                seen.append(n)
    return found


def lift_dress(romfs, world, work, name, zones, dress):
    """`dress` for the zone `name`: a lift is a room of its building, and wears the wall of the room behind its door (made_rooms.donor)."""
    row = made_rooms.donor(name, zones) if name.endswith('_elevator') else None
    wall = row and room_wear(romfs, world, work, row)
    return dict(dress, room_wall=wall) if wall else dress


def stood_of(world, zone):
    """The cells the layers stand a person or a ball on in `zone`."""
    path = os.path.join(world, 'layers', str(zone) + '.json')
    if not os.path.isfile(path):
        return set()
    with open(path, encoding='utf-8') as f:
        layer = json.load(f)
    return {tuple(v) for each in [layer] + layer.get('also', []) for k, v in each.get('cells', {}).items() if k.startswith('npc:')}


def tiles_of(world, name):
    """(the tile numbers of the place's cells, {form: the same of its other layouts}) as layers/<name>.json holds them; empty where none."""
    path = os.path.join(world, 'layers', name + '.json')
    if not os.path.isfile(path):
        return (), {}
    with open(path, encoding='utf-8') as f:
        layer = json.load(f)
    return layer.get('tiles', ()), layer.get('tiles_forms', {})


def room_walls(world, zone, dress, cells, stood=(), counters=(), posts=(), wells=()):
    """(the pieces of a room's walls by rule (made_rooms.py), their files, the shut cells they draw) or ([], set(), set()). A room's every
    shut cell is drawn by the one rule; elsewhere the outline of `cells` alone. `counters`: the cells of FireRed's counter behaviour."""
    worn_, height = dress.get('room_wall'), dress.get('edges', {}).get('r', {}).get('tall') or made_rooms.TALL
    found = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c not in '.~'} if zone.get('kind') == 'room' else outline(cells)
    if not (worn_ and found):
        return [], set(), set()
    donor, material, repeat = worn_
    rows = [''.join('#' if (x, z) in found else '~' if c == '~' else '.' for x, c in enumerate(row)) for z, row in enumerate(cells)]
    with open(DRESS, encoding='utf-8') as f:
        pitch = json.load(f)['room_pitch']
    quads = {}
    sky, cap = bool(zone.get('sky')), counter_patch(dress.get('room_cap'), small=True)
    stands = {(x, z) for x, z, _, _ in posts}
    drawn = made_rooms.walls(rows, height, pitch, repeat, set(stood) | stands, shown=stood_of(world, zone.get('zone')), counters=counters,
                             patch=counter_patch(dress.get('room_counter')), cap_patch=cap, sky=sky, beside=zone.get('tileset') not in made_tiled.SETS,
                             bands=dress.get('room_bands') or ())
    north = dress.get('room_north')
    if north:      # the faces that look south off the outline's north edge: the brick run, or a pillar in FireRed's column
        first = min((z for z, row in enumerate(cells) if set(row) & set('.~')), default=0)
        for i, ((x, z), kind, corners, normal) in enumerate(drawn):
            if kind == 'wall' and tuple(normal) == (0, 0, 1) and z == first - 1:
                part = 'pillar' if x in north['pillars'] else 'brick'
                scale = height if part == 'pillar' else 1.0
                drawn[i] = ((x, z), part, [(point, (point[0] - x, point[1] / scale)) for point, _ in corners], normal)
    for quad in made_rooms.looped(drawn + made_rooms.posts(posts, repeat, True) + made_rooms.wells(wells, WELL), dress.get('room_loop')):
        quads.setdefault(quad[1], []).append(quad)
    out, files = [], set()

    def piece(these, worn, own=None, mark=''):
        """One piece of `these` quads in the donor's material `worn` = (source, material, _), else in our own flat colour `own`; `mark`: ends its
        material's name, and the row says `fourth_wall`."""
        def named(model, settings):
            if mark:
                model = dict(model, materials=[dict(m, name=m['name'] + mark) for m in model['materials']])
                settings = [dict(s, name=s['name'] + mark) if isinstance(s, dict) and 'name' in s else s for s in settings]
            return model, settings
        if worn:
            source, number, _ = worn
            model, settings = named(*made_rooms.model_of(these, number, (source[0], source[1])))
            made, more = made_piece(world, model, (source[0], settings, source[2]), zone)
        else:
            shape, theirs, folder = made_gates.own(own, 1)
            model, settings = named(*made_rooms.model_of(these, 0, (shape, theirs)))
            made, more = made_piece(world, model, (shape, settings, Pictures(world, folder)), zone)
            shutil.rmtree(folder, ignore_errors=True)
        out.append(dict(made, dress='wall', **({'fourth_wall': True} if mark else {})))
        files.update(more)

    # the black over the walls and on a thick south wall: the donor room's own plane's material, else black by rule under that name
    black = next((n for n, m in enumerate(donor[0]['materials']) if m.get('name', '').startswith(BACKDROP)), None)
    black = None if black is None else (donor, black, 1.0)
    for kind, worn, own in (('wall', worn_, None), ('cap', dress.get('room_cap'), 'wall_cap'), ('counter', dress.get('room_counter'), 'wall_counter'),
                            ('black', black, 'bm_combg_made'), ('foot', None, 'post_foot'), ('band', None, 'post_ring'), ('mark', None, 'floor_lamp'), ('brick', (north or {}).get('brick'), None), ('pillar', (north or {}).get('pillar'), None)):
        if quads.get(kind):
            piece(quads[kind], worn, own)
    if zone.get('kind') in ('room', 'gate'):      # the side it lacks, under a name the game knows (BUG-5e1a7c5d)
        ways = {tuple(c) for d in zone.get('doors', ()) if d.get('dir') == 'south' for c in d['cells']}
        south = made_rooms.fourth(cells, height, repeat, dress.get('room_bands') or (), ways, sky)
        if south:
            piece(made_rooms.looped(south['wall'], dress.get('room_loop')), worn_, mark='_fourthwall')
            piece(south['black'], black, 'bm_combg_made', mark='_fourthwall')
    if not sky:      # a roof is open
        piece(made_rooms.lid(rows, height, skirt.BORDER_REACH, made_rooms.BLACK_SOUTH, pitch, stood, stood_of(world, zone.get('zone')), counters), black, 'bm_combg_made')
    return out, files, found


def skinned(romfs, world, work, texdir, name):
    """Lays dress.json `skins[name]` over a donor's decoded pictures: each picture of `over` becomes another zone's `picture`, its tones times
    `gain` (one figure, or one a colour); a row with `new` writes it under that name. The donor's shapes and their places on the picture stay. A row whose zone or picture the world lacks changes nothing.
    A row with `grey` [darkest, lightest] has no other picture: each picture of `over` keeps its own lines, its tones grey between the two."""
    if not name:
        return
    with open(DRESS, encoding='utf-8') as f:
        rows = json.load(f)['skins'][name]
    for row in rows:
        if 'grey' in row:
            for over in row['over']:
                greyed(os.path.join(texdir, over + '.png'), *row['grey'])
            continue
        path = os.path.join(world, 'zones', row['from'] + '.json')
        if not os.path.isfile(path):
            continue
        with open(path, encoding='utf-8') as f:
            source = json.load(f).get('source')
        theirs = source and os.path.join(read_source(romfs, source, work)[2], row['picture'] + '.png')
        if not theirs or not os.path.isfile(theirs):
            continue
        with Image.open(theirs) as picture:
            picture = picture.convert('RGBA')
        gain = row.get('gain', 1.0)
        gains = gain if isinstance(gain, list) else [gain] * 3
        picture = picture.point([min(255, round(v * g)) for g in gains for v in range(256)] + list(range(256)))
        if 'new' in row:      # a picture of our own name, for a material again (made_gates.repictured)
            picture.save(os.path.join(texdir, row['new'] + '.png'))
        for over in row.get('over', ()):
            target = os.path.join(texdir, over + '.png')
            if os.path.isfile(target):
                picture.save(target)


def greyed(path, darkest, lightest):
    """The picture at `path`, where one is, in grey: its darkest tone at `darkest`, its lightest at `lightest`, its alpha kept."""
    if not os.path.isfile(path):
        return
    with Image.open(path) as picture:
        picture = picture.convert('RGBA')
    tone = picture.convert('L')
    low, high = tone.getextrema()
    tone = tone.point([round(darkest + (min(max(v, low), high) - low) * (lightest - darkest) / max(high - low, 1)) for v in range(256)])
    Image.merge('RGBA', (tone, tone, tone, picture.getchannel('A'))).save(path)


def edge_source(romfs, world, work, asked):
    """(model, settings, texture folder, placed in cells) of the zone a row of dress.json's `edges` cuts from, or None."""
    path = os.path.join(world, 'zones', asked['from'] + '.json')
    if not os.path.isfile(path):
        return None
    with open(path, encoding='utf-8') as f:
        source = json.load(f).get('source')
    if not source:
        return None
    model, settings, texdir = read_source(romfs, source, work)
    skinned(romfs, world, work, texdir, asked.get('skin'))

    def here(bone, point, direction=False):
        at = placed(model['bones'], bone, point, direction)
        return at if direction else [c / UNITS for c in at]
    return model, settings, texdir, here


def let_go(source):
    """What gf2glb has kept of a source model an edge was cut from, dropped once its cuts are made: the whole zone's decoded vertices."""
    for mesh in source[0].get('meshes', ()) if source else ():
        gf2glb._DECODED.pop(id(mesh), None)


def edge_model(world, source, found):
    """(the piece's path, its files, what to add to the floor's height) of one cut (model, (middle x, lowest y, middle z))."""
    cut, (mx, level, mz) = found
    data, _ = zone_glb(cut, source[1], Pictures(world, source[2]), 'piece', {'piece': (mx, mz, 1, 1)})
    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
    write(os.path.join(world, uri), data)
    return uri, {uri, *worn(data)}, -level


def edge_piece(romfs, world, work, asked):
    """(the piece's path, its files, the level it was cut at) of the straight length `asked` (a row of dress.json's `edges`) cut from its zone
    (made_edges.straight), its middle at the piece's own; None where the world or the model has none."""
    source = edge_source(romfs, world, work, asked)
    found = source and (made_edges.clump(source[0], source[3], asked['material']) if asked.get('whole')      # a round bush is not cut
                        else (made_edges.even if asked.get('even') else made_edges.straight)(source[0], source[3], asked['material'], asked['length']))
    if not found:
        let_go(source)
        return None
    uri, files, lift = edge_model(world, source, found)
    let_go(source)
    return uri, files, -lift


def edge_shapes(romfs, world, work, asked, boxed=False):
    """(dict(model, lengths={length: [(path, lift)]}, corner=(path, lift) or None), files) for a row with `lengths`: up to `variants` cuts of
    each length from different places, and the outer corner; (None, set()) where the world or the model has no length at all. `boxed`: a cave's
    rock, each length a box (made_edges.walled)."""
    source = edge_source(romfs, world, work, asked)
    lengths, files, corner = {}, set(), None
    heights, tall = {}, None      # uri -> the cut's height in cells, where a side is fitted to it; a wall's height
    longer = {}      # uri -> (path, lift) of the same cut raised for a tall face
    sided = bool(asked.get('top')) and asked.get('foot') is None      # a room's wall, a lip at the ground: no side to fit
    for length in asked['lengths'] if source else []:
        material = asked['material'] if isinstance(asked['material'], str) else tuple(asked['material'])
        for found in made_edges.straights(source[0], source[3], material, length, asked.get('variants', 1), asked.get('tall', 1.2), asked.get('foot'), boxed=boxed):
            uri, theirs, lift = edge_model(world, source, found)
            lengths.setdefault(length, []).append((uri, lift))
            tall = tall or found[0].get('height')
            if sided and found[0].get('height'):
                heights[uri] = round(found[0]['height'], 4)
                up = made_edges.raised(found[0], source[3], found[1][1], found[0]['height'], TALL, found[1][2])
                if up:
                    other, more, its_lift = edge_model(world, source, (up, found[1]))
                    longer[uri], heights[other], files = (other, its_lift), TALL, files | more
            files |= theirs
    inside = {}      # end -> [(path, lift)] of a cell's length mitred there for an inside corner (a cliff with corners alone)
    for end, ends in (('west', (True, False)), ('east', (False, True)), ('both', (True, True))) if sided and lengths and asked.get('corner') else ():
        material = asked['material'] if isinstance(asked['material'], str) else tuple(asked['material'])
        for found in made_edges.straights(source[0], source[3], material, 1, asked.get('variants', 1), asked.get('tall', 1.2), ends=ends, boxed=boxed):
            uri, theirs, lift = edge_model(world, source, found)
            inside.setdefault(end, []).append((uri, lift))
            files |= theirs
            if found[0].get('height'):
                heights[uri] = round(found[0]['height'], 4)
                up = made_edges.raised(found[0], source[3], found[1][1], found[0]['height'], TALL, found[1][2])
                if up:
                    other, more, its_lift = edge_model(world, source, (up, found[1]))
                    longer[uri], heights[other], files = (other, its_lift), TALL, files | more
    if not lengths:
        let_go(source)
        return None, set()
    found = asked.get('corner') and made_edges.corner(source[0], source[3], asked['material'], boxed=boxed,
                                                      over=0.0 if asked.get('top') == 0 else None)      # a rock in water shows over it
    if found:
        uri, theirs, lift = edge_model(world, source, found)
        corner = (uri, lift)
        if sided and found[0].get('height'):      # corner() says its highest point: its height is above its own level
            heights[uri] = round(found[0]['height'] - found[1][1], 4)
        files |= theirs
    let_go(source)
    model, lift = lengths[max(lengths)][0]      # what a wall the layers shut wears (made_blocked)
    return dict(model=model, lift=lift, length=max(lengths), lengths=lengths, corner=corner, **({'inside': inside} if inside else {}), **({'heights': heights} if heights else {}), **({'raised': longer} if longer else {}), **({'tall': tall} if tall else {}), **({'boxed': True} if boxed else {})), files


def tree_profile(model, middle, bands=12):
    """[(height over the tree's lowest point, its widest distance from the trunk's middle)] in `bands` heights, the top last."""
    points = [c for _, corners, _ in triangles(model, (0, 0)) for c in corners]
    if not points:
        return []
    low = min(p[1] for p in points)
    high = max(p[1] for p in points) - low
    out, wide = [], 0.0
    for i in range(bands):
        inside = [math.hypot(p[0] - middle[0], p[2] - middle[1]) for p in points if high * i / bands <= p[1] - low <= high * (i + 1) / bands + 1e-9]
        wide = max(inside) if inside else wide
        out.append((round(high * (i + 1) / bands, 4), round(wide, 4)))
    return out


def leaf_alpha(model, material, texdir):
    """{material: (its picture's see-through, the share under which it is cut)} of `material`, as tree_seen takes it; {} where it is
    not cut."""
    found = next((m for m in model['materials'] if m.get('name') == material), None)
    if not found or not found.get('switches', {}).get('DiscardEnable') or not found.get('maps'):
        return {}
    name = model['textures'][dict(found['maps']).get('Texture01', found['maps'][0][1])]
    path = os.path.join(texdir, name + '.png')
    if not os.path.isfile(path):
        return {}
    with Image.open(path) as picture:
        return {material: (picture.convert('RGBA').getchannel('A'), found.get('values', {}).get('DiscardValuie', 0.5))}


def tree_seen(model, middle, alpha, bands=16, step=0.02):
    """[(height over the tree's lowest point, its seen half-width)] in `bands` heights, the top last: half the length of a level line that
    the crown covers, the holes of `alpha`'s pictures left out, the mean over the four sides at 0, 45, 90 and 135 degrees."""
    faces, low, high = [], math.inf, -math.inf
    for group in model.get('groups', ()) if isinstance(model, dict) else ():
        mesh = model['meshes'][group['mesh']]
        _, cols = gf2glb.decoded(mesh)
        for poly in mesh['polys']:
            name = model['materials'][poly['material']]['name']
            for t in range(0, len(poly['faces']) - 2, 3):
                ids = poly['faces'][t:t + 3]
                points = [[c / UNITS for c in placed(model['bones'], group['bone'], cols[0][v][:3])] for v in ids]
                low, high = min(low, *(p[1] for p in points)), max(high, *(p[1] for p in points))
                if name in alpha or not alpha:
                    faces.append((alpha.get(name), [(p, cols[3][v][:2] if 3 in cols else (0, 0)) for p, v in zip(points, ids)]))
    if low > high:
        return []
    span, out = high - low, []
    ways = [(math.cos(math.radians(a)), math.sin(math.radians(a))) for a in (0, 45, 90, 135)]
    for band in range(bands):
        lengths = []
        for part_ in (0.25, 0.75):
            y = low + span * (band + part_) / bands
            crossed = []      # (the picture, the two ends where a face crosses the height)
            for picture, corners in faces:
                ends = []
                for (p, u), (q, w) in zip(corners, corners[1:] + corners[:1]):
                    if (p[1] - y) * (q[1] - y) < 0:
                        k = (y - p[1]) / (q[1] - p[1])
                        ends.append(([p[i] + k * (q[i] - p[i]) for i in (0, 2)], [u[i] + k * (w[i] - u[i]) for i in (0, 1)]))
                if len(ends) == 2:
                    crossed.append((picture, ends))
            for cos, sin in ways:
                covered_ = set()
                for picture, ((p, u), (q, w)) in crossed:
                    a, b = ((e[0] - middle[0]) * cos + (e[1] - middle[1]) * sin for e in (p, q))
                    n = max(1, int(abs(b - a) / (step / 2)) + 1)
                    for i in range(n):
                        k = (i + 0.5) / n
                        if picture:
                            image, cut = picture
                            s, t = (u[j] + k * (w[j] - u[j]) for j in (0, 1))
                            if image.getpixel((int(s % 1 * image.width) % image.width, int((1 - t) % 1 * image.height) % image.height)) < cut * 255:
                                continue
                        covered_.add(math.floor((a + k * (b - a)) / step))
                lengths.append(len(covered_) * step)
        out.append((round(span * (band + 1) / bands, 4), round(sum(lengths) / len(lengths) / 2, 4)))
    return out


def footprint(model):
    """The widest of a model's ground extents, in cells."""
    points = [c for _, corners, _ in triangles(model, (0, 0)) for c in corners]
    return max(max(p[i] for p in points) - min(p[i] for p in points) for i in (0, 2)) if points else 0.0


def crown_from(model, crown):
    """How far over a tree's lowest point its crown begins (the lowest corner of `crown`'s faces), in cells at scale 1."""
    low, begins = math.inf, math.inf
    for group in model.get('groups', ()) if isinstance(model, dict) else ():
        mesh = model['meshes'][group['mesh']]
        _, cols = gf2glb.decoded(mesh)
        for poly in mesh['polys']:
            heights = [placed(model['bones'], group['bone'], cols[0][v][:3])[1] / UNITS for v in poly['faces']]
            low = min(low, *heights)
            if model['materials'][poly['material']]['name'] == crown:
                begins = min(begins, *heights)
    return round(begins - low, 4) if begins < math.inf else 0.0


# What stands for a gate the layers name no model for (their `make`): a Let's Go gate piece; a shutter is the hideout's or Silph's own card door.
# Let's Go has no piece for a counter, an electric beam, a gym's barrier or a nameless gate: made by rule (made_gates).
GATE_PIECES = {'mansion_gate': 't009r02_door01', 'league_door': 't010champ_door01', 'rock_barrier': 'kairiki_wall'}


def runs(cells):
    """[(cells of one straight run, turned)]: rows of cells side by side first (turn 0), what is left in columns (turn 90)."""
    left = {tuple(c) for c in cells}
    out = []
    for step, turn in (((1, 0), 0), ((0, 1), 90)):
        for c in sorted(left, key=lambda c: (c[1], c[0])):
            if c not in left:
                continue
            run = [c]
            while (run[-1][0] + step[0], run[-1][1] + step[1]) in left:
                run.append((run[-1][0] + step[0], run[-1][1] + step[1]))
            if len(run) > 1:
                out.append((run, turn))
                left.difference_update(run)
    return out + [([c], 0) for c in sorted(left, key=lambda c: (c[1], c[0]))]


def lengths(cells, slanted=False):
    """[((x, z) of the middle, turn, length in cells, its cells)] of the pieces along `cells`: the straight runs (runs()), and with `slanted`
    a piece from middle to middle of two cells that touch by a corner alone, so that a slanted line reads as one."""
    all_ = {tuple(c) for c in cells}
    straight = runs(cells)
    alone_ = {run[0] for run, _ in straight if len(run) == 1}
    links = [((x, z), (x + dx, z + 1)) for x, z in sorted(all_, key=lambda c: (c[1], c[0])) for dx in (1, -1)
             if slanted and (x + dx, z + 1) in all_ and (x + dx, z) not in all_ and (x, z + 1) not in all_ and {(x, z), (x + dx, z + 1)} & alone_]
    linked = {c for link in links for c in link}
    out = [((sum(c[0] for c in run) / len(run) + 0.5, sum(c[1] for c in run) / len(run) + 0.5), turn, len(run), run)
           for run, turn in straight if len(run) > 1 or run[0] not in linked]
    return out + [(((a[0] + b[0]) / 2 + 0.5, (a[1] + b[1]) / 2 + 0.5), 315 if b[0] > a[0] else 45, round(math.sqrt(2), 4), [a, b]) for a, b in links]


# The way a piece's length runs for each turn of lengths().
ALONG = {0: (1.0, 0.0), 90: (0.0, 1.0), 315: (0.7071, 0.7071), 45: (-0.7071, 0.7071)}


def clear_of_fences(at, turn, length, floor, fences):
    """(middle, length) of the longest stretch of a piece's line that no fence of Let's Go stands on; None where less than half a cell is free:
    the fence shuts the line already. `fences`: the corners of its triangles in the zone's cells."""
    (x, z), (dx, dz) = at, ALONG[turn]
    boxes = [(min(c[0] for c in f) - 0.1, max(c[0] for c in f) + 0.1, min(c[2] for c in f) - 0.1, max(c[2] for c in f) + 0.1)
             for f in fences if max(c[1] for c in f) > floor + 0.05 and min(c[1] for c in f) < floor + 1]
    step, count = 0.05, int(round(length / 0.05))
    free = []
    for i in range(count):
        s = -length / 2 + (i + 0.5) * step
        px, pz = x + dx * s, z + dz * s
        free.append(not any(a <= px <= b and c <= pz <= d for a, b, c, d in boxes))
    if all(free):
        return at, length
    best, start = (0, 0), None
    for i, f in enumerate(free + [False]):
        if f and start is None:
            start = i
        elif not f and start is not None:
            best, start = max(best, (i - start, start)), None
    size = round(best[0] * step, 4)
    if size < 0.5:
        return None
    middle = -length / 2 + (best[1] + best[0] / 2) * step
    return (round(x + dx * middle, 4), round(z + dz * middle, 4)), size


def made_gate(gate, zone, model, materials, pictures, world, fences=()):
    """(the pieces, their files) of a gate made by rule (made_gates), each straight run of its cells its own length."""
    out, files = [], set()
    for (x, z), turn, length, run in lengths(gate.get('cells', []), slanted=gate['make'] == 'barrier'):
        if fences:
            clear = clear_of_fences((x, z), turn, length, zone['heights'][run[0][1]][run[0][0]] / 100 if 'heights' in zone else 0.0, fences)
            if not clear:
                continue
            (x, z), length = clear
        worn_ = made_gates.worn_of(model, gate['make'], triangles)
        if worn_:
            index, uv = worn_
            blocks = [(index, block, uv) for _, block in made_gates.parts(gate['make'], length)]
            shape, settings, pics = made_gates.built(gate['make'], blocks, model['textures'], model['materials']), materials, pictures
        else:
            shape, settings, folder = made_gates.own(gate['make'], length)
            pics = Pictures(world, folder)
        data, _ = zone_glb(shape, settings, pics, 'piece', {'piece': (0, 0, 1, 1)})
        if not worn_:
            shutil.rmtree(folder, ignore_errors=True)
        uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
        write(os.path.join(world, uri), data)
        floor = zone['heights'][run[0][1]][run[0][0]] / 100 if 'heights' in zone else 0.0
        out.append(dict(model=uri, at=[x, floor, z], turn=turn, scale=[1, 1, 1], gate=[list(c) for c in run]))
        files |= {uri, *worn(data)}
    return out, files


def flap_worn(world, zone, dress, things, flaps):
    """(`things`, their files) with each flap (flap_cells) wearing the counter's own front in the counter's line, its top its own (made_gates
    'flap'): a flat white-blue front stood in the grey counter of the Trainer Tower's lobby (BUG-5e1a7b85)."""
    worn_ = dress.get('room_counter')
    if not worn_:
        return things, set()
    source, material, repeat = worn_
    with open(DRESS, encoding='utf-8') as f:
        pitch = json.load(f)['room_pitch']
    height = dress.get('edges', {}).get('r', {}).get('tall') or made_rooms.TALL
    out, files = [], set()
    for thing in things:
        out.append(thing)
        cells = {tuple(c) for c in thing.get('gate', ())}
        if not cells or not cells <= flaps:
            continue
        x, z = next(iter(cells))
        rows = [''.join('#' if (i, j) in cells else '.' for i in range(x + 2)) for j in range(z + 2)]
        # (the south face alone, a hair proud of the flap's own block)
        quads = [(c, kind, [((p[0], p[1], p[2] + 0.003), uv) for p, uv in corners], normal)
                 for c, kind, corners, normal in made_rooms.walls(rows, height, pitch, repeat, counters=cells) if c in cells and tuple(normal) == (0, 0, 1)]
        model, settings = made_rooms.model_of(quads, material, (source[0], source[1]))
        piece, more = made_piece(world, model, (source[0], settings, source[2]), zone)
        out.append(dict(thing, model=piece['model'], at=[0, thing['at'][1], 0], turn=0))
        files |= set(more) | {piece['model']}
    return out, files


def flap_cells(asked):
    """The cells of a shut barrier that stands between two of FireRed's counter cells: the counter's flap (BUG-5e1a7b85). The room's walls
    draw nothing there and the flap's one part, which the story can open, stands in its place."""
    counters = {tuple(row['cell']) for what, row in asked if what == 'act' and row['behavior'] == COUNTER_BEHAVIOUR}
    return {(x, z) for what, row in asked if what == 'gate' and row.get('make') == 'barrier' and not row.get('model')
            for x, z in row.get('cells', []) if {(x - 1, z), (x + 1, z)} <= counters}


def worn_gate(gate, zone, pieces):
    """made_gate()'s barrier in the counter's material of the Center, for a made room whose things are read from its tiles."""
    out, files = [], set()
    for (x, z), turn, length, run in lengths(gate.get('cells', []), slanted=True):
        made = pieces.worn_rule('barrier', 't002pc01', 'counter02_com_pc', length=length)
        if not made:
            continue
        floor = zone['heights'][run[0][1]][run[0][0]] / 100 if 'heights' in zone else 0.0
        out.append(dict(model=made[0], at=[x, floor, z], turn=turn, scale=[1, 1, 1], gate=[list(c) for c in run]))
        files |= {made[0], *made[1]}
    return out, files


def doors_of(straight):
    """A door two cells deep is one door in the middle, not two rows of leaves: [(run, turned, the cells it shuts)]."""
    out = []
    for run, turn in straight:
        side = (0, 1) if turn == 0 else (1, 0)
        for k, (row, way, shut) in enumerate(out):
            if way == turn and len(run) > 1 and [(x + side[0], y + side[1]) for x, y in row] == run and len(shut) == len(row):
                out[k] = (row, way, shut + run)
                break
        else:
            out.append((run, turn, list(run)))
    return out


def gate_pieces(gate, zone, pieces, log):
    """(the pieces of one gate, their files): a piece for each straight run of its cells, as wide as the run, naming the cells it shuts."""
    if gate.get('make') == 'none':      # what stands there is a person asleep (layers/close.py `sleeper`)
        return [], set()
    name = GATE_PIECES.get(gate.get('make'))
    if name is None:
        shutter = gate.get('make') == 'shutter' and zone.get('zone', '').startswith('t007')
        name = 't007r08_door02' if shutter else 't011r04_door02'
    made = pieces.piece(name + '.gfbmdl', None, opens=True)
    if made is None:
        log('world: no model %s for the gate at %s' % (name, gate.get('cells')))
        return [], set()
    uri, used, _ = made
    wide = pieces.wide.get((name + '.gfbmdl', None))
    out = []
    for run, turn, shut in doors_of(runs(gate.get('cells', []))):
        x = sum(c[0] for c in shut) / len(shut) + 0.5
        z = sum(c[1] for c in shut) / len(shut) + 0.5
        floor = zone['heights'][run[0][1]][run[0][0]] / 100 if 'heights' in zone else 0.0
        out.append(dict(model=uri, at=[x, floor, z], turn=turn, scale=[round(len(run) / wide, 4) if wide else 1, 1, 1], gate=[list(c) for c in shut]))
    return out, {uri, *used}


TALL_GRASS = 'enc_grass01.gfbmdl'      # Let's Go's tall grass, for a zone that stands none of its own
LIES_ON = 'what the thing lies on'      # layers/plan.py's word for it
# A stand of a named kind (layers/off_table.py KINDS, what FireRed's tile shows under the thing): the (Let's Go zone, part) that is one.
STANDS = {'round_table': ('r002g0101', 'table_base|table_glass'), 'table': ('t006r0308', 'table05'),
          'display_stand': ('t009r0103', 'stand1')}
# A stand Let's Go has no part for, of our own shape: FireRed's flat socket stone (its `stone2` is a pointed rock).
OWN_STANDS = {'stone_stand': 'stone_socket'}
# What FireRed's scripts make appear on a cell (setmetatile) and Let's Go has no part for: zone -> (FireRed cell, our made piece, when it shows,
# the form of a layer gate's `opens`). Flags: TRAINER_TEAM_ROCKET_ADMIN beaten 1823, FLAG_SYS_CAN_LINK_WITH_RS 2116; var 16502 is One Island
# Center's scene. A row is written beside `pieces`, in `shown`: the game draws it only when it reads that key.
_LINKED = [{'flag': 2116, 'set': True}]
APPEARS = {
    'rocket_warehouse': [((x, 20), 'floor_arrow', [{'flag': 1823, 'set': True}]) for x in (26, 27)],
    'one_island_center': [((13, 4), 'ruby', [{'var': 16502, 'op': '>=', 'value': 5}]), ((16, 4), 'sapphire', _LINKED),
                          ((14, 4), 'lit_screen', _LINKED), ((15, 4), 'lit_screen', _LINKED)],
}


def shown_pieces(zone, world, pieces):
    """(the rows of models/<zone>.json `shown`, their files): APPEARS' pieces on the zone's cells the layers lay FireRed's on (`named`)."""
    path = os.path.join(world, 'layers', str(zone.get('zone')) + '.json')
    if zone.get('zone') not in APPEARS or not os.path.isfile(path):
        return [], set()
    with open(path, encoding='utf-8') as f:
        layer = json.load(f)
    named = {(n[0], n[1]): [n[2], n[3]] for each in [layer] + layer.get('also', []) for n in each.get('named', [])}
    rows, files = [], set()
    for theirs, kind, when in APPEARS[zone['zone']]:
        if theirs not in named:
            continue
        x, z = named[theirs]
        uri, used, _, _ = pieces.by_rule(kind)
        floor = zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
        rows.append(dict(model=uri, at=[x + 0.5, floor, z + 0.5], turn=0, scale=[1, 1, 1], removable=[x, z], shown_when=when))
        files |= {uri, *used}
        for tiled in zone.get('tiled_rows', ()):      # FireRed's own arrow stands there till its script turns it
            if kind == 'floor_arrow' and tiled.get('rule') == kind and tuple(tiled['cells'][:2]) == theirs:
                rows.append(dict(model=uri, at=[x + 0.5, floor, z + 0.5], turn=tiled['turn'], scale=[1, 1, 1], removable=[x, z],
                                 shown_when=[dict(w, set=False) for w in when]))
    return rows, files
# The layers' word for what shuts a cell -> the edge of dress.json that stands on it in a town or on a route ('wall' there is a hedge)
LAND_BOULDER = 'r023d0101'      # whose boulder stands on a cell the layers shut with rock on land (Route 23's own mountain)
FIELD_BOULDER = 'r004d0101'      # Let's Go's brown rock (Mt. Moon): no open-air model of its holds a boulder, and the grey one is a cave's
LAND_BOULDER = 'r023d0101'      # whose boulder stands on a cell the layers shut with rock on land (Route 23's own mountain)
FIELD_BOULDER = 'r004d0101'      # Let's Go's brown rock (Mt. Moon): no open-air model of its holds a boulder, and the grey one is a cave's


def land_boulder(zone):
    """Whose boulder stands for rock on land: the brown one on a place of ours under the sky (it says what FireRed draws: `walls`), else
    Victory Road's."""
    return FIELD_BOULDER if zone.get('kind') in ('town', 'route') and zone.get('walls') else LAND_BOULDER


SHUT_EDGES = {'fence': 'f', 'rock': 'w', 'made_rock': 'w', 'bush': 'b', 'wall': 'b'}


def floor_colour(model):
    """The vertex colour `model`'s floor is drawn with: the commonest at its upward corners, its ceiling, water, lights, far view and the black
    under its masks left out; None where it has none."""
    seen, names = collections.Counter(), [m.get('name', '') for m in model.get('materials', ())]
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        up = [v for p in mesh['polys'] if not (names[p['material']:] or [''])[0].startswith(('tenjo', 'sea', 'wave', 'light', 'bm_combg', 'background'))
              for v in p['faces']]
        _, cols = gf2glb.decode_vertices(mesh)
        if 7 in cols and 1 in cols:
            seen.update(tuple(cols[7][v][:4]) for v in up if cols[1][v][1] > 0.8 and max(cols[7][v][:3]) >= 32)
    return seen.most_common(1)[0][0] if seen else None


def face_colours(model, index):
    """(the vertex colour of a block's top, of its upright faces) in material `index` of the Let's Go model `model`. The sides: the middle of the
    material's upright corners' own, else of its upward ones. The top: the floor's (floor_colour), as it stands level with the floor: a cliff
    material's own tops are black where Let's Go hides them (Seafoam). None where the material's corners carry none."""
    got = {'top': [], 'side': []}
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        corners = [v for p in mesh['polys'] if p['material'] == index for v in p['faces']]
        if not corners:
            continue
        _, cols = gf2glb.decode_vertices(mesh)
        for v in corners if 7 in cols and 1 in cols else ():
            up = cols[1][v][1]
            if up > 0.8 or abs(up) < 0.3:
                got['top' if up > 0.8 else 'side'].append(cols[7][v][:4])
    mid = {k: tuple(sorted(c[i] for c in v)[len(v) // 2] for i in range(4)) for k, v in got.items() if v}
    return (floor_colour(model) or mid.get('top', mid.get('side')), mid.get('side', mid.get('top'))) if mid else None


def upright_faces(world, name):
    """{material: how much of the zone `name`'s written model that stands upright wears it}: what a wall of its own looks like."""
    path = os.path.join(world, 'models', name + '.glb')
    out = {}
    for worn_, t in unseen.parts(path) if os.path.isfile(path) else ():
        if len(t):
            n = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
            size = np.linalg.norm(n, axis=1)
            out[worn_] = out.get(worn_, 0) + float(size[np.abs(n[:, 1]) < 0.4 * size].sum()) / 2
    return out


BESIDE = 5      # cells about a wall of ours whose upright faces say what it wears


def blended(world, name):
    """The materials of the zone `name`'s written model that are a cliff's or a rock's blend: their look lives in Let's Go's mesh, and a
    box of ours that wears one draws a flat tone."""
    path = os.path.join(world or '', 'models', name + '.glb')
    if not os.path.isfile(path):
        return set()
    with open(path, 'rb') as f:
        data = f.read()
    if len(data) < 20:
        return set()
    j = json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])
    return {m['name'].split('|')[0] for m in j.get('materials', [])
            if m.get('extras', {}).get('lg', {}).get('shader', '').startswith(('FieldCliffShader', 'FieldRockShader'))}


def own_material(world, name):
    """The material of the zone `name`'s written model that a block of its own wears: its wall's, else its cliff's or rock's, else the one most
    of its upright faces wear (Fuchsia Gym's wood; its floor's tint is commoner), else its commonest (never the black plane, a cave's ceiling,
    a light or the far view); None where it has no model."""
    blends = blended(world, name)
    faces = {m: n for m, n in material_faces(world, name).items() if not m.startswith(('bm_combg', 'tenjo', 'light', 'background')) and m not in blends}
    for word in ('wall', 'cliff', 'rock'):
        named = {m: n for m, n in faces.items() if m.startswith(word)}
        if named:
            return max(sorted(named), key=named.get)
    faces = {m: n for m, n in upright_faces(world, name).items() if m in faces and n} or faces
    return max(sorted(faces), key=faces.get) if faces else None


def beside_material(world, name, cells, level):
    """The material of the zone `name`'s written model that a wall of ours across `cells` (their floor at `level`) wears: what stands upright
    near them at wall height, a wall's, a roof's, a cliff's, a rock's or a fence's before anything else's. None where nothing stands there."""
    path = os.path.join(world or '', 'models', name + '.glb')
    xs, zs = [c[0] for c in cells], [c[1] for c in cells]
    near, blends = {}, blended(world, name)
    for worn_, t in unseen.parts(path) if os.path.isfile(path) else ():
        worn_ = worn_.split('|')[0]
        if not len(t) or worn_ in blends or worn_.startswith(('bm_combg', 'tenjo', 'light', 'background')):
            continue
        n = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
        size, mid = np.linalg.norm(n, axis=1), t.mean(axis=1)
        here = ((np.abs(n[:, 1]) < 0.4 * size) & (mid[:, 1] > level + 0.05) & (mid[:, 1] < level + 1.6) &
                (mid[:, 0] > min(xs) - BESIDE) & (mid[:, 0] < max(xs) + 1 + BESIDE) & (mid[:, 2] > min(zs) - BESIDE) & (mid[:, 2] < max(zs) + 1 + BESIDE))
        if here.any():
            near[worn_] = near.get(worn_, 0) + float(size[here].sum()) / 2
    walls = {m: a for m, a in near.items() if m.startswith(('wall', 'rooftop', 'cliff', 'rock', 'fence'))} or near
    return max(sorted(walls), key=walls.get) if walls else None


def garden(world, name):
    """Whether the zone `name`'s room is walled by growing things: its model's commonest material is a tree's (Celadon Gym's hedges)."""
    faces = material_faces(world, name)
    return bool(faces) and max(sorted(faces), key=faces.get).startswith('tree')


def material_faces(world, name):
    """{material: how much of the zone `name`'s written model wears it}; {} where it has none."""
    path = os.path.join(world, 'models', name + '.glb')
    if not os.path.isfile(path):
        return {}
    with open(path, 'rb') as f:
        data = f.read()
    j = json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])
    faces = {}
    for mesh in j.get('meshes', []):
        for prim in mesh['primitives']:
            worn_ = j['materials'][prim['material']]['name'].split('|')[0] if 'material' in prim else ''
            if worn_:
                faces[worn_] = faces.get(worn_, 0) + j['accessors'][prim.get('indices', 0)]['count']
    return faces


HOPS = {0x3B: ((0, 1), 0), 0x38: ((1, 0), 90), 0x3A: ((0, -1), 180), 0x39: ((-1, 0), 270)}      # MB_JUMP_*: (the way hopped, a piece's turn)
STEP = 25      # hundredths of a cell: ground this much lower across a hop is a step one sees


def steps_down(zone, cell, way):
    """Whether Let's Go's own ground is lower beyond `cell` than before it, going `way` (the zone's `heights`, two cells either side)."""
    heights = zone.get('heights')
    if not heights:
        return False
    sides = [[heights[z][x] for k in (1, 2) for x, z in [(cell[0] + side * k * way[0], cell[1] + side * k * way[1])]
              if 0 <= z < len(heights) and 0 <= x < len(heights[z]) and heights[z][x] is not None] for side in (-1, 1)]
    return bool(sides[0] and sides[1]) and max(sides[0]) - min(sides[1]) >= STEP


def ruled_trees(rows, zone):
    """(cells, the other rows): out of doors, shut cells the layers give a tree side by side or corner to corner. A row of equal firs across ground
    Let's Go leaves open stands as a wall of our own and hides what lies behind: those are shut by the barrier piece. A tree alone stays a tree."""
    if zone.get('kind') not in ('town', 'route'):
        return [], rows
    trees = {tuple(r['cell']) for r in rows if r['what'] == 'tree'}
    row = {(x, z) for x, z in trees if any((x + dx, z + dz) in trees for dx in (-1, 0, 1) for dz in (-1, 0, 1) if dx or dz)}
    return sorted(row), [r for r in rows if r['what'] != 'tree' or tuple(r['cell']) not in row]


WALL_HIGH = 1.2      # cells: the height of made_gates' dress_wall block


def low_before(rows, stood, bounds, floor, pitch):
    """`rows` (bushes and walls of ours, out of doors) with each one that stands on the cell just south of one of `stood` (FireRed's people and
    balls) made low enough to see over, from the camera's pitch in degrees: Berry Forest's ball showed its top alone behind a bush.
    `bounds(uri)` -> (lowest, highest) of the piece's model; `floor(x, z)` the cell's height. Its foot stays where it is."""
    out = []
    for row in rows:
        x, z = math.floor(row['at'][0]), math.floor(row['at'][2])
        if (x, z - 1) in stood:
            lo, hi = bounds(row['model'])
            sx, sy, sz = row.get('scale', (1, 1, 1))
            foot = row['at'][1] + sy * lo
            cap = floor(x, z) + 0.5 * math.tan(math.radians(pitch))
            if foot + sy * (hi - lo) > cap + 1e-6:
                low = max(cap - foot, 0.0) / (hi - lo)
                row = dict(row, at=[row['at'][0], round(foot - low * lo, 4), row['at'][2]], scale=[sx, round(low, 4), sz])
        out.append(row)
    return out


def model_bounds(world):
    """uri -> (lowest, highest) of a written piece."""
    def bounds(uri):
        ys = [t[..., 1] for _, t in unseen.parts(os.path.join(world, uri)) if len(t)]
        return (float(min(y.min() for y in ys)), float(max(y.max() for y in ys))) if ys else (0.0, 0.0)
    return bounds


def ledge_corner(cells, x, z):
    """Whether a ledge turns at (x, z): a ledge facing a side runs into it from above or below, one facing up or down from the side."""
    at = lambda a, b: cells[b][a] if 0 <= b < len(cells) and 0 <= a < len(cells[b]) else ' '
    return any(at(x, z + d) in '<>' for d in (-1, 1)) and any(at(x + d, z) in '^v' for d in (-1, 1))


def made_blocked(rows, zone, pieces, log, hops=None, under=()):
    """(pieces, files) for the layers' `blocked` rows: nothing blocks unseen. In a town or on a route a tree is the town's tree and a fence, rock,
    bush or wall Let's Go's own length of it, joined in runs; in a room or a cave each is that kind's wall block (a fence keeps its own length).
    Another `what` is that model; what cannot be had is a wall block, never nothing."""
    dresses = {}

    def dress(kind):
        if kind not in dresses:
            key = ('dress', kind)
            if key not in pieces.made:
                pieces.made[key] = kind_dress(pieces.romfs, pieces.world, pieces.work, kind) or plain_dress(pieces.world)
            dresses[kind], theirs = pieces.made[key]
            files.update(theirs)
        return dresses[kind]

    out, files, lines, at_sea, walls = [], set(), {}, [], {}
    masses, lips = None, set()
    outdoor = zone.get('kind') in ('town', 'route')
    cells = zone.get('cells') or ()
    wet = lambda x, z: 0 <= z < len(cells) and 0 <= x < len(cells[z]) and cells[z][x] == '~'
    dry = lambda x, z: not any(wet(x + dx, z + dz) for dx, dz in ((0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)))
    height = lambda x, z: zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
    # A room's wall with floor someone walks north of it is stood as a wall across a room (made_rooms.PARTITION): a taller one hid him.
    made_shut = {tuple(r['cell']) for r in rows}
    seen_over = {(x, z) for x, z in made_shut if zone.get('kind') == 'room' and 0 < z <= len(cells) and x < len(cells[z - 1])
                 and cells[z - 1][x] in '.~' and (x, z - 1) not in made_shut}
    # the whole wall with it: two heights in one wall read as steps (BUG-20759543)
    walls_of_ours, todo = {tuple(r['cell']) for r in rows if r['what'] == 'wall'}, list(seen_over)
    while todo:
        x, z = todo.pop()
        for near in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
            if near in walls_of_ours and near not in seen_over:
                seen_over.add(near)
                todo.append(near)
    desks = sorted((tuple(r['cell']) for r in rows if r['what'] == QUIZ_DESK_ROW), key=lambda c: (c[1], c[0]))
    while desks:
        x, z = desks.pop(0)
        long = (x + 1, z) in desks
        if long:
            desks.remove((x + 1, z))
        made = pieces.part(zone['zone'], QUIZ_DESK)
        if made:
            out.append(dict(model=made[0], at=[x + (1.0 if long else 0.5), round(height(x, z) - pieces.low.get(made[0], 0), 4), z + 0.5], turn=0, scale=[1, 1, 1]))
            files.update([made[0], *made[1]])
    # A wall or a rock of ours in a cave is no box: Let's Go's own boulders, the family's of this cave's area (dress.json `lone`), one a cell.
    cave_lone = None
    if zone.get('kind') == 'cave' and zone.get('source') and any(r['what'] in ('wall', 'rock') for r in rows):
        with open(DRESS, encoding='utf-8') as f:
            kinds = json.load(f)['kinds']
        area = (zone.get('zone') or '')[:7]
        cave_lone = next((k['lone'] for k in kinds.values() if 'lone' in k and k['lone']['from'][:7] == area), kinds['cave']['lone'])
    for row in rows:
        (x, z), what = row['cell'], row['what']
        if what == QUIZ_DESK_ROW:
            continue
        if what == 'wall' and zone.get('kind') == 'cave' and ledge_corner(cells, x, z):      # the ledge draws its own end (BUG-5e1a7c67)
            continue
        # FireRed's rock that the unseen pass stands up is never the town's hedge (BUG-5e1a7bbb): a ledge's corner and side run are the ledge,
        # which the ground draws; only rock the ground lays flat takes a rock
        if what == 'wall' and outdoor and zone.get('walls') and zone['walls'][z][x] in 'rw':
            if zone['walls'][z][x] == 'r':
                if masses is None:
                    tops_, faces_ = made_ground.rock_field(zone) if 'heights' in zone else ({}, {})
                    masses = {c: h for c, h in ({c: f[0] for c, f in faces_.items()} | tops_).items() if c not in under}      # floor was laid there
                    lips = made_ground.lips(cells, zone['heights'], faces_) if faces_ else set()
                    lips = {c for c in lips if faces_[c][1] == 'rock'}      # a lip in a lawn's own ground is seen by its rock alone
                if (x, z) in lips:      # a cliff's lip: its drop is seen, and nothing stands above the way (BUG-5e1a7c45)
                    continue
                # (a fall's cells show nothing of what lies beside them)
                beside = lambda near: [(a, b) for a, b in near if 0 <= b < len(cells) and 0 <= a < len(cells[b]) and cells[b][a] not in '#~ '
                                       and (a, b) not in falls]
                falls = made_ground.flights(zone, 'waterfall') if 'floor' in zone else {}
                # a mass the ground draws with a step to a walk beside it is seen; one level with all of them looks like floor
                stepped = (x, z) in masses and any(abs(height(a, b) - masses[x, z]) > 0.05 for a, b in
                                                   beside((x + i, z + k) for i in (-1, 0, 1) for k in (-1, 0, 1)))
                # and at the foot of a face, higher ground beside it walked or not, the face is what is seen (five_isle_meadow (17, 22))
                level = lambda a, b: abs(height(a, b) - masses.get((x, z), height(x, z))) <= 0.05
                foot = any(masses.get((2 * x - a, 2 * z - b), height(2 * x - a, 2 * z - b)) - masses.get((x, z), height(x, z)) > 0.05
                           for a, b in beside(((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))) if level(a, b)
                           and (a, b) != (x, z - 1)      # walked north of it, the face is turned from the camera (BUG-5e1a7c46)
                           and 0 <= 2 * z - b < len(cells) and 0 <= 2 * x - a < len(cells[2 * z - b]))
                if foot or stepped or any(abs(height(a, b) - height(x, z)) > 0.05 for a, b in beside(((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)))):
                    continue
            what = 'boulder'      # on land, beside water too
        if what in ('wall', 'rock') and cave_lone:
            lone = cave_lone
            made = (pieces.boulder(lone['from'], x + z, *([lone['skin']] if 'skin' in lone else [])) if lone.get('boulder')
                    else pieces.part(lone['from'], lone['parts'][(x + z) % len(lone['parts'])]))
            if made:
                uri, used, wide, _ = made
                scale = min(1, round(1 / wide, 4)) if wide else 1
                out.append(dict(model=uri, at=[x + 0.5, round(height(x, z) - pieces.low.get(uri, 0) * scale, 4), z + 0.5], turn=(x + z) % 4 * 90, scale=[scale] * 3))
                files.update([uri, *used])
                continue
        if what == 'wall' and row.get('rim'):      # unseen.rims: Let's Go's ledge is seen by its drop, and a block on it read as a slab
            continue
        if what in ('rock', 'made_rock') and [x, z] in zone.get('hall_over', ()):      # under a neighbour's harbour hall
            continue
        if what == 'tree' and outdoor and 'floor' in zone and zone.get('floor_kinds', {}).get(zone['floor'][z][x]) == 'tile':
            what = 'fence'      # a fir grows out of grass or earth only: paving takes the city's own fence
        if what == BEHIND_ROCKS:      # open sea to the eye: only its collision is shut
            continue
        if what in (UNDER_COMPUTER, THEIRS):      # the computer's desk lies over it (layers/centre.py under), or Let's Go's own thing: nothing more is drawn
            continue
        if what == 'truck':      # the dock's truck lies over it: Let's Go's own, which the game stands on the object (truck_draw.rs)
            continue
        hop = what == 'fence' and HOPS.get((hops or {}).get((x, z)))
        if hop:      # BUG-4e661329: a ledge's hop: Let's Go's own step where its ground has one, else its own ledge lip, never our fence
            way, turn = hop
            if steps_down(zone, (x, z), way):
                continue
            if 'floor' in zone and zone.get('floor_kinds', {}).get(zone['floor'][z][x]) == 'tile':      # the lip is soil and grass: paving wears a low kerb
                made = pieces.by_rule('kerb')
                out.append(dict(model=made[0], at=[x + 0.5, height(x, z), z + 0.5], turn=turn, scale=[1, 1, 1]))
                files.update([made[0], *made[1]])
                continue
            lip = (outdoor or zone.get('kind') == 'cave') and dress('town').get('edges', {}).get('l' if outdoor else 'c', {})
            if lip and lip.get('model'):
                out.append(dict(model=lip['model'], at=[x + 0.5, round(height(x, z) + lip.get('lift', 0), 4), z + 0.5], turn=turn, scale=[1, 1, 1]))
                continue
        if outdoor and (what == 'boulder' or what in ('rock', 'made_rock') and dry(x, z)):      # on land a boulder: the sea's rocks lie half sunk
            found = pieces.boulder(land_boulder(zone), x + z, small=True)
            if found:
                uri, used, wide, _ = found
                scale = min(1, round(1 / wide, 4)) if wide else 1
                out.append(dict(model=uri, at=[x + 0.5, round(height(x, z) - pieces.low.get(uri, 0) * scale, 4), z + 0.5], turn=0, scale=[scale] * 3))
                files.update([uri, *used])
                continue
        if outdoor and what in ('rock', 'made_rock') and wet(x, z):
            at_sea.append([x, z])
            continue
        letter = SHUT_EDGES.get(what)
        hedged = what == 'wall' and not outdoor and zone.get('source', {}).get('room') and garden(pieces.world, zone['zone'])
        if letter and (outdoor or what == 'fence' or hedged) and dress('town').get('edges', {}).get(letter, {}).get('model'):
            lines.setdefault(letter, []).append((x, z))
            continue
        made = None if letter or what in ('tree', 'wall') else pieces.piece(what)
        if made:
            out.append(dict(model=made[0], at=[x + 0.5, height(x, z), z + 0.5], turn=0, scale=[1, 1, 1]))
            files.update([made[0], *made[1]])
            continue
        # a place of Let's Go's wears its own model's wall, a room, a cave or a pier alike: never another place's set (BUG-147b0868,
        # BUG-3a6e2412, BUG-5e1a7b72: Oak's lab's mint wall and Mt. Moon's tan stood where a place had none named)
        if what != 'tree' and zone.get('source'):
            worn_material = own_material(pieces.world, zone['zone'])
            if worn_material and what == 'wall' and not outdoor:
                worn_material = beside_material(pieces.world, zone['zone'], [(x, z)], height(x, z)) or worn_material
            made = worn_material and pieces.worn_rule('dress_wall', zone['zone'], worn_material)
            if made and what == 'wall' and not outdoor:      # a wall of ours is one piece a straight run, not a block a cell (BUG-20759543)
                walls.setdefault((round(height(x, z), 2), (x, z) in seen_over), []).append((x, z))
                continue
            if made:
                out.append(dict(model=made[0], at=[x + 0.5, height(x, z), z + 0.5], turn=0, scale=[1, 1, 1]))
                files.update([made[0], *made[1]])
                continue
        # indoors the room's wall (a gate house is a room too); a cave's own; outdoors a tree is the town's
        worn_dress = dress('town' if outdoor and what == 'tree' else own_dress(zone) or ('town' if outdoor else dress_kind(zone) or 'room'))
        size = worn_dress.get('wall_scale', 1)
        out.append(dict(model=worn_dress['wall'], at=[x + 0.5, round(height(x, z) + worn_dress.get('wall_lift', 0), 4), z + 0.5], turn=0, scale=[size, size, size]))
    if at_sea:      # a rock in the water is a whole rock of the sea's: a side piece has no back and no top (One Island's harbour)
        rocks, theirs = sea_rocks(dict(zone, searocks=at_sea), dress('town'), pieces, log)
        out += rocks
        files |= theirs
        if not rocks:
            lines.setdefault(SHUT_EDGES['rock'], []).extend((x, z) for x, z in at_sea)
    for letter, cells in sorted(lines.items()):
        edge = dress('town')['edges'][letter]
        for (x, z), turn, scale in made_edges.through(cells, edge['length']):
            h = height(min(int(x), len(zone['cells'][0]) - 1) if 'heights' in zone else 0, min(int(z), len(zone['cells']) - 1) if 'heights' in zone else 0)
            out.append(dict(model=edge['model'], at=[x, round(h + edge.get('lift', 0), 4), z], turn=turn, scale=[scale, 1, 1]))
    for (level, low), cells_ in sorted(walls.items()):      # a run breaks where the floor's height or the wall's changes
        for run, turn in runs(cells_):
            worn_material = beside_material(pieces.world, zone['zone'], run, level) or own_material(pieces.world, zone['zone'])
            made = pieces.worn_rule('dress_wall', zone['zone'], worn_material, len(run))
            out.append(dict(model=made[0], at=[sum(c[0] for c in run) / len(run) + 0.5, level, sum(c[1] for c in run) / len(run) + 0.5],
                            turn=turn, scale=[1, round(made_rooms.PARTITION / WALL_HIGH, 4) if low else 1, 1]))
            files.update([made[0], *made[1]])
    return out, files


def furnished_cells(zone):
    """The cells the zone's own furniture rows (furniture_rows(), not those made by rule) stand on."""
    rows = furniture_rows(zone)
    return {(cx, cz) for row in rows if 'rule' not in row for x, z, w, d in [row['cells']] for cx in range(x, x + w) for cz in range(z, z + d)}


THIN_ICE = (0x26, 0x27)      # FireRed's thin and cracked ice (metatile behaviours)


def plain_wall(faces, x, z, floor):
    """Whether a room's model (`faces`: (material's name, three corners in the zone's cells)) draws a plain wall on the north edge of cell
    (x, z), where a made door's leaf stands: a wall's face at that edge, and nothing else from a little behind it to half a cell before it."""
    wall = False
    for name, (a, b, c) in faces:
        u, v = [b[k] - a[k] for k in range(3)], [c[k] - a[k] for k in range(3)]
        nx, ny, nz = u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]
        deep = (a[2] + b[2] + c[2]) / 3 - z
        if not nz or abs(nz) < 3 * max(abs(nx), abs(ny)) or not -0.3 <= deep <= 0.6:      # only what stands there and faces the room
            continue
        for px, py in ((px, py) for px in (x + 0.25, x + 0.5, x + 0.75) for py in (floor + 0.6, floor + 1.2)):
            sides = [(q[0] - p[0]) * (py - p[1]) - (q[1] - p[1]) * (px - p[0]) for p, q in ((a, b), (b, c), (c, a))]
            if all(s >= 0 for s in sides) or all(s <= 0 for s in sides):
                if not name.startswith('wall') or deep > 0.15:
                    return False
                wall = wall or (px == x + 0.5 and abs(deep) <= 0.15)
    return wall


def on_wall(triangles_, hang, instead=None):
    """(middle x, origin's height, origin's z, scale) of a piece (its triangles about its own origin, in cells) hung in the layer's rectangle
    [x0, x1, y0, y1, z]: fitted inside it, its back on the face; before Let's Go's own picture where it takes that one's rectangle."""
    points = [p for t in triangles_ for p in np.asarray(t).reshape(-1, 3).tolist()]      # (a triangle, or a part's (n, 3, 3) of them)
    low, high = [[f(p[i] for p in points) for i in range(3)] for f in (min, max)]
    x0, x1, y0, y1, z = hang
    scale = round(min(1.0, (x1 - x0) / max(high[0] - low[0], 1e-6), (y1 - y0) / max(high[1] - low[1], 1e-6)), 4)
    out = ON_PICTURE if instead else 0.0
    return (round((x0 + x1) / 2 - (low[0] + high[0]) / 2 * scale, 4), round(y0 - low[1] * scale, 4), round(z + out - low[2] * scale, 4), scale)


ON_PICTURE = 0.09      # cells: how far before its wall a thing hangs that takes a picture's rectangle (the picture lies within this)


def top_at(tris, x, z, floor):
    """The highest top of the room's furniture over the middle of cell (x, z) (no higher than a person's reach), else `floor`."""
    found = [max(c[1] for c in corners) for corners in tris
             if min(c[0] for c in corners) <= x + 0.5 <= max(c[0] for c in corners) and min(c[2] for c in corners) <= z + 0.5 <= max(c[2] for c in corners)]
    return max([floor] + [t for t in found if t <= floor + 1.5])


def furniture_faces(model, origin):
    """The corners of the faces of a source model's placed things (its `_obj` parts and its glass, `_trans`; not the room's shell)."""
    for group in model['groups']:
        name = made_furniture.furniture.name_of(model['bones'], group['bone'])
        if '_obj' in name or '_trans' in name:
            for _, corners, _ in triangles(dict(model, groups=[group]), origin):
                yield corners


SMALL_HALF = 0.12      # half the width of a small thing (a cup), cells


def small_stand(tris, x, z, foot, half=(SMALL_HALF, SMALL_HALF), taken=()):
    """(dx, dz) from the middle of cell (x, z) to the nearest spot, the middle itself first, where a placed thing's flat top lies at `foot` under
    the whole of a small thing with nothing on it: a desk's box takes in cells its top does not reach (the chair's). `half`: the thing's own
    half width and depth; `taken`: (x0, x1, z0, z1) of what already stands there. None where there is none within a cell."""
    def over(c, px, pz):
        s = [(c[(i + 1) % 3][0] - c[i][0]) * (pz - c[i][2]) - (c[(i + 1) % 3][2] - c[i][2]) * (px - c[i][0]) for i in range(3)]
        return all(v >= 0 for v in s) or all(v <= 0 for v in s)

    flat = [(sum(p[1] for p in c) / 3, c) for c in tris if max(p[1] for p in c) - min(p[1] for p in c) < 0.05]
    steps = [k / 4 for k in range(-4, 5)]
    for dx, dz in sorted(((dx, dz) for dx in steps for dz in steps), key=lambda d: (d[0] * d[0] + d[1] * d[1], abs(d[1]), d)):
        cx, cz = x + 0.5 + dx, z + 0.5 + dz
        hx, hz = half
        if any(cx - hx < x1 and cx + hx > x0 and cz - hz < z1 and cz + hz > z0 for x0, x1, z0, z1 in taken):
            continue
        for px, pz in ((cx + hx * i / 2, cz + hz * j / 2) for i in (0, -2, 2, -1, 1) for j in (0, -2, 2, -1, 1)):
            heights = [h for h, c in flat if over(c, px, pz)]
            top = [h for h in heights if abs(h - foot) <= 0.1]
            if not top or any(max(top) + 0.04 < h < max(top) + 0.5 for h in heights):
                break
        else:
            return dx, dz
    return None


def before_wall(faces, model, x, z, floor):
    """Where (south, in cells) a sign of cell (x, z) stands before a building of the zone's model that reaches past the cell's middle, or
    None where none does. `faces`: (material, three corners in cells); `floor`: the cell's height."""
    reach = None
    for material, corners, *_ in faces:
        xs, ys, zs = ([c[k] for c in corners] for k in range(3))
        if (model['materials'][material]['name'].startswith('bldg_') and min(xs) <= x + 0.5 <= max(xs) and min(ys) < floor + 1.5 and max(ys) > floor + 0.5
                and z + 0.5 < max(zs) <= z + 1.0):
            reach = max(reach or 0, max(zs))
    return reach and round(min(reach + 0.1, z + 1.0), 4)


PLANTED = ('flower', 'plant')      # the materials of Let's Go's flower beds and boxes


def planted_cells(scene, world, model, faces):
    """The cells Let's Go's planters hold: a placed flower piece's cell (`scene`: the zone's placed rows, files under `world`), and the cells
    whose middle lies within a face of a plant's material in the zone's own model (`faces`: (material, three corners in cells))."""
    out, worn_by = set(), {}
    for row in scene:
        uri = row['model']
        if uri not in worn_by:
            with open(os.path.join(world, uri), 'rb') as f:
                head = f.read(20)
                said = json.loads(f.read(struct.unpack('<I', head[12:16])[0]))
            worn_by[uri] = any(m.get('name', '').startswith(PLANTED) for m in said.get('materials', []))
        if worn_by[uri]:
            out.add((int(row['at'][0]), int(row['at'][2])))
    for material, corners, *_ in faces:
        if model['materials'][material]['name'].startswith(PLANTED):
            xs, zs = [c[0] for c in corners], [c[2] for c in corners]
            out |= {(x, z) for x in range(int(min(xs)), int(max(xs)) + 1) for z in range(int(min(zs)), int(max(zs)) + 1)
                    if min(xs) <= x + 0.5 <= max(xs) and min(zs) <= z + 0.5 <= max(zs)}
    return out


OFF_THE_FACE = 0.01      # cells: a picture's back this far before its wall's face: on the face itself the two flickered


BEFORE_A_PERSON = 0.15      # cells: how far a thing shows before a wall's face where a person stands on the cell there (BUG-5e1a7bf2)


def against_made_wall(zone, x, z):
    """Whether (x, z) is a wall cell of a made room with floor south of it: its wall's face is that cell's south edge (made_rooms.walls).
    A shut cell walked round on both sides is a thing of its own, not a wall."""
    cells = zone.get('cells') or ()
    return (zone.get('kind') == 'room' and not zone.get('source') and 0 <= z < len(cells) - 1 and x < len(cells[z + 1])
            and cells[z][x] == '#' and cells[z + 1][x] == '.' and not (z and x < len(cells[z - 1]) and cells[z - 1][x] == '.'))


def by_our_rule(rows):
    """`rows` marked as ours (D-1851): a piece a layer stands by our rule, which a judge of what hides a person may move. Dress blocks and
    made walls say `dress` already; Let's Go's own models stand in the zone's model and on its spots, not in these rows."""
    return [row if 'dress' in row else dict(row, ours=True) for row in rows]


def make_things(asked, zone, model, materials, pictures, pieces, world, log, planted=frozenset()):
    """(the pieces of models/<zone>.json, their files) for what the layers ask to be made in a zone."""
    asked = plates.unmade(asked, {tuple(c) for c in zone.get('plates', ())})      # Let's Go's own switch plate is the switch
    out, files = [], set()
    furnished = furnished_cells(zone)
    answers = {(tuple(a['cell']), a['behavior']) for what, a in asked if what == 'act'}
    stands = [a for what, a in asked if what == 'act']
    stands_at = {(tuple(a['cell']), a['behavior']): a for a in stands}
    on_tops = []      # (x0, x1, z0, z1) of the small things already stood on a top
    people = {tuple(s['cell']) for s in zone.get('spots', ()) if s.get('kind') == 'person' and 'cell' in s}
    drop = made_furniture.unstood(stands, planted)
    wanted = made_furniture.lacking([a for a in stands if (tuple(a['cell']), a['behavior']) not in drop], zone)
    paired = set()      # the second cell of a piece two cells wide (made_furniture.PAIRS)
    for (x, z), behavior in wanted:
        if (x, z) in paired:
            continue
        span = 1
        while behavior in made_furniture.OWN_SIZE and ((x + span, z), behavior) in answers:
            span += 1
        pair = made_furniture.PAIRS.get(behavior) if ((x + 1, z), behavior) in wanted else None
        if pair:
            span = 2
            paired.add((x + 1, z))
        if behavior in THIN_ICE:      # an act of the floor: cell_things() lays the ice
            continue
        if behavior == made_furniture.acts.COMPUTER and stands_at.get(((x, z), behavior), {}).get('hang'):
            made = pieces.by_rule('wall_screen')      # BUG-5e1a7bd8: Let's Go's own pane alone is a bare dark square
        elif behavior in made_furniture.MADE_BY_RULE:
            kind = made_furniture.MADE_BY_RULE[behavior]      # a switch where Let's Go has no plate is a copy of the zone's own plate
            made = switch_piece(pieces, zone) if kind == 'floor_switch' else pieces.by_rule(kind)
        else:
            source = pair or made_furniture.source(behavior, (x, z), zone, furnished, bool(stands_at.get(((x, z), behavior), {}).get('hang')))
            if source is None and behavior == made_furniture.acts.COMPUTER:
                continue
            if source == 'pc':
                at_floor = zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
                stood = computer(pieces, x, z, at_floor, made_furniture.face(behavior, (x, z), zone)[1], beside_free(model, zone, x, z, at_floor), zone.get('cells') or ())
                if stood:
                    out += stood[0]
                    files.update(stood[1])
                    continue
                made = None
            else:
                made = source and pieces.part(*source, one=True)      # one cell takes one thing
        if not made:
            log('world: %s: nothing made for the answering furniture 0x%x at %s' % (zone.get('zone'), behavior, [x, z]))
            continue
        uri, used, wide, hung = made
        (dx, dz), turn, row = ((0, 0), 0, z) if behavior in made_furniture.IN_THE_FLOOR else made_furniture.face(behavior, (x, z), zone)
        edge = 0.5 if hung and behavior not in made_furniture.acts.SMALL else 0.0      # what hangs stands at its wall's face, not inside the wall
        scale = min(1, round((2 if pair else 1) / wide, 4)) if wide and behavior not in made_furniture.OWN_SIZE else 1
        floor = zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
        floor = round(floor + made_furniture.lift(behavior, (x, z), zone, pieces.low.get(uri, 0) * scale), 4)
        if behavior in made_furniture.MADE_BY_RULE:      # a plate cut from another cell: its foot on this floor
            floor = round(floor - pieces.low.get(uri, 0) * scale, 4)
        south = behavior in made_furniture.SIGNS and model and dz > 0 and before_wall(triangles(model, zone['origin']), model, x, row, floor)
        middle = x + span / 2 + dx * edge
        deep = south or row + 0.5 + dz * edge
        deep_scale = None      # its depth's own scale, where it is made shallow
        deep_of = getattr(pieces, 'size', {}).get(uri)
        if (deep_of and against_made_wall(zone, x, row) and not turn and behavior not in made_furniture.acts.SMALL
                and behavior not in made_furniture.IN_THE_FLOOR):      # BUG-5e1a7bf2: it stood at the cell's middle, inside the wall
            deep = round(row + 1 + deep_of[1] * scale / 2 + (OFF_THE_FACE if hung else 0), 4)
            if (x, row + 1) in people:      # the person before the wall keeps the cell: the thing is made shallow, its back still before
                off = OFF_THE_FACE if hung else 0      # the wall (set back into it, a bookcase lost its back board, BUG-5e1a7bf2)
                thin = round((BEFORE_A_PERSON - off) / max(deep_of[1], 1e-6), 4)
                deep = round(row + 1 + off + deep_of[1] * min(thin, scale) / 2, 4)
                deep_scale = min(thin, scale)
        if behavior in made_furniture.acts.SMALL and model and tuple((x, z)) in made_furniture.acts.holders(zone.get('furniture', ())):
            wide_, deep_ = getattr(pieces, 'size', {}).get(uri, (0, 0))
            half = max(SMALL_HALF, wide_ * scale / 2), max(SMALL_HALF, deep_ * scale / 2)
            if turn % 180:
                half = half[::-1]
            on_top = small_stand(list(furniture_faces(model, zone['origin'])), x, z, floor + pieces.low.get(uri, 0) * scale, half, on_tops)
            if on_top:      # held by a holder whose top is not under its own cell: on the top beside it
                middle, deep = middle + on_top[0], deep + on_top[1]
                on_tops.append((middle - half[0], middle + half[0], deep - half[1], deep + half[1]))
        row_ = stands_at.get(((x, z), behavior), {})
        if row_.get('hang'):      # the layer says where on the room's wall it hangs (layers/hang.py): the maker looks for nothing
            middle, floor, deep, scale = on_wall(pieces.triangles(uri), row_['hang'], row_.get('instead_of'))
            turn, deep_scale = 0, None
        elif row_.get('on_top') and model:      # a telephone with no wall near: on the top of what stands on its cell (W4)
            floor = round(top_at(furniture_faces(model, zone['origin']), x, z, floor) - pieces.low.get(uri, 0) * scale, 4)
            deep = z + 0.5
        elif behavior in made_furniture.acts.HUNG and model and 'wall_faces' in zone and not zone['wall_faces']:
            log('world: %s: no wall of the room names a face: 0x%x hangs on its cell' % (zone.get('zone'), behavior))
        out.append(dict(model=uri, at=[middle, floor, deep], turn=turn, scale=[scale, scale, deep_scale or scale]))
        files.update([uri], used)
    made_ledges = [row for what, row in asked if what == 'ledge']      # a made ledge wears the lip a hop wears
    made_ledges += flat_ledges(zone, made_ledges)
    barred, shut_rows = ruled_trees([row for what, row in asked if what == 'blocked'], zone)
    if barred:
        fences = [corners for material, corners, _ in triangles(model, zone['origin']) if 'fence' in model['materials'][material]['name']] if model else ()
        made_, used_ = made_gate(dict(make='barrier', cells=barred), zone, model, materials, pictures, world, fences)
        out += [{k: v for k, v in piece.items() if k != 'gate'} for piece in made_]      # nothing opens it: a wall's piece, no gate's
        files.update(used_)
    blocked, theirs = made_blocked(shut_rows + [dict(cell=r['cell'], what='fence') for r in made_ledges], zone, pieces, log,
                                   {**{tuple(row['cell']): row['behavior'] for what, row in asked if what == 'act'},
                                    **{tuple(r['cell']): LEDGE_WAYS[r['way']][1] for r in made_ledges}})
    out += blocked
    files.update(theirs)
    land = [tuple(cell) for what, cell in asked if what == 'land']
    if land:      # FireRed's land where Let's Go's zone is sea (R15): the zone's own ground and sand; with no ground of its own, a floor piece a cell
        top = made_land.level(zone)
        islet = model and made_land.islet(model, land, zone)
        if islet:
            data, _ = zone_glb(islet, materials, pictures, 'piece', {'piece': (0, 0, len(zone['cells'][0]), len(zone['cells']))})
            uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
            write(os.path.join(world, uri), data)
            out.append(dict(model=uri, at=[0, 0, 0], turn=0, scale=[1, 1, 1]))
            files.update([uri], worn(data))
        else:
            dress, theirs = kind_dress(pieces.romfs, world, pieces.work, 'town') or plain_dress(world)
            out += phased([dict(model=dress['floor']['ground'], at=[x + 0.5, top, z + 0.5], turn=0, scale=[1, 1, 1]) for x, z in land], dress)
            files.update(theirs)
    laid = [cell for what, cell in asked if what == 'grass']
    if not zone.get('source'):      # a place Let's Go lacks: its own tall grass, where FireRed rolls land encounters
        laid += [cell for cell in zone.get('grass', []) if cell not in laid]
    if laid:      # FireRed's tall grass the zone has none of: Let's Go's own clump, the zone's kind where it has grass elsewhere
        clump = next((s['model'] for s in zone.get('spots', []) if s.get('cells') and s.get('model')), TALL_GRASS)
        made = pieces.piece(clump, opens=True)
        if not made:
            log('world: %s: no model %s for the laid grass' % (zone.get('zone'), clump))
        for x, z in laid if made else []:
            floor = made_land.level(zone) if (x, z) in land else zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
            out.append(dict(model=made[0], at=[x + 0.5, floor, z + 0.5], turn=0, scale=[1, 1, 1]))
            files.update([made[0], *made[1]])
    for what, cell in asked:
        if what in ('act', 'blocked', 'grass', 'land', 'ledge', 'moved'):
            continue
        if what == 'gate':
            if cell.get('model'):      # it is the zone's own object spot: place() names its cells on that spot's piece
                continue
            if any(way == 'rock' and [u, v] in cell.get('cells', []) for u, v, way in zone.get('shut_ways', ())) and cell.get('opens'):
                continue      # rock stands over that way while it is shut (grounds_of): no barrier of ours
            if not model and cell.get('cells') and {tuple(c) for c in cell['cells']} <= flap_cells(asked):
                made_, used_ = made_gate(dict(cell, make='flap'), zone, model, materials, pictures, world)
                out += made_
                files.update(used_)
                continue
            if not model and zone.get('tileset') in made_tiled.SETS and cell.get('make') == 'barrier':      # never our flat colour in a made room
                made_, used_ = worn_gate(cell, zone, pieces)
                out += made_
                files.update(used_)
                continue
            made_, used_ = (made_gate(cell, zone, model, materials, pictures, world) if cell.get('make') in made_gates.KINDS
                            else gate_pieces(cell, zone, pieces, log))
            out += made_
            files.update(used_)
            continue
        x, z = cell
        floor = zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
        scale = 1
        if what == 'pc':
            stood = computer(pieces, x, z, floor, beside=beside_free(model, zone, x, z, floor))
            if not stood:
                log('world: no computer for %s: no %s' % (cell, COMPUTER_ROOM))
                continue
            out += stood[0]
            files.update(stood[1])
            continue
        if what == 'healer':      # Let's Go's healing machine over two cells, with what it says of the heal (where the balls and screens go)
            made = pieces.piece('pc_machine.gfbmdl', None)
            if made is None:
                log('world: no model pc_machine.gfbmdl for the healer at %s' % (cell,))
                continue
            out.append(dict(model=made[0], at=[x + 1.0, floor, z + 0.5], turn=0, scale=[1, 1, 1], heal=pieces.heal()))
            files.update([made[0]], made[1])
            continue
        if what.startswith('stand:'):
            made = pieces.by_rule(OWN_STANDS[what[6:]]) if what[6:] in OWN_STANDS else pieces.part(*STANDS[what[6:]], one=True)
            if made is None:      # nothing shuts unseen: the low stone of our own
                log('world: no %s part for %s: a plinth' % (what[6:], cell))
                made = pieces.by_rule('plinth')
            out.append(dict(model=made[0], at=[x + 0.5, floor, z + 0.5], turn=0, scale=[1, 1, 1]))
            files.update([made[0], *made[1]])
            continue
        if what == 'stand':
            # Where the room's own model already stands under every thing drawn in this cell, no second table is made (Oak's).
            things = things_in(world, zone.get('zone'), (x, z))
            if things and model and all(stand.surface(triangles(model, zone['origin']), at[0], at[2], floor + 0.2, floor + 1.5) for at in things):
                continue
            found = None
            if model:      # the highest flat thing on a cell beside: the table it stands by
                beside = [stand.surface(triangles(model, zone['origin']), x + dx + 0.5, z + dz + 0.5, floor + 0.2, floor + 1.5)
                          for dx, dz in ((-1, 0), (1, 0), (0, -1), (0, 1))]
                found = max((b for b in beside if b), key=lambda b: b[2], default=None)
            if not found:      # nothing to copy: a low stone block of our own
                made = pieces.by_rule('plinth')
                out.append(dict(model=made[0], at=[x + 0.5, floor, z + 0.5], turn=0, scale=[1, 1, 1]))
                files.update([made[0], *made[1]])
                continue
            data, _ = zone_glb(stand.stand(model, found[0], found[1], found[2] - floor), materials, pictures, 'piece', {'piece': (0, 0, 1, 1)})
            uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
            write(os.path.join(world, uri), data)
            used = worn(data)
        else:
            rows = zone.get('cells', [])
            if what == 'door' and 0 < z <= len(rows) - 1 and rows[z - 1][x] in '.~':      # no wall to stand in: the way is walked onto, unmarked
                continue
            if what == 'door' and model and zone.get('kind') == 'room':      # nor in a room whose model draws no plain wall there
                names = [each['name'] for each in model['materials']]
                if not plain_wall([(names[n], corners) for n, corners, _ in triangles(model, zone['origin'])], x, z, floor):
                    continue
            name, parts = THINGS[what]
            made = pieces.piece(name, parts)
            if made is None:
                log('world: no model %s for the %s at %s' % (name, what, cell))
                continue
            uri, used, missing = made
            wide = pieces.wide[name, parts]
            scale = min(1, round(1 / wide, 4)) if wide else 1
        files.update([uri], used)
        # A thing stands on the cell's middle; a door in the wall north of the cell, on that edge.
        out.append(dict(model=uri, at=[x + 0.5, floor, z + (0 if what == 'door' else 0.5)], turn=0, scale=[scale, scale, scale]))
    return out, files


# Let's Go's models of things FireRed takes away: a cut tree, a boulder for Strength, a fossil, the Old Amber, a paper.
TAKEN_AWAY = ('iaigiri_tree', 'kairiki_rock', 'obj_fossil', 'obj_amber', 'obj_paper')


def shuts_of(world, zone):
    """{cell: the `opens` of the gate the layers shut it with}, for this zone."""
    path = os.path.join(world, 'layers', str(zone) + '.json')
    if not os.path.isfile(path):
        return {}
    with open(path, encoding='utf-8') as f:
        layer = json.load(f)
    return {tuple(c): gate['opens'] for each in [layer] + layer.get('also', []) for gate in each.get('gates', []) if gate.get('opens') for c in gate.get('cells', [])}


def warps_of(world, zone):
    """The cells the layers give FireRed's warps of this zone."""
    path = os.path.join(world, 'layers', zone + '.json')
    if not os.path.isfile(path):
        return []
    with open(path, encoding='utf-8') as f:
        layer = json.load(f)
    return [v for each in [layer] + layer.get('also', []) for k, v in each.get('cells', {}).items() if k.startswith('warp:')]


def removable(world, zone):
    """{spot id: [x, z]} for the zone's spots that are such a thing with a FireRed object standing for it: the cell of that object, by the
    layers' own pairing of object to spot, else the object a layer stands on the spot's cell, else the spot's own event (an added place).
    A thing no FireRed object stands for is not named: nothing takes it away."""
    path = os.path.join(world, 'layers', zone['zone'] + '.json') if zone.get('zone') else ''
    layer = {}
    if os.path.isfile(path):
        with open(path, encoding='utf-8') as f:
            layer = json.load(f)
    paired, standing = {}, {}
    for each in [layer] + layer.get('also', []):
        cells = {k: v for k, v in each.get('cells', {}).items() if k.startswith('npc:')}
        paired.update({spot: cells[k] for k, spot in each.get('spots', {}).items() if k in cells})
        standing.update({tuple(v): v for v in cells.values()})
    out = {}
    for spot in zone.get('spots', []):
        if not str(spot.get('model', '')).startswith(TAKEN_AWAY):
            continue
        own = spot['cell'] if str(spot.get('event', '')).startswith('npc:') else None
        cell = paired.get(spot['id']) or standing.get(tuple(spot.get('cell', ()))) or own
        if cell:
            out[spot['id']] = cell
    return out


def idle(world, zone, taken):
    """The spot ids of Let's Go's cut trees and boulders that do not stand: where FireRed lays on a zone its own objects are the things, drawn on
    its cells; one of Let's Go's that no object is (`taken`, removable) stood beside them for good and was walked through. A shut cell's stays."""
    path = os.path.join(world, 'layers', zone['zone'] + '.json') if zone.get('zone') else ''
    if not os.path.isfile(path) or not zone.get('cells'):
        return set()
    with open(path, encoding='utf-8') as f:
        layer = json.load(f)
    if not any(each.get('firered') for each in [layer] + layer.get('also', [])):
        return set()
    return set(layer.get('lifted', ())) | {s['id'] for s in zone.get('spots', []) if str(s.get('model', '')).startswith(('iaigiri_tree', 'kairiki_rock'))
            and s['id'] not in taken and zone['cells'][s['cell'][1]][s['cell'][0]] != '#'}


MOORED, ADRIFT = 4.0, 1.0      # cells: a thing on the water this wide is moored; open water this narrow between it and its pier is closed
DRAFT = 1.0      # cells a moored thing's keel stands under the water: Let's Go's hull is flat below and flares from it, and stood on the sea


def moored(cells, spot, path):
    """Where a thing moored on the water stands (its `spot`, its made piece at `path`): DRAFT deep in the water, against the last walked cell of
    its pier. Let's Go's own place for it is by its own dock; FireRed's pier may end short of its side. Every other thing stands where it is, and
    a moored one further off its pier only sinks."""
    at, (cx, cz) = spot['at'], spot.get('cell') or (-1, -1)
    if not (0 <= cz < len(cells) and 0 <= cx < len(cells[cz]) and cells[cz][cx] == '~' and os.path.isfile(path)):
        return at
    with open(path, 'rb') as f:
        hull = [three for _, three in made_triangles(f.read(), at, spot.get('turn', 0), spot.get('scale', [1, 1, 1]))]
    points = [c for three in hull for c in three]
    if not points or max(max(p[i] for p in points) - min(p[i] for p in points) for i in (0, 2)) < MOORED:
        return at
    sunk = [at[0], round(at[1] - DRAFT, 4), at[2]]
    water = [t for t in hull if any(-0.6 <= p[1] <= 0.6 for p in t)]
    walked = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c not in '# ~'}
    best = None      # (gap, axis, way)
    for axis in (0, 2):
        for way in (1, -1):      # the thing lies this way of the pier
            gaps = []
            for x, z in walked:
                along, across = (x, z) if axis == 0 else (z, x)
                if ((x + way, z) if axis == 0 else (x, z + way)) in walked:
                    continue
                side = [min(way * p[axis] for p in t) for t in water      # a long hull has few corners within a pier's own width
                        if min(p[2 - axis] for p in t) <= across + 1.5 and max(p[2 - axis] for p in t) >= across - 0.5]
                if side:
                    gaps.append(min(side) - way * (along + (1 if way > 0 else 0)))
            gap = min(gaps, default=None)
            if gap is not None and 0 < gap <= ADRIFT and (best is None or gap < best[0]):
                best = gap, axis, way
    if not best:
        return sunk
    gap, axis, way = best
    return [round(c - way * gap, 4) if i == axis else c for i, c in enumerate(sunk)]


def over_cells(path, at, turn, scale, cells):
    """Where a gate's piece stands (its made piece at `path`): a Let's Go object has its own place and its model its own middle, which may lie
    beside the cells it shuts (BUG-5e1a7c49: Victory Road 1F and 3F, the Game Corner's poster wall). A piece that lies over half of its cells
    along both sides (a cover wider than them), or whose box has its middle over them (a thin leaf on a cell's edge), stands where it is;
    else it is moved over the cells' middle."""
    with open(path, 'rb') as f:
        points = [c for _, three in made_triangles(f.read(), at, turn, scale) for c in three]
    if not points:
        return at
    off, lies = [], True
    for i, k in ((0, 0), (2, 1)):
        low, high = min(p[i] for p in points), max(p[i] for p in points)
        first, last = min(c[k] for c in cells), max(c[k] for c in cells) + 1
        lies = lies and min(high, last) - max(low, first) >= (last - first) / 2
        off.append((i, (first + last) / 2 - (low + high) / 2, (last - first) / 2 + 0.05))
    if lies or all(abs(move) <= within for _, move, within in off):
        return at
    moved = list(at)
    for i, move, _ in off:
        moved[i] = round(moved[i] + move, 4)
    return moved


def afloat(cells, spot, path):
    """Where a water plant (its `spot`, its made piece at `path`) stands: never over a walked cell. It is moved off one by as much as it reaches
    over it, the shorter way; None where no water near holds it."""
    at, (cx, cz) = spot['at'], spot.get('cell') or (-1, -1)
    if not (0 <= cz < len(cells) and 0 <= cx < len(cells[cz]) and cells[cz][cx] == '~' and os.path.isfile(path)):
        return at
    with open(path, 'rb') as f:
        points = [c for _, three in made_triangles(f.read(), at, spot.get('turn', 0), spot.get('scale', [1, 1, 1])) for c in three]
    if not points:
        return at
    box = [[min(p[i] for p in points), max(p[i] for p in points)] for i in (0, 2)]
    walked = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c not in '# ~']
    best = None      # (how far, axis)
    for i in (0, 1):
        for way in (1, -1):
            m = 0.0
            while abs(m) <= 1.5:
                here = [[box[k][0] + (m if k == i else 0), box[k][1] + (m if k == i else 0)] for k in (0, 1)]
                over = [(x, z) for x, z in walked if all(min(here[k][1], (x, z)[k] + 1) - max(here[k][0], (x, z)[k]) > 0.01 for k in (0, 1))]
                if not over:
                    if best is None or abs(m) < abs(best[0]):
                        best = m, i
                    break
                ends = [c[i] + (1 if way > 0 else 0) for c in over]
                m = (max(ends) - box[i][0]) if way > 0 else (min(ends) - box[i][1])
    if best is None:
        return None
    m, i = best
    return [round(at[0] + (m if i == 0 else 0), 4), at[1], round(at[2] + (m if i == 1 else 0), 4)]


def fades_away(romfs, model):
    """Whether the placed model's own clip (`<model>.gfbanm`) takes a material's alpha (`OnGameAlpha`) from some to none: a cover
    Let's Go lifts."""
    path = os.path.join(romfs, 'bin', 'field', 'model', 'anm', model.rsplit('.', 1)[0] + '.gfbanm')
    if not os.path.isfile(path):
        return False
    try:
        with open(path, 'rb') as f:
            read = material_anim.decode(f.read())
    except material_anim.MaterialAnimError:
        return False
    fades = [tracks['OnGameAlpha']['keys'] for tracks in read['materials'].values() if 'OnGameAlpha' in tracks]
    return any(keys[0][-1] > 0 and keys[-1][-1] == 0 for keys in fades)


def over_walked(cells, uri_data, at, turn, scale):
    """Whether the made piece's ground box, stood at `at`, holds a cell that is walked."""
    points = [p for _, three in made_triangles(uri_data, at, turn, scale) for p in three]
    xs, zs = [p[0] for p in points], [p[2] for p in points]
    return any(cells[z][x] != '#' for z in range(max(0, math.floor(min(zs) + 0.5)), min(len(cells), math.ceil(max(zs) - 0.5)))
               for x in range(max(0, math.floor(min(xs) + 0.5)), min(len(cells[z]), math.ceil(max(xs) - 0.5))))


def place(zone, pieces, log, shut=None, taken=None, idle=()):
    """(the pieces of models/<zone>.json, the files they are made of) for a zone file's spots that name a model."""
    out, files, stood = [], set(), set()
    for spot in zone.get('spots', []):
        if not spot.get('model') or spot.get('id') in idle:
            continue
        made = pieces.piece(spot['model'], opens=True)
        if made is None:
            log('world: %s refused: no model %s, %s not placed' % (zone.get('zone'), spot['model'], spot['id']))
            continue
        uri, pictures, missing = made
        if missing:
            log('world: %s names picture(s) its files do not hold: %s' % (spot['model'], ', '.join(missing)))
        files.update([uri], pictures)
        at = [moored(zone.get('cells', []), spot, os.path.join(pieces.world, uri)) if spot.get('kind') == 'object' else spot['at']]
        if spot.get('kind') == 'plant' and not spot.get('cells'):
            at = [a for a in [afloat(zone.get('cells', []), spot, os.path.join(pieces.world, uri))] if a]
        if spot.get('cells'):      # a patch of tall grass: the clump on every cell of it, once, on that cell's floor
            cells = [tuple(c) for c in spot['cells'] if (spot['model'], *c) not in stood]
            stood.update((spot['model'], *c) for c in cells)
            at = [[x + 0.5, zone['heights'][z][x] / 100 if 'heights' in zone else 0.0, z + 0.5] for x, z in cells]
        gate = (shut or {}).get(spot.get('id'))
        gone = (taken or {}).get(spot.get('id'))
        # A cover Let's Go fades away once its own condition holds, over cells FireRed lets the player walk: it stands lifted.
        if spot.get('conditioned') and not gate and zone.get('cells') and fades_away(pieces.romfs, spot['model']):
            with open(os.path.join(pieces.world, uri), 'rb') as f:
                data = f.read()
            if all(over_walked(zone['cells'], data, a, spot.get('turn', 0), spot.get('scale', [1, 1, 1])) for a in at):
                log('world: %s: %s stands lifted (%s)' % (zone.get('zone'), spot['model'], spot['id']))
                continue
        if gate and spot.get('kind') == 'object':
            at = [over_cells(os.path.join(pieces.world, uri), a, spot.get('turn', 0), spot.get('scale', [1, 1, 1]), gate) for a in at]
        out += [dict(model=uri, at=a, turn=spot.get('turn', 0), scale=spot.get('scale', [1, 1, 1]), **({'gate': gate} if gate else {}),
                     **({'removable': gone} if gone else {}),
                     **({'heal': pieces.heal()} if spot['model'] == 'pc_machine.gfbmdl' else {})) for a in at]
    for door in zone.get('doors', []):      # a door's leaf, where the zone file names one: the piece says whose it is, so the game can open it
        leaf = door.get('leaf')
        made = leaf and pieces.piece(leaf['model'], opens=True)
        if leaf and made is None:
            log('world: %s refused: no model %s, %s has no leaf' % (zone.get('zone'), leaf['model'], door['id']))
        if made:
            uri, pictures, _ = made
            files.update([uri], pictures)
            out.append(dict(model=uri, at=leaf['at'], turn=leaf['turn'], scale=[1, 1, 1], door=door['id']))
    return out, files


def made_triangles(data, at=(0, 0, 0), turn=0, scale=(1, 1, 1), fourth=False):
    """(shader, three (x, y, z) in cells) of a made .glb's triangles, stood as a piece's row stands it (scaled, turned anticlockwise seen from
    above, moved to `at`). A room's fourth wall is left out unless `fourth`: it gives way, and is no solid to any rule of the maker's."""
    size = struct.unpack_from('<I', data, 12)[0]
    j, binary = json.loads(data[20:20 + size]), data[28 + size:]

    def values(index):
        a = j['accessors'][index]
        view = j['bufferViews'][a['bufferView']]
        kind, width = {5121: ('B', 1), 5123: ('H', 2), 5125: ('I', 4), 5126: ('f', 4)}[a['componentType']]
        n = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[a['type']]
        start, step = view.get('byteOffset', 0) + a.get('byteOffset', 0), view.get('byteStride') or n * width
        return [struct.unpack_from('<%d%s' % (n, kind), binary, start + k * step) for k in range(a['count'])]
    cos, sin = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    for node in j.get('nodes', []):
        if 'mesh' not in node:
            continue
        off = node.get('translation', (0, 0, 0))
        for prim in j['meshes'][node['mesh']]['primitives']:
            material = j['materials'][prim['material']] if 'material' in prim else {}
            if not fourth and material.get('name', '').endswith(fourth_wall.MARK):
                continue
            shader = ((material.get('extras') or {}).get('lg') or {}).get('shader') or ''
            points = []
            for p in values(prim['attributes']['POSITION']):
                x, y, z = ((p[i] + off[i]) * scale[i] for i in range(3))
                points.append((at[0] + x * cos + z * sin, at[1] + y, at[2] - x * sin + z * cos))
            order = [v[0] for v in values(prim['indices'])] if 'indices' in prim else range(len(points))
            for t in range(0, len(order) - 2, 3):
                yield shader, [points[i] for i in order[t:t + 3]]


def solid_of(world, zone, model, rows):
    """`solid` of a zone's models/<zone>.json (stand.solids): its own model (`model`, a path in the world folder, or None) and every placed
    piece of `rows`."""
    read = {}

    def data(uri):
        if uri not in read:
            with open(os.path.join(world, uri), 'rb') as f:
                read[uri] = f.read()
        return read[uri]

    def every():
        if model:
            yield from made_triangles(data(model))
        for row in rows:
            yield from made_triangles(data(row['model']), row['at'], row.get('turn', 0), row.get('scale', (1, 1, 1)))
    return stand.solids(zone['cells'], zone.get('heights'), every()) if zone.get('cells') else []


def undrawn(zone, drawn, layers):
    """The zone's cell rows with each walked cell shut (void) that has nothing of the zone's own model under it (`drawn`): Let's Go's collision is
    free over black ground. A cell a door, a spot or a layer names stays."""
    named = {tuple(c) for d in zone.get('doors', []) for c in d['cells']} | {tuple(s['cell']) for s in zone.get('spots', [])}
    for layer in layers:
        named |= {tuple(c) for c in layer.get('cells', {}).values()} | {tuple(c) for c in layer.get('open', [])}
        named |= {tuple(c) for row in layer.get('triggers', []) + layer.get('gates', []) for c in row['cells']}
    return [''.join(' ' if c == '.' and (x, z) not in drawn and (x, z) not in named else c for x, c in enumerate(row)) for z, row in enumerate(zone['cells'])]


BACKDROP = 'bm_combg'      # Let's Go's black plane under and over what a room does not show
FRAME = 'base_frame'      # the frame of a room's walls (its top stands cells above the floor; a strip of it lies on the floor too)


def ground_drawn(model, origin):
    """The cells a room's own model draws something under, its black backdrop not counted, nor the top of its wall frame (a cell under
    that alone is inside the wall, BUG-5d77d7e4)."""
    def floor(t):
        name = model['materials'][t[0]]['name']
        return not name.startswith(BACKDROP) and not (name.startswith(FRAME) and min(c[1] for c in t[1]) > 1)

    return skirt.covered(t for t in triangles(model, origin) if floor(t))


def never_shown(world, name, zone):
    """A zone that holds no place of FireRed's (no layers file): Let's Go's GO Park pens and meadow. The player is never there, so nothing of it
    is made, walked ground or not. A zone with no cells (a model alone) and a world with no layers folder are made."""
    layers = os.path.join(world, 'layers')
    return bool(zone.get('cells')) and os.path.isdir(layers) and not os.path.isfile(os.path.join(layers, name + '.json'))


def zones_of(world):
    """{zone: its file} of the made world's zones folder."""
    top = os.path.join(world, 'zones')
    out = {}
    for f in sorted(os.listdir(top)):
        if f.endswith('.json'):
            with open(os.path.join(top, f), encoding='utf-8') as fh:
                out[f[:-len('.json')]] = json.load(fh)
    return out


def bare(world, name, zone, log):
    """A zone that cannot be made is not left as an empty void: its floor and walls in the plain pieces (`plain_dress`), as an added place's.
    Nothing is recorded of it, so a later run makes it."""
    if not zone.get('cells'):
        return
    try:
        pieces = dressed(zone, plain_dress(world)[0])
        write(os.path.join(world, 'models', name + '.json'), json.dumps(dict(pieces=pieces)).encode())
        log('world: %s is drawn from plain pieces until it can be made' % name)
    except Exception as e:
        if stopped.not_the_maps(e):
            raise
        log('world: %s has no plain pieces either: %s: %s' % (name, type(e).__name__, e))


def forget_kept(world, name):
    """A zone made anew drops the lists the Sinnoh dress kept of its old one (<zone>[@form].letsgo.json): it starts every run from them.
    It drops the zone's model too: a place with a source writes it anew, and on any other it is the second dress's, which writes it again
    after this where it still dresses the place. Where it no longer does (the Tanoby chambers) the game drew the old room over the new."""
    models = os.path.join(world, 'models')
    for file in os.listdir(models) if os.path.isdir(models) else []:
        if file == name + '.glb' or file.endswith('.letsgo.json') and file[:-len('.letsgo.json')].split('@')[0] == name:
            os.remove(os.path.join(models, file))


def by_area(sources, zones):
    """The sources in units that share no place: an area's zones read one another's cells (walk_of, owners_ground) and its water packs, so one
    worker makes them, in their order. The places Let's Go lacks come under one key (None) and share no source: each area's (a place with none is
    its own) is a part of its own, or one process made every one of them, one after another."""
    parts = []
    for key, boxes in sources.items():
        if key is None:
            alone = {}
            for name, box in boxes.items():
                alone.setdefault(zones[name].get('area') or name, {})[name] = box
            parts += [(None, held) for held in alone.values()]
        else:
            parts.append((key, boxes))
    units = []      # [(areas, [(key, boxes)])]
    for key, boxes in parts:
        areas = {zones[name].get('area') or name for name in boxes}
        joined = [u for u in units if u[0] & areas]
        for u in joined:
            units.remove(u)
        units.append((areas.union(*[u[0] for u in joined]), [each for u in joined for each in u[1]] + [(key, boxes)]))
    return [unit for _, unit in units]


class Maker:
    """What one process holds while it makes places: the pieces, dresses and waters its places share."""

    def __init__(self, romfs, world, work, asked, held, only, zones=None):
        self.romfs, self.world, self.work, self.asked, self.held, self.only = romfs, world, work, asked, held, only
        if zones is None:      # a worker reads its own: with the harbour halls marked, as the run that started it marked them
            zones = zones_of(world)
            hall_over(zones)
        self.zones = zones
        self.pieces, self.dresses, self.waters, self.lakes = Pieces(romfs, world, work), {}, {}, {}

    def source(self, key, boxes, log, count):
        """Makes the places of one source (`key`: its JSON, None for one Let's Go lacks); returns those made now."""
        romfs, world, work, asked, held, only = self.romfs, self.world, self.work, self.asked, self.held, self.only
        zones, pieces, dresses, waters, lakes = self.zones, self.pieces, self.dresses, self.waters, self.lakes
        made = []
        left = []
        for name in boxes:
            if only is not None and name not in only:
                continue
            if never_shown(world, name, zones[name]):
                count()
                continue
            record = goes_on.read_model(world, name) if goes_on.on() else None
            # (a room whose black cells were shut: its record holds the rows beside the hash, and they are written again; the reader
            # writes every zone file anew)
            made_of, rows, drawn = recorded(record)
            then = dressed_then(record)
            today, stale = dress_stale(zones[name], then) if record else (None, False)
            if made_of != held[name] or stale:
                left.append(name)
            else:
                if record and then != today:      # a record from before dresses were noted, or hashed the whole way, takes today's
                    goes_on.record_model(world, name, [made_of, rows, drawn, today], record[1])
                lay_again(world, name, zones[name], rows, drawn)
                count()
        if not left:
            return made
        try:
            if key:
                model, materials, texdir = read_source(romfs, json.loads(key), work)
                pictures = Pictures(world, texdir)
        except Exception as e:      # the source of these zones cannot be read: each is named, the others are made
            if stopped.not_the_maps(e):      # no memory, no disk: no zone's own fault, the run stops
                raise
            for name in left:
                log('world: %s refused: %s: %s' % (name, type(e).__name__, e))
                bare(world, name, zones[name], log)
                count()
            return made
        for name in left:
            # said as it begins, by the worker itself (`log` is told at the unit's end): a place that never ends is named by it
            # (BUG-5e1a7c95)
            print('world: %s begun %s (process %d)' % (name, time.strftime('%H:%M:%S'), os.getpid()), flush=True)
            shut_rows, ice_rows, on_town, bank_sides, held_back = None, [], None, [], []
            try:
                forget_kept(world, name)
                files = set()
                own, built = model if key else None, []
                if key:
                    motion = room_motion(romfs, json.loads(key))
                    own, built = built_gates(model, zones[name]['origin'])      # Let's Go's own gates: a piece each
                    own = moved_parts(own, [row for what, row in asked_of(world, name) if what == 'moved'])
                    whole, wears = own, materials
                    said_ = json.loads(key)
                    if 'pack' in said_:      # the area's sea and rivers lie in packs of their own, over several zones: this zone's part
                        area = said_['pack'].split('/')[0]
                        if area not in waters:
                            waters[area] = water_of(romfs, area, work)
                        cut = water_boxes(zones, name) if zones[name].get('kind') in skirt.OUTDOOR else [boxes[name]]
                        whole, wears = with_water(own, materials, texdir, waters[area], cut[0], cut[1:])
                    if zones[name].get('kind') == 'room':
                        x0, z0 = boxes[name][:2]      # each column's floor ends under its last walked cell
                        ends = {x0 + x: z0 + z + 1 for z, row in enumerate(zones[name].get('cells', ())) for x, c in enumerate(row) if c == '.'}
                        whole = lights_ended(whole, wears, texdir, ends)
                    if zones[name].get('kind') == 'town' and not any('~' in row for row in zones[name].get('cells', ())):
                        watered = drawn_water(zones[name], list(triangles(whole, zones[name]['origin'])), whole)
                        if watered is not zones[name]:
                            log('world: %s: %d water cells from the sheet its model draws' % (name, sum(row.count('~') for row in watered['cells'])))
                            zones[name] = watered
                            on_town = {k: watered[k] for k in DRAWN if k in watered}
                            write(os.path.join(world, 'zones', name + '.json'), json.dumps(watered).encode())
                    zone, banks = zones[name], {}
                    if any('~' in row for row in zone.get('cells', ())):      # no way by water runs into a bank Let's Go draws over it
                        layer = {}
                        path = os.path.join(world, 'layers', name + '.json')
                        if os.path.isfile(path):
                            with open(path, encoding='utf-8') as f:
                                layer = json.load(f)
                        named = {tuple(c) for d in zone.get('doors', []) for c in d['cells']} | {tuple(c['cell']) for c in zone.get('spots', [])}
                        for each in [layer] + layer.get('also', []):
                            named |= {tuple(c) for c in each.get('cells', {}).values()} | {tuple(c) for c in each.get('open', [])}
                            named |= {tuple(c) for row in each.get('triggers', []) + each.get('gates', []) for c in row['cells']}
                        surfaces = {}
                        under = under_a_bank(zone, list(triangles(whole, zone['origin'])), whole, surfaces)
                        rows, open_still = shut_water(zone['cells'], under, named)
                        banks = {c: surfaces[c] for c in under if rows[c[1]][c[0]] == '~'}
                        if banks:
                            log('world: %s: the bank is left out over %d water cells a way needs or a layer names: %s' % (name, len(banks), sorted(banks)))
                        if rows != zone['cells']:
                            zones[name] = zone = dict(zone, cells=rows)
                            write(os.path.join(world, 'zones', name + '.json'), json.dumps(zone).encode())
                            shut_rows = rows
                    walk = walk_of(zones, zones[name])
                    below = owners_ground(own, walk, zones, name, lambda source: read_source(romfs, source, work)[0]) if 'pack' in said_ else set()
                    other, currents = sister_of(said_), None
                    if other:
                        try:
                            currents = current_rates(read_source(romfs, other, work)[1])
                        except (OSError, KeyError):
                            log('world: %s: no other half %s to read a current from' % (name, other['pack']))
                    data, missing = zone_glb(whole, wears, pictures, name, boxes, motion=motion, walk=walk, below=below, banks=banks, currents=currents,
                                             cave=zones[name].get('kind') == 'cave')
                    data = fourth_wall.add(data, zone)      # a room's side to the south, which Let's Go lacks (BUG-5e1a7c5d)
                    data = sea_carried.add(data, zone)      # a sheet of water ends in sight on a side the free camera turns to (BUG-5e1a7c5e)
                    write(os.path.join(world, 'models', name + '.glb'), data)
                    files.update(['models/%s.glb' % name], worn(data))
                    if banks:      # the ledge cut over a way by water stands its sides down to it
                        outside, _ = kind_dress(romfs, world, work, 'town') or plain_dress(world)
                        worn_side = {role: (donor, how) for donor, wear in outside.get('ground') or () for role, how in wear.items() if role == 'wall'}
                        cut, kept = bank_cut(whole, zone['origin'], banks)
                        quads = made_ground.cut_faces(cut, kept, min(banks.values()))
                        if quads and 'wall' in worn_side:
                            donor, how = worn_side['wall']
                            piece, theirs = made_piece(world, clear_of_gates(made_ground.model_of({'wall': quads}, {'wall': how}, donor[0]), zone), donor, zone)
                            bank_sides.append(dict(piece, dress=True))
                            files |= theirs
                    files.update(moving(romfs, json.loads(key), os.path.join(world, 'models', name + '.glb'), log, carried=bool(motion)))
                    if missing:
                        log('world: %s names picture(s) its files do not hold: %s' % (name, ', '.join(missing)))
                shut = {g['spot']: g['cells'] for what, g in asked[name] if what == 'gate' and g.get('model') and g.get('spot')}
                taken_ = removable(world, zones[name])
                placed_, used = place(zones[name], pieces, log, shut=shut, taken=taken_, idle=idle(world, zones[name], taken_))
                placed_ = placed_ + bank_sides
                for gate, cells in built:
                    zone = zones[name]
                    middle = [zone['origin'][i] + sum(c[i] for c in cells) / len(cells) + 0.5 for i in (0, 1)]
                    if not takes(boxes, name, *middle):      # of a source several zones share, the gate is its own zone's
                        continue
                    box = (*zone['origin'], zone['width'], zone['height'])
                    data, _ = zone_glb(gate, materials, pictures, 'piece', {'piece': box})
                    uri = 'pieces/%s.glb' % hashlib.sha256(data).hexdigest()[:24]
                    write(os.path.join(world, uri), data)
                    placed_.append(dict(model=uri, at=[0, 0, 0], turn=0, scale=[1, 1, 1], gate=cells))
                    used |= {uri, *worn(data)}
                marked = ledged(zones[name], asked[name])
                if marked != list(zones[name].get('cells', ())):
                    zones[name] = dict(zones[name], cells=marked)
                    write(os.path.join(world, 'zones', name + '.json'), json.dumps(zones[name]).encode())
                    shut_rows = marked
                signs = any(what == 'act' and a['behavior'] in made_furniture.SIGNS for what, a in asked[name])
                planted = planted_cells(placed_, world, own, list(triangles(own, zones[name]['origin']))) if signs and key else frozenset()
                things, theirs = make_things(given_way(zones[name], asked[name]), zones[name], model if key else None, materials if key else None,
                                             pictures if key else None, pieces, world, log, planted)
                placed_, used = placed_ + by_our_rule(things), used | theirs
                zone = zones[name]
                if not key and zone.get('cells'):      # a place Let's Go lacks: its floor and walls are pieces
                    if way_open(zone) is not zone:
                        zones[name] = zone = way_open(zone)
                        write(os.path.join(world, 'zones', name + '.json'), json.dumps(zone).encode())
                    kind = dress_kind(zone)
                    if kind not in dresses:
                        dresses[kind] = kind_dress(romfs, world, work, kind) or plain_dress(world)
                    dress, worn_dress = dresses[kind]
                    rock_ways = []
                    houses, their_files, taken = buildings(zone, zones, pieces, log, warps=warps_of(world, name), shuts=shuts_of(world, name), rock_ways=rock_ways)
                    held_back = [r for r in houses if 'shown_when' in r]      # written beside `pieces`
                    houses = [r for r in houses if 'shown_when' not in r]
                    housed = set(taken)
                    stall, stall_files, stocked = goods(zone, pieces, log)
                    solid_rows = {}
                    tiles, tiles_of_form = tiles_of(world, name)
                    tiled = made_tiled.of_tiles(tiles, zone.get('tileset'))
                    if tiles and zone.get('tiled_rows') != tiled['rows']:      # in the zone's file: a later stage reads the same rows
                        zones[name] = zone = dict(zone, tiled_rows=tiled['rows'])
                        write(os.path.join(world, 'zones', name + '.json'), json.dumps(zone).encode())
                    by_layers = held_by_layers(zone, asked[name])
                    columns = (*dress['room_columns'], dress['room_wall'][2]) if dress.get('room_columns') and dress.get('room_wall') else None
                    room, room_files, filled = furnished(zone, pieces, log, solid_rows, by_layers, columns, sitting_ways(zone, world, name))
                    if solid_rows and zone.get('kind') == 'room':
                        room, rows, moved_to = seated(zone, room, solid_rows, world, name, log)
                        filled = filled | moved_to
                        if rows != list(zone['cells']):
                            zones[name] = zone = dict(zone, cells=rows)
                            write(os.path.join(world, 'zones', name + '.json'), json.dumps(zone).encode())
                            shut_rows = rows
                    rocks, rock_files, mounded = mounds(zone, kind, pieces, log)
                    placed_, worn_dress, taken = placed_ + houses + stall + room, worn_dress | their_files | stall_files | room_files, set(taken) | stocked
                    rocks = [r for r in rocks if (int(r['at'][0]), int(r['at'][2])) not in filled]      # where a row's thing stands, no mound
                    placed_, worn_dress, filled = placed_ + rocks, worn_dress | rock_files, filled | mounded
                    far, far_files = top_rocks(zone, kind, pieces, made_ground.tops_of(dress), set(taken) | filled | housed, marks_of(world, name))
                    placed_, worn_dress = placed_ + far, worn_dress | far_files
                    sea, sea_files = sea_rocks(zone, dress, pieces, log)
                    placed_, worn_dress = placed_ + sea, worn_dress | sea_files
                    lights, light_files = way_sheets(zone, pieces, log)
                    placed_, worn_dress = placed_ + lights, worn_dress | light_files
                    shades, shade_files = way_shades(zone, pieces)
                    placed_, worn_dress = placed_ + shades, worn_dress | shade_files
                    taken = taken | stairwells(zone) | {tuple(c) for c in zone.get('pools', ())}      # no rock of a dress in a pool
                    busy = busy_of(world, name)
                    dry_falls = bool(made_water.falls_of(zone)) and not water_at_hand(romfs, work, zone, lakes)
                    walled_in = lift_dress(romfs, world, work, name, zones, dress)
                    placed_, their_flaps = flap_worn(world, zone, walled_in, placed_, flap_cells(asked[name]))
                    used |= their_flaps
                    def whole(cells, tiles):      # the place's pieces over one layout of its cells: the dress's, on the made ground or between the made walls
                        wet = harbour_feet(zone) - {(x, z) for x, z, _ in zone.get('hall_deck', ())}      # (the hall itself is a deck)
                        cells = made_water.under_rocks(dict(zone, cells=cells))['cells'] if sea or zone.get('pools') else cells      # a whole rock: no side under it
                        here = made_tiled.of_tiles(tiles, zone.get('tileset'))      # this layout's own posts and counters
                        stands = {(x, z) for x, z, _, _ in here['posts']} | flap_cells(asked[name])      # floor under a counter's flap, no wall
                        laid = dict(zone, cells=flooded(floored(cells, filled | stands), wet))
                        if zone.get('hall_over') and 'walls' in laid:      # no side or rock of FireRed's shut cells under the hall
                            over = {tuple(c) for c in zone['hall_over']}
                            laid['walls'] = [''.join(' ' if (x, z) in over else c for x, c in enumerate(row)) for z, row in enumerate(laid['walls'])]
                        if 'floor' in zone:
                            laid['floor'] = under_boulders(zone)
                        if 'heights' in zone:
                            laid['heights'] = boulder_heights(zone)
                        laid = sunk(laid, wet)
                        if dry_falls:
                            laid = dict(laid, dry_falls=True)
                        base, theirs = grounds_of(world, laid, dress, under=housed - wet, ways=rock_ways)
                        walls_, their_walls, walled = room_walls(world, laid, walled_in, laid['cells'], set(taken),
                                                             {tuple(a['cell']) for what, a in asked[name] if what == 'act' and a['behavior'] == COUNTER_BEHAVIOUR} | here['counters'],
                                                             here['posts'], stairwells(zone))
                        lamps, their_lamps = tower_lamps(world, zone, tiles)
                        stood = base + walls_ + lamps + dressed(laid, dress, set(taken) | walled | boards_on_fronts(zone, asked[name]), busy, ground=not base, under=housed)
                        stood = cave_colours(world, laid, sand_lit(world, laid, stood))
                        darks, their_darks = dark_pieces(world, laid, dress, housed - wet, stood, pieces)
                        return stood + darks, theirs | their_walls | their_lamps | their_darks
                    def marked(rows):      # the layer's marks, laid on the ground as these rows draw it
                        return ground_marks(zone, marks_of(world, name), made_ground.tops_of(dress), pieces, drawn=drawn_ground(rows, pieces))
                    for form, other in zone.get('forms', {}).items():      # another layout of the floor: models/<zone>@<form>.json
                        of_form, theirs = whole(other['cells'], tiles_of_form.get(form, ()))
                        of_form = [r for r in of_form if 'shown_when' not in r]      # (the open state's pieces are in the place's `shown`)
                        flat, flat_files = marked(of_form)
                        files |= theirs | flat_files
                        of_form = cave_hues(world, zone, of_form + flat + placed_)
                        files |= cave_files(world, zone, of_form)
                        solid = solid_of(world, dict(zone, cells=other['cells']), None, of_form)
                        write(os.path.join(world, 'models', '%s@%s.json' % (name, form)), json.dumps(dict(pieces=of_form, **({'solid': solid} if solid else {}))).encode())
                        files.add('models/%s@%s.json' % (name, form))
                    of_place, theirs = whole(zone['cells'], tiles)
                    held_back += [r for r in of_place if 'shown_when' in r]      # the ground of a shut way's open state
                    of_place = [r for r in of_place if 'shown_when' not in r]
                    flat, flat_files = marked(of_place)
                    cell_pieces, ice_rows, cell_files = cell_things(zone, pieces)
                    placed_, used = cave_hues(world, zone, of_place + cell_pieces + placed_ + flat), used | worn_dress | theirs | cell_files | flat_files
                    used |= cave_files(world, zone, placed_)
                water = None      # every water cell under a sheet, Let's Go's or one made in its form: the game lays none of its own
                run = made_water.under_rocks(halls_wet(zone))
                wet = {(x, z) for z, row in enumerate(run.get('cells', ())) for x, c in enumerate(row) if c == '~'}
                wet |= set(made_water.falls_of(run)) if run.get('cells') else set()      # a fall is the zone's water too
                if wet:
                    missing = wet - (made_water.covered(whole, placed, zone['origin']) if key else set())
                    piece = water_piece(romfs, world, work, run, missing, lakes, log, rock=None if key else pool_rock(run, dress, housed),
                                        turns=None if key else pool_turns(run, dress, housed)) if missing else None
                    if piece:
                        placed_, used = placed_ + [dict(model=piece[0], at=[0, 0, 0], turn=0, scale=[1, 1, 1])], used | piece[1]
                    water = 1 if piece or not missing else None
                if zone.get('hot'):      # a hot spring: a shallow sheet over floor that is walked in
                    heights = zone.get('heights')
                    bath = {tuple(c) for c in zone.get('bath', ())}      # sunk under its rim: the water still lies at the rim
                    lies = {(x, z): round((heights[z][x] / 100 if heights else 0.0) + SPA_DEPTH + (added_cells.BATH / 100 if (x, z) in bath else 0), 4) for x, z in zone['hot']}
                    rock = None if key else pool_rock(zone, dress, housed)
                    piece = water_piece(romfs, world, work, zone, set(lies), lakes, log, lies, rock)
                    if piece:
                        placed_, used = placed_ + [dict(model=piece[0], at=[0, 0, 0], turn=0, scale=[1, 1, 1])], used | piece[1]
                if zone.get('south_walls') is not None and zone.get('kind') in OPEN:
                    log("world: %s: %d of %d rock tops stand higher in FireRed's drawn order" % ((zone.get('zone'),) + made_ground.risen(made_ground.laid(zone, housed))))
                outdoor = (zone.get('kind') in skirt.OUTDOOR or 'border' in zone) and zone.get('cells')
                faces = list(triangles(own, zone['origin'])) if key and zone.get('cells') else []      # read once: the tops and the skirt
                tops = stand.tops(faces, zone['cells'], zone.get('heights')) if faces else []
                sea = []
                if outdoor:      # D-1557: a side nothing lies past is carried on
                    under = skirt.covered(faces)
                    if key:
                        tile, theirs = ground_tile(own, materials, pictures, world)
                    else:
                        tile, theirs = next(iter(dress['floor'].values())), worn_dress
                    if tile:
                        ringed = set()      # the files the ring's own made rock wrote
                        out_there, sea = carried(zone, under, tile, zones, None if key else dress, () if key else housed, world, ringed)
                        sea = [side for side in skirt.SIDES if side in {*sea, *skirt.water_sides(zone, zones)}]
                        used |= ringed
                        placed_, used = placed_ + out_there, used | (theirs if out_there else set())
                shut_in = behind_houses(world, name, zone, placed_)      # D-1848: a house we placed hides no walked cell FireRed can do without
                if zone.get('under_neighbour'):      # a neighbour's lawn over its own (D-2106): shut where FireRed can do without the cell
                    lawn = behind_closed(world, name, zone, {tuple(c) for c in zone['under_neighbour']} - shut_in)
                    log('world: %s: %d cells under a neighbour\'s ground closed, %d stay' % (name, len(lawn), len(zone['under_neighbour']) - len(lawn)))
                    shut_in |= lawn
                if shut_in:
                    rows = [''.join('#' if (x, z) in shut_in else c for x, c in enumerate(row)) for z, row in enumerate(zone['cells'])]
                    zones[name] = zone = dict(zone, cells=rows)
                    write(os.path.join(world, 'zones', name + '.json'), json.dumps(zone).encode())
                    log('world: %s: %d cells behind our houses closed' % (name, len(shut_in)))
                solid = solid_of(world, zone, 'models/%s.glb' % name if key else None, placed_)      # D-1561
                blind = unseen.cells(world, name, zone, placed_, solid, own=bool(key))      # a wall nobody sees is stood up
                blind = kept_open(zone, blind)
                if zone.get('walls') and not key:      # a way out is no wall nobody sees: a hedge there shut it (BUG-5e1a7bc4)
                    blind = [c for c in blind if tuple(c) not in way_cells(zone) or zone['walls'][c[1]][c[0]] not in PLANTS]
                if blind:
                    rims = unseen.rims(world, name, zone, blind) if key else set()
                    ground = unseen.on_ground(world, name, zone, blind) if key else zone      # on a ledge, not under it
                    hedges, theirs = made_blocked([dict(cell=list(c), what='wall', rim=c in rims) for c in blind], ground, pieces, log, under=() if key else housed)
                    if outdoor:
                        with open(DRESS, encoding='utf-8') as f:
                            pitch = json.load(f)['views']['open'][0]
                        heights = ground.get('heights')
                        hedges = low_before(hedges, stood_of(world, name), model_bounds(world), lambda x, z: heights[z][x] / 100 if heights else 0.0, pitch)
                    placed_, used = placed_ + by_our_rule(hedges), used | set(theirs)
                    solid = solid_of(world, zone, 'models/%s.glb' % name if key else None, placed_)
                if outdoor:      # nobody stands in a tree's leaves
                    under_crowns.clear_layers(world, name, zone, placed_, own=bool(key))
                if outdoor:      # no rock, house or neighbour's ground hides a walked cell from its camera (BUG-5e1a7bf8, BUG-5e1a7c0f)
                    zone = stood_on_lawn(world, name, zone, log) if zone.get('kind') in ('town', 'route') else zone
                    zones[name] = zone = viewed_over_houses(world, name, zone, placed_, log)
                if key and zone.get('kind') == 'room' and zone.get('cameras'):      # one behind a wall of the room's own (D-2123)
                    zones[name] = zone = viewed_over_walls(world, name, zone, log)
                if not key and zone.get('cells'):      # (before the pieces are joined: a joined fir is no fir by its name)
                    zones[name] = zone = walk_over_trees(world, name, zone, placed_, dress, log)
                shown, theirs = shown_pieces(zone, world, pieces)
                shown, used = by_our_rule(shown) + ice_rows + held_back, used | theirs
                path = os.path.join(world, 'layers', name + '.json')
                if zone.get('cells') and os.path.isfile(path):      # a thing on a shut cell stands on a placed piece as on the model's part
                    with open(path, encoding='utf-8') as f:
                        said = json.load(f)
                    layers = [said] + said.get('also', [])
                    named = {tuple(c) for layer in layers for ident, c in layer.get('cells', {}).items() if ident.startswith('npc:')}
                    blocked = {tuple(b['cell']) for layer in layers for b in layer.get('blocked', [])}
                    grid = [''.join('#' if (x, z) in blocked else c for x, c in enumerate(row)) for z, row in enumerate(zone['cells'])]
                    if any(grid[z][x] == '#' for x, z in named if 0 <= z < len(grid) and 0 <= x < len(grid[z])):
                        glb = os.path.join(world, 'models', name + '.glb')
                        stood_parts = unseen.parts(glb) if key and os.path.isfile(glb) else []
                        stood_parts += [(m, unseen.stood(t, p)) for p in placed_ for m, t in unseen.parts(os.path.join(world, p['model']))]
                        tops = stand.raised(tops, stood_parts, named, grid, zone.get('heights'))
                if outdoor:      # last: every reading of the pieces above has been made (BUG-24511ded)
                    placed_, chunks, joined = floor_chunks.join(world, placed_, write,
                                                                  {(x, z) for z, row in enumerate(zone.get('floor') or ()) for x, c in enumerate(row) if c == 't'})
                    if joined:
                        used = used | chunks
                        log('world: %s: %d floor pieces joined into %d' % (name, joined, len(chunks)))
                    placed_, chunks, joined = placed_chunks.join(world, placed_, write,
                                                                   {(x, z) for z, row in enumerate(zone.get('floor') or ()) for x, c in enumerate(row) if c == 't'})
                    if joined:
                        used = used | chunks
                        log('world: %s: %d trees, waves, rocks and other still pieces joined into %d' % (name, joined, len(chunks)))
                if placed_ or tops or sea or solid or water or shown:
                    write(os.path.join(world, 'models', name + '.json'), json.dumps(dict(pieces=placed_, **({'tops': tops} if tops else {}), **({'sea': sea} if sea else {}),
                                                                                        **({'solid': solid} if solid else {}), **({'water': water} if water else {}),
                                                                                        **({'shown': shown} if shown else {}))).encode())
                    files.update(['models/%s.json' % name], used)
                elif os.path.isfile(os.path.join(world, 'models', name + '.json')):      # the plain pieces of a run that could not make it
                    os.remove(os.path.join(world, 'models', name + '.json'))
                if key and zone.get('cells') and zone.get('kind') not in skirt.OUTDOOR:      # nobody walks on black
                    path = os.path.join(world, 'layers', name + '.json')
                    layer = {}
                    if os.path.isfile(path):
                        with open(path, encoding='utf-8') as f:
                            layer = json.load(f)
                    rows = undrawn(zone, ground_drawn(own, zone['origin']), [layer] + layer.get('also', []))
                    if rows != zone['cells']:
                        write(os.path.join(world, 'zones', name + '.json'), json.dumps(dict(zone, cells=rows)).encode())
                        shut_rows = rows
                if key and zone.get('kind') == 'room' and zone.get('middle_shut'):      # nobody stands in a wall that hides him
                    path = os.path.join(world, 'layers', name + '.json')
                    if os.path.isfile(path):
                        with open(path, encoding='utf-8') as f:
                            layer = json.load(f)
                        with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'dress.json'), encoding='utf-8') as f:
                            views = json.load(f)['views']
                        drawn = unseen.parts(os.path.join(world, 'models', name + '.glb'))
                        drawn += [(m, unseen.stood(t, p)) for p in placed_ for m, t in unseen.parts(os.path.join(world, p['model']))]
                        here = dict(zone, cells=rows) if rows != zone['cells'] else zone
                        rows, hid = hidden_feet.cells(here, [layer] + layer.get('also', []), drawn, views)
                        if hid:
                            log('world: %s: %d cells in a wall that hides the player are shut: %s' % (name, len(hid), hid))
                            write(os.path.join(world, 'zones', name + '.json'), json.dumps(dict(here, cells=rows)).encode())
                            shut_rows = rows
                # what gf2glb has read of this zone's models is let go: it holds every decoded mesh, and the whole world is one process
                gf2glb.clear_caches()
                if goes_on.on():
                    goes_on.record_model(world, name, [held[name], shut_rows, on_town, dressed_of(zones[name])], files)
                if files:
                    made.append(name)
                    log('world: %s made (%d files, %d objects placed)' % (name, len(files), len(placed_)))
            except Exception as e:
                if stopped.not_the_maps(e):
                    raise
                gf2glb.clear_caches()
                log('world: %s refused: %s: %s' % (name, type(e).__name__, e))
                if not os.path.isfile(os.path.join(world, 'models', name + '.glb')):
                    bare(world, name, zones[name], log)
            count()
        return made


MAKER = None      # a worker's own


def _start_maker(held_of, setup):
    global MAKER
    if setup:
        setup()
    romfs, world, work, asked, held, only = held_of
    work = os.path.join(work, str(os.getpid()))      # what a worker unpacks is its own
    os.makedirs(work, exist_ok=True)
    MAKER = Maker(romfs, world, work, asked, held, only)


def _make_unit(unit):
    said, passed = [], []
    made = [name for key, boxes in unit for name in MAKER.source(key, boxes, said.append, lambda: passed.append(None))]
    return made, said, len(passed)


def make_world(romfs, world, work, log=print, only=None, tick=None, workers=1, setup=None, made=None):
    """models/<zone>.glb for every zone file that has a `source`, and for every zone whose spots name a model its models/<zone>.json and the
    pieces. A zone a stopped run finished from the same zone file (its record in `.made`, every file at its size) is taken as it is (goes_on).
    Returns the zones made now; a zone that
    cannot be made is named in a line ('refused', with its cause) and the rest go on. Let's Go's own Pokemon are stood first (stood.py): the
    layers have run, so FireRed's cells are known. `made(name)`: told of each place made, as soon as it is."""
    stood.stand(world, log)
    zones = zones_of(world)
    hall_over(zones)
    asked = {name: asked_of(world, name) for name in zones}
    held = {name: record_of(zone, asked[name]) for name, zone in zones.items()}
    if only is not None and goes_on.on():      # a zone not asked for was read anew too: what only its making lays is written again
        for name, zone in zones.items():
            made_of, rows, drawn = recorded(goes_on.read_model(world, name))
            if name not in only and made_of == held[name]:
                lay_again(world, name, zone, rows, drawn)
    sources = {}
    for name, zone in zones.items():
        source = json.dumps(zone['source'], sort_keys=True) if zone.get('source') else None
        sources.setdefault(source, {})[name] = (*zone['origin'], zone['width'], zone['height'])
    unknown = sorted(set(only or ()) - set(zones))
    if unknown:
        raise ValueError('no such zone: %s' % ', '.join(unknown))
    total, passed = len(only) if only is not None else len(zones), []

    def count():      # `tick(places passed, of how many)`: Setup's bar
        passed.append(None)
        if tick:
            tick(len(passed), total)
    units = [unit for unit in by_area(sources, zones) if only is None or any(name in only for _, boxes in unit for name in boxes)]
    held_of = (romfs, world, work, asked, held, only)
    n = par.workers(len(units)) if workers is None else workers
    if n <= 1 or len(units) <= 1:
        state = Maker(*held_of, zones)
        out = []
        for unit in units:
            for key, boxes in unit:
                for name in state.source(key, boxes, log, count):
                    out.append(name)
                    if made:
                        made(name)
        return out

    def done(i, unit, got):      # a unit's lines and its places, as it comes back
        for line in got[1]:
            log(line)
        for _ in range(got[2]):
            count()
        for name in got[0] if made else ():
            made(name)
    # (where places are handed on as they are made, a unit with an added one goes first: they are what is handed on)
    ahead = {name for name, zone in zones.items() if made and not zone.get('source')}
    got = par.run_ordered(_make_unit, units, n=n, initializer=_start_maker, initargs=(held_of, setup), memory=True, gate='world', finished=done,
                          longest_first=lambda unit: (1 << 40) * any(name in ahead for _, boxes in unit for name in boxes) + sum(box[2] * box[3] for _, boxes in unit for box in boxes.values()),
                          unit_key=lambda unit: 'world:' + next(iter(unit[0][1])), again_alone=True)
    return [name for made, _, _ in got for name in made]


def main(argv):
    """python world/make_zone.py <world folder> [--only zone,zone]: the models of every zone file of that folder (the reader's), from
    Let's Go's files at FIRERED_LETSGO_ROMFS. A game's <game>/assets/letsgo/world as well as a developer's own. --only: those places'
    records go and they alone are made, so that a mend of the maker's own code (no record knows of it) reaches them."""
    only = None
    if len(argv) == 3 and argv[1] == '--only':
        argv, only = argv[:1], [name for name in argv[2].split(',') if name]
    if len(argv) != 1 or only == []:
        print(main.__doc__)
        return 2
    work = os.path.join(argv[0], '.work')
    os.makedirs(work, exist_ok=True)
    said = []
    for name in only or ():
        record = os.path.join(argv[0], '.made', name + '.json')
        if os.path.isfile(record):
            os.remove(record)
    try:
        make_world(os.environ['FIRERED_LETSGO_ROMFS'], argv[0], work, log=lambda line: (said.append(line), print(line, flush=True)), only=only)
    finally:
        shutil.rmtree(work, ignore_errors=True)
    return 1 if any(' refused: ' in line for line in said) else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
