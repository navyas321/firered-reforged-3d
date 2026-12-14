# tools/letsgo_released: the field importer AS RELEASED (the 0.10.x file and the helpers it imports, unchanged).
# It exists so that Pallet Town's and Route 1's scenery files stay byte for byte what players already have: the new
# importer (tools/letsgo/import_letsgo_field.py) runs this one for the released maps, then makes the new maps.
# The test that proves the bytes: tools/letsgo/test_released_importer.py (runs where FIRERED_LETSGO_ROMFS is set).
# It goes away when Pallet Town and Route 1 are re-fitted by the new importer and their look is accepted.
# One change since (C39, 0.19.x, the lead's call 12-08): on Route 1 (FireRed's own ground) every tree, hedge and boulder stands on that
# ground by its foot (gf2glb.convert `stand`, the rule of tools/letsgo/scenery_kinds.py): Route 1's file changed, Pallet Town's did not.
# Since #776 (tree crowns by trunk class) the files of route1, and of any Pallet tree on a seam, change again; the pins of
# tools/letsgo/test_released_importer.py were already stale before that and are not brought up to date by it.
"""Import Let's Go field scenery into the Rust slice.

usage: python import_letsgo_field.py <Let's Go RomFS root> <out assets dir>
Reads bin/archive/field/<area>.gfpak (textures) and <area>/<model>.gfpak,
writes <out>/<map>_<n>.glb, <out>/<map>_height.json and <out>/scenery.json.
The root transform maps Let's Go units (100 per tile) onto FireRed tile
coordinates. Maps of one Let's Go area share its coordinate frame: a map's root is
its neighbour's shifted by FireRed's connection between them (Route 1 is Pallet
Town's root moved by Route 1's height, as Route 1 lies north of it).

overlay=True: the FireRed layout differs (Route 1 has ledges and tree rows Let's Go
dropped), so Let's Go trees are kept only on FireRed blocking tiles, Let's Go
encounter grass is removed, and the slice dresses FireRed trees / ledges / grass with
kit pieces standing on the Let's Go heightmap.

Every map, by rule (world_fit.py; design WORLD-reads-as-it-plays):
- WR-10: each building moves so that its drawn door stands on FireRed's entry tile, each sign onto FireRed's
  sign cell; doors or entry tiles the rule cannot pair are printed by name.
- WR-7: a map whose ground is FireRed's own starts at the height of the maps already made beside it, measured
  along the shared edge over the cells open in both.
- BL-3103: a map drawn by its own model lists the samples where the model has no ground (not under water), and
  the game draws ground there.
- The height file carries, per cell, how much the area's models cover it (things more than a quarter of a tile
  high): the game fills a blocked cell that is under half covered (WR-2, WR-3).
"""
import os, sys, json, hashlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gfpak, bntx, gf2glb, gfbmdl, terrain, world_fit

PALLET = (-8.86, 0.09, 0.01)
MAPS = {
    'pallet': dict(
        area='area02', root=PALLET, overlay=False,
        models=[('town001_00', None), ('sea_00', (-2500, 6000, -500, 4500))]),
    'route1': dict(
        area='area02', frame_of='pallet', overlay=True,
        models=[('road001_00', None)],
        drop_materials=('grass_s03', 'grass_s04', 'bm_signboard'),
        # D-184 (LS-3b): FireRed's ledge rows decide the ground; the model's own ground is dropped and the game
        # draws the new one with Let's Go's ground textures and cliff faces.
        ground='firered'),
}


def world():
    w = json.load(open(os.path.join(os.path.dirname(__file__), '..', '..', 'data', 'world.json'), encoding='utf8'))
    return {m['id']: m for m in w['maps']}


def fr_map(mid):
    return world()[mid]


def same_frame(maps, root, frm, to):
    """The root of map `to` in the Let's Go frame `root` of map `frm`, from FireRed's connection between them."""
    tx, tz, s = root
    a, b = maps[frm], maps[to]
    for c in a['connections']:
        if c['map'] != to:
            continue
        ox, oz = {'up': (c['offset'], -len(b['tiles'])), 'down': (c['offset'], len(a['tiles'])),
                  'left': (-len(b['tiles'][0]), c['offset']), 'right': (len(a['tiles'][0]), c['offset'])}[c['direction']]
        return (tx - ox, tz - oz, s)
    raise SystemExit(f'{to} is not connected to {frm}: no shared Let\'s Go frame')


def edge_level(fm, grid, res, maps, made, log=print):
    """WR-7: how much to raise a map's own ground (made with base 0) so it meets the maps already made beside it:
    along each shared edge, the neighbour's height at the edge minus this map's, over the cells open in both maps
    (all the edge's cells if none is open). Several neighbours: the mean, weighted by their cells. Returns
    (offset, [(connection, residual)])."""
    measured = []
    for c in fm['connections']:
        nb = made.get(c['map'])
        if nb is None:
            continue
        edge = world_fit.shared_edge(fm, maps[c['map']], c)
        cells = [(a, b) for a, b, both in edge if both] or [(a, b) for a, b, _ in edge]
        opposite = world_fit.OPPOSITE[c['direction']]
        diffs = []
        for a, b in cells:
            ax, az = world_fit.edge_point(fm, a, c['direction'])
            bx, bz = world_fit.edge_point(maps[c['map']], b, opposite)
            # Just inside each map's edge (a sample at the edge itself would read the other side's slope).
            ins = 0.5 / res
            ia = {'up': (0, ins), 'down': (0, -ins), 'left': (ins, 0), 'right': (-ins, 0)}[c['direction']]
            ib = {'up': (0, -ins), 'down': (0, ins), 'left': (-ins, 0), 'right': (ins, 0)}[c['direction']]
            own = terrain.sample(res, grid, ax + ia[0], az + ia[1])
            theirs = terrain.sample(nb['res'], nb['grid'], bx + ib[0], bz + ib[1])
            diffs.append(theirs - own)
        if diffs:
            measured.append((c, sum(diffs) / len(diffs), len(diffs)))
            log(f"{fm['id']}: edge with {c['map']} ({c['direction']}): {len(diffs)} cell(s), the neighbour {sum(diffs) / len(diffs):+.3f} higher")
    if not measured:
        return 0.0, []
    total = sum(n for _, _, n in measured)
    offset = sum(d * n for _, d, n in measured) / total
    return offset, [(c, d - offset) for c, d, _ in measured if abs(d - offset) > 0.005]


def blend_edges(fm, grid, res, residuals, rows=3):
    """WR-7: where two neighbours disagree, the ground is blended toward each edge's own height over the three rows
    nearest it, so no step is left at any seam."""
    H, W = len(grid), len(grid[0])
    for c, r in residuals:
        for j in range(H):
            for i in range(W):
                x, z = (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5
                d = {'up': z + 0.5, 'down': len(fm['tiles']) - 0.5 - z, 'left': x + 0.5, 'right': len(fm['tiles'][0]) - 0.5 - x}[c['direction']]
                if d < rows:
                    grid[j][i] = round(grid[j][i] + r * (1 - d / rows), 3)


def main(romfs, out, work):
    field = os.path.join(romfs, 'bin', 'archive', 'field')
    os.makedirs(out, exist_ok=True)
    os.makedirs(work, exist_ok=True)
    maps = world()
    manifest = {}
    made = {}  # each map's height grid, as written
    roots = {}
    for mid, cfg in MAPS.items():
        area = cfg['area']
        fm = maps[mid]
        w, h = len(fm['tiles'][0]), len(fm['tiles'])
        root = cfg['root'] if 'root' in cfg else same_frame(maps, roots[cfg['frame_of']], cfg['frame_of'], mid)
        roots[mid] = root
        texdir = os.path.join(work, 'tex', area)
        if not os.path.isdir(texdir):
            for _, d in gfpak.read(os.path.join(field, area + '.gfpak')):
                if d[:4] == b'BNTX':
                    bntx.export(d, texdir)
        loaded = []
        for name, clip in cfg['models']:
            files = gfpak.read(os.path.join(field, area, name + '.gfpak'))
            mdl = max(files, key=lambda f: len(f[1]))[1]
            tmp = os.path.join(work, name + '.gfbmdl')
            open(tmp, 'wb').write(mdl)
            loaded.append((name, clip, tmp, gfbmdl.load(mdl)))
        entries = []
        heights = None
        fit = None
        bad = cfg.get('drop_materials', ())
        for i, (name, clip, tmp, m) in enumerate(loaded):
            drop = None
            kept_trees = []
            lift = None
            stand = None
            shift = None
            holes = None
            if i == 0:
                # WR-10: buildings onto their doors' entry tiles, signs onto FireRed's sign cells.
                parts = world_fit.parts(m, root, gf2glb.decode_vertices)
                fn, fit = world_fit.fit_moves(parts, fm, maps, mid)
                s = root[2]
                shift = {}
                for p in parts:
                    if any(b in n for n in p['mats'] for b in bad):
                        continue
                    dx, dz = fn(p)
                    if dx or dz:
                        shift[(p['group'], p['first'])] = (dx / s, dz / s)
                for d in fit['doors']:
                    print(mid, 'door', d['tile'], 'opens', d['opening'], 'building moved', d['move'])
                for sg in fit['signs']:
                    print(mid, 'sign onto', sg['cell'], 'moved', sg['move'])
            if i == 0 and cfg.get('ground') == 'firered':
                # Everything kept moves by the change of ground under it (rule 3 of D-184); the ground meets the
                # maps beside it at their height along the cells open in both (WR-7).
                res, old = terrain.heightmap(m, root, w, h)
                res, new = terrain.firered_ground(fm['tiles'], 0.0, 8)  # 8 per tile: steep terrace faces
                offset, residuals = edge_level(fm, new, res, maps, made)
                new = [[round(v + offset, 3) for v in row] for row in new]
                blend_edges(fm, new, res, residuals)
                tx, tz, sc = root
                lift = lambda x, z, old=old, new=new, res=res, tx=tx, tz=tz, sc=sc: (
                    terrain.sample(res, new, x * sc + tx, z * sc + tz) - terrain.sample(res, old, x * sc + tx, z * sc + tz)) / sc
                # C39: each tree, hedge and boulder by its foot on that ground (the census: tools/letsgo/float_census.py).
                stand = lambda x, z, new=new, res=res, tx=tx, tz=tz, sc=sc: terrain.sample(res, new, x * sc + tx, z * sc + tz) / sc
                print(mid, 'ground from FireRed: raised', round(offset, 3), 'south edge', round(new[-1][0], 2), 'north edge', round(new[0][0], 2))
            if i == 0:
                # Let's Go's trees: on a map whose layout differs only those on FireRed's blocking cells; on every map
                # none whose canopy covers a cell one can walk on (WR-4).
                res0, grid0 = terrain.heightmap(m, root, w, h)
                at = lambda x, z, g=grid0, r=res0: terrain.sample(r, g, x, z)
                cull, trunks, keep = terrain.tree_filter(m, root, fm['tiles'], cull_walkable=cfg['overlay'], ground=at)
                own_ground = cfg.get('ground') == 'firered'
                drop = lambda n, c, cull=cull, bad=bad, own=own_ground: any(b in n for b in bad) or cull(n, c) or (own and terrain.is_ground(n))
                print(mid, name, 'trees kept %d / %d' % (sum(keep), len(keep)))
                tx, tz, s = root
                if cfg['overlay']:
                    kept_trees = [[round(x * s + tx, 2), round(z * s + tz, 2)] for (x, z), k in zip(trunks, keep) if k]
            dst = os.path.join(out, '%s_%d.glb' % (mid, i))
            info = gf2glb.convert(tmp, texdir, dst, root=root, clip=clip, drop=drop, lift=lift, shift=shift, stand=stand)
            entries.append(dict(path='letsgo/%s_%d.glb' % (mid, i), source='bin/archive/field/%s/%s.gfpak' % (area, name),
                                sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info))
            if i == 0:
                if lift is not None:
                    grid = new
                else:
                    res, grid, holes = terrain.heightmap(m, root, w, h, holes=True)
                    water = terrain.water_mask([x[3] for x in loaded], root, w, h, res)
                    # One sample round the water too: the bed's edge is the water's, not a missing ground.
                    wet = [[any(water[jj][ii] for jj in range(max(0, j - 1), min(len(water), j + 2))
                                for ii in range(max(0, i - 1), min(len(water[0]), i + 2))) for i in range(len(water[0]))]
                           for j in range(len(water))]
                    holes = [[holes[j][i] and not wet[j][i] for i in range(len(holes[0]))] for j in range(len(holes))]
                heights = dict(res=res, width=w, height=h, grid=grid, trees=kept_trees)
                if lift is None and not cfg['overlay']:
                    # WR-8: how the model's own ground looks along each edge, for the ground the game draws there.
                    heights['edge_tints'] = world_fit.edge_tints(m, root, fm, maps, texdir, gf2glb.decode_vertices, gf2glb.choose,
                                                                 gf2glb.tex_name, terrain.is_ground)
                    print(mid, 'ground look along its edges against the kit grass', heights['edge_tints'])
                if holes is not None:
                    heights['holes'] = [''.join('1' if v else '0' for v in row) for row in holes]
                    print(mid, 'ground missing from the model at', sum(r.count('1') for r in heights['holes']), 'samples (drawn by the game)')
                made[mid] = heights
            print(mid, name, info)
        # How much of each cell the area's models cover, as the game draws them (after every move).
        node_tris = [t for e in entries for t in world_fit.glb_triangles(os.path.join(out, os.path.basename(e['path'])))]
        g = heights
        heights['cover'] = world_fit.cover([t for p, t in node_tris if not world_fit.walk_through(p)],
                                           lambda x, z, g=g: terrain.sample(g['res'], g['grid'], x, z), w, h)
        # A fence the game fits onto its run, and a sign on its cell, show their cells (world_fit.line_pieces); so do
        # the buildings over their own footprints (world_fit.building_cells).
        mat_tris = [t for e in entries for t in world_fit.glb_triangles(os.path.join(out, os.path.basename(e['path'])), materials=True)]
        heights['buildings'] = world_fit.building_boxes(mat_tris)
        for x, z in world_fit.line_pieces(fm, node_tris) | world_fit.building_cells(fm, heights['buildings']):
            heights['cover'][z][x] = 1.0
        json.dump(heights, open(os.path.join(out, mid + '_height.json'), 'w'))
        manifest[mid] = dict(scenes=entries, overlay=cfg['overlay'], heights='letsgo/%s_height.json' % mid,
                             fit=dict(doors=fit['doors'], signs=fit['signs'], unmatched_doors=fit['unmatched_doors'],
                                      unmatched_tiles=fit['unmatched_tiles'], buildings_without_door=fit['buildings_without_door']))
        if cfg.get('ground'):
            manifest[mid]['ground'] = cfg['ground']
    json.dump(manifest, open(os.path.join(out, 'scenery.json'), 'w'), indent=1)

if __name__ == '__main__':
    work = os.environ.get('FR3D_LETSGO_WORK') or os.path.join(os.path.dirname(os.path.abspath(__file__)), 'work')
    main(sys.argv[1], sys.argv[2], work)
