"""BUG-37debd39: a ground shadow's decal (scenery_kinds.is_shadow_decal) is laid ON the ground the game draws, 2 cm over it, vertex by vertex.
Let's Go lays the decal at the model's own flat height; over a sloped ground that left parts of it under the ground (broken thin lines where the
slope crosses it) and parts over it."""
LIFT = 0.02


def conform(path, ground, lift=LIFT):
    """Every vertex of every shadow-decal primitive in the scene file `path` is set to `ground(x, z) + lift` (world x, z; the file is rewritten).
    Returns the number of vertices set. STUB (foot-hop's neighbour card: the tests come first)."""
    return 0
