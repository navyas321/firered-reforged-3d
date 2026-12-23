"""hill-foot-lime: FireRed's blocked hill cells (outdoor stone and kindless blocked cells, `area_rules.mound_cells`) are one grass mound made by rule, not rows of rock lumps.

Let's Go has no hill under such a place (Safari Zone East: one flat sheet of its ground picture, `greenblend01_com`); the importer filled every blocked cell with a rock
stretched up, which stood as scalloped lime tiers in rows. The rule: a connected group (4 neighbours) of at least HILL_MIN such cells that has a TOP corner (a lattice corner
all four cells round it belong to the group) is a hill. Every TOP corner stands TOP tiles over the ground, every other corner of the group's cells on the ground, and the cells
that touch a TOP corner are drawn as quads between them in the picture of the ground beside the hill (top cells flat, edge cells sloping down to the sheet). The cells so
drawn leave the fill (no rock there) and the cube (`hill` of the height file); a group cell no TOP corner touches (a thin arm) keeps its rock.
Standard library and the importer's own readers (harbour_rules, wet_rules, gf2glb)."""
import glb_stage
import hashlib
import json
import os
import tempfile

import gf2glb
import harbour_rules
import wet_rules

HILL_MIN = 12       # the fewest cells of a hill
TOP = 1.0           # tiles the top stands over the ground
LIFT = 0.004
FILE = '%s_hill.glb'


def grass_hill_cells(fm, cells):
    """The cells FireRed itself draws as a grass hill: its bush metatiles that are not stone. A cell of rock, cliff or boulder (a stone metatile) stays out."""
    stone, bush = set(fm.get('stone_metatiles') or []), set(fm.get('bush_metatiles') or [])
    w = len(fm['tiles'][0])
    return {c for c in cells if (fm['cells'][c[1] * w + c[0]] & 0x3ff) in bush and (fm['cells'][c[1] * w + c[0]] & 0x3ff) not in stone}


def groups(cells):
    """The 4-neighbour groups of `cells`, each a sorted list."""
    cells, out = set(cells), []
    while cells:
        todo, g = [min(cells)], set()
        while todo:
            c = todo.pop()
            if c in g or c not in cells:
                continue
            g.add(c)
            todo += [(c[0] + 1, c[1]), (c[0] - 1, c[1]), (c[0], c[1] + 1), (c[0], c[1] - 1)]
        cells -= g
        out.append(sorted(g))
    return out


def tops_of(group):
    """The lattice corners (named by the cell whose south-east corner they are) all four cells round which are in the group."""
    g = set(group)
    return {(x, z) for (x, z) in g if (x + 1, z) in g and (x, z + 1) in g and (x + 1, z + 1) in g}


def plan(cells):
    """-> (the cells drawn as the mound, the TOP corners): over the groups of at least HILL_MIN cells that have a TOP corner, the group's cells that touch one."""
    drawn, tops = set(), set()
    for g in groups(cells):
        t = tops_of(g)
        if len(g) < HILL_MIN or not t:
            continue
        tops |= t
        for (x, z) in g:
            if t & {(x, z), (x - 1, z), (x, z - 1), (x - 1, z - 1)}:
                drawn.add((x, z))
    return drawn, tops


def quads(drawn, tops, ground):
    """[four (x, y, z) corners] for each drawn cell, in the order (-,-), (+,-), (+,+), (-,+); `ground(x, z)` is the height of the ground at a point."""
    out = []
    for (cx, cz) in sorted(drawn):
        four = []
        for dx, dz in ((-1, -1), (0, -1), (0, 0), (-1, 0)):
            top = (cx + dx, cz + dz) in tops
            x, z = cx + dx + 0.5, cz + dz + 0.5
            four.append((x, ground(x, z) + (TOP if top else 0.0) + LIFT, z))
        out.append(four)
    return out


def write(path, quad_list, material, rate, png):
    """`<map>_hill.glb`: the quads in one material. Returns the manifest info."""
    g = gf2glb.GLB()
    mi = g.material(material, png, False, True)
    pos, uvs, nrm, idx = [], [], [], []
    for four in quad_list:
        base = len(pos)
        a, b, c = four[0], four[1], four[3]
        ux, uy, uz = b[0] - a[0], b[1] - a[1], b[2] - a[2]
        vx, vy, vz = c[0] - a[0], c[1] - a[1], c[2] - a[2]
        n = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx)
        n = (0.0, 1.0, 0.0) if abs(n[1]) < 1e-9 else tuple(k / (n[0] ** 2 + n[1] ** 2 + n[2] ** 2) ** 0.5 * (1 if n[1] > 0 else -1) for k in n)
        for x, y, z in four:
            pos.append((x, y, z))
            uvs.append((rate[0] * x + rate[1] * z, rate[2] * x + rate[3] * z))
            nrm.append(n)
        idx += [base, base + 2, base + 1, base, base + 3, base + 2]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc(nrm, 'VEC3'), TEXCOORD_0=g.acc(uvs, 'VEC2')),
                indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='hill_mound', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(path)
    return dict(meshes=1, materials=len(g.j['materials']), images=len(g.j.get('images', [])), skipped=[])


def apply(out, mid, fm, log=print, maps=None):
    """The step on one map of `out`: `<map>_hill.glb` and its scenery.json entry (wet_rules.MANIFEST) for the cells the height file's `hill` names. True when written."""
    hpath = os.path.join(out, mid + '_height.json')
    if not os.path.exists(hpath):
        return False
    heights = json.load(open(hpath, encoding='utf-8'))
    drawn = {tuple(c) for c in heights.get('hill', [])}
    if not drawn:
        return False
    mpath = os.path.join(out, wet_rules.MANIFEST)
    manifest = json.load(open(mpath, encoding='utf-8'))
    entry = manifest[mid]
    if any(os.path.basename(e['path']) == FILE % mid for e in entry['scenes']):
        return False
    tops = tops_of(drawn)
    res, grid = heights['res'], heights['grid']
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    files = [os.path.join(out, os.path.basename(e['path'])) for e in entry['scenes']]
    layers, rates = harbour_rules.classes(files, w, h, res)
    look = {}
    for (x, z) in drawn:
        for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            n = (x + dx, z + dz)
            if n in drawn or not (0 <= n[0] < w and 0 <= n[1] < h):
                continue
            for j, i in wet_rules._cell_samples(n[0], n[1], res):
                top = wet_rules._top(layers, j, i)
                if top and top[1] == 'land' and top[2] in rates and wet_rules._kind(rates[top[2]][1], top[2]) == gf2glb.KIND_GROUND:
                    look[top[2]] = look.get(top[2], 0) + 1
    if not look:
        log('%s: hill mound: no ground picture beside the hill: left to the rocks' % mid)
        return False
    material = max(sorted(look), key=look.get)
    rate, src = rates[material]
    png = holder = None
    j, b, start = harbour_rules._read(src)
    m = next((m for m in j['materials'] if m.get('name') == material), None)
    tex = m and m['pbrMetallicRoughness'].get('baseColorTexture')
    if tex is not None:
        image = j['images'][j['textures'][tex['index']]['source']]
        view = j['bufferViews'][image['bufferView']]
        holder = tempfile.TemporaryDirectory()      # the loose picture goes with the step
        png = os.path.join(holder.name, 'hill.png')
        open(png, 'wb').write(b[start + view.get('byteOffset', 0):start + view.get('byteOffset', 0) + view['byteLength']])
    import terrain
    dst = os.path.join(out, FILE % mid)
    info = write(dst, quads(drawn, tops, lambda x, z: terrain.sample(res, grid, x, z)), material, rate, png)
    if holder:
        holder.cleanup()
    entry['scenes'].append(dict(path='letsgo/%s' % (FILE % mid), source='the hill mound: a grass mound over FireRed\'s blocked hill cells, in the ground picture beside it',
                                sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info))
    with open(mpath + '.part', 'w', encoding='utf-8') as fh:
        json.dump(manifest, fh, indent=1)
    glb_stage.again(os.replace, mpath + '.part', mpath)
    log('%s: hill mound: %d cell(s) in %s (%s)' % (mid, len(drawn), FILE % mid, material))
    return True
