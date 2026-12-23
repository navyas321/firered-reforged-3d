"""Make the kind table of FireRed's room metatiles (design ROOMS-furniture-analysis.md FA-5) as data.

usage: python tools/make_room_kinds.py [<pokefirered root> [<out json>]]

The input is tools/room-kinds-names.txt, in this repo: every furniture or fixture metatile named, one line each
("Tileset | ids | kind | note"). It began as the planning session's list made by eye (research/furniture-work/names.txt);
every row edited into room-kinds.json by hand since (RC-27 on, 0.17.3 rooms-near, the Sevii rooms by rule) is a line there
now, so a new table is made from the repo alone and loses none of them. To change a row, change its line and make the table
again; tools/test_room_kinds_generator.py fails when room-kinds.json is not what this makes.
<pokefirered root> (default reference/pokefirered) is the decompilation, read only for how many metatiles each tileset
has (so the table names only metatiles that exist, test 7).
Writes rust-prototype/room-kinds.json: the tilesets of the released stretch's rooms with their metatile
counts, one row per line of the names file for those tilesets, and per kind what it is (structure, a thing hung
on the wall, furniture; whether one stands on it; the words of Let's Go's pieces that can stand for it).
Stdlib only. The game and the room importer read the JSON, never the names file.
"""
import json
import os
import re
import sys

# The released stretch (FA-15): the indoor maps of these places.
RELEASED = ("PowerPlant", "PalletTown_", "ViridianCity_", "PewterCity_", "Route2_", "Route4_", "Route22_", "CeruleanCity_", "Route25_",
            "VermilionCity_", "Route5_", "Route6_", "Route11_", "UndergroundPath_", "SSAnne_", "PokemonTower_", "RocketHideout_",
            "IndigoPlateau_", "PokemonLeague_",
            "SaffronCity_", "LavenderTown_", "CeladonCity_", "FuchsiaCity_", "CinnabarIsland_", "Route7_", "Route8_", "Route10_", "Route12_",
            "Route15_", "Route16_", "Route18_", "SilphCo_", "PokemonMansion_",
            # 0.19.0 (Sevii by rule): the Trainer Tower and the nine harbours, whose tilesets the table already holds.
            "TrainerTower_", "OneIsland_Harbor", "TwoIsland_Harbor", "ThreeIsland_Harbor", "FourIsland_Harbor", "FiveIsland_Harbor",
            "SixIsland_Harbor", "SevenIsland_Harbor", "BirthIsland_Harbor", "NavelRock_Harbor")
PRIMARY_COUNT = 0x280
NAMES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "room-kinds-names.txt")

# What each kind is. "structure": built from the grid (walls, floor, ways through); "wall": hung flat on
# the wall it is drawn on, blocking nothing of its own; "piece": a thing standing on its cells. "stand":
# FA-8, one stands on it where FireRed lets one walk. "letsgo": the words of Let's Go's piece and part
# names that are this kind, best first (research/furniture-facts.md sections 3 and 5; FA-9, RC-4).
STRUCTURE = ["void", "wall", "floor", "exit mat", "exit opening", "doorway", "stairs", "stairs up",
             "stairs down", "escalator up", "escalator down", "sea", "pool", "pier",
             "ship hull", "spin arrow", "stop pad", "warp pad", "floor mark", "hole", "gate", "railing", "invisible wall"]
WALL = {"window": ["window"], "picture": ["picture"], "town map": ["map"],
        "notice": ["calendar", "board", "pamphlet", "picture"], "poster": ["picture", "board", "poster"],
        "blackboard": ["board", "blackboard"], "monitor": ["tv", "monitor"],
        "porthole": ["window"], "blueprints": ["picture", "board"],
        # 0.18.0 (the Rocket Hideout): the parts Let's Go calls "vent" and "shutter" in its Hideout floors.
        "vent": ["vent"], "shutter": ["shutter"],
        # 0.18.0: the Hideout's lift doors are hung on the wall like its other wall things (Let's Go's "elevator" parts).
        "elevator door": ["elevator"],
        # D-1107: Silph Co.'s floor sign, hung on the wall between its stairs: each of Let's Go's eleven Silph Co. floors has its own sign
        # plate there (plate01), the one part of each floor's model with that word.
        "floor sign": ["plate"],
        # indoor-wall-details: the small things FireRed draws on a wall.
        "window end": ["window"], "framed panel": ["frame"], "button panel": ["button"], "lamp rail": ["handrail"], "gym crest": ["emblem", "crest"]}
PIECE = {
    "stair panel": [],
    "plant": ["plant", "plant01", "flower"], "counter": ["counter"], "table": ["table", "desk"],
    "rock": ["rock"], "bookshelf": ["bookshelf", "shelf", "books", "book"], "PC": ["pc"], "TV": ["tv"],
    "cupboard": ["shelf"], "kitchen": ["kitchen", "kitchenset"], "sink": ["kitchen"], "shelf": ["shelf"],
    "statue": ["statue"], "wireless monitor": ["machine", "pc"], "display case": ["showcase"],
    "gym statue": ["statue"], "computer": ["pc", "machine"], "desk": ["desk", "table"],
    "first-aid box": [], "healing machine": ["machine"], "records machine": ["machine", "pc"],
    "drinks fridge": ["vendingmachine", "icebox"], "bed": ["bed", "pokebed"], "chair": ["chair", "sofa"],
    "dresser": ["shelf", "box"], "game console": ["switch"], "lab machine": ["machine", "machinery"],
    "space shuttle": ["spaceshuttle", "shuttle"], "fridge": ["icebox"], "sofa": ["sofa"], "bin": ["dustbox", "trash"],
    # A telephone is what Let's Go calls an "extension" (bm_extension01 in the Celadon Condominiums, bm_extension01_grp on each Silph Co. floor,
    # the Rocket Hideout's bm_extension01_01_02): no Let's Go part is named telephone or phone.
    "lamp": ["lamp"], "vending machine": ["vendingmachine"], "telephone": ["telephone", "phone", "extension"],
    "boxes": ["box", "container"], "crates": ["box", "container"], "barrel": ["container"],
    "food": ["plate", "dish", "fruitbasket", "teaset", "cup"], "diary": ["book"], "sign": ["board"],
    "planter": ["plant", "flower"], "binoculars": ["binoculars"], "gravestone": ["tomb"],
    "fountain": ["fountain"], "bicycle": ["bike"], "tree": ["tree", "plant"], "machine": ["machine", "machinery"],
    "network machine": ["machine", "machinery"], "generator": ["machine", "machinery"], "quiz machine": ["machine"],
    "record machine": ["machine"], "slot machine": ["machine"], "teleporter": ["machine"], "lamp post": ["lamp"],
    "rubble": ["rock"], "pillar": ["pillar"], "pole": ["pole"], "electric barrier": [], "truck": ["truck"], "cable": ["cable"], "wall computer": ["pc", "machine"],
}
STAND = {"bed"}
PARTS = {"counter": {"center": ["fb2558fe88db4a06964ca92fd6"]}}
# Kinds Let's Go has no piece of (research/furniture-facts.md section 5, "only a near kind"): their piece is the
# nearest kind's part from the same kind of building, never squeezed past a half; with none that fits, the room is
# left and named (the planning session's ruling on the Centers' second floors).
NEAR = {"records machine", "wireless monitor"}
# RC-13: the thing a piece is for (a console, a TV, a PC) keeps its own proportions and all its parts; what it stands on
# is narrowed to its width and depth. RC-14: a screen is never above the player's head (RED stands 1.75 cells high).
DEVICE = {"PC", "TV", "game console", "computer"}
HEAD = {"TV": 1.75}
# RC-20: a table is a table. Outside a house a table takes no piece under a cloth (the kotatsu, which reads as a bed).
PLAIN = {"table": ["house"]}
# RC-19 (i): kinds that repeat are laid as N whole pieces side by side where their cells are longer than one piece.
# rooms-kanto-rest: a rock too (the Power Plant's boulders, one Strength boulder a cell). A tree does not: Let's Go's own gym
# hedge (t007gym01 tree05) gives no one-cell bush (its lumps are about 1.25 by 1.64 cells), so a repeating tree took another
# building's potted plant on its shelf and laid rows of shelves (the 12-09 read).
# A cupboard too (BUG-66a5e4aa): it wears the shelf's Let's Go parts, so a run of up to eight cells is laid as whole pieces as a shelf is.
# The roof's drinks machines stand three wide in FireRed and one of Let's Go's covers under half of that: they repeat too.
REPEAT = {"vending machine", "bookshelf", "counter", "cupboard", "display case", "shelf", "table", "gravestone", "rock"}
# rooms-kanto-rest: a kind's piece in the field kit's own models (bin/archive/field/buildmodel.gfpak), offered right after the
# room's own model: the rock is the Strength boulder.
# D-1285: a kit entry "model:part" names the thing itself: a Pokemon Center's healing machine is the kit's `pc_machine` (its `machine` part), which
# Let's Go keeps out of the Center's room model; no other building's part named "machine" stands in for it.
KIT = {"rock": ["buildmodel/kairiki_rock"], "healing machine": ["buildmodel/pc_machine:machine"]}
# D-1288 (the owner: "Replace all 3"): in every Pokemon Center the wall monitor, the first-aid box and the two 2F machines are Let's Go's own, not another
# building's objects (a gym's flat monitor, a house's cabinet, a lab rack, a power plant's cabinet). `in` is read by import_letsgo_rooms.scoped: the fields
# replace the kind's own in the rooms whose name holds the key. The monitor is the display part of the field kit's own healing machine (com_pc_display);
# Let's Go has no first-aid box of its own (nothing by that name in a Center or Mart model; the kit's names are hashed): nothing is drawn on its counter cell;
# the records machine and the wireless monitor are the PC on its desk the 1F PC is (the part of Bill's PC that the owner called great).
PC_ON_DESK = "r025r01/r025r0101_00:pc01_1+bm_desk02_1"
# ROOM-PIECES K7: the one piece a kind is named for, searched right after the room's own model and the kit's: the Centers' computer on its desk, for a room with none of its own.
# (The first-aid box has no word above: Let's Go has none, and the Center's first-aid box is made by rule on its cell: D-1288 drew nothing, the owner reversed it 12-21.)
# A gym with no statue of its own (Viridian Gym) takes the League's statue: the champion room's figure (statue-whole-figure).
LEAGUE_STATUE = "t010champ/t010champ01_00:statue_set#outline0"
NAMED = {"PC": [PC_ON_DESK], "computer": [PC_ON_DESK], "town map": ["t002pc01/t002pc01_00:com_pc_map_01"],
         "gym statue": ["t010champ/t010champ01_00:statue_set"]}
# hideout-plain-machines (BUG-6fc71f4d): B3F's wall machines are one part of its model, so no run took one and grey boxes stood: the Hideout's own
# machine of B1F is set over FireRed's cells.
SCOPED = {"machine": {"RocketHideout_B3F": {"piece": "t007r08/t007r0801_00:machine05_001+machine_01_002", "repeat": True}},
          "sink": {"SSAnne": {"own_parts": ["kitchen02"]}},
          "drinks fridge": {"Mart": {"own_parts": ["objset03"]}},
          "monitor": {"PokemonCenter": {"kit": ["buildmodel/pc_machine:com_pc_display"]}},
          "first-aid box": {"PokemonCenter": {"made": "firstaid"}, "TrainerTower": {"made": "firstaid"}},
          "records machine": {"PokemonCenter": {"piece": PC_ON_DESK}},
          # ROOMS-WHOLE rule 6: Let's Go has no Network Machine (a loop machine of another building stood there as a white tub): FireRed's tall machine is made.
          "network machine": {"OneIsland_PokemonCenter_1F": {"made": "network"}},
          "wireless monitor": {"PokemonCenter": {"piece": PC_ON_DESK}},
          # statue-figures-rest: FireRed draws a creature on the pedestal in these rooms (read from the tileset pictures: the plinth's upper half stands on the cell above), so
          # the statue is the League's figure on its pedestal, not Let's Go's bare plaque. A released room's pin gives way to it.
          "statue": {"PokemonMansion": {"piece": LEAGUE_STATUE}, "TrainerTower": {"piece": LEAGUE_STATUE}, "Route22_NorthEntrance": {"piece": LEAGUE_STATUE}},
          "gym statue": {"ViridianCity_Gym": {"piece": LEAGUE_STATUE}}}
# RC-15: rugs and the chairs at a table are pieces like any other, though FireRed lets one walk on them (plain cells,
# so the names file, which lists fixture cells only, has none). Named by the rooms helper from FireRed's own room pictures
# (research/furniture-work/rooms/PalletTown_PlayersHouse_1F.png and _2F.png), for the planning session to confirm.
WALKABLE = [
    ("Building", [0x043, 0x044, 0x045, 0x046, 0x053, 0x056, 0x05b, 0x05c, 0x05e], "rug",
     "green rug with a dotted border (Red's house, both floors); walkable"),
    ("GenericBuilding1", [0x296], "rug", "the rug's cell in front of Red's console, with the console's cable; walkable"),
    ("Building", [0x04b, 0x04e], "chair", "rooms-read-c: the blue chair with its back beside the table (six houses); walked on"),
    # 0.17.1 (the Elite Four's rooms): the metatiles the story's scripts set (setmetatile) are named too, or the room falls back to blocks
    # the moment the way in shuts (CloseEntry, Lance's SetEntryClosed) or the door opens (SetDoorOpen, OpenDoorLance).
    ("PokemonLeague", [0x29d, 0x29e, 0x29f, 0x2a5, 0x2a6, 0x2a7], "wall", "0.17.1: the way in, shut behind the player (setmetatile)"),
    ("PokemonLeague", [0x28e], "doorway", "0.17.1: the top of the opened door (setmetatile)"),
]


CERULEAN_UNCLEAR = {("CeruleanGym", (0x294,)): "picture", ("BikeShop", (0x28b,)): "boxes",
                    ("BurgledHouse", (0x2ae, 0x2af)): "plant"}

# RC-28 (Vermilion City, the S.S. ANNE, Routes 5, 6, 11): the "unclear" metatiles of these rooms are named from FireRed's
# pictures of them (research/furniture-work/rooms/SSAnne_*.png and the others) by the builder, for the planning session
# to confirm: the cabins' striped and green bands are the wall itself (a printed wall, not a blind or a rug), the
# deck's white domes are round tables on a stand, the captain's grey box is his armchair, the Day Care's white box
# on the wall is the top of its computer (day-care-pieces, 12-21: the PC kind, the same as the cell below it), the glass panels of the gates' upper floors are windows, and the Gym's two grey ribbed
# columns beside the back panel are pillars (Let's Go's Gym has a part of that name).
VERMILION_UNCLEAR = {("GenericBuilding2", (0x2a8, 0x2a9)): "window", ("SSAnne", (0x291,)): "wall",
                     ("SSAnne", (0x292,)): "wall", ("SSAnne", (0x304,)): "kitchen", ("SSAnne", (0x377,)): "table",
                     ("FanClubDaycare", (0x2e0,)): "PC", ("VermilionGym", (0x2a0, 0x2a8)): "pillar"}


# 0.18.0 (Pokemon Tower, Rocket Hideout): the seven "unclear" Silph Co metatiles of the Hideout's floors, named by the Let's
# Go part each is drawn as (tools/room_kind_groups.py prints them): the grey grille on the wall is Let's Go's "vent", the white
# and the orange slatted panels are its "shutter" (the Hideout's fourth floor has one).
HIDEOUT_UNCLEAR = {("SilphCo", (0x28a, 0x292)): "vent", ("SilphCo", (0x2b8, 0x2b9, 0x2ba)): "shutter"}

# 0.17.2: the Hideout's barrier (B1F and B4F): the maps' own scripts set these four metatiles, with collision, while it is shut
# (RocketHideout_B1F_EventScript_SetBarrier), so the plan holds them from the first frame. Named as Let's Go's "shutter", the part both
# floors already have; no line of the names file names them.
HIDEOUT_BARRIER = [("SilphCo", [0x2ce, 0x2cf, 0x2d6, 0x2d7], "shutter",
                    "0.17.2: the Hideout's barrier while shut (set by the map's script with collision), drawn as Let's Go's shutter")]

# 0.17.1 (the Elite Four's rooms): the two "unclear" metatiles of the League's rooms. Lance's room has six cells of the primary
# Building metatile 249 (a grey box with a small screen, standing in rows against his back wall and the way in) and Let's Go's
# Lance room has exactly six poles (champ05_pole1 to 6): the cells are the poles, a new kind with that word. The Champion's room
# has six cells of the League's own 3c7 (a white ring on black, two columns of three along the carpet) and Let's Go's champion
# stage stands on its pillars (stage_pillar): the cells are pillars.
LEAGUE_UNCLEAR = {("Building", (0x249,)): "pole", ("PokemonLeague", (0x3c7,)): "pillar"}


def snake(name):
    return re.sub(r"(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])", "_", name).lower().replace("__", "_")


def decomp_tilesets(root):
    """{CamelName: (folder under data/tilesets, metatile count)} from metatiles.h and the .bin sizes."""
    text = open(os.path.join(root, "src", "data", "tilesets", "metatiles.h"), encoding="utf-8").read()
    out = {}
    for sym, path in re.findall(r"gMetatiles_(\w+)\[\]\s*=\s*INCBIN_U16\(\"([^\"]+)\"\)", text):
        size = os.path.getsize(os.path.join(root, path))
        out[sym] = (os.path.dirname(path).replace("data/tilesets/", ""), size // 16)
    return out


def released_tilesets(root):
    layouts = {x["id"]: x for x in json.load(open(os.path.join(root, "data", "layouts", "layouts.json"), encoding="utf-8"))["layouts"] if "id" in x}
    used = set()
    maps = os.path.join(root, "data", "maps")
    for name in sorted(os.listdir(maps)):
        if not name.startswith(RELEASED):
            continue
        m = json.load(open(os.path.join(maps, name, "map.json"), encoding="utf-8"))
        if m.get("map_type") != "MAP_TYPE_INDOOR":
            continue
        lay = layouts[m["layout"]]
        used.update(t.replace("gTileset_", "") for t in (lay["primary_tileset"], lay["secondary_tileset"]))
    return used


def read_names(path):
    rows = []
    for line in open(path, encoding="utf-8").read().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        ts, ids, kind, note = [x.strip() for x in line.split("|")]
        rows.append((ts, [int(i, 16) for i in ids.split()], kind, note))
    return rows


# walkable-furniture: cells of one thing that one walks on (one piece for all), metatiles that are only a part of a thing beside them (no piece
# of their own), and metatiles read and not settled (no row, no piece).
THINGS = [('RestaurantHotel', 'settee', ['2b0', '2b8', '2c0']), ('SSAnne', 'lounger', ['384', '38c']), ('Condominiums', 'sofa', ['2e5 2e6 2e7', '2e0 2e1 2e2']), ('FanClubDaycare', 'chair', ['2c0', '2c8']), ('FanClubDaycare', 'chair', ['2c1', '2c9']), ('FanClubDaycare', 'sofa', ['2c2 2c3', '2ca 2cb']), ('SilphCo', 'sofa', ['328 329 32a'])]
PARTS_ONLY = [('Building', '047 057 08c 0f5 0f6 155 156 0d2 132 102 12e'), ('Building', '240 241'), ('Building', '038 03e 03f 0bb 0bc 0bd 11b 11c 11d 182'), ('Building', '03b 03c 0be 11e 14d 14e'), ('Building', '03d 0ba 11a'), ('Building', '039 03a 0e8 0e9 148 149'), ('RestaurantHotel', '281'), ('SSAnne', '30b'), ('Condominiums', '2c8 2c9 340 341 342 343'), ('GenericBuilding1', '28b 28d'), ('GenericBuilding2', '2c8 2c9'), ('GenericBuilding2', '2e8 2e9 2ef'), ('GenericBuilding2', '32e 331'), ('PokemonCenter', '294 300 340'), ('PokemonCenter', '2cd 2ce'), ('DepartmentStore', '2be 2bf 31b'), ('DepartmentStore', '30b 30c'), ('FanClubDaycare', '2b0 2b1 2d1 2d2'), ('FanClubDaycare', '2a8 2a9 328 329'), ('School', '281 282'), ('BikeShop', '294'), ('BurgledHouse', '297'), ('SeaCottage', '29b'), ('Museum', '2dc'), ('Museum', '2ae 2ca'), ('Museum', '296'), ('Lab', '2b0 2b1 2b2'), ('Lab', '293 294 2df'), ('GameCorner', '2d5 2e9 2ea'), ('SilphCo', '300 301 34d 34e'), ('SafariZoneBuilding', '2e8 2e9'), ('SafariZoneBuilding', '2b2'), ('TrainerTower', '2d5 2d6'), ('PewterGym', '2af'), ('CeruleanGym', '2d0 2d1'), ('VermilionGym', '2b9'), ('VermilionGym', '2b0'), ('CeladonGym', '2b8'), ('FuchsiaGym', '288'), ('SaffronGym', '296'), ('CinnabarGym', '2af'), ('ViridianGym', '2a1')]
UNSETTLED = [('PokemonCenter', '295 2f6 36b 36f', 'the foot of a grey thing on the wall row'), ('FanClubDaycare', '2f0 2cf 2e7', 'the lower edge of something on the wall row'), ('School', '290', 'floor with a shadow under the desk'), ('SeaCottage', '2a8', 'the foot of a machine'), ('Museum', '2b5 2c6 2f8', 'the foot of a tall yellow thing or of a stand'), ('Lab', '2b5 2b6 323 327 328 329 32a 32e 30b', "the feet of the lab's machines"), ('GameCorner', '2ca 2cb 2da 304 2a8 2a9 2d8 2d9 2de', 'the ends of the slot machine rows and the prize shelf; 2de may be a seat'), ('SilphCo', '30d 30e 30f 37e 383 384 3f7', 'the feet of office machines'), ('TrainerTower', '2cd 2cf', 'the lower edge of something on the wall row')]


def make(names, root):
    """names: the path of the names file."""
    sets = decomp_tilesets(root)
    used = released_tilesets(root)
    tilesets = {}
    for camel in sorted(used):
        folder, count = sets[camel]
        primary = folder.startswith("primary/")
        tilesets[folder] = {"first": 0 if primary else PRIMARY_COUNT, "count": count}
    rows, seen = [], {}
    for ts, ids, kind, note in read_names(names):
        # RC-27 (Cerulean City): the four "unclear" cells of its rooms are named from the pictures by the builder:
        # the gym's wall spout is hung on the wall, the bike shop's red object on a stand is a toolbox, the burgled
        # house's knocked-over things are a plant.
        if kind == "unclear" and (ts, tuple(ids)) in CERULEAN_UNCLEAR:
            kind = CERULEAN_UNCLEAR[(ts, tuple(ids))]
            note = "RC-27: " + note
        if kind == "unclear" and (ts, tuple(ids)) in VERMILION_UNCLEAR:
            kind = VERMILION_UNCLEAR[(ts, tuple(ids))]
            note = "RC-28: " + note
        if kind == "unclear" and (ts, tuple(ids)) in HIDEOUT_UNCLEAR:
            kind = HIDEOUT_UNCLEAR[(ts, tuple(ids))]
            note = "0.18.0: " + note
        if kind == "unclear" and (ts, tuple(ids)) in LEAGUE_UNCLEAR:
            kind = LEAGUE_UNCLEAR[(ts, tuple(ids))]
            note = "0.17.1: " + note
        if ts not in used:
            continue
        folder = sets[ts][0]
        # RC-5 (FA-F3): Oak's lab, Lab 0x29f, two cells on the left wall: a chart pinned to the side wall.
        if folder == "secondary/lab" and 0x29f in ids:
            rows.append({"tileset": folder, "ids": ["29f"], "kind": "picture",
                         "note": "RC-5: a chart pinned to the left wall of Oak's lab, seen edge-on (was unclear: " + note + ")"})
            seen[(folder, 0x29f)] = "picture"
            ids = [i for i in ids if i != 0x29f]
        for i in ids:
            # A metatile named twice keeps its first name (the names file is read top to bottom).
            seen.setdefault((folder, i), kind)
        ids = [i for i in ids if seen[(folder, i)] == kind]
        if ids:
            rows.append({"tileset": folder, "ids": ["%03x" % i for i in ids], "kind": kind, "note": note})
    kinds = {}
    for k in STRUCTURE:
        kinds[k] = {"class": "structure"}
    for k, words in WALL.items():
        kinds[k] = {"class": "wall", "letsgo": words}
    for k, words in PIECE.items():
        kinds[k] = {"class": "piece", "letsgo": words, **({"stand": True} if k in STAND else {})}
    # FA-11: an unclear metatile is named before its room is released; a room that holds one is not built.
    kinds["unclear"] = {"class": "unclear"}
    # Parts the kind table names for a kind in a kind of room (data, RC-3: a room's own piece is always tried first,
    # named or not): the Pokemon Centers' own counter is a part with no name in Let's Go's model.
    for kind, by_room in PARTS.items():
        kinds[kind]["parts"] = by_room
    for kind in NEAR:
        kinds[kind]["near"] = True
    for kind in DEVICE:
        kinds[kind]["device"] = True
    for kind, top in HEAD.items():
        kinds[kind]["head"] = top
    for kind, rooms in PLAIN.items():
        kinds[kind]["plain"] = rooms
    for kind, pieces in KIT.items():
        kinds[kind]["kit"] = pieces
    for kind, pieces in NAMED.items():
        kinds[kind]["named"] = pieces      # ROOM-PIECES K7
    for kind, rooms in SCOPED.items():
        kinds[kind]["in"] = rooms
    for kind in REPEAT:
        kinds[kind]["repeat"] = True
    # RC-28: Let's Go's Vermilion Gym has no beam (its barrier is an effect): the importer makes the piece by rule, a beam on each
    # row of FireRed's cells. A blocked cell is covered by it (FA-1); opened by the switches, the cells are floor again.
    kinds["electric barrier"]["made"] = "beam"
    # S1 (the S.S. ANNE, the owner 2026-12-07): Let's Go has no cabin door and no round porthole of the ship's own (its "window" part is the
    # Champion's room's tall one): both are made by rule, a door hung on each cabin door's wall cell and a small round window.
    # silph-desks-blocks: no room of Let's Go's Silph has a desk to fill FireRed's tables: one maker makes them on every floor.
    kinds["office desk"] = {"class": "piece", "letsgo": [], "made": "office_desk"}
    # rooms-read-c: Let's Go has no microscope (a table or a desk borrowed would hold none): it is made by rule on its stand.
    kinds["microscope"] = {"class": "piece", "letsgo": ["table", "desk"]}
    # silph-fountains: the Silph lobby's two pools are laid as rectangles by the plan; Let's Go's part for one repeated as rows of white seats. Each run is a made pool.
    kinds["fountain"] = {"class": "piece", "letsgo": [], "made": "pool"}
    # D-1389: a harbour's rails stand on floor as pieces; quay_room lays the handrail on each run.
    kinds["quay rail"] = {"class": "piece", "letsgo": [], "made": "quay_rail"}
    kinds["gold gravestone"] = {"class": "piece", "letsgo": [], "made": "gold_grave", "repeat": True}
    kinds["porthole"] = {"class": "wall", "letsgo": [], "made": "porthole"}
    # the Fighting Dojo's two windows are round with a cross of bars (BUG-6804e1f8): Let's Go's window part is a square dark one.
    kinds["round window"] = {"class": "wall", "letsgo": [], "made": "porthole"}
    kinds["cabin door"] = {"class": "wall", "letsgo": [], "made": "door"}
    kinds["back doorway"] = {"class": "wall", "letsgo": [], "made": "doorway"}
    # indoor-wall-details: a wall thing no model holds is made flat on the wall in its tile's colour; Let's Go's own comes first where a model has one.
    for name, how in (("window", "panel"), ("window end", "panel"), ("framed panel", "panel"), ("button panel", "panel"), ("gym crest", "panel"), ("lamp rail", "lamp_rail")):
        kinds[name]["made"] = how
    # D-1397 (R15): a standing thing on cells one walks on is drawn too, at the back edge: RED never stands inside it.
    for name, how in (("orb lamp", "orb_lamp"), ("glass screen", "glass_screen"), ("flower vase", "flower_vase")):
        kinds[name] = {"class": "cushion", "letsgo": [], "made": how}
    kinds["gym crest"]["made"] = "crest"      # a gym's badge sign is round (BUG-6804e1f8)
    # BUG-ed97c4ce, BUG-57c4942e: no model of Let's Go's holds FireRed's orange units or its fish tanks: both are made, never another kind's part.
    for name, how in (("conveyor unit", "conveyor"), ("fish tank", "fish_tank")):
        kinds[name] = {"class": "piece", "letsgo": [], "made": how}
    # a fence or a railing that stands across cells (the quay's, the roof's, the pen's): low, made by rule, never a full wall.
    kinds["rail"] = {"class": "piece", "letsgo": [], "made": "rail"}
    # rooms-next: the table with a stack of papers of Silph's and the Hideout's floors (it was read as a computer).
    kinds["papers"] = {"class": "piece", "letsgo": [], "made": "papers"}
    # the galley's sinks: a kitchen unit of the room's own; where no model holds one, the worktop made by rule.
    if "sink" in kinds:
        kinds["sink"]["made"] = "counter"
    # FireRed's spin and stop tiles are Let's Go's own panels where the room has them (a material of this name).
    kinds["spin arrow"]["panel"] = "panel_green01_02"
    kinds["stop pad"]["panel"] = "panel_yellow01_01"
    kinds["shelf"]["parts"] = {"mart": ["objset05_a_01", "objset05_b_01", "objset05_a_02", "objset05_b_02", "objset04_01", "objset04_02"]}
    # RC-15, RC-15a: a floor covering is laid on its cells, stretched on each axis by itself; one walks on it. A seat
    # on an open cell is a flat cushion (Let's Go's floor cushion, zabuton), laid on its own cell the same way.
    kinds["rug"] = {"class": "cover", "letsgo": ["carpet", "rug", "mat"], "stand": True, "made": "rug"}      # (made where the room's own model has no carpet)
    kinds["seat"] = {"class": "cushion", "letsgo": ["zabuton", "cushion"], "stand": True}
    # walkable-furniture (owner 12-21): furniture on cells one walks on (rooms.rs WALKED_FURNITURE) is its base kind under the name "walked ...".
    for name, words in (("stool", ["chair", "stool"]), ("deck chair", ["chair"]), ("register", ["cashtray", "register"]), ("network machine", ["machine"]),
                        ("bicycle parts", ["bicycle", "bike"]), ("boxes", ["box"])):
        kinds.setdefault(name, {"class": "piece", "letsgo": words})
    for name in ("chair", "stool", "sofa", "deck chair", "bed", "desk", "display case", "register", "network machine", "plant", "boxes", "game console", "machine", "bicycle parts"):
        walked = {"class": "cushion" if name in ("chair", "stool") else "piece", "letsgo": kinds[name]["letsgo"]}
        if name in ("chair", "stool", "sofa", "deck chair", "bed"):
            walked["stand"] = True      # RED steps onto it
        kinds["walked " + name] = walked
    # The Pokemon Centers' pairs of square stools, one kind a colour (the made piece takes its kind's tile colour); no Let's Go room has one.
    for name in ("walked yellow stool", "walked blue stool"):
        kinds[name] = {"class": "cushion", "letsgo": [], "made": "stool", "stand": True}
    if "telephone" in kinds:
        kinds["walked telephone"] = {"class": "piece", "letsgo": kinds["telephone"]["letsgo"]}
    # walkable-furniture (owner 12-21): seats on cells one walks on that Let's Go has no low part for: made by rule, RED steps onto them.
    for name, words in (("armchair", ["chair"]), ("settee", ["sofa"]), ("lounger head", ["ship_chair", "chair", "bench"]),
                        ("lounger foot", ["ship_chair", "chair", "bench"])):
        # `letsgo`: the piece to take, the room's own first and then its family's; `made`: the maker where Let's Go has none.
        kinds[name] = {"class": "cushion", "letsgo": words, "made": name, "stand": True}
    # Things on walked cells that no FireRed chair or sofa is: cushion class, so the room builder lays a piece on the walked cell.
    for name, words in (("stool", ["stool", "chair"]), ("floor console", ["switch"]), ("floor bicycle", ["bike"])):
        kinds[name] = {"class": "cushion", "letsgo": words, "stand": True}
    kinds["deck chair"]["letsgo"] = ["ship_chair", "chair", "bench"]
    kinds["walked deck chair"]["letsgo"] = kinds["deck chair"]["letsgo"]
    for ts, ids, kind, note in WALKABLE:
        folder = sets[ts][0]
        ids = [i for i in ids if (folder, i) not in seen]
        for i in ids:
            seen[(folder, i)] = kind
        if ids:
            rows.append({"tileset": folder, "ids": ["%03x" % i for i in ids], "kind": kind, "note": note})
    for ts, ids, kind, note in HIDEOUT_BARRIER:
        folder = sets[ts][0]
        ids = [i for i in ids if (folder, i) not in seen]
        for i in ids:
            seen[(folder, i)] = kind
        if ids:
            rows.append({"tileset": folder, "ids": ["%03x" % i for i in ids], "kind": kind, "note": note})
    # 0.18.0 (Pokemon Tower): metatile 285 was listed with the tower's walls, but its cells are open (FireRed lets one walk on
    # them: the floor's edge where the wall's shadow falls), so the room builder keeps them floor.
    for r in rows:
        if r["tileset"] == "secondary/pokemon_tower" and "285" in r["ids"] and r["kind"] == "wall":
            r["ids"].remove("285")
            rows.append({"tileset": r["tileset"], "ids": ["285"], "kind": "floor",
                         "note": "0.18.0: walkable edge of the floor under the wall (listed as a wall; its cells are open)"})
            break
    # S1: the cabin doors' metatiles. 395 is the corridor's walkable warp cell (it was listed with the stairs, so no door was made); 2ad (the
    # corridor wall beside it) and 3bf (the frame above a cabin's or the gangway's 281) are the wall cells a door is set in.
    for r in rows:
        if r["tileset"] == "secondary/ss_anne":
            for i in ("395", "2ad", "3bf"):
                if i in r["ids"]:
                    r["ids"].remove(i)
    rows[:] = [r for r in rows if r["ids"]]
    rows.append({"tileset": "secondary/ss_anne", "ids": ["395"], "kind": "floor",
                 "note": "S1: the cabin door's own cell in the corridor (a warp, walkable): floor; the door is hung on the wall beside it (was kind stairs: no door was made)"})
    # back-doorway-not-drawn: a doorway in a back wall with no warp at it (the Day Care's, the Two Island Game Corner's) is a thing hung on that wall; its
    # frame's other cells, and Two Island's walkable 307, stay what they were.
    for tileset, ids in (("secondary/fan_club_daycare", ["314", "315", "31c", "31d"]), ("secondary/game_corner", ["2ff", "308", "310"])):
        for r in rows:
            if r["tileset"] == tileset and r["kind"] == "doorway":
                r["ids"] = [i for i in r["ids"] if i not in ids]
        rows.append({"tileset": tileset, "ids": ids, "kind": "back doorway", "note": "back-doorway-not-drawn: a doorway with no way through, drawn on its wall"})
    # fan-club-table-dark-block: the Fan Club's long table is three cells wide; its middle column (29e, 2a6) was named wall by the shared wall row.
    for r in rows:
        if r["tileset"] == "secondary/fan_club_daycare" and r["kind"] == "wall":
            r["ids"] = [i for i in r["ids"] if i not in ("29e", "2a6")]
        if r["tileset"] == "secondary/fan_club_daycare" and r["kind"] == "table" and "29d" in r["ids"]:
            r["ids"] = r["ids"] + ["29e", "2a6"]
    rows.append({"tileset": "secondary/ss_anne", "ids": ["2ad", "3bf"], "kind": "cabin door",
                 "note": "S1: the wall cell a cabin door is set in (the corridor's wall beside the 395 warp cell; the cabin's and the ship's own door frame above the 281 warp cell): a door is hung on it"})
    missing = sorted({r["kind"] for r in rows} - set(kinds))
    return {
        "_comment": "FA-5: what each FireRed room metatile is (kind; a piece is the touching cells of one kind on a map; its front is toward the cell it is used from, the room builder's rule). Made by tools/make_room_kinds.py from the planning "
                    "names (tools/room-kinds-names.txt) for the tilesets of the released stretch; "
                    "do not edit by hand, change that file and make it again (tools/make_room_kinds.py). 'unclear' rows stop their room's import.",
        "tilesets": tilesets,
        "kinds": kinds,
        "rows": rows,
        "things": [{"tileset": sets[t][0], "kind": k, "ids": [r.split() for r in ids]} for t, k, ids in THINGS if t in used],
        "parts": [{"tileset": sets[t][0], "ids": ids.split()} for t, ids in PARTS_ONLY if t in used],
        "unsettled": [{"tileset": sets[t][0], "ids": ids.split(), "why": why} for t, ids, why in UNSETTLED if t in used],
        "unknown_kinds": missing,
    }


def main(argv):
    proto = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    root = argv[0] if argv else os.path.join(proto, "reference", "pokefirered")
    out = argv[1] if len(argv) > 1 else os.path.join(proto, "room-kinds.json")
    table = make(NAMES, root)
    if table["unknown_kinds"]:
        raise SystemExit("kinds with no class: %s" % table["unknown_kinds"])
    del table["unknown_kinds"]
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        json.dump(table, f, indent=1, ensure_ascii=False)
        f.write("\n")
    print("room kinds: %d rows, %d metatiles, %d tilesets -> %s" % (
        len(table["rows"]), sum(len(r["ids"]) for r in table["rows"]), len(table["tilesets"]), out))


if __name__ == "__main__":
    main(sys.argv[1:])
