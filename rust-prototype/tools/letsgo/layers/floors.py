"""The walk across a dungeon's floors: a part of a floor Let's Go splits off is walked to by going up one ladder and down another. Doors to
zones of the same area are followed, so a way out of the dungeon and round is no way."""
import anchors
import zone_form


def reach(data, zone_id, start):
    """`data`: zone id -> its made file. The cells of `zone_id` walked to from `start` there, through the area's other zones too."""
    area, made, seen, out = data[zone_id].get("area"), {}, set(), set()
    todo = [(zone_id, tuple(start))]
    while todo:
        here, cell = todo.pop()
        if (here, cell) in seen:
            continue
        seen.add((here, cell))
        z = made.get(here) or made.setdefault(here, zone_form.zone(data[here]))
        far = anchors.distances(z["walked"] | z["water"], cell, z["ledges"])
        if here == zone_id:
            out |= set(far)
        todo += [(s["to"], s["arrive"]) for s in z["spots"] if s["kind"] == "warp" and s["to"] in data and data[s["to"]].get("area") == area
                 and any(c in far for c in s["cells"])]
    return out
