"""Let's Go field .gfbmdl -> self-contained .glb (static scenery).

usage: gf2glb.py model.gfbmdl texdir out.glb [--sky] [--flipv]
Bones become nodes (Euler XYZ), meshes sit on their group's bone node.
Multi-texture field shaders are approximated with one base texture per
triangle (ground: vertex-colour split grass/soil; cliff: normal split).
"""
import step_clock
import array
import hashlib
import itertools
import sys, os, json, struct, math, io
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bntx
import gfbmdl
import mips
import scenery_kinds
import tree_crowns

FS = {0: ('f', 4), 1: ('e', 2), 3: ('B', 1), 5: ('h', 2), 8: ('B', 1)}
BASE_SAMPLERS = ['Texture01', 'TextureMap01', 'Rock_tex', 'GrassTex01', 'GroundTex01', 'CliffTex01', 'Ground00Tex01']
SKIP_SHADERS = {'FieldShadowOnlyShader'}

def quat_xyz(rx, ry, rz):
    cx, sx = math.cos(rx / 2), math.sin(rx / 2)
    cy, sy = math.cos(ry / 2), math.sin(ry / 2)
    cz, sz = math.cos(rz / 2), math.sin(rz / 2)
    # q = qz * qy * qx  (apply X, then Y, then Z)
    w = cz * cy * cx + sz * sy * sx
    x = cz * cy * sx - sz * sy * cx
    y = cz * sy * cx + sz * cy * sx
    z = sz * cy * cx - cz * sy * sx
    return [x, y, z, w]

_FILES, _MODELS, _DECODED, _COMPS, _CANOPY = {}, {}, {}, {}, {}   # S-9: a run reads each picture, model, mesh and part list once


_PICTURES = {}      # path -> the KTX2 bytes `mips.picture` made of it, once per map: every fill thing of a map is a convert of its own
                    # and wrote the same pictures again (Viridian City: 418 encodes, 22 s of 266 s)


def picture(path, name):
    """mips.picture of the file at `path`, made once (the file's bytes are read once by `read_file`, so the picture is the same each time)."""
    if path not in _PICTURES:
        _PICTURES[path] = mips.picture(read_file(path), name)
    return _PICTURES[path]


def read_file(path):
    """A file's bytes, read once in a run (a texture is written into every scene that uses it)."""
    if path not in _FILES:
        _FILES[path] = open(path, 'rb').read()
    return _FILES[path]


_FITTED = {}
def fold_line(glb, group, k):
    """C39c: the import log's line for a mesh group whose card fragments of one part were given one seat (scenery_kinds.FOLDED): the maps that print it are the ones the fix changes."""
    return f'{glb}, group {group}: C39c: {k} card fragment(s) of one part take one seat'

FOLD_LINES = []      # C39c: fold_line of each group of the last converts, for the import's log (import_letsgo_field writes and empties it)
SEATED = [0]      # C39b: the parts the last convert set down by seat_moves_only (`stand`), for the import's log; no file holds it


def load_model(mdl_path):
    """gfbmdl.load of a model file, once per content (a model is converted again for every building and fill it gives)."""
    if mdl_path in _FITTED:      # R17: a model fitted to a lane map is kept here under its own file's name
        return _FITTED[mdl_path]
    d = open(mdl_path, 'rb').read()
    key = hashlib.sha1(d).hexdigest()    # the bytes' own digest: two models cannot share a key
    if key not in _MODELS:
        _MODELS[key] = gfbmdl.load(d)
        prefetch_owners(_MODELS[key])
    return _MODELS[key]


_OWNERS = {}
_WHOLE = []      # [(mesh, tris, slim)] of the ONE mesh `whole_standing` last answered for (never more than one mesh's triangles at a time)


def whole_standing(m, mesh):
    """(tris, slim) of a mesh as the file has it: `tris` = standing_tris with nothing left out (keep every triangle, no `leave_out`), `slim` = each
    triangle's first three fields (Let's Go material, shader, corners), what tree_crowns and scenery_kinds.standing_pieces take. The three callers
    (crown_owners, tree_ids, convert's `tris0`) asked for the same list three times; it is made once and kept for the one mesh that was asked last
    (cleared with the other caches, `clear_caches`), so the triangles of a map's meshes are never all held at once."""
    if not _WHOLE or _WHOLE[0][0] is not mesh:
        tris = standing_tris(m, mesh, lambda pi, t: True)
        _WHOLE[:] = [(mesh, tris, [x[:3] for x in tris])]
    return _WHOLE[0][1], _WHOLE[0][2]


def narrowed_standing(m, mesh, gone0, leave_out=None):
    """(tris, slim) = what `standing_tris(m, mesh, keep, leave_out)` gives with keep = "the triangle's first corner is not in `gone0`" (the parts taken away),
    and `slim` its first three fields: made from the whole list (`whole_standing`) so a mesh's triangles are listed once. The same triangles in the same
    order: a triangle's first corner IS `faces[t]`, and `leave_out` is asked of its polygon's material, as standing_tris asks it of each polygon."""
    whole, slim = whole_standing(m, mesh)
    if not gone0 and not leave_out:
        return whole, slim
    tris = [x for x in whole if x[2][0] not in gone0 and not (leave_out and leave_out(m['materials'][mesh['polys'][x[3][0]]['material']]))]
    return tris, [x[:3] for x in tris]


def close_roof_panes(m, mesh, pos, cols=None):
    """A house's roof window is Let's Go's own (FireRed's houses have none): its pane is the wall window's picture laid on the roof slope, and nothing is
    lit behind it, so the glass drew black (a hole in the roof: Four Island, Two Island, Viridian, Route 25). In a mesh that holds a `window` material and a
    `rooftile` one, every window triangle that lies on a slope (its normal more up or down than level, 0.5) is given to the roof's own tile. The mesh is changed in place; a second call
    finds no window triangle on a slope left. With `cols` (the mesh's decoded columns) the pane's vertices also take the roof's own mapping: their first picture's
    coordinates come from the plane of the nearest roof triangle, so a tile on the pane is the size of a tile on the roof (not the window's whole picture)."""
    names = [m['materials'][p['material']]['name'] or '' for p in mesh['polys']]
    win = [i for i, n in enumerate(names) if n.startswith('window')]
    roof = [i for i, n in enumerate(names) if n.startswith('rooftile')]
    if not win or not roof:
        return 0
    moved = []
    for i in win:
        faces = list(mesh['polys'][i]['faces'])
        keep = []
        for k in range(0, len(faces) - 2, 3):
            a, b, c = (pos[v] for v in faces[k:k + 3])
            u, w = [b[j] - a[j] for j in range(3)], [c[j] - a[j] for j in range(3)]
            ny, nl = u[2] * w[0] - u[0] * w[2], sum(x * x for x in (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])) ** 0.5
            if nl > 1e-9 and abs(ny) / nl > 0.5:
                moved += faces[k:k + 3]
            else:
                keep += faces[k:k + 3]
        if len(keep) != len(faces):
            mesh['polys'][i]['faces'] = keep
    if moved:
        roof_faces = list(mesh['polys'][roof[0]]['faces'])
        if cols is not None and tree_crowns.UV0 in cols and roof_faces:
            _roof_mapping(cols[tree_crowns.UV0], pos, roof_faces, moved)
        mesh['polys'][roof[0]]['faces'] = roof_faces + moved
    return len(moved) // 3


def _roof_mapping(uv, pos, roof_faces, pane):
    """The pane's vertices get the first-picture coordinates the plane of the nearest roof triangle gives them (the affine map of that triangle, its corners'
    places to its corners' coordinates), so the roof's tile is as large on the pane as it is on the roof."""
    pane_v = sorted(set(pane))
    cx = [sum(pos[v][j] for v in pane_v) / len(pane_v) for j in range(3)]
    best, best_d = None, None
    for k in range(0, len(roof_faces) - 2, 3):
        tri = roof_faces[k:k + 3]
        c = [sum(pos[v][j] for v in tri) / 3 for j in range(3)]
        d = sum((c[j] - cx[j]) ** 2 for j in range(3))
        a, b, cc = (pos[v] for v in tri)
        e1, e2 = [b[j] - a[j] for j in range(3)], [cc[j] - a[j] for j in range(3)]
        area2 = sum(x * x for x in (e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]))
        if area2 > 1e-12 and (best_d is None or d < best_d):
            best, best_d = tri, d
    if best is None:
        return
    a, b, cc = (pos[v] for v in best)
    e1, e2 = [b[j] - a[j] for j in range(3)], [cc[j] - a[j] for j in range(3)]
    g11, g12, g22 = sum(x * x for x in e1), sum(x * y for x, y in zip(e1, e2)), sum(x * x for x in e2)
    det = g11 * g22 - g12 * g12
    ua, ub, uc = (uv[v] for v in best)
    for v in pane_v:
        r = [pos[v][j] - a[j] for j in range(3)]
        r1, r2 = sum(x * y for x, y in zip(r, e1)), sum(x * y for x, y in zip(r, e2))
        s_, t_ = (r1 * g22 - r2 * g12) / det, (r2 * g11 - r1 * g12) / det
        uv[v] = tuple(ua[i] + s_ * (ub[i] - ua[i]) + t_ * (uc[i] - ua[i]) for i in range(len(ua)))


def clear_caches():
    """Every cache of this module, emptied (import_letsgo_field.reset_process_state, after each map): a model dropped must not be held by a cache keyed
    by id() (`_OWNERS` held every mesh of the map, with its owners, until the process ended)."""
    for cache in (_FILES, _MODELS, _DECODED, _COMPS, _CANOPY, _OWNERS, _PICTURES, _PENDING, _SOURCES, _KEPT):
        cache.clear()
    _WHOLE.clear()
    stop_prefetch()


def owners_name(slim, cols):
    """A name for everything tree_crowns.owners reads of a mesh: its standing triangles (material, shader, corners, in order), the columns of
    its vertices the search reads (place, uv0, uv1, colour) number for number, and the search's own code and table (tree_crowns.py,
    scenery_kinds.py and the kinds table it reads, letsgo_kinds.json). Two meshes with one name have the same owners; a change to any of it
    is another name."""
    import numpy as np
    h = hashlib.blake2b(digest_size=20)
    for path in (tree_crowns.__file__, scenery_kinds.__file__, scenery_kinds.TABLE):
        with open(path, 'rb') as f:
            h.update(hashlib.blake2b(f.read().replace(b'\r\n', b'\n'), digest_size=20).digest())
    runs = []
    for name, shader, _ in slim:
        if runs and runs[-1][0] == name and runs[-1][1] == shader:
            runs[-1][2] += 1
        else:
            runs.append([name, shader, 1])
    h.update(json.dumps(runs).encode('utf-8'))
    h.update(np.asarray([t for _, _, t in slim], dtype='<i8').tobytes())
    for typ in (0, tree_crowns.UV0, tree_crowns.UV1, tree_crowns.COLOUR):
        if typ in cols:
            a = np.asarray(cols[typ], dtype='<f8')
            h.update(('%d:%s;' % (typ, a.shape)).encode('ascii'))
            h.update(a.tobytes())
    return h.hexdigest()


def kept_owners(slim, cols, where=''):
    """tree_crowns.owners(slim, cols), read from the work folder when a mesh of this name (`owners_name`) was searched before, else searched and
    kept there. A field import reads the same forest meshes for map after map (an area's other models, for the fills; each map is a process of
    its own in Setup), and the search was more than half of a map's time (Viridian City: 414 of 850 seconds, 123 meshes). What stops the search
    (TreeCrownError) is never kept. FR3D_CROWN_OWNERS names the folder, one for every process of an import (import_letsgo_field.main sets it
    beside its work folder; each map's process has a work folder of its own); without it the search is not kept."""
    kept = os.environ.get('FR3D_CROWN_OWNERS')
    try:
        name = owners_name(slim, cols) if kept else None
    except Exception:
        name = None      # a mesh the name cannot be made for is searched, never stops the import (the keeping is only a saving)
    if not name:
        return tree_crowns.owners(slim, cols, where)
    path = os.path.join(kept, name + '.json')
    try:
        with open(path, encoding='ascii') as f:
            pairs = json.load(f)
        return {int(v): int(t) for v, t in pairs}
    except (OSError, ValueError, TypeError):
        pass      # not kept yet, or a file another process is still writing: searched here
    owner = tree_crowns.owners(slim, cols, where)
    _keep(path, owner)
    return owner


def _keep(path, owner):
    """The owners of a searched mesh written to `path` (kept_owners' file), whole or not at all."""
    try:
        os.makedirs(os.path.dirname(path), exist_ok=True)
        tmp = '%s.%d.tmp' % (path, os.getpid())
        with open(tmp, 'w', encoding='ascii') as f:
            json.dump([(int(v), int(t)) for v, t in owner.items()], f)      # in the search's own order: a reader that walks the owners walks them as it did
        os.replace(tmp, path)
    except OSError:
        pass      # a folder that cannot be written keeps nothing; the owners are the same


# The crown search of a model's meshes, started in helper processes as soon as the model is read (prefetch_owners), while this process goes on
# converting: each helper keeps what it finds in the kept-owners folder, and `crown_owners`, when it comes to a mesh, waits for that mesh's
# search and then reads the file as `kept_owners` reads any kept mesh. The search was one process's work, one mesh after another (Viridian City:
# 414 s of a cold map, 123 meshes), while Setup runs only two or three maps at once (each needs gigabytes) on a PC with many more cores.
# FR3D_CROWN_WORKERS: how many helpers each map's process has (import_letsgo_field.main sets it); 0 or unset: none, the search is done here.
# A worker of a pool has none either (_prefetch_pool).
_PENDING = {}      # id(mesh) -> the future of the search a helper was given for that mesh. The mesh itself is NOT held (a record the import lightens
                   # lets go of its model): a later mesh given the same id only waits for a search that ends, then reads its own name or searches.
_POOL = []         # [the helpers' pool, or None when it could not be made], made on first use, stopped after each map (clear_caches)


def _search_and_keep(materials, mesh, kept):
    """In a helper: tree_crowns.owners of one mesh, kept under its name in `kept` exactly as kept_owners keeps it. It never raises: a mesh the
    search stops on is not kept, and the import's own process searches it when it asks (and stops there, as it did)."""
    try:
        slim = [x[:3] for x in standing_tris({'materials': materials}, mesh, lambda pi, t: True)]
        if not slim:
            return False
        cols = decode_vertices(mesh)[1]
        path = os.path.join(kept, owners_name(slim, cols) + '.json')
        if os.path.exists(path):
            return True
        _keep(path, tree_crowns.owners(slim, cols))
        return True
    except Exception:
        return False


def _prefetch_pool():
    if not _POOL:
        try:
            n = int(os.environ.get('FR3D_CROWN_WORKERS') or 0)
        except ValueError:
            n = 0
        import concurrent.futures, multiprocessing
        made = None
        # Never in a process that is itself a pool's worker (par.run_ordered: the door table, the released maps' tree cut): a worker process waits
        # at its end for every process it started, and helpers wait for work until they are told to stop, so the import stood still for ever (12-21).
        if n > 0 and os.environ.get('FR3D_CROWN_OWNERS') and multiprocessing.parent_process() is None:
            try:
                made = concurrent.futures.ProcessPoolExecutor(max_workers=n, mp_context=multiprocessing.get_context('spawn'))
            except Exception:
                made = None
        _POOL.append(made)
    return _POOL[0]


def prefetch_owners(m):
    """Every mesh of the model `m` that has standing triangles (trees, hedges, rocks) given to a helper to search (see _PENDING). Nothing when
    there are no helpers. The meshes a map never asks for are searched for nothing: the helpers are stopped with the map (stop_prefetch)."""
    pool = _prefetch_pool()
    if pool is None:
        return
    kept = os.environ.get('FR3D_CROWN_OWNERS')
    materials = [{'name': mt['name'], 'shader': mt['shader']} for mt in m['materials']]
    standing = [(mt['shader'] or '') not in SKIP_SHADERS and scenery_kinds.standing_piece(mt['name'] or '') is not None for mt in materials]
    for mesh in m['meshes']:
        if id(mesh) in _PENDING or not any(standing[poly['material']] for poly in mesh['polys']):
            continue
        light = {k: mesh[k] for k in ('attrs', 'data', 'polys') if k in mesh}      # the file's own places, as crown_owners reads them (own_columns): never a lane fit's `_pos`
        try:
            _PENDING[id(mesh)] = pool.submit(_search_and_keep, materials, light, kept)
        except Exception:
            return      # a pool that cannot take work: the rest are searched here, when asked


def stop_prefetch():
    """The helpers stopped, what they are searching dropped (a map's end: nothing of it is waited for)."""
    _PENDING.clear()
    while _POOL:
        pool = _POOL.pop()
        if pool is None:
            continue
        procs = list((getattr(pool, '_processes', None) or {}).values())
        try:
            pool.shutdown(wait=False, cancel_futures=True)
        except Exception:
            pass
        for proc in procs:
            try:
                proc.terminate()
            except Exception:
                pass


def _columns(mesh):
    """A mesh's decoded columns, from `decoded`'s cache when convert has them there, else decoded here and NOT kept: the tree code reads every
    mesh of every model of an area (an area's twelve other models, for its fills), and keeping each one's columns held 1.2 GB at a map's end
    (Viridian City, 322 meshes, 12-14) and drove the map's peak from 2.1 to 4.0 GB."""
    got = _DECODED.get(id(mesh))
    cols = got[2] if got is not None and got[0] is mesh else decode_vertices(mesh)[1]
    if '_pos' in mesh:      # the file's own vertex places, never a lane fit's (own_columns)
        cols = dict(cols)
        cols[0] = decode_column({k: v for k, v in mesh.items() if k != '_pos'}, 0)[1]
    return cols


def crown_owners(m, mesh, where='', cols=None):
    """tree_crowns.owners of a mesh, from the file's own triangles and places (nothing cut, moved or left out), once per mesh object, and
    once per work folder for a mesh of the same triangles and vertices (`kept_owners`). `cols`: the mesh's columns when the caller has them."""
    if id(mesh) not in _OWNERS:
        pending = _PENDING.pop(id(mesh), None)
        if pending is not None:
            try:
                pending.result()      # its helper's search ended (kept, or not: then it is searched here)
            except Exception:
                pass
        slim = whole_standing(m, mesh)[1]
        _OWNERS[id(mesh)] = (mesh, kept_owners(slim, cols if cols is not None else _columns(mesh), where) if slim else {})
    return _OWNERS[id(mesh)][1]


def own_columns(mesh):
    """The mesh's decoded columns with the vertex places of the FILE: a model fitted to a lane (R17, lane_fit's `_pos`) is searched for its
    trees where Let's Go put them, not where the lane fit moved them. The fit moves vertices apart that the copies of a tree share, so the
    search could not tell its trees apart (Route 17, road017_00 mesh 5: TreeCrownAmbiguous stopped the 0.20.2 Setup candidate)."""
    return _columns(mesh)


def tree_ids(m, mesh, where=''):
    """tree_crowns.trees of a mesh: {vertex: the least vertex of its tree's trunk} for the trunk and crown vertices of a batched tree mesh,
    from the file's own triangles and places (crown_owners); {} for any other mesh. The columns are decoded once here and not kept."""
    slim = whole_standing(m, mesh)[1]
    if not slim:
        return {}
    cols = _columns(mesh)
    return tree_crowns.trees(slim, cols, crown_owners(m, mesh, where, cols))


_SOURCES = {}      # (id(mesh), texdir, soil_channel, crowns) -> what a kept sub-mesh takes from its whole mesh (`_whole_tables`)
_KEPT = {}         # (the same, the parts taken away) -> the sub-mesh of the kept parts (`kept_submesh`)


def _whole_tables(m, mesh, cols, texdir, soil_channel, crowns, where):
    """The per-vertex tables that a mesh's parts share, made once from the WHOLE mesh: the roof panes closed, the lawn islands repainted, the doorway
    mask and the crown owners all read neighbours, so a sub-mesh of a few parts takes them from here and never makes its own."""
    key = (id(mesh), texdir, soil_channel, crowns)
    got = _SOURCES.get(key)
    if got is None or got['mesh'] is not mesh:
        pos = [tuple(v[:3]) for v in cols[0]]
        close_roof_panes(m, mesh, pos, cols)
        painted = cols.get(7)
        if painted is not None:
            shader_of = lambda poly: m['materials'][poly['material']]['shader'] or ''
            ground_i = sorted({i for poly in mesh['polys'] if shader_of(poly).startswith('FieldGroundShader') for i in poly['faces']})
            tuft_i = sorted({i for poly in mesh['polys'] if shader_of(poly).startswith(('FieldGrassShader', 'FieldEncGrassShader')) for i in poly['faces']})
            got_paint, islands = lawn_islands([(c[0], c[2]) for c in cols[0]], painted, ground_i, tuft_i, soil_channel)
            if islands:
                painted = got_paint
        got = _SOURCES[key] = dict(
            mesh=mesh, painted=painted, mask=light_mask(m, mesh, cols, texdir),
            owner=crown_owners(m, mesh, where) if crowns else {},
            tree=sorted({i for poly in mesh['polys'] if (m['materials'][poly['material']]['shader'] or '').startswith('FieldTreeShader') for i in poly['faces']}),
            part={v: comp for comp in mesh_parts(mesh, len(pos)) for v in comp}, cells={})
    return got


def kept_submesh(m, mesh, cols, gi, skip_parts, texdir, soil_channel, crowns, where):
    """setup-speed: (the sub-mesh of the parts of group `gi` that `skip_parts` keeps, its columns, its whole mesh's tables, its vertices' numbers in the
    whole mesh, its doorway mask), once for each source and kept set: a thing of a few vertices was walked and written with its whole model's tens of
    thousands. The vertices keep their order; a crown's trunk stays with it."""
    whole = _whole_tables(m, mesh, cols, texdir, soil_channel, crowns, where)
    away = frozenset(low for g, low in skip_parts if g == gi)
    key = (id(mesh), texdir, soil_channel, crowns, away)
    got = _KEPT.get(key)
    if got is None or got[0] is not whole:
        gone = {v for v, comp in whole['part'].items() if comp[0] in away}
        polys = [dict(p, faces=[v for t in range(0, len(p['faces']) - 2, 3) if p['faces'][t] not in gone for v in p['faces'][t:t + 3]]) for p in mesh['polys']]
        used = {v for p in polys for v in p['faces']}
        used |= {whole['owner'][v] for v in used if v in whole['owner']}
        keep = sorted(used)
        new = {old: i for i, old in enumerate(keep)}
        for p in polys:
            p['faces'] = [new[v] for v in p['faces']]
        sub = dict(mesh, polys=polys)
        sub_cols = {k: [c[v] for v in keep] for k, c in cols.items()}
        if 7 in cols:
            sub_cols[7] = [whole['painted'][v] for v in keep]
        mask = {new[v]: f for v, f in whole['mask'].items() if v in new}
        if whole['mask'] and not mask:
            mask = {-1: 1.0}      # the whole mesh has a mask, so the kept one carries colours too (all 1.0)
        _DECODED[id(sub)] = (sub, len(keep), sub_cols)
        _OWNERS[id(sub)] = (sub, {new[v]: new[t] for v, t in whole['owner'].items() if v in new and t in new})
        got = _KEPT[key] = (whole, sub, sub_cols, keep, mask)
    return got[1], got[2], got[0], got[3], got[4]


def kept_canopy_normals(pos, nrm, tree_v, whole, keep, cols, lift, stand):
    """S-9's canopy normals of a kept sub-mesh, number for number as the whole mesh gave them: a canopy's centre is the mean of the tree vertices round
    it, the parts taken away included (each moved by `lift` under its part's middle, as it was). Only the cells round the kept ones are read."""
    radius = 150.0
    exact = (lambda p: (f32(p[0]), f32(p[1]), f32(p[2]))) if stand is not None else (lambda p: tuple(p[:3]))
    cells = whole['cells'].get(stand is not None)
    if cells is None:
        cells = whole['cells'][stand is not None] = {}
        for v in whole['tree']:
            p = exact(cols[0][v])
            cells.setdefault((int(p[0] // radius), int(p[2] // radius)), []).append((v, p))
    mine = set(keep[i] for i in tree_v)
    near = set()
    for i in tree_v:
        kx, kz = int(pos[i][0] // radius), int(pos[i][2] // radius)
        near.update((kx + dx, kz + dz) for dx in (-1, 0, 1) for dz in (-1, 0, 1))
    places = {keep[i]: pos[i] for i in tree_v}
    normals = {keep[i]: nrm[i] for i in tree_v}
    moved = {}
    for cell in near:
        for v, p in cells.get(cell, ()):
            if v in mine:
                continue
            if lift is not None:
                comp = whole['part'][v]
                dy = moved.get(comp[0])
                if dy is None:
                    sx = sz = 0.0
                    for u in comp:
                        q = exact(cols[0][u])
                        sx += q[0]
                        sz += q[2]
                    dy = moved[comp[0]] = lift(sx / len(comp), sz / len(comp))
                p = (p[0], p[1] + dy, p[2])
            places[v] = p
            normals[v] = (0.0, 1.0, 0.0)
    bent = canopy_normals(places, normals, places)
    out = list(nrm)
    for i in tree_v:
        out[i] = bent[keep[i]]
    return out


def owner_runs(owner):
    """A mesh's crown owners as the GLB keeps them (mesh extras `lg_crowns`): [[first vertex, count, trunk vertex]], runs of consecutive
    crown vertices with one owner trunk."""
    runs = []
    for v in sorted(owner):
        if runs and runs[-1][0] + runs[-1][1] == v and runs[-1][2] == owner[v]:
            runs[-1][1] += 1
        else:
            runs.append([v, 1, owner[v]])
    return runs


def decoded(mesh):
    """decode_vertices(mesh), once per mesh object of a loaded model (read-only to every caller in convert)."""
    got = _DECODED.get(id(mesh))
    if got is None or got[0] is not mesh:
        got = (mesh,) + decode_vertices(mesh)
        _DECODED[id(mesh)] = got
    return got[1], got[2]


def mesh_parts(mesh, n):
    """components(n, the mesh's faces), once per mesh object."""
    got = _COMPS.get(id(mesh))
    if got is None or got[0] is not mesh:
        got = (mesh, components(n, [p['faces'] for p in mesh['polys']]))
        _COMPS[id(mesh)] = got
    return got[1]


def decode_vertices(mesh):
    attrs = mesh['attrs']
    stride = sum(FS[a['fmt']][1] * a['count'] for a in attrs)
    data = mesh['data']
    n = len(data) // stride
    # Every vertex is one struct (the attributes follow each other, no padding): one pass over the data, then each attribute's columns.
    rows = list(struct.iter_unpack('<' + ''.join(FS[a['fmt']][0] * a['count'] for a in attrs), memoryview(data)[:n * stride]))
    cols = {}
    at = 0
    for a in attrs:
        end = at + a['count']
        if a['type'] not in cols:
            cols[a['type']] = [r[at:end] for r in rows]
        at = end
    if '_pos' in mesh:      # R17: a model fitted to a lane (lane_fit) carries its moved positions
        cols[0] = mesh['_pos']
    return n, cols

def decode_column(mesh, kind):
    """(n, cols[kind] of decode_vertices(mesh)): the same tuples of the attribute `kind`, read alone. The other attributes of each
    vertex are skipped in the struct (pad bytes), never made into numbers: a mesh's whole decode held every attribute of every
    vertex at once. ValueError when the mesh has no such attribute."""
    attrs = mesh['attrs']
    stride = sum(FS[a['fmt']][1] * a['count'] for a in attrs)
    data = mesh['data']
    n = len(data) // stride
    if '_pos' in mesh:      # R17: a model fitted to a lane (lane_fit) carries its moved positions
        return n, mesh['_pos']
    fmt, found = '<', False
    for a in attrs:
        ch, size = FS[a['fmt']]
        if a['type'] == kind and not found:
            fmt += ch * a['count']
            found = True
        else:
            fmt += 'x' * (size * a['count'])
    if not found:
        raise ValueError('the mesh has no attribute of type %d' % kind)
    return n, list(struct.iter_unpack(fmt, memoryview(data)[:n * stride]))


def decode_positions(mesh):
    """(n, cols[0] of decode_vertices(mesh)): the positions read alone (decode_column)."""
    return decode_column(mesh, 0)


def tex_name(m, mat, sampler):
    for s, i in mat['maps']:
        if s == sampler and 0 <= i < len(m['textures']):
            return m['textures'][i]
    return None

def building_groups(bones, groups, meshes, materials):
    """BUG-16feee5f: the groups that belong to a building: every group of an object (the node right under an `..._obj` node) any of whose meshes wears a
    building's material. The ground cut leaves them alone, whatever their other materials are called (the Tower's treads are block01, which counts as ground)."""
    def object_of(i):
        seen = set()
        while 0 <= i < len(bones) and i not in seen:
            seen.add(i)
            parent = bones[i]['parent']
            if 0 <= parent < len(bones) and bones[parent]['name'].endswith('_obj'):
                return i
            i = parent
        return None
    of = [object_of(g['bone']) for g in groups]
    built = {of[k] for k, g in enumerate(groups)
             if of[k] is not None and any(scenery_kinds.kind(materials[p['material']]['name'] or '') == 'building' for p in meshes[g['mesh']]['polys'])}
    return {k for k in range(len(groups)) if of[k] in built}


class GLB:
    """A .glb being made. Its binary chunk is kept as the list of its pieces (each view's bytes and the zero bytes that pad the next
    view to 4), never joined into one buffer: a piece is held once, as it was given or packed, and save writes the pieces one after
    another into the file (a big scene's buffer was held three times over: grown in place, then copied twice into the file's bytes)."""
    def __init__(self):
        self.pieces, self.size = [], 0
        self.j = dict(asset=dict(version='2.0', generator='FireRedRemaster gf2glb'), scene=0, scenes=[dict(nodes=[])],
                      nodes=[], meshes=[], materials=[], textures=[], images=[], samplers=[dict(wrapS=10497, wrapT=10497, magFilter=9729, minFilter=9987)],
                      accessors=[], bufferViews=[], buffers=[])
        self.img_index, self.mat_index = {}, {}
    def _pad(self):
        if self.size % 4:
            k = 4 - self.size % 4
            self.pieces.append(bytes(k))
            self.size += k
    def view(self, b, target=None):
        """A buffer view of `b` (any object with the buffer interface: bytes, an array). `b` is held as it is, so it is never changed
        after: a bytearray is copied once."""
        self._pad()
        if isinstance(b, bytearray):
            b = bytes(b)
        n = memoryview(b).nbytes
        v = dict(buffer=0, byteOffset=self.size, byteLength=n)
        if target: v['target'] = target
        self.pieces.append(b)
        self.size += n
        self.j['bufferViews'].append(v)
        return len(self.j['bufferViews']) - 1
    def acc(self, vals, kind, comp=5126, target=34962, minmax=False):
        """An accessor of `vals` (a list of numbers, or of tuples of `kind`'s width), packed straight into a typed array: 4 bytes
        a value, with no list of the values or tuple of call arguments made on the way (struct.pack(*flat) held both)."""
        width = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[kind]
        packed = array.array({5126: 'f', 5125: 'I'}[comp])
        assert packed.itemsize == 4
        packed.extend(itertools.chain.from_iterable(vals) if width > 1 else vals)
        if comp == 5126 and not all(map(math.isfinite, packed)):
            # array('f') stores a value past float32's range as inf, and an inf or nan as it is, without a word; struct.pack('<f'), which
            # this replaced, raised OverflowError for the first. Every value written must be a finite float32 (glTF 2.0, 3.6.2): the
            # first that is not is named, with what it was before packing.
            src = itertools.chain.from_iterable(vals) if width > 1 else vals
            for i, (p, v) in enumerate(zip(packed, src)):
                if not math.isfinite(p):
                    raise OverflowError('value %d of a %s accessor (%r) is not a finite float32' % (i, kind, v))
        if sys.byteorder != 'little':
            packed.byteswap()             # glTF is little-endian
        a = dict(bufferView=self.view(packed, target), componentType=comp, count=len(vals), type=kind)
        if minmax:
            # each column's smallest and largest of the values as given (not of their 4-byte copies), in their order
            if not len(vals):
                a['min'], a['max'] = [], []
            elif width > 1:
                a['min'] = [min(v[c] for v in vals) for c in range(width)]
                a['max'] = [max(v[c] for v in vals) for c in range(width)]
            else:
                a['min'], a['max'] = [min(vals)], [max(vals)]
        self.j['accessors'].append(a)
        return len(self.j['accessors']) - 1
    def image(self, path):
        """The texture index of the picture at `path`, written once per file as a KTX2 file with its whole mip chain (mips.py)."""
        if path not in self.img_index:
            name = os.path.splitext(os.path.basename(path))[0]
            iv = self.view(picture(path, name))
            self.j['images'].append(dict(bufferView=iv, mimeType=mips.MIME, name=name))
            self.j['textures'].append(dict(source=len(self.j['images']) - 1, sampler=0))
            self.img_index[path] = len(self.j['textures']) - 1
        return self.img_index[path]
    def wrapped(self, texture, wrap):
        """The texture index for `texture` sampled with Let's Go wrap modes (u, v): 0 repeat, 1 clamp,
        2 mirror. Repeat on both axes is the default sampler, so the same index comes back."""
        gl = {0: 10497, 1: 33071, 2: 33648}
        u, v = (gl.get(w, 10497) for w in (wrap or (0, 0)))
        if texture < 0 or (u, v) == (10497, 10497):
            return texture
        sampler = dict(wrapS=u, wrapT=v, magFilter=9729, minFilter=9987)
        if sampler not in self.j['samplers']:
            self.j['samplers'].append(sampler)
        si = self.j['samplers'].index(sampler)
        key = ('wrapped', texture, si)
        if key not in self.img_index:
            self.j['textures'].append(dict(source=self.j['textures'][texture]['source'], sampler=si))
            self.img_index[key] = len(self.j['textures']) - 1
        return self.img_index[key]
    def material(self, key, texpath, mask, double, color=None, extras=None, cutoff=0.5, blend=False):
        if key not in self.mat_index:
            pbr = dict(metallicFactor=0.0, roughnessFactor=1.0)
            # cave-rock-five-numbers: four numbers, always. A file with a fifth is refused whole by the game (51 cave files of 1.4.0).
            if color: pbr['baseColorFactor'] = list(color)[:4] + [1.0] * (4 - len(color))
            if texpath and os.path.exists(texpath):
                pbr['baseColorTexture'] = dict(index=self.image(texpath))
            mat = dict(name=key, pbrMetallicRoughness=pbr, doubleSided=double)
            if blend:
                mat['alphaMode'] = 'BLEND'                     # MC-5: a light card's soft edge is its vertex alpha, not a cut
            elif mask:
                mat['alphaMode'] = 'MASK'; mat['alphaCutoff'] = cutoff
            if extras:
                mat['extras'] = dict(lg=extras)
            self.j['materials'].append(mat)
            self.mat_index[key] = len(self.j['materials']) - 1
        return self.mat_index[key]
    def keep_used_textures(self):
        """Only the textures a material samples are written, each (picture, sampler) once. Bevy's glTF loader makes and decodes
        one image for EVERY texture of a file, sampled or not (bevy_gltf 0.17.3 loader/mod.rs:597-640). image() gives each picture a
        repeat texture and wrapped() a second one of the same picture when the material wraps it otherwise, so the repeat one was
        decoded for nothing: 4916 of the 9579 textures of the v0.18.6 install's models, 4.78 GB decoded (12-08). A material names a
        texture in a glTF textureInfo ('index') and in its Let's Go extras ('tex' slots and 'cloud', -1 for none: the game's
        letsgo_material reads those numbers; `lg_eye`'s 'picture' and 'layer': iris.rs's), and every one of them is renumbered here; a number past the end stops the save."""
        tex = self.j.get('textures', [])
        def refs(mat):
            """Each place in `mat` that holds a texture number, as (holder, key)."""
            out = []
            def walk(o):
                if isinstance(o, dict):
                    for k, v in o.items():
                        if isinstance(v, dict) and k.endswith('Texture') and isinstance(v.get('index'), int):
                            out.append((v, 'index'))
                        walk(v)
                elif isinstance(o, list):
                    for v in o:
                        walk(v)
            # The material itself holds textureInfos too (emissiveTexture, normalTexture, occlusionTexture), not only its pbr block.
            walk({k: v for k, v in mat.items() if k != 'extras'})
            lg = (mat.get('extras') or {}).get('lg') or {}
            out += [(lg['tex'], i) for i, t in enumerate(lg.get('tex', [])) if t >= 0]
            if lg.get('cloud', -1) >= 0:
                out.append((lg, 'cloud'))
            # The iris's two pictures (lg_iris): no material samples them, the game asks for them by these numbers.
            eye = (mat.get('extras') or {}).get('lg_eye') or {}
            out += [(eye, k) for k in ('picture', 'layer') if k in eye]
            return out
        # A holder named twice is one place, renumbered once: the flame's emissiveTexture IS its baseColorTexture (char2glb.py:1120).
        places = list({(id(h), k): (h, k) for m in self.j['materials'] for h, k in refs(m)}.values())
        for holder, key in places:
            if not 0 <= holder[key] < len(tex):
                raise ValueError('a material names texture %d of %d' % (holder[key], len(tex)))
        if not tex:
            return
        # The kept ones stay in their order (a file with nothing to drop is written as before); a twin goes to its first.
        first = {}
        for old in sorted({holder[key] for holder, key in places}):
            first.setdefault(json.dumps(tex[old], sort_keys=True), old)
        kept = sorted(set(first.values()))
        new = {old: kept.index(first[json.dumps(tex[old], sort_keys=True)]) for old in {holder[key] for holder, key in places}}
        for holder, key in places:
            holder[key] = new[holder[key]]
        self.j['textures'] = [tex[old] for old in kept]
    def save(self, path):
        self.keep_used_textures()
        mips.clamp_ramps(self.j)
        self._pad()
        self.j['buffers'] = [dict(byteLength=self.size)]
        js = json.dumps(self.j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        tmp = '%s.%d.part' % (path, os.getpid())      # a run cut off here leaves no half file under the name a later run takes
        with open(tmp, 'wb') as f:
            f.write(struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + self.size))
            f.write(struct.pack('<II', len(js), 0x4E4F534A))
            f.write(js)
            f.write(struct.pack('<II', self.size, 0x004E4942))
            for piece in self.pieces:
                f.write(piece)
        bntx.put_whole(tmp, path)

# D-505 (Route 3's pale dirt patches): the ground's grass and soil pictures are blended by the soil weight at each vertex, as Let's Go's
# terrain does, not picked one per face (S-24's cut line left whole faces of the paler grass picture inside a dirt path). The grass picture
# lies under every ground face; the soil picture lies over it as a second layer whose vertex alpha is the soil weight.
SMOOTH_GROUND = True
SOIL_LIFT = 0.3     # model units: the soil layer rides this far above the grass layer so the two never fight for the depth


def is_cut_card(mat):
    """BL-3289: a card cut out by its 'green_hikari' atlas (no blend, the second coordinates)."""
    values = mat.get('values', {})
    return ((mat.get('shader') or '') in ('FieldGrassShader01', 'FieldGrassShader02') and bool(mat.get('switches', {}).get('DiscardEnable'))
            and values.get('BlendMode', 0) == 0 and values.get('UVSet01') == 1)


def is_edge_card(mat):
    """A rock's edge laid on the ground (FieldGrassShader02, BlendMode 5, or a cut card: Mt. Moon's `rockmask02`): a card with
    straight sides whose edge only a blend of its own can soften; drawn cut out it is a pale hard-edged rectangle on a cave's floor."""
    return is_cut_card(mat) or ((mat.get('shader') or '') == 'FieldGrassShader02' and mat.get('values', {}).get('BlendMode', 0) == 5)


def is_cave_left_out(mat):
    """A material a cave does not draw: a rock's edge card (is_edge_card) or a patch laid on the floor (scenery_kinds.is_floor_patch)."""
    return is_edge_card(mat) or scenery_kinds.is_floor_patch(mat.get('name'))


def save_picture(img, path):
    """Writes a derived picture under a temp name of this process and renames it (os.replace): the parts of a run read one folder of
    pictures, so a reader never sees half a file, and a second writer of the same bytes only replaces a whole file with an equal one."""
    tmp = '%s.%d.part' % (path, os.getpid())
    img.save(tmp, format='PNG')
    bntx.put_whole(tmp, path)


def tree_texture(m, mat, texdir):
    """Bake the ramp-lit tree shader into one texture: Texture01 leaf alpha/detail over the
    average of the Texture02 colour ramp (the shader samples that ramp by lighting)."""
    from PIL import Image, ImageChops
    t1, t2 = tex_name(m, mat, 'Texture01'), tex_name(m, mat, 'Texture02')
    name = '%s__%s__tree' % (t1, t2)
    path = os.path.join(texdir, name + '.png')
    if not os.path.exists(path):
        leaf = Image.open(os.path.join(texdir, t1 + '.png')).convert('RGBA')
        ramp = Image.open(os.path.join(texdir, t2 + '.png')).convert('RGB')
        # upper-middle of the ramp = lit side colour
        col = ramp.crop((0, ramp.height // 4, ramp.width, ramp.height * 3 // 4)).resize((1, 1)).getpixel((0, 0))
        base = Image.new('RGB', leaf.size, col)
        detail = leaf.convert('RGB').point(lambda v: min(255, v * 3))
        rgb = ImageChops.add(base, detail)
        rgb.putalpha(leaf.getchannel('A'))
        save_picture(rgb, path)
    return name

def _masked_blend_texture(m, mat, texdir):
    """S-25: a blended card (FieldGrassShader02, BlendMode 5: a rock's soft edge laid on the ground) takes its shape from the one of
    its pictures that is a mask (white colour, varying alpha: the 'green_hikari' one) and its colour from the other. Without that mask picture the card
    was drawn as the whole opaque rectangle of the ground picture (a pale patch). None when no picture is such a mask."""
    from PIL import Image
    base_n = tex_name(m, mat, 'TextureMap01')
    if not base_n or not os.path.exists(os.path.join(texdir, base_n + '.png')):
        return None
    def is_mask(im):
        a = im.getchannel('A').getextrema()
        return a[0] < 255 and im.convert('RGB').getextrema() == ((255, 255), (255, 255), (255, 255))
    masks = []
    for k, _ in mat['maps']:
        n = tex_name(m, mat, k)
        if n and k in ('TextureMap02', 'green_hikari', 'alpha01') and os.path.exists(os.path.join(texdir, n + '.png'))                 and is_mask(Image.open(os.path.join(texdir, n + '.png')).convert('RGBA')):
            masks.append(n)
    if len(masks) != 1:
        return None
    name = '%s__%s__maskmean' % (base_n, masks[0])
    path = os.path.join(texdir, name + '.png')
    if not os.path.exists(path):
        mk = Image.open(os.path.join(texdir, masks[0] + '.png')).convert('RGBA')
        # The card reads this picture by its SECOND coordinates (the mask's: inside the card they are one point, round its rim a strip, see
        # `decor` in convert), while the soil is laid by the first set (tile coordinates). One picture cannot be read by both, and the soil
        # picture stretched under the mask's coordinates drew the card's inside as one texel of it (a flat pale sheet on the ground):
        # the card takes the soil's mean colour, as the cut cards and tufts take their grass's.
        mean = Image.open(os.path.join(texdir, base_n + '.png')).convert('RGB').resize((1, 1), Image.BOX).getpixel((0, 0))
        base = Image.new('RGB', mk.size, mean)
        base.putalpha(mk.getchannel('A'))
        save_picture(base, path)
    return name


def _cut_card_texture(m, mat, texdir):
    """BL-3289: a cut card (FieldGrassShader01/02 with the discard switch and no blend: the little flowers and tufts laid on the
    ground, the fringes of grass) takes its shape from the alpha of its 'green_hikari' atlas, indexed by the model's second
    coordinates, which count from the picture's bottom. Its grass picture has no alpha, so without the atlas every card was a
    whole opaque quad: unseen on grass, a flat bright-green square on dirt. Bake one picture: the grass picture's mean colour,
    shaded by the atlas's own light and dark, with the atlas's alpha, upside down so the second coordinates read it as they
    are. None when the material has no such pair (a card whose own picture already has its shape stays as it is)."""
    base_n, shape_n = tex_name(m, mat, 'TextureMap01'), tex_name(m, mat, 'green_hikari')
    if not base_n or not shape_n or not all(os.path.exists(os.path.join(texdir, n + '.png')) for n in (base_n, shape_n)):
        return None
    from PIL import Image
    base = Image.open(os.path.join(texdir, base_n + '.png')).convert('RGBA')
    shape = Image.open(os.path.join(texdir, shape_n + '.png')).convert('RGBA')
    if base.getchannel('A').getextrema()[0] < 255 or shape.getchannel('A').getextrema()[0] == 255:
        return None
    name = '%s__%s__cards' % (base_n, shape_n)
    path = os.path.join(texdir, name + '.png')
    if not os.path.exists(path):
        mean = base.convert('RGB').resize((1, 1), Image.BOX).getpixel((0, 0))
        green = shape.convert('RGB').getchannel('G')
        top = green.getextrema()[1] or 1
        lum = green.point(lambda v: int(255 * (0.55 + 0.45 * min(1.0, v / top))))
        out = Image.merge('RGB', [lum.point(lambda v, c=c: v * c // 255) for c in mean])
        out.putalpha(shape.getchannel('A'))
        save_picture(out.transpose(Image.FLIP_TOP_BOTTOM), path)
    return name


def mask_alpha_at(png_path):
    """A reader of a baked mask picture's alpha: f(u, v) -> 0..255 at the model's second coordinates (V from the picture's bottom, repeating), as the
    game turns and reads them (letsgo_material `picture_turn`)."""
    from PIL import Image
    a = Image.open(png_path).convert('RGBA').getchannel('A')
    w, hgt = a.size
    return lambda u, v: a.getpixel((int((u % 1.0) * w) % w, min(hgt - 1, int((1.0 - (v % 1.0)) * hgt))))


def split_mask_card(idx, uv2, alpha_at, solid=250):
    """The triangles (a flat list of vertex numbers, three to a triangle) of a blended soil card, split in two: the inside, whose three corners read ONE point of
    the mask (`uv2(vertex)`: the model's second coordinates) and that point is solid, and the rim, the rest. The inside is plain soil laid by the first
    coordinates like the ground round it; only the rim needs the mask. Returns (inside, rim)."""
    inside, rim = [], []
    for k in range(0, len(idx) - 2, 3):
        tri = idx[k:k + 3]
        pts = [tuple(round(c, 4) for c in uv2(v)[:2]) for v in tri]
        (inside if pts[0] == pts[1] == pts[2] and alpha_at(*pts[0]) >= solid else rim).extend(tri)
    return inside, rim


def decoration_texture(m, mat, texdir):
    """S-18: a card (a grass tuft lying on the ground) whose shape is a picture of its own: Let's Go's grass-decoration shader
    cuts the card out of the alpha of its 'alpha01' picture (an atlas of tufts, indexed by the model's second coordinates) and
    colours it with the area's grass picture. Without that picture the card is a plain green parallelogram. Bake one picture:
    the grass picture's mean colour, shaded by the tuft's own light-to-dark ramp, with the tuft's alpha; None when the material
    has no such picture (every other material is untouched)."""
    if (mat['shader'] or '') == 'FieldGrassShader02' and mat.get('values', {}).get('BlendMode', 0) == 5:
        return _masked_blend_texture(m, mat, texdir)
    if is_cut_card(mat):
        return _cut_card_texture(m, mat, texdir)
    if (mat['shader'] or '') == 'FieldGrassShader04':
        return _tuft_atlas_texture(m, mat, texdir)
    ta, tb = tex_name(m, mat, 'alpha01'), tex_name(m, mat, 'TextureMap01')
    if not ta or not tb or (mat['shader'] or '') != 'FieldGrassShader05':
        return None
    from PIL import Image
    # GRASS-TUFTS D: the cards name their tuft by the model's second coordinates, counted from the picture's bottom (as `_cut_card_texture`'s): the bake is
    # turned upside down, and it is the ground picture's mean colour wherever the tuft picture is solid. Let's Go colours the tuft with the ground's own
    # pictures; the root-to-tip shade is in the cards' vertex colours. (The tuft picture's own green shaded its black row to one more dark shape.)
    name = '%s__%s__tufts' % (tb, ta)
    path = os.path.join(texdir, name + '.png')
    if not os.path.exists(path):
        if not (os.path.exists(os.path.join(texdir, ta + '.png')) and os.path.exists(os.path.join(texdir, tb + '.png'))):
            return None
        sprite = Image.open(os.path.join(texdir, ta + '.png')).convert('RGBA')
        mean = Image.open(os.path.join(texdir, tb + '.png')).convert('RGB').resize((1, 1), Image.BOX).getpixel((0, 0))
        out = Image.new('RGBA', sprite.size, mean + (255,))
        out.putalpha(sprite.getchannel('A'))
        save_picture(out.transpose(Image.FLIP_TOP_BOTTOM), path)
    return name


def _tuft_atlas_texture(m, mat, texdir):
    """GRASS-TUFTS A: a FieldGrassShader04 card with the discard switch reads its own atlas (Texture01: twelve small tufts, its own colour and alpha) by the
    model's second coordinates, counted from the picture's bottom. Bake the atlas upside down under `<atlas>__tufts`; None for a material without the
    switch or an atlas with no alpha (no shape to cut)."""
    if not mat.get('switches', {}).get('DiscardEnable'):
        return None
    tn = tex_name(m, mat, 'Texture01')
    if not tn or not os.path.exists(os.path.join(texdir, tn + '.png')):
        return None
    from PIL import Image
    atlas = Image.open(os.path.join(texdir, tn + '.png')).convert('RGBA')
    if atlas.getchannel('A').getextrema()[0] == 255:
        return None
    name = tn + '__tufts'
    path = os.path.join(texdir, name + '.png')
    if not os.path.exists(path):
        save_picture(atlas.transpose(Image.FLIP_TOP_BOTTOM), path)
    return name


def reads_second_set(name):
    """Whether a baked grass picture (`decoration_texture`) is read by the model's second coordinates (counted from the picture's bottom): the cut
    cards' and the tufts', not a mask's."""
    return name.endswith('__cards') or name.endswith('__tufts')


GRASS_CARD_SHADERS = ('FieldGrassShader01', 'FieldGrassShader02', 'FieldGrassShader04', 'FieldGrassShader05')


def recut_cards(glb, m, texdir):
    """GRASS-TUFTS C: the grass cards of a .glb the released importer made (Pallet Town, Route 1: it has none of the card rules) are cut as every other
    map's: for each material whose `extras.lg.shader` is a grass shader and whose picture is not yet a bake, `decoration_texture` of the model's own
    material (`m`, pictures in `texdir`) gives the bake; the picture is added to the file, named as the material's picture (and `lg.tex[0]` for a
    kind 0 card), the material is renamed `<name>|<bake>`, and TEXCOORD_0 of its primitives is pointed at their TEXCOORD_1. Nothing else of the file
    changes; a file already cut is not written (0). Returns how many materials were cut. Pictures are added as they are (PNG): `mips.rewrite_glb`,
    which runs next, writes them with their chains."""
    import struct
    data = open(glb, 'rb').read()
    if data[:4] != b'glTF':
        raise ValueError('%s is not a binary glTF file' % glb)
    n = struct.unpack_from('<I', data, 12)[0]
    j = json.loads(data[20:20 + n])
    size = struct.unpack_from('<I', data, 20 + n)[0]
    binary = bytearray(data[28 + n:28 + n + size])
    by_name = {mat['name']: mat for mat in m['materials']}
    cut = []
    added = {}
    for mi, jm in enumerate(j.get('materials', [])):
        lg = (jm.get('extras') or {}).get('lg') or {}
        if lg.get('shader') not in GRASS_CARD_SHADERS:
            continue
        base, _, picture = jm['name'].partition('|')
        if reads_second_set(picture) or base not in by_name:
            continue
        bake = decoration_texture(m, by_name[base], texdir)
        if not bake or not reads_second_set(bake):
            continue
        if not any(p['material'] == mi and 'TEXCOORD_1' in p['attributes'] for me in j['meshes'] for p in me['primitives']):
            continue        # no second coordinates to read the tuft by
        cut.append((mi, jm, lg, bake))
    if not cut:
        return 0
    j.setdefault('images', [])
    j.setdefault('textures', [])
    views = j.setdefault('bufferViews', [])
    for mi, jm, lg, bake in cut:
        if bake not in added:
            png = open(os.path.join(texdir, bake + '.png'), 'rb').read()
            while len(binary) % 4:
                binary.append(0)
            views.append(dict(buffer=0, byteOffset=len(binary), byteLength=len(png)))
            binary.extend(png)
            j['images'].append(dict(name=bake, bufferView=len(views) - 1, mimeType='image/png'))
            old = jm['pbrMetallicRoughness']['baseColorTexture']['index']
            j['textures'].append(dict(source=len(j['images']) - 1, **({'sampler': j['textures'][old]['sampler']} if 'sampler' in j['textures'][old] else {})))
            added[bake] = len(j['textures']) - 1
        jm['pbrMetallicRoughness']['baseColorTexture']['index'] = added[bake]
        if lg.get('kind') == KIND_PLAIN and lg.get('tex'):
            lg['tex'][0] = added[bake]
        jm['name'] = '%s|%s' % (jm['name'].partition('|')[0], bake)
    cut_ids = {mi for mi, _, _, _ in cut}
    for me in j['meshes']:
        for p in me['primitives']:
            if p['material'] in cut_ids:
                p['attributes']['TEXCOORD_0'] = p['attributes']['TEXCOORD_1']
    while len(binary) % 4:
        binary.append(0)
    j['buffers'] = [dict(byteLength=len(binary))]
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * (-len(js) % 4)
    blob = struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(binary)) + struct.pack('<II', len(js), 0x4E4F534A) + js
    blob += struct.pack('<II', len(binary), 0x004E4942) + bytes(binary)
    tmp = glb + '.part'
    with open(tmp, 'wb') as f:
        f.write(blob)
    os.replace(tmp, glb)
    return len(cut)


# Let's Go field shader families -> FieldMaterial kinds (src/letsgo_material.rs)
KIND_PLAIN, KIND_GROUND, KIND_CLIFF, KIND_TREE, KIND_BLEND2, KIND_WATER, KIND_WAVE, KIND_SKY = 0, 1, 2, 3, 4, 5, 6, 7
# slot order: base (StandardMaterial), t1..t5, cloud
SLOTS = {
    KIND_GROUND: ['GrassTex01', 'GrassTex02', 'GroundTex01', 'GroundTex02', 'GrassBlendTex', 'BlendTex'],
    KIND_CLIFF: ['GroundTex01', 'GroundTex02', '@side', None, 'BlendTex', 'BorderTex'],
    KIND_TREE: ['Texture01', 'Texture02', 'Texture03', 'ShadowToonTable', 'lightToonTable', None],
    KIND_BLEND2: ['TextureMap01', 'TextureMap02', None, None, 'green_blend', None],
    KIND_WATER: ['WaterNetTex01', 'WaterNetTex02', 'WaterLightTex01', 'sky_tex', 'NormalMap', None],
    KIND_WAVE: ['Texture01', 'Texture02', None, None, None, None],
}

def lg_kind(shader):
    if shader.startswith('FieldGroundShader'): return KIND_GROUND
    if shader.startswith('FieldCliffShader') or shader.startswith('FieldRockShader'): return KIND_CLIFF
    if shader.startswith('FieldTreeShader'): return KIND_TREE
    if shader in ('FieldGrassShader01', 'FieldGrassShader02', 'FieldGrassShader05'): return KIND_BLEND2
    if shader == 'FieldWaterShader02': return KIND_WAVE
    if shader.startswith('FieldWaterShader'): return KIND_WATER
    return KIND_PLAIN

def picture_kind(slots, g):
    """S-11: what a material's second picture is, from the picture itself: a 'ramp' (a narrow strip a shader looks a
    colour up in: at most an eighth of the first picture's width) or a 'picture' (as large as the first: another colour
    picture laid over the same drawing), or None. The game draws a material with the picture kinds it really has."""
    from PIL import Image
    import io
    def size(i):
        if i < 0:
            return None
        k = next((k for k, v in g.img_index.items() if v == i), None)
        return Image.open(io.BytesIO(read_file(k))).size if k else None
    a, c = size(slots[0]), size(slots[1])
    if not a or not c:
        return None
    return 'ramp' if c[0] * 8 <= a[0] else 'picture'


# Let's Go's shaders that shade an object by the material's own colours and ramps (the game's `toon` law); the emission shader is one too
# where it names a shade ramp and nothing of it glows.
OBJECT_SHADERS = ('FieldObjectShader', 'FieldObjectShader_room', 'FieldDefaultShader')


def object_toon(lg, shader, switches, colors, ramps):
    """Says in `lg` that a material takes Let's Go's own object shading, where its shader is an object's: slot 3 the shadow ramp, 4 the
    light ramp (`ramps` {slot name: () -> texture index}; neither need be named)."""
    glows = shader == 'FieldObjectShader_Emission' and any((colors.get('EmissionColor') or [0, 0, 0])[:3])
    if not (shader in OBJECT_SHADERS or (shader == 'FieldObjectShader_Emission' and 'ShadowToonTable' in ramps and not glows)):
        return
    for at, slot in ((3, 'ShadowToonTable'), (4, 'lightToonTable')):
        if slot in ramps:
            lg['tex'][at] = ramps[slot]()
    lit = colors.get('lightColor') if switches.get('LightDir_Hilight') else None
    lg.update(toon=1, deep_color=list(lit[:3]) if lit else [0.0, 0.0, 0.0])


def lg_extras(g, m, mat, shader, texdir, base_tex):
    """Material description for the runtime Let's Go field shader (texture slots are glTF
    texture indices, -1 = unused)."""
    kind = KIND_SKY if 'btl_sky' in (mat['name'] or '') else lg_kind(shader)
    names = [s for s, _ in mat['maps']]
    if kind == KIND_TREE and 'Texture02' not in names:
        kind = KIND_PLAIN
    def tex(sampler):
        if sampler is None: return -1
        if sampler == '@side':
            sampler = 'CliffTex01' if 'CliffTex01' in names else 'Rock_tex'
        t = tex_name(m, mat, sampler)
        path = os.path.join(texdir, t + '.png') if t else None
        return g.image(path) if path and os.path.exists(path) else -1
    slots = [tex(sm) for sm in SLOTS.get(kind, [None] * 6)]
    if kind == KIND_PLAIN or slots[0] < 0:
        slots[0] = g.image(os.path.join(texdir, base_tex + '.png')) if base_tex and os.path.exists(os.path.join(texdir, base_tex + '.png')) else -1
    v, c = mat['values'], mat['colors']
    side_uv = 1 if v.get('Tex01_UV', 0) == 1 else 0
    rim = [v.get('RimLight_Min', 0.5), v.get('RimLight_Max', 1.0), v.get('RimLight_Strength', 0.0) if mat['switches'].get('RimLight', kind == KIND_TREE) else 0.0]
    return dict(kind=kind, shader=shader, tex=slots, tex1=picture_kind(slots, g), cloud=tex('LightProjMap'),
                discard=v.get('DiscardValuie', 0.5) if mat['switches'].get('DiscardEnable') else 0.0,
                blend5=v.get('BlendMode', 0) == 5, side_uv=side_uv, rim=rim,
                shadow=list(c.get('Shadow_Color', (0.235, 0.361, 0.391))),
                rim_color=list(c.get('RimColor', (0, 0, 0))), base_color=list(c.get('Base_Color2', c.get('Color', (1, 1, 1)))),
                deep_color=list(c.get('Base_Color1', (0, 0, 0))),
                scroll=[v.get(k, 0.0) for k in ('tex01_U', 'tex01_V', 'tex02_U', 'tex02_V', 'Tex01_Translate_U', 'Tex01_Translate_V', 'Tex02_Translate_U', 'Tex02_Translate_V')])

def canopy_normals(pos, nrm, verts, radius=150.0, blend=0.85):
    """Let's Go shades tree canopies as soft blobs: bend canopy vertex normals towards
    'outward from the local canopy centre' (centre = mean of canopy vertices within
    `radius` model units in XZ, found on a coarse grid)."""
    verts = sorted(set(verts))
    if not verts: return nrm
    cell = radius
    grid = {}
    for v in verts:
        k = (int(pos[v][0] // cell), int(pos[v][2] // cell))
        grid.setdefault(k, []).append(v)
    sums = {k: (sum(pos[v][0] for v in vs), sum(pos[v][1] for v in vs), sum(pos[v][2] for v in vs), len(vs)) for k, vs in grid.items()}
    out = dict(nrm) if isinstance(nrm, dict) else list(nrm)
    for v in verts:
        kx, kz = int(pos[v][0] // cell), int(pos[v][2] // cell)
        sx = sy = sz = n = 0
        for dx in (-1, 0, 1):
            for dz in (-1, 0, 1):
                t = sums.get((kx + dx, kz + dz))
                if t: sx += t[0]; sy += t[1]; sz += t[2]; n += t[3]
        cx, cy, cz = sx / n, sy / n, sz / n
        d = (pos[v][0] - cx, (pos[v][1] - cy) * 1.3 + radius * 0.35, pos[v][2] - cz)
        l = math.sqrt(d[0] ** 2 + d[1] ** 2 + d[2] ** 2) or 1
        o = nrm[v]
        b = [o[i] * (1 - blend) + d[i] / l * blend for i in range(3)]
        l = math.sqrt(sum(x * x for x in b)) or 1
        out[v] = (b[0] / l, b[1] / l, b[2] / l)
    return out

def choose(shader, mat, m, tri_n, tri_c, rock_all=False):
    """Return (sampler, uvset) for one triangle. rock_all (BUG-b63569f9, M-6): a rock or cliff face that faces up wears its side picture too, not the ground's soil."""
    names = [s for s, _ in mat['maps']]
    if shader == 'FieldWaterShader01':
        return None, 3   # the net/caustic maps are overlays; flat Base_Color reads correctly
    if shader in ('FieldTreeShader04', 'FieldTreeShader05') and 'Texture02' in names:
        return 'TREE', 3
    if shader.startswith('FieldGroundShader'):
        # vertex colour red channel = soil weight (checked against the in-game look)
        return ('GroundTex01', 3) if tri_c > 0.5 else ('GrassTex01', 3)
    if shader.startswith('FieldCliffShader') or shader.startswith('FieldRockShader'):
        side = 'CliffTex01' if 'CliffTex01' in names else 'Rock_tex'
        return ('GroundTex01', 3) if tri_n > 0.65 and not rock_all else (side, 4 if mat['values'].get('Tex01_UV', 0) == 1 else 3)
    for s in BASE_SAMPLERS:
        if s in names and tex_name(m, mat, s):
            return s, 3
    return None, 3

BUILDING_MATS = ('house', 'rooftile', 'window', 'doorway', 'tile01', 'lab')

def water_to_shift(levels, target):
    """BUG-18d92d0a: the change (model units) that puts the lowest of a water body's `levels` (its sheet; the waves ride above it) on `target`."""
    return target - min(levels)


LEVEL_SLACK = 0.5      # model units (a hundredth of a tile): a lake this near its level is where it stands (the safari ponds already stand BANK under their shore)


def levelled_shift(levels, dys, level):
    """Rule P: the extra change (model units, up or down) that puts a lake's sheet, after the moves `dys` its parts take, on `level`; 0 within LEVEL_SLACK."""
    if level is None:
        return 0.0
    d = level - (min(levels) + max(dys))
    return 0.0 if abs(d) < LEVEL_SLACK else d


def lake_shifts(levels, dys, centres, level_at):
    """Rule P: {part: the extra change (model units, up or down)} for each part of a model's own lake: `levels` {part: its sheet's vertex heights},
    `dys` {part: the move it takes}, `centres` {part: (x, z) of its middle}; `level_at(x, z)` where the water stands there (None: nowhere in particular).
    Each part answers to the level of its own place, so a pond whose shore is fine keeps its level."""
    want = {r: level_at(*centres[r]) for r in levels}
    out = {}
    for r in levels:
        if want[r] is None:
            out[r] = 0.0
            continue
        # the parts of one pond (its sheet and its waves) answer to one level and move together: the waves stay over the sheet
        same = [q for q in levels if want[q] == want[r]]
        out[r] = levelled_shift([y for q in same for y in levels[q]], [dys[q] for q in same], want[r])
    return out


def components(n, polys):
    """The connected parts of a mesh (vertices joined by faces): lists of vertex indices, in a fixed order (by
    their lowest vertex), so world_fit and convert name the same part (group, lowest vertex) alike."""
    parent = list(range(n))
    def find(v):
        while parent[v] != v:
            parent[v] = parent[parent[v]]
            v = parent[v]
        return v
    for f in polys:
        for t in range(0, len(f) - 2, 3):
            ra = find(f[t])
            for v in (f[t + 1], f[t + 2]):
                rv = find(v)
                if rv != ra:
                    parent[rv] = ra
    out = {}
    for v in range(n):
        out.setdefault(find(v), []).append(v)
    return sorted(out.values(), key=min)

def light_mask(m, mesh, cols, texdir):
    """WR-11: a material whose light comes through a mask on its second UV set (Let's Go's doorways: `LightMask_uv1`,
    bright at the opening and dark inside) has that mask baked into its vertices' colours, so the doorway reads as a
    dark opening rather than a recess in the wall's colour. Returns {vertex: factor} for the mesh, or {}."""
    if 4 not in cols:
        return {}
    out = {}
    for poly in mesh['polys']:
        mat = m['materials'][poly['material']]
        name = next((tex_name(m, mat, s) for s, _ in mat['maps'] if s.startswith('LightMask')), None)
        path = os.path.join(texdir, name + '.png') if name else None
        if not path or not os.path.exists(path):
            continue
        from PIL import Image
        img = Image.open(path).convert('L')
        w, h = img.size
        for v in set(poly['faces']):
            u, vv = cols[4][v][:2]
            x = min(max(int((u % 1.0) * w), 0), w - 1)
            y = min(max(int((vv % 1.0) * h), 0), h - 1)
            # The mask is the light that does NOT reach: 1 at the opening, 0 deep inside.
            out[v] = 1.0 - img.getpixel((x, y)) / 255.0
    return out

def _picture_per_unit(m, mesh, cols):
    """How many picture units one model unit is on the model's own flat ground (median over its flat ground triangles; a
    fallback when it has none): the scale of a top-down mapping that matches the ground's tiling."""
    uvs = cols.get(3)
    ratios = []
    if uvs:
        for poly in mesh['polys']:
            shader = m['materials'][poly['material']]['shader'] or ''
            if not shader.startswith('FieldGroundShader'):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                a, b, c = f[t], f[t + 1], f[t + 2]
                if min(cols[1][v][1] for v in (a, b, c)) < 0.95 if 1 in cols else True:
                    continue
                dx = math.hypot(cols[0][b][0] - cols[0][a][0], cols[0][b][2] - cols[0][a][2])
                du = math.hypot(uvs[b][0] - uvs[a][0], uvs[b][1] - uvs[a][1])
                if dx > 1e-6 and du > 1e-9:
                    ratios.append(du / dx)
                if len(ratios) >= 200:
                    break
            if len(ratios) >= 200:
                break
    ratios.sort()
    return ratios[len(ratios) // 2] if ratios else 0.0025


def _ground_lookup(m, mesh, cols, weight):
    """The mesh's own ground as a lookup: f(x, z) = (material index, soil weight) of the ground vertex nearest (x, z) (model units),
    or None when the mesh has no ground vertex. A bucket grid of 200 units; the search widens ring by ring."""
    buckets = {}
    for poly in mesh['polys']:
        if not (m['materials'][poly['material']]['shader'] or '').startswith('FieldGroundShader'):
            continue
        for v in set(poly['faces']):
            x, z = cols[0][v][0], cols[0][v][2]
            buckets.setdefault((int(x // 200), int(z // 200)), []).append((x, z, poly['material'], weight[v], v))
    def near(x, z, vertex=False):
        if not buckets:
            return None
        bx, bz = int(x // 200), int(z // 200)
        for ring in range(0, 400):
            found = [e for dx in range(-ring, ring + 1) for dz in range(-ring, ring + 1) if max(abs(dx), abs(dz)) == ring
                     for e in buckets.get((bx + dx, bz + dz), ())]
            if found:
                e = min(found, key=lambda e: (e[0] - x) ** 2 + (e[1] - z) ** 2)
                return (e[2], e[3], e[4]) if vertex else (e[2], e[3])
        return None
    return near


def apply_shift(pos, comps, gi, shift, seat=None, seat_keys=None):
    """The vertices `pos` of one mesh with each part named in `shift` moved by its (dx, dz). A part named in `seat_keys` is also
    set on the ground it lands on (BL-3264): it moves up or down by the model's own ground at its new middle less the
    model's own ground at its old middle (`seat(x, z)`, in the same units as `pos`), so a sign moved onto FireRed's sign cell
    across a slope stands on the ground there, not as high above it as it stood where it was drawn."""
    moved = list(pos)
    for comp in comps:
        key = (gi, min(comp))
        d = shift.get(key)
        if d and len(d) == 6 and (d[2] != 1.0 or d[3] != 1.0):
            # SF-14: (dx, dz, kx, kz, cx, cz): the building's footprint fit also scales it along an axis about (cx, cz) (model units)
            for v in comp:
                x, y, z = moved[v]
                moved[v] = (d[4] + d[2] * (x - d[4]) + d[0], y, d[5] + d[3] * (z - d[5]) + d[1])
            continue
        if not (d and (d[0] or d[1])):
            continue
        dy = 0.0
        if seat is not None and seat_keys and key in seat_keys:
            cx = sum(pos[v][0] for v in comp) / len(comp)
            cz = sum(pos[v][2] for v in comp) / len(comp)
            dy = seat(cx + d[0], cz + d[1]) - seat(cx, cz)
        for v in comp:
            x, y, z = moved[v]
            moved[v] = (x + d[0], y + dy, z + d[1])
    return moved


def tri_info(cols, tri, whole=None):
    """What `drop` is told of a triangle, model units before any move: (centroid x, centroid z, top y, (the three corners' x, z), the
    (x, z) of the foot its standing piece stands on, then the (x, z) of its piece's middle (Q1), or None for a triangle of no standing piece)."""
    a, b2, c = tri
    return ((cols[0][a][0] + cols[0][b2][0] + cols[0][c][0]) / 3, (cols[0][a][2] + cols[0][b2][2] + cols[0][c][2]) / 3,
            max(cols[0][a][1], cols[0][b2][1], cols[0][c][1]),
            ((cols[0][a][0], cols[0][a][2]), (cols[0][b2][0], cols[0][b2][2]), (cols[0][c][0], cols[0][c][2])), whole)


def f32(v):
    """A coordinate as the scene file keeps it (a 32-bit float)."""
    return struct.unpack('<f', struct.pack('<f', v))[0]


def standing_tris(m, mesh, keep, leave_out=None):
    """[(Let's Go material, shader, (a, b, c), (poly index, first index))] of a mesh's triangles of a standing material
    (scenery_kinds.standing_piece) that are drawn as `convert` draws them (no SKIP_SHADERS, no `leave_out`) and that `keep(pi, t)` keeps."""
    out = []
    for pi, poly in enumerate(mesh['polys']):
        mat = m['materials'][poly['material']]
        shader = mat['shader'] or ''
        name = mat['name'] or ''
        if shader in SKIP_SHADERS or (leave_out and leave_out(mat)) or scenery_kinds.standing_piece(name) is None:
            continue
        f = poly['faces']
        for t in range(0, len(f) - 2, 3):
            if keep(pi, t):
                out.append((name, shader, (f[t], f[t + 1], f[t + 2]), (pi, t)))
    return out


def bent_positions(pos, owner, dy, bent, bend_fn, floor_v=frozenset(), tris=()):
    """MC-10: the vertices `pos` [(x, y, z)] moved: each by its part's `dy[owner[v]]`, and a vertex of a part in `bent` (a part made only
    of floor and wall) then set by bend_fn(x, z, y, is_floor_vertex): a floor vertex lands on the walking height where one walks, a wall
    vertex moves with the floor at its foot (never a step in the floor, never a hole)."""
    out = []
    for v, (x, y, z) in enumerate(pos):
        y = y + dy[owner[v]]
        if owner[v] in bent:
            y = bend_fn(x, z, y, v in floor_v)
        out.append((x, y, z))
    tall = getattr(bend_fn, 'tall', None)
    if tall is not None:
        move_tall_whole(out, [(x, y + dy[owner[v]], z) for v, (x, y, z) in enumerate(pos)], [t for t in tris if all(owner[v] in bent for v in t)], floor_v, tall)
    return out


def move_tall_whole(out, before, tris, floor_v, tall):
    """rock-tunnel-torn-walls (BUG-3637cf75): a triangle that rises above the wall's foot (`tall(x, z, y)` of a corner) moves as a whole or not at all: its corners
    set each by its own foot drew long edges and shreds. Such triangles that share a corner are one rock; all its corners but the floor's move by one change, the
    middle one of its foot corners' (none where it has no foot). `out` (the bent positions) is changed in place; `before` the positions the bend started from."""
    at = [(round(x, 3), round(y, 3), round(z, 3)) for x, y, z in before]
    parent = {}

    def root(a):
        while parent.setdefault(a, a) != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a
    walls = [[v for v in t if v not in floor_v] for t in tris if any(v not in floor_v and tall(before[v][0], before[v][2], before[v][1]) for v in t)]
    for vs in walls:
        for v in vs[1:]:
            parent[root(at[v])] = root(at[vs[0]])
    keys = {at[v] for vs in walls for v in vs}
    used = {v for t in tris for v in t if v not in floor_v and at[v] in keys}
    feet = {}
    for v in used:
        if not tall(before[v][0], before[v][2], before[v][1]):
            feet.setdefault(root(at[v]), []).append(out[v][1] - before[v][1])
    for v in used:
        changes = sorted(feet.get(root(at[v]), []))
        x, y, z = before[v]
        out[v] = (x, y + (changes[len(changes) // 2] if changes else 0.0), z)


def fence_units(pos, idx, margin=30.0):
    """C44 (the broken fences of Cerulean): a model keeps every fence of its area in ONE mesh (one primitive a material), and the game fits
    each fence primitive onto FireRed's fence run as one piece (scenery_fit): a whole area's fences squeezed into one run left posts
    scattered and one rail a huge tube. A fence is its posts and its rails: the triangles `idx` (vertex numbers, three a triangle) split into
    the pieces that share a vertex, and the pieces whose boxes on the floor lie within `margin` model units of each other (a post by its
    rail, the next rail by the post between) are ONE fence. Returns one list of vertex numbers per fence, in the order of its first triangle."""
    n = len(idx) // 3
    parent = list(range(n))

    def find(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a
    owner = {}
    for t in range(n):
        for v in idx[3 * t:3 * t + 3]:
            if v in owner:
                parent[find(t)] = find(owner[v])
            else:
                owner[v] = t
    boxes = {}
    for t in range(n):
        r = find(t)
        xs = [pos[v][0] for v in idx[3 * t:3 * t + 3]]
        zs = [pos[v][2] for v in idx[3 * t:3 * t + 3]]
        b = boxes.setdefault(r, [min(xs), max(xs), min(zs), max(zs)])
        b[0], b[1], b[2], b[3] = min(b[0], min(xs)), max(b[1], max(xs)), min(b[2], min(zs)), max(b[3], max(zs))
    roots = sorted(boxes)
    unit = {r: r for r in roots}

    def top(r):
        while unit[r] != r:
            unit[r] = unit[unit[r]]
            r = unit[r]
        return r
    for i, a in enumerate(roots):
        for b in roots[i + 1:]:
            ba, bb = boxes[a], boxes[b]
            if ba[0] - margin <= bb[1] and bb[0] - margin <= ba[1] and ba[2] - margin <= bb[3] and bb[2] - margin <= ba[3]:
                unit[top(b)] = top(a)
    out = {}
    for t in range(n):
        out.setdefault(top(find(t)), []).extend(idx[3 * t:3 * t + 3])
    return list(out.values())


def _point(ws, xz, at):
    """Where the weights `ws` stand over the corners `xz`, (x, z). `at` (None, or a dict for one cut) keeps each corner's answer: a piece's corners
    are asked by every side of every square, and each asking was twelve exact fraction steps."""
    if at is None:
        return sum(w * c[0] for w, c in zip(ws, xz)), sum(w * c[1] for w, c in zip(ws, xz))
    got = at.get(id(ws))
    if got is None:
        got = at[id(ws)] = (ws, _point(ws, xz, None))      # (the weights held with their point, so their id stays theirs)
    return got[1]


def _poly_area(poly, xz, at=None):
    """Twice the area (x, z) of a polygon given by barycentric weights over the three corners `xz`."""
    pts = [_point(ws, xz, at) for ws in poly]
    return abs(sum(pts[k][0] * pts[(k + 1) % len(pts)][1] - pts[(k + 1) % len(pts)][0] * pts[k][1] for k in range(len(pts))))


def _keep_side(poly, xz, f, at=None):
    """The part of the convex polygon `poly` (barycentric weights over the corners `xz`) where f(x, z) >= 0, by Sutherland-Hodgman."""
    vals = [f(*_point(ws, xz, at)) for ws in poly]
    out = []
    for k in range(len(poly)):
        a, b, fa, fb = poly[k], poly[(k + 1) % len(poly)], vals[k], vals[(k + 1) % len(poly)]
        if fa >= 0:
            out.append(a)
        if (fa >= 0) != (fb >= 0):
            t = fa / (fa - fb)
            out.append(tuple(a[q] + t * (b[q] - a[q]) for q in range(3)))
    return out


def mix_vertex(tri, ws, pos, nrm, colr, uv_ext, col_ext, src_cols, n_old):
    """A new vertex between the three corners `tri` by the weights `ws` (or the corner itself when one weight is 1). A corner may itself be
    a vertex added earlier (id >= n_old: its pictures and colour are in uv_ext / col_ext), the mesh's own vertices' are in src_cols."""
    for q in range(3):
        if ws[q] == 1.0:
            return tri[q]
    i = len(pos)
    pos.append(tuple(sum(ws[q] * pos[tri[q]][r] for q in range(3)) for r in range(3)))
    nv = tuple(sum(ws[q] * nrm[tri[q]][r] for q in range(3)) for r in range(3))
    ln = math.sqrt(sum(x * x for x in nv))
    if ln == 0.0:
        raise ValueError(f"a vertex mixed from corners {tri} has no normal: the corners' normals cancel")
    nrm.append(tuple(x / ln for x in nv))
    colr.append(sum(ws[q] * colr[tri[q]] for q in range(3)))
    for k in uv_ext:
        tab = src_cols[k] or src_cols[3]
        if tab:
            uvs = [tab[v] if v < n_old else uv_ext[k][v - n_old] for v in tri]
            uv_ext[k].append(tuple(sum(ws[q] * uvs[q][r] for q in range(3)) for r in range(2)))
        else:
            # the mesh has no such set of pictures: its slot holds None (nothing reads it; the set is not written), never a made-up (0, 0)
            uv_ext[k].append(None)
    if src_cols[7]:
        # (the stored colours of added vertices are already 0..1; the mesh's own are 0..255)
        cs = [tuple(x / 255.0 for x in src_cols[7][v]) if v < n_old else col_ext[v - n_old] for v in tri]
        col_ext.append(tuple(sum(ws[q] * cs[q][r] for q in range(3)) for r in range(4)))
    else:
        # the mesh has no stored colours: the exporter's own base colour for such a mesh is white (`colours` below: white for every vertex when a light
        # mask applies, none written otherwise), so an added vertex carries that same white
        col_ext.append((1.0, 1.0, 1.0, 1.0))
    return i


def square_bounds(squares):
    """The squares (x0, x1, z0, z1; Fractions or floats) as float rows, for `squares_near`: None for none."""
    import numpy as np
    return np.array([[float(v) for v in sq] for sq in squares], dtype=float).reshape(-1, 4) if squares else None


def squares_near(squares, bounds, xz):
    """The squares whose box overlaps the box of the corners `xz` ((x, z) each, floats), in their order: `sq[0] < max x and sq[1] > min x and sq[2] < max z and
    sq[3] > min z`, asked exactly (a Fraction against a float is exact). A float row first drops every square that cannot pass: a float is the nearest to its
    Fraction, so `sq[0] < X` (X a float) leaves float(sq[0]) <= X and `sq[1] > X` leaves float(sq[1]) >= X; the rest are asked exactly."""
    if bounds is None:
        return []
    import numpy as np
    x0, x1 = min(c[0] for c in xz), max(c[0] for c in xz)
    z0, z1 = min(c[1] for c in xz), max(c[1] for c in xz)
    maybe = np.nonzero((bounds[:, 0] <= x1) & (bounds[:, 1] >= x0) & (bounds[:, 2] <= z1) & (bounds[:, 3] >= z0))[0]
    return [squares[i] for i in maybe.tolist() if squares[i][0] < x1 and squares[i][1] > x0 and squares[i][2] < z1 and squares[i][3] > z0]


def cut_piece_triangles(tri3, pos, squares, mix):
    """Open cut for a face the import re-cuts or re-dresses: the triangle `tri3` (vertex ids; `pos` holds their positions) minus the `squares`
    (x0, x1, z0, z1), as triangles of vertex ids; `mix(tri3, weights)` makes (or finds) the vertex at barycentric `weights`. A triangle no square
    covers any area of comes back whole, as `[tri3]`."""
    near = [sq for sq in squares if sq[0] < max(pos[v][0] for v in tri3) and sq[1] > min(pos[v][0] for v in tri3)
            and sq[2] < max(pos[v][2] for v in tri3) and sq[3] > min(pos[v][2] for v in tri3)]
    if not near:
        return [tri3]
    parts, changed = cut_outside_squares([(pos[v][0], pos[v][2]) for v in tri3], near)
    if not changed:
        return [tri3]
    got = []
    for part in parts:
        ids = [mix(tri3, ws) for ws in part]
        got.extend((ids[0], ids[k], ids[k + 1]) for k in range(1, len(ids) - 1))
    return got


def square_misses(fxz, sq):
    """True only when the square `sq` (x0, x1, z0, z1) and the triangle with corners `fxz` (floats) surely have no area in common: one side of the triangle has
    the whole square beyond it by more than the float error of the test (a thousand-millionth of the numbers it is made of). False when it cannot tell
    (touching, near, a triangle of no area): the exact arithmetic of `cut_outside_squares` then decides."""
    (ax, az), (bx, bz), (cx, cz) = fxz
    x0, x1, z0, z1 = (float(v) for v in sq)
    for (px, pz), (qx, qz), (rx, rz) in (((ax, az), (bx, bz), (cx, cz)), ((bx, bz), (cx, cz), (ax, az)), ((cx, cz), (ax, az), (bx, bz))):
        dx, dz = qx - px, qz - pz
        inner = dx * (rz - pz) - dz * (rx - px)
        if abs(inner) <= 1e-9 * (abs(dx) + abs(dz)) * (1.0 + abs(px) + abs(pz) + abs(rx) + abs(rz)):
            return False      # (a triangle of almost no area: its side's float orientation is no sure thing)
        sign = 1.0 if inner > 0 else -1.0
        slack = 1e-9 * (abs(dx) + abs(dz)) * (1.0 + abs(px) + abs(pz) + abs(x0) + abs(x1) + abs(z0) + abs(z1))
        if all(sign * (dx * (sz - pz) - dz * (sx - px)) < -slack for sx, sz in ((x0, z0), (x1, z0), (x0, z1), (x1, z1))):
            return True
    return False


def card_middles(tris, place):
    """card-with-its-ground: the middle (x, z) of the whole card each triangle belongs to. `tris` are triples of vertex keys (the file's own indices, or
    anything hashable), `place(key)` the vertex's (x, z); triangles that share a vertex or a place (to 1e-4) are one card, whose middle is that of all its
    distinct corners. A tuft's two triangles then take one middle, so a card is never half cut. Returns one (x, z) per triangle, in order."""
    parent = {}

    def find(a):
        while parent.setdefault(a, a) != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    seen = {}
    for tri in tris:
        for v in tri:
            x, z = place(v)
            k = (round(x, 4), round(z, 4))
            find(('v', v))
            if k in seen:
                parent[find(('v', v))] = find(('v', seen[k]))
            else:
                seen[k] = v
        parent[find(('v', tri[1]))] = find(('v', tri[0]))
        parent[find(('v', tri[2]))] = find(('v', tri[0]))
    corners = {}
    for tri in tris:
        for v in tri:
            x, z = place(v)
            corners.setdefault(find(('v', tri[0])), {})[(round(x, 4), round(z, 4))] = (x, z)
    out = []
    for tri in tris:
        pts = list(corners[find(('v', tri[0]))].values())
        out.append((sum(p[0] for p in pts) / len(pts), sum(p[1] for p in pts) / len(pts)))
    return out


CARD_HANG = 0.2      # tiles: a card's corner this far over the walked height, where the ground under it is cut away, hangs in the air


def hung_cards(tris, middles, place, squares, hangs):
    """route7-flat-lawn: the middles of the cards (`card_middles`) that hang in the air over the cut: a corner inside one of `squares` for which `hangs(x, y, z)` says
    it stands over the walked height there. Route 7's lawn cards at the top of a drop stayed whole by their middles and hung 0.3 of a cell out over the path below,
    half a tile up. `tris` are triples of vertex keys, `place(key)` the vertex's (x, y, z)."""
    out = set()
    for k, tri in enumerate(tris):
        for v in tri:
            x, y, z = place(v)
            if any(sq[0] < x < sq[1] and sq[2] < z < sq[3] for sq in squares) and hangs(x, y, z):
                out.add(middles[k])
    return out


def card_cut(xz, squares, middle=None):
    """card-with-its-ground: a grass card (a cut card, `is_cut_card`: a tuft laid on the lawn) is never cut along the outline of the squares. It goes whole with
    the ground it stands on, judged once for the whole card by its middle (`middle`, from `card_middles`; a lone triangle's own when None), as an encounter
    grass is by its cell, or stays whole: cut along the outline it left a strip of card a fifth of a tile wide, a loose card beside Route 16's hedge. Same
    answer as `cut_outside_squares`: ([], True) when the card goes, (the whole triangle, False) else."""
    mx, mz = middle if middle is not None else (sum(p[0] for p in xz) / 3, sum(p[1] for p in xz) / 3)
    if any(sq[0] < mx < sq[1] and sq[2] < mz < sq[3] for sq in squares):
        return [], True
    return [[(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)]], False


def piece_box(poly, fxz):
    """(x0, x1, z0, z1) in floats of a piece (weights over the corners `fxz`), widened past the float error."""
    px = [sum(float(w) * c[0] for w, c in zip(ws, fxz)) for ws in poly]
    pz = [sum(float(w) * c[1] for w, c in zip(ws, fxz)) for ws in poly]
    slack = 1e-6 * (1.0 + max(abs(v) for c in fxz for v in c))
    return (min(px) - slack, max(px) + slack, min(pz) - slack, max(pz) + slack)


def box_apart(box, sq):
    """The piece's widened box and the square `sq` (floats) have no area in common: the exact cut would keep the piece as it is."""
    return box[1] <= sq[0] or box[0] >= sq[1] or box[3] <= sq[2] or box[2] >= sq[3]


def inside_one(xz, squares):
    """A triangle of some area whose box lies in one of the disjoint `squares`: it is its own one piece inside, no line cuts it."""
    from fractions import Fraction as F
    x0, x1 = min(c[0] for c in xz), max(c[0] for c in xz)
    z0, z1 = min(c[1] for c in xz), max(c[1] for c in xz)
    if not any(sq[0] <= x0 and x1 <= sq[1] and sq[2] <= z0 and z1 <= sq[3] for sq in squares):
        return False
    (ax, az), (bx, bz), (cx, cz) = [(F(x), F(z)) for x, z in xz]
    return (bx - ax) * (cz - az) != (cx - ax) * (bz - az)


def cut_outside_squares(xz, squares):
    """Open cut (cave-ladder-openings-move-with-the-ladder): the triangle with corners `xz` ((x, z) each) minus the shape that is the union of
    `squares` ((x0, x1, z0, z1) each), exactly: the arithmetic is rational (every float is the exact fraction it stands for), so a square
    that only touches the triangle's edge or corner has an overlap of exactly no area and no tolerance decides anything. Convex pieces, each a
    list of barycentric weight triples over the corners (a corner's weights are (1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0); heights,
    normals and pictures are interpolated by them). Returns (pieces, changed): `changed` is False, and the one piece the whole triangle, when no
    square covers any area of it. Pieces of no area are dropped."""
    from fractions import Fraction as F
    # A square that surely shares no area with the triangle leaves every piece as it is (the exact test below finds it of no area and keeps the piece), so it is
    # dropped here by a test in floats that decides only the plain cases; a square that touches or may touch goes on to the exact one.
    fxz = [(float(x), float(z)) for x, z in xz]
    squares = [sq for sq in squares if not square_misses(fxz, sq)]
    if not squares:
        return [[(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)]], False
    xz = [(F(x), F(z)) for x, z in xz]
    squares = [tuple(F(v) for v in sq) for sq in squares]
    one, zero = F(1), F(0)
    at = {}
    pieces = [[(one, zero, zero), (zero, one, zero), (zero, zero, one)]]
    boxes = [piece_box(pieces[0], fxz)]      # a piece's box, in floats: a square it lies clear of is not asked (every piece was, by every square)
    changed = False
    for x0, x1, z0, z1 in squares:
        nxt, nxt_boxes = [], []
        flat = (float(x0), float(x1), float(z0), float(z1))
        for poly, box in zip(pieces, boxes):
            if box_apart(box, flat):
                nxt.append(poly)
                nxt_boxes.append(box)
                continue
            inside = _keep_side(_keep_side(_keep_side(_keep_side(poly, xz, lambda x, z: x - x0, at), xz, lambda x, z: x1 - x, at), xz, lambda x, z: z - z0, at), xz, lambda x, z: z1 - z, at)
            if len(inside) < 3 or _poly_area(inside, xz, at) == 0:
                nxt.append(poly)
                nxt_boxes.append(box)
                continue
            changed = True
            rest = poly
            for out_f, in_f in ((lambda x, z: x0 - x, lambda x, z: x - x0), (lambda x, z: x - x1, lambda x, z: x1 - x),
                                (lambda x, z: z0 - z, lambda x, z: z - z0), (lambda x, z: z - z1, lambda x, z: z1 - z)):
                part = _keep_side(rest, xz, out_f, at)
                if len(part) >= 3 and _poly_area(part, xz, at) > 0:
                    nxt.append(part)
                    nxt_boxes.append(piece_box(part, fxz))
                rest = _keep_side(rest, xz, in_f, at)
                if len(rest) < 3:
                    break
        pieces, boxes = nxt, nxt_boxes
    if not changed:
        return [[(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)]], False
    return [[tuple(float(w) for w in ws) for ws in poly] for poly in pieces], True


def split_by_squares(xz, squares):
    """paving-holes-laid: the triangle with corners `xz` ((x, z) each) cut along `squares` ((x0, x1, z0, z1) each, disjoint): (inside, outside), two lists of
    convex pieces as in `cut_outside_squares` (barycentric weight triples over the corners), `inside` the parts that lie in a square, `outside` the
    rest. Every piece has an area; the arithmetic is exact. A triangle no square covers any area of is one outside piece."""
    from fractions import Fraction as F
    fxz = [(float(x), float(z)) for x, z in xz]
    squares = [sq for sq in squares if not square_misses(fxz, sq)]
    if inside_one(xz, squares):
        return [[(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)]], []
    outside, changed = cut_outside_squares(xz, squares) if squares else ([[(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)]], False)
    if not changed:
        return [], outside
    exz = [(F(x), F(z)) for x, z in xz]
    one, zero = F(1), F(0)
    inside, at = [], {}
    for x0, x1, z0, z1 in squares:
        x0, x1, z0, z1 = F(x0), F(x1), F(z0), F(z1)
        poly = [(one, zero, zero), (zero, one, zero), (zero, zero, one)]
        for f in (lambda x, z: x - x0, lambda x, z: x1 - x, lambda x, z: z - z0, lambda x, z: z1 - z):
            poly = _keep_side(poly, exz, f, at)
            if len(poly) < 3:
                break
        if len(poly) >= 3 and _poly_area(poly, exz, at) > 0:
            inside.append([tuple(float(w) for w in ws) for ws in poly])
    return inside, outside


def lay_skips(gi, own, gone, flagged, cuts, opened):
    """The faces of group `gi` the laid ground leaves alone (`lay_ground_faces`' `skip`): every face of a building's group (`own`, `building_groups`: a
    flight of steps is never ground, to the cut or to the laying, which drops what lies over it), and a face that is gone or already re-cut."""
    return lambda pi, t, tri: gi in own or tri[0] in gone or (pi, t) in flagged or (pi, t) in cuts or (pi, t) in opened


def height_on(corners, x, z):
    """The height at (x, z) of the triangle with corners (x, y, z), its plane carried on beyond it; the mean for one that stands on edge."""
    a, b, c = corners
    d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2])
    if abs(d) < 1e-9:
        return (a[1] + b[1] + c[1]) / 3
    u = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d
    v = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d
    return u * a[1] + v * b[1] + (1 - u - v) * c[1]


def holds(points, x, z):
    """Whether the convex polygon with corners `points` ((x, z) each) holds the point, its edge included."""
    signs = [(q[0] - p[0]) * (z - p[1]) - (q[1] - p[1]) * (x - p[0]) for p, q in zip(points, points[1:] + points[:1])]
    return all(s >= -1e-6 for s in signs) or all(s <= 1e-6 for s in signs)


def lay_ground_faces(polys, names, pos, nrm, colr, uv_ext, col_ext, src_cols, n_old, lay, skip, redrawn=None, model_y=None, drawn=None):
    """paving-holes-laid: a paving or stone face (material `lay['ground'](name)`, normal y of at least `lay['up']`, not `skip(poly index, first index, corners)`)
    that lies over laid ground (`lay['squares']`, model units) is cut at every laid sample's lines, all its pieces kept; a vertex strictly inside the laid ground
    (`lay['y'](x, z)` a height, not None) takes that height, a vertex on the outline keeps its own (no slit against the ground beside it). Returns {(poly, first
    index): [triangles of vertex ids]}; `pos` gets the new vertices (and the moved heights).

    `redrawn` ({(poly, first index): [triangles]}): faces the importer re-dressed as ground (a rock's top, `flat`), ground whatever their material is
    named: they are laid from these triangles, and what is returned under their key replaces them.

    `model_y`: the height of each of the mesh's own vertices as the model has it. `lay['layer']` speaks in those, and `pos` has been moved since (the
    map's offset, a piece's own lift, the edge's blend): a face is compared where the model has it, whatever height it has been brought to.

    `lay['covered']` gains every square whose middle a laid piece holds (`drawn(poly index, first index)` False: the face is not written, it covers
    nothing): a laid sample left out of it has no ground of the model's and is the game's sheet's (import_letsgo_field.give_back)."""
    redrawn = redrawn or {}
    bounds = square_bounds(lay['squares'])
    ground_v, other_v = set(), set()
    for poly in polys:      # `names` are the model's materials, in their own order: a face list names its own by its number
        (ground_v if lay['ground'](names[poly['material']]) else other_v).update(poly['faces'])
    touched, opened = set(), {}
    layer = lay.get('layer')      # G2: (x, z) -> the height of the face that is the ground there; only it is laid, what lies over it goes
    for pi, poly in enumerate(polys):
        named = lay['ground'](names[poly['material']])
        f = poly['faces']
        for t in range(0, len(f) - 2, 3):
            again = redrawn.get((pi, t))
            if (again is None and not named) or skip(pi, t, (f[t], f[t + 1], f[t + 2])):
                continue
            own = [(pos[v][0], model_y[v], pos[v][2]) for v in f[t:t + 3]] if model_y else None
            shown = drawn is None or drawn(pi, t)
            got, changed = [], False
            for tri in again if again is not None else [(f[t], f[t + 1], f[t + 2])]:
                near = None
                if sum(nrm[v][1] for v in tri) / 3 >= lay['up']:
                    xz = [(pos[v][0], pos[v][2]) for v in tri]
                    near = squares_near(lay['squares'], bounds, xz)
                inside_p, outside_p = split_by_squares(xz, near) if near else ([], [])
                if not inside_p:
                    got.append(tri)
                    continue
                changed = True
                below = []
                if layer:
                    laid_p = []
                    for piece in inside_p:
                        mid = [sum(ws[k] for ws in piece) / len(piece) for k in range(3)]
                        px, py, pz = (sum(mid[k] * pos[tri[k]][a] for k in range(3)) for a in range(3))
                        if own:
                            py = height_on(own, px, pz)
                        at = layer(px, pz)
                        if at is None or py < at - lay['tol']:
                            below.append(piece)      # hidden under the laid ground: left where it is
                        elif py <= at + lay['tol']:
                            laid_p.append(piece)
                    lay['pieces'] = lay.get('pieces', 0) + len(laid_p)
                    inside_p = laid_p
                if shown:
                    laid_xz = [[tuple(sum(ws[k] * pos[tri[k]][a] for k in range(3)) for a in (0, 2)) for ws in piece] for piece in inside_p]
                    for sq in near:
                        mx, mz = float(sq[0] + sq[1]) / 2, float(sq[2] + sq[3]) / 2
                        if any(holds(pts, mx, mz) for pts in laid_xz):
                            lay.setdefault('covered', set()).add(sq)
                for k_p, piece in enumerate(inside_p + outside_p + below):
                    ids = [mix_vertex(tri, ws, pos, nrm, colr, uv_ext, col_ext, src_cols, n_old) for ws in piece]
                    if k_p < len(inside_p) + len(outside_p):
                        touched.update(ids)
                    got.extend((ids[0], ids[k], ids[k + 1]) for k in range(1, len(ids) - 1))
            if changed:
                opened[(pi, t)] = got
    for v in touched:
        if v < n_old and (v not in ground_v or v in other_v):
            continue
        y = lay['y'](pos[v][0], pos[v][2])
        if y is not None:
            pos[v] = (pos[v][0], y, pos[v][2])
    return opened


def keeping(drop, kept):
    """`drop` but for the triangles `kept` names, by what tri_info says of them: (top y, the corners' x, z)."""
    return lambda name, info: (info[2], info[3]) not in kept and drop(name, info)


def cut_owners(owner, polys, n_old, opened, face_cuts, cuts):
    """`owner` (crown_owners) with the corners the cuts added to a crown's faces: each hangs from the trunk its face's old corners hang from."""
    out = dict(owner)
    for faces in (opened, face_cuts, cuts):
        for (pi, t), tris in faces.items():
            trunk = next((owner[v] for v in polys[pi]['faces'][t:t + 3] if v in owner), None)
            if trunk is None:
                continue
            for tri in tris:
                out.update((v, trunk) for v in (tri[0] if faces is cuts else tri) if v >= n_old)
    return out


def clip_below(ys, line):
    """viridian-canopy: the part of a triangle (corner heights `ys`) at or under the height `line`, as one polygon of barycentric weights of its
    corners (the corner itself where it lies under, a new point on the edge where the edge crosses the line), [] when it lies wholly over."""
    out = []
    for i in range(3):
        j = (i + 1) % 3
        wi = tuple(1.0 if q == i else 0.0 for q in range(3))
        wj = tuple(1.0 if q == j else 0.0 for q in range(3))
        if ys[i] <= line:
            out.append(wi)
        if (ys[i] <= line) != (ys[j] <= line):
            k = (line - ys[i]) / (ys[j] - ys[i])
            out.append(tuple((1.0 - k) * wi[q] + k * wj[q] for q in range(3)))
    return [out] if len(out) >= 3 else []


def cut_face_triangles(pieces, corner_ids, mix):
    """The triangles that replace a face cut into `pieces` (polygons of barycentric weights of its corners `corner_ids`): each polygon's vertices are made
    by `mix(corner_ids, weights)` and fanned from its first. None for a face the importer did not cut (`pieces` None): it is left as it is."""
    if pieces is None:
        return None
    tris = []
    for polygon in pieces:
        ids = [mix(corner_ids, w) for w in polygon]
        tris += [(ids[0], ids[k], ids[k + 1]) for k in range(1, len(ids) - 1)]
    return tris


def band_positions(pos, polys, material_names, band, band_ground):
    """D-1016 (b): a vertex used only by faces of materials `band_ground(name)` accepts moves up by band(x, z); a vertex any other material's face
    uses stays."""
    ground_v, other_v = set(), set()
    for poly in polys:
        (ground_v if band_ground(material_names[poly['material']] or '') else other_v).update(poly['faces'])
    return [(x, y + band(x, z), z) if v in ground_v and v not in other_v else (x, y, z) for v, (x, y, z) in enumerate(pos)]


UNDER_RING = 50.0   # SF-5b: model units (half a cell); the ground round a box is read this far outside it


def repaint_under(xz, colours, ground_v, boxes, soil_channel=0, ring=UNDER_RING):
    """SF-5b: the ground under a thing SF-5 took away that lay over it (area_rules.covered_ground, `boxes` (x0, x1, z0, z1) in model units) is
    painted by Let's Go for the thing, and Let's Go never shows it. Where that ground is of a kind (grass, or soil: the vertex's soil weight,
    `soil_channel`, over one half) that no ground round the box is, while all the ground round it is of one kind, each of its vertices takes the
    colour of the nearest ground vertex round the box (`ring` outside it): the ground there reads as the ground round it, not as a patch of a
    second kind (Viridian's lawn under the flower bed in front of the Mart drew a flat green square on the plaza's soil). Ground round the box of
    both kinds, or of the kind under it, is Let's Go's own paint going on under the thing: left as it is.
    xz: (x, z) of every vertex; colours: the vertices' colours (0..255, the model's own); ground_v: the vertices of ground faces.
    Returns (colours, the vertices repainted)."""
    out, done = list(colours), set()
    soil = lambda v: colours[v][soil_channel] / 255.0 > 0.5
    for x0, x1, z0, z1 in boxes:
        inside, round_ = [], []
        for v in ground_v:
            x, z = xz[v]
            if x0 <= x <= x1 and z0 <= z <= z1:
                inside.append(v)
            elif x0 - ring <= x <= x1 + ring and z0 - ring <= z <= z1 + ring:
                round_.append(v)
        kinds = {soil(v) for v in round_}
        if len(kinds) != 1 or not any(soil(v) not in kinds for v in inside):
            continue
        for v in inside:
            near = min(round_, key=lambda u: ((xz[u][0] - xz[v][0]) ** 2 + (xz[u][1] - xz[v][1]) ** 2, u))
            out[v] = colours[near]
            done.add(v)
    return out, done


ISLAND_CELL = 100.0       # lawn-islands-read-as-soil: model units in a cell (importer SCALE 0.01)
ISLAND_CELLS = 12         # ... the most cells one lawn island may have
ISLAND_LAWN = 0.3         # ... a soil weight under this is lawn (the lawn's own are 0.06 to 0.18) ...
ISLAND_SOIL = 0.9         # ... over this, dirt
ISLAND_RING = 0.6         # ... the share of the ring of cells round an island that must be dirt


def soil_said(colr, pos, say):
    """lawn-drawn-bare: the soil weights with FireRed's word over them. `say(x, z)` (tiles): 0, 1 or None (the model's own weight stays)."""
    out = list(colr)
    for v, p in enumerate(pos[:len(out)]):
        said = say(p[0], p[2])
        if said is not None:
            out[v] = said
    return out


def lawn_islands(xz, colours, ground_v, tuft_v, soil_channel=0, cell=ISLAND_CELL):
    """lawn-islands-read-as-soil (Viridian, Routes 3, 4, 14, 22 and 24: grass in flat squares on dirt): the model paints a few cells lawn inside dirt (weights under
    ISLAND_LAWN among weights over ISLAND_SOIL), and with no grass tuft on them the ground's grass picture shows there as a flat lime square with straight edges. A group of
    at most ISLAND_CELLS lawn cells (a cell is lawn when most of its ground vertices are, dirt when most are dirt; 4-neighbours) of which ISLAND_RING of the ring of cells
    round it (8-neighbours) is dirt, and that no grass card (`tuft_v`, the vertices of the grass cards' faces) stands in, takes the dirt weight: each of its ground
    vertices that is lawn, inside the group's cells (their edges too), is written 255 in `soil_channel`. A lawn patch with tufts, or a lawn too large, or one at a
    dirt's edge (a ring mostly of lawn), is Let's Go's own lawn and stays. Returns (colours, the vertices repainted)."""
    where = {}
    for v in ground_v:
        where.setdefault((int(xz[v][0] // cell), int(xz[v][1] // cell)), []).append(v)
    weight = lambda v: colours[v][soil_channel] / 255.0
    lawn = {c for c, vs in where.items() if sum(1 for v in vs if weight(v) < ISLAND_LAWN) * 2 > len(vs)}
    soil = {c for c, vs in where.items() if sum(1 for v in vs if weight(v) > ISLAND_SOIL) * 2 > len(vs)}
    tufted = {(int(xz[v][0] // cell), int(xz[v][1] // cell)) for v in tuft_v}
    out, done, seen = list(colours), set(), set()
    for start in sorted(lawn):
        if start in seen:
            continue
        group, i = [start], 0
        seen.add(start)
        while i < len(group) and len(group) <= ISLAND_CELLS:
            x, z = group[i]
            i += 1
            for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if n in lawn and n not in seen:
                    seen.add(n)
                    group.append(n)
        if len(group) > ISLAND_CELLS:
            while i < len(group):       # (the rest of a large lawn is walked too, so it is not met again as a small group)
                x, z = group[i]
                i += 1
                for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                    if n in lawn and n not in seen:
                        seen.add(n)
                        group.append(n)
            continue
        ring = {(x + dx, z + dz) for x, z in group for dx in (-1, 0, 1) for dz in (-1, 0, 1)} - set(group)
        if sum(1 for c in ring if c in soil) < ISLAND_RING * len(ring) or any(c in tufted for c in group):
            continue
        x0, x1 = min(c[0] for c in group) * cell, (max(c[0] for c in group) + 1) * cell
        z0, z1 = min(c[1] for c in group) * cell, (max(c[1] for c in group) + 1) * cell
        gset = set(group)
        for c in {(x + dx, z + dz) for x, z in group for dx in (-1, 0, 1) for dz in (-1, 0, 1)}:
            for v in where.get(c, ()):
                px, pz = xz[v]
                if x0 <= px <= x1 and z0 <= pz <= z1 and weight(v) < ISLAND_LAWN and (c in gset or c in soil):
                    t = list(out[v])
                    t[soil_channel] = 255
                    out[v] = type(colours[v])(t) if not isinstance(colours[v], list) else t
                    done.add(v)
    return out, done


def two_sided(mat, mask):
    """Whether a material is drawn from both sides: a cut-out (`mask`), a material Let's Go draws unculled (CullMode 2), and a door, doorway,
    gate leaf or cave gate (scenery_kinds.is_door_sheet, BUG-c8f5c8c9), a sheet with no back."""
    return bool(mask or mat['values'].get('CullMode', 0) == 2 or scenery_kinds.is_door_sheet(mat['name']))


@step_clock.tally('convert')
def convert(mdl_path, texdir, out, sky=False, flipv=False, soil_channel=0, moves=(), root=None, clip=None, drop=None, lift=None, water_lift=None, shift=None,
            skip_parts=None, thing_lift=None, is_ground=None, flat=None, bridge=None, bridge_dy=None, stones=None, seat=None, seat_keys=None, soft=None, leave_out=None, bend=None, floor_face=None, collapsed=None, place=None, bridge_move=None, building=False, open_cut=None, cut_ground=None, card_hangs=None, stand=None, authored=None, cut=None, band=None, band_ground=None, lay=None, crowns=True,
            under=None, bridge_band=None, seat_moves_only=False, rock_all=False, water_to=None, water_level=None, tree_clip=None, kept_only=False,
            say=None, shade=False):
    """cut(material, ((x, z) of the three corners in model units)) -> None (the face is drawn whole) or the polygons of it to draw, each a list of
    barycentric weights of the corners ([] draws none): the face is replaced by those pieces, their vertices made between the corners' own
    (position, normal, pictures, colour). The face is asked only when `drop` has kept it (vermilion-canal-over-land-row14: tile_clip.clip_to_cells).
    shade: an object standing under an open sky (a boat): its materials take Let's Go's own object shading (`object_toon`) and say their
    own switches, values and colours (`lg_world`, where AutoShadow and a window's pane are read).
    rock_all: every rock and cliff face wears its side picture (a foreign rock stood on a stone cell, M-6).
    moves: [(xmin, xmax, zmin, zmax, dx, dz)] in model units, applied to building-material
    vertices inside the rectangle (aligns each building to its FireRed footprint).
    skip_parts: {(group index, lowest vertex of a connected part)}: those parts are not drawn (SF-4, SF-5: a building
    with no FireRed entry, a thing standing on a cell one walks on).
    shift: {(group index, lowest vertex of a connected part): (dx, dz) in model units} (world_fit.fit_moves): each
    part named moves as one (buildings onto their doors' entry tiles, signs onto FireRed's sign cells).
    seat, seat_keys: the model's own ground (model units) and the shifted parts that stand on it (the signs): see `apply_shift`.
    flat(name, (centroid x, z, top y, corners), normal y): called for a triangle of a cliff or rock material; True lays the
    triangle's ground picture, not its face's (S-16: a cell one walks on never wears a cliff's face).
    water_level (rule P, vp-pond-level): level_at(x, z) -> where the model's own lake stands at that place (model units; None: nowhere in particular): each part of the lake is put on it, up as well as down, its waves above it as they were.
    water_to (BUG-18d92d0a): the level (model units) the model's own sea body is set on, its lowest vertex there; wins over water_lift.
    water_lift (SF-9h): the height (model units) a model's own water body takes in place of `lift`'s (the sea is the datum).
    thing_lift, is_ground: with both, an object that is not ground (a tree, a rock, a building: some material of it
    is not `is_ground(name)`) moves further by thing_lift(x, z) at its middle, where the ground itself was reshaped
    (the ground is never moved by it: its triangles there are `drop`ped and drawn by the game from the height map).
    bridge, bridge_dy: with both, an object one material of which is a bridge's (`bridge(name)`) moves by `bridge_dy` (model units)
    whatever `lift` and `thing_lift` say there: a bridge keeps its own heights and moves with its map as a whole (CE-3).
    bridge_band(x, z): with `lift`, `bridge` and `bridge_dy`, every vertex of such an object moves further by it (model units: x, z the vertex's own):
    the walk's change there that the map's seams made (CE-3c, import_letsgo_field.seam_fields), so the deck stays the walk one walks on.
    band, band_ground: with both (D-1016, SW-15), a vertex used only by faces of materials `band_ground(name)` accepts (ground, paving, grass, soil
    pieces) moves further up by band(x, z) (model units: x, z the vertex's own, model units): the blend the height map gets over the last tiles of
    a map's edge (import_letsgo_field.blend_at), so a piece meets the neighbour at the edge by the same offset as the ground the game draws.
    bend(x, z, y, is_floor_vertex) -> y, floor_face(material, normal y): with thing_lift and is_ground, the parts made only of ground
    materials (a cave's floor and walls) are bent vertex by vertex (model units), never dropped and never moved whole (MC-10).
    collapsed(material, normal y, a, b, c) (bent corners, model units): True for a wall triangle the bend laid flat on the floor, which is
    then not drawn (it would only lie in the floor's own plane and flicker with it).
    leave_out(material): True for a material that is not drawn at all (MC-5: a cave's rock-edge cards).
    soft(name): True for a material that is blended by its vertex alpha, not cut out (MC-5: a cave's light cards).
    root: (tx, tz, scale) wraps the scene so model units land on FireRed tile coordinates.
    bridge_move: with `bridge`, (dx, dz) in model units: every object one material of which is a bridge's moves by it before anything else
    (Route 24: Nugget Bridge is drawn by two models of one Let's Go frame, each registered at a root of its own; the second model's bridge pieces
    are moved onto the first model's root so that the two halves are one bridge, C37).
    stand(x, z): with `lift`, the height (model units) of the ground the game draws under (x, z): each tree, hedge and boulder is set down
    on it by its foot, whatever `lift` and `thing_lift` say for it (C39, `standing_seats`). A card of a tree mesh with no trunk is not set down
    by its foot: `authored(x, z)`, the height (model units) of the model's own ground there (None where it draws none), is what it keeps its height
    over, so the cards of a grove land and stay as the model has them (a mesh of such cards with no `authored` or no ground stops with CardNoGround).
    `stand` may answer None at a place: a piece whose foot stands there is not set down (scenery_kinds.standing_seats). seat_moves_only (C39b):
    only the parts a seat moves are written from the 32-bit places the feet are measured at; every other vertex keeps its own place, byte for
    byte what the file holds without `stand`.
    building: True for the scene of one building (a house, a Center, a gym): its materials carry `building` and the cutaway rule is the building's (cutaway.rs).
    place: ((x, y, z) in model units, yaw in radians about the vertical axis): the whole scene is turned by the yaw about its own origin and
    then moved there, inside `root` (V-1: the S.S. ANNE's model, made in a frame of its own, stands at Vermilion's pier).
    under: [(x0, x1, z0, z1)] in model units, the boxes of the things SF-5 took away that lay over the ground (SF-5b, area_rules.covered_ground):
    the ground faces' vertices under them are repainted as the ground round them where `repaint_under` says (before any cut reads a colour).
    kept_only: (a fill's thing) a group `skip_parts` takes from is cut to its kept parts before anything is walked or written (`kept_submesh`); only
    root, skip_parts, lift, stand, authored, soft, place, rock_all, crowns and tree_clip (it reads one triangle) go with it."""
    if kept_only:
        other = (clip, shift, thing_lift, bridge, bridge_dy, bridge_move, bridge_band, water_lift, water_to, water_level, band, bend, under, flat, open_cut,
                 cut, lay, drop, collapsed)
        if moves or seat_moves_only or any(x is not None for x in other):
            raise ValueError('kept_only: an argument that reads the parts taken away')
    choose_ = (lambda *a: choose(*a, rock_all=True)) if rock_all else choose
    m = load_model(mdl_path)
    g = GLB()
    bones = m['bones']
    for b in bones:
        node = dict(name=b['name'])
        if any(b['trans']): node['translation'] = list(b['trans'])
        if any(b['rot']): node['rotation'] = quat_xyz(*b['rot'])
        if tuple(b['scale']) != (1, 1, 1): node['scale'] = list(b['scale'])
        g.j['nodes'].append(node)
    for i, b in enumerate(bones):
        if b['parent'] < 0 or b['parent'] >= len(bones) or b['parent'] == i:
            g.j['scenes'][0]['nodes'].append(i)
        else:
            g.j['nodes'][b['parent']].setdefault('children', []).append(i)
    skipped = set()
    own = building_groups(bones, m['groups'], m['meshes'], m['materials']) if (open_cut or lay) else set()
    drop_all = drop
    for gi, grp in enumerate(m['groups']):
        bone = bones[grp['bone']] if grp['bone'] < len(bones) else None
        if bone and not sky and bone['name'].startswith('sky'):
            continue
        mesh = m['meshes'][grp['mesh']]
        n, cols = decoded(mesh)
        # A group every part of which is taken away (a fill keeps a few parts of a whole Let's Go model: SF-4, SF-5) draws nothing: it is
        # passed over here instead of being worked through to an empty mesh (the fills' converts were most of a map's time).
        if skip_parts and any(k[0] == gi for k in skip_parts) and all((gi, min(c)) in skip_parts for c in mesh_parts(mesh, len(cols[0]))):
            continue
        skip_here, source, keep, source_mask = skip_parts, None, None, None
        if kept_only and skip_parts and any(k[0] == gi for k in skip_parts):
            full_cols = cols
            mesh, cols, source, keep, source_mask = kept_submesh(m, mesh, cols, gi, skip_parts, texdir, soil_channel, crowns,
                                                              f'{os.path.basename(mdl_path)} mesh {grp["mesh"]}')
            n, skip_here = len(keep), None
        pos = [tuple(v[:3]) for v in cols[0]]
        if clip:
            xs = [p[0] for p in pos]; zs = [p[2] for p in pos]
            if max(xs) < clip[0] or min(xs) > clip[1] or max(zs) < clip[2] or min(zs) > clip[3]:
                continue
        close_roof_panes(m, mesh, pos, cols)
        mat_names = {m['materials'][p['material']]['name'] for p in mesh['polys']}
        if moves and mat_names and all(any(k in n for k in BUILDING_MATS) for n in mat_names):
            moved = []
            for x, y, z in pos:
                for x0, x1, z0, z1, dx, dz in moves:
                    if x0 <= x <= x1 and z0 <= z <= z1:
                        x, z = x + dx, z + dz
                        break
                moved.append((x, y, z))
            pos = moved
        if bridge_move and bridge is not None and any(bridge(m['materials'][poly['material']]['name'] or '') for poly in mesh['polys']):
            owner_b = {}
            for ci, comp in enumerate(mesh_parts(mesh, len(pos))):
                for v in comp:
                    owner_b[v] = ci
            moved_b = {owner_b[v] for poly in mesh['polys'] if bridge(m['materials'][poly['material']]['name'] or '') for v in poly['faces']}
            pos = [(x + bridge_move[0], y, z + bridge_move[1]) if owner_b.get(v) in moved_b else (x, y, z) for v, (x, y, z) in enumerate(pos)]
        if shift:
            pos = apply_shift(pos, mesh_parts(mesh, len(pos)), gi, shift, seat, seat_keys)
        pos_in = pos      # C39b (seat_moves_only): the places a part no seat moves keeps
        if stand is not None:
            pos = [(f32(x), f32(y), f32(z)) for x, y, z in pos]      # C39: the places the file keeps, so a foot is measured where it is drawn
        # C39: a tree, hedge or boulder is never cut (Q1, 12-08): each standing triangle's `drop` is told the place of its piece's foot (a crown's:
        # its trunk's), model units before any move, so the model whose side of a seam holds the foot draws the piece whole and the other none.
        whole_at = {}
        drawn_pieces = None
        drop = drop_all
        if drop is not None or stand is not None:
            gone0 = set()
            if skip_here and any(k[0] == gi for k in skip_here):
                for comp in mesh_parts(mesh, len(pos)):
                    if (gi, min(comp)) in skip_here:
                        gone0.update(comp)
            tris0, tris0_slim = narrowed_standing(m, mesh, gone0, leave_out)
            # The tree each crown part hangs from: decided once from the file's own places (tree_crowns), never from where it is drawn.
            owner = crown_owners(m, mesh, f'{os.path.basename(mdl_path)} mesh {grp["mesh"]}')
            pieces0 = scenery_kinds.standing_pieces(tris0_slim, lambda v: pos[v], owner)
            feet0 = scenery_kinds.piece_feet(pieces0)
            # Q1: and the middle of its piece (a crown's: of its trunk's), the place SF-5 judges a tree by when its foot stands on the edge of a cell.
            centre0 = {}
            for pc in pieces0:
                base = pc if pc['foot'] is not None else pieces0[pc['follows']]
                vs = base['verts']
                mid = (sum(cols[0][v][0] for v in vs) / len(vs), sum(cols[0][v][2] for v in vs) / len(vs))
                for v in pc['verts']:
                    centre0[v] = mid
            for _, _, tri, key in tris0:
                fv = feet0[tri[0]]
                whole_at[key] = (cols[0][fv][0], cols[0][fv][2]) + centre0[tri[0]]
            # The feet are of the triangles drawn (a part taken away, or a triangle dropped, is not what a piece stands on).
            drawn = [x for x in tris0 if drop is None or not drop(x[0], tri_info(cols, x[2], whole_at.get(x[3])))]
            drawn_v = {v for x in drawn for v in x[2]}
            trunk_of = scenery_kinds.trunk_pieces(pieces0)
            # A crown that is drawn over a trunk that would go whole: the tree is seen, so it keeps both.
            bare = {trunk_of[owner[v]] for v in drawn_v if v in owner and owner[v] in trunk_of} - {trunk_of[v] for v in drawn_v if v in trunk_of}
            if bare:
                stay = [x for x in tris0 if trunk_of.get(x[2][0]) in bare]
                drop = keeping(drop, {(i[2], i[3]) for i in (tri_info(cols, x[2], whole_at.get(x[3])) for x in stay)})
                drawn += stay
                drawn_v.update(v for x in stay for v in x[2])
            if stand is not None or lift is not None:
                drawn_pieces = scenery_kinds.standing_pieces([x[:3] for x in drawn], lambda v: pos[v],
                                                             scenery_kinds.owners_on(owner, trunk_of, drawn_v))
        bent_all = False
        if lift is not None:
            # Each object (vertices joined by faces) moves up or down as one, by the ground change under its
            # middle, so a tree across a step is set down whole rather than sheared (BL-3047 option B).
            comps = mesh_parts(mesh, len(pos))
            owner = [0] * len(pos)
            for ci, comp in enumerate(comps):
                for v in comp:
                    owner[v] = ci
            sums = {}
            at = pos_in if seat_moves_only else pos      # C39b: a part no seat moves is moved as it is without `stand`
            for ci, comp in enumerate(comps):
                sx = sz = 0.0
                for v in comp:
                    sx += at[v][0]
                    sz += at[v][2]
                sums[ci] = (sx, sz, len(comp))
            dy = {r: lift(sx / k, sz / k) for r, (sx, sz, k) in sums.items()}
            bent = set()
            if thing_lift is not None and is_ground is not None:
                solid = set()
                for poly in mesh['polys']:
                    if not is_ground(m['materials'][poly['material']]['name'] or ''):
                        solid.update(owner[v] for v in poly['faces'])
                for r in solid:
                    sx, sz, k = sums[r]
                    dy[r] += thing_lift(sx / k, sz / k)
                if bend is not None:
                    bent = set(range(len(comps))) - solid
            exact = {}
            seated = set()
            if stand is not None:
                try:
                    scenery_kinds.FOLDED[0] = 0
                    seats, exact, clash = scenery_kinds.standing_seats(drawn_pieces, pos, comps, stand, authored)
                except scenery_kinds.CardNoGround as e:
                    tx_, tz_, sc_ = root if root else (0.0, 0.0, 1.0)
                    raise scenery_kinds.CardNoGround(e.x, e.z, e.why, f'; node {os.path.basename(mdl_path)} mesh {grp["mesh"]} (group {gi}), '
                                                     f'cell ({round(e.x * sc_ + tx_)}, {round(e.z * sc_ + tz_)})') from None
                dy.update(seats)
                if scenery_kinds.FOLDED[0]:
                    FOLD_LINES.append(fold_line(os.path.basename(out), gi, scenery_kinds.FOLDED[0]))
                scenery_kinds.refuse_clash(clash, f'{os.path.basename(out)}, group {gi}', root)
                seated = set(seats)
            if drawn_pieces is not None:
                # Q1 (BUG-85342e11): a piece the seat leaves moves whole, as the part that holds its foot (its crown with it).
                whole, clash = scenery_kinds.whole_moves(drawn_pieces, comps, dy, seated)
                scenery_kinds.refuse_clash(clash, f'{os.path.basename(out)}, group {gi} (moved whole)')
                dy.update(whole)
            bridged = set()
            if bridge is not None and bridge_dy is not None:
                for poly in mesh['polys']:
                    if bridge(m['materials'][poly['material']]['name'] or ''):
                        for r in {owner[v] for v in poly['faces']}:
                            dy[r] = bridge_dy
                            bridged.add(r)
                exact = {v: y for v, y in exact.items() if owner[v] not in bridged}      # a bridge's own rule holds its parts
                seated -= bridged
            if water_lift is not None or water_to is not None or water_level is not None:
                # SF-9h: a model's own water body (a sea sheet of its mesh) stays at the datum while the rest of the model takes `lift`.
                # BUG-18d92d0a: with `water_to` the body is put ON that level instead (its lowest vertex there, the waves above it as they were).
                body = [poly for poly in mesh['polys'] if scenery_kinds.is_water(m['materials'][poly['material']]['name'] or '')
                        and (m['materials'][poly['material']].get('shader') or '').startswith('FieldWaterShader0')]
                to_sheet = water_lift
                if water_to is not None and body:
                    to_sheet = water_to_shift([pos[v][1] for poly in body for v in poly['faces']], water_to)
                for poly in body:
                    for r in {owner[v] for v in poly['faces']}:
                        if to_sheet is not None:
                            dy[r] = to_sheet
                if water_to is None and water_level is not None and body:
                    verts_ = {}
                    for poly in body:
                        for v in poly['faces']:
                            verts_.setdefault(owner[v], set()).add(v)
                    extra_ = lake_shifts({r: [pos[v][1] for v in vs] for r, vs in verts_.items()}, {r: dy[r] for r in verts_},
                                         {r: (sum(pos[v][0] for v in vs) / len(vs), sum(pos[v][2] for v in vs) / len(vs)) for r, vs in verts_.items()}, water_level)
                    for r, d_ in extra_.items():
                        dy[r] += d_
            floor_v = set()
            if bent and floor_face is not None:
                nv = cols.get(1)
                for poly in mesh['polys']:
                    f = poly['faces']
                    name = m['materials'][poly['material']]['name'] or ''
                    for t in range(0, len(f) - 2, 3):
                        ny = sum(abs(nv[u][1]) / (math.sqrt(sum(c * c for c in nv[u])) or 1) for u in f[t:t + 3]) / 3 if nv else 1.0
                        if floor_face(name, ny):
                            floor_v.update(f[t:t + 3])
            bent_all = bool(bent)
            if seat_moves_only and not bent:
                SEATED[0] += len(seated)
                pos = [pos[v] if owner[v] in seated else pos_in[v] for v in range(len(pos))]      # C39b: only a seated part from the 32-bit places
            pos = bent_positions(pos, owner, dy, bent, bend, floor_v,
                                 [poly['faces'][t:t + 3] for poly in mesh['polys'] for t in range(0, len(poly['faces']) - 2, 3)]) if bent else [(x, exact[v] if v in exact else y + dy[owner[v]], z)
                                                                                    for v, (x, y, z) in enumerate(pos)]
            if bridge_band is not None and bridged:
                # CE-3c: a bridge moves further by the walk's change under each of its vertices (the seams' blend and easing): its deck stays the walk
                pos = [(x, y + bridge_band(x, z), z) if owner[v] in bridged else (x, y, z) for v, (x, y, z) in enumerate(pos)]
        elif seat_moves_only:
            pos = pos_in      # C39b: nothing seated without a lift
        if band is not None and band_ground is not None:
            pos = band_positions(pos, mesh['polys'], [mt['name'] for mt in m['materials']], band, band_ground)
        nrm = []
        for v in cols.get(1, [(0, 1, 0)] * n):
            l = math.sqrt(v[0] ** 2 + v[1] ** 2 + v[2] ** 2) or 1
            nrm.append((v[0] / l, v[1] / l, v[2] / l))
        colr = [c[soil_channel] / 255.0 for c in cols.get(7, [(0, 0, 0, 0)] * n)]
        if under and 7 in cols:
            # SF-5b: the ground a taken-away bed lay over wears the paint of the ground round it (a copy: `decoded` keeps the mesh's own)
            ground_v = sorted({i for poly in mesh['polys'] if (m['materials'][poly['material']]['shader'] or '').startswith('FieldGroundShader')
                               for i in poly['faces']})
            painted, repainted = repaint_under([(c[0], c[2]) for c in cols[0]], cols[7], ground_v, under, soil_channel)
            if repainted:
                cols = dict(cols)
                cols[7] = painted
                colr = [c[soil_channel] / 255.0 for c in cols[7]]
        if 7 in cols and source is None:      # (a kept sub-mesh wears the paint its whole mesh took)
            # lawn-islands-read-as-soil: a few lawn cells inside dirt that no grass card stands in read as the dirt round them (a copy: `decoded` keeps the mesh's own)
            shader_of = lambda poly: m['materials'][poly['material']]['shader'] or ''
            ground_i = sorted({i for poly in mesh['polys'] if shader_of(poly).startswith('FieldGroundShader') for i in poly['faces']})
            tuft_i = sorted({i for poly in mesh['polys'] if shader_of(poly).startswith(('FieldGrassShader', 'FieldEncGrassShader')) for i in poly['faces']})
            painted, islands = lawn_islands([(c[0], c[2]) for c in cols[0]], cols[7], ground_i, tuft_i, soil_channel)
            if islands:
                cols = dict(cols)
                cols[7] = painted
                colr = [c[soil_channel] / 255.0 for c in cols[7]]
        if say and 7 in cols:      # lawn-drawn-bare: the last word on each ground vertex is FireRed's cell's
            colr = soil_said(colr, pos, say)
        tree_v = [i for poly in mesh['polys'] if (m['materials'][poly['material']]['shader'] or '').startswith('FieldTreeShader') for i in poly['faces']]
        if tree_v and source is not None:
            nrm = kept_canopy_normals(pos, nrm, sorted(set(tree_v)), source, keep, full_cols, lift, stand)
        elif tree_v:
            # S-9: the canopy normals depend on the positions only through their differences (a lift moves a whole
            # object), so a mesh converted again with its parts at the same relative places gets them from the first.
            y0 = pos[0][1] if pos else 0.0
            key = (id(mesh), tuple((round(x, 5), round(y - y0, 5), round(z, 5)) for x, y, z in pos), tuple(nrm[:64]))
            got = _CANOPY.get(key)
            if got is None:
                got = _CANOPY[key] = canopy_normals(pos, nrm, tree_v)
            nrm = got
        # S-16 (Route 3): a triangle of a cliff or rock material that the fit turned into ground one walks on takes the ground
        # picture BY WORLD POSITION (a top-down mapping of the ground, tiled in world units), never its own picture
        # stretched along the slope it was a face of: it gets vertices of its own, standing up, with planar coordinates.
        gone = set()
        if skip_here and any(k[0] == gi for k in skip_here):
            for comp in mesh_parts(mesh, len(pos)):
                if (gi, min(comp)) in skip_here:
                    gone.update(comp)
        flagged = {}
        uv_ext = {3: [], 4: []}
        nrm = list(nrm)           # (the canopy cache's lists are shared: never grown in place)
        colr = list(colr)
        n_old = len(pos)
        ground_near = None
        col_ext = []              # the colour of each vertex added after the mesh's own
        beside = {}               # a vertex added for a face turned into ground -> the ground vertex it takes its light from
        if flat is not None:
            per_unit = _picture_per_unit(m, mesh, cols)
            for pi, poly in enumerate(mesh['polys']):
                shader_p = m['materials'][poly['material']]['shader'] or ''
                if not shader_p.startswith(('FieldCliffShader', 'FieldRockShader')) or shader_p in SKIP_SHADERS:
                    continue
                f = poly['faces']
                for t in range(0, len(f) - 2, 3):
                    a, b2, c = f[t], f[t + 1], f[t + 2]
                    if a in gone:
                        continue
                    info = tri_info(cols, (a, b2, c), whole_at.get((pi, t)))
                    if drop is not None and drop(m['materials'][poly['material']]['name'] or '', info):
                        continue
                    if flat(m['materials'][poly['material']]['name'] or '', info[:2], (nrm[a][1] + nrm[b2][1] + nrm[c][1]) / 3):
                        ids = []
                        for v in (a, b2, c):
                            ids.append(len(pos))
                            pos.append(pos[v])
                            nrm.append((0.0, 1.0, 0.0))
                            colr.append(colr[v])
                            col_ext.append((1.0, 1.0, 1.0, 1.0))
                            uv = (cols[0][v][0] * per_unit, cols[0][v][2] * per_unit)
                            for k in uv_ext:
                                uv_ext[k].append(uv)
                        if ground_near is None:
                            ground_near = _ground_lookup(m, mesh, cols, colr[:n_old])
                        flagged[(pi, t)] = (tuple(ids), ground_near(info[0], info[1]))
                        nv = ground_near(info[0], info[1], True)
                        if nv:
                            for i in ids:
                                beside[i] = nv[2]
                        if nv and 7 in cols:
                            # the new vertices wear the colour (tint, shade) of the ground beside them, not plain white
                            for i in ids:
                                col_ext[i - n_old] = tuple(x / 255.0 for x in cols[7][nv[2]])
        # S-24: where a ground face's grass/soil weight crosses one half inside it, the face is CUT along that line (the corners
        # there are new vertices, their position, normal, pictures and colour taken between the two ends), each piece wearing the
        # picture of its own side: never the whole face one picture or the other, which drew sawtooth wedges along the edge.
        cuts = {}
        src_cols = {k: cols.get(k) for k in (1, 3, 4, 7)}
        def _between(v0, v1, tt):
            i = len(pos)
            pos.append(tuple(pos[v0][q] + tt * (pos[v1][q] - pos[v0][q]) for q in range(3)))
            nv = tuple(nrm[v0][q] + tt * (nrm[v1][q] - nrm[v0][q]) for q in range(3))
            ln = math.sqrt(sum(x * x for x in nv)) or 1.0
            nrm.append(tuple(x / ln for x in nv))
            colr.append(0.5)
            for k in uv_ext:
                tab = src_cols[k] or src_cols[3]
                if tab:
                    u0, u1_ = tab[v0], tab[v1]
                    uv_ext[k].append((u0[0] + tt * (u1_[0] - u0[0]), u0[1] + tt * (u1_[1] - u0[1])))
                else:
                    uv_ext[k].append((0.0, 0.0))
            if src_cols[7]:
                c0, c1 = src_cols[7][v0], src_cols[7][v1]
                col_ext.append(tuple((c0[q] + tt * (c1[q] - c0[q])) / 255.0 for q in range(4)))
            else:
                col_ext.append((1.0, 1.0, 1.0, 1.0))
            return i
        for pi, poly in enumerate(mesh['polys']):
            if SMOOTH_GROUND or not (m['materials'][poly['material']]['shader'] or '').startswith('FieldGroundShader'):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                tri = (f[t], f[t + 1], f[t + 2])
                if tri[0] in gone or (pi, t) in flagged:
                    continue
                w = [colr[v] for v in tri]
                hi = [x > 0.5 for x in w]
                if all(hi) or not any(hi):
                    continue
                lone = next(q for q in range(3) if hi.count(hi[q]) == 1)
                a, b2, c = tri[lone], tri[(lone + 1) % 3], tri[(lone + 2) % 3]
                cut_at = lambda u, v: _between(u, v, (0.5 - colr[u]) / (colr[v] - colr[u]))
                e1, e2 = cut_at(a, b2), cut_at(a, c)
                side = 1.0 if hi[lone] else 0.0
                cuts[(pi, t)] = [((a, e1, e2), side), ((e1, b2, c), 1.0 - side), ((e1, c, e2), 1.0 - side)]
        # The opening of a ladder that left its place (open_cut, squares in model units): the model's ground is cut along that shape exactly, the
        # corners of the pieces new vertices (position, normal, soil weight, pictures and colour taken between the three corners by the weights).
        opened = {}
        flag_cut = {}      # a re-dressed face's pieces after the opening is cut out of it
        if open_cut and cut_ground is not None and gi not in own:      # BUG-16feee5f: never a building's own mesh
            open_bounds = square_bounds(open_cut)
            def _mix(tri, ws):
                return mix_vertex(tri, ws, pos, nrm, colr, uv_ext, col_ext, src_cols, n_old)
            for pi, poly in enumerate(mesh['polys']):
                mat_name = m['materials'][poly['material']]['name'] or ''
                f = poly['faces']
                card = is_cut_card(m['materials'][poly['material']])
                middles = card_middles([(f[t], f[t + 1], f[t + 2]) for t in range(0, len(f) - 2, 3)], lambda v: (pos[v][0], pos[v][2])) if card else None
                hung = hung_cards([(f[t], f[t + 1], f[t + 2]) for t in range(0, len(f) - 2, 3)], middles, lambda v: pos[v], open_cut, card_hangs) if card and card_hangs else set()
                for t in range(0, len(f) - 2, 3):
                    tri = (f[t], f[t + 1], f[t + 2])
                    if tri[0] in gone:
                        continue
                    if not cut_ground(mat_name, sum(nrm[v][1] for v in tri) / 3):
                        continue
                    xz = [(pos[v][0], pos[v][2]) for v in tri]
                    near = squares_near(open_cut, open_bounds, xz)
                    goes = card and middles[t // 3] in hung      # (a hung card goes whole, its triangles outside the squares too)
                    if not near and not goes:
                        continue
                    pieces, changed = ([], True) if goes else card_cut(xz, near, middles[t // 3]) if card else cut_outside_squares(xz, near)
                    if not changed:
                        continue
                    if (pi, t) in flagged or (pi, t) in cuts:
                        # A face the import re-cuts (soil split: `cuts`, each piece with its side) or re-dresses (`flagged`: new ground vertices) is drawn by
                        # its own branch below: the opening is cut out of each of ITS pieces, never out of the model's face it replaced.
                        _cut_piece = lambda tri3: cut_piece_triangles(tri3, pos, open_cut, lambda tr, ws: _mix(tr, ws))
                        if (pi, t) in cuts:
                            cuts[(pi, t)] = [(piece, side) for (tri3, side) in cuts[(pi, t)] for piece in _cut_piece(tri3)]
                        else:
                            flag_cut[(pi, t)] = _cut_piece(flagged[(pi, t)][0])
                        continue
                    out_tris = []
                    for piece in pieces:
                        ids = [_mix(tri, ws) for ws in piece]
                        out_tris.extend((ids[0], ids[k], ids[k + 1]) for k in range(1, len(ids) - 1))
                    opened[(pi, t)] = out_tris
        # A face the importer cuts (`cut`): its pieces' vertices are made between the corners', as the ground cuts above are.
        face_cuts = {}
        if cut is not None:
            def _mix_cut(corner_ids, w):
                return mix_vertex(corner_ids, w, pos, nrm, colr, uv_ext, col_ext, src_cols, n_old)
            for pi, poly in enumerate(mesh['polys']):
                name = m['materials'][poly['material']]['name'] or ''
                f = poly['faces']
                for t in range(0, len(f) - 2, 3):
                    a, b2, c = f[t], f[t + 1], f[t + 2]
                    if a in gone or (pi, t) in flagged or (pi, t) in cuts or (pi, t) in opened or scenery_kinds.standing_piece(name) is not None:      # a tree, hedge or boulder is never cut (by material: also one of a skipped shader)
                        continue
                    # a cut that is by height too (cave_plan.model_cut) is told each corner's height
                    corners = tuple((cols[0][v][0], cols[0][v][1], cols[0][v][2]) if getattr(cut, 'heights', False) else (cols[0][v][0], cols[0][v][2]) for v in (a, b2, c))
                    if drop is not None and drop(name, tri_info(cols, (a, b2, c), None)):      # what `drop` is told everywhere else (tri_info)
                        continue
                    pieces = cut(name, corners)
                    if pieces is None:
                        continue
                    face_cuts[(pi, t)] = cut_face_triangles(pieces, (a, b2, c), _mix_cut)
        if tree_clip is not None:
            # viridian-canopy: a trunk triangle that runs from under the crown to above it is cut at the line `tree_clip(material, tri_info)` names
            # (model units; None: whole): the part under the line is drawn, its new corners made between the old ones (picture and colour carried).
            for pi, poly in enumerate(mesh['polys']):
                name = m['materials'][poly['material']]['name'] or ''
                f = poly['faces']
                for t in range(0, len(f) - 2, 3):
                    a, b2, c = f[t], f[t + 1], f[t + 2]
                    if a in gone or (pi, t) in face_cuts or (pi, t) in flagged or (pi, t) in cuts or (pi, t) in opened:
                        continue
                    info = tri_info(cols, (a, b2, c), whole_at.get((pi, t)))
                    if drop is not None and drop(name, info):
                        continue
                    line = tree_clip(name, info)
                    if line is None:
                        continue
                    pieces = clip_below([cols[0][a][1], cols[0][b2][1], cols[0][c][1]], line)
                    face_cuts[(pi, t)] = cut_face_triangles(pieces, (a, b2, c), lambda ids, w: mix_vertex(ids, w, pos, nrm, colr, uv_ext, col_ext, src_cols, n_old))
        if lay is not None and lay['squares']:
            # paving-holes-laid (lay_ground_faces): the paving over laid ground is cut at every laid sample's lines and laid on the walked height
            # a face re-dressed as ground is laid with the rest (its triangles, as the open cut left them)
            redressed = {k: flag_cut.get(k, [v[0]]) for k, v in flagged.items() if scenery_kinds.standing_piece(m['materials'][mesh['polys'][k[0]]['material']]['name'] or '') is None}
            # so is a ground face the cut has opened: what the cut left of it lies over the laid samples beside its outline, and left out there the game's
            # sheet was given those samples and drawn in the same place (Route 9: 732 of them)
            trimmed = {k: v for k, v in opened.items() if lay['ground'](m['materials'][mesh['polys'][k[0]]['material']]['name'] or '')}
            laid = lay_ground_faces(mesh['polys'], [mt['name'] or '' for mt in m['materials']], pos, nrm, colr, uv_ext, col_ext, src_cols, n_old, lay,
                                    lay_skips(gi, own, gone, {}, cuts, {}), {**trimmed, **redressed}, [v[1] for v in cols[0]],
                                    lambda pi, t: drop is None or not drop(m['materials'][mesh['polys'][pi]['material']]['name'] or '',
                                                                           tri_info(cols, tuple(mesh['polys'][pi]['faces'][t:t + 3]), whole_at.get((pi, t)))))
            flag_cut.update((k, laid.pop(k)) for k in redressed.keys() & laid.keys())
            opened.update(laid)
        if stones is not None:
            # maps-one-by-one-ground (hole_lay.stone_lay): the road's stepping stones stay over the ground the game redraws
            opened.update(lay_ground_faces(mesh['polys'], [mt['name'] or '' for mt in m['materials']], pos, nrm, colr, uv_ext, col_ext, src_cols, n_old, stones,
                                           lambda pi, t, tri: tri[0] in gone or (pi, t) in flagged or (pi, t) in cuts or (pi, t) in opened))
        pa = g.acc(pos, 'VEC3', minmax=True)
        na = g.acc(nrm, 'VEC3')
        mask = light_mask(m, mesh, cols, texdir) if source is None else source_mask
        colours = [tuple(x / 255.0 for x in c) for c in cols[7]] if 7 in cols else ([(1.0, 1.0, 1.0, 1.0)] * n if mask else None)
        if colours is not None and len(pos) > n_old:
            colours = colours + col_ext
        if mask:
            colours = [(c[0] * mask.get(beside.get(v, v), 1.0), c[1] * mask.get(beside.get(v, v), 1.0), c[2] * mask.get(beside.get(v, v), 1.0), c[3])
                       for v, c in enumerate(colours)]
        if colours is not None:
            # S-27: a tree drawn from its colour ramp (shaders 04 and 05) takes no colour from its vertices: Let's Go keeps something else there
            # (up to 58% of a sapling's vertices are black with alpha 0), and multiplied in they drew black shards on the leaves.
            ramp_v = {i for poly in mesh['polys'] if (m['materials'][poly['material']]['shader'] or '') in ('FieldTreeShader04', 'FieldTreeShader05')
                      for i in poly['faces']}
            if ramp_v:
                colours = [(1.0, 1.0, 1.0, 1.0) if v in ramp_v else c for v, c in enumerate(colours)]
            # D-505 (Route 3's black patches on its bushes): the same holds for every other tree shader. A vertex of a tree that Let's Go
            # keeps black with alpha 0 holds nothing to paint (alpha 0 is "unused", never "paint it black"): it is left white, so no
            # leaf wears a black shard whichever tree shader draws it.
            tree_v = {i for poly in mesh['polys'] if (m['materials'][poly['material']]['shader'] or '').startswith('FieldTreeShader')
                      for i in poly['faces']}
            if tree_v:
                colours = [(1.0, 1.0, 1.0, 1.0) if v in tree_v and c[3] < 0.02 and max(c[:3]) < 0.02 else c for v, c in enumerate(colours)]
        ca = g.acc(colours, 'VEC4') if colours is not None else None
        u1 = g.acc([tuple(u[:2]) if not flipv else (u[0], 1 - u[1]) for u in cols[4]] + uv_ext[4], 'VEC2') if 4 in cols else None
        uv_acc = {}
        def uva(t):
            if t not in uv_acc:
                src = list(cols.get(t) or cols.get(3) or [(0, 0)] * n) + uv_ext.get(t, uv_ext[3])
                uv_acc[t] = g.acc([(u[0], 1 - u[1] if flipv else u[1]) for u in src], 'VEC2')
            return uv_acc[t]
        prims = {}
        soil_layer = {}
        for pi, poly in enumerate(mesh['polys']):
            mat = m['materials'][poly['material']]
            shader = mat['shader'] or ''
            if shader in SKIP_SHADERS or (leave_out and leave_out(mat)):
                skipped.add(mat['name']); continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                a, b2, c = f[t], f[t + 1], f[t + 2]
                if a in gone:
                    continue
                # drop(material, tri_info) in model units, before any move.
                if drop is not None and drop(mat['name'] or '', tri_info(cols, (a, b2, c), whole_at.get((pi, t)))):
                    continue
                if collapsed is not None and bent_all and collapsed(mat['name'] or '', (abs(nrm[a][1]) + abs(nrm[b2][1]) + abs(nrm[c][1])) / 3,
                                                                    pos[a], pos[b2], pos[c]):
                    continue
                if (pi, t) in opened:
                    for (oa, ob, oc) in opened[(pi, t)]:
                        tn = (nrm[oa][1] + nrm[ob][1] + nrm[oc][1]) / 3
                        s, uvt = choose_(shader, mat, m, tn, (colr[oa] + colr[ob] + colr[oc]) / 3)
                        if SMOOTH_GROUND and shader.startswith('FieldGroundShader'):
                            s, uvt = choose_(shader, mat, m, tn, 0.0)
                            if max(colr[oa], colr[ob], colr[oc]) > 0.02:
                                soil_layer.setdefault((poly['material'], choose_(shader, mat, m, tn, 1.0)), []).extend((oa, ob, oc))
                        prims.setdefault((poly['material'], s, uvt), []).extend((oa, ob, oc))
                    continue
                mi_t, mat_t, shader_t, near = poly['material'], mat, shader, None
                if (pi, t) in face_cuts:
                    s, uvt = choose_(shader_t, mat_t, m, (nrm[a][1] + nrm[b2][1] + nrm[c][1]) / 3, (colr[a] + colr[b2] + colr[c]) / 3)
                    for piece in face_cuts[(pi, t)]:
                        prims.setdefault((mi_t, s, uvt), []).extend(piece)
                    continue
                if (pi, t) in cuts:
                    for (ca_, cb_, cc_), side in cuts[(pi, t)]:
                        s, uvt = choose_(shader_t, mat_t, m, 1.0, side)
                        prims.setdefault((mi_t, s, uvt), []).extend((ca_, cb_, cc_))
                    continue
                drawn = [(a, b2, c)]
                if (pi, t) in flagged:
                    (a, b2, c), near = flagged[(pi, t)]
                    drawn = flag_cut.get((pi, t), [(a, b2, c)])
                    if near:
                        # S-16: the face turned into ground wears the ground's own material, soil or grass as the ground beside it
                        mi_t = near[0]
                        mat_t = m['materials'][mi_t]
                        shader_t = mat_t['shader'] or ''
                for a, b2, c in drawn:
                    tn = (nrm[a][1] + nrm[b2][1] + nrm[c][1]) / 3
                    tc = near[1] if near else (colr[a] + colr[b2] + colr[c]) / 3
                    s, uvt = choose_(shader_t, mat_t, m, tn, tc)
                    if SMOOTH_GROUND and near is None and shader_t.startswith('FieldGroundShader'):
                        s, uvt = choose_(shader_t, mat_t, m, tn, 0.0)           # the grass picture under every ground face
                        if max(colr[a], colr[b2], colr[c]) > 0.02:
                            soil_layer.setdefault((mi_t, choose_(shader_t, mat_t, m, tn, 1.0)), []).extend((a, b2, c))
                    prims.setdefault((mi_t, s, uvt), []).extend((a, b2, c))
        primitives = []
        # C44: a fence's posts and rails are one primitive each fence, never one for every fence of the area.
        pieces = []
        plain = set()      # pieces that are the inside of a blended soil card: plain soil by the first coordinates, no mask (split_mask_card)
        for (mi, s, uvt), idx in prims.items():
            if 'fence' in (m['materials'][mi]['name'] or '').lower() or 'fance' in (m['materials'][mi]['name'] or '').lower():
                pieces.extend(((mi, s, uvt), unit) for unit in fence_units(pos, idx))
            else:
                inner = None
                if 4 in cols and (m['materials'][mi]['shader'] or '') == 'FieldGrassShader02' and m['materials'][mi].get('values', {}).get('BlendMode', 0) == 5:
                    bake = decoration_texture(m, m['materials'][mi], texdir)
                    if bake and bake.endswith('__maskmean'):
                        uv_src = list(cols[4]) + uv_ext.get(4, [])
                        inner, idx = split_mask_card(idx, lambda v, u_=uv_src: u_[v], mask_alpha_at(os.path.join(texdir, bake + '.png')))
                if inner:
                    pieces.append(((mi, s, uvt), inner))
                    plain.add(len(pieces) - 1)
                if idx:
                    pieces.append(((mi, s, uvt), idx))
        for pn, ((mi, s, uvt), idx) in enumerate(pieces):
            mat = m['materials'][mi]
            tn = tree_texture(m, mat, texdir) if s == 'TREE' else (tex_name(m, mat, s) if s else None)
            decor = None if pn in plain else decoration_texture(m, mat, texdir)     # S-18: a card whose shape is its own alpha picture
            if decor and reads_second_set(decor) and 4 not in cols:
                decor = None                               # BL-3289: no second coordinates to read the atlas by
            if decor:
                tn = decor
            # BlendMode 5 = alpha cut-outs (battle backdrop cards, foliage); render as MASK
            mask = mat['switches'].get('DiscardEnable', False) or mat['switches'].get('TextureAlphaTestEnable', False) \
                or mat['values'].get('BlendMode', 0) == 5
            double = two_sided(mat, mask)
            key = '%s|%s' % (mat['name'], tn)
            color = None
            if 'Base_Color2' in mat['colors']:
                # lift the deep base colour towards the bright in-game surface tone
                color = [min(1.0, 0.35 + 0.6 * v) for v in mat['colors']['Base_Color2']] + [1.0]
            shader = mat['shader'] or ''
            ex = lg_extras(g, m, mat, shader, texdir, tn) if not s == 'TREE' or True else None
            if building and ex:
                ex['building'] = 1      # C41: the field shader thins a building only where it hides RED, and never past `cutaway::BUILDING_MOST`
            if ex and scenery_kinds.is_foliage(mat['name']):
                ex['foliage'] = 1       # D-862: leaves in front of the lens are cleared whole at any height (letsgo_material F_LEAVES)
            cutoff = ex['discard'] if mask and ex and ex['discard'] > 0 else 0.5
            blend = bool(mask and soft and soft(mat['name'] or ''))
            if shade and ex:
                ramps = {}
                for slot in ('ShadowToonTable', 'lightToonTable'):
                    t = tex_name(m, mat, slot)
                    path = os.path.join(texdir, t + '.png') if t else None
                    if path and os.path.exists(path):
                        ramps[slot] = lambda p=path: g.image(p)
                if 'Shadow_Color' in mat['colors']:
                    ex['tint'] = 1
                object_toon(ex, shader, mat['switches'], mat['colors'], ramps)
            mid = g.material(key, os.path.join(texdir, tn + '.png') if tn else None, mask and not blend, double, color, ex, min(cutoff, 0.6), blend)
            if shade and ex:
                g.j['materials'][mid]['extras']['lg_world'] = dict(switches=mat['switches'], values=mat['values'], colors=mat['colors'])
            ia = g.acc(idx, 'SCALAR', comp=5125, target=34963)
            attrs = dict(POSITION=pa, NORMAL=na, TEXCOORD_0=uva(4 if decor and 4 in cols else (3 if ex and ex['kind'] != KIND_PLAIN else uvt)))
            if u1 is not None: attrs['TEXCOORD_1'] = u1
            if ca is not None: attrs['COLOR_0'] = ca
            primitives.append(dict(attributes=attrs, indices=ia, material=mid))
        if soil_layer:
            # The soil layer: the soil picture over the grass, alpha = the soil weight at each vertex (the vertex colours' own tint and shade kept).
            base_cols = colours if colours is not None else [(1.0, 1.0, 1.0, 1.0)] * len(pos)
            sa = g.acc([(c_[0], c_[1], c_[2], max(0.0, min(1.0, colr[v] if v < len(colr) else 0.0))) for v, c_ in enumerate(base_cols)], 'VEC4')
            pa_up = g.acc([(x, y + SOIL_LIFT, z) for x, y, z in pos], 'VEC3', minmax=True)
            for (mi, (s, uvt)), idx in soil_layer.items():
                mat = m['materials'][mi]
                tn = tex_name(m, mat, s) if s else None
                if not tn:
                    continue
                ex = lg_extras(g, m, mat, mat['shader'] or '', texdir, tn)
                mid = g.material('%s|%s_soil' % (mat['name'], tn), os.path.join(texdir, tn + '.png'), False, False, None, ex, 0.5, True)
                ia = g.acc(idx, 'SCALAR', comp=5125, target=34963)
                attrs = dict(POSITION=pa_up, NORMAL=na, TEXCOORD_0=uva(3 if ex and ex['kind'] != KIND_PLAIN else uvt), COLOR_0=sa)
                if u1 is not None: attrs['TEXCOORD_1'] = u1
                primitives.append(dict(attributes=attrs, indices=ia, material=mid))
        if not primitives:
            continue
        g.j['meshes'].append(dict(name=bone['name'] if bone else 'mesh%d' % grp['mesh'], primitives=primitives))
        # `crowns` False (a battle arena): no fill and no census reads this file's trees, and an arena's trees are not laid out as a field's batched
        # forest is (btl_N_grass mesh 18 has crown parts with no trunk of their class): asking would stop the import for nothing.
        owner = crown_owners(m, mesh, f'{os.path.basename(mdl_path)} mesh {grp["mesh"]}') if crowns else {}
        if owner:
            owner = cut_owners(owner, mesh['polys'], n_old, opened, face_cuts, cuts)
            written = {v for _, idx in pieces for v in idx}
            if any(v in written and t not in written for v, t in owner.items()):
                # The corner a crown hangs from is not in the file (its face dropped, or cut away): another corner of its trunk that is.
                slim = whole_standing(m, mesh)[1]
                trunk_of = scenery_kinds.trunk_pieces(scenery_kinds.standing_pieces(slim, lambda v: tuple(cols[0][v][:3]), owner))
                for (pi, t), tris in face_cuts.items():
                    i = trunk_of.get(mesh['polys'][pi]['faces'][t])
                    if i is not None:
                        trunk_of.update((v, i) for tri in tris for v in tri)
                owner = scenery_kinds.owners_on(owner, trunk_of, written)
        if owner or (source is not None and source['owner']):      # (the whole mesh's crowns are named even where the kept parts hold none)
            # standing_glb reads the owners back (a fill's seat, the census): the POSITION accessor every primitive shares keeps the file's
            # vertex numbers.
            g.j['meshes'][-1]['extras'] = dict(lg_crowns=owner_runs(owner), lg_mesh=grp['mesh'])
        mesh_i = len(g.j['meshes']) - 1
        if bone is not None and 'mesh' not in g.j['nodes'][grp['bone']]:
            g.j['nodes'][grp['bone']]['mesh'] = mesh_i
        else:
            g.j['nodes'].append(dict(name='mesh%d' % mesh_i, mesh=mesh_i))
            g.j['scenes'][0]['nodes'].append(len(g.j['nodes']) - 1)
    if place:
        (px, py, pz), yaw = place
        g.j['nodes'].append(dict(name='letsgo_place', translation=[px, py, pz], rotation=[0.0, math.sin(yaw / 2), 0.0, math.cos(yaw / 2)],
                                 children=g.j['scenes'][0]['nodes']))
        g.j['scenes'][0]['nodes'] = [len(g.j['nodes']) - 1]
    if root:
        tx, tz, sc = root
        g.j['nodes'].append(dict(name='letsgo_root', translation=[tx, 0, tz], scale=[sc, sc, sc],
                                 children=g.j['scenes'][0]['nodes']))
        g.j['scenes'][0]['nodes'] = [len(g.j['nodes']) - 1]
    for k in ('textures', 'images'):
        if not g.j[k]: del g.j[k]
    g.save(out)
    return dict(meshes=len(g.j['meshes']), materials=len(g.j['materials']), images=len(g.j.get('images', [])), skipped=sorted(skipped))

if __name__ == '__main__':
    a = sys.argv[1:]
    print(convert(a[0], a[1], a[2], sky='--sky' in a, flipv='--flipv' in a))
