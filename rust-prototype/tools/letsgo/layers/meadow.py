"""The Safari's first field (D-1507): Let's Go's own meadow, whole, between the gate house and FireRed's four areas.

It is no FireRed place, so nothing of FireRed is matched to it: its layer opens its ground, stands a way at the middle of its near (south) edge and
a gate at the middle of its far edge, and says that no step is counted on it (FireRed's count of steps is taken on every other map of the game's
run, and begins behind the gate). Its wild list is the game's own, under the place name."""

ZONE = "gogo_park01"
PLACE = "safari_meadow"
# FireRed's warps the two ways take the places of: the gate house's way on, and the first area's way back to it
IN, ON = ("safari_zone_entrance", "warp:4,1"), ("safari_zone_center", "warp:26,30")


def _middle(cells, z):
    row = sorted(x for x, at in cells if at == z)
    return [row[len(row) // 2], z]


def lay(zone):
    """The zone's layers file."""
    cells = zone["shut"]
    near, far = max(z for _, z in cells), min(z for _, z in cells)
    return {"format": 1, "zone": zone["zone"], "firered": PLACE, "cells": {}, "spots": {}, "unplaced": [], "triggers": [], "walks": [], "named": [],
            "stands": [], "trees": [], "faces": {}, "pc": None, "open": cells, "steps": False,
            "doors_made": [{"cell": _middle(cells, z), "to": to, "event": event} for z, (to, event) in ((near, IN), (far, ON))]}
