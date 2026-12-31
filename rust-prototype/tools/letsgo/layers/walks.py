"""The walk ends (design 2.0.0, section 4, rule 2): each walk list of a place's scripts, its end worked out once in FireRed's cells (start and steps),
tied to the nearest anchor and laid from that anchor's cell on the zone. Also the other cells the scripts name. Read from the player's own field.json."""
from typing import NamedTuple

import json
import os
import collections

import anchors
import zone_form

PLAYER, LAST_TALKED = 0xFF, 0x800F
NEAR = 14  # an end further than this from every anchor is a hand row
STEPS = {"down": (0, 1), "up": (0, -1), "left": (-1, 0), "right": (1, 0)}
# Movement action codes (event_object_movement.h): runs of four in the order down, up, left, right; cells moved by the code at the run's start.
MOVES = {first + i: (way, cells) for first, cells in ((0x08, 1), (0x0C, 1), (0x10, 1), (0x14, 2), (0x1D, 1), (0x31, 1), (0x35, 1), (0x39, 1), (0x3D, 1), (0x41, 1),
                                                      (0x46, 1), (0x4E, 1)) for i, way in enumerate(("down", "up", "left", "right"))}
STEP_END = 0xFE
TURNS = frozenset([*range(0x00, 0x08), *range(0x21, 0x31), 0x4A, 0x4B, 0x5A])  # face, walk in place, face the player or as before
DELAYS = frozenset(range(0x18, 0x1D))
TRAINER_POINTERS = {0: 2, 1: 3, 2: 3, 3: 1, 4: 3, 5: 2, 6: 4, 7: 3, 8: 4, 9: 2}
TRAINER_GOES_ON = (1, 2, 6, 8)  # these modes' last pointer is a script
SIZES = {
    0: "nop nop1 end return returnram endram waitstate dotimebasedevents gettime waitse waitfanfare fadedefaultbgm getpartysize faceplayer trainerbattle dotrainerbattle gotopostbattlescript gotobeatenscript waitmessage closemessage lockall lock releaseall release waitbuttonpress drawbox hidemonpic choosecontestmon startcontest showcontestresults contestlinktransfer checkplayergender resetweather doweather waitdooranim showelevmenu dowildbattle waitmoncry unloadhelp signmsg normalmsg trywondercardscript",
    1: "gotostd callstd setmysteryeventstatus fadeoutbgm fadeinbgm showcontestpainting bufferleadmonspeciesname fadescreen animateflash setstepcallback incrementgamestat textcolor",
    2: "gotostd_if callstd_if loadbyte copylocal compare_local_to_local compare_local_to_value special delay setflag clearflag checkflag playse playfanfare savebgm fadenewbgm checkitemtype adddecoration removedecoration checkdecor checkdecorspace waitmovement removeobject addobject checktrainerflag settrainerflag cleartrainerflag copyobjectxytoperm yesnobox giveegg checkpartymove playslotmachine random hidemoneybox getpokenewsactive fadescreenspeed setflashlevel dofieldeffect waitfieldeffect setrespawn setweather setmaplayoutindex turnvobject checkcoins addcoins removecoins showcoinsbox hidecoinsbox updatecoinsbox setmonmodernfatefulencounter checkmonmodernfatefulencounter setworldmapflag",
    3: "playbgm turnobject setobjectmovementtype bufferspeciesname bufferpartymonnick bufferitemname bufferdecorationname buffermovename buffernumberstring bufferstdstring setberrytree showmoneybox updatemoneybox setfieldeffectargument bufferboxname setmonmetlocation",
    4: "call goto setvar addvar subvar copyvar setorcopyvar compare_var_to_value compare_var_to_var callnative gotonative specialvar initclock getplayerxy additem removeitem checkitemspace checkitem addpcitem checkpcitem waitmovementat removeobjectat addobjectat showobjectat hideobjectat message multichoice erasebox drawboxtext showmonpic braillemessage setmonmove pokemart pokemartdecoration pokemartdecoration2 messageautoscroll playmoncry resetobjectsubpriority opendoor closedoor setdooropen setdoorclosed setvaddress vgoto vcall vmessage vbuffermessage loadhelp getbraillestringwidth",
    5: "goto_if call_if loadword setptr loadbytefromptr setptrbyte compare_local_to_ptr compare_ptr_to_local compare_ptr_to_value multichoicedefault multichoicegrid bufferstring addmoney removemoney checkmoney setobjectsubpriority setwildbattle vgoto_if vcall_if vbufferstring comparestat bufferitemnameplural",
    6: "applymovement setobjectxy setobjectxyperm",
    7: "warp warpsilent warpdoor warphole warpteleport setwarp setdynamicwarp setdivewarp setholewarp addelevmenuitem setescapewarp warpspinenter",
    8: "copybyte compare_ptr_to_ptr applymovementat setmetatile createvobject",
    14: "givemon",
}
SIZE = {name: size for size, names in SIZES.items() for name in names.split()}


class Found(NamedTuple):
    walks: list  # {"actor", "movement", "label", "kind", "ends": [(from, to)]}
    named: list  # other cells the scripts name
    tiles: dict = {}  # {cell: the shut bits the scripts' set-tile commands give it}
    seats: frozenset = frozenset()  # those a script sets a person on


class Laid(NamedTuple):
    walks: list
    named: list  # [FireRed x, z, zone x, z]
    faults: list


def steps(data, at):
    """The cells a movement list walks, one direction a cell."""
    out = []
    for code in data[at:at + 256]:
        if code == STEP_END:
            return out
        way, cells = MOVES.get(code, (None, 0))
        out += [way] * cells
    raise ValueError("a movement list at %d does not end" % at)


def kind(walked):
    """Section 4's classes: no step; one or two cells; three or more straight; three or more with a turn."""
    if len(walked) < 3:
        return "short" if walked else "still"
    return "straight" if len(set(walked)) == 1 else "turn"


class Named(set):
    """The cells a place's scripts name; `seats`: those a person is set on (`setobjectxy`, `setobjectxyperm`)."""

    def __init__(self):
        super().__init__()
        self.seats = set()


_CODE = [None, b"", []]      # the last field's script bytes and command names: made again for every walk, they were most of a walk's read


def _code(field):
    if _CODE[0] is not field["bytes"]:
        _CODE[:] = field["bytes"], bytes(field["bytes"]), [h.replace("ScrCmd_", "") for h in field["handlers"]]
    return _CODE[1], _CODE[2]


def _explore(field, entry, player, talked, templates, grid, walks, named, seen, left=None, tiles=None):
    """`left`: a list that takes where the people stand at each way out of the script."""
    data, names = _code(field)
    start = dict(templates)
    start[PLAYER] = player
    todo = [(entry, (), {}, start, None, None)]
    visited = set()
    while todo:
        pc, stack, known, at, compared, looked = todo.pop()      # looked: the way the script has turned RED; no part of the path's key
        while 0 <= pc < len(data):
            key = (pc, stack, tuple(sorted(known.items())), tuple(sorted(at.items())), compared)
            if key in visited or len(visited) > 20000:
                break
            visited.add(key)
            seen.add(pc)
            name = names[data[pc]] if data[pc] < len(names) else None
            if name not in SIZE:
                raise ValueError("script byte %d at %d is no command" % (data[pc], pc))

            def arg(offset, size=2, pc=pc):
                return int.from_bytes(data[pc + 1 + offset:pc + 1 + offset + size], "little")

            after = pc + 1 + SIZE[name]
            if name in ("end", "gotostd", "returnram", "endram"):
                if left is not None:
                    left.append(at)
                break
            if name == "return":
                if not stack:
                    break
                pc, stack = stack[-1], stack[:-1]
                continue
            if name == "goto":
                pc = arg(0, 4)
                continue
            if name == "call":
                pc, stack = arg(0, 4), stack + (after,)
                continue
            if name in ("goto_if", "call_if"):
                condition, target = arg(0, 1), arg(1, 4)
                jump = (target, stack + (after,) if name == "call_if" else stack)
                seen.add(target)  # a script another names is no script of the map's own, taken here or not
                holds = None if compared is None else [compared < 0, compared == 0, compared > 0, compared <= 0, compared >= 0, compared != 0][condition]
                if holds is None:
                    todo.append((jump[0], jump[1], dict(known), dict(at), compared, looked))
                elif holds:
                    pc, stack = jump
                    continue
            elif name == "trainerbattle":
                mode = arg(0, 1)
                after = pc + 1 + 5 + 4 * TRAINER_POINTERS[mode]
                if mode in TRAINER_GOES_ON:
                    todo.append((arg(1 + 4 + 4 * (TRAINER_POINTERS[mode] - 1), 4), stack, dict(known), dict(at), None, looked))
            elif name == "setvar":
                known[arg(0)] = arg(2)
            elif name == "copyvar":
                value = known.get(arg(2))
                if value is None:
                    known.pop(arg(0), None)
                else:
                    known[arg(0)] = value
            elif name == "compare_var_to_value":
                value = known.get(arg(0))
                compared = None if value is None else (value > arg(2)) - (value < arg(2))
            elif name.startswith(("compare_", "check", "specialvar", "yesnobox", "multichoice")):
                compared = None
            elif name in ("setobjectxy", "setobjectxyperm"):
                who, cell = known.get(arg(0), arg(0)), (arg(2), arg(4))
                at[who] = cell
                known.pop(-1 - who, None)  # set there: no walk of this script brought him
                named.add(cell)
                if isinstance(named, Named):
                    named.seats.add(cell)
            elif name in ("setmetatile", "opendoor", "closedoor"):
                named.add((arg(0), arg(2)))
                if tiles is not None and name == "setmetatile":
                    tiles.setdefault((arg(0), arg(2)), set()).add(arg(6))
            elif name in ("applymovement", "applymovementat"):
                who = arg(0)
                who = talked if who == LAST_TALKED and talked is not None else known.get(who, who)
                movement = arg(2, 4)
                moved = steps(data, movement)
                walk = walks.setdefault((who, movement), {"kind": kind(moved), "steps": moved, "ends": set()})
                if who == PLAYER and not moved:      # the script turns RED where she stands: the way she looks from here on
                    looked = _turned(data, movement) or looked
                # one turned where he stands beside the player: the two stand beside each other in the made room too
                if not moved and who != PLAYER and who in at and abs(at[who][0] - player[0]) + abs(at[who][1] - player[1]) == 1:
                    walk.setdefault("faces", set()).add((at[who], player))
                    codes = set(data[movement:data.index(STEP_END, movement)])
                    if codes & TURNS and codes <= TURNS | DELAYS:  # a list the game can swap for a step: no jump, no mark over his head
                        walk["turns"] = True
                if moved and who in at:
                    x, z = _after(at[who], moved)
                    inside = lambda c: 0 <= c[0] < grid[0] and 0 <= c[1] < grid[1]  # one a script set past the edge (the boat) sails there
                    if not inside((x, z)) and inside(at[who]):
                        # No actor walks off his map: this path started him where the script never does. His place is not followed further on it.
                        at = {k: v for k, v in at.items() if k != who}
                    else:
                        walk["ends"].add((at[who], (x, z)))
                        walk.setdefault("by", {}).setdefault((at[who], (x, z)), set()).add(player)      # the cell its script ran for
                        if who != PLAYER and looked:
                            walk.setdefault("toward", {}).setdefault((at[who], (x, z)), set()).add(looked)
                        if who != PLAYER:  # the walk of this run that brought him where this one starts (known[-1 - who])
                            if -1 - who in known:
                                walk.setdefault("after", set()).add((at[who],) + known[-1 - who])
                            known = {**known, -1 - who: (movement, at[who])}
                        at = dict(at)
                        at[who] = (x, z)
            pc = after


def _turned(data, movement):
    """The way a list of turns alone leaves one looking; None where it says none (face the player, a jump, a pause)."""
    way = None
    for code in data[movement:movement + 256]:
        if code == STEP_END:
            break
        for first, last in ((0x00, 0x08), (0x21, 0x31)):      # face, walk in place: runs of four, down up left right
            if first <= code < last:
                way = list(STEPS)[(code - first) % 4]
    return way


OPS = ("<", "==", ">", "<=", ">=", "!=")


def _block(data, names, at):
    """The commands of one straight block, from `at` to where it returns: (name, argument reader)."""
    while 0 <= at < len(data):
        name = names[data[at]] if data[at] < len(names) else None
        if name not in SIZE or name in ("end", "return", "returnram", "endram", "goto"):
            return
        arg = lambda offset, size=2, pc=at: int.from_bytes(data[pc + 1 + offset:pc + 1 + offset + size], "little")
        if name == "call":
            yield from _block(data, names, arg(0, 4))
        else:
            yield name, arg
        at += 1 + SIZE[name]


def stops(field, label):
    """The flag a map's script changes its layout on (Seafoam's stopped current), or None where it has no such script."""
    if label not in field["labels"]:
        return None
    data, names, flag = bytes(field["bytes"]), [h.replace("ScrCmd_", "") for h in field["handlers"]], None
    for name, arg in _block(data, names, field["labels"][label]):
        if name == "checkflag":
            flag = arg(0)
        elif name == "call_if" and flag and arg(0, 1) == 1 and any(inner == "setmaplayoutindex" for inner, _ in _block(data, names, arg(1, 4))):
            return flag
    return None


def posted_until(field, label):
    """Who a map's on-load script stands elsewhere while a flag is not set: {local id: that flag}."""
    if label not in field["labels"]:
        return {}
    data, names, flag, out = bytes(field["bytes"]), [h.replace("ScrCmd_", "") for h in field["handlers"]], None, {}
    for name, arg in _block(data, names, field["labels"][label]):
        if name == "checkflag":
            flag = arg(0)
        elif name == "call_if" and flag and arg(0, 1) == 0:
            out.update({a(0): flag for inner, a in _block(data, names, arg(1, 4)) if inner == "setobjectxyperm"})
    return out


def posted(field, label):
    """Who a map's on-load script stands elsewhere while a flag is not set: {local id: (x, z)}."""
    if label not in field["labels"]:
        return {}
    data, names, flag, out = bytes(field["bytes"]), [h.replace("ScrCmd_", "") for h in field["handlers"]], None, {}
    for name, arg in _block(data, names, field["labels"][label]):
        if name == "checkflag":
            flag = arg(0)
        elif name == "call_if" and flag and arg(0, 1) == 0:
            out.update({a(0): (a(2), a(4)) for inner, a in _block(data, names, arg(1, 4)) if inner == "setobjectxyperm"})
    return out


def opened(field, label, walked, doors=()):
    """What a map's on-load script shuts and opens: {cell: what is true when it is open}: a flag ({"flag", "set"}), a variable
    ({"var", "op", "value"}) or trainers beaten ({"trainers"}: a count the script makes of them). `walked`: the template's walked cells.
    `doors`: the ways' cells: a tile set there under a check is the door itself, whatever its collision."""
    data = bytes(field["bytes"])
    names = [h.replace("ScrCmd_", "") for h in field["handlers"]]
    check, counted, out = None, {}, {}
    for name, arg in _block(data, names, field["labels"][label]):
        if name in ("checkflag", "checktrainerflag"):
            check = ("flag" if name == "checkflag" else "trainer", arg(0))
        elif name == "compare_var_to_value":
            check = ("var", arg(0), arg(2))
        elif name == "setvar":
            counted.pop(arg(0), None)
        elif name in ("call_if", "goto_if") and check:
            code = arg(0, 1)
            for inner, value in _block(data, names, arg(1, 4)):
                if inner == "addvar" and check[0] == "trainer":
                    counted.setdefault(value(0), []).append(check[1])
                elif inner == "setmetatile":
                    cell, shut = (value(0), value(2)), value(6) == 1
                    if shut != (cell in walked) and cell not in doors:
                        continue  # it changes the picture, not the way
                    if check[0] == "var":
                        op = OPS[code]
                        if shut:  # open when the script does not shut it
                            op = {"==": "!=", "!=": "==", "<": ">=", ">=": "<", ">": "<=", "<=": ">"}[op]
                        got = {"var": check[1], "op": op, "value": check[2]}
                        if check[1] in counted and op == "==" and len(counted[check[1]]) == check[2]:
                            got = {"trainers": counted[check[1]]}
                    else:
                        is_set = (code == 1) != (shut and cell not in doors)
                        got = {"flag": check[1], "set": is_set} if check[0] == "flag" else {"trainers": [check[1]]}
                    out[cell] = got
    return out


def hidden_ways(field, label, ways):
    """What a map's on-load script hides until a flag is set and a script then shows: {cell: {"flag", "set": True}} of every tile set under
    "that flag is unset" in a block that sets a way's own cell (`ways`: the warps') — CELADON GAME CORNER's stair behind the poster.
    Walking says nothing here: the shown stair's sides are solid and the hidden floor is not."""
    data = bytes(field["bytes"])
    names = [h.replace("ScrCmd_", "") for h in field["handlers"]]
    flag, out = None, {}
    for name, arg in _block(data, names, field["labels"][label]):
        if name == "checkflag":
            flag = arg(0)
        elif name in ("checktrainerflag", "compare_var_to_value"):
            flag = None
        elif name in ("call_if", "goto_if") and flag is not None and arg(0, 1) == 0:
            cells = [(v(0), v(2)) for n, v in _block(data, names, arg(1, 4)) if n == "setmetatile"]
            if set(cells) & set(ways):
                out.update({c: {"flag": flag, "set": True} for c in cells})
    return out


# Where the ferry puts the player ashore (seagallop.c sSeag): no warp tile of the map, so no way in of its own.
FERRY = dict({"%s_island_harbor" % n: (8, 5) for n in ("one", "two", "three", "four", "five", "six", "seven")},
             vermilion_city=(23, 32), cinnabar_island=(21, 7), navel_rock_harbor=(8, 5), birth_island_harbor=(8, 5))
FACING = {"MOVEMENT_TYPE_FACE_UP": (0, -1), "MOVEMENT_TYPE_FACE_DOWN": (0, 1), "MOVEMENT_TYPE_FACE_LEFT": (-1, 0), "MOVEMENT_TYPE_FACE_RIGHT": (1, 0)}


def _came(field, lines, templates, grid, walks, named):
    """An actor an earlier scene leaves somewhere comes to the player from there: a list of a trigger's script that ends beside no line's
    player from where the map sets him, and does from where another list leaves him, starts there; what he walks next starts where it ended."""
    def beside(a, b):
        return abs(a[0] - b[0]) + abs(a[1] - b[1]) == 1

    for who in sorted({w for w, _ in walks if w != PLAYER and w in templates}):
        left = {end for (w, _), walk in walks.items() if w == who for start, end in walk["ends"] if start == templates[who]}
        came, after = {}, {}
        for script, player in lines:
            if any(beside(e, player) for (w, _), walk in walks.items() if w == who for _, e in walk["ends"]):
                continue  # from where the map sets him he does come to this player
            for cell in sorted(left):
                found = {}
                _explore(field, field["labels"][script], player, None, templates | {who: cell}, grid, found, named, set())
                mine = {key: walk["ends"] for key, walk in found.items() if key[0] == who}
                up = {key: {(s, e) for s, e in ends if s == cell and beside(e, player)} for key, ends in mine.items()}
                for key, ends in mine.items():
                    came.setdefault(key, set()).update(up[key])
                    after.setdefault(key, set()).update((s, e) for s, e in ends if any(s == end for pairs in up.values() for _, end in pairs))
        for key, pairs in came.items():
            if pairs or after.get(key):
                walks[key]["ends"] = pairs or after[key]


def addressed(place, field):
    """{a step box's cell: the local ids of the people its script walks} (a scene's own people)."""
    templates = {n["local_id"]: tuple(n["at"]) for n in place.get("npcs", [])}
    grid = (len(place["tiles"][0]), len(place["tiles"]))
    out = {}
    for c in place.get("coords", []):
        if c.get("script") in field["labels"]:
            walks = {}
            _explore(field, field["labels"][c["script"]], tuple(c["at"]), None, templates, grid, walks, set(), set())
            out[tuple(c["at"])] = {who for who, _ in walks if who in templates}
    return out


def read(place, field):
    """Every walk list the place's scripts play: from its triggers, from beside each person and sign, then the scripts only the map starts (from its ways in)."""
    labels = field["labels"]
    templates = {n["local_id"]: tuple(n["at"]) for n in place.get("npcs", [])}
    walked = {(i % len(place["tiles"][0]), i // len(place["tiles"][0])) for i, c in enumerate(place["cells"]) if not (c >> 10) & 3}

    def beside(cell):
        return [n for n in ((cell[0] + dx, cell[1] + dz) for dx, dz in anchors.STEPS) if n in walked]

    walks, named, seen = {}, Named(), set()
    grid = (len(place["tiles"][0]), len(place["tiles"]))
    entries = [(c.get("script"), [tuple(c["at"])], None) for c in place.get("coords", [])]
    entries += [(n.get("script"), beside(n["at"]), n["local_id"]) for n in place.get("npcs", [])]
    entries += [(s.get("script"), beside(s["at"]), None) for s in place.get("signs", [])]
    own = str(place.get("source")) + "_"
    ways = [tuple(w["at"]) for w in place.get("warps", [])]

    def sweep(templates, walks, seen):
        for script, players, talked in entries:
            if script in labels:
                for player in players:
                    _explore(field, labels[script], player, talked, templates, grid, walks, named, seen)
        for label, offset in sorted(labels.items(), key=lambda item: item[1]):
            rest = label[len(own):] if label.startswith(own) else ""
            first = rest.split("_")[0]
            if (first == "EventScript" or ("Scene" in first and "_" not in rest)) and offset not in seen:
                for way in ways + [FERRY[place["id"]]] if place.get("id") in FERRY else ways:
                    _explore(field, offset, way, None, templates, grid, walks, named, seen)

    sweep(templates, walks, seen)

    def startless():
        return [key for key, walk in walks.items() if walk["steps"] and not walk["ends"]]

    def fill(found):
        for key in startless():
            walks[key]["ends"] |= found.get(key, {"ends": set()})["ends"]

    # What else sets a start, tried only for a walk the templates give none: the map's transition script puts people elsewhere,
    if startless() and own + "OnTransition" in labels:
        left = []
        _explore(field, labels[own + "OnTransition"], (0, 0), None, templates, grid, {}, set(), set(), left)
        for moved in {tuple(sorted(at.items())) for at in left}:
            found = {}
            sweep(templates | {k: v for k, v in moved if k != PLAYER}, found, set())
            fill(found)
    # one it puts elsewhere starts there too (BILL a cell lower for the scene he walks out in; the boat past the edge),
    if own + "OnTransition" in labels:
        left = []
        _explore(field, labels[own + "OnTransition"], (0, 0), None, templates, grid, {}, set(), set(), left)
        for moved in {tuple(sorted(at.items())) for at in left}:
            out_there = {k: v for k, v in moved if k != PLAYER and v != templates.get(k)}
            if out_there:
                found = {}
                sweep(templates | out_there, found, set())
                for key, walk in walks.items():
                    more = found.get(key, {"ends": set()})
                    new = {(s, e) for s, e in more["ends"] if out_there.get(key[0]) == s} - walk["ends"]
                    walk["ends"] |= new
                    if new:
                        walk.setdefault("also", set()).update(new)      # they say no side of the player: the template's do
                    walk.setdefault("faces", set()).update(f for f in more.get("faces", ()) if out_there.get(key[0]) == f[0])
                    if more.get("turns"):
                        walk["turns"] = True
    # and a trainer who saw the player from afar walked up to him before his script spoke.
    for n in place.get("npcs", []):
        way, sight = FACING.get(n.get("movement")), int(n.get("trainer_sight") or 0)
        if not (startless() and way and n.get("script") in labels):
            continue
        for far in range(2, sight + 1):
            found = {}
            at = lambda k: (n["at"][0] + way[0] * k, n["at"][1] + way[1] * k)
            _explore(field, labels[n["script"]], at(far), n["local_id"], templates | {n["local_id"]: at(far - 1)}, grid, found, named, set())
            for key in (key for key in walks if key in found):
                if walks[key].get("approach") or not walks[key]["ends"]:
                    walks[key]["ends"] |= found[key]["ends"]
                    walks[key]["approach"] = True
    _came(field, [(c.get("script"), tuple(c["at"])) for c in place.get("coords", []) if c.get("script") in labels], templates, grid, walks, named)
    by_offset = {offset: label for label, offset in labels.items()}
    out = [{"actor": who, "movement": movement, "label": by_offset.get(movement, ""), "kind": w["kind"], "steps": w["steps"], "ends": sorted(w["ends"]), **{k: w[k] for k in ("by", "also", "faces", "turns", "toward") if w.get(k)}, **({"after": sorted(w["after"])} if w.get("after") else {})} for (who, movement), w in sorted(walks.items())]
    tiles = {}  # every script of the map, the ones only loading it plays too
    for label, offset in sorted(labels.items(), key=lambda item: item[1]):
        first = label[len(own):].split("_")[0] if label.startswith(own) else ""
        if first in ("EventScript", "OnLoad", "OnTransition", "OnResume") or ("Scene" in first and label[len(own):] == first):  # scripts, not movements or texts
            _explore(field, offset, (0, 0), None, templates, grid, {}, named, set(), tiles=tiles)
    return Found(out, sorted(named), tiles, named.seats)


RANK = {"warp": 0, "sign": 1, "trigger": 2}


def _laid(cell, place_events, plan, walked, limit=NEAR):
    """The zone's cell for a FireRed cell: as far from the nearest anchor's cell as FireRed's cell is from the anchor (a door before a person)."""
    # no hidden item is an anchor: its spot may stand for another place than its own (anchors.anchor)
    near = min((e for e in place_events if e["id"] in plan.cells and not e["id"].startswith("hidden:")),
               key=lambda e: (abs(e["at"][0] - cell[0]) + abs(e["at"][1] - cell[1]), RANK.get(e["kind"], 3), e["id"]), default=None)
    if near is None or abs(near["at"][0] - cell[0]) + abs(near["at"][1] - cell[1]) > limit:
        return None
    by = (cell[0] - near["at"][0], cell[1] - near["at"][1])
    want = (plan.cells[near["id"]][0] + by[0], plan.cells[near["id"]][1] + by[1])
    return want if by == (0, 0) or want in walked else anchors._free(walked, set(), want)


def _after(start, moved):
    x, z = start
    for way in moved:
        x, z = x + STEPS[way][0], z + STEPS[way][1]
    return (x, z)


def _aside(a, way, start, walks, ground):
    """A step out of the way of one who comes off the player's own cell, where the made floor has no cell for it: the nearest free cell
    off the comer's way, FireRed's side first. None: nobody comes past him, or no such cell."""
    for comer in walks:
        if comer["actor"] in (PLAYER, CAMERA) or not comer["steps"] or not any(tuple(s) == tuple(start) for s, _ in comer["ends"]):
            continue
        ahead, side = STEPS[comer["steps"][0]], STEPS[way]
        if ahead[0] * side[0] + ahead[1] * side[1]:  # a step along his way is none out of it
            continue
        for k in range(NEAR):
            for d in (1, -1):
                cell = (a[0] + k * ahead[0] + d * side[0], a[1] + k * ahead[1] + d * side[1])
                if cell in ground:
                    return cell
    return None


def _floor_side(side, lines, came, walked):
    """FireRed's side of the player, or, where the made room has no floor there beside any cell of the line (Silph 11F is drawn the other way
    round), the side nearest to where the one who comes stands. None: no side holds every cell."""
    holds = lambda d: all((x + d[0], z + d[1]) in walked for x, z in lines)
    if not lines or any((x + side[0], z + side[1]) in walked for x, z in lines):      # (a line's cells may run different scripts: one that holds is enough)
        return side
    sides = [d for d in STEPS.values() if holds(d)]
    if not sides or not came:
        return None
    return list(min(sides, key=lambda d: (abs(lines[0][0] + d[0] - came[0]) + abs(lines[0][1] + d[1] - came[1]), d)))


CAMERA = 127  # the actor that is the screen itself: it pans from where it is, no start to lay


def _crosses(start, steps, cells):
    for way in steps:
        start = _after(start, [way])
        if start in cells:
            return True
    return False


def _walks(start, steps, walked):
    for way in steps:
        start = _after(start, [way])
        if start not in walked:
            return False
    return True


THIN_ICE = {0x26, 0x27}  # MB_THIN_ICE, MB_CRACKED_ICE: the step callback cracks these cells, no script names them


def cracking(place):
    width = len(place["tiles"][0])
    return {(i % width, i // width) for i, b in enumerate(place.get("behaviors", ())) if b in THIN_ICE}


def together(named):
    """`named` rows [FireRed x, z, zone x, z]: cells that touch in FireRed (a barrier and the shade under it) move as one, by the offset
    most of them were laid by."""
    at = {(n[0], n[1]): (n[2] - n[0], n[3] - n[1]) for n in named}
    left, out = set(at), {}
    while left:
        group = [left.pop()]
        for x, z in group:
            for c in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if c in left:
                    left.remove(c)
                    group.append(c)
        ranked = collections.Counter(at[c] for c in group).most_common(2)
        if len(ranked) == 1 or ranked[0][1] > ranked[1][1]:
            out.update({c: ranked[0][0] for c in group})
    return [[x, z, x + out[(x, z)][0], z + out[(x, z)][1]] if (x, z) in out else [x, z, zx, zz] for x, z, zx, zz in named]


def ground_ends(world):
    """A scripted walk's made end is a walked cell, asked once more after the last pass that shuts one (walks are laid ahead of the walls,
    stands and furniture). A door's or pad's cell is stepped onto; one who ends where he starts stays. -> [report line]."""
    said = []
    for name in sorted(os.listdir(os.path.join(world, "layers"))):
        if not name.endswith(".json"):
            continue
        path = os.path.join(world, "layers", name)
        with open(path, encoding="utf-8") as f:
            data = json.load(f)
        count = len(said)
        for layer in [data] + data.get("also", []):
            zone_path = os.path.join(world, "zones", "%s.json" % layer.get("zone"))
            if not layer.get("walks") or not os.path.exists(zone_path):
                continue
            with open(zone_path, encoding="utf-8") as f:
                rows = json.load(f)["cells"]
            floor = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c in ".~"} | {tuple(c) for c in layer.get("open", [])}
            floor -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
            ways = {tuple(c) for k, c in layer.get("cells", {}).items() if k.startswith("warp:")}
            for walk in layer["walks"]:
                for end in walk.get("ends", []) if walk.get("kind") != "still" else []:
                    a, b = tuple(end["from"]), tuple(end["to"])
                    if a != b and 0 <= b[1] < len(rows) and 0 <= b[0] < len(rows[b[1]]) and b not in floor and b not in ways:
                        sides = [s for s in ((b[0], b[1] - 1), (b[0], b[1] + 1), (b[0] - 1, b[1]), (b[0] + 1, b[1])) if s in floor]
                        # the side the game stops him on: nearest to where he comes from, of equals north, south, west, east
                        end["to"] = list(min(sides, key=lambda s: abs(s[0] - a[0]) + abs(s[1] - a[1])) if sides else anchors._free(floor, set(), b))
                        said.append("%s: %s ends on %s, the nearest walked cell to %s" % (layer.get("firered"), walk["label"], tuple(end["to"]), b))
        if len(said) > count:
            with open(path, "w", encoding="utf-8", newline="\n") as f:
                json.dump(data, f, separators=(",", ":"))
    return said


def lay(found, place, zone, plan, rows=()):
    """A row {"walk": the list's label, "actor", "start": FireRed's cell} gives a walk its one start; one with "to" (the zone's
    cell) says where it ends. A row {"named": FireRed's cell, "to": the zone's} says where a cell a script names lies."""
    events, walked, faults = anchors.events(place), zone["walked"], []
    fr_walked, fr_ledges = zone_form.fr_grid(place)
    currents = {c for c, m in fr_ledges.movers.items() if m[1] == "current"}
    def past(c):  # a start a script sets past the map's edge (the boat)
        return "tiles" in place and not (0 <= c[0] < len(place["tiles"][0]) and 0 <= c[1] < len(place["tiles"]))

    # One a script sets beside the player and turns to him is laid from the player's cell, not from whatever lies as near him.
    wants = {}
    for cell, player in {f for w in found.walks for f in w.get("faces", ()) if f[0] in found.seats}:
        him = _laid(player, events, plan, walked)
        wants.setdefault(cell, set()).add(him and (him[0] + cell[0] - player[0], him[1] + cell[1] - player[1]))
    # Where the lines that turn him want two cells (Viridian's tutorial, triggers on both sides of the man), he stays where he lies.
    faced = {cell: want for cell, (want, *more) in wants.items() if not more and want in walked}
    boats = {n["local_id"] for n in place.get("npcs", []) if str(n.get("graphics", "")).endswith(("SEAGALLOP", "SS_ANNE"))}
    by_row = {tuple(r["named"]): tuple(r["to"]) for r in rows if "named" in r}  # where a row says a cell a script names lies: a walk from it starts there too
    reached = {}  # (actor, movement, FireRed's start) -> the made cell that walk ends on: where its script's next walk of him starts
    out = {}
    waiting, order = list(range(len(found.walks))), []
    while waiting:  # a walk after the ones it follows
        ahead = {(found.walks[i]["actor"], found.walks[i].get("movement")) for i in waiting}
        ready = [i for i in waiting if not any((found.walks[i]["actor"], m) in ahead - {(found.walks[i]["actor"], found.walks[i].get("movement"))} for _, m, _ in found.walks[i].get("after", ()))]
        order += ready or waiting[:1]
        waiting = [i for i in waiting if i not in order]
    for index in order:
        walk = found.walks[index]
        ends, label = [], "walk %s (%d)" % (walk["label"], walk["actor"])
        pairs = [(tuple(r["start"]), _after(r["start"], walk["steps"])) for r in rows if r.get("walk") == walk["label"] and r.get("actor") == walk["actor"] and "start" in r] or walk["ends"]
        said = next((tuple(r["to"]) for r in rows if r.get("walk") == walk["label"] and r.get("actor") == walk["actor"] and "to" in r), None)
        if pairs is walk["ends"]:  # the script walks through no wall: a start its steps cannot be walked from is not one it plays from
            pairs = [(s, e) for s, e in pairs if past(s) or _walks(s, walk["steps"], fr_walked)] or pairs
        if walk["steps"] and not pairs and walk["actor"] != CAMERA:
            faults.append(label + " has no start: a hand row")
        ground = walked
        if any(_crosses(s, walk["steps"], currents) for s, _ in pairs):  # a ride on a current: over the water
            ground = walked | zone.get("water", set())
        who = walk["actor"]
        after = [(tuple(s), (who, m, tuple(p))) for s, m, p in walk.get("after", ()) if who != CAMERA]
        stands = {start: reached[k] for start, k in after if k in reached}  # FireRed's start -> the made cell the earlier walk left him on
        # One step on from there into something solid, in FireRed as on the made floor (Clefairy into BILL's machine): no made end, the
        # game plays the step from where the person is
        plays = said is None and len(walk["steps"]) == 1 and any(e not in fr_walked and (a[0] + e[0] - s[0], a[1] + e[1] - s[1]) not in ground
                                                                 for s, a in stands.items() for e in [_after(s, walk["steps"])])
        for start, end in pairs:
            stood = stands.get(tuple(start))
            off = past(start)
            a = stood or by_row.get(tuple(start)) or faced.get(tuple(start)) or _laid(start, events, plan, walked, 1 << 20 if off else NEAR)
            stays = tuple(end) == tuple(start)  # up and down again (the Day Care man): he stays on his cell, shut or not
            if stays and a is not None:
                b = a
            elif (off or walk["kind"] == "short") and a is not None:  # the steps themselves: from where he is laid, not from another anchor
                b = (a[0] + end[0] - start[0], a[1] + end[1] - start[1])
            else:
                b = _laid(end, events, plan, walked)
            if b is None and a is not None and walk["kind"] == "straight":  # he walks off: the steps, from where he is laid
                b = (a[0] + end[0] - start[0], a[1] + end[1] - start[1])
            # FireRed walks him into a door: the made door, wherever the steps from his start would lead (the Safari gate).
            door = plan.cells.get("warp:%d,%d" % tuple(end)) if who == PLAYER else None
            b = said or door or b
            if who == PLAYER and not said and len(walk["steps"]) == 1 and a is not None and b is not None and b not in ground:
                b = _aside(a, walk["steps"][0], start, found.walks, ground) or b
            water = zone.get("water", set())
            over = not said and a is not None and a in water and _walks(a, walk["steps"], water)
            if over:  # on the water from first step to last: the steps themselves, no cell ashore (Seafoam's upward current)
                b = (a[0] + end[0] - start[0], a[1] + end[1] - start[1])
            if b is not None and b not in ground and not stays and not over:
                b = anchors._free(ground, set(), b)  # a walk ends where one can stand (an anchor may be a thing on a table)
            if a is None or b is None:
                faults.append(label + " ends near no anchor: a hand row")
                continue
            if who not in boats and anchors._met(anchors.distances(ground | water if over else ground, a, zone.get("ledges")), b) >= anchors.FAR:
                faults.append("%s: %s cannot be reached from %s" % (label, b, a))
            reached[who, walk.get("movement"), tuple(start)] = b
            if {"from": list(a), "to": list(b)} not in ends:
                ends.append({"from": list(a), "to": list(b)})
        laid = dict(walk, ends=[] if plays or who in boats else ends)      # a boat sails: no floor under its steps, played as written
        lines_of = {}  # the trigger cells by what they run on: one line's
        for c in place.get("coords", []):
            lines_of.setdefault((c.get("var"), c.get("var_value")), []).append(tuple(c["at"]))
        shared = sum(w.get("movement", w["label"]) == walk.get("movement", walk["label"]) for w in found.walks) > 1  # one list, several people: not one coming to him
        # Every end against every cell of a line; where no side comes of that, each end against the cells its own script ran for (the
        # middle one of three is beside its two neighbours too). An end from where the entering script stands him says no side.
        by, also = walk.get("by", {}), walk.get("also", ())
        all_cells = lambda line: [(p[1], line) for p in pairs if p not in also]
        own_cells = lambda line: [(p[1], ts) for p in pairs if p not in also for ts in [[t for t in line if t in by[p]] if p in by else line] if ts]
        for ran in (all_cells, own_cells):
            of = lambda line: {(e[0] - t[0], e[1] - t[1]) for e, ts in ran(line) for t in ts if abs(e[0] - t[0]) + abs(e[1] - t[1]) == 1}
            for triggers in sorted(lines_of.values(), key=len, reverse=True):  # a line before a lone trigger beside it
                sides = of(triggers)
                # A line as long with him on two sides of it may be the one that plays this walk (Three Island's two rows of five): no side then.
                if any(len(of(other)) > 1 for other in lines_of.values() if len(other) >= len(triggers)):
                    break
                if walk["actor"] != PLAYER and not shared and walk["steps"] and pairs and len(sides) == 1 and all(any(abs(e[0] - t[0]) + abs(e[1] - t[1]) == 1 for t in ts) for e, ts in ran(triggers)):
                    laid["beside"] = _floor_side(list(sides.pop()), [c for c in (_laid(t, events, plan, walked) for t in triggers) if c], _laid(pairs[0][0], events, plan, walked), walked)  # he comes to the player: his end from the player's cel
                    if not laid["beside"]:
                        del laid["beside"]
                    break
            if "beside" in laid:
                break
        # One who comes to RED where no line says it (the rival to him before a ball, by a person or a sign): on FireRed's side of him,
        # where each walk ends beside the cell its script ran for and all on the same side.
        if "beside" not in laid and walk["actor"] != PLAYER and not shared and walk["steps"] and pairs:
            on_line = {t for line in lines_of.values() for t in line}
            doors = {tuple(w["at"]) for w in place.get("warps", [])}      # a scene run on the way in says nothing of where RED stands
            near = lambda a, t: abs(a[0] - t[0]) + abs(a[1] - t[1]) == 1
            met = [(p, [t for t in by.get(p, ()) if t not in doors and near(p[1], t)]) for p in pairs if p not in also]
            # One who starts beside RED does not come to her: BILL, talked to, walks round her to his teleporter.
            came = not any(near(p[0], t) for p, ts in met for t in ts)
            sides = {(p[1][0] - t[0], p[1][1] - t[1]) for p, ts in met for t in ts}
            if came and met and len(sides) == 1 and all(ts and not on_line & set(by[p]) for p, ts in met):
                stood = [c for c in (_laid(t, events, plan, walked) for _, ts in met for t in ts) if c]
                side = _floor_side(list(sides.pop()), stood, _laid(pairs[0][0], events, plan, walked), walked)
                if side:
                    laid["beside"] = side
        # The script itself turns RED to him before he walks (Cinnabar's quiz, begun at a sign): he ends on the side she looks, where each
        # walk ends on that side of a cell the script ran for and he did not start beside it.
        turned = walk.get("toward", {})
        looks = {d for p in pairs if p not in also for d in turned.get(p, ())}
        if walk["actor"] != PLAYER and not shared and walk["steps"] and pairs and len(looks) == 1:
            side = STEPS[next(iter(looks))]
            stand = [(p, (p[1][0] - side[0], p[1][1] - side[1])) for p in pairs if p not in also]
            if stand and all(t in by.get(p, ()) and abs(p[0][0] - t[0]) + abs(p[0][1] - t[1]) != 1 for p, t in stand):
                cells = [c for c in (_laid(t, events, plan, walked) for _, t in stand) if c]
                got = _floor_side(list(side), cells, _laid(pairs[0][0], events, plan, walked), walked)
                if got:
                    laid["beside"] = got
        for k in ("after", "by", "also", "faces", "turns", "toward"):
            laid.pop(k, None)
        out[index] = laid
    # He cannot then be laid beside both: the walk says so, and the game closes the one cell left between them.
    for index, walk in enumerate(found.walks):
        if walk.get("turns") and any(len(wants.get(cell, ())) > 1 for cell, _ in walk.get("faces", ())):
            out[index]["turned_beside"] = True
    named = together([[c[0], c[1], *z] for c in sorted(set(found.named) | cracking(place)) for z in [by_row.get(c) or faced.get(c) or _laid(c, events, plan, walked, 1 << 20)] if z is not None])
    return Laid([out[i] for i in sorted(out)], named, sorted(set(faults)))


def restand(laid, theirs, cells, templates, walked, doors=()):
    """A list the script plays from where FireRed's object stands starts on the cell the walker holds here, whatever pass moved him
    after the walks were laid (`theirs`: the scripts' walks, FireRed's cells). One whose object stands on a way in (`doors`) comes out
    of it, and keeps his rows. Changes `laid`."""
    for walk in laid:
        who, own = walk["actor"], templates.get(walk["actor"])
        cell = cells.get("npc:%d" % who)
        if who in (PLAYER, CAMERA) or own in doors or cell is None or len(walk.get("ends", ())) != 1:
            continue
        pairs = [p for w in theirs if w["actor"] == who and w.get("movement") == walk.get("movement") for p in w["ends"]]
        end = walk["ends"][0]
        if {tuple(s) for s, _ in pairs} != {own} or end["from"] == list(cell):
            continue
        to = end["to"]
        step = [b - a for a, b in zip(*pairs[0])] if len(set(pairs)) == 1 else None
        near = step and (cell[0] + step[0], cell[1] + step[1])
        if step and (walk.get("kind") == "short" or step == [0, 0]) and (step == [0, 0] or near in walked):
            to = list(near)
        walk["ends"] = [{"from": list(cell), "to": to}]
