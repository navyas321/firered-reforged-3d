"""Door panels: the doors Let's Go draws in a doorway (find-building-doors-black-holes).

An area model holds the doorway FRAME only; the panel (a house's door, the Center's glass doors, a Mart's or a Gym's) is a separate model
in field\\buildmodel.gfpak that Let's Go places from field\\placement.gfpak. In that file each zone's field 4 is a list of warps; a warp's
table `wt` (its field 0) names the door model (wt field 10, a path under bin/field/model/buildmodel/) and its transform table (wt field 0:
x = f0, y = f1, z = f2, rotation f3 to f5, scale f6 to f8), in the area model's own units (the model read with root (0, 0, 1)).
A door model is drawn with its origin at that point: a single door's origin is its right-hand hinge (its middle stands `centre_x` from it),
a pair of leaves (the Center, the Gym, the Mart) is centred on it, and z is the doorway's front face.

A door belongs to the doorway whose box holds it (its frames: one doorway may be drawn as several), one doorway to one instance; what is left over
on either side is returned, never guessed at (the import lists it, and the test on the game's own data for Pallet Town and Viridian City requires none).
"""
import math
import os
import re
import struct

import gfbanm
import gfpak
from cave_arrival import _tab, _ref, _vec, _u32, _q

MODEL_DIR = 'bin/field/model/buildmodel/'
MOTION_DIR = os.path.join('bin', 'field', 'model', 'anm')   # a door model's motion: <door model>.gfbanm beside the other motion files
ZONE_NAMES = os.path.join('bin', 'field', 'param', 'placement', 'table', 'ZoneNameHashTable.tbl')


_FILES = {}   # buildmodel.gfpak read once per Let's Go folder


class DoorPanelError(Exception):
    """A door panel step cannot be done from the player's files (a picture, a model, the placement file, the world data): the import says so in one
    line and makes that map with no door panels (import_letsgo_field.door_step). Never a stop of the map or of the field stage."""


class DoorPanelBug(DoorPanelError):
    """A door panel fault that only a wrong importer makes (never the player's files): it still stops the import, as any fault of the program
    does. Raised where the importer's own wiring is broken (a door given two panels at one place, a door that is not one of its own model's
    frames, an entry on a building placed for another with no placement)."""


def zone_names(romfs):
    """The zone name of each hash the placement file keys its zones by (ZoneNameHashTable.tbl: u64 hash, u16 length, name + NUL)."""
    nb = open(os.path.join(romfs, ZONE_NAMES), 'rb').read()
    names, o = {}, 8
    while o + 10 <= len(nb):
        h, n = struct.unpack_from('<QH', nb, o)
        names[h] = nb[o + 10:o + 10 + n - 1].decode('latin-1')
        o += 10 + n
    return names


def instances(romfs):
    """{zone name: [dict(model, x, y, z, rot, scale)]}: every door the placement file sets in each zone."""
    names = zone_names(romfs)
    out = {}
    for _, b in gfpak.read(os.path.join(romfs, 'bin', 'archive', 'field', 'placement.gfpak')):
        for zone, found in instances_of(b, names).items():
            out.setdefault(zone, []).extend(found)
    return out


def instances_of(b, names):
    """The door instances of one placement file `b`: the warps (a zone's field 4) whose table names a door model (its field 10; a warp to a
    cave or a gate names no model of a door and is not one). A file with no zone list (the area_test collision table) holds none."""
    out = {}
    root = _tab(b, _u32(b, 0))
    if 0 not in root:
        return out
    for z in _vec(b, root[0]):
        zt = _tab(b, z)
        hash_ = _q(b, _tab(b, _ref(b, zt[0])), 1) if 0 in zt else None
        if hash_ is None:
            if 4 in zt:
                raise DoorPanelError('a placement zone with warps has no name hash')
            continue   # a zone with neither a name hash nor warps: nothing to place
        if hash_ not in names:
            raise DoorPanelError('a placement zone with the name hash %s is in no ZoneNameHashTable.tbl row' % hash_)
        name = names[hash_]
        out.setdefault(name, [])
        if 4 not in zt:
            continue
        for w in _vec(b, zt[4]):
            warp = _tab(b, w)
            if 0 not in warp:
                raise DoorPanelError('a warp in zone %s has no table' % name)
            wt = _tab(b, _ref(b, warp[0]))
            if 10 not in wt:
                continue
            v = _ref(b, wt[10])
            path = b[v + 4:v + 4 + _u32(b, v)].decode()
            if not path.startswith(MODEL_DIR) or not re.fullmatch(r'[a-z0-9_]+_door\d\d\.gfbmdl', path[len(MODEL_DIR):]):
                continue
            if 0 not in wt:
                raise DoorPanelError('the door %s in zone %s has no transform' % (path, name))
            tr = _tab(b, _ref(b, wt[0]))
            if 0 not in tr or 2 not in tr or not {6, 7, 8} <= set(tr):
                raise DoorPanelError('the door %s in zone %s has no x, no z or no scale' % (path, name))
            f = lambda k: struct.unpack_from('<f', b, tr[k])[0] if k in tr else 0.0   # an absent number is 0 (a flatbuffer's default): y of a door on the zone's floor
            out.setdefault(name, []).append(dict(model=os.path.basename(path)[:-len('.gfbmdl')], x=f(0), y=f(1), z=f(2),
                                                 rot=(f(3), f(4), f(5)), scale=(f(6), f(7), f(8))))
    return out


def zone_models(romfs):
    """{area model name: the zone whose row names its collision file}: a zone's name table (the row's field 0) holds its collision file in field 3,
    `bin/field/model/<folder>/<area model>_zone.gfbcol` (town001_00 for zone town001, gogo_park_00 for zone gogo_park01). Collision files not
    named `<area model>_zone` (the area_test ones, a zone with no path) tie no model. An area model no zone row names (road012_2_00,
    road012_3_00 in the game's own files) has no zone, and so no door."""
    names = zone_names(romfs)
    out = {}
    for _, b in gfpak.read(os.path.join(romfs, 'bin', 'archive', 'field', 'placement.gfpak')):
        root = _tab(b, _u32(b, 0))
        if 0 not in root:
            continue
        for z in _vec(b, root[0]):
            zt = _tab(b, z)
            if 0 not in zt:
                continue
            t = _tab(b, _ref(b, zt[0]))
            if 3 not in t:
                continue
            v = _ref(b, t[3])
            m = re.fullmatch(r'bin/field/model/[a-z0-9_]+/([a-z0-9_]+)_zone\.gfbcol', b[v + 4:v + 4 + _u32(b, v)].decode())
            if m:
                if 1 not in t:
                    raise DoorPanelError('the placement zone of %s_zone.gfbcol has no name hash' % m.group(1))
                if _q(b, t, 1) not in names:
                    raise DoorPanelError('a placement zone with the name hash %s is in no ZoneNameHashTable.tbl row' % _q(b, t, 1))
                out[m.group(1)] = names[_q(b, t, 1)]
    return out


def zone_of(zones, model):
    """The placement zone of the area model `model` (`zones`: zone_models): the zone whose row names its collision file, else, for a model that
    is a part of another (`<stem>_<n>_00`), the zone of `<stem>_00` (BUG-b7ca2646): Let's Go draws Route 12 with three models at one root
    (road012_00, road012_2_00 and road012_3_00, letsgo_roots.json) and places the route as ONE zone, road012, whose row names road012_00's
    collision file alone; the parts are modelled in the zone's units (the fishing house's door, town008_door01 at (8704, 11170) in road012's
    zone, stands in road012_3_00's doorway). None when neither is named: such a model has no door."""
    if model in zones:
        return zones[model]
    part = re.fullmatch(r'([a-z0-9_]+?)_\d+_00', model)
    return zones.get(part.group(1) + '_00') if part else None


# The step out of a doorway (cells: x east, z south) for each side the doorway opens to (world_fit.door: 'down' = +z, south).
OUT_STEP = {'down': (0, 1), 'up': (0, -1), 'left': (-1, 0), 'right': (1, 0)}


# MB_WARP_DOOR (include/constants/metatile_behaviors.h:81): the one behaviour whose door FireRed animates (MetatileBehavior_IsWarpDoor_2,
# src/metatile_behavior.c 118-124). FieldAnimateDoorClose and FieldAnimateDoorOpen (src/field_door.c 491-503) return -1, no animation, on any
# other cell; SetUpWarpExitTask (src/field_fadetransition.c 248-251) runs Task_ExitDoor only on one. A cave door (MB_CAVE_DOOR, 0x60, metatile_behaviors.h:72:
# MetatileBehavior_IsNonAnimDoor) and an arrow warp are entrances with no door to open.
MB_WARP_DOOR = 0x69


def door_sound(fm, cell):
    """How the door at `cell` of the map `fm` is animated by FireRed's door table (the world data's `door_metatiles`, read from field_door.c
    sDoorGraphics by tools/import_world.py): 'sliding' (DOOR_SOUND_SLIDING) or 'normal' (DOOR_SOUND_NORMAL), by the metatile at the cell
    (GetDoorGraphics keys the table by the cell's metatile number alone), or None where FireRed animates no door: the cell's behaviour is not
    MB_WARP_DOOR (FieldAnimateDoorOpen asks that first: a cave door such as Cerulean's bike shop at (13, 28) has metatile 662, a number of the
    table, and no animation), or the table names its metatile in neither list. A map whose data has no table is named (DoorPanelError): that
    map is made with no door panels."""
    table = fm.get('door_metatiles')
    if table is None:
        raise DoorPanelError('the world data of %s has no door table (door_metatiles): make the game data again (tools/import_world.py)' % fm.get('id'))
    w = len(fm['tiles'][0])
    if fm['behaviors'][cell[1] * w + cell[0]] != MB_WARP_DOOR:
        return None
    metatile = fm['cells'][cell[1] * w + cell[0]] & 0x3ff
    kinds = [k for k in ('sliding', 'normal') if metatile in table[k]]
    if len(kinds) > 1:
        raise DoorPanelError('metatile %d is in both door lists of the world data' % metatile)
    return kinds[0] if kinds else None


def entry_door_sound(fm, cells):
    """The door of an entry that has `cells` (every warp cell of the entry: a gate's two cells side by side are one entry and one panel): returns
    (the sound, the cells FireRed animates, the cells it does not). FireRed keys the animation by the metatile of the cell walked through
    (`door_sound`: MB_WARP_DOOR and a metatile of the table), so a gate's cell that is no door (Route 22's (9, 5): the gate's other half)
    shows no animation and the one that is one does. The panel is posed once a frame, so the animated cells must agree on the sound: if a sliding and a normal door are in one entry the import stops, naming
    the cells. No animated cell: sound None."""
    if not cells:
        raise DoorPanelError('%s: an entry with no warp cell has a door panel' % fm.get('id'))
    sounds = [(tuple(c), door_sound(fm, c)) for c in cells]
    animated = [c for c, k in sounds if k is not None]
    kinds = {k for _, k in sounds if k is not None}
    if len(kinds) > 1:
        raise DoorPanelError('%s: the warp cells of one entry are a sliding and a normal door in the door table of FireRed: %s' % (fm.get('id'), [(list(c), k) for c, k in sounds]))
    return (kinds.pop() if kinds else None), animated, [c for c, k in sounds if k is None]


def model_file(files, name):
    """The data of the buildmodel entry called `name`: keyed by the hash of its path `bin/field/model/buildmodel/<name>.gfbmdl` (the form the
    placement file names it by; checked on the 35 door models of the game's own files: all 35 are found by this key and by no other)."""
    by_hash = dict(files)
    h = gfpak.fnv1a64(MODEL_DIR + name + '.gfbmdl')
    if h in by_hash:
        return by_hash[h]
    raise DoorPanelError('no buildmodel entry for the door model %s' % name)


def frame_raw(door, root):
    """A drawn doorway of the importer (centre and bbox in cells, from a model read with `root` = (tx, tz, s)) in the model's own units."""
    tx, tz, s = root
    x0, x1, z0, z1 = door['bbox']
    return dict(opening=door['opening'], centre=((door['centre'][0] - tx) / s, (door['centre'][1] - tz) / s),
                bbox=((x0 - tx) / s, (x1 - tx) / s, (z0 - tz) / s, (z1 - tz) / s))


def doorways(frames):
    """{the doorway's first frame: [its frames]}: the frames facing south, those whose boxes overlap or touch (one doorway drawn as several
    frames: the Pewter Museum's doorway_01_museum ends at z 466.002, where its surround nibi_m_entrance begins) in one doorway, through any
    chain of them. Frames facing another way are in none (a door model is set unturned: only a south-facing doorway is one it fits)."""
    down = [fi for fi, f in enumerate(frames) if f['opening'] == 'down']
    first = {fi: fi for fi in down}

    def of(fi):
        while first[fi] != fi:
            fi = first[fi]
        return fi
    for n, a in enumerate(down):
        for b in down[n + 1:]:
            p, q = frames[a]['bbox'], frames[b]['bbox']
            if p[0] <= q[1] and q[0] <= p[1] and p[2] <= q[3] and q[2] <= p[3]:
                ra, rb = of(a), of(b)
                first[max(ra, rb)] = min(ra, rb)
    out = {}
    for fi in down:
        out.setdefault(of(fi), []).append(fi)
    return out


def pair(frames, insts, centre_x, depth=None):
    """(pairs [(frame index, instance index)], frames with no instance, instances with no frame).
    A door belongs to the doorway whose frames hold it: its middle (origin x plus the model's `centre_x`) across a frame's box and its own
    depth meeting the box's depth (Let's Go sets a door in the frame's own opening). The depth is the door's origin z plus its model's z
    bounds (`depth`: {model: (low, high)}, model units, scaled as the door is), so a door whose face stands a few units in front of the box
    is held (BUG-b7ca2646: Cinnabar's Gym, the box ends at z 12780, the door's face at 12785 and its back at 12761); with no depth given a
    door is its origin z alone. A doorway drawn as several frames (`doorways`) holds a door in any of them, and a door it holds is the door
    of each of its frames. A pair is made only where a doorway holds exactly one door and the door lies in exactly one doorway; a doorway that
    holds two, a door that lies in two, a frame facing another way than south (a door model is set unturned: only a south-facing doorway is
    one it fits) and what holds nothing are returned as left over on both sides, never guessed at."""
    ways = doorways(frames)
    holds = {}
    for d, members in ways.items():
        for ii, i in enumerate(insts):
            lo, hi = sorted(i['z'] + k * i['scale'][2] for k in (depth or {}).get(i['model'], (0.0, 0.0)))
            mid = i['x'] + centre_x[i['model']] * i['scale'][0]
            if any(frames[fi]['bbox'][0] <= mid <= frames[fi]['bbox'][1] and lo <= frames[fi]['bbox'][3] and hi >= frames[fi]['bbox'][2] for fi in members):
                holds.setdefault(d, []).append(ii)
    taken = {}
    for d, found in holds.items():
        for ii in found:
            taken.setdefault(ii, []).append(d)
    pairs = sorted((fi, found[0]) for d, found in holds.items() if len(found) == 1 and len(taken[found[0]]) == 1 for fi in ways[d])
    used_f, used_i = {f for f, _ in pairs}, {i for _, i in pairs}
    return pairs, [i for i in range(len(frames)) if i not in used_f], [i for i in range(len(insts)) if i not in used_i]


def check_rotation(inst):
    """A door set turned is not placed (the kit's doors are laid unturned): stop, naming it. Its scale is the data's own and is applied."""
    if any(r != 0.0 for r in inst['rot']):
        raise DoorPanelError('door instance %s at (%.0f, %.0f) is turned %s: not placed' % (inst['model'], inst['x'], inst['z'], inst['rot']))


_NO_MOTION_SAID = set()   # the door models said once in this process to have no motion file
_NOT_EXPORTED = {}   # texdir: why export_textures did not export its pictures in this process (export_models then makes no door from them)


def export_textures(romfs, texdir):
    """The pictures of buildmodel.gfpak, exported once (before any map is made: maps are made in processes of their own) to `texdir`. When it
    fails (a broken picture, a file that cannot be read) the error is raised and kept: export_models of this process makes no door from
    `texdir` after that, so no map is given a door with a picture missing."""
    import bntx
    _NOT_EXPORTED.pop(texdir, None)
    try:
        for _, d in gfpak.read(os.path.join(romfs, 'bin', 'archive', 'field', 'buildmodel.gfpak')):
            if d[:4] == b'BNTX':
                bntx.export(d, texdir)
    except Exception as e:
        _NOT_EXPORTED[texdir] = '%s: %s' % (type(e).__name__, e) if str(e) else type(e).__name__
        raise


TOLERANCE = 1e-3      # how far a turn may be from a pure turn about y, and a scale from 1, before a door's motion is refused (the files' own are 1e-6)


def motion_file(romfs, name):
    """The bytes of the door model `name`'s motion file (`<name>.gfbanm` under bin/field/model/anm), or None when the player's files have none for it
    (the door then keeps the movement it had before: a swing of 90 degrees, or a slide of its width)."""
    path = os.path.join(romfs, MOTION_DIR, name + '.gfbanm')
    if not os.path.isfile(path):
        return None
    with open(path, 'rb') as f:
        return f.read()


def _at(keys, frame):
    """A track's value at `frame`: its keys [(frame, tuple)] read evenly between the two keys that hold the frame, the first key's before the first,
    the last key's after the last."""
    if frame <= keys[0][0]:
        return keys[0][1]
    for (f0, v0), (f1, v1) in zip(keys, keys[1:]):
        if frame <= f1:
            w = (frame - f0) / (f1 - f0)
            return tuple(a + (b - a) * w for a, b in zip(v0, v1))
    return keys[-1][1]


def _yaw(q, name):
    """The turn about y (radians) of the quaternion (x, y, z, w) `q`; a turn about another axis than y is refused by name."""
    x, y, z, w = q
    if abs(x) > TOLERANCE or abs(z) > TOLERANCE:
        raise DoorPanelError('the motion of %s turns about an axis other than y (%s): not read' % (name, [round(c, 4) for c in q]))
    return 2.0 * math.atan2(y, w)


def leaf_keys(anim, leaf, unit):
    """The keys of one leaf (`leaf`: kit.whole_model's dict for the bone: `name`, `joint`, `rot`) from the motion file `anim` (gfbanm.load): [[frame,
    turn, [dx, dy, dz]]], one at every frame either of the bone's tracks has a key (the file's own, as it is: nothing is made up between them). `turn`
    is the turn about y in radians, `dx dy dz` the shift of the joint, both from the leaf's pose at the file's first frame, which is where the model is
    laid; the shift is in the file's size of a model unit (`unit`: the glb's). A bone the file does not move has no keys (the leaf stands). A turn
    about another axis than y, a scale other than 1 and a joint that is itself turned about another axis than y are refused by name (DoorPanelError)."""
    if abs(leaf['rot'][0]) > TOLERANCE or abs(leaf['rot'][2]) > TOLERANCE:
        raise DoorPanelError('the joint %s of the door model is turned about an axis other than y: not read' % leaf['name'])
    bone = anim['bones'].get(leaf['name'])
    if bone is None:
        return []
    for _, sc in bone['scale'] or []:
        if any(abs(c - 1.0) > TOLERANCE for c in sc):
            raise DoorPanelError('the motion of %s scales it (%s): not read' % (leaf['name'], [round(c, 4) for c in sc]))
    rot = [(f, (_yaw(q, leaf['name']),)) for f, q in bone['rot'] or []]
    trans = [(f, tuple(v)) for f, v in bone['trans'] or []]
    frames = sorted({f for f, _ in rot} | {f for f, _ in trans})
    if not frames:
        return []
    if rot:   # a turn is one number: the yaw of the quaternion at each key, continued past a half turn so two keys never go the long way round
        for k in range(1, len(rot)):
            while rot[k][1][0] - rot[k - 1][1][0] > math.pi:
                rot[k] = (rot[k][0], (rot[k][1][0] - 2 * math.pi,))
            while rot[k][1][0] - rot[k - 1][1][0] < -math.pi:
                rot[k] = (rot[k][0], (rot[k][1][0] + 2 * math.pi,))
    turn0 = _at(rot, frames[0])[0] if rot else 0.0
    at0 = _at(trans, frames[0]) if trans else (0.0, 0.0, 0.0)
    out = []
    for f in frames:
        turn = (_at(rot, f)[0] - turn0) if rot else 0.0
        shift = [(a - b) * unit for a, b in zip(_at(trans, f), at0)] if trans else [0.0, 0.0, 0.0]
        out.append([f, round(turn, 6), [round(c, 6) for c in shift]])
    return out


def motion(anim, leaves, unit):
    """The motion a door model of the player's files has, for the `leaves` kit.whole_model made of it: [{node: 'leaf<n>', joint: the bone's name,
    place: its joint's place in the glb's units, keys: leaf_keys}] and the last frame of the file (`length`: the frame count less one, or the last key
    when a key is past it) that an amount of 1 is."""
    out, last = [], max(0, anim['frames'] - 1)
    for k, leaf in enumerate(leaves):
        keys = leaf_keys(anim, leaf, unit)
        last = max([last] + [key[0] for key in keys])
        out.append(dict(node='leaf%d' % k, joint=leaf['name'], place=[round(c * unit, 6) for c in leaf['joint']], keys=keys))
    return out, last


def export_models(romfs, texdir, out, names, prefix='', log=print):
    """Each door model in `names` as <out>/<prefix>door_<name>.glb (its own origin kept, 0.01 scale: import_letsgo_kit.whole_model).
    {name: dict(file, centre_x (model units), size, bounds (the box from the origin, [low, high] of x, y, z in model units), unit (the file's size of a model unit),
    leaves (None, or the door's motion: `motion`), length (the motion's last frame))}.
    A door model that has a motion file in the player's files (`motion_file`) is written as one node per leaf, `leaf<n>`, each at its joint, and `leaves`
    says how each moves (the file's own keys); one with none is written whole, as it was, and said once in `log`. A motion file that cannot be read, or
    a model that does not split by its bones, is a DoorPanelError: no door panels for that map (door_step)."""
    import import_letsgo_kit as kit
    if texdir in _NOT_EXPORTED:
        raise DoorPanelError('the door pictures were not exported to %s (%s)' % (texdir, _NOT_EXPORTED[texdir]))
    if romfs not in _FILES:
        _FILES[romfs] = gfpak.read(os.path.join(romfs, 'bin', 'archive', 'field', 'buildmodel.gfpak'))
    files = _FILES[romfs]
    if not os.path.isdir(texdir):
        raise DoorPanelError('the door pictures are not exported to %s' % texdir)
    made = {}
    for name in sorted(names):
        dst = os.path.join(out, '%sdoor_%s.glb' % (prefix, name))
        raw = motion_file(romfs, name)
        anim = None
        if raw is not None:
            try:
                anim = gfbanm.load(raw)
            except Exception as e:
                raise DoorPanelError('the motion file of the door model %s cannot be read: %s: %s' % (name, type(e).__name__, e))
            if anim['frames'] <= 0 or not anim['bones']:
                raise DoorPanelError('the motion file of the door model %s holds no motion' % name)
        elif name not in _NO_MOTION_SAID:
            _NO_MOTION_SAID.add(name)
            log('door panels: the door model %s has no motion file in the game files: its door keeps the movement of one piece' % name)
        try:
            info = kit.whole_model(model_file(files, name), texdir, dst, keep_origin=True, split=anim is not None)
        except ValueError as e:
            raise DoorPanelError('the door model %s: %s' % (name, e))
        leaves, length = (None, 0) if anim is None else motion(anim, info['leaves'], info['unit'])
        made[name] = dict(file=dst, centre_x=info['centre_x'], size=info['size'], bounds=info['bounds'], unit=info['unit'], leaves=leaves, length=length)
    return made
