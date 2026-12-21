"""route12-bridge-end (decided 12-21): the LAST pass of the import. After every pass that changes a map's files (the parts, the border pass, the wet rules with their
skirt and cave mouth), every sample of a cell one walks on that has neither ground in the FINISHED files nor a hole mark in the height file is marked as a hole, and
the height file is written again. A later pass can open a gap in the model's ground (Route 12: two gaps beside the pier's gate cells, where the kit's floor and the
bed showed through as grey stone and water); the game draws its own ground only on holes, so it drew nothing there. A sample with a mark or with ground stays as it is
(a deck of a pier or a bridge is ground: harbour_rules.classes calls it 'land'); a water cell is left to the water rules. Standing pieces (a fence, a tree) are no ground.

This is not `import_letsgo_field.bare_samples` (BUG-7fe14cbb), which runs inside a map's own making and counts a standing piece as drawn: that one marks gaps of the map's
own ground rules, this one the gaps left after everything. And it is not the ground-holes design (marks that should not be there): this adds the missing ones.
`run` is called by import_letsgo_field.water_then_walls, after water_pass and before the walls; nothing may change a map's files after it."""
import json
import os

import area_rules
import harbour_rules


def missing_samples(files, fm, holes, res):
    """[(j, i)]: the samples of walkable cells (area_rules.walkable) with no hole mark and no 'land' (ground, paving, bridge, walk surface, rock) drawn by `files`."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    layers, _ = harbour_rules.classes(files, w, h, res)
    out = []
    for j in range(h * res):
        for i in range(w * res):
            if holes[j][i] in ('1', 1, True):
                continue
            if not area_rules.walkable(fm, i // res, j // res):
                continue
            if any(cls == 'land' for _, cls, _ in layers.get((j, i), ())):
                continue
            out.append((j, i))
    return out


def apply(out, mid, fm, log=print, write=True):
    """The samples `missing_samples` names are marked in `<mid>_height.json` (written again unless `write` is False). Returns the list of samples."""
    entry = json.load(open(os.path.join(out, 'scenery.json'), encoding='utf-8')).get(mid)
    hpath = os.path.join(out, mid + '_height.json')
    if not isinstance(entry, dict) or not os.path.exists(hpath):
        return []
    heights = json.load(open(hpath, encoding='utf-8'))
    holes = heights.get('holes')
    if not holes:
        return []
    files = [os.path.join(out, os.path.basename(e['path'])) for e in entry.get('scenes', [])]
    got = missing_samples(files, fm, holes, heights['res'])
    if got and write:
        rows = [list(r) for r in holes]
        for j, i in got:
            rows[j][i] = '1'
        heights['holes'] = [''.join(r) for r in rows]
        with open(hpath + '.part', 'w', encoding='utf-8') as f:
            json.dump(heights, f)
        os.replace(hpath + '.part', hpath)
    if got:
        cells = sorted({(i // heights['res'], j // heights['res']) for j, i in got})
        log(f'{mid}: late bare: {len(got)} sample(s) of {len(cells)} walked cell(s) had no ground in the finished files and no hole mark, now holes (first {cells[:6]})')
    return got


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
    manifest = json.load(open(os.path.join(out, 'scenery.json'), encoding='utf-8'))
    todo = [m for m in manifest if (mids is None or m in mids) and m in maps_ and os.path.exists(os.path.join(out, m + '_height.json'))]
    for mid, lines in par.run_ordered(unit, [(out, m) for m in todo], memory=True, initializer=imp.pool_world, initargs=(maps_,),
                                      longest_first=lambda u: imp.water_pass_size(out, manifest[u[1]])):
        for line in lines:
            log(line)
