"""S-10: one walk for every map. For each map of the imported scenery, the player's way from one way in to every other
way out (the map's connections and its warps), cell by cell over the cells FireRed lets one walk on
(the shortest way, ledges jumped the way they drop), sampled every quarter tile at the height the game stands the
player on (the height file: models.rs Scenery::ground) against the ground that is drawn there (the area's ground
triangles in the scenes, else the game's own ground from the height file where the file marks a hole). Reports, per
map: the longest way, the biggest step between two samples a quarter tile apart (except at a ledge or stairs: within a
tile of a ledge cell), the samples with a step over 0.3, and the samples where the drawn ground is above the player
(the player under the ground) by more than 0.05.

usage: python -I walk_proof.py <assets/letsgo dir> [world.json [map id ...]]
A cave floor is walked from every way to every other (ladder to ladder, MC-3); other maps between every two ways (R24: the ways of an
edge are its runs of open cells). A pair with no walk between them (a strip FireRed walls off) is left out.
"""
import collections
import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import terrain, world_fit, area_rules, scenery_kinds, game_data  # noqa: E402

STEP = 0.25
BIG = 0.3
UNDER = 0.05


def scenery_kinds_floor(mat, tri, cave):
    import scenery_kinds
    return scenery_kinds.is_floor_face(mat, terrain.tri_normal_y(tri), cave)


def drawn_ground(out, entry, hj, w, h):
    """The height of the drawn ground at each sample: the highest ground triangle of the scenes there, None where none."""
    res = hj['res']
    cave = bool(entry.get('cave'))
    top = [[None] * (w * res) for _ in range(h * res)]
    for sc in entry['scenes']:
        if sc.get('fills'):
            continue
        for _, mat, tri in world_fit.glb_triangles(os.path.join(out, os.path.basename(sc['path'])), materials=True):
            if not (scenery_kinds_floor(mat, tri, cave) or scenery_kinds.is_bridge_deck(mat)):     # CE-3: a bridge's deck is ground over its river
                continue
            for j, i, y in terrain.cover(tri[0], tri[1], tri[2], res, w * res, h * res):
                if top[j][i] is None or y > top[j][i]:
                    top[j][i] = y
    return top


def ways(fm, maps):
    """The cells where one comes in or goes out: the open cells of an edge that joins another map (the middle one of
    each connection), and a warp into an outdoor map."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    out = []
    for c in fm['connections']:
        cells = {'up': [(i, 0) for i in range(w)], 'down': [(i, h - 1) for i in range(w)],
                 'left': [(0, j) for j in range(h)], 'right': [(w - 1, j) for j in range(h)]}[c['direction']]
        # Only the cells that meet the neighbour's own cells (the connection's offset).
        nb = maps.get(c['map'])
        if nb:
            keep = []
            for cell in cells:
                a = cell[0] if c['direction'] in ('up', 'down') else cell[1]
                if -c['offset'] <= a < -c['offset'] + (len(nb['tiles'][0]) if c['direction'] in ('up', 'down') else len(nb['tiles'])):
                    keep.append(cell)
            cells = keep or cells
        cells = [cell for cell in cells if area_rules.walkable(fm, *cell)]
        # R24: one way for each run of open cells (Route 24's edge to Cerulean City opens on two strips the bridge's rails keep apart).
        runs = []
        for cell in cells:
            if runs and abs(runs[-1][-1][0] - cell[0]) + abs(runs[-1][-1][1] - cell[1]) == 1:
                runs[-1].append(cell)
            else:
                runs.append([cell])
        for run in runs:
            out.append((f"edge {c['direction']} to {c['map']}", run[len(run) // 2]))
    for wp in fm['warps']:
        if wp['map'] in maps:
            out.append((f"warp to {wp['map']}", tuple(wp['at'])))
    return out


# FireRed's one-way walls (MB_IMPASSABLE_*, lib.rs directional_block): the behaviours that block a step in each direction.
BLOCKS_STEP = {(1, 0): (0x30, 0x34, 0x36), (-1, 0): (0x31, 0x35, 0x37), (0, -1): (0x32, 0x34, 0x35), (0, 1): (0x33, 0x36, 0x37)}


def step_blocked(fm, c, n):
    """MC-10: the game never makes a step from c to n when either cell's behaviour blocks it (as lib.rs collision does)."""
    beh = fm.get('behaviors')
    if not beh:
        return False
    w = len(fm['tiles'][0])
    d = (n[0] - c[0], n[1] - c[1])
    return beh[c[1] * w + c[0]] in BLOCKS_STEP[d] or beh[n[1] * w + n[0]] in BLOCKS_STEP[(-d[0], -d[1])]


def shortest(fm, start, goal):
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    prev = {start: None}
    queue = collections.deque([start])
    while queue:
        c = queue.popleft()
        if c == goal:
            break
        for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            n = (c[0] + dx, c[1] + dz)
            if n not in prev and 0 <= n[0] < w and 0 <= n[1] < h and (n == goal or fm['tiles'][n[1]][n[0]] not in 'XW') and not step_blocked(fm, c, n):
                prev[n] = c
                queue.append(n)
    if goal not in prev:
        return None
    path, c = [], goal
    while c is not None:
        path.append(c)
        c = prev[c]
    return path[::-1]


def reachable_pairs(fm, starts):
    """MC-10: every pair of side-by-side open cells the player can step between, from any way in or out (a pocket reached only by its
    own ladder is walked too, not only the ways from ladder to ladder): [(a, b)], each pair once."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    seen, pairs, queue = set(starts), set(), collections.deque(starts)
    while queue:
        c = queue.popleft()
        for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            n = (c[0] + dx, c[1] + dz)
            if 0 <= n[0] < w and 0 <= n[1] < h and fm['tiles'][n[1]][n[0]] not in 'XW' and not step_blocked(fm, c, n):
                pairs.add(tuple(sorted((c, n))))
                if n not in seen:
                    seen.add(n)
                    queue.append(n)
    return sorted(pairs)


def walk(fm, hj, top, path, ledge_cells):
    res = hj['res']
    ground = lambda x, z: terrain.sample(res, hj['grid'], x, z)
    pts = []
    for a, b in zip(path, path[1:]):
        n = int(round(1 / STEP))
        for k in range(n):
            pts.append((a[0] + (b[0] - a[0]) * k / n, a[1] + (b[1] - a[1]) * k / n))
    pts.append(path[-1])
    big, under, worst, worst_under = 0, 0, 0.0, 0.0
    for p, q in zip(pts, pts[1:]):
        near_ledge = any(abs(p[0] - lx) <= 1.5 and abs(p[1] - lz) <= 1.5 for lx, lz in ledge_cells)
        s = abs(ground(*q) - ground(*p))
        if not near_ledge:
            worst = max(worst, s)
            if s > BIG:
                big += 1
    for p in pts:
        i, j = int(math.floor((p[0] + 0.5) * res)), int(math.floor((p[1] + 0.5) * res))
        if 0 <= j < len(top) and 0 <= i < len(top[0]) and top[j][i] is not None:
            d = top[j][i] - ground((i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5)      # R24: the drawn ground's sample against the ground at that sample's own place (not at the player's, up to half a sample away on a steep slope)
            if d > UNDER:
                under += 1
                worst_under = max(worst_under, d)
                if os.environ.get('WALK_VERBOSE'):
                    print(f'  under the ground at ({p[0]:.2f}, {p[1]:.2f}) by {d:.2f}', file=sys.stderr)
    return len(pts), worst, big, under, worst_under


def main(out, world_path, only=()):
    world = json.load(open(world_path, encoding='utf-8'))
    maps = {m['id']: m for m in world['maps']}
    manifest = json.load(open(os.path.join(out, 'scenery.json'), encoding='utf-8'))
    print('| Map | Ways | Longest way (samples) | Biggest step off a ledge | Samples over 0.3 | Samples under the drawn ground | Deepest |')
    print('|---|---|---|---|---|---|---|')
    bad = 0
    for mid, entry in manifest.items():
        if only and mid not in only:
            continue
        fm = maps[mid]
        w, h = len(fm['tiles'][0]), len(fm['tiles'])
        hj = json.load(open(os.path.join(out, mid + '_height.json'), encoding='utf-8'))
        top = drawn_ground(out, entry, hj, w, h)
        holes = hj.get('holes')
        if holes:
            for j, row in enumerate(holes):
                for i, c in enumerate(row):
                    if c == '1':
                        top[j][i] = None
        ledge = [(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'L']
        import import_letsgo_field
        ledge += sorted(import_letsgo_field.stairs_cells(fm))      # CE-4: rock stairs are a rise like a ledge
        spots = ways(fm, maps)
        longest, worst, big, under, deepest = 0, 0.0, 0, 0, 0.0
        n_ways = 0
        # From the first way in (the first connection, else the first door) to every other way out.
        # R24: every way to every other (a map's ways are not all on one side of a ledge or a rail), the ones that join walked once.
        pairs = ([(x, y) for x in spots for y in spots if x is not y] if entry.get('cave') else
                 [(a, b) for i, a in enumerate(spots) for b in spots[i + 1:]]) if spots else []
        for (na, a), (nb, b) in pairs:
            path = shortest(fm, a, b)
            if path is None:
                continue
            n_ways += 1
            n, wo, bg, ud, dp = walk(fm, hj, top, path, ledge)
            longest, worst, big, under, deepest = max(longest, n), max(worst, wo), big + bg, under + ud, max(deepest, dp)
        if entry.get('cave') and spots:
            # every step the game lets one make from any way (pockets included), not only the shortest ways between ways
            n_pairs = 0
            for a, b in reachable_pairs(fm, [c for _, c in spots]):
                n, wo, bg, ud, dp = walk(fm, hj, top, [a, b], ledge)
                n_pairs += 1
                worst, big, under, deepest = max(worst, wo), big + bg, under + ud, max(deepest, dp)
            print(f'<!-- {mid}: {n_pairs} cell pairs walked from every way -->')
        print(f'| {mid} | {n_ways} | {longest} | {worst:.2f} | {big} | {under} | {deepest:.2f} |')
        bad += big + under
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else game_data.data_file('world.json', os.path.join(HERE, '..', '..')), sys.argv[3:]))
