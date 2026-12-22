"""every-thing-has-maker: every thing FireRed draws on a cell has a maker, or stands in a list here by name. Outdoors the things are the metatiles of the two readings
of the outdoor maps (THINGS); in rooms they are the kinds of room-kinds.json. A new thing with no maker fails; so does a listed one that has a maker now (take it
off the list). usage: python -m pytest test_every_thing_has_maker.py"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
import area_rules  # noqa: E402
import game_data  # noqa: E402
import import_letsgo_rooms as rooms  # noqa: E402

# what FireRed draws outdoors, by the metatiles of each tileset ("a-b" is a run)
THINGS = {
    'sign': {'primary/general': '2-3 360-361', 'secondary/celadon_city': '807 853', 'secondary/fuchsia_city': '655 662 825', 'secondary/saffron_city': '780 828'},
    'fence': {'primary/general': '222-223 230-249 252-253 309-310 496 551', 'secondary/celadon_city': '688-690 806 814-815 822-823 851-852', 'secondary/cerulean_city': '645-646 683-685 743', 'secondary/fuchsia_city': '684 687 730 734 776-778 818 822-823 831', 'secondary/lavender_town': '728 822-823 830-831 844', 'secondary/pallet_town': '644 647', 'secondary/sevii_islands_123': '796-799 804 806-814', 'secondary/sevii_islands_45': '703 765-767', 'secondary/vermilion_city': '648-649', 'secondary/viridian_forest': '651 653 678-679'},
    'stone wall blocks': {'secondary/fuchsia_city': '654 824'},
    'round bush': {'primary/general': '5', 'secondary/lavender_town': '736', 'secondary/viridian_city': '645-647 653'},
    'hedge': {'primary/general': '317-319 326 333 343'},
    'zoo pen wall': {'secondary/fuchsia_city': '659-661 667-668'},
    'flower bed': {'primary/general': '4'},
    'handrail': {'secondary/saffron_city': '781 786-787 792-794 796-800 802-803 805-806 808-810 813-814 836-839'},
    'bicycle rack': {'secondary/cerulean_city': '745'},
    'mailbox': {'secondary/pallet_town': '685', 'secondary/saffron_city': '815'},
    'fountain': {'secondary/celadon_city': '720-725'},
    'cycling road railing': {'secondary/celadon_city': '803 805 811 813 819 821'},
    'gargoyle statue': {'secondary/indigo_plateau': '663 695 728 775'},
    'white stone post': {'secondary/indigo_plateau': '710-711 744-747', 'secondary/sevii_islands_67': '814 871'},
    'grey plaque block': {'secondary/indigo_plateau': '671 751 804'},
    'memorial pillar stones': {'secondary/sevii_islands_45': '712-713 720-721 728-729'},
    'lamp post': {'secondary/sevii_islands_123': '696 698'},
    'pot': {'secondary/sevii_islands_123': '697 700'},
    'flower basket': {'secondary/sevii_islands_123': '699'},
}

# Outdoor things no rule makes today, (thing, tileset): the metatiles. No decision leaves one of these out: each is open work (card every-thing-has-maker).
OUTDOOR_OPEN = {
    ('fountain', 'secondary/celadon_city'): '720-725',      # Celadon's own model draws it (fountain01_area06): no rule of ours stands anything there
}

# Room kinds with no maker of their own: where Let's Go has no part for one, a plain block stands on its cells. Open work (card every-thing-has-maker).
BLOCK_ONLY = {"TV", "bed", "bicycle", "bicycle parts", "bin", "blackboard", "blueprints", "bookshelf", "chair", "cupboard", "deck chair", "diary", "display case", "dresser", "floor bicycle", "floor console", "floor sign", "fountain", "game console", "generator", "gravestone", "kitchen", "lamp", "notice", "planter", "pole", "rock", "rug", "seat", "shelf", "sofa", "space shuttle", "stool", "telephone", "teleporter", "town map", "tree", "truck", "walked bicycle parts", "walked display case", "walked game console", "wall computer", "window", "wireless monitor"}
# kinds the table names that no room plan lays, so no maker is asked for them
NEVER_LAID = {"lounger head", "lounger foot"}


def expand(text):
    for word in text.split():
        a, _, b = word.partition("-")
        yield from range(int(a), int(b or a) + 1)


def made(m, x, z, metatile):
    """What makes the thing on a cell of an outdoor map, or None."""
    if metatile == 4:
        return "flower"
    if m["tiles"][z][x] != "X":
        return "walked"
    kind = area_rules.fill_kind(m, x, z)
    return area_rules.line_kind(m, x, z) or (kind if kind in ("sign", "tree", "fence") else None)


def outdoor_without_a_maker(maps):
    where = {(ts, i): thing for thing, by in THINGS.items() for ts, text in by.items() for i in expand(text)}
    out = {}
    for m in maps:
        w = len(m["tiles"][0])
        signs = {tuple(s["at"]) for s in m["signs"]}
        for z, row in enumerate(m["tiles"]):
            for x, c in enumerate(row):
                v = m["cells"][z * w + x] & 0x3ff
                ts = m["tilesets"][0 if v < 640 else 1]
                thing = where.get((ts, v))
                if thing and (c == "X" or (x, z) in signs or v == 4) and c != "W" and made(m, x, z, v) is None:
                    out.setdefault((thing, ts), set()).add(v)
    return out


def test_every_outdoor_thing_has_a_maker_or_is_listed():
    with open(game_data.data_file("world.json", PROTO), encoding="utf-8") as f:
        maps = [m for m in json.load(f)["maps"] if not m.get("indoor") and m.get("map_type") != "MAP_TYPE_UNDERGROUND"]
    assert outdoor_without_a_maker(maps) == {key: set(expand(text)) for key, text in OUTDOOR_OPEN.items()}


def test_a_thing_without_a_maker_is_found():
    """A made-up map: one fountain cell no rule makes, one beside it that the map's fences take."""
    m = dict(tiles=[".XX"], cells=[1, 720, 721], tilesets=["primary/general", "secondary/celadon_city"], signs=[], props=[], fence_metatiles=[721], behaviors=[0] * 3,
             stone_metatiles=[], warps=[], connections=[])
    assert outdoor_without_a_maker([m]) == {("fountain", "secondary/celadon_city"): {720}}


def test_every_room_thing_has_a_maker_or_is_listed():
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        kinds = json.load(f)["kinds"]
    block = set()
    for name, kind in kinds.items():
        if kind["class"] in ("piece", "wall", "cushion", "cover"):
            if name in NEVER_LAID:
                continue
            how = kind.get("made") or rooms.made_how_for(name)
            assert rooms.MAKERS.get(how), "%s: no maker %s" % (name, how)
            if how == "block":
                block.add(name)
    assert block == BLOCK_ONLY
    with open(os.path.join(PROTO, "room-plans.json"), encoding="utf-8") as f:
        laid = {piece["kind"] for plan in json.load(f)["rooms"].values() for piece in plan}
    assert not laid & NEVER_LAID


def test_the_importers_fill_takes_every_line_cell_of_the_real_maps():
    """area_rules.fill, what the import calls, on every outdoor map as world.json holds it: each line cell nothing covers takes its own kind, never a mound."""
    with open(game_data.data_file("world.json", PROTO), encoding="utf-8") as f:
        maps = [m for m in json.load(f)["maps"] if not m.get("indoor") and m.get("map_type") != "MAP_TYPE_UNDERGROUND"]
    wrong = []
    for m in maps:
        w, h = len(m["tiles"][0]), len(m["tiles"])
        lines = [(x, z) for z in range(h) for x in range(w) if m["tiles"][z][x] == "X" and area_rules.line_kind(m, x, z)]
        if not lines:
            continue
        mound = area_rules.mound_cells(m)
        fill = {tuple(f["cell"]): f for f in area_rules.fill(dict(m, line_cells=set()), [[0.0] * w for _ in range(h)], [], [], mound=mound)}
        for x, z in lines:
            kind, got = area_rules.line_kind(m, x, z), fill.get((x, z))
            made = ((got or {}).get("source") or {}).get("made")
            if (x, z) in mound or (got or {}).get("mound") or (kind == "bare" and got) or (kind in area_rules.MADE_LINES and kind not in area_rules.POSTS and made != kind):
                wrong.append((m["id"], x, z, kind, got and got["kind"], made))
    assert wrong == []
