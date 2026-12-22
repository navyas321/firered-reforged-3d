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
    x, z = at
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
