"""Import Let's Go field scenery into the Rust slice.

usage: python import_letsgo_field.py <Let's Go RomFS root> <out assets dir> [map id ... | --all]
With no map named it makes the fitted maps (MAPS: what a player's Setup imports); name maps of UPCOMING to make those; --all makes every map of the table.
Reads bin/archive/field/<area>.gfpak (textures) and <area>/<model>.gfpak for every model of letsgo_roots.json (or of
the maps named), writes <out>/<map>_<n>.glb, <out>/<map>_height.json and <out>/scenery.json. Nothing about an area is
written here: which model draws which map, its root and its band are the table made by register_areas.py (SF-2);
what each material is, the table letsgo_kinds.json (SF-7). Every rule runs for every model of a map (SF-3).

The rules (design SCENERY-fitted-ten-areas, WORLD-reads-as-it-plays):
- SF-3: a map may have several models, each drawn up to its seam (the middle of the overlap of two bands); heights
  are joined across a seam by WR-7's edge rule (the later model raised by the mean difference along the seam, the rest
  blended over three rows each side).
- SF-4 / SF-4a / WR-10: each drawn door (doorway, gate, cave mouth) is paired with FireRed's nearest entry; every entry
  gets a building as a scene of its own: its paired one, else one of its kind (the map's own models first, then the
  same area's, then any model of the table). A building keeps its shape (its door's parts and every building part
  touching them), its door on the entry, one scale on all axes within a quarter so no wall stands on a cell one walks
  on; if none can, the kind's stand-in stays (a landmark: its own at the best scale of a quarter or more, its wall cells listed). A Let's Go building, door or sign
  inside the map where FireRed has none is not drawn.
- SF-5 / WR-4: a tree or prop whose middle stands on a cell one walks on is taken away, then the things that cover
  half of such a cell; a fence FireRed has no run for is taken away.
- SF-6: each blocking cell left under half covered is listed with the nearest Let's Go thing of its kind (`fill` in
  the height file) for the game to stand there.
- SF-8: Let's Go encounter grass only on FireRed's tall-grass cells; the tall-grass cells with none are listed
  (`grass_missing`) for the game's grass.
- SF-9: water only on FireRed's water cells, from the models and, where they leave water cells dry, the water files of
  the models' area folders (`sea_*`, `river_*`), with no clip typed by hand.
- SF-10: a cave (a map FireRed's header calls underground) has walls, never ground, and no wall on a cell
  one walks on; the manifest marks it `cave` (no sky).
- Ground: a map with ledge cells its model's ground does not step down at (under half of them) has FireRed's own
  ground (D-184, LS-3b), met to the maps beside it (WR-7), and is dressed by the game (`overlay`); others keep the
  model's own ground, whose holes the game fills (BL-3103). D-740: a town (FireRed's MAP_TYPE_TOWN) always keeps the model's ground,
  and its ledges are the kit's raised ledge (`ledge_ground`), never FireRed's map-wide steps.
- The height file carries, per cell, how much the area's models cover it (WR-2, WR-3).
"""
import gc
import functools
import glob
import hashlib
import struct
import json
import math
from fractions import Fraction
import os
import pickle
import re
import shutil
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import tree_tops, ledge_paving, same_town, gate_opening, hole_lay, hole_outline, gfpak, bntx, gf2glb, gfbmdl, terrain, world_fit, scenery_kinds, area_rules, lane_fit, wall_faces, prop_blocks, register_areas, glb_merge, ledge_corner, door_panels, door_rule, par, field_parts, harbour_rules, wet_rules, riser_skirt, cave_mouth, entrance_slab, mips, standing_glb, deck, deck_level, hill_mound, hung_layers, doorless_houses, low_over_walked, one_sea_files, rock_tips, lip_close, glow_decals, block_fit, tower_back, flat_caps, tile_colour, pylons, building_foot  # noqa: E402
import sevii_fronts
import stand_in  # noqa: E402
import cave_marks
import cave_plan  # noqa: E402
import drop_ground  # noqa: E402
import walk_ground  # noqa: E402
import ground_cut  # noqa: E402
import decal_ground  # noqa: E402
import decal_late  # noqa: E402
import ground_pictures  # noqa: E402
import cliff_mesh  # noqa: E402
import glb_stage  # noqa: E402 (below the path line: Setup's Python is isolated)
import goes_on  # noqa: E402
import far_reach  # noqa: E402
import late_bare  # noqa: E402
import stopped  # noqa: E402
import over_neighbour
import fence_apply
import fence_glb
import fence_run
import road_lamps
import scene_ground  # noqa: E402
import tile_clip  # noqa: E402
import door_table_file  # noqa: E402
import step_clock  # noqa: E402
import import_cache  # noqa: E402
import map_keys  # noqa: E402
from ledge_rule import CLIFF_MATERIAL, LEDGE_DROPS, TOWN_NO_STEP, ledge_edge_falls, ledge_step_off_the_face, ledge_stepped, model_steps, spanning_ledge_cells, town  # noqa: E402  (R24: the one ledge rule, shared with tools/world_gaps_report.py)
import ledge_rule  # noqa: E402

def scene_convert(*args, **kwargs):
    """gf2glb.convert for a map's scenes (args: the model, its textures, the file to write)."""
    return gf2glb.convert(*args, **kwargs)


def without_meshes(path, info):
    """A scene file the drop rule emptied (`info['meshes']` 0) is not a scene: the game never fits a root with no mesh (scenery_fit::fit),
    so it would wait for it for ever (route18_4.glb, "(not fitted)", scenery_loaded.rs). The file is removed; the caller lists none."""
    if info['meshes'] != 0:
        return False
    os.remove(path)
    return True


SCALE = 0.01
PAIR_REACH = 8.0  # SF-4b
# (OB-7 was a set of the maps the first change's row named; it holds on every map now: a building goes whole or not at all)
OWN_KINDS = ('ground', 'prop', 'walk')      # OB-1: the kinds of part besides building and door that a building's own node holds
OWN_TOUCH = 0.25      # OB-1: a part of another kind belongs to the building when its box lies within this of the building's (or of another such part)
_OWN_MAP = [None]      # the map being imported (set at its pass 1): building_of reads it for OB-1
OWN_BUILDINGS = True      # OB-2 (OWN-BUILDINGS-1221): an entry no door pairs takes the nearest building no door holds (world_fit.own_building_pairs)

# The maps the game draws Let's Go scenery on today (the README's "Let's Go scenery" column, read by
# tests/readme_facts.rs). The importer makes these by default; every other map of letsgo_roots.json is made only when
# asked for by name or with --all, and is added here when the game side draws several models, building scenes and caves.
# `fills_from=[map, ...]` (R1): more maps whose kept things this map's fills may take, besides its FireRed neighbours; each must
# come before it in the table (fill_sources).

# R17: the cells of Route 17's lane the Let's Go model of the road does not draw whole, each with what was measured of it on the real files
# (route17 alone, the lane census REPORT of v0.19.4). `lane_census` lets exactly these off and stops on any other (or on one that no longer misses).
_R17_RAIL_NO_FENCE = "a kept model thing covers the rail cell (cover 0.5 or more), so no fence fill is written there, but the thing's centre is on another cell"
_R17_GROUND_END = "an end row: the model's triangles cover the cell's centre but not all 16 of its height samples (partial sample cover)"
_R17_GROUND_STRIP = "the model's road has no ground under all of the cell's height samples (mid-lane strip rows 68-91; no triangle of any material under x 10-13)"
_R17_STRIP_ROWS = {68: (10, 11), 83: (10, 11)}
_R17_STRIP_ROWS.update({z: (10, 11, 12) for z in (69, 70, 71, 74, 75, 76, 77, 80, 81, 82, 86, 87, 88, 89)})
_R17_STRIP_ROWS.update({z: (10, 11, 12) for z in (72, 73, 78, 79, 84, 85, 90, 91)})
# x 17 on rows 72-73, 78-79, 84-85, 90-91: the v0.19.4 report lists these cells too, with no ground under all their height samples; no cause beyond that was measured for them.
_R17_X17_ROWS = (72, 73, 78, 79, 84, 85, 90, 91)
_R17_GROUND_X17 = "the model's road has no ground under all of the cell's height samples (rows 72-91 in pairs, x 17: listed by the v0.19.4 report, no cause measured beyond that)"
_R17_NO_GROUND = {
    **{(x, z): _R17_GROUND_END for z in range(2) for x in range(2, 15)},      # rows 2 and 3: Let's Go's own paving covers them (#1428) but for the five below
    **{(x, 2): _R17_GROUND_END for x in range(10, 15)},
    **{(x, 158): _R17_GROUND_END for x in (8, 9, 10, 11, 13, 14, 15, 16)},
    **{(x, 159): _R17_GROUND_END for x in range(8, 17)},
    **{(x, z): _R17_GROUND_STRIP for z, xs in _R17_STRIP_ROWS.items() for x in xs},
    **{(17, z): _R17_GROUND_X17 for z in _R17_X17_ROWS},
}

MAPS = {
    'pallet': dict(released=True),
    'route1': dict(released=True),
    'route22': dict(),
    'route4': dict(),
    'cerulean': dict(bridge_shift=(0.75, 1.25)),      # C37: Cerulean carries Nugget Bridge's south half beyond its own cells at its own root, 1.5 / 1.25 cells from road024_00's (letsgo_roots.json): moved onto Route 24's bridge (0.75 west with it)
    'route24': dict(north=True, bridge_frame='road024_00', bridge_shift=(-0.75, 0.0)),      # R24: Routes 24 and 25 take the rules marked `north` below (every map with the flag takes them, the earlier maps without it keep theirs). Nugget Bridge stands over FireRed's walk: its arch stood on the cells one walks on east of it (maps-read, 12-22)
    'route25': dict(north=True),
    'route5': dict(north=True),       # V-1: Vermilion City and Routes 5, 6 and 11 take the same rules (hedge cards by cell, whole rocks, bridge heights)
    'vermilion': dict(north=True),
    'route6': dict(north=True),
    'route11': dict(north=True),
    'ssanne_exterior': dict(),   # 0.18.0: FireRed's S.S. ANNE dock is the harbour of Vermilion's south edge: its pier, sea and ship (HARBOURS)
    # S45 (0.18.0, the look of stretches 4 and 5): every outdoor map of Celadon, Lavender, Rock Tunnel's outside, Routes 7 to 10 and 12 to 18
    # (the Cycling Road is Routes 16 to 18), Fuchsia and the Safari Zone. The outdoor maps take V-1's rules (`north`), Rock Tunnel's two caves Mt. Moon's. Their rows are `pending` in
    # letsgo_roots.json until register_areas.py places them (the importer skips a map the table has no row for); the Safari Zone's four
    # maps wait for a Let's Go model of them (the table's `todo`).
    'route9': dict(north=True),
    'route10': dict(north=True),
    'lavender': dict(north=True),
    'route8': dict(north=True),
    'route7': dict(north=True),
    'celadon': dict(north=True),
    'route16': dict(north=True),
    # R17: the model is flat (its road has no downhill): `own_ground` keeps the model's ground although its 8 ledge cells (row 158) get FireRed's drop.
    # `lane`: the model's two fence lines are fitted onto FireRed's two rails and its length onto the map's own rows (lane_fit).
    'route17': dict(north=True, own_ground=True, lane=True, lane_no_fence={(6, 137): _R17_RAIL_NO_FENCE, (18, 137): _R17_RAIL_NO_FENCE},
                    lane_no_ground=_R17_NO_GROUND),
    'route18': dict(north=True),
    'fuchsia': dict(north=True),
    'route15': dict(north=True),
    'route14': dict(north=True),
    'route13': dict(north=True),
    'route12': dict(north=True),
    'rock_tunnel_1f': dict(terraced=True),   # the caves of Route 10 (a cave: walls, no ground, no sky; SF-10); 1F has several floor levels: terraced (MC-10), as the kanto-rest floors
    'rock_tunnel_b1f': dict(),
    # Maps batch 1 (recipe 35): the Kanto rows Let's Go has and the table lacked. Their rows are `pending` in letsgo_roots.json until register_areas.py places them.
    'saffron': dict(north=True),
    'saffron_connection': dict(north=True),
    'route19': dict(north=True),
    'route20': dict(north=True),
    'safari_zone_center': dict(north=True),
    'safari_zone_east': dict(north=True),
    'safari_zone_north': dict(north=True),
    'safari_zone_west': dict(north=True),
    # Maps batch 1b and 1c (scenery-kanto-rest): the rest of the Kanto maps Let's Go has a model of. The sea routes and Cinnabar take V-1's rules
    # (`north`, as Routes 19 and 20); Route 21's one model (road021_00) draws both its maps, as town004_00 draws Cerulean and Route 24. The Seafoam
    # floors (Let's Go's "before" floors, `_1`, where the currents run as in FireRed) and Cerulean Cave's three are caves like Rock Tunnel's (SF-10).
    # kanto-rest-cave-floors-and-ladders: each of these floors has several levels, so each is terraced as Mt. Moon B2F is (MC-10): Let's Go's floor
    # keeps its levels and is bent to the walk, never taken away for the game's fill (the rule-19 run counted 2,358 walkable cells on it).
    'route21_north': dict(north=True),
    'route21_south': dict(north=True),
    'cinnabar_island': dict(north=True),
    'seafoam_islands_1f': dict(terraced=True),
    'seafoam_islands_b1f': dict(terraced=True),
    'seafoam_islands_b2f': dict(terraced=True),
    'seafoam_islands_b3f': dict(terraced=True),
    'seafoam_islands_b4f': dict(terraced=True),
    'cerulean_cave_1f': dict(terraced=True),
    'cerulean_cave_2f': dict(terraced=True),
    'cerulean_cave_b1f': dict(terraced=True),
    # S8 (0.17.1, the look of stretch 8): Route 23 and the Indigo Plateau's outside take V-1's rules (`north`); Victory Road's three floors are
    # caves like Rock Tunnel's (walls, no ground, no sky; SF-10). Their rows were placed by register_areas.py beside the shipped ones.
    'route23': dict(north=True),
    'indigo_plateau': dict(north=True),
    'victory_road_1f': dict(),
    'victory_road_2f': dict(terraced=True),
    'victory_road_3f': dict(terraced=True),
    'viridian': dict(),
    'pewter': dict(),
    'viridian_forest': dict(),
    'route3': dict(),
    'route2': dict(),
    'mt_moon_1f': dict(fills_from=['route3']),   # R1: its door is on Route 4, after it in the table; Route 3 ends at its foot and has the boulders
    'mt_moon_b1f': dict(),
    'digletts_cave_north_entrance': dict(),
    'digletts_cave_b1f': dict(),
    'digletts_cave_south_entrance': dict(),
    'mt_moon_b2f': dict(terraced=True),      # MC-10: Let's Go's floor there has three levels; it is kept as it is, never levelled
}

# Drawn by the game but not yet fitted for a release: the README's column names only the maps of MAPS (tests/readme_facts.rs).
# A map moves from here to MAPS when its scenery is checked and shipped.
UPCOMING = {}


@step_clock.startup('world()')
def world():
    return register_areas.world()


LADDERS_LEFT = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'cave_ladders_left.json'), encoding='utf-8'))


def floor_way(here, there):
    """'up', 'down' or 'out' for a ladder from the floor `here` to `there`, by the floors' own names (B1F is below 1F; a map that is no floor is out)."""
    def level(m):
        hit = re.search(r'(?:^|_)(b?)(\d+)f$', m)
        return None if hit is None else (-1 if hit.group(1) else 1) * int(hit.group(2))
    a, b = level(here), level(there)
    return 'out' if a is None or b is None else 'up' if b > a else 'down'


def ladder_places(fm):
    """MC-3 (kanto-rest-cave-floors-and-ladders): the warps of the cave map `fm` a ladder of its model stands on: [(cell, destination map)], each
    a warp FireRed puts on a ladder cell (MB_LADDER), wherever it leads. A warp to another floor on a hole (MB_FALL_WARP), on the cell a fall
    lands on or in a current is no ladder (Seafoam's floors: 16 of their 54 warps to another floor)."""
    return [(tuple(wp['at']), wp['map']) for wp in fm['warps'] if wp['map'] != fm['id'] and area_rules.is_ladder_cell(fm, *wp['at'])]


FILL_KINDS = ('tree', 'sign', 'fence')      # the kinds of thing area_rules.fill takes from another model (and 'rock', from its boulders)


@step_clock.startup('plan()')
def plan():
    """{map id: [table rows]} in the table's order (the design's)."""
    out = {}
    for r in json.load(open(register_areas.TABLE, encoding='utf-8'))['models']:
        out.setdefault(r['map'], []).append(r)
    return out


_AREA_GROUND = {}


def area_ground_sums(area, models):
    """0.17.1: the ground faces of every model the table puts in `area` (caves apart), as world_fit.ground_sums adds them; made once per area."""
    if area not in _AREA_GROUND:
        got = shared_things(('ground', area))
        if got is not None:
            _AREA_GROUND[area] = got
            return got
        acc, total = [0.0, 0.0, 0.0], 0.0
        for rows in plan().values():
            for r in rows:
                if r['area'] != area or r['cave']:
                    continue
                rec = models.get(r['area'], r['model'], (r['root'][0], r['root'][1], SCALE))
                a, t = world_fit.ground_sums(rec['m'], (r['root'][0], r['root'][1], SCALE), rec['texdir'], gf2glb.decode_vertices, gf2glb.choose, gf2glb.tex_name, scenery_kinds.is_grass, grass_only=True)
                acc = [x + y for x, y in zip(acc, a)]
                total += t
        _AREA_GROUND[area] = (acc, total)
        share_things(('ground', area), _AREA_GROUND[area])
    return _AREA_GROUND[area]


def carried_models():
    """CE-8/CE-9: the models the table puts on more than one map."""
    seen, out = {}, set()
    for rows in plan().values():
        for name in {r['model'] for r in rows}:
            if name in seen:
                out.add(name)
            seen[name] = True
    return out


def same_frame(maps, root, frm, to):
    """The root of map `to` in the Let's Go frame `root` of map `frm`, from FireRed's connection between them."""
    tx, tz, s = root
    r = register_areas.chain(maps, (tx, tz), frm, to)
    if r is None:
        raise SystemExit(f'{to} is not connected to {frm}: no shared Let\'s Go frame')
    return (r[0], r[1], s)


import seam_blend
from seam_blend import along_samples, edge_level, BLEND_INSET, blend_at, blend_edges


def ground_material(name, cave=False):
    """D-1016: a ground, paving, grass or soil piece (the table of material kinds, letsgo_kinds.json; a cave's own rows first, as everywhere
    else): not a cliff or rock, not a thing."""
    return scenery_kinds.kind(name, cave) in ('ground', 'paving')


def seam_cut_material(name, cave=False):
    """D-1016 (a) at a seam, BUG-3ef82d8b: what a map cuts exactly at its edge over every cell its neighbour draws the ground of: ground and paving
    (ground_material) and, outdoors, rock faces too (Saffron Connection's cliffs stood on 118 of Route 8's cells). A cave keeps its own rule; a tree never."""
    return ground_material(name, cave) or (not cave and scenery_kinds.kind(name, cave) == 'rock')


def far_cut_material(name):
    """What the border pass cuts over a map the game shows beside this one without a connection (route6-under-saffron): every material but a tree's. A tree there goes whole
    (wet_rules.take_trees, by its foot) or stands whole: a trunk cut in part leaves its crown hanging from triangles no file holds (TreeCrownOwner stopped 1.3.1's import)."""
    return scenery_kinds.standing_piece(name) != 'tree'


def neighbour_ground_squares(fm, maps, made, later=()):
    """D-1016 (a): where the map that holds a cell draws its ground. The squares (x0, x1, z0, z1; tile units, a cell's middle at a whole
    number, so every side is a half) of the cells of each neighbour made BEFORE this map (`made`: its height file; R1) that the game draws
    the ground of (every sample of the cell is a hole of the neighbour's own model, or the neighbour has no `holes`: all its ground is the
    game's), put in this map's frame by the connection's offset. A neighbour made before whose cell has any sample of its own model's
    ground gives no square there: this map's piece stays, so the cut opens no hole. Cells that touch are joined into rectangles.
    BUG-7fe14cbb: a neighbour made AFTER this map (`later`, the table's order) has no height file yet, and its file is never read (R1), but
    it draws ground on every cell of its own that is not water, its model's or the game's for its model's holes (presentation.rs
    spawn_hole_ground: every hole sample and the ring round it, water cells left out): each such cell (FireRed's tiles, world.json) gives
    its square, so this map's ground ends at its edge there too, as the later map's ends at its own (an earlier map's ground ran on over
    its later neighbour's: Lavender over Route 12, Cerulean over Route 24, Route 7 over the Saffron connection). A water cell gives none:
    whether the later map lays its own ground under its water is not known here, so this map's piece over it stays."""
    wa, ha = len(fm['tiles'][0]), len(fm['tiles'])
    cells = set()
    for c in fm['connections']:
        nb = made.get(c['map'])
        if c['map'] in later:
            nb = None           # R1: a later map's file (a stale one of an earlier run) is never read
        elif nb is None:
            continue
        tiles = maps[c['map']]['tiles']
        wb, hb, off = len(tiles[0]), len(tiles), c['offset']
        res, holes = (nb['res'], nb.get('holes')) if nb is not None else (1, None)
        for zb in range(hb):
            for xb in range(wb):
                if nb is None and tiles[zb][xb] == 'W':
                    continue
                if holes and not all(holes[zb * res + q][xb * res + p] == '1' for q in range(res) for p in range(res)):
                    continue
                cells.add({'down': (xb + off, ha + zb), 'up': (xb + off, zb - hb), 'left': (xb - wb, zb + off), 'right': (wa + xb, zb + off)}[c['direction']])
    rows = {}
    for x, z in sorted(cells, key=lambda q: (q[1], q[0])):
        runs = rows.setdefault(z, [])
        if runs and runs[-1][1] == x - 1:
            runs[-1][1] = x
        else:
            runs.append([x, x])
    out = []       # (x0, x1, z0, z1) in cells, the last row open to grow
    for z in sorted(rows):
        for x0, x1 in rows[z]:
            for sq in out:
                if sq[0] == x0 and sq[1] == x1 and sq[3] == z - 1:
                    sq[3] = z
                    break
            else:
                out.append([x0, x1, z, z])
    return [(x0 - 0.5, x1 + 0.5, z0 - 0.5, z1 + 0.5) for x0, x1, z0, z1 in out]


WATER_UNDER = 0.5      # a walked sample with only water this far under it is bare


def bare_samples(fm, layers, holes, res, grid=None):
    """BUG-7fe14cbb: the samples (row, column) of the map's dry cells (FireRed's tiles: not water) that are no hole and over which nothing of
    the map's own written files is drawn (`layers`: harbour_rules.classes of them, no land, water or standing piece there). The model held
    ground there when the holes were measured, and a rule took it away after (a cliff on a cell one walks on, SF-10); the game draws its own
    ground only on holes, so nothing was drawn at all, or only the ground of a neighbour's piece running on over this map. Each becomes a hole:
    every dry cell of a map is drawn by the map, its model's ground or the game's, which is what neighbour_ground_squares rests on when a map
    made before cuts its ground at the edge.
    With `grid` (the walked heights), on a walked cell: water more than WATER_UNDER below the walked height draws no ground there (Route 24 past the Nugget Bridge: a
    quarter cell between the bridge's edge and the grass showed the sea 1.4 tiles down, a slit of sky colour along the path)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    drawn = lambda j, i: (j, i) in layers and (grid is None or fm['tiles'][j // res][i // res] == 'X' or any(cls != 'water' or y >= grid[j][i] - WATER_UNDER for y, cls, _ in layers[(j, i)]))
    return [(j, i) for j in range(h * res) for i in range(w * res)
            if not holes[j][i] and fm['tiles'][j // res][i // res] != 'W' and not drawn(j, i)]


RISER_LIMIT = 0.3    # the walk's own pop (a step it cannot climb): two walkable neighbours further apart than this are a riser
CENTRE_STEP = 0.25   # the most a walkable cell's centre may differ from the centre of the cell beside it across a border (the walk's pop is 0.3)
TEAR_STEP = 0.2      # the last levelling's bound: a step of 0.26 across a path showed as a tear (1.3.3, Routes 14 and 15); two cells of one level end under it


def soften_edges(fm, grid, res, maps, made, cap=CENTRE_STEP, rows=3, log=print, max_step=None, skip_cells=(), only=None):
    """A walkable cell never rises more than the walk allows in one step where FireRed has no ledge, at a border: the
    centres of two cells either side of a border (both walkable, no ledge) differ by at most `cap`. The edge's own height
    is kept (the seam stays level, WR-7); where the centres differ more, the map's ground is eased toward the neighbour's
    centre over the rows nearest the border (nothing at the first sample row beside the edge, the whole excess at the cell's centre, none from `rows`).
    Only against a neighbour already made; one rule for every border. Changes `grid`; returns the cells eased.
    `max_step`: a step over it is a drop of the ground itself (a deck, a cliff), not a seam to ease: left as it is, and the cell's own width of
    ground at that row takes none of a neighbouring row's easing either (None: every step). `skip_cells`: cells whose ground the easing never moves
    (a ledge, stairs or water cell in the band: their levels were set by their own rules). `only`: the neighbours' ids whose borders are eased (None: all)."""
    H, W = len(grid), len(grid[0])
    eased = 0
    for c in fm['connections']:
        nb = made.get(c['map'])
        if nb is None or c['map'] not in maps or (only is not None and c['map'] not in only):
            continue
        nm = maps[c['map']]
        fixes = []
        left_alone = []
        for a, b, both in world_fit.shared_edge(fm, nm, c):
            if not both or fm['tiles'][a[1]][a[0]] == 'L' or nm['tiles'][b[1]][b[0]] == 'L':
                continue
            own = terrain.sample(res, grid, a[0], a[1])
            theirs = terrain.sample(nb['res'], nb['grid'], b[0], b[1])
            step = own - theirs
            if abs(step) > cap and max_step is not None and abs(step) > max_step:
                left_alone.append(a[0] if c['direction'] in ('up', 'down') else a[1])
            if abs(step) > cap and (max_step is None or abs(step) <= max_step):
                fixes.append((a[0] if c['direction'] in ('up', 'down') else a[1], -(step - math.copysign(cap, step))))
        if not fixes:
            continue
        fixes.sort()
        eased += len(fixes)
        def at(k):
            if any(abs(k - kk) <= 0.5 for kk in left_alone):
                return 0.0
            if k <= fixes[0][0] - 1:
                return 0.0
            if k >= fixes[-1][0] + 1:
                return 0.0
            for (k0, r0), (k1, r1) in zip(fixes, fixes[1:]):
                if k0 <= k <= k1:
                    return r0 + (r1 - r0) * (k - k0) / max(k1 - k0, 1e-9)
            return fixes[0][1] * (1 - abs(k - fixes[0][0])) if k < fixes[0][0] else fixes[-1][1] * (1 - abs(k - fixes[-1][0]))
        for j in range(H):
            for i in range(W):
                x, z = (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5
                if skip_cells and (math.floor(x + 0.5), math.floor(z + 0.5)) in skip_cells:
                    continue
                d = {'up': z + 0.5, 'down': len(fm['tiles']) - 0.5 - z, 'left': x + 0.5, 'right': len(fm['tiles'][0]) - 0.5 - x}[c['direction']]
                if 0 < d < rows:
                    # BUG-ddda6afb: the first sample row (d = BLEND_INSET) is the edge the blend met the neighbour at: it takes none of the easing
                    w = max(d - BLEND_INSET, 0.0) / (0.5 - BLEND_INSET) if d < 0.5 else (rows - d) / (rows - 0.5)
                    r = at(x if c['direction'] in ('up', 'down') else z)
                    if r:
                        grid[j][i] = round(grid[j][i] + r * w, 3)
    if eased:
        log(f"{fm['id']}: {eased} border cell(s) where the ground stepped more than {cap} between two cells' centres: eased")
    return eased


SEAM_LEVEL = 0.005     # the step the border pairs settle_borders moved are eased down to (a rounding of the grid's own 0.001)
SEAM_VISIBLE = 0.05     # route-seams-height-steps (decided 12-21): a step this big or bigger at a border one walks is seen; settle_borders levels every such border, not only those over CENTRE_STEP
SEAM_EASE_MAX = 1.0     # a border step over this is a drop of the ground itself (Route 24 to Route 25: 8.5), not a seam fit


def borders_left(fm, grid, res, maps, made, cap=CENTRE_STEP, max_step=SEAM_EASE_MAX):
    """[(map beside, cell, step)]: the border pairs (both walkable, no ledge, a neighbour already made) still over `cap` and not over `max_step`."""
    out = []
    for c in fm['connections']:
        nb = made.get(c['map'])
        if nb is None or c['map'] not in maps:
            continue
        nm = maps[c['map']]
        for a, b, both in world_fit.shared_edge(fm, nm, c):
            if not both or fm['tiles'][a[1]][a[0]] == 'L' or nm['tiles'][b[1]][b[0]] == 'L':
                continue
            step = terrain.sample(res, grid, a[0], a[1]) - terrain.sample(nb['res'], nb['grid'], b[0], b[1])
            if cap < abs(step) <= max_step:
                out.append((c['map'], a, round(step, 2)))
    return out


def settle_borders(fm, grid, res, maps, made, cap=CENTRE_STEP, passes=8, log=print, deck_skip=()):
    """BUG-owner-D1273 (Viridian to Route 22 stood 0.89 apart at the cell centres, the limit 0.25): the last word on a border another map meets.
    One `soften_edges` pass moves a cell's centre only 0.81 of the way (the weight of its rows), so the pass is repeated until every border pair
    is within `cap` (each pass takes 81% of what is left), after every other height pass of the map, so none lifts the border back. It never reaches
    deeper than `rows` (3) cells from the border, so its slope is at most 0.3 a cell for a step of SEAM_EASE_MAX (1.0), and it never moves a ledge,
    stairs or water cell (their levels were set by their own rules). A step over SEAM_EASE_MAX is a drop of the ground itself: left, with the
    rows beside it. If a pair is STILL over `cap` after the passes (two borders pulling a narrow map opposite ways) it is named in the log ("border
    step left: ...") and returned in the second value: the map is made, not failed (it stood further off before), and the import's log carries the line.
    Returns (the cells eased in the first pass, the pairs left)."""
    tiles = fm['tiles']
    skip = {(x, z) for z, row in enumerate(tiles) for x, t in enumerate(row) if t in 'LW'} | set(stairs_cells(fm)) | set(deck_skip)      # PIER-DECK-1221: a deck border is never eased
    first = 0
    # The neighbours whose border stood over `cap` before: the borders this rule itself moves (route-seams-height-steps, decided 12-21: from a step of SEAM_VISIBLE, not only over `cap`: the hill's own tilt of 0.07 to 0.17 is a step a player sees).
    over = {other for other, _, _ in borders_left(fm, grid, res, maps, made, min(cap, SEAM_VISIBLE))}
    for n in range(passes):
        moved = soften_edges(fm, grid, res, maps, made, cap, log=log if n == 0 else (lambda *_: None), max_step=SEAM_EASE_MAX, skip_cells=skip)
        first = first or moved
        if not moved:
            break
    # SEAM_LEVEL: the stop at `cap` left those borders at the walk's own limit (0.25, six pairs at 0.249 to 0.251). Go on to level over the same rows, on
    # those borders only; what holds the ground still stops it: a ledge, stairs or water cell in the band (`skip`), a drop over SEAM_EASE_MAX, and a narrow
    # map whose two borders pull opposite ways (what the passes cannot settle stays as it is, within `cap` or named below).
    if over:
        for n in range(passes):
            if not soften_edges(fm, grid, res, maps, made, SEAM_LEVEL, log=lambda *_: None, max_step=SEAM_EASE_MAX, skip_cells=skip, only=over):
                break
    level_rock_borders(fm, grid, res, maps, made, log=log)
    left = borders_left(fm, grid, res, maps, made, cap)
    for other, cell, step in left:
        log(f"{fm['id']}: border step left: {fm['id']} {list(cell)} to {other}: {step:+.2f} (limit {cap})")
    return first, left


ROCK_STEP = 0.5      # ruin-valley-step: a blocked border cell this far from the walked cell that ends its run stands on the model's ground, not FireRed's level
ROCK_SHELF = 2.0      # the furthest a shared border's rock is lifted or sunk from the map's own ground behind it (Route 19 | Fuchsia is 1.26)


def level_rock_borders(fm, grid, res, maps, made, log=print):
    """ruin-valley-step (Ruin Valley | Water Path: the rock tops differ by 3.4 at 16 cell edges, nothing between them): FireRed gives a blocked cell no elevation, and
    the rock stands on whatever ground the grid holds there. On a Sevii map the model's ground under a blocked cell on the border (Water Path 0.27) was far
    under the walked cells either side of it (2.7 to 3.0, FireRed's elevation 3, the same on both maps), so the rock beside the neighbour's stood 3.4 lower.
    A blocked border cell whose neighbour across the border is blocked too takes the level of the walked cell that ends its run along the border (both
    maps' cells open there), the neighbour's own level where it is made and within ROCK_STEP of that (the seam stays level), or that walked cell's where
    the neighbour is not made yet; a neighbour made off that level leaves the cell. A Sevii map's; any other map: level_shared_rock. Returns the cells set."""
    if not stand_in.is_sevii(fm):
        return level_shared_rock(fm, grid, res, maps, made, log=log)
    tiles = fm['tiles']
    set_cells = 0
    for c in fm['connections']:
        nm = maps.get(c['map'])
        if nm is None:
            continue
        nb = made.get(c['map'])
        pairs = world_fit.shared_edge(fm, nm, c)
        blocked = [tiles[a[1]][a[0]] == 'X' and nm['tiles'][b[1]][b[0]] == 'X' for a, b, _ in pairs]
        k = 0
        while k < len(pairs):
            if not blocked[k]:
                k += 1
                continue
            j = k
            while j < len(pairs) and blocked[j]:
                j += 1
            ends = [m for m in (k - 1, j) if 0 <= m < len(pairs) and pairs[m][2]]
            if ends:
                anchor = terrain.sample(res, grid, *pairs[min(ends, key=lambda m: min(abs(m - k), abs(m - j + 1)))][0])
                for a, b, _ in pairs[k:j]:
                    own = terrain.sample(res, grid, a[0], a[1])
                    if abs(own - anchor) <= ROCK_STEP:
                        continue
                    level = anchor
                    if nb is not None:
                        theirs = terrain.sample(nb['res'], nb['grid'], b[0], b[1])
                        if abs(theirs - anchor) > ROCK_STEP:
                            continue
                        level = theirs
                    for q in range(res):
                        for p in range(res):
                            grid[a[1] * res + q][a[0] * res + p] = round(level, 3)
                    set_cells += 1
            k = j
    if set_cells:
        log(f"{fm['id']}: {set_cells} blocked border cell(s) stood on the model's ground far from FireRed's level: set to the level of the walked cell beside them")
    return set_cells


def level_shared_rock(fm, grid, res, maps, made, log=print):
    """kanto-steps: two neighbouring maps give their shared border one height. A blocked border cell whose neighbour across the border is blocked too,
    in a map already made, and stands more than ROCK_STEP from it takes its height (Fuchsia | Route 19 stood 1.26 apart, Route 14 | Route 15 1.13).
    Rock within ROCK_STEP on both sides is not moved, however far from the walk. A neighbour more than ROCK_SHELF from this map's own ground behind
    the cell is not followed: one cell lifted that far is a level sheet in the air over the map's trees and roofs (BUG-3ef82d8b: Saffron Connection's
    north row, 4.3 over it), and the step stays at the seam (seam_blend.walk_residuals). Returns the cells set."""
    set_cells = 0
    inward = dict(up=(0, 1), down=(0, -1), left=(1, 0), right=(-1, 0))
    for c in fm['connections']:
        nm, nb = maps.get(c['map']), made.get(c['map'])
        if nm is None or nb is None:
            continue
        for a, b, _ in world_fit.shared_edge(fm, nm, c):
            if fm['tiles'][a[1]][a[0]] != 'X' or nm['tiles'][b[1]][b[0]] != 'X':
                continue
            theirs = terrain.sample(nb['res'], nb['grid'], b[0], b[1])
            if abs(terrain.sample(res, grid, a[0], a[1]) - theirs) <= ROCK_STEP:
                continue
            dx, dz = inward[c['direction']]
            if abs(terrain.sample(res, grid, a[0] + dx, a[1] + dz) - theirs) > ROCK_SHELF:
                continue
            for q in range(res):
                for p in range(res):
                    grid[a[1] * res + q][a[0] * res + p] = round(theirs, 3)
            set_cells += 1
    if set_cells:
        log(f"{fm['id']}: {set_cells} blocked border cell(s) stood more than {ROCK_STEP} from the map beside: set to its height")
    return set_cells


STAIRS = 0x2A      # CE-4: FireRed's rock stairs (a behavior): a rise between two levels, like a ledge, never levelled across


def hole_never(md, fm, w, h, res, cut_mark, walk_holes, lay=False):
    """The samples of `cut_mark` no hole rule frees or lays: walk holes, samples under the model's water, ledge and stairs cells. `lay` (the laying of the
    model's ground): a ledge's sample the model paves is laid with its paving, for the game's own ground has no paving picture (Fuchsia's tan strips)."""
    wet = terrain.water_mask([md['rec']['m']], md['root'], w, h, res)
    ledges = {(x, z) for z, row in enumerate(fm['tiles']) for x, t in enumerate(row) if t == 'L'} | set(stairs_cells(fm))
    never = set(walk_holes or ())
    paved = terrain.rim_blockers(md['rec']['m'], md['root'], w, h, res) if lay else set()
    paved = {(i, j) for i, j in paved if fm['tiles'][j // res][i // res] == 'L'}
    for j, row in enumerate(cut_mark):
        for i, on in enumerate(row):
            if on and (wet[j][i] or ((i // res, j // res) in ledges and (i, j) not in paved)):
                never.add((i, j))
    return never


def bridge_follows(lead, root, shift):
    """The second model of one bridge takes the first's root, and the map's shift of the bridge with it: (the move of its bridge pieces in model units, the root its
    bridge is read at)."""
    dx, dz = shift or (0.0, 0.0)
    return ((lead[0] + dx - root[0]) / SCALE, (lead[1] + dz - root[1]) / SCALE), (lead[0] + dx, lead[1] + dz, SCALE)


def bridge_offset(md):
    """route24-deck-line: the move onto the map the bridge pieces of model `md` take. A bridge drawn by two models of one Let's Go frame (Nugget Bridge:
    road024_00 and town004_00, C37) is one bridge at one level: the later model's pieces take the lead model's offset (`md['bridge_lead']`), not the one
    its own ground was raised by along the seam (which left a step of 0.07 and no riser across the deck and both rails). Any other model: its own."""
    return (md.get('bridge_lead') or md)['offset']


def roofed_samples(fm, res):
    """The samples (i, j) of the cells that are water under a roof: no ground is laid on them."""
    return {(i, j) for x, z in area_rules.roofed_water(fm) for j in range(z * res, (z + 1) * res) for i in range(x * res, (x + 1) * res)}


def lay_model_ground(md, fm, w, h, res, grid, offset, cut_mark, walk_holes, log, mid):
    """G2 (design family G): lay by default. Every marked sample or walk hole with ground of the model's under it is no hole: that ground, its own
    picture and weights, is laid on the walked height (`md['lay']`). The game's sheet stays where the model has none. Returns the mark less the laid samples."""
    root, m = md['root'], md['rec']['m']
    tx, tz, s = root
    H_, W_ = h * res, w * res
    mark = [[bool(cut_mark[j][i]) if cut_mark is not None else False for i in range(W_)] for j in range(H_)]
    for i, j in walk_holes:
        mark[j][i] = True
    ground = hole_lay.ModelGround(m, root, res, grid, offset, cave=md['cave'])
    # pits: how far the model's highest ground stands over the walked height (hole_rim_rows lists the ring round a hole by it; the game's joint reads the list)
    near = {(i + di, j + dj) for j, row in enumerate(mark) for i, on in enumerate(row) if on for dj in (-1, 0, 1) for di in (-1, 0, 1)}

    def over(i, j):      # a ring sample is beside a marked one: no other is read
        top = max((y for y, _ in ground.under((i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5)), default=None) if (i, j) in near else None
        return None if top is None else top - grid[j][i]
    md['stand_over'] = [[over(i, j) for i in range(W_)] for j in range(H_)]
    laid = hole_lay.lay_model(mark, ground, grid, hole_never(md, fm, w, h, res, mark, (), lay=True) | roofed_samples(fm, res), res, lambda cx, cz: area_rules.walkable(fm, cx, cz), walk_holes)
    md['lay'] = None
    n = sum(map(sum, laid))
    if not n:
        return cut_mark
    log(f"{mid}: lay by default: {n} of {sum(map(sum, mark))} marked sample(s) wear the model's own ground on the walked height")
    walk_holes.difference_update({(i, j) for i, j in walk_holes if laid[j][i]})
    staying = ground_cut.without_freed(mark, laid)

    def layer(x, z, tx=tx, tz=tz, s=s):
        got = ground.at(x * s + tx, z * s + tz)
        return None if got is None else (got[0] - offset) / s

    md['lay'] = dict(samples=[(i, j) for j, row in enumerate(laid) for i, on in enumerate(row) if on], squares=hole_lay.lay_squares(laid, res, root), ground=ground.wears, up=terrain.STAND_NORMAL, layer=layer, tol=hole_lay.ONE_LAYER / s,
                     y=lambda x, z: (terrain.sample(res, grid, x * s + tx, z * s + tz) / s
                                     if hole_lay.inside(laid, res, x * s + tx, z * s + tz, hole=staying) else None))
    return staying


def give_back(md):
    """A laid sample no face of the model covers once the model is written (`lay['covered']`, gf2glb.lay_ground_faces) goes back to the game's sheet: it
    is marked in `md['cut_mark']` again, so it is a hole the sheet fills and never one nothing fills. How many went back."""
    lay = md.get('lay')
    if not lay:
        return 0
    bare = [at for at, sq in zip(lay['samples'], lay['squares']) if sq not in lay.get('covered', ())]
    for i, j in bare:
        md['cut_mark'][j][i] = True
    return len(bare)


def bare_card_squares(fm, md_list, res):
    """safari-exits-red-sunk: the samples of walked cells, no tall grass, that no model has ground under, as world squares (x0, x1, z0, z1). The game draws the ground
    there at the walked height, so a model's grass card left over one hangs over it, at RED's knees (the Safari Zone's exits, 0.5 up)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    grass = area_rules.cells_of(fm, 'g')
    return [(i / res - 0.5, (i + 1) / res - 0.5, j / res - 0.5, (j + 1) / res - 0.5)
            for j in range(h * res) for i in range(w * res)
            if all(m['holes'][j][i] for m in md_list) and area_rules.walkable(fm, i // res, j // res) and (i // res, j // res) not in grass]


KNEES = (gf2glb.CARD_HANG, 0.8)      # tiles over the walked height: from over RED's feet to his waist


PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))      # rust-prototype, where tile-colours.json is


def ground_say(fm, mid, cave, s, tx, tz):
    """lawn-drawn-bare: convert's `say` for a model that stands at (tx, tz) tiles with scale `s`: how much soil FireRed's cell under a vertex asks for
    (ground_pictures.ground_weight). None for a cave and for a released map, whose ground stays the model's."""
    if cave or MAPS.get(mid, {}).get('released'):
        return None
    return lambda x, z: ground_pictures.ground_weight(PROTO, fm, int(math.floor(x * s + tx + 0.5)), int(math.floor(z * s + tz + 0.5)))


def ledge_paved(fm, weight, road=lambda x, z: False):
    """BUG-445face1: the ledge cells with FireRed's paving, sand or earth on both sides of the jump (`weight(x, z)` 1, ground_pictures.ground_weight), or with a grey road
    above them (`road(x, z)`, the side one jumps from, where the lip lies; ground_pictures.grey_road): [[x, z]].
    The game draws no grass lip on them."""
    out = []
    w = len(fm['tiles'][0])
    for z, row in enumerate(fm['tiles']):
        for x, _ in enumerate(row):
            drop = ledge_rule.LEDGE_DROPS.get(fm['behaviors'][z * w + x])
            if drop and (road(x - drop[0], z - drop[1]) or weight(x - drop[0], z - drop[1]) == 1.0 and weight(x + drop[0], z + drop[1]) == 1.0):
                out.append([x, z])
    return out


def card_over_test(md, fm, grid, tx, tz):
    """safari-exits-sunk (BUG-b04c2799): `over(x, y, z)` for gf2glb.convert's `card_over`: whether a point (model units, as the scene is written) stands between
    RED's feet and his waist over a walked cell that is no tall grass. No card stays there, whatever lies below it (the Safari Zone's exits: a sheet of the
    flower decoration lay at his knees, a material no cut of the ground asks)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    res = len(grid[0]) // w      # the grid's own samples: a map on FireRed's ground is levelled on 8 a cell, its models on 4
    grass = area_rules.cells_of(fm, 'g')

    def over(x, y, z, blade=False):      # `blade`: a grass plane's card (BUG-0f3e1708), which floats over blocked ground as well
        wx, wz = x * SCALE + tx, z * SCALE + tz
        c = (int((wx + 0.5) // 1), int((wz + 0.5) // 1))
        if not (0 <= c[0] < w and 0 <= c[1] < h) or c in grass or not (blade or area_rules.walkable(fm, *c)):
            return False
        return KNEES[0] < y * SCALE - terrain.sample(res, grid, wx, wz) <= KNEES[1]
    return over


def card_hang_test(md, fm, grid, tx, tz):
    """route7-flat-lawn: `hangs(x, y, z)` for gf2glb.hung_cards: whether a vertex (model units, as the scene is written) stands more than gf2glb.CARD_HANG over the walked
    height under it, inside the map."""
    res, w, h = md['res'], len(fm['tiles'][0]), len(fm['tiles'])

    def hangs(x, y, z):
        wx, wz = x * SCALE + tx, z * SCALE + tz
        return -0.5 <= wx <= w - 0.5 and -0.5 <= wz <= h - 0.5 and y * SCALE - terrain.sample(res, grid, wx, wz) > gf2glb.CARD_HANG
    return hangs


def stairs_cells(fm):
    """CE-4: the cells with FireRed's rock stairs behavior (0x2A)."""
    behaviors = fm.get('behaviors')
    if not behaviors:
        return set()
    w = len(fm['tiles'][0])
    return {(i % w, i // w) for i, b in enumerate(behaviors) if b == STAIRS}


# FireRed's one-way walls (MB_IMPASSABLE_*, lib.rs directional_block): the behaviours that block a step in each direction.
BLOCKS_STEP = {(1, 0): (0x30, 0x34, 0x36), (-1, 0): (0x31, 0x35, 0x37), (0, -1): (0x32, 0x34, 0x35), (0, 1): (0x33, 0x36, 0x37)}


TERRACE_STEP = 0.3     # MC-10: the most a floor of several levels may rise between two samples a quarter tile apart (the walk proof's BIG)


def no_step_pairs(fm):
    """MC-10: the pairs of side-by-side cells between which FireRed never lets a step be made (either cell's behaviour blocks it): the
    edge of a rock terrace drawn as a wall. Two such cells may stand on two levels with no step between them: the walk never crosses
    it, so the levelling never joins them. {frozenset({a, b})}"""
    behaviors = fm.get('behaviors')
    if not behaviors or not MAPS.get(fm.get('id'), {}).get('terraced'):      # only a map of terraces: no other map's file changes (MC-8)
        return set()
    tiles = fm['tiles']
    H, W = len(tiles), len(tiles[0])
    out = set()
    for z in range(H):
        for x in range(W):
            for (dx, dz), mine in BLOCKS_STEP.items():
                x2, z2 = x + dx, z + dz
                if 0 <= x2 < W and 0 <= z2 < H and (behaviors[z * W + x] in mine or behaviors[z2 * W + x2] in BLOCKS_STEP[(-dx, -dz)]):
                    out.add(frozenset(((x, z), (x2, z2))))
    return out


def cave_floor(fm, m, root):
    """BUG-3d511dda: a cave model's one floor (terrain.cave_floor) over the cells FireRed walks: two cells are joined when side by side, both walked on,
    neither a ledge, and no_step_pairs does not part them."""
    tiles = fm['tiles']
    apart = no_step_pairs(fm)
    joined = lambda a, b: (area_rules.walkable(fm, *a) and area_rules.walkable(fm, *b) and tiles[a[1]][a[0]] != 'L' and tiles[b[1]][b[0]] != 'L'
                           and frozenset((a, b)) not in apart)
    return terrain.cave_floor(m, root, len(tiles[0]), len(tiles), lambda x, z: area_rules.walkable(fm, x, z), joined)


def ledge_touch(tiles, stairs=()):
    """The cells beside a ledge cell: the ledge's own lip and the taper of its drop (ledge_ground) are made there, so they are part of the
    ledge and no riser between ground FireRed puts on one level. CE-4: rock stairs (`stairs`, stairs_cells) count as a ledge: their
    cells and the four neighbours of each are part of the rise."""
    H, W = len(tiles), len(tiles[0])
    near = {(x + dx, z + dz) for z in range(H) for x in range(W) if tiles[z][x] == 'L' for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))}
    for x, z in stairs:
        near.add((x, z))
        near.update((x + dx, z + dz) for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)))
    return near


def riser_pairs(fm, grid, res, cap=RISER_LIMIT, skip=()):
    """S-31: the pairs of side-by-side cells one walks on (no ledge, no wall, no water) whose centres stand more than
    `cap` apart: each pair is a riser (a step with a vertical face) between two cells FireRed puts on one level.
    `skip`: cells no walk reaches (area_rules.unreached): they are no walked cell, Let's Go's ground stays there (rule F, D-1287).
    Returns [((x, z), (x2, z2), height difference)]; the import proof counts it per area and it must be 0."""
    tiles = fm['tiles']
    H, W = len(tiles), len(tiles[0])
    touch = ledge_touch(tiles, stairs_cells(fm))
    on = lambda x, z: tiles[z][x] not in 'XWL' and (x, z) not in touch and (x, z) not in skip
    apart = no_step_pairs(fm)       # MC-10
    terraced = bool(MAPS.get(fm.get('id'), {}).get('terraced'))
    found = []
    for z in range(H):
        for x in range(W):
            if not on(x, z):
                continue
            for x2, z2 in ((x + 1, z), (x, z + 1)):
                if x2 < W and z2 < H and on(x2, z2) and frozenset(((x, z), (x2, z2))) not in apart:
                    if terraced:
                        # MC-10: a floor of several levels is a ramp between two cells: a riser is a step in it, over a quarter tile
                        pts = [terrain.sample(res, grid, x + (x2 - x) * k / 4, z + (z2 - z) * k / 4) for k in range(5)]
                        d = max(abs(b - a) for a, b in zip(pts, pts[1:]))
                        if d > TERRACE_STEP + 0.005:
                            found.append(((x, z), (x2, z2), round(d, 3)))
                        continue
                    d = abs(terrain.sample(res, grid, x, z) - terrain.sample(res, grid, x2, z2))
                    if d > cap + 0.005:
                        found.append(((x, z), (x2, z2), round(d, 3)))
    return found


WALL_FOOT = 0.5      # tiles: a wall vertex this little above the walking height, inside a cell one walks on, is the wall's foot


def terrace_ground(fm, grid, res):
    """MC-10: the walking height of a map whose floor has several levels, as one smooth function: between the centres of cells one walks on
    it is the straight line from one centre's height to the next (a drop of a level becomes a ramp over the cell, never a step within
    a quarter tile); beside a cell it is that cell's. Returns (height(x, z) or None where no walkable cell is near, weight(x, z)): the
    weight is 1 over a walkable cell and fades to 0 over 0.75 tile into the wall beside it (the part of the rock that is bent with it),
    node {cell: height}, and foot(x, z): the floor sample of a cell one walks on nearest the point, where a point over the wall takes
    the floor's change from (None with no such cell round it).
    Receipts 12-06 #6 (C3c, C28): a point over a cell one walks on takes only the centres that cell joins (no_step_pairs): two cells a
    one-way wall stands between are a cliff, never one ramp. Blended across it, Mt. Moon B2F's upper floor was bent down over its rim
    and the lower floor up into a bank too low to read as a wall."""
    tiles = fm['tiles']
    H, W = len(tiles), len(tiles[0])
    node = {(x, z): terrain.sample(res, grid, x, z) for z in range(H) for x in range(W)
            if tiles[z][x] not in 'XWL' and area_rules.walkable(fm, x, z)}
    apart = no_step_pairs(fm)

    def side(a, b):
        return a in node and b in node and frozenset((a, b)) not in apart

    def joined(a, b):
        """Cells `a` and `b` of one bilinear patch are one floor: the same cell, side by side with a step between them, or corner to
        corner through a cell of the patch each of them steps to."""
        if a == b or abs(a[0] - b[0]) + abs(a[1] - b[1]) == 1:
            return a == b or side(a, b)
        return any(side(a, m) and side(m, b) for m in ((b[0], a[1]), (a[0], b[1])))

    def height(x, z):
        i0, j0 = int(math.floor(x)), int(math.floor(z))
        fx, fz = x - i0, z - j0
        home = (int(math.floor(x + 0.5)), int(math.floor(z + 0.5)))
        num = den = 0.0
        for (i, j, wgt) in ((i0, j0, (1 - fx) * (1 - fz)), (i0 + 1, j0, fx * (1 - fz)), (i0, j0 + 1, (1 - fx) * fz), (i0 + 1, j0 + 1, fx * fz)):
            if wgt > 0 and (i, j) in node and (home not in node or joined(home, (i, j))):
                num += node[(i, j)] * wgt
                den += wgt
        return num / den if den > 1e-9 else None

    def weight(x, z):
        cx, cz = int(math.floor(x + 0.5)), int(math.floor(z + 0.5))
        best = 9.0
        for dx in (-1, 0, 1):
            for dz in (-1, 0, 1):
                if (cx + dx, cz + dz) in node:
                    ex = max(0.0, abs(x - (cx + dx)) - 0.5)
                    ez = max(0.0, abs(z - (cz + dz)) - 0.5)
                    best = min(best, math.hypot(ex, ez))
        return max(0.0, 1.0 - best / 0.75)

    inner = 0.5 - 0.5 / res      # a cell's outermost floor samples stand half a sample inside its edge

    def foot(x, z):
        cx, cz = int(math.floor(x + 0.5)), int(math.floor(z + 0.5))
        best = None
        for dx in (-1, 0, 1):
            for dz in (-1, 0, 1):
                c = (cx + dx, cz + dz)
                if c in node:
                    fx, fz = min(max(x, c[0] - inner), c[0] + inner), min(max(z, c[1] - inner), c[1] + inner)
                    d = math.hypot(x - fx, z - fz)
                    if best is None or d < best[0]:
                        best = (d, fx, fz)
        return None if best is None else (best[1], best[2])

    return height, weight, node, foot


def level_walkable(fm, grid, res, cap=CENTRE_STEP, log=print, skip=()):
    """S-31 (see _level_once): repeated, since spreading the change between the centres moves a centre a little less than its
    share, until `riser_pairs` finds none (or a few rounds have passed); returns the cells moved in the first round. `skip`: the cells no walk reaches."""
    first = 0
    free = set()      # border cells that could not both be held (two of them a riser apart): they move too
    for n in range(16):
        moved = _level_once(fm, grid, res, cap, log if n == 0 else (lambda *_: None), free, skip)
        first = first or moved
        left = riser_pairs(fm, grid, res, skip=skip)
        if not left:
            break
        free |= {c for a, b, _ in left for c in (a, b)}
    return first


SIGN_BED = (0.2, 0.5)      # a sign's cell this far (tiles) over the ground all round it is a bed the model stands the sign on, no step of the ground


def sign_beds(fm, grid, res, log=print):
    """celadon-ledge-in-red: Let's Go stands some signs on a brick bed half a tile high (Celadon's gym sign). The map's ground took the bed's top for a step, and the game
    drew the step's sides with the cliff picture beside the player. A sign's blocked cell whose four sides are walked and lie at one level, and whose every sample stands
    SIGN_BED over that level, takes the level (the sign is set down with the ground, C39b). Returns the cells changed."""
    t = fm['tiles']
    h, w = len(t), len(t[0])
    samples = lambda x, z: [(i, j) for j in range(z * res, (z + 1) * res) for i in range(x * res, (x + 1) * res)]
    done = []
    for x, z in sorted({tuple(s['at']) for s in fm.get('signs') or []}):
        if not (0 < x < w - 1 and 0 < z < h - 1) or t[z][x] != 'X':
            continue
        sides = [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]
        if any(t[b][a] in 'XW' for a, b in sides):
            continue
        round_ = sorted(grid[j][i] for c in sides for i, j in samples(*c))
        level = round_[len(round_) // 2]
        own = [grid[j][i] for i, j in samples(x, z)]
        if round_[-1] - round_[0] > 0.05 or min(own) - level <= SIGN_BED[0] or max(own) - level > SIGN_BED[1] + 0.01:
            continue
        for i, j in samples(x, z):
            grid[j][i] = level
        done.append((x, z))
    if done:
        log(f"sign beds: {len(done)} sign cell(s) stand on the ground beside them, not on a step: {done}")
    return done


def seam_keep(fm, made, gw, gh):
    """GRID-EDGES-1221, the seam column: `(i, j)` is True for the samples of the first row or column beside a border whose neighbour map is already made (`made`): they
    hold the neighbour's own ground, so a cell is never straightened against them. Nothing is kept when `made` is None."""
    met = set()
    if made is not None:
        met = {c['direction'] for c in fm['connections'] if c['map'] in made}
    return lambda i, j: (i == 0 and 'left' in met) or (i == gw - 1 and 'right' in met) or (j == 0 and 'up' in met) or (j == gh - 1 and 'down' in met)


def riser_cells(fm, grid, level, res, cap=CENTRE_STEP, tol=terrain.STAND_TOL, skip=(), keep=None, made=None, every=False):
    """GRID-EDGES-1221 part 2: the walked cells the levelling moved (their centre stands more than `tol` from where the model's own ground `level` had it, so the game
    draws its own ground there) that still hold a step of more than `cap` between two samples side by side, both of walked cells FireRed puts on one level (the same
    cell, or a walked cell not `apart` from it): the cliff line of the model's old bank that the bilinear spread left in the cell. Not a cell on a border another map meets
    (the seam's rows are `settle_borders'`), not the cells beside a ledge or stairs, not `skip` (cells no walk reaches); samples `keep(i, j)` names are not looked at.
    `made` (the maps made before this one, as `settle_borders` has them): None keeps every cell on a border another map meets out. With it, a cell on a border whose
    neighbour is NOT made yet is judged whole (the neighbour will be levelled to it), and one whose neighbour is made is judged without its seam samples (`seam_keep`):
    the neighbour's own ground, which the blend met there, stays as it is. `every` (a cave): the cells the levelling did not move too (the model's crevices)."""
    tiles = fm['tiles']
    H, W = len(tiles), len(tiles[0])
    touch = ledge_touch(tiles, stairs_cells(fm))
    on = lambda x, z: 0 <= x < W and 0 <= z < H and tiles[z][x] not in 'XWL' and (x, z) not in touch and (x, z) not in skip
    apart = no_step_pairs(fm)
    sides = {c['direction'] for c in fm['connections']} if made is None else set()
    held = lambda c: ((c[1] == 0 and 'up' in sides) or (c[1] == H - 1 and 'down' in sides) or (c[0] == 0 and 'left' in sides) or (c[0] == W - 1 and 'right' in sides))
    gh, gw = len(grid), len(grid[0])
    seam = seam_keep(fm, made, gw, gh)
    keep = (lambda i, j, keep=keep: keep(i, j) or seam(i, j)) if keep is not None else (seam if made is not None else None)
    found = set()
    for z in range(H):
        for x in range(W):
            c = (x, z)
            if not on(x, z) or held(c) or (not every and abs(terrain.sample(res, grid, x, z) - terrain.sample(res, level, x, z)) <= tol):
                continue
            hit = False
            for j in range(z * res, (z + 1) * res):
                for i in range(x * res, (x + 1) * res):
                    if hit or (keep is not None and keep(i, j)):
                        continue
                    for i2, j2 in ((i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)):
                        if not (0 <= i2 < gw and 0 <= j2 < gh) or (keep is not None and keep(i2, j2)):
                            continue
                        n = (i2 // res, j2 // res)
                        if n != c and not (on(*n) and frozenset((c, n)) not in apart):
                            continue
                        if abs(grid[j][i] - grid[j2][i2]) > cap:
                            hit = True
                            break
            if hit:
                found.add(c)
    return found


def straighten_risers(fm, grid, level, res, cap=CENTRE_STEP, log=print, skip=(), keep=None, made=None, every=False):
    """GRID-EDGES-1221 part 2: every sample of a `riser_cells` cell takes the straight line between the cell centres (MC-10's `terrace_ground`: a ramp between centres, toward a
    blocked cell the cell's own level), so a cell the levelling moved holds no step inside: no hump and dip across a cell one walks on. The centres stay (the line passes through
    them). A cell that the straightening leaves a step against is judged again (rounds, at most 8). Changes `grid` in place; returns the number of cells."""
    height = terrace_ground(fm, grid, res)[0]
    done = set()
    seam = seam_keep(fm, made, len(grid[0]), len(grid))
    if made is not None:
        keep = (lambda i, j, keep=keep: keep(i, j) or seam(i, j)) if keep is not None else seam
    for _ in range(8):
        cells = riser_cells(fm, grid, level, res, cap=cap, skip=skip, keep=keep, made=made, every=every) - done
        if not cells:
            break
        for (x, z) in cells:
            centre = terrain.sample(res, grid, x, z)
            written = []
            for j in range(z * res, (z + 1) * res):
                for i in range(x * res, (x + 1) * res):
                    if keep is not None and keep(i, j):
                        continue
                    v = height((i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5)
                    if v is not None:
                        grid[j][i] = round(v, 3)
                        written.append((i, j))
            if made is not None and any(seam(i, j) for j in range(z * res, (z + 1) * res) for i in range(x * res, (x + 1) * res)):
                # border-step-r22: a cell on a border whose neighbour is made keeps its centre exactly (the mean of its four middle samples moved by a sixteenth
                # of the line's slope, which put a step settle_borders had left at 0.249 back to 0.256): what the line moved is given back to the cell's samples.
                back = centre - terrain.sample(res, grid, x, z)
                for i, j in written:
                    grid[j][i] = round(grid[j][i] + back, 3)
        done |= cells
    if done:
        log(f"{fm['id']}: {len(done)} walked cell(s) the levelling moved held a step of over {cap} inside; their ground is the straight line between the cell centres")
    return len(done)


def _level_once(fm, grid, res, cap, log, free=(), skip=()):
    """S-31: two walkable cells side by side that FireRed puts on one level (no ledge, wall or water between) never
    stand more than `cap` apart at their centres, in every area: no riser, whose vertical face would wear the cliff
    picture (the Gym's striped plateau). The heights at the cells' centres are eased toward each other (each moves half
    of the excess; a cell on a border another map meets is held, so the seams stay level) until none is over `cap`, and the
    change is spread over the ground smoothly (bilinear between the centres), so the ground is a slope in the ground's own
    picture. Changes `grid` in place; returns the cells moved."""
    tiles = fm['tiles']
    H, W = len(tiles), len(tiles[0])
    touch = ledge_touch(tiles, stairs_cells(fm))
    on = lambda x, z: tiles[z][x] not in 'XWL' and (x, z) not in touch and (x, z) not in skip
    apart = no_step_pairs(fm)       # MC-10
    pairs = [((x, z), n) for z in range(H) for x in range(W) if on(x, z)
             for n in ((x + 1, z), (x, z + 1)) if n[0] < W and n[1] < H and on(*n) and frozenset(((x, z), n)) not in apart]
    base = {(x, z): terrain.sample(res, grid, x, z) for z in range(H) for x in range(W) if on(x, z)}
    t = dict(base)
    sides = {c['direction'] for c in fm['connections']}      # only a border another map meets is held
    held = lambda c: c not in free and ((c[1] == 0 and 'up' in sides) or (c[1] == H - 1 and 'down' in sides)
                                        or (c[0] == 0 and 'left' in sides) or (c[0] == W - 1 and 'right' in sides))
    aim = cap - 0.04     # spreading the change between the centres moves a centre a little short of its share: aim under the cap
    for _ in range(2000):
        worst = 0.0
        for a, b in pairs:
            d = t[a] - t[b]
            if abs(d) > cap:
                worst = max(worst, abs(d) - aim)
                ex = abs(d) - aim
                s = -1.0 if d > 0 else 1.0           # a moves toward b
                if held(a) and held(b):
                    continue
                if held(a):
                    t[b] -= s * ex
                elif held(b):
                    t[a] += s * ex
                else:
                    t[a] += s * ex / 2
                    t[b] -= s * ex / 2
        if worst < 0.002:
            break
    delta = {c: t[c] - base[c] for c in base if abs(t[c] - base[c]) > 1e-6}
    if not delta:
        return 0
    def D(i, j):
        return delta.get((i, j), 0.0) if 0 <= i < W and 0 <= j < H else 0.0
    gh, gw = len(grid), len(grid[0])
    for j in range(gh):
        z = (j + 0.5) / res - 0.5
        j0 = int(math.floor(z))
        fz = z - j0
        for i in range(gw):
            x = (i + 0.5) / res - 0.5
            i0 = int(math.floor(x))
            fx = x - i0
            v = (D(i0, j0) * (1 - fx) + D(i0 + 1, j0) * fx) * (1 - fz) + (D(i0, j0 + 1) * (1 - fx) + D(i0 + 1, j0 + 1) * fx) * fz
            if v:
                # BUG-ddda6afb: on a side another map meets, the change fades to nothing at the first sample row (the edge the blend met the neighbour
                # at), as the easing's does: the row beside a border stays where the blend put it, whatever the cells behind it move.
                for side, d in (('up', z + 0.5), ('down', H - 0.5 - z), ('left', x + 0.5), ('right', W - 0.5 - x)):
                    if side in sides and d < 0.5:
                        v *= max(d - BLEND_INSET, 0.0) / (0.5 - BLEND_INSET)
                grid[j][i] = round(grid[j][i] + v, 3)
    log(f"{fm['id']}: {len(delta)} walkable cell(s) eased so no two walkable neighbours stand more than {cap} apart (no riser)")
    return len(delta)


LEDGE_STEP = 0.5   # FireRed's ledge: one step of half a tile (terrain.firered_ground), the drop the game's lip sits on


def ledge_cells(fm):
    """R24: [(x, z, d)] for every ledge cell of FireRed's that has a jump behaviour."""
    w = len(fm['tiles'][0])
    return [(x, z, LEDGE_DROPS[fm['behaviors'][z * w + x]]) for x, z in sorted(area_rules.cells_of(fm, 'L')) if fm['behaviors'][z * w + x] in LEDGE_DROPS]


CELL_HALF = 0.5    # a cell is centred on its whole coordinates: it spans half a cell either side of its middle


def in_ledge_jump(cells, px, pz):
    """R24 (F3): whether a point lies between a ledge cell's middle and the middle of the cell it is jumped onto (along the jump 0 to 1,
    across it within the cell's own width: CELL_HALF either side)."""
    for x, z, d in cells:
        along = (px - x) * d[0] + (pz - z) * d[1]
        across = abs((px - x) * d[1]) + abs((pz - z) * d[0])
        if 0.0 <= along <= 1.0 and across <= CELL_HALF:
            return True
    return False


def ledge_jump_cells(fm):
    """route4-ledge-again (BUG-2da18907, BUG-247379e8): the ledge cells whose jump zone keeps Let's Go's own face picture (R24 F3): the S-16 re-skin of the steep triangles over a cell one
    walks on (`flat`) leaves a ledge's face alone wherever it stands along the jump. A drop's face stands half over the cell it is jumped onto, which one walks on: on a map without the
    `north` flag (Route 4) that half took the ground's picture, and the face read as a tan slab with a lip and no drop (1.3.1's route4-wedge-9-10, row z = 7, x 3 to 7). Every map's."""
    return ledge_cells(fm)


def ledge_drops(fm, res, grid):
    """R24: {(x, z): (the ground at the ledge cell's middle, at the middle of the cell it is jumped onto)} for every ledge cell (`ledge_cells`)."""
    return {(x, z): (terrain.sample(res, grid, x, z), terrain.sample(res, grid, x + d[0], z + d[1])) for x, z, d in ledge_cells(fm)}


def log_ledges(fm, before, after, log=print):
    """R24: the ledge census of a map: how many ledge cells the ground fell across before the ledge rule, and how many after it; with
    FR3D_LEDGE_TABLE set, every ledge cell with its drop before and after (the table the review reads, gentle slopes included)."""
    fell = lambda hl: sum(1 for h, l in hl.values() if h > l)
    log(f"{fm['id']}: ledge census: {len(before)} ledge cell(s), the model's ground fell across {fell(before)} of them; after the ledge rule {fell(after)} fall")
    if os.environ.get('FR3D_LEDGE_TABLE'):
        for c in sorted(before):
            log(f"{fm['id']}: LEDGE {c[0]} {c[1]} before {before[c][0] - before[c][1]:.3f} after {after[c][0] - after[c][1]:.3f}")


BANK_LOW, BANK_HIGH = 0.15, 1.0      # tiles over the walked ground: a town's bank between these, with no ledge, may be laid flat


BANK_TOWNS = ('celadon', 'fuchsia')      # D-1365: the towns decided. Viridian's faces stay as they are.


def level_town_banks(fm, grid, res, tris, log=print):
    """Celadon (35,6), D-1365: in a town of BANK_TOWNS, a run of blocked ground that would show a riser face to a walked cell where FireRed has no ledge lies at
    the walked height, and what stands on it comes down with it (one height where FireRed has no step). Whether a face would show is the riser skirt's
    own reader's word (`tris` [(material, triangle)], the area's placed model triangles): a run the model closes with a wall of its own stays, as do a
    run somebody walks on at its own height, one by a ledge or by water and one whose walked sides differ in level. Returns the cells laid."""
    if fm.get('id') not in BANK_TOWNS:
        return 0
    tiles = fm['tiles']
    w, h = len(tiles[0]), len(tiles)
    mid = lambda x, z: terrain.sample(res, grid, x, z)
    beside = lambda x, z: [(a, b) for a, b in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)) if 0 <= a < w and 0 <= b < h]
    seen, runs = set(), []
    for z in range(h):
        for x in range(w):
            if tiles[z][x] != 'X' or (x, z) in seen:
                continue
            low = [mid(a, b) for a, b in beside(x, z) if area_rules.walkable(fm, a, b) and BANK_LOW < mid(x, z) - mid(a, b) <= BANK_HIGH]
            if not low:
                continue
            level = min(low)
            raised = lambda a, b: tiles[b][a] == 'X' and BANK_LOW < mid(a, b) - level <= BANK_HIGH
            run, todo, stays = set(), [(x, z)], False
            while todo:
                c = todo.pop()
                if c in run:
                    continue
                run.add(c)
                for a, b in beside(*c):
                    if raised(a, b):
                        todo.append((a, b))
                    elif tiles[b][a] in 'LW' or (area_rules.walkable(fm, a, b) and abs(mid(a, b) - level) > BANK_LOW):
                        stays = True
            seen |= run
            if not stays:
                runs.append((level, run))
    if not runs:
        return 0
    plate, solid = [], []
    for name, t in tris:
        own = name.split('|')[0]
        if scenery_kinds.kind(own) in ('water', 'tree') or scenery_kinds.standing_piece(own) is not None:
            continue
        solid.append(t)
        if scenery_kinds.is_ground(own) and riser_skirt._normal_y(t) >= 0.9:
            plate.append(t)
    faces = riser_skirt.plan(riser_skirt.Map(fm, plate, solid, grid, res))
    shown = set()      # the cells inside a face that stands against a walked cell: a face over a blocked neighbour is in nobody's way
    for f in faces:
        x, z, n = (f[0][0] + f[1][0]) / 2, (f[0][1] + f[1][1]) / 2, f[5]
        if area_rules.walkable(fm, *area_rules.cell_of(x + n[0] * 0.5, z + n[1] * 0.5)):
            shown.add(area_rules.cell_of(x - n[0] * 0.25, z - n[1] * 0.25))
    laid = 0
    for level, run in runs:
        if not shown & run:
            continue
        for cx, cz in run:
            for j in range(cz * res, (cz + 1) * res):
                for i in range(cx * res, (cx + 1) * res):
                    grid[j][i] = min(grid[j][i], round(level, 3))
        laid += len(run)
    if laid:
        log(f"{fm['id']}: {laid} cell(s) of a town bank FireRed has no ledge at laid at the walked height")
    return laid


def firered_levels(fm, grid, res, log=print):
    """S-31 and S-2 on FireRed's ground, one rule for every map that stands on it (the field importer's FireRed maps, and the Sevii caves:
    make_sevii, BUG-f351f9b6): no riser between two cells one walks on at one level (level_walkable), each ledge with FireRed's drop
    (ledge_ground), then level again (the ledge's own blend leaves a step beside it). Changes `grid` in place."""
    level_walkable(fm, grid, res, log=log)
    before = ledge_drops(fm, res, grid)
    ledge_ground(fm, grid, res, log)
    level_walkable(fm, grid, res, log=log)
    log_ledges(fm, before, ledge_drops(fm, res, grid), log)


# Where a ledge's top and foot are read, this far toward the drop from the cell's centre: world_gaps_report.py's ledges() (0.3 and
# 0.7); a town's raised ledge (ledge_ground, D-740) is built to read as a ledge there. They place the ridge; no ledge is judged by them (R24). The game's lip on Let's Go ground reads its top at the same 0.3 (presentation.rs spawn_ledge_lips: `edge - 0.2` with the
# front at the jump edge 0.5) and its foot at 0.8 (`edge + 0.3`).
LEDGE_TOP_AT, LEDGE_FOOT_AT = 0.3, 0.7
RIDGE_END = 0.35   # D-740: the kit's raised ledge slopes down to the ground over this much at a run's open end (world_fill.rs KIT_RIDGE_END)
LIP_MIN_DROP = 0.2  # the least fall the game draws a ledge's lip over (presentation.rs LIP_MIN_DROP): a fall the game reads as a step


def covered_ledges(fm, md_list, grid, res):
    """ledge-face-seen: the ledge cells of a town a Let's Go cliff piece of its models spans (`spanning_ledge_cells`, as the heights file's `ledge_covered` lists them
    once the scenes are written), read from the models before the ledge rule shapes the ground. Empty for a map that is no town (its ledge rule does not ask)."""
    if not town(fm) or not ledge_cells(fm):
        return set()
    tris = [t for md in md_list for t in terrain.cliff_triangles(md['rec']['m'], md['root'], CLIFF_MATERIAL)]
    return {tuple(c) for c in spanning_ledge_cells(ledge_cells(fm), tris, lambda x, z: terrain.sample(res, grid, x, z))}


def late_town_steps(fm, grid, res, log=print, covered=()):
    """pewter-ledge-end: a town's model may step a row below FireRed's ledge (Pewter: a tenth of a tile at the ledge cell, the rest at the
    model's bank in the cell one lands on), which left the upper level over the cells south of the ledge, their ground missing or laid over
    the paving. Where the model falls less than a lip (LIP_MIN_DROP) from a ledge cell to the cell landed on and a whole ledge step
    (LEDGE_STEP) by two cells past it, the two cells past every ledge cell of that run (side by side, one drop) that stands a step over its
    own ground there take that low ground: the drop is at FireRed's ledge. Returns the ledge cells."""
    w, hh = len(fm['tiles'][0]), len(fm['tiles'])
    ledges = {(x, z): d for x, z, d in ledge_cells(fm) if (x, z) not in covered and 0 <= x + 3 * d[0] < w and 0 <= z + 3 * d[1] < hh}
    at = lambda c, k: terrain.sample(res, grid, c[0] + ledges[c][0] * k, c[1] + ledges[c][1] * k)
    todo = [c for c in ledges if at(c, 0) - at(c, 1) < LIP_MIN_DROP and at(c, 0) - at(c, 3) >= LEDGE_STEP]
    late = {}
    while todo:
        c = todo.pop()
        if c in late or at(c, 0) - at(c, 3) < LEDGE_STEP:
            continue
        late[c] = at(c, 3)
        d = ledges[c]
        todo += [n for n in ((c[0] + abs(d[1]), c[1] + abs(d[0])), (c[0] - abs(d[1]), c[1] - abs(d[0]))) if ledges.get(n) == d]
    for (x, z), low in late.items():
        d = ledges[(x, z)]
        for j in range(hh * res):
            pz = (j + 0.5) / res - 0.5
            for i in range(w * res):
                px = (i + 0.5) / res - 0.5
                along = (px - x) * d[0] + (pz - z) * d[1]
                if 0.5 < along < 2.5 and abs((px - x) * d[1] - (pz - z) * d[0]) < 0.5:
                    grid[j][i] = min(grid[j][i], round(low, 3))
    if late:
        log(f"{fm['id']}: {len(late)} town ledge(s) the model steps a row below take the drop at the ledge: {sorted(late)}")
    return sorted(late)


def ledge_ground(fm, grid, res, log=print, covered=()):
    """S-2: the ground source is chosen per ledge, not per map. Every FireRed ledge cell (`ledge_cells`) the ground
    does not fall across (`ledge_stepped`) gets FireRed's drop there: the high side's height (the one the cell before it,
    on the high side, has) up to the cell's jump edge and LEDGE_STEP lower beyond, on the cell and one cell round it (full inside
    the cell and the half cell round it, blended out to the ground that was there at the cell's far edge). Changes `grid` in place; returns the cells changed.
    D-740: in a town the ground beyond a ledge is not lower (lowering it near the ledge alone left a pit, Cerulean's "brown open boxes"): the
    ledge cell itself is the kit's raised ledge (world_fill.rs kit_ridge, D-360) on the ground, rising over its depth from the upper side to
    LEDGE_STEP above the ground at its foot (LEDGE_FOOT_AT, where the importer and world_gaps_report read a ledge's foot; on a slope down
    the game's lip reads lower ground still, at 0.8) where the game reads a ledge's top (LEDGE_TOP_AT), flat from there to the jump edge where the game
    draws the lip on Let's Go ground, sloping down over RIDGE_END at an open end of its run (a run is the built cells of one drop side by
    side). (The kit's own ridge reaches its top at KIT_LEDGE_FRONT 0.4 because its lip stands there; on Let's Go ground the lip stands at
    the jump edge and reads its height at LEDGE_TOP_AT, so the ridge is whole there and the lip sits on it.)
    #755 (review 12-08): a town's ledge cell is built only where Let's Go's model has no step of its own (`model_steps`: the ground falls
    from where one stands before the jump to where one lands). Cerulean's model steps a quarter cell
    inside the upper cell, before the game's reading points, and a ridge built there stood a second ledge past a trench. A ridge that is
    built rises from no lower than the upper cell's ground, and the front half of the upper cell is filled up to that ground where the model
    falls below it there, so nothing dips between where one stands and the ridge. Those two (the ledge cell and the upper cell's front
    half) are the only cells a town's ledge changes."""
    w, hh = len(fm['tiles'][0]), len(fm['tiles'])
    if town(fm):
        late_town_steps(fm, grid, res, log, covered)
    # R24 (F2): the one rule, whole jump, every map; BUG-247379e8: and the ground falls across the jump edge where the face is drawn (not in a
    # town: its ledge is the kit's raised ledge, built only where the model has no step of its own, #755); part 2 (a): and a whole step of the ground
    # lies outside the face quads (the fall across them is under LIP_MIN_DROP, the game draws no lip there)
    least = TOWN_NO_STEP if town(fm) else 0.0      # a fall under it across a town ledge's jump is flat ground, no step of the model's own (Fuchsia's wedge)
    # ledge-face-seen: in a town too, a cell whose ground does not fall across the face quads (the fall lies before them, between the cell's middle and a
    # quarter beyond it: Fuchsia's west and east ledges) is built, so the face stands where the ground falls; not a cell a Let's Go cliff piece covers (`covered`:
    # that piece is the cliff, the game draws no face there, Viridian's south ledge row), whose ground stays the model's own.
    todo = [(x, z, d) for x, z, d in ledge_cells(fm) if not ledge_stepped(res, grid, x, z, d, least)
            or (town(fm) and (x, z) not in covered and not ledge_edge_falls(res, grid, x, z, d, least))
            or (not town(fm) and (not ledge_edge_falls(res, grid, x, z, d) or ledge_step_off_the_face(res, grid, x, z, d, LIP_MIN_DROP)))]
    if not todo:
        return 0
    old = [row[:] for row in grid]
    if town(fm):
        # cerulean-edges (#755 narrowed): the model's own step is left as it is only where the ground falls across the ledge's face too; a step that lies before
        # the face leaves the game's face on level ground (a flat slab), so that cell is built like a flat-ground ledge.
        own = [(x, z) for x, z, d in todo if model_steps(old, res, x, z, d, least) and ledge_edge_falls(res, old, x, z, d, least)]
        todo = [(x, z, d) for x, z, d in todo if (x, z) not in own]
        # A run is the built cells of one drop side by side: a neighbour that is the model's own step keeps the model's ground, so a built
        # cell beside it ends there as at an open end (sloping down over RIDGE_END), not at full height (a sheer half-tile face).
        built = {(x, z): d for x, z, d in todo}
        for x, z, d in todo:
            high = terrain.sample(res, old, x - d[0], z - d[1])        # where one stands before the jump: the upper cell's centre
            a = (abs(d[1]), abs(d[0]))      # along the run
            open_lo, open_hi = built.get((x - a[0], z - a[1])) != d, built.get((x + a[0], z + a[1])) != d
            for j in range(max(0, int((z - 1.5) * res)), min(hh * res - 1, int((z + 1.5) * res)) + 1):
                pz = (j + 0.5) / res - 0.5
                for i in range(max(0, int((x - 1.5) * res)), min(w * res - 1, int((x + 1.5) * res)) + 1):
                    px = (i + 0.5) / res - 0.5
                    along = (px - x) * d[0] + (pz - z) * d[1]
                    u = (px - x) * a[0] + (pz - z) * a[1]
                    if not (abs(u) < 0.5 and -1.0 < along < 0.5):
                        continue
                    rise = min(1.0, max(0.0, (along + 0.5) / (LEDGE_TOP_AT + 0.5)))
                    lo = min(1.0, (u + 0.5) / RIDGE_END) if open_lo else 1.0
                    hi = min(1.0, (0.5 - u) / RIDGE_END) if open_hi else 1.0
                    low = terrain.sample(res, old, px + d[0] * (LEDGE_FOOT_AT - along), pz + d[1] * (LEDGE_FOOT_AT - along))
                    base = max(old[j][i], high)
                    top = max(base, low + LEDGE_STEP)
                    lift = base + (top - base) * rise - old[j][i]
                    grid[j][i] = round(old[j][i] + lift * max(0.0, min(lo, hi)), 3)
        log(f"{fm['id']}: {len(todo)} ledge cell(s) the ground did not step at are the kit's raised ledge (a town, D-740); "
            f"{len(own)} are the model's own step, left as it is (#755)")
        return len(todo)
    best = {}
    for x, z, d in todo:
        high = terrain.sample(res, old, x - d[0], z - d[1])
        i0, i1 = max(0, int((x - 1.0) * res)), min(w * res - 1, int((x + 2.0) * res))
        j0, j1 = max(0, int((z - 1.0) * res)), min(hh * res - 1, int((z + 2.0) * res))
        # route17-18-kerb-133: a jump that lands in the last cell before a connected map has no far edge to blend back to: the low side runs to the border
        out = {(0, 1): 'down', (0, -1): 'up', (1, 0): 'right', (-1, 0): 'left'}[d]
        at_border = not (0 <= x + 2 * d[0] < w and 0 <= z + 2 * d[1] < hh) and any(c['direction'] == out for c in fm.get('connections') or ())
        for j in range(j0, j1 + 1):
            pz = (j + 0.5) / res - 0.5
            for i in range(i0, i1 + 1):
                px = (i + 0.5) / res - 0.5
                along = (px - x) * d[0] + (pz - z) * d[1]
                side = abs((px - x) * d[1]) + abs((pz - z) * d[0])
                wt = (1.0 if at_border and along > 0 else max(0.0, min(1.0, 3.0 - 2 * abs(along)))) * max(0.0, min(1.0, 3.0 - 2 * side))
                if wt > best.get((j, i), (0.0, 0.0))[0]:
                    best[(j, i)] = (wt, high if along <= 0.5 else high - LEDGE_STEP)
    for (j, i), (wt, target) in best.items():
        grid[j][i] = round(old[j][i] * (1 - wt) + target * wt, 3)
    # route17-18-kerb-133 (BUG-445face1): one plain cell between two cells that got the drop is FireRed's way through. The drop of both sides' blend stood in
    # it as a step across the road: the whole of it is walked as a slope over that cell. (A released map keeps its ground.)
    built = {(x, z): d for x, z, d in todo}
    gaps = set()
    for (x, z), d in built.items():
        a = (abs(d[1]), abs(d[0]))      # along the run
        c = (x + a[0], z + a[1])
        if c not in built and built.get((c[0] + a[0], c[1] + a[1])) == d and area_rules.walkable(fm, *c) and fm['tiles'][c[1]][c[0]] != 'L' and not fm.get('steps_kept'):
            gaps.add((c, d))
    for (x, z), d in sorted(gaps):
        high = terrain.sample(res, old, x - d[0], z - d[1])
        for j in range(z * res, (z + 1) * res):
            for i in range(x * res, (x + 1) * res):
                along = ((i + 0.5) / res - 0.5 - x) * d[0] + ((j + 0.5) / res - 0.5 - z) * d[1]
                grid[j][i] = round(high - LEDGE_STEP * min(1.0, max(0.0, along + 0.5)), 3)
    log(f"{fm['id']}: {len(todo)} ledge cell(s) the ground did not step at get FireRed's drop")
    return len(todo)


STAIRS_FLAT = 0.3   # CE-4: the model's own ground already rises across rock stairs when its middle is this near the straight slope


def _stair_runs(group, axis):
    """The runs of a patch of stairs cells along `axis` (1: along z, one per column; 0: along x, one per row):
    [(the other coordinate, first, last)], or None when a column or row of the patch has a gap."""
    other = 1 - axis
    out = []
    for k in sorted({c[other] for c in group}):
        vs = sorted(c[axis] for c in group if c[other] == k)
        if vs[-1] - vs[0] + 1 != len(vs):
            return None
        out.append((k, vs[0], vs[-1]))
    return out


def stairs_slope(fm, grid, res, log=print):
    """CE-4: rock stairs (FireRed's behavior 0x2A) join two levels over their cells: the ground there is a straight slope from the
    cell before the stairs to the cell after them (measured at the near edge of each, a quarter cell in). Where the model's
    own ground already rises across the stairs (its middle within STAIRS_FLAT of the straight slope), it is left as it is (Let's Go's own
    steps). Changes `grid` in place; returns the stairs cells given a slope."""
    stairs = stairs_cells(fm)
    if not stairs:
        return 0
    given = 0
    for group in area_rules.patches(stairs):
        for axis in (1, 0):
            runs = _stair_runs(group, axis)
            if runs is None:
                continue
            at = lambda k, v, axis=axis: (k, v) if axis == 1 else (v, k)
            if not all(area_rules.walkable(fm, *at(k, a - 1)) and area_rules.walkable(fm, *at(k, b + 1)) and at(k, a - 1) not in stairs
                       and at(k, b + 1) not in stairs for k, a, b in runs):
                continue
            for k, a, b in runs:
                lo, hi = a - 0.625, b + 0.625
                A = terrain.sample(res, grid, *at(k, lo))
                B = terrain.sample(res, grid, *at(k, hi))
                # indigo-seam: the model's own ground "already rises" only where it holds no step over the limit along the run (a landing and one step is no rise)
                along = [terrain.sample(res, grid, *at(k, lo + n / res)) for n in range(int(round((hi - lo) * res)) + 1)]
                if abs(terrain.sample(res, grid, *at(k, (a + b) / 2)) - (A + B) / 2) <= STAIRS_FLAT and max(abs(p - q) for p, q in zip(along, along[1:])) <= CENTRE_STEP:
                    continue
                for v in range(a, b + 1):
                    cx, cz = at(k, v)
                    for j in range(cz * res, (cz + 1) * res):
                        for i in range(cx * res, (cx + 1) * res):
                            p = ((j if axis == 1 else i) + 0.5) / res - 0.5
                            t = max(0.0, min(1.0, (p - lo) / (hi - lo)))
                            grid[j][i] = round(A + (B - A) * t, 3)
                given += b - a + 1
            break
    if given:
        log(f"{fm['id']}: {given} rock stairs cell(s) given a straight slope between the levels they join (CE-4)")
    return given


DECK_UP = 0.7    # CE-3: a deck's walking surface is made of the triangles that face up (normal y of at least this)


def authored_ground(res, grid, holes, x, z):
    """The height (tiles) of the model's own ground at (x, z) (tiles), as `terrain.sample` reads it, or None where the model draws no ground there:
    any sample that read blends (the up to four round the point, those with a weight: ledge_rule.sample's own x0, x1, z0, z1, fx, fz) is one of
    `holes` (terrain.heightmap: the samples no ground triangle covers, whose heights are copies). The point beyond the map's edge is read at the
    edge sample, as the game's own height read clamps it."""
    H, W = len(grid), len(grid[0])
    gx = min(max((x + 0.5) * res - 0.5, 0), W - 1)
    gz = min(max((z + 0.5) * res - 0.5, 0), H - 1)
    x0, z0 = int(gx), int(gz)
    x1, z1 = min(x0 + 1, W - 1), min(z0 + 1, H - 1)
    fx, fz = gx - x0, gz - z0
    for (i, j, weight) in ((x0, z0, (1 - fx) * (1 - fz)), (x1, z0, fx * (1 - fz)), (x0, z1, (1 - fx) * fz), (x1, z1, fx * fz)):
        if weight > 0 and holes[j][i]:
            return None
    return terrain.sample(res, grid, x, z)


def deck_surface(parts, fm, res, skip=None):
    """CE-3: the walking surface of a bridge: for each sample of the grid (j, i) over a cell one walks on, the height of the highest
    up-facing triangle of a bridge's deck (a part of kind 'bridge', a material of `bridge_deck`) that covers it. {(j, i): height}.
    `skip(x, z)`: a point (tiles) the model does not draw (beyond its seam)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    top = {}
    for p in parts:
        if p['kind'] != 'bridge':
            continue
        for name, tri in p['tris']:
            if not scenery_kinds.is_bridge_deck(name):
                continue
            a, b, c = tri
            u, v = [b[q] - a[q] for q in range(3)], [c[q] - a[q] for q in range(3)]
            n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
            ln = math.sqrt(n[0] ** 2 + n[1] ** 2 + n[2] ** 2)
            if ln < 1e-9 or abs(n[1]) / ln < DECK_UP:
                continue
            for j, i, y in terrain.cover(a, b, c, res, w * res, h * res):
                x, z = (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5
                if skip is not None and skip(x, z):
                    continue
                if area_rules.walkable(fm, *area_rules.cell_of(x, z)) and y > top.get((j, i), -1e9):
                    top[(j, i)] = round(float(y), 3)
    return deck_to_the_cells_edges(top, res)


def deck_to_the_cells_edges(top, res):
    """BUG-5090cd94: a walked cell whose middle has a deck over it is the deck's, the whole cell: a sample of it the deck's own material does not reach (a curb at
    the bridge's edge or end) takes the height of the nearest deck sample of the cell, never the ground under the bridge (Nugget Bridge (10,38): 0.4 under).
    `top`: {(j, i): height} of the samples under the deck; returns it with those samples added. `res` even."""
    middle = (res // 2 - 1, res // 2)
    cells = {(i // res, j // res) for j, i in top if i % res in middle and j % res in middle}
    for x, z in cells:
        own = [(j, i) for j in range(z * res, (z + 1) * res) for i in range(x * res, (x + 1) * res)]
        have = [k for k in own if k in top]
        for j, i in own:
            if (j, i) not in top:
                near = min(have, key=lambda k: ((k[0] - j) ** 2 + (k[1] - i) ** 2, k))
                top[(j, i)] = top[near]
    return top


DECK_SHOWN = 0.5   # CE-3b: a blocked cell shows the bridge when at least this share of its samples lies under the bridge's deck


def deck_cover(fm, decks, ground, head=world_fit.HIGH, res=world_fit.SUB):
    """CE-3b (BUG-3f7749a1): the blocking cells a bridge's deck lies over, whatever ground lies under the deck: DECK_SHOWN or more of the cell's
    samples (`res` to a tile) under an up-facing triangle of the deck (DECK_UP, the walking surface deck_surface reads) that is drawn there, no more
    than `head` under the ground (`ground(x, z)`, tiles; a deck end that dives under the bank shows nothing). The rails' rule below counts a deck
    triangle only where it rises more than `head` over the ground the map stands on under it. Let's Go draws no ground under Nugget Bridge, and
    the height the import gives those samples (from the land beside the bridge) climbs from the river's level to the bridge's south end: from
    row 32 south it stood within 0.04 to 0.2 of the deck. FireRed's east railing there (route24 (13, 32..39), metatiles 0x2CF/0x2EF) lies under
    Let's Go's deck, with the bridge's rail in the cell beside it, and it counted as bare, so SF-6 stood a rock and D-260 the game's stone
    block on each: a row of raised blocks on the deck. `decks`: the deck's triangles (tiles). Returns {(x, z)}."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    under = {}
    for tri in decks:
        if terrain.tri_normal_y(tri) < DECK_UP:
            continue
        for j, i, y in terrain.cover(tri[0], tri[1], tri[2], res, w * res, h * res):
            x, z = (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5
            if y >= ground(x, z) - head:
                under.setdefault((i // res, j // res), set()).add((i, j))
    return {(x, z) for (x, z), s in under.items() if fm['tiles'][z][x] == 'X' and len(s) >= DECK_SHOWN * res * res}


def bridge_cover(fm, tris, ground, head=world_fit.HIGH, decks=()):
    """CE-3: the blocking cells a bridge's parts (its rails stand on cells FireRed blocks) lie over: a rail is thin, so it shows its
    cell by standing in it, as a fence does. `tris`: the bridge's triangles (tiles); a triangle counts where it rises more than `head`
    above the ground under it. CE-3b: and the cells its deck lies over (`decks`: the deck's triangles, deck_cover). Returns {(x, z)}."""
    out = deck_cover(fm, decks, ground, head) if decks else set()
    for tri in tris:
        cx, cz = sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3
        if max(v[1] for v in tri) - ground(cx, cz) <= head:
            continue
        x0, x1 = int(math.floor(min(v[0] for v in tri) + 0.5)), int(math.floor(max(v[0] for v in tri) + 0.5))
        z0, z1 = int(math.floor(min(v[2] for v in tri) + 0.5)), int(math.floor(max(v[2] for v in tri) + 0.5))
        for x in range(x0, x1 + 1):
            for z in range(z0, z1 + 1):
                if 0 <= z < len(fm['tiles']) and 0 <= x < len(fm['tiles'][0]) and fm['tiles'][z][x] == 'X':
                    out.add((x, z))
    return out


def bridge_footprint(parts, skip=None):
    """CE-3: the cells a bridge's parts (deck, rails, pillars) stand over: {(x, z)}. `skip(x, z)` as in deck_surface."""
    out = set()
    for p in parts:
        if p['kind'] != 'bridge':
            continue
        for _, tri in p['tris']:
            for sx, sz in world_fit.tri_samples(tri):
                if skip is None or not skip((sx + 0.5) / world_fit.SUB - 0.5, (sz + 0.5) / world_fit.SUB - 0.5):
                    out.add((sx // world_fit.SUB, sz // world_fit.SUB))
    return out


def wet_land_cells(fm):
    """The cells whose behaviour is water of any kind (area_rules.WET_BEHAVIOURS: every surfable behaviour, shallow and underwater, currents included):
    land by the map's letters, but the sea lies over them as it always has. A map with no `behaviors` is an error (KeyError), never "no wet cells"."""
    w = len(fm['tiles'][0])
    return {(i % w, i // w) for i, b in enumerate(fm['behaviors']) if b in area_rules.WET_BEHAVIOURS}


def water_cut(tx, tz, cells, extent):
    """gf2glb.convert's `cut` for a water surface kept by triangle for the cells near FireRed's water (vermilion-canal-over-land-row14): a water
    face is cut at the edges of `cells` (FireRed's water cells and the cells under its bridges), so the sea lies only on them and never on the land
    beside it (SF-9 keeps a face by the cells two beyond the water, and a big one reaches over the bank). What lies beyond the map (`extent`:
    its width and height in cells) is the open sea and stays. Every other material is left whole. (tx, tz): the model's root, in cells."""
    def cut(name, corners):
        if scenery_kinds.kind(name) != 'water':
            return None
        return tile_clip.clip_to_cells([(x * SCALE + tx, z * SCALE + tz) for x, z in corners], cells, extent)
    return cut


SEA_BED_UNDER = 0.3      # tiles: a laid sea's bed lies this far under its plane (the Sevii islands' made cliffs stand down to it)
SEA_LEVEL = -0.5      # Let's Go's sea, in every area's sea file: the datum
PLATEAU = 0.5      # a map whose model went up more than this takes its water up with it (the plateau rule); anything less leaves the water where Let's Go put it


def draws_sea(md):
    """SF-9h: whether a model carries a sea of its own (a water body of the water kind among its materials)."""
    return any(scenery_kinds.is_water(mt['name'] or '') and (mt.get('shader') or '').startswith('FieldWaterShader0')
               for mt in md['rec']['m']['materials'])


def area_sea_lift(offset, laid=False, seam=0.0, sea=False):
    """SF-9h (BUG-18d92d0a): THE SEA NEVER MOVES. An area's water file stands at Let's Go's own level (the sea's -0.5) on every map, whatever the model
    under it did: SF-9e sent it down with its model and SF-9f bent it down further at the seams, which cut the one sea of Kanto into pieces
    at four levels (Route 19 to Route 20: a step of 2.07). Where land would be flooded the LAND comes up (`flood_lift`), never the sea. The one
    exception is the plateau rule: a model that went up by more than PLATEAU takes its water with it, but only INNER water (a lake on a plateau): `sea` (the
    model's water reaches or connects to a border where the water goes on across it, `border_sea_cells`) never lifts. A laid sea (SV-8) keeps its own level.
    `seam` is not read: the seams' bend of the sea is gone."""
    return 0.0 if laid or sea else (offset if offset > PLATEAU else 0.0)


def record_water_levels(heights, written):
    """The rule that sets a water level records it in the map's height file, for the wet rules' cover step to read: `sea_level` (the sea held at the datum) and
    `lake_levels` (each lake the plateau rule, or a river's bank lift, raised: where a copy left underground must not be the one kept). `written`: [(level,
    lifted)] of the water files the map was given. Nothing written, nothing recorded."""
    sea = sorted({round(lv, 3) for lv, up in written if not up})
    lakes = sorted({round(lv, 3) for lv, up in written if up})
    if sea:
        heights['sea_level'] = sea[0]
    if lakes:
        heights['lake_levels'] = lakes
    return heights


def own_water_lift(own_sea, off, joined):
    """SF-9h / BUG-18d92d0a: where a model's own water body (a sea sheet of its mesh) goes: 0.0 keeps it at the datum (the sea never moves), None lets it take the
    model's lift with the rest of the model. The plateau rule of `area_sea_lift`: a model that rose over PLATEAU takes its INNER water with it (a river or lake on
    high ground: Route 10, Route 23); water that goes on across a border (`joined`) is the sea and stays."""
    if not own_sea:
        return None
    return None if area_sea_lift(off, sea=joined) > 0 else 0.0


def sea_water_to(joined):
    """BUG-18d92d0a: where a sea body's sheet is put (model units, gf2glb.convert's `water_to`): the datum for water that is the sea, None for a pond or lake."""
    return SEA_LEVEL / SCALE if joined else None


def border_sea_cells(fm, maps, open_edge=False):
    """THE SEA IS ONE PLANE (Route 12): the water cells of `fm` that are sea: every four-neighbour group of its water cells ('W') that holds a cell on a border
    where the cell across it, on the connected map, is water too. Water on both sides of a border is one body of water: it never lifts with a model (the plateau
    rule is for water wholly inside one map: a lake on a plateau). `open_edge`: water on an edge row the connected map does not reach is the open sea, too
    (Route 14). `maps`: the maps by id (tiles); a map it does not hold is no neighbour."""
    water = {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'W'}
    w, d = len(fm['tiles'][0]), len(fm['tiles'])
    touching = set()
    for c in fm['connections']:
        nb = maps.get(c['map'])
        if not nb or not nb.get('tiles'):
            continue
        nw, nd = len(nb['tiles'][0]), len(nb['tiles'])
        across = lambda x, z: nb['tiles'][z][x] == 'W' if 0 <= x < nw and 0 <= z < nd else open_edge       # noqa: E731  (past the neighbour's rows: the open sea, when asked)
        if c['direction'] in ('up', 'down'):
            z, nz = (0, nd - 1) if c['direction'] == 'up' else (d - 1, 0)
            touching |= {(x, z) for x in range(w) if (x, z) in water and across(x - c['offset'], nz)}
        else:
            x, nx = (0, nw - 1) if c['direction'] == 'left' else (w - 1, 0)
            touching |= {(x, z) for z in range(d) if (x, z) in water and across(nx, z - c['offset'])}
    sea, todo = set(), list(touching)
    while todo:
        cell = todo.pop()
        if cell in sea:
            continue
        sea.add(cell)
        todo += [n for n in ((cell[0] + 1, cell[1]), (cell[0] - 1, cell[1]), (cell[0], cell[1] + 1), (cell[0], cell[1] - 1)) if n in water and n not in sea]
    return sea


def sea_to_stand_over(laid, stand, wet, files, firered_ground):
    """SF-9h: the sea a map's land must stand over, or None. A Sevii stand-in keeps its own; a map lying on a LAID sea (Route 19) takes the rule too (BUG-5d7e1a40:
    its beach lay 1.3 under the sea, and the game's ground stood as dark plates and black slits at the water's edge)."""
    if stand or not wet or not (laid or files):
        return None
    return dict(level=SEA_LEVEL, firered=firered_ground)


def level_with_sea(fm, grid, res, maps, made, log, later, sea, decks=None):
    """edge_level, then SF-9h's flood_lift: no level is measured on water, and a map whose levelled land would stand under the sea has its
    level changed (land up, never the sea down) and the edges measured again against it. `sea`: None (no area sea on this map) or
    dict(level, firered)."""
    water = {k: set(map(tuple, area_rules.cells_of(m, 'W'))) for k, m in maps.items()}
    # PIER-DECK-1221: a bridge's deck is tied to the sea and cannot bend: where it crosses a border into a made map's deck, the level is the deck's.
    deck_fixed = deck_level.deck_level(deck_level.deck_pairs(fm, res, decks, maps, made)) if decks else None
    offset, residuals = edge_level(fm, grid, res, maps, made, log, later, water=water, fixed=deck_fixed)
    if deck_fixed is not None:
        log(f"{fm['id']}: level {deck_fixed:+.3f} from the deck samples at the border (PIER-DECK-1221)")
    if sea is None:
        return offset, seam_blend.walk_residuals(fm, maps, residuals, res)
    walk = {(x, z) for z in range(len(fm['tiles'])) for x in range(len(fm['tiles'][0]))
            if area_rules.walkable(fm, x, z) and fm['tiles'][z][x] != 'W' and fm['tiles'][z][x] != 'L'}
    new = flood_lift(grid, res, offset, sea['level'], water.get(fm['id'], set()), walk, sea['firered'])
    if abs(new - offset) > 1e-9:
        log(f"{fm['id']}: SF-9h land under the sea after its level {offset:+.3f}: the level is {new:+.3f} (the sea stays at {sea['level']})")
        offset, residuals = edge_level(fm, grid, res, maps, made, log, later, water=water, fixed=new)
    # BUG-3ef82d8b: the blend is for the walk: only the rows one can walk across keep their residual (seam_blend.walk_residuals).
    return offset, seam_blend.walk_residuals(fm, maps, residuals, res)


BANK = 0.12      # S-17's rim: how far the land at a shore stands over the water's top


LAKE_UNDER = 0.02    # tiles: a lake's top stands this far under the lowest walkable shore sample


def lowest_shore(grid, res, offset, water, walk):
    """The lowest sample (the map's `offset` added) of a walkable dry cell (`walk`) beside a cell of the water group `water`, or None with no such cell."""
    low = None
    for (x, z) in walk:
        if (x, z) in water or not any((x + a, z + b) in water for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1))):
            continue
        for j in range(z * res, z * res + res):
            for i in range(x * res, x * res + res):
                if 0 <= j < len(grid) and 0 <= i < len(grid[0]) and (low is None or grid[j][i] + offset < low):
                    low = grid[j][i] + offset
    return low


def lake_cap(grid, res, offset, water, walk):
    """BUG-18d92d0a (Route 22): the highest a lake that is not the sea may stand: just under the lowest sample (the map's `offset` added) of a walkable dry
    cell (`walk`) beside a cell of the lake (`water`), or None with no such cell. (Rule P, `lake_level`, stands the lake lower still and also raises it.)"""
    low = lowest_shore(grid, res, offset, water, walk)
    return None if low is None else low - LAKE_UNDER


def lake_level(grid, res, offset, water, walk):
    """Rule P (vp-pond-level, owner D-1287 'every pond just under its shore, as in FireRed'): where a lake that is not the sea stands: BANK (S-17's rim, 0.12)
    under the lowest sample of its walked shore, or None with no such cell. Up as well as down: Viridian's pond stood a whole tile under its street."""
    low = lowest_shore(grid, res, offset, water, walk)
    return None if low is None else low - BANK


def lake_levels(own_lake, fm, grid, res, sea=()):
    """Rule P: {water cell: where its lake stands, in tiles}: each group of four-neighbour water cells that is a pond (area_rules.pond_groups: on a map with sea
    water, `sea` being that water, per group) by its own walked shore (`lake_level`), so a pond whose shore is fine is never moved by another's. {} for the
    sea (`own_lake` False)."""
    if not own_lake:
        return {}
    walk = {(x, z) for z in range(len(fm['tiles'])) for x in range(len(fm['tiles'][0]))
            if area_rules.walkable(fm, x, z) and fm['tiles'][z][x] not in 'WL'}
    out = {}
    for group in area_rules.pond_groups(fm, sea):
        level = lake_level(grid, res, 0.0, group, walk)
        if level is not None:
            out.update({c: level for c in group})
    return out


def lake_level_at(levels, tx, tz):
    """`lake_levels` as gf2glb.convert's `water_level`: (x, z) in model units of a model rooted at (tx, tz) tiles -> the level in model units, or None."""
    if not levels:
        return None
    return lambda x, z: (lambda c: None if c is None else c / SCALE)(levels.get(area_rules.cell_of(x * SCALE + tx, z * SCALE + tz)))


def flood_lift(grid, res, offset, sea, water, walk, firered):
    """SF-9h (BUG-18d92d0a): the land comes up to the sea, never the sea down to the land. If at `offset` (the map's level, added to `grid`'s
    samples) any walkable, dry cell (`walk`) beside a water cell of the sea (`water`) has a sample under `sea + BANK`, the map's offset is
    changed: to 0.0 on a model map (Let's Go's shore then meets Let's Go's sea as made), and on FireRed's own ground (`firered`) by what lifts
    the lowest such sample to `sea + BANK`. Returns the new offset; `offset` itself where nothing is flooded."""
    low = None
    for (x, z) in walk:
        if not any((x + a, z + b) in water for a in (-1, 0, 1) for b in (-1, 0, 1) if a or b):
            continue
        for j in range(z * res, z * res + res):
            for i in range(x * res, x * res + res):
                if 0 <= j < len(grid) and 0 <= i < len(grid[0]):
                    v = grid[j][i] + offset
                    if v < sea + BANK and (low is None or v < low):
                        low = v
    if low is None:
        return offset
    return offset + (sea + BANK - low) if firered else 0.0


def river_bank_lift(name, rim_lifts):
    """BUG-18d92d0a (Route 24, Cerulean, Route 25, Route 4, Ruin Valley): the lift of a `river_*` water file: ONE value for the whole file, the mean of what
    the map's ground rose over the model's at the walkable cells on the river's rim (`rim_lifts`, tiles: FireRed's ground less the model's own there), so its sheet,
    its waves and everything else in the file move together and the sheet stays flat, up as well as down. The land of a plateau map rose (Route 24's bank by 8.92)
    and the river stayed at Let's Go's sea level 9.4 under its own bank and bed (`area_sea_lift` lets a water file only go down: right for a coast). None for a
    `sea_*` file or a river with no rim: it keeps `area_sea_lift`'s rule."""
    if not name.startswith('river_') or not rim_lifts:
        return None
    return sum(rim_lifts) / len(rim_lifts)


def without_seams(fm, level, res, drop=None, skip=()):
    """CE-3c, SF-9f (BUG-4952e9cf): the height map a model-ground map would have with no neighbour: its own ground at its level (`level`: S-1's
    offset added) through the map's own steps after the levelling (S-31's easing, S-2's ledges, CE-4's stairs), but none of WR-7's blend and
    border easing. The map's height map less this is what its seams did to its ground (`seam_fields`). `level` is not changed.
    `drop`: rule F's step (a function of the grid), run before the first easing as the map's own steps run it; `skip`: the cells no walk reaches."""
    quiet = lambda *_: None      # noqa: E731  (the map's own steps log once, for the height map the game draws)
    still = [row[:] for row in level]
    if drop is not None:
        drop(still)
    level_walkable(fm, still, res, log=quiet, skip=skip)
    ledge_ground(fm, still, res, quiet)
    level_walkable(fm, still, res, log=quiet, skip=skip)
    stairs_slope(fm, still, res, quiet)
    return still


def seam_fields(fm, seam, res):
    """CE-3c, SF-9f (BUG-4952e9cf): from `seam` (the height map's samples less `without_seams`': what WR-7's blend toward a neighbour and the
    easing that follows it did to the ground), two functions of a point (x, z) in tiles, or (None, None) where the seams did nothing.

    walk(x, z): the change of the walk at the point, read from the samples of the cells one walks on only: the bilinear blend of those of the
    four samples round the point that lie on a walkable cell, else the nearest such sample within one cell, else the change at the point. A
    bridge moves by it (`gf2glb.convert`'s bridge_band): its deck stays the walk one walks on, and its rails and posts move with the walk between
    them, not with the water beside (Route 12's boardwalk stood at the map's level, 1.3 to 1.9 over the walk of its last rows, eased down 2.4 to
    Route 13's walkway).
    low(x, z): the least change within one cell of the point (every sample), so a sea that goes down by it (area_sea_lift) never stands over
    the walk beside it; the caller takes the lesser of it and WR-7's blend at the point, which meets the neighbour's ground at the edge."""
    if not any(abs(v) > 0.0005 for row in seam for v in row):
        return None, None
    H, W = len(seam), len(seam[0])
    on = [[area_rules.walkable(fm, i // res, j // res) for i in range(W)] for j in range(H)]
    # the least change within one cell (res samples) of each sample: by rows, then by columns
    rows_min = [[min(row[max(0, i - res):i + res + 1]) for i in range(W)] for row in seam]
    low_grid = [[min(rows_min[jj][i] for jj in range(max(0, j - res), min(H, j + res + 1))) for i in range(W)] for j in range(H)]

    def walk(x, z):
        gx = min(max((x + 0.5) * res - 0.5, 0.0), W - 1.0)
        gz = min(max((z + 0.5) * res - 0.5, 0.0), H - 1.0)
        i0, j0 = min(int(gx), W - 2) if W > 1 else 0, min(int(gz), H - 2) if H > 1 else 0
        fx, fz = gx - i0, gz - j0
        total = weight = 0.0
        for dj, wz in ((0, 1.0 - fz), (1, fz)):
            for di, wx in ((0, 1.0 - fx), (1, fx)):
                j, i = min(j0 + dj, H - 1), min(i0 + di, W - 1)
                if on[j][i] and wz * wx > 0.0:
                    total += seam[j][i] * wz * wx
                    weight += wz * wx
        if weight > 1e-9:
            return total / weight
        best = None
        for j in range(max(0, int(gz) - res), min(H, int(gz) + res + 2)):
            for i in range(max(0, int(gx) - res), min(W, int(gx) + res + 2)):
                if on[j][i]:
                    d = (i - gx) ** 2 + (j - gz) ** 2
                    if best is None or d < best[0]:
                        best = (d, seam[j][i])
        return best[1] if best is not None else terrain.sample(res, seam, x, z)

    def low(x, z):
        return terrain.sample(res, low_grid, x, z)
    return walk, low


def sea_cells(cells, model_wet, down):
    """The cells an area's water file is cut to (`water_cut`): `cells`, always (SF-9h: the sea no longer goes down with its model, so no model's own
    water is left to flicker against a second sheet; a model's own sea is brought to the datum itself, `water_lift`)."""
    return set(cells)


def _wet_in_triangle(ax, az, bx, bz, cx, cz, d, wet):
    """Whether any cell (x, z) of `wet` has barycentric coordinates >= -1e-6 in the triangle (the test water_on and water_on_tiles made over every wet cell).
    Only the cells inside the box that holds the triangle grown by that margin can pass, so the whole-number cells of the box are asked of `wet` in place
    of every wet cell (the box is wide for a big surface: then every wet cell is asked, as before). The test itself is the old arithmetic, unchanged."""
    def hit(x, z):
        l1 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
        l2 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
        return l1 >= -1e-6 and l2 >= -1e-6 and 1 - l1 - l2 >= -1e-6
    # the corners of the triangle where every coordinate is -1e-6 (grown by it), in x and z; 1e-3 more as a margin over rounding
    gx, gz = (ax + bx + cx) / 3, (az + bz + cz) / 3
    grow = 1 + 3e-6
    xs = [gx + (p - gx) * grow for p in (ax, bx, cx)]
    zs = [gz + (p - gz) * grow for p in (az, bz, cz)]
    x0, x1, z0, z1 = math.floor(min(xs) - 1e-3), math.ceil(max(xs) + 1e-3), math.floor(min(zs) - 1e-3), math.ceil(max(zs) + 1e-3)
    if isinstance(wet, (set, frozenset)) and (x1 - x0 + 1) * (z1 - z0 + 1) < len(wet):
        for x in range(x0, x1 + 1):
            for z in range(z0, z1 + 1):
                if (x, z) in wet and hit(x, z):
                    return True
        return False
    for x, z in wet:
        if hit(x, z):
            return True
    return False


def water_on_tiles(tri, wet):
    """SF-9 as water_on judges it, for a triangle given by its three corners (x, z) in tiles."""
    mx, mz = sum(p[0] for p in tri) / 3, sum(p[1] for p in tri) / 3
    if area_rules.cell_of(mx, mz) in wet:
        return True
    (ax, az), (bx, bz), (cx, cz) = tri
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-9:
        return False
    return _wet_in_triangle(ax, az, bx, bz, cx, cz, d, wet)


def cached(fn):
    """A function of no arguments that runs once and gives the same answer after (the area's rest-of-models read, asked by more than one step)."""
    box = []

    def run():
        if not box:
            box.append(fn())
        return box[0]
    return run


def runs_of(cells, along):
    """The maximal runs of neighbouring cells in a line among `cells` (a set of (x, z)): `along` 0 = the same z, x after x; 1 = the same x. -> [[cell, ...]] ordered along the line."""
    out = []
    for c in sorted(cells, key=lambda c: (c[1], c[0]) if along == 0 else (c[0], c[1])):
        prev = (c[0] - 1, c[1]) if along == 0 else (c[0], c[1] - 1)
        if out and out[-1][-1] == prev:
            out[-1].append(c)
        else:
            out.append([c])
    return out


def give_low_things(fills, lows, wanted):
    """plain-blocks: of the fills of rock or fence cells that `wanted` names, each takes the LOW thing `lows` (area_rules.LowFills) picks for its cell: its source, scale and
    size replaced, `low` set. A cell no low thing fits is left as it was. -> the set of cells that took one.
    R15 (vermilion-quay-wedge, D-1313): a run of neighbouring cells in a line (three or more) takes a thing of the map's own ONCE across the whole run at its own size
    (`LowFills.pick_run`), on the run's middle cell; the other cells of the run draw nothing of their own and count as taken. Only what no run takes goes cell by cell."""
    todo = {tuple(f['cell']): f for f in fills if f['kind'] in ('rock', 'fence') and not f.get('low') and wanted(f)}
    took = set()

    def take(f, pick, covered):
        was = 'nosource' if f['source'] is None else 'placed'
        for k in ('stretch', 'mound', 'mound_fallback', 'shrunk', 'intrudes', 'dropped'):
            f.pop(k, None)
        f.update(pick)
        f['was'] = was
        took.add(tuple(f['cell']))
        for c in covered:
            if tuple(c) != tuple(f['cell']) and tuple(c) in todo:
                g = todo[tuple(c)]
                g['was'] = 'nosource' if g['source'] is None else 'placed'
                g['source'] = None
                g['low'] = True
                for k in ('stretch', 'mound', 'mound_fallback', 'shrunk', 'intrudes', 'dropped'):
                    g.pop(k, None)
                took.add(tuple(c))

    left = set(todo)

    def across(run):
        got = lows.pick_run(run, todo[run[0]]['kind']) if len(run) >= 3 else None
        if got is None:
            return
        window, pick = got
        take(todo[tuple(pick['cell'])], pick, window)
        left.difference_update(tuple(c) for c in window)
        i = run.index(window[0])
        across(run[:i])
        across(run[i + len(window):])

    for along in (0, 1):
        for run in runs_of(left, along):
            across(run)
    for c in sorted(left, key=lambda c: (c[1], c[0])):
        f = todo[c]
        pick = lows.pick(c[0], c[1], f['kind'])
        if pick is None and f['kind'] == 'fence' and area_rules.quay_edge(lows.fm, *c):
            pick = fence_beside(fills, c)
        if pick is not None:
            take(f, pick, ())
    return took


def fence_beside(fills, cell):
    """Rock on the jetty (R6): the fill of a quay's fence cell that no low fence fits: the fence drawn on the fence cell beside it, stood here too."""
    x, z = cell
    by = {tuple(g['cell']): g for g in fills if g['kind'] == 'fence' and g.get('source') and not g.get('low') and not g.get('dropped')}
    for n in ((x, z + 1), (x, z - 1), (x - 1, z), (x + 1, z)):
        if n in by:
            return dict({k: v for k, v in by[n].items() if k not in ('was', 'drawn')}, cell=[x, z], source=dict(by[n]['source']), low=True)
    return None


def fills_in_gate_openings(fill_tris, gate_openings):
    """CAVE-GATE-OPEN-1221: the cells of the fills that have a triangle in a cave gate's opening above its floor. `fill_tris`: [(cell, triangle)] as fill_triangles
    gives them, or the FillTriangles of fill_triangle_arrays; `gate_openings`: [(opening, floor)] (gate_opening.opening_of, the ground at the door cell)."""
    if isinstance(fill_tris, FillTriangles):
        T = fill_tris.tris
        mid = [((T[:, 0, i] + T[:, 1, i]) + T[:, 2, i]) / 3 for i in range(3)]      # the order of sum(v[i] for v in tri) / 3
        return {tuple(cell) for cell, x, y, z in zip(fill_tris.cells, *(m.tolist() for m in mid))
                if any(gate_opening.goes(op, fl, x, y, z) for op, fl in gate_openings)}
    return {tuple(cell) for cell, tri in fill_tris
            if any(gate_opening.goes(op, fl, sum(v[0] for v in tri) / 3, sum(v[1] for v in tri) / 3, sum(v[2] for v in tri) / 3) for op, fl in gate_openings)}


def fills_on_ways(fm, ground, ways, other_tris, fill_tris):
    """S-3, measured as drawn: the fills to drop so that none stands on a cell one walks on or covers a way in. A cell
    is covered when half or more of its samples hold geometry between HIGH and head height (any height above HIGH on a
    way in), counting the other scenes' things as they are drawn; of the fills that reach into it the one with the most
    samples goes first, until no cell is covered by a fill. Door cells (where a building stands) are not counted.
    `fill_tris`: [(cell, triangle)] of the fills' scene, each triangle with the cell of the fill that emitted it (`fill_triangles`): a
    fill owns the triangles it emitted, whichever cell they stand over. Returns the set of fill cells to drop."""
    SUB = world_fit.SUB
    half = SUB * SUB / 2
    doors = {tuple(wp['at']) for wp in fm.get('warps', [])}
    low, far = {}, {}
    def add(tri, who):
        cx, cz = sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3
        g = ground(cx, cz)
        for table, head in ((low, world_fit.WALK_TOP), (far, 1e9)):
            for sx, sz in world_fit.low_samples(tri, g, head):
                c = (sx // SUB, sz // SUB)
                if area_rules.walkable(fm, *c) and c not in doors and (table is low or c in ways):
                    table.setdefault(c, {}).setdefault((sx, sz), set()).add(who)
    many = getattr(ground, 'many', None)
    arrays = fill_tris if isinstance(fill_tris, FillTriangles) else None
    if many is not None and (other_tris or len(fill_tris)):
        # import clock 1.3.1: every triangle's ground is read in one go and the triangles are sampled together (world_fit.low_samples_split: the very points, in the very order, each
        # triangle's set is made by the same inserts as low_samples makes it), so the tables, and what the loop below picks from them, are the same
        import numpy as np
        if arrays is None:
            arrays = FillTriangles.of_list(fill_tris)
        who = [None] * len(other_tris) + arrays.cells
        T = np.concatenate([np.array(list(other_tris), dtype=float).reshape(-1, 3, 3), arrays.tris])
        g = many((T[:, 0, 0] + T[:, 1, 0] + T[:, 2, 0]) / 3, (T[:, 0, 2] + T[:, 1, 2] + T[:, 2, 2]) / 3)
        ys = T[:, :, 1] - g[:, None]
        top, bottom = ys.max(axis=1), ys.min(axis=1)
        keep = {}
        for table, head in ((low, world_fit.WALK_TOP), (far, 1e9)):
            pick = np.nonzero(~((top <= world_fit.HIGH) | (bottom >= head)))[0]
            for i, (sx, sz) in zip(pick.tolist(), world_fit.low_samples_split(T[pick], g[pick], head)):
                for s in set(zip(sx.tolist(), sz.tolist())):
                    c = (s[0] // SUB, s[1] // SUB)
                    ok = keep.get(c)
                    if ok is None:
                        ok = keep[c] = area_rules.walkable(fm, *c) and c not in doors
                    if ok and (table is low or c in ways):
                        table.setdefault(c, {}).setdefault(s, set()).add(who[i])
    else:
        for tri in other_tris:
            add(tri, None)
        for cell, tri in (arrays.as_list() if arrays is not None else fill_tris):
            add(tri, tuple(cell))
    dropped = set()
    while True:
        worst = None
        for table in (low, far):
            for c, ss in table.items():
                live = {k: {o for o in os_ if o not in dropped} for k, os_ in ss.items()}
                if len([1 for os_ in live.values() if os_]) < half:
                    continue
                by = {}
                for os_ in live.values():
                    for o in os_:
                        if o is not None:
                            by[o] = by.get(o, 0) + 1
                if by:
                    k = max(by, key=by.get)
                    if worst is None or by[k] > worst[1]:
                        worst = (k, by[k])
        if worst is None:
            return dropped
        dropped.add(worst[0])


def water_on(c, tx, tz, wet):
    """SF-9: whether a water surface (triangle `c` as gf2glb.convert gives it to a drop: middle, top, corners; model
    units) lies over a cell of `wet` (FireRed's water and the cells beside it): any wet cell's middle inside it.
    Judged by its middle, and by what it covers (a big surface has its middle off the pond): a pond of two big triangles has both off
    the pond."""
    if area_rules.cell_of(c[0] * SCALE + tx, c[1] * SCALE + tz) in wet:
        return True                     # a small piece is judged by its middle, as before
    if len(c) < 4:
        return False
    (ax, az), (bx, bz), (cx, cz) = [(p[0] * SCALE + tx, p[1] * SCALE + tz) for p in c[3]]
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-9:
        return False
    return _wet_in_triangle(ax, az, bx, bz, cx, cz, d, wet)


_THING_TRIS = {}


class FillTriangles:
    """The standing triangles of a map's fills, held as arrays (import clock 1.3.1: a place's triangles were built one Python tuple at a time, and again for the
    cave-gate step): `tris` (n, 3, 3) floats, `cells[i]` the cell (x, z) of the fill that emitted triangle i."""

    def __init__(self, cells, tris):
        self.cells, self.tris = cells, tris

    def __len__(self):
        return len(self.cells)

    def as_list(self):
        """[(cell, triangle)] as fill_triangles has always given them: a triangle is a list of (x, y, z) tuples."""
        return list(zip(self.cells, [[tuple(v) for v in tri] for tri in self.tris.tolist()]))

    @classmethod
    def of_list(cls, fill_tris):
        import numpy as np
        return cls([tuple(cell) for cell, _ in fill_tris], np.array([tri for _, tri in fill_tris], dtype=float).reshape(-1, 3, 3))


def fill_triangle_arrays(sources, cave):
    """The standing triangles of every fill as the merged scene would hold them: each thing's own file (read once in a run)
    at each place (x, y, z, scale) it is put at (glb_merge.merge moves it by that point, scaled about its origin). A FillTriangles: a place is the middle
    of its fill's cell. Each vertex is v * scale + place in doubles, the very number the per-vertex Python arithmetic gives."""
    import numpy as np
    cells, parts = [], []
    for tmp, places in sources:
        if tmp not in _THING_TRIS:
            _THING_TRIS[tmp] = np.array([t for _, m_, t in world_fit.glb_triangles(tmp, materials=True) if scenery_kinds.is_standing(m_, cave)], dtype=float).reshape(-1, 3, 3)
        base = _THING_TRIS[tmp]
        for x, y, z, k in places:
            kx, ky, kz = k if isinstance(k, (tuple, list)) else (k, k, k)
            parts.append(base * np.array((kx, ky, kz)) + np.array((x, y, z)))
            cells.extend([(round(x), round(z))] * len(base))
    return FillTriangles(cells, np.concatenate(parts) if parts else np.zeros((0, 3, 3)))


def fill_triangles(sources, cave):
    """[(the fill's cell (x, z), triangle)] of fill_triangle_arrays, a triangle a list of (x, y, z) tuples."""
    return fill_triangle_arrays(sources, cave).as_list()


def seam_distance(seam, x, z):
    """How far a point lies inside a model's seams (negative: beyond one), in tiles; None with no seam."""
    ds = []
    if 'left' in seam:
        ds.append(x - seam['left'])
    if 'right' in seam:
        ds.append(seam['right'] - x)
    if 'up' in seam:
        ds.append(z - seam['up'])
    if 'down' in seam:
        ds.append(seam['down'] - z)
    return min(ds) if ds else None


def join_heights(models, res, w, h, rows=3):
    """SF-3 with WR-7: one height grid for a map drawn by several models. Each sample is its own model's; a later
    model is raised by the mean difference to the earlier ones along its seam; within `rows` of a seam the two are
    blended. Sets each model's 'offset'. Returns the grid."""
    W, H = w * res, h * res
    pos = lambda i, j: ((i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5)
    for k, md in enumerate(models):
        md['offset'] = 0.0
        if k == 0:
            continue
        diffs = []
        if md.get('own_sea') and any(o.get('own_sea') for o in models[:k]):
            continue        # SF-9h: two models that draw the sea are not shifted against each other: the sea is one level
        for j in range(H):
            for i in range(W):
                x, z = pos(i, j)
                d = seam_distance(md['seam'], x, z)
                if d is not None and abs(d) < 0.5:
                    other = next((o for o in models[:k] if not area_rules.beyond(o['seam'], x, z)), models[0])
                    diffs.append(other['grid'][j][i] + other['offset'] - md['grid'][j][i])
        md['offset'] = sum(diffs) / len(diffs) if diffs else 0.0
    grid = [[0.0] * W for _ in range(H)]
    for j in range(H):
        for i in range(W):
            x, z = pos(i, j)
            own = next((md for md in models if not area_rules.beyond(md['seam'], x, z)), models[0])
            v = own['grid'][j][i] + own['offset']
            d = seam_distance(own['seam'], x, z)
            if d is not None and d < rows:
                # The model across the nearest seam, weighted down to a half at the seam.
                other = next((o for o in models if o is not own and o['seam']), None)
                if other is not None:
                    wt = 0.5 + 0.5 * max(d, 0.0) / rows
                    v = wt * v + (1 - wt) * (other['grid'][j][i] + other['offset'])
            grid[j][i] = round(v, 3)
    return grid


def seam_band(md, joined, res, rows=3):
    """route18-model-seam: how far a point of a model's ground piece within `rows` tiles of the model's seam (either side of it: a transition card reaches half a
    tile past) lies from the walked height there, as a function (x, z) of tile coordinates; None for a model with no seam. `joined` is `join_heights`' grid.
    join_heights blends only the WALKED height over the seam (and keeps two sea models' step, SF-9h), so the model's own ground stood 0.17 over and under what one
    walks on at Route 18's x 34.5 and a card of one model hung 0.36 over the other. The ground pieces in the band take the walked height, as the map border's
    band does (D-1016 b)."""
    seam = md.get('seam')
    if not seam:
        return None

    def delta(x, z):
        d = seam_distance(seam, x, z)
        if d is None or not -rows < d < rows:
            return 0.0
        return terrain.sample_lerp(res, joined, x, z) - (terrain.sample_lerp(res, md['grid'], x, z) + md.get('offset', 0.0))
    return delta


def ledge_trenches(fm, grid, res):
    """#755: the ledge cells where the ground dips and rises again before the jump edge. Along every line of samples toward the drop, from the
    upper cell's centre to the cell's jump edge, a low sample below the ground one stands on (the upper cell's centre, where FireRed stands
    the player) with ground above it again further on: a fall and a rise. Its depth is the smaller of the two. A depth of LIP_MIN_DROP or
    more is a trench: the game reads a fall that deep as a step (presentation.rs LIP_MIN_DROP, the least fall it draws a ledge's lip over), so
    the ground steps down and up again before the jump edge, a second ledge stood past the first (the 7ffee1a Cerulean import: 10 cells, 0.43
    to 0.51 deep). The kit's raised ledge of a town (D-740) rises from the ground one stands on with no fall before it, and is no trench.
    Returns [(x, z, depth)] (the deepest per cell, in tiles); none on a good import."""
    w = len(fm['tiles'][0])
    rows, cols = len(grid), len(grid[0])
    out = []
    for z, row in enumerate(fm['tiles']):
        for x, ch in enumerate(row):
            d = LEDGE_DROPS.get(fm['behaviors'][z * w + x]) if ch == 'L' else None
            if not d:
                continue
            a = (abs(d[1]), abs(d[0]))
            stand = terrain.sample(res, grid, x - d[0], z - d[1])
            lines = {}
            for j in range(max(0, int((z - 1.5) * res)), min(rows - 1, int((z + 1.5) * res)) + 1):
                for i in range(max(0, int((x - 1.5) * res)), min(cols - 1, int((x + 1.5) * res)) + 1):
                    px, pz = (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5
                    along = (px - x) * d[0] + (pz - z) * d[1]
                    u = (px - x) * a[0] + (pz - z) * a[1]
                    if abs(u) < 0.5 and -1.0 <= along <= 0.5:
                        lines.setdefault(round(u, 6), []).append((along, grid[j][i]))
            worst = 0.0
            for samples in lines.values():
                hs = [g for _, g in sorted(samples)]
                for k in range(len(hs) - 1):
                    worst = max(worst, min(stand - hs[k], max(hs[k + 1:]) - hs[k]))
            if worst >= LIP_MIN_DROP:
                out.append((x, z, round(worst, 3)))
    return out


def ledges_unstepped(fm, res, grid):
    """How many of FireRed's ledge cells the model's ground does not fall across (`ledge_stepped`: each in its own jump direction, across its
    whole jump), and how many ledge cells there are (R24 F1, every map)."""
    cells = ledge_cells(fm)
    return sum(1 for x, z, d in cells if not ledge_stepped(res, grid, x, z, d)), len(cells)


_BUILDINGS = {}
# The indoor map each paired drawn door's entry leads to, by door_key (set by import_map): two doors that lead to different places
# are two buildings, whatever their walls touch (a Cerulean house beside the Pokemon Center was one building with it, drawn on the
# house's door, and the Center's own door stood a cell off its warp).
_DOOR_MAPS = {}


def reset_map_state():
    """What one map's import keeps in this process for its own pass 1 to pass 2 (the doors' places and the buildings gathered from them) is the map's own:
    emptied when a map begins, so a map's buildings never depend on which maps this process made before it (R1; the doors a model's record held from an earlier
    map made a later map cut a building between doors that, alone, it left whole)."""
    _DOOR_MAPS.clear()
    _BUILDINGS.clear()
    _SLIDE_MEMO.update(fm=None, ground=None, memo={})


def reset_process_state(models, made, mid, out, stopped=False):
    """What a process keeps after one map is made, put back to what a run of the NEXT map alone would start with (D-951):
    the model records, the area caches, the doors and buildings, the fitted models, the decoded files, and
    the finished map's height data read again from the file it was written to (a lone run reads those files, never the object this process made).
    Run after every map made by import_map (the plan's maps and the Sevii islands), so the maps of one process never depend on one another,
    whatever FR3D_LETSGO_FIELD_PART_SIZE is."""
    reset_map_state()
    models.cache.clear()
    _AREA_THINGS.clear()
    _AREA_GROUND.clear()
    _THING_TRIS.clear()
    gf2glb._FITTED.clear()
    gf2glb.clear_caches()      # S-9's caches keep every picture, model and decoded mesh a run ever read (keyed by id(): never safe once a model is dropped), and _OWNERS every mesh with its crown owners
    if stopped:
        made.pop(mid, None)      # the map stopped before it wrote its height file; nothing of it is kept for the maps after it
    else:
        # import_map writes the height file before it returns: a missing file is a fault and stops here by its name
        with open(os.path.join(out, mid + '_height.json'), encoding='utf-8') as f:
            made[mid] = json.load(f)
    gc.collect()      # a map's big lists hold reference cycles: freed with the dropped models


DOOR_OFF = 0.1     # a placed door's middle may stand this far (cells) from its warp cell along the wall


def lower_pond_beds(grid, res, beds):
    """S-17: the ground under each pond's cells goes down to a bed half a unit under its level (the banks are faces)."""
    for pond in beds:
        for j in range(len(grid)):
            for i in range(len(grid[0])):
                if area_rules.cell_of((i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5) in pond['set']:
                    grid[j][i] = min(grid[j][i], round(pond['level'] - 0.5, 3))


def door_key(rec, door):
    return (id(rec), door['node'], round(door['centre'][0], 3), round(door['centre'][1], 3))


def instance_doors(models, mid, rec, log=print):
    """BUG-268a6413: the doors Let's Go sets for the buildings of a model that have no doorway node of their own, as doors an entry may pair
    with (world_fit.fit_moves `spare`): the zone's door instances (placement.gfpak, door_panels.instances) that no doorway frame of the model
    holds (door_panels.pair), each with its middle and box in cells as the model is read (`rec['root']`, SCALE), opening south (a door model
    is set unturned: door_panels.pair), no parts of its own (its building is the one whose parts its box touches: building_of), and
    `instance`, its place in the zone's list (door_panel_entry sets that instance as its panel), and `building_box`, the box of the building
    round it (world_fit.spare_takes: an entry it may take lies in that box and ahead of the door). A turned instance is never placed and is left
    out. Saffron's Fighting Dojo (town011_door03) and Vermilion's houses (town006_door01, 02) have such doors. On an error (the door pictures
    were not exported) a door step's one line, and none."""
    def read():
        insts = models.door_instances_of_model(rec['name'])
        if not insts:
            return []
        door_models = {n: models.door_model(mid, n) for n in sorted({i['model'] for i in insts})}
        centre = {n: dm['centre_x'] for n, dm in door_models.items()}
        depth = {n: (dm['bounds'][0][2], dm['bounds'][1][2]) for n, dm in door_models.items()}      # as door_panel_entry pairs them
        frames = [door_panels.frame_raw(d, (rec['root'][0], rec['root'][1], SCALE)) for d in rec['doors']]
        _, _, without = door_panels.pair(frames, insts, centre, depth)
        out = []
        for k in without:
            i = insts[k]
            if any(r != 0.0 for r in i['rot']):
                continue
            dm = models.door_model(mid, i['model'])
            (lx, _, lz), (hx, _, hz) = dm['bounds']
            x = rec['root'][0] + SCALE * i['x']
            z = rec['root'][1] + SCALE * i['z']
            box = (x + i['scale'][0] * dm['unit'] * lx, x + i['scale'][0] * dm['unit'] * hx, z + i['scale'][2] * dm['unit'] * lz, z + i['scale'][2] * dm['unit'] * hz)
            door = dict(centre=((box[0] + box[1]) / 2, (box[2] + box[3]) / 2), bbox=box, opening='down', found=False, node=i['model'],
                        kind=scenery_kinds.door_kind(i['model']), parts=[], instance=k)
            # the box of the building round it (building_of, read here before any entry is paired: not kept in its cache), which
            # world_fit.spare_takes judges an entry by
            keep = building_of(models, rec, door)
            _BUILDINGS.pop(door_key(rec, door), None)
            boxes = [p['bbox'] for p in models.boxes(rec) if p['key'] in keep]
            door['building_box'] = (min(b[0] for b in boxes), max(b[1] for b in boxes), min(b[2] for b in boxes), max(b[3] for b in boxes)) if boxes else None
            out.append(door)
        return out
    got, _ = door_step(mid, f"the doors Let's Go sets with no doorway of {rec['name']}", read, log)
    rec['instance_doors'] = got or []      # (building_of cuts a terrace between them)
    return got or []


def forget_buildings(rec):
    """Drops the buildings building_of keeps for a model's doors (after its joined nodes change)."""
    for k in [k for k, v in _BUILDINGS.items() if v[0] is rec]:
        del _BUILDINGS[k]


@step_clock.tally('split buildings')
def join_split_buildings(models, pairs, fits, log=print):
    """BUG-268a6413 (D-1125): a building the node rule splits off (building_of: a building node of its own) that fits at its entry at no scale
    stays with the building that carried it before the node rule. `pairs`: [(entry, model record, door)], every entry of the map with a door
    of its own. Each door Let's Go sets with no doorway of its own (instance_doors: no doorway frame, no parts, so before the node rule its
    parts were whichever building's they touched) whose building has a node and does not fit by itself (`fits(rec, door, entry)`: place_building
    with it alone) has that node joined (rec['joined']: no other building to building_of) when the building of another entry's door of the same
    model then holds every part of it under that node; else nothing changes. Saffron's Fighting Dojo (bldg_kakutou, door town011_door03 at
    (40, 12)): under its porch roof the cell in front of its door, (40, 13), is covered at every scale and fit D-595 allows, and a stand-in house
    stood in; it is drawn with the Gym again (doorway_01_gym, its building in 0.20.5), and the entry with it (no second copy, no stand-in).
    Returns {door_key of each joined door: the carrier's (entry, door)}."""
    out = {}
    for e, rec, d in pairs:
        if d.get('instance') is None:
            continue
        mine = building_of(models, rec, d)
        boxes = models.boxes(rec)
        nodes = {object_node(p) for p in boxes if p['key'] in mine} - {None}
        if not nodes or fits(rec, d, e):
            continue
        under = {p['key'] for p in boxes if p['key'] in mine and object_node(p) in nodes}
        before = set(rec.get('joined') or ())
        rec['joined'] = before | nodes
        forget_buildings(rec)
        carrier = next(((e2, d2) for e2, rec2, d2 in pairs if rec2 is rec and d2 is not d and under <= building_of(models, rec, d2)), None)
        if carrier is None:
            rec['joined'] = before
            forget_buildings(rec)
            log(f'entry {e["at"]} ({e["kind"]}): its building {sorted(nodes)} fits at no scale and no other door of {rec["name"]} carries it: as it is')
            continue
        log(f'entry {e["at"]} ({e["kind"]}): its building {sorted(nodes)} (door {d["node"]}) fits at no scale by itself: it stays with the building '
            f'of entry {carrier[0]["at"]} ({carrier[1]["node"]}), as before the node rule, and that building draws this entry (BUG-268a6413, D-1125)')
        out[door_key(rec, d)] = carrier
    return out


def building_area(models, rec, door):
    """The ground a drawn door's building covers, in square tiles (the box of its parts); inf for none."""
    parts = [p for p in models.boxes(rec) if p['key'] in building_of(models, rec, door)]
    if not parts:
        return float('inf')
    return ((max(p['bbox'][1] for p in parts) - min(p['bbox'][0] for p in parts)) *
            (max(p['bbox'][3] for p in parts) - min(p['bbox'][2] for p in parts)))


def building_node(part):
    """The node a part's building hangs under in the model: the first two names of its path when a third names the part itself
    ('town011_00_obj/bldg_kakutou/kakutou_roof' -> 'town011_00_obj/bldg_kakutou'); None for a part directly under the model's object node."""
    names = (part.get('path') or '').split('/')
    return '/'.join(names[:2]) if len(names) >= 3 else None


def mesh_of(part):
    """The mesh a part is one material of: its path without the last name. None for a part with no path."""
    path = part.get('path') or ''
    return path.rsplit('/', 1)[0] if '/' in path else None


def object_node(part):
    """The building a part belongs to by the model's names (building_of): its building node under the model's object node
    (town011_00_obj/<building>/...), None for a part of a model whose top node is the building itself (Bill's house, masaki_house_group/...;
    the Power Plant, road010_2_00_power_plant/...) and for a door that hangs under a door node of its own (Cerulean's gym: town004_00_obj/
    com_doorway03/doorway_01_gym): those name no building, and touching decides."""
    n = building_node(part)
    return n if n is not None and n.split('/')[0].lower().endswith('_obj') and not scenery_kinds.is_door_node(n) else None


def building_of(models, rec, door):
    """The parts that make a drawn door's building: its door's parts, then every building or door part whose box
    touches the ones gathered (a gap of a tenth of a cell at most), so one building stops where the next begins."""
    key = (id(rec), door['node'], round(door['centre'][0], 3), round(door['centre'][1], 3))
    if key in _BUILDINGS:
        return _BUILDINGS[key][1]
    parts = [p for p in models.boxes(rec) if p['kind'] in ('building', 'door')]
    seed = set(door.get('parts', []))
    x0, x1, z0, z1 = door['bbox']
    box = [x0 - 0.3, x1 + 0.3, z0 - 0.3, z1 + 0.3]
    # The model names its buildings: the parts of one building hang under one node of their own ('town011_00_obj/bldg_kakutou/kakutou_roof', _body,
    # _wall, _glass). A part under a building node that is not the door's own is another building, whatever its box touches (Saffron's dojo
    # stands against the gym).
    # BUG-268a6413: the names are those of the model's object node (object_node). A node of `rec['joined']` (join_split_buildings: a building
    # split off that fits at its entry at no scale) is no other building: it stays with the building it touches, as before the node rule.
    node_of = object_node
    joined = rec.get('joined') or ()
    touches = lambda p: p['bbox'][0] <= box[1] and p['bbox'][1] >= box[0] and p['bbox'][2] <= box[3] and p['bbox'][3] >= box[2]
    own_nodes = ({node_of(p) for p in parts if p['key'] in seed} - {None}) or ({node_of(p) for p in parts if touches(p)} - {None})
    other = lambda p: bool(own_nodes) and node_of(p) is not None and node_of(p) not in own_nodes and node_of(p) not in joined
    keep = {p['key'] for p in parts if p['key'] in seed or (not other(p) and p['bbox'][0] <= box[1] and p['bbox'][1] >= box[0] and
                                                             p['bbox'][2] <= box[3] and p['bbox'][3] >= box[2])}
    gap = 0.1
    grown = True
    while grown:
        grown = False
        boxes = [p['bbox'] for p in parts if p['key'] in keep]
        for p in parts:
            if p['key'] in keep or other(p):
                continue
            b = p['bbox']
            if any(b[0] <= o[1] + gap and b[1] >= o[0] - gap and b[2] <= o[3] + gap and b[3] >= o[2] - gap for o in boxes):
                keep.add(p['key'])
                grown = True
    # Buildings that touch are one set of parts: it is cut between doors that lead to different places (nearest door by the part's middle;
    # a door's own parts stay with it). Doors into the same place (the Pewter Museum's arch and side door) stay one building.
    mine = _DOOR_MAPS.get(door_key(rec, door))
    if mine is not None:
        rivals = [d2 for d2 in rec['doors'] if d2 is not door and _DOOR_MAPS.get(door_key(rec, d2)) not in (None, mine)
                  and (set(d2.get('parts', [])) & keep)]
        if rivals:
            ap = {p['key']: p for p in parts}
            centres = [door['centre']] + [d2['centre'] for d2 in rivals]
            owned = set(door.get('parts', []))
            others = set().union(*[set(d2.get('parts', [])) for d2 in rivals])
            def nearest(k):
                b = ap[k]['bbox']
                c = ((b[0] + b[1]) / 2, (b[2] + b[3]) / 2)
                return min(range(len(centres)), key=lambda i: math.hypot(c[0] - centres[i][0], c[1] - centres[i][1]))
            keep = {k for k in keep if k in owned or (k not in others and nearest(k) == 0)}
    # The doors Let's Go sets with no doorway of their own (instance_doors) are rivals too: they own no parts, so the cut above never saw them, and a terrace of houses
    # under one node (Saffron's area07_minka03: 2357 parts) was ONE building for every door in it. The first entry placed took it whole, and the doors of the others
    # 'stopped short' and got a generic stand-in. The terrace is cut between the doors that stand in it, each part to the nearest door's house.
    ap_ = None
    rivals_i = [d2 for d2 in (rec.get('instance_doors') or ()) if d2 is not door and d2['centre'] != door['centre']
                and any(p['key'] in keep and p['bbox'][0] - 0.3 <= d2['centre'][0] <= p['bbox'][1] + 0.3 and p['bbox'][2] - 0.3 <= d2['centre'][1] <= p['bbox'][3] + 0.3
                        for p in parts)]
    if rivals_i:
        ap_ = {p['key']: p for p in parts}
        centres_i = [door['centre']] + [d2['centre'] for d2 in rivals_i]

        def nearest_i(k):
            b = ap_[k]['bbox']
            c = ((b[0] + b[1]) / 2, (b[2] + b[3]) / 2)
            return min(range(len(centres_i)), key=lambda i: math.hypot(c[0] - centres_i[i][0], c[1] - centres_i[i][1]))
        owned_i = set(door.get('parts', []))
        keep = {k for k in keep if k in owned_i or nearest_i(k) == 0}
    if _OWN_MAP[0] is not None:
        # OB-1: the parts of any other kind under the building's own node (the Mansion's ivy, steps) belong to the building: they move, scale and go with it.
        # (only those that touch it, directly or through each other: Saffron's `area07_minka` is one node for every house of the town, and the 20 pieces of
        # the row at (19, 21) were in the keep of every house of it, so the second house placed was refused as `on a building already placed`)
        nodes = {node_of(p) for p in parts if p['key'] in keep} - {None}
        # BUG-c14b1eaf: leaves that are another material of the very mesh a kept part is (the vine on the Mansion's brick garden wall) hang on it: they go
        # where it goes, or they stay in the air where the wall was. A tree's own mesh is no wall's, so no tree is taken.
        meshes = {mesh_of(p) for p in parts if p['key'] in keep} - {None}
        near = [p for p in models.boxes(rec) if (p['kind'] in OWN_KINDS and node_of(p) in nodes) or (p['kind'] == 'tree' and mesh_of(p) in meshes)]
        boxes = [p['bbox'] for p in parts if p['key'] in keep]
        grown = True
        while grown and near:
            grown = False
            for p in list(near):
                b = p['bbox']
                if any(b[0] <= o[1] + OWN_TOUCH and b[1] >= o[0] - OWN_TOUCH and b[2] <= o[3] + OWN_TOUCH and b[3] >= o[2] - OWN_TOUCH for o in boxes):
                    keep.add(p['key'])
                    boxes.append(b)
                    near.remove(p)
                    grown = True
    _BUILDINGS[key] = (rec, keep)       # (the record is kept so its id stays its own)
    return keep


def standin_signs(parts, keep):
    """BUG-dd23d64c: the parts of a building's `keep` that are its big sign (CE-6: every triangle of the part of a building-sign material,
    scenery_kinds.is_building_sign; Cerulean's Bike Shop sign, town004_00_obj/house/bikeshop_kanban). The sign names the Let's Go building
    it hangs on; a stand-in stands in for another, FireRed's, so it is drawn without it (Route 16's house at (10, 5) carried the Bike Shop
    sign). Every other kind of sign is no building part (building_of takes the building and door kinds only)."""
    return {p['key'] for p in parts if p['key'] in keep and p['tris'] and all(scenery_kinds.is_building_sign(n) for n, _ in p['tris'])}


def building_parts(models, rec, door):
    """The parts of a drawn door's building (building_of) with their triangles, in the model's order: what place_building judges a candidate by
    and what the placed building's cells, ground and census read. Made from the parts WITHOUT the tree each crown hangs from (Models.aparts
    trees=False: the same parts but `tree`, which no building rule reads) and kept beside the building in _BUILDINGS, for the doors of the
    door's kind of a model read here, so a candidate's model is read once in a map's pass 2 and never searched for its trees. It was read
    again, with its trees, for every entry it was judged for (Saffron: 533 model reads for 57 models), and every read's forest meshes stayed in
    gf2glb's crown cache (_OWNERS) to the map's end: 4744 meshes, 12.25 GiB committed at the step's end, 1731 s of the map's 2124. A model read
    here only for this is let go again (Models.lighten), as place_building let it go."""
    key = door_key(rec, door)
    read_here = 'aparts' not in rec      # (a model of the map's own keeps its parts: they are these, with their trees)
    building_of(models, rec, door)
    if len(_BUILDINGS[key]) == 2:
        aparts = models.aparts(rec, trees=False)
        for d in [door] + ([d2 for d2 in rec.get('doors') or () if d2.get('kind') == door.get('kind')] if read_here else []):
            k = door_key(rec, d)
            if len(_BUILDINGS.get(k, ())) != 3:
                keep = building_of(models, rec, d)
                _BUILDINGS[k] = (rec, keep, [p for p in aparts if p['key'] in keep])
        if read_here:
            models.lighten(rec)
    return _BUILDINGS[key][2]

WALL_KINDS = (('bldg_pc_', 'pc'), ('bldg_shop_', 'shop'), ('bldg_gym_', 'gym'))     # a landmark's walls are drawn from its own materials


def walls_kind(door, parts):
    """The landmark kind the walls a door is set in are made for ('pc', 'shop', 'gym': their own materials, WALL_KINDS), None when they are no landmark's."""
    x0, x1, z0, z1 = door['bbox']
    seen = set(door.get('parts', []))
    for p in parts:
        b = p['bbox']
        if p['kind'] in ('building', 'door') and (p['key'] in seen or (b[0] <= x1 + 0.3 and b[1] >= x0 - 0.3 and b[2] <= z1 + 0.3 and b[3] >= z0 - 0.3)):
            for name, _ in p['tris']:
                for prefix, k in WALL_KINDS:
                    if (name or '').lower().startswith(prefix):
                        return k
    return None


def wall_kind(door, parts):
    """The kind of a drawn door: its node's name says (doorway_01_shop), and where the name says only 'house' (every door of Viridian's
    model is town002_00_doorway) the walls the door is set in say: a Mart's, a Center's or a Gym's own materials. Never a house for them,
    never a Mart or Center for a house: a stand-in is chosen by this kind (Bill's Sea Cottage was drawn as Viridian's Mart)."""
    kind = door['kind']
    if kind not in (None, 'house'):
        return kind
    return walls_kind(door, parts) or kind


# landmark-own-kind (BUG-b1b82934): the buildings Let's Go draws once that FireRed has a second time, by the room a way in leads to:
# Celadon's Game Corner building, and for the Trainer Tower (Let's Go has none) Lavender's tower. Each: (model, door node, the door's x, z).
LANDMARK_DOORS = (('game_corner', ('town007_00', 'doorway', 33.5, 21.1)), ('trainer_tower', ('town005_00', 'tower005_00_018', 18.8, 1.1)))


LANDMARK_ROOMS = ('game_corner', 'pokemon_tower', 'trainer_tower', 'museum', 'lab')      # ways in that are a landmark's own though their kind says 'house'


def landmarks_building(rec, door, parts):
    """Whether a drawn door is a landmark's: a Center's, Mart's or Gym's walls, a museum's or lab's node, or the Game Corner's or a Tower's building (LANDMARK_DOORS)."""
    if walls_kind(door, parts) or any(k in (door.get('node') or '') for k in ('museum', '_lab')):
        return True
    return any(rec['name'] == model and door['node'] == node and math.hypot(door['centre'][0] - x, door['centre'][1] - z) < 1.0 for _, (model, node, x, z) in LANDMARK_DOORS)


def house_bars(models, rec):
    """landmark-own-kind (BUG-b1b82934): world_fit.fit_moves' `bars`: a house's or a hut's way in never takes a landmark's door, in any town (Fuchsia's house at
    (28, 16) took the Mart's by distance, and the Mart at (11, 15) stood as the Day Care house)."""
    def bars(door, entry):
        if entry.get('kind') not in ('house', 'hut') or any(k in (entry.get('map') or '') for k in LANDMARK_ROOMS):
            return False
        return landmarks_building(rec, door, models.aparts(rec))
    return bars


def landmark_door(entry):
    """LANDMARK_DOORS' building for this way in, or None."""
    return next((v for k, v in LANDMARK_DOORS if k in (entry.get('map') or '')), None)


def landmark_share(block, entry, others):
    """The part (x0, x1, z0, z1) of a FireRed block that is this way in's: the columns nearer its door than any other way in on the block, over the rows that are
    full across them. None when there is none."""
    x = entry['cells'][0][0]
    ways = [o['cells'][0][0] for o in others if o is not entry and tuple(o['cells'][0]) in block]
    cols = sorted({c for c, _ in block if all(abs(c - x) < abs(c - o) for o in ways)})
    rows = sorted({r for _, r in block if all((c, r) in block for c in cols)})
    return (cols[0], cols[-1], rows[0], rows[-1]) if cols and rows else None


def landmark_copy(models, cands, entry, fm, ground, share):
    """landmark-own-kind (BUG-b1b82934, Two Island's Game Corner): the landmark's own building where no size of its own stands (a ten cell wide Game Corner on a
    five cell share): sized to the share as a doorless house is to its block. None when no candidate is of its kind or it does not stand."""
    own = next((c for c in cands if of_its_kind(c[0], c[1], entry)), None)
    return doorless_copy(models, own, dict(entry, doorless=share), fm, ground) if own and share else None


# sevii-own-houses (BUG-36d757b9): Let's Go's one-storey town houses, read from their files: (model, door node, the door's x, z, the roof picture's mean
# colour, width in cells). Pallet's are two storeys and are lent to no island; Cinnabar has no house (its house05 pictures are the Lab's and Mansion's walls).
ISLAND_HOUSES = (('town005_00', 'doorway_grp', 8.0, 9.9, (130, 98, 159), 5),       # Lavender: purple
                 ('town002_00', 'town002_00_doorway', 24.9, 16.3, (74, 106, 79), 5),       # Viridian: green
                 ('town003_00', 'doorway_01_minka01', 9.3, 29.9, (91, 124, 156), 5),       # Pewter: slate
                 ('town004_00', 'com_doorway', 12.8, 27.5, (112, 194, 226), 5),       # Cerulean: sky blue
                 ('town008_00', 'town008_00_doorway', 33.9, 32.8, (91, 108, 146), 5))       # Fuchsia: dark blue


def roof_colour(fm, block):
    """The mean colour (0..1) of FireRed's roof of the building on `block`: its cells but the lowest row (the wall); None when the table holds none."""
    low = max(z for _, z in block)
    w = len(fm['tiles'][0])
    proto = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    got = [tile_colour.metatile_rgb(proto, fm['tilesets'], fm['cells'][z * w + x] & 0x3ff) for x, z in sorted(block) if z < low]
    got = [c for c in got if c]
    return tuple(round(sum(c[i] for c in got) / len(got), 4) for i in range(3)) if got else None


def island_house_order(rgb, width, houses=ISLAND_HOUSES):
    """The houses, the one whose roof is nearest in colour to `rgb` first, then nearest in width."""
    return sorted(houses, key=lambda h: (sum((h[4][i] / 255 - rgb[i]) ** 2 for i in range(3)), abs(h[5] - width)))


ORANGE_HOUSE = 'town005_00'     # Lavender's: the one house FireRed's orange roof is tinted on (its roof is a material of its own, roof01_area08)
ROOF_PICTURES = ('roof01_01_area08.png', 'roof01_02_area08.png')


def orange_roof(rgb):
    """Whether FireRed's roof colour (0..1) is an orange one: warm and light (red over blue by 40 of 255 and at least 165)."""
    return rgb[0] >= 165 / 255 - 1e-3 and rgb[0] - rgb[2] >= 40 / 255 - 1e-3


def roof_tinted(rec, rgb, work):
    """sevii-own-houses: `rec` with a copy of its textures in which the roof's two pictures wear `rgb`, each tile as light or dark as it was. The
    house's other pictures and the pictures other houses read are untouched."""
    from PIL import Image
    want = [round(c * 255) for c in rgb]
    dst = os.path.join(work, 'tex_roof_%02x%02x%02x' % tuple(want), os.path.basename(rec['texdir']))
    if not os.path.isdir(dst):
        shutil.copytree(rec['texdir'], dst + '.tmp', dirs_exist_ok=True)
        found = [n for n in ROOF_PICTURES if os.path.exists(os.path.join(dst + '.tmp', n))]
        pictures = [Image.open(os.path.join(dst + '.tmp', n)).convert('RGBA') for n in found]
        greys = [p.convert('L') for p in pictures]
        total = sum(sum(i * n for i, n in enumerate(g.histogram())) for g in greys)
        mean = total / max(1, sum(g.width * g.height for g in greys))
        for n, p, g in zip(found, pictures, greys):
            out = Image.merge('RGB', [g.point(lambda v, c=c: min(255, round(c * v / max(1.0, mean)))) for c in want])
            out.putalpha(p.getchannel('A'))
            out.save(os.path.join(dst + '.tmp', n))
        glb_stage.again(os.replace, dst + '.tmp', dst)
    return dict(rec, texdir=dst)


def island_roof(entry, fm, maps):
    """FireRed's roof colour over the block of `entry`, or None."""
    block = block_fit.building_block(fm, entry, [entry], _block_tiles(maps))
    return roof_colour(fm, block) if block else None


def island_house_cands(models, entry, fm, maps, log, mid):
    """The town houses an island's house entry is judged with, one candidate each, nearest roof first; [] when its roof cannot be read."""
    block = block_fit.building_block(fm, entry, [e_ for e_ in (entry,)], _block_tiles(maps))
    rgb = roof_colour(fm, block) if block else None
    if not rgb:
        log(f'{mid}: entry {entry["at"]}: FireRed\'s roof has no colour in the table: the town house by the Kanto rules')
        return []
    width = max(x for x, _ in block) - min(x for x, _ in block) + 1
    table = {r['model']: r for rows in plan().values() for r in rows}
    out = []
    for model, node, x, z, _, _ in island_house_order(rgb, width):
        r = table[model]
        rec = models.stand_in(r['area'], model, (r['root'][0], r['root'][1], SCALE))
        out += [(rec, d) for d in rec['doors'] if d['node'] == node and math.hypot(d['centre'][0] - x, d['centre'][1] - z) < 1.0][:1]
    return out


def own_town_houses(md_list, entry):
    """BUG-b232e688: the house doors of the map's own models, owned by another way in or not, nearest first; [] for any other kind of entry (a Center, Mart, Gym
    or landmark keeps its own rules). Drawn as a copy, one of these goes before another town's house."""
    if entry['kind'] != 'house' or landmark_door(entry):
        return []
    got = [(md['rec'], d) for md in md_list for d in md['rec']['doors'] if d['kind'] == 'house']
    return sorted(got, key=lambda c: math.hypot(c[1]['centre'][0] - entry['at'][0], c[1]['centre'][1] - entry['at'][1]))


def own_town_fit(models, town, entry, share, fm, ground):
    """BUG-b232e688, rule B: the first of the town's own houses that stands sized to this way in's share of FireRed's block (doorless_copy's bounds: never larger,
    neither axis too narrow, never under half); None when there is no share or none stands."""
    if not share:
        return None
    found = None
    for p in (doorless_copy(models, c, dict(entry, doorless=share), fm, ground) for c in town):
        if p and not p.get('slice'):
            return p      # a house that takes the share whole, before any that loses a slice
        found = found or p
    return found


def narrower_house(models, md_list, entry, box, fm, ground):
    """A house of the town's own models sized onto `box` (tiles; rule B's bounds, doorless_copy), the narrowest first; None when none stands."""
    share = (int(box[0] + 0.5), int(box[1] - 0.5), int(box[2] + 0.5), int(box[3] - 0.5))
    town = [(md['rec'], d) for md in md_list for d in md['rec']['doors'] if d['kind'] == 'house']
    town.sort(key=lambda c: building_area(models, c[0], c[1]))
    pick = own_town_fit(models, town, entry, share, fm, ground)
    return None if pick and pick.get('slice') else pick      # (a house that would lose a slice is no narrower house: the one placed loses it, block_fit)


def convert_placed(pl, rec, dst, scene_convert):
    """The glb of a placement (the building at its fit, lifted and pinned), written to `dst`; a sliced one (`slice`) loses its slice."""
    sk = SCALE * pl['scale']
    ux, uz = (pl['src'][0] - rec['root'][0]) / SCALE, (pl['src'][1] - rec['root'][1]) / SCALE
    groot = (pl['dst'][0] - sk * ux, pl['dst'][1] - sk * uz, sk)
    skip = {(p['group'], p['first']) for p in rec['wparts']} - pl['keep']
    axis = pl.get('axis') or (1.0, 1.0)
    pin = {key: (0.0, 0.0, axis[0], axis[1], ux, uz) for key in pl['keep']} if axis != (1.0, 1.0) else None
    info = scene_convert(rec['tmp'], rec['texdir'], dst, root=groot, skip_parts=skip,
                         lift=lambda x, z, dy=pl['dy'], sk=sk: dy / sk, building=True, **({'shift': pin} if pin else {}))
    if pl.get('slice'):
        cut_to_block(dst, pl)
    return info


def keeps_its_own(entry, entries):
    """Whether a way in's building is its own, whatever its width: a named landmark (its kind may say 'house') or a building with more than one way in.
    No small house of the town takes its place."""
    named = LANDMARK_ROOMS + ('dept_store', 'silph', 'mansion', 'condo', 'hotel', 'dojo', 'power_plant', 'safari_zone_entrance')
    return landmark_door(entry) is not None or len(entries) > 1 or any(k in (entry.get('map') or '') for k in named)


def cut_to_block(path, pl):
    """A placement too big for its block at the least scale (`pl['slice']`, tiles along x and z; `pl['cut']` is D-1152's walked cells, another thing): a slice out of its middle each way, its front and the middle of its
    width left where they were."""
    keep = [] if pl.get('doorless') else [pl['dst']]      # (a doorless block's house has no door to keep)
    wide = block_fit.split(path, 0, pl['slice'][0], keep) if pl['slice'][0] > 0 else 0.0
    deep = block_fit.split(path, 2, pl['slice'][1], keep) if pl['slice'][1] > 0 else 0.0
    if wide or deep:
        block_fit.stretch(path, 1.0, 1.0, wide / 2, deep)


def of_its_kind(rec, door, entry):
    """Whether a building is of the entry's own kind (landmark-own-kind): the Game Corner's and the Tower's are LANDMARK_DOORS'; a Center, Mart or Gym is one
    whose walls are a Center's, Mart's or Gym's (Route 5's Day Care calls its door a shop's and stood as Fuchsia's Mart); any other entry takes its kind as before."""
    want = landmark_door(entry)
    if want:
        model, node, x, z = want
        return rec['name'] == model and door['node'] == node and math.hypot(door['centre'][0] - x, door['centre'][1] - z) < 1.0
    if entry['kind'] in ('pc', 'shop', 'gym'):
        return door.get('walls', door['kind']) == entry['kind']
    return True


def mislabelled(buildings):
    """The census: every placed building (a manifest's `buildings`, each with the kind of its entry and `wall` the kind of the door it is drawn
    from) whose entry is not a Mart or Center but whose model is one, or the other way round. [] when none."""
    heavy = ('pc', 'shop')
    return [b for b in buildings if b.get('wall') and ((b['kind'] in heavy) != (b['wall'] in heavy) or (b['wall'] in ('gym',) and b['kind'] != 'gym'))]


HEAVY = ('m', 'placed', 'wparts', 'aparts')     # the fields of a model record made from its vertices: most of a run's memory


class ModelRecord(dict):
    """A model record (Models.get). Models.lighten drops its HEAVY fields; asking for one then reads them again from the game's
    file, the same as the first read made them (the record itself, its doors and its file in the work folder stay)."""

    def __missing__(self, key):
        if key in ('tmp', 'texdir'):      # a record handed over with the door table (Models.stand_in): its file and pictures are made when first asked for
            self.models.realise(self)
            return dict.__getitem__(self, key)
        if key not in HEAVY:
            raise KeyError(key)
        if key == 'aparts':
            return self.models.aparts(self)
        self.models.load(self)
        return dict.__getitem__(self, key)


class Models:
    """Every model read in a run, loaded once: the model, its file in the work folder, its parts and doors. A model read only as
    a stand-in's door (candidates) is kept light: its doors and the boxes of its parts, its vertices read again only if it is drawn."""

    def __init__(self, romfs, work):
        self.field = os.path.join(romfs, 'bin', 'archive', 'field')
        self.work = work
        self.cache = {}
        self.romfs = romfs
        self._doors = None
        self._door_models = {}
        self._zones = None
        self.handed = None      # the door table this run's parent computed once (hand_over_doors) and read by this process: None when none was handed

    def door_zone(self, model_name):
        """The placement zone of an area model (door_panels.zone_of: the zone row that names the model's collision file, or for a part of a
        model, road012_3_00, its model's), read once; None when neither is named: such a model has no door, and the import log names it."""
        if self._zones is None:
            self._zones = door_panels.zone_models(self.romfs)
        zone = door_panels.zone_of(self._zones, model_name)
        if zone is None:
            print(f"door panels: the area model {model_name} is named by no zone row of placement.gfpak: it has no door", flush=True)
        return zone

    def door_instances(self, zone):
        """The door instances Let's Go's placement file sets in a zone (door_panels.instances), read once."""
        if self._doors is None:
            self._doors = door_panels.instances(self.romfs)
        if zone not in self._doors:
            raise door_panels.DoorPanelError('the zone %s of an area model is in no row of placement.gfpak' % zone)
        return self._doors[zone]

    def door_instances_of_model(self, model_name):
        """The door instances of an area model's zone; none for a model no zone row names."""
        zone = self.door_zone(model_name)
        return [] if zone is None else self.door_instances(zone)

    def door_model(self, mid, name):
        """A door model as a file of this map's own in the work folder (a map is made in a process of its own: no file is shared): the glb and
        where the model's middle stands from its origin."""
        if (mid, name) not in self._door_models:
            texdir = door_pictures_dir(self.work)
            self._door_models[(mid, name)] = door_panels.export_models(self.romfs, texdir, self.work, [name], prefix=mid + '_')[name]
        return self._door_models[(mid, name)]

    @step_clock.startup('texture export')
    def texdir(self, area):
        d = os.path.join(self.work, 'tex', area)
        if not os.path.isdir(d):
            # setup-speed: decoded once a run; each part takes a copy of its own (it writes derived pictures beside them)
            run = os.environ.get(AREA_THINGS_ENV)
            shared = os.path.join(run, 'tex', area) if run else None
            if shared and os.path.isdir(shared):
                try:
                    shutil.copytree(shared, d)
                    return d
                except OSError:      # (shutil.Error too) a file held or gone: decoded here, from nothing
                    shutil.rmtree(d, ignore_errors=True)
            for _, data in gfpak.read(os.path.join(self.field, area + '.gfpak')):
                if data[:4] == b'BNTX':
                    bntx.export(data, d)
            if shared and os.path.isdir(d):
                mine = '%s.%d' % (shared, os.getpid())
                try:
                    shutil.copytree(d, mine)
                    os.rename(mine, shared)      # whole or not at all
                except OSError:      # another part was first, disk full, a held file: not shared, nothing left
                    shutil.rmtree(mine, ignore_errors=True)
        return d

    @step_clock.tally('model get')
    def get(self, area, name, root, lane=None, log=print):
        """`lane` (R17): the FireRed map a lane map's model is fitted to (lane_fit): the model is loaded as always, then moved onto that map's
        rails and rows (in `load`, so a model read again after it was lightened is fitted the same), and every reader of its positions sees the moved ones."""
        key = (area, name, root, lane['id'] if lane else None)
        if key not in self.cache:
            rec = ModelRecord(area=area, name=name, root=root, lane_map=lane, lane_log=log, lane=None,
                              tmp=os.path.join(self.work, name + ('.lane-%s' % lane['id'] if lane else '') + '.gfbmdl'))
            rec.models = self
            mdl = self.load(rec)
            open(rec['tmp'], 'wb').write(mdl)
            rec.update(doors=world_fit.doors(rec['wparts']), texdir=self.texdir(area))
            self.cache[key] = rec
            self.door_kinds(rec)
        return self.cache[key]

    def door_kinds(self, rec):
        """A model whose doors are all called alike (Viridian's town002_00_doorway: Gym, Mart, Center and houses) is read by its walls."""
        parts = self.aparts(rec, trees=False) if rec['doors'] else None   # made once, without the trees a door does not read (candidates' start-up cost)
        for d in rec['doors']:
            d['walls'], d['kind'] = walls_kind(d, parts), wall_kind(d, parts)

    def doors_of(self, area, name, root):
        """What `get` then `lighten` leave of a model for a stand-in candidate, made without keeping the model, its file or its pictures:
        {'doors': the doors with their kinds, 'boxes': the boxes of its parts, None when it has no door}."""
        rec = ModelRecord(area=area, name=name, root=root, lane_map=None, lane_log=print, lane=None)
        rec.models = self
        self.load(rec)
        rec['doors'] = world_fit.doors(rec['wparts'])
        self.door_kinds(rec)
        return dict(doors=rec['doors'], boxes=self.boxes(rec) if rec['doors'] else None)

    def stand_in(self, area, name, root):
        """`get` for a model read only as a stand-in's door (candidates): when the door table was handed over, a record made from it, with
        no model read; its file and pictures, and its vertices, are made when something asks for them (what a drawn building needs)."""
        key = (area, name, root, None)
        if self.handed is None or key in self.cache:
            return self.get(area, name, root)
        if key[:3] not in self.handed:
            raise KeyError('the model %s/%s at %s is not in the door table handed over by this run' % (area, name, root))
        h = self.handed[key[:3]]
        rec = ModelRecord(area=area, name=name, root=root, lane_map=None, lane_log=print, lane=None, doors=h['doors'])
        rec.models = self
        if h['boxes'] is not None:
            rec['boxes'] = h['boxes']
        self.cache[key] = rec
        return rec

    def realise(self, rec):
        """The file in the work folder and the pictures of a record made by stand_in, as `get` makes them."""
        rec['tmp'] = os.path.join(self.work, rec['name'] + '.gfbmdl')
        open(rec['tmp'], 'wb').write(self.load(rec))
        rec['texdir'] = self.texdir(rec['area'])

    def load(self, rec):
        """Read a record's model from the game's file: its m, placed and wparts. Returns the model file's bytes."""
        files = gfpak.read(os.path.join(self.field, rec['area'], rec['name'] + '.gfpak'))
        mdl = max(files, key=lambda f: len(f[1]))[1]
        m = gfbmdl.load(mdl)
        if rec['lane_map']:
            # R17: a lane map's model is moved onto FireRed's rails and rows (lane_fit); gf2glb keeps the moved model for its file.
            lane_map, first = rec['lane_map'], rec['lane'] is None
            aparts = area_rules.model_parts(m, rec['root'], False, gf2glb.decode_vertices)
            moved, fit_info = lane_fit.fit(m, rec['root'], gf2glb.decode_vertices, lane_map, aparts, area_rules.walkable, rec['lane_log'] if first else (lambda *_: None))
            m = dict(m, meshes=[dict(mesh, _pos=moved[i]) if i in moved else mesh for i, mesh in enumerate(m['meshes'])])
            gf2glb._FITTED[rec['tmp']] = m
            rec['lane'] = fit_info
        gf2glb.prefetch_owners(m)      # its forest meshes searched by the helpers while this record is used (gf2glb.tree_ids asks for them)
        placed = world_fit.Placed(m, rec['root'], gf2glb.decode_positions)     # one copy of the placed vertices for wparts and aparts
        rec.update(m=m, placed=placed, wparts=world_fit.parts(m, rec['root'], gf2glb.decode_vertices, placed))
        return mdl

    def light(self, rec):
        """Whether a record holds none of its HEAVY fields (lightened)."""
        return not any(k in rec for k in HEAVY)

    def lighten(self, rec):
        """Drop a record's HEAVY fields (read again when asked for). The boxes of its parts are kept first when it has a door:
        building_of and building_area read only them, for every stand-in candidate."""
        if rec['doors']:
            self.boxes(rec)
        for k in HEAVY:
            rec.pop(k, None)

    def boxes(self, rec):
        """The key, kind, bbox and node path of each of the model's parts (aparts), in order. BUG-268a6413: the path is what building_of reads
        to tell one building's parts from the next one's (building_node); without it every part's node was None, the rule never held, and a
        door's building grew into whatever touched it: Saffron's Gym took the Fighting Dojo's walls, which stand on (38, 12), and town004_00's
        house took the Pokemon Center beside it wherever it stood in as a house (the dojo's own stand-in stood over the Gym)."""
        if 'boxes' not in rec:
            rec['boxes'] = [dict(key=p['key'], kind=p['kind'], bbox=p['bbox'], path=p.get('path')) for p in self.aparts(rec, trees=False)]
        return rec['boxes']

    def aparts(self, rec, trees=True):
        """The model's parts with their own triangles (area_rules.model_parts), at its root. With `trees` False (the readers that want only a part's key, kind,
        box and triangles: a door's kind, the boxes of a stand-in candidate, the buildings it is judged by) the parts are made without the tree each crown hangs from (gf2glb.tree_ids, the cost
        of every mesh of every model of the table) and are not kept: a model read only for its doors never pays for trees."""
        if not trees and 'aparts' not in rec:
            return area_rules.model_parts(rec['m'], rec['root'], False, gf2glb.decode_vertices, rec['placed'])
        if 'aparts' not in rec:
            rec['aparts'] = area_rules.model_parts(rec['m'], rec['root'], False, gf2glb.decode_vertices, rec['placed'],
                                                   tree_of=lambda m_, mesh, mi, n=rec.get('name', ''): gf2glb.tree_ids(m_, mesh, f'{n} mesh {mi}'))
        return rec['aparts']


def water_files(field, area):
    """The water files of an area folder (SF-9): the models whose name is of the water kind (sea_*, river_*)."""
    d = os.path.join(field, area)
    return sorted(f[:-6] for f in os.listdir(d) if f.endswith('.gfpak') and scenery_kinds.kind(f[:-6]) == 'water')


@step_clock.startup('candidates')
def candidates(models, row_models, entry, own=None, fm=None, owned=()):
    """SF-4 / SF-4a: the buildings that may stand on a FireRed entry, in order: the door paired with it (`own`), then
    the doors of the entry's kind in the map's own models (unpaired ones first), then in the same area's models, then
    in any model of the table; nearest first within each. [(model record, door)]."""
    # (#11: the Underground Path's hut is a small house of its own: a house's door, never a gate's.)
    kind = 'house' if entry['kind'] == 'hut' else entry['kind']
    wanted = lambda rec, d: d['kind'] == kind or bool(landmark_door(entry)) and of_its_kind(rec, d, entry)
    near = lambda c: sorted(c, key=lambda rd: math.hypot(rd[1]['centre'][0] - entry['at'][0], rd[1]['centre'][1] - entry['at'][1]))
    out = [(own[0], own[1], 'own')] if own else []
    out += near([(md['rec'], d) for md in row_models for d in md['fit']['unmatched_door_list'] if wanted(md['rec'], d)])
    # (A door another entry is paired with is that entry's building: no stand-in takes it, or the entry it belongs to is left with
    # "no second copy" and its building is drawn on the wrong door: Cerulean's second house door took the next house's building.)
    out += near([(md['rec'], d) for md in row_models for d in md['rec']['doors'] if wanted(md['rec'], d) and door_key(md['rec'], d) not in owned])
    areas = {md['area'] for md in row_models}
    mine = {md['row']['model'] for md in row_models}
    # (V-1: the models of the maps this piece adds are no stand-ins for an older map's entries: the maps made before keep their files.)
    here = {md['row']['map'] for md in row_models}
    # (S45: the same for the maps of stretches 4 and 5: they may borrow from every map made before them, none borrows from them or from its sisters.)
    gen = max(map_generation(m) for m in here)
    table = [r for rows in plan().values() for r in rows if r['model'] not in mine and (r['map'] in here or map_generation(r['map']) < gen or map_generation(r['map']) == 0
                                                                       or r['model'] == (landmark_door(entry) or ('',))[0])]      # (the one Game Corner or tower: whatever its generation)
    for same in (True, False):
        for r in table:
            if (r['area'] in areas) == same:
                ckey = (r['area'], r['model'], (r['root'][0], r['root'][1], SCALE))
                fresh = ckey not in models.cache
                rec = models.stand_in(*ckey)
                out += [(rec, d) for d in rec['doors'] if wanted(rec, d) and door_key(rec, d) not in owned]
                if fresh:
                    # (A model of the table read here only for its doors: its vertices are let go and read again if it is drawn. Every
                    # model of the table held whole was most of Route 23's 6.7 GiB.)
                    models.lighten(rec)
    seen, res = set(), []
    for c in out:
        rec, d = c[0], c[1]
        key = (rec['name'], d['node'], round(d['centre'][0], 2), round(d['centre'][1], 2))
        if key not in seen:
            seen.add(key)
            res.append(c)
    want = opening_wanted(fm, entry) if fm is not None else None
    if want:
        # S-20: a building stands on the far side of its entry from the ground one walks on: a door that opens towards that
        # ground first (a walk-through gate has one of each; the one facing away put the building over the path).
        res = res[:1 if own else 0] + sorted(res[1 if own else 0:], key=lambda c: c[1].get('opening') != want)
    # landmark-own-kind: the entry's own kind first, whichever town (within each, the order above: own map, own area, any).
    head = 1 if own else 0
    return res[:head] + sorted(res[head:], key=lambda c: not of_its_kind(c[0], c[1], entry))


def opening_wanted(fm, entry):
    """The side ('up', 'down', 'left', 'right') of an entry on which one walks up to it: where a cell beside its own cells
    is a cell one walks on; None when that is not one side only."""
    cells = {tuple(c) for c in entry['cells']}
    sides = {(0, -1): 'up', (0, 1): 'down', (-1, 0): 'left', (1, 0): 'right'}
    # safari-entrance-left (1.3.1): the cells of an entry in one row (or column) are walked up to from across it: ground that goes on beside the row's end
    # (the gap in the Safari Zone's south wall, (24, 30) beside (25..27, 30)) is no side to walk up from.
    xs, zs = {c[0] for c in cells}, {c[1] for c in cells}
    across = None if len(cells) < 2 else ((0, 1) if len(zs) == 1 else (1, 0) if len(xs) == 1 else None)     # the axis the cells do not run along
    found = {sides[(dx, dz)] for x, z in cells for dx, dz in sides if (x + dx, z + dz) not in cells and area_rules.walkable(fm, x + dx, z + dz)
             and (across is None or (abs(dx), abs(dz)) == across)}
    return next(iter(found)) if len(found) == 1 else None


def exit_cells(fm, entry):
    """SF-4d: the cells one comes out of an entry onto: each cell one walks on beside its cells (four ways), not one of them. Celadon Mansion's
    back door (30, 4): (30, 3), the cell the game sets one down on out of it, and (29, 4), (31, 4) beside it."""
    cells = {tuple(c) for c in entry['cells']}
    return sorted({(x + dx, z + dz) for x, z in cells for dx, dz in ((0, -1), (0, 1), (-1, 0), (1, 0))
                   if (x + dx, z + dz) not in cells and area_rules.walkable(fm, x + dx, z + dz)})


def _behaviour(fm, x, z):
    w = len(fm['tiles'][0])
    b = fm.get('behaviors') or []
    return b[int(z) * w + int(x)] if 0 <= int(x) < w and 0 <= int(z) < len(fm['tiles']) and b else 0


# pokefirered include/constants/metatile_behaviors.h:72-85, 89: MB_CAVE_DOOR 0x60 to MB_UP_LEFT_STAIR_WARP 0x6D (the arrows, the doors, ladders,
# escalators, the fall and plain warps), MB_UNION_ROOM_WARP 0x71.
WARP_BEHAVIOURS = frozenset(range(0x60, 0x6E)) | {0x71}


def usable_door(fm, entry):
    """SF-4f: whether one can go in by an entry. FireRed fires a warp only on a cell whose behaviour is a warp's (pokefirered
    src/field_control_avatar.c:856-860 TryStartWarpEventScript and :901-920 IsWarpMetatileBehavior; :825 TryArrowWarp, :987 TryDoorWarp):
    a warp on a cell with no such behaviour (Celadon Mansion's (29, 5) and (31, 5), Route 23's (9, 154), blocked cells of behaviour 0)
    is no way in."""
    return bool(entry.get('arrow')) or any(_behaviour(fm, x, z) in WARP_BEHAVIOURS for x, z in entry['cells'])


BACK = {'up': 'down', 'down': 'up', 'left': 'right', 'right': 'left'}


def way_out_side(fm, entry):
    """SF-4e: the side a stand-in's door opens to, the side one comes out of the entry on. An arrow warp says it: one walks in the way
    its arrow points (world_fit.ARROW_WARPS), so the door opens the other way (the Safari Zone's way out, (25, 30) and (26, 30) south
    arrows: up). Else the side most of the cells beside the entry's cells one walks on are on; None when no side has more than every
    other (no side is asked)."""
    arrows = {world_fit.ARROW_WARPS[b] for b in (_behaviour(fm, x, z) for x, z in entry['cells']) if b in world_fit.ARROW_WARPS}
    if entry.get('arrow'):
        arrows.add(entry['arrow'])
    if len(arrows) == 1:
        return BACK[arrows.pop()]
    cells = {tuple(c) for c in entry['cells']}
    count = {}
    for x, z in cells:
        for side, (dx, dz) in OUTWARD.items():
            if (x + dx, z + dz) not in cells and area_rules.walkable(fm, x + dx, z + dz):
                count[side] = count.get(side, 0) + 1
    top = max(count.values()) if count else 0
    best = [s for s, n in count.items() if n == top]
    return best[0] if len(best) == 1 else None


def door_front_cells(door, src, dst, k, kx=1.0, kz=1.0):
    """SF-4e: the cells in front of a placed door: the row of cells just outside its face, along the span of its box, placed as
    place_building places it (its face `src` on `dst`, scaled by k, and by kx, kz along each axis). A cell counts when the door spans a
    quarter of it or more."""
    ox, oz = OUTWARD[door['opening']]
    x0, x1, z0, z1 = door['bbox']
    if ox == 0:
        a, b = sorted((dst[0] + k * kx * (x0 - src[0]), dst[0] + k * kx * (x1 - src[0])))
        row = round(dst[1] + oz * 0.5)
        return {(c, row) for c in range(math.floor(a) - 1, math.ceil(b) + 2) if min(c + 0.5, b) - max(c - 0.5, a) >= 0.25}
    a, b = sorted((dst[1] + k * kz * (z0 - src[1]), dst[1] + k * kz * (z1 - src[1])))
    col = round(dst[0] + ox * 0.5)
    return {(col, c) for c in range(math.floor(a) - 1, math.ceil(b) + 2) if min(c + 0.5, b) - max(c - 0.5, a) >= 0.25}


def face_cells(fm, entry):
    """SF-4f: the cells a building stands on at an entry's door: for each cell of an arrow warp the cell its arrow points into (Celadon
    Mansion's (30, 4), a south arrow: (30, 5)), for any other way in the cell itself (a door in the building's front)."""
    out = []
    for x, z in entry['cells']:
        b = _behaviour(fm, x, z)
        step = world_fit.ARROW_WARP_STEP.get(b)
        out.append((int(x) + step[0], int(z) + step[1]) if step else (int(x), int(z)))
    return out


def reaches(fm, entry, cover):
    """SF-4f: whether a building whose footprint is `cover` (area_rules.covered_cells, tall) stands at an entry's door: it covers one of
    the entry's `face_cells`."""
    return any(c in cover for c in face_cells(fm, entry))


def one_building(fm, a, b):
    """SF-4c: whether two of FireRed's entries are doors of ONE building: they lead into the same map (one room, one building), neither is
    a cave's mouth (each mouth is an opening of its own in the rock: Rock Tunnel's two, Seafoam's two), and the cells FireRed blocks join
    them: a walk, four ways, from a cell of one to a cell of the other over cells FireRed blocks ('X') inside the box their cells span.
    pokefirered data/maps/CeladonCity/map.json:308-328: Celadon Mansion's back door is three warps into its 1F, (29, 5), (30, 4) and
    (31, 5); data/layouts/CeladonCity/map.bin: (30, 4) is a south arrow warp (metatile 0x31B) in the mansion's own north edge (0x318..0x31E,
    x 27..33, the mansion's own columns), joined to its front door (30, 11) by the mansion's blocked cells (30, 5..10)."""
    if a['map'] != b['map'] or 'cave' in (a['kind'], b['kind']):
        return False
    ca, cb = {tuple(c) for c in a['cells']}, {tuple(c) for c in b['cells']}
    both = ca | cb
    x0, x1 = min(c[0] for c in both), max(c[0] for c in both)
    z0, z1 = min(c[1] for c in both), max(c[1] for c in both)
    # BUG-70e70b97: two doors on one row span a box of that row alone, and a gatehouse with an open row between its end walls (Route 16's lower gate,
    # X....X) is never joined by it: the rows beside (one cell either side) are the building's walls above and below the open row. (Two doors on one
    # column are not widened: Route 16's two west doors, x 20, are two lanes, not one building; their test says so.)
    if z0 == z1:
        z0, z1 = z0 - 1, z1 + 1
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    seen, todo = set(ca), list(ca)
    while todo:
        x, z = todo.pop()
        for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
            if n in cb:
                return True
            if (n not in seen and x0 <= n[0] <= x1 and z0 <= n[1] <= z1 and 0 <= n[0] < w and 0 <= n[1] < h
                    and fm['tiles'][n[1]][n[0]] == 'X'):
                seen.add(n)
                todo.append(n)
    return False


def turned_away(fm, entry, door):
    """harbour-houses-no-door: whether the house placed for a way in shows it no door. Let's Go's houses open south and a ferry house's way out is north, so
    a house stood for one has its back to the way in (no house does since BUG-28d7231e: harbour_halls)."""
    side = way_out_side(fm, entry)
    return harbour_entry(fm, entry) and side is not None and door.get('opening') != side


def back_opening(fm, e):
    """BUG-2071c0c1 (the owner: Cerulean's burgled house has no hole in its back wall): the opening of an entry that SF-4c leaves to the building
    of another door (`door_host`: no building is placed for it). FireRed's back ways in are ARROW warps: the player walks onto the cell and the
    arrow walks him into the wall, so the building's wall stands on the cell's side the arrow points to. dict(at, cell, side, face): the entry's
    middle, its arrow cell, the side of it the arrow points to, and the middle of the wall's face there (world_fit.tile_face); None for an
    entry with no arrow cell (a front door has its own doorway)."""
    behaviours = fm.get('behaviors') or []
    w = len(fm['tiles'][0])
    arrow = [((x, z), world_fit.ARROW_WARPS[behaviours[z * w + x]]) for x, z in map(tuple, e['cells']) if behaviours and behaviours[z * w + x] in world_fit.ARROW_WARPS]
    if not arrow or len({side for _, side in arrow}) != 1:
        return None
    cell, side = arrow[0]
    # BUILDING-BACKS-1221 no. 5: a way in two arrows wide has ONE opening at the middle of the faces of all its arrow cells (the first cell alone put it off centre)
    faces = [world_fit.tile_face(c_, side) for c_, _ in arrow]
    face = (sum(f_[0] for f_ in faces) / len(faces), sum(f_[1] for f_ in faces) / len(faces))
    return dict(at=tuple(e['at']), cell=cell, cells=[c_ for c_, _ in arrow], side=side, face=face)


WAIT = 'wait'      # door_host: the host is an entry whose building is not placed yet

# The bound (round 4 of #1093, decided for the owner): no way in loses the building it has on next/0.17.0. Where SF-4e and SF-4f place
# none, the way in keeps what next/0.17.0 gave it (place_building base, or the building of another of its doors). SF-4d beats the bound:
# it never restores a stand-in whose walls stand round or over the cells one steps out onto (RED inside a building is the bug itself:
# Celadon Mansion's back door, BUG-487cc81a's Bill's house, whose mansion's own building stops a cell short of it; the Safari Zone
# centre's way out, a row of houses).


def door_host(fm, e, own, entries, own_tiles, drawn, placed=None):
    """SF-4c: the entry whose building draws entry `e`, another door of the same FireRed building (`one_building`), as (host entry, model
    name, door node); None when `e` gets a building of its own. `own`: e's own (model record, door), or None; `own_tiles`: {tile: (model
    record, door)} of the entries with a door of their own; `drawn`: (entry, model name, door node, a stand-in, its footprint) of every
    entry a building was placed for, in order.
    - `e` with no door of its own: an entry with a door of its own that is a door of its building, else an entry already drawn that is.
    - `e` with a door of its own (`placed`: what place_building gave it), when that is not its own building fitting clean (a stand-in, or its
      own at D-617's best pinned fit): an entry already drawn by a stand-in that is a door of its building. Let's Go's own buildings that fit
      stay, one FireRed building drawn as two of them (Route 16's gate, upper and lower). pokefirered data/maps/Route23/map.json:150-163:
      the gate at the foot of Route 23 is (8, 153), a south arrow warp, and (9, 154), a blocked cell, both into ROUTE22_NORTH_ENTRANCE: the
      second had a gate of its own beside the first's stand-in, or its own gate at its best pinned fit over (9, 153), the way out.
    A host that stops short of the door draws it all the same: the block step fits the host's building to FireRed's block and opens it (block_fit.py, D-1366)."""
    if own is None:
        for h in entries:
            if h is not e and tuple(h['at']) in own_tiles and one_building(fm, h, e):
                return (h, own_tiles[tuple(h['at'])][0]['name'], own_tiles[tuple(h['at'])][1]['node'])
        return next(((h, m, n) for h, m, n, _, _ in drawn if one_building(fm, h, e)), None)
    if placed is None or (placed['rec'] is own[0] and placed['door'] is own[1] and not placed['cells']):
        return None
    return next(((h, m, n) for h, m, n, standin, _ in drawn if standin and one_building(fm, h, e)), None)


def landmark(entry):
    """A building that must be itself (a gym, a Pokemon Center, a Mart, the museum, the lab): it keeps its own model."""
    return entry['kind'] in ('gym', 'pc', 'shop', 'museum') or 'lab' in (entry['map'] or '')      # (a house with no door leads into no room)


def beyond_door(part, door, slack=0.05):
    """Whether a part lies wholly outside the wall its door is set in, on the side the door opens to (the door's own box ends where the wall does)."""
    x0, x1, z0, z1 = part['bbox']
    dx0, dx1, dz0, dz1 = door['bbox']
    return {'down': z0 >= dz1 - slack, 'up': z1 <= dz0 + slack, 'right': x0 >= dx1 - slack, 'left': x1 <= dx0 + slack}.get(door['opening'], False)


BODY_SLIDE_MAX = 0.5      # low-pieces-left: a building slides back for RED's body box by at most this (the table: 0.04 to 0.24 deep)
SLIDE_STEP, SLIDE_MAX = 0.25, 2.0      # OB-4 (ii): a building slides back along its door's axis in quarter cells, at most two cells (SF-14's FIT_SHIFTS)


def slide_back(parts, keep, src, dst, k, ground, fm, free, door, walked_only=True, exits=(), body=False, kx=1.0, kz=1.0, slide_max=None, front_only=True, reach=None, taken=()):
    """OB-4 (ii) (OWN-BUILDINGS-1221): a building whose only cells left on a cell one walks on are covered by parts that lie wholly in front of its door
    (`beyond_door`: Bill's Sea Cottage's deck, 1.5 to 1.8 cells before the door) slides back along the door's axis, away from the entry, by the least
    quarter cells (at most SLIDE_MAX) that leave none, none of the way out's cells (`exits`) under it and, OB-5, no water cell. Returns (dst', dy, cells
    moved by) or None. `parts`: the kept parts (as placed_cells reads them); the door stays as the model has it, so the door stands that far behind its warp.
    `body` (low-pieces-left): the cells to clear are those whose body box the building reaches into (area_rules.placed_box_cells: eaves, a gate's wall 0.04 to 0.24 over
    a cell's edge), whatever part of it does; the slide is the same.
    `front_only=False` (GATE-SLIDE-1221, the entry's own building whose walls, not a deck, stand on the way out: Route 12's gate): any parts may be the ones on a
    walked cell, and the slide must keep the building AT its entry (`reach(cover)`: it still covers the entry's face cell, so the door is not slid off its
    warp) and off the cells of the buildings already placed (`taken`); the least slide that does all of this, as above."""
    kept = [p for p in parts if p['key'] in keep]
    low = min((v[1] for p in kept for _, tri in p['tris'] for v in tri), default=0.0)      # (every judgement on the whole building's lowest point, as porch_off's)
    cells_of = (lambda d_: area_rules.placed_box_cells(kept, src, d_, k, ground, fm, free, low=low, kx=kx, kz=kz, walked_only=walked_only)) if body else \
        (lambda d_: area_rules.placed_cells(kept, src, d_, k, ground, fm, free, low=low, walked_only=walked_only))
    cells, _ = cells_of(dst)
    if not cells:
        return None
    if not body:
        front = [p for p in kept if beyond_door(p, door)]
        covered = set(area_rules.placed_cells(front, src, dst, k, ground, fm, free, low=low, walked_only=walked_only)[0]) if front else set()
        if front_only and not set(cells) <= covered:
            return None      # something else than the parts in front of the door is on a cell one walks on: no slide mends it
    if door.get('opening') not in OUTWARD:
        return None      # a door with no way out to slide along (a record without an opening) is not slid
    ox, oz = OUTWARD[door['opening']]
    steps = int(round((SLIDE_MAX if slide_max is None else slide_max) / SLIDE_STEP))
    for n in range(1, steps + 1):
        s_ = n * SLIDE_STEP
        dst_s = (dst[0] - ox * s_, dst[1] - oz * s_)
        cells_s, dy_s = cells_of(dst_s)
        if not cells_s and not set(exits) & set(area_rules.covered_cells(kept, src, dst_s, k, ground, kx=kx, kz=kz, fm=fm)) and not on_water(kept, src, dst_s, k, ground, fm, kx, kz):
            if not front_only:
                cover_s = set(area_rules.covered_cells(kept, src, dst_s, k, ground, kx=kx, kz=kz, tall=True, fm=fm))
                if (reach is not None and not reach(cover_s)) or cover_s & set(map(tuple, taken)):
                    continue
            return dst_s, dy_s, s_
    return None


def on_water(parts, src, dst, k, ground, fm, kx=1.0, kz=1.0):
    """OB-5: whether any of a placed building stands on a water cell of the map (`W`)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    return any(0 <= c[0] < w and 0 <= c[1] < h and fm['tiles'][c[1]][c[0]] == 'W' for c in area_rules.covered_cells(parts, src, dst, k, ground, kx=kx, kz=kz))


def second_copy(models, cands, entry, fm, ground, taken=(), pinned=False):
    """GATE-SLIDE-1221: a door of a building that another entry's copy of it stands at, and that copy stops short of this entry (Route 12's gate: one model gate,
    two doors, FireRed's two warps six cells apart): the model's own building drawn once more from this door, when its own door's candidate (`cands[0]`) is
    placed clean by place_building (no cell one walks on under it, slid back where its walls stood on them), still stands at this entry (`reaches`) and covers
    no cell of `taken`, the buildings placed. Else None: the stand-in of today."""
    if not cands or cands[0][2:3] != ('own',):
        return None
    quiet = lambda *a_, **k_: None
    pl = place_building(models, cands[:1], entry, fm, ground, quiet, pinned=pinned, taken=taken)
    if pl is None or pl['rec'] is not cands[0][0] or pl['door'] is not cands[0][1] or pl['cells'] or pl.get('cut') or pl.get('slice'):
        return None
    parts = [p for p in building_parts(models, pl['rec'], pl['door']) if p['key'] in pl['keep']]
    kx, kz = pl.get('axis') or (1.0, 1.0)
    cover = set(area_rules.covered_cells(parts, pl['src'], pl['dst'], pl['scale'], ground, kx=kx, kz=kz, tall=True, fm=fm))
    if not reaches(fm, entry, cover) or cover & set(map(tuple, taken)):
        return None
    return pl


def harbour_entry(fm, entry):
    """Whether a way in is into a Sevii ferry harbour's room (the warp at its cell leads to `*_harbor`)."""
    return any(tuple(w['at']) == tuple(entry['at']) and w['map'].endswith('_harbor') for w in fm.get('warps', ()))


def harbour_hall_block(fm, entry):
    """harbour-doors (BUG-28d7231e): the cells of FireRed's harbour hall below a way in, (x0, x1, z0, z1, porch): five wide about the way in's column, from the first row
    blocked (or off the map) across all five, three rows at most. `porch`: the row between is the narrow one the way in leads through (One, Two Island, Navel Rock).
    A hall whose rows lie past the map's last row is whole all the same."""
    x, z = (int(v) for v in entry['cells'][0])
    tiles = fm['tiles']
    wide = lambda row: row >= len(tiles) or all(0 <= c < len(tiles[row]) and tiles[row][c] == 'X' for c in range(x - 2, x + 3))
    z0 = z + 1 if wide(z + 1) else z + 2
    z1 = z0
    while z1 - z0 < 2 and wide(z1 + 1):
        z1 += 1
    return x - 2, x + 2, z0, z1, z0 > z + 1


def harbour_hall_piece(out, deep, porch):
    """The hall made by rule, five cells wide and `deep` rows, about its own middle, facing south: a grey-blue wall with blue lines and a red mark, a dark doorway in
    its north face (in the porch's, a three wide row further north, when `porch`), an orange striped roof, and red steel frames over the water at both sides. Its
    materials are `hall_*` and `roof_*`: the game's fade thins them between the camera and RED (cutaway.rs made_roof)."""
    import import_letsgo_rooms as rooms
    rgb = lambda r, g, b: (r / 255.0, g / 255.0, b / 255.0, 1.0)
    south, north = deep / 2.0, -deep / 2.0
    face = north - (1.0 if porch else 0.0)
    high, door, tall = 2.0, 0.5, 1.7
    wall = [((-2.5, -0.3, north + 0.4), (2.5, high, south))]
    dark = [((-door, 0.0, face + 0.35), (door, tall, face + 0.4))]
    half = 1.5 if porch else 2.5
    front = face + 0.4 if not porch else north + 0.4
    wall += [((-half, -0.3, face), (-door, high, front)), ((door, -0.3, face), (half, high, front)), ((-door, tall, face), (door, high, front))]
    if porch:      # the hall's own north face beside the porch
        wall += [((-2.5, -0.3, north), (-1.5, high, north + 0.4)), ((1.5, -0.3, north), (2.5, high, north + 0.4))]
    lines = [((x0, y, south), (x1, y + 0.1, south + 0.04)) for y in (0.6, 0.85) for x0, x1 in ((-2.4, -0.5), (0.5, 2.4))]
    mark = [((-0.4 + 0.1 * k, 1.05 - 0.12 * k, south), (0.4 - 0.1 * k, 1.17 - 0.12 * k, south + 0.05)) for k in range(4)]
    stripes = lambda odd, x0, x1, z0, z1: [((x0 + k * 0.25, high, z0), (x0 + (k + 1) * 0.25, high + 0.3, z1)) for k in range(int(round((x1 - x0) / 0.25))) if k % 2 == odd]
    roof_a, roof_b = stripes(0, -2.5, 2.5, north, south), stripes(1, -2.5, 2.5, north, south)
    if porch:
        roof_a += stripes(0, -1.5, 1.5, face, north)
        roof_b += stripes(1, -1.5, 1.5, face, north)
    edge = [((-2.5, high - 0.12, south), (2.5, high + 0.2, south + 0.1))]
    steel, base = [], []
    for side in (-1, 1):
        for zc in (north + 0.9, south + 0.5):
            for px in (side * 2.65, side * 3.35):
                for pz in (zc - 0.4, zc + 0.4):
                    steel.append(((px - 0.07, -0.6, pz - 0.07), (px + 0.07, 1.6, pz + 0.07)))
            for y in (0.7, 1.5):
                for pz in (zc - 0.4, zc + 0.4):
                    steel.append(((min(side * 2.5, side * 3.4), y, pz - 0.05), (max(side * 2.5, side * 3.4), y + 0.1, pz + 0.05)))
            base.append(((min(side * 2.55, side * 3.45), -0.6, zc - 0.5), (max(side * 2.55, side * 3.45), -0.2, zc + 0.5)))
    return rooms._made_parts(out, [('hall_wall', rgb(172, 189, 205), wall), ('hall_dark', rgb(24, 24, 36), dark), ('hall_line', rgb(72, 130, 200), lines),
                                   ('hall_mark', rgb(210, 70, 60), mark), ('roof_orange', rgb(224, 104, 90), roof_a), ('roof_light', rgb(240, 160, 112), roof_b),
                                   ('roof_edge', rgb(176, 32, 48), edge), ('hall_steel', rgb(200, 60, 50), steel), ('hall_base', rgb(172, 189, 205), base)], tops_out=True)


def harbour_halls(out, mid, fm, entries, ground_y):
    """One made hall a harbour way in of `entries`, at the walking height before it, and the cells it stands on (no fill's, no made house's)."""
    scenes, cells = [], set()
    for n, e in enumerate(e_ for e_ in entries if harbour_entry(fm, e_)):
        x0, x1, z0, z1, porch = harbour_hall_block(fm, e)
        x, z = (int(v) for v in e['cells'][0])
        raw, dst = os.path.join(out, '%s_harbour_hall_%d_raw.glb' % (mid, n)), os.path.join(out, '%s_harbour_hall_%d.glb' % (mid, n))
        harbour_hall_piece(raw, z1 - z0 + 1, porch)
        wrap_glb(raw, dst, (float(x), float(ground_y(x, z)), (z0 + z1) / 2.0), 0.0, name='harbour_hall')
        os.remove(raw)
        scenes.append(dict(path='letsgo/%s' % os.path.basename(dst), source="made by rule: FireRed's harbour hall below (%d, %d)" % (x, z),
                           sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest()))
        rows = range(z + 1, z1 + 1)
        cells |= {(c, r) for c in range(x0, x1 + 1) for r in rows if 0 <= r < len(fm['tiles']) and 0 <= c < len(fm['tiles'][r]) and fm['tiles'][r][c] == 'X'}
    return scenes, cells


NARROWEST_AXIS = 0.6      # a doorless block's house: no axis under this share of the other (a squeezed house is worse than a small one)


def doorless_copy(models, src_door, entry, fm, ground):
    """doorless-fit (1.3.2): the town's house (`src_door`, (model record, door)) where the plain copy does not fit its doorless block (`entry['doorless']`), as
    follows: made the size of the block's cells, each axis on its own, never larger than it is, neither axis under NARROWEST_AXIS of the other
    (the narrower takes the smaller house, not a stretched one); the middle of its box on the block's middle from side to side and its front on the block's front
    row (the street, south); smaller by tenths while it stands on a cell one walks on. None when none stands, or its door does not face south."""
    rec, d = src_door[0], src_door[1]
    x0, x1, z0, z1 = entry['doorless']
    if d.get('opening') != 'down':
        return None
    keep = building_of(models, rec, d)
    parts = building_parts(models, rec, d)
    vs = [v for p in parts if p['key'] in keep for n, tri in p['tris'] if scenery_kinds.kind(n) != 'walk' for v in tri]
    if not vs:
        return None
    src = world_fit.door_face(d)
    (lx, hx), (lz, hz) = ((min(v[i] for v in vs), max(v[i] for v in vs)) for i in (0, 2))
    kx = min(1.0, (x1 - x0 + 1) / max(hx - lx, 1e-6))
    kz = min(1.0, (z1 - z0 + 1) / max(hz - lz, 1e-6))
    kx, kz = min(kx, kz / NARROWEST_AXIS), min(kz, kx / NARROWEST_AXIS)
    least = block_fit.SCALE_MIN

    def at(ax, az):      # (cell x spans x - 0.5 .. x + 0.5; a hair inside, so that a wall on the block's own edge is not read as standing on the next cell)
        return ((x0 + x1) / 2 - ax * ((lx + hx) / 2 - src[0]), z1 + 0.49 - az * (hz - src[1]))
    if min(kx, kz) < least:      # no house is squeezed under it: it keeps that size and takes its block by a slice out of its middle (`slice`, convert_placed)
        ax, az = max(kx, least), max(kz, least)
        cut = (max(0.0, (hx - lx) * ax - (x1 - x0 + 1)), max(0.0, (hz - lz) * az - (z1 - z0 + 1)))
        dst = at(ax, az)
        dy = area_rules.placed_cells([p for p in parts if p['key'] in keep], src, dst, 1.0, ground, fm, entry['cells'], kx=ax, kz=az, walked_only=True)[1]
        return dict(rec=rec, door=d, keep=keep, scale=1.0, dy=dy, src=src, dst=dst, cells=[], shrunk=True, axis=(ax, az), slice=cut, doorless=True)
    for shrink in (1.0, 0.9, 0.8, 0.7):
        ax, az = max(kx * shrink, least), max(kz * shrink, least)
        dst = at(ax, az)
        cells, dy = area_rules.placed_cells([p for p in parts if p['key'] in keep], src, dst, 1.0, ground, fm, entry['cells'], kx=ax, kz=az, walked_only=True)
        if not cells:
            return dict(rec=rec, door=d, keep=keep, scale=1.0, dy=dy, src=src, dst=dst, cells=[], shrunk=True, axis=(ax, az))
    return None


def block_mate(fm, entry, entries, own_doors, ours):
    """A house entry no door of the map pairs with, on the block of one that a door does (Saffron's rows): that one's building, else None. It places no building of
    its own: the block step fits the block's house over it and opens it."""
    at = tuple(entry['at'])
    if entry['kind'] not in ('house', 'hut') or entry.get('arrow') or at in own_doors:
        return None
    block = block_fit.building_block(fm, entry, entries, ours)
    return next((o for o in entries if o is not entry and tuple(o['at']) in own_doors and {tuple(c) for c in o['cells']} & block), None)


PORCH_FOOT = 0.5      # tiles over the building's floor: a porch, a step or a rail stands on the floor
PORCH_HIGH = 1.25     # tiles over the floor: and reaches no higher than this


def may_be_porch(part, floor):
    """mart-roof-floats (BUG-3e281cee): whether a part of a building can be a porch or a step at all: it stands on the floor, is low, and is no wall.
    A roof's eave ring, a canopy or a wall is never one: taken off whole, it leaves a level of the building with nothing drawn (Viridian's Mart: its
    roof's three lower rings, over one walked cell at one side, went all round, and the roof floated over the walls)."""
    ys = [v[1] for _, tri in part['tris'] for v in tri]
    return bool(ys) and min(ys) - floor <= PORCH_FOOT and max(ys) - floor <= PORCH_HIGH and not all('wall' in (n or '').lower() for n, _ in part['tris'])


def porch_off(parts, keep, src, dst, k, ground, fm, free, door, walked_only=True):
    """The parts of a placed building (a porch, steps) that stand over a cell one walks on, each judged alone, taken off `keep`, and with them the
    rest of any material whose parts all stand outside the door's wall (a porch is made of one material, some of its parts cover a cell only with
    the others). The walls and the door's own parts stay."""
    low = min(v[1] for p in parts for _, tri in p['tris'] for v in tri)
    off = set()
    for p in parts:
        if p['kind'] == 'building' and may_be_porch(p, low):
            cells, _ = area_rules.placed_cells([p], src, dst, k, ground, fm, free, low=low, walked_only=walked_only)
            if cells:
                off.add(p['key'])
    first = lambda p: sorted({n for n, _ in p['tris']})[0] if p['tris'] else None
    for m in {first(p) for p in parts if p['key'] in off}:
        group = [p for p in parts if p['kind'] == 'building' and first(p) == m and may_be_porch(p, low)]
        if group and all(beyond_door(p, door) for p in group):
            off |= {p['key'] for p in group}
    return set(keep) - off


CUT_MAX_CELLS = 2      # D-1152: a building the cut by pieces may take: at most this many cells it still covers


def cut_cells_ok(cells, door_cells, cover, fm):
    """BUG-268a6413 (D-1152, narrowing D-595/D-614, replacing D-1141): whether the cells `cells` that a door-placed own building still covers at its best
    pinned fit (`cover`: every cell it covers) may be cut by pieces (`scene_ground.cut_over_cells`) instead of the building becoming a stand-in: one or two
    of them, none a door cell or the cell in front of a door (`door_cells`), each an edge cell, with a walkable cell beside it that the building does not
    cover (a notch at the footprint's edge, never a tunnel into the building). Returns True or False."""
    cells = {tuple(c) for c in cells}
    if not cells or len(cells) > CUT_MAX_CELLS or cells & set(door_cells):
        return False
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    for x, z in cells:
        if not any(0 <= x + dx < w and 0 <= z + dz < h and area_rules.walkable(fm, x + dx, z + dz) and (x + dx, z + dz) not in cover and (x + dx, z + dz) not in cells
                   for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))):
            return False
    return True


def fence_off(parts, keep, src, dst, k, ground, fm, free, walked_only=True):
    """SF-5a for fences: a part of a placed building with fence in it that stands on a cell one walks on is dropped
    (the part, not the cell)."""
    out = set(keep)
    low = None
    for p in parts:
        if any(scenery_kinds.kind(n) == 'fence' for n, _ in p['tris']):
            if low is None:      # setup-speed: read only for a building that has a fence
                low = min(v[1] for q in parts for _, tri in q['tris'] for v in tri)
            with area_rules.first_only():
                cells, _ = area_rules.placed_cells([p], src, dst, k, ground, fm, free, low=low, walked_only=walked_only)
            if cells:
                out.discard(p['key'])
    return out


OUTWARD = {'up': (0, -1), 'down': (0, 1), 'left': (-1, 0), 'right': (1, 0)}   # the way a door of each opening faces, in model (x, z)


def alcove_depth(fm, cells, opening):
    """R1: how many rows deep FireRed's own front stands behind the face of an entry: from the entry's row inwards (away from the way its door faces),
    a row is an alcove while the cells on both sides of the entry's cells in it are walkable (Route 2's gates: two door cells with a walkable cell each
    side); 0 for a door in its building's front (a house: walls beside it). The alcove stands in front of FireRed's building: the cells one row in from
    the entry's cells are that building (inside the map, not walkable). A door facing the other way faces away from FireRed's building at this entry
    and stands in no alcove: 0 (12-08 census: Route 16's west gate, a door facing right, walked 19 rows of open route and was placed 19 cells off)."""
    if opening not in OUTWARD or not cells:
        return 0
    ox, oz = OUTWARD[opening]
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    if not all(0 <= x - ox < w and 0 <= z - oz < h and not area_rules.walkable(fm, x - ox, z - oz) for x, z in cells):
        return 0
    px, pz = abs(oz), abs(ox)            # along the front
    first = min(cells, key=lambda c: c[0] * px + c[1] * pz)
    last = max(cells, key=lambda c: c[0] * px + c[1] * pz)
    depth = 0
    while area_rules.walkable(fm, first[0] - px - ox * depth, first[1] - pz - oz * depth) and \
            area_rules.walkable(fm, last[0] + px - ox * depth, last[1] + pz - oz * depth):
        depth += 1
    return depth


def door_recess(parts, src, door):
    """R1 (receipts 12-06 #7): how far the WALLS of a building stand in front of its door's slab, along the way the door faces (model units): the door
    is set back in them (Route 2's gates: the door is half a cell behind the front of the wings). A porch or steps that lie wholly outside the door's
    wall (`beyond_door`), and any part that hangs above the building's floor (a canopy), are no wall. 0 for a door that is the front of its building."""
    if door['opening'] not in OUTWARD:      # a door that faces no way has no front to recess from
        return 0.0
    ox, oz = OUTWARD[door['opening']]
    low = min(v[1] for p in parts for _, tri in p['tris'] for v in tri)
    # the walls are the parts that stand on the building's floor (their lowest vertex is the building's lowest): a canopy, an eave or a lamp over the door hangs above it
    walls = [p for p in parts if not beyond_door(p, door, 0.0) and min(v[1] for _, tri in p['tris'] for v in tri) == low]
    if not walls:
        return 0.0
    if oz:
        far = min(p['bbox'][2] for p in walls) if oz < 0 else max(p['bbox'][3] for p in walls)
        return max(0.0, (far - src[1]) * oz)
    far = min(p['bbox'][0] for p in walls) if ox < 0 else max(p['bbox'][1] for p in walls)
    return max(0.0, (far - src[0]) * ox)


def blocked_missing(cover, blocked, box):
    """Cells FireRed blocks inside `box` ((x0, z0, x1, z1), both ends included) that `cover` leaves bare."""
    x0, z0, x1, z1 = box
    return sum(1 for c in blocked if x0 <= c[0] <= x1 and z0 <= c[1] <= z1 and tuple(c) not in cover)


def choose_by_cover(fits, blocked):
    """Door candidates that fit an entry (no cell one walks on under their walls): the one whose cover leaves the fewest of FireRed's blocked
    cells bare, within the box round every fitting cover; the order of the candidates is only the last tie-break, so the pick is the same
    whichever order a run met them in. `fits` is [(order, cover (set of cells), item)]; `blocked` the cells FireRed blocks. Returns the item."""
    cells = [c for _, cover, _ in fits for c in cover]
    if not cells:
        return min(fits, key=lambda f: f[0])[2]
    box = (min(c[0] for c in cells), min(c[1] for c in cells), max(c[0] for c in cells), max(c[1] for c in cells))
    return min(fits, key=lambda f: (blocked_missing(f[1], blocked, box), f[0]))[2]


def bound_building(models, cands, entry, fm, ground, log=print, pinned=False):
    """The bound's building at a way in (round 4 of #1093: no way in loses the building it had there): next/0.17.0's, found by next/0.17.0's own
    rule and lift (`place_building` base, r15: R-15 lifts a building by the ground under every foundation vertex). R-15a (BUG-85342e11): it
    takes R-15a's lift where the same building fits the bound's measure there too (Victory Road 1F's cave mouth); where it does not, it keeps
    R-15's, marked `r15`, so no way in loses its building or gets another one (the cave mouths of Cerulean Cave 1F (33, 22) and Seafoam
    Islands 1F (6, 22) and (32, 22): at R-15a's lower lift their walls stood on cells one walks on, and they were not drawn at all)."""
    old = place_building(models, cands, entry, fm, ground, log, pinned=pinned, base=True, r15=True)
    if old is None:
        return None
    new = place_building(models, cands, entry, fm, ground, lambda *a, **k: None, pinned=pinned, base=True)
    if new is not None and new['rec'] is old['rec'] and new['door'] is old['door'] and set(new['keep']) == set(old['keep']) \
            and new['scale'] == old['scale'] and new.get('axis') == old.get('axis'):
        return new
    old['r15'] = True      # (kept at R-15's lift wherever it is measured again: SF-4d's check, its footprint and cover)
    return old


_SLIDE_MEMO = dict(fm=None, ground=None, memo={})      # place_building's body-box measure, once per placement in a map


_BLOCK_TILES = {}


def _block_tiles(maps):
    """block_fit.building_metatiles, read once for the maps of a run."""
    key = id(maps)
    if key not in _BLOCK_TILES:
        _BLOCK_TILES[key] = block_fit.building_metatiles(maps)
    return _BLOCK_TILES[key]


def fitted_jobs(meet_jobs, cut_jobs, refitted):
    """The ground's jobs and the cuts by pieces after the block step: a fitted building's placement is carried by the fit's stretch (the ground meets it where it
    stands now), and it is not cut over the cells it covered where it stood before (it lies on its block)."""
    moved = {tuple(e['at']): h['stretch'] for h in refitted if h.get('stretch') for e in h['entries']}
    done = {os.path.basename(h['path']) for h in refitted if h.get('stretch')}
    out = []
    for pl, rec, e, d in meet_jobs:
        k = moved.get(tuple(e['at']))
        if k:
            ax, az = pl.get('axis') or (1.0, 1.0)
            pl = dict(pl, axis=(ax * k[0], az * k[1]), dst=(pl['dst'][0] * k[0] + k[2], pl['dst'][1] * k[1] + k[3]))
        out.append((pl, rec, e, d))
    return out, [j for j in cut_jobs if os.path.basename(j[1]) not in done]


def fitted_panels(jobs, leaves, floor):
    """The door panel jobs after the block step (rule d): a fitted building's own doorway keeps its leaf, set at the entry's face; an entry on it with none takes
    the town's house door there. `leaves`: {entry at: (the fit's stretch, the face, (pl, rec, door) of the building, the entry)}."""
    out = [j for j in jobs if tuple(j[2]['at']) not in leaves]
    own = {tuple(j[2]['at']): j for j in jobs if tuple(j[2]['at']) in leaves}
    for at, (stretch_, face, (pl, rec, _), entry) in leaves.items():
        j = own.get(at)
        if j is not None and not j[3]['node'].startswith(world_fit.MADE_FRONT):
            out.append((block_fit.leaf_place(j[0], j[3], stretch_, face), *j[1:]))
        else:
            moved, door = block_fit.town_leaf(pl, face, floor(*face))
            out.append((moved, rec, entry, door))
    return out


def block_houses(entries, glb_of, pl_of, covers, parts_of, turned=lambda e, door: False):
    """The placed buildings as block_fit takes them: one a file, with every entry it stands for (its own, and those drawn by it: the cell stands under its
    cover) and the model's own doorways as they are placed. A cave's mouth is no building of a block."""
    houses, by_at = {}, {}
    for e in entries:
        at = tuple(e['at'])
        if e['kind'] == 'cave' or at not in glb_of:
            continue
        pl, rec, d = pl_of[at]
        kx, kz = pl.get('axis') or (1.0, 1.0)
        k = pl['scale']
        # a doorway of its own: the one it was placed by, when that is drawn and faces the way in (not a blank front, not a donor's door left out)
        drawn = not d.get('node', '').startswith(world_fit.MADE_FRONT) and {tuple(k_) for k_ in d.get('parts') or ()} <= set(pl['keep']) and not turned(e, d)
        doors = ([tuple(pl['dst'])] if drawn else []) + [(pl['dst'][0] + (p['centre'][0] - pl['src'][0]) * k * kx, pl['dst'][1] + (p['centre'][1] - pl['src'][1]) * k * kz)
                                      for p in parts_of(rec, d) if p['kind'] == 'door' and p['key'] in pl['keep'] and not turned(e, d)]
        by_at[at] = houses[glb_of[at]] = dict(path=glb_of[at], entries=[e], doors=doors)
    for e in entries:
        at = tuple(e['at'])
        if e['kind'] == 'cave' or at in glb_of:
            continue
        # its own cells, and for an arrow warp the cells the arrow points into (SF-4f: the walked cell stands before the building)
        sx, sz = e.get('step') or (0, 0)
        face_cells = [(c[0] + k * sx, c[1] + k * sz) for c in e['cells'] for k in (0, 1)]
        host = next((h for a, h in by_at.items() if any(c in covers.get(a, ()) for c in face_cells)), None)
        if host is not None:
            host['entries'].append(e)
    return list(houses.values())


def place_building(models, cands, entry, fm, ground, log=print, pinned=False, taken=(), base=False, r15=False, force=None):
    """`_place_building`'s placement, slid back where the building reaches into the space RED's body takes over a cell he walks on (low-pieces-left, 1.3.1)."""
    pl = _place_building(models, cands, entry, fm, ground, log, pinned=pinned, taken=taken, base=base, r15=r15, force=force)
    if pl is None or base or not fm or not pl.get('keep') or 'rec' not in pl or 'door' not in pl or pl['door'].get('opening') not in OUTWARD or pl.get('cells'):
        return pl      # (a building that keeps cells under its walls is placed at the entry as it is)
    kx, kz = pl.get('axis', (1.0, 1.0))
    # import clock 1.3.1 (Saffron's buildings step 433 s -> 1152 s): an entry's building is placed again and again (the bound's two, the single, each option, the join) and every call
    # measured the same placed building against the body box over all its triangles. One measure per placement in a map (the memo is the map's: a new map or ground resets it).
    if _SLIDE_MEMO['fm'] is not fm or _SLIDE_MEMO['ground'] is not ground:
        _SLIDE_MEMO.update(fm=fm, ground=ground, memo={})
    key = (pl['rec'].get('name'), pl['door'].get('node'), tuple(sorted(pl['keep'])), tuple(pl['src']), tuple(pl['dst']), pl['scale'], kx, kz, tuple(entry['at']),
           tuple(map(tuple, entry['cells'])), bool(r15))
    if key in _SLIDE_MEMO['memo']:
        slid = _SLIDE_MEMO['memo'][key]
    else:
        parts = [p for p in building_parts(models, pl['rec'], pl['door']) if p['key'] in pl['keep']]
        slid = slide_back(parts, pl['keep'], pl['src'], pl['dst'], pl['scale'], ground, fm, entry['cells'], pl['door'], walked_only=not r15,
                          exits=set(exit_cells(fm, entry)), body=True, kx=kx, kz=kz, slide_max=min(SLIDE_MAX, BODY_SLIDE_MAX))
        _SLIDE_MEMO['memo'][key] = slid
    if slid is None:
        return pl
    log(f'entry {entry["at"]} ({entry["kind"]}): building of {pl["rec"]["name"]} {pl["door"]["node"]} reached into the space RED\'s body takes: slid back {slid[2]} cell(s) along its door (low-pieces-left)')
    return dict(pl, dst=slid[0], dy=slid[1])


def _place_building(models, cands, entry, fm, ground, log=print, pinned=False, taken=(), base=False, r15=False, force=None):
    """SF-4a, SF-4b: the first candidate that, its door on the entry and one scale within a quarter, keeps its walls
    off every cell one walks on; if none can, None: the stand-in (never scaled down below a quarter). A landmark
    (`landmark`) that has its own building keeps it, at the scale that fits. Fence parts on a cell one walks on are
    dropped (SF-5a). Returns dict(rec, door, keep, scale, dy, src, dst, cells, shrunk) or None.

    `pinned` (D-595, maps batch 1): when no uniform scale clears every cell one walks on, the building is also scaled down along ONE axis by up to
    15% about its door face (the door and its face never move: area_rules.pinned_axes), and a building that still covers such a cell is NOT kept:
    None, the kind's stand-in for that building alone (never cut). The cells of a door or warp are never counted. Each outcome is logged.

    SF-4d: a stand-in (any candidate but the entry's own building) never stands over or round a cell one comes out of the entry onto
    (`exit_cells`): those cells count as under its walls when its walls close round them (area_rules.walled_in), and a placement that keeps
    one is no fit and never D-617's building kept at its best (BUG-487cc81a: out of Celadon Mansion's back door one stood inside a Bill's
    house stand-in at (30, 3), and the import listed no cell under its walls).

    SF-4e: a stand-in puts nothing over a cell one walks on: every triangle above a quarter tile counts, roofs, decks and high walls too
    (area_rules.placed_cells tall), and so do the cells of `taken` (the footprints of the buildings already placed on the map). Its door opens
    to the side one comes out of the entry on (`way_out_side`), never away from it (the Safari Zone's gatehouse stand-in opened south onto
    its way out and stood north of it, over six rows one walks on and the Pokemon Center's front). A stand-in that covers any cell is never
    D-617's building kept at its best: when no candidate fits, None. Roofs and eaves above head height may overhang the stand-in's own way
    out and the cells in front of its door (`door_front_cells`; owner, round 4 of #1093): there only what stands at walking height counts.
    The entry's own building at its best fit (S-23, D-617, a landmark's) is never kept with walls on a cell of its way out (Route 6's and
    Route 23's gates stood over the cells in front of their doors).

    `force` (BUG-70e70b97, G3 of the mirror join): (scale, (kx, kz)): judge only that fit, uniform for (1.0, 1.0), else pinned; a result that covers a cell
    or is cut by pieces is no fit (the caller reads `cells` and `cut`).

    `base`: the rule of next/0.17.0, for the bound (`import_map`, round 4 of #1093: no way in loses the building it had there): none of
    SF-4d and SF-4e, and D-617 keeps any candidate at its best pinned fit. `r15`: every measure by R-15's lift, the ground under every
    foundation vertex, as next/0.17.0 had it (`bound_building`); else R-15a's (`area_rules.sill_dy`)."""
    ground = ground.frozen() if hasattr(ground, 'frozen') else ground      # the grid is only read in here: held as an array, so a placement is judged in arrays (area_rules._placed_samples)
    own = bool(cands) and cands[0][2:3] == ('own',)
    entry0_cells = [tuple(c) for c in entry['cells']]
    entry0, exits = entry, None      # SF-4d: the entry's way out (exit_cells), read when a stand-in is first judged
    side = way_out_side(fm, entry) if fm and not base else None      # SF-4e
    way_out = set() if base or not fm else set(exit_cells(fm, entry))      # the own building's best fit keeps none of these under its walls
    turned = {}      # SF-4e: the stand-in doors not tried, by the way they open
    if landmark(entry) and own:
        cands = cands[:1]
    def order():
        yield from cands[:1]
        if own and not landmark(entry):
            # S-4: where its own building does not fit, a smaller building of the kind first (smallest footprint first).
            yield from sorted(cands[1:], key=lambda c: building_area(models, c[0], c[1]))
        else:
            yield from cands[1:]
    best, pin_best = None, None
    fits = []      # [(order, cover, placement)]: every candidate that fits; the pick is `choose_by_cover`'s, not the first
    alcoves = {}      # R1: FireRed's alcove depth in front of this entry, per way a door faces (the entry's own cells, before any are added below)
    if pinned:
        free_doors = {(i % len(fm['tiles'][0]), i // len(fm['tiles'][0])) for i, b_ in enumerate(fm.get('behaviors') or []) if b_ in area_rules.DOOR_BEHAVIOURS}
        entry = dict(entry, cells=list(entry['cells']) + sorted(free_doors))
    def fitted_by(item, order_i, k_axes=(1.0, 1.0)):
        parts_f = [p for p in building_parts(models, item['rec'], item['door']) if p['key'] in item['keep']]
        return (order_i, set(area_rules.covered_cells(parts_f, item['src'], item['dst'], item['scale'], ground, kx=k_axes[0], kz=k_axes[1], fm=None if r15 else fm)), item)

    fences = {}      # setup-speed: the fences of one candidate at one place and scale are judged once (the plain scales, the pinned fits and the slide ask the same)

    def fenced(parts, keep, src, dst, k):
        key = (id(parts), frozenset(keep), tuple(src), tuple(dst), k, tuple(map(tuple, entry['cells'])))
        if key not in fences:
            fences[key] = (parts, fence_off(parts, keep, src, dst, k, ground, fm, entry['cells'], walked_only=not r15))      # (parts held: its id stays its own)
        return set(fences[key][1])

    def slid_own(rec, d, parts, keep, src, dst):
        """OB-4 (ii), then GATE-SLIDE-1221: the entry's own building, which stands on a cell one walks on at every scale, slides back along its door's axis
        (slide_back): first as before (only a deck in front of the door is on a walked cell), then whatever parts it is, kept at its entry and off the
        buildings placed. The scales are tried from the largest: the slide comes after the scales (a building that fits by a smaller scale is placed as it was),
        and the least slide at the largest scale it clears at wins."""
        for front_only in (True, False):
            for k in area_rules.BUILDING_SCALES:
                keep_k = fenced(parts, keep, src, dst, k)
                slid = slide_back(parts, keep_k, src, dst, k, ground, fm, entry['cells'], d, walked_only=not r15, exits=way_out, front_only=front_only,
                                  reach=lambda cv: reaches(fm, entry0, cv), taken=taken)
                if slid:
                    log(f'entry {entry["at"]} ({entry["kind"]}): building of {rec["name"]} {d["node"]} slides back {slid[2]} cell(s) along its door (scale {k}, OB-4 ii'
                        f'{"" if front_only else ", GATE-SLIDE: its walls stood on cells one walks on, it still stands at its entry"}): '
                        f'{"its deck" if front_only else "its walls"} stood on cells one walks on')
                    return dict(rec=rec, door=d, keep=keep_k, scale=k, dy=slid[1], src=src, dst=slid[0], cells=[], shrunk=False)
        return None

    for order_i, cand in enumerate(order()):
        rec, d = cand[0], cand[1]
        if side and not (own and cand is cands[0]) and d.get('opening') != side:
            turned[d.get('opening')] = turned.get(d.get('opening'), 0) + 1      # SF-4e: a stand-in whose door opens away from the way out stands on the wrong side of it
            continue
        parts = building_parts(models, rec, d)      # (a model read only to judge it is let go again there: every candidate that fits is judged, not the first met)
        keep = building_of(models, rec, d)
        if not parts:
            continue
        src = world_fit.door_face(d)
        dst = world_fit.entry_face(entry, d['opening'])
        # R1: a building is placed by the FRONT of its walls, and that front stands on FireRed's front: the entry's face, moved in by the rows of
        # FireRed's alcove before the door (Route 2's gates: one row, the door cells with a walkable cell each side; a house: none). The model's own
        # numbers say where its front is: `recess`, how far its walls stand in front of the door's slab (0 for a door that is the front), so the
        # door stands back inside its walls as the model has it. One rule for every building, no size of recess decides anything.
        if d['opening'] in OUTWARD:
            ox, oz = OUTWARD[d['opening']]
            if d['opening'] not in alcoves:
                alcoves[d['opening']] = alcove_depth(fm, list(entry0_cells), d['opening'])
            # An arrow warp that points into the building: its face (world_fit.entry_face) is already on the far side of the warp cell, the alcove's first row: that row is not counted again.
            recess, depth = door_recess(parts, src, d), max(0, alcoves[d['opening']] - (1 if entry.get('arrow') and OUTWARD.get(entry['arrow']) == (-ox, -oz) else 0))
            src = (src[0] + ox * recess, src[1] + oz * recess)
            dst = (dst[0] - ox * depth, dst[1] - oz * depth)
        uniform_fit = False
        if not base and own and cand is cands[0] and d.get('ob2'):
            # OB-5: the building an entry took by OB-2 never closes a walked cell in (a house's walls round the way out) and never stands on water
            if exits is None:
                exits = exit_cells(fm, entry0)
            closed = dict(closed=exits) if exits else {}
        elif base or (own and cand is cands[0]):
            closed = {}      # the entry's own building keeps its own measure (and every building, by next/0.17.0's rule)
        else:
            if exits is None:
                exits = exit_cells(fm, entry0)
            closed = dict(closed=exits) if exits else {}      # SF-4d: a stand-in's walls never close round the way out
            closed.update(tall=True, taken=taken)      # SF-4e: nothing of a stand-in over a cell one walks on or another building
        apron = (lambda k_, kx_=1.0, kz_=1.0: dict(apron=set(exits or ()) | door_front_cells(d, src, dst, k_, kx_, kz_))) if closed.get('tall') else (lambda *a_: {})
        for k in ((force[0],) if force else area_rules.BUILDING_SCALES):
            if force and tuple(force[1]) != (1.0, 1.0):
                break
            keep_k = fenced(parts, keep, src, dst, k)
            kept = [p for p in parts if p['key'] in keep_k]
            # setup-speed: a stand-in that covers any cell is thrown away whole at this scale (its cells are read here for the entry's own building only, the bound's
            # too): stop at the first
            with area_rules.first_only(not (own and cand is cands[0])):
                cells, dy = area_rules.placed_cells(kept, src, dst, k, ground, fm, entry['cells'], **closed, **apron(k), walked_only=not r15)
            if not cells and d.get('ob2') and on_water(kept, src, dst, k, ground, fm):
                continue      # OB-5: no water cell under a building an entry took by OB-2: the next scale
            if not cells:
                item = dict(rec=rec, door=d, keep=keep_k, scale=k, dy=dy, src=src, dst=dst, cells=[], shrunk=False)
                if own and cand is cands[0]:
                    return item
                fits.append(fitted_by(item, order_i))
                uniform_fit = True
                break
            if own and cand is cands[0] and not pinned:
                # S-24: a porch or steps of the model's own building that stand over the cells one walks up to it by are not walls (Bill's Sea Cottage
                # kept three path cells under its porch and was passed over for a stand-in): the building without those parts is the same building,
                # and fits where the whole did not. Each part is judged alone, as a fence is (`fence_off`), and only the parts that cover a cell one walks on go.
                keep_f = porch_off(kept, keep_k, src, dst, k, ground, fm, entry['cells'], d, walked_only=not r15)
                if keep_f != keep_k:
                    cells_f, dy_f = area_rules.placed_cells([p for p in parts if p['key'] in keep_f], src, dst, k, ground, fm, entry['cells'], walked_only=not r15)
                    if not cells_f:
                        return dict(rec=rec, door=d, keep=keep_f, scale=k, dy=dy_f, src=src, dst=dst, cells=[], shrunk=False)  # (its own building, first: no choice)
            if own and cand is cands[0] and not way_out & set(cells) and (best is None or len(cells) < len(best['cells'])):
                best = dict(rec=rec, door=d, keep=keep_k, scale=k, dy=dy, src=src, dst=dst, cells=cells, shrunk=False)
        if uniform_fit:
            continue      # fits as it is: one entry in `fits` for the candidate, not a second, squashed one
        if pinned and not (force and tuple(force[1]) == (1.0, 1.0)):
            fitted = None
            for k in ((force[0],) if force else area_rules.BUILDING_SCALES):
                keep_k = fenced(parts, keep, src, dst, k)
                kept = [p for p in parts if p['key'] in keep_k]
                for kx, kz in ([tuple(force[1])] if force else area_rules.pinned_axes()):
                    # setup-speed: the bound keeps any candidate's best pinned fit (D-617), so a stand-in's cells matter up to the best so far: stop there
                    enough = False if own and cand is cands[0] else True if not base else len(pin_best['cells']) if pin_best else False
                    with area_rules.first_only(enough):
                        cells, dy = area_rules.placed_cells(kept, src, dst, k, ground, fm, entry['cells'], kx=kx, kz=kz, **closed, **apron(k, kx, kz), walked_only=not r15)
                    if cells and (base or (own and cand is cands[0])) and not way_out & set(cells) and (pin_best is None or len(cells) < len(pin_best['cells'])):
                        pin_best = dict(rec=rec, door=d, keep=keep_k, scale=k, dy=dy, src=src, dst=dst, cells=cells, shrunk=False, axis=(kx, kz))
                    if not cells:
                        fitted = dict(rec=rec, door=d, keep=keep_k, scale=k, dy=dy, src=src, dst=dst, cells=[], shrunk=False, axis=(kx, kz))
                        break
                if fitted:
                    break
            if fitted:
                log(f'entry {entry["at"]} ({entry["kind"]}): building of {rec["name"]} {d["node"]} FITTED at its door face: scale {fitted["scale"]}, width x {fitted["axis"][0]:.2f} depth z {fitted["axis"][1]:.2f} (D-595)')
                if own and cand is cands[0]:
                    return fitted      # (its own building, first: no choice)
                fits.append(fitted_by(fitted, order_i, fitted['axis']))
                continue
            if own and cand is cands[0] and not base and pin_best is not None and pin_best['rec'] is rec and pin_best['door'] is d:
                # D-1152: the building at its best pinned fit that still covers one or two edge cells one walks on is cut by pieces over them (the deck's cut,
                # #1185: what stands between a quarter tile and the clearance over those cells goes, the edges closed) instead of becoming a stand-in
                ox_, oz_ = OUTWARD.get(d['opening'], (0, 0))
                door_cells = {tuple(c) for c in entry['cells']} | {(c[0] + ox_, c[1] + oz_) for c in entry['cells']}
                fit_parts = [p for p in parts if p['key'] in pin_best['keep']]
                kx_c, kz_c = pin_best['axis']
                cover = set(area_rules.covered_cells(fit_parts, pin_best['src'], pin_best['dst'], pin_best['scale'], ground, kx=kx_c, kz=kz_c, fm=None if r15 else fm))
                if cut_cells_ok(pin_best['cells'], door_cells, cover, fm):
                    log(f'entry {entry["at"]} ({entry["kind"]}): building of {rec["name"]} {d["node"]} FITTED at its best pinned fit (scale {pin_best["scale"]}, axes '
                        f'{pin_best["axis"]}) CUT by pieces over {pin_best["cells"]} (D-1152)')
                    return dict(pin_best, cells=[], cut=tuple(sorted(tuple(c) for c in pin_best['cells'])))      # (its own building, first: no choice)
            if own and cand is cands[0] and not base and not force:
                # OB-4 (ii) and GATE-SLIDE-1221: its own building slides back along its door (Bill's Sea Cottage's deck; Route 12's gate's walls)
                slid_fit = slid_own(rec, d, parts, keep, src, dst)
                if slid_fit:
                    return slid_fit
            log(f'entry {entry["at"]} ({entry["kind"]}): building of {rec["name"]} {d["node"]} covers {len((pin_best or best or {}).get("cells", [])) or "cells"} cell(s) one walks on after every uniform and pinned fit: STAND-IN for this building (D-595)'
                f'{" " + str((pin_best or {}).get("cells", [])[:6]) if pin_best else ""}')
            continue
        if own and cand is cands[0] and not base and not force:
            slid_fit = slid_own(rec, d, parts, keep, src, dst)      # (GATE-SLIDE-1221: the same slide where the map is not pinned: no scale clears, the building slides back)
            if slid_fit:
                return slid_fit
        if own and cand is cands[0] and best is not None:
            log(f'entry {entry["at"]} ({entry["kind"]}): its own building keeps {len(best["cells"])} cell(s) one walks on under its walls at best scale {best["scale"]}: {best["cells"][:8]}')
        if best is not None and len(best['cells']) <= 1 and not landmark(entry):
            # S-23: the model's own building for this way in, paired by door, that edges one cell one walks on at its best scale is
            # kept before any other building is tried: the kind's stand-in stood over the path itself.
            return best
    if turned:
        log(f'entry {entry["at"]} ({entry["kind"]}): {sum(turned.values())} stand-in door(s) opening away from its way out ({side}) not tried '
            f'({", ".join(f"{n} {o}" for o, n in sorted(turned.items(), key=str))}) (SF-4e)')
    if fits:
        # Every candidate that fits is judged by its cover against the cells FireRed blocks, not met first (D-966 follow-up, row
        # door-candidates-by-cover-match): the same pick alone or with other maps, whatever the order the candidates came in.
        blocked = {(x, z) for z in range(len(fm['tiles'])) for x in range(len(fm['tiles'][0])) if not area_rules.walkable(fm, x, z)}
        its_own = [f for f in fits if of_its_kind(f[2]['rec'], f[2]['door'], entry)]      # landmark-own-kind: another kind's only when none of its own fits
        if not its_own:
            log(f'entry {entry["at"]} ({entry["kind"]}): no building of its own kind fits: one of another kind stands in')
        fits = its_own or fits
        chosen = choose_by_cover(fits, blocked)
        if len(fits) > 1:
            log(f'entry {entry["at"]} ({entry["kind"]}): {len(fits)} building(s) fit; the cover that leaves the fewest blocked cells bare: {chosen["rec"]["name"]} {chosen["door"]["node"]}')
        return chosen
    # S-4: never smaller than the smallest scale of a quarter (BUILDING_SCALES). A landmark that fits at none of them keeps its
    # own building at the scale of a quarter or more that leaves the fewest cells one walks on under its walls (the larger on a tie),
    # those cells listed (`cells`); a Gym half its size, a Center at six tenths, was a toy. Any other way in no building fits
    # keeps the kind's stand-in, the game's own door.
    if pinned:
        if pin_best is not None:
            # D-617: no entry is ever "not drawn" (the owner's missing-door fault; a missing building is worse than eaves over a path): the building
            # of the kind that covers the fewest cells at its best pinned fit, the cells it still covers listed. SF-4e: the entry's own building
            # only; a stand-in over a cell one walks on is never kept (the game draws the building with its own pieces instead, BL-3283).
            log(f'entry {entry["at"]} ({entry["kind"]}): keeps the building of {pin_best["rec"]["name"]} {pin_best["door"]["node"]} at its best pinned fit '
                f'(scale {pin_best["scale"]}, axes {pin_best["axis"]}): {len(pin_best["cells"])} cell(s) one walks on stay under its walls: {pin_best["cells"][:6]}')
            return pin_best
        return None      # D-595: every candidate was tried, fitted or logged as a stand-in for its building
    if own and best is not None:
        log(f'entry {entry["at"]} ({entry["kind"]}): its own building keeps {len(best["cells"])} cell(s) one walks on under its walls at its best scale {best["scale"]}: {best["cells"][:6]}')
    if own and best is not None:
        # vp-cobble-blocks (D-1278): D-617 for every map, not the pinned rule alone: the entry's own building at its best fit, the cells it still keeps listed,
        # is drawn at FireRed's entry wherever its door stood in Let's Go's (Route 2's south gate house, the door 4.9 tiles off the entry, keeps two cells
        # beside its way out and was left to FireRed's kit body and a ring of cobble cubes); `best` keeps none of the way out's cells (`way_out`).
        return best
    return None


def placed_roofs(files):
    """The placed buildings of `files` (their glbs, where they stand) as the `houses` tree_under_roof reads."""
    return [dict(tris=[('placed', tri) for tri in scene_ground.world_tris(f)]) for f in files]


def parts_at(parts, dy):
    """`parts` drawn `dy` higher than the model has them."""
    return [dict(p, tris=[(n, tuple((v[0], v[1] + dy, v[2]) for v in t)) for n, t in p['tris']]) for p in parts]


def under_placed(parts, roofs, dy, index=None):
    """leaves-in-gate-doorway: whether the tree of `parts`, drawn `dy` higher than its model has it, stands inside a building as it is placed (Route 8's hut stands
    off the model's own: the model's house list did not reach the trunk under it, and the crown hung in the doorway)."""
    if not roofs:
        return False
    if index is not None and not area_rules.roof_near(index, *area_rules.trunk_spot(parts)[1:]):
        return False      # no placed building near the trunk: the tree is not copied
    return area_rules.tree_under_roof(parts_at(parts, dy), roofs, index=index)


def tree_fits(md, aparts, fm, ground_final, log, mid, thing_dy, trim=None, placed_files=()):
    """SF-15: a tree standing on a cell FireRed blocks whose crown or branches below head height cover a cell one walks on is
    centred on its cell and scaled down by up to 15% (area_rules.tree_fit); one that no such scale clears is left and logged
    for a decision, never cut. Returns the parts with the fitted trees moved (md['shift'] carries the move to the scene)."""
    behaviours = fm.get('behaviors') or []
    w = len(fm['tiles'][0])
    free = {(i % w, i // w) for i, b in enumerate(behaviours) if b in area_rules.DOOR_BEHAVIOURS}
    moved = {}
    houses = [p for p in aparts if p['kind'] == 'building']
    roofs = placed_roofs(placed_files)
    # the buildings are the same for every tree of the map: indexed once
    house_at, roof_at = area_rules.roof_index(houses), area_rules.roof_index(roofs)
    house_tris, roof_tris = area_rules.roof_array(houses), area_rules.roof_array(roofs)
    for t in area_rules.things(aparts):
        if t['kind'] != 'tree' or any(p['key'] in md['shift'] for p in t['parts']):
            continue
        parts = [p for p in t['parts'] if p['kind'] == 'tree']
        if not parts:
            continue
        if trim is not None and (area_rules.tree_under_roof(parts, houses, index=house_at) or under_placed(parts, roofs, thing_dy(t) if thing_dy else 0.0, roof_at)):
            tx0, tz0 = md['root'][0], md['root'][1]
            tris = [tri for p in t['parts'] for _, tri in p['tris']]
            for tri in tris:
                trim.add(area_rules.tri_key(sum(v[0] - tx0 for v in tri) / 3 / SCALE, sum(v[2] - tz0 for v in tri) / 3 / SCALE, max(v[1] for v in tri) / SCALE))
            log(f'{mid}: a tree stands inside a building (its trunk under the roof): all {len(tris)} triangle(s) of it cut away (BUG-2601b098)')
            continue
        if trim is not None and (houses or roofs):      # BUG-79e5141d: the trunk stands outside, the leaves inside
            dy = thing_dy(t) if thing_dy else 0.0
            tx0, tz0 = md['root'][0], md['root'][1]
            # (placed buildings stand where the tree is drawn, `dy` up; the model's own houses where the model has it: the key is the model's own triangle)
            inside = [tuple((v[0], v[1] - dy, v[2]) for v in tri) for tri in area_rules.crown_inside(parts_at(t['parts'], dy), roofs, roof=roof_tris)] + area_rules.crown_inside(t['parts'], houses, roof=house_tris)
            for tri in inside:
                trim.add(area_rules.tri_key(sum(v[0] - tx0 for v in tri) / 3 / SCALE, sum(v[2] - tz0 for v in tri) / 3 / SCALE, max(v[1] for v in tri) / SCALE))
            if inside:
                log(f'{mid}: a tree beside a building: {len(inside)} triangle(s) of it inside the building cut away (BUG-79e5141d)')
        tx, tz = (sum(p['centre'][i] for p in parts) / len(parts) for i in (0, 1))
        if area_rules.walkable(fm, round(tx), round(tz)):
            # SF-5 takes a tree whose middle stands on a cell one walks on; its crown is still cut where it hangs below head height over a
            # walkable cell (BUG-f7011e49 cause D: the cut was only reached from the blocked-cell branch below).
            if trim is not None:
                dy = thing_dy(t)
                gone = area_rules.low_crown_cut(t['parts'], fm, lambda x, z, dy=dy: ground_final(x, z) - dy)
                tx0, tz0 = md['root'][0], md['root'][1]
                for tri in gone:
                    trim.add(area_rules.tri_key(sum(v[0] - tx0 for v in tri) / 3 / SCALE, sum(v[2] - tz0 for v in tri) / 3 / SCALE, max(v[1] for v in tri) / SCALE))
                if gone:
                    log(f'{mid}: tree at ({tx:.1f}, {tz:.1f}) stands on a cell one walks on: {len(gone)} crown triangle(s) below head height over cells one walks on cut away (SF-15 option A)')
            continue
        # Q1: measured where the tree is drawn: the ground the game draws under each triangle, the tree moved whole by its foot's move.
        dy = thing_dy(t)
        f = area_rules.tree_fit(t['parts'], fm, lambda x, z, dy=dy: ground_final(x, z) - dy, free, strict=map_generation(mid) >= 4)
        if f is None:
            continue
        where = f'tree at ({tx:.1f}, {tz:.1f})'
        if f['after'] > 0:
            if trim is not None:
                # The owner's word (BUG-f7011e49, option A): the crown triangles below head height over a cell one walks on are cut away.
                tx0, tz0 = md['root'][0], md['root'][1]
                gone = area_rules.low_crown_cut(t['parts'], fm, lambda x, z, dy=dy: ground_final(x, z) - dy)
                for tri in gone:
                    trim.add(area_rules.tri_key(sum(v[0] - tx0 for v in tri) / 3 / SCALE, sum(v[2] - tz0 for v in tri) / 3 / SCALE, max(v[1] for v in tri) / SCALE))
                log(f'{mid}: {where} has {f["before"]} cell(s) one walks on under its crown below head height and no scale down to 85% clears them '
                    f'(best leaves {f["after"]}): {len(gone)} crown triangle(s) below head height over those cells cut away (SF-15 option A)')
                continue
            log(f'{mid}: {where} has {f["before"]} cell(s) one walks on under its crown below head height and no scale down to 85% clears them '
                f'(best leaves {f["after"]}): left as it is, for a decision (SF-15)')
            continue
        tx0, tz0 = md['root'][0], md['root'][1]
        for p in t['parts']:
            moved[p['key']] = area_rules.moved_part(p, f)
            md['shift'][p['key']] = (f['dx'] / SCALE, f['dz'] / SCALE, f['kx'], f['kz'], (f['cx'] - tx0) / SCALE, (f['cz'] - tz0) / SCALE)
        log(f'{mid}: {where} centred on its cell and scaled to {f["kx"]:.2f}: cells one walks on under its crown {f["before"]} -> 0 (SF-15)')
    final = [moved.get(p['key'], p) for p in aparts]
    if trim is not None:
        # BUG-f7011e49, BUG-c7f94c15 (1.3.1): the fit counts a cell from a share of its samples, the cut takes a triangle with one sample over a cell one walks on.
        # Every tree's crown is cut by the rule on the parts as the fit leaves them (a fitted tree is measured where it is drawn), each triangle named by the
        # model's own place (`drop` looks the file's triangles up by it; a fit moves x and z only and keeps the order of a part's triangles).
        tx0, tz0 = md['root'][0], md['root'][1]
        for t in area_rules.things(aparts):
            if t['kind'] != 'tree':
                continue
            dy = thing_dy(t)
            for p in t['parts']:
                if p['kind'] != 'tree':
                    continue
                q = moved.get(p['key'], p)
                gone = {id(tri) for tri in area_rules.low_crown_cut([q], fm, lambda x, z, dy=dy: ground_final(x, z) - dy)}
                for (_, own), (_, there) in zip(p['tris'], q['tris']):
                    if id(there) in gone:
                        trim.add(area_rules.tri_key(sum(v[0] - tx0 for v in own) / 3 / SCALE, sum(v[2] - tz0 for v in own) / 3 / SCALE, max(v[1] for v in own) / SCALE))
    return final


def cave_rock_maps(maps, rows_by_map):
    """The maps whose cave rock the floor-key rule reaches: made by this importer, with a table row that is a cave."""
    return sorted(m for m, v in maps.items() if not v.get('released') and m in rows_by_map and any(r['cave'] for r in rows_by_map[m]))


def wants_footprint_fits(cave, north):
    """SF-14: the footprint fit runs on the maps that take the `north` rules and are not caves."""
    return bool(not cave and north)


def wants_tree_fits(cave, north):
    """SF-15 and its crown cut: the tree fit runs on a map that is not a cave."""
    return not cave


FENCE_CUT_SKIP = ('route17',)    # the Cycling Road's fence line stands on open cells by Let's Go's look: the owner's call (BUG-2601b098), not cut


def tree_fit_maps(maps, rows_by_map):
    """The maps the tree fit newly reaches: made by this importer, not `north`, not a cave (the maps `north` already carries are in the row of 1.1.0)."""
    return sorted(m for m, v in maps.items() if not v.get('released') and not v.get('north') and m in rows_by_map and not any(r['cave'] for r in rows_by_map[m]))


@step_clock.tally('scene fits')
def scene_fits(md, aparts, placed, fm, ground, ground_final, log, mid, footprints, entry_cells, thing_dy, north, lift=None, maps=None, placed_files=()):
    """The two fits of a map's scene, in the order they always ran: buildings to their footprints, then trees (md['trim'] carries the cut)."""
    cave = md['cave']
    # neighbour-crowns: a tree or a fence is measured against the cells the neighbours let one walk on past this map's border too (FireRed's tiles only)
    tfm = area_rules.signs_kept(area_rules.with_beyond(fm, maps) if maps else fm)
    if wants_footprint_fits(cave, north):
        aparts = footprint_fits(md, aparts, placed, fm, ground, log, mid, footprints, entry_cells, ground_final, lift)
    if wants_tree_fits(cave, north):
        md['trim'] = set()
        aparts = tree_fits(md, aparts, tfm, ground_final, log, mid, thing_dy, md['trim'], placed_files)
    aparts = prop_fits(md, aparts, placed, fm, ground_final, log, mid, thing_dy, entry_cells, lift)
    aparts = water_fits(md, aparts, fm, log, mid)
    md['fence_trim'] = set(md.get('fence_planned') or ())
    if md['fence_trim']:
        log(f"{mid}: {len(md['fence_trim'])} fence triangle(s) of fences the plan replaces or takes off walked cells cut away (fences-one-rule)")
    return aparts


def water_fits(md, aparts, fm, log, mid):
    """pieces-over-water: trees and fences of the model that stand over water one surfs on (area_rules.surfed_cells: a region of FireRed's water with a shore) are treated as over a cell one
    walks on, with the water's surface (area_rules.water_level) as the ground: a tree is moved, cut by pieces or taken (over_walked_props, the rule of the walked cells; md['shift'],
    md['prop_trim'], md['over_gone']), a fence is cut in `fence_trim_of` (md['water']); a bank plant that only leans over the shore (under half of a cell's samples) stays, as it does for
    a walked cell. Boats, piers and buildings on the water are not touched. Not on a cave map, a map in FENCE_CUT_SKIP or one with no water the models draw."""
    md['water'] = None
    if md['cave'] or mid in FENCE_CUT_SKIP or not aparts:
        return aparts
    view, level = area_rules.water_view(fm), area_rules.water_level(aparts)
    if view is None or level is None:
        return aparts
    md['water'] = (view, level)
    plants = [p for t in area_rules.things(aparts) if t['kind'] in ('tree', 'fence') for p in t['parts'] if p['kind'] in ('tree', 'fence')]
    r = area_rules.over_walked_props(plants, view, lambda x, z: level, (), None, None, keep=set(md['shift']), middle_cull=False, movable=('tree',))
    for line in r['notes']:
        log(f'{mid}: {line.replace("prop at", "tree over water at")}')
    tx0, tz0 = md['root'][0], md['root'][1]
    for key, f in r['moved'].items():
        md['shift'][key] = (f['dx'] / SCALE, f['dz'] / SCALE, f['kx'], f['kz'], (f['cx'] - tx0) / SCALE, (f['cz'] - tz0) / SCALE)
    # A tree cut by pieces loses them through `trim`, which `drop` reads for a tree (`prop_trim` is read for a prop or a sign only): its crown's triangles
    # alone, as low_crown_cut takes them; a trunk (`miki`) stays, so no crown card is left without the trunk it hangs from (tree_crowns).
    cut = set(r['cut'])
    crown = [tri for p in plants if p['kind'] == 'tree' for n, tri in p['tris'] if tri in cut and 'miki' not in (n or '').lower()]
    md['trim'] = set(md.get('trim') or ()) | {area_rules.tri_key(sum(v[0] - tx0 for v in tri) / 3 / SCALE, sum(v[2] - tz0 for v in tri) / 3 / SCALE, max(v[1] for v in tri) / SCALE) for tri in crown}
    md['over_gone'] = set(md.get('over_gone') or ()) | set(r['gone'])
    out = []
    for p in aparts:
        if p['key'] in r['gone']:
            continue
        out.append(area_rules.moved_part(p, r['moved'][p['key']]) if p['key'] in r['moved'] else p)
    return out


PROP_COUNT_MAPS = ('safari_zone_center',)      # safari-bench: rule P's own sample count per prop, printed (a bench held 8 samples in the made files and rule P took nothing)


def prop_counts(aparts, fm, ground, lift, thing_dy, keep, result):
    """One line per prop or sign thing of the map that has samples over a cell FireRed walks: the samples it holds in each such cell as rule P measures them
    (standing_samples_of, with the lift and the thing's own move), whether the whole thing is kept (placed or shifted), whether its middle stands on a walked cell
    (then the cull's, not rule P's), and what rule P did with it. Lines only; nothing is changed."""
    out = []
    for t in area_rules.things(aparts):
        if t['kind'] not in ('prop', 'sign'):
            continue
        ss = area_rules.standing_samples_of(t, ground, lift, thing_dy)
        per = {}
        for sx, sz in ss:
            c = (sx // world_fit.SUB, sz // world_fit.SUB)
            if area_rules.walkable(fm, *c):
                per.setdefault(c, set()).add((sx, sz))
        if not per:
            continue
        keys = sorted(p['key'] for p in t['parts'])
        did = 'moved' if keys[0] in result['moved'] else 'gone' if keys[0] in result['gone'] else 'cut' if result['cut'] else 'nothing'
        mid_cell = area_rules.cell_of(*t['centre'])
        out.append('rule P count: %s at x %.1f z %.1f: cells %s; kept whole %s; middle on a walked cell %s; rule P %s (it names a cell at %d)' % (
            t['kind'], t['centre'][0], t['centre'][1], sorted((c, len(v)) for c, v in per.items())[:8], any(k in keep for k in keys),
            area_rules.walkable(fm, *mid_cell), did, area_rules.OVER_MIN))
    return out


def prop_fits(md, aparts, placed, fm, ground_final, log, mid, thing_dy, entry_cells, lift=None):
    """BUG-2601b098, rule P of OVER-WALKED-CELLS-1221 (area_rules.over_walked_props): a prop or sign that holds a cell FireRed walks (the census's half of its 16 samples)
    is moved off it (md['shift'], as a footprint fit is), cut by pieces (md['prop_trim'], the triangle keys `drop` looks them up by) or taken whole
    (md['over_gone'], the part keys, added to what the cull takes). Not on a cave map. Returns the parts, the moved ones in place."""
    md['prop_trim'], md['over_gone'] = set(), set()
    if not aparts:
        return aparts

    def shifted(moved):
        tx0, tz0 = md['root'][0], md['root'][1]
        for key, f in moved.items():
            md['shift'][key] = (f['dx'] / SCALE, f['dz'] / SCALE, f['kx'], f['kz'], (f['cx'] - tx0) / SCALE, (f['cz'] - tz0) / SCALE)

    # RE-SEAT: a prop whose middle stands on a walked cell is moved to a blocked cell before the cull looks at it (caves too)
    seat = area_rules.reseat(aparts, fm, ground_final.frozen() if hasattr(ground_final, 'frozen') else ground_final, set(placed) | set(md['shift']), lift, thing_dy)
    for line in seat['notes']:
        log(f'{mid}: {line}')
    md['props_left_out'] = seat['left_out']
    shifted(seat['moved'])
    aparts = [area_rules.moved_part(p, seat['moved'][p['key']]) if p['key'] in seat['moved'] else p for p in aparts]
    if md['cave']:
        return aparts
    behaviours = fm.get('behaviors') or []
    w = len(fm['tiles'][0])
    free = {(i % w, i // w) for i, b in enumerate(behaviours) if b in area_rules.DOOR_BEHAVIOURS} | {tuple(c) for c in entry_cells}
    # import clock 1.3.1: the grid is only read in here, so the rule asks it as an array (a prop's body box, tried at up to 288 places, was measured point by point in plain code)
    r = area_rules.over_walked_props(aparts, fm, ground_final.frozen() if hasattr(ground_final, 'frozen') else ground_final, free, lift, thing_dy, keep=set(placed) | set(md['shift']))
    for line in r['notes']:
        log(f'{mid}: {line}')
    if mid in PROP_COUNT_MAPS:
        for line in prop_counts(aparts, fm, ground_final.frozen() if hasattr(ground_final, 'frozen') else ground_final, lift, thing_dy, set(placed) | set(md['shift']), r):
            log(f'{mid}: {line}')
    tx0, tz0 = md['root'][0], md['root'][1]
    for key, f in r['moved'].items():
        md['shift'][key] = (f['dx'] / SCALE, f['dz'] / SCALE, f['kx'], f['kz'], (f['cx'] - tx0) / SCALE, (f['cz'] - tz0) / SCALE)
    cut = set(r['cut'])
    md['prop_trim'] = {area_rules.tri_key(sum(v[0] - tx0 for v in tri) / 3 / SCALE, sum(v[2] - tz0 for v in tri) / 3 / SCALE, max(v[1] for v in tri) / SCALE) for tri in cut}
    md['over_gone'] = set(r['gone'])
    out = []
    for p in aparts:
        if p['key'] in r['gone']:
            continue
        if cut and any(t in cut for _, t in p['tris']):
            left = [(n, t) for n, t in p['tris'] if t not in cut]
            if not left:
                md['over_gone'].add(p['key'])
                continue
            p = dict(p, tris=left, low=min(v[1] for _, t in left for v in t))
        out.append(area_rules.moved_part(p, r['moved'][p['key']]) if p['key'] in r['moved'] else p)
    return out


def door_stays(pl, d, e, slide):
    """Rule B's door check: after `slide` (tiles) the placed door's middle stands within DOOR_OFF of its warp cell along the wall, as place_building leaves it. The door's leaf, frame
    and the rest of the building are parts moved by the same dst, so they move together; the warp stays on the entry cell, so this is the one thing a slide can break."""
    axis = 0 if d['opening'] in ('down', 'up') else 1
    return abs(pl['dst'][axis] + slide[axis] + (d['centre'][axis] - pl['src'][axis]) * pl['scale'] - e['at'][axis]) <= DOOR_OFF + 1e-9


def over_walked_building(pl, rec, d, e, fm, ground_final, models, mid, log):
    """Rule B of OVER-WALKED-CELLS-1221 (area_rules.building_over_walked), on a placed building before it is made: its kept parts as they stand (the placement's own
    transform) that stand over a cell FireRed walks (the census's measure, on the final ground; a door's cells, its entry's and the cells cut by pieces are free). A
    porch or steps beyond the door's wall that stand over such a cell go, with the rest of their material; else the whole building slides into its block along
    the door's axis (up to half a cell), then across it (a quarter); the door goes with it. Never cut or hidden: a building that is still over cells is
    left and one REPORT line names them.  Returns the placement."""
    if d['opening'] not in OUTWARD:
        return pl
    orig = {p['key']: p for p in building_parts(models, rec, d) if p['key'] in pl['keep']}
    kx, kz = pl.get('axis') or (1.0, 1.0)
    placed = []
    for key, p in orig.items():
        tris = [(n, tuple(area_rules._world(v, pl['src'], pl['dst'], pl['scale'], pl['dy'], kx, kz) for v in tri)) for n, tri in p['tris']]
        xs, zs = [v[0] for _, t in tris for v in t], [v[2] for _, t in tris for v in t]
        placed.append(dict(p, tris=tris, bbox=(min(xs), max(xs), min(zs), max(zs)), centre=((min(xs) + max(xs)) / 2, (min(zs) + max(zs)) / 2)))
    behaviours = fm.get('behaviors') or []
    w = len(fm['tiles'][0])
    free = {(i % w, i // w) for i, b in enumerate(behaviours) if b in area_rules.DOOR_BEHAVIOURS} | {tuple(c) for c in e['cells']} | {tuple(c) for c in (pl.get('cut') or ())}
    foot = min((v[1] for p in orig.values() for _, tri in p['tris'] for v in tri), default=0.0)
    res = area_rules.building_over_walked(placed, fm, ground_final, free, OUTWARD[d['opening']], lambda p: beyond_door(orig[p['key']], d) and may_be_porch(orig[p['key']], foot), allow=lambda sl: door_stays(pl, d, e, sl))
    if res['off']:
        pl = dict(pl, keep=set(pl['keep']) - res['off'])
        log(f'{mid}: entry {e["at"]} ({e["kind"]}): {len(res["off"])} porch or step part(s) of {rec["name"]} {d["node"]} over cells FireRed walks are not drawn (OVER-WALKED rule B)')
    if res['slide'] is not None:
        pl = dict(pl, dst=(pl['dst'][0] + res['slide'][0], pl['dst'][1] + res['slide'][1]))
        log(f'{mid}: entry {e["at"]} ({e["kind"]}): {rec["name"]} {d["node"]} slid ({res["slide"][0]:+.2f}, {res["slide"][1]:+.2f}) into its block, its door with it (OVER-WALKED rule B)')
    elif res['slide'] is not None or res['left']:
        left = res['left'] or 'a slide that the join does not allow'
        log(f'{mid}: REPORT: {mid} building at entry {tuple(e["at"])} keeps {len(res["left"])} walked cell(s) {left} (OVER-WALKED rule B)')
    if e.get('kind') == 'cave':      # D-1460: a gate too wide for its block stands on the cells both sides of it
        stood = [dict(p, tris=[(n, tuple(area_rules._world(v, pl['src'], pl['dst'], pl['scale'], pl['dy'], kx, kz) for v in tri)) for n, tri in p['tris']])
                 for key, p in orig.items() if key in pl['keep']]
        k = area_rules.narrowed_gate(stood, fm, ground_final, free, OUTWARD[d['opening']], pl['dst'])
        if k is not None:
            across_x = OUTWARD[d['opening']][1] != 0
            pl = dict(pl, axis=(kx * k if across_x else kx, kz if across_x else kz * k))
            log(f'{mid}: entry {e["at"]} (cave): {rec["name"]} {d["node"]} narrowed to {k:.2f} of its width about its way in: no side face on a walked cell')
    return pl


def footprint_fits(md, aparts, placed, fm, ground, log, mid, footprints=None, entry_cells=(), ground_final=None, lift=None):
    """SF-14: a building no door places (the model's own gate, lab or house left where it is) whose walls stand on cells FireRed
    walks is fitted to its footprint (area_rules.footprint_fit): shifted up to two cells and scaled along one axis by up to 15%,
    each move printed. A fit that leaves a cell is not made: the building stays as it is and is logged, for a stand-in decision
    (it is never cut). Returns the parts with the fitted ones moved (md['shift'] carries the move to the scene)."""
    behaviours = fm.get('behaviors') or []
    w = len(fm['tiles'][0])
    free = {(i % w, i // w) for i, b in enumerate(behaviours) if b in area_rules.DOOR_BEHAVIOURS}
    moved, hidden = {}, set()
    free_parts = [p for p in aparts if p['key'] not in placed and p['key'] not in md['shift']]
    strict = map_generation(mid) >= 4
    for cluster in area_rules.building_clusters(free_parts, strict=strict):
        ff = area_rules.fountain_fit(cluster, aparts, fm)
        if ff is not None:      # BUG-079e801d: the basin and its water, whole, on the block of cells that is its own
            bf, taken, was = ff
            tx, tz = md['root'][0], md['root'][1]
            md.setdefault('block_cells', []).extend(bf['group'])
            md.setdefault('fountain_water_boxes', []).append((was[0] - 0.05, was[1] + 0.05, was[2] - 0.05, was[3] + 0.05))
            for p in taken:
                moved[p['key']] = area_rules.moved_part(p, bf)
                md['shift'][p['key']] = (bf['dx'] / SCALE, bf['dz'] / SCALE, bf['kx'], bf['kz'], (bf['cx'] - tx) / SCALE, (bf['cz'] - tz) / SCALE)
            log(f'{mid}: the fountain at x {was[0]:.1f}..{was[1]:.1f} z {was[2]:.1f}..{was[3]:.1f} is fitted onto its block of blocked cells with its water, '
                f'moved ({bf["dx"]:+.2f}, {bf["dz"]:+.2f}) scale x {bf["kx"]:.2f} z {bf["kz"]:.2f}')
            continue
        f = area_rules.footprint_fit(cluster, fm, ground, free, strict=strict)
        if f is None:
            if footprints is not None:
                footprints['clusters'].append(cluster_footprint(cluster, ground, strict))
            continue
        box = (min(p['bbox'][0] for p in cluster), max(p['bbox'][1] for p in cluster), min(p['bbox'][2] for p in cluster), max(p['bbox'][3] for p in cluster))
        # the cells the cluster's box spans (a cell is [c - 0.5, c + 0.5), area_rules.cell_of): an entry cell among them is the cluster standing at that entry
        (cx0, cz0), (cx1, cz1) = area_rules.cell_of(box[0], box[2]), area_rules.cell_of(box[1], box[3])
        at_entry = any(cx0 <= x <= cx1 and cz0 <= z <= cz1 for x, z in entry_cells)
        if f['after'] > 0 and not at_entry and ground_final is not None:
            # rule F (OVER-WALKED-CELLS-1221): a piece no entry places (Celadon's fountain) takes the block of cells FireRed blocks under it: centred on it and scaled along each
            # axis alone onto it, by no less than 0.55; the fit is measured on the final ground, and a piece it does not clear is left to rule P
            bf = area_rules.block_fit(cluster, fm, ground_final, free, lift)
            if bf is not None:
                tx, tz = md['root'][0], md['root'][1]
                md.setdefault('block_cells', []).extend(bf['group'])
                for p in cluster:
                    if p['kind'] not in ('ground', 'walk'):
                        moved[p['key']] = area_rules.moved_part(p, bf)
                        md['shift'][p['key']] = (bf['dx'] / SCALE, bf['dz'] / SCALE, bf['kx'], bf['kz'], (bf['cx'] - tx) / SCALE, (bf['cz'] - tz) / SCALE)
                log(f'{mid}: piece at x {box[0]:.1f}..{box[1]:.1f} z {box[2]:.1f}..{box[3]:.1f} stands at none of the entries of FireRed: fitted onto its block of blocked cells, '
                    f'moved ({bf["dx"]:+.2f}, {bf["dz"]:+.2f}) scale x {bf["kx"]:.2f} z {bf["kz"]:.2f} (OVER-WALKED rule F)')
                if footprints is not None:
                    footprints['clusters'].append(cluster_footprint([moved.get(p['key'], p) for p in cluster], ground, strict))
                continue
        if f['after'] > 0 and not at_entry:
            # D-898: a cluster that stands at none of FireRed's entries is not a building (Celadon's plaza piece): it is never hidden, only listed
            if footprints is not None:
                footprints['clusters'].append(cluster_footprint(cluster, ground, strict))
            log(f'{mid}: piece at x {box[0]:.1f}..{box[1]:.1f} z {box[2]:.1f}..{box[3]:.1f} stands on {f["before"]} cell(s) one walks on and no footprint fit within two cells and 15% clears them '
                f'(best leaves {f["after"]}): it stands at none of the entries of FireRed, so it is no building and is left as it is (D-898)')
            continue
        if f['after'] > 0:
            # D-614 (saffron-footprint-fit, D-894): a building no door places (it has no door node of its own to pair with an entry) that no
            # footprint fit clears is hidden WHOLE, every part of it as one unit; the stand-in of its entry takes its place. The same rule as
            # D-614's for a gate or a lab a stand-in takes, and no wider fit is allowed (the bound is area_rules.footprint_fit's). Never some
            # parts of a building kept and others hidden: a building that cannot stand where FireRed walks is not drawn there.
            hidden |= {p['key'] for p in cluster}
            if footprints is not None:
                footprints['hidden'].append(cluster_footprint(cluster, ground, strict))
            log(f'{mid}: building at x {box[0]:.1f}..{box[1]:.1f} z {box[2]:.1f}..{box[3]:.1f} ({len(cluster)} parts) stands on {f["before"]} cell(s) one walks on and no footprint fit '
                f'within two cells and 15% clears them (best leaves {f["after"]}): it has no door node to place it, hidden whole; the stand-in of its entry takes its place (D-614, D-894)')
            continue
        tx, tz = md['root'][0], md['root'][1]
        for p in cluster:
            moved[p['key']] = area_rules.moved_part(p, f)
            md['shift'][p['key']] = (f['dx'] / SCALE, f['dz'] / SCALE, f['kx'], f['kz'], (f['cx'] - tx) / SCALE, (f['cz'] - tz) / SCALE)
        log(f'{mid}: building at x {box[0]:.1f}..{box[1]:.1f} z {box[2]:.1f}..{box[3]:.1f} fitted to its footprint: moved ({f["dx"]:+.1f}, {f["dz"]:+.1f}) '
            f'scale x {f["kx"]:.2f} z {f["kz"]:.2f}; cells one walks on under its walls {f["before"]} -> 0 (SF-14)')
        if footprints is not None:
            footprints['clusters'].append(cluster_footprint([moved[p['key']] for p in cluster], ground, strict))
    return [moved.get(p['key'], p) for p in aparts if p['key'] not in hidden]


# field-footprints.json (saffron-footprint-fit, lead 12-09): the cells each building of a map covers as the importer leaves it, the way
# room-plans.json holds the room builder's plans. The importer writes a map's record with FR3D_WRITE_FIELD_FOOTPRINTS=1 and otherwise
# checks it: a map the file holds whose buildings stand anywhere else is reported by name and the import goes on (D-966).
# tools/letsgo/test_field_footprints.py checks the file against FireRed's own layout (world.json) in CI.
FOOTPRINTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'field-footprints.json')


def cluster_footprint(cluster, ground, strict):
    """A building no door places, as it stands (`footprint_fits`): its building nodes and the cells it covers (area_rules.cover_cells)."""
    nodes = sorted({building_node(p) or '/'.join((p.get('path') or '').split('/')[:2]) for p in cluster})
    return dict(nodes=nodes, cells=[list(c) for c in area_rules.cover_cells(cluster, ground, strict)])


def check_footprints(mid, record, log=print, path=None):
    """Writes (FR3D_WRITE_FIELD_FOOTPRINTS) or checks the map's record in field-footprints.json. A map the file holds whose record differs
    is reported (D-966), a REPORT line for each building that differs, and the import goes on; a map the file does not hold is not checked."""
    path = path or FOOTPRINTS
    doc = json.load(open(path, encoding='utf-8')) if os.path.exists(path) else dict(maps={})
    if os.environ.get('FR3D_WRITE_FIELD_FOOTPRINTS'):
        doc['maps'][mid] = record
        doc['maps'] = dict(sorted(doc['maps'].items()))
        with open(path, 'w', encoding='utf-8', newline='\n') as f:
            json.dump(doc, f, indent=1, sort_keys=True)
            f.write('\n')
        log(f'{mid}: field-footprints.json written ({len(record["buildings"])} building(s) on entries, {len(record["clusters"])} other, {len(record["hidden"])} hidden)')
        return
    want = doc['maps'].get(mid)
    if want is None:
        return
    if want != record:
        # D-966: a REPORT, not a stop. The file was written by a run that made several maps in one process; Setup makes each map alone, and
        # a lone run fits some buildings differently (Saffron: buildings[2] is 4 cells where FireRed blocks 6, buildings[8] is another gate
        # piece). Each building that differs is named with both records and the import goes on.
        differs = []
        for key in ('buildings', 'clusters', 'hidden'):
            a, b = want.get(key, []), record.get(key, [])
            for i in range(max(len(a), len(b))):
                if i >= len(a) or i >= len(b) or a[i] != b[i]:
                    differs.append(f'{key}[{i}]')
                    log(f'{mid}: REPORT: {key}[{i}] is {b[i] if i < len(b) else "missing"} in this run, the file has {a[i] if i < len(a) else "missing"}')
        log(f'{mid}: REPORT: {len(differs)} building(s) stand elsewhere than tools/letsgo/field-footprints.json says ({", ".join(differs)}); '
            f'the import goes on (made again with FR3D_WRITE_FIELD_FOOTPRINTS=1 when the change is meant)')
        return differs
    log(f'{mid}: the buildings stand where field-footprints.json says ({len(record["buildings"])} on entries, {len(record["clusters"])} other, {len(record["hidden"])} hidden)')


def table_order():
    """The maps in the table's order (letsgo_roots.json): the order a whole run makes them in, and the one order every rule
    that says "before" or "after" means, whatever a run makes and in however many processes."""
    return list(plan())


def later_in_table(mid, order=None):
    """R1 (levelling): the maps after `mid` in the table's order. A map is levelled to the neighbours BEFORE it in the table
    (their height files) and never to one after it: that one is levelled to this map when it is made. So a map's heights
    are the same in a whole run, in a run of parts, and in a run of this map alone."""
    order = table_order() if order is None else order
    return set(order[order.index(mid) + 1:]) if mid in order else set()


def fill_sources(mid, maps, order=None):
    """R1 (fill pool): the maps whose kept things (`<map>_kept.json`) a map's fills may take, in the table's order: its true
    neighbours (FireRed's connections and warps, world.json), the maps its MAPS row names (`fills_from`) and, for a
    cave floor only, the sources of a cave floor beside it, those BEFORE
    it in the table only (a map after it is not made yet in a whole run, so it is never read in any run)."""
    order = table_order() if order is None else order
    if mid not in order:
        return []
    fm = maps[mid]
    named = set(MAPS.get(mid, {}).get('fills_from', ()))
    before = order[:order.index(mid)]
    late = sorted(named - set(before))
    if late:
        raise SystemExit(f"{mid}: fills_from names {late}, not before it in the table: a map takes fills only from maps made before it")
    near = {c['map'] for c in fm['connections']} | {wp['map'] for wp in fm.get('warps', [])} | named
    # A cave keeps nothing of its own for another map (MC-8: its models are left out of its kept file), so a CAVE FLOOR beside a cave
    # floor takes what that floor takes: a cave's lower floors fill from the maps its first floor fills from (the whole-import proof
    # of R1 found Mt. Moon B1F and B2F, Diglett's Cave and Rock Tunnel B1F with no boulder at all: their only neighbours are caves).
    # Never the other way round: a map that is no cave takes nothing through a cave beside it.
    if fm.get('map_type') == 'MAP_TYPE_UNDERGROUND':
        for k in [k for k in before if k in near and maps[k].get('map_type') == 'MAP_TYPE_UNDERGROUND']:
            near |= set(fill_sources(k, maps, order))
    return [k for k in before if k in near]


FIT_FIELDS = ('cx', 'cz', 'kx', 'kz', 'dx', 'dz')      # area_rules.moved_part's fit, as a part's `moved` lists it


def kept_path(out, mid):
    return os.path.join(out, mid + '_kept.json')


EDGE_EARLY_ENV = 'FR3D_FIELD_EDGE_EARLY'      # '0' switches the early start off (the old rule: a part waits for the whole part before it); on by default


def edge_early_on():
    return os.environ.get(EDGE_EARLY_ENV, '1') != '0'


def edge_paths(out, mid):
    """The two files a part leaves for the maps that wait for it: what they read of its height file, and the marker that says it is whole."""
    return os.path.join(out, mid + '_edge.json'), os.path.join(out, mid + '_edge.done')


def write_edge(out, mid, heights):
    """EDGE-EARLY: a part of a whole run (field_parts.run_parts sets FR3D_LETSGO_FIELD_BASE) says, once its edge data is final, that a map beside it may
    start: `<mid>_edge.json` holds exactly the keys of the height file the maps beside it read (HEIGHT_READS: res, grid, holes), written whole (a temporary
    name, then renamed), then `<mid>_edge.done` is made. It is called after the map's grid and holes are last written (the pond beds, the stood-on cells and
    the holes, all before the `scenes` step ends) and after `write_kept`; the final height file, written at the end of import_map, is unchanged. The
    parent (run_parts) takes both files from the running part's folder."""
    if os.environ.get('FR3D_LETSGO_FIELD_BASE') is None or not edge_early_on():
        return
    doc = {k: heights[k] for k in HEIGHT_READS if k in heights}
    path, marker = edge_paths(out, mid)
    with open(path + '.part', 'w') as f:
        json.dump(doc, f)
    glb_stage.again(os.replace, path + '.part', path)
    open(marker, 'w').close()


def write_kept(out, mid, kept_models):
    """R1: `<map>_kept.json`, what a map's own models keep standing that another map's fill may take (trees, signs, fences;
    boulders), by name: each thing's kind, middle and box and its parts' keys (group, first vertex), with the fit a part
    was moved by (SF-14, SF-15). No triangle is written: the reader takes them from the model itself (`read_kept`), so the
    file is small and what it says is exact. `kept_models`: [dict(model, area, root, things, rocks)], a cave's models left out
    (MC-8). Written for every map, an empty list too."""
    def ref(p):
        return [p['key'][0], p['key'][1]] + ([p['moved']] if p.get('moved') else [])
    doc = dict(models=[dict(model=k['model'], area=k['area'], root=[k['root'][0], k['root'][1]],
                            things=[dict(kind=t['kind'], centre=[float(t['centre'][0]), float(t['centre'][1])],
                                         bbox=[float(v) for v in t['bbox']] if t.get('bbox') else None,
                                         parts=[ref(p) for p in t['parts']]) for t in k['things']],
                            rocks=[ref(p) for p in k['rocks']]) for k in kept_models])
    with open(kept_path(out, mid), 'w', encoding='utf-8') as f:
        json.dump(doc, f, separators=(',', ':'))


def read_kept(out, mid, models):
    """R1: what `<mid>_kept.json` says, with each part's triangles taken from its model at the root the file names:
    [(model, row, things, rocks)], `row` = dict(area, model, root). Empty when the map has no such file (a released map,
    a map not made). A map's fills are made from THIS, also in the process that made the neighbour a moment ago: what a map
    takes from another is what that map's file says, never what a process happens to hold."""
    path = kept_path(out, mid)
    if not os.path.exists(path):
        return []
    res = []
    for e in json.load(open(path, encoding='utf-8'))['models']:
        by_key = {p['key']: p for p in models.aparts(models.get(e['area'], e['model'], (e['root'][0], e['root'][1], SCALE)))}

        def part(r, by_key=by_key):
            p = by_key[(r[0], r[1])]
            for f in (r[2] if len(r) > 2 else ()):
                p = area_rules.moved_part(p, dict(zip(FIT_FIELDS, f)))
            return p
        things = []
        for t in e['things']:
            thing = dict(kind=t['kind'], parts=[part(r) for r in t['parts']], centre=(t['centre'][0], t['centre'][1]))
            if t.get('bbox'):
                thing['bbox'] = tuple(t['bbox'])
            things.append(thing)
        res.append((e['model'], dict(area=e['area'], model=e['model'], root=e['root']), things, [part(r) for r in e['rocks']]))
    return res


_AREA_THINGS = {}
# setup-speed: the run's folder of area_things answers, shared by its part processes (run_parts). In the run of 1.3.2 the parts read the other models of their
# areas 66 times over: 2450 of the fill step's 2456 seconds. Unset (one process, a lone map): nothing is written or read.
AREA_THINGS_ENV = 'FR3D_AREA_THINGS_DIR'


def area_things_folder(work):
    """The run's folder, made empty: an answer of a run before (other code, other game files) is never read."""
    folder = os.path.join(work, 'area-things')
    shutil.rmtree(folder, ignore_errors=True)
    os.makedirs(folder, exist_ok=True)
    return folder


def _shared_things_path(key):
    folder = os.environ.get(AREA_THINGS_ENV)
    return os.path.join(folder, hashlib.sha256(repr(key).encode('utf-8')).hexdigest()[:32] + '.pickle') if folder else None


def shared_things(key):
    """What another process of this run read for `key`, or None: also when its file cannot be opened or read whole (a virus scanner holds it, a full disk
    cut it short). The shared folder never stops a map: the process then reads the model itself."""
    path = _shared_things_path(key)
    if not path or not os.path.exists(path):
        return None
    try:
        with open(path, 'rb') as f:
            return pickle.load(f)
    except MemoryError:
        raise
    except Exception:      # OSError, EOFError, and whatever a cut pickle raises
        return None


def share_things(key, got):
    """Written whole under a name of this process's own, then moved in: a reader never sees a part of it."""
    path = _shared_things_path(key)
    if not path:
        return
    mine = '%s.%d' % (path, os.getpid())
    try:
        with open(mine, 'wb') as f:
            pickle.dump(got, f, protocol=pickle.HIGHEST_PROTOCOL)
        glb_stage.again(os.replace, mine, path)
    except OSError:      # disk full, a held file, another process's same answer being read: not shared, nothing left
        try:
            os.remove(mine)
        except OSError:
            pass


_SEA_ROCK = {}      # Let's Go's sea rock, cut once a work folder (the cut file lies in it)


def lets_go_sea_rock(models, work):
    """BUG-9f8873ae: Let's Go's own sea rock, cut from the dock town's model (Vermilion's town006_00) as one thing with its foot at height 0: (file, width, height), or
    None when the model read has no such part (the made rock is used then)."""
    cut = _SEA_ROCK.get(work)
    if work not in _SEA_ROCK or (cut and not os.path.exists(cut[0])):
        row = next((r for rows_ in plan().values() for r in rows_ if r['model'] == 'town006_00'), None)
        got = None
        if row is not None:
            rec = models.get(row['area'], row['model'], (row['root'][0], row['root'][1], SCALE))
            parts = models.aparts(rec)
            p = area_rules.sea_rock_part(parts)
            if p is not None:
                xs, ys, zs = zip(*area_rules.rock_verts(p))
                skip = {(q['group'], q['first']) for q in rec['wparts']} - {tuple(p['key'])}
                froot = (rec['root'][0] - (min(xs) + max(xs)) / 2, rec['root'][1] - (min(zs) + max(zs)) / 2, SCALE)
                out = os.path.join(work, 'sea_rock_letsgo.glb')
                low = min(ys)
                gf2glb.convert(rec['tmp'], rec['texdir'], out, root=froot, skip_parts=skip, lift=lambda x, z: -low / SCALE, stand=lambda x, z: 0.0,
                               soft=scenery_kinds.soft_of(False), authored=lambda x, z: low / SCALE)
                got = (out, max(max(xs) - min(xs), max(zs) - min(zs)), max(ys) - low)
        _SEA_ROCK[work] = got
    return _SEA_ROCK[work]


def area_things(models, row):
    """R1, the pool's last tier: what a model of the map's own Let's Go area holds that a fill can take, as the model itself
    has it at its table root (its trees, signs and fences, its boulders; a notice board is no sign, as on every map): read
    from the game's file and the table alone, so it is the same whichever maps a run makes. Read once per process and model."""
    key = (row['area'], row['model'], (row['root'][0], row['root'][1]))
    if key not in _AREA_THINGS:
        got = shared_things(key)
        if got is not None:
            _AREA_THINGS[key] = got
            return got
        ckey = (row['area'], row['model'], (row['root'][0], row['root'][1], SCALE), None)   # the cache key's last place is the lane (none here)
        fresh = ckey not in models.cache
        light = not fresh and models.light(models.cache[ckey])
        parts = models.aparts(models.get(*ckey))
        boards = area_rules.notice_boards(parts)
        parts = [p for p in parts if p['key'] not in boards]
        _AREA_THINGS[key] = ([t for t in area_rules.things(parts) if t['kind'] in FILL_KINDS], area_rules.boulders(parts))
        if fresh:
            del models.cache[ckey]      # only its fill things are kept: a model read for this alone is not held (the run's memory)
        elif light:
            models.lighten(models.cache[ckey])      # a stand-in candidate's model (candidates) stays light
        share_things(key, _AREA_THINGS[key])
    return _AREA_THINGS[key]


def sunken_holes(mid, fm, grid, holes, res, bridge_cells, entries, out, log):
    """route23-sign-hole: at a sign's seat, a sample the map's written scenes draw only well under its walking height, beside one the game draws, is a square pit
    (Route 23's sign at the gate): `holes` with those samples added (terrain.sunken_samples). Only a sign's cell: elsewhere a low patch can be a cliff's foot,
    which game ground at the walking height would cover. Outdoor maps drawn from the models only."""
    faces = [(mat, tri) for e in entries if not e.get('building')
             for _, mat, tri in world_fit.glb_triangles(os.path.join(out, os.path.basename(e['path'])), materials=True)]
    signs = {tuple(s['at']) for s in fm.get('signs', [])} | {tuple(p['at']) for p in fm.get('props', []) if p.get('kind') == 'sign'}
    sunk = terrain.sunken_samples(grid, holes, faces, res, lambda x, z: (x, z) in signs and fm['tiles'][z][x] != 'W' and (x, z) not in bridge_cells)
    if not sunk:
        return holes
    log(f'{mid}: {len(sunk)} sample(s) drawn only under their walking height beside a hole, drawn by the game: cells {sorted({(i // res, j // res) for i, j in sunk})[:12]}')
    return [[v or (i, j) in sunk for i, v in enumerate(row)] for j, row in enumerate(holes)]


def ground_cut_holes(md_list, mark_holes, walk_holes):
    """The samples (i, j) that are a hole only by a rule of the ground (rule D's marked samples, rule W's walk holes) and where no model has a hole
    of its own: the game draws the ground there, Let's Go's is there (the lane census asks for ground the MODEL lacks, `lane_census` `drawn`)."""
    cut = {(i, j) for j, row in enumerate(mark_holes) for i, on in enumerate(row) if on} | set(walk_holes)
    return {(i, j) for i, j in cut if not any(md['holes'][j][i] for md in md_list)}


def lane_census(mid, fm, table, rail_fenced, holes, res, log=print, filled=(), drawn=frozenset()):
    """R17, the lane map's census (design/LOOK-route17-sparse.md section 8 step 3), exact, cell by cell: every rail cell FireRed gives the
    lane (lane_fit.rail_cells: a cell FireRed blocks by its collision beside one ridden on, not water, a tree or a sign) has a fence drawn on it (a kept fence piece of the model, or the fence fill the design gives a rail cell the model leaves bare, LOOK-route17-sparse 4.3: `filled`, the cells a fence fill is written on), and every lane cell
    (one rides on it, `lane_fit.rides`, between its row's two rails, `lane_fit.rail_table`) has the model's own ground under each of its height samples (no hole).
    The only cells let off are the ones the map's MAPS row names with its measured reason (a data reason, not a decomp one): `lane_no_fence` and `lane_no_ground`, each
    {(x, z): why}. Any other cell that misses stops the import with a RuntimeError that lists the cells (each one is said in the log first,
    under the prefix `lane census REPORT`).
    `drawn` (line-import-route17): the samples (i, j) that are a hole only because a rule of the ground cut it (rule W's walk holes, rule D's cut mark),
    where the model has ground of its own: the game draws its own ground there, Let's Go's is not missing, so they are no miss. A sample the model
    has no ground under at all is a miss whatever those rules did. A cell let off by name must still be a hole of the map (as before), so the stale check
    reads every hole, the drawn ones too."""
    row = MAPS.get(mid, {})
    let_fence, let_ground = dict(row.get('lane_no_fence', {})), dict(row.get('lane_no_ground', {}))
    rails = fm['rails']
    lane_cells = {(x, z) for z in range(len(fm['tiles'])) for x in range(table[z][0] + 1, table[z][1]) if lane_fit.rides(fm, x, z)}
    bare_all = {(x, z) for x, z in lane_cells if any(holes[z * res + j][x * res + i] == '1' for j in range(res) for i in range(res))}
    bare = {(x, z) for x, z in lane_cells if any(holes[z * res + j][x * res + i] == '1' and (x * res + i, z * res + j) not in drawn for j in range(res) for i in range(res))}
    fenced = set(rail_fenced) | set(filled)
    no_fence = sorted(set(rails) - fenced - set(let_fence))
    no_ground = sorted(bare - set(let_ground))
    stale = sorted((set(let_fence) - set(rails)) | (set(let_fence) & fenced) | (set(let_ground) - bare_all))
    log(f"{mid}: lane fit: rail cells {len(rails)}, with a fence {len(set(rails) & fenced)}, let off by name {len(let_fence)}; "
        f"lane cells {len(lane_cells)}, with model ground {len(lane_cells - bare)}, let off by name {len(let_ground)}")
    report = []
    if no_fence:
        report.append(f"{len(no_fence)} rail cell(s) with no fence {[list(c) for c in no_fence]}")
    if no_ground:
        report.append(f"{len(no_ground)} lane cell(s) with no Let's Go ground {[list(c) for c in no_ground]}")
    misses = len(report)
    if stale:      # a name too many takes nothing away from the map: said, never a stop (12-21: it stopped a whole import after #1428 closed 21 of the holes)
        report.append(f"{len(stale)} cell(s) let off in MAPS that do not miss (take them out) {[list(c) for c in stale]}")
    for line in report:
        log(f"{mid}: lane census REPORT: {line}")
    if misses:
        raise RuntimeError(f"{mid}: the lane census failed: " + '; '.join(report))
    return report


def lane_fence_drawn(heights):
    """The cells a fence is written on for the lane census: the fence fills that are drawn, and the fence plan's own cells (fences-one-rule: the height
    file's `fence`, fence_apply.claim), where the plan takes the model's pieces away, lays its own runs and no fill is made."""
    return ({tuple(f['cell']) for f in heights['fill'] if f['kind'] == 'fence' and f.get('drawn')}
            | {tuple(c) for c in heights.get('fence', [])})


def door_panel_entry(mid, jobs, models, out, log, fm):
    """find-building-doors-black-holes: the door panels of a map's drawn buildings, as ONE scene of the map (a closed door, laid still on its
    doorway: the kit's own doors are still too). Let's Go sets each door from its placement file (door_panels): a door belongs to the doorway
    of the building's model whose frames hold it, one doorway to one door (door_panels.pair), and stands at its own point in the model's units.
    THE ONE rule for every map: the maps made here and the released ones (`add_door_panels`) both come through this function.
    `jobs`: (rec, door, groot, dy, fit, cell): the building's model, its drawn door, the transform the building's vertices got on the map (`groot`
    = (x, z, scale): cell = groot[:2] + scale * model unit; the height is scale * model height + dy), the building's fit along one axis (`fit`:
    (kx, kz, ux, uz), place_building's D-595 `axis` about its door face (ux, uz) in model units, as scene_convert's pin draws the building; None
    for a building at one scale), and the entry's tiles the door opens (its `cells`, every warp cell of the entry, whole cells, none averaged or
    rounded). `fm` is the map's world data. A door of a building fitted along one axis is fitted with it (BUG-b7ca2646: Celadon's Dept. Store,
    two houses and hotel, Saffron's Gym and fan club, Route 8's hut, the Safari Zone's Center had no panel): its point and its own scale are the building's.
    Returns (the scene's manifest entry or None, a report: the frames of the models read that no instance fits, the instances no frame takes,
    `not_drawn` (kept empty, so a map's report keeps its shape: since BUG-b7ca2646 no drawn door is left without its panel for its building's fit),
    `no_doorway`: the entries on a building with no doorway of its own (world_fit.MADE_FRONT: the middle of its front wall), which get no panel,
    `no_firered_door`: the entries whose Let's Go door pairs but where FireRed draws no door (no cell of
    the entry is a door FireRed animates: a cave door, an arrow warp), which get no panel, and `doors`: one record per panel, each at a door
    FireRed animates (door_panels.door_sound: MB_WARP_DOOR and a metatile of the door table of field_door.c): its `cells` (the warp cells of its
    entry at which FireRed animates the door, none averaged or rounded: a gate's two cells are one record, the panel one node; a cell of it that
    is no door is in `not_animated`), the `facing` step out of it, its `box` (`lo`, `hi`: the panel's box on the map, x, height, z in cells),
    `sliding` (DOOR_SOUND_SLIDING) or hinged, its `node` (the glTF node number in the scene's file that holds the panel: glb_merge.merge) and
    its `root` (its place among the scene's top nodes, the order a loader makes them in).) One door is one panel: two entries drawn at two
    frames of one doorway at one place (door_panels.doorways) share its panel and its record, which has the cells of both."""
    by_rec = {}
    drawn_at = set()
    for job in jobs:
        key = (door_key(job[0], job[1]), tuple(job[2]))
        if key in drawn_at:      # one panel per drawn door: a door given twice at one place would stand doubled
            raise door_panels.DoorPanelBug(f"{mid}: the door {job[1]['node']} of {job[0]['name']} is given two panels at one place")
        drawn_at.add(key)
        by_rec.setdefault(id(job[0]), (job[0], []))[1].append(job)
    sources = {}
    records = {}      # the door record of each point of `sources`, in the same order
    rep = dict(paired=0, frames_without=[], instances_without=[], not_drawn=[], doors=[], not_animated=[], no_firered_door=[], no_doorway=[])
    panel_of = {}     # one door, one panel: (the building's model, its place, the door instance) -> the panel's record
    for rec, items in by_rec.values():
        insts = models.door_instances_of_model(rec['name'])
        door_models = {n: models.door_model(mid, n) for n in sorted({i['model'] for i in insts})}
        centre = {n: dm['centre_x'] for n, dm in door_models.items()}
        depth = {n: (dm['bounds'][0][2], dm['bounds'][1][2]) for n, dm in door_models.items()}      # the door's own depth from its origin (model units)
        frames = [door_panels.frame_raw(d, (rec['root'][0], rec['root'][1], SCALE)) for d in rec['doors']]
        pairs, without_instance, without_frame = door_panels.pair(frames, insts, centre, depth)
        # BUG-268a6413: a door Let's Go sets with no doorway of its own (instance_doors) that a building was placed by is that building's panel.
        set_alone = {d['instance'] for _, d, *_ in items if d.get('instance') is not None}
        rep['frames_without'] += [[rec['name'], [round(c, 2) for c in rec['doors'][i]['centre']]] for i in without_instance]
        rep['instances_without'] += [[rec['name'], insts[i]['model'], round(insts[i]['x']), round(insts[i]['z'])] for i in without_frame if i not in set_alone]
        by_frame = dict(pairs)
        for _, d, groot, dy, fit, cells in items:
            made = None
            if d['node'].startswith(world_fit.MADE_FRONT):      # the building has no doorway of its own: no frame a panel could hang in
                # BUG-437c91de: a way in the block step opened on a building with no doorway there takes the town's own house door, on the front of its
                # wall (rule d). Any other building's front stays as the model has it.
                if d.get('leaf') and d['opening'] == 'down':
                    house = rec['name'].split('_')[0] + '_door01'
                    made = next((k for k, i in enumerate(insts) if i['model'] == house), None)
                if made is None:
                    rep['no_doorway'].append([rec['name'], [list(c) for c in cells]])
                    continue
            alone = made if made is not None else d.get('instance')
            if made is None and alone is not None and (alone not in without_frame or insts[alone]['model'] != d['node']):
                raise door_panels.DoorPanelBug('the door %s of %s at %s is no door instance without a frame of its zone' % (d['node'], rec['name'], d['centre']))
            # the door the building was fitted with is a copy of the model's own (the same node, middle and box)
            fi = None if alone is not None else next((i for i, dd in enumerate(rec['doors']) if dd['node'] == d['node'] and tuple(dd['centre']) == tuple(d['centre']) and tuple(dd['bbox']) == tuple(d['bbox'])), None)
            if fi is None and alone is None:
                raise door_panels.DoorPanelBug('the door %s of %s at %s is on none of the model\'s doorway frames' % (d['node'], rec['name'], d['centre']))
            if alone is None and fi not in by_frame:
                continue
            which = alone if alone is not None else by_frame[fi]
            inst = insts[which]
            # FireRed first: a panel only where FireRed draws a door, which is where it animates one (MB_WARP_DOOR with a metatile of its door
            # table: door_panels.door_sound; every warp door of the world data has one). An entrance FireRed draws open (a cave door such as
            # Cerulean's bike shop or Route 2's gates, an arrow warp such as a back door) gets no closed panel: Let's Go's doorway stays open,
            # as FireRed's, and he never walks through a shut door.
            sound, animated, still = door_panels.entry_door_sound(fm, cells)
            if sound is None:
                rep['no_firered_door'].append([rec['name'], [list(c) for c in cells]])
                continue
            rep['not_animated'] += [list(c) for c in still]
            door_panels.check_rotation(inst)
            facing, sliding = list(door_panels.OUT_STEP[d['opening']]), sound == 'sliding'
            panel = (id(rec), tuple(groot), dy, fit, which, None if made is None else tuple(d['centre']))
            if panel in panel_of:      # another frame of the same doorway, drawn for another entry at the same place: the one panel opens for both
                record = panel_of[panel]
                if (record['facing'], record['sliding']) != (facing, sliding):
                    raise door_panels.DoorPanelError('%s: one door of %s is opened by entries that face %s and %s, sliding %s and %s'
                                                     % (mid, rec['name'], record['facing'], facing, record['sliding'], sliding))
                record['cells'] += [list(c) for c in animated if list(c) not in record['cells']]
                continue
            sk = groot[2]
            dm = models.door_model(mid, inst['model'])
            if made is not None:
                # the door's bottom middle on the wall's foot, its face 0.03 cells proud of the wall's front
                (lo_x, lo_y, _), (hi_x, _, hi_z) = dm['bounds']
                scale = tuple(sk / SCALE * c for c in inst['scale'])
                face_x, face_z = world_fit.door_face(d)
                face_x, face_z = groot[0] + sk * (face_x - rec['root'][0]) / SCALE, groot[1] + sk * (face_z - rec['root'][1]) / SCALE
                point = (face_x - scale[0] * dm['unit'] * (lo_x + hi_x) / 2, round(sk / SCALE * d['foot'] + dy - scale[1] * dm['unit'] * lo_y, 3),
                         face_z + 0.03 - scale[2] * dm['unit'] * hi_z, scale)
            elif fit is None:
                point = (groot[0] + sk * inst['x'], round(sk * inst['y'] + dy, 3), groot[1] + sk * inst['z'], tuple(sk / SCALE * c for c in inst['scale']))
            else:
                # the building's fit along one axis (scene_convert's pin: model x' = ux + kx * (x - ux), z' = uz + kz * (z - uz)) moves the door's
                # origin and scales the door along the same axes
                kx, kz, ux, uz = fit
                point = (groot[0] + sk * (ux + kx * (inst['x'] - ux)), round(sk * inst['y'] + dy, 3), groot[1] + sk * (uz + kz * (inst['z'] - uz)),
                         tuple(sk / SCALE * c * k for c, k in zip(inst['scale'], (kx, 1.0, kz))))
            sources.setdefault(dm['file'], []).append(point)
            rep['paired'] += 1
            lo, hi = [[round(p + sc * dm['unit'] * b, 3) for p, sc, b in zip(point[:3], point[3], bound)] for bound in dm['bounds']]
            panel_of[panel] = dict(cells=[list(c) for c in animated], facing=facing, sliding=sliding, box=dict(lo=lo, hi=hi))
            if dm.get('leaves'):      # the door model has a motion file: the panel's leaves move as it moves them (door_panels.motion); else one piece, as before
                panel_of[panel].update(leaves=json.loads(json.dumps(dm['leaves'])), length=dm['length'])
            records.setdefault(dm['file'], []).append(panel_of[panel])
    path = os.path.join(out, '%s_doors.glb' % mid)
    log(f"{mid}: door panels: {rep['paired']} set, {len(rep['frames_without'])} doorway frame(s) with no door instance, "
        f"{len(rep['instances_without'])} door instance(s) with no frame, {len(rep['not_drawn'])} not drawn, "
        f"{len(rep['no_firered_door'])} left open (FireRed draws no door there)")
    if not sources:
        if os.path.exists(path):
            os.remove(path)
        return None, rep
    nodes_of = glb_merge.merge(sorted(sources.items()), path)
    root = 0      # the scene lists the panels' nodes in the order merge made them: a panel's place in that list is its `root`
    for (file, _), nodes in zip(sorted(sources.items()), nodes_of):
        for record, node in zip(records[file], nodes):
            rep['doors'].append(dict(record, node=node, root=root))
            root += 1
    rep['doors'].sort(key=lambda r: r['cells'])
    return dict(path='letsgo/%s' % os.path.basename(path), source="placement.gfpak door instances on the buildings' doorways (find-building-doors-black-holes)",
                sha256=hashlib.sha256(open(path, 'rb').read()).hexdigest(), doors=True), rep


def shared_panel_job(meet_jobs, own, keep, mid, entry):
    """The panel job of an entry whose own door `own` (model record, door) is on a building already placed for another entry: that building's
    placement (the entry's own door on it). The building was put in `placed_buildings` and `meet_jobs` by the same two statements, so it always has
    one; if it has none the import stops, naming the entry: a door with no panel is never left silently."""
    host = next((j for j in meet_jobs if j[1] is own[0] and keep & set(j[0]['keep'])), None)
    if host is None:
        raise door_panels.DoorPanelBug('%s: the door %s of %s (entry %s) is on a building already placed, but that building has no placement' % (mid, own[1]['node'], own[0]['name'], list(entry['at'])))
    return (host[0], own[0], entry, own[1])


def panel_jobs(placed):
    """door_panel_entry's jobs for the buildings of a map made here: `placed` = (pl, rec, entry, door) of each building drawn (and, for a
    building drawn once for several entries, the entry's own door on it)."""
    jobs = []
    for pl, rec, e, d in placed:
        k = pl['scale']
        sk = SCALE * k
        ux, uz = (pl['src'][0] - rec['root'][0]) / SCALE, (pl['src'][1] - rec['root'][1]) / SCALE
        # BUG-b7ca2646: a building fitted along one axis (D-595: place_building's `axis`, drawn by scene_convert's pin about its door face
        # (ux, uz)) has its door fitted the same way (door_panel_entry): (kx, kz, ux, uz); None for a building at one scale
        axis = pl.get('axis') or (1.0, 1.0)
        fit = (axis[0], axis[1], ux, uz) if axis != (1.0, 1.0) else None
        # the entry's warp cells (world_fit.entries: `cells`, a gate's two cells side by side) are whole cells (the world data indexes by them): the
        # entry's `at` is their mean (a half cell for a gate) and is not used here; a fraction in a cell is not rounded, the import stops naming it
        for cell in e['cells']:
            if len(cell) != 2 or any(not (isinstance(c, (int, float)) and math.isfinite(c) and c == int(c)) for c in cell):
                raise door_panels.DoorPanelError('the entry at %s of %s has a warp cell %s that is not a whole cell' % (list(e['at']), rec['name'], list(cell)))
        jobs.append((rec, d, (pl['dst'][0] - sk * ux, pl['dst'][1] - sk * uz, sk), pl['dy'], fit, tuple((int(c[0]), int(c[1])) for c in e['cells'])))
    return jobs


# The released importer's own numbers (tools/letsgo_released: PALLET, and each map's model in area02): the root every released map is made at.
RELEASED_ROOT = (-8.86, 0.09, 0.01)
RELEASED_MODEL = {'pallet': 'town001_00', 'route1': 'road001_00'}


def add_door_panels(out, mid, models, root, area, name, fm, log=print):
    """The doors of a map the released importer made (tools/letsgo_released: Pallet Town and Route 1, kept byte for byte): its buildings were
    moved by the fit (scenery.json fit.doors: the entry tile, the side it opens to and the move in cells of the building whose door
    opens there) and are not lifted (no FireRed ground): a door's frame is the model's own whose face, moved, lies on the entry's face, and its
    transform is the model's root plus that move. The scene is written by door_panel_entry, as for every map. A map whose ground is lifted
    (Route 1) with a door instance is named (DoorPanelError): released_door_panels then leaves it with no door panels."""
    mpath = os.path.join(out, 'scenery.json')
    manifest = json.load(open(mpath, encoding='utf-8'))
    entry = manifest[mid]
    if any(e.get('doors') for e in entry['scenes']):
        raise door_panels.DoorPanelError(f"{mid}: the manifest already holds a door scene for this map (the released importer starts its manifest empty "
                                         "on every run, so a second door scene means this step ran twice and would double the panels)")
    rec = models.get(area, name, (root[0], root[1], SCALE))
    jobs = []
    for fd in entry['fit']['doors']:
        want = world_fit.tile_face(fd['tile'], fd['opening'])
        match = [d for d in rec['doors'] if d['opening'] == fd['opening']
                 and [round(w - a, 3) for a, w in zip(world_fit.door_face(d), want)] == fd['move']]
        if len(match) != 1:
            raise door_panels.DoorPanelError('%s: the door at %s opening %s is on %d doorway frame(s) of %s' % (mid, fd['tile'], fd['opening'], len(match), name))
        jobs.append((rec, match[0], (rec['root'][0] + fd['move'][0], rec['root'][1] + fd['move'][1], SCALE), 0.0, None, (tuple(fd['tile']),)))
    if entry.get('ground') and models.door_instances_of_model(name):
        raise door_panels.DoorPanelError('%s: its ground is lifted and its zone holds doors: their height is not the model\'s' % mid)
    scene, rep = door_panel_entry(mid, jobs, models, out, log, fm)
    if scene:
        entry['scenes'].append(scene)
    if door_report_kept(scene, rep):
        entry['fit']['door_panels'] = rep
        json.dump(manifest, open(mpath, 'w'), indent=1)


def door_report_kept(scene, rep):
    """Whether a map's door report goes into its manifest entry (`fit.door_panels`): when the map has a door scene (its panels and records),
    or when its door step failed (`failed`, map_door_panels). A map with no panel keeps the entry it had without the door work, byte for
    byte: Setup's update remakes only the maps whose files change (the recipe rows name them), and every other map's entry must be what a
    whole import writes. The import log still has the map's door line (`door panels: N set, ...`)."""
    return bool(scene) or 'failed' in rep


def door_step(who, step, fn, log=print):
    """Review 12-14: no door step stops a map or the field stage. Runs `fn` (one door step of `who`, a map or every map) and returns (its value,
    None); on an error returns (None, why) after ONE plain line naming the step and the cause, and the map is made with no door panels (the
    game opens no door it has no record for). Only a DoorPanelBug (the importer's own wiring is wrong: door_panels.DoorPanelBug) and a
    MemoryError still stop."""
    try:
        return fn(), None
    except (door_panels.DoorPanelBug, MemoryError):
        raise
    except Exception as e:
        why = f"{type(e).__name__}: {e}" if str(e) else type(e).__name__
        log(f"door panels: {who}: {step} failed, so no door panels: {why}")
        return None, why


DOOR_PICTURES_ENV = 'FR3D_LETSGO_DOOR_PICTURES'


def door_pictures_dir(work):
    """Where the door pictures are READ from: the folder the run's parent exported them to (DOOR_PICTURES_ENV) when this is a part of that
    run (FR3D_LETSGO_FIELD_BASE) and the folder is there; else this process's own work\\tex\\doors. A part's work folder is its own, so
    the parent's folder is never the part's `work`; nothing is written into it from a part."""
    handed = os.environ.get(DOOR_PICTURES_ENV)
    if os.environ.get('FR3D_LETSGO_FIELD_BASE') is not None and handed and os.path.isdir(handed):
        return handed
    return os.path.join(work, 'tex', 'doors')


def export_door_pictures(romfs, work, log=print, parent=False):
    """find-building-doors-black-holes: the door models' pictures, exported once per RUN (door-pictures-once: the 12-21 import ran this step
    157 times, 442 s, once for the run and again in each of the 156 map processes). The run's `parent` clears what an outer run may have left
    in DOOR_PICTURES_ENV, exports, and names its folder there only when the step went through; a part process of that run
    (FR3D_LETSGO_FIELD_BASE) that finds the folder named reads it (door_pictures_dir) and exports nothing. A part whose parent's step failed,
    and a developer's single-map call, export into their own work folder as ever.
    A failure is one line; the run goes on and each map then says it has no door panels (door_panels.export_models names the failure)."""
    if parent:
        os.environ.pop(DOOR_PICTURES_ENV, None)
    elif door_pictures_dir(work) != os.path.join(work, 'tex', 'doors'):
        return
    texdir = os.path.join(work, 'tex', 'doors')
    _, why = door_step('every map', 'exporting the door pictures', lambda: door_panels.export_textures(romfs, texdir), log)
    if why is None and parent:
        os.environ[DOOR_PICTURES_ENV] = texdir



def map_door_panels(mid, placed, models, out, log, fm):
    """The door panels of a map made here (import_map): door_panel_entry over panel_jobs(placed), as a door step. (the scene's manifest entry or
    None, the report). On an error the map has no door scene (a file an earlier run left is removed) and its report is {'failed': why}."""
    got, why = door_step(mid, 'the door panels of the map', lambda: door_panel_entry(mid, panel_jobs(placed), models, out, log, fm), log)
    if why is None:
        return got
    path = os.path.join(out, '%s_doors.glb' % mid)
    if os.path.exists(path):
        os.remove(path)
    return None, dict(failed=why)


def released_cut_cards(out, models, log=print):
    """GRASS-TUFTS C: the grass cards of each released map's model files are cut as every other map's (gf2glb.recut_cards: the released importer
    has none of the card rules), from the model the map was made from. Run before the pictures are written again with their chains."""
    for mid in sorted(m for m, v in MAPS.items() if v.get('released')):
        rec = models.get('area02', RELEASED_MODEL[mid], (RELEASED_ROOT[0], RELEASED_ROOT[1], SCALE))
        for f in sorted(os.listdir(out)):
            if re.fullmatch(re.escape(mid) + r'_\d+\.glb', f):
                log(f'{f}: {gf2glb.recut_cards(os.path.join(out, f), rec["m"], rec["texdir"])} grass card material(s) cut from their own tufts')


RELEASED_FRAME = {'pallet': None, 'route1': 'pallet'}      # the map whose Let's Go frame a released map shares (tools/letsgo_released MAPS: frame_of)


def released_root(mid, fms):
    """c7f94c15: the root (tx, tz, scale) the released importer places `mid`'s model at: Pallet Town's own, a map that shares its frame at that root moved
    by FireRed's connection between them (letsgo_released.same_frame). Route 1's is not Pallet Town's: it lies 40 tiles north."""
    tx, tz, scale = RELEASED_ROOT[0], RELEASED_ROOT[1], SCALE
    frm = RELEASED_FRAME[mid]
    if frm is None:
        return (tx, tz, scale)
    tx, tz, scale = released_root(frm, fms)
    a, b = fms[frm], fms[mid]
    for c in a['connections']:
        if c['map'] != mid:
            continue
        ox, oz = {'up': (c['offset'], -len(b['tiles'])), 'down': (c['offset'], len(a['tiles'])),
                  'left': (-len(b['tiles'][0]), c['offset']), 'right': (len(a['tiles'][0]), c['offset'])}[c['direction']]
        return (tx - ox, tz - oz, scale)
    raise ValueError(f'{mid} is not connected to {frm}: no shared Let\'s Go frame')


def released_tree_doomed(parts, fm, ground, root=(0.0, 0.0, 1.0)):
    """relfit: which triangles of a released map's model are cut. `parts` are the model's parts (area_rules.model_parts) placed at `root` (tx, tz, scale: tiles), `fm` the
    map's walk file, `ground(x, z)` the map's ground where it is drawn. Every tree gives up the crown triangles low_crown_cut names, wherever its middle stands (trees cause
    D; the first design left a tree on a cell one walks on alone). Returns the predicate `doomed(tri)` that released_trees.cut_triangles takes. The FILE holds the model's own
    units (a tile is 100), so a triangle of the file is placed at `root` (x * scale + tx, y * scale, z * scale + tz) before it is looked for (c7f94c15: the keys were tiles and
    the file's triangles raw units, so nothing matched). A triangle is the same one when its middle and top agree to a thousandth of a tile."""
    tx, tz, s = root
    cut = {}
    for t in area_rules.things(parts):
        if t['kind'] != 'tree':
            continue
        for tri in area_rules.low_crown_cut(t['parts'], fm, ground):
            k = (sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3, max(v[1] for v in tri))
            cut.setdefault((round(k[0] * 20), round(k[1] * 20), round(k[2] * 20)), []).append(k)

    def doomed(tri):
        k = (sum(v[0] for v in tri) / 3 * s + tx, sum(v[2] for v in tri) / 3 * s + tz, max(v[1] for v in tri) * s)
        b = (round(k[0] * 20), round(k[1] * 20), round(k[2] * 20))
        return any(abs(m[0] - k[0]) < 1e-3 and abs(m[1] - k[1]) < 1e-3 and abs(m[2] - k[2]) < 1e-3
                   for dx in (-1, 0, 1) for dz in (-1, 0, 1) for dy in (-1, 0, 1) for m in cut.get((b[0] + dx, b[1] + dz, b[2] + dy), ()))
    return doomed


def released_tree_decide(fm, ground, root):
    """The released maps' tree cut on the file's own triangles (1.3.1; the model's triangles were looked for in the file by their place before, and the released
    importer's per-tree lift and fit made none of them agree: Route 1 kept every low leaf). `decide(tris)` takes a tree primitive's triangles in file units and
    returns a flag each, area_rules.low_crown_cut's rule on them: a triangle with a sample below head height over a cell one walks on, and a leaf card
    (a vertex-joined group of at most CARD_TRIANGLES) whole when any of its triangles is. `root` (tx, tz, scale) puts the file's units in tiles; `ground(x, z)`
    is the map's drawn ground. The trunk is another material (FieldObjectShader): it is not in the primitive."""
    tx, tz, s = root
    fm = area_rules.signs_kept(fm)      # a sign's cell takes no tree: the crown low over it goes as over a walked cell

    def decide(tris):
        world = [tuple((v[0] * s + tx, v[1] * s, v[2] * s + tz) for v in t) for t in tris]
        hit = []
        for tri in world:
            g = ground(sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3)
            hit.append(any(area_rules.walkable(fm, sx // world_fit.SUB, sz // world_fit.SUB) for sx, sz in world_fit.low_samples(tri, g)))
        group = area_rules._vertex_groups(world)
        size = {}
        for gi in group:
            size[gi] = size.get(gi, 0) + 1
        taken = {gi for gi, h in zip(group, hit) if h and size[gi] <= area_rules.CARD_TRIANGLES}
        return [h or gi in taken for h, gi in zip(hit, group)]
    return decide


def released_tree_cut(out, models, fms, log=print):
    """relfit (BUG-c7f94c15): the trees of each released map get the low-crown cut every other map's trees have (area_rules.low_crown_cut: the crown
    triangles below head height over a cell one walks on), taken out of the file's index buffers (released_trees.cut_triangles); nothing else of the files
    changes. Measured where the tree is drawn, on the map's own ground (<map>_height.json). No scale or move: the cut alone. Which triangles: released_tree_doomed."""
    import released_trees
    for mid in released_trees.released_ids(MAPS):
        for line in tree_cut_one(out, models, fms, mid):
            log(line)


def released_bank_end(out, log=print):
    """pallet-bank-end (row pallet-bank-end-is-square-to-the-lip, 1.3.2): Pallet Town's bank ends in a piece cut a step under the lip beside it, its toe slanted, which showed
    as a torn corner. The end piece (found by place: bank_end.PALLET_END) is matched to the lip and its toe squared, on copies of its vertices, in pallet_0.glb; every other byte of the
    released files stays."""
    import bank_end
    path = os.path.join(out, 'pallet_0.glb')
    if not os.path.exists(path):
        return
    old = open(path, 'rb').read()
    new = bank_end.square_glb(old, **bank_end.PALLET_END)
    if new != old:
        glb_stage.put(path, new)
        log('pallet_0.glb: the bank end piece matched to the lip and its toe squared')


def released_shared_rock(out, fms, log=print):
    """kanto-steps: Pallet Town and Route 1 are made by the released importer, so the one height for a shared border (`level_shared_rock`) is given to
    Route 1's height file after it: its blocked border cells take Pallet's. Nothing else of the released files changes."""
    paths = [os.path.join(out, mid + '_height.json') for mid in ('route1', 'pallet')]
    if not all(os.path.exists(p) for p in paths):
        return
    mine, theirs = (json.load(open(p, encoding='utf-8')) for p in paths)
    if level_shared_rock(fms['route1'], mine['grid'], mine['res'], fms, {'pallet': theirs}, log=log):
        with open(paths[0] + '.part', 'w', encoding='utf-8') as f:
            json.dump(mine, f)
        glb_stage.again(os.replace, paths[0] + '.part', paths[0])


def released_tree_cut_in_workers(out, romfs, work, fms, log=print):
    """released_tree_cut with each released map cut by a worker process (par.run_ordered; each its own files, over a work folder of its own, taken away
    again), the lines said here in the maps' order: the same files as one after another. Not a root of the released cache's key: the key is the cut's code
    (released_tree_cut and tree_cut_one), not how many processes run it."""
    import released_trees
    mids = list(released_trees.released_ids(MAPS))
    try:
        done = par.run_ordered(_tree_unit, [(out, mid) for mid in mids], initializer=_tree_start, initargs=(romfs, work, {mid: fms[mid] for mid in mids}))
    finally:
        for f in glob.glob(os.path.join(glob.escape(work), 'treecut-*')):
            shutil.rmtree(f, ignore_errors=True)
    for lines in done:
        for line in lines:
            log(line)


def tree_cut_one(out, models, fms, mid):
    """The cut of one released map's tree files (released_tree_cut's step): the lines it says, in the order it writes."""
    import released_trees
    lines = []
    root = released_root(mid, fms)
    hj = json.load(open(os.path.join(out, mid + '_height.json'), encoding='utf-8'))
    ground = lambda x, z, hj=hj: terrain.sample(hj['res'], hj['grid'], x, z)
    decide = released_tree_decide(area_rules.with_beyond(fms[mid], fms), ground, root)      # neighbour-crowns: Pallet's trees over Route 21
    for f in sorted(os.listdir(out)):
        if re.fullmatch(re.escape(mid) + r'_\d+\.glb', f):
            path = os.path.join(out, f)
            before = open(path, 'rb').read()
            after = released_trees.cut_by_primitive(before, decide)
            if after != before:
                glb_stage.put(path, after)
                lines.append(f'{f}: crown triangles below head height over a cell one walks on cut away (relfit)')
    return lines


_TREE_RUN = None      # a tree-cut worker's own Models and the released maps' rows


def _tree_start(romfs, work, fms):
    global _TREE_RUN
    own = os.path.join(work, 'treecut-%d' % os.getpid())
    os.makedirs(own, exist_ok=True)      # Models.get writes the model's file there
    _TREE_RUN = (Models(romfs, own), fms)


def _tree_unit(unit):
    out, mid = unit
    return tree_cut_one(out, _TREE_RUN[0], _TREE_RUN[1], mid)


def released_door_panels(out, models, fms, log=print):
    """The door panels of each released map (add_door_panels), each a door step of its own: a map whose step fails keeps its entry as the
    released importer wrote it (no door scene, no records) and the next map is still done."""
    for mid in sorted(m for m, v in MAPS.items() if v.get('released')):
        door_step(mid, "the released map's door panels",
                  lambda: add_door_panels(out, mid, models, RELEASED_ROOT, 'area02', RELEASED_MODEL[mid], fms[mid], log=log), log)


def stand_ladders_north(mid, md, lads, moves, cave_warps, log, ladder_keep, ladders_kept):
    """MC-3 with D-1353, on a floor the plan laid: each paired ladder moves to the north edge of its warp cell, clear of the body that stands there. The model's
    own openings are cut away with its floor, so none goes with it."""
    for i, (cell, (dx, _)) in sorted(moves.items()):
        x, z = cave_plan.ladder_place(cell, stand_in.LADDER_SIZE[1])
        dz = z - lads[i]['centre'][1]
        for p in lads[i]['parts']:
            md['shift'][p['key']] = (dx / SCALE, dz / SCALE)
            ladder_keep.add(p['key'])
        to = next(m for c, m in cave_warps if c == cell)
        ladders_kept.append(dict(warp=list(cell), to=to, move=[round(dx, 3), round(dz, 3)], model=md['row']['model'], opening_moved=False))
        log(f'{mid}: ladder of {md["row"]["model"]} moved by ({dx:+.2f}, {dz:+.2f}) to the north edge of the warp {list(cell)} to {to} (MC-3, D-1353)')


def move_ladders_with_their_openings(mid, md, lads, moves, cave_warps, sruns, w, h, log, ladder_keep, ladders_kept, open_cells, ladder_cells, listed):
    """MC-3 and G4 (D-890): each ladder of `lads` is moved onto its warp cell (`moves`); a ladder that was set in an opening of the model's ground takes the
    opening with it (the one rule: area_rules.opening_samples), the old place is floor again; every ladder that was in an opening is in one after, or is
    listed (`listed`: cave_ladders_left.json). Changes `md` (shift, holes, open_cut) and the sets and lists it is given."""
    lefts, had_opening, claimed, moved_to, vacated = [], [], {}, {}, set()
    mres_, mtx, mtz = md['res'], md['root'][0], md['root'][1]
    for i, (cell, (dx, dz)) in sorted(moves.items()):
        for p in lads[i]['parts']:
            md['shift'][p['key']] = (dx / SCALE, dz / SCALE)
            ladder_keep.add(p['key'])
        to = next(m2 for c2, m2 in cave_warps if c2 == cell)
        # G4: a ladder is set in an opening of the model's ground. Moved onto its warp cell, a ladder that was in one takes the opening with it:
        # the model's ground is cut along the opening's own shape moved by the ladder's move (exact geometry, gf2glb.cut_outside_squares), the
        # samples whose middle lies in that moved shape are hole samples, and the old place is floor again like any other hole (plan_walk).
        # ONE rule, one fact: the opening a ladder is in is the one run of hole samples that holds a sample in its cell or the eight round it
        # (area_rules.opening_samples). Two such runs: the ladder's opening is not one fact, and the import stops here by name.
        if len(area_rules.opening_candidates(lads[i]['centre'], sruns, mres_)) > 1:
            raise ValueError(f'{mid}: G4 ladder {list(cell)} touches more than one opening of the model: its opening is not one fact')
        run = area_rules.opening_samples(lads[i]['centre'], sruns, mres_)
        left = area_rules.left_its_opening(run, cell, mres_)
        had_opening.append((i, cell, run is not None))
        ladders_kept.append(dict(warp=list(cell), to=to, move=[round(dx, 3), round(dz, 3)], model=md['row']['model'], opening_moved=left))
        if left:
            # One opening goes with one ladder: a second ladder that stands in the same run would cut the same shape again at another move.
            if id(run) in claimed:
                raise ValueError(f'{mid}: the ladders at {list(claimed[id(run)])} and {list(cell)} both stand in one opening of the model: it cannot move with both')
            claimed[id(run)] = cell
            vacated |= run
            squares = area_rules.shifted_squares(run, mres_, dx, dz)
            # The cut is made in the model's own units: tile = model * SCALE + root (the exact values of those floats).
            fs, fx, fz = Fraction(SCALE), Fraction(mtx), Fraction(mtz)
            md.setdefault('open_cut', []).extend(((x0 - fx) / fs, (x1 - fx) / fs, (z0 - fz) / fs, (z1 - fz) / fs) for x0, x1, z0, z1 in squares)
            inside = area_rules.samples_inside(squares, mres_, w, h)
            for si, sj in inside:
                md['holes'][sj][si] = True
                open_cells.add((si // mres_, sj // mres_))
            moved_to[cell] = inside
            log(f'{mid}: G4 OPENING MOVED WITH ITS LADDER: ladder {list(cell)} to {to} ({floor_way(mid, to)}) moved ({dx:+.2f}, {dz:+.2f}), {len(squares)} sample(s) of opening')
        else:
            ladder_cells |= {(cell[0] + a, cell[1] + b) for a in (-1, 0, 1) for b in (-1, 0, 1)}
        log(f'{mid}: ladder of {md["row"]["model"]} moved by ({dx:+.2f}, {dz:+.2f}) onto the warp {list(cell)} to {to} (MC-3)')
    # G4 after the move: every ladder that was set in an opening is set in one still (the list of those that are not is empty, and kept as a check)
    # The old place of each moved opening is floor again (plan_walk), so it is not an opening after the move: the runs are read without it, except
    # the samples the moved shapes took over.  md['holes'] itself is left as it is.
    gone = vacated - set().union(*moved_to.values())
    after = [[v and (i, j) not in gone for i, v in enumerate(row)] for j, row in enumerate(md['holes'])]
    nruns = area_rules.hole_sample_runs(after, mres_)
    for i, cell, had in had_opening:
        # A ladder that was in an opening is in one still; one that took its opening along is in a run that holds every sample of the moved shape.
        # A ladder that took its opening along stands in the run that holds the moved shape (the opening is the ladder's own; another hole of the
        # ground near the warp cell is not its opening); any other ladder stands in the one opening round its warp cell.
        if cell in moved_to:
            now = next((r for r in nruns if r & moved_to[cell]), None)
        else:
            now = area_rules.opening_samples((float(cell[0]), float(cell[1])), nruns, mres_)
        # Every other opening of the ground round the warp cell is named (tiles of its samples, how many samples), so it can be read against FireRed's own cell.
        for other in area_rules.opening_candidates((float(cell[0]), float(cell[1])), nruns, mres_):
            if other is not now:
                tiles = sorted({(si // mres_, sj // mres_) for si, sj in other})
                log(f'{mid}: G4 another hole of the ground round the warp {list(cell)}: {len(other)} sample(s) in tiles x {tiles[0][0]}..{max(t[0] for t in tiles)}, z {min(t[1] for t in tiles)}..{max(t[1] for t in tiles)}')
        why = None
        if had and cell in moved_to and not moved_to[cell]:
            why = 'the moved shape holds no sample of the ground'
        elif had and now is None:
            why = f'no one opening at the warp cell ({len(area_rules.opening_candidates((float(cell[0]), float(cell[1])), nruns, mres_))} runs round it)'
        elif had and cell in moved_to and not moved_to[cell] <= set(now):
            why = f'{len(moved_to[cell] - set(now))} of {len(moved_to[cell])} samples of the moved shape are not in the opening at the warp cell'
        if why:
            lefts.append(dict(floor=mid, warp=list(cell), way=floor_way(mid, next(m2 for c2, m2 in cave_warps if c2 == cell)), moved=0.0, why=why))
    log(f'{mid}: G4 {sum(1 for _, _, h_ in had_opening if h_)} of {len(lads)} ladder(s) set in an opening before; {len(lefts)} without one after')
    area_rules.check_left_openings(mid, lefts, listed)


def map_seams(mid, fm, rows):
    """The seams of each row's model of a map (area_rules.band_seams), as import_map has them. R17: no model draws across the end of a lane map (Route 16's road ran
    22 rows over Route 17's): its things and ground stop at the edge. And a lane map's own model stops at its ends: lane_fit lays its road end to end on the map's
    rows, and past them the neighbours' models draw."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    seams = area_rules.band_seams([r['band'] for r in rows], w, h)
    for c in fm['connections']:
        if bool(MAPS.get(c['map'], {}).get('lane')) != bool(MAPS.get(mid, {}).get('lane')):
            edge = dict(up=(-0.5, max), down=(h - 0.5, min), left=(-0.5, max), right=(w - 0.5, min))[c['direction']]
            for sm in seams:
                sm[c['direction']] = edge[1](sm[c['direction']], edge[0]) if c['direction'] in sm else edge[0]
    return seams


@step_clock.tally('paired doors')
def paired_doors(models, maps, mid):
    """The own building of each entry of an outdoor map, from the world table, the plan and Let's Go's files alone: {entry tile: (the plan row, the node of the door
    Let's Go draws for it)}, by the fit import_map makes for that map (world_fit.fit_moves over each row's model, the entries of that row's band). No other
    map's result is read, so the answer is the same on a first install, in any order the maps are made, and whatever scenery.json holds (BUILDING-BACKS-1221 B4).
    A map with no row, or a cave, has none."""
    rows = plan().get(mid)
    fm = maps.get(mid)
    if not rows or fm is None or any(r['cave'] for r in rows):
        return {}
    quiet = lambda *a, **k: None      # noqa: E731
    seams = map_seams(mid, fm, rows)
    entries = [e for e in world_fit.entries(fm, maps) if e['map'] not in HARBOURS]
    first = {id(e): next((k for k, sm in enumerate(seams) if not area_rules.beyond(sm, *e['at'])), None) for e in entries}
    found = {}
    for k, r in enumerate(rows):
        mine = [e for e in entries if first[id(e)] == k]
        if not mine:
            continue
        root = (r['root'][0], r['root'][1], SCALE)
        lane_map = dict(fm, ends=lane_fit.ends(fm, maps)) if MAPS.get(mid, {}).get('lane') else None
        fresh = (r['area'], r['model'], root, lane_map['id'] if lane_map else None) not in models.cache
        rec = models.get(r['area'], r['model'], root, lane=lane_map, log=quiet)
        _, fit = world_fit.fit_moves(rec['wparts'], fm, maps, mid, quiet, entry_list=mine, limit=PAIR_REACH, cave=False, spare=instance_doors(models, mid, rec, quiet), bars=house_bars(models, rec), own_buildings=OWN_BUILDINGS)
        for d_, tile in fit['paired']:
            found[tuple(tile)] = (r, d_['node'])
        if fresh:
            models.lighten(rec)      # (a model read here only for its pairing: its vertices are let go, as for a stand-in's candidate)
    return found


def stands_on_firered(md_list):
    """G3 (design family G): a map stands on FireRed's ground only where it has no model to draw it (SV-3). A route whose model does not step at FireRed's
    ledges wears the model's ground as a town does, and ledge_ground gives each ledge its drop (D-740)."""
    return not md_list


def cave_walk(fm, mid, md_list, w, h, res, own_grid, log):
    """D-1352: a model cave's walked height is the plan's (cave_plan.py), in place of walk_of_map's chain; the model gives each level its height. The cave's
    water rules (a terraced map's pools and falls) still lay the beds."""
    holes = [[all(md['holes'][j][i] for md in md_list) for i in range(w * res)] for j in range(h * res)]
    p = cave_plan.plan(fm, hint=lambda x, z: terrain.sample(res, own_grid, x, z), own=cave_plan.own_floor(None, res, own_grid, holes, 0.0),
                       up=cave_plan.up_ladders(fm))
    grid = (cave_plan.water_heights(fm, p, own_grid, res) if MAPS.get(mid, {}).get('terraced')
            else cave_plan.filled(cave_plan.grid_of(fm, p)))
    log(f"{mid}: the floor is the plan's: {len(set(p['level'].values()))} level(s) at {sorted(set(p['height']))}, {len(p['kept'])} cell(s) keep the model's floor (D-1352)")
    return dict(lost=(), band_residuals=None, bridge_o=0.0, deck_drawn={}, grid=grid, map_offset=0.0, own_grid=own_grid, res=res, reshaped=None,
                seam_grid=None, seam_walk=None, walk_holes=set(), plan=p)


def walk_of_map(fm, mid, maps, made, models, md_list, w, h, res, own_grid, cave, firered, north, sea_rule, later, log):
    """The walked height of a map (design family G, step 1; import_map's chain as it was): seam blend, soften, rules W and F, the levellings, ledges, borders,
    risers, stairs, sign beds, and which samples differ from the model's own ground (`reshaped`). Returns those values by name; `set_ground_down` then sets
    the ground down to the buildings once they are placed."""
    if cave and md_list:
        return cave_walk(fm, mid, md_list, w, h, res, own_grid, log)
    reshaped = None     # the samples where the ground the game stands on differs from the model's own, bar one level
    band_residuals = None      # D-1016 (b): the blend of the model's own ground, which its ground pieces in the band take too
    seam_walk = seam_low = None      # CE-3c, SF-9f: what the seams did to the walk and to the ground (seam_fields), a model-ground map's only
    seam_grid = None      # saffron-stairs-ramp: the same change, sample by sample (the height map less `without_seams`'), None where the map has no seam
    map_offset = 0.0
    deck_y, deck_drawn, deck_rows, deck_skip = {}, {}, {}, set()      # PIER-DECK-1221: the deck's samples, as the model has them and as drawn; the blend's depth at a deck border; the cells never eased
    walk_changed, walk_holes = set(), set()      # rule W: the samples (i, j) whose height it changed, and the walk holes
    lost = ()      # the walked cells no walk reaches (rule F); the model branch finds them
    bridge_o = 0.0      # CE-3: how far the bridge's geometry moves (tiles): the map's offset, never the ground's per-sample change (CE-3c: but what the seams did to the walk, on a model-ground map)
    if firered:
        res, new = terrain.firered_ground(fm['tiles'], 0.0, 8, south=({z for x, z, d in ledge_cells(fm) if d == (0, 1)} if north else None))  # 8 per tile: steep terrace faces
        offset, residuals = level_with_sea(fm, new, res, maps, made, log, later, sea_rule(True))      # no model, no deck
        bridge_o = offset
        new = [[round(v + offset, 3) for v in row] for row in new]
        blend_edges(fm, new, res, residuals, deck_rows=deck_rows)
        soften_edges(fm, new, res, maps, made, log=log)
        grid = new
        firered_levels(fm, grid, res, log)
        if settle_borders(fm, grid, res, maps, made, log=log, deck_skip=deck_skip)[0]:
            level_walkable(fm, grid, res, log=log)      # the inner rows follow the eased border
        if not cave:
            stairs_slope(fm, grid, res, log)
    else:
        # Rule W (vp-ground-walk-level, D-1273): a walked cell reads Let's Go's walk ground only (up-facing, not under its water), a gap takes the nearest
        # walk ground through walked cells and is a hole for the game. It runs after the choice of ground above (which reads the ledges as the model has them).
        # Rule F (vp-ground-drop, D-1287): ground the walk cannot reach (no warp or open border leads to it) stays Let's Go's for W, F and S-31.
        lost = ()
        decks = set()
        drop_step = None
        if not cave and not area_rules.harbour(fm) and mid not in HARBOURS:
            lost = area_rules.unreached(fm, maps)
            wcells = walk_ground.walk_cells(fm, skip=lost)
            decks = set().union(*(set(md.get('deck', ())) for md in md_list))
            drop_step = lambda g, fm=fm, wcells=wcells, decks=decks: drop_ground.apply(fm, g, res, wcells, keep=lambda i, j: (i, j) in decks)      # noqa: E731
            for md in md_list:
                wanted = [[walk_ground.sample_cell(i, j, res) in wcells for i in range(w * res)] for j in range(h * res)]
                walk = walk_ground.walk_grid(walk_ground.walk_tris(md['rec']['m'], md['root'], w, h), res, w * res, h * res, wanted,
                                             terrain.water_mask([md['rec']['m']], md['root'], w, h, res))
                own = lambda i, j, md=md: not area_rules.beyond(md['seam'], (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5)
                ch, ho = walk_ground.level(fm, md['grid'], res, walk, wcells, own=own, keep=lambda i, j, md=md: (i, j) in md.get('deck', ()))
                walk_changed |= ch
                walk_holes |= ho
            if walk_changed or walk_holes:
                own_grid = join_heights(md_list, res, w, h)
                log(f'{mid}: rule W: {len(walk_changed)} walked sample(s) read the walk ground instead of what lies over or under it, {len(walk_holes)} walk hole(s) the game draws')
        # S-1: a model's own ground is levelled to its neighbours like FireRed's (the same edge_level, the same
        # blend); S-2: its ledges are given FireRed's drop. Where that reshapes the ground, the model's ground is
        # taken away and the game draws the height map there (the holes below), one level kept as an offset.
        deck_y = {(j, i): own_grid[j][i] for (i, j) in decks}
        offset, residuals = level_with_sea(fm, own_grid, res, maps, made, log, later, sea_rule(False), decks=deck_y)
        deck_rows = {d: deck_level.deck_rows(fm, res, deck_y, d) for d in {c['direction'] for c, _, _, _ in deck_level.deck_pairs(fm, res, deck_y, maps, made)}}
        deck_skip = deck_level.deck_cells(fm, res, deck_y, maps, made)
        map_offset = offset
        grid = [[round(v + offset, 3) for v in row] for row in own_grid]
        level = [row[:] for row in grid]
        blend_edges(fm, grid, res, residuals, deck_rows=deck_rows)
        band_residuals = residuals
        soften_edges(fm, grid, res, maps, made, log=log)
        if drop_step is not None:
            dropped = drop_step(grid)      # rule F: a drop inside one FireRed level falls on FireRed's own wall, water or ledge
            if dropped:
                log(f'{mid}: rule F: {len(dropped)} walked sample(s) take the level of the part they join, the drop falls on FireRed\'s own wall, water or ledge')
        level_walkable(fm, grid, res, log=log, skip=lost)
        before_ledges = ledge_drops(fm, res, grid)
        ledge_ground(fm, grid, res, log, covered=covered_ledges(fm, md_list, grid, res))
        level_walkable(fm, grid, res, log=log, skip=lost)      # the ledge's own blend leaves a step beside it
        log_ledges(fm, before_ledges, ledge_drops(fm, res, grid), log)
        if settle_borders(fm, grid, res, maps, made, log=log, deck_skip=deck_skip)[0]:
            level_walkable(fm, grid, res, log=log, skip=lost)      # the inner rows follow the eased border
        if not cave:
            # GRID-EDGES-1221 part 2: a walked cell the levelling moved holds no step of the model's old bank inside it (a ramp, not a hump)
            straighten_risers(fm, grid, level, res, log=log, skip=lost, keep=(lambda i, j, decks=decks: (i, j) in decks) if decks else None, made=made)
            stairs_slope(fm, grid, res, log)
            # CE-3c, SF-9f (BUG-4952e9cf): what the seams did to the ground (WR-7's blend toward a lower or higher neighbour and the easing that
            # follows it), for the bridges and the area's sea, which are drawn from the model and move with the map as a whole (CE-3, SF-9e)
            still = without_seams(fm, level, res, drop=drop_step, skip=lost)
            seam_grid = [[a - b for a, b in zip(ra, rb)] for ra, rb in zip(grid, still)]
            seam_walk, seam_low = seam_fields(fm, seam_grid, res)
            if seam_walk is None:
                seam_grid = None      # (seam_fields: the seams did nothing)
            deck_drawn = {(j, i): round(y + map_offset + (seam_walk((i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5) if seam_walk else 0.0), 3) for (j, i), y in deck_y.items()}
        if not cave:
            sign_beds(fm, grid, res, log=lambda line: log(f'{mid}: {line}'))      # before `diff`: the model's own bed goes with the step (S-1)
        if not cave and not firered and fm.get('id') in BANK_TOWNS:      # D-1365: before `diff`, so the model's raised ground is bent down with it
            level_town_banks(fm, grid, res, [t for md in md_list for t in terrain.placed_triangles(md['rec']['m'], md['root'])], log=log)
        diff = [[abs(a - b) > 0.004 or (i, j) in walk_changed for i, (a, b) in enumerate(zip(ra, rb))] for j, (ra, rb) in enumerate(zip(grid, level))]      # rule W's change is a reshaping too
        if any(any(r) for r in diff):
            H_, W_ = len(diff), len(diff[0])
            reshaped = [[any(diff[jj][ii] for jj in range(max(0, j - 1), min(H_, j + 2)) for ii in range(max(0, i - 1), min(W_, i + 2)))
                         for i in range(W_)] for j in range(H_)]
    return dict(lost=lost, band_residuals=band_residuals, bridge_o=bridge_o, deck_drawn=deck_drawn, grid=grid, map_offset=map_offset, own_grid=own_grid, res=res, reshaped=reshaped, seam_grid=seam_grid, seam_walk=seam_walk, walk_holes=walk_holes)


def finish_walk(fm, grid, res, held, reshaped, wet_raised, cave, log):
    """THE LAST WRITER of a walked height (design family G): `level_walkable` once more over what the chain, the water rules and the buildings left, then
    the chain's own tail on what it moved (`straighten_risers`, `stairs_slope`). `held`: the cells it leaves alone (unreached ones and the buildings'
    aprons). A sample that moves (and its neighbours) joins `reshaped`, bar the cells the water pass draws itself. Returns `reshaped`. A cave's floor
    keeps its own levels (MC-10): nothing is done there. One later write stays, on hole samples only, where no cut can disagree: settle_bare_grid."""
    if cave:
        return reshaped
    was = [row[:] for row in grid]
    level_walkable(fm, grid, res, cap=TEAR_STEP, log=log, skip=held)
    if grid != was:
        straighten_risers(fm, grid, was, res, log=log, skip=held)
        stairs_slope(fm, grid, res, log)
    drawn = {(x, z) for x, z, _ in wet_raised or ()}
    moved = [(i, j) for j, row in enumerate(grid) for i, y in enumerate(row) if abs(y - was[j][i]) > 0.004 and (i // res, j // res) not in drawn]
    if moved:
        H_, W_ = len(grid), len(grid[0])
        reshaped = [row[:] for row in reshaped] if reshaped is not None else [[False] * W_ for _ in range(H_)]
        for i, j in moved:
            for jj in range(max(0, j - 1), min(H_, j + 2)):
                for ii in range(max(0, i - 1), min(W_, i + 2)):
                    reshaped[jj][ii] = True
    return reshaped


def finish_ground(fm, md_list, w, h, res, grid, map_offset, held, reshaped, own_grounds, gate_openings, cave, firered, log):
    """The end of the walked height, once a map, before any model is cut: the water rules' levels, the gate's floor, the pits in a building's own cells
    and the trenches in the path are written, then `finish_walk`, the last writer. Returns (`reshaped` with every sample those moved, the samples that
    are the game's to draw whatever the models have: the gate's floorless ones and a building's pits, the cells the water pass draws as
    [[x, z, level]]: those sunk under Let's Go's water, and every raised one of a cave or a FireRed-ground map, where nothing is laid).
    `map_offset`: the models' move onto the map."""
    forced, dry = set(), []
    wet_raised = None
    if md_list:
        wet_raised, dry = wet_rules.level_from_models(wet_map(fm.get('id'), fm), md_list, map_offset, grid, res, firered)
        if cave or firered:
            wet_raised, dry = wet_raised + dry, []
    if not cave and not firered and md_list:
        blank = lambda: [[False] * (w * res) for _ in range(h * res)]
        wrote = set()
        if gate_openings:
            stood = [terrain.stood_on(md['rec']['m'], md['root'], w, h, res, grid, md['offset'] + map_offset) for md in md_list]
            floored = lambda x, z: any(st[min(len(st) - 1, max(0, int((z + 0.5) * res)))][min(len(st[0]) - 1, max(0, int((x + 0.5) * res)))] for st in stood)
            for op_f, floor_f in gate_openings:
                laid = gate_opening.lay_floor(blank(), grid, op_f, floor_f, res, floored)
                forced |= laid
                log(f"{fm['id']}: a gate's opening: {len(laid)} floorless sample(s) between the posts are given the door cell's ground {floor_f:.2f} (CAVE-GATE-OPEN-1221)")
        for cells_f, floor_f in own_grounds:
            laid = area_rules.lay_own_ground(blank(), grid, res, cells_f, floor_f)
            if laid:
                forced |= laid
                log(f"{fm['id']}: a building's own cells: {len(laid)} sample(s) of a pit are given its floor {floor_f:.2f}")
        trench = area_rules.lay_trenches(fm, blank(), grid, res)
        if trench:
            log(f"{fm['id']}: a trench in the walked path: {len(trench)} sample(s) take the level beside it")
        pits = area_rules.lay_closed_pits(fm, blank(), grid, res)
        if pits:
            log(f"{fm['id']}: a closed pit of blocked cells (a moat round a hut): {len(pits)} sample(s) take the walked level round it")
        low = area_rules.lay_low_patches(fm, blank(), grid, res)
        if low:
            log(f"{fm['id']}: walked cells of one level lying low: {len(low)} sample(s) take the level's commonest height, the low ground beside them with them")
        arch = [[any(md['holes'][j][i] for md in md_list if md.get('holes')) for i in range(len(grid[0]))] for j in range(len(grid))]
        mouths_laid = area_rules.lay_cave_mouths(fm, blank(), grid, res, holes=arch)
        if mouths_laid:
            log(f"{fm['id']}: the way into a cave is one flat floor: {len(mouths_laid)} sample(s) take the level one leaves it from")
        wrote = forced | trench | pits | low | mouths_laid      # their samples are no hole: they are reshaped, and the model's ground is laid there
        wrote |= {(i, j) for x, z, _ in dry for j in range(z * res, (z + 1) * res) for i in range(x * res, (x + 1) * res)}
        if wrote:
            reshaped = [row[:] for row in reshaped] if reshaped is not None else blank()
            for i, j in wrote:
                reshaped[j][i] = True
    reshaped = finish_walk(fm, grid, res, held | area_rules.roofed_water(fm), reshaped, wet_raised, cave, log)
    if wet_raised is not None:
        wet_raised = [[x, z, round(terrain.sample(res, grid, x, z), 3)] for x, z, _ in wet_raised]      # as the walk was left
    return reshaped, forced, wet_raised


def set_ground_down(fm, mid, models, jobs, grid, res, w, h, reshaped, log):
    """R2: the walk's second part, after the buildings are placed: `grid` (changed in place) meets each building of `jobs`. Returns `reshaped` with the set-down
    samples, each building's own cells with its floor, and the blocked cells it set down."""
    changed_by_buildings = set()
    own_grounds = []    # (a building's own cells, its floor): a pit left there is laid with the game's ground (area_rules.lay_own_ground)
    aprons = set()      # the cells a building's floor was set on: finish_walk holds them
    r2_met = set()      # BUG-10a0a278: the blocked cells whose ground R2 set down; its quads lay them as the walkable ones (harbour_rules.plan_walk)
    for pl, rec_m, e_m, d_m in jobs:
        if pl.get('cells') is None or e_m['kind'] == 'cave':      # (a cave's mouth is cut into its hill: the hill is not ground over a floor)
            continue
        parts_m = [p_ for p_ in building_parts(models, rec_m, d_m) if p_['key'] in pl['keep']]
        if not parts_m:
            continue
        kx_m, kz_m = pl.get('axis') or (1.0, 1.0)
        ox_m, oz_m = OUTWARD[d_m['opening']]
        apron = {tuple(c_) for c_ in e_m['cells']}
        apron |= {(c_[0] + ox_m, c_[1] + oz_m) for c_ in e_m['cells']}
        apron = {c_ for c_ in apron if 0 <= c_[0] < w and 0 <= c_[1] < h}
        aprons |= apron
        front_m = apron - {tuple(c_) for c_ in e_m['cells']}
        beside_m = sorted({(x_ + dx_, z_ + dz_) for x_, z_ in front_m for dx_, dz_ in ((ox_m, oz_m), (oz_m, ox_m), (-oz_m, -ox_m))
                           if 0 <= x_ + dx_ < w and 0 <= z_ + dz_ < h and (x_ + dx_, z_ + dz_) not in apron and area_rules.walkable(fm, x_ + dx_, z_ + dz_)})
        changed_by_buildings |= area_rules.meet_ground(grid, res, w, h, parts_m, pl['src'], pl['dst'], pl['scale'], pl['dy'], sorted(apron), kx_m, kz_m, sorted(front_m), beside_m)
        at_m = [area_rules._world(v, pl['src'], pl['dst'], pl['scale'], pl['dy'], kx_m, kz_m) for p_ in parts_m for _, tri in p_['tris'] for v in tri]
        own_grounds.append((area_rules.own_cells(fm, [v[0] for v in at_m], [v[2] for v in at_m]),
                            area_rules.building_floor(parts_m, pl['scale'], pl['dy'])))
    if changed_by_buildings:
        H_g, W_g = h * res, w * res
        near_b = [[False] * W_g for _ in range(H_g)]
        for i_b, j_b in changed_by_buildings:
            for jj_b in range(max(0, j_b - 1), min(H_g, j_b + 2)):
                for ii_b in range(max(0, i_b - 1), min(W_g, i_b + 2)):
                    near_b[jj_b][ii_b] = True
        reshaped = near_b if reshaped is None else [[a_ or b_ for a_, b_ in zip(ra_, rb_)] for ra_, rb_ in zip(reshaped, near_b)]
        log(f'{mid}: R2 the ground meets the buildings: {len(changed_by_buildings)} height sample(s) set down')
        r2_met = harbour_rules.met_cells(fm, near_b, res)
    return reshaped, own_grounds, r2_met, aprons


def outdoor_cut_ground(marked, stones):
    """What an outdoor model's cut takes: a material that goes at a seam, but not a boulder over a marked map, and (`stones`: they are laid over the
    sheet, hole_lay.stone_lay) not a road's stepping stones."""
    return lambda n, ny: seam_cut_material(n) and not (marked and scenery_kinds.standing_piece(n) == 'boulder') and not (stones and scenery_kinds.is_stepping_stone(n))


def cut_of_model(fm, mid, md, w, h, res, grid, map_offset, reshaped, seam_grid, walk_holes, firered, forced, log):
    """What is cut out of one model's ground for the walked height `grid` (design family G, step 1; as it was): the mark, its exceptions, the laid ground
    (`md['lay']`), and `forced` (finish_ground) as holes. It writes no height. Changes `walk_holes` and `md` in place; returns the mark, or None."""
    tx, tz, s = md['root']
    cut_mark = ground_cut.walk_only(reshaped, res, lambda cx, cz: area_rules.walkable(fm, cx, cz)) if reshaped is not None and not md['cave'] else None
    if not firered:
        # sheets over stairs: where the model draws stairs of its own, no sheet of ours is laid and the model is not cut
        stairs_m = terrain.stair_cells(md['rec']['m'], md['root'], w, h, res)
        if stairs_m:
            if cut_mark is not None:
                cut_mark, left = ground_cut.leave_cells(cut_mark, walk_holes, stairs_m, res)
            else:
                left = ground_cut.leave_cells([], walk_holes, stairs_m, res)[1]
            walk_holes.intersection_update(left)
    if cut_mark is not None:
        # vp-ledge-run-one-drawer: along one ledge run the game's sheet is one piece: the mark is closed between its first and last marked sample. Before the
        # lay, so that a sample the closing marks is laid where the model has ground, never laid and marked both
        cut_mark = ground_cut.close_ledge_runs(cut_mark, res, ground_cut.ledge_runs(fm), lambda cx, cz: area_rules.walkable(fm, cx, cz))
        if not firered:      # a ledge the model draws itself is not cut for the game to draw
            ground = hole_lay.ModelGround(md['rec']['m'], md['root'], res, grid, md['offset'] + map_offset, cave=md['cave'])
            cut_mark = hole_lay.keep_models_ledges(cut_mark, walk_holes, ground, grid, res, ground_cut.ledge_runs(fm))
    if not firered and (cut_mark is not None or walk_holes):
        cut_mark = lay_model_ground(md, fm, w, h, res, grid, md['offset'] + map_offset, cut_mark, walk_holes, log, mid)
    if cut_mark is not None and forced and not firered:
        cut_mark = [[on or (i, j) in forced for i, on in enumerate(row)] for j, row in enumerate(cut_mark)]
    md['cut_mark'] = cut_mark
    return cut_mark


def import_map(mid, rows, maps, models, out, made, log=print, later=(), donor=None):
    """Import one map. SF-6 fills a blocking cell in RC-3's order from what the map's own models keep standing, then from what
    its neighbours' files say they kept (`fill_sources`, `read_kept`), then from the other models of its own Let's Go area
    (`area_things`); what this map keeps is written for the maps after it (`write_kept`).
    SV-B: `donor` (area, model) makes a Sevii island map, which has no row and no model of its own (`rows` empty): its ground is
    FireRed's (SV-3), worn in the donor's picture of each cell's class (`sevii_ground`), and the donor stands in for a model of its
    own where one is asked for: its doors are the first buildings of the map's entries (SV-6), its area's things fill the blocked
    cells (SV-5) and its area's sea covers the water cells (SV-8, laid where it covers them all: `sevii_sea`)."""
    reset_map_state()
    clock = step_clock.StepClock()      # the seconds of each step in the log (step_clock.STEPS)
    fm = maps[mid]
    north = bool(MAPS.get(mid, {}).get('north'))
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    seams = map_seams(mid, fm, rows)
    md_list = []
    for r, seam in zip(rows, seams):
        root = (r['root'][0], r['root'][1], SCALE)
        lane_map = dict(fm, ends=lane_fit.ends(fm, maps)) if MAPS.get(mid, {}).get('lane') else None      # R17: a lane map's model is fitted to FireRed's lane
        rec = models.get(r['area'], r['model'], root, lane=lane_map, log=log)
        floor = cave_floor(fm, rec['m'], root) if r['cave'] else None      # BUG-3d511dda: ONE floor for the height map and SF-10's floor keys
        res, grid, holes = terrain.heightmap(rec['m'], root, w, h, holes=True, cave=r['cave'], along_rows=bool(MAPS.get(mid, {}).get('own_ground')),
                                            walkable=(lambda x, z, fm=fm: area_rules.walkable(fm, x, z)) if r['cave'] else None, floor=floor)
        md_list.append(dict(row=r, area=r['area'], rec=rec, root=root, seam=seam, cave=r['cave'], res=res, grid=grid, holes=holes, floor=floor))
    lane = None
    if MAPS.get(mid, {}).get('lane'):
        lane = next(md['rec']['lane'] for md in md_list if md['rec'].get('lane'))
        # R17: a rail is a cell FireRed blocks by its collision ('X', never water) beside a cell one rides on (lane_fit.rides: water by its
        # behaviour is neither lane nor rail), and not a tree or a sign
        rails = lane_fit.rail_cells(fm, lane_fit.rides, keep_out=lambda x, z: fm['tiles'][z][x] != 'X' or area_rules.fill_kind(fm, x, z) in ('tree', 'sign'))
        fm = dict(fm, rails=rails)
        log(f"{mid}: lane fit: model lines {lane['a']} and {lane['b']}, the road's ground {lane['ends'][0]} to {lane['ends'][1]} laid on rows -0.5 to "
            f"{len(fm['tiles']) - 0.5}, rails of {lane['beyond'][0]} row(s) of the map north and {lane['beyond'][1]} south, {len(rails)} rail cells")
    # C37: Nugget Bridge is drawn by road024_00 and town004_00, two models of ONE Let's Go frame, each registered at a root of its own (the settled
    # one and the carried one are 1.5 cells apart): the second model's bridge pieces take the first model's root, so the halves are one bridge.
    frame_of = MAPS.get(mid, {}).get('bridge_frame')
    lead = next((m for m in md_list if m['row']['model'] == frame_of), None) if frame_of else None
    for md in md_list:
        md['bridge_rec'] = md['rec']
        shift = MAPS.get(mid, {}).get('bridge_shift')
        if shift:
            md['bridge_move'] = (shift[0] / SCALE, shift[1] / SCALE)
            md['bridge_rec'] = models.get(md['area'], md['row']['model'], (md['root'][0] + shift[0], md['root'][1] + shift[1], SCALE))
        if lead is not None and md is not lead and md['area'] == lead['area'] and md['root'] != lead['root']:
            md['bridge_move'], root = bridge_follows(lead['root'], md['root'], shift)
            md['bridge_rec'] = models.get(md['area'], md['row']['model'], root)
            md['bridge_lead'] = lead
    # CE-3: a bridge's deck is the ground of the cells one walks on over it: it goes into the model's height map (where the model has
    # no ground under it, nor does the game fill any), so the seam is levelled to the deck and the player walks on it.
    for md in md_list:
        md['bridge_skip'] = lambda x, z: False      # CE-10: a bridge piece is never cut at a seam between two models of one frame
        md['deck'] = set()      # rule W: a bridge's deck samples are the walk, as they are
        for (j, i), y in deck_surface(models.aparts(md['bridge_rec']), maps[mid], md['res'], md['bridge_skip']).items():
            md['grid'][j][i] = y
            md['holes'][j][i] = False
            md['deck'].add((i, j))
    # SV-B: the donor, standing in for a model of the map's own: never drawn as one (md_list stays empty), asked where a model's
    # buildings, things and sea are.
    stand = []
    if donor is not None:
        if rows:
            raise stand_in.SeviiError(f'{mid}: a map with a row of the table is never made by the Sevii rules (SV-9)')
        sea, sea_root = sevii_sea(mid, fm, models, donor[0])
        rec = models.get(donor[0], donor[1], sea_root)
        stand = [dict(area=donor[0], rec=rec, root=sea_root, cave=False, fit=dict(unmatched_door_list=[]), seas=[sea] if sea else [],
                      row=dict(map=mid, model=donor[1], area=donor[0], root=[sea_root[0], sea_root[1]], band=[0, w, 0, h], cave=False))]
        log(f'{mid}: Sevii island, no model of its own: {donor[0]}/{donor[1]} stands in'
            + (f', on the sea {sea[0]}/{sea[1]} laid at ({sea_root[0]:g}, {sea_root[1]:g}) (SV-B)' if sea else ', no water (SV-B)'))
    # Route 19 (stand_in.SEAS): a map with a model of its own whose model draws no sea lies on the sea its SEAS row names, laid where that sea
    # covers every water cell of the map (sevii_sea, the SV-8 search); the sea is the one water over FireRed's water cells (the beds below).
    laid_sea = None
    if mid in stand_in.SEAS and md_list:
        sea, sea_root = sevii_sea(mid, fm, models, md_list[0]['area'])
        if sea:
            laid_sea = sea
            for k, md in enumerate(md_list):
                md['seas'] = [sea] if k == 0 else []
                md['sea_root'] = sea_root
            log(f'{mid}: no sea in its own model: it lies on the sea {sea[0]}/{sea[1]} laid at ({sea_root[0]:g}, {sea_root[1]:g}) (SV-8)')
    def sea_rule(firered_ground):
        return sea_to_stand_over(bool(laid_sea), bool(stand), bool(area_rules.cells_of(fm, 'W')),
                                 any(water_files(models.field, md['area']) for md in md_list), firered_ground)
    cave = any(md['cave'] for md in md_list)
    closed = set()
    if cave:
        # MC-2: a cave's closed ledge cells (wall-top decoration FireRed never lets one walk) are wall.
        fm, closed = area_rules.with_closed_ledges_as_wall(fm)
        log(f'{mid}: {len(closed)} closed ledge cell(s) are wall in a cave (MC-2)')
    cave_warps = ladder_places(fm) if cave else []
    if md_list:
        res = md_list[0]['res']
        for md in md_list:
            md['own_sea'] = draws_sea(md)
        own_grid = join_heights(md_list, res, w, h)
        flat, n_ledges = ledges_unstepped(fm, res, own_grid)      # for the log: ledge_ground gives each of them its drop
        firered = stands_on_firered(md_list)
    else:
        # SV-3: a map with no model of its own stands on FireRed's ground
        flat, n_ledges = 0, len(area_rules.cells_of(fm, 'L'))
        firered = stands_on_firered(md_list)
    log(f'{mid}: {len(md_list)} model(s); ledge cells {n_ledges}, of them {flat} the model does not step at -> '
        f'{"FireRed" if firered else "the model"}\'s ground')
    clock.mark('models')
    walked = walk_of_map(fm, mid, maps, made, models, md_list, w, h, res if md_list else None, own_grid if md_list else None, cave, firered, north, sea_rule, later, log)
    band_residuals, bridge_o, deck_drawn, grid, map_offset, own_grid, res, reshaped, seam_grid, seam_walk, walk_holes = (walked[k] for k in ('band_residuals', 'bridge_o', 'deck_drawn', 'grid', 'map_offset', 'own_grid', 'res', 'reshaped', 'seam_grid', 'seam_walk', 'walk_holes'))
    floor_plan = walked.get('plan')      # D-1352: a model cave's floor
    clock.mark('heights')
    def in_reshaped(x, z):
        if reshaped is None:
            return False
        i, j = int(math.floor((x + 0.5) * res)), int(math.floor((z + 0.5) * res))
        return 0 <= j < len(reshaped) and 0 <= i < len(reshaped[0]) and reshaped[j][i]
    # Entries: each to the model whose band holds it.
    # R5 (0.18.0): an entry whose target map is drawn outdoors (a harbour: HARBOURS) is no building, so no building stands for it (the dock's
    # warp at Vermilion's pier got a Pallet house on the pier).
    ways = world_fit.entries(fm, maps, ports=bool(stand))
    harbours = [e for e in ways if harbour_entry(fm, e)]      # BUG-28d7231e: a Sevii ferry harbour is a hall made by rule (harbour_halls), no house
    all_entries = [e for e in ways if e['map'] not in HARBOURS and not harbour_entry(fm, e)]
    # stills10-diglett-entrances-sealed: a cave's way out (the wall cell an arrow warp leads into, FireRed's exit tiles) stays open: no fill stands
    # on it (area_rules.ways_in) and a wall of the model over it is cut. cave-own-mouth: it is no building; the cave's own light card marks it.
    exit_cut, way_outs = set(), []
    if cave:
        cave_maps = {m for m, rs in plan().items() if any(r['cave'] for r in rs)}      # the floors of a cave: a warp to one is no way out
        for e in world_fit.cave_exits(fm, maps, cave_maps):
            walls = set().union(*(terrain.wall_cells(md['rec']['m'], md['root'], e['cells']) for md in md_list))
            exit_cut |= walls
            way_outs.append(e)
            log(f'{mid}: way out {list(e["warp"])} to {e["map"]} at {list(e["at"])}: the model\'s own light; the model\'s walls over it cut: {sorted(walls)}')
    for md in md_list:
        md['entries'] = [e for e in all_entries if not area_rules.beyond(md['seam'], *e['at'])
                         and next(m2 for m2 in md_list if not area_rules.beyond(m2['seam'], *e['at'])) is md]
    W_cells = area_rules.cells_of(fm, 'W')
    wet = {(x + dx, z + dz) for x, z in W_cells for dx in (-2, -1, 0, 1, 2) for dz in (-2, -1, 0, 1, 2)}
    g_cells = area_rules.cells_of(fm, 'g')
    # CE-3: water under a bridge is kept whatever FireRed has there (its bridge cells are no water), and the game fills no ground
    # under it. CE-5: FireRed's water cells that the models and the area's water files leave dry become ponds (a model-ground map).
    bridge_cells = set()
    for md in md_list:
        bridge_cells |= bridge_footprint(models.aparts(md['bridge_rec']), md['bridge_skip'])
    if fm.get('cells'):
        bridge_cells |= deck.cells(fm)      # design 3i: CE-3 asks deck.py too: the sea stays under a deck no model's bridge covers
    dry = set(W_cells) if not firered or stand or laid_sea else set()
    model_wet = set()
    for md in md_list:
        mask = terrain.water_mask([md['rec']['m']], md['root'], w, h, md['res'], bodies_only=True)
        model_wet |= {(i // md['res'], j // md['res']) for j, row in enumerate(mask) for i, v in enumerate(row) if v}
    dry -= model_wet
    under_bridge = bridge_cells - model_wet
    if under_bridge:
        log(f'{mid}: sea kept under {len(under_bridge)} bridge cell(s) (CE-3): {json.dumps(sorted(list(c) for c in under_bridge))}')
    drawn_wet = lambda a, b, c: (water_on_tiles([a, b, c], wet)
                                 or area_rules.cell_of((a[0] + b[0] + c[0]) / 3, (a[1] + b[1] + c[1]) / 3) in under_bridge)
    harbour_walk = harbour_rules.walk_cells(fm) if mid in HARBOUR_MAPS and not firered else None     # vermilion-pier-end: a block face between two walked cells is not drawn
    pond_cells = set()
    if dry and not cave and not firered:
        pond_cells = set(dry)
        for md in ([] if laid_sea else md_list):      # a laid sea covers every water cell (sevii_sea): all of them are bed cells, none is left to the area's own water
            for name in water_files(models.field, md['area']):
                rec = models.get(md['area'], name, md['root'])
                mask = terrain.water_mask([rec['m']], md['root'], w, h, md['res'], keep=drawn_wet)
                pond_cells -= {(i // md['res'], j // md['res']) for j, row in enumerate(mask) for i, v in enumerate(row) if v}
        if pond_cells:
            # the ground there is taken away and the game draws the height map (a bed under the pond, see below)
            res_ = md_list[0]['res']
            near = [[False] * (w * res_) for _ in range(h * res_)]
            for cx, cz in pond_cells:
                for j in range(max(0, cz * res_ - 1), min(h * res_, (cz + 1) * res_ + 1)):
                    for i in range(max(0, cx * res_ - 1), min(w * res_, (cx + 1) * res_ + 1)):
                        near[j][i] = True
            reshaped = near if reshaped is None else [[a or b for a, b in zip(ra, rb)] for ra, rb in zip(reshaped, near)]
        log(f"{mid}: FireRed water cells Let's Go leaves dry become " + ('a bed under the laid sea (SV-8)' if laid_sea else 'ponds (CE-5)') + f": {len(pond_cells)}")
    inside = lambda c: -0.5 <= c[0] <= w - 0.5 and -0.5 <= c[1] <= h - 0.5
    ladders_kept, ladder_cells, open_cells = [], set(), set()
    entries_out, report = [], dict(doors=[], signs=[], unmatched_doors=[], unmatched_tiles=[], buildings_without_door=[],
                                   standins=[])
    kept_trees, things_by_model, rocks_by_model, kept_models = [], [], [], []
    culled_total = 0
    strip_boxes = []
    rail_fenced = set()     # R17: the rail cells of a lane map a kept fence piece stands on (the lane census below)
    clock.mark('entries')
    _OWN_MAP[0] = mid
    # Speed review rec 4 (a tool change, no picture changes): the buildings step's own timing, one "field buildings time:" line per sub-step of this map
    # (seconds), then the slowest entries and the joins; so an import names where Saffron's 16 minutes go. Only reads the clock.
    bt_marks, bt_last = [], [time.time()]

    def bt(name):
        now = time.time()
        bt_marks.append((name, now - bt_last[0]))
        bt_last[0] = now
    bt_entries = []
    # Pass 1, every model: doors paired with entries (WR-10), and what has no FireRed place (SF-4).
    for md in md_list:
        rec = md['rec']
        # SF-4b: each FireRed entry takes the Let's Go building nearest to it (its door within PAIR_REACH cells),
        # whatever its door node is called; only an entry with none that near gets a stand-in of its kind.
        # BUG-268a6413: an entry no drawn door pairs takes a door Let's Go sets with no doorway of its own (instance_doors), within the same reach.
        fn, fit = world_fit.fit_moves(rec['wparts'], fm, maps, mid, log, entry_list=md['entries'], limit=PAIR_REACH, cave=cave,
                                      spare=instance_doors(models, mid, rec, log), bars=None if cave else house_bars(models, rec), own_buildings=OWN_BUILDINGS and not cave)
        md['fit'] = fit
        for d_ in list(fit['unmatched_door_list']) + [d for d, _ in fit['paired']]:
            d_['walls'], d_['kind'] = walls_kind(d_, models.aparts(rec)), wall_kind(d_, models.aparts(rec))      # these are doors read afresh by fit_moves
        md['shift'] = {}
        for p in rec['wparts']:
            dx, dz = fn(p)
            if dx or dz:
                md['shift'][(p['group'], p['first'])] = (dx / SCALE, dz / SCALE)
        centre = {(p['group'], p['first']): p['centre'] for p in rec['wparts']}
        # OB-7: a building goes whole or not at all: its box's middle is asked of the map, not each part's (the Tower's back parts lay beyond the map's edge and stayed)
        whole = fit.get('gone_buildings', [])      # OB-7, every map
        md['whole'] = whole
        in_whole = {tuple(k) for b in whole for k in b['keys']}
        md['gone'] = {key for key in fit['gone_parts'] if key in centre and inside(centre[key]) and key not in in_whole}
        for b in whole:
            if inside(((b['box'][0] + b['box'][1]) / 2, (b['box'][2] + b['box'][3]) / 2)):
                md['gone'] |= {tuple(k) for k in b['keys'] if tuple(k) in centre}
        md['own_doors'] = {tuple(tile): (rec, d) for d, tile in fit['paired']}
        for tile, (rec_, d_) in md['own_doors'].items():
            e_ = next((e for e in all_entries if tuple(e['at']) == tile), None)
            if e_ is not None:
                _DOOR_MAPS[door_key(rec_, d_)] = e_['map']
        _BUILDINGS.clear()
        for key in ('doors', 'signs', 'unmatched_doors', 'buildings_without_door'):
            report[key] += fit[key]
        report['unmatched_tiles'] += fit['unmatched_tiles']
    # Pass 2, SF-4 / SF-4a: every entry gets a building: its paired one, else one of its kind; each keeps its shape,
    # its door on the entry, one scale within a quarter keeping its walls off every cell one walks on; if no candidate
    # can, the entry keeps the kind's stand-in (never below a quarter). Each is a scene of its own; the parts of every
    # paired building leave their model's scene.
    bt('pass 1: doors paired with entries')
    ground_final = terrain.GridGround(res, grid)      # (= lambda x, z: terrain.sample(res, grid, x, z); place_building asks it frozen, in arrays)
    report['buildings'] = []
    # (set before any building of the map is judged: join_split_buildings judges its buildings by this map's measure, not the last map's)
    area_rules.STRICT_PLACED = map_generation(mid) >= 4
    # BUG-268a6413 (D-1125): a building split off by the node rule that fits at its entry at no scale stays with the building that carried it
    # (join_split_buildings), and that building draws its entry; done before any building is read for this pass.
    own_pairs = [(e_, rec_, d_) for md in md_list for tile, (rec_, d_) in md['own_doors'].items()
                 for e_ in all_entries if tuple(e_['at']) == tile]
    alone_fits = lambda rec_, d_, e_: (lambda pl_: pl_ is not None and not pl_['cells'])(
        place_building(models, [(rec_, d_, 'own')], e_, fm, ground_final, lambda *a, **k: None, pinned=north))
    joined_doors = join_split_buildings(models, own_pairs, alone_fits, lambda m: log(f'{mid}: {m}'))
    taken = {}
    for md in md_list:
        for rec_d in md['own_doors'].values():
            taken.setdefault(md['rec']['name'], set()).update(building_of(models, *rec_d))
    placed_buildings = []
    carriers_of = []     # BUG-c2364d7b (decor houses follow): each building placed by its door, with the placement a decor house beside it takes
    shared_panel_jobs = []      # find-building-doors-black-holes: an entry whose own door is on a building drawn for another entry
    meet_jobs = []      # R2/R3: every building placed, for the ground to meet and the census of its sunk parts
    glb_of = {}      # BUG-2071c0c1: {an entry's tile: the glb of the building placed for it}
    pl_of = {}      # BUILDING-BACKS-1221: {an entry's tile: (its placement as converted, model record, door)}: a back is made from the host's own parts
    cut_jobs = []      # D-1152: [(its entries_out record, the glb, the cells to cut over)]: a building cut by pieces, once the ground has met it
    footprints = dict(buildings=[], clusters=[], hidden=[])
    standin_tiles = []
    owned_doors = {door_key(rec_, d_) for md in md_list for rec_, d_ in md['own_doors'].values()}
    own_tiles = {tile: rec_d for md in md_list for tile, rec_d in md['own_doors'].items()}

    def model_aparts(md):
        # C39: a batched tree mesh's parts know their tree (gf2glb.tree_ids), so SF-5 and the fills take a tree whole.
        return area_rules.model_parts(md['rec']['m'], md['root'], md['cave'], gf2glb.decode_vertices,
                                      md['rec']['placed'] if tuple(md['root']) == tuple(md['rec']['root']) else None,
                                      tree_of=lambda m_, mesh, mi, n=md['row']['model']: gf2glb.tree_ids(m_, mesh, f'{n} mesh {mi}'))
    drawn = []      # SF-4c: (entry, model name, door node, a stand-in, its footprint) of every entry a building was placed for, in order
    occupied = set()      # SF-4e: the cells the buildings placed so far stand on (area_rules.covered_cells, tall): no stand-in over them
    covers = {}      # SF-4f: each placed building's footprint, by its entry's tile

    def drawn_by(e, host):
        # SF-4c (BUG-487cc81a): one building for each of FireRed's buildings, not one for each of its doors (`door_host`): no stand-in stands on
        # another door of a building already drawn (Celadon Mansion's back door took three, a Bill's house over the path and two rows of houses,
        # for one back wall).
        log(f'{mid}: entry {e["at"]} ({e["kind"]}): a door of the building of entry {host[0]["at"]} ({host[1]} {host[2]}): drawn by it, '
            f'no stand-in (SF-4c)')
        report['buildings'].append(dict(tile=list(e['at']), kind=e['kind'], model=host[1], door=host[2], scale=None, own=False,
                                        shared=True, host=list(host[0]['at']), moved=None, shrunk=False, walls_on_walkable=[]))
    base_of = {}

    def base_outcome(e):
        # The bound (round 4 of #1093): what next/0.17.0 drew at each way in, by its own pass over the entries and its own rule
        # (place_building base; BL-3285 with no SF-4f), worked out once for the map, the first time a way in asks.
        if not base_of:
            placed_b = []
            for e_b in all_entries:
                own_b = next((md['own_doors'][tuple(e_b['at'])] for md in md_list if tuple(e_b['at']) in md['own_doors']), None)
                if own_b is not None:
                    theirs_b = building_of(models, *own_b)
                    host_b = next((t for r, kp, t in placed_b if r is own_b[0] and theirs_b & kp), None)
                    if host_b is not None:
                        base_of[tuple(e_b['at'])] = ('share', host_b)
                        continue
                cands_b = candidates(models, md_list or stand, e_b, own_b, fm, owned_doors)
                pl_b = bound_building(models, cands_b, e_b, fm, ground_final, lambda *a, **k: None, pinned=north) if cands_b else None
                base_of[tuple(e_b['at'])] = ('place', pl_b) if pl_b else ('none',)
                if pl_b:
                    placed_b.append((pl_b['rec'], set(pl_b['keep']), tuple(e_b['at'])))
        return base_of[tuple(e['at'])]

    def convert_pl(pl, rec, dst):
        return convert_placed(pl, rec, dst, scene_convert)

    def second_copy_at(e, own):
        if not md_list or not (e.get('doorless') or usable_door(fm, e)):
            return None
        return second_copy(models, candidates(models, md_list, e, own, fm, owned_doors), e, fm, ground_final, occupied, north)

    @step_clock.tally('place entry')
    def place_entry(e, final=False):
        block = sevii_fronts.warehouse_block(fm, e['at'])
        if block:      # the Rocket Warehouse: made by rule on FireRed's own cells, no house stands in for it
            entries_out.append(sevii_fronts.warehouse(out, mid, block, e['at'], lambda x, z: terrain.sample(res, grid, x, z)))
            cover = {(x, z) for x in range(block[0], block[1] + 1) for z in range(block[2], block[3] + 1)}
            covers[tuple(e['at'])] = cover
            occupied.update(cover)
            drawn.append((e, 'made:warehouse', 'warehouse', False, cover))
            footprints['buildings'].append(dict(entry=list(e['at']), model='made:warehouse', door='warehouse', cells=sorted(map(list, cover))))
            report['buildings'].append(dict(tile=list(e['at']), kind=e['kind'], model='made:warehouse', door='warehouse', scale=1.0, own=False, shared=True,
                                            moved=None, shrunk=False, walls_on_walkable=[]))
            return None
        own = next((md['own_doors'][tuple(e['at'])] for md in md_list if tuple(e['at']) in md['own_doors']), None)
        host = door_host(fm, e, own, all_entries, own_tiles, drawn) if own is None and not e.get('doorless') else None
        if host is not None:
            drawn_by(e, host)
            return None
        # BL-3285: a building with several doors of its own (the Pewter Museum's arch and its side door) is drawn once: an
        # entry whose own door is on a building already placed uses that building's door, and no second copy stands over it. One that stops short of
        # the door is fitted to FireRed's block and opened there by the block step (D-1366).
        mine_door, bound, second = own, False, None
        if own is not None:
            theirs = building_of(models, *own)
            at_p = next((tile_p for rec_p, keep_p, tile_p in placed_buildings if rec_p is own[0] and theirs & keep_p), None)
            if at_p is None and door_key(*own) in joined_doors and not final:
                return WAIT      # (D-1125: its building is joined to the building of another entry, not placed yet: after every other entry)
            if at_p is not None:
                log(f'{mid}: entry {e["at"]} ({e["kind"]}): its door {own[1]["node"]} is on a building already placed: no second copy')
                shared_panel_jobs.append(shared_panel_job(meet_jobs, own, theirs, mid, e))
                report['buildings'].append(dict(tile=list(e['at']), kind=e['kind'], model=own[0]['name'], door=own[1]['node'], scale=None, own=True,
                                                shared=True, moved=None, shrunk=False, walls_on_walkable=[]))
                return None
        if own is None and md_list and not fm.get('indoor') and not e.get('doorless') and block_mate(fm, e, all_entries, own_tiles, _block_tiles(maps)):
            log(f'{mid}: entry {e["at"]} ({e["kind"]}): a way into its block: the block step opens it on the house there')
            return None
        row_copy = None      # a doorless house: a copy of the town's nearest house
        src = doorless_houses.source(e, all_entries, own_tiles) if e.get('doorless') and md_list else None
        if src is not None:
            second = row_copy = second_copy_at(e, src)
        if e.get('doorless') and second is None and src is not None:
            second = row_copy = doorless_copy(models, src, e, fm, ground_final)
            if second is not None:
                log(f'{mid}: doorless house at {e["doorless"]}: the town\'s house {src[1]["node"]} sized to its block, {second["axis"][0]:.2f} wide {second["axis"][1]:.2f} deep')
        if e.get('doorless') and second is None:
            log(f'{mid}: doorless house at {e["doorless"]}: no house of the town fits its cells: its cells are left to the ground')
            return None
        cands = candidates(models, md_list or stand, e, mine_door, fm, owned_doors)
        pl = None
        if second is None and not md_list and e['kind'] == 'house' and not landmark_door(e):      # sevii-own-houses: a rule-made island's house
            for one in island_house_cands(models, e, fm, maps, log, mid):
                pl = place_building(models, [one], e, fm, ground_final, log, pinned=north, taken=occupied)
                if pl:
                    roof = island_roof(entry=e, fm=fm, maps=maps)
                    if roof and orange_roof(roof) and pl['rec'].get('name') == ORANGE_HOUSE:
                        pl = dict(pl, roof=roof)
                    break
        if pl is None and second is None and mine_door is None and md_list:
            town = own_town_houses(md_list, e)
            if town:
                pl = place_building(models, town, e, fm, ground_final, log, pinned=north, taken=occupied)
                if not pl:
                    ways_ = [e_ for e_ in all_entries if e_['kind'] != 'cave']
                    here_ = next((e_ for e_ in ways_ if tuple(e_['at']) == tuple(e['at'])), e)
                    share = landmark_share(block_fit.building_block(fm, e, ways_, _block_tiles(maps)), here_, ways_)
                    pl = own_town_fit(models, town, e, share, fm, ground_final)
                if pl:
                    log(f'{mid}: entry {e["at"]} ({e["kind"]}): a copy of the town\'s own house {pl["door"]["node"]}')
        pl = pl or (second or (place_building(models, cands, e, fm, ground_final, log, pinned=north, taken=occupied) if cands else None))
        if landmark_door(e) and not (pl and of_its_kind(pl['rec'], pl['door'], e)):
            ways_ = [e_ for e_ in all_entries if e_['kind'] != 'cave']
            here_ = next((e_ for e_ in ways_ if tuple(e_['at']) == tuple(e['at'])), e)
            sized = landmark_copy(models, cands, e, fm, ground_final, landmark_share(block_fit.building_block(fm, e, ways_, _block_tiles(maps)), here_, ways_))
            if sized:
                pl = sized
                log(f'{mid}: entry {e["at"]} ({e["kind"]}): {pl["rec"]["name"]} {pl["door"]["node"]}, the landmark\'s own building, sized to its share of the block '
                    f'{pl["axis"][0]:.2f} wide {pl["axis"][1]:.2f} deep (BUG-b1b82934)')
        if pl is None and mine_door is not None:
            # SF-4c: nothing fits for a door of its own: drawn by a stand-in already drawn for another door of its building (Route 23's
            # (9, 154): its own gate fits only with walls on (9, 153), the way out; the gate stand-in of (8, 153) draws it)
            host = door_host(fm, e, mine_door, all_entries, own_tiles, drawn, placed=dict(rec=None, door=None, cells=[None]))
            if host is not None:
                drawn_by(e, host)
                return None
        if pl is None:
            # The bound: what next/0.17.0 drew at this way in stays: the building of another of its doors, or its stand-in.
            was = base_outcome(e)
            if was[0] == 'share' and was[1] in covers:
                log(f'{mid}: entry {e["at"]} ({e["kind"]}): no stand-in fits: drawn by the building of entry {was[1]} as on next/0.17.0 (bound)')
                report['buildings'].append(dict(tile=list(e['at']), kind=e['kind'], model=own[0]['name'], door=own[1]['node'], scale=None, own=True,
                                                shared=True, moved=None, shrunk=False, walls_on_walkable=[], bound=True))
                return None
            if was[0] == 'share':      # (its building is not placed here: placed for this way in, by next/0.17.0's rule)
                cands_b = candidates(models, md_list or stand, e, own, fm, owned_doors)
                was = ('place', bound_building(models, cands_b, e, fm, ground_final, log, pinned=north) if cands_b else None)
            if was[0] == 'place' and was[1] is not None:
                twin = next((t for r, kp, t in placed_buildings if own is not None and r is own[0] is was[1]['rec'] and set(was[1]['keep']) & kp), None)
                if twin is not None:      # (next/0.17.0's building here is this way in's own, placed here already for another way in: no second copy)
                    log(f'{mid}: entry {e["at"]} ({e["kind"]}): no stand-in fits: drawn by the building of entry {twin}, next/0.17.0\'s building here (bound)')
                    report['buildings'].append(dict(tile=list(e['at']), kind=e['kind'], model=was[1]['rec']['name'], door=was[1]['door']['node'], scale=None,
                                                    own=own is not None and was[1]['rec'] is own[0], shared=True, moved=None, shrunk=False,
                                                    walls_on_walkable=[], bound=True))
                    return None
                pl, bound = was[1], True
                shut = []
                if pl['rec'] is not (own or (None,))[0] and exit_cells(fm, e):
                    parts_s = [p_ for p_ in building_parts(models, pl['rec'], pl['door']) if p_['key'] in pl['keep']]
                    kx_s, kz_s = pl.get('axis') or (1.0, 1.0)
                    samples_s, _ = area_rules._placed_samples(parts_s, pl['src'], pl['dst'], pl['scale'], ground_final, None, kx_s, kz_s,
                                                              walk=None if pl.get('r15') else area_rules.walked(fm))
                    shut = sorted(area_rules.walled_in(samples_s, exit_cells(fm, e)))      # (SF-4d's measure: walls round or on the way out)
                if shut:
                    log(f'{mid}: entry {e["at"]} ({e["kind"]}): no building fits by SF-4e, and next/0.17.0\'s {pl["rec"]["name"]} {pl["door"]["node"]} '
                        f'stands round its way out {shut}: not restored (SF-4d beats the bound)')
                    pl, bound = None, False
                else:
                    log(f'{mid}: entry {e["at"]} ({e["kind"]}): no building fits by SF-4e: {pl["rec"]["name"]} {pl["door"]["node"]} as on next/0.17.0 (bound)')
        if pl is None:
            log(f'{mid}: entry {e["at"]} ({e["kind"]}) has no Let\'s Go building of its kind in the models read: not drawn')
            report['no_building'] = report.get('no_building', []) + [list(e['at'])]
            return None
        host = door_host(fm, e, mine_door, all_entries, own_tiles, drawn, placed=pl) if mine_door is not None and not bound else None
        if host is not None:
            drawn_by(e, host)
            return None
        rec, d, k = pl['rec'], pl['door'], pl['scale']
        mine = (own is not None and rec is own[0] and d is own[1]) or (row_copy is not None and rec is row_copy['rec'] and d is row_copy['door'])
        left = set()
        if not mine:
            # BUG-dd23d64c: a stand-in is drawn without the big sign that names the Let's Go building it is (standin_signs); it is chosen with it, as before
            left = standin_signs(building_parts(models, rec, d), pl['keep'])
            if left:
                pl = dict(pl, keep=set(pl['keep']) - left)
                log(f'{mid}: entry {e["at"]} ({e["kind"]}): the stand-in {rec["name"]} {d["node"]} is drawn without its building\'s sign '
                    f'({len(left)} part(s): {sorted({building_node(p) or p["path"] for p in building_parts(models, rec, d) if p["key"] in left})}) (BUG-dd23d64c)')
        pl = over_walked_building(pl, rec, d, e, fm, ground_final, models, mid, log)      # rule B (OVER-WALKED-CELLS-1221)
        sk = SCALE * k
        turn = None      # safari-center-tan-sheet: a house round walked cells before a way out stands past it
        if d['opening'] in OUTWARD:
            turn = area_rules.past_the_warp([p_ for p_ in building_parts(models, rec, d) if p_['key'] in pl['keep']], pl['src'], pl['dst'], k, ground_final, fm,
                                            e['cells'], e['at'], d['opening'], *(pl.get('axis') or (1.0, 1.0)))
        dst = os.path.join(out, '%s_%d.glb' % (mid, len(entries_out)))
        info = convert_pl(pl, roof_tinted(rec, pl['roof'], models.work) if pl.get('roof') else rec, dst)
        if turn:
            scene_ground.mirror_glb(dst, turn['axis'], turn['plane'])
            pl = dict(pl, dst=turn['dst'], axis=turn['kxz'])
            d = dict(d, opening=BACK[d['opening']])
            log(f'{mid}: entry {e["at"]} ({e["kind"]}): {rec["name"]} stands past the way out, its door facing the walker (BUG-bab8a30e)')
        if tower_back.seen_from_the_north(mid, maps, same_town.PIECE_OF):
            tower_back.dress(dst, log, f'{mid}: {rec["name"]}')
        entries_out.append(dict(path='letsgo/%s' % os.path.basename(dst), source='bin/archive/field/%s/%s.gfpak' % (rec['area'], rec['name']),
                                sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), building=True, **info,
                                **({'mouth': True} if e['kind'] == 'cave' else {})))
        glb_of[tuple(e['at'])] = dst
        pl_of[tuple(e['at'])] = (pl, rec, d)
        if pl.get('cut'):
            cut_jobs.append((entries_out[-1], dst, pl['cut'], e, rec['name']))
        moved = round(math.hypot(pl['dst'][0] - pl['src'][0], pl['dst'][1] - pl['src'][1]), 2) if rec['name'] in {m2['row']['model'] for m2 in md_list} else None
        b = dict(tile=list(e['at']), kind=e['kind'], wall=d['kind'], model=rec['name'], door=d['node'], scale=k, own=mine, moved=moved,
                 shrunk=pl['shrunk'], walls_on_walkable=[list(c) for c in pl['cells']], **({'bound': True} if bound else {}))
        # How far the placed door's middle stands from its warp cell along the wall (cells): a door off its warp by more than a tenth is listed.
        axis = 0 if d['opening'] in ('down', 'up') else 1
        b['door_off'] = round(abs(pl['dst'][axis] + (d['centre'][axis] - pl['src'][axis]) * k - e['at'][axis]), 3)
        if b['door_off'] > DOOR_OFF:
            log(f'{mid}: entry {e["at"]} ({e["kind"]}): its door stands {b["door_off"]} cell off its warp')
        face, front = world_fit.door_face(d), world_fit.entry_face(e, d['opening'])
        if (pl['src'] != face or pl['dst'] != front):
            log(f'{mid}: entry {e["at"]} ({e["kind"]}): R1 its door is set back {math.hypot(pl["src"][0] - face[0], pl["src"][1] - face[1]):.2f} in its walls, '
                f'FireRed\'s alcove {math.hypot(pl["dst"][0] - front[0], pl["dst"][1] - front[1]):.0f} row(s): placed by the front of the walls')
        report['buildings'].append(b)
        fp_parts = [p for p in building_parts(models, rec, d) if p['key'] in pl['keep']]
        fp_axis = pl.get('axis') or (1.0, 1.0)
        fm_lift = None if pl.get('r15') else fm      # (covered_cells: the map for R-15a's lift; the bound's building keeps R-15's)
        footprints['buildings'].append(dict(entry=list(e['at']), model=rec['name'], door=d['node'], cells=[list(c) for c in area_rules.covered_cells(
            fp_parts, pl['src'], pl['dst'], k, ground_final, kx=fp_axis[0], kz=fp_axis[1], fm=fm_lift)]))
        cover = set(area_rules.covered_cells(fp_parts, pl['src'], pl['dst'], k, ground_final, kx=fp_axis[0], kz=fp_axis[1], tall=True, fm=fm_lift))
        if pl.get('slice') and e.get('doorless'):      # (measured before the slice: what stays stands on its block)
            x0_b, x1_b, z0_b, z1_b = e['doorless']
            cover = {c for c in cover if x0_b <= c[0] <= x1_b and z0_b <= c[1] <= z1_b}
        covers[tuple(e['at'])] = cover
        occupied.update(cover)
        placed_buildings.append((rec, set(pl['keep']), tuple(e['at'])))
        if rec['name'] in {m2['row']['model'] for m2 in md_list}:
            carriers_of.append(dict(model=rec['name'], entry=tuple(e['at']), boxes=[tuple(p_['bbox']) for p_ in fp_parts], cover=set(cover), src=tuple(pl['src']),
                                    dst=tuple(pl['dst']), k=k, axis=tuple(fp_axis), own=bool(mine)))
        drawn.append((e, rec['name'], d['node'], not mine, cover))
        meet_jobs.append((pl, rec, e, d))
        if not mine:
            report['standins'].append(b)
            standin_tiles.append((tuple(e['at']), e['kind']))
        if rec['name'] in {m2['row']['model'] for m2 in md_list}:
            taken.setdefault(rec['name'], set()).update(set(pl['keep']) | left)      # (a sign left out goes with its building, never stays behind)
        log(f'{mid}: entry {e["at"]} ({e["kind"]}): building of {rec["name"]} {d["node"]} at scale {k}'
            + (' (its own)' if mine else '') + (' SCALED DOWN' if pl['shrunk'] else ''))
        return None
    bt('setup: fits alone, split-building joins, tables')
    def timed_place(e, final=False):
        began = time.time()
        got = place_entry(e, final)
        bt_entries.append((time.time() - began, tuple(e['at']), final))
        return got
    deferred = [e for e in all_entries if timed_place(e) == WAIT]
    for e in deferred:      # D-1125: a door whose building is joined to one not placed yet: after every other entry
        timed_place(e, final=True)
    def place_doorless(e):
        timed_place(e, final=True)
        return tuple(e['at']) in covers
    # FireRed's rock stairs, for which Let's Go's models have no piece: the islands' two stone treads a cell (BUG-9f535b9a)
    steps = os.path.join(out, '%s_steps.glb' % mid)
    if not fm.get('indoor') and fm.get('map_type') != 'MAP_TYPE_UNDERGROUND':
        treads = stand_in.write_steps(steps, fm, ground_final)
        if treads:
            entries_out.append(dict(path='letsgo/%s' % os.path.basename(steps), source="made by rule: FireRed's rock stairs", sha256=hashlib.sha256(open(steps, 'rb').read()).hexdigest()))
            log(f'{mid}: {treads} stone tread(s) on its rock stairs')
    halls, hall_cells = harbour_halls(out, mid, fm, harbours, ground_final)
    entries_out.extend(halls)
    occupied |= hall_cells
    # FireRed's pylons, which Let's Go has no part for, are made in their cells (R15)
    masts = os.path.join(out, '%s_pylons.glb' % mid)
    mast_cells = pylons.write(masts, fm, ground_final)
    if mast_cells:
        entries_out.append(dict(path='letsgo/%s' % os.path.basename(masts), source="made by rule: FireRed's pylons", sha256=hashlib.sha256(open(masts, 'rb').read()).hexdigest()))
        occupied |= set(mast_cells)
        hall_cells |= set(mast_cells)
        log(f'{mid}: {len(mast_cells)} pylon(s) made in their cells: {mast_cells}')
    # the doorless houses are built round what the fit will leave of the others (block_fit.cells_kept), not round the models as they stand now
    stood = set(occupied)
    if not fm.get('indoor'):
        stepped_ = [dict(e_, step=block_fit.way_in(fm, e_, e_['cells'][0])) if e_.get('arrow') else e_ for e_ in all_entries]
        kept_ = block_fit.cells_kept(fm, stepped_, covers, ours=_block_tiles(maps))
        occupied.difference_update(set().union(set(), *covers.values()) - kept_ - hall_cells)
    doorless = doorless_houses.build(mid, fm, all_entries, occupied, place_doorless, log=log) if md_list else set()      # after every way in has its building
    occupied |= stood
    def make_donor_of(e_o, o_):
        """BUILDING-BACKS-1221 B4: a way in with no building of its own on its map (the Safari Zone's way out) takes the building Let's Go draws at the OTHER outdoor way into
        the same room (Fuchsia's Safari building): whole, unscaled, its rear wall on the face, its middle on the middle of the arrows; the door and the sign left out. The donor's
        model and door are the pairing of that map's own fit (paired_doors: the world table, the plan and Let's Go's files alone, never another map's result or scenery.json, so a made file is
        the same on a first install and in any order the maps are made); a way in with no such building stays as today (D-1128).
        Returns (the glb, pl, rec, door) of the donor's placement, or None."""
        side_o = o_['side']
        for mid2, fm2 in maps.items():
            if mid2 == mid or fm2.get('indoor'):
                continue
            pairs_2 = None
            for e2 in world_fit.entries(fm2, maps):
                if e2['map'] != e_o['map'] or e2['kind'] == 'cave' or back_opening(fm2, e2) is not None:
                    continue
                if pairs_2 is None:
                    pairs_2 = paired_doors(models, maps, mid2)
                row_b, node_b = pairs_2.get(tuple(e2['at']), (None, None))
                if row_b is None:
                    continue
                rec_d = models.stand_in(row_b['area'], row_b['model'], (row_b['root'][0], row_b['root'][1], SCALE))
                door_d = next((d_ for d_ in rec_d['doors'] if d_['node'] == node_b), None)
                if door_d is None or door_d['opening'] != side_o:
                    continue      # (a quarter turn of the donor is not made: the entry stays as today)
                parts_d = building_parts(models, rec_d, door_d)
                keep_d = {p_['key'] for p_ in parts_d} - {tuple(k_) for k_ in door_d.get('parts') or ()} - set(standin_signs(parts_d, {p_['key'] for p_ in parts_d}))
                if not keep_d:
                    continue
                x0_, x1_, z0_, z1_ = world_fit._bbox([v_ for p_ in parts_d if p_['key'] in keep_d for _, tri_ in p_['tris'] for v_ in tri_])
                src_d = {'down': ((x0_ + x1_) / 2, z0_), 'up': ((x0_ + x1_) / 2, z1_), 'left': (x1_, (z0_ + z1_) / 2), 'right': (x0_, (z0_ + z1_) / 2)}[side_o]
                low_d = min(v_[1] for p_ in parts_d if p_['key'] in keep_d for _, tri_ in p_['tris'] for v_ in tri_)
                dy_d = area_rules.sill_dy([p_ for p_ in parts_d if p_['key'] in keep_d], src_d, o_['face'], 1.0, ground_final, low_d, area_rules.walked(fm))
                pl_d = dict(rec=rec_d, door=door_d, keep=keep_d, scale=1.0, dy=dy_d, src=src_d, dst=o_['face'], axis=None)
                dst_d = os.path.join(out, '%s_%d.glb' % (mid, len(entries_out)))
                info_d = convert_pl(pl_d, rec_d, dst_d)
                entries_out.append(dict(path='letsgo/%s' % os.path.basename(dst_d), source='bin/archive/field/%s/%s.gfpak' % (rec_d['area'], rec_d['name']),
                                        sha256=hashlib.sha256(open(dst_d, 'rb').read()).hexdigest(), building=True, **info_d))
                report['no_building'] = [t_ for t_ in report.get('no_building', []) if tuple(t_) != tuple(e_o['at'])]
                report.setdefault('backs', []).append(dict(tile=list(e_o['at']), donor=list(e2['at']), donor_map=mid2, pieces=1, gap=None))
                log(f'{mid}: entry {e_o["at"]}: a back from the building of {mid2} {list(e2["at"])} ({rec_d["name"]}), whole, its rear wall on the face (BUILDING-BACKS-1221 B4)')
                return dst_d, pl_d, rec_d, door_d
        log(f'{mid}: entry {e_o["at"]}: no donor building for the way in (the other outdoor way into room {e_o["map"]} has no model door paired with it): nothing placed (BUILDING-BACKS-1221 B4)')
        return None
    for e_o in all_entries:      # a back way in with no building on the map at all takes one first: the block step opens it as any other
        o_ = back_opening(fm, e_o) if e_o['kind'] != 'cave' else None
        if o_ is None or tuple(e_o['at']) in glb_of or any(set(map(tuple, o_['cells'])) & set(cov) for cov in covers.values()):
            continue
        if any(one_building(fm, h_, e_o) and tuple(h_['at']) in glb_of for h_ in all_entries if h_ is not e_o):
            continue
        got = make_donor_of(e_o, o_)
        if got is not None:
            at = tuple(e_o['at'])
            glb_of[at], pl_of[at], covers[at] = got[0], got[1:], set()
    leaves = {}
    if md_list and not fm.get('indoor'):      # rule B (D-1363): every building on a FireRed block stands on the block, its doorway cut at the entry
        stepped = [dict(e_, step=block_fit.way_in(fm, e_, e_['cells'][0])) if e_.get('arrow') else e_ for e_ in all_entries]
        houses = block_houses(stepped, glb_of, pl_of, covers, lambda rec, d: building_parts(models, rec, d), turned=lambda e_, d_: turned_away(fm, e_, d_))
        housed = {tuple(e_['at']) for h_ in houses for e_ in h_['entries']}
        def narrower(h_, box):
            e_ = h_['entries'][0]
            if e_['kind'] != 'house' or keeps_its_own(e_, h_['entries']):
                return False
            pick = narrower_house(models, md_list, e_, box, fm, ground_final)
            if pick is None:
                return False
            convert_pl(pick, pick['rec'], h_['path'])
            at = tuple(e_['at'])
            pl_of[at] = (pick, pick['rec'], pick['door'])
            meet_jobs[:] = [(pick, pick['rec'], j[2], pick['door']) if tuple(j[2]['at']) == at else j for j in meet_jobs]
            return True
        blocked, refitted = block_fit.run(mid, fm, houses, log=log, ours=_block_tiles(maps),
                                          unhoused=[e_ for e_ in stepped if e_['kind'] != 'cave' and tuple(e_['at']) not in housed], ground=ground_final,
                                          narrower=narrower)
        doorless |= blocked      # rule e: no cell of a block is a fill cell
        for h_ in refitted:
            own_at = tuple(h_['entries'][0]['at'])
            leaves.update({tuple(e_['at']): (h_.get('stretch') or (1.0, 1.0, 0.0, 0.0), block_fit.faces(fm, e_)[0], pl_of[own_at], e_) for e_ in h_['entries']})
        # the ground meets, and the cut by pieces reads, each building where the step left it
        meet_jobs[:], cut_jobs[:] = fitted_jobs(meet_jobs, cut_jobs, refitted)
        if refitted:
            shas = {os.path.basename(h['path']) for h in refitted}
            for e_ in entries_out:
                if os.path.basename(e_['path']) in shas:
                    e_['sha256'] = hashlib.sha256(open(os.path.join(out, os.path.basename(e_['path'])), 'rb').read()).hexdigest()
    # SF-4c: an entry drawn by a host's building names the building placed for the host (a stand-in, when its own did not fit)
    bt('place_entry for every entry')
    placed_at = {tuple(b['tile']): b for b in report['buildings'] if not b.get('shared')}
    for b in report['buildings']:
        if b.get('host') and tuple(b['host']) in placed_at:
            b['model'], b['door'] = placed_at[tuple(b['host'])]['model'], placed_at[tuple(b['host'])]['door']
    # R2 (receipts 12-06 #7): the ground meets each placed building, never covers it: set down to its floor under its foundation and on its door's
    # apron (the entry's cells and the cell in front of them), nowhere else; the game draws the height map where it changed (`reshaped`).
    # R3: then the parts of a building still below the final ground are counted (`sunk_parts`).
    report['sunk_parts'] = []
    reshaped, own_grounds, r2_met, aprons = set_ground_down(fm, mid, models, meet_jobs, grid, res, w, h, reshaped, log)
    for pl, rec_m, e_m, d_m in meet_jobs:
        if e_m['kind'] == 'cave':      # (a cave's mouth is cut into its hill: its parts are below the hill's ground by design)
            continue
        parts_m = [p_ for p_ in building_parts(models, rec_m, d_m) if p_['key'] in pl['keep']]
        kx_m, kz_m = pl.get('axis') or (1.0, 1.0)
        for node_m, depth_m in area_rules.sunk_parts(parts_m, pl['src'], pl['dst'], pl['scale'], pl['dy'], lambda x, z: terrain.sample_lerp(res, grid, x, z), kx_m, kz_m):
            report['sunk_parts'].append(dict(tile=list(e_m['at']), kind=e_m['kind'], model=rec_m['name'], node=node_m, depth=round(depth_m, 3)))
    if report['sunk_parts']:
        log(f'{mid}: R3 {len(report["sunk_parts"])} part(s) of a placed building below the ground: ' + ', '.join(f'{x["node"]} {x["depth"]}' for x in report['sunk_parts'][:6]))
    # D-1152: a building cut by pieces over the cells it still covered at its best pinned fit (cut_cells_ok): what stands between a quarter tile and the
    # clearance over them goes, the edges closed (the deck's cut), read against the ground as the buildings left it
    if cut_jobs:
        blocked_c = {(x_, z_) for z_ in range(h) for x_ in range(w) if not area_rules.walkable(fm, x_, z_)}
        ground_c = lambda x, z: terrain.sample(res, grid, x, z)
        for rec_c, dst_c, cells_c, e_c, name_c in cut_jobs:
            gone_c, closed_c = scene_ground.cut_over_cells(dst_c, cells_c, blocked_c, ground_c, world_fit.HIGH, world_fit.CLEARANCE)
            rec_c['sha256'] = hashlib.sha256(open(dst_c, 'rb').read()).hexdigest()
            log(f'{mid}: entry {e_c["at"]} ({e_c["kind"]}): {name_c} CUT by pieces over {list(cells_c)}: {sum(gone_c.values())} piece(s) taken, '
                f'{sum(closed_c.values())} edge(s) closed (D-1152)')
            report.setdefault('cut_buildings', []).append(dict(tile=list(e_c['at']), model=name_c, cells=[list(c_) for c_ in cells_c],
                                                              pieces=sum(gone_c.values()), closed=sum(closed_c.values())))
    bt('meeting the ground (sunk parts, cuts)')
    # D-614 (maps batch 1): where a stand-in building takes an entry and the model's own building of that entry stands there too (its door
    # was too far from the entry to pair), the model's own building is hidden WHOLE, every part of its group as one unit; the stand-in
    # takes its place (D-595: a stand-in for that building alone; never some parts of a building hidden and others kept).
    bt('backs and stand-ins')
    if map_generation(mid) >= 4:
        for md in md_list:
            taken_here = taken.get(md['rec']['name'], set())
            by_group = {}
            for p in md['rec']['wparts']:
                if p['verts']:
                    by_group.setdefault(p['group'], []).append(p)
            log(f'{mid}: D-614 looks at {len(by_group)} part groups for {len(standin_tiles)} stand-in entries ({sum(1 for ps in by_group.values() if any(chr(99) + "ombldg_gate" in q["path"].lower() or "labo" in q["path"].lower() for q in ps))} gate or lab groups)')
            for (tx_, tz_), kind_ in standin_tiles:
                for g_, ps in sorted(by_group.items()):
                    keys = {(p['group'], p['first']) for p in ps}
                    if keys & taken_here or keys & md['gone']:
                        continue
                    is_gate = any('combldg_gate' in q['path'].lower() for q in ps)
                    is_lab = any('labo' in q['path'].lower() for q in ps)
                    if not (is_gate and kind_ == 'gate') and not is_lab:
                        continue      # only a gate (for a gate's entry) or the lab: a landmark (Silph Co.) keeps its own model
                    x0, x1, z0, z1 = world_fit._bbox([v for p in ps for v in p['verts']])
                    # its door may be too far from the entry to pair (a gate drawn up to PAIR_REACH+ cells from FireRed's): the nearest such entry
                    near = math.hypot(max(x0 - tx_, 0.0, tx_ - x1), max(z0 - tz_, 0.0, tz_ - z1))
                    if near <= 9.0 and (x1 - x0) <= 10 and (z1 - z0) <= 10:
                        md['gone'] |= keys
                        log(f'{mid}: the model own building at x {x0:.1f}..{x1:.1f} z {z0:.1f}..{z1:.1f} ({len(keys)} parts) stands at the entry {(tx_, tz_)} '
                            f'({kind_}) a stand-in takes: hidden whole (D-614)')
            # (the same rule for a gate no entry reaches at all: FireRed has no way in there, so the model's gate there has no place; whole too)
            for g_, ps in sorted(by_group.items()):
                keys = {(p['group'], p['first']) for p in ps}
                if keys & taken_here or keys & md['gone'] or not any('combldg_gate' in q['path'].lower() for q in ps):
                    continue
                x0, x1, z0, z1 = world_fit._bbox([v for p in ps for v in p['verts']])
                if (x1 - x0) <= 10 and (z1 - z0) <= 10:
                    md['gone'] |= keys
                    log(f'{mid}: the model own gate at x {x0:.1f}..{x1:.1f} z {z0:.1f}..{z1:.1f} ({len(keys)} parts) has no way in of FireRed: hidden whole (D-614)')
    # CAVE-GATE-OPEN-1221: an outdoor cave's gate has its opening between the posts, from the door cell's outer edge back to the gate's back; nothing of the
    # model's ground or cliffs stands in it above the floor one walks in on (gate_opening). `gate_openings`: [(opening, floor)] for this map's gates.
    bt('generation 4 rules')
    gate_openings = []
    gate_cells = set()     # stones-before-door: the blocked cells under a gate's own posts and walls
    gate_laid = set()      # the samples a gate's floor was laid on (they wear dirt in the hole picture)
    if not cave:
        for at_o, (pl_o, rec_o, d_o) in sorted(pl_of.items()):
            e_o = next((e for e in all_entries if tuple(e['at']) == at_o), None)
            if e_o is None or e_o['kind'] != 'cave' or d_o.get('opening') not in gate_opening.OUTWARD:
                continue
            src_o, dst_o, k_o = pl_o['src'], pl_o['dst'], pl_o['scale']
            kx_o, kz_o = pl_o.get('axis') or (1.0, 1.0)
            tris_o = gate_opening.placed([tri for p_o in building_parts(models, rec_o, d_o) if p_o['key'] in pl_o['keep'] for _, tri in p_o['tris']],
                                         src_o, dst_o, k_o, pl_o['dy'], kx_o, kz_o)
            op_o = gate_opening.opening_of(tris_o, at_o, d_o['opening'])
            if op_o is None:
                continue
            floor_o = terrain.sample(res, grid, at_o[0], at_o[1])
            gate_openings.append((op_o, floor_o))
            things_o = {tuple(s['at']) for s in fm.get('signs') or ()} | {(i % w, i // w) for i, v in enumerate(fm['cells']) if (v & 0x3ff) in set(fm.get('tree_metatiles') or ())}
            gate_cells |= gate_opening.covered_cells(tris_o, fm['tiles'], things_o)
            glb_g = glb_of.get(tuple(at_o))
            if glb_g and os.path.exists(glb_g):
                # a gate reads as a way in with a black mouth between its posts, just behind the arch (gate_opening.dark_sheet)
                sheet_g = gate_opening.dark_sheet(op_o, floor_o, gate_opening.roof_underside(tris_o, op_o, floor_o, max(v[1] for t_ in tris_o for v in t_)), at_o)
                scene_ground.dark_sheet(glb_g, sheet_g['a'], sheet_g['b'], sheet_g['y0'], sheet_g['y1'])
                for r_ in entries_out:
                    if r_['path'].endswith(os.path.basename(glb_g)):
                        r_['sha256'] = hashlib.sha256(open(glb_g, 'rb').read()).hexdigest()
                log(f'{mid}: entry {list(at_o)} (cave): a black doorway behind the arch, {sheet_g["y0"]:.2f}..{sheet_g["y1"]:.2f} high (CAVE-GATE-OPEN-1221)')
            log(f'{mid}: entry {list(at_o)} (cave): the gate\'s opening, between its posts at {op_o["lat"][0]:.2f}..{op_o["lat"][1]:.2f} and '
                f'{op_o["depth"][0]:.2f}..{op_o["depth"][1]:.2f} along the way in, holds none of the model\'s ground or cliffs above the floor {floor_o:.2f} (CAVE-GATE-OPEN-1221)')
        # V10 (BUG-ba8e76dc): a way in no gate fits is FireRed's black doorway, never nothing (sevii_fronts.bare_mouths)
        notches, mouth_records, mouth_lines = sevii_fronts.bare_mouths(out, mid, fm, all_entries, report.get('no_building', []), lambda x, z: terrain.sample(res, grid, x, z))
        gate_openings += notches
        entries_out.extend(mouth_records)
        for line in mouth_lines:
            log(line)
    forced_holes, wet_raised = set(), None
    if md_list:
        reshaped, forced_holes, wet_raised = finish_ground(dict(fm, id=mid), md_list, w, h, res, grid, walked['bridge_o'] if firered else map_offset,
                                                           set(walked['lost']) | aprons, reshaped, own_grounds, gate_openings, cave, firered, log)
    gate_laid |= forced_holes      # (they wear dirt in the hole picture)
    # ledge-slabs (12-21): a ledge row has ONE bank. The cells a Let's Go cliff piece is the drop of are read from the models here (as covered_ledges does for a
    # town); of the rows the piece gives on few cells, the piece is cut from those cells (the game's face is drawn alone there).
    bt('gate openings')
    bank_cut = []
    bank_caps = []
    if not cave and ledge_cells(fm):
        tris_b = [t for md in md_list for t in terrain.cliff_triangles(md['rec']['m'], md['root'], CLIFF_MATERIAL)]
        have_b = spanning_ledge_cells(ledge_cells(fm), tris_b, lambda x, z: terrain.sample(res, grid, x, z))
        whole_b, cut_b = ledge_rule.one_bank(ledge_cells(fm), have_b)
        # ledge-ends-torn: the model's end caps beside a row the game's face is alone on go whole (their pieces, not cells)
        bank_caps = ledge_rule.end_caps([[tuple(v) for v in t] for t in tris_b], ledge_cells(fm), whole_b, lambda x, z: terrain.sample(res, grid, x, z))
        if bank_caps:
            log(f'{mid}: ledge rows with one bank: {len(bank_caps)} end cap(s) of the model\'s bank beside a row the game\'s face is alone on are left out')
        bank_cut = [(x_b, z_b, d_b) for x_b, z_b, d_b in ledge_cells(fm) if [x_b, z_b] in cut_b]
        if bank_cut:
            log(f'{mid}: ledge rows with one bank: the model\'s own piece is cut from {len(bank_cut)} cell(s) of rows it gives the drop on few cells of, the game\'s face is drawn alone there')
    # S-7: one grass for every patch. A patch of FireRed's tall grass (cells side by side) is drawn with the area's own
    # Let's Go grass when its models cover every cell of it, else with the kit's grass on every cell of it: never two
    # kinds in one patch.
    bt('bank cuts')
    grass_have = set()
    for md in md_list:
        md['aparts'] = md.get('aparts') or model_aparts(md)      # (made above for a map with a decor row that may claim an entry)
        for p in md['aparts']:
            for name, tri in p['tris']:
                if scenery_kinds.is_encounter_grass(name):
                    grass_have.add(area_rules.cell_of(sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3))
    kit_grass = area_rules.kit_grass(g_cells, grass_have, cave)
    # fences-one-rule (D-1347): every outdoor fence by one rule, per run of FireRed's fence cells; the pieces that go are marked on their models.
    fence_plan_ = fence_apply.plan_map(fm, md_list, SCALE)
    for line in (fence_plan_ or {}).get('log', []):
        log(f'{mid}: {line}')
    jump_cells = ledge_jump_cells(fm)   # R24 (F3), route4-ledge-again: the ledges whose faces keep their picture (every map's, not only the `north` ones')
    faces_before = set()   # S-16: the cells one walks on that wore a cliff's face picture before it was taken off
    # C39: the standing pieces are set down on the ground as it is written. On FireRed's ground the ponds' beds (S-17, below) lower it under
    # the water cells after the scenes are made, so the same beds are lowered here, into the grid the feet are measured on (checked equal below).
    stand_grid = grid
    if firered and md_list:
        stand_grid = [row[:] for row in grid]
        if laid_sea:
            # SF-9h: a map on a laid sea has its beds under that sea (SV-8, `sea_beds`); the sea never moves, so its plane is SEA_LEVEL
            lower_pond_beds(stand_grid, res, harbour_rules.one_water(True, area_rules.ponds(fm, lambda x, z: terrain.sample(res, grid, x, z)), [SEA_LEVEL])[1])
        else:
            lower_pond_beds(stand_grid, res, area_rules.ponds(fm, lambda x, z: terrain.sample(res, grid, x, z)))
    bt('grass, jump cells, pond beds')
    log(f"{mid}: field buildings time: " + ', '.join('%s %.1f s' % (n, t) for n, t in bt_marks))
    for t_, at_, final_ in sorted(bt_entries, reverse=True)[:5]:
        log(f"{mid}: field buildings time: entry {at_}{' (final)' if final_ else ''} took {t_:.1f} s of {len(bt_entries)} entries")
    clock.mark('buildings')
    edge_squares = neighbour_ground_squares(fm, maps, made, later)      # D-1016 (a); BUG-7fe14cbb: the later neighbours' cells too
    water_seen = {}      # route20-horizon-wedges: the water sheets the map's models keep, so a second model's twin of one is dropped (area_rules.water_twin)
    # Pass 3, every model's own scene: SF-5, SF-8, SF-9, SF-10, ground; without the buildings placed above.
    for md in md_list:
        rec, root, s, fit = md['rec'], md['root'], SCALE, md['fit']
        tx, tz = root[0], root[1]
        m = rec['m']
        decor, follow = set(), {}
        why_ = []
        if area_rules.decor_on(md['cave']):      # OB-6: every outdoor map
            # BUG-c2364d7b (design DECOR-HOUSE-CARRY-REVIEW, pick D): Let's Go's own door-less houses that no entry's building carries (the node rule stopped the
            # Gym and the Center carrying them) stay where the model has them when they stand on FireRed's blocked cells, else follow the one own building
            # they touch (its placement, never joining its part set or its fit), else one squeeze, else are left out whole and named.
            door_keys = set().union(*[set(d_.get('parts', [])) for d_ in rec['doors']]) if rec.get('doors') else set()
            door_boxes = [tuple(p_['bbox']) for p_ in md['aparts'] if p_['key'] in door_keys]
            decor, follow = area_rules.decor_houses(md['aparts'], fm, md['gone'], taken.get(rec['name'], set()), door_boxes,
                                                    [c_ for c_ in carriers_of if c_['model'] == md['row']['model']], {tuple(e_['at']) for e_ in all_entries}, occupied, why=why_, deep=mid in area_rules.DECOR_DEEP_MAPS)
            area_rules.house_with_its_other_kinds(md.get('whole', []), {p_['key'] for p_ in md['aparts']}, decor, follow)      # OB-7
            for w_ in why_:
                log(f'{mid}: decor house left out ({w_[0]}): {w_[1]} part(s) at x {w_[2][0]}..{w_[2][1]} z {w_[2][2]}..{w_[2][3]} (BUG-c2364d7b)')
            if os.environ.get('FR3D_DECOR_DEBUG'):
                for c_ in carriers_of:
                    if c_['model'] == md['row']['model']:
                        log(f'{mid}: DECOR-DEBUG carrier entry {c_["entry"]} own {c_["own"]} src {c_["src"]} dst {c_["dst"]} k {c_["k"]} axis {c_["axis"]} boxes {[[round(v, 1) for v in b_] for b_ in c_["boxes"]][:6]}')
            if decor:
                log(f'{mid}: {len(decor)} part(s) of Let\'s Go\'s own houses on cells FireRed blocks, no entry\'s building: drawn where the model has them (BUG-c2364d7b)')
            for key_, f_ in sorted(follow.items()):
                md['shift'][key_] = (f_['dx'] / SCALE, f_['dz'] / SCALE, f_['kx'], f_['kz'], (f_['cx'] - tx) / SCALE, (f_['cz'] - tz) / SCALE)
            for ent_ in sorted({tuple(f_['entry']) for f_ in follow.values()}):
                fs_ = [f_ for f_ in follow.values() if tuple(f_['entry']) == ent_]
                log(f'{mid}: {len(fs_)} part(s) of a decor house ' + (f'follow the building of entry {list(ent_)}' if ent_ else 'slid along their row') + f': box {fs_[0]["box"]}, moved ({fs_[0]["dx"]:+.2f}, {fs_[0]["dz"]:+.2f}), '
                    f'scale x {fs_[0]["kx"]:.2f} z {fs_[0]["kz"]:.2f}' + (f', squeezed {fs_[0]["squeeze"]}' if fs_[0]['squeeze'] else '') + ' (BUG-c2364d7b)')
        # OB-8: every building that goes is named, in the log and in the map's scenery.json (`fit.buildings_left_out`), with the reason.
        for lo_ in area_rules.buildings_left_out(md.get('whole', []), md['gone'] - decor - set(follow), md['aparts'], why_, PAIR_REACH):
            report.setdefault('buildings_left_out', []).append(lo_)
            log(f"{mid}: building x {lo_['box'][0]:.1f}..{lo_['box'][1]:.1f} z {lo_['box'][2]:.1f}..{lo_['box'][3]:.1f} ({lo_['parts']} parts, {lo_['triangles']} triangles) not drawn: {lo_['why']} (OB-8)")
        gone = (md['gone'] - decor - set(follow)) | (set() if md['cave'] else area_rules.notice_boards(md['aparts']))      # MC-4: a cave keeps its board, with its glass, on FireRed's sign

        if not fm['connections']:
            # S-19: a map joined to no other has no neighbour whose buildings stand beyond its edge: a building part wholly
            # outside the map is a piece of the model with no place in FireRed (Viridian Forest's own south gate stands beyond
            # its edge and was not used: its roof floated in the sky).
            gone = gone | {p['key'] for p in md['aparts'] if p['kind'] == 'building' and not inside(p['centre'])}
        if not md['cave'] and md['row']['model'] in carried_models():
            # CE-9: a model drawn by two maps draws on each only the pieces that stand on that map's own cells (Cerulean's town004_00
            # was drawn whole over Route 24 too: every building twice)
            gone = gone | area_rules.parts_beyond(md['aparts'], inside)
        placed = taken.get(rec['name'], set())
        old = md['grid']
        ground = lambda x, z, g=old, mres=md['res']: terrain.sample(mres, g, x, z)
        # The heights the geometry moves by: FireRed's ground against the model's own, or the seam's offset.
        if firered:
            lift = lambda x, z, old=old, mres=md['res'], tx=tx, tz=tz: (
                terrain.sample(res, grid, x * s + tx, z * s + tz) - terrain.sample(mres, old, x * s + tx, z * s + tz)) / s
        elif md['offset'] or map_offset or reshaped is not None:
            lift = lambda x, z, o=md['offset'] + map_offset: o / s
        else:
            lift = None
        # C39: on FireRed's ground every tree, hedge and boulder stands on it by its foot (gf2glb.standing_seats): the ground the game draws
        # there, not the model's ground moved by the change under the piece's middle (a Route 1 tree whose own ground the model's height map
        # does not hold stood 0.5 to 2.8 tiles over FireRed's; tools/letsgo/float_census.py checks every foot).
        stand_at = (lambda x, z, tx=tx, tz=tz: terrain.sample(res, stand_grid, x * s + tx, z * s + tz) / s) if firered else None
        # A card of a tree mesh with no trunk keeps its authored height over the ground (scenery_kinds.standing_seats): the model's own ground under
        # it, None where the model draws none (a named stop, CardNoGround).
        authored_at = (lambda x, z, tx=tx, tz=tz, mres=md['res'], g=old, hl=md['holes']: (lambda a: None if a is None else a / s)(
            authored_ground(mres, g, hl, x * s + tx, z * s + tz))) if firered or reshaped is not None else None
        # C39b (BUG-85342e11): on a map that keeps its own ground, where the levelling reshaped it (S-1: the model's ground is taken away and the game
        # draws the height map), a tree, hedge or boulder whose foot stands there is set down by its foot on that ground too, not moved by the change
        # under its part's middle (`thing_lift`): on 0.20.5's files 283 pieces stood higher over the ground than Let's Go has them, 101 by more than
        # a tenth of a tile, up to 1.5 (Viridian, Route 6, Pewter, Fuchsia, Celadon). Elsewhere (stand None) a piece keeps Let's Go's own height over
        # its ground, and so does one the model drew over no ground of its own; only the parts a seat moves change (seat_moves_only).
        if not firered and reshaped is not None:
            def stand_at(x, z, tx=tx, tz=tz, mres=md['res'], g=old, hl=md['holes']):
                xt, zt = x * s + tx, z * s + tz
                if not in_reshaped(xt, zt) or authored_ground(mres, g, hl, xt, zt) is None:
                    return None
                return terrain.sample(res, stand_grid, xt, zt) / s
        # What stands on ground reshaped beyond one level moves with it (the ground itself is taken away there).
        thing_lift = None
        if area_rules.wants_thing_lift(firered, reshaped, False):
            thing_lift = lambda x, z, old=old, mres=md['res'], tx=tx, tz=tz, o=md['offset'] + map_offset: (
                terrain.sample(res, grid, x * s + tx, z * s + tz) - terrain.sample(mres, old, x * s + tx, z * s + tz) - o) / s
        if floor_plan:      # review of #1697: in a planned cave a thing moves with the floor it stands on, by the plan's height less the model's there
            thing_lift = cave_plan.thing_lift(floor_plan, grid, res, md, s, tx, tz, md['offset'] + map_offset)
        # Q1 (BUG-85342e11): a tree, hedge or boulder moves whole, by its foot: the move of each of its parts is the one of the part that holds the foot
        # (gf2glb: the seat on FireRed's ground, else the lift at that part's middle). SF-5 and SF-15 measure what stands below head height where it is
        # drawn, so they read that one move for the whole thing (a crown measured by its own part's lift stood higher than it is drawn).
        thing_dy = lambda t, lift=lift, stand_at=stand_at, thing_lift=thing_lift, tx=tx, tz=tz: area_rules.thing_move(t, s, tx, tz, lift, stand_at, thing_lift)
        aparts = [p for p in md['aparts'] if p['key'] not in gone]
        aparts = [area_rules.moved_part(p, follow[p['key']]) if p['key'] in follow else p for p in aparts]      # a decor house stands where it follows
        up = lambda x, z, old=old, mres=md['res']: terrain.sample(res, grid, x, z) - terrain.sample(mres, old, x, z)
        aparts = scene_fits(md, aparts, placed, fm, ground, ground_final, log, mid, footprints, [c for e in all_entries for c in e['cells']], thing_dy, north, lift=up, maps=maps,
                            placed_files=[os.path.join(out, os.path.basename(r['path'])) for r in entries_out if r.get('building')])
        ladder_keep = set()
        if cave:
            # MC-3 under D-899: each FireRed ladder warp to another floor of the cave is paired with the one Let's Go ladder on or within one cell of it and that
            # ladder is moved onto the warp cell; a warp with none or two is skipped and logged; any other ladder is taken away (cull). The move is printed.
            lads = [t for t in area_rules.things(aparts) if t['kind'] == 'ladder']
            moves, no_ladder = area_rules.ladder_moves(lads, cave_warps, lambda line: log(f'{mid}: {line}'))
            if floor_plan:
                stand_ladders_north(mid, md, lads, moves, cave_warps, log, ladder_keep, ladders_kept)
            else:
                sruns = area_rules.hole_sample_runs(md['holes'], md['res'])
                move_ladders_with_their_openings(mid, md, lads, moves, cave_warps, sruns, w, h, log, ladder_keep, ladders_kept, open_cells, ladder_cells, LADDERS_LEFT)
            log(f'{mid} {md["row"]["model"]}: {len(lads) - len(moves)} ladder(s) with no warp near taken away; warps with no ladder: {[list(c) for c in no_ladder]}')
            report['warps_without_ladder'] = report.get('warps_without_ladder', []) + [list(c) for c in no_ladder]
        # SF-5 measured where things will be drawn: on the map's final ground, each part moved up as convert moves it (`up`, defined above the scene fits).
        culled, kept, n_culled = area_rules.cull(aparts, fm, ground_final, keep=set(placed) | ladder_keep, log=log, lift=up, by_cell=north, thing_dy=thing_dy)
        culled = culled | md.get('over_gone', set())      # rule P: the props that have no place near (prop_fits)
        report['props_left_out'] = report.get('props_left_out', []) + md.get('props_left_out', [])
        culled_total += n_culled
        # saffron-stairs-ramp (decided 12-21): where the border blend raised or lowered the ground under the model's own stairs, flower beds and low walls, the
        # game's ramp stays and the pieces it runs through go (area_rules.ramp_pieces: the seam delta over the foot's cell and the foot off the drawn ground)
        ramped = area_rules.ramp_pieces([p_ for p_ in aparts if p_['key'] not in culled and p_['key'] not in placed], ground_final, (lambda x, z, o=md['offset'] + map_offset: o),      # (a piece moves by its model's offset, as convert moves it: not by the ramp)
                                        (lambda x, z, g=seam_grid: terrain.sample(res, g, x, z)) if seam_grid is not None and not md['cave'] and not firered else None,
                                        blocked=lambda x, z: 0 <= area_rules.cell_of(x, z)[1] < h and 0 <= area_rules.cell_of(x, z)[0] < w and fm['tiles'][area_rules.cell_of(x, z)[1]][area_rules.cell_of(x, z)[0]] == 'X')
        if ramped:
            culled = culled | ramped
            kept = [t for t in kept if not any(p_['key'] in ramped for p_ in t['parts'])]
            log(f'{mid} {md["row"]["model"]}: {len(ramped)} stair, flower bed or low wall piece(s) the border blend left standing through the game\'s ramp taken away (saffron-stairs-ramp)')
        beds = area_rules.raised_beds([p_ for p_ in aparts if p_['key'] not in culled and p_['key'] not in placed], fm, ground_final, (lambda x, z, o=md['offset'] + map_offset: o))
        if beds:
            culled = culled | beds
            kept = [t for t in kept if not any(p_['key'] in beds for p_ in t['parts'])]
            log(f'{mid} {md["row"]["model"]}: {len(beds)} raised flower bed piece(s) on a cell one walks on taken away (BUG-ea42e471)')
        strip_boxes += [p_['bbox'] for p_ in aparts if p_.get('raised') and p_['key'] in culled]      # BUG-65bc14c9: where a raised strip stood (tiles)
        # SF-5b: a thing taken away that lay over the ground (a flower bed) leaves the ground Let's Go painted under it for it: where that is of a
        # kind no ground round it is, convert paints it as the ground round it (gf2glb.repaint_under), in model units.
        covers = area_rules.covered_ground(aparts, culled, ground)
        for x0, x1, z0, z1 in covers:
            log(f'{mid} {md["row"]["model"]}: the ground under a thing taken away that lay over it (x {x0:.2f}..{x1:.2f} z {z0:.2f}..{z1:.2f}) '
                f'reads as the ground round it where it is of another kind (SF-5b)')
        under = [((x0 - tx) / s, (x1 - tx) / s, (z0 - tz) / s, (z1 - tz) / s) for x0, x1, z0, z1 in covers]
        if fm.get('rails'):
            rail_fenced |= {area_rules.cell_of(*t['centre']) for t in kept if t['kind'] == 'fence'} & fm['rails']
        # CE-5: a fountain's water belongs to its fountain: it stays or goes with it, and SF-9 does not judge it.
        fountain_boxes = []
        for t in area_rules.things(aparts):
            if t['kind'] != 'prop' or not any(scenery_kinds.is_fountain(n) for p in t['parts'] for n, _ in p['tris']):
                continue
            x0, x1, z0, z1 = t['bbox']
            water_parts = [p for p in aparts if p['kind'] == 'water' and p['bbox'][0] >= x0 - 0.05 and p['bbox'][1] <= x1 + 0.05
                           and p['bbox'][2] >= z0 - 0.05 and p['bbox'][3] <= z1 + 0.05]
            if all(p['key'] in culled for p in t['parts']):
                culled = culled | {p['key'] for p in water_parts}
            else:
                fountain_boxes.append((x0 - 0.05, x1 + 0.05, z0 - 0.05, z1 + 0.05))
        fountain_boxes += md.get('fountain_water_boxes', [])      # (a drop judges the model's own triangles, where the fountain stood before its fit)
        log(f'{mid} {md["row"]["model"]}: {n_culled} thing(s) standing on cells one walks on taken away (SF-5); '
            f'{len(gone)} part(s) with no FireRed place (SF-4)')
        houses = {}
        for p in aparts:
            if p['key'] in placed:
                houses.setdefault(p['group'], []).append(p)
        kept = kept + [dict(kind='building', parts=ps, centre=ps[0]['centre']) for ps in houses.values()]
        things_by_model.append((md['row']['model'], kept))
        rocks_by_model.append((md['row']['model'], area_rules.boulders(aparts, cave=md['cave'])))      # MC-11: a cave's rock is the whole stone
        if not md['cave'] and not md['rec'].get('lane'):        # R17: a fitted model's things stand at fitted places: another map's fill would convert them from the unfitted file. MC-8: a cave's things are never a fill for another map (Route 4's file changed when they were)
            # Only the kinds a fill takes (area_rules.fill: trees, signs, fences; rocks come from the boulders): a building's or a prop's
            # parts and triangles were most of what the whole run kept (5 GB by Mt. Moon, 6 GB by Cerulean).
            kept_models.append(dict(model=md['row']['model'], area=md['area'], root=md['root'],
                                    things=[t for t in kept if t['kind'] in FILL_KINDS], rocks=area_rules.boulders(aparts)))
        kept_trees += [[round(t['centre'][0], 2), round(t['centre'][1], 2)] for t in kept if t['kind'] == 'tree']
        skip = gone | culled | placed
        floor_keys = terrain.floor_face_keys(m, md['root'], md['floor']) if md['cave'] else set()
        sky_ground_max = (max(max(row) for row in old) if old else 0.0) + md['offset'] + map_offset
        trim = md.get('trim') or set()
        fence_trim = set(md.get('fence_trim') or ())
        prop_trim = md.get('prop_trim') or set()
        # vp-ground-cut (rule D, VP-GROUND-DESIGN section 3): on an outdoor map the ground the game redraws is cut EXACTLY along the marked samples
        # (not dropped by its middle), a wall goes with the top it holds up, and a blocked cell keeps its ground (the mark stops at the walked cell's
        # edge). `cut_mark` is that mark; its squares go to the cut below, and its samples are the holes (`md['cut_mark']`, read at the holes).
        cut_mark = cut_of_model(fm, mid, md, w, h, res, grid, map_offset, reshaped, seam_grid, walk_holes, firered, forced_holes, log)
        mark_squares_model = ground_cut.mark_squares(cut_mark, res, (tx, tz, s)) if cut_mark is not None else []
        walls_gone = set()
        if cut_mark is not None:
            tile_squares = ground_cut.Squares(ground_cut.mark_squares(cut_mark, res))
            walls_gone = terrain.wall_keys_that_go(md['rec']['m'], md['root'], False, lambda tri, sq=tile_squares: ground_cut.fully_cut(tri, sq))
        # seam-gap-closed (Route 18's teeth): a ground triangle past this model's seam that no other model's ground covers is in no file: it stays here
        seam_orphans = set()
        if md['seam'] and not md['cave'] and len(md_list) > 1:
            seam_orphans = terrain.seam_orphans(terrain.ground_tris_of(md['rec']['m'], md['root'], False),
                                                [t for o in md_list if o is not md for _, t in terrain.ground_tris_of(o['rec']['m'], o['root'], o['cave'])], md['seam'])
        # route21-shards: the donor's islets stand in FireRed water; a piece of their block or cliff whose foot rings water goes whole (the bank skirt closes the edge)
        def near_water(x, z, fm=fm):
            return any(0 <= cz < len(fm['tiles']) and 0 <= cx < len(fm['tiles'][cz]) and fm['tiles'][cz][cx] == 'W'
                       for cx, cz in {area_rules.cell_of(x + dx, z + dz) for dx in (-0.55, 0.55) for dz in (-0.55, 0.55)})
        islet_gone = terrain.islet_keys_that_go(md['rec']['m'], md['root'], False, near_water) if not md['cave'] and not firered else set()
        def drop(name, c, seam=md['seam'], seam_orphans=seam_orphans, tx=tx, tz=tz, cave=md['cave'], fountain_boxes=fountain_boxes, trim=trim, fence_trim=fence_trim, prop_trim=prop_trim):
            x, z = c[0] * s + tx, c[1] * s + tz
            # C39 (Q1, 12-08): a tree, hedge or boulder is judged at a seam by its foot (gf2glb.tri_info's last): the model on the foot's side
            # draws it whole, the other none; anything else by the triangle's middle.
            sx, sz = (c[4][0] * s + tx, c[4][1] * s + tz) if c[4] is not None else (x, z)
            if area_rules.seam_cuts(scenery_kinds.kind(name, cave), area_rules.beyond(seam, sx, sz)) and not (c[4] is None and area_rules.tri_key(c[0], c[1], c[2]) in seam_orphans and terrain.is_ground(name, cave)):
                return True
            kind = scenery_kinds.kind(name, cave)
            cell = area_rules.cell_of(x, z)
            if kind == 'tree' and area_rules.tri_key(c[0], c[1], c[2]) in trim:
                return True                                                  # SF-15 option A: a crown triangle below head height over a cell one walks on
            if kind == 'fence' and area_rules.tri_key(c[0], c[1], c[2]) in fence_trim:
                return True                                                  # BUG-2601b098: a fence triangle over a cell FireRed walks
            if kind in ('prop', 'sign') and area_rules.tri_key(c[0], c[1], c[2]) in prop_trim:
                return True                                                  # BUG-2601b098 rule P: a piece of a prop cut away (prop_fits)
            if area_rules.in_the_sky(kind, c[2] * s + md['offset'] + map_offset, sky_ground_max):
                return True                                                  # R-15b: a ground or border triangle above the horizon band
            if scenery_kinds.is_encounter_grass(name) and (cell not in g_cells or cell in kit_grass):
                return True                                                  # SF-8, S-7
            if kind == 'water' and (cell in bridge_cells or any(b[0] <= x <= b[1] and b[2] <= z <= b[3] for b in fountain_boxes)):
                return False                                                 # CE-3: under a bridge; CE-5: a fountain's own water
            if kind == 'water' and (firered or not water_on(c, tx, tz, wet)):
                return True                                                  # SF-9; on FireRed's own ground the game draws its water cells
            if kind == 'water' and len(c) >= 4 and area_rules.water_twin(water_seen, id(md), [(p[0] * s + tx, p[1] * s + tz) for p in c[3]], c[2] * s + md['offset'] + map_offset):
                return True                                                  # route20-horizon-wedges: another model of this map keeps this very sheet
            if gate_openings and terrain.is_ground(name, cave) and any(gate_opening.goes(op_, fl_, sx, c[2] * s + md['offset'] + map_offset, sz) for op_, fl_ in gate_openings):
                return True                                                  # CAVE-GATE-OPEN-1221: no ground or cliff stands between a cave gate's posts above its floor
            if bank_caps and name.lower().startswith(CLIFF_MATERIAL) and any(cx0 - 0.01 <= sx <= cx1 + 0.01 and cz0 - 0.01 <= sz <= cz1 + 0.01 for cx0, cx1, cz0, cz1, *_ in bank_caps):
                return True                                                  # ledge-ends-torn: an end cap beside a game-faced row goes whole
            if bank_cut and name.lower().startswith(CLIFF_MATERIAL) and ledge_rule.in_cut_zone(bank_cut, sx, sz):
                return True                                                  # ledge-slabs: a ledge row has one bank; this row's is the game's face
            if cut_mark is not None and c[4] is None and terrain.is_ground(name, cave) and ground_cut.layer_past_edge_goes(cut_mark, grid, res, w, h, sx, sz, c[2] * s + md['offset'] + map_offset):
                return True                                                  # rule D 4: a layer past the edge goes with the ground it stood on
            if reshaped is not None and terrain.is_ground(name, cave) and in_reshaped(sx, sz):
                if cut_mark is not None and c[4] is None:
                    # rule D: ground is cut at the mark's outline below (nothing is dropped by its middle); a wall is judged with its top
                    return area_rules.tri_key(c[0], c[1], c[2]) in walls_gone
                return True                                                  # S-1, S-2: the height map draws it (Q1: a boulder of a ground
                                                                             # material, rock01_com_grass01_com, goes or stays whole by its foot)
            if firered and terrain.is_ground(name, cave):
                return True                                                  # FireRed's ground (D-184)
            if area_rules.tri_key(c[0], c[1], c[2]) in islet_gone:
                return True                                                  # route21-shards: an islet's side or slope in the sea goes whole
            if cave and kind == 'rock' and cell in exit_cut and (round(c[0], 3), round(c[1], 3), round(c[2], 3)) not in floor_keys:
                return True                                                  # stills10: a wall over a way out FireRed draws open is cut
            return False
        def flat(name, c, tn, tx=tx, tz=tz):
            # S-16: a cell one walks on (a ledge cell is a face on purpose) never wears a cliff's face: a steep triangle of a
            # cliff or rock material over it takes the ground picture. The cells it was for are counted (`faces_before`).
            if tn > 0.65:
                return False
            cell = area_rules.cell_of(c[0] * s + tx, c[1] * s + tz)
            if in_ledge_jump(jump_cells, c[0] * s + tx, c[1] * s + tz):
                return False                # R24 (F3): Let's Go's own face of a ledge keeps its picture, wherever it stands along the jump
            if area_rules.walkable(fm, *cell) and fm['tiles'][cell[1]][cell[0]] != 'L':
                faces_before.add(cell)
                return True
            return False
        dst = os.path.join(out, '%s_%d.glb' % (mid, len(entries_out)))
        bridge_dy = (bridge_o if firered else bridge_offset(md) + map_offset) / s     # route24-deck-line: one bridge, one level. CE-3: the bridge moves by the map's offset (CE-3c: and by the seams' change of the walk, bridge_band)
        # BL-3264: a sign moved onto FireRed's sign cell is set on the model's own ground there (apply_shift).
        seat = lambda x, z, old=old, mres=md['res'], tx=tx, tz=tz: terrain.sample(mres, old, x * s + tx, z * s + tz) / s
        seat_keys = {(p['group'], p['first']) for p in rec['wparts'] if world_fit.is_sign(p, md['cave'])}
        # D-1016 (a): the ground pieces of this model are cut exactly at the map's edge over every cell its neighbour draws the ground of (tile
        # = model * SCALE + root: the cut is made in the model's own units, as a ladder's opening is). (b): its ground pieces in the band take the blend.
        cuts = list(md.get('open_cut') or []) + mark_squares_model
        if not md['cave']:
            fs, fx, fz = Fraction(SCALE), Fraction(tx), Fraction(tz)
            cuts += [((x0 - fx) / fs, (x1 - fx) / fs, (z0 - fz) / fs, (z1 - fz) / fs) for x0, x1, z0, z1 in edge_squares]
        # a released map's scenes are the release's, byte for byte
        card_over = None if md['cave'] or MAPS.get(mid, {}).get('released') else card_over_test(md, fm, grid, tx, tz)
        stones = None if md['cave'] or MAPS.get(mid, {}).get('released') else hole_lay.stone_lay(cut_mark, grid, res, (tx, tz, s))
        cut_ground = ((lambda n, ny, cave=md['cave']: terrain.is_ground(n, cave) or (cave and scenery_kinds.kind(n) == 'rock' and scenery_kinds.is_floor_face(n, ny, cave)))
                      if md['cave'] else outdoor_cut_ground(bool(mark_squares_model), stones is not None)) if cuts else None
        seam_delta = seam_band(md, own_grid, res) if len(md_list) > 1 else None
        band = ((lambda x, z, tx=tx, tz=tz: (blend_at(fm, band_residuals, x * s + tx, z * s + tz) if band_residuals else 0.0) / s + (seam_delta(x * s + tx, z * s + tz) / s if seam_delta else 0.0))
                if (band_residuals or seam_delta) else None)
        gf2glb.SEATED[0] = 0
        info = scene_convert(rec['tmp'], rec['texdir'], dst, root=root, drop=drop, lift=lift, water_lift=own_water_lift(md.get('own_sea'), (bridge_o if firered else md['offset'] + map_offset), bool(border_sea_cells(fm, maps, open_edge=True) & set(W_cells))),
                              water_to=sea_water_to(bool(md.get('own_sea')) and not stand and 'sea_root' not in md and bool(border_sea_cells(fm, maps, open_edge=True) & set(W_cells))), shift=md['shift'], skip_parts=skip,
                              water_level=lake_level_at(lake_levels(bool(md.get('own_sea')) and not (stand or 'sea_root' in md), fm, grid, res, sea=border_sea_cells(fm, maps, open_edge=True) & set(W_cells)), tx, tz),
                              open_cut=cuts, card_over=card_over, say=ground_say(fm, mid, md['cave'], s, tx, tz), cut_ground=cut_ground, card_hangs=None if md['cave'] else card_hang_test(md, fm, grid, tx, tz),
                              lay=md.get('lay'), stones=stones, band=band, band_ground=(lambda n, cave=md['cave']: ground_material(n, cave)) if band else None,
                              flat=flat, seat=seat, seat_keys=seat_keys, bridge=scenery_kinds.is_bridge, bridge_dy=bridge_dy, bridge_move=md.get('bridge_move'), soft=scenery_kinds.soft_of(md['cave']), leave_out=gf2glb.is_cave_left_out if md['cave'] else None,
                              bridge_band=(lambda x, z, tx=tx, tz=tz: seam_walk(x * s + tx, z * s + tz) / s) if seam_walk else None,
                              thing_lift=thing_lift, stand=stand_at, authored=authored_at, seat_moves_only=not firered,
                              is_ground=(cave_plan.stays(md['cave']) if floor_plan else (lambda n, cave=md['cave']: terrain.is_ground(n, cave))) if thing_lift else None,
                              cut=cave_plan.model_cut(floor_plan, s, tx, tz, md['offset'] + map_offset) if floor_plan else None,      # D-1352, design 3h
                              under=under or None)
        entries_out.insert(md_list.index(md), dict(path='letsgo/%s' % os.path.basename(dst), source='bin/archive/field/%s/%s.gfpak' % (md['area'], md['row']['model']),
                                                   sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info))
        log(mid, md['row']['model'], info)
        back = give_back(md)
        if back:
            log(f"{mid}: lay by default: {back} laid sample(s) no face of the model covers: left to the game's sheet")
        for line in gf2glb.FOLD_LINES:
            log(line)
        del gf2glb.FOLD_LINES[:]
        if gf2glb.SEATED[0]:
            log(f'{mid} {md["row"]["model"]}: C39b: {gf2glb.SEATED[0]} part(s) set down on the ground the levelling reshaped')
    rock_cells = []      # BUG-2561de2a: the made cliff's cells, for the camera boom (heights `made_rock`)
    if stand:
        building_tris = [t for e in entries_out if e.get('building') for t in world_fit.glb_triangles(os.path.join(out, os.path.basename(e['path'])), materials=True)]
        built = sevii_built(fm, world_fit.building_boxes(building_tris), gate_cells)
        entries_out.append(sevii_ground(mid, fm, models, stand[0]['rec'], lambda x, z: terrain.sample(res, grid, x, z), out, built, log, maps, world_fit.building_plan(building_tris)))
        rock_cells = made_rock_cells(fm, built)
        open_ = cave_plan.open_falls(fm, lambda x, z: terrain.sample(res, grid, x, z))     # FireRed's falling water, never lawn
        if open_:
            work = os.path.join(models.work, 'sevii')
            os.makedirs(work, exist_ok=True)
            entries_out.append(sevii_fall_sheet(out, mid, models, stand[0]['rec']['area'], open_, work))
            log(f"{mid}: {len(open_)} waterfall(s) one walks round: a sheet of water on the cells")
    sea_levels = []      # R1b: the flat plane of each water file written for this map
    water_written = []   # the level each area water file was given, and whether the plateau rule (or a river's bank) lifted it: `record_water_levels`
    # SF-9: water cells the models leave dry take the water files of the models' areas.
    # (`dry`, `under_bridge`: read before the scenes, above)
    if dry or under_bridge:
        for md in md_list or stand:
            for area_, name in md['seas'] if 'seas' in md else [(md['area'], n) for n in water_files(models.field, md['area'])]:
                root_ = md.get('sea_root', md['root'])      # a laid sea has a root of its own (sevii_sea)
                rec = models.get(area_, name, root_)
                tx, tz = root_[0], root_[1]
                drop = lambda n, c, tx=tx, tz=tz: scenery_kinds.kind(n) != 'water' or not (
                    water_on(c, tx, tz, wet) or area_rules.cell_of(c[0] * SCALE + tx, c[1] * SCALE + tz) in under_bridge)
                dst = os.path.join(out, '%s_%d.glb' % (mid, len(entries_out)))
                # SF-9e (BUG-588436be): the sea goes down with its model, as the model's bridges do (CE-3); a laid sea keeps its own level (SV-8)
                laid = bool(stand) or 'sea_root' in md
                off = bridge_o if firered else md.get('offset', 0.0) + map_offset
                # Route 12: water that goes on across a border is the sea of the whole coast and stays at the datum
                joined = bool(border_sea_cells(fm, maps, open_edge=True) & {c for c in W_cells if not area_rules.beyond(md['seam'], *c)}) if 'seam' in md else False
                down = area_sea_lift(off, laid=laid, sea=joined)
                # BUG-18d92d0a: a river's water file lifts with its bank (river_bank_lift), up as well as down; a sea keeps the rule above
                river_up = None
                if not laid and 'grid' in md and md.get('res'):
                    rim = {(x2, z2) for x, z in W_cells for x2, z2 in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))
                           if 0 <= x2 < w and 0 <= z2 < h and (x2, z2) not in W_cells and area_rules.walkable(fm, x2, z2)}
                    river_up = river_bank_lift(name, [terrain.sample(res, grid, x2, z2) - terrain.sample(md['res'], md['grid'], x2, z2) for x2, z2 in sorted(rim)])
                    if river_up is not None:
                        down = river_up
                        log(f"{mid}: {area_}/{name} lifts with its bank by {river_up:.3f} over {len(rim)} rim cells (river_bank_lift)")
                sea_band = None      # SF-9h: no seam bend of the sea
                # the sea kept by triangle lies only on FireRed's water cells (and under its bridges) inside the map, on every map
                cut = water_cut(tx, tz, sea_cells(set(W_cells) | set(under_bridge) | wet_land_cells(fm), model_wet, down), (w, h))
                to_datum = sea_water_to(joined and not laid and river_up is None)      # BUG-18d92d0a: the sea's sheet stands ON the datum, wherever its file was authored
                info = scene_convert(rec['tmp'], rec['texdir'], dst, root=root_, drop=drop, cut=cut, lift=(lambda x, z, d=down / SCALE: d) if (down or to_datum is not None) else None,
                                     water_to=to_datum, band=sea_band, band_ground=(lambda n: scenery_kinds.kind(n) == 'water') if sea_band else None)
                if without_meshes(dst, info):
                    log(mid, 'water from', area_, name, 'no water cell of this map is in it: no scene listed', info)
                    continue
                entries_out.append(dict(path='letsgo/%s' % os.path.basename(dst), source='bin/archive/field/%s/%s.gfpak' % (area_, name),
                                        sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info))
                log(mid, 'water from', area_, name, info)
                if not laid:
                    water_written.append((SEA_LEVEL + down, abs(down) > 1e-9))
                lvl = _sea_level(dst, mid)
                if lvl is not None:
                    sea_levels.append(lvl)
    if (stand or laid_sea) and W_cells:
        # SV-8 measured: the sea's own level against FireRed's ground at the map's water cells and on the cells one walks on beside them
        under = [terrain.sample(res, grid, x, z) for x, z in W_cells]
        shore = [terrain.sample(res, grid, x2, z2) for x, z in W_cells for x2, z2 in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))
                 if 0 <= x2 < w and 0 <= z2 < h and area_rules.walkable(fm, x2, z2)]
        log(f"{mid}: the sea at {sea_levels}; FireRed's ground under the water cells {min(under):.2f}..{max(under):.2f}, "
            f"on the shore " + (f"{min(shore):.2f}..{max(shore):.2f}" if shore else "none (no cell one walks on beside the water)") + " (SV-8)")
    # Holes (BL-3103) and the water's bed, over every model.
    holes = None
    if not firered:
        holes = [[False] * (w * res) for _ in range(h * res)]
        water = [[False] * (w * res) for _ in range(h * res)]
        mark_holes = [[False] * (w * res) for _ in range(h * res)]
        for md in md_list:
            mask = terrain.water_mask([md['rec']['m']], md['root'], w, h, res)
            for j in range(h * res):
                for i in range(w * res):
                    x, z = (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5
                    water[j][i] = water[j][i] or mask[j][i]
                    if not area_rules.beyond(md['seam'], x, z):
                        holes[j][i] = md['holes'][j][i]
            if reshaped is not None and md.get('cut_mark') is not None:
                # rule D (vp-ground-cut): the holes are the marked samples of walked cells and no other (the ground is cut exactly there); a hole
                # the water rule below would take away from beside Let's Go's water stays one (13 walked cells of Route 22's pond drew nothing).
                for j, row in enumerate(ground_cut.holes_of_mark(md['cut_mark'])):
                    for i, on in enumerate(row):
                        if on and j < h * res and i < w * res and not area_rules.beyond(md['seam'], (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5):
                            holes[j][i] = True
                            mark_holes[j][i] = True
            elif reshaped is not None:
                gone_fp = terrain.ground_footprint(md['rec']['m'], md['root'], w, h, res, lambda x, z: in_reshaped(x, z), md['cave'])
                for j in range(h * res):
                    for i in range(w * res):
                        if gone_fp[j][i] and not area_rules.beyond(md['seam'], (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5):
                            holes[j][i] = True
        wetr = [[any(water[jj][ii] for jj in range(max(0, j - 1), min(len(water), j + 2))
                     for ii in range(max(0, i - 1), min(len(water[0]), i + 2))) for i in range(len(water[0]))] for j in range(len(water))]
        # CE-3: the game fills no ground under a bridge (the river runs there, or the deck is the ground).
        holes = [[holes[j][i] and (mark_holes[j][i] or not wetr[j][i]) and (i // res, j // res) not in bridge_cells for i in range(len(holes[0]))] for j in range(len(holes))]
        for i, j in walk_holes:      # rule W: a walk hole is a hole for the game whatever Let's Go's water mask says
            if (i // res, j // res) not in bridge_cells:
                holes[j][i] = True
        if cave:
            holes = [[False] * len(row) for row in holes]      # D-1352: a cave has no hole: the plan lays its floor
    # S-17: FireRed's water cells, one pond per group of them (four neighbours): its level is one rim below the lowest ground
    # beside it; the ground under it goes down to a bed under the level, so its banks are faces. The game draws one surface.
    ponds = (area_rules.ponds(fm, lambda x, z: terrain.sample(res, grid, x, z)) if firered and not stand
             else area_rules.ponds(fm, lambda x, z: terrain.sample(res, grid, x, z), pond_cells) if pond_cells
             else [])        # (a model-ground map keeps its model's water; CE-5: the cells it leaves dry are ponds)
    # R1b (0.18.0): where the area has a water file the one sea shows over those cells and no pond is written (a second water at another level
    # was the "two types of water"): the cells' ground goes down to a bed under the sea's level, the same half unit under it a pond's bed is.
    # SV-8 with R1b's rule: a Sevii island lies on its donor's sea, laid where that sea covers every water cell of the map (sevii_sea), so the
    # sea is the one surface over FireRed's water cells, as a harbour's is: no pond is written and the cells' ground goes down to a bed under
    # the sea's level. (With the ground left at FireRed's level the game's floor, drawn under the height map, lay over the sea: Treasure
    # Beach's sea showed the floor's cliff picture.)
    on_sea = (bool(stand) and bool(stand[0]['seas'])) or bool(laid_sea)      # (not `sevii_sea`: that local name would hide the function, read above for every island)
    has_sea = (not firered) and mid in HARBOUR_MAPS and any(water_files(models.field, md['area']) for md in md_list)      # D-629: the harbour maps' rule only
    pond_count = len(ponds)
    if on_sea:
        ponds, beds = stand_in.island_water(mid, fm, lambda x, z: terrain.sample(res, grid, x, z), sea_levels)
        log(f'{mid}: {len(beds) - len(ponds)} group(s) of water cells lie on a bed under the sea at {min(sea_levels)} (SV-8), {len(ponds)} inland pond(s) under their shore')
    else:
        ponds, beds = harbour_rules.one_water(has_sea, ponds, sea_levels)
    if has_sea and pond_count:
        log(f'{mid}: the area has a water file: {pond_count} pond(s) not written, their cells are a bed under the one sea (R1b)')
    lower_pond_beds(grid, res, beds)
    if firered and md_list:
        assert grid == stand_grid, f'{mid}: the ground the standing pieces were set down on is not the ground written (C39)'
    # S-16 (c): a walkable run that rises more than a ledge's drop over three cells where FireRed has no ledge: a long ramp
    # the levelling made; listed per map, never hidden by a picture.
    ramps = []
    for z, row in enumerate(fm['tiles']):
        for x, ch in enumerate(row):
            if ch in 'XWL' or not area_rules.walkable(fm, x, z):
                continue
            here = terrain.sample(res, grid, x, z)
            for dx, dz in ((3, 0), (0, 3)):
                if area_rules.walkable(fm, x + dx, z + dz) and not any(fm['tiles'][z + k * (dz > 0)][x + k * (dx > 0)] == 'L' for k in range(4)
                                                                       if z + k * (dz > 0) < h and x + k * (dx > 0) < w):
                    if abs(terrain.sample(res, grid, x + dx, z + dz) - here) > LEDGE_STEP:
                        ramps.append([x, z])
                        break
    log(f'{mid}: walkable cells where the ground rises more than a ledge\'s drop over three cells without a FireRed ledge: {len(ramps)}'
        + (f' (first {ramps[:8]})' if ramps else ''))
    if not cave and not stand and mid not in HARBOUR_MAPS and area_rules.sea_apron_sides(fm, maps):
        # route20-horizon-wedges: the sea of the models' own is a donor rectangle that ends inside the picture; on the sides that open on the sea (no connected map, a sea edge)
        # it is carried on as the harbours' is (wet_rules.write_sea_apron), from the first scene file that holds a flat sea sheet
        sides_ = area_rules.sea_apron_sides(fm, maps)
        far_dst = os.path.join(out, wet_rules.SEA_APRON_FILE % mid)
        for e_ in list(entries_out):
            if e_.get('building'):
                continue
            path_ = os.path.join(out, os.path.basename(e_['path']))
            rect_ = wet_rules.sea_rectangle(path_)
            # the sheet that IS this map's sea: at the datum, reaching every water cell of the open edges (Route 25's lake, Routes 16 and 17's, a strip of Cinnabar's north channel are not)
            if rect_ is None or not wet_rules.sheet_carries_sea(rect_, SEA_LEVEL, area_rules.open_edge_water(fm, sides_)):
                continue
            far = wet_rules.write_sea_apron(far_dst, path_, sides_)
            if far:
                entries_out.append(dict(path='letsgo/%s' % os.path.basename(far_dst), source="the sea of the models' own carried on past the donor's rectangle on the map's open sides (BUG-18d92d0a, BUG-bb4a0f42)",
                                        sha256=hashlib.sha256(open(far_dst, 'rb').read()).hexdigest(), **far))
                log(f'{mid}: the sea carried on past the donor rectangle on {sides_} (from {os.path.basename(e_["path"])})')
                break
    for md_l in md_list:
        if md_l.get('lay'):
            log(f"{mid}: lay by default: {md_l['lay'].get('pieces', 0)} piece(s) of the model's ground laid on the walked height")
    if floor_plan:
        floor_at = len(entries_out)
        entries_out.append(cave_floor_scene(out, mid, fm, floor_plan, md_list, models.work))
    if holes is not None and mid in HARBOUR_MAPS:
        # R2 (0.18.0): every walkable cell has ground of its own place: a quad at walking height in the nearest walk surface's material, no hole.
        files = [os.path.join(out, os.path.basename(e['path'])) for e in entries_out]
        decks = set()       # bank-loose-parts: the samples a model's own deck covers: the walk surface keeps off them (its edge on the deck's edge)
        walk_covered = {}      # BUG-ff9383fb: the samples of a laid cell the map's own ground covers (never a second layer over it)
        quads, grass, rates = harbour_rules.plan_walk(fm, files, grid, holes, res, met=r2_met, decks=decks, covered=walk_covered)
        walk_dst = os.path.join(out, '%s_walk.glb' % mid)
        info = harbour_rules.write_walk(walk_dst, quads, rates, files, grid, res, tiles=fm["tiles"], closed=harbour_rules.WALK_CLOSED, decks=decks, covered=walk_covered)
        if info:
            entries_out.append(dict(path='letsgo/%s' % os.path.basename(walk_dst), source="the nearest walk surface's own picture, on the walkable cells with no ground or with water over it (R2)",
                                    sha256=hashlib.sha256(open(walk_dst, 'rb').read()).hexdigest(), **info))
            for (cx, cz), _ in quads:
                for dj in range(res):
                    for di in range(res):
                        holes[cz * res + dj][cx * res + di] = False
        log(f'{mid}: R2 ground quads on {len(quads)} walkable cell(s); {len(grass)} left to the kit grass (the nearest surface is grass)')
        log(f'{mid}: R2 blocked cells it set down, laid as the walkable ones (BUG-10a0a278): {sorted(c for c, _ in quads if c in r2_met)}')
    elif holes is not None:
        # BUG-7fe14cbb: a dry sample nothing of this map draws is the game's ground (bare_samples), so the map draws every dry cell of its own.
        layers, _ = harbour_rules.classes([os.path.join(out, os.path.basename(e['path'])) for e in entries_out], w, h, res)
        bare = bare_samples(fm, layers, holes, res, grid)
        for j, i in bare:
            holes[j][i] = True
        # BUG-65bc14c9 (lavender-slab): the grid there still holds the height of the piece a rule took away: the ground beside it instead
        # (BUG-65bc14c9, again: the samples a removed strip stood on are mostly holes BEFORE bare_samples runs, the reshaped ground's footprint, so `bare`
        # was empty on Lavender and nothing moved: every hole sample under a removed strip is settled, bare or not)
        under = terrain.samples_under(strip_boxes, res, w, h)
        moved = terrain.settle_bare_grid(grid, holes, sorted(s for s in under if holes[s[0]][s[1]]), skip=under)
        if not firered and not (MAPS.get(mid) or {}).get('released'):
            # Route 16's dark sheet: a laid lawn wears the model's lawn beside it, not the game's own
            lawn_dst = os.path.join(out, '%s_walk.glb' % mid)
            info, laid_cells = harbour_rules.lawn_beside(lawn_dst, fm, [os.path.join(out, os.path.basename(e['path'])) for e in entries_out], grid, holes, res)
            if info:
                entries_out.append(dict(path='letsgo/%s' % os.path.basename(lawn_dst), source="the model's own lawn beside it, on the walkable cells with no ground",
                                        sha256=hashlib.sha256(open(lawn_dst, 'rb').read()).hexdigest(), **info))
                log(f'{mid}: the lawn beside laid on {len(laid_cells)} walkable cell(s) with samples of no ground')
        if moved:
            log(f'{mid}: {len(moved)} sample(s) of the game ground the grid held at a removed piece\'s height take the ground beside them (BUG-65bc14c9)')
        log(f'{mid}: {len(bare)} dry sample(s) nothing of the map draws, drawn by the game (BUG-7fe14cbb)'
            + (f': cells {sorted({(i // res, j // res) for j, i in bare})[:12]}' if bare else ''))
    # BUG-7641b5a8: a route's walkable cells before a cave's gate that the model lays no ground on get the walk's ground, as a harbour's do (R2)
    mouths = set() if cave or mid in HARBOUR_MAPS or holes is None else harbour_rules.cave_mouths(report['buildings'])
    if mouths:
        files = [os.path.join(out, os.path.basename(e['path'])) for e in entries_out]
        mouth_covered = {}
        quads, _, rates = harbour_rules.plan_walk(fm, files, grid, holes, res, covered=mouth_covered)
        quads = [q for q in quads if q[0] in mouths]
        walk_dst = os.path.join(out, '%s_walk.glb' % mid)
        info = harbour_rules.write_walk(walk_dst, quads, rates, files, grid, res, tiles=fm["tiles"], closed=harbour_rules.WALK_CLOSED, covered=mouth_covered)
        if info:
            entries_out.append(dict(path='letsgo/%s' % os.path.basename(walk_dst), source="the nearest walk surface's own picture, on the cells before a cave's gate with no ground (R2)",
                                    sha256=hashlib.sha256(open(walk_dst, 'rb').read()).hexdigest(), **info))
            for (cx, cz), _ in quads:
                for dj in range(res):
                    for di in range(res):
                        holes[cz * res + dj][cx * res + di] = False
        log(f'{mid}: ground laid before the cave gate on {sorted(c for c, _ in quads)}')
        for b in report['buildings']:
            if b.get('kind') != 'cave':
                continue
            cells = harbour_rules.cave_mouths([b])
            foot = min(terrain.sample(res, grid, x - 0.5 + (i + 0.5) / res, z - 0.5 + (k + 0.5) / res) for x, z in cells for i in range(res) for k in range(res))
            for e in entries_out:
                path = os.path.join(out, os.path.basename(e['path']))
                if harbour_rules.drop_gate_foot(path, b['tile'], float(foot)):
                    e['sha256'] = hashlib.sha256(open(path, 'rb').read()).hexdigest()
                    log(f"{mid}: the cave gate at {b['tile']} stands on the way's ground")
    if cave:      # BUG-f9134e5a: the flat top of a cave's gate over the walked cells
        for e in entries_out:
            path = os.path.join(out, os.path.basename(e['path']))
            gone = path.endswith('.glb') and harbour_rules.drop_gate_lid(path, fm)
            if gone:
                e['sha256'] = hashlib.sha256(open(path, 'rb').read()).hexdigest()
                log(f"{mid}: {gone} triangle(s) of a cave gate's flat top over walked cells closed (BUG-f9134e5a)")
    heights = dict(res=res, width=w, height=h, grid=grid, trees=kept_trees if firered else [])
    if wet_raised is not None:
        heights['wet_raised'] = wet_raised
    if rock_cells:
        heights['made_rock'] = rock_cells
    heights['ponds'] = [dict(level=p['level'], cells=[list(c) for c in sorted(p['set'])]) for p in ponds]
    if on_sea:
        heights['water'] = min(sea_levels)      # SV-8: a swimmer's water line is the sea's surface (models.rs Scenery::surface), not the bed
    heights['ramps'] = ramps
    if not firered and not cave:
        # WR-8: how the models' own ground looks along each edge (each edge from the model whose band reaches it).
        tints = {}
        for md in md_list:
            b = md['row']['band']
            reach = {'up': b[2] == 0, 'down': b[3] == h, 'left': b[0] == 0, 'right': b[1] == w}
            t = world_fit.edge_tints(md['rec']['m'], md['root'], fm, maps, md['rec']['texdir'], gf2glb.decode_vertices,
                                     gf2glb.choose, gf2glb.tex_name, terrain.is_ground)
            tints.update({d: v for d, v in t.items() if reach[d] and d not in tints})
        heights['edge_tints'] = tints
    if firered and not cave:
        # 0.17.1: FireRed's own ground wears the colour of its Let's Go area's ground: measured over every model of the area (a map's own model
        # may carry no ground at all), against the kit grass, one rule for every area.
        for md in md_list:
            t = world_fit.area_ground_tint(area_ground_sums(md['area'], models), md['rec']['texdir'])
            if t:
                heights['ground_tint'] = t
                break
    if cave:
        # D-505: the cave model's own floor colour against the kit's soil: the game's fill in a ladder's opening wears it.
        for md in md_list:
            ft = world_fit.floor_tint(md['rec']['m'], md['root'], md['rec']['texdir'], gf2glb.decode_vertices, gf2glb.choose, gf2glb.tex_name, terrain.is_ground)
            if ft:
                heights['floor_tint'] = ft
                break
    if holes is not None and not firered and not cave:
        holes = sunken_holes(mid, fm, grid, holes, res, bridge_cells, entries_out, out, log)
    if holes is not None:
        heights['holes'] = [''.join('1' if v else '0' for v in row) for row in holes]
        log(mid, 'ground missing from the model at', sum(r.count('1') for r in heights['holes']), 'samples (drawn by the game)')
        if not cave:
            # hole-picture: each hole sample the model had ground at (the importer cut it, and the game draws it) wears that ground's soil weight
            soil_rows = ground_cut.hole_soil_rows(holes, [terrain.soil_weights(md['rec']['m'], md['root'], w, h, res, md['cave']) for md in md_list], res,
                                                  [lambda x, z, md=md: not area_rules.beyond(md['seam'], x, z) for md in md_list])
            soil_rows = gate_opening.dirt_rows(soil_rows, gate_laid, w * res, h * res)
            if not MAPS.get(mid, {}).get('released'):      # lawn-drawn-bare: the ground the game draws takes FireRed's picture too
                soil_rows = ground_pictures.said_rows(soil_rows, holes, res, lambda x, z: ground_pictures.ground_weight(PROTO, fm, x, z))
            # pits: where the model's ground stands over the walked height round a hole's cut, the drawn ground meets it and eases down to the walked height
            overs = [md['stand_over'] for md in md_list if md.get('stand_over')]
            if overs and not firered:
                over_first = [[next((o[j][i] for o in overs if o[j][i] is not None), None) for i in range(len(holes[0]))] for j in range(len(holes))]
                rim_never = set()
                for md_n in md_list:
                    rim_never |= hole_never(md_n, fm, w, h, res, holes, walk_holes) | terrain.rim_blockers(md_n['rec']['m'], md_n['root'], w, h, res)
                rim_rows = ground_cut.hole_rim_rows(holes, over_first, rim_never, res, lambda c: area_rules.walkable(fm, c[0], c[1]))
                if rim_rows is not None:
                    heights['hole_rim'] = rim_rows
                    log(mid, 'hole samples drawn at the model\'s edge height, easing down:', sum(1 for r in rim_rows for ch in r if ch != '.'))
            if soil_rows is not None:
                heights['hole_soil'] = soil_rows
                log(mid, 'hole samples with the model\'s own soil weight:', sum(1 for r in soil_rows for ch in r if ch != '.'))
        if cave:
            # MC-2: the walkable cells whose floor is the game's hole fill, not Let's Go's: the target is none.
            hole_cells = sorted({(i // res, j // res) for j, row in enumerate(heights['holes']) for i, v in enumerate(row) if v == '1'
                                 and area_rules.walkable(fm, i // res, j // res)})
            heights['hole_cells'] = [list(c) for c in hole_cells]
            log(f'{mid}: walkable cells whose floor comes from the hole fill of the game (MC-2, must be 0): {len(hole_cells)}'
                + (f' (first {hole_cells[:12]})' if hole_cells else ''))
    clock.mark('scenes')
    made[mid] = heights
    # How much of each cell the area's models cover, as the game draws them (after every move).
    node_tris = [t for e in entries_out for t in world_fit.glb_triangles(os.path.join(out, os.path.basename(e['path'])))]
    g = heights
    heights['cover'] = world_fit.cover([t for p, t in node_tris if not world_fit.walk_through(p)],
                                       lambda x, z, g=g: terrain.sample(g['res'], g['grid'], x, z), w, h)
    area_rules.block_cover(md_list, heights['cover'])
    mats_by_scene = [(e, world_fit.glb_triangles(os.path.join(out, os.path.basename(e['path'])), materials=True)) for e in entries_out]
    mat_tris = [t for _, ts in mats_by_scene for t in ts]
    heights['buildings'] = world_fit.building_boxes(mat_tris)
    # CE-3: a bridge's rails stand on cells FireRed blocks: they cover them, so the game stands no filler on a rail. CE-3b: nor on a cell its deck lies over.
    for x, z in bridge_cover(fm, [t for _, m_, t in mat_tris if scenery_kinds.is_bridge(m_)], lambda x, z: terrain.sample(res, grid, x, z),
                             decks=[t for _, m_, t in mat_tris if scenery_kinds.is_bridge_deck(m_)]):
        heights['cover'][z][x] = 1.0
    # CM-1: a cave mouth is an opening in the rock FireRed draws round its door, not a building's body: the blocked cells under its box
    # are rock cells as any other, covered by what the mouth's own triangles cover and filled where it leaves them under half covered.
    for x, z in world_fit.line_pieces(fm, node_tris, cave) | world_fit.building_cells(fm, world_fit.body_boxes(mats_by_scene)):
        heights['cover'][z][x] = 1.0
    # BUG-6e58efa6: a cell FireRed gives a fence that nothing the scenes draw touches is not covered, whatever a box above said: the fill plans its
    # fence there (the planner skips a cell under cover only when something stands on it).
    bare_fence = area_rules.fence_cells_nothing_touches(
        fm, heights['cover'], area_rules.standing_triangles(mat_tris))
    for x, z in bare_fence:
        heights['cover'][z][x] = 0.0
    if bare_fence:
        log(f'{mid}: {len(bare_fence)} fence cell(s) FireRed blocks that nothing drawn touches were held covered by a box: uncovered so the fence fill is planned')
    # vp-fence-doubled (D-1273, G9): a fence the model draws on or beside a cell FireRed gives a fence IS that cell's fence, whichever FireRed metatile it is
    # (world_fit.line_pieces fits only FireRed's five): the fill stood a second line half a tile off Route 2's (16..21,26).
    model_fence = area_rules.fence_cells_a_model_fence_stands_on(
        fm, heights['cover'], [tuple((v[0], v[2]) for v in t) for p, t in node_tris if 'fence' in p.lower()])
    for x, z in model_fence:
        heights['cover'][z][x] = 1.0
    # route4-slanted-rails: the cells the model's own fence is are also left out of <map>_walls.json (walls_without_no_cube) and never lowered below: the
    # game's own filler (its white pickets) stood a second fence on them.
    if model_fence:
        heights['model_fence'] = sorted(list(c) for c in model_fence)
    if model_fence:
        log(f'{mid}: {len(model_fence)} fence cell(s) FireRed blocks that the models own fence stands on are covered by it: the fence fill plans nothing there')
    # D-260: a blocked cell whose side one meets it from shows nothing there is under half covered, whatever the rest of the cell holds:
    # it gets a thing of the area's own below, like a cell the models leave bare. Cells that are fully covered by what they are (fence,
    # sign, building, bridge rail: cover 1.0 above) count whole.
    ground_cover = lambda x, z, g=heights: terrain.sample(g['res'], g['grid'], x, z)
    whole = {(x, z) for z, row in enumerate(heights['cover']) for x, v in enumerate(row) if v >= 1.0}
    lowered = {}
    # S-15 (BUG-fba48c15): a cave's too. Its rock sides were left bare for a look release of its own boulders that never came: on 0.20.5's
    # files Mt. Moon B2F, Rock Tunnel 1F and Victory Road 2F had 121 rock cells with a side one walks up to that showed nothing.
    for x, z in wall_faces.bare_cells(fm, wall_faces.whole_cells(wall_faces.drawn_samples(
            [(p, t) for p, t in node_tris if not world_fit.walk_through(p)], ground_cover), whole)):
        if heights['cover'][z][x] >= 0.5 and (x, z) not in {tuple(c) for c in heights.get('model_fence', [])}:
            lowered[(x, z)] = heights['cover'][z][x]
            heights['cover'][z][x] = 0.49
    log(f'{mid}: blocked cells with a side nothing shows (D-260): {len(lowered)} more get a thing of the area own')
    if mid in tree_tops.MAPS:      # rule T (BUG-fe5e733b): every tree of the written scenes ends in leaves, after all cuts and before the fill
        for e in entries_out:
            made_path = os.path.join(out, os.path.basename(e['path']))
            if tree_tops.apply_glb(made_path, fm, lambda x, z: terrain.sample(res, grid, x, z), log) + tree_tops.recolour(made_path, mid):
                e['sha256'] = hashlib.sha256(open(made_path, 'rb').read()).hexdigest()
    # SF-6 and SF-8: what the game stands on the cells Let's Go leaves bare.
    areas = {md['area'] for md in md_list or stand}
    mine = {md['row']['model'] for md in md_list}
    # R1: the pool is this map's own models (above), then what the files of its neighbours before it in the table say they
    # kept (the same area's first, RC-3), then, only for a cell none of those can fill, the other models of its own area. Nothing
    # of it depends on which maps this process made: the same in a whole run, in parts, and for this map alone.
    clock.mark('cover')
    on = deck.cells(fm)
    if on:      # design 3b: every deck's level is set here, from its land joins and the maps made before this one, and the top is drawn from it
        deck_drawn = dict(deck_drawn)
        deck_drawn.update(deck.set_levels(fm, res, heights['grid'], deck_level.deck_held(fm, res, on, maps, made)))
    edge_samples = deck_level.deck_edge(fm, res, deck_drawn)
    if edge_samples:
        heights['deck_edge'] = edge_samples      # PIER-DECK-1221: the drawn deck at each border it reaches, for the map made after this one
    write_kept(out, mid, kept_models)
    write_edge(out, mid, heights)      # EDGE-EARLY: the maps beside this one may start now (grid and holes are final; no step after this one writes them)
    near = {}
    for src in fill_sources(mid, maps):
        if not os.path.exists(kept_path(out, src)):
            # A released map never has one (its importer is the release's own); any other is a map this folder does not hold yet.
            log(f"{mid}: no kept file of {src} here ({'a released map' if MAPS.get(src, {}).get('released') else 'not made in this folder'}): its fills take nothing from it")
        for name, row, ts, rs in read_kept(out, src, models):
            if name not in mine:
                near[name] = (row, ts, rs)      # a model two sources name: the later source's, at the first one's place in the order
    others = sorted(near.items(), key=lambda nv: nv[1][0]['area'] not in areas)
    things_by_model += [(n, v[1]) for n, v in others]
    rocks_by_model += [(n, v[2]) for n, v in others]
    table_rows = {}
    for rows_ in plan().values():
        for r in rows_:
            table_rows.setdefault(r['model'], r)

    def rest_of_the_area():
        names = [n for n, r in table_rows.items() if r['area'] in areas and not r['cave'] and not r.get('pending') and n not in mine and n not in near]
        got = [(n, area_things(models, table_rows[n])) for n in names]
        log(f"{mid}: a cell no thing of the map or of its neighbours fills: the other models of its area are read ({len(names)}: {', '.join(names) or 'none'})")
        return [(n, v[0]) for n, v in got], area_rules.late_stones(cave, [(n, v[1]) for n, v in got], rocks_by_model, mine)
    rest_of_the_area = cached(rest_of_the_area)      # plain-blocks: read once for the fills and the low things
    clock.mark('fill_pool')
    # BUG-b63569f9 (D-1174, M-1): an outdoor stone cell Let's Go leaves bare takes a mound (a whole rock stretched up to MOUND_HIGH); a cave's cells, and a
    # cell D-260 lowered (it already holds a Let's Go thing), keep today's fill.
    mound_cells = area_rules.mound_cells(fm, lowered) if not cave else set()
    doorless |= hall_cells      # the harbour hall's cells are no fill's
    mound_cells -= doorless      # doorless-houses: never a mound, a rock or a tree on a building's cell
    for x, z in doorless:
        heights['cover'][z][x] = 1.0      # doorless-houses
    # A sign only a water sheet holds covered stands (Fuchsia's pen placard): its cell is opened to the fills.
    if fm.get('signs'):
        wet_free = world_fit.cover([t for p_, m_, t in mat_tris if scenery_kinds.kind(m_, cave) != 'water' and not world_fit.walk_through(p_)], ground_cover, w, h)
        for x, z in area_rules.signs_under_water(fm, heights['cover'], wet_free):
            lowered[(x, z)] = heights['cover'][z][x]
            heights['cover'][z][x] = 0.49
            log(f"{mid}: the sign at ({x}, {z}) was held covered by water alone: it stands")
    # BUG-70e70b97: a blocked cell of no kind a player meets takes the mound where what stands over it is under half covered. Cover is measured again
    # without a lake's water sheet (the water pass trims it to the water's own cells later: Fuchsia's strip south of the lake was held covered by it); a
    # cell a line piece or a building holds keeps what it has. A cell something real covers (a wall, a crown, a cliff) is left alone.
    kindless = mound_cells - {c for c in mound_cells if (fm['cells'][c[1] * w + c[0]] & 0x3ff) in set(fm.get('stone_metatiles') or [])}
    if kindless:
        dry = world_fit.cover([t for p_, m_, t in mat_tris if scenery_kinds.kind(m_, cave) != 'water' and not world_fit.walk_through(p_)],
                              ground_cover, w, h)
        bare = area_rules.bare_kindless(kindless, dry, set(world_fit.line_pieces(fm, node_tris, cave)),
                                        set(world_fit.building_cells(fm, world_fit.body_boxes(mats_by_scene)))) - doorless
        mound_cells -= kindless - bare
        forced = [c for c in sorted(bare) if heights['cover'][c[1]][c[0]] >= 0.5]
        for x, z in forced:
            lowered[(x, z)] = heights['cover'][z][x]
            heights['cover'][z][x] = 0.49
        log(f"{mid}: blocked cells of no kind a player meets: {len(kindless)}, bare {len(bare)}, held covered by a lake's water sheet or a crown {len(forced)}: they take a mound (BUG-70e70b97)")
    rocks_by_model[:] = area_rules.bare_stones(cave, rocks_by_model)      # a cave's stone has no grass on it
    rocks_by_model[:] = area_rules.own_stones(cave, rocks_by_model, mine)      # and is the cave's own where its model holds one
    things_by_model, rocks_by_model[:], rest_of_the_area = area_rules.cave_donors(cave, things_by_model, rocks_by_model, mine, rest_of_the_area)
    # outdoor-things: the cells a fence or a building is drawn on, where no made posts stand (area_rules.post_stands)
    line_cells = set(world_fit.line_pieces(fm, node_tris, cave)) | set(world_fit.building_cells(fm, world_fit.body_boxes(mats_by_scene)))
    # fences-one-rule: a donor for every made run; the plan's cells are no fill's and the game draws no filler on them (`fence` of the height file).
    fence_donors = fence_apply.donors(fence_plan_, things_by_model, {r['model'] for r in rows}) if fence_plan_ else {}
    if fence_plan_:
        planned = fence_apply.covered(fence_plan_, fence_donors)
        fence_apply.claim(heights, lowered, planned)
        log(f"{mid}: fences: {sum(1 for r in fence_plan_['runs'] if r['source'] == 'model')} run(s) keep the model's fence, {len(fence_donors)} made anew, {len(planned)} cell(s)")
    if fm.get('signs'):      # a sign something else holds covered, with no board of its own, stands (R15)
        boards = {tuple(s['cell']) for s in report['signs']} | {(int(math.floor(sum(v[0] for v in t) / 3 + 0.5)), int(math.floor(sum(v[2] for v in t) / 3 + 0.5)))
                                                               for p_, m_, t in mat_tris if 'sign' in (str(p_) + str(m_)).lower() or 'kanban' in str(m_).lower()}
        for x, z in area_rules.signs_without_a_board(fm, heights['cover'], boards):
            lowered[(x, z)] = heights['cover'][z][x]
            heights['cover'][z][x] = 0.49
            log(f"{mid}: the sign at ({x}, {z}) was held covered by something else and no board stood there: it stands")
    # a tree or a fence of FireRed's with no piece of its kind, held covered by paving, ground, a lamp or a rock: it is made (R15)
    pieces = {}
    for _, m_, t in mat_tris:
        pieces.setdefault(area_rules.cell_of(sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3), set()).add(scenery_kinds.kind(m_, cave))
    held = doorless | {tuple(c) for k in ('model_fence', 'fence') for c in heights.get(k, ())} | {area_rules.cell_of(x, z) for x, z in heights.get('trees', ())}
    held |= {c for c, k in pieces.items() if 'bridge' in k}
    bare_things = [] if cave else area_rules.things_without_a_piece(fm, heights['cover'], pieces, held)
    for x, z in bare_things:
        lowered[(x, z)] = heights['cover'][z][x]
        heights['cover'][z][x] = 0.49
    if bare_things:
        log(f"{mid}: {len(bare_things)} tree or fence cell(s) with no piece of their kind: opened to the fill (first {bare_things[:8]})")
    for s in report['signs']:      # OWN-SIGN: the map's own sign stands on this cell; no fill lays a second one
        x, z = s['cell']
        if 0 <= x < w and 0 <= z < h:
            heights['cover'][z][x] = 1.0
    heights['fill'] = area_rules.cave_fill_left(cave, area_rules.fill(dict(fm, own_models=mine, line_cells=line_cells, wall_cells=door_rule.building_wall_cells(fm, maps) | world_fit.mouth_door_cells(fm, mats_by_scene)), heights['cover'], things_by_model, rocks_by_model,
                                      ground=lambda x, z: terrain.sample(res, grid, x, z), min_rock=area_rules.ROCK_WHOLE if north else 0.0, strict=map_generation(mid) >= 4,
                                      more=rest_of_the_area, mound=mound_cells))
    gate_opening.cover_gate_cells(heights, gate_cells)
    # cliffs-as-boulders: FireRed's mountain is one mass, never a boulder a cell (before the hill mounds and the fills, which then find no cell of it)
    cliff_face = mountain_step(out, mid, fm, heights, lambda x, z: terrain.sample(res, grid, x, z), [t for _, m_, t in mat_tris if any(k in m_.lower() for k in ('cliff', 'rock', 'soil', 'grd', 'ground'))], md_list, models.work, maps, log,
                               gates=world_fit.building_boxes([t for s_, ts in mats_by_scene if s_.get('mouth') for t in ts]),
                               trees=[t for _, m_, t in mat_tris if scenery_kinds.kind(m_) == 'tree']) if not cave else None
    # hill-foot-lime: a group of blocked cells with a top corner is one grass mound made by rule (hill_mound), in place of the rock lumps over it
    hill, _ = hill_mound.plan(hill_mound.grass_hill_cells(fm, {tuple(f['cell']) for f in heights['fill'] if isinstance(f, dict) and f.get('kind') == 'rock' and f.get('drawn')})) if not cave and not fm.get('indoor') else (set(), set())
    if hill:
        heights['fill'] = [f for f in heights['fill'] if tuple(f['cell']) not in hill]
        heights['hill'] = [list(c) for c in sorted(hill)]
        for x, z in hill:
            heights['cover'][z][x] = 1.0
        log(f"{mid}: hill mound: {len(hill)} blocked hill cell(s) take a grass mound instead of rocks")
    if mound_cells:
        mf = [f for f in heights['fill'] if f.get('mound')]
        log(f"{mid}: stone cells: {len(mound_cells)} mound candidates, {len(mf)} mounds, {sum(1 for f in heights['fill'] if f.get('mound_fallback'))} fall back to today's fill")
    heights['fill_from'] = fill_sources(mid, maps)
    heights['grass_missing'] = [[x, z] for x, z in sorted(kit_grass)]
    # BUG-247379e8: the ledge cells where a Let's Go cliff piece spans the ground's drop: the game draws no cliff face of its own there (the piece is the cliff).
    if ledge_cells(fm):
        heights['ledge_covered'] = ledge_rule.one_bank(ledge_cells(fm), spanning_ledge_cells(ledge_cells(fm), [t for _, m_, t in mat_tris if m_.startswith(CLIFF_MATERIAL)],
                                                        lambda x, z: terrain.sample(res, grid, x, z)))[0]      # ledge-slabs: one bank to a row
        heights['ledge_paved'] = ledge_paved(fm, lambda x, z: ground_pictures.ground_weight(PROTO, fm, x, z), lambda x, z: ground_pictures.grey_road(PROTO, fm, x, z))
    clock.mark('fill')
    # SF-6 drawn: each Let's Go thing a fill takes is made once (its middle at the origin, its foot at height 0, in
    # the work folder), and all of them stand on their cells in ONE scene of the map (glb_merge: meshes and pictures
    # written once), the last of its scenes.
    rows_by_model = dict(table_rows)
    rows_by_model.update({n: v[0] for n, v in near.items()})      # a neighbour's thing is drawn from its model at the root its file names
    rows_by_model.update({r['model']: r for r in rows})     # CE-8: a model that draws two maps (town004_00: Cerulean, Route 24) has this map's root here
    made_things = {}
    # Each placement's seat (standing_glb.seat_fill: the file to place and its height), worked out once: the second pass after fills are dropped
    # (fills_on_ways) seats the same thing on the same cell on the same ground, so it reads the first pass's answer (and its file) again.
    seated = {}
    seat_held = {}      # import clock 1.3.1: {a thing's file: its Glb}, read once for the map (a thing stands on hundreds of cells: Viridian Forest's trees took 194 s of the map's fill meshes)
    # BUG-b38add71: on a map that keeps its own Let's Go ground, outdoors, a fill stands on the ground the game draws under its foot (the scenes'
    # ground that faces up, or the grid where the game draws its own: terrain.DrawnGround); on FireRed's ground and in a cave, on the grid.
    if firered or cave:
        fill_ground = lambda gx, gz: terrain.sample(res, grid, gx, gz)
    else:
        fill_ground = terrain.DrawnGround(terrain.up_ground([os.path.join(out, os.path.basename(e['path'])) for e in entries_out]), res, grid,
                                          holes, water=lambda cx, cz: 0 <= cz < h and 0 <= cx < w and fm['tiles'][cz][cx] == 'W').at

    def convert_thing(key, src):
        """One thing of a model as its own file, its middle at the origin and its foot at height 0, made once (the fills' and the fence donors')."""
        if key in made_things:
            return made_things[key]
        row = rows_by_model[src['model']]
        rec = models.get(row['area'], row['model'], (row['root'][0], row['root'][1], SCALE))
        keep = {tuple(k) for k in src['parts']}
        skip = {(p['group'], p['first']) for p in rec['wparts']} - keep
        froot = (rec['root'][0] - src['at'][0], rec['root'][1] - src['at'][1], SCALE)
        # D-1282 (stone-rows-turn): a mound's turn: the file turned about its middle (the root turned with it: stand_in.turned_root's rule), as area_rules.turn_thing plans it
        yaw = math.radians(key[4])
        if key[4]:
            froot = (froot[0] * round(math.cos(yaw)) + froot[1] * round(math.sin(yaw)), -froot[0] * round(math.sin(yaw)) + froot[1] * round(math.cos(yaw)), SCALE)
        tmp = os.path.join(models.work, 'fill_%s_%d.glb' % (mid, len(made_things)))
        # C39: each tree, hedge and boulder of the thing has its foot at height 0 (gf2glb `stand`; a card of a trunkless tree
        # keeps its height over the thing's lowest vertex instead); the rest keeps its height over the thing's lowest ground.
        gf2glb.convert(rec['tmp'], rec['texdir'], tmp, root=froot, skip_parts=skip,
                       lift=lambda x, z, low=src['low']: -low / SCALE, stand=lambda x, z: 0.0, soft=scenery_kinds.soft_of(cave), place=((0.0, 0.0, 0.0), yaw) if key[4] else None,
                       authored=lambda x, z, low=src['low']: low / SCALE, rock_all=key[2], kept_only=True)      # a card keeps its height over the thing's lowest vertex (area_rules `low`, of every part): it stands on the ground only if it holds that vertex
        if key[3]:
            # route17-fence-rails: a wide fence's thing is the middle cell of the run (area_rules.slice_wide_fence): the file is cut to the cell about its middle
            fence_run.to_run(tmp, lambda x_, z_: (x_, z_) != (0, 0), lambda x_, z_: 0.0, lambda own: scenery_kinds.kind(own) == 'fence')
        if mid in tree_tops.MAPS:
            tree_tops.apply_glb(tmp, dict(id=mid, tiles=['']), lambda x, z: 0.0, lambda *_: None)      # the fill's copy ends in leaves too
            tree_tops.recolour(tmp, mid)
        glb_merge.trim(tmp)      # setup-speed: the thing without the vertices of its model it does not use (the merged scene is the same)
        made_things[key] = tmp
        return tmp

    def place_fills(skip_cells):
        import deck      # rule e: nothing is planted on a deck but a fence
        skip_cells = set(skip_cells) | deck.fills_off(heights['fill'], fm)
        placed_at, sources = {}, []
        for f in heights['fill']:
            f.pop('drawn', None)
            src = f['source']
            if src is None or (src['model'] not in rows_by_model and not src.get('made')) or tuple(f['cell']) in skip_cells:
                continue
            key = (src['model'], tuple(tuple(k) for k in src['parts']), bool(f.get('mound')) and src['model'] not in mine, bool(src.get('slice')), src.get('turn', 0))
            if src.get('made') == 'hedge' and src['model'] == 'made:hedge':      # a hedge's cell is made for the sides it joins on
                import import_letsgo_rooms as rooms_made
                key += (rooms_made.hedge_sides(fm, f['cell']),)
            if key not in placed_at:
                if key not in made_things and src.get('made') in area_rules.MADE_LINES:
                    # R15 (D-1313): the made-by-rule hedge of a cell whose bush would be a toy (import_letsgo_rooms.hedge_piece); kerb-mounds: a town's hedges and low stone walls
                    import import_letsgo_rooms as rooms_made
                    tmp = os.path.join(models.work, 'fill_%s_%s%s.glb' % (mid, src['model'].replace(':', '_'), '_' + key[-1] if src['model'] == 'made:hedge' else ''))
                    rooms_made.made_fill(src['made'], tmp, fm, f['cell'], models=models)
                    made_things[key] = tmp
                if key not in made_things:
                    convert_thing(key, src)
                placed_at[key] = []
                sources.append((made_things[key], placed_at[key]))
            x, z = f['cell']
            k = f.get('scale', 1.0)
            ky = f.get('stretch', 1.0)      # M-3: a mound is stretched upward about its foot
            # C39: placed so that each piece's foot stands on the ground under it (standing_glb.seat_fill: the thing is placed at its first
            # piece's ground, and a copy of it moves any other piece whose ground differs; a card keeps its height over the ground instead).
            at = (made_things[key], float(x), float(z), k, ky)
            if at not in seated:
                seated[at] = standing_glb.seat_fill(made_things[key], (float(x), float(z), k, ky), fill_ground,
                                                    os.path.join(models.work, 'fill_%s_%d_at_%d_%d.glb' % (mid, list(made_things).index(key), x, z)), held=seat_held)
            path, y = seated[at]
            kk = k if ky == 1.0 else (k, k * ky, k)
            if path == made_things[key]:
                placed_at[key].append((float(x), y, float(z), kk))
            else:
                sources.append((path, [(float(x), y, float(z), kk)]))
            f['drawn'] = True
        # BUG-9f8873ae: FireRed's rocks in the sea, at the water's level
        rocks = area_rules.sea_rocks(fm) and area_rules.sea_rock_source(fm, heights.get('sea_level', 0.0), os.path.join(models.work, 'fill_%s_sea_rock.glb' % mid),
                                                                       lets_go_sea_rock(models, models.work))
        if rocks:
            sources.append(rocks)
            log(f"{mid}: sea rocks: {len(rocks[1])} stand where FireRed draws them")
        return [(p, pts) for p, pts in sources if pts]      # (a thing every placement of which is a moved copy is not written itself)

    fills_path = os.path.join(out, '%s_fills.glb' % mid)
    # BL-3283: an entry with no Let's Go building has FireRed's building drawn behind its door by the game (kit pieces): no
    # fill (a Let's Go tree) stands through it.
    kit_body = door_rule.kit_body_cells(fm, maps, report.get('no_building', []))
    stand_big_trees(mid, fm, heights, entries_out, things_by_model, rows_by_model, models, out, lambda x, z: terrain.sample(res, grid, x, z), scenery_kinds.soft_of(cave), log)
    # plain-blocks (1.3.1): on a map that keeps Let's Go's own ground, a blocked rock or fence cell the import would draw nothing on (no donor fits it, it lies in the plain body of
    # a building the game draws no slab for, or, below, its fill is dropped because it lay over a cell one walks on) takes a LOW thing of the map's own, inside its own cell.
    lows = None if firered else area_rules.LowFills(fm, things_by_model, rocks_by_model, lambda x, z: terrain.sample(res, grid, x, z), more=rest_of_the_area)
    given = set()
    if lows is not None:
        plain = door_rule.plain_body_cells(fm, maps, report.get('no_building', []), [b_[:4] for b_ in heights['buildings']])
        given = give_low_things(heights['fill'], lows, lambda f: f['source'] is None or tuple(f['cell']) in plain)
        if given:
            log(mid, 'blocked cells that take a low thing of the map: %d (no donor %d, plain building body %d)' % (
                len(given), sum(1 for f in heights['fill'] if f.get('low') and tuple(f['cell']) in given and f.get('was') == 'nosource'), len(given & plain)))
    # BUG-0b7aa320: in a planned cave a wall cell the model leaves bare gets the plan's made wall, and no fill stands on it (it stood a drum there)
    made_walls = cave_plan.wall_cells(floor_plan['kind'], {tuple(f['cell']) for f in heights['fill'] if f['kind'] == 'rock'}) if floor_plan else set()
    if made_walls:
        entries_out[floor_at] = cave_floor_scene(out, mid, fm, floor_plan, md_list, models.work, made_walls)
        log(mid, 'bare wall cells that take a made wall in place of a fill (BUG-0b7aa320):', len(made_walls))
    floor_y = lambda x, z: max(floor_plan['top'][(x, z)]) if floor_plan and (x, z) in floor_plan['top'] else terrain.sample(res, grid, x, z)
    stones = stand_cave_stones(mid, fm, heights, entries_out, floor_plan, made_walls, floor_y, out, models.work, log)
    if way_outs:
        lit = cave_way_scene(out, mid, md_list[0]['rec'], models.aparts(md_list[0]['rec']), way_outs, floor_y, models.work, log)
        entries_out += [lit] if lit else []
    sources = place_fills((kit_body - given) | made_walls | stones)
    # pewter-ledge-corner (1.3.1): where two runs of the model's cliff stop short of each other, their cross-sections are carried to where they meet (ledge_corner)
    cliff_bridges, cliff_bridge_tris = ledge_corner.sources([os.path.join(out, os.path.basename(e['path'])) for e in entries_out if not e.get('fills') and e['path'].endswith('.glb')], models.work, mid)
    if cliff_bridges:
        log(mid, 'cliff runs closed where they stopped short of each other:', cliff_bridge_tris, 'triangles')
    # fences-one-rule: each made run from its donor's post and span, on the drawn ground.
    split_donors = {}

    def donor_files(run):
        src = fence_apply.source_of(fence_donors[run['number']])
        key = (src['model'], tuple(tuple(k) for k in src['parts']), False, False, 0)
        if key not in split_donors:
            n = len(split_donors)
            split_donors[key] = fence_glb.split(convert_thing(key, src), os.path.join(models.work, 'fence_%s_%d_post.glb' % (mid, n)),
                                                os.path.join(models.work, 'fence_%s_%d_span.glb' % (mid, n)))
        return split_donors[key]
    made_runs = [dict(fence_apply.seat(fence_plan_['runs'][i], fill_ground), number=i) for i in fence_donors]
    fence_sources = fence_glb.sources(made_runs, donor_files)
    if sources or cliff_bridges or fence_sources:
        # S-3 as drawn: a fill that stands on a cell one walks on or over a way in is dropped. The fills' triangles are those
        # of each thing's own file at each place (no scene is merged to be measured); the scene is merged once, after.
        ways = area_rules.ways_in(fm)
        others = [t for p_, m_, t in mat_tris if scenery_kinds.is_standing(m_, cave) and not world_fit.walk_through(p_)]
        fill_tris = fill_triangle_arrays(sources, cave) if sources else None      # import clock 1.3.1: built once, as arrays, for both steps below
        dropped = fills_on_ways(fm, ground_final.frozen(), ways, others, fill_tris) if sources else set()
        if sources and gate_openings:      # CAVE-GATE-OPEN-1221: nor does a fill (a rock mound, stretched over its neighbours) stand in a cave gate's opening above its floor:
            dropped |= fills_in_gate_openings(fill_tris, gate_openings)      # the whole fill goes, as one that stands on a way in does
        if dropped:
            for f in heights['fill']:
                if tuple(f['cell']) in dropped and not f.get('low'):
                    f['dropped'] = True
            now = give_low_things(heights['fill'], lows, lambda f: tuple(f['cell']) in dropped and not f.get('low')) if lows is not None else set()
            given |= now
            for f in heights['fill']:
                if tuple(f['cell']) in now:
                    f.pop('dropped', None)
            sources = place_fills((dropped - now) | (kit_body - given) | made_walls | stones)
            log(mid, 'fills dropped because they stood on a cell one walks on or over a way in:', len(dropped), '(%d of them take a low thing of the map)' % len(now))
        if sources or cliff_bridges or fence_sources:
            glb_merge.merge(sources + cliff_bridges + fence_sources, fills_path)
            glb_merge.join_flat(fills_path)      # BUG-20df8f14: the trees' flat shadows are one mesh a square
            lifted = decal_ground.conform(fills_path, fill_ground)    # BUG-37debd39: a shadow decal lies on the drawn ground, 2 cm over it
            if lifted:
                log(mid, 'shadow decals laid on the ground:', lifted, 'vertices')
    if sources or cliff_bridges:
        entries_out.append(dict(path='letsgo/%s' % os.path.basename(fills_path), source='SF-6 fills', fills=True,
                                sha256=hashlib.sha256(open(fills_path, 'rb').read()).hexdigest()))
        log(mid, 'fills:', sum(len(p) for _, p in sources), 'cell(s) from', len(sources), "Let's Go thing(s)")
    elif os.path.exists(fills_path):
        os.remove(fills_path)
    if cliff_face:
        entries_out.append(cliff_face)
    clock.mark('fill_meshes')
    # find-building-doors-black-holes: the doors' panels, one more scene of the map.
    panels = fitted_panels(meet_jobs + shared_panel_jobs, leaves, ground_final)
    panel_scene, report['door_panels'] = map_door_panels(mid, panels, models, out, log, fm)
    if panel_scene:
        entries_out.append(panel_scene)
    # S-15: a blocked cell never ends bare. A cell a Let's Go fill is drawn on counts as covered (the game's filler stays
    # off it); a cell whose fill was dropped, or that has none, keeps its cover and the game's own filler stands on it.
    for f in heights['fill']:
        if tuple(f['cell']) in made_walls or tuple(f['cell']) in stones:
            f['drawn'] = True       # its block is the floor file's: the game stands no cube in it
        if f.get('drawn'):
            heights['cover'][f['cell'][1]][f['cell'][0]] = 1.0
    # vp-cobble-rest (D-1273, G3): a stone cell the model's own wall (rock or building pieces) lies on is covered by it: the game stands its kit cube only where nothing of
    # the model's lies. Cover counts the area a piece fills, so a thin cliff piece along a cell left it under half and the cube stood in front of it too.
    cover_model_walls_and_bodies(mid, fm, maps, heights, mat_tris, cave, log)
    if holes is not None and lane:
        # R17: the census counts the fence that is WRITTEN (the drawn fills and the fence plan's runs: lane_fence_drawn), so it is read here, after place_fills.
        lane_census(mid, fm, lane['table'], rail_fenced, heights['holes'], res, log,
                    filled=lane_fence_drawn(heights),
                    drawn=ground_cut_holes(md_list, mark_holes, walk_holes))
    # D-260: a cell lowered above that no thing could be drawn on keeps its cover; the game's filler stands there from <map>_walls.json (write_walls).
    for (x, z), v in lowered.items():
        if heights['cover'][z][x] < 0.5:
            heights['cover'][z][x] = v
    # A fence cell a Let's Go fill piece lies on (a rock or stair fill of its neighbour) is covered by it: the game stands its plain white filler fence
    # only where nothing of Let's Go's is (Saffron Connection (22,1), (27,0)).
    if sources and os.path.exists(fills_path):
        piece_fence = area_rules.fence_cells_a_fill_piece_touches(
            fm, heights['cover'], area_rules.standing_boxes(world_fit.glb_triangles(fills_path, materials=True)))
        for x, z in piece_fence:
            heights['cover'][z][x] = 1.0
        if piece_fence:
            log(f'{mid}: {len(piece_fence)} fence cell(s) a fill piece lies on were left to the game filler: covered by the piece')
    if cave and not stand:
        rock = cave_rock(mid, fm, out, entries_out, heights, models.work, log, stone=own_stone(heights['fill'], mine, made_things))
        if rock:
            entries_out.append(rock)
    # Measured from what was made: every blocked cell is covered (a Let's Go thing or fill, cover 0.5 or more) or left to the
    # game's own filler (the game stands one on each cell the file leaves under half covered); a cell that is neither is bare.
    blocked = {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'X'}
    covered = {(x, z) for x, z in blocked if heights['cover'][z][x] >= 0.5}
    filler = {(x, z) for x, z in blocked if heights['cover'][z][x] < 0.5}
    bare = blocked - covered - filler
    drawn_by = sum(1 for f in heights['fill'] if f.get('drawn'))
    log(f"{mid}: cells one walks on that wore a cliff face's picture: before {len(faces_before)}, after 0")
    heights['faces_before'] = len(faces_before)
    log(f"{mid}: blocked cells {len(blocked)}: under half covered by the models {drawn_by + len(filler)}, drawn by a Let's Go fill {drawn_by}, "
        f"left to the game's own filler {len(filler)}, nothing drawn on them {len(bare)}")
    heights['bare'] = len(bare)
    heights['walked_ground'] = not floor_plan      # S-16: the game lays the ground picture on every walkable quad of a file that says so (a planned cave has its own floor)
    if not firered:
        # BUG-1a1549b5: the lowest water the map's files draw, where it lies under its lowest ground: the game's WR-9 floor goes under it.
        low = wet_rules.lowest_water([os.path.join(out, os.path.basename(e['path'])) for e in entries_out], heights)
        if low is not None and low < min(min(row) for row in heights['grid']):
            heights['water_floor'] = round(low, 3)
    record_water_levels(heights, water_written)
    kept_clear = area_rules.line_no_cube(fm, heights.get('fill', []))      # kerb-mounds: no game block on a line cell
    kept_clear = list(kept_clear) + [c for m in md_list for c in m.get('block_cells', ())]      # nor on a cell a fountain's basin was fitted onto
    if kept_clear:
        heights['no_cube'] = sorted({tuple(c) for c in heights.get('no_cube', [])} | set(kept_clear))
    json.dump(heights, open(os.path.join(out, mid + '_height.json'), 'w'))
    clock.mark('census')
    if mid in SHIPS:
        extra, ship = make_ship(mid, rows, models, out, models.work, wet=wet)
        entries_out.extend(extra + [ship])
    entries_out.extend(harbour_post_scenes(out, mid, fm, models))
    if road_lamps.lamp_cells(fm):      # route17-lamps: Let's Go's road light at each foot FireRed draws
        row = next(r for rs in plan().values() for r in rs if r['model'] == road_lamps.MODEL)
        lamp = road_lamps.lets_go_road_lamp(models, row, SCALE, models.work)
        entries_out.extend(road_lamps.scenes(out, mid, fm, lambda x, z: terrain.sample(res, grid, x, z), lamp))
    entries_out.extend(sevii_fronts.stone_doors(out, mid, fm, lambda x, z: terrain.sample(res, grid, x, z)))
    entries_out.extend(awning_scenes(out, mid, fm, lambda x, z: terrain.sample(res, grid, x, z)))
    sea_edges = SHIPS[mid]['sea_edges'] if mid in SHIPS else []
    if stand:
        # SV-8: past an edge that meets no map lies the sea, to the horizon (as ssanne_exterior's)
        sea_edges = [d for d in ('up', 'down', 'left', 'right') if d not in {c['direction'] for c in fm['connections']}]
    for e_ in entries_out:      # indigo-plank-stacks: Let's Go's pillars end at their flat caps
        piece_ = os.path.join(out, os.path.basename(e_['path']))
        if piece_.endswith('.glb') and os.path.exists(piece_) and flat_caps.cut(piece_, log, f'{mid}: {os.path.basename(piece_)}') and 'sha256' in e_:
            e_['sha256'] = hashlib.sha256(open(piece_, 'rb').read()).hexdigest()
    entry = dict(scenes=entries_out, overlay=firered and not stand, heights='letsgo/%s_height.json' % mid, kept='letsgo/%s_kept.json' % mid,
                 fit=dict(doors=report['doors'], signs=report['signs'], unmatched_doors=report['unmatched_doors'],
                          unmatched_tiles=report['unmatched_tiles'], buildings_without_door=report['buildings_without_door'], buildings_left_out=report.get('buildings_left_out', []),
                          standins=report['standins'], buildings=report['buildings'],
                          no_building=report.get('no_building', []), sunk_parts=report.get('sunk_parts', []),
                          props_left_out=report.get('props_left_out', [])),
                 models=[dict(model=md['row']['model'], area=md['area'], root=md['row']['root'], band=md['row']['band'],
                              how=md['row']['how']) for md in md_list])
    if door_report_kept(panel_scene, report['door_panels']):
        entry['fit']['door_panels'] = report['door_panels']
    if sea_edges:
        entry['sea_edges'] = sea_edges      # V-1: past these edges lies the sea (the game lays no grass there)
    if firered:
        entry['ground'] = 'firered'
    if stand:
        entry['sevii'] = dict(donor='%s/%s' % donor, sea='/'.join(stand[0]['seas'][0]) if stand[0]['seas'] else None,
                              sea_root=[stand[0]['root'][0], stand[0]['root'][1]])
    if cave:
        entry['cave'] = True
        # MC-2, MC-3: what a cave's rules did, listed for the proof (a cave only: no other map's file changes, MC-8).
        entry['fit'].update(ladders=ladders_kept, warps_without_ladder=report.get('warps_without_ladder', []),
                            closed_ledges=sorted(list(c) for c in closed))
    for k in ('clusters', 'hidden'):
        footprints[k].sort(key=lambda c: (c['cells'][:1], c['nodes']))
    check_footprints(mid, footprints, log)
    log(f'{mid}: done; {culled_total} thing(s) taken off walkable cells; {len(report["standins"])} building(s) stood on '
        f'entries without a door; {sum(1 for f in heights["fill"] if f["source"] is None)} blocking cell(s) with no thing '
        f'of their kind to fill them')
    clock.finish()
    log(clock.line(mid))      # the step seconds of this map and its clock times (step_clock.py)
    log(step_clock.calls_line(mid))
    return entry


# V-1: the harbour's pier and the S.S. ANNE. The pier (field/area09/t006r0301_00: asphalt, bollards, containers, a truck, rocks and sea) lies
# wholly past Vermilion's south edge (FireRed's map ends two rows short of it), so no band of the table can hold it: it is made as a scene
# of its own at the root of the map's own model, the rules of a map not applied to it (nothing of FireRed lies there). Let's Go draws its ship in the demo of the ship's leaving (bin/demo/res/ev0440_ship/bg/model/ev0440_bg02_ship.gfbmdl: the
# ship's own meshes `t006r0301_00_ship_*`, made in a frame of their own at the origin), NOT in field/area09/t006r0301_00, which is the
# harbour's pier (asphalt, bollards, containers, a truck: the facts' "ship" was the pier). The ship is turned so its bow (-x of its model) points
# south over the open water and moved to lie against the east side of the pier's walkway, its middle on the gap in the walkway's bollards (the
# gangway): the pier's frame, model units. FireRed's own S.S. ANNE is an object (OBJ_EVENT_GFX_SS_ANNE of `ssanne_exterior`) whose hide flag
# is set by the script's `removeobject` when the ship leaves; the manifest names that object, and the game draws this scene only while it is there.
V1_MAPS = ('route5', 'vermilion', 'route6', 'route11')   # made by V-1 (recipe 20)
S45_MAPS = ('route9', 'route10', 'lavender', 'route8', 'route7', 'celadon', 'route16', 'route17', 'route18', 'fuchsia', 'route15', 'route14', 'route13', 'route12',
            'rock_tunnel_1f', 'rock_tunnel_b1f',
            'safari_zone_center', 'safari_zone_east', 'safari_zone_north', 'safari_zone_west')   # made by S45 (0.18.0)
S8_MAPS = ('route23', 'indigo_plateau', 'victory_road_1f', 'victory_road_2f', 'victory_road_3f')   # made by S8 (0.17.1)
K1_MAPS = ('saffron', 'saffron_connection', 'route19', 'route20')   # made by maps batch 1 (recipe 35)
K2_MAPS = ('route21_north', 'route21_south', 'cinnabar_island', 'seafoam_islands_1f', 'seafoam_islands_b1f', 'seafoam_islands_b2f',
           'seafoam_islands_b3f', 'seafoam_islands_b4f', 'cerulean_cave_1f', 'cerulean_cave_2f', 'cerulean_cave_b1f')   # made by scenery-kanto-rest


def sevii_sea(mid, fm, models, area):
    """SV-8: the sea a Sevii island map lies on, its donor area's (`area`) sea file or the one stand_in.SEAS names for the map, and
    the root that lays the map on it: every water cell of the map on a tile the sea's own water faces cover (stand_in.sea_offset over
    the tiles its water covers at root 0). Returns ((area, sea file) or None for a map with no water, root). A map its sea covers
    nowhere, or whose area has no sea, stops the import, naming the map; no other sea is tried."""
    wet = area_rules.cells_of(fm, 'W')
    if not wet:
        return None, (0.0, 0.0, SCALE)
    if mid in stand_in.SEAS:
        area, name = stand_in.SEAS[mid]
    else:
        seas = water_files(models.field, area)
        if not seas:
            raise stand_in.SeviiError(f'{mid}: {len(wet)} water cells and no sea file in its donor area {area} (SV-8)')
        name = seas[0]
    rec = models.get(area, name, (0.0, 0.0, SCALE))
    vs = [v for p in rec['wparts'] for v in p['verts']]
    x0, x1 = math.floor(min(v[0] for v in vs)), math.ceil(max(v[0] for v in vs)) + 1
    z0, z1 = math.floor(min(v[2] for v in vs)), math.ceil(max(v[2] for v in vs)) + 1
    mask = terrain.water_mask([rec['m']], (-x0, -z0, SCALE), x1 - x0, z1 - z0, 1)
    covered = {(i + x0, j + z0) for j, row in enumerate(mask) for i, v in enumerate(row) if v}
    off = stand_in.sea_offset(set(wet), covered)
    if off is None:
        raise stand_in.SeviiError(f'{mid}: no place of {area}/{name} covers its {len(wet)} water cells: name its sea in stand_in.SEAS (SV-8)')
    return (area, name), (float(-off[0]), float(-off[1]), SCALE)


STONE_GROUP = 2      # BUG-2cf6cddb: a group of blocked rock cells this small is a stone FireRed draws, not a cliff
PORT_GROUP = 15      # BUG-2cf6cddb: the biggest group an arrow warp opens into that is still a building (FireRed's port: 5 x 3 cells under each pier)


def sevii_built(fm, boxes, gate_cells):
    """The cells of a made map where no made cliff stands: what the buildings show, and what a cave gate covers (gate_opening.covered_cells).
    A wall on a gate's own cell stood as a black torn sheet of cliff through its doorway and over its roof (Sevault Canyon's way into the Tanoby Key)."""
    return world_fit.building_cells(fm, boxes) | set(gate_cells)


def sevii_spared(fm, built=()):
    """BUG-2cf6cddb (C3): the blocked rock cells of a Sevii map that are NOT a cliff wall, as a set. Rock is what FireRed draws as rock, not what is left over:
    a group (4-connected) of at most STONE_GROUP cells is a stone, and a group of at most PORT_GROUP cells that an arrow warp opens into is a building's cells
    (the port at a pier), never a wall."""
    t = fm['tiles']
    h, w = len(t), len(t[0])
    rock = {(x, z) for z in range(h) for x in range(w) if t[z][x] == 'X' and (x, z) not in built and area_rules.fill_kind(fm, x, z) == 'rock'
            and not area_rules.line_kind(fm, x, z)}      # outdoor-things: a made thing's cell is ground, never cliff
    opened = set()
    if len(fm.get('behaviors') or []) == w * h:
        opened = set(stand_in.opened(fm, {c: v for c, v in stand_in.warp_looks(fm).items() if v[0] == 'arrow'}))
    spared, seen = set(), set()
    for start in sorted(rock):
        if start in seen:
            continue
        group, todo = set(), [start]
        while todo:
            c = todo.pop()
            if c in group or c not in rock:
                continue
            group.add(c)
            todo += [(c[0] + dx, c[1] + dz) for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))]
        seen |= group
        if len(group) <= STONE_GROUP or (len(group) <= PORT_GROUP and group & opened):
            spared |= group
    return spared


def sevii_wall_cell(fm, x, z, built=(), spared=None):
    """SV-3: a blocked cell of a Sevii map that is a cliff wall: one area_rules.fill_kind calls rock (a tree, a sign, a fence, a building's cell is ground),
    and that sevii_spared does not spare (a lone stone, the port a pier's arrow warp opens into). `spared`: sevii_spared's set, when the caller has it."""
    if fm['tiles'][z][x] != 'X' or (x, z) in built or area_rules.fill_kind(fm, x, z) != 'rock' or area_rules.line_kind(fm, x, z):
        return False
    return (x, z) not in (sevii_spared(fm, built) if spared is None else spared)


def sea_beyond_edge(fm, maps=None):
    """one-island-slits: with `maps` (the world's maps) a cell past the border that a FireRed neighbour lets one walk on (area_rules.beyond_walked, one cell deep) is 'land' where the edge is
    no sea: a rock cell of this map over the land of the next has a side there too, from its lid down to the ground (the Treasure Beach rock over One Island's grass left a hole of sky). The
    neighbour's own files are never read (R1).
    one-island-bank: `outside(x, z)` for cliff_mesh.mesh_faces: whether a cell outside the map is sea: the map's edge it lies past is half water or more (the sea goes on past the
    border: the ground past a sea border is sea). A rock cell on that edge then has a side to the sea, which stands down to the bed like any side beside water."""
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    half = lambda cells: 2 * sum(1 for c in cells if c == 'W') >= len(cells)      # the edge is sea when half of its cells or more are water (a canyon's one pool is not a sea)
    edges = {'west': half([fm['tiles'][z][0] for z in range(h)]), 'east': half([fm['tiles'][z][w - 1] for z in range(h)]),
             'north': half(fm['tiles'][0]), 'south': half(fm['tiles'][h - 1])}
    sea = lambda x, z: edges['west'] if x < 0 else edges['east'] if x >= w else edges['north'] if z < 0 else edges['south'] if z >= h else False
    if not maps:
        return sea
    walked = area_rules.beyond_walked(fm, maps, 1)
    return lambda x, z: True if sea(x, z) else (cliff_mesh.LAND if (x, z) in walked else False)


def grass_beside(fm, maps=None):
    """`grass(x, z)` for cliff_mesh.mesh_faces: whether the cell a rock's side looks at is grass, so that its foot wears the green piece. A cell past the border is asked of the map that lies
    there (area_rules.beyond_cells, FireRed's own cells, as sea_beyond_edge); with no walked cell there, or without `maps`, it is no grass."""
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    beyond = area_rules.beyond_cells(fm, maps, 1) if maps else {}

    def grass(x, z):
        whose = (fm, x, z) if 0 <= x < w and 0 <= z < h else beyond.get((x, z))
        return whose is not None and stand_in.cell_class(*whose) == 'grass'
    return grass


def made_rock_cells(fm, built=()):
    """BUG-2561de2a: [[x, z]] of the cells sevii_ground draws as a cliff wall, written to the height file as `made_rock`: the game's camera boom stops at them (`clear_boom`),
    as the cover the same cells carry would let it pass them as a thing that fades."""
    spared = sevii_spared(fm, built)
    return [[x, z] for z in range(len(fm['tiles'])) for x in range(len(fm['tiles'][0])) if sevii_wall_cell(fm, x, z, built, spared)]


def sevii_wall_faces(mid, fm, ground, looks, rock, measured, log=print, maps=None, holes=(), beds=(), shafts=(), floors=True):
    """BUG-2cf6cddb (C4): the one maker of a Sevii map's walls, for an island and for a cave: (made, meshes). With the donor's own cliff pieces (`measured`: its
    ground-and-cliffs glb; cliff_mesh.band_templates) every side is those pieces tiled on one band grid with relief; a donor with none takes the hillside in
    terraces (stand_in.terraced_faces, whose one face is made_faces' when the donor has one cliff picture). `rock(x, z)`: whether the cell is a wall."""
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    templates = cliff_mesh.band_templates(stand_in.glb_faces(measured, detail=True)) if 'top' in looks else {}      # BUG-a30905d0: the donor's own cliff pieces (cliff_01, _02, _03)
    meshes_ = {}
    if templates:
        ways_ = area_rules.ways_in(fm)      # a door or a warp in a wall keeps its flat face: the sides facing a way in stand plain (no lean, no bend, no lip's overhang)
        plain_ = {(x, z, (dx, dz)) for z in range(h) for x in range(w) if rock(x, z) for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)) if (x + dx, z + dz) in ways_}
        made_, meshes_, grid_ = cliff_mesh.mesh_faces(fm, ground, looks, rock, templates, holes, beds, shafts=shafts, made_faces=functools.partial(stand_in.made_faces, floors=floors), wall_runs=stand_in.wall_runs,
                                                      grass=grass_beside(fm, maps), plain=plain_,
                                                      water=lambda x_, z_: fm['tiles'][z_][x_] == 'W', bed=SEA_LEVEL - SEA_BED_UNDER, outside=sea_beyond_edge(fm, maps))      # BUG-6660a320: a side beside water stands down to the bed      # BUG-a30905d0: only a lowest band on grass wears the green piece
        log(f"{mid}: the walls are the donor's cliff pieces on one band grid: {grid_['n']} bands of {grid_['bh']:.3f} to the wall height, {grid_['steps']} sides between walls of two heights, {sum(len(v) for v in meshes_.values())} triangles")
    else:
        made_ = stand_in.terraced_faces(fm, ground, looks, rock, holes, beds, shafts, floors=floors)      # the donor has no cliff pieces: the hillside in terraces (made_faces' one face when it has one cliff picture)
    return made_, meshes_


def sevii_wall_pictures(made_, meshes_, looks, measured, faces, work, tag, faces_out, pictures, rates):
    """BUG-2cf6cddb (C4): the pictures and rates of what sevii_wall_faces made (the walls, their lids, the terraces' second wall, ledge and lip), added to `faces_out`,
    `pictures` and `rates`; the donor's cliff pieces' own pictures, {material: picture}, returned. `faces`: glb_faces of `measured`."""
    walls, tops = made_['wall'], made_.get('top')
    if walls or meshes_:
        faces_out['wall'] = walls
        pictures['wall'] = stand_in.material_picture(measured, looks['wall'], os.path.join(work, '%s_cliff.png' % tag))
        rates['wall'] = stand_in.picture_rate(faces, looks['wall'])
    if (walls or meshes_) and tops:
        faces_out['top'] = tops
        pictures['top'], mat_ = stand_in.up_picture(measured, faces, looks, 'top', os.path.join(work, '%s_cliff_top.png' % tag))
        rates['top'] = stand_in.picture_rate(faces, mat_)
    if walls and 'band_height' in looks:
        for kind, mat_ in (('wall2', looks['wall2']), ('ledge', looks['ledge']), ('lip', looks.get('top', looks['wall']))):
            if made_.get(kind):
                faces_out[kind] = made_[kind]
                dest_ = os.path.join(work, '%s_%s.png' % (tag, kind))
                if kind == 'ledge':      # it looks up (top-strip)
                    pictures[kind], mat_ = stand_in.up_picture(measured, faces, looks, kind, dest_)
                else:
                    pictures[kind] = stand_in.material_picture(measured, mat_, dest_)
                rates[kind] = stand_in.picture_rate(faces, mat_)
    if made_.get('rim'):      # ember-spa-rim: the pool's rim in FireRed's own colour, not the wall's
        faces_out['rim'] = made_['rim']
        pictures['rim'] = stand_in.spring_rim_picture(os.path.join(work, '%s_rim.png' % tag))
        rates['rim'] = 1.0
    return {m_: stand_in.named_picture(measured, m_, os.path.join(work, '%s_mesh%d.png' % (tag, n_))) for n_, m_ in enumerate(sorted(meshes_))}


def sevii_ceiling_lids(faces_out, pictures, rates, ceiling, donor_glb, faces, dest):
    """Q2 (BUG-2cf6cddb): the lids of a Sevii cave's blocked cells (`faces_out['top']`) wear the donor's own cave ceiling (`ceiling`: stand_in.ceiling_material) at its rate,
    where it has one; the cliff top stays on the lips. `faces`: glb_faces of `donor_glb`."""
    if ceiling and faces_out.get('top'):
        path = stand_in.material_picture(donor_glb, ceiling, dest)
        if path and os.path.exists(path) and stand_in.is_strip(path):
            return      # the lids look up: they keep the cliff top's picture (top-strip)
        pictures['top'] = path
        rates['top'] = stand_in.picture_rate(faces, ceiling)


@step_clock.tally('sevii ground')
def sevii_ground(mid, fm, models, rec, ground, out, built=(), log=print, maps=None, plan=()):
    """SV-3, SV-4 outdoors: the ground of a Sevii island map, one glb. Every cell one walks on stands on FireRed's ground (`ground`)
    in the donor's picture of the cell's class (stand_in.cell_class, stand_in.class_pictures) at the donor's own rate for it, a mesh
    per class; a blocked cell that is no rock (a tree's, a sign's, a fence's) is ground of the class most of its open neighbours have
    (grass when none is open). Each run of blocked cells area_rules.fill_kind calls rock is a wall (stand_in.made_faces' walls) in the
    donor's cliff picture (the material of its most steep area) as high as the donor's cliffs stand over its ground
    (stand_in.donor_looks); a cell a placed building shows (`built`, world_fit.building_cells) is no wall: the building stands on it. Only the donor's parts that wear a class's or a cliff's picture are made into the glb it is measured
    from. Returns the scene."""
    names = sorted(f[:-4] for f in os.listdir(rec['texdir']) if f.endswith('.png'))
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    spared = sevii_spared(fm, built)
    rock = lambda x, z: sevii_wall_cell(fm, x, z, built, spared)
    quads = stand_in.class_quads(fm, ground, eased=hole_outline.eased_corners(fm['tiles'], {(x, z) for z in range(h) for x in range(w)}))      # sevii-lawn-holes: a water hole's eased corners
    for z in range(h):
        for x in range(w):
            if fm['tiles'][z][x] != 'X' or rock(x, z):
                continue
            near = [stand_in.cell_class(fm, x2, z2) for x2, z2 in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)) if 0 <= x2 < w and 0 <= z2 < h]
            near = [c for c in near if c in stand_in.GROUND_CLASSES]
            cls = max(sorted(set(near)), key=near.count) if near else 'grass'
            quads.setdefault(cls, []).append([(x + dx, ground(x + dx, z + dz), z + dz) for dx, dz in ((-.5, -.5), (.5, -.5), (.5, .5), (-.5, .5))])
    wanted = [c for c in stand_in.GROUND_CLASSES + stand_in.PIER_CLASSES if c in quads]
    if 'rock' not in wanted and any(stand_in.rock_wall_cell(fm, x, z) and rock(x, z) for z in range(h) for x in range(w)):
        wanted.append('rock')      # BUG-9f535b9a: the picture its rock walls' tops wear, where no cell one walks on is rock
    work = os.path.join(models.work, 'sevii')
    os.makedirs(work, exist_ok=True)

    def measured_of(rec_):
        """The glb of a model's parts that wear a class's or a cliff's picture, made once, and its faces."""
        names_ = sorted(f[:-4] for f in os.listdir(rec_['texdir']) if f.endswith('.png'))
        pats = [re.compile(pat) for _, pat in stand_in.CLASS_PICTURES]
        keep = {(p['group'], p['first']) for p in rec_['wparts'] if any(pat.match(n) for m_ in p['mats'] for n in stand_in.pictures_in(m_, names_) for pat in pats)}
        path = os.path.join(work, '%s_%s_ground_and_cliffs.glb' % (rec_['area'], rec_['name']))
        if not os.path.exists(path):
            gf2glb.convert(rec_['tmp'], rec_['texdir'], path, root=(0.0, 0.0, SCALE), skip_parts={(p['group'], p['first']) for p in rec_['wparts']} - keep)
        return path, stand_in.glb_faces(path), stand_in.shown_picture_of(stand_in.shown_pictures(path), names_)      # BUG-305f1886: a material counts for the picture it shows

    measured, faces, picture_of = measured_of(rec)
    looks = stand_in.outdoor_looks([(m_, t) for m_, t, _ in faces])      # BUG-a30905d0: the donor's cliff and its cliff top, as the caves' walls
    made_, meshes_ = sevii_wall_faces(mid, fm, ground, looks, rock, measured, log, maps)
    walls, tops = made_['wall'], made_.get('top')
    faces_out = {'floor_' + c: q for c, q in quads.items()}
    pics, pictures, rates = {}, {}, {}
    # each class from the donor, or from the model stand_in.CLASS_DONORS names for it
    for source in sorted({stand_in.CLASS_DONORS.get(c) for c in wanted}, key=lambda s_: s_ or ('', '')):
        rec_ = rec if source is None else models.get(source[0], source[1], (0.0, 0.0, SCALE))
        _, faces_, picture_of_ = (measured, faces, picture_of) if source is None else measured_of(rec_)
        got = stand_in.class_pictures([(m_, t) for m_, t, _ in faces_], picture_of_, mid, [c for c in wanted if stand_in.CLASS_DONORS.get(c) == source])
        pics.update(got)
        pictures.update({'floor_' + c: os.path.join(rec_['texdir'], pic + '.png') for c, (pic, _) in got.items()})
        rates.update({'floor_' + c: stand_in.picture_rate(faces_, m_) if m_ else 1.0 for c, (_, m_) in got.items()})      # a named picture on no flat face: one a tile
    if 'plank' in wanted:      # BUG-fa7eb05c: the picture is part of a sheet of woodwork
        pictures['floor_plank'] = stand_in.plank_picture(pictures['floor_plank'], os.path.join(work, 'pier_planks.png'))
        rates['floor_plank'] = stand_in.PLANK_RATE
    mesh_pictures = sevii_wall_pictures(made_, meshes_, looks, measured, faces, work, '%s_%s' % (rec['area'], rec['name']), faces_out, pictures, rates)
    stand_in.rock_tops(fm, faces_out, pictures, rates)      # BUG-48d7ae15: bare rock wears no lawn
    if any(b == stand_in.MB_ROCK_STAIRS for b in fm.get('behaviors') or ()):      # BUG-9f535b9a, BUG-26a22704: FireRed's rock stairs are steps, not a flat floor
        for kind_faces, got in zip((faces_out, pictures, rates), stand_in.step_faces(fm, ground, pictures['floor_rock'], rates['floor_rock'], work)):
            kind_faces.update(got)
    dst = os.path.join(out, '%s_ground.glb' % mid)
    stand_in.write_faces(dst, faces_out, pictures, rates, meshes_, mesh_pictures, foot=stand_in.foot_of(ground))
    if plan:      # the made rock's faces under a building's own plan (the fine grid, world_fit.SUB to a cell) lie inside the building: cut away, so a roof's corner over a rock cell shows no rock through it (Cape Brink (11, 14)); an L's open corner keeps its rock
        cut = fence_run.cut_samples(dst, plan, lambda own: own.startswith('sevii_') and not own.startswith('sevii_floor'))
        if cut:
            log(f'{mid}: made rock: {cut} triangle(s) under a building cut away')
    log(f"{mid}: ground by class (SV-3): " + ', '.join(f'{c} {len(quads.get(c, ()))} cells in {pic}' for c, (pic, _) in sorted(pics.items()))
        + (f"; rock walls (SV-4) in {looks['wall']} {looks['wall_height']:.2f} high, {len(walls)} faces" if walls else ''))
    return dict(path='letsgo/%s' % os.path.basename(dst), source='made by rule (SV-3) from bin/archive/field/%s/%s.gfpak' % (rec['area'], rec['name']),
                sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest())


def own_stone(fills, mine, made_things):
    """rock-tunnel-torn-walls (the grey box at (45,27)): (file, scale, stretch) of the cave's own stone as one of its rock cells already stands it: the first, in cell order,
    of the drawn rock fills of the map's own models (`mine`) that is a whole stone (no mound, low thing, slice or turned copy); None where the cave has none."""
    for f in sorted(fills, key=lambda f: tuple(f['cell'])):
        src = f.get('source')
        if not src or f.get('kind') != 'rock' or not f.get('drawn') or f.get('low') or f.get('mound') or src['model'] not in mine or src.get('slice') or src.get('turn'):
            continue
        path = made_things.get((src['model'], tuple(tuple(k) for k in src['parts']), False, False, 0))
        if path:
            return path, f.get('scale', 1.0), f.get('stretch', 1.0)
    return None


def cave_rock(mid, fm, out, scenes, heights, work, log=print, stone=None):
    """BUG-eb1fffef: a cave drawn from its own Let's Go scene shows its own rock on every blocked cell its scenes leave bare, where
    the game stood the kit's small tree (world_fill.rs fillers: a cave's filler is its undergrowth), so trees stood in caves
    (Seafoam Islands B3F's ice). The cells are those the game would fill: a side that meets a cell one walks on and shows
    nothing (wall_faces.sides, the walls file's own rule, over every scene written so far) or a cell under half covered; never
    a way out (wall_faces.exit_cell: the cave mouth stands there), a warp or a sign. Each is drawn as the Sevii caves' rock is
    (SV-4, stand_in.rock_faces): a top and its bare sides, in the cave's own cliff picture at its own rate, as high as its own
    cliffs stand (stand_in.cave_cliff_looks). The cells count as covered from then on (the game's filler stays off them, and the
    walls file, made from the scenes, no longer lists them). Returns the scene, or None when no cell is bare."""
    ground = lambda x, z: terrain.sample(heights['res'], heights['grid'], x, z)
    entry = dict(scenes=list(scenes), cave=True)
    samples = wall_faces.map_samples(out, entry, fm, ground, bridge_cover)
    stood = set()
    cells, open_sides, low = wall_faces.bare_rock(fm, samples, heights['cover'], stood)
    for x, z in stood:
        heights['cover'][z][x] = 1.0       # the piece standing there covers it: no box, and no game filler beside it
    if stood:
        log(f'{mid}: cave rock: {len(stood)} bare blocked cell(s) have a piece of the model standing on them: no box ({sorted(stood)[:12]})')
    dst = os.path.join(out, '%s_rock.glb' % mid)
    if not cells:
        if os.path.exists(dst):
            os.remove(dst)
        if stood:
            heights['rock_boxes'] = sorted(list(c) for c in stood)
        log(f'{mid}: cave rock: no blocked cell is bare')
        return None
    tris, holder = [], {}
    for s in scenes:
        path = os.path.join(out, os.path.basename(s['path']))
        if s.get('fills') or any(k in os.path.basename(path) for k in ('_walk.', '_wet.', '_water.')):
            continue
        for m_, t, _ in stand_in.glb_faces(path):
            tris.append((m_, t))
            holder.setdefault(m_, path)
    try:
        looks = stand_in.cave_cliff_looks(tris)
    except stand_in.SeviiError as e:
        raise stand_in.SeviiError(f'{mid}: {e}')
    faces = [f for p in sorted(set(holder.values())) for f in stand_in.glb_faces(p)]
    dest = os.path.join(work, 'cave_rock')
    os.makedirs(dest, exist_ok=True)
    picture = stand_in.material_picture(holder[looks['wall']], looks['wall'], os.path.join(dest, '%s_cliff.png' % mid))
    if picture is None:
        raise stand_in.SeviiError(f"{mid}: the cave's cliff {looks['wall']} wears no picture")

    if stone:
        # R15: a plain box on a bare blocked cell is a plain block; the cell takes the cave's own stone where it has one (own_stone)
        path, k, ky = stone
        glb_merge.merge([(path, [(float(x), ground(x, z), float(z), k if ky == 1.0 else (k, k * ky, k)) for x, z in sorted(cells)])], dst)
    else:
        made = stand_in.rock_faces(cells, open_sides, ground, looks['wall_height'], lambda x, z: stand_in.rock_least(ground, x, z))
        stand_in.write_faces(dst, made, dict(wall=picture), dict(wall=stand_in.picture_rate(faces, looks['wall'])), foot=stand_in.foot_of(ground))
    for x, z in cells:
        heights['cover'][z][x] = 1.0
    # a box with no top (a lone one) shows no cover samples: the walls file must still not list its cell (walls_without_no_cube)
    heights['rock_boxes'] = sorted(list(c) for c in set(cells) | stood)
    log(f"{mid}: cave rock: {len(cells)} bare blocked cell(s) ({sum(len(v) for v in open_sides.values())} side(s) showing nothing, "
        f"{len(low)} under half covered) drawn in its own cliff {looks['wall']}, {looks['wall_height']:.2f} high")
    return dict(path='letsgo/%s' % os.path.basename(dst), source="cave rock: the cave's own cliff on the blocked cells its scenes leave bare",
                sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest())


def map_generation(mid):
    """0 for the maps made before V-1, 1 for V-1's, 2 for stretches 4 and 5's, 3 for stretch 8's, 4 for maps batch 1's, 5 for scenery-kanto-rest's
    (which keep batch 1's strict rules: `>= 4`): a map's building stand-ins (candidates) come from its own models
    and from older generations only, so a file made earlier never changes when a later piece is added."""
    return 1 if mid in V1_MAPS else 2 if mid in S45_MAPS else 3 if mid in S8_MAPS else 4 if mid in K1_MAPS else 5 if mid in K2_MAPS else 0


SHIPS = {
    'vermilion': dict(pier=('area09', 't006r0301_00'), sea=('area09', 'sea_00'), sea_edges=['down'], demo=('demo', 'res', 'ev0440_ship', 'bg', 'model'), model='ev0440_bg02_ship.gfbmdl',
                      # S9 (SSANNE-whole-fix): FireRed's berth in this map's cells: the hull's middle on x 21, its north side on z 43.5 (Vermilion's
                      # frame; the dock's own is the same moved by (+9, -29): x 30, z 14.5, the north side on the gangway's last cell (32, 14)),
                      # bow west (yaw 0: the model's bow is its -x end), at Let's Go's own scale: one ship, the one that sails.
                      berth=(21.0, 43.5), leaving_tiles=8.0, object=('ssanne_exterior', 'OBJ_EVENT_GFX_SS_ANNE')),
}


def glb_extent(path):
    """The (min, max) corners, in the glb's own units, of every position a glb holds (the nodes' own places are not applied)."""
    import struct
    data = open(path, 'rb').read()
    n = struct.unpack_from('<I', data, 12)[0]
    j = json.loads(data[20:20 + n])
    lo, hi = [1e30] * 3, [-1e30] * 3
    for mesh in j['meshes']:
        for prim in mesh['primitives']:
            a = j['accessors'][prim['attributes']['POSITION']]
            lo = [min(x, y) for x, y in zip(lo, a['min'])]
            hi = [max(x, y) for x, y in zip(hi, a['max'])]
    return lo, hi


def pier_props(mid, pier, root, log=print):
    """BUG-2601b098, rule P of OVER-WALKED-CELLS-1221 for the harbour's pier file (no cull passes it, so a prop whose middle is on a cell one walks on counts too):
    (shift for gf2glb.convert, the part keys not drawn, the triangle keys cut away) of the pier model's props that stand over a cell FireRed walks, measured on the
    pier's own ground."""
    fm = world()[mid]
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    parts = area_rules.model_parts(pier['m'], root, False, gf2glb.decode_vertices)
    res, grid = terrain.heightmap(pier['m'], root, w, h)
    ground = lambda x, z: terrain.sample(res, grid, x, z)
    behaviours = fm.get('behaviors') or []
    free = {(i % w, i // w) for i, b in enumerate(behaviours) if b in area_rules.DOOR_BEHAVIOURS}
    r = area_rules.over_walked_props(parts, fm, ground, free, middle_cull=False)
    for line in r['notes']:
        log(f'{mid}: pier {line}')
    tx0, tz0 = root[0], root[1]
    shift = {key: (f['dx'] / SCALE, f['dz'] / SCALE, f['kx'], f['kz'], (f['cx'] - tx0) / SCALE, (f['cz'] - tz0) / SCALE) for key, f in r['moved'].items()}
    trim = {area_rules.tri_key(sum(v[0] - tx0 for v in tri) / 3 / SCALE, sum(v[2] - tz0 for v in tri) / 3 / SCALE, max(v[1] for v in tri) / SCALE) for tri in r['cut']}
    return shift, set(r['gone']), trim


def make_ship(mid, rows, models, out, work, wet=None):
    """The ship's scene (`<map>_ship.glb`) and its manifest entry, at the root the map's pier model stands on. R1 (0.18.0): `wet` (SF-9's cells) are
    the cells the map's own water file already draws: the harbour sea leaves them out, so one sea lies over a cell, never two."""
    spec = SHIPS[mid]
    row = rows[0]
    root = (row['root'][0], row['root'][1], SCALE)
    romfs = os.path.dirname(os.path.dirname(os.path.dirname(models.field)))
    folder = os.path.join(romfs, 'bin', *spec['demo'])
    texdir = os.path.join(work, 'tex', 'ship')
    if not os.path.isdir(texdir):
        for f in sorted(os.listdir(folder)):
            if f.endswith('.bntx'):
                bntx.export(open(os.path.join(folder, f), 'rb').read(), texdir)
    tmp = os.path.join(work, 'ship.gfbmdl')
    open(tmp, 'wb').write(open(os.path.join(folder, spec['model']), 'rb').read())
    # The ship's own frame (model units): its extent about its own origin, bow (-x) west.
    free = os.path.join(work, 'ship_free.glb')
    gf2glb.convert(tmp, texdir, free, root=(0.0, 0.0, SCALE), place=((0.0, 0.0, 0.0), 0.0))
    lo, hi = glb_extent(free)
    # S9: the place that puts the hull's middle on the berth's x and its north side on the berth's z, in this map's root.
    at = ((spec['berth'][0] - root[0]) / SCALE - (lo[0] + hi[0]) / 2, 0.0, (spec['berth'][1] - root[1]) / SCALE - lo[2])
    length, depth, top = (hi[0] - lo[0]) * SCALE, (hi[2] - lo[2]) * SCALE, hi[1] * SCALE
    pier = models.get(spec['pier'][0], spec['pier'][1], root)
    pier_dst = os.path.join(out, '%s_pier.glb' % mid)
    # R4 (0.18.0): the pier's own truck (nodes truck_main, truck_glass) is not drawn: the one truck of the dock is FireRed's, on FireRed's
    # own truck cells (55..57, 1..3 of the dock), drawn by the game (truck_draw.rs) where STRENGTH moves it (D-570(1)).
    pier_shift, pier_gone, pier_trim = pier_props(mid, pier, root)      # rule P (OVER-WALKED-CELLS-1221): the pier's props over cells FireRed walks
    gf2glb.convert(pier['tmp'], pier['texdir'], pier_dst, root=root, shift=pier_shift or None, skip_parts=pier_gone or None,
                   drop=lambda n, c, tx=root[0], tz=root[1]: 'truck' in n.lower()
                   or (scenery_kinds.kind(n) in ('prop', 'sign') and area_rules.tri_key(c[0], c[1], c[2]) in pier_trim))
    sea = models.get(spec['sea'][0], spec['sea'][1], root)
    sea_dst = os.path.join(out, '%s_sea.glb' % mid)
    gf2glb.convert(sea['tmp'], sea['texdir'], sea_dst, root=root,
                   drop=(lambda n, c, tx=root[0], tz=root[1]: water_on(c, tx, tz, wet)) if wet else None)
    dst = os.path.join(out, '%s_ship.glb' % mid)
    gf2glb.convert(tmp, texdir, dst, root=root, place=(at, 0.0))
    # The ship of the leaving scene (ss_anne_screen.rs): the same model, its middle on its own origin at the waterline, its bow to the
    # west (the model's bow is its -x end: the yaw above turns it to the south), as long as FireRed's picture of it (8 tiles).
    k = spec['leaving_tiles'] / ((hi[0] - lo[0]) * SCALE)
    leave_dst = os.path.join(out, '%s_ship_leaving.glb' % mid)
    gf2glb.convert(tmp, texdir, leave_dst, root=(0.0, 0.0, SCALE * k), place=((-(lo[0] + hi[0]) / 2, 0.0, -(lo[2] + hi[2]) / 2), 0.0))
    return [dict(path='letsgo/%s' % os.path.basename(pier_dst), source='bin/archive/field/%s/%s.gfpak (the pier)' % spec['pier'], pier=True,
                 sha256=hashlib.sha256(open(pier_dst, 'rb').read()).hexdigest()),
            dict(path='letsgo/%s' % os.path.basename(sea_dst), source='bin/archive/field/%s/%s.gfpak (the harbour sea)' % spec['sea'], sea=True,
                 sha256=hashlib.sha256(open(sea_dst, 'rb').read()).hexdigest())], dict(path='letsgo/%s' % os.path.basename(dst), source='bin/demo/res/ev0440_ship (the S.S. ANNE)', ship=True,
                gone_with=dict(map=spec['object'][0], graphics=spec['object'][1]),
                berth=dict(at=[spec['berth'][0], spec['berth'][1]], length=round(length, 3), depth=round(depth, 3), top=round(top, 3)),
                leaving=dict(path='letsgo/%s' % os.path.basename(leave_dst), sha256=hashlib.sha256(open(leave_dst, 'rb').read()).hexdigest()),
                sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest())


# 0.18.0: FireRed's SSAnne_Exterior is the same harbour as Vermilion's south edge seen from the pier: its three warps from Vermilion's
# (22..24, 34) stand at its (31..33, 5), so one map's cells are the other's moved by (+9, -29). The scenes made for Vermilion (the pier, the
# sea, the ship) are made again at the root moved by that offset, and the ship's leaving picture stays the one Vermilion's scene names
# (ss_anne_screen.LETS_GO_SHIP). The pier's ground is the height map (with its holes): where a cell has no Let's Go ground under it the game
# draws FireRed's own ground, except over water; the sea edges are the dock's three open sides (its north side is Vermilion's streets).
# R2 / R3 (harbour_rules.py): the maps whose walk surfaces are drawn over water that FireRed walks beside (the census's D and A classes).
HARBOUR_MAPS = ('vermilion', 'ssanne_exterior')
# The S.S. Anne's dock stays in this hand set: no field of FireRed's data tells it from a room (map_type INDOOR, tileset vermilion_city), unlike the island harbours (world_fit.is_gangway).
HARBOURS = {'ssanne_exterior': dict(like='vermilion')}      # E2: the dock's place (its shift from the town) is read from its warps (harbour_rules.place_from_warps)


def _sea_level(path, mid):
    # The harbour sea's flat plane (its highest flat VEC3 accessor), scaled. A sea model with no flat plane is said plainly and the
    # dock is made without sea quads (None), never a crash that stops the whole field import.
    with open(path, 'rb') as fh:
        data = fh.read()
    if len(data) < 20:
        return None      # an empty file holds no scene: no sea level to read
    doc = json.loads(data[20:20 + int.from_bytes(data[12:16], 'little')])
    flat = [a['min'][1] for a in doc['accessors'] if a.get('type') == 'VEC3' and a.get('min') and a['min'][1] == a['max'][1]]
    if not flat:
        print('%s: the sea model %s has no flat plane, so no sea is drawn under bare pier cells (left to the game own ground)' % (mid, os.path.basename(path)), flush=True)
        return None
    return max(flat) * SCALE

def harbour_post_parts(wparts):
    """harbour-posts: the parts of ONE of Let's Go's two harbour posts in the dock town's model (town006_00): its lamp's windows (window01_com_lighthouse) and
    the stone round them (obj02_area09) within its 2x2 cells. Both posts are alike; the western one is taken. [] when the model has none."""
    names = lambda p: {m.split('|')[0] for m in p['mats']}
    mid = lambda p, i: (min(v[i] for v in p['verts']) + max(v[i] for v in p['verts'])) / 2
    lamps = [p for p in wparts if 'window01_com_lighthouse' in names(p)]
    if not lamps:
        return []
    west = min(mid(p, 0) for p in lamps)
    mine = [p for p in lamps if mid(p, 0) < west + 2.0]
    cx, cz = (sum(mid(p, i) for p in mine) / len(mine) for i in (0, 2))
    return [p for p in wparts if names(p) <= {'window01_com_lighthouse', 'obj02_area09'}
            and all(abs(v[0] - cx) <= 1.3 and abs(v[2] - cz) <= 1.3 for v in p['verts'])]


def harbour_post_scenes(out, mid, fm, models):
    """harbour-posts (BUG-cc58659f): Let's Go's own post on each base FireRed draws (harbour_rules.harbour_posts), at its own heights: it stands on the bed.
    Let's Go's own stand three rows south and wider apart, over FireRed's open water, so the town's map never drew them."""
    bases = harbour_rules.harbour_posts(fm)
    if not bases:
        return []
    row = next((r for rows_ in plan().values() for r in rows_ if r['model'] == 'town006_00'), None)
    if row is None:
        return []
    rec = models.get(row['area'], row['model'], (row['root'][0], row['root'][1], SCALE))
    parts = harbour_post_parts(rec['wparts'])
    if not parts:
        return []
    xs, zs = ([v[i] for p in parts for v in p['verts']] for i in (0, 2))
    skip = {(q['group'], q['first']) for q in rec['wparts']} - {(p['group'], p['first']) for p in parts}
    froot = (rec['root'][0] - (min(xs) + max(xs)) / 2, rec['root'][1] - (min(zs) + max(zs)) / 2, SCALE)
    raw = os.path.join(out, '%s_post_raw.glb' % mid)
    gf2glb.convert(rec['tmp'], rec['texdir'], raw, root=froot, skip_parts=skip)
    scenes = []
    for n, (x, z) in enumerate(bases):
        dst = os.path.join(out, '%s_post_%d.glb' % (mid, n))
        wrap_glb(raw, dst, (x + 0.5, 0.0, z + 0.5), 0.0, name='harbour_post')
        scenes.append(dict(path='letsgo/%s' % os.path.basename(dst), source="town006_00's own harbour post on FireRed's base at (%d, %d)" % (x, z),
                           sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest()))
    os.remove(raw)
    return scenes


def awning_piece(out):
    """gangway-awning: FireRed's striped awning, made by rule (Let's Go's town has none there): a roof three cells wide and one deep in white and pale blue
    stripes a quarter cell wide, a darker hanging front, and an orange post at each front corner. A person walks under it. Centred, foot at 0, one cell to a metre."""
    import import_letsgo_rooms as rooms

    def stripes(y0, y1, z0, z1, first):
        return [((-1.5 + 0.125 * n, y0, z0), (-1.5 + 0.125 * (n + 1), y1, z1)) for n in range(24) if (n + 1) // 2 % 2 == first]

    def rgb(r, g, b):
        return (r / 255, g / 255, b / 255, 1.0)
    # (the colours are the picture's own, metatiles 0x2d4..0x2d6 and 0x2dc)
    posts = [((x - 0.05, 0.0, 0.5), (x + 0.05, 2.05, 0.6)) for x in (-1.42, 1.42)]
    return rooms._made_parts(out, [("roof_white", rgb(246, 246, 255), stripes(2.05, 2.2, -0.5, 0.5, 0)), ("roof_blue", rgb(205, 222, 238), stripes(2.05, 2.2, -0.5, 0.5, 1)),
                                   ("roof_front_white", rgb(172, 189, 205), stripes(1.8, 2.2, 0.5, 0.56, 0)), ("roof_front_blue", rgb(148, 164, 180), stripes(1.8, 2.2, 0.5, 0.56, 1)),
                                   ("post", rgb(238, 180, 82), posts)], tops_out=True)


def awning_scenes(out, mid, fm, ground_y):
    """gangway-awning: one scene for each awning FireRed draws on `mid` (harbour_rules.awnings), standing at the walking height before it (`ground_y(x, z)`)."""
    scenes = []
    for n, (x, z) in enumerate(harbour_rules.awnings(fm)):
        raw, dst = os.path.join(out, '%s_awning_%d_raw.glb' % (mid, n)), os.path.join(out, '%s_awning_%d.glb' % (mid, n))
        awning_piece(raw)
        wrap_glb(raw, dst, (x + 1.0, float(ground_y(x + 1, z + 1)), float(z)), 0.0, name='awning')
        os.remove(raw)
        scenes.append(dict(path='letsgo/%s' % os.path.basename(dst), source="made by rule: FireRed's striped awning at (%d, %d)" % (x, z),
                           sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest()))
    return scenes


def wrap_glb(src, dst, translation, yaw, name='dock_door'):
    """The glb at `src` with a node over its scene that turns it by `yaw` about the vertical and moves it to `translation` (cells)."""
    import struct
    data = open(src, 'rb').read()
    n = struct.unpack_from('<I', data, 12)[0]
    j = json.loads(data[20:20 + n])
    rest = data[20 + n:]
    j['nodes'].append(dict(name=name, translation=list(translation), rotation=[0.0, math.sin(yaw / 2), 0.0, math.cos(yaw / 2)],
                           children=list(j['scenes'][0]['nodes'])))
    j['scenes'][0]['nodes'] = [len(j['nodes']) - 1]
    body = json.dumps(j, separators=(',', ':')).encode()
    body += b' ' * (-len(body) % 4)
    out = struct.pack('<4sII', b'glTF', 2, 12 + 8 + len(body) + len(rest)) + struct.pack('<I4s', len(body), b'JSON') + body + rest
    glb_stage.put(dst, out)


def dock_door(out, mid, y, hull_north):
    """S3: the dock's made door (import_letsgo_rooms.door_piece, the one of every cabin) on the edge between the gangway's last cell (32, 14) and
    the hull (north side at z `hull_north`), facing north to the gangway, standing at height `y`."""
    import import_letsgo_rooms as rooms
    raw = os.path.join(out, '%s_door_raw.glb' % mid)
    rooms.door_piece(raw, 1.0, 1.0)
    dst = os.path.join(out, '%s_door.glb' % mid)
    wrap_glb(raw, dst, (32.0, float(y), hull_north - 0.01), math.pi)
    os.remove(raw)
    return dict(path='letsgo/%s' % os.path.basename(dst), source='made by rule (import_letsgo_rooms.door_piece): the dock door on the hull at the gangway',
                rides_ship=True, sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest())


def level_dock(fm, m, root, grid, res):
    """G1 for the dock, which the field chain does not build: the walked cells the water rules raise take that level in `grid` from the pier's own model,
    and the water pass only draws over them. Returns [[x, z, level]] for the height file's `wet_raised`."""
    sunk, dry = wet_rules.level_from_models(fm, [dict(rec=dict(m=m), root=root, offset=0.0)], 0.0, grid, res, False)
    return sunk + dry


def make_exterior(mid, models, out):
    import deck
    spec = dict(HARBOURS[mid])
    spec['shift'] = tuple(float(v) for v in harbour_rules.place_from_warps(world()[mid], spec['like']))
    nwarps = sum(1 for wp in world()[mid]['warps'] if wp['map'] == spec['like'])
    print(f"{mid}: place from {nwarps} warps to {spec['like']}: shift ({spec['shift'][0]:g}, {spec['shift'][1]:g})", flush=True)
    base = plan()[spec['like']][0]['root']
    row = dict(root=[base[0] + spec['shift'][0], base[1] + spec['shift'][1]])
    SHIPS[mid] = dict(SHIPS[spec['like']], sea_edges=[], berth=(SHIPS[spec['like']]['berth'][0] + spec['shift'][0], SHIPS[spec['like']]['berth'][1] + spec['shift'][1]))
    extra, ship = make_ship(mid, [row], models, out, models.work)
    leaving = ship.pop('leaving')
    os.remove(os.path.join(out, os.path.basename(leaving['path'])))
    maps = world()
    fm = maps[mid]
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    root = (row['root'][0], row['root'][1], SCALE)
    pier = models.get(SHIPS[mid]['pier'][0], SHIPS[mid]['pier'][1], root)
    res, grid, holes = terrain.heightmap(pier['m'], root, w, h, holes=True)
    heights_orig_holes = [list(r) for r in holes]
    # The sea's surface (the harbour sea's flat plane), so the game draws sea, not a hole, on a water cell the pier's ground leaves bare.
    sea_y = _sea_level(os.path.join(out, '%s_sea.glb' % mid), mid)
    heights = dict(res=res, width=w, height=h, grid=grid, water=sea_y, trees=[], ponds=[], ramps=[], cover=[[1.0] * w for _ in range(h)],
                   holes=[''.join('1' if v else '0' for v in r) for r in holes])
    # The walkway rule: where this map's own model (the pier) leaves a dry cell without ground and the neighbour's model (here the town the
    # harbour is the south edge of, at the same offset as the pier) covers it, the neighbour's model is drawn there, before any kit fall-back:
    # its ground goes into the height map and its triangles over those cells into a scene of their own.
    town_row = plan()[spec['like']][0]
    town = models.get(town_row['area'], town_row['model'], root)
    t_res, t_grid, t_holes = terrain.heightmap(town['m'], root, w, h, holes=True)
    assert t_res == res, (t_res, res)
    tiles = fm['tiles']

    def dry_cell(x, z):
        return 0 <= x < w and 0 <= z < h and tiles[z][x] != 'W'

    def sample_of(x, z):
        return int((z + 0.5) * res), int((x + 0.5) * res)

    taken = 0
    for j in range(len(grid)):
        for i2 in range(len(grid[0])):
            cx, cz = int(math.floor((i2 + 0.5) / res - 0.5 + 0.5)), int(math.floor((j + 0.5) / res - 0.5 + 0.5))
            if holes[j][i2] and not t_holes[j][i2] and dry_cell(cx, cz):
                grid[j][i2] = t_grid[j][i2]      # the walking height; the sample stays a hole (the game draws no kit ground on a neighbour's cells, and sea where the model has no piece)
                taken += 1
    heights['grid'] = grid
    deck.set_levels(world()[mid], res, grid)      # design 3b: the dock's deck too
    heights['wet_raised'] = level_dock(dict(fm, id=mid), pier['m'], root, grid, res)
    heights['holes'] = [''.join('1' if v else '0' for v in r) for r in holes]
    s = SCALE

    drawn_cells = set()
    # E1 (LOOK-ssanne-exterior.md): the town is the dock's backdrop on the side its warps lead to; E3: nothing of the town that stands (a fence, a
    # lamp) stays on a cell one walks.
    side = harbour_rules.town_side(fm, spec['like'])
    backdrop = harbour_rules.town_backdrop(fm, side)
    walking = harbour_rules.walk_cells(fm)
    census = dict(kept=0, off_walk=0, rocks=0)
    # E5 (BUG-f1e51c63): R1's one sea drops the town's water, but not the town's sea rocks (water by their name): the harbour sea's foam rings round
    # them stay, so the rocks stand in the dock's sea where Let's Go stands them, as in the town's own map; a rock piece over the pier goes whole.
    sea_names = harbour_rules.material_names(os.path.join(out, '%s_sea.glb' % mid))
    rocks = harbour_rules.sea_rocks(town['wparts'], sea_names, sea_y)
    dry = harbour_rules.dry_cells(fm)
    rocks_off = harbour_rules.pieces_on(town['wparts'], rocks, dry)
    def town_drop(name, c):
        if scenery_kinds.kind(name) == 'water':
            if harbour_rules.drops_town_water(name, area_rules.cell_of(c[0] * s + root[0], c[1] * s + root[1]), rocks, dry):
                return True
            census['rocks'] += 1
            return False
        if deck.deck_piece(name):
            return False      # the deck step (rule c) reads Let's Go's pieces whole and alone decides what of them stays
        # Q1 (BUG-85342e11): a tree, hedge or boulder goes or stays whole, by its foot (gf2glb.tri_info's last): judged by each triangle's
        # middle, a trunk on a cell one walks went and its crown stayed (ssanne_exterior_town.glb: a crown no drawn trunk holds). A triangle
        # of one it keeps marks the cells it covers as any triangle the town draws does.
        if c[4] is not None:
            fx, fz = area_rules.cell_of(c[4][0] * s + root[0], c[4][1] * s + root[1])
            # SF-5: a tree whose middle stands on a cell one walks on is taken away; its foot can stand on the edge of the cell beside it.
            if harbour_rules.stands_on_walk(name, (fx, fz), walking) or harbour_rules.stands_on_walk(
                    name, area_rules.cell_of(c[4][2] * s + root[0], c[4][3] * s + root[1]), walking):
                census['off_walk'] += 1
                return True
            if backdrop(fx, fz):
                census['kept'] += 1
            elif not dry_cell(fx, fz) or not heights_holes_at(*sample_of(fx, fz)):
                return True
            mx, mz = area_rules.cell_of(c[0] * s + root[0], c[1] * s + root[1])
            if backdrop(mx, mz):
                drawn_cells.add((mx, mz))
            else:
                drawn_cells.update(cell for cell in (area_rules.cell_of(px * s + root[0], pz * s + root[1]) for px, pz in
                                                     [(c[0], c[1])] + [(k[0] + (c[0] - k[0]) * 0.1, k[1] + (c[1] - k[1]) * 0.1) for k in c[3]])
                                   if dry_cell(*cell))
            return False
        mx, mz = area_rules.cell_of(c[0] * s + root[0], c[1] * s + root[1])
        if harbour_rules.stands_on_walk(name, (mx, mz), walking):
            census['off_walk'] += 1
            return True
        if backdrop(mx, mz):
            census['kept'] += 1
            drawn_cells.add((mx, mz))
            return False
        # A triangle stays only if its middle and its three corners (pulled a tenth in) lie over dry cells the pier leaves bare: its
        # edge then ends on the cell's edge, never in a long wedge over the water.
        points = [(c[0], c[1])] + [(k[0] + (c[0] - k[0]) * 0.1, k[1] + (c[1] - k[1]) * 0.1) for k in c[3]]
        for n, (px, pz) in enumerate(points):
            cx, cz = area_rules.cell_of(px * s + root[0], pz * s + root[1])
            # Every point lies over a dry cell; its middle also over a cell the pier leaves bare, so a triangle across the pier's edge is kept
            # (dropping it left a black cell where neither the town's piece nor the pier's reached).
            if not dry_cell(cx, cz) or (n == 0 and not heights_holes_at(*sample_of(cx, cz))):
                return True
        for px, pz in points:
            drawn_cells.add(area_rules.cell_of(px * s + root[0], pz * s + root[1]))
        return False

    pier_holes = [[bool(v) for v in r] for r in heights_orig_holes]

    def heights_holes_at(j, i2):
        return pier_holes[j][i2] if 0 <= j < len(pier_holes) and 0 <= i2 < len(pier_holes[0]) else False
    town_dst = os.path.join(out, '%s_town.glb' % mid)
    gf2glb.convert(town['tmp'], town['texdir'], town_dst, root=root, drop=town_drop, skip_parts=rocks_off or None)
    extra.append(dict(path='letsgo/%s' % os.path.basename(town_dst), source='bin/archive/field/%s/%s.gfpak (the town the harbour is the south edge of, only where the pier has no ground)' % (town_row['area'], town_row['model']),
                      sha256=hashlib.sha256(open(town_dst, 'rb').read()).hexdigest()))
    # E6 (BUG-f1e51c63): the harbour sea's foam rings are drawn only round what the dock draws in the water (its rocks, its posts, the quay): the
    # rings round Vermilion's jetty posts, which the dock leaves out, are left out with them. The sea is made again without them.
    sea_rec = models.get(SHIPS[mid]['sea'][0], SHIPS[mid]['sea'][1], root)
    sea_dst = os.path.join(out, '%s_sea.glb' % mid)
    lone = harbour_rules.lone_foam(sea_rec['wparts'], harbour_rules.in_the_water([os.path.join(out, '%s_pier.glb' % mid), town_dst], sea_y, sea_names), sea_y)
    if lone:
        gf2glb.convert(sea_rec['tmp'], sea_rec['texdir'], sea_dst, root=root, skip_parts=lone)
        for e in extra:
            if e['path'].endswith('/%s_sea.glb' % mid):
                e['sha256'] = hashlib.sha256(open(sea_dst, 'rb').read()).hexdigest()
    print(f'{mid}: foam rings of the sea round nothing the dock draws, left out: {len(lone)}', flush=True)
    # BUG-bb4a0f42: the donor's sea is a rectangle: it ends in a straight edge with the sky beyond. The sea goes on past it on the dock's open sides.
    far_dst = os.path.join(out, wet_rules.SEA_APRON_FILE % mid)
    # BUG-2bb4ca64: the donor's sheet has rectangular holes where Let's Go drew its own things on the water (the ship's berth, a pier of Vermilion's): every water
    # cell of the dock the sheet has no triangle on gets a quad of the sheet's own kind, so no bed shows through the sea (also where the ship has sailed).
    water_cells = [(x, z) for z in range(h) for x in range(w) if fm['tiles'][z][x] == 'W']
    sea_gaps = wet_rules.sea_holes(sea_dst, water_cells)
    print(f'{mid}: water cells the donor sea sheet has no triangle on, laid with sheet: {len(sea_gaps)}', flush=True)
    # sea-past-the-edge: where the border is water the game lays the sea past every edge, so only the holes are laid here
    far = wet_rules.write_sea_apron(far_dst, sea_dst, [] if area_rules.border_is_water(fm, world()) else ['down', 'left', 'right', 'up'], fill=sea_gaps, strips=wet_rules.sea_strips(sea_dst, water_cells))
    if far:
        extra.append(dict(path='letsgo/%s' % os.path.basename(far_dst), source="the harbour sea carried on past the donor's rectangle on the dock's four open sides, and over the water cells the donor's sheet has holes on (BUG-bb4a0f42, BUG-2bb4ca64)",
                          sha256=hashlib.sha256(open(far_dst, 'rb').read()).hexdigest(), **far))
    print(f'{mid}: the sea carried on past the donor rectangle: {bool(far)}', flush=True)
    # R2: the walkway from the pier's own pieces: every walkable cell with no ground or with water over it takes the nearest walk surface's picture.
    # E4 (BUG-f1e51c63): every dry cell of the dock is pier (FireRed draws its edges and the gangway's top rows as pier, never grass): it takes the
    # walk surface too, and land under the sea's level is the sea's bed, not ground (the game drew its own grass on those cells, squares on the sea).
    files = [os.path.join(out, '%s_pier.glb' % mid), town_dst, os.path.join(out, '%s_sea.glb' % mid)]
    decks = set()       # bank-loose-parts: as for the field maps' walk surface
    walk_covered = {}      # BUG-ff9383fb
    quads, grass, rates = harbour_rules.plan_walk(fm, files, grid, holes, res, dry=True, bed=sea_y, decks=decks, covered=walk_covered)
    walk_dst = os.path.join(out, '%s_walk.glb' % mid)
    winfo = harbour_rules.write_walk(walk_dst, quads, rates, files, grid, res, tiles=fm["tiles"], closed=harbour_rules.WALK_CLOSED, decks=decks, covered=walk_covered)
    if winfo:
        extra.append(dict(path='letsgo/%s' % os.path.basename(walk_dst), source="the pier's own walk surface, on the dock's dry cells with no ground or with water over it (R2, E4)",
                          sha256=hashlib.sha256(open(walk_dst, 'rb').read()).hexdigest(), **winfo))
        for (cx, cz), _ in quads:
            for dj in range(res):
                for di in range(res):
                    holes[cz * res + dj][cx * res + di] = False
        heights['holes'] = [''.join('1' if v else '0' for v in r) for r in holes]
    print('%s: R2 ground quads on %d dry cell(s); %d left to the kit grass' % (mid, len(quads), len(grass)), flush=True)
    bare = harbour_rules.undecked(sorted(harbour_rules.walk_cells(fm)), harbour_rules.upward_faces([p for p in files if os.path.exists(p) and not p.endswith('_sea.glb')]))
    print(f"{mid}: walkable dock cells with no deck triangle under them (must be 0): {len(bare)} {bare[:12]}", flush=True)
    # S3 (SSANNE-whole-fix): the dock is a scene, so its way through is made here: the same made cabin door the ship's rooms have, on the hull's north
    # face at the gangway's last cell (32, 14), facing the gangway, standing at the pier's walking height there. It is a scene of its own that is gone
    # with the ship and sails with her (`rides_ship`).
    door = dock_door(out, mid, grid[sample_of(32, 14)[0]][sample_of(32, 14)[1]], SHIPS[mid]['berth'][1])
    if door:
        door['gone_with'] = dict(map=SHIPS[mid]['object'][0], graphics=SHIPS[mid]['object'][1])
        extra.append(door)
    extra.extend(awning_scenes(out, mid, fm, lambda x, z: grid[sample_of(x, z)[0]][sample_of(x, z)[1]]))
    print(f"{mid}: town kept {dict(up='north', down='south', left='west', right='east')[side]} of the walk {census['kept']} triangle(s); town things taken off the walk {census['off_walk']}; sea rock triangles kept {census['rocks']}, rock pieces over the pier left out {len(rocks_off)}; sea edges 4", flush=True)
    # Every cell the neighbour's model draws: the game draws no kit ground on them (what lies between the model's pieces there is the harbour's sea).
    heights['neighbour'] = sorted([list(cell) for cell in drawn_cells])
    json.dump(heights, open(os.path.join(out, mid + '_height.json'), 'w'))
    entry = dict(scenes=extra + [ship], overlay=False, heights='letsgo/%s_height.json' % mid, sea_edges=['down', 'left', 'right', 'up'],
                 fit=dict(buildings=[]), models=[dict(model=r['model'], area=r['area'], root=row['root'], band=None, how='the harbour of ' + spec['like'] + ' moved by the two maps warps') for r in plan()[spec['like']][:1]])
    return harbour_one_sea(out, entry, fm, maps, mid)


def harbour_one_sea(out, entry, fm, maps, mid, log=print):
    """one-sea (BUG-18d92d0a): a harbour is under the game's one sheet as every sea map is, after every step that reads its sea file is done (the
    donor's sea ended in a straight edge past the dock, and its waves lay as frames beside the sheet). Returns the entry."""
    one_sea_files.apply(out, entry, fm, maps, log=log, mid=mid)
    return entry


def sevii_made(maps):
    """The maps the Sevii rules make (SV-A's caves, the rowless cave floors, then SV-B's islands), in the order a run makes them."""
    return sevii_maps(maps) + rowless_caves(maps) + sevii_islands(maps)


def rowless_caves(maps):
    """D-1136 (BUG-273812b1): the cave floors of NO_LETSGO_ROW that `maps` holds and the table has no row for. Let's Go redrew them (D-899), so they
    stay on FireRed's layout and are made by make_sevii's rule (SV-3, SV-4) from the model of their cave's sibling floor (stand_in.DONORS_BY_MAP),
    not drawn as the kit's plain blocks."""
    rows = plan()
    return sorted(mid for mid in NO_LETSGO_ROW if mid in maps and mid not in rows)


def made_here(order, want):
    """The maps a run of `want` (None or empty: all) makes, the harbours with them: the maps whose walls file that run writes. The
    harbours were left out, so a whole import in several parts never wrote the dock's walls file and one in a single process did."""
    return [k for k in list(order) + list(HARBOURS) if not want or k in want]


class FieldCount:
    """setup-map-count: Setup's window counts the lines "field: <map> (n of N)" a run prints (field_parts.FIELD_LINE), one for each map the run makes. The
    main loop printed its own and the three loops after it (the Sevii maps made by rule, the islands, the harbours) printed none, so a whole run's count
    stood at 58 of 156 while 98 maps were made. Every map of every loop now comes through `each`, which prints exactly one line, before the map is made."""

    def __init__(self, total, done=0, say=None):
        self.total, self.done, self.counted = total, done, set()
        self.say = say or (lambda line: print(line, flush=True))

    def each(self, mids):
        for mid in mids:
            if mid in self.counted:
                continue      # no map is counted twice
            self.counted.add(mid)
            self.done += 1
            self.say(f'field: {mid} ({self.done} of {self.total})')
            yield mid


def field_made(order, want, caves, isles, harbours):
    """The maps one process makes, in its four loops' order (main table, Sevii caves with the rowless floors, Sevii islands, harbours), `want` (None or empty: all) cut."""
    pick = lambda ms: [m for m in ms if not want or m in want]      # noqa: E731
    seen, out = set(), []
    for m in pick(order) + pick(caves) + pick(isles) + pick(harbours):
        if m not in seen:
            seen.add(m)
            out.append(m)
    return out


def sevii_maps(maps):
    """SV-1, SV-7, SV-9: the maps make_sevii makes: the Sevii caves (stand_in.is_sevii, no sky) with no row of the table. A map
    with a row is never among them, so every file of those maps is made as before (SV-9)."""
    rows = plan()
    return sorted(mid for mid, fm in maps.items() if stand_in.is_sevii(fm) and not stand_in.has_sky(fm) and mid not in rows)


def sevii_islands(maps):
    """SV-B: the Sevii maps under the open sky (SV-7) on the islands' own tilesets (stand_in.ISLAND_TILESETS) with no row of the table,
    in the design's order: islands One to Three, then Four and Five, then Six and Seven (a forest's tileset is SV-C's)."""
    rows = plan()
    return sorted((mid for mid, fm in maps.items() if stand_in.is_sevii(fm) and stand_in.secondary(fm) in stand_in.ISLAND_TILESETS and mid not in rows),
                  key=lambda mid: (stand_in.ISLAND_TILESETS.index(stand_in.secondary(maps[mid])), mid))


def cave_floor_scene(out, mid, fm, p, md_list, work, walls=()):
    """D-1352: a model cave's floor file, laid by the plan in the model's own floor and cliff pictures; returns its scene."""
    md = md_list[0]
    tmp = os.path.join(work, 'cave_floor')
    os.makedirs(tmp, exist_ok=True)
    whole = os.path.join(tmp, '%s_model.glb' % mid)
    gf2glb.convert(md['rec']['tmp'], md['rec']['texdir'], whole, root=md['root'])
    _, _, path = cave_plan.lay(out, mid, fm, p, cave_plan.model_looks(whole, fm, tmp, mid), rock=cave_plan.rock_over(stand_in.glb_faces(whole), p), walls=walls)
    return dict(path='letsgo/%s' % os.path.basename(path), source="the cave's floor planned from FireRed's cells (D-1352), in the pictures of bin/archive/field/%s/%s.gfpak" % (md['area'], md['row']['model']),
                sha256=hashlib.sha256(open(path, 'rb').read()).hexdigest())


def sevii_cave_ground(fm):
    """D-1352: a made cave's ground, the plan's (cave_plan.py): one height a level from FireRed's cells, a flight's climb, a ledge's step; a sample nobody walks
    takes the nearest walked one's, for the walls and pond beds. Returns (res, grid). A cave of two layouts is planned once, from the one with the most walked cells."""
    main, p = sevii_cave_plan(fm)
    falls = cave_plan.falls(main)      # BUG-323b9b2b: the water above a fall lies higher
    grid = cave_plan.filled(cave_plan.grid_of(main, cave_plan.raised(p, falls)))
    return cave_plan.RES, cave_plan.fall_heights(main, grid, falls)


def sevii_cave_plan(fm):
    """(the layout of made cave `fm` with the most walked cells, its plan): what its height and every layout's floor are made from."""
    main = max((lfm for _, lfm in stand_in.layouts(fm)), key=lambda m: sum(ch != 'X' for row in m['tiles'] for ch in row))
    return main, cave_plan.plan(main, up=cave_plan.up_ladders(main))


def stand_big_trees(mid, fm, heights, entries_out, things_by_model, rows_by_model, models, out, ground, soft, log):
    """import_map's step for FireRed's big trees (safari-hill-lumps-133): their cells take no fill of their own, one big tree stands for each (a tree the model
    draws itself there, so that no fill was asked, is left to it)."""
    cells = area_rules.big_tree_cells(fm)
    if not cells:
        return
    had = {tuple(f['cell']) for f in heights['fill']}
    places = [(a, b) for a, b in area_rules.big_trees(fm) if a in had or b in had]

    def piece(model, thing):
        row = rows_by_model[model]
        rec = models.get(row['area'], row['model'], (row['root'][0], row['root'][1], SCALE))
        tmp = os.path.join(models.work, 'bigtree_%s.glb' % mid)
        keep = {tuple(q['key']) for q in thing['parts']}
        low = min(v[1] for q in thing['parts'] for _, tri in q['tris'] for v in tri)
        froot = (rec['root'][0] - thing['centre'][0], rec['root'][1] - thing['centre'][1], SCALE)
        gf2glb.convert(rec['tmp'], rec['texdir'], tmp, root=froot, skip_parts={(p['group'], p['first']) for p in rec['wparts']} - keep,
                       lift=lambda x, z, low=low: -low / SCALE, stand=lambda x, z: 0.0, soft=soft, authored=lambda x, z, low=low: low / SCALE, kept_only=True)
        return tmp

    trees = [s for s in area_rules.sources(things_by_model, 'tree') if s[0] in rows_by_model]
    scene = big_tree_scene(out, mid, fm, trees, places, ground, models.work, piece)
    if scene:
        entries_out.append(scene)
        heights['fill'] = [f for f in heights['fill'] if tuple(f['cell']) not in cells]
        for x, z in cells:
            heights['cover'][z][x] = 1.0
        log(mid, "FireRed's big trees, one stood for each:", len(places))


def stand_cave_stones(mid, fm, heights, entries_out, floor_plan, made_walls, floor_y, out, work, log):
    """import_map's step for a planned cave's stones: FireRed's boulders and rubble, and a rock that stands alone (no made wall), each the cave's own. Returns
    their cells (no fill stands on them)."""
    if not floor_plan:
        return set()
    lone = {tuple(f['cell']) for f in heights['fill'] if f['kind'] == 'rock' and floor_plan['kind'].get(tuple(f['cell'])) == 'rock'} - made_walls
    stones, scene = cave_stones_scene(out, mid, fm, floor_y, work, lone)
    if scene:
        entries_out.append(scene)
        for x, z in stones:
            heights['cover'][z][x] = 1.0
        log(mid, 'boulders and rubble FireRed draws, each stood on its cell:', len(stones))
    return stones


def big_tree_scene(out, mid, fm, trees, places, ground, work, piece):
    """safari-hill-lumps-133: one big tree for each FireRed draws (area_rules.big_trees), its trunk on its cell, BIG_TREE_WIDE cells wide and at least
    BIG_TREE_TALL high; crown triangles lower than BIG_TREE_CLEAR over a cell one walks on are cut, from a copy of the tree for that place. `trees`: the
    (model, thing) a fill may plant; `piece(model, thing)`: the thing's own file. Returns the scene or None."""
    import released_trees
    if not places or not trees:
        return None
    model, thing = max(trees, key=lambda s: (area_rules._thing_high(s[1], 1.0), s[0]))
    side = max(max(p['bbox'][1] - p['bbox'][0], p['bbox'][3] - p['bbox'][2]) for p in thing['parts'])
    k = round(area_rules.BIG_TREE_WIDE / side, 3)
    ky = max(1.0, round(area_rules.BIG_TREE_TALL / (area_rules._thing_high(thing, 1.0) * k), 3))
    whole = piece(model, thing)
    with open(whole, 'rb') as f:
        data = f.read()
    matrix = world_fit.mesh_matrix(data)
    files = {data: (whole, [])}
    for _, (x, z) in places:
        at = (float(x), round(ground(x, z), 3), float(z))
        scale = (k, round(k * ky, 3), k)

        def doomed(tri, at=at, scale=scale):
            placed = [tuple(at[n] + scale[n] * (sum(matrix[n][m] * v[m] for m in range(3)) + matrix[n][3]) for n in range(3)) for v in tri]
            return area_rules.crown_over_walked(fm, ground, placed)

        cut = released_trees.cut_triangles(data, doomed)
        if cut not in files:
            path = os.path.join(work, 'bigtree_%s_%d.glb' % (mid, len(files)))
            glb_stage.put(path, cut)
            files[cut] = (path, [])
        files[cut][1].append(at + (scale,))
    path = os.path.join(out, '%s_bigtrees.glb' % mid)
    glb_merge.merge([(p, points) for p, points in files.values() if points], path)
    with open(path, 'rb') as f:
        sha = hashlib.sha256(f.read()).hexdigest()
    return dict(path='letsgo/%s' % os.path.basename(path), source="FireRed's big Safari trees, one for each (safari-hill-lumps-133), from %s" % model, sha256=sha)


def cave_stone_piece(work, size, cell, fm):
    """The file of one rock FireRed draws on a cave cell (sevii-cave-things), in the cell's own colour."""
    import import_letsgo_rooms as rooms
    import tile_colour
    if size == 'plate':       # cave-floor-marks: a braille plate, the same everywhere
        dst = os.path.join(work, 'cave_plate.glb')
        if not os.path.exists(dst):
            cave_marks.plate_piece(dst)
        return dst
    colour = tile_colour.cell_rgb(rooms.PROTO, fm, cell)
    dst = os.path.join(work, 'cave_%s_%s.glb' % (size, fm['cells'][cell[1] * len(fm['tiles'][0]) + cell[0]] & 0x3ff))
    if not os.path.exists(dst):
        rooms.cave_rock_piece(dst, size, tuple(colour) + (1.0,) if colour and len(colour) == 3 else colour)
    return dst


def cave_stones_scene(out, mid, fm, height, work, lone=()):
    """A model cave keeps every boulder and rubble FireRed draws (R15; the plan lays floor under each and cuts the model's rock there): a rock of its size on its cell, as
    a made cave has. `lone` (cave-stones-grass-tops): the rock cells that stand alone in open floor, no made wall: each takes the cave's own boulder, never a fill from
    outdoors (a tan cap with a grass top). Returns (the cells, the scene or None)."""
    placed, cells = {}, set()
    for z, row in enumerate(fm['tiles']):
        for x in range(len(row)):
            size = stand_in.rock_thing(fm, x, z) or ('boulder' if (x, z) in lone else None)
            if size:
                cells.add((x, z))
                placed.setdefault(cave_stone_piece(work, size, (x, z), fm), []).append((float(x), round(height(x, z), 3), float(z)))
    if not placed:
        return cells, None
    path = os.path.join(out, '%s_stones.glb' % mid)
    glb_merge.merge(sorted(placed.items()), path)
    return cells, dict(path='letsgo/%s' % os.path.basename(path), source="the boulders and rubble FireRed draws in the cave (sevii-cave-things)",
                       sha256=hashlib.sha256(open(path, 'rb').read()).hexdigest())


def mountain_ground(fm, cells, ground):
    """The ground the made mountain stands on: round a mountain cell the ground of the nearest cell beside the mountain, so its top is at the wall's height over the
    ground one walks on, not over the model's own rise under the cell; `ground` elsewhere."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    steps = ((1, 0), (-1, 0), (0, 1), (0, -1))
    base, ring = {}, {}
    for x, z in cells:
        got = [ground(x + a, z + b) for a, b in steps if (x + a, z + b) not in cells and 0 <= x + a < w and 0 <= z + b < h]
        if got:
            ring[(x, z)] = min(got)
    while ring:
        base.update(ring)
        nxt = {}
        for (x, z), v in ring.items():
            for a, b in steps:
                c = (x + a, z + b)
                if c in cells and c not in base:
                    nxt[c] = min(v, nxt.get(c, v))
        ring = nxt

    def at(x, z):
        near = [base[c] for c in {(math.floor(x + a), math.floor(z + b)) for a in (0.49, 0.51) for b in (0.49, 0.51)} if c in base]
        return min(near) if near else ground(x, z)
    return at


def stands_at(tris, cells, level):
    """The cells of `cells` over which `tris` lie at `level(x, z)` or higher: five of nine points of the cell."""
    points = {(x, z): [] for x, z in cells}
    for t in tris:
        xs, zs = [v[0] for v in t], [v[2] for v in t]
        d = (zs[1] - zs[2]) * (xs[0] - xs[2]) + (xs[2] - xs[1]) * (zs[0] - zs[2])
        if abs(d) < 1e-9:
            continue
        for x in range(math.floor(min(xs)), math.ceil(max(xs)) + 1):
            for z in range(math.floor(min(zs)), math.ceil(max(zs)) + 1):
                if (x, z) not in points:
                    continue
                for i, (px, pz) in enumerate((x + a, z + b) for a in (-0.3, 0.0, 0.3) for b in (-0.3, 0.0, 0.3)):
                    u = ((zs[1] - zs[2]) * (px - xs[2]) + (xs[2] - xs[1]) * (pz - zs[2])) / d
                    v = ((zs[2] - zs[0]) * (px - xs[2]) + (xs[0] - xs[2]) * (pz - zs[2])) / d
                    if u >= -1e-6 and v >= -1e-6 and u + v <= 1 + 1e-6 and u * t[0][1] + v * t[1][1] + (1 - u - v) * t[2][1] >= level(x, z):
                        points[(x, z)].append(i)
    return {c for c, got in points.items() if len(set(got)) >= 5}


def mountain_step(out, mid, fm, heights, ground, tris, md_list, work, maps, log, gates=(), trees=()):
    """cliffs-as-boulders (BUG-74d4b493): FireRed's mountain (area_rules.mountain_cells) takes no boulder a cell. A cell over which the model (`tris`) already stands at the
    wall's height is covered; the rest are one mass in the cliff pieces and cliff-top picture of the map's own model (`md`), its top closed at the wall's height. The
    cells' fills are dropped from `heights`, their cover is full. Returns the manifest entry of the made mass, or None (nothing made: with no cliff in the model the stones stay)."""
    cells = area_rules.mountain_cells(fm)
    if not cells or not md_list:      # a Sevii island has no model of its own (md_list empty): it keeps its own made cliff (sevii_ground)
        return None
    md = md_list[0]
    area, name = md['area'], md['row']['model']
    own = os.path.join(work, 'cliffs_%s_%s.glb' % (area, name))
    if not os.path.exists(own):
        gf2glb.convert(md['rec']['tmp'], md['rec']['texdir'], own, root=(0.0, 0.0, SCALE))
    faces = stand_in.glb_faces(own)
    try:
        looks = stand_in.donor_looks([(m_, t) for m_, t, _ in faces], cliffs=True)
    except stand_in.SeviiError as e:
        log(f'{mid}: the mountain keeps its stones: {e}')
        return None
    looks.update(stand_in.terrace_looks([(m_, t) for m_, t, _ in faces], looks))
    at = mountain_ground(fm, cells, ground)
    model = stands_at(tris, cells, lambda x, z: at(x, z) + looks['wall_height'] - 0.15)
    # no mass over a cave gate or a building (`gates` and heights['buildings']: (x0, x1, z0, z1, top)), nor over a cell the model's own trees cover
    boxes = list(gates) + list(heights.get('buildings', []))
    kept = {(x, z) for x, z in cells for x0, x1, z0, z1, *_ in boxes
            if min(x1, x + 0.5) - max(x0, x - 0.5) > world_fit.MOUTH_REACH and min(z1, z + 0.5) - max(z0, z - 0.5) > world_fit.MOUTH_REACH}
    kept |= {tuple(c) for c in heights.get('gate_cells', [])}      # stones-before-door: what a placed gate covers is the gate's
    treed = stands_at(trees, cells - model, lambda x, z: at(x, z) + 1.0)      # (grass cards are lower)
    make = cells - model - kept - treed
    heights['fill'] = [f for f in heights['fill'] if tuple(f['cell']) not in cells]
    for x, z in cells:
        heights['cover'][z][x] = 1.0
    heights['mountain'] = [list(c) for c in sorted(cells)]
    log(f"{mid}: FireRed's mountain: {len(cells)} cell(s) take no single stone: {len(model)} under the model's own cliff, {len(kept)} a gate or building's, {len(treed)} under its trees, {len(make)} under one made mass")
    if not make:
        return None
    made_, meshes_ = sevii_wall_faces(mid, fm, at, looks, lambda x, z: (x, z) in make, own, log, maps, floors=False)
    faces_out, pictures, rates = {}, {}, {}
    mesh_pictures = sevii_wall_pictures(made_, meshes_, looks, own, faces, work, 'cliffs_%s_%s' % (area, name), faces_out, pictures, rates)
    dst = os.path.join(out, '%s_cliffs.glb' % mid)
    stand_in.write_faces(dst, faces_out, pictures, rates, meshes_, mesh_pictures, foot=stand_in.foot_of(at))
    return dict(path='letsgo/%s' % os.path.basename(dst), source='made by rule (cliffs-as-boulders) from bin/archive/field/%s/%s.gfpak' % (area, name),
                sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest())


def thing_piece(rec, thing, yaw, dst):
    """One thing of a model on its own in `dst`: its middle at the origin, its foot at height 0, turned by `yaw`."""
    if not os.path.exists(dst):
        keys = {(p['group'], p['first']) for p in rec['wparts']}
        low = min(p['low'] for p in thing['parts'])
        gf2glb.convert(rec['tmp'], rec['texdir'], dst, root=stand_in.turned_root(thing, yaw) + (SCALE,),
                       skip_parts=keys - {p['key'] for p in thing['parts']}, lift=lambda x, z, low=low: -low / SCALE,
                       place=((0.0, 0.0, 0.0), yaw), soft=scenery_kinds.is_soft_card, leave_out=gf2glb.is_edge_card)
    return dst


def cave_way_scene(out, mid, rec, parts, ways, height, work, log):
    """cave-own-mouth (BUG-02976d80): a model cave's ways out wear the cave model's own lit light card (`parts`: its aparts), on the warp cell across
    the way one goes, as SV-6 lays a made cave's. No building of another model stands in a cave. Returns the manifest entry, or None."""
    card = stand_in.usual_thing([dict(kind='light', parts=[p], centre=p['centre'], bbox=p['bbox']) for p in parts
                                 if any(scenery_kinds.is_soft_card(n) for n, _ in p['tris'])])
    if card is None:
        log(f'{mid}: ways out {[list(e["warp"]) for e in ways]}: the model has no light card; they stand open and unlit')
        return None
    placed = {}
    for e in ways:
        x, z = e['warp']
        yaw = stand_in.yaw_across(card, (e['at'][0] - x, e['at'][1] - z))
        dst = thing_piece(rec, card, yaw, os.path.join(work, '%s_way_%d.glb' % (mid, round(math.degrees(yaw)))))
        placed.setdefault(dst, []).append((float(x), round(height(x, z), 3), float(z)))
    path = os.path.join(out, '%s_ways.glb' % mid)
    glb_merge.merge(sorted(placed.items()), path)
    return dict(path='letsgo/%s' % os.path.basename(path), source='made by rule (cave-own-mouth) from the cave\'s own light card',
                sha256=hashlib.sha256(open(path, 'rb').read()).hexdigest())


def sevii_fall_sheet(out, mid, models, area, falls, work):
    """BUG-323b9b2b: the sheets of a made cave's falls (wet_rules.write_fall, as a model cave's), in the water picture of the donor's area, else of Pallet's
    (area02). Returns the manifest scene."""
    for where in (area, 'area02'):
        for name in water_files(models.field, where):
            src = os.path.join(work, 'water_%s_%s.glb' % (where, name))
            if not os.path.exists(src):
                rec = models.get(where, name, (0.0, 0.0, SCALE))
                gf2glb.convert(rec['tmp'], rec['texdir'], src, root=(0.0, 0.0, SCALE))
            material = next((m['name'] for m in glb_merge.read(src)[0].get('materials', [])
                             if scenery_kinds.is_water(m.get('name', '').split('|')[0]) and not m.get('name', '').startswith('wave')), None)      # the sheet; the foam is the wave
            if material:
                dst = os.path.join(out, wet_rules.FALL_FILE % mid)
                info = wet_rules.write_fall(dst, falls, {material: ((0.25, 0.0, 0.0, 0.25), src)}, material)
                return dict(path='letsgo/%s' % os.path.basename(dst), source="the made cave's waterfall (BUG-323b9b2b) in the water of bin/archive/field/%s/%s.gfpak" % (where, name),
                            sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info)
    raise stand_in.SeviiError(f'{mid}: a waterfall, and no water picture in {area} or area02 (BUG-323b9b2b)')


def own_colours(mid, fm, pictures, rates, models, work, log=print):
    """cave-own-colours (BUG-227b642e, BUG-c9bb7c76): a made cave's floor and walls in FireRed's own colour for it (tile_colour.cave_rgb): where the
    donor's picture lies far from it, another Let's Go cave's nearest one, tinted when none is near (stand_in.pick_colour). Changes `pictures` and
    `rates` in place."""
    want = tile_colour.cave_rgb(PROTO, mid)
    others = {}

    def of(kind):
        if kind not in others:
            got = []
            for a_, n_ in stand_in.CAVE_DONORS:
                glb = os.path.join(work, '%s_%s.glb' % (a_, n_))
                if not os.path.exists(glb):
                    rec_ = models.get(a_, n_, (0.0, 0.0, SCALE))
                    gf2glb.convert(rec_['tmp'], rec_['texdir'], glb, root=(0.0, 0.0, SCALE))
                faces_ = stand_in.glb_faces(glb)
                mat = stand_in.outdoor_looks([(m_, t) for m_, t, _ in faces_], own=a_)[kind]
                png = stand_in.material_picture(glb, mat, os.path.join(work, '%s_%s_%s.png' % (a_, n_, kind)))
                if png:
                    got.append((n_, png, stand_in.picture_rate(faces_, mat)))
            others[kind] = got
        return others[kind]

    for part, kind in (('floor', 'floor'), ('wall', 'wall'), ('wall', 'top'), ('wall', 'wall2'), ('wall', 'ledge'), ('wall', 'lip')):
        target = want.get(part)
        if not target or not pictures.get(kind):
            continue
        own = stand_in.mean_colour(pictures[kind])
        if stand_in.colour_far(own, target) <= stand_in.COLOUR_FAR:
            continue
        cands = of('floor' if kind == 'floor' else 'wall')
        i, tint = stand_in.pick_colour(own, [stand_in.mean_colour(c[1]) for c in cands], target)
        src = pictures[kind]
        if i is not None:
            name, src, rates[kind] = cands[i]
            pictures[kind] = src
        if tint:
            pictures[kind] = stand_in.tinted(src, target, os.path.join(work, '%s_%s_colour.png' % (mid, kind)))
        log(f"{mid}: the {kind} takes FireRed's colour: {name if i is not None else 'its own picture'}{', tinted' if tint else ''}")


def colour_walls(mid, fm, pictures, rates, mesh_pics, models, work, log=print):
    """cave-own-colours, the walls (BUG-227b642e): sevii_wall_pictures reads the walls' pictures from the donor's file again, after own_colours coloured the
    plan's cliff, so what the wall file wears is coloured here: every wall, lid, terrace and lip picture, and the donor's cliff pieces' own
    (`mesh_pics`, tinted where far: their texture places are the piece's own, so no other picture stands in). Changes all three in place."""
    own_colours(mid, fm, pictures, rates, models, work, log)
    target = tile_colour.cave_rgb(PROTO, mid).get('wall')
    for n, (material, path) in enumerate(sorted(mesh_pics.items())):
        if target and path and stand_in.colour_far(stand_in.mean_colour(path), target) > stand_in.COLOUR_FAR:
            mesh_pics[material] = stand_in.tinted(path, target, os.path.join(work, '%s_mesh%d_colour.png' % (mid, n)))


def make_sevii(mid, fm, models, out, log=print):
    """SV-3, SV-4 (design SEVII-look-by-rule): a Sevii cave Let's Go has no model of. Its floor and walls are FireRed's cells
    (one level: every Sevii cave cell is at elevation 3), worn in its donor's own floor and wall pictures at the donor's rate,
    the walls as high as the donor's (stand_in.donor_looks). Returns the manifest entry."""
    area, name = stand_in.donor(fm)
    work = os.path.join(models.work, 'sevii')
    os.makedirs(work, exist_ok=True)
    donor_glb = os.path.join(work, '%s_%s.glb' % (area, name))
    if not os.path.exists(donor_glb):
        rec = models.get(area, name, (0.0, 0.0, SCALE))
        gf2glb.convert(rec['tmp'], rec['texdir'], donor_glb, root=(0.0, 0.0, SCALE))
    faces = stand_in.glb_faces(donor_glb)
    looks = stand_in.outdoor_looks([(m_, t) for m_, t, _ in faces], own=area)     # donors-own-floor; BUG-9880a27e (D-1136): the wall is the donor's cliff, not its columns; BUG-2cf6cddb (C4): with its cliff pieces and relief, as an island's
    ceiling = stand_in.ceiling_material([(m_, t) for m_, t, _ in faces])      # Q2: the lids of blocked cells wear it where the donor has one
    pictures, rates = {}, {}
    for kind in [k for k in ('floor', 'wall', 'top') if k in looks]:
        pictures[kind] = stand_in.material_picture(donor_glb, looks[kind], os.path.join(work, '%s_%s_%s.png' % (area, name, kind)))
        rates[kind] = stand_in.picture_rate(faces, looks[kind])
    wall_glb, wall_faces, wall_tag = donor_glb, faces, '%s_%s' % (area, name)
    if stand_in.built_stone(fm):      # tanoby-built-stone: cut stone, not the cave's cliff
        s_area, s_name, _ = stand_in.BUILT_STONE
        wall_glb, wall_tag, ceiling = os.path.join(work, '%s_%s.glb' % (s_area, s_name)), '%s_%s' % (s_area, s_name), None
        if not os.path.exists(wall_glb):
            s_rec = models.get(s_area, s_name, (0.0, 0.0, SCALE))
            gf2glb.convert(s_rec['tmp'], s_rec['texdir'], wall_glb, root=(0.0, 0.0, SCALE))
        wall_faces = stand_in.glb_faces(wall_glb)
        looks = stand_in.built_looks(looks)
        pictures['wall'] = stand_in.material_picture(wall_glb, looks['wall'], os.path.join(work, '%s_stone.png' % wall_tag))
        rates['wall'] = stand_in.picture_rate(wall_faces, looks['wall'])
    own_colours(mid, fm, pictures, rates, models, work, log)
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    res, grid = sevii_cave_ground(fm)
    ground = lambda x, z: terrain.sample(res, grid, x, z)
    # SV-10: the map in each layout FireRed's own scripts show it in (the Dunsparce Tunnel's dug-out tunnel); one layout for every other map.
    shown = stand_in.layouts(fm)
    # SV-11: FireRed's water in the cave (its water tiles, the Ember Spa's hot springs) is a pond the game draws (the height file's ponds, as
    # S-17's): its cells' ground goes down to a bed half a unit under it, and no wall stands on them. Every layout holds the same water.
    water = stand_in.cave_water(fm)
    for lname, lfm in shown[1:]:
        if stand_in.cave_water(lfm) != water:
            raise stand_in.SeviiError(f'{mid}: its {lname} layout has other water cells than its first (SV-10, SV-11)')
    falls = cave_plan.falls(fm)
    fallen = {c for f in falls for c in f['cells']}
    # a fall is no pond: the water above it and below it are two, each at its own level
    ponds = stand_in.cave_ponds(fm, lambda x, z: 1e9 if (x, z) in fallen else ground(x, z), water - fallen)
    lower_pond_beds(grid, res, ponds)
    # every blocked cell is covered (cover 1.0): the made walls stand on it, or it is a warp's way out, which no filler closes; or water
    # (SV-11), the pond's; a cell blocked in any layout is covered, so no filler stands in a layout's walls (SV-10)
    blocked = lambda x, z: any(lfm['tiles'][z][x] == 'X' for _, lfm in shown)
    heights = dict(res=res, width=w, height=h, grid=grid, cover=[[1.0 if blocked(x, z) else 0.0 for x in range(w)] for z in range(h)],
                   buildings=[], fill=[], trees=[], walked_ground=False)
    if ponds:
        heights['ponds'] = [dict(level=p['level'], cells=[list(c) for c in sorted(p['set'])]) for p in ponds]
    json.dump(heights, open(os.path.join(out, mid + '_height.json'), 'w'))
    # SV-6: a ladder warp takes the donor's usual ladder (MC-3: its parts stacked), upright across a south way as FireRed draws
    # every ladder, its foot on the cell; a way out (stand_in.opened) takes the donor's usual light card (MC-5: the pool of light
    # Let's Go lays on the floor at a way out) on the opened cell, across the way one goes. Each piece is made once (its middle at the origin, its foot at height 0) and stood on its places
    # in one scene of the map (glb_merge), as SF-6 stands the fills.
    rec = models.get(area, name, (0.0, 0.0, SCALE))
    things_ = area_rules.things(models.aparts(rec))
    ladder = stand_in.usual_thing([t for t in things_ if t['kind'] == 'ladder'])
    card = stand_in.usual_thing([dict(kind='light', parts=[p], centre=p['centre'], bbox=p['bbox']) for p in models.aparts(rec)
                                 if any(scenery_kinds.is_soft_card(n_) for n_, _ in p['tris'])])
    def piece(thing, yaw, tag):
        return thing_piece(rec, thing, yaw, os.path.join(work, '%s_%s_%s_%d.glb' % (area, name, tag, round(math.degrees(yaw)))))
    rock_piece = lambda size, cell, lfm: cave_stone_piece(work, size, cell, lfm)
    scenes = []
    log(f"{mid}: Sevii cave from {area}/{name}: floor {looks['floor']}, walls {looks['wall']} {looks['wall_height']:.2f} high (SV-3, SV-4)")
    for k, (lname, lfm) in enumerate(shown):
        lfm = dict(lfm, lone_rocks=True)      # sevii-cave-things: a rock that stands free is a stone on the floor, no pillar of wall
        # the first layout's files keep their names (<map>_0.glb, <map>_things.glb); a second layout's are <map>_<2k-1>.glb and <map>_<2k>.glb
        warps = stand_in.warp_looks(lfm)
        open_ = stand_in.opened(lfm, warps)       # SV-6: an arrow warp's or a cave door's way out
        holes = {c for c, (look, _) in warps.items() if look == 'hole'}
        is_wall = lambda x, z, lfm=lfm, open_=open_: stand_in.made_wall(lfm, open_, water, x, z)
        dst = os.path.join(out, '%s_%d.glb' % (mid, 2 * k - 1 if k else 0))
        ladders = sorted(c for c, (look, _) in warps.items() if look == 'ladder')
        going_up = set(cave_plan.up_ladders(lfm))
        # D-1352: the floor, a ladder's opening and a pit are the plan's; here are the walls (the island's wall maker, BUG-2cf6cddb) and the pond beds
        made_, meshes_ = sevii_wall_faces(mid, lfm, ground, looks, is_wall, wall_glb, log, None, holes, water, set(ladders), floors=False)
        _, _, floor_path = cave_plan.lay(out, mid if not k else '%s_%d' % (mid, k), lfm, cave_plan.raised(cave_plan.same_heights(cave_plan.plan(lfm, up=going_up), sevii_cave_plan(dict(fm, lone_rocks=True))[1]), cave_plan.falls(lfm)),
                                         dict(floor=(pictures['floor'], rates['floor']), cliff=(pictures['wall'], rates['wall'])), made=True)
        faces_out, pics_, rates_ = ({'floor': made_['floor']} if made_['floor'] else {}), dict(pictures), dict(rates)
        mesh_pics = sevii_wall_pictures(made_, meshes_, looks, wall_glb, wall_faces, work, wall_tag, faces_out, pics_, rates_)
        sevii_ceiling_lids(faces_out, pics_, rates_, ceiling, donor_glb, faces, os.path.join(work, '%s_%s_ceiling.png' % (area, name)))
        colour_walls(mid, fm, pics_, rates_, mesh_pics, models, work, log)
        stand_in.write_faces(dst, faces_out, pics_, rates_, meshes_, mesh_pics, foot=stand_in.foot_of(ground))
        mine = [dict(path='letsgo/%s' % os.path.basename(dst), source='made by rule (SV-3, SV-4) from bin/archive/field/%s/%s.gfpak' % (area, name),
                     sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest()),
                dict(path='letsgo/%s' % os.path.basename(floor_path), source='made by rule (D-1352) from FireRed\'s cells and bin/archive/field/%s/%s.gfpak' % (area, name),
                     sha256=hashlib.sha256(open(floor_path, 'rb').read()).hexdigest())]
        if ladders and ladder is None:
            raise stand_in.SeviiError(f'{mid}: ladder warps {[list(c) for c in ladders]} and no ladder in the donor {area}/{name}')
        if open_ and card is None:
            raise stand_in.SeviiError(f'{mid}: ways out {[list(c) for c in sorted(open_)]} and no light card in the donor {area}/{name}')
        placed = {}
        for z in range(h):      # sevii-cave-things: FireRed's boulders and rubble, each a rock of its size
            for x in range(w):
                size = stand_in.made_rock(lfm, x, z)
                if size:
                    placed.setdefault(rock_piece(size, (x, z), lfm), []).append((float(x), round(ground(x, z), 3), float(z)))
        for x, z in ladders:
            lx, lz = cave_plan.ladder_place((x, z), stand_in.LADDER_SIZE[1])       # D-1353: north of where one stands; its foot in the opening, or on the floor
            foot = 0.0 if (x, z) in going_up else stand_in.LADDER_FOOT
            placed.setdefault(piece(ladder, stand_in.yaw_across(ladder, (0, 1)), 'ladder'), []).append((lx, round(ground(x, z) - foot, 3), lz))
        for (x, z), (sx, sz) in sorted(open_.items()):
            placed.setdefault(piece(card, stand_in.yaw_across(card, (sx, sz)), 'light'), []).append((float(x), round(ground(x, z), 3), float(z)))
        if placed:
            things_path = os.path.join(out, '%s_%s.glb' % (mid, '%d' % (2 * k) if k else 'things'))
            glb_merge.merge(sorted(placed.items()), things_path)
            mine.append(dict(path='letsgo/%s' % os.path.basename(things_path), source='made by rule (SV-6) from bin/archive/field/%s/%s.gfpak' % (area, name),
                             sha256=hashlib.sha256(open(things_path, 'rb').read()).hexdigest()))
        if len(shown) > 1:
            for s in mine:
                s['layout'] = lname          # SV-10: drawn while the map shows this layout (models.rs Scenery::off_layout)
        scenes += mine
        log(f"{mid}: {'' if len(shown) == 1 else lname + ' layout: '}{len(ladders)} ladder(s), {len(open_)} way(s) out with the light card, "
            f"{len(holes)} hole(s) (SV-6)")
    faces = cave_plan.wall_falls(fm, ground, looks['wall_height'])      # FireRed's falling water, never bare rock
    if falls or faces:
        sheet = sevii_fall_sheet(out, mid, models, area, falls + faces, work)      # one file a map
        scenes.append(sheet)
        log(f"{mid}: {len(falls)} waterfall(s), {', '.join('%.1f high' % f['head'] for f in falls)} (BUG-323b9b2b); {len(faces)} stream(s) down a rock face")
    if ponds:
        log(f"{mid}: {len(water)} water cell(s) in {len(ponds)} pond(s) on a bed under the water (SV-11)")
    return dict(scenes=scenes,
                heights='letsgo/%s_height.json' % mid, cave=True, sevii=dict(donor='%s/%s' % (area, name), looks=looks),
                fit=dict(doors=[], signs=[], unmatched_doors=[], unmatched_tiles=[], buildings_without_door=[], standins=[], buildings=[], no_building=[]),
                models=[])


def end_step_line(line):
    """A line Setup's log shows as it comes ("field: ..."): the steps after the last map print one per map, so a long step never looks like a stuck import (a
    1.1.0 release test printed nothing for 1461 s after the last map). A part of a whole run says nothing: its parent says it."""
    if os.environ.get('FR3D_LETSGO_FIELD_BASE') is None:
        print(line, flush=True)


def walls_without_no_cube(out, mid, cells, hj):
    """cobble-all-maps, stone-row-blocks: the game zeroes the cover of every cell of <map>_walls.json (models.rs) and stands its filler (a cube, on a stone cell) there, so a
    cell that has its stone must not be in the file (and a cell the models own fence is, `model_fence` of the height file: the game's pickets would be a second fence): a cell the rule gave no cube (`no_cube` of the height file: a building body FireRed has more of than Let's Go draws)
    and a cell a Let's Go rock is drawn on (a `fill` of kind rock that is `drawn`: a mound or a whole rock; its cover is 1.0 and the file put the cube back under it).
    Rewrites the file without them and returns the cells left."""
    skip = {tuple(c) for c in hj.get('no_cube', [])} | {tuple(c) for c in hj.get('mountain', [])} | {tuple(c) for c in hj.get('model_fence', [])} | {tuple(c) for c in hj.get('fence', [])} | {tuple(c) for c in hj.get('rock_boxes', [])} | drawn_rock_cells(hj) | {tuple(c) for c in hj.get('hill', [])} | {tuple(c) for c in hj.get('gate_cells', [])}
    if not skip or not ({tuple(c) for c in cells} & skip):
        return cells
    left = [c for c in cells if tuple(c) not in skip]
    glb_stage.put(os.path.join(out, wall_faces.walls_name(mid)), json.dumps({'cells': [list(c) for c in left]}).encode())
    return left


def drawn_rock_cells(hj):
    """The cells a Let's Go rock is drawn on (the height file's `fill` entries of kind rock with `drawn`): a cell with a drawn stone has no cube under it. A stone cell no rock
    fits keeps today's piece, marked `mound_fallback` (of any kind, 'fence' too): drawn on the cell, it takes the cube away as well (vermilion-cubes)."""
    return {tuple(f['cell']) for f in hj.get('fill', []) if isinstance(f, dict) and f.get('drawn') and (f.get('kind') == 'rock' or f.get('mound_fallback'))}


def write_walls(out, mids=None, log=print):
    """D-260: <map>_walls.json for every map of scenery.json (or `mids`), from the scenes as written: the blocked cells that still
    show nothing on a side one meets them from. The game stands its own filler on each (models.rs reads the file, world_fill.rs
    fillers). A file of its own, so the files of a released map stay byte for byte what they were. `mids` None is every map; an
    empty list is none (a run that made only a harbour once wrote every map's walls again because its list of table maps was empty)."""
    manifest = json.load(open(os.path.join(out, 'scenery.json'), encoding='utf-8'))
    todo = [m for m in (list(manifest) if mids is None else mids) if m in manifest and os.path.exists(os.path.join(out, m + '_height.json'))]
    # water-pass-parallel: a map's walls read its own scenes and height file and write its own two files (<map>_walls.json, <map>_blocks.json): the maps
    # go through the importer's ordered pool, the lines come back in the order the maps finish.
    units = [(out, mid, manifest[mid]) for mid in todo]

    def started(i, unit):
        end_step_line(f'field: walls {unit[1]} ({i + 1} of {len(todo)})')

    def finished(i, unit, lines):
        if isinstance(lines, stopped.Stopped):
            return
        for line in lines:
            log(line)

    with stopped.keeping(out):
        for got in par.run_ordered(stopped.Guard('walls', walls_unit, whole=('walls.json', 'blocks.json')), units, started=started, finished=finished, memory=True, initializer=pool_world, gate='walls', initargs=(world(),), again_alone=True):
            stopped.note(got)


def walls_unit(unit):
    """One map's walls and solid-prop blocks (write_walls' body) in a worker process: the log lines it said."""
    out, mid, entry = unit
    lines = []
    log = lines.append
    hj = json.load(open(os.path.join(out, mid + '_height.json'), encoding='utf-8'))
    fm = pool_maps()[mid]
    if entry.get('cave'):
        fm = area_rules.with_closed_ledges_as_wall(fm)[0]      # MC-2: the importer makes a cave's closed ledge cells wall
    cells = wall_faces.write_walls(out, mid, entry, fm, lambda x, z, hj=hj: terrain.sample(hj['res'], hj['grid'], x, z), bridge_cover)
    cells = walls_without_no_cube(out, mid, cells, hj)
    log(f'{mid}: blocked cells with a side nothing shows, left to the game own filler (D-260): {len(cells)}')
    # D-1020: a solid prop (a fountain) over cells FireRed lets walk: the game refuses a step onto them (<map>_blocks.json, models.rs).
    prop_blocks.write_blocks(out, mid, entry, fm, log)
    return lines


def field_order(wanted=None):
    """The maps this importer makes, and the order: the unreleased rows, then the harbours, then the Sevii maps made by rule. `wanted` is
    FR3D_LETSGO_FIELD_MAPS, for developers trying a change on a few maps (a census of a few maps): it names the maps to make and cuts the Sevii
    list too. Unset or empty, nothing is cut and the order is the whole run's, which is all Setup ever asks for (Setup sets no such variable)."""
    only = [m for m, v in MAPS.items() if not v.get('released')]
    sevii = sevii_made(world())
    if wanted:
        names = wanted.split(',')
        only = [m for m in only if m in names]
        sevii = [m for m in sevii if m in names]
    return only, [m for m in plan() if m in only] + [m for m in HARBOURS if m in only] + sevii

# Cave floors with no Let's Go row, each with why (D-899, D-1010): Let's Go redrew them, so none of FireRed's ladders pairs with one of its ladders and
# no root follows from its placement. They draw on FireRed's own layout by the Sevii caves' rule (make_sevii, SV-3, SV-4; D-1136), in the pictures of
# the model of their cave's sibling floor (stand_in.DONORS_BY_MAP), not in the kit's plain blocks.
NO_LETSGO_ROW = {
    'cerulean_cave_b1f': "no Let's Go row: Let's Go redrew this floor, no ladder pairs with FireRed's; it is made by the Sevii caves' rule from Cerulean Cave 1F's model",
    'seafoam_islands_b4f': "no Let's Go row: Let's Go redrew this floor, no ladder pairs with FireRed's; it is made by the Sevii caves' rule from Seafoam B3F's model",
}


def field_order(wanted=None):
    """The maps this importer makes, and the order: the unreleased rows, then the harbours, then the Sevii maps made by rule. `wanted` is
    FR3D_LETSGO_FIELD_MAPS, for developers trying a change on a few maps (a census of a few maps): it names the maps to make and cuts the Sevii
    list too. Unset or empty, nothing is cut and the order is the whole run's, which is what a whole import asks for (Setup passes the variable only for an update of named areas, and removes it from every other run)."""
    only = [m for m, v in MAPS.items() if not v.get('released')]
    sevii = sevii_made(world())
    if wanted:
        names = wanted.split(',')
        unknown = [n for n in names if n not in MAPS and n not in HARBOURS and n not in sevii]
        if unknown:
            raise SystemExit(f'FR3D_LETSGO_FIELD_MAPS names no map this importer makes: {unknown}')
        only = [m for m in only if m in names]
        sevii = [m for m in sevii if m in names]
    return only, [m for m in plan() if m in only] + [m for m in HARBOURS if m in only] + sevii


# The map whose part runs alone first in a whole run (field_parts.run_parts `first`): a map that reads no earlier map and is made from Let's Go's own
# model, the quickest of those in the run of 12-21 (86 s against 190 s for the first in the table, Viridian; peak 2.3 GB, the maps' range is 1.2 to 5.0 GB):
# the memory the gate starts from is measured in that time. Not a rule-made Sevii map (6 s, 1.3 GB: it would let more parts start than the memory holds).
FIRST_UNIT = ('route21_north',)


def neighbours_of(mid, maps):
    """The maps `mid` reads files of (R1): those it is connected to and those it takes fills from; the ones before it in the table are read."""
    return {c['map'] for c in maps[mid]['connections']} | set(fill_sources(mid, maps))


def with_dependents(names, order, maps):
    """`names` and every map of `order` (the whole run's order) that reads a file of one of them, again for each map added: a map is made
    against the files of the maps before it, so one made again changes what the maps after it were made against. Returns the maps in `order`'s
    order, then any name `order` does not hold."""
    chosen = set(names)
    place = {m: i for i, m in enumerate(order)}
    for mid in order:
        if mid not in chosen and any(place.get(n, -1) < place[mid] and n in chosen for n in neighbours_of(mid, maps)):
            chosen.add(mid)
    return [m for m in order if m in chosen] + [m for m in names if m not in order]


# R1, pinned: what the import of a map reads of a map it depends on (`neighbours_of`, made before it), all of it and nothing else. field_parts
# seeds a part with two files of each such map; traced through import_map, its process reads of them:
#   <map>_height.json, held in `made`, only for the maps it is CONNECTED to (edge_level, soften_edges, neighbour_ground_squares; the other
#     maps in `made` are never looked up):
#     'res' and the grid's shape: where every sample stands;
#     'grid': only the samples terrain.sample takes at the shared edge: edge_level's just inside the outer side of each of the neighbour's
#       edge cells beside it, soften_edges' at each such cell's middle. Both points lie in that edge cell, so their bilinear samples lie in
#       the cell's own samples and one more on each side (`edge_band`; test_field_cascade.py records the reads of every connection of
#       world.json against it);
#     'holes': all of it (neighbour_ground_squares reads every cell of the neighbour), its absence too.
#   <map>_kept.json, through read_kept, only for its fill_sources: the whole file, and whether there is one.
# No other key of the height file (fill, cover, trees, ponds, buildings ...), and no scene, wall or scenery.json entry of the map, is read.
# Of a connected map made AFTER it, no file at all: neighbour_ground_squares reads only its FireRed tiles (world.json; BUG-7fe14cbb).
HEIGHT_READS = ('res', 'grid', 'holes', 'deck_edge')      # PIER-DECK-1221: deck_edge only on a map with a deck at a border


def edge_band(reader, nb, conn, maps, res, shape):
    """The samples (row, column) of `nb`'s height grid (`res` samples a cell, `shape` its rows and columns) that the import of `reader` may
    read along its connection `conn` to it (R1, pinned above): every sample of each of `nb`'s edge cells beside `reader` and one more on each
    side, clamped to the grid as terrain.sample clamps."""
    rows, cols = shape
    band = set()
    for _, (bx, bz), _ in world_fit.shared_edge(maps[reader], maps[nb], conn):
        for j in range(bz * res - 1, (bz + 1) * res + 1):
            for i in range(bx * res - 1, (bx + 1) * res + 1):
                band.add((min(max(j, 0), rows - 1), min(max(i, 0), cols - 1)))
    return band


def reads_of(reader, nb, maps):
    """Which files of `nb` the import of `reader` reads (R1, pinned above): 'height' when they are connected, 'kept' when `nb` is one of its
    fill sources."""
    return ((('height',) if any(c['map'] == nb for c in maps[reader]['connections']) else ())
            + (('kept',) if nb in fill_sources(reader, maps) else ()))


def height_view(reader, nb, maps, heights):
    """All that the import of `reader` reads of `nb`'s height file (`heights`, parsed; None when there is none): its res, its grid's shape, the
    samples of `edge_band` along every connection between them (each with its place), its holes and its deck's edge samples."""
    if heights is None:
        return None
    grid, res = heights['grid'], heights['res']
    shape = (len(grid), len(grid[0]) if grid else 0)
    band = set()
    for c in maps[reader]['connections']:
        if c['map'] == nb:
            band |= edge_band(reader, nb, c, maps, res, shape)
    return dict(res=res, shape=shape, grid=[(j, i, grid[j][i]) for j, i in sorted(band)], holes=heights.get('holes'), deck_edge=heights.get('deck_edge'))      # PIER-DECK-1221: and where its deck meets a border


def read_json_or_none(path):
    return json.load(open(path, encoding='utf-8')) if os.path.exists(path) else None


class Cascade:
    """An update's readers, made only when what they read changed (speed review 0.20.3, opportunity 2; the owner's OK, 12-14).

    with_dependents adds every map that reads a file of a map the update makes (`readers`). Each is made only when what it reads (R1, pinned
    above) of a map made again in this run differs from what the folder held before the run; a map that is named is always made. So:
    `keep_before` copies the height and kept files of every map of the run (and of the released maps, when the released importer runs) as
    the folder holds them, before anything is cleared or made; `hold` moves the readers' files out of `out`, as a run that makes them
    clears them, so no part sees them before their turn; `keep`, asked by run_parts (or the one-process loop) when every map a reader reads
    of is done, puts its files back (and writes its walls, as for every map a run does not make) or drops them for its part to make anew.
    A reader made again is a map made again for its own readers, which are asked in turn.
    The wet rules (wet_rules.apply, after every part) raise cells of a map's height file after its readers have read it: a map whose
    entry before the run names `<map>_wet.glb` had cells raised, so the file the folder holds is not what its readers read, and they are
    made again."""

    def __init__(self, out, work, maps, named, readers, order, log=print):
        self.out, self.maps, self.log = out, maps, log
        self.named, self.readers = list(named), list(readers)
        self.before = os.path.join(work, 'cascade-before')
        self.held = os.path.join(work, 'cascade-held')
        self.place = {m: i for i, m in enumerate(order)}
        self.wet = {}               # map -> its entry before the run names <map>_wet.glb
        self.released_made = set()  # the released maps, when the released importer makes them in this run
        self.made_again, self.kept = [], []
        cache = import_cache.folder()      # developers' trial imports only: Setup has none, and a wet map's readers are always made again
        self.signatures = import_cache.ReadSignatures(cache) if cache else None
        self.pending = {}           # (map made, reader) -> the view the reader took of it, before the wet rules

    def reads(self, mid):
        """The maps `mid` reads files of (with_dependents' rule: the maps of neighbours_of made before it; a released map always is)."""
        return [n for n in sorted(neighbours_of(mid, self.maps)) if self.place.get(n, -1) < self.place[mid]]

    def keep_before(self, released=()):
        """Before anything is cleared or made: the height and kept files of the run's maps (and of `released`, the released maps when the
        released importer runs), and which entries name a wet file."""
        for d in (self.before, self.held):
            shutil.rmtree(d, ignore_errors=True)
            os.makedirs(d)
        held = held_entries(self.out)
        self.released_made = set(released)
        for m in self.named + self.readers + sorted(self.released_made):
            for name in (m + '_height.json', m + '_kept.json'):
                if os.path.exists(os.path.join(self.out, name)):
                    glb_stage.again(shutil.copy2, os.path.join(self.out, name), os.path.join(self.before, name))
            entry = held.get(m)
            self.wet[m] = isinstance(entry, dict) and any(os.path.basename(s.get('path', '')) == m + '_wet.glb' for s in entry.get('scenes', []))

    def hold(self):
        """The readers' files out of `out` until their turn (a run that makes them clears them first: clear_maps)."""
        for r in self.readers:
            os.makedirs(os.path.join(self.held, r))
            for f in map_files(self.out, r):
                shutil.move(os.path.join(self.out, f), os.path.join(self.held, r, f))

    def differs(self, reader, nb, snapshot=None):
        """Whether what `reader` reads of `nb` (made again in this run, its files in `out`) differs from what the folder held before the run.
        `snapshot`: the folder of the part still making `nb` with its edge final (EDGE-EARLY): its `<nb>_edge.json` and `<nb>_kept.json` are the files read."""
        for kind in reads_of(reader, nb, self.maps):
            if kind == 'height':
                if snapshot and self.wet.get(nb):
                    return True      # the wet rules raise cells after the readers read: no view of the snapshot stands for it; made again (never fewer files)
                if self.wet.get(nb):
                    # cells raised after its readers read it: what they read is not in the folder; unless a run with the cache kept the view they took
                    if self.signatures is None or not self.same_signature(reader, nb):
                        return True
                    continue
                old = read_json_or_none(os.path.join(self.before, nb + '_height.json'))
                new = read_json_or_none(os.path.join(snapshot, nb + '_edge.json') if snapshot else os.path.join(self.out, nb + '_height.json'))
                if height_view(reader, nb, self.maps, old) != height_view(reader, nb, self.maps, new):
                    return True
            elif read_json_or_none(os.path.join(self.before, nb + '_kept.json')) != read_json_or_none(os.path.join(snapshot or self.out, nb + '_kept.json')):
                return True
        return False

    def view_signature(self, reader, nb, heights):
        return hashlib.sha256(json.dumps(height_view(reader, nb, self.maps, heights), sort_keys=True, default=repr).encode()).hexdigest()

    def same_signature(self, reader, nb):
        """Whether the view `reader` takes of `nb` now (its file in `out`, before the wet rules) is the one recorded for the file the folder held."""
        before = os.path.join(self.before, nb + '_height.json')
        if not os.path.exists(before):
            return False
        recorded = self.signatures.get(_file_digest(before), reader)
        return recorded is not None and recorded == self.view_signature(reader, nb, read_json_or_none(os.path.join(self.out, nb + '_height.json')))

    def remember(self, made):
        """At the end of the parts, before the wet rules: the view each reader (made or kept) took of each map `made` in this run."""
        if self.signatures is None:
            return
        for r in self.made_again + self.kept:
            for nb in self.reads(r):
                if nb in made and 'height' in reads_of(r, nb, self.maps):
                    path = os.path.join(self.out, nb + '_height.json')
                    if os.path.exists(path):
                        self.pending[(nb, r)] = self.view_signature(r, nb, read_json_or_none(path))

    def record(self):
        """After the wet rules: each view remembered goes under the sha256 of the height file as the folder now holds it."""
        if self.signatures is None or not self.pending:
            return
        for (nb, r), sig in sorted(self.pending.items()):
            path = os.path.join(self.out, nb + '_height.json')
            if os.path.exists(path):
                self.signatures.put(_file_digest(path), r, sig)
        self.signatures.save()
        self.pending = {}

    def keep(self, part, made, snapshots=None):
        """run_parts' `keep`: None when the part is made (a named map, or a reader whose reads changed), else why it is kept. `snapshots`
        {map: folder of its running part}: maps in `made` whose edge is final but whose part has not ended."""
        if len(part) != 1 or part[0] not in self.readers:
            return None
        r = part[0]
        made = set(made) | self.released_made
        reads = [n for n in self.reads(r) if n in made or n in self.kept]
        changed = [n for n in reads if n in made and self.differs(r, n, (snapshots or {}).get(n))]
        if changed:
            self.made_again.append(r)
            map_keys.forget(self.out, [r], fragments=False)      # its old key goes with its old files
            self.log(f'field: {r} is made again: what it reads of {", ".join(changed)} changed')
            for f in sorted(os.listdir(os.path.join(self.held, r))):
                self.log(f'field: {f} is made again')
            shutil.rmtree(os.path.join(self.held, r))
            return None
        for f in sorted(os.listdir(os.path.join(self.held, r))):
            shutil.move(os.path.join(self.held, r, f), os.path.join(self.out, f))
        os.rmdir(os.path.join(self.held, r))
        self.kept.append(r)
        return f'nothing it reads of {", ".join(reads) or "the maps made by then"} changed'

    def finish(self):
        """The count, and the copies let go. A reader neither made nor kept (never asked) would lose its files: that stops the run."""
        self.remember(set(self.named) | set(self.made_again))
        left = sorted(os.listdir(self.held)) if os.path.isdir(self.held) else []
        if left:
            raise SystemExit(f'field: the readers {left} were neither made nor kept: their files are in {self.held}')
        self.log(f'field cascade: {len(self.named)} map(s) named, {len(self.made_again)} made again for what they read changed, '
                 f'{len(self.kept)} kept for nothing they read changed')
        shutil.rmtree(self.before, ignore_errors=True)
        shutil.rmtree(self.held, ignore_errors=True)


def _pair_keys_as_text(v):
    """`v` with every dict whose keys hold a cell pair ((x, z): a MAPS row's `lane_no_ground`) keyed by the pair's text, in the text's order: json takes no tuple key.
    Everything else is as it was, so the text of a map with no such dict round it is unchanged (its key does not move)."""
    if isinstance(v, dict):
        if any(isinstance(k, tuple) for k in v):
            return {str(k): _pair_keys_as_text(x) for k, x in v.items()}
        return {k: _pair_keys_as_text(x) for k, x in v.items()}
    if isinstance(v, (list, tuple)):
        return [_pair_keys_as_text(x) for x in v]
    return v


def map_sources(mid, rows, maps):
    """The map's own sources as one text (map_keys): the Let's Go rows it is made from, FireRed's layout of it and its row of MAPS."""
    try:      # the neighbours' own rows too: the passes read their tiles from the table (S4)
        near = [[n, maps.get(n), MAPS.get(n)] for n in sorted(neighbours_of(mid, maps))]
    except (KeyError, TypeError, AttributeError):
        near = []
    try:
        return json.dumps(_pair_keys_as_text([rows, maps.get(mid), MAPS.get(mid), near]), sort_keys=True, default=str)
    except (TypeError, ValueError) as e:      # a key that cannot be written is no key (the next update makes the map again), never a stop: the map was made whole
        raise map_keys.Uncomputable(f'its sources cannot be written: {e}')


_KEY_GLOBALS = {}


def key_globals(romfs, out):
    """(the global inputs' digest as the folders stand now, the reach digest: the parent computes it once and hands it to its parts, FR3D_MAP_KEYS_REACH)."""
    if 'r' not in _KEY_GLOBALS:
        _KEY_GLOBALS['r'] = os.environ.get('FR3D_MAP_KEYS_REACH') or map_keys.reach_digest()
    return map_keys.global_digest(os.path.dirname(os.path.abspath(__file__)), romfs, out), _KEY_GLOBALS['r']


def record_key(mid, rows, maps, out, romfs):
    """The key of the map just made, written whole as <map>_key.json beside its files (the parent gathers them into maps.keys.json: finish_keys)."""
    refs = map_keys.RECORDED.pop(mid, None)
    if refs is None:
        return
    refs = refs or [map_keys.REACH_REF]      # nothing named ran: a key that ignores all code is no key (S1)
    try:
        # the global part of the key is put in when the run is over (finish_keys): the kit and door table a part sees are not the final ones
        map_keys.write_fragment(out, mid, map_keys.entry(map_sources(mid, rows, maps), refs, global_digest='', reach=_KEY_GLOBALS.get('r') or os.environ.get('FR3D_MAP_KEYS_REACH') or map_keys.reach_digest()))
    except map_keys.Uncomputable as e:      # no key for this map: the next update makes it again
        print(f'field: no key for {mid}: {e}', flush=True)


def keyed_plan(out, romfs, named, maps_):
    """An update with keys in the install (SETUP-MAP-CACHE): the maps to make again, from the maps the rows name (`named`; FR3D_LETSGO_KEYED_MAPS: those
    named only by keyed rows) and the keys of the maps made before. A map with no key keeps the rows' word; the rest are made again when their key moved
    (a rule that ran for them changed, their sources, the global inputs), and a keyed row's map when the functions its make reaches are not the same."""
    carried = map_keys.unpassed(out)      # import-stop-keeps: the maps a run that stopped had finished
    if carried['passing'] and goes_on.on() and goes_on.restore(out):      # D-1454: it stopped inside the steps after the maps: the maps as they were before them
        carried = map_keys.unpassed(out)
        print(f'field: the steps after the maps stopped: {len(carried["maps"])} maps put back as they were before them', flush=True)
    if goes_on.on() and goes_on.forget_rows(out):      # D-1457: a newer Setup's rows name these: made again
        carried = map_keys.unpassed(out)
    if carried['passing']:      # it stopped inside the passes over them: their files are part passed, so they are made again
        map_keys.forget(out, carried['maps'], fragments=False)
        map_keys.set_unpassed(out, [])
        carried['maps'] = []
    old = map_keys.load(out)
    if not old and map_keys.format_changed(out):      # a keys file of another version, cut off or damaged: every covered map is made again (S3)
        print('field key: the keys file is not readable as this version\'s: every map is made again', flush=True)
        rows = plan()
        return named + [m for m in field_order(None)[0] if m in rows and m in maps_ and m not in named]
    if not old:
        return named
    rows = plan()
    covered = [m for m in field_order(None)[0] if m in rows and m in maps_]
    held = [m for m in covered if m in old]
    try:
        g, r = key_globals(romfs, out)
    except map_keys.Uncomputable as e:      # the global inputs cannot be told: every map the keys cover is made again
        print(f'field key: every map is made again: {e}', flush=True)
        return named + [m for m in held if m not in named]
    keyed = [m for m in (os.environ.get('FR3D_LETSGO_KEYED_MAPS') or '').split(',') if m] + carried['maps']      # a finished map is taken as it is while its key stands
    sources = {}
    for m in held:
        try:
            sources[m] = map_sources(m, rows[m], maps_)
        except map_keys.Uncomputable as e:      # this map keeps the rows' word, like a map with no key
            print(f'field: no key for {m}: {e}', flush=True)
    held = [m for m in held if m in sources]
    result = map_keys.plan({m: old[m] for m in held}, {m: {'sources': sources[m]} for m in held}, global_digest=g,
                           forced=[m for m in named if m in held], keyed=keyed, reach=r, passes=map_keys.pass_digest())
    # passes-own-key: a map whose make stands and whose passes moved is put back as it was before them; with no such copy it is made again. A map
    # carried from a stopped run has not had its passes and is already so.
    stale = [m for m in result['passes'] if m not in carried['maps']]
    put = goes_on.put_before(out, stale, old, maps_) if goes_on.on() else []
    for m in stale:
        result['kept'].remove(m)
        if m not in put:
            result['remake'].append(m)
            result['why'][m] = 'the passes changed and there is no copy from before them'
    if put:
        map_keys.set_unpassed(out, set(carried['maps']) | set(put))
        print(f'field key: {len(put)} maps keep their make, the passes run again', flush=True)
    for m, why in sorted(result['why'].items()):
        print(f'field key: {m} made again: {why}', flush=True)
    print(f'field key: {len(result["kept"])} maps kept by their keys', flush=True)
    return [m for m in named if m not in held] + result['remake']


def keep_made(out, romfs):
    """The maps a part just finished keep their keys at once (map_keys.keep_made), so a run that stops later does not lose them."""
    try:
        for m in map_keys.keep_made(out, *key_globals(romfs, out), map_keys.pass_digest()):
            print(f'field key: {m} is kept from here', flush=True)
    except Exception as e:  # noqa: BLE001
        if stopped.not_the_maps(e):
            raise
        print(f'field: no key kept yet: {type(e).__name__}: {e}', flush=True)


def passes_over(out, made):
    """`made` (the maps this run made, or None for all) with the maps a stopped run finished and left unpassed; their state says the passes have begun."""
    carried = map_keys.unpassed(out)['maps']
    if not carried:
        return made
    if goes_on.on():      # D-1454: the maps are whole here and the steps change their files: a copy to go on from after a stop inside them
        goes_on.snapshot(out)
        goes_on.drop_before(out, carried)      # their files are about to change: a copy of an earlier make must not come back
    map_keys.set_unpassed(out, carried, passing=True)
    return None if made is None else sorted(set(made) | (set(carried) & set(held_entries(out))))


def finish_keys(out, romfs, maps_, remade=()):
    """The run's keys (`write_keys`). Where that raises, every key is forgotten (none may claim a map is current), the run goes on and the next update goes by the rows."""
    passed = map_keys.unpassed(out)['maps']
    try:
        write_keys(out, romfs, maps_, remade)
    except Exception as e:  # noqa: BLE001
        if stopped.not_the_maps(e):
            raise
        print(f'field: no keys written: {type(e).__name__}: {e}', flush=True)
        try:
            map_keys.forget(out, map_keys.load(out))
        except Exception as e2:  # noqa: BLE001
            print(f'field: the old keys stay unread: {e2}', flush=True)
    goes_on.keep_before(out, [m for m in passed if m not in {s for s, _, _ in stopped.STOPPED}], maps_)
    goes_on.drop_snapshot(out)      # the steps after the maps have ended: the rest of the copy from before them goes


def write_keys(out, romfs, maps_, remade=()):
    """After the parts: the keys of the maps just made gathered into maps.keys.json, and a key for every other map the install holds that has none: its
    refs are the whole reach of the make (`*reach`), so any change to what the make can run moves it (the first update after the keys begin)."""
    try:
        g, r = key_globals(romfs, out)
    except map_keys.Uncomputable as e:      # no keys at all: the next update goes by the rows
        print(f'field: no keys written: {e}', flush=True)
        map_keys.forget(out, map_keys.load(out))
        return
    # remade None: the run made EVERY map, so no old key stands: a map whose part raised or wrote no fragment is keyed by its reach below, never by its old files' key
    done = set(map_keys.unpassed(out)['maps'])      # keyed as each was finished (keep_made); keyed once more with the folders as they end
    entries = map_keys.load(out)
    if remade is None:
        entries = {m: e for m, e in entries.items() if m in done}
    for m in remade or ():      # a map made again whose part wrote no key (Python before 3.12, a part that raised) must not keep the key of its old files
        if m not in done:
            entries.pop(m, None)
    p = map_keys.pass_digest()
    entries.update({m: map_keys.rekey(e, g, r, p) for m, e in entries.items() if m in done})
    entries.update({m: map_keys.rekey(e, g, r, p) for m, e in map_keys.take_fragments(out).items()})
    manifest = json.load(open(os.path.join(out, 'scenery.json'), encoding='utf-8')) if os.path.exists(os.path.join(out, 'scenery.json')) else {}
    rows = plan()
    covered = [m for m in field_order(None)[0] if m in rows and m in maps_ and m in manifest]
    for m in covered:
        if m not in entries:
            try:
                entries[m] = dict(map_keys.entry(map_sources(m, rows[m], maps_), ['*reach'], global_digest=g, reach=r), passes=p)
            except map_keys.Uncomputable as e:
                print(f'field: no key for {m}: {e}', flush=True)
    broke = {m for m, _, _ in stopped.STOPPED}      # a stopped map is not whole: it holds no key, so the next run makes it again
    map_keys.save(out, {m: e for m, e in entries.items() if m in covered and m not in broke})
    map_keys.set_unpassed(out, [])


def update_plan(out, named, whole, maps):
    """An update's maps: (the maps it makes whatever they read, the readers). The first are the maps named, and every map of `whole` whose files
    the folder `out` lacks (unmade_without_files: a whole import would have made it; with no folder before, every map); the readers are the
    maps with_dependents adds for them (Cascade: made when what they read of them changed)."""
    named = named + [m for m in unmade_without_files(out, whole, named) if m not in named]
    wider = with_dependents(named, whole, maps)      # the released maps' files are frozen: none is made again for a neighbour
    return named, [m for m in wider if m not in named]


def cascade_wanted():
    """Whether an update's readers are made only when what they read changed (Cascade): with one map a part (Setup's; a part of several
    maps, FR3D_LETSGO_FIELD_PART_SIZE, is made whole, as before)."""
    return int(os.environ.get('FR3D_LETSGO_FIELD_PART_SIZE') or 1) <= 1


def held_entries(out):
    """The entries of the scenery.json in `out`; a manifest that is gone is no entries."""
    path = os.path.join(out, 'scenery.json')
    return json.load(open(path, encoding='utf-8')) if os.path.exists(path) else {}


def released_without_entries(out):
    """The released maps the scenery.json in `out` holds no entry for."""
    held = held_entries(out)
    return [m for m, v in MAPS.items() if v.get('released') and m not in held]


def unmade_without_files(out, order, named):
    """The maps of `order` this run does not make whose files the maps it makes may read (R1: the height of each, and its scenery.json entry) are not
    all in `out`: they are made too, as a whole import makes them, not read as missing."""
    held = held_entries(out)
    def whole(m):      # its entry, its height file, and the kept file its entry names (the Sevii caves and the harbour name none)
        kept = held[m].get('kept') if isinstance(held[m], dict) else None
        return os.path.exists(os.path.join(out, m + '_height.json')) and (not kept or os.path.exists(os.path.join(out, os.path.basename(kept))))
    return [m for m in order if m not in named and (m not in held or not whole(m))]


def made_maps(named, cascade, released_ran):
    """The maps this run made, for the passes that run over `out` after the parts (write_walls, water_pass): None when the run made every map
    (a whole run, no map named: nothing is skipped), else the named maps and the readers the cascade made again (a reader the cascade kept has
    its files as the folder held them), and every released map when the released importer ran (it makes them all again). A map not in it keeps
    the files the folder holds, which is what a FIRST INSTALL has (not the bytes the old whole-folder update would have left: that update ran
    the wet rules over maps with no row, so a rule change (cause A: the pond rule's cut on five_isle_meadow) reached them at every update, and
    wrote each map's walls before the wet rules edited its scenes (cause B, an existing fault: route17, fuchsia, route18 and route20 list fewer
    wall cells than their own files warrant)). Each pass reads only the map's own scenes and height file and its neighbours' tiles from
    world.json (wall_faces.write_walls, prop_blocks.write_blocks, wet_rules.apply and record_tops)."""
    if not named:
        return None
    made = set(cascade.named) | set(cascade.made_again) if cascade else set(named)
    if released_ran:
        made |= {m for m, v in MAPS.items() if v.get('released')}
    return sorted(made)


def one_level_per_body(out, manifest, maps_, log=print):
    """BUG-18d92d0a (parts 4 and 5): water that goes on across a border is ONE body (`wet_rules.water_bodies`), and a body on high ground has ONE level: every
    map of it whose water the import left at another level (a plateau's pool held at the datum under the ground: Route 4; a lake a few hundredths off:
    Route 24) has that water moved to the body's lowest lake (`wet_rules.body_moves`, which leaves a body that is the sea alone). Runs over what the run left in
    `out`, before the wet rules, because only then is every map's recorded level known (the import makes Route 4 before Cerulean). The moved maps' height
    files record the new level (`lake_levels`; `sea_level` goes where it was moved)."""
    have = {m: fm for m, fm in maps_.items() if m in manifest and os.path.exists(os.path.join(out, m + '_height.json'))}
    heights, record = {}, {}
    for m, fm in have.items():
        h = heights[m] = json.load(open(os.path.join(out, m + '_height.json'), encoding='utf-8'))
        cells = [(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'W']
        low = min((min(terrain.sample(h['res'], h['grid'], x + dx, z + dz) for dx in (-0.5, 0.0, 0.5) for dz in (-0.5, 0.0, 0.5)) for x, z in cells), default=None) if h.get('grid') else None
        record[m] = dict(sea=h.get('sea_level'), lakes=h.get('lake_levels') or [], low=low)
    moves = wet_rules.body_moves(wet_rules.water_bodies(have), record)
    for m in sorted(moves):
        for old, new in sorted(moves[m].items()):
            moved = sum(wet_rules.shift_water(os.path.join(out, os.path.basename(e['path'])), old, new - old) for e in manifest[m]['scenes'] if os.path.exists(os.path.join(out, os.path.basename(e['path']))))
            log(f'{m}: water-body: one level for the water that goes on across a border: {old:.3f} to {new:.3f} ({moved} water primitive(s) moved)')
        h = heights[m]
        lakes = sorted({moves[m].get(lv, lv) for lv in record[m]['lakes']} | ({moves[m][record[m]['sea']]} if record[m]['sea'] in moves[m] else set()))
        if record[m]['sea'] in moves[m]:
            h.pop('sea_level', None)
        h['lake_levels'] = lakes
        with open(os.path.join(out, m + '_height.json') + '.part', 'w', encoding='utf-8') as f:
            json.dump(h, f)
        glb_stage.again(os.replace, os.path.join(out, m + '_height.json') + '.part', os.path.join(out, m + '_height.json'))


def over_neighbour_pass(out, manifest, maps_, mids, log=print):
    """route22-slabs: EACH MAP DRAWS ITS OWN CELLS (over_neighbour.py). Past its edge, over a cell its neighbour draws itself (walked, or blocked and covered by the
    neighbour's own height file) and more than 0.6 above the neighbour's ground, a map's ground and rock pieces are cut away; the trees, hedges and boulders that stood on
    them go (the border's face is riser_skirt.apply's, once). A map the run did not make, a released map and a map with no height file are left; only the maps in
    question and their neighbours have their height files read.

    border-pass-silent: the maps go through the importer's ordered pool, the largest files first, a counted line per map ("field: borders <map> (n of N)"). A map
    writes only its own scene files and reads its neighbours' height files, which this pass never writes; the log lines and the scene entries' hashes are
    taken in the maps' own order, so the made files and the log are the same as from one core."""
    todo = [m for m in sorted(manifest) if not ((mids is not None and m not in mids) or m not in maps_ or (MAPS.get(m) or {}).get('released'))
            and os.path.exists(os.path.join(out, m + '_height.json'))]
    units, owner_of = [], {}
    for m in todo:
        scenes = [{'path': e['path'], 'building': bool(e.get('building'))} for e in manifest[m]['scenes']]
        for e in scenes:
            f = os.path.basename(e['path'])
            if owner_of.setdefault(f, m) != m:
                raise SystemExit(f'{m}: the scene file {f} is also {owner_of[f]}\'s: the border pass would have two maps write one file')
        units.append((out, m, scenes))

    def started(i, unit):
        end_step_line(f'field: borders {unit[1]} ({i + 1} of {len(todo)})')

    for unit, result in zip(units, par.run_ordered(stopped.Guard('borders', border_unit, whole=False), units, started=started, memory=True, gate='borders', initializer=pool_world, initargs=(maps_,),
                                                   longest_first=lambda unit: border_pass_size(out, unit[2]), unit_key=border_key, fresh=True, again_alone=True)):      # speed review rec 9: each map's own peak, in a process of its own
        if stopped.note(result):
            continue      # stop-named-not-fatal: this map's own rule raised: it keeps its files, the others go on, the end names it
        for line in result[0]:
            log(line)
        for e in manifest[unit[1]]['scenes']:
            if e['path'] in result[1]:
                e['sha256'] = result[1][e['path']]


def under_neighbour_buildings(out, manifest, maps_, mids, log=print):
    """one-island-rock-house: a building of one map that stands out over its neighbour is not run through by the neighbour's made rock. For every made map (`mids`,
    or every map of `manifest`) the rock of its ground file under the plan of a connected map's buildings is cut away, as under its own (sevii_ground). The buildings'
    files are only read. The entries' hashes are set. A map writes its own ground file alone, so the maps go to all workers; the hashes and the lines are taken in the
    maps' own order."""
    units, entries = [], {}
    for mid in sorted(manifest):
        if (mids is not None and mid not in mids) or mid not in maps_:
            continue
        ground = os.path.join(out, '%s_ground.glb' % mid)
        entry = [e for e in manifest[mid]['scenes'] if os.path.basename(e['path']) == os.path.basename(ground)]
        if not entry or not os.path.exists(ground):
            continue
        fm, beside = maps_[mid], []
        for c in fm.get('connections') or ():
            nb = maps_.get(c['map'])
            if nb is None or c['map'] not in manifest:
                continue
            off = c['offset']
            dx, dz = {'down': (off, len(fm['tiles'])), 'up': (off, -len(nb['tiles'])), 'left': (-len(nb['tiles'][0]), off), 'right': (len(fm['tiles'][0]), off)}[c['direction']]
            for e in manifest[c['map']]['scenes']:
                f = os.path.join(out, os.path.basename(e['path']))
                if e.get('building') and os.path.exists(f):
                    beside.append((f, dx, dz))
        if beside:
            units.append((out, mid, ground, beside))
            entries[mid] = entry[0]
    for mid, cut, sha in par.run_ordered(under_neighbour_unit, units, memory=True, gate='under', longest_first=under_neighbour_size, unit_key=under_neighbour_key):
        if cut:
            entries[mid]['sha256'] = sha
            log(f"{mid}: made rock: {cut} triangle(s) under a neighbour's building cut away")


def under_neighbour_unit(unit):
    """One map of `under_neighbour_buildings` in a worker process: (map, triangles cut, sha256 of the ground file as left or None)."""
    _, mid, ground, beside = unit
    plan = []
    for f, dx, dz in beside:
        plan += [(n, mat, [(v[0] + dx, v[1], v[2] + dz) for v in t]) for n, mat, t in world_fit.glb_triangles(f, materials=True)]
    plan = world_fit.building_plan(plan)
    cut = fence_run.cut_samples(ground, plan, lambda own: own.startswith('sevii_') and not own.startswith('sevii_floor')) if plan else 0
    if not cut:
        return mid, 0, None
    with open(ground, 'rb') as fh:
        return mid, cut, hashlib.sha256(fh.read()).hexdigest()


def under_neighbour_size(unit):
    return os.path.getsize(unit[2]) + sum(os.path.getsize(f) for f, _, _ in unit[3])


def under_neighbour_key(unit):
    return 'under:' + unit[1]


def border_key(unit):
    """The name a map of the borders pass keeps its own memory peak under (par.MemoryGate's kept figures); the wet rules' are 'wet:<map>'."""
    return 'borders:' + unit[1]


def border_pass_size(out, scenes):
    """The bytes of a map's scene files: what the border pass reads and cuts (the order the maps are handed to the pool, largest first)."""
    return sum(os.path.getsize(f) for f in (os.path.join(out, os.path.basename(e['path'])) for e in scenes) if os.path.exists(f))


def file_extent(path):
    """The cells a scene file's triangles reach, one more each way: (min x, max x, min z, max z), or None when the file cannot be read as a scene (every cell then counts)."""
    try:
        import numpy as np
        tris = world_fit.glb_triangles(path)
        if not tris:
            return None
        P = np.array([t for _, t in tris], dtype=float).reshape(-1, 3)
        return (int(np.floor(P[:, 0].min() + 0.5)) - 1, int(np.floor(P[:, 0].max() + 0.5)) + 1, int(np.floor(P[:, 2].min() + 0.5)) - 1, int(np.floor(P[:, 2].max() + 0.5)) + 1)
    except Exception:
        return None


@world_fit.kept_parses()
def border_unit(unit):
    """One map of the border pass in a worker process: ([log lines], {scene path: sha256 of the file as left} (empty when the map has nothing to cut)).
    The files of the map are held in memory for all its neighbours' cuts and written once at the end (glb_stage), with the bytes the separate writes left."""
    out, m, scenes = unit
    maps_ = pool_maps()
    heights = over_neighbour.Heights(out)      # the map's own, read as it is now: neighbours' height files are never written by this pass
    if heights.get(m) is None:
        return [], {}
    owners = {}
    level_of = over_neighbour.levels(maps_[m], maps_, heights, owners=owners) if any(c['map'] in maps_ for c in maps_[m].get('connections') or ()) else {}
    # route6-under-saffron: a map the game draws beside this one but FireRed does not connect (view_set): all of this map's pieces over its cells go
    far = {}
    for c, lv in over_neighbour.unconnected_levels(maps_[m], maps_, m, owners=far).items():
        if c not in level_of:
            level_of[c], owners[c] = lv, far[c]
    if not level_of:
        return [], {}
    files = [os.path.join(out, os.path.basename(e['path'])) for e in scenes
             if os.path.exists(os.path.join(out, os.path.basename(e['path']))) and not e['building'] and over_neighbour.is_glb(os.path.join(out, os.path.basename(e['path'])))]
    cut, trees, paved_cut = 0, 0, 0
    with glb_stage.staging(), wet_rules.holding_ground():
        walked = over_neighbour.walked_past_edge(maps_[m], maps_) & set(level_of)
        if walked:      # viridian-west-exit-lips: no torn step left on a walked cell
            level_of = over_neighbour.no_lips(level_of, walked, wet_rules.GroundAt(files))
        ground = None      # the ground the files draw, read again only after a cut changed it (a tree taken never does)
        extent = {f: file_extent(f) for f in files}      # a neighbour's cells outside a file's own extent cannot change a byte of it: the file is not asked about them
        for nb in sorted(set(owners.values())):
            sub = {c: lv for c, lv in level_of.items() if owners[c] == nb}
            live = []
            for f in files:
                ex = extent[f]
                sub_f = sub if ex is None else {c: lv for c, lv in sub.items() if ex[0] <= c[0] <= ex[1] and ex[2] <= c[1] <= ex[3]}
                if sub_f:
                    live.append((f, sub_f))
            if not live:
                continue
            far_nb = nb not in {c['map'] for c in maps_[m].get('connections') or ()}
            if far_nb:
                if ground is None:
                    ground = wet_rules.GroundAt(files).at
                for f, sub_f in live:
                    gone, _ = wet_rules.take_trees(f, sub_f, ground, kinds=('tree', 'hedge', 'boulder'))
                    trees += len(gone)
            n = sum(wet_rules.cut_ground(f, sub_f, which=far_cut_material if far_nb else seam_cut_material) for f, sub_f in live)
            n += sum(wet_rules.cut_water_over([f], sub_f) for f, sub_f in live)      # sea-past-edge: this map's sea past its edge over what the neighbour draws itself, whatever the heights
            if n:
                cut += n
                ground = wet_rules.GroundAt(files).at
                for f, sub_f in live:
                    gone, _ = wet_rules.take_trees(f, sub_f, ground, kinds=('tree', 'hedge', 'boulder'))
                    trees += len(gone)
        # indigo-floating-steps: a stair, paving or stone piece of this map over a cell a neighbour draws itself (a cell of `level_of`) goes whatever its height (no RISE test)
        # and whatever that cell wears: the neighbour's own ground is the floor there and a tread standing over it floats (Indigo Plateau's south treads over Route 23;
        # Saffron Connection's step group over Route 5's lawn)
        psub = over_neighbour.drawn_levels(level_of)
        if psub:
            def in_file(f):      # a cell outside a file's own extent cannot change a byte of it: the file is not asked about it (as the neighbours' cuts above)
                ex = extent[f]
                return psub if ex is None else {c: lv for c, lv in psub.items() if ex[0] <= c[0] <= ex[1] and ex[2] <= c[1] <= ex[3]}
            n = sum(wet_rules.cut_ground(f, sub_f, which=lambda own: scenery_kinds.kind(own) in ('paving', 'rock')) for f in files for sub_f in [in_file(f)] if sub_f)
            paved_cut = n
            cut += n
    wet_rules.forget_tree_pieces()
    shas = {e['path']: hashlib.sha256(open(os.path.join(out, os.path.basename(e['path'])), 'rb').read()).hexdigest()
            for e in scenes if os.path.join(out, os.path.basename(e['path'])) in files}
    lines = [f'{m}: {cut} ground or rock piece(s) over a cell a neighbour draws, more than {over_neighbour.RISE} above its ground, cut away; {trees} standing piece(s) with them (route22-slabs)'] if cut else []
    return lines, shas


def finish_stopped(log=print):
    """stop-named-not-fatal: the maps whose own rule raised in the last passes, one line each and all at once; the run ends with exit code 3 (`stopped.EXIT_STOPPED`)."""
    if stopped.report(log):
        raise SystemExit(stopped.exit_code())


def water_then_walls(out, mids, log=print, step=lambda name: None):
    """BUG-18d92d0a part 6: the wet rules (water_pass) edit the scenes (a bed, a bank, cut sheets, raised land), and <map>_walls.json is read from the scenes as
    written, so the walls are written AFTER the water pass over the same maps, in every path of the import."""
    with stopped.keeping(out):      # one folder of kept copies for the three passes: none of them makes it while the last one's is being taken away
        step('water pass')
        water_pass(out, log=print, mids=mids)
        water_clock('late bare', lambda: late_bare.run(out, mids, world(), log=log), log)      # route12-bridge-end: the LAST pass that changes a map's files (late_bare.py); the walls read the scenes, not the holes
        water_clock('far reach', lambda: far_reach.run(out, mids, world(), log=log), log)      # F4 (BUG-7ea60fd9): how far the model's land goes past each edge, into the height file
        step('walls')
        write_walls(out, mids, log=log)


def water_clock(name, step, log=print):
    """`field clock: water: <name> began|ended`, round one step of the water pass: the log of a whole run says which of them the pass's time went to."""
    t0 = time.time()
    log(step_clock.clock_line('water: ' + name, 'began', t0))
    got = step()
    t1 = time.time()
    log(step_clock.clock_line('water: ' + name, 'ended', t1, t1 - t0))
    return got


def water_pass(out, log=print, mids=None):
    """The wet rules (wet_rules.py) on every map of `out` that has a height file and a scenery entry, frozen or not, after the whole run's parts
    (`mids`: only these maps, the ones the run made; None is every map);
    then the water's top at each of its water cells, as the rules left its files (wet_rules.record_tops, BUG-6d255100)."""
    manifest = json.load(open(os.path.join(out, 'scenery.json'), encoding='utf-8'))
    maps_ = world()
    todo = [m for m in manifest if (mids is None or m in mids) and m in maps_ and os.path.exists(os.path.join(out, m + '_height.json'))]
    water_clock('neighbour buildings', lambda: under_neighbour_buildings(out, manifest, maps_, mids, log=log), log)
    water_clock('borders', lambda: over_neighbour_pass(out, manifest, maps_, mids, log=log), log)      # route22-slabs: first, on the files as the parts wrote them; the entries are saved with the pass's own below
    def bare(step, func):
        # A step over the whole run is no map's: never stopped.note'd (the updater would ask for a map of that name). It is said, and the run goes on.
        try:
            func()
        except Exception as e:  # noqa: BLE001
            if stopped.not_the_maps(e):
                raise
            log(f'field: FAILED, the step {step} over the whole run is left out: {type(e).__name__}: {e}')
    water_clock('level', lambda: bare('water level', lambda: one_level_per_body(out, manifest, maps_, log=log)), log)
    if any(m == 'pallet' or manifest[m].get('sevii') for m in todo):      # only a run that makes an island, or Pallet (its foam goes in this pass, and a later run may make an island alone)
        bare('sevii foam', lambda: wet_rules.freeze_sevii_donor(out, log=log))      # lawn-water-notches: Kanto's foam row frozen before any map's wet rules run, so a Sevii island never waits on Pallet's turn
    # water-pass-parallel: a map's wet rules read its own files and world.json's tiles (`maps_`), never another map's file, and write its own files
    # and its own entry of scenery.json. So the maps go through the importer's ordered pool (memory gate and worker rule as every other step: par.run_ordered),
    # each with a manifest file of its own holding its entry; the entries are put into scenery.json once, here, after the last map. A map's failure
    # stops the pass, as before (run_ordered raises it here and scenery.json is left as it was).
    # riser_skirt reads the height files of a map's neighbours: handed to each map as they are now, before any map's wet rules change one.
    before = {}

    def as_begun(nid):
        if nid not in before:
            path = os.path.join(out, nid + '_height.json')
            h = json.load(open(path, encoding='utf-8')) if os.path.exists(path) else None
            before[nid] = h and dict(res=h['res'], grid=h['grid'], holes=h.get('holes'))
        return before[nid]
    units = [(out, m, manifest[m], {c['map']: as_begun(c['map']) for c in maps_[m].get('connections') or () if as_begun(c['map'])}) for m in todo]
    began, clocks = {}, []

    def started(i, unit):
        began[i] = time.time()
        end_step_line(f'field: wet rules {unit[1]} ({i + 1} of {len(todo)})')

    def finished(i, unit, result):
        if isinstance(result, stopped.Stopped):
            return
        for line in result[1]:
            log(line)
        clocks.append(result[4])      # speed: which rule the map's time went to
        end_step_line(f'field: wet rules {unit[1]} took {result[3]:.1f} s')

    wet_began = time.time()
    log(step_clock.clock_line('water: wet rules', 'began', wet_began))
    with stopped.keeping(out):
        for got in par.run_ordered(stopped.Guard('wet rules', wet_unit, others=tuple(maps_)), units, started=started, finished=finished, memory=True, gate='wet', initializer=pool_world, initargs=(maps_,), longest_first=lambda unit: water_pass_size(out, unit[2]),
                                                  unit_key=lambda unit: 'wet:' + unit[1], fresh=True, again_alone=True):      # speed review rec 2: each map's own peak, in a process of its own
            if stopped.note(got):
                continue      # stop-named-not-fatal: its files are put back, its scenery entry is as it was
            mid, entry = got[0], got[2]
            manifest[mid] = entry
    log(step_clock.clock_line('water: wet rules', 'ended', time.time(), time.time() - wet_began))
    for line in step_clock.rule_lines('water: wet', clocks, wet_began):
        log(line)
    path = os.path.join(out, 'scenery.json')

    def save():
        with open(path + '.part', 'w', encoding='utf-8') as fh:
            json.dump(manifest, fh, indent=1)
        glb_stage.again(os.replace, path + '.part', path)
    save()      # ahead of the last step: its error never costs the list of the maps the run made

    def towns(unit):
        left = json.loads(json.dumps(manifest))
        return {m: left[m] for m in same_town.apply(out, left, maps_, log=log)}
    # saffron-from-the-routes: after every map, so the town's houses are made. The endings name copies, not links: the step writes the height file in place.
    piece = next(iter(same_town.PIECE_OF))
    if piece not in manifest:
        return
    with stopped.keeping(out):
        got = stopped.Guard('same town', towns, whole=('.json', '.glb'), others=tuple(maps_))((out, piece))
    if not stopped.note(got) and got:
        manifest.update(got)
        save()


def water_pass_size(out, entry):
    """How much a map's wet rules have to read, for the order the maps are handed to the pool (par.run_ordered `longest_first`): the bytes of the files its
    scenery entry names that the rules read (its ground, its water and the rest of its scenes), not the ones the rules write themselves (bed, bank, foam,
    skirt). Nothing measured in the run; a file that is not there counts nothing."""
    total = 0
    for scene in entry.get('scenes', []):
        name = os.path.basename(scene['path'])
        if name.endswith(('_bed.glb', '_bank.glb', '_foam.glb', '_skirt.glb')):
            continue
        try:
            total += os.path.getsize(os.path.join(out, name))
        except OSError:
            pass
    return total


POOL_WORLD = None      # the world table a pool worker was started with (pool_world): handed over once per worker, not read again for each map


def pool_world(maps):
    """A pool worker's start (par.run_ordered `initializer`): the world table the parent used, so a worker reads what the parent reads."""
    global POOL_WORLD
    POOL_WORLD = maps


def pool_maps():
    return POOL_WORLD if POOL_WORLD is not None else world()


def wet_unit(unit):
    """One map's wet rules in a worker process (wet_unit_made), under FR3D_PROFILE_PARTS=<dir> in one cProfile file `wet-<map>-<pid>.prof`."""
    import profile_parts      # as the rooms importer: unset, the call is made as ever
    return profile_parts.run_named('wet-' + unit[1], lambda: wet_unit_made(unit))


def wet_map(mid, fm):
    """CAVE-FALLS-STAIRS part W: the map the wet rules read. A model cave (a row of the table, terraced) has its currents and falls as water ('W') for them, as
    its letters are. A cave the Sevii rules make (sevii_maps, rowless_caves) draws every water cell of area_rules.cave_water as the game's own pond
    (make_sevii: stand_in.cave_ponds), so the wet rules read it as it is: one sheet a cell, never two."""
    if fm.get('map_type') == 'MAP_TYPE_UNDERGROUND' and MAPS.get(mid, {}).get('terraced') and mid in plan():
        return area_rules.cave_wet(fm)
    if MAPS.get(mid, {}).get('released'):
        return dict(fm, steps_kept=True)      # its files are the released importer's: a step inside a walked cell stays (Pallet's west edge)
    return fm


@world_fit.kept_parses()      # every step of the unit reads the same files: parsed once while unchanged
def wet_unit_made(unit):
    """One map's wet rules (wet_rules.apply, then record_tops) in a worker process: (map, the log lines, its scenery entry as left, seconds). The map's entry
    goes into a manifest file of its own (`scenery-wet-<map>.json`, removed after), so no two maps write one file; the lines come back to be logged in the
    order the maps finish."""
    out, mid, entry = unit[:3]
    beside = unit[3] if len(unit) > 3 else None      # the neighbours' heights as the pass began (water_pass)
    t0 = time.time()
    laps = step_clock.Laps()
    maps_ = pool_maps()
    lines = []
    private = f'scenery-wet-{mid}.json'
    path = os.path.join(out, private)
    with open(path, 'w', encoding='utf-8') as fh:
        json.dump({mid: entry}, fh, indent=1)
    wet_rules.MANIFEST = private
    try:
        fm_ = wet_map(mid, maps_[mid])
        sea_ = border_sea_cells(fm_, maps_, open_edge=True) if 'connections' in fm_ else None      # a map of the real world always has them
        ponds_ = frozenset(c for g in area_rules.pond_groups(fm_, sea_) for c in g) if sea_ is not None else frozenset()      # BANK-RING: the waters inside the map (rule P's own gate)
        wet_rules.apply(out, mid, fm_, log=lines.append, maps=maps_, ponds=ponds_, lap=laps.lap)
        laps.lap('banks, water drawn and trees')
        wet_rules.record_tops(out, mid, maps_[mid], log=lines.append)
        laps.lap('water tops')
        with open(path, encoding='utf-8') as fh:
            left = json.load(fh)
        if left[mid].get('cave') and glow_decals.apply(out, mid, left[mid], log=lines.append):      # BUG-2ade1ce1
            with open(path, 'w', encoding='utf-8') as fh:
                json.dump(left, fh, indent=1)
        laps.lap('glow_decals')
        if not (MAPS.get(mid) or {}).get('released') and not left[mid].get('cave') and rock_tips.apply(out, mid, maps_[mid], left[mid], log=lines.append):      # BUG-d0f4ae90
            with open(path, 'w', encoding='utf-8') as fh:
                json.dump(left, fh, indent=1)
        laps.lap('rock_tips')
        if not (MAPS.get(mid) or {}).get('released') and not left[mid].get('cave') and hung_layers.apply(out, mid, maps_[mid], left[mid], log=lines.append):      # BUG-d6780992: before the passes that read the scenes
            with open(path, 'w', encoding='utf-8') as fh:
                json.dump(left, fh, indent=1)
        laps.lap('hung_layers')
        if not (MAPS.get(mid) or {}).get('released') and not left[mid].get('cave') and low_over_walked.apply(out, mid, maps_[mid], left[mid], log=lines.append, maps=maps_):      # BUG-2601b098
            with open(path, 'w', encoding='utf-8') as fh:
                json.dump(left, fh, indent=1)
        laps.lap('low_over_walked')
        with open(path, encoding='utf-8') as fh:
            left = json.load(fh)
        if not (MAPS.get(mid) or {}).get('released') and ledge_paving.apply(out, mid, maps_[mid], left[mid], log=lines.append):      # h03: a ledge in a paved yard wears the paving on top
            with open(path, 'w', encoding='utf-8') as fh:
                json.dump(left, fh, indent=1)
        laps.lap('ledge_paving')
        if not left[mid].get('cave'):      # D-1352: a cave's floor is closed by its plan
            riser_skirt.apply(out, mid, maps_[mid], log=lines.append, maps=maps_, beside=beside)      # BUG-566bf2ad: the skirt under an open rim, the map's own files only
            laps.lap('riser_skirt')
        cave_mouth.apply(out, mid, maps_[mid], log=lines.append, maps=maps_)      # BUG-3d511dda: a cave mouth over the floor of an underground room is set into the wall
        laps.lap('cave_mouth')
        entrance_slab.apply(out, mid, maps_[mid], log=lines.append, maps=maps_)      # gate-entrance-slab: a building's doorway box is a thin slab in the doorway
        laps.lap('entrance_slab')
        decal_late.apply(out, mid, log=lines.append)      # saffron-strips: the scenes' shadow decals lie on the ground the passes left (a vertex under it or over no ground made thin black lines)
        laps.lap('decal_late')
        entry = json.load(open(path, encoding='utf-8'))[mid]
        hill_mound.apply(out, mid, maps_[mid], log=lines.append, maps=maps_)      # hill-foot-lime: a grass mound over a hill's blocked cells
        laps.lap('hill_mound')
        entry = json.load(open(path, encoding='utf-8'))[mid]
        one_sea_files.apply(out, entry, maps_[mid], maps_, log=lines.append, mid=mid)      # one-sea: the open sea is the game's one sheet
        laps.lap('one_sea_files')
        if not (MAPS.get(mid) or {}).get('released') and not entry.get('cave'):      # the plan lays a cave's floor and no sky is seen there
            building_foot.apply(out, mid, maps_[mid], entry, log=lines.append)      # BUG-d6780992: no building's wing ends in the air
            laps.lap('building_foot')
            lip_close.apply(out, mid, entry, log=lines.append)      # BUG-7c8994d1: no sky between a lip and the face under it
            laps.lap('lip_close')
    finally:
        wet_rules.MANIFEST = 'scenery.json'
        if os.path.exists(path):
            os.remove(path)
    return mid, lines, entry, time.time() - t0, laps.seconds


def in_whole_order(out, order):
    """scenery.json as a whole import writes it: the maps the released importer made first (as they stand), then the maps of `order` in its order."""
    path = os.path.join(out, 'scenery.json')
    held = json.load(open(path, encoding='utf-8'))
    ordered = {k: v for k, v in held.items() if k not in order}
    ordered.update({k: held[k] for k in order if k in held})
    with open(path + '.order', 'w', encoding='utf-8') as fh:      # written whole, then put in place: a stop here never cuts the list short
        json.dump(ordered, fh, indent=1)
    glb_stage.again(os.replace, path + '.order', path)


def keep_entries(base, made):
    """A manifest that holds `base`'s entries in its order with `made`'s put over them (new ones last): the manifest after a run that made some maps."""
    out = dict(base)
    out.update(made)
    return out


def map_files(out, mid):
    """The files of one map in `out`: what this importer writes for it (<map>_<n>.glb, _fills.glb, _things.glb, _height.json, _kept.json,
    _walls.json, and 1.3.0's border file (map name + _border + .glb); the map's name alone before the underscore, so route2 is not route24 and viridian is not viridian_forest) and the files its
    scenery.json entry names (its scenes, heights and kept file)."""
    mine = re.compile('^' + re.escape(mid) + r'_(\d+\.glb|fills\.glb|things\.glb|height\.json|kept\.json|walls\.json|border\.glb)$')      # border.glb: 1.3.0's border file of the map, no rule writes it now (held-stack-2)
    found = {f for f in os.listdir(out) if mine.match(f)}
    path = os.path.join(out, 'scenery.json')
    entry = json.load(open(path, encoding='utf-8')).get(mid) if os.path.exists(path) else None
    for named in [s.get('path') for s in (entry or {}).get('scenes', [])] + [(entry or {}).get('heights'), (entry or {}).get('kept')]:
        if named and os.path.exists(os.path.join(out, os.path.basename(named))):
            found.add(os.path.basename(named))
    return sorted(found)


def hold_maps(out, held, mids):
    """The files of `mids` kept in `held` before they are cleared, for a map whose part stops (`put_back_stopped`)."""
    shutil.rmtree(held, ignore_errors=True)
    for mid in mids:
        os.makedirs(os.path.join(held, mid))
        for f in stopped.owned(out, mid, MAPS):      # every file of the map, its water, bank and foam too
            glb_stage.again(shutil.copy2, os.path.join(out, f), os.path.join(held, mid, f))


def put_back_stopped(out, held, mids, log=print):
    """A map of `mids` (its part stopped) stays as it was: its files were cleared before the parts while its scenery.json entry went on naming them, and Setup
    copies `out` into the game after a run that only stopped maps (exit 3). What the stopped part left of it goes, the held files come back."""
    for mid in mids:
        kept = os.path.join(held, mid)
        if not os.path.isdir(kept):
            continue
        for f in stopped.owned(out, mid, MAPS):
            remove_when_free(os.path.join(out, f))
        for f in os.listdir(kept):
            glb_stage.again(shutil.copy2, os.path.join(kept, f), os.path.join(out, f))
        log(f'field: {mid} stopped: its files are as they were before this run')


def remove_when_free(path, tries=120, pause=0.25):
    """os.remove, waiting for a program that has the file open for a moment (a virus scan, the search index, a reader): Windows refuses to remove an open
    file (WinError 32), and one held file stopped a run of 160 maps. Still held after all the tries, the error stands."""
    for n in range(tries):
        try:
            return os.remove(path)
        except PermissionError:
            if n == tries - 1:
                raise
            time.sleep(pause)


def clear_maps(out, mids):
    """A run of some maps starts with those maps empty, as a whole run (which clears the whole folder) does: a file a map's new rows no longer make
    must not stay behind. Returns the files removed."""
    gone = [f for mid in mids for f in map_files(out, mid)]
    for f in gone:
        remove_when_free(os.path.join(out, f))
    return gone


def add_roof_heights(out, mid):
    """D-862: the height file of a map the released importer made (tools/letsgo_released, kept byte for byte) has its building boxes as
    (x0, x1, z0, z1) with no roof height. Each box gets its fifth number, the highest point of the building's triangles in the written
    models (`world_fit.building_boxes`, the rule of every other map), and the footprint must be the one the released importer wrote: a
    difference stops with the map and the box. A file whose boxes already have five numbers is left as it is."""
    manifest = json.load(open(os.path.join(out, 'scenery.json'), encoding='utf-8'))
    path = os.path.join(out, mid + '_height.json')
    heights = json.load(open(path, encoding='utf-8'))
    if all(len(b) == 5 for b in heights['buildings']):
        return
    mat_tris = [t for e in manifest[mid]['scenes'] for t in world_fit.glb_triangles(os.path.join(out, os.path.basename(e['path'])), materials=True)]
    boxes = world_fit.building_boxes(mat_tris)
    old = [list(b) for b in heights['buildings']]
    if [list(b[:4]) for b in boxes] != [b[:4] for b in old]:
        raise ValueError("%s: the released importer's building boxes %s are not the footprints of the written models %s" % (mid, old, [list(b) for b in boxes]))
    heights['buildings'] = [list(b) for b in boxes]
    with open(path + '.part', 'w') as f:
        json.dump(heights, f)
    glb_stage.again(os.replace, path + '.part', path)


def cover_model_walls_and_bodies(mid, fm, maps, heights, mat_tris, cave, log=print):
    """vp-cobble-rest (D-1273, G3) and cobble-all-maps (D-703): the cover of a map's stone cells, in this order. (1) A stone cell the model's own wall (rock or
    building pieces, `mat_tris`: [(path, material, triangle)]) lies on is covered by it: the game stands its kit cube only where nothing of the model's lies.
    Cover counts the area a piece fills, so a thin cliff piece along a cell left it under half and the cube stood in front of it too. (2) A blocked stone cell of
    a FireRed building body that is still bare gets cover 1.0 and is written to the height file's `no_cube` (write_walls leaves it out of <map>_walls.json:
    the game zeroes the cover of every cell that file lists, and its cube would stand again)."""
    model_wall = area_rules.stone_cells_a_model_wall_touches(
        fm, heights['cover'], [tuple((v[0], v[2]) for v in t) for p_, m_, t in mat_tris if scenery_kinds.kind(m_, cave) in ('rock', 'building') and not world_fit.walk_through(p_)])
    for x, z in model_wall:
        heights['cover'][z][x] = 1.0
    if model_wall:
        log(f'{mid}: {len(model_wall)} stone cell(s) FireRed blocks that the models own wall lies on are covered by it: the game stands no cube there')
    bodies = cover_bare_bodies(fm, maps, heights['cover'], log=lambda *a: log(*a))
    if bodies:
        heights['no_cube'] = sorted({tuple(c) for c in heights.get('no_cube', [])} | set(bodies))
    return bodies


def cover_bare_bodies(fm, fms, cover, log=print):
    """cobble-all-maps (D-703, D-1277 extended from the released maps to every map): the blocked stone cells of a FireRed building body that Let's Go's piece
    leaves under half covered (door_rule.bare_body_cells) get cover 1.0: the game stands no cube on them, nothing is drawn, they stay blocked.
    Returns the cells (sorted)."""
    cells = door_rule.bare_body_cells(fm, fms, cover)
    for x, z in cells:
        cover[z][x] = 1.0
    if cells:
        log(f"{fm['id']}: {len(cells)} blocked stone cell(s) of a building body FireRed has more of than Let's Go draws get no cube: {cells}")
    return cells


def released_body_cover(out, fms, log=print):
    """pallet-cube-cells (D-1273, the coordinator's pick): a blocked stone cell of FireRed's building body (door_rule.drawn_body_cells) that the height file of a
    released map leaves under half covered (cover under 0.5: Let's Go's building is narrower than FireRed's, Pallet's lab 5 cells against 7) is that
    building's cell: cover 1.0, so the game stands no cube on it. The cell stays blocked; nothing is drawn there."""
    for mid in sorted(m for m, v in MAPS.items() if v.get('released')):
        fm = fms[mid]
        path = os.path.join(out, mid + '_height.json')
        heights = json.load(open(path, encoding='utf-8'))
        cells = cover_bare_bodies(fm, fms, heights['cover'], lambda *a: None)
        if not cells:
            continue
        heights['no_cube'] = sorted({tuple(c) for c in heights.get('no_cube', [])} | set(cells))
        for x, z in cells:
            heights['cover'][z][x] = 1.0
        with open(path + '.part', 'w') as fh:
            json.dump(heights, fh)
        glb_stage.again(os.replace, path + '.part', path)
        log(f'{mid}: {len(cells)} blocked stone cell(s) of a building body FireRed has more of than Let\'s Go draws get no cube: {cells}')


DOOR_TABLE_ENV = 'FR3D_LETSGO_DOOR_TABLE'


@step_clock.startup('door table')
def door_table(models):
    """The doors (with their kinds) and the boxes of every model of the world table, as a part process's `candidates` needs them:
    {(area, model, root): Models.doors_of}. One model read at a time."""
    return {k: models.doors_of(*k) for k in table_model_keys()}


def table_model_keys():
    """The models of the world table, sorted: (area, model, root) for each."""
    return sorted({(r['area'], r['model'], (r['root'][0], r['root'][1], SCALE)) for rows in plan().values() for r in rows})


_DOOR_MODELS = None      # a door-table worker's own Models, over a work folder of its own (no two processes write one)


def _door_start(romfs, work):
    global _DOOR_MODELS
    _DOOR_MODELS = Models(romfs, os.path.join(work, 'doors-%d' % os.getpid()))


def _door_unit(key):
    """One model of the table: its doors and boxes (Models.doors_of), made in a worker."""
    return _DOOR_MODELS.doors_of(*key)


def door_table_in_workers(romfs, work, n=None):
    """door_table, the models read by worker processes (par.run_ordered) instead of one after another in the parent while every other process waits (98 s of the
    1221 import's 104 s door handover): each model's doors depend on that model alone, so the table is the same, in the same order. Each worker reads over a work
    folder of its own, taken away again."""
    keys = table_model_keys()
    try:
        made = par.run_ordered(_door_unit, keys, n=n, initializer=_door_start, initargs=(romfs, work))
    finally:
        for f in glob.glob(os.path.join(glob.escape(work), 'doors-*')):
            shutil.rmtree(f, ignore_errors=True)
    return dict(zip(keys, made))


def hand_over_doors(romfs, work, log=print):
    """Once per run, before its part processes start: the door table is computed here and written to this run's work folder, and the
    part processes (which inherit this environment) read it from there. Each part used to read every model of the table for it
    (2407 s over the 58 parts that call `candidates` in the 12-09 full import). The file is made by this call and named only in this
    process's environment: no part reads a file an earlier run left."""
    path = os.path.join(work, 'door-table.bin')
    cache = import_cache.folder()      # developers' trial imports only (FR3D_LETSGO_CACHE); Setup has none: it computes the table as ever
    k = None
    if cache:
        keys = sorted((r['area'], r['model'], (r['root'][0], r['root'][1], SCALE)) for rows in plan().values() for r in rows)
        k = import_cache.key('door-table', import_cache.door_table_digest(), import_cache.romfs_identity(romfs), keys)
        if import_cache.get_file(cache, 'door-table', k, path):
            os.environ[DOOR_TABLE_ENV] = path
            log(f'door table: the doors of {len(door_table_file.read(path))} models of the table, from the cache (key {k[:12]})')
            log(step_clock.startup_line())
            return path
    table = door_table_in_workers(romfs, work)
    door_table_file.write(path, table)
    if cache:
        import_cache.put_file(cache, 'door-table', k, path)
        import_cache.prune(cache, 'door-table')
    os.environ[DOOR_TABLE_ENV] = path
    log(f'door table: the doors of {len(table)} models of the table, made once and handed to the parts')
    log(step_clock.startup_line())
    return path


def _file_digest(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for chunk in iter(lambda: f.read(1 << 20), b''):
            h.update(chunk)
    return h.hexdigest()


def released_cache_key(romfs, named):
    """The key of the released importer's cached result: the importer's code (this folder's and the released importer's), the game's model files,
    the world table both read, the maps that are released, and whether the run is an update (a manifest held) or a whole one."""
    tree_data = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'data')      # the released importer reads its own tree's world table
    worlds = sorted({os.path.abspath(register_areas.world_path()), os.path.abspath(os.path.join(tree_data, 'world' + '.json'))})
    return import_cache.key('released', import_cache.released_digest(), import_cache.romfs_identity(romfs), [_file_digest(w) for w in worlds],
                            sorted(m for m, v in MAPS.items() if v.get('released')), bool(named))


def released_cache_snapshot(out):
    """What `out` holds now: file -> (size, modified time), and its folders."""
    files, dirs = {}, []
    for e in os.scandir(out):
        if e.is_dir():
            dirs.append(e.name)
        else:
            st = e.stat()
            files[e.name] = (st.st_size, st.st_mtime_ns)
    return files, sorted(dirs)


def released_cache_store(cache, k, out, before, named):
    """After the released importer and its rewrites: the files that are new or written since `before` (scenery.json apart) and the released
    maps' entries of the manifest. A run that made a folder or removed a file is not cached (it is made again next time)."""
    files0, dirs0 = before
    files1, dirs1 = released_cache_snapshot(out)
    if dirs1 != dirs0 or set(files0) - set(files1):
        return
    changed = sorted(n for n, v in files1.items() if files0.get(n) != v and n != 'scenery.json')
    dest = import_cache.entry_path(cache, 'released', k)
    tmp = dest + '.part%d' % os.getpid()
    shutil.rmtree(tmp, ignore_errors=True)
    os.makedirs(tmp)
    for n in changed:
        shutil.copyfile(os.path.join(out, n), os.path.join(tmp, 'f_' + n))
    manifest = json.load(open(os.path.join(out, 'scenery.json'), encoding='utf-8'))
    released = sorted(m for m, v in MAPS.items() if v.get('released'))
    with open(os.path.join(tmp, 'entries.json'), 'w', encoding='utf-8') as f:
        json.dump({'files': changed, 'entries': {m: manifest[m] for m in released if m in manifest}, 'order': list(manifest)}, f)
    if named:
        pass
    else:
        shutil.copyfile(os.path.join(out, 'scenery.json'), os.path.join(tmp, 'scenery.json'))
    try:
        os.rename(tmp, dest)
        import_cache.prune(cache, 'released')
    except OSError:
        shutil.rmtree(tmp, ignore_errors=True)      # another run stored it first: the same bytes


def released_cache_restore(cache, k, out, named):
    """Puts the cached released maps into `out` as the released importer and its rewrites leave them; False when the cache holds none under this key."""
    src = import_cache.entry_path(cache, 'released', k)
    if not os.path.isfile(os.path.join(src, 'entries.json')):
        return False
    info = json.load(open(os.path.join(src, 'entries.json'), encoding='utf-8'))
    path = os.path.join(out, 'scenery.json')
    held = json.load(open(path, encoding='utf-8')) if named and os.path.exists(path) else {}
    for n in info['files']:
        shutil.copyfile(os.path.join(src, 'f_' + n), os.path.join(out, n))
    if named:
        json.dump(keep_entries(held, info['entries']), open(path, 'w', encoding='utf-8'), indent=1)
    else:
        shutil.copyfile(os.path.join(src, 'scenery.json'), path)
    return True


def main(romfs, out, work, only=None, log=print):
    os.makedirs(out, exist_ok=True)
    os.makedirs(work, exist_ok=True)
    timeline = step_clock.run_timeline()      # `field clock:` lines: when each phase of the run began and ended (a part's process says none)
    # find-building-doors-black-holes: the door models' pictures, exported once here (the maps are made in processes of their own)
    timeline.to('door pictures')
    export_door_pictures(romfs, work, log, parent=only is None)
    timeline.to('update plan')
    if only is None:
        # What a player's Setup runs: the maps already released (MAPS with released=True) are made by the importer that
        # made them (tools/letsgo_released, the release's own file and helpers), so their files stay byte for byte what
        # they were; then the new maps are made here and added to the same scenery.json.
        import subprocess
        os.environ['FR3D_LETSGO_WORK'] = work        # one work folder: area02's pictures are exported once for both importers
        # One folder for the crown owners of every forest mesh the import reads (gf2glb.kept_owners): every map's process reads and adds to it.
        os.environ.setdefault('FR3D_CROWN_OWNERS', os.path.join(work, 'crown-owners'))
        # And helpers that search a model's meshes while the map's process goes on converting (gf2glb.prefetch_owners): a quarter of the cores,
        # at most four, for each map's process (two or three maps run at once, each held back by memory, not by cores).
        os.environ.setdefault('FR3D_CROWN_WORKERS', str(max(1, min(4, (os.cpu_count() or 4) // 4))))
        # Setup shows a player the import moving and counts each "field: <area> (n of N)" line as progress (a long run
        # is never taken for a stuck one): one line as each area begins, N the areas made here.
        # SV-A: the Sevii maps made by rule (no row, none released) come last, in parts of their own: a whole run makes them too.
        named = [m for m in (os.environ.get('FR3D_LETSGO_FIELD_MAPS') or '').split(',') if m]
        os.environ['FR3D_MAP_KEYS_REACH'] = key_globals(romfs, out)[1]      # computed once here, read by every part
        whole = None
        cascade = None      # an update: the maps that read a named map, made only when what they read of it changed (Cascade)
        say = lambda line: print(line, flush=True)      # noqa: E731
        standing = set()
        if not named and goes_on.on():      # D-1426: the maps a stopped run finished are taken as they are
            maps_ = world()
            remade = keyed_plan(out, romfs, [], maps_)
            carried, keys = map_keys.unpassed(out)['maps'], map_keys.load(out)
            covered = [m for m in field_order(None)[0] if m in plan() and m in maps_]
            if goes_on.stage_done(carried, covered, keys, remade):
                named = sorted(m for m, v in MAPS.items() if v.get('released'))      # an update of the released maps only: every other map stays
                say('field: every map was finished by the run that stopped: kept')
            else:
                standing = set(goes_on.standing_maps(carried, keys, remade))
                say(f'field: {len(standing)} maps were finished by the run that stopped: kept')
        if named:
            # A map is made against the files of the maps before it (R1): the maps that read a named map are made again with it, as a whole
            # import makes them against its new files, when what they read of it changed (Cascade; all of them with parts of several maps).
            field_order(','.join(named))      # a name that is no map stops the run before anything is cleared
            gone = released_without_entries(out)
            if gone:      # the released maps are made only when a row names one: a game that lacks their entries is made whole, not by area
                raise SystemExit(f'FR3D_LETSGO_FIELD_MAPS: scenery.json holds no entry for the released maps {gone}; make the whole scenery')
            whole = field_order(None)[1]
            maps_ = world()
            # SETUP-MAP-CACHE: with keys in the install, the maps a row names are made again only when their key moved (a keyed row), or the row says so.
            named = keyed_plan(out, romfs, named, maps_)
            if not named:
                say('field: no map to make again: every key stands')
                left = passes_over(out, [])
                if left:
                    water_then_walls(out, left, log=log, step=timeline.to)
                    in_whole_order(out, whole)
                finish_keys(out, romfs, maps_)
                if stopped.STOPPED:      # the report and exit 3 are behind the keys: left ahead of them, the passes stayed marked unended and the next run made every map again
                    timeline.end()
                    finish_stopped(log)
                timeline.end()
                return
            named, readers = update_plan(out, named, whole, maps_)
            if readers and cascade_wanted():
                say(f'field: made again only if what they read changed, for they read {", ".join(named)}: {", ".join(readers)}')
                cascade = Cascade(out, work, maps_, named, readers, whole, log=say)
                # before the released importer and before anything is cleared: the files the readers read, as the folder holds them
                cascade.keep_before(released=sorted(m for m, v in MAPS.items() if v.get('released')) if any(MAPS.get(m, {}).get('released') for m in named) else ())
            elif readers:
                say(f'field: also made again, for they read {", ".join(named)}: {", ".join(readers)}')
            named = with_dependents(named, whole, maps_)      # every map of the run, in with_dependents' order (the readers' turns come in it)
            os.environ['FR3D_LETSGO_FIELD_MAPS'] = ','.join(named)
        only, order = field_order(os.environ.get('FR3D_LETSGO_FIELD_MAPS'))
        # SETUP-BY-AREA: an update whose rows name some maps makes those maps over what the game has (Setup copies it into `out`); every
        # other map keeps its files. A named map that is released is made by the released importer, which makes every released map.
        released_named = [m for m in named if MAPS.get(m, {}).get('released')]
        print(f'field: the released areas (0 of {len(order)})', flush=True)
        released = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'letsgo_released', 'import_letsgo_field.py')
        released_ran = bool(not named or released_named)
        timeline.to('released importer and its rewrites')
        if not named or released_named:      # a run of other maps makes no released map: their files, hashes and roof heights stay as they are
            # Developers' trial imports (FR3D_LETSGO_CACHE): what this block makes of the released maps is a pure function of the importer's code, the
            # game's files and the world table: made once, copied back after (import_cache). Setup sets no cache: the block runs as ever.
            cache = None if os.environ.get('FR3D_LETSGO_RELEASED_DONE') else import_cache.folder()
            cache_key = released_cache_key(romfs, bool(named)) if cache else None
            if cache and released_cache_restore(cache, cache_key, out, bool(named)):
                print(f'field: the released maps are copied from the cache (key {cache_key[:12]}), not made again', flush=True)
            else:
                before = released_cache_snapshot(out) if cache else None
                stamps = mips.file_stamps(out) if os.path.isdir(out) else {}      # what this stage writes is what it hashes again
                if not os.environ.get('FR3D_LETSGO_RELEASED_DONE'):      # developers: `out` already holds what the released importer makes (a comparison of two runs)
                    path_ = os.path.join(out, 'scenery.json')
                    held = json.load(open(path_, encoding='utf-8')) if (named or standing) and os.path.exists(path_) else {}
                    subprocess.run([sys.executable, '-I', '-u', released, romfs, out], check=True)
                    if held:      # the released importer starts its manifest empty: the entries of the maps this run does not make stay
                        json.dump(keep_entries(held, json.load(open(path_, encoding='utf-8'))), open(path_, 'w', encoding='utf-8'), indent=1)
                released_cut_cards(out, Models(romfs, work), log=lambda *a: print(*a, flush=True))
                released_tree_cut_in_workers(out, romfs, work, world(), log=lambda *a: print(*a, flush=True))
                released_bank_end(out, log=lambda *a: print(*a, flush=True))      # pallet-bank-end
                released_shared_rock(out, world(), log=lambda *a: print(*a, flush=True))      # kanto-steps
                # The released importer writes its pictures as PNG with no chain: they are written again with their chains and ramps clamped, as
                # every other picture of the game (mips.py, row scenery-textures-decoded); nothing else of the released files changes.
                for mid in sorted(m for m, v in MAPS.items() if v.get('released')):
                    for f in sorted(os.listdir(out)):
                        if f.startswith(mid + '_') and f.endswith('.glb'):
                            print(f'{f}: {mips.rewrite_glb(os.path.join(out, f))} pictures written with their chains', flush=True)
                # D-862 (#828): the released importer wrote each building's box with its footprint only; the roof height the game's camera takes is
                # read from the same written models, by the same rule as every other map's (world_fit.building_boxes), and the footprint must be the one
                # the released importer wrote.
                for mid in sorted(m for m, v in MAPS.items() if v.get('released')):
                    add_roof_heights(out, mid)
                released_body_cover(out, world(), log=lambda *a: print(*a, flush=True))      # pallet-cube-cells
                # find-building-doors-black-holes: the released maps' doors (their files stay byte for byte; the doors are one more scene of each)
                released_door_panels(out, Models(romfs, work), world(), log=lambda *a: print(*a, flush=True))
                # scenery.json names each file's sha256: the files written again get theirs (found by rule 19: Pallet Town's and Route 1's
                # entries kept the released bytes' hashes).
                for p in mips.rehash_manifest(os.path.join(out, 'scenery.json'), os.path.dirname(os.path.abspath(out)), import_cache.HashMemory(cache) if cache else None,
                                              since=stamps, of=[m for m, v in MAPS.items() if v.get('released')]):
                    print(f'scenery.json: {p} hashed again', flush=True)
                if cache:
                    released_cache_store(cache, cache_key, out, before, bool(named))
            open(os.path.join(work, 'field-released.done'), 'w').close()      # import_all.py: the textures the kit reads are exported
        timeline.to('clear the maps to be made')
        if not named:
            if goes_on.on():      # a map made again never keeps the key of its old files
                map_keys.forget(out, [m for m in map_keys.load(out) if m not in standing])
            map_keys.set_unpassed(out, standing)      # a whole run makes every map but those a stopped run finished
        if named:
            # The maps made here start empty as in a whole run, after the released importer's hashing (which reads every file the manifest names).
            # A reader's files are held instead (Cascade.hold) and cleared only when it is made.
            clearing = [m for m in (cascade.named if cascade else named) if not MAPS.get(m, {}).get('released')]
            hold_maps(out, os.path.join(work, 'held-maps'), clearing)
            for f in clear_maps(out, clearing):
                print(f'field: {f} is made again', flush=True)
            map_keys.forget(out, cascade.named if cascade else named)      # a map made again never keeps the key of its old files, whatever stops the run
        # Each part in a process of its own: the run's memory grew with every map and went over 6 GB once Vermilion's three routes
        # were in it. R1: a map reads of the others only the files of maps before it in the table (heights, what they kept), so how
        # the maps are put into parts, and how many parts run at once, changes no file.
        # S45: the maps after V-1's were in parts of four (a part's memory grows with each map it makes); now every map is a part of its own.
        parts = field_parts.partition(order, V1_MAPS, int(os.environ.get('FR3D_LETSGO_FIELD_PART_SIZE') or 1))      # one map a part: setup-areas-stage-chain
        count = par.workers(len(parts))      # the cores; how many run at once within it is measured as they run (field_parts, par.MemoryGate)
        timeline.to('door table')
        hand_over_doors(romfs, work, log=log)
        timeline.to('the parts')
        keep = cascade.keep if cascade else goes_on.keeps(standing) if standing else None
        if count <= 1:
            done = 0
            made_now = set()
            if cascade:
                cascade.hold()
            for part in parts:
                why = keep(part, made_now) if keep else None      # one after another: every map before it is done
                if why is not None:
                    done += len(part)
                    say(field_parts.kept_line(part, why, done, len(order)))
                    continue
                field_parts.run_part([sys.executable, '-I', '-u', os.path.abspath(__file__), romfs, out] + part,
                                     dict(os.environ, FR3D_LETSGO_NO_WALLS='1', FR3D_LETSGO_FIELD_BASE=str(done),
                                          FR3D_LETSGO_FIELD_TOTAL=str(len(order))))
                keep_made(out, romfs)
                made_now.update(part)
                done += len(part)
            if cascade:
                cascade.finish()
            field_parts.finish_collecting(lambda mid, text: stopped.STOPPED.append((mid, 'parts', text)))      # the maps a part stopped: said with the others' at the end, exit 3
            put_back_stopped(out, os.path.join(work, 'held-maps'), [m for m, step, _ in stopped.STOPPED if step == 'parts'])
            made = made_maps(named, cascade, released_ran)
            water_then_walls(out, passes_over(out, made), log=log, step=timeline.to)      # the maps made here: the others' walls are the folder's (made_maps); walls after the wet rules
            if cascade:
                cascade.record()
            timeline.to('whole order')
            if whole:
                in_whole_order(out, whole)
            finish_keys(out, romfs, maps_, made)      # the one-part run keys its maps as the several-part run does
            if stopped.STOPPED:      # the report and exit 3 are behind the keys: left ahead of them, the passes stayed marked unended and the next run made every map again
                timeline.end()
                finish_stopped(log)
            timeline.end()
            return
        # Several parts at once (0.17.2): see field_parts.py. The released maps' walls first; each part writes the walls of its own maps.
        # The readers' files are held first, as a run that makes them clears them; a kept reader comes back with the files (walls too) the folder held, as one worker does.
        if cascade:
            cascade.hold()
        timeline.to('walls of the released maps')
        write_walls(out, (sorted(m for m, v in MAPS.items() if v.get('released')) if released_ran else []) if named else None, log=log)
        timeline.to('the parts')      # a named run's other maps keep the walls the folder holds

        area_things_dir = area_things_folder(work)

        def launch(index, part, part_out, part_work, base):
            env = dict(os.environ, FR3D_LETSGO_FIELD_BASE=str(base), FR3D_LETSGO_FIELD_TOTAL=str(len(order)), FR3D_LETSGO_WORK=part_work, **{AREA_THINGS_ENV: area_things_dir})
            return subprocess.Popen([sys.executable, '-I', '-u', os.path.abspath(__file__), romfs, part_out] + part, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                    text=True, encoding='utf-8', errors='replace', bufsize=1, env=env)
        maps_ = world()
        # R1: what a part reads of another is the height file and the kept file of each map one of its maps is levelled to or
        # takes fills from, all of them before it in the table (a part waits for the parts that hold them).
        # Cascade: a reader is asked, as its turn comes, whether what it reads of the maps made by then changed.
        field_parts.run_parts(parts, {m: neighbours_of(m, maps_) for m in order}, out, work, launch,
                              say=say, workers=count, released=[m for m, v in MAPS.items() if v.get('released')],
                              keep=keep, first=FIRST_UNIT, finished=lambda: keep_made(out, romfs))
        if cascade:
            cascade.finish()
        field_parts.finish_collecting(lambda mid, text: stopped.STOPPED.append((mid, 'parts', text)))      # the maps a part stopped: said with the others' at the end, exit 3
        put_back_stopped(out, os.path.join(work, 'held-maps'), [m for m, step, _ in stopped.STOPPED if step == 'parts'])
        # each part wrote the walls of its own maps before this water pass: written again over the maps made, now that the wet rules have edited their scenes
        water_then_walls(out, passes_over(out, made_maps(named, cascade, released_ran)), log=log, step=timeline.to)
        if cascade:
            cascade.record()
        timeline.to('whole order')
        if whole:
            in_whole_order(out, whole)
        finish_keys(out, romfs, maps_, made_maps(named, cascade, released_ran))
        if stopped.STOPPED:      # the report and exit 3 are behind the keys: left ahead of them, the passes stayed marked unended and the next run made every map again
            timeline.end()
            finish_stopped(log)
        timeline.end()
        return
    maps = world()
    models = Models(romfs, work)
    if os.environ.get('FR3D_LETSGO_FIELD_BASE') is not None:      # a part of a whole run: the door table its parent made (hand_over_doors)
        if not os.environ.get(DOOR_TABLE_ENV):
            raise SystemExit(f'field: a part of a whole run has no {DOOR_TABLE_ENV}: the parent hands its door table to every part (hand_over_doors)')
        models.handed = door_table_file.read(os.environ[DOOR_TABLE_ENV])
    path = os.path.join(out, 'scenery.json')
    manifest = json.load(open(path, encoding='utf-8')) if only and only != ['--all'] and os.path.exists(path) else {}
    made = {}
    for mid in manifest:
        hp = os.path.join(out, mid + '_height.json')
        if os.path.exists(hp):
            made[mid] = json.load(open(hp, encoding='utf-8'))
    want = None if only == ['--all'] else (only or list(MAPS))
    order = list(plan())
    for m in (want if want is not None else list(NO_LETSGO_ROW)):
        if m in NO_LETSGO_ROW and m not in order:
            print(f'field: {m}: {NO_LETSGO_ROW[m]}', flush=True)
    # One line per area, before the area is made (a part made alone numbers its areas from FR3D_LETSGO_FIELD_BASE of
    # FR3D_LETSGO_FIELD_TOTAL, which the whole run above sets).
    caves_ = sevii_maps(maps) + rowless_caves(maps)
    isles = sevii_islands(maps)
    field_total = int(os.environ.get('FR3D_LETSGO_FIELD_TOTAL') or len(field_made(order, want, caves_, isles, list(HARBOURS))))
    counter = FieldCount(field_total, int(os.environ.get('FR3D_LETSGO_FIELD_BASE') or 0))
    part_stopped = []      # the maps of this process that stopped (field_parts.attempt)
    for mid in counter.each(m for m in plan() if not want or m in want):
        rows = plan()[mid]
        # A map is levelled to the maps made BEFORE it in the table's order, as in a whole run: a run of some maps
        # takes no height from a map that comes after (a stale file of an earlier run).
        for k in [k for k in made if k in order and order.index(k) >= order.index(mid)]:
            del made[k]
        t0 = time.time()
        # R1: levelled to the maps before it in the table, never to one after it, whatever this run makes.
        ok, entry = field_parts.attempt(mid, lambda: map_keys.traced(mid, lambda: import_map(mid, rows, maps, models, out, made, log, later_in_table(mid, order))))
        # Nothing this map held is left for the next one: a lone run of the next map starts with none of it (reset_process_state).
        reset_process_state(models, made, mid, out, stopped=not ok)
        if not ok:
            part_stopped.append(mid)      # said as "STOP <map>: ..."; the next map goes on
            continue
        manifest[mid] = entry
        record_key(mid, rows, maps, out, romfs)
        seconds = time.time() - t0
        log(f'{mid}: {seconds:.1f} s')
        json.dump(manifest, open(path, 'w'), indent=1)
        peak = par.peak_memory()
        print(f'field memory: {mid} {peak} bytes at most', flush=True)     # field_parts.MEMORY_LINE: how many parts run at once
        print(field_parts.time_line(mid, seconds, peak, len(entry.get('models', []))), flush=True)      # one line per map at its end; the parent's table of the slowest reads it
    # SV-A (design SEVII-look-by-rule): the Sevii caves, which Let's Go has no model of, made from their donor by FireRed's own data.
    for mid in counter.each(m for m in caves_ if want is None or m in want):
        ok, entry = field_parts.attempt(mid, lambda: make_sevii(mid, maps[mid], models, out, log))
        if not ok:
            part_stopped.append(mid)
            continue
        manifest[mid] = entry
        json.dump(manifest, open(path, 'w'), indent=1)
        print(f'field memory: {mid} {par.peak_memory()} bytes at most', flush=True)
    # SV-B: the Sevii islands under the open sky, through the same import with their donor standing in for a model of their own.
    for k, mid in enumerate(isles):
        if want is None or mid in want:
            next(counter.each([mid]))
            ok, entry = field_parts.attempt(mid, lambda: map_keys.traced(mid, lambda: import_map(mid, [], maps, models, out, made, log, set(isles[k + 1:]), donor=stand_in.donor(maps[mid]))))
            reset_process_state(models, made, mid, out, stopped=not ok)
            if not ok:
                part_stopped.append(mid)
                continue
            manifest[mid] = entry
            record_key(mid, [], maps, out, romfs)
            json.dump(manifest, open(path, 'w'), indent=1)
            print(f'field memory: {mid} {par.peak_memory()} bytes at most', flush=True)
    for mid in HARBOURS:
        if want is None or mid in want:
            next(counter.each([mid]))
            ok, entry = field_parts.attempt(mid, lambda: make_exterior(mid, models, out))
            if not ok:
                part_stopped.append(mid)
                continue
            manifest[mid] = entry
            log(f'{mid}: the harbour of {HARBOURS[mid]["like"]} drawn at its own place: pier, sea and ship')
            json.dump(manifest, open(path, 'w'), indent=1)
            print(f'field memory: {mid} {par.peak_memory()} bytes at most', flush=True)
    log(step_clock.startup_line())      # what this process spent on its own start-up (a call inside a step is also in that step's seconds)
    if not os.environ.get('FR3D_LETSGO_NO_WALLS') and not part_stopped:
        write_walls(out, made_here(order + sevii_made(maps), want), log=log)
    if part_stopped and os.environ.get('FR3D_LETSGO_FIELD_BASE') is None:      # no parent to take the STOP lines: this run ends with them (exit 3)
        stopped.STOPPED.extend((m, 'parts', 'see its STOP line above') for m in part_stopped)
        finish_stopped(log)


if __name__ == '__main__':
    work = os.environ.get('FR3D_LETSGO_WORK') or os.path.join(os.path.dirname(os.path.abspath(__file__)), 'work')
    import profile_parts      # FR3D_PROFILE_PARTS=<dir>: one cProfile file for this process; unset, main runs as ever
    profile_parts.run(lambda: main(sys.argv[1], sys.argv[2], work, only=sys.argv[3:] or None), sys.argv)
