"""Which tree's trunk each crown part of a batched Let's Go tree mesh hangs from (design/TREE-CROWN-SEAT.md, row tree-crown-seat-by-trunk-class).

Let's Go batches the trees of a map: one mesh holds N trees, each a trunk (the parts no FieldTreeShader draws) and a crown (FieldTreeShader
cards), with no pivot and no tree id. A crown moves by its own trunk's seat (scenery_kinds.standing_seats), so each crown part needs its owner.
It is decided once, from the file's raw places (cols[0], before any cut or move), by congruence:

0. A corner is a distinct (place, key) of the mesh, key = the bit-equal (uv0, uv1, colour) of the vertex (the attributes of those three the mesh
   holds). Copies of one tree duplicate vertices differently (road015_1 mesh 22: one crown part is 41 vertices in one tree and 43 in another,
   39 corners in both), so parts are matched corner to corner, never vertex to vertex.
1. A crown part is an index-joined part of crown triangles. A trunk is the trunk triangles joined by a shared vertex or place (a trunk split at
   its picture's seams is one trunk, as scenery_kinds.standing_pieces joins it).
2. Trunk classes: two trunks are one class when the similarity fit (Umeyama, no reflection) of one onto the class template matches corner to
   corner: every corner of the trunk has a template corner of the same key as its pair (the nearest such one under the fit only proposes it),
   no two on one, every place of the template paired (a welded trunk has fewer corners), and the refit's RMS is within `bound`. The fit
   starts from the corners whose key is unique in both trunks. The template is the trunk with the most distinct places, then the most
   corners (trunks are tried largest first).
3. A class's template crown (two or more trees): the crown parts P such that, for every other member j, the template-to-j map carries P's
   corners onto corners of j's crown (each image the nearest same-key corner of one part of j with as many corners, or of all the parts the
   image touches together; all found, no two on one) and the joint refit (template trunk + P against trunk j + those corners) is within
   `bound`. A copy may join its cards into other parts than the template does (road002_2 mesh 44: six cards of one tree are two parts of
   another), so a part is matched to corners, not to one part. Where two parts hold the same corners, either is the image: the refit is
   the same.
4. Every crown part P is tried on every member k, the template included: the map from k to the template carries P onto template crown
   corners (as in 3) and the joint refit (trunk k + P against template trunk + those corners) is within `bound`. Exactly one tree may pass
   (two: TreeCrownAmbiguous).
5. A tree alone in its class (class of one) owns, by elimination, the parts no class took, when it is the only one in its mesh. When its trunk
   is a reshaped copy of other classes' template trunks (same triangles less the first index, bit-equal keys vertex for vertex), those parts
   must be the crown of one of those classes triangle for triangle by key (each triangle as its corners' keys, winding kept, counted): a
   reshaped copy may repeat its vertices otherwise (town007 mesh 67: tree 6344's crown has 807 vertices, its class's 800, the same 747
   corners). Two classes of one with parts left over, or parts left over with none: TreeCrownUnmatched. A mesh of crown cards with no
   trunk owns nothing: its cards stand on their own feet.
6. `trees` gives every trunk and crown vertex of a batched tree mesh its tree, so what takes a tree away (area_rules.things: SF-5, the
   fills) takes its trunk and its own crown together.

bound(s, c) = (1 + s) * (sqrt(3) / 2) * ulp(c): each stored coordinate is one float32 rounding (at most ulp/2), the template's carried through
the map scaled by s plus the copy's own; c is the largest |coordinate| of the two point sets. The bound is never widened (crown_census.py prints the worst passing and the best failing fits). A trunk whose corners pair
with a template's by key and place but whose fit is over the bound is a different trunk (a tree of its own shape that shares the textures:
test_a_tree_alone_in_its_class_owns_the_parts_no_class_took has one, fitting at 31445 times the bound): it is a class of its own, and the
crown parts that then cannot be placed stop the import with TreeCrownUnmatched or TreeCrownAmbiguous. A trunk is never stopped for its fit alone.
"""
import math

import numpy as np

UV0, UV1, COLOUR = 3, 4, 7
# `_Mesh.nearest` measures this many (point, pool corner) pairs at a time: about 50 MB of numbers a block, whatever the size of the mesh.
NEAREST_CELLS = 2_000_000


class TreeCrownError(Exception):
    """A crown part with no owner, two owners, no trunk, or trunks that cannot be paired: the import stops with its name."""


def ulp(c):
    """The spacing of 32-bit floats at |c|."""
    return float(np.spacing(np.float32(abs(c))))


def bound(s, c):
    """The largest RMS a true copy's fit can have (module doc)."""
    return (1.0 + s) * (math.sqrt(3.0) / 2.0) * ulp(c)


def umeyama(a, b):
    """(s, R, t) with b ~ s R a + t, R a rotation (no reflection): Umeyama 1991, the least-squares similarity."""
    ma, mb = a.mean(0), b.mean(0)
    da, db = a - ma, b - mb
    u, sv, vt = np.linalg.svd(db.T @ da / len(a))
    d = np.diag([1.0, 1.0, -1.0 if np.linalg.det(u @ vt) < 0 else 1.0])
    r = u @ d @ vt
    s = float(np.trace(np.diag(sv) @ d) / ((da ** 2).sum() / len(a)))
    return s, r, mb - s * r @ ma


def fit(a, b):
    """(s, R, t, rms, bound) of the similarity carrying the points `a` onto `b`, the RMS of the distances left and its bound."""
    s, r, t = umeyama(a, b)
    left = b - (s * (a @ r.T) + t)
    rms = float(np.sqrt((left ** 2).sum(1).mean()))
    return s, r, t, rms, bound(s, max(float(np.abs(a).max()), float(np.abs(b).max())))


class _Join:
    def __init__(self):
        self.parent = {}

    def find(self, a):
        p = self.parent
        while p.setdefault(a, a) != a:
            p[a] = p[p[a]]
            a = p[a]
        return a

    def join(self, a, b):
        self.parent[self.find(a)] = self.find(b)


class Report:
    """What crown_census.py prints: the fits' worst pass and best failure against their bounds, and the counts."""

    def __init__(self):
        self.meshes = self.trees = self.classes = self.alone = self.parts = self.owned = self.trunkless = 0
        self.worst_pass = {'trunk': None, 'crown': None}     # (rms / bound, rms, bound, where)
        self.best_fail = {'trunk': None, 'crown': None}
        self.reshaped = []                                   # (where, tree, passed)
        self.fallback = []                                   # (where, why): meshes owned by the nearest trunk (D-1105)

    def note(self, what, rms, b, where):
        r = (rms / b, rms, b, where)
        if rms <= b:
            if self.worst_pass[what] is None or r[0] > self.worst_pass[what][0]:
                self.worst_pass[what] = r
        elif self.best_fail[what] is None or r[0] < self.best_fail[what][0]:
            self.best_fail[what] = r


class _Mesh:
    """The mesh's raw places and keys, and its corners (module doc, 0)."""

    def __init__(self, cols, where):
        self.where = where
        if UV0 not in cols:
            raise TreeCrownError(f'TreeCrownNoKey({where}): the mesh has no uv0, so no corner can be paired')
        typs = [t for t in (UV0, UV1, COLOUR) if t in cols]
        n = len(cols[0])
        self.key = [tuple(tuple(cols[t][v]) for t in typs) for v in range(n)]
        self.place = [tuple(c[:3]) for c in cols[0]]
        ids = {}
        self.corner = [ids.setdefault((self.place[v], self.key[v]), len(ids)) for v in range(n)]
        self.ckey = [None] * len(ids)
        cp = np.zeros((len(ids), 3))
        for (place, key), c in ids.items():
            self.ckey[c] = key
            cp[c] = place
        self.CP = cp

    def corners(self, verts):
        return sorted({self.corner[v] for v in verts})

    def pool(self, corners):
        g = {}
        for c in corners:
            g.setdefault(self.ckey[c], []).append(c)
        return {k: (np.array(cs, dtype=np.int64), self.CP[cs]) for k, cs in g.items()}

    def nearest(self, pts, corners, pool):
        """For each point pts[i] (the image of corner corners[i]), the corner of `pool` (a {key: (corner array, place array)}) of the same key
        nearest it (a proposal only), or -1 where the pool has no corner of that key."""
        out = np.full(len(corners), -1, dtype=np.int64)
        by = {}
        for i, c in enumerate(corners):
            by.setdefault(self.ckey[c], []).append(i)
        for k, idx in by.items():
            got = pool.get(k)
            if got is None:
                continue
            cand, cp = got
            # In blocks of points: the table of distances is (points x pool corners x 3) numbers, and for a batched forest's key that was
            # gigabytes at once (the field import's peak). Each point's nearest is read from its own row, so the blocks change nothing.
            idx = np.asarray(idx, dtype=np.int64)
            block = max(1, NEAREST_CELLS // max(1, len(cp)))
            for at in range(0, len(idx), block):
                part = idx[at:at + block]
                d = ((pts[part][:, None, :] - cp[None, :, :]) ** 2).sum(2)
                out[part] = cand[d.argmin(1)]
        return out


def _pair_trunk(mesh, T, t, report):
    """The fit of trunk t onto the class template T (corner lists): (fit T -> t, [(T corner, t corner)]) when they match corner to corner
    within the bound, else None (a different trunk). A trunk Let's Go welded (two template vertices at one place kept as one) has fewer
    corners than its template: each of its corners pairs with one of the template's, and every place of the template is paired."""
    if len(t) > len(T):
        return None

    def unique(cs):
        seen = {}
        for c in cs:
            seen.setdefault(mesh.ckey[c], []).append(c)
        return {k: x[0] for k, x in seen.items() if len(x) == 1}
    uT, ut = unique(T), unique(t)
    common = [k for k in uT if k in ut]
    if len(common) < 3:
        return None
    s, r, tr = umeyama(mesh.CP[[uT[k] for k in common]], mesh.CP[[ut[k] for k in common]])
    back = ((mesh.CP[t] - tr) @ r) / s                       # t's corners in T's frame
    got = mesh.nearest(back, t, mesh.pool(T))
    if (got < 0).any() or len(set(got.tolist())) != len(t) or {tuple(x) for x in mesh.CP[got]} != {tuple(x) for x in mesh.CP[T]}:
        return None
    s, r, tr, rms, b_ = fit(mesh.CP[got], mesh.CP[t])
    report.note('trunk', rms, b_, f'{mesh.where} trunks at corners {min(T)}/{min(t)}')
    if rms > b_:
        return None
    return (s, r, tr), list(zip(got.tolist(), t))


def _onto(mesh, src, pts_of, pool, parts_at, pc, part_pool):
    """For each corner list of `src`, the proposals [(part Q, the image corners)]: Q is a part one of whose corners is the nearest same-key
    corner of `pool` to some image point (pts_of(corners)), with as many corners; the image is then each point's nearest same-key corner of Q
    alone, every one found and no two on one. Two touching cards hold near-equal corners of one key closer than the copies' rounding, so the
    nearest of the whole pool may lie in the neighbour: every part it names is proposed, and the caller's refit decides."""
    out = []
    for cs in src:
        pts = pts_of(cs)
        img = mesh.nearest(pts, cs, pool)
        qs = sorted({q for c in img.tolist() if c >= 0 for q in parts_at[c]})
        got = []
        for q in qs:
            if len(pc[q]) != len(cs):
                continue
            if q not in part_pool:
                part_pool[q] = mesh.pool(pc[q])
            im = mesh.nearest(pts, cs, part_pool[q])
            if (im < 0).any() or len(set(im.tolist())) != len(cs):
                continue
            got.append((q, im))
        # One tree's copy may join its cards otherwise than another's (road002_2 mesh 44: six cards of one tree are two parts of
        # another, the same triangles by key): the corners of every part the image touches, together, are proposed too.
        whole = tuple(qs)
        if whole and not (len(qs) == 1 and len(pc[qs[0]]) == len(cs)):
            if whole not in part_pool:
                part_pool[whole] = mesh.pool(sorted({c for q in qs for c in pc[q]}))
            im = mesh.nearest(pts, cs, part_pool[whole])
            if not (im < 0).any() and len(set(im.tolist())) == len(cs):
                got.append((whole, im))
        out.append(got)
    return out


def _index_pattern(tris_of, verts):
    lo = min(verts)
    return [tuple(x - lo for x in t) for t in tris_of]


def _split(tris, is_trunk=None):
    """The tree triangles of `tris` as (trunk triangles, crown triangles); a triangle of another kind is not read."""
    import scenery_kinds
    trunk_of = is_trunk or (lambda m_, s_: scenery_kinds.is_foot_part('tree', m_, s_))
    trunk_t, crown_t = [], []
    for material, shader, t in tris:
        if scenery_kinds.standing_piece(material) != 'tree':
            continue
        (trunk_t if trunk_of(material, shader) else crown_t).append(t)
    return trunk_t, crown_t


def _trunks(trunk_t, place):
    """The trunks (module doc, 1): the trunk triangles joined by a shared vertex or a shared place (`place[v]`), as ([each trunk's sorted
    vertices], [each trunk's triangles]), in the order of their least vertex."""
    j = _Join()
    first_at = {}
    for t in trunk_t:
        for v in t:
            j.join(v, first_at.setdefault(place[v], v))
        j.join(t[1], t[0])
        j.join(t[2], t[0])
    g, trunk_tris = {}, {}
    for t in trunk_t:
        r = j.find(t[0])
        g.setdefault(r, set()).update(t)
        trunk_tris.setdefault(r, []).append(t)
    troots = sorted(g, key=lambda r: min(g[r]))
    return [sorted(g[r]) for r in troots], [trunk_tris[r] for r in troots]


def trees(tris, cols, owner):
    """{vertex: the least vertex of its tree's trunk} for every trunk and crown vertex of a mesh, given its crown owners (`owners`, which name
    each crown vertex's trunk by that least vertex): the tree a part of the mesh belongs to, so that what takes a tree away takes it whole
    (area_rules.things: SF-5, the fills). {} when `owner` is empty (a mesh of trunks alone or of crown cards alone: each piece is its own)."""
    if not owner:
        return {}
    trunk_t, _ = _split(tris)
    out = dict(owner)
    for t in _trunks(trunk_t, [tuple(c[:3]) for c in cols[0]])[0]:
        for v in t:
            out[v] = t[0]
    return out


def owners(tris, cols, where='', report=None, is_trunk=None):
    """{crown vertex: the least vertex of the trunk it hangs from} for one mesh. `tris`: [(Let's Go material, shader, (a, b, c))] the mesh's
    standing triangles (gf2glb.standing_tris, raw, nothing cut); `cols` the mesh's decoded attributes (gf2glb.decode_vertices); `is_trunk`
    (material, shader) says a tree triangle is its trunk's (scenery_kinds.is_foot_part); a triangle of another kind is not read."""
    report = report if report is not None else Report()
    trunk_t, crown_t = _split(tris, is_trunk)
    if crown_t and not trunk_t:
        report.trunkless += 1
    if not crown_t or not trunk_t:
        # A mesh of crown cards alone (road013 meshes 22 and 23: tree06_01, FieldTreeShader01) is small trees drawn by their crown shader
        # only: no crown hangs from anything, each stands on its own lowest vertex (scenery_kinds.standing_pieces).
        return {}
    mesh = _Mesh(cols, where)
    trunks, ttris = _trunks(trunk_t, mesh.place)
    tc = [mesh.corners(t) for t in trunks]
    jc = _Join()
    for t in crown_t:
        jc.join(t[1], t[0])
        jc.join(t[2], t[0])
    cg, ctris = {}, {}
    for t in crown_t:
        r = jc.find(t[0])
        cg.setdefault(r, set()).update(t)
        ctris.setdefault(r, []).append(t)
    roots = sorted(cg, key=lambda r: min(cg[r]))
    parts = [sorted(cg[r]) for r in roots]
    part_tris = [ctris[r] for r in roots]
    pc = [mesh.corners(p) for p in parts]
    parts_at = {}
    for i, cs in enumerate(pc):
        for c in cs:
            parts_at.setdefault(c, set()).add(i)
    report.meshes += 1
    report.trees += len(trunks)
    report.parts += len(parts)

    def strict():
        """The owners by how Let's Go copied each tree (module doc): every part claimed by exactly one tree, or TreeCrownError."""
        # Classes, largest template first.
        order = sorted(range(len(trunks)), key=lambda i: (-len({mesh.place[v] for v in trunks[i]}), -len(tc[i]), trunks[i][0]))
        classes = []                 # [(template index, [(member index, fit T->member, [(T corner, member corner)])])]
        for i in order:
            for c in classes:
                got = _pair_trunk(mesh, tc[c[0]], tc[i], report)
                if got is not None:
                    c[1].append((i, got[0], got[1]))
                    break
            else:
                classes.append((i, [(i, (1.0, np.eye(3), np.zeros(3)), [(x, x) for x in tc[i]])]))
        report.classes += len(classes)
        owner = [None] * len(parts)
        every = mesh.pool(list(parts_at))
        all_parts = list(range(len(parts)))

        part_pool = {}

        def passes(pairs, src, proposals, what):
            """Whether one proposal's joint refit (trunk pairs + src corners onto their image) is within the bound; the best is noted."""
            best = None
            for _, img in proposals:
                a = np.concatenate([mesh.CP[[x for x, _ in pairs]], mesh.CP[src]])
                b = np.concatenate([mesh.CP[[y for _, y in pairs]], mesh.CP[img]])
                _, _, _, rms, b_ = fit(a, b)
                if best is None or rms / b_ < best[0] / best[1]:
                    best = (rms, b_)
            if best is None:
                return False
            report.note('crown', best[0], best[1], what)
            return best[0] <= best[1]

        def claim(p, k, what):
            if owner[p] is not None and owner[p] != k:
                raise TreeCrownError(f'TreeCrownAmbiguous({where}, part {parts[p][0]}, trees {trunks[owner[p]][0]} and {trunks[k][0]}): {what}')
            owner[p] = k

        for T, members in classes:
            if len(members) < 2:
                continue
            # The template crown: parts every other member's map carries onto one of its parts within the bound.
            tmpl = set(all_parts)
            for k, (s, r, tr), pairs in members[1:]:
                cand = sorted(tmpl)
                imgs = _onto(mesh, [pc[p] for p in cand], lambda cs: s * (mesh.CP[cs] @ r.T) + tr, every, parts_at, pc, part_pool)
                tmpl &= {p for p, got in zip(cand, imgs)
                         if passes(pairs, pc[p], got, f'{where} template crown part {parts[p][0]} -> tree {trunks[k][0]}')}
            if not tmpl:
                raise TreeCrownError(f'TreeCrownUnmatched({where}, class of tree {trunks[T][0]}): no crown part of its template is carried onto '
                                     f'every other member within the bound')
            for p in tmpl:
                claim(p, T, 'a template crown part')
            tpool = mesh.pool(sorted({c for p in tmpl for c in pc[p]}))
            tparts_at = {c: {q for q in qs if q in tmpl} for c, qs in parts_at.items()}
            # Every part is tried on every tree of the class (the template too, by its own frame, and the template's own parts too): a part two
            # trees fit is never given to either.
            for k, (s, r, tr), pairs in members:
                back = [(y, x) for x, y in pairs]
                imgs = _onto(mesh, [pc[p] for p in all_parts], lambda cs: ((mesh.CP[cs] - tr) @ r) / s, tpool, tparts_at, pc, part_pool)
                for p, got in zip(all_parts, imgs):
                    if passes(back, pc[p], got, f'{where} crown part {parts[p][0]} -> tree {trunks[k][0]}'):
                        claim(p, k, 'two trees fit it (a placement symmetric about their middle)')

        left = [p for p in all_parts if owner[p] is None]
        alone = [c for c in classes if len(c[1]) == 1]
        report.alone += len(alone)
        if left:
            if len(alone) != 1:
                raise _unmatched(where, parts, left, alone, trunks)
            o = alone[0][0]
            # A reshaped copy of other classes' template trunks: the parts left to it must be the crown of one of those classes, triangle for
            # triangle by key (uv0, uv1, colour; winding kept). A copy may weld or split its vertices otherwise (town007 mesh 67: tree 6344's
            # crown is 807 vertices, the crowns of its class 800, all 747 corners alike), so it is compared by its corners' keys, not by index.
            copied = [T for T, members in classes if len(members) >= 2 and T != o and _same(mesh, ttris[T], trunks[T], ttris[o], trunks[o])]
            if copied:
                mine = _key_tris(mesh, [t for p in left for t in part_tris[p]])
                ok = [T for T in copied if _key_tris(mesh, [t for p in all_parts if owner[p] == T for t in part_tris[p]]) == mine]
                report.reshaped.append((where, trunks[o][0], bool(ok)))
                if not ok:
                    raise TreeCrownError(f'TreeCrownUnmatched({where}, tree {trunks[o][0]}): its trunk is a reshaped copy of the trunks of trees '
                                         f'{[trunks[T][0] for T in copied]}, and the {len(left)} parts left to it are none of their crowns, '
                                         f'triangle for triangle by key')
            for p in left:
                owner[p] = o
        report.owned += len(parts)
        return {v: trunks[owner[p]][0] for p in all_parts for v in parts[p]}
    try:
        return strict()
    except TreeCrownError as e:
        # D-1105 (12-14): a mesh the copies cannot decide (Route 17, road017_00 mesh 5: a template crown part two classes of trees both
        # carry; Cerulean before #1077) hangs its crowns from their nearest trunk instead of stopping the whole import, and Setup with
        # it. Every other mesh keeps the owners above. `report.fallback` names each such mesh and why (crown_census.py).
        report.fallback.append((where, str(e)))
        print('crown owners: %s: each crown hangs from its nearest trunk (D-1105): %s' % (where, e), flush=True)
        return _nearest(mesh, trunks, parts)


def _nearest(mesh, trunks, parts):
    """D-1105: the owners of a mesh whose copies cannot decide them: each crown part hangs from the trunk it touches (shares a vertex
    with), else from the trunk whose middle is nearest its own across the ground (x, z), the least such trunk on a tie. Every part has
    one trunk, so every tree stays whole (area_rules.things, scenery_kinds.standing_pieces)."""
    trunk_of = {}
    for i, t in enumerate(trunks):
        for v in t:
            trunk_of.setdefault(v, i)
    middle = lambda verts: np.mean(np.array([mesh.place[v] for v in verts], dtype=float), axis=0)
    tm = np.array([middle(t) for t in trunks])
    out = {}
    for p in parts:
        touch = sorted({trunk_of[v] for v in p if v in trunk_of})
        if touch:
            k = touch[0]
        else:
            m = middle(p)
            k = int(np.argmin((tm[:, 0] - m[0]) ** 2 + (tm[:, 2] - m[2]) ** 2))
        for v in p:
            out[v] = trunks[k][0]
    return out


def _same(mesh, tris_a, verts_a, tris_b, verts_b):
    """Whether two vertex runs are one shape's copies: as many vertices, the same triangles less their run's least index (in triangle order),
    and bit-equal keys vertex for vertex."""
    if len(verts_a) != len(verts_b) or _index_pattern(tris_a, verts_a) != _index_pattern(tris_b, verts_b):
        return False
    la, lb = min(verts_a), min(verts_b)
    return all(mesh.key[v] == mesh.key[v - la + lb] for v in verts_a)


def _key_tris(mesh, tris):
    """The triangles of `tris` as the keys of their corners, each in the least of its three turns (winding kept), counted: one crown's shape
    as its cards and their picture corners, whatever vertices the copy repeats."""
    out = {}
    for t in tris:
        ks = [mesh.key[v] for v in t]
        k = min(tuple(ks[i:] + ks[:i]) for i in range(3))      # one form for each turn of the triangle, two equal keys or not
        out[k] = out.get(k, 0) + 1
    return out


def _unmatched(where, parts, left, alone, trunks):
    return TreeCrownError(f'TreeCrownUnmatched({where}): {len(left)} crown part(s) (first {parts[left[0]][0]}) owned by no tree, with '
                          f'{len(alone)} tree(s) alone in their class ({[trunks[c[0]][0] for c in alone][:6]})')
