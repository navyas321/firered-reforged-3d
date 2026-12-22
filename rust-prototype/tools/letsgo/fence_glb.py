"""fences-one-rule, rule c: a donor fence's file split into what a made run is laid from: a post about its own foot, and one span along +x from the post's
middle to the next post's, cut at those middles (where the cut is hidden), every attribute of a cut vertex interpolated, materials and pictures kept."""
import fence_plan
import room_cover


def split(src, post_dst, span_dst):
    """`src`: a piece file, or a converted thing whose `letsgo_root` node puts model units on tiles (read through it: the vertices alone are centimetres). Writes `span_dst` and, when the fence has two posts, `post_dst`; returns
    (the post's path or None, the span's path, the span's length). A fence with no posts of its own is one span, used whole."""
    j, binary, prims = room_cover._glb_prims(src)
    root = next((n for n in j.get('nodes', []) if n.get('name') == 'letsgo_root'), {})
    at, by = root.get('translation', (0.0, 0.0, 0.0)), root.get('scale', (1.0, 1.0, 1.0))
    prims = [(pr, mat, names, comps, [tuple(tuple(at[k] + by[k] * v[k] for k in range(3)) + tuple(v[3:]) for v in t) for t in ts]) for pr, mat, names, comps, ts in prims]
    tris = [(k, t) for k, (_, _, _, _, ts) in enumerate(prims) for t in ts]
    plain = [tuple(tuple(v[:3]) for v in t) for _, t in tris]
    donor = fence_plan.donor_parts(plain)
    a, b = donor['axis'], 2 - donor['axis']
    floor = min(v[1] for t in plain for v in t)

    def turned(v):      # positions and normals about (start, floor, line), the run along +x
        out = list(v)
        out[0], out[1], out[2] = v[a] - donor['start'], v[1] - floor, v[b] - donor['across']
        if a == 2:
            out[2] = -out[2]      # a turn, not a mirror
        return out

    def write(dst, which, cut):
        made = [[] for _ in prims]
        for i in which:
            k, t = tris[i]
            names, comps = prims[k][2], prims[k][3]
            moved = [turned(v) for v in t]
            if 'NORMAL' in names:
                o = sum(comps[:names.index('NORMAL')])
                for v in moved:
                    n = v[o:o + 3]
                    v[o:o + 3] = [n[a], n[1], -n[b] if a == 2 else n[b]]
            pieces = fence_plan._between([tuple(v) for v in moved], 0.0, donor['length']) if cut else [tuple(tuple(v) for v in moved)]
            made[k] += pieces
        room_cover._write_glb(dst, j, binary, [(pr, names, comps, m) for (pr, _, names, comps, _), m in zip(prims, made)], 'fence_donor')
        return dst
    if donor['post'] is None:
        return None, write(span_dst, range(len(tris)), False), donor['length']
    return write(post_dst, donor['post'], False), write(span_dst, donor['rails'], True), donor['length']


def sources(plan_runs, donor_of):
    """The glb_merge sources of the made runs: [(file, points)], `donor_of(run)` = (post path or None, span path, length) as `split` answers."""
    out = {}
    for run in plan_runs:
        if run['source'] != 'made':
            continue
        post, span, length = donor_of(run)
        if 'lines' in run:
            run = fence_plan.relay(run, length, run.get('ground') or (lambda x, z, y=run['posts'][0][1]: y))
        posts, spans = fence_plan.placements(run, length)
        for path, points in ((post, posts), (span, spans)):
            if path and points:
                have = out.setdefault(path, [])
                have.extend(q for q in points if not (path == post and q in have))      # a post two runs share stands once
    return sorted(out.items())
