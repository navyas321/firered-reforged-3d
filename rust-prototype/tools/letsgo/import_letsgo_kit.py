"""Let's Go "kit" pieces for FireRed maps that have no matching Let's Go layout.

usage: python import_letsgo_kit.py <Let's Go RomFS root> <out assets dir>
Writes <out>/kit/<name>.glb (centred on the tile, base at y=0, 0.01 scale) and
<out>/kit/kit.json. Pieces: one canopy tree split out of Pallet's tree cluster,
encounter grass, flowers, the cut-able tree, Route 1's signpost and the ground textures.
"""
import os, sys, json, math, shutil, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stopped
import gfpak, bntx, gfbmdl, gf2glb, scenery_kinds
from gf2glb import GLB, decode_vertices, tex_name, choose, tree_texture, lg_extras

S = 0.01

def piece_from_tris(m, texdir, tris, out, center, v_from_bottom=False, blend_rule=False):
    """tris: [(material index, (a,b,c), mesh cols)] -> recentred GLB. `v_from_bottom`: the model's texture coordinates count V from the
    bottom of its pictures (every model of the kit pack, buildmodel.gfpak: whole_model), so each V is written as 1 - V, glTF counting V
    from the top (BUG-ba92c067: read as they were, the Strength boulder's coordinates fell on the plain top of its picture and it was a
    plain grey block)."""
    g = GLB()
    primitives = _primitives(g, m, texdir, tris, center, v_from_bottom, blend_rule)
    g.j['meshes'].append(dict(name=os.path.basename(out)[:-4], primitives=primitives))
    g.j['nodes'].append(dict(name=os.path.basename(out)[:-4], mesh=0))
    g.j['scenes'][0]['nodes'] = [0]
    for k in ('textures', 'images'):
        if not g.j[k]: del g.j[k]
    g.save(out)

ALPHA_EDGE = 0.02      # a picture's alpha (times the vertex alpha) at or under this is empty, at or over 1 - this is full
ALPHA_MIDDLE = 0.01    # the share of samples that may lie between empty and full for the rest still to count as only empty and full (its soft edge)
SAMPLES = 6            # the lattice a triangle is read at: SAMPLES + 1 points along each edge


def blend5_split(texpath, uvs, alphas):
    """see-through-solid: (full, how) for the triangles of a BlendMode 5 material of a room piece, by what its picture shows where each lies, never by its name.
    `uvs`: for each triangle three (u, v) as the model counts them (V from the bottom: the picture's row is 1 - v); `alphas`: the vertex alpha of each corner, 0..1.
    `full[i]`: the picture's alpha times the vertex alpha is at or over 1 - ALPHA_EDGE at every sample of triangle i (a lattice over its area): it stays opaque.
    `how`: None when every triangle is full (or there is no picture), else how the others are drawn: 'mask' (together only full or empty samples) or 'blend'."""
    import numpy as np
    from PIL import Image
    if not texpath or not os.path.exists(texpath):
        return [True] * len(uvs), None
    img = np.asarray(Image.open(texpath).convert('RGBA'), dtype=float)[:, :, 3] / 255.0
    h, w = img.shape
    n = SAMPLES
    lat = [(i / n, j / n) for i in range(n + 1) for j in range(n + 1 - i)]
    a = np.array([(1 - x - y, x, y) for x, y in lat])           # (P, 3) barycentric weights
    full, rest = [], []
    for tri_uv, tri_a in zip(uvs, alphas):
        uv = np.array(tri_uv, dtype=float)
        u = a @ uv[:, 0]
        v = 1.0 - a @ uv[:, 1]
        col = np.clip(np.floor((u % 1.0) * w).astype(int), 0, w - 1)
        row = np.clip(np.floor((v % 1.0) * h).astype(int), 0, h - 1)
        vals = img[row, col] * (a @ np.array(tri_a, dtype=float))
        full.append(bool((vals >= 1.0 - ALPHA_EDGE).all()))
        if not full[-1]:
            rest.append(vals)
    if not rest:
        return full, None
    v = np.concatenate(rest)
    middle = ~((v >= 1.0 - ALPHA_EDGE) | (v <= ALPHA_EDGE))
    return full, ('mask' if middle.mean() <= ALPHA_MIDDLE else 'blend')


def blend5_mode(texpath, uvs, alphas):
    """The whole of a material as one: 'opaque' (every triangle full), else the mode of blend5_split."""
    return blend5_split(texpath, uvs, alphas)[1] or 'opaque'


def _primitives(g, m, texdir, tris, center, v_from_bottom, blend_rule=False):
    """The primitives of `tris` as one piece in the file `g` (see piece_from_tris), their positions counted from `center`."""
    flip = (lambda t: (t[0], 1.0 - t[1])) if v_from_bottom else (lambda t: (t[0], t[1]))
    cx, y0, cz = center
    prims = {}
    for mi, (a, b, c), cols, nrm in tris:
        prims.setdefault(mi, []).append((a, b, c, cols, nrm))
    # soft canopy normals (see gf2glb.canopy_normals), per source mesh
    bent = {}
    for mi, (a, b2, c), cols, nrm in tris:
        if (m['materials'][mi]['shader'] or '').startswith('FieldTreeShader'):
            bent.setdefault(id(nrm), (cols, nrm, set()))[2].update((a, b2, c))
    fixed = {k: gf2glb.canopy_normals([tuple(p[:3]) for p in cols[0]], nrm, list(vs)) for k, (cols, nrm, vs) in bent.items()}
    prims = {mi: [(a, b2, c, cols, fixed.get(id(nrm), nrm)) for a, b2, c, cols, nrm in faces] for mi, faces in prims.items()}
    primitives = []
    for mi, faces in prims.items():
        mat = m['materials'][mi]
        def arrays(fs):
            pos, nr, uv, uv1, vc, idx = [], [], [], [], [], []
            for a, b, c, cols, nrm in fs:
                for v in (a, b, c):
                    p = cols[0][v]
                    pos.append(((p[0] - cx) * S, (p[1] - y0) * S, (p[2] - cz) * S))
                    nr.append(nrm[v])
                    uv.append(flip(cols.get(3, [(0, 0)] * (v + 1))[v]))
                    uv1.append(flip(cols.get(4, [(0, 0)] * (v + 1))[v]))
                    k = cols.get(7, [(255, 255, 255, 255)] * (v + 1))[v]
                    vc.append(tuple(x / 255.0 for x in k))
                    idx.append(len(idx))
            return dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc(nr, 'VEC3'),
                                        TEXCOORD_0=g.acc(uv, 'VEC2'), TEXCOORD_1=g.acc(uv1, 'VEC2'), COLOR_0=g.acc(vc, 'VEC4')),
                        indices=g.acc(idx, 'SCALAR', comp=5125, target=34963))
        s, _ = choose(mat['shader'] or '', mat, m, 1.0, 0.0)
        tn = tree_texture(m, mat, texdir) if s == 'TREE' else (tex_name(m, mat, s) if s else None)
        mask = mat['switches'].get('DiscardEnable', False) or mat['switches'].get('TextureAlphaTestEnable', False)
        ex = lg_extras(g, m, mat, mat['shader'] or '', texdir, tn)
        cutoff = min(ex['discard'], 0.6) if mask and ex['discard'] > 0 else 0.5
        see_through = scenery_kinds.is_see_through_glass(mat)      # G18: a machine's glass is blended, not drawn solid
        texpath = os.path.join(texdir, tn + '.png') if tn else None
        rest, rest_mode = [], None
        if blend_rule and mat['values'].get('BlendMode', 0) == 5 and ex['kind'] == gf2glb.KIND_PLAIN:      # the game itself honours blend5 for the grass, water, wave and fire kinds
            # see-through-solid: a room piece's BlendMode 5 material is drawn as its picture is, not as its name says (the rule replaces the glass test). A BLEND
            # primitive writes no depth, so it is decided per triangle: the triangles whose covered area is full stay in the opaque primitive as they were, the
            # others go to a second primitive of the mesh with the same picture and extras, BLEND, or MASK when they are only full or empty. A material with
            # no full triangle is the one primitive, drawn as its triangles are.
            full, how = blend5_split(texpath, [[cols.get(3, [(0, 0)] * (v + 1))[v] for v in (a, b, c)] for a, b, c, cols, nrm in faces],
                                     [[cols.get(7, [(255, 255, 255, 255)] * (v + 1))[v][3] / 255.0 for v in (a, b, c)] for a, b, c, cols, nrm in faces])
            see_through = False
            if how is not None:
                if any(full):
                    rest = [f for f, fl in zip(faces, full) if not fl]
                    faces = [f for f, fl in zip(faces, full) if fl]
                    rest_mode = how
                else:
                    mask, see_through = how == 'mask', how == 'blend'
        mid = g.material(mat['name'], texpath, mask and not see_through, True, None, ex, cutoff, see_through)
        primitives.append(dict(arrays(faces), material=mid))
        if rest:
            # the same picture and extras under the same name (the animation sidecar finds a material by it), as a material of its own
            before = len(g.j['materials'])
            mid2 = g.material(mat['name'] + '\0' + rest_mode, texpath, rest_mode == 'mask', True, None, ex, 0.5, rest_mode == 'blend')
            if len(g.j['materials']) > before:
                g.j['materials'][mid2]['name'] = mat['name']
            primitives.append(dict(arrays(rest), material=mid2))
    return primitives

def piece_of_leaves(m, texdir, leaves, out, v_from_bottom=False):
    """One piece of several parts that move on their own (a door of two leaves): `leaves` = [(name, tris, centre)], each written as a node of
    its own named `name`, standing at `centre` (model units, times S), with its triangles' positions counted from `centre`, so a turn of the node is
    a turn about its joint. The nodes are the file's top nodes, in the order given."""
    g = GLB()
    for name, tris, centre in leaves:
        primitives = _primitives(g, m, texdir, tris, centre, v_from_bottom)
        g.j['meshes'].append(dict(name=name, primitives=primitives))
        g.j['nodes'].append(dict(name=name, mesh=len(g.j['meshes']) - 1, translation=[round(c * S, 6) for c in centre]))
    g.j['scenes'][0]['nodes'] = list(range(len(leaves)))
    for k in ('textures', 'images'):
        if not g.j[k]: del g.j[k]
    g.save(out)

def norms(cols, n):
    out = []
    for v in cols.get(1, [(0, 1, 0)] * n):
        l = math.sqrt(v[0] ** 2 + v[1] ** 2 + v[2] ** 2) or 1
        out.append((v[0] / l, v[1] / l, v[2] / l))
    return out

def leaf_bone(cols, tri):
    """The bone a triangle is bound to: the one most of its three vertices are bound to (a vertex's first bone index, attribute 11); on a tie the
    first corner's. A triangle belongs to one bone, so to one leaf of a door."""
    ids = [int(cols[11][v][0]) for v in tri]
    return max(set(ids), key=lambda b: (ids.count(b), -ids.index(b)))


# flower-beds: the colours FireRed draws its bed with (general metatile 4): the dark and the light petal and the heart
BED_PETAL_DARK, BED_PETAL_LIGHT, BED_HEART = (197, 49, 65), (238, 131, 106), (255, 197, 115)


def bed_colour(r, g, b):
    """A pixel of Let's Go's flower picture in the bed's colours: a leaf stays, a yellow heart takes FireRed's heart, every petal (white, orange, red) a red of
    the bed, the paler the lighter."""
    if g > r + 12 and g > b + 12:
        return r, g, b
    if r > 180 and g > 170 and b < 150:
        return BED_HEART
    k = min(1.0, max(0.0, (0.299 * r + 0.587 * g + 0.114 * b - 110) / 130))
    return tuple(round(a + (c - a) * k) for a, c in zip(BED_PETAL_DARK, BED_PETAL_LIGHT))


def bed_textures(texdir, out, picture='flower01_com.png'):
    """A copy of `texdir` whose flower picture is in the bed's colours (the picture's holes stay holes). The pictures of `texdir` are left as they are."""
    from PIL import Image
    shutil.copytree(texdir, out, dirs_exist_ok=True)
    path = os.path.join(out, picture)
    with Image.open(os.path.join(texdir, picture)) as im:
        im = im.convert('RGBA')
    px = im.load()
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, a = px[x, y]
            px[x, y] = (*bed_colour(r, g, b), a)
    im.save(path)
    return out


def whole_model(d, texdir, out, keep_origin=False, split=False):
    """One model of the kit pack (field/buildmodel.gfpak: the kit's grass, flowers, cut tree and Strength boulder, the door panels, the
    things) as a piece. Every model of that pack counts V from the bottom of its pictures: each of its cut-out materials whose two readings
    differ lands on the picture's opaque part more often read from the bottom (the encounter grass 98% against 62%, two door panels
    100% against 0%), and the boulder's coordinates (V 0.01 to 0.69) cover its picture's carved panels only so (test_kit_v_from_bottom.py)."""
    m = gfbmdl.load(d)
    tris, ys, xs, zs = [], [], [], []
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        nr = norms(cols, n)
        for poly in mesh['polys']:
            if (m['materials'][poly['material']]['shader'] or '') in gf2glb.SKIP_SHADERS:
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                tris.append((poly['material'], (f[t], f[t + 1], f[t + 2]), cols, nr))
        xs += [p[0] for p in cols[0]]; ys += [p[1] for p in cols[0]]; zs += [p[2] for p in cols[0]]
    # keep_origin: the model's own origin stays the piece's (a door model is set by its origin: door_panels); `centre_x`: where its middle stands from it (model units); `bounds`: its box from the origin (model units, [low, high] of x, y, z), `unit`: the file's size of a model unit
    leaves = None
    if split:
        # `split` (a door with its own motion file, door_panels.export_models): one node per bone the triangles are bound to, `leaf<n>` in the order of the
        # bones, standing at that bone's own place and holding its triangles counted from it, so turning the node turns the leaf about its joint
        if not keep_origin:
            raise ValueError('a model is split into leaves only where it keeps its own origin')
        if any(11 not in t[2] for t in tris):
            raise ValueError('the model has no bone index on its vertices (attribute 11): it cannot be split into leaves')
        by = {}
        for t in tris:
            by.setdefault(leaf_bone(t[2], t[1]), []).append(t)
        leaves = [dict(bone=b, name=m['bones'][b]['name'], joint=tuple(m['bones'][b]['trans']), rot=tuple(m['bones'][b]['rot']), triangles=len(by[b])) for b in sorted(by)]
        piece_of_leaves(m, texdir, [('leaf%d' % k, by[l['bone']], l['joint']) for k, l in enumerate(leaves)], out, v_from_bottom=True)
    else:
        piece_from_tris(m, texdir, tris, out, (0, 0, 0) if keep_origin else ((min(xs) + max(xs)) / 2, min(ys), (min(zs) + max(zs)) / 2), v_from_bottom=True)
    if keep_origin:
        return dict(leaves=leaves, size=[round((max(xs) - min(xs)) * S, 2), round((max(ys) - min(ys)) * S, 2), round((max(zs) - min(zs)) * S, 2)], centre_x=(min(xs) + max(xs)) / 2,
                    bounds=[[min(xs), min(ys), min(zs)], [max(xs), max(ys), max(zs)]], unit=S)
    return dict(size=[round((max(xs) - min(xs)) * S, 2), round((max(ys) - min(ys)) * S, 2), round((max(zs) - min(zs)) * S, 2)])

def cut_material(mdl, texdir, out, material, first_along_x=None):
    """Every triangle of one material (or of each of a tuple of materials) in an area model, as a piece standing on y=0 (BL-3047 W1:
    Route 1's signpost, which the area import drops, is placed on FireRed's sign cells instead). With
    `first_along_x`, only the first mesh of that material running along x at least that long (one fence
    section)."""
    names = {material} if isinstance(material, str) else set(material)
    m = gfbmdl.load(mdl)
    tris = []
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        if not any(m['materials'][p['material']]['name'] in names for p in mesh['polys']):
            continue
        n, cols = decode_vertices(mesh)
        if first_along_x is not None:
            xs_, zs_ = [p[0] for p in cols[0]], [p[2] for p in cols[0]]
            if tris or max(xs_) - min(xs_) < first_along_x or max(zs_) - min(zs_) > 50:
                continue
        nr = norms(cols, n)
        for poly in mesh['polys']:
            if m['materials'][poly['material']]['name'] not in names:
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                tris.append((poly['material'], (f[t], f[t + 1], f[t + 2]), cols, nr))
    assert tris, '%s not found' % sorted(names)
    ps = [t[2][0][v] for t in tris for v in t[1]]
    xs, ys, zs = [p[0] for p in ps], [p[1] for p in ps], [p[2] for p in ps]
    piece_from_tris(m, texdir, tris, out, ((min(xs) + max(xs)) / 2, min(ys), (min(zs) + max(zs)) / 2))
    return dict(triangles=len(tris), size=[round((max(xs) - min(xs)) * S, 2), round((max(ys) - min(ys)) * S, 2), round((max(zs) - min(zs)) * S, 2)])

def area_tex(field, work, area):
    """The pictures of a Let's Go area (the BNTX of its <area>.gfpak), exported once into work/tex/<area>."""
    d = os.path.join(work, 'tex', area)
    if not os.path.isdir(d):
        for _, data in gfpak.read(os.path.join(field, area + '.gfpak')):
            if data[:4] == b'BNTX':
                bntx.export(data, d)
    return d

def area_pictures_beside(field, work, texdir):
    """area02's pictures laid beside the kit pack's own in `texdir`, which its pieces reuse."""
    area = area_tex(field, work, 'area02')
    for f in os.listdir(area) if os.path.isdir(area) else []:
        if not os.path.exists(os.path.join(texdir, f)):
            shutil.copy2(os.path.join(area, f), texdir)


def one_tree(mdl, texdir, out, materials, near):
    """Split the clustered tree mesh into single trees by connectivity + proximity, keep the one nearest `near`."""
    m = gfbmdl.load(mdl)
    tris = []
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        names = {m['materials'][p['material']]['name'] for p in mesh['polys']}
        if not names & set(materials):
            continue
        n, cols = decode_vertices(mesh)
        nr = norms(cols, n)
        for poly in mesh['polys']:
            if m['materials'][poly['material']]['name'] not in materials:
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                tris.append((poly['material'], (f[t], f[t + 1], f[t + 2]), cols, nr))
    def xz(tri):
        cols = tri[2]
        a, b, c = tri[1]
        return ((cols[0][a][0] + cols[0][b][0] + cols[0][c][0]) / 3, (cols[0][a][2] + cols[0][b][2] + cols[0][c][2]) / 3)
    # trees are ~2-3 m apart: take every triangle within 130 units (XZ) of the trunk nearest `near`
    canopy = [t for t in tris if 'miki' not in m['materials'][t[0]]['name']]
    # near=None: the first tree of its kind in the model
    seed = canopy[0] if near is None else min(canopy, key=lambda t: math.dist(xz(t), near))
    near_c = [xz(t) for t in canopy if math.dist(xz(t), xz(seed)) < 150]
    bx = sum(p[0] for p in near_c) / len(near_c)
    bz = sum(p[1] for p in near_c) / len(near_c)
    pick = [t for t in tris if math.dist(xz(t), (bx, bz)) < 150]
    ys = [t[2][0][v][1] for t in pick for v in t[1]]
    piece_from_tris(m, texdir, pick, out, (bx, min(ys), bz))
    return dict(triangles=len(pick), height=round((max(ys) - min(ys)) * S, 2))

def build_pieces(files, wanted, texdir, work, kit):
    """{name: entry} of the build pieces `wanted` ({bone: name}) found among `files`; one the file lacks is named."""
    manifest = {}
    for _, d in files:
        if d[:4] != b'\x20\x00\x00\x00':
            continue
        m = gfbmdl.load(d)
        name = m['bones'][0]['name'] if m['bones'] else ''
        if name in wanted:
            dst = os.path.join(kit, wanted[name] + '.glb')
            # flower-beds: the kit's flower stands on FireRed's flower beds alone, so it takes their colours
            pictures = bed_textures(texdir, os.path.join(work, 'tex', 'kit_bed')) if name == 'flower01' else texdir
            manifest[wanted[name]] = dict(path='letsgo/kit/%s.glb' % wanted[name], source='buildmodel/' + name, **whole_model(d, pictures, dst))
    stopped.left_out('kit', wanted.values(), manifest)
    return manifest


def main(romfs, out):
    field = os.path.join(romfs, 'bin', 'archive', 'field')
    work = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'work')
    kit = os.path.join(out, 'kit')
    os.makedirs(kit, exist_ok=True)
    manifest = {}
    # build pieces
    texdir = os.path.join(work, 'tex', 'buildmodel')
    files = gfpak.read(os.path.join(field, 'buildmodel.gfpak'))
    if not os.path.isdir(texdir):
        for _, d in files:
            if d[:4] == b'BNTX': bntx.export(d, texdir)
    # buildmodel pieces reuse area textures too
    area_pictures_beside(field, work, texdir)
    area = area_tex(field, work, 'area02')      # the trees, the sign, the fence and the ground pictures read it
    wanted = {'enc_grass01': 'grass', 'flower01': 'flower', 'flowers03': 'flowers', 'iaigiri_tree01': 'cut_tree', 'kairiki_rock': 'boulder'}
    manifest.update(build_pieces(files, wanted, texdir, work, kit))
    # tree from Pallet's cluster
    tfiles = gfpak.read(os.path.join(field, 'area02', 'town001_00.gfpak'))
    mdl = max(tfiles, key=lambda f: len(f[1]))[1]
    manifest['tree'] = dict(path='letsgo/kit/tree.glb', source='area02/town001_00 tree cluster',
                            **one_tree(mdl, area, os.path.join(kit, 'tree.glb'), {'tree001_newsha1', 'area02_tree2_tree_miki'}, (0, 1500)))
    # Two more of Pallet's tree kinds, so a row of trees is not one tree repeated (LS-14, D-190)
    for name, leaf in (('tree2', 'tree002_newsha'), ('tree3', 'tree006_sha')):
        mats = {leaf, 'area02_tree2_tree_miki'}
        manifest[name] = dict(path='letsgo/kit/%s.glb' % name, source='area02/town001_00 ' + leaf,
                              **one_tree(mdl, area, os.path.join(kit, name + '.glb'), mats, None))
    # Route 1's signpost (LS-6): the wooden post Let's Go stands at its route signs and tips
    rfiles = gfpak.read(os.path.join(field, 'area02', 'road001_00.gfpak'))
    rmdl = max(rfiles, key=lambda f: len(f[1]))[1]
    manifest['signpost'] = dict(path='letsgo/kit/signpost.glb', source='area02/road001_00 bm_signboard01_01',
                                **cut_material(rmdl, area, os.path.join(kit, 'signpost.glb'), 'bm_signboard01_01'))
    # Pallet Town's white fence, one section along x (LS-5): laid along FireRed's fence runs where an area
    # model has none (Route 1)
    manifest['fence'] = dict(path='letsgo/kit/fence.glb', source='area02/town001_00 fence01_01_area02',
                             **cut_material(mdl, area, os.path.join(kit, 'fence.glb'), 'fence01_01_area02', first_along_x=300))
    # stills11-caves-no-exits: a cave the kit draws (no Let's Go model of its own: Lost Cave, Navel Rock, Mt. Ember, Icefall Cave) shows its
    # ways as Let's Go does: its own cave ladder (the one Diglett's Cave's entrance room stands in its hole, r011d01/r011d0102_00, material
    # ladder001_r023d01) on FireRed's ladder cells, and its own cave mouth (the one Route 2 sets in its rock, area03/road002_2_00, materials
    # cavegate01_01_com and cavegate01_02_com) at FireRed's cave doors and arrow-warp ways out (world_fill::kit_cave_ways).
    lfiles = gfpak.read(os.path.join(field, 'r011d01', 'r011d0102_00.gfpak'))
    manifest['ladder'] = dict(path='letsgo/kit/ladder.glb', source='r011d01/r011d0102_00 ladder001_r023d01',
                              **cut_material(max(lfiles, key=lambda f: len(f[1]))[1], area_tex(field, work, 'r011d01'),
                                             os.path.join(kit, 'ladder.glb'), 'ladder001_r023d01'))
    mfiles = gfpak.read(os.path.join(field, 'area03', 'road002_2_00.gfpak'))
    manifest['cave_mouth'] = dict(path='letsgo/kit/cave_mouth.glb', source='area03/road002_2_00 cavegate01_01_com cavegate01_02_com',
                                  **cut_material(max(mfiles, key=lambda f: len(f[1]))[1], area_tex(field, work, 'area03'),
                                                 os.path.join(kit, 'cave_mouth.glb'), ('cavegate01_01_com', 'cavegate01_02_com')))
    # ground textures for tiles
    for name in ('grass01_com', 'soil01_com', 'cliff01_com', 'rock01_com'):
        shutil.copy2(os.path.join(area, name + '.png'), os.path.join(kit, name + '.png'))
        manifest[name] = dict(path='letsgo/kit/%s.png' % name)
    # D-564: the sea's normal map (the ripples every water in the game takes)
    for name in ('sea01_com_n',):
        if os.path.exists(os.path.join(area, name + '.png')):
            shutil.copy2(os.path.join(area, name + '.png'), os.path.join(kit, name + '.png'))
            manifest[name] = dict(path='letsgo/kit/%s.png' % name)
    json.dump(manifest, open(os.path.join(kit, 'kit.json'), 'w'), indent=1)
    print(json.dumps(manifest, indent=1))

if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2])
