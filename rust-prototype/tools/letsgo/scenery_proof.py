"""SF-11: the proof counts of the fitted areas, from what the importer wrote (no game, no window).

usage: python scenery_proof.py <out assets dir holding scenery.json> [map id ...]
Per map: FireRed's entries and how many have their door on them (paired, or a building stood there); cells one walks
on with Let's Go geometry standing on them (half or more of the cell, things more than a quarter cell high and not
wholly overhead); blocking cells under half covered, and of them those with no thing of their kind to fill them;
materials no row of letsgo_kinds.json covers. Then FireRed's walkable cells against tools/walkable-sets.json.
Exit 1 when any count that must be zero is not.
"""
import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))
import area_rules, register_areas, scenery_kinds, terrain, wall_faces, world_fit  # noqa: E402


def cliff_face_cells(out, entry, fm):
    """S-30: the cells one walks on (a ledge cell is a face on purpose) that a triangle drawn with a cliff picture covers
    the middle of: a cliff's face laid on flat ground (brown planks). Pictures are the material's second name."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    found = set()
    for s in entry['scenes']:
        for path, mat, tri in world_fit.glb_triangles(os.path.join(out, os.path.basename(s['path'])), materials=True, pictures=True):
            if not (mat.split('|')[-1] or '').startswith('cliff'):
                continue
            for x, z in {(int(math.floor(sum(v[0] for v in tri) / 3 + 0.5)), int(math.floor(sum(v[2] for v in tri) / 3 + 0.5)))}:
                if 0 <= x < w and 0 <= z < h and area_rules.walkable(fm, x, z) and fm['tiles'][z][x] != 'L':
                    found.add((x, z))
    return sorted(found)


def floating_props(out, entry, hj, ground):
    """S-30: props (a lamp post, a bench, a plant) whose lowest part is more than PROP_ON_GROUND above or below the ground
    under it, in what the import wrote. Parts of one prop are stacked (area_rules.stacked)."""
    parts = {}
    for s in entry['scenes']:
        for path, mat, tri in world_fit.glb_triangles(os.path.join(out, os.path.basename(s['path'])), materials=True):
            if scenery_kinds.kind(mat) != 'prop':
                continue
            parts.setdefault((os.path.basename(s['path']), path), []).append((mat, tri))
    props = []
    for (scene, path), tris in parts.items():
        # the triangles of one node, split into pieces that share no vertex
        key = lambda v: (round(v[0], 3), round(v[1], 3), round(v[2], 3))
        parent = {}
        def find(a):
            while parent.setdefault(a, a) != a:
                parent[a] = parent[parent[a]]
                a = parent[a]
            return a
        for _, tri in tris:
            r = find(key(tri[0]))
            for v in tri[1:]:
                parent[find(key(v))] = r
        pieces = {}
        for m, tri in tris:
            pieces.setdefault(find(key(tri[0])), []).append((m, tri))
        for ts in pieces.values():
            xs = [v[0] for _, t in ts for v in t]
            zs = [v[2] for _, t in ts for v in t]
            props.append(dict(kind='prop', tris=ts, bbox=(min(xs), max(xs), min(zs), max(zs)),
                              centre=((min(xs) + max(xs)) / 2, (min(zs) + max(zs)) / 2), low=min(v[1] for _, t in ts for v in t)))
    bad = []
    for group in area_rules.stacked(props):
        d = area_rules.prop_off_ground(dict(parts=group), ground)
        if d is not None:
            base = min(group, key=lambda p: p['low'])
            bad.append((round(base['centre'][0], 1), round(base['centre'][1], 1), round(d, 2)))
    return sorted(bad)


WADE = 0.3     # CE-3: water drawn within this of the player's height, with no ground between, is water under the player


def drawn_tops(out, entry, hj, w, h):
    """CE-3, CE-5: from the scenes as written, per sample of the height file: the highest water surface drawn there and the highest
    ground (or bridge deck) drawn there; None where there is none. The game's own fill (the file's holes) is ground at the player's height."""
    import terrain
    res = hj['res']
    cave = bool(entry.get('cave'))
    water = [[None] * (w * res) for _ in range(h * res)]
    ground = [[None] * (w * res) for _ in range(h * res)]
    for s in entry['scenes']:
        if s.get('fills'):
            continue
        for _, mat, tri in world_fit.glb_triangles(os.path.join(out, os.path.basename(s['path'])), materials=True):
            k = scenery_kinds.kind(mat)
            if k == 'water':
                grid = water
            elif terrain.is_ground(mat, cave) or scenery_kinds.is_bridge_deck(mat):
                grid = ground
            else:
                continue
            for j, i, y in terrain.cover(tri[0], tri[1], tri[2], res, w * res, h * res):
                if grid[j][i] is None or y > grid[j][i]:
                    grid[j][i] = y
    for j, row in enumerate(hj.get('holes') or []):
        for i, c in enumerate(row):
            if c == '1' and ground[j][i] is None:
                ground[j][i] = terrain.sample(res, hj['grid'], (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5)
    return water, ground


def water_under_player(fm, hj, water, ground):
    """CE-3: the cells one walks on whose middle has water drawn within WADE of the player's height and no ground or deck at or above
    that water (up to a step above the player): one would wade there. Must be 0."""
    import terrain
    res = hj['res']
    found = []
    for z, row in enumerate(fm['tiles']):
        for x, ch in enumerate(row):
            if not area_rules.walkable(fm, x, z):
                continue
            j, i = z * res + res // 2, x * res + res // 2
            wl = water[j][i]
            if wl is None:
                continue
            g = terrain.sample(res, hj['grid'], x, z)
            top = ground[j][i]
            if abs(wl - g) <= WADE and not (top is not None and top >= wl - 0.02):
                found.append((x, z))
    return found


def dry_water(fm, hj, water):
    """CE-5: FireRed's water cells with no water drawn (under half of the cell's samples) and no pond of the game's: must be 0."""
    res = hj['res']
    ponded = {tuple(c) for p in hj.get('ponds', []) for c in p['cells']}
    found = []
    for z, row in enumerate(fm['tiles']):
        for x, ch in enumerate(row):
            if ch != 'W' or (x, z) in ponded:
                continue
            wet = sum(1 for j in range(z * res, (z + 1) * res) for i in range(x * res, (x + 1) * res) if water[j][i] is not None)
            if wet * 2 < res * res:
                found.append((x, z))
    return found


def buried_water(fm, hj, water):
    """SV-8, R1b: FireRed's water cells whose ground at the middle is not under the water drawn there. The floor the game draws under the
    height map (presentation.rs floor_rows: each corner the lowest of the 25 half-tile points round it, 0.35 under that) then lies at
    most 0.35 under the water's level, and the Sevii seas lay it over them (12-08). A cell named here may still show its water where
    the corners' lowest points lie deeper: the count names at least every cell that hides its sea. Must be 0."""
    res = hj['res']
    ponded = {tuple(c) for p in hj.get('ponds', []) for c in p['cells']}
    found = []
    for z, row in enumerate(fm['tiles']):
        for x, ch in enumerate(row):
            if ch != 'W' or (x, z) in ponded:
                continue
            top = water[z * res + res // 2][x * res + res // 2]
            if top is not None and terrain.sample(res, hj['grid'], x, z) >= top:
                found.append((x, z))
    return found


IMPORTER_FLOOR = ('_walk', '_fills', '_skirt', '_bank', '_wet', '_rock', '_bed', '_water', '_foam', '_doors')


def is_importer_floor(path):
    """`path` (a scene file of scenery.json) is a file the importer made itself for the floor, the rock round it or the water: `<map>_walk.glb`, `_fills`, `_skirt`..."""
    return os.path.basename(path)[:-4].endswith(IMPORTER_FLOOR) if path.endswith('.glb') else False


def standing_cells(fm, maps, samples, door_cells):
    """The cells one walks on with Let's Go geometry standing on them: half or more of the cell's samples, a door's cells apart, and only a cell a walk reaches
    (area_rules.reached, rule F, D-1287): a filler tile outside a cave's wall is no walked cell, the rock over it is the wall."""
    reached = area_rules.reached(fm, maps)
    return sorted(c for c, ss in samples.items() if area_rules.walkable(fm, *c) and c in reached and c not in door_cells and len(ss) >= world_fit.SUB ** 2 / 2)


def counts(out, mid, entry, maps):
    fm = maps[mid]
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    hj = json.load(open(os.path.join(out, mid + '_height.json'), encoding='utf-8'))
    cave = bool(entry.get('cave'))
    if cave:
        fm = area_rules.with_closed_ledges_as_wall(fm)[0]      # MC-2: the importer makes a cave's closed ledge cells wall; so does the proof
    ground = lambda x, z: terrain.sample(hj['res'], hj['grid'], x, z)
    samples = {}
    what = {}
    mats = set()
    for si, s in enumerate(entry['scenes']):
        for path, mat, tri in world_fit.glb_triangles(os.path.join(out, os.path.basename(s['path'])), materials=True):
            mats.add(mat)
            if not scenery_kinds.is_standing(mat, cave):
                continue
            if is_importer_floor(s['path']):
                continue        # BUG-3d511dda: the floor and rock the importer lays itself (a walk quad on a rise wears a cliff material) is never a thing that stands on a cell
            if cave and scenery_kinds.is_floor_face(mat, terrain.tri_normal_y(tri), cave):
                continue        # MC-2: an up-facing rock triangle is a cave's floor, not a wall standing on it
            cx, cz = sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3
            g = ground(cx, cz)
            # SF-5a: what stands on a cell is what lies below head height there; a crown above it stands on nothing.
            if True:
                for sx, sz in world_fit.low_samples(tri, g):
                    c = (sx // world_fit.SUB, sz // world_fit.SUB)
                    samples.setdefault(c, set()).add((sx, sz))
                    w_ = what.setdefault(c, {})
                    key = (os.path.basename(s['path']), scenery_kinds.kind(mat), path.rsplit('/', 1)[-1])
                    w_[key] = w_.get(key, 0) + 1
    # An entry's own cells are where its door stands (SF-4a), not a walkable cell anything stands on.
    door_cells = {tuple(c) for e in world_fit.entries(fm, maps) for c in e['cells']}
    standing = standing_cells(fm, maps, samples, door_cells)
    entries = world_fit.entries(fm, maps)
    fit = entry.get('fit', {})
    doored = {tuple(d['tile']) for d in fit.get('buildings', [])}
    on = sum(1 for e in entries if tuple(e['at']) in doored)
    uncovered = [(x, z) for z in range(h) for x in range(w) if fm['tiles'][z][x] == 'X' and hj['cover'][z][x] < 0.5]
    filled = {tuple(f['cell']) for f in hj.get('fill', []) if f.get('drawn')}
    unfilled = [c for c in uncovered if c not in filled]
    # D-260: the game's own filler stands where <map>_walls.json lists a blocked cell (models.rs lowers its cover there). A cell under half covered,
    # in no fill and in no walls file is open: nothing stands on it. A map with no walls file (the importer writes none for an underground map) fails.
    walls_path = os.path.join(out, wall_faces.walls_name(mid))
    walls = None
    if os.path.exists(walls_path):
        walls = {tuple(c) for c in json.load(open(walls_path, encoding='utf-8')).get('cells', [])}
    # Open only where a side is met (a neighbour one walks on, as wall_faces.sides reads it); a cell with none is interior, hidden behind the others.
    def met(c):
        return any(0 <= c[0] + dx < w and 0 <= c[1] + dz < h and fm['tiles'][c[1] + dz][c[0] + dx] in wall_faces.OPEN_TILES for dx, dz in ((0, -1), (0, 1), (-1, 0), (1, 0)))
    missing = None if walls is None else [c for c in unfilled if c not in walls]
    open_cells, interior, shown = None, 0, 0
    if missing is not None:
        # The side rule the file is written by, read again from the scenes: a cell with a side met that is under FACE_SHOWN is bare and must be in the
        # file (open if it is not); a cell with sides met that are all shown needs no filler (`shown`); one with no side met is interior.
        import import_letsgo_field
        bare = set(wall_faces.bare_cells(fm, wall_faces.map_samples(out, entry, fm, ground, import_letsgo_field.bridge_cover)))
        open_cells = [c for c in missing if c in bare]
        shown = sum(1 for c in missing if c not in bare and met(c))
        interior = len(missing) - len(open_cells) - shown
    water, drawn = drawn_tops(out, entry, hj, w, h)
    return dict(map=mid, entries=len(entries), doors_on=on, wade=water_under_player(fm, hj, water, drawn), dry_water=dry_water(fm, hj, water), buried_water=buried_water(fm, hj, water), standing_on_walkable=len(standing),
                blocking=sum(row.count('X') for row in fm['tiles']), uncovered=len(uncovered), unfilled=len(unfilled), open_cells=open_cells, interior=interior, shown=shown, walls_missing=walls is None and fm.get('map_type') != 'MAP_TYPE_UNDERGROUND',
                unclassified=len(scenery_kinds.unclassified(m for m in mats if m)),
                grass_missing=len(hj.get('grass_missing', [])), models=len(entry.get('models', [])) or 1,
                shrunk=sum(1 for b in fit.get('buildings', []) if b.get('shrunk')),
                standing_cells=[(c, max(what[c], key=what[c].get)) for c in standing],
                no_door=[e['at'] for e in entries if tuple(e['at']) not in doored],
                cliff_faces=cliff_face_cells(out, entry, fm), floating_props=floating_props(out, entry, hj, ground),
                risers=risers(fm, hj), hole_cells=hj.get('hole_cells', []), ladders=fit.get('ladders', []),
                warps_without_ladder=fit.get('warps_without_ladder', []), cave=cave)


def risers(fm, hj):
    """S-31: the pairs of side-by-side walkable cells (no ledge, wall or water) whose ground stands more than a step
    apart: a riser between two cells FireRed puts on one level. Must be 0 in every area."""
    import import_letsgo_field
    return import_letsgo_field.riser_pairs(fm, hj['grid'], hj['res'])


# The README's areas (tests/readme_facts.rs AREAS): which rows a map's scenery answers for.
AREAS = [('Pallet Town', ['pallet']), ('Route 1', ['route1']), ('Viridian City', ['viridian']), ('Route 22', ['route22']),
         ('Route 2', ['route2']), ('Viridian Forest', ['viridian_forest']), ('Pewter City', ['pewter']),
         ('Route 3', ['route3']), ('Mt. Moon', ['mt_moon_1f', 'mt_moon_b1f', 'mt_moon_b2f']), ('Route 4', ['route4']),
         ('Cerulean City', ['cerulean']), ('Route 24 and Route 25', ['route24', 'route25']),
         ('Vermilion City, Route 5, Route 6 and Route 11', ['vermilion', 'route5', 'route6', 'route11']), ('The rest of Kanto', [])]


def readme_rows():
    """{area: its README "Let's Go scenery" answer}."""
    path = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(HERE))), 'README.md')
    out = {}
    for line in open(path, encoding='utf-8'):
        cols = [c.strip() for c in line.strip().strip('|').split('|')]
        if len(cols) == 6:
            out[cols[0]] = cols[2]
    return out


def says(readme, mid):
    area = next((a for a, ms in AREAS if mid in ms), None)
    return readme.get(area, '-')


def main(argv):
    if len(argv) < 2:
        print(__doc__.splitlines()[2])
        return 2
    out = argv[1]
    old = scenery_kinds.older_import(out)
    if old:
        print(old)
        return 1
    manifest = json.load(open(os.path.join(out, 'scenery.json'), encoding='utf-8'))
    maps = register_areas.world()
    want = argv[2:] or list(manifest)
    readme = readme_rows()
    import import_letsgo_field
    print('| Map | Models | Entries with door on / all | Buildings scaled down | Standing on walkable cells | '
          'Blocking cells under half covered / all (D-260: of those, in no fill) / interior: in no fill and no walls file, no side met / shown: sides met all drawn / open: a side met under half covered and in no walls file | Unclassified materials | '
          'Tall grass without Let\'s Go grass | Cliff faces on cells one walks on | Props off the ground | Walkable-to-walkable risers | Water under the player | FireRed water with none drawn | Water over ground at or above it | Drawn by the game (MAPS) | README says |')
    print('|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|')
    detail = []
    bad = False
    for mid in want:
        c = counts(out, mid, manifest[mid], maps)
        print(f"| {mid} | {c['models']} | {c['doors_on']} / {c['entries']} | {c['shrunk']} | {c['standing_on_walkable']} | "
              f"{c['uncovered']} / {c['blocking']} ({c['unfilled']}) / {c['interior']} / {c['shown']} / {'no walls file' if c['walls_missing'] else len(c['open_cells'] or [])} | {c['unclassified']} | {c['grass_missing']} | {len(c['cliff_faces'])} | {len(c['floating_props'])} | {len(c['risers'])} | {len(c['wade'])} | {len(c['dry_water'])} | {len(c['buried_water'])} | "
              f"{'Yes' if mid in import_letsgo_field.MAPS or mid in import_letsgo_field.UPCOMING else 'No'} | {says(readme, mid)} |")
        for cell, (scene, kind, node) in c['standing_cells']:
            detail.append(f'- {mid} cell {list(cell)}: {kind} {node} ({scene})')
        for at in c['no_door']:
            detail.append(f'- {mid} entry {list(at)}: no door on it')
        for cell in c['cliff_faces']:
            detail.append(f'- {mid} cell {list(cell)}: a cliff face drawn on a cell one walks on')
        for x, z, d in c['floating_props']:
            detail.append(f'- {mid} prop at {x}, {z}: its base is {d} tiles from the ground')
        for a, b2, d in c['risers'][:8]:
            detail.append(f'- {mid} cells {list(a)} and {list(b2)}: a riser of {d} between two walkable cells')
        for cell in c['wade'][:8]:
            detail.append(f'- {mid} cell {list(cell)}: water is drawn at the height one walks at, with no ground or deck between (CE-3)')
        for cell in c['dry_water'][:8]:
            detail.append(f'- {mid} cell {list(cell)}: FireRed has water here and none is drawn (CE-5)')
        for cell in c['buried_water'][:8]:
            detail.append(f'- {mid} cell {list(cell)}: its ground at the middle is not under the water drawn there (SV-8)')
        bad |= bool(c['risers']) or bool(c['wade']) or bool(c['dry_water']) or bool(c['buried_water'])
        if c['cave']:
            # MC-2: no walkable cell's floor is the game's hole fill; MC-3: every ladder warp of the floor has its ladder.
            for cell in c['hole_cells']:
                detail.append(f'- {mid} cell {list(cell)}: its floor is the hole fill of the game, not the one of Lets Go (MC-2)')
            for l in c['ladders']:
                detail.append(f"- {mid} ladder kept on the warp {l['warp']} to {l['to']}, moved by {l['move']} (MC-3)")
            for cell in c['warps_without_ladder']:
                detail.append(f'- {mid} warp {cell}: no ladder of Lets Go near it (MC-3 finding)')
            bad |= bool(c['hole_cells']) or bool(c['warps_without_ladder'])
        for cell in (c['open_cells'] or [])[:8]:
            detail.append(f'- {mid} cell {list(cell)}: a blocked cell with a side one meets under half covered, in no fill and in no walls file: nothing stands on it (D-260)')
        if c['walls_missing']:
            detail.append(f'- {mid}: no {wall_faces.walls_name(mid)} beside the import')
        bad |= bool(c['cliff_faces']) or bool(c['floating_props'])
        bad |= c['doors_on'] < c['entries'] or c['standing_on_walkable'] > 0 or c['walls_missing'] or bool(c['open_cells']) or c['unclassified'] > 0
    if detail:
        print()
        print('Cells and entries still open:')
        print('\n'.join(detail))
    import test_walkable_unchanged
    walk = test_walkable_unchanged.main(['x'])
    return 1 if bad or walk else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
