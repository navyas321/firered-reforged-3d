"""One FireRed place on two zones: Let's Go cuts some long routes in two. The rule, with no hand data: the two zones share the
place along the way their joins point, each in proportion to its own length (road004_1 and road004_2 are 28 and 80 wide, route4
is 108). An event is its part's; a part keeps the connections on its own side."""
ALONG = {"up": (1, False), "down": (1, True), "left": (0, False), "right": (0, True)}  # (axis, at the far end)
EVENTS = ("npcs", "signs", "hidden_items", "coords", "warps")


def parts(place, zone_ids, zones, place_of):
    """`zones`: zone -> its file; `place_of`: zone -> FireRed place. Returns zone -> the place cut to it, with "walked_part"
    (x0, z0, x1, z1), or None when no join of either zone says which end it is."""
    size = [len(place["tiles"][0]), len(place["tiles"])]
    long = 0 if size[0] > size[1] else 1  # the cut runs across the place's length
    found = None
    for i, zone_id in enumerate(zone_ids):
        for join in zones[zone_id]["joins"]:
            side = next((c["direction"] for c in place.get("connections", []) if c["map"] == place_of.get(join["to"])), None)
            if side in ALONG and ALONG[side][0] == long and found is None:
                found = (i, ALONG[side])
    if found is None or len(zone_ids) != 2:
        return None
    i, (axis, far) = found
    first, second = (zone_ids[1 - i], zone_ids[i]) if far else (zone_ids[i], zone_ids[1 - i])
    length = lambda z: zones[z]["width"] if axis == 0 else len(zones[z]["cells"])
    cut = round(size[axis] * length(first) / (length(first) + length(second)))
    ats = sorted({tuple(c["at"]) for c in place.get("coords", [])}, key=lambda c: c[axis])
    while True:  # no trigger line lies in both halves (two cells side by side along the cut's way): the cut goes to the line's nearer end
        over = next((c for c in ats if c[axis] == cut - 1 and tuple(c[i] + (i == axis) for i in (0, 1)) in ats), None)
        if over is None:
            break
        run = [n for n in range(size[axis]) if tuple(n if i == axis else over[i] for i in (0, 1)) in ats]
        low = high = cut - 1
        while low - 1 in run:
            low -= 1
        while high + 1 in run:
            high += 1
        cut = low if cut - low <= high + 1 - cut else high + 1
    out = {}
    for zone_id, low, high in ((first, 0, cut), (second, cut, size[axis])):
        box = [0, 0, size[0], size[1]]
        box[axis], box[axis + 2] = low, high
        gone = ("down" if axis == 1 else "right") if zone_id == first else ("up" if axis == 1 else "left")
        out[zone_id] = dict(place, walked_part=tuple(box),
                            connections=[c for c in place.get("connections", []) if c["direction"] != gone],
                            **{k: [e for e in place.get(k, []) if low <= e["at"][axis] < high] for k in EVENTS})
    return out


def shared(places, zone):
    """Two FireRed places on one zone (Route 21): {name: (x0, z0, x1, z1)}, one after the other along the way their connections
    point, each as long as its own length is of the two."""
    (a, first), (b, second) = places.items()
    side = next((c["direction"] for c in first.get("connections", []) if c["map"] == b and c["direction"] in ALONG), None)
    if side is None:
        return None
    axis, far = ALONG[side]
    if not far:  # `b` lies before `a`
        a, first, b, second = b, second, a, first
    length = lambda p: len(p["tiles"][0]) if axis == 0 else len(p["tiles"])
    size = [zone["width"], len(zone["cells"])]
    cut = round(size[axis] * length(first) / (length(first) + length(second)))
    out = {}
    for name, low, high in ((a, 0, cut), (b, cut, size[axis])):
        box = [0, 0, size[0], size[1]]
        box[axis], box[axis + 2] = low, high
        out[name] = tuple(box)
    return out
