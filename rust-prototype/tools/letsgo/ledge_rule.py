"""The ledge rule (R24), alone and with no import of its own, so the field importer and tools/world_gaps_report.py (which runs where the
importer's own imports are not installed) call the one rule: a ledge cell, the way it is jumped, whether the model's ground has its own ledge
there, and the grid's bilinear sample the rule reads the ground by (terrain.sample is this one)."""


def sample(res, grid, x, z):
    """Bilinear height of a grid at tile coordinates, clamped at the edges (as models.rs Heights::at)."""
    H, W = len(grid), len(grid[0])
    gx = min(max((x + 0.5) * res - 0.5, 0), W - 1)
    gz = min(max((z + 0.5) * res - 0.5, 0), H - 1)
    x0, z0 = int(gx), int(gz)
    x1, z1 = min(x0 + 1, W - 1), min(z0 + 1, H - 1)
    fx, fz = gx - x0, gz - z0
    top = grid[z0][x0] * (1 - fx) + grid[z0][x1] * fx
    bottom = grid[z1][x0] * (1 - fx) + grid[z1][x1] * fx
    return top * (1 - fz) + bottom * fz


# A ledge is a cell whose behaviour is a jump (pokefirered include/constants/metatile_behaviors.h:47-50, MB_JUMP_EAST 0x38 to MB_JUMP_SOUTH 0x3B;
# src/event_object_movement.c:8303 GetLedgeJumpDirection: the player jumps a cell only by its behaviour), jumped the way the behaviour says.
LEDGE_DROPS = {0x38: (1, 0), 0x39: (-1, 0), 0x3a: (0, -1), 0x3b: (0, 1)}  # world_fill.rs ledge_drop: the way each is jumped


def ledge_stepped(res, grid, x, z, d):
    """R24: a ledge is a cell with a jump behaviour (MB_JUMP_*, `LEDGE_DROPS`: the way it is jumped is the behaviour's). The model steps at it when
    the ground falls across its whole jump: the ground at the ledge cell's middle is higher than at the middle of the cell it is jumped onto. No
    number: a ground that does not fall there has no ledge and gets FireRed's drop. The two heights are the grid's own samples at the two cells'
    middles (a middle lies halfway between four samples, `res` being even: each is weighed by a half of a half, so equal samples give their own
    value exactly), compared as they are."""
    return sample(res, grid, x, z) > sample(res, grid, x + d[0], z + d[1])


def town(fm):
    """D-740: FireRed's own map type says a town: its one-way ledges are short pieces in the streets, never a step of the whole map."""
    return fm.get('map_type') == 'MAP_TYPE_TOWN'


def model_steps(grid, res, x, z, d):
    """#755 under R24: the model's ground has its own ledge at ledge cell (x, z) (jumped toward d) when the ground falls from where one stands
    before the jump (the upper cell's centre) to where one lands (the foot cell's centre): `ledge_stepped`'s rule, no number, over the whole
    line one crosses. Asked only of a cell `ledge_stepped` passed over (the ground does not fall from the ledge cell's middle to the landing
    cell's), so the fall it finds lies before the ledge cell's middle: Cerulean's model steps a quarter cell inside the upper cell. A plain
    slope falls across the jump itself as well, so it is the model's step already by `ledge_stepped` and never reaches here."""
    return sample(res, grid, x - d[0], z - d[1]) > sample(res, grid, x + d[0], z + d[1])
