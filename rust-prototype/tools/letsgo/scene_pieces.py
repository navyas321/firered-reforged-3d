"""Rule 3 of the open-air scene room (design ROOMS-ss-anne-deck-rule): FireRed's own pieces (the plan's tables, crates, barrels) are drawn on FireRed's
cells with the part of the same kind taken out of THIS scene. The scene's loose furniture is left out of the whole scene (`leave_out_nodes`), where Let's
Go put it, and the plan's pieces stand in its place on FireRed's cells.

The kind of a piece names the words its Let's Go part carries (room-kinds.json `letsgo`, the builder's own list: `table` is "table" or "desk"). A
node of the scene whose name holds one of the words is a candidate; the candidate whose footprint is nearest the piece's own size (the builder's
`size_cost` measure: the ratio of each side) is taken, ties by name. A piece whose kind has no words (a made piece, `made`) or no candidate in this
scene is LISTED, never guessed. This module is the rule on the scene's own node boxes: `node_boxes` reads them, `take` chooses."""

import scene_fit

UNIT = 100.0


def node_boxes(path):
    """{node name: (min, max)} of every node of the glb that draws a mesh, the box of its positions in cells (raw units over UNIT), as the node's mesh
    holds them (no node transform: the importer's scenes carry none below the root)."""
    j, blob = scene_fit._glb(path)
    out = {}
    for nd in j["nodes"]:
        if "mesh" not in nd:
            continue
        lo, hi = [1e18] * 3, [-1e18] * 3
        for pr in j["meshes"][nd["mesh"]]["primitives"]:
            for p in scene_fit._accessor(j, blob, pr["attributes"]["POSITION"]):
                for k in range(3):
                    lo[k] = min(lo[k], p[k] / UNIT)
                    hi[k] = max(hi[k], p[k] / UNIT)
        name = nd.get("name", "")
        if name in out:   # a name held by two nodes: the box that holds both
            a, b = out[name]
            lo, hi = [min(x, y) for x, y in zip(a, lo)], [max(x, y) for x, y in zip(b, hi)]
        out[name] = (lo, hi)
    return out


def footprint(box):
    """(width along x, depth along z) of a node box in cells."""
    lo, hi = box
    return hi[0] - lo[0], hi[2] - lo[2]


def size_cost(have, want):
    """How far a part's footprint is from a piece's size: the sum over the two sides of the ratio's distance from 1, larger over smaller (so a part
    twice as wide costs 1, a part half as wide costs 1)."""
    cost = 0.0
    for h, w in zip(have, want):
        if h <= 0 or w <= 0:
            return float("inf")
        cost += max(h, w) / min(h, w) - 1.0
    return cost


def take(plan, kinds, boxes):
    """(taken, listed): for each piece of the plan (`{"kind", "cells", "size", ...}` rows of room-plans.json) the part of its kind in this scene.
    `taken` = [{"kind", "cells", "part", "footprint"}] in the plan's order; `listed` = [{"kind", "cells", "why"}] of the pieces that took none:
    a kind with no Let's Go words (a made piece) or with no node of the scene named by them."""
    taken, listed = [], []
    for piece in plan:
        kind = piece["kind"]
        words = [w.lower() for w in kinds.get(kind, {}).get("letsgo", [])]
        if not words:
            listed.append({"kind": kind, "cells": piece["cells"], "why": "the kind names no part of Let's Go's (made, or a wall piece)"})
            continue
        cands = sorted((size_cost(footprint(b), piece["size"]), n) for n, b in boxes.items() if any(w in n.lower() for w in words))
        if not cands:
            listed.append({"kind": kind, "cells": piece["cells"], "why": f"no part of this scene is named by {words}"})
            continue
        part = cands[0][1]
        taken.append({"kind": kind, "cells": piece["cells"], "part": part, "footprint": [round(v, 3) for v in footprint(boxes[part])]})
    return taken, listed
