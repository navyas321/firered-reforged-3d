"""The fronts FireRed draws on the Sevii Islands that no Let's Go building is of the kind of, made by rule (R15: nothing swapped for another shape).

The Rocket Warehouse (FiveIsland_Meadow): a long low store with a ribbed orange roof, a ribbed tan wall, a blue-grey band and a double door. A stand-in house
was drawn there. Its block is read from FireRed's own cells (secondary/sevii_islands_45)."""
import hashlib
import os

WAREHOUSE_TILESET = 'secondary/sevii_islands_45'
ROOF_WEST, ROOF_EAST, FOOT_WEST, FOOT_EAST = 0x2ac, 0x2ae, 0x2c4, 0x2c3

ROOF = (0.90, 0.61, 0.41, 1.0)
ROOF_DARK = (0.69, 0.38, 0.22, 1.0)
WALL = (0.71, 0.69, 0.50, 1.0)
WALL_DARK = (0.59, 0.57, 0.41, 1.0)
BAND = (0.27, 0.29, 0.43, 1.0)
DOOR = (0.79, 0.85, 0.88, 1.0)
DOOR_SEAM = (0.36, 0.40, 0.53, 1.0)
SIGN = (0.90, 0.53, 0.33, 1.0)
EAVE = 1.7


def warehouse_block(fm, at):
    """(x0, x1, z0, z1): the cells of the warehouse whose door is the cell `at`; None where FireRed draws no warehouse there."""
    tilesets = fm.get('tilesets') or []
    if len(tilesets) < 2 or tilesets[1] != WAREHOUSE_TILESET:
        return None
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    if any(v != int(v) for v in at):      # the middle of a doorless front (Four and Five Island): it is no door's cell
        return None
    x, z = (int(v) for v in at)
    tile = lambda i, k: fm['cells'][k * w + i] & 0x3ff if 0 <= i < w and 0 <= k < h else None
    x0 = next((i for i in range(x, -1, -1) if tile(i, z) == FOOT_WEST), None)
    x1 = next((i for i in range(x, w) if tile(i, z) == FOOT_EAST), None)
    if x0 is None or x1 is None:
        return None
    z0 = next((k for k in range(z, -1, -1) if tile(x0, k) == ROOF_WEST), None)
    return None if z0 is None or tile(x1, z0) != ROOF_EAST else (x0, x1, z0, z)


def warehouse_parts(width, depth, door):
    """The made warehouse as `_made_parts` takes it, centred on its block, its front south (+z); `door`: the door's middle from the block's (cells)."""
    hw, hd = width / 2, depth / 2
    front = hd - 0.04
    steps = lambda a, b, pitch: [a + pitch * i for i in range(int((b - a) / pitch))]
    ribs = [((x, 0.1, front), (x + 0.1, 1.2, front + 0.02)) for x in steps(-hw + 0.1, hw, 0.25) if abs(x + 0.05 - door) > 0.55]
    ridges = [((x, EAVE + 0.15, -hd), (x + 0.25, EAVE + 0.32, hd)) for x in steps(-hw, hw + 1e-6, 0.5)]
    return [
        ('wall', WALL, [((-hw, 0.0, -hd), (hw, EAVE, front))]),
        ('ribs', WALL_DARK, ribs + [((-hw, 0.0, front), (hw, 0.1, front + 0.03))]),
        ('band', BAND, [((-hw, 1.25, front), (hw, 1.5, front + 0.04))]),
        ('roof', ROOF_DARK, [((-hw, EAVE, -hd), (hw, EAVE + 0.15, hd))]),
        ('ridges', ROOF, ridges),
        ('door', DOOR, [((door - 0.45, 0.0, front), (door + 0.45, 1.1, front + 0.035))]),
        ('seam', DOOR_SEAM, [((door - 0.02, 0.0, front), (door + 0.02, 1.1, front + 0.045))]),
        ('sign', SIGN, [((door - 0.25, 0.55, front), (door - 0.06, 0.85, front + 0.045)), ((door + 0.06, 0.55, front), (door + 0.25, 0.85, front + 0.045))]),
    ]


def warehouse(out, mid, block, at, ground):
    """The scene entry of the warehouse on `block`, written to <out>/<mid>_warehouse.glb, on the ground before its door `at`."""
    import import_letsgo_rooms as rooms
    from import_letsgo_field import wrap_glb
    x0, x1, z0, z1 = block
    raw = os.path.join(out, '%s_warehouse_raw.glb' % mid)
    dst = os.path.join(out, '%s_warehouse.glb' % mid)
    mx, mz = (x0 + x1) / 2, (z0 + z1) / 2
    rooms._made_parts(raw, warehouse_parts(x1 - x0 + 1, z1 - z0 + 1, at[0] - mx))
    wrap_glb(raw, dst, (mx, round(float(ground(at[0], at[1] + 1)), 3), mz), 0.0, name='warehouse')
    os.remove(raw)
    with open(dst, 'rb') as f:
        sha = hashlib.sha256(f.read()).hexdigest()
    return dict(path='letsgo/%s' % os.path.basename(dst), source="made by rule (sevii_fronts.warehouse) on FireRed's own cells", sha256=sha, building=True)


MOUTH_DARK = (0.02, 0.02, 0.02, 1.0)


def bare_mouths(out, mid, fm, entries, no_building, ground):
    """V10 (BUG-ba8e76dc): each cave way in under the sky that no building stands at (`no_building`, the entries' middles) and that FireRed cuts into its
    rock (gate_opening.notch) is a black doorway: a flat dark sheet at the back of the door cell, written to <out>/<mid>_mouth_<x>_<z>.glb.
    -> ([(opening, floor)] the rock is cleared from, the scene entries, the log lines)."""
    import gate_opening
    import import_letsgo_rooms as rooms
    from import_letsgo_field import wrap_glb
    bare = {tuple(a) for a in no_building}
    openings, records, lines = [], [], []
    for e in entries:
        if e['kind'] != 'cave' or tuple(e['at']) not in bare or len(e['cells']) != 1:
            continue
        x, z = e['cells'][0]
        op = gate_opening.notch(fm, (x, z))
        if op is None:
            continue
        floor = round(float(ground(x, z)), 3)
        ox, oz = (0, op['sign']) if op['axis'] == 2 else (op['sign'], 0)
        raw = os.path.join(out, '%s_mouth_%d_%d_raw.glb' % (mid, x, z))
        dst = os.path.join(out, '%s_mouth_%d_%d.glb' % (mid, x, z))
        sheet = ((-0.5, 0.0, -0.01), (0.5, gate_opening.NOTCH_HIGH, 0.01)) if oz else ((-0.01, 0.0, -0.5), (0.01, gate_opening.NOTCH_HIGH, 0.5))
        rooms._made_parts(raw, [('dark_inside', MOUTH_DARK, [sheet])], skin=False)
        wrap_glb(raw, dst, (x - 0.49 * ox, floor, z - 0.49 * oz), 0.0, name='letsgo_root')
        os.remove(raw)
        with open(dst, 'rb') as f:
            sha = hashlib.sha256(f.read()).hexdigest()
        openings.append((op, floor))
        records.append(dict(path='letsgo/%s' % os.path.basename(dst), source="made by rule (sevii_fronts.bare_mouths): FireRed's black doorway", sha256=sha, building=True))
        lines.append(f'{mid}: entry ({x}, {z}) (cave): no gate of Let\'s Go fits here: a black doorway in the rock, on {floor:.2f}')
    return openings, records, lines


DOOR_TILESET, DOOR_SHUT = 'secondary/sevii_islands_67', 0x357      # the Dotted Hole's stone door, shut (opened by CUT: the script's setmetatile)
STONE = (0.62, 0.66, 0.72, 1.0)
STONE_SEAM = (0.36, 0.39, 0.47, 1.0)
STONE_STUD = (0.86, 0.89, 0.93, 1.0)


def stone_door_cells(fm):
    """[(x, z)]: the cells FireRed draws the shut stone door on."""
    tilesets = fm.get('tilesets') or []
    if len(tilesets) < 2 or tilesets[1] != DOOR_TILESET:
        return []
    w = len(fm['tiles'][0])
    return [(i % w, i // w) for i, v in enumerate(fm['cells']) if v & 0x3ff == DOOR_SHUT]


def stone_door_parts():
    """Two stone leaves with a seam and three studs each, one cell wide, facing south (+z)."""
    studs = [((x - 0.04, y - 0.04, 0.06), (x + 0.04, y + 0.04, 0.1)) for x in (-0.25, 0.25) for y in (0.3, 0.65, 1.0)]
    return [('door', STONE, [((-0.5, 0.0, -0.06), (0.5, 1.3, 0.06))]),
            ('seam', STONE_SEAM, [((-0.025, 0.0, 0.06), (0.025, 1.3, 0.08))]),
            ('studs', STONE_STUD, studs)]


def stone_doors(out, mid, fm, ground):
    """The scene entry of each shut stone door, at the front of its cell; the game draws it while the cell stays shut (`while_shut`)."""
    import import_letsgo_rooms as rooms
    from import_letsgo_field import wrap_glb
    got = []
    for n, (x, z) in enumerate(stone_door_cells(fm)):
        raw = os.path.join(out, '%s_stone_door_raw.glb' % mid)
        dst = os.path.join(out, '%s_stone_door_%d.glb' % (mid, n))
        rooms._made_parts(raw, stone_door_parts())
        wrap_glb(raw, dst, (float(x), round(float(ground(x, z + 1)), 3), z + 0.42), 0.0, name='stone_door')
        os.remove(raw)
        with open(dst, 'rb') as f:
            sha = hashlib.sha256(f.read()).hexdigest()
        got.append(dict(path='letsgo/%s' % os.path.basename(dst), source="made by rule (sevii_fronts.stone_doors) on FireRed's own cell",
                        sha256=sha, while_shut=dict(at=[x, z], metatile=DOOR_SHUT)))
    return got
