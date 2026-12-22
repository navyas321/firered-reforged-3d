"""fences-one-rule, the importer's side: the plan (fence_plan) laid over a map's models. `plan_map` reads the models' fences and marks what goes,
`donors` picks each made run's donor, `source_of` words it as a fill's source, `seat` puts the made posts on the drawn ground."""
import area_rules
import fence_plan


def _parts(md):
    """A model's fence parts: its fence things, and the fence material a building's, tree's, prop's or sign's part holds."""
    things = area_rules.things(md['aparts'])
    fences = [p for t in things if t['kind'] == 'fence' for p in t['parts'] if p['kind'] == 'fence']
    others = [p for t in things if t['kind'] in ('building', 'tree', 'prop', 'sign') for p in t['parts'] if p['kind'] in ('building', 'tree', 'prop', 'sign')]
    return [p for p in fences + area_rules.fence_material_parts(others, md['cave']) if p['key'] not in md.get('shift', ())]


def solid_boxes(md_list):
    """Rule f: the plan boxes of what fills a fence's line: the models' buildings."""
    return [t['bbox'] for md in md_list for t in area_rules.things(md['aparts']) if t['kind'] == 'building']


def plan_map(fm, md_list, scale):
    """The plan of a map outdoors, and on each model `md['fence_planned']`: the keys (as the drop reads them) of the triangles of the pieces that go.
    None on a map with no fence cell."""
    out = [md for md in md_list if not md['cave']]
    cells = fence_plan.fence_cells(fm) if out else set()
    if not cells:
        return None
    owner, tris = {}, []
    for i, md in enumerate(out):
        for p in _parts(md):
            for _, tri in p['tris']:
                owner[id(tri)] = i
                tris.append(tri)
    pieces = fence_plan.model_pieces(tris) if tris else []
    found = fence_plan.runs(cells)
    plan = fence_plan.fence_plan(fm, pieces, lambda x, z: 0.0, faces=fence_plan.faces(found, solid_boxes(out)), cells=cells)
    for i, md in enumerate(out):
        tx0, tz0 = md['root'][0], md['root'][1]
        view = md['water'][0] if md.get('water') else None
        keys = set()
        for piece in pieces:
            # over water one surfs on a piece goes as over a walked cell
            wet = view is not None and any(area_rules.walkable(view, *c) and not area_rules.walkable(fm, *c) and fence_plan.samples_on(piece['box'], c)
                                           for c in fence_plan._cells_under(piece['box']))
            if piece['id'] not in plan['taken'] and not wet:
                continue
            keys |= {area_rules.tri_key(sum(v[0] - tx0 for v in t) / 3 / scale, sum(v[2] - tz0 for v in t) / 3 / scale, max(v[1] for v in t) / scale)
                     for t in piece['tris'] if owner[id(t)] == i}
        md['fence_planned'] = keys
    return plan


def donors(plan, things_by_model, mine):
    """Rule c: {run number: (model, thing)} for the made runs: a whole fence of the map's own models, the nearest to the run's middle; else of the further
    models in their order. A run no model has a whole fence for is not in the answer."""
    pool = area_rules.whole_fences(area_rules.sources(things_by_model, 'fence'))
    own = [s for s in pool if s[0] in mine]
    out = {}
    for i, run in enumerate(plan['runs']):
        if run['source'] != 'made' or not run['posts'] or not pool:
            continue
        mid = [sum(c[k] for c in run['cells']) / len(run['cells']) for k in (0, 1)]
        out[i] = min(own, key=lambda s: (s[1]['centre'][0] - mid[0]) ** 2 + (s[1]['centre'][1] - mid[1]) ** 2) if own else pool[0]
    return out


def source_of(donor):
    name, t = donor
    p = t['parts'][0]
    return dict(model=name, group=p['key'][0], first=p['key'][1], at=[round(t['centre'][0], 2), round(t['centre'][1], 2)], parts=[list(q['key']) for q in t['parts']],
                low=round(min(v[1] for q in t['parts'] for _, tri in q['tris'] for v in tri), 3))


def covered(plan, chosen):
    """The cells the game and the fills leave to the plan: the model's runs, and the made runs that have a donor."""
    out = set()
    for i, run in enumerate(plan['runs']):
        if run['source'] == 'model' or i in chosen:
            out |= {tuple(c) for c in run['cells'] if plan['cells'].get(tuple(c)) != 'none'}
    return out


def claim(heights, lowered, planned):
    """The plan's cells `planned` are its own: covered whole, listed as the height file's `fence` (no fill there, and write_walls leaves them out of <map>_walls.json,
    so the game stands no filler on them), and taken out of the cells the D-260 step lowered (`lowered`), which are given their old cover back when nothing is
    drawn on them."""
    for x, z in planned:
        heights['cover'][z][x] = 1.0
        lowered.pop((x, z), None)
    heights['fence'] = sorted(list(c) for c in planned)


def seat(run, ground):
    return dict(run, ground=ground, posts=[(x, ground(x, z), z) for x, _, z in run['posts']])
