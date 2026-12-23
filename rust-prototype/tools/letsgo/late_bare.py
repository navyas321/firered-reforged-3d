"""route12-bridge-end (decided 12-21): the LAST pass of the import. After every pass that changes a map's files (the parts, the border pass, the wet rules with their
skirt and cave mouth), every sample of a cell one walks on that has neither ground in the FINISHED files nor a hole mark in the height file is marked as a hole, and
the height file is written again. A later pass can open a gap in the model's ground (Route 12: two gaps beside the pier's gate cells, where the kit's floor and the
bed showed through as grey stone and water); the game draws its own ground only on holes, so it drew nothing there. A sample with a mark or with ground stays as it is
(a deck of a pier or a bridge is ground: harbour_rules.classes calls it 'land'); a water cell is left to the water rules. Standing pieces (a fence, a tree) are no ground.

This is not `import_letsgo_field.bare_samples` (BUG-7fe14cbb), which runs inside a map's own making and counts a standing piece as drawn: that one marks gaps of the map's
own ground rules, this one the gaps left after everything. And it is not the ground-holes design (marks that should not be there): this adds the missing ones.
`run` is called by import_letsgo_field.water_then_walls, after water_pass and before the walls; nothing may change a map's files after it."""
import glb_stage
import json
import os

import area_rules
import harbour_rules
import deck as deck_rule
import scenery_kinds
import terrain


DECK_SHARE = 1     # a walked cell is a deck cell when a deck piece covers at least this many of its samples in one row (a quarter of the cell at res 4): Route 12's pier
                   # deck lies 0.25 of a cell off the middle of FireRed's two pier cells, so it covers only a quarter of the left one


def _deck(name):
    own = name.split('|')[0]
    return own == harbour_rules.MADE_DECK or scenery_kinds.kind(own) == 'bridge'


GROUND_KINDS = ('ground', 'paving', 'bridge', 'walk', 'rock')


def is_ground(cls, name, cave=False):
    """A drawn surface is ground when harbour_rules.classes calls it land, or when ANY part of its material name (the parts are joined by '|') is a ground picture: a cave
    floor's material reads 'shadowtable02_t|grass01_r020d01...' (a shadow table laid over a grass picture), whose first part names a tree, and classes() reads the
    first part only (Seafoam B1F (15,7): the floor was there and counted as a standing piece). classes() itself stays as it is: other rules read it."""
    return cls == 'land' or any(scenery_kinds.kind(part, cave) in GROUND_KINDS for part in name.split('|'))


def never_ground(name, cave):
    """A material nothing here asks about: classes() would call it standing (no water) and no part of its name is a ground picture (`is_ground`)."""
    short = harbour_rules.picture_part(name, cave)
    return short != harbour_rules.MADE_DECK and not scenery_kinds.is_water(short) and scenery_kinds.kind(short, cave) in scenery_kinds.STANDING and not is_ground('standing', name, cave)


def plan(files, fm, holes, res, grid=None):
    """([(j, i)] to mark, [(j, i)] to unmark): 12-21. A DECK CELL (a walked cell a deck piece (a pier's, a bridge's) covers, `DECK_SHARE`, with FireRed water on a side of it)
    gets no ground of ours at all: its old marks go, and nothing is marked on it, its samples beside the deck show the water under them. Any other walked sample with
    neither ground ('land' layer) nor a mark is marked. A cave is no longer left out (cave-late-bare): its floor is read by the cave rule (`is_ground`, harbour_rules.classes `cave`)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    cave = fm.get('map_type') == 'MAP_TYPE_UNDERGROUND'
    layers, _ = harbour_rules.classes(files, w, h, res, cave, skip=lambda name: never_ground(name, cave))

    on = deck_rule.cells(fm) if fm.get('cells') else set()      # design 3i: a deck cell is what deck.py says, drawn or not: never a hole

    def deck_cell(x, z):
        if (x, z) in on:
            return True
        if not any(0 <= x + dx < w and 0 <= z + dz < h and fm['tiles'][z + dz][x + dx] == 'W' for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))):
            return False
        rows = [sum(1 for i in range(res) if any(cls == 'land' and _deck(n) for _, cls, n in layers.get((z * res + j, x * res + i), ()))) for j in range(res)]
        return max(rows) >= DECK_SHARE
    add, remove = [], []
    wet = area_rules.cycling_water(fm)      # BUG-18d92d0a: ridden and surfed on, and water to look at: no ground of the game's there
    for z in range(h):
        for x in range(w):
            if not area_rules.walkable(fm, x, z) or (x, z) in wet:
                continue
            deck = deck_cell(x, z)
            # walked-sheet (1.3.3): a walked cell whose ground lies only a step or more under its walking height, at every sample, is bare as one with none:
            # RED walks on the grid's height, over a pit (Route 7's four cells: a lawn 0.3 under, and no hole for the game to draw) (a cell holding a deck's planks is walked on them: no ground of ours over them)
            planks = any(_deck(n) for j in range(z * res, z * res + res) for i in range(x * res, x * res + res) for _, cls, n in layers.get((j, i), ()))
            pit = bool(grid) and not cave and not deck and not planks and not any(y >= grid[j][i] - terrain.SUNKEN
                                                                   for j in range(z * res, z * res + res) for i in range(x * res, x * res + res)
                                                                   for y, cls, n in layers.get((j, i), ()) if is_ground(cls, n, cave))
            for j in range(z * res, z * res + res):
                for i in range(x * res, x * res + res):
                    marked = holes[j][i] in ('1', 1, True)
                    if deck:
                        if marked:
                            remove.append((j, i))
                    elif not marked and (pit or not any(is_ground(cls, n, cave) for _, cls, n in layers.get((j, i), ()))):
                        add.append((j, i))
    return add, remove


def missing_samples(files, fm, holes, res):
    """[(j, i)]: the samples `plan` marks (the others it unmarks are `plan`'s second list)."""
    return plan(files, fm, holes, res)[0]


def apply(out, mid, fm, log=print, write=True):
    """The samples `plan` names are marked, and the marks of deck cells taken out, in `<mid>_height.json` (written again unless `write` is False). Returns the marked samples."""
    entry = json.load(open(os.path.join(out, 'scenery.json'), encoding='utf-8')).get(mid)
    hpath = os.path.join(out, mid + '_height.json')
    if not isinstance(entry, dict) or not os.path.exists(hpath):
        return []
    heights = json.load(open(hpath, encoding='utf-8'))
    holes = heights.get('holes')
    if not holes:
        return []
    files = [os.path.join(out, os.path.basename(e['path'])) for e in entry.get('scenes', [])]
    got, gone = plan(files, fm, holes, heights['res'], heights.get('grid'))
    if (got or gone) and write:
        rows = [list(r) for r in holes]
        for j, i in got:
            rows[j][i] = '1'
        for j, i in gone:
            rows[j][i] = '0'
        heights['holes'] = [''.join(r) for r in rows]
        soil = heights.get('hole_soil')      # #1552: the picture of each hole sample, '.' where the model had no ground: a new hole has none, a mark taken out none
        if soil:
            srows = [list(r) for r in soil]
            for j, i in list(got) + list(gone):
                srows[j][i] = '.'
            heights['hole_soil'] = [''.join(r) for r in srows]
        with open(hpath + '.part', 'w', encoding='utf-8') as f:
            json.dump(heights, f)
        glb_stage.again(os.replace, hpath + '.part', hpath)
    if got or gone:
        cells = sorted({(i // heights['res'], j // heights['res']) for j, i in got})
        log(f'{mid}: late bare: {len(got)} sample(s) of {len(cells)} walked cell(s) had no ground in the finished files and no hole mark, now holes (first {cells[:6]}); {len(gone)} mark(s) of deck cells taken out')
    return got


def unmarked(out, mid, fm):
    """The marks `apply` would take out (a read: the row's maps)."""
    entry = json.load(open(os.path.join(out, 'scenery.json'), encoding='utf-8')).get(mid)
    heights = json.load(open(os.path.join(out, mid + '_height.json'), encoding='utf-8'))
    if not heights.get('holes'):
        return []
    files = [os.path.join(out, os.path.basename(e['path'])) for e in entry.get('scenes', [])]
    return plan(files, fm, heights['holes'], heights['res'], heights.get('grid'))[1]


def unit(args):
    """One map in a worker process (par.run_ordered): (map, log lines)."""
    import import_letsgo_field as imp
    out, mid = args
    lines = []
    apply(out, mid, imp.pool_maps()[mid], log=lines.append)
    return mid, lines


def run(out, mids, maps_, log=print):
    """The pass over `mids` (None: every map of the folder that has a height file and a scenery entry), through the importer's ordered pool."""
    import import_letsgo_field as imp
    import par
    if not os.path.exists(os.path.join(out, 'scenery.json')):
        return      # a folder with no scenery has nothing to mark (the order tests of water_then_walls run it on a made-up folder)
    manifest = json.load(open(os.path.join(out, 'scenery.json'), encoding='utf-8'))
    todo = [m for m in manifest if (mids is None or m in mids) and m in maps_ and os.path.exists(os.path.join(out, m + '_height.json'))]
    import stopped
    with stopped.keeping(out):
        for got in par.run_ordered(stopped.Guard('late bare', unit, others=tuple(maps_)), [(out, m) for m in todo], memory=True, initializer=imp.pool_world, initargs=(maps_,),
                                   longest_first=lambda u: imp.water_pass_size(out, manifest[u[1]]), again_alone=True):
            if stopped.note(got):
                continue      # stop-named-not-fatal: the map keeps the files the wet rules left
            mid, lines = got
            for line in lines:
                log(line)
