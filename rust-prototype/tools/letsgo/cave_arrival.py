"""Cave floors registered by ARRIVAL (D-890, D-892): a cave floor's root (where Let's Go's model of it stands on FireRed's cell grid) comes from
Let's Go's own placement data and FireRed's warps, never from a score.

Let's Go's `bin/archive/field/placement.gfpak` has one FlatBuffers file per area folder; its root field 0 lists one record per zone (floor). A
record's field 0 is the zone table (field 1 = fnv1a64 of the zone name, which bin/field/param/placement/table/ZoneNameHashTable.tbl lists) and its
field 4 lists the zone's warps: each has its position in the floor's own model units (x, y, z), the zone it leads to, and the point where one
arrives in that zone (x, y, z) and the area folder of that zone.

FireRed's side: the floor's warps in the map's event order (data/maps/<map>/map.json warp_events), each with its cell and the cell it leads to.

The rule, one for every cave:
 * An ENTRANCE floor (it has a warp to a map that is not a cave floor of the table) takes its root from its own first ladder pair: FireRed's first
   warp in event order to another floor of the cave that HAS a Let's Go counterpart (a skipped warp is logged), against each warp of Let's Go's zone that leads to that floor's zone. The door must agree: of
   Let's Go's exits (its warps to zones that are not cave floors) and FireRed's exits, one pair gives the same x of the root. (An exit stands beyond
   the map's edge as a trigger, so the door gives x only.) The candidates left must give one root, else a named error.
 * Every other floor is reached by the walk over FireRed's warps from the entrance floors, floors in the order the table lists them, each floor's
   warps in event order. The first warp that reaches a floor and has a Let's Go counterpart fixes its root (D-895; each skipped warp is logged, "no Let's Go ladder"): FireRed's warp cell W in the floor already placed has its Let's Go
   counterpart (the zone's warp to the new floor whose position, on the placed root, is W's cell); the point where that warp arrives in the new
   floor is next to the ladder one climbs there, which is the zone's warp back to the first floor nearest to the arrival point; root = FireRed's
   cell at the arrival end of W minus that ladder's position / 100.
 * A root is on the model's own grid: its cell edges are multiples of 100 units, FireRed's lie at k - 0.5, so root = floor(v) + 0.5 (the model cell the position lies in).
 * A floor with no counterpart, no agreement or no unique root stops with CaveArrivalError naming it; nothing is guessed."""
import math
import os
import struct

CELL = 100.0         # Let's Go units to a cell
MB_LADDER = 0x61     # pokefirered include/constants/metatile_behaviors.h:73


class CaveArrivalError(Exception):
    roots = None   # the floors that were placed before the walk stopped


def _u32(b, o):
    return struct.unpack_from('<I', b, o)[0]


def _tab(b, o):
    vt = o - struct.unpack_from('<i', b, o)[0]
    n = struct.unpack_from('<H', b, vt)[0]
    out = {}
    for k in range((n - 4) // 2):
        off = struct.unpack_from('<H', b, vt + 4 + 2 * k)[0]
        if off:
            out[k] = o + off
    return out


def _ref(b, p):
    return p + _u32(b, p)


def _vec(b, p):
    v = _ref(b, p)
    return [_ref(b, v + 4 + 4 * i) for i in range(_u32(b, v))]


def _f(b, t, k):
    return struct.unpack_from('<f', b, t[k])[0] if k in t else 0.0


def _q(b, t, k):
    return struct.unpack_from('<Q', b, t[k])[0] if k in t else None


def _s(b, t, k):
    if k not in t:
        return ''
    v = _ref(b, t[k])
    return b[v + 4:v + 4 + _u32(b, v)].decode()


def zone_warps(romfs):
    """{zone name (e.g. 'r020d0101'): [dict(at=(x, z), to=zone name, arrive=(x, z), area=folder)]}: the warps of each zone of
    placement.gfpak, positions and arrival points in the zone's own model units."""
    import gfpak
    nb = open(os.path.join(romfs, 'bin', 'field', 'param', 'placement', 'table', 'ZoneNameHashTable.tbl'), 'rb').read()
    names, o = {}, 8
    while o + 10 <= len(nb):
        h, n = struct.unpack_from('<QH', nb, o)
        names[h] = nb[o + 10:o + 10 + n - 1].decode('latin-1')
        o += 10 + n
    out = {}
    for _, b in gfpak.read(os.path.join(romfs, 'bin', 'archive', 'field', 'placement.gfpak')):
        try:
            zones = _vec(b, _tab(b, _u32(b, 0))[0])
        except (KeyError, struct.error, IndexError):
            continue   # not a placement file (the pack holds other files too)
        for z in zones:
            try:
                zt = _tab(b, z)
                zone = names[_q(b, _tab(b, _ref(b, zt[0])), 1)]
            except (KeyError, struct.error, IndexError):
                continue
            ws = []
            for w in (_vec(b, zt[4]) if 4 in zt else []):
                wt = _tab(b, _ref(b, _tab(b, w)[0]))
                tr = _tab(b, _ref(b, wt[0]))
                ws.append(dict(at=(_f(b, tr, 0), _f(b, tr, 2)), to=names.get(_q(b, wt, 1)), arrive=(_f(b, wt, 2), _f(b, wt, 4)), area=_s(b, wt, 9)))
            out[zone] = ws
    return out


def beside(at, point):
    """Whether `point` lies in the cell of `at` or in one of the eight cells round it (a cell is 100 model units)."""
    return all(abs(math.floor(a / CELL) - math.floor(p / CELL)) <= 1 for a, p in zip(at, point))


# Floors of a cave Let's Go redrew, with no ladder pair and so no row in letsgo_roots.json (D-899); they are drawn from the kit.
ROWLESS = ('cerulean_cave_b1f', 'seafoam_islands_b4f')


def door_exits(exits, floor_warps, arrive):
    """The exits of a floor that lie beyond the arrival point `arrive` in its column (the same cell in x, or in z), on the outer side of the
    floor: away from the middle of all the floor's warps (the exits stand past the map's edge, as triggers)."""
    mx = sum(w['at'][0] for w in floor_warps) / len(floor_warps)
    mz = sum(w['at'][1] for w in floor_warps) / len(floor_warps)
    out = []
    for x in exits:
        dx, dz = x['at'][0] - arrive[0], x['at'][1] - arrive[1]
        cx, cz = math.floor(x['at'][0] / CELL) - math.floor(arrive[0] / CELL), math.floor(x['at'][1] / CELL) - math.floor(arrive[1] / CELL)
        if cx == 0 and cz != 0 and dz * (arrive[1] - mz) > 0 or cz == 0 and cx != 0 and dx * (arrive[0] - mx) > 0:
            out.append(x)
    return out


def snap(v):
    """The model's own cell grid: a root is a whole cell plus a half."""
    return math.floor(v) + 0.5


def _root(cell, at):
    return (snap(cell[0] - at[0] / 100.0), snap(cell[1] - at[1] / 100.0))


def arrival_roots(zones, maps, rows, other_rows=(), log=print, rowless=None):
    """rows: the table's cave rows [{map, model}] in the table's order; maps: FireRed's world by id; zones: zone_warps(romfs).
    other_rows: the table's rows of the maps outside the cave (an exit's Let's Go zone is one of the models of the map FireRed's exit leads to).
    rowless: floors of the cave the table has no row for (Let's Go redrew them): a warp to one is neither a way out nor a way the walk takes.
    Returns {map id: (tx, tz, how)}. Raises CaveArrivalError."""
    rowless = ROWLESS if rowless is None else rowless
    said = set()
    _log = log

    def log(msg, key):   # one line per skipped warp (floor, warp cell), however many times the walk passes it
        if key not in said:
            said.add(key)
            _log(msg)

    outside = {}
    for r in other_rows:
        outside.setdefault(r['map'], set()).add(r['model'][:-3])
    zone_of = {r['map']: r['model'][:-3] for r in rows}
    cave = set(zone_of)
    mid_of = {z: m for m, z in zone_of.items()}
    roots = {}

    def ladder_cell(m, at):
        fm = maps[m]
        return fm['behaviors'][at[1] * len(fm['tiles'][0]) + at[0]] == MB_LADDER

    def warps(m):
        """FireRed's warps of the floor in event order: the ones to another floor of the cave only where the warp is on a ladder cell (MB_LADDER;
        a hole or a landing is no ladder), the exits all."""
        return [w for w in maps[m]['warps'] if (w.get('source_index') is None or w['source_index'] >= 0)
                and w['map'] not in rowless and (w['map'] not in cave or w['map'] == m or ladder_cell(m, w['at']))]

    def lg_to(m, dest_zone):
        return [w for w in zones.get(zone_of[m], []) if w['to'] == dest_zone]

    # The entrance floors: their own first ladder pair, the door agreeing.
    for r in rows:
        a = r['map']
        ws = warps(a)
        exits_fr = [w for w in ws if w['map'] not in cave]
        if not exits_fr:
            continue
        ladders = [w for w in ws if w['map'] in cave and w['map'] != a]
        if not ladders:
            raise CaveArrivalError(f"{a}: an entrance floor with no warp to another floor of its cave: its root has no ladder pair")
        zone_exits = [w for w in zones.get(zone_of[a], []) if w['to'] not in mid_of]
        # The door: each exit of FireRed against Let's Go's exit that leads to a zone of the map it goes to. Let's Go names the destination of an
        # exit by the zone it arrives in, which is not always the outdoor zone that has the door (Mt. Moon 1F's exit says road003 and arrives in
        # road004_1's frame), so the pair is found from the outdoor zone's own warp into this floor: the one exit of this floor in the cell column of the point where it arrives.
        door_x = set()
        for e in exits_fr:
            for oz in outside.get(e['map'], ()):
                for ow in (w for w in zones.get(oz, []) if w['to'] == zone_of[a]):
                    # D-899: the door's exit is THE one Let's Go exit of the floor in the arrival point's column (or row, on a floor whose way out
                    # is east or west) that lies beyond the arrival on the floor's outer side (away from the middle of its warps), where the exits
                    # stand as triggers past the map's edge; none or two is no pair, said.
                    near = door_exits(zone_exits, zones.get(zone_of[a], []), ow['arrive'])
                    if len(near) != 1:
                        log(f"{a}: the way in from {e['map']} skipped for the door: {len(near)} Let's Go exits beyond the arrival point {list(ow['arrive'])} in its column", (a, 'door', e['map']))
                        continue
                    door_x.add(snap(e['at'][0] - near[0]['at'][0] / 100.0))
        if not door_x:
            raise CaveArrivalError(f"{a}: no exit of Let's Go's zone {zone_of[a]} leads to a zone of the map any FireRed exit leads to ({sorted({e['map'] for e in exits_fr})})")
        chosen = None
        for first in ladders:   # FireRed's event order: the first ladder pair that has a counterpart and agrees with the door
            cands = {_root(first['at'], w['at']) for w in lg_to(a, zone_of[first['map']])}
            if not cands:
                log(f"{a}: warp at {list(first['at'])} to {first['map']} skipped: no Let's Go ladder", (a, tuple(first['at'])))
                continue
            agreed = {c for c in cands if c[0] in door_x}
            if len(agreed) > 1:
                # The door gives x only; of the roots that agree with it, the one on which every ladder warp of the floor has a Let's Go
                # ladder standing on its cell (all of them, not most of them).
                agreed = {c for c in agreed if all(any(_root(f['at'], x['at']) == c for x in lg_to(a, zone_of[f['map']])) for f in ladders)}
            if len(agreed) == 1:
                chosen = next(iter(agreed))
                break
            log(f"{a}: warp at {list(first['at'])} to {first['map']} skipped: {len(agreed)} root(s) agree with the door's x {sorted(door_x)} (its pairs give {sorted(cands)})", (a, tuple(first['at'])))
        if chosen is None:
            raise CaveArrivalError(f"{a}: no ladder warp of the floor has a Let's Go ladder that gives one root agreeing with the door's x {sorted(door_x)}")
        roots[a] = (*chosen, 'arrival: entrance floor, first ladder pair with a counterpart, door agrees')
    if not roots:
        raise CaveArrivalError("no entrance floor among " + ", ".join(sorted(cave)))
    # The walk over FireRed's warps, breadth first from the entrance floors (in the table's order), each floor's warps in event order.
    from collections import deque
    queue = deque(r['map'] for r in rows if r['map'] in roots)
    while queue:
        a = queue.popleft()
        here = (roots[a][0], roots[a][1])
        for b in dict.fromkeys(w['map'] for w in warps(a) if w['map'] in cave and w['map'] != a):
            if b in roots:
                continue
            for w in (w for w in warps(a) if w['map'] == b):   # FireRed's event order: the first warp that has a counterpart
                mine = [x for x in lg_to(a, zone_of[b]) if _root(w['at'], x['at']) == here]
                back = lg_to(b, zone_of[a])
                if len(mine) > 1:
                    raise CaveArrivalError(f"{a}: the warp at {w['at']} to {b}: {len(mine)} Let's Go warps to {zone_of[b]} stand on it at root {here}, one is needed")
                if not mine or not back:
                    log(f"{a}: warp at {list(w['at'])} to {b} skipped: no Let's Go ladder", (a, tuple(w['at'])))
                    continue
                # The arrival ladder is THE one Let's Go ladder of the new floor in the cell of the arrival point or a cell beside it (one arrives
                # on or beside the ladder one climbs); none, or two, is a warp that cannot be paired (D-899).
                q = mine[0]['arrive']
                near = [x for x in back if beside(x['at'], q)]
                if len(near) != 1:
                    log(f"{a}: warp at {list(w['at'])} to {b} skipped: {len(near)} Let's Go ladders on or beside the cell of its arrival point", (a, tuple(w['at'])))
                    continue
                ladder = near[0]
                roots[b] = (*_root(w['to'], ladder['at']), f"arrival from {a} by the warp at {list(w['at'])}")
                queue.append(b)
                break
    missing = sorted(cave - set(roots))
    if missing:
        err = CaveArrivalError("no warp with a Let's Go ladder reaches " + ", ".join(missing) + " from an entrance floor")
        err.roots = roots
        raise err
    return roots
