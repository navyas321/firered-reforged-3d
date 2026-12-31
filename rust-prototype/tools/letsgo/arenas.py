"""Let's Go's own answer to "where is this fought": each kind of ground names its arena (bin/field/param/ground_attribute), and the arenas are
listed by code in bin/battle/data_table/beluga_background.prmb. Both are read from the player's own files. The battle importer makes every arena
the ground names; the world stage writes each zone's arenas into its file (world/FORM.md)."""
import json
import os
import struct

from world import flat

GROUND = ('bin', 'field', 'param', 'ground_attribute', 'ground_attribute_data.bin')
BACKGROUND = ('bin', 'battle', 'data_table', 'beluga_background.prmb')
# The ground of an added place, which Let's Go has no floor of: by what FireRed's place is (its name first, then its kind).
NAMED = (('rocket', 'rocket'), ('ruin', 'ruins'), ('chamber', 'ruins'), ('icefall', 'ice'), ('trainer_tower', 'colosseum'))
KINDS = {'cave': 'cave', 'room': 'woodenfloor', 'gate': 'floortile', 'wood': 'woods', 'route': 'grass', 'town': 'grass'}


def arena_names(b):
    """{code: arena} of the background table: a tree of nodes (field 1: children, field 2: a value) over a list of typed values."""
    root = flat.table(b, flat.u32(b, 0))
    nodes, values = flat.vector(b, root[0]), flat.vector(b, root[1])

    def kids(i):
        t = flat.table(b, nodes[i])
        if 1 not in t:
            return []
        r = flat.ref(b, t[1])
        return [flat.u32(b, r + 4 + 4 * k) for k in range(flat.u32(b, r))]

    def held(i):
        """(where the value of leaf node i lies), or None."""
        t = flat.table(b, nodes[i])
        if 2 not in t:
            return None
        value = flat.table(b, values[flat.u32(b, t[2])])
        return flat.table(b, flat.ref(b, value[1])).get(0)

    out = {}
    for top in kids(0):
        for row in kids(top):
            row = kids(row)
            code, pack = (held(row[0]), held(row[2])) if len(row) > 2 else (None, None)
            if code is None or pack is None:
                continue
            at = flat.ref(b, pack)
            if at + 4 > len(b):
                continue
            name = b[at + 4:at + 4 + flat.u32(b, at)].decode('latin-1')
            if name.endswith('.gfpak'):
                out[flat.u32(b, code)] = name.rsplit('/', 1)[-1][:-len('.gfpak')]
    return out


def ground_table(b, names):
    """{ground kind (a collision name without col_): arena}. A name listed twice keeps its first row."""
    out = {}
    for row in flat.vector(b, flat.table(b, flat.u32(b, 0))[0]):
        held = flat.table(b, flat.ref(b, flat.table(b, row)[0]))
        if 3 not in held or 4 not in held:
            continue
        at = flat.ref(b, held[3])
        kind = b[at + 4:at + 4 + flat.u32(b, at)].decode('latin-1')
        arena = names.get(flat.u32(b, held[4]))
        if kind.startswith('col_') and arena:
            if out.setdefault(kind[len('col_'):], arena) != arena and kind == 'col_pool':
                out.setdefault('poolice', arena)      # two rows are named col_pool: the second arena is the ice pool's
    return out


def read(romfs):
    """The ground table of the player's files; {} where they are not there."""
    paths = [os.path.join(romfs, *p) for p in (GROUND, BACKGROUND)]
    if not all(os.path.isfile(p) for p in paths):
        return {}
    ground, background = (open(p, 'rb').read() for p in paths)
    return ground_table(ground, arena_names(background))


def fought_as(kind):
    """The ground of Let's Go's attribute table whose battle arena a floor kind of ours takes: our grey stone is fought on as rock."""
    of = kind.removesuffix('_safe')
    return {'greystone': 'rock'}.get(of, of)


def name_zones(world, table):
    """Writes into every zone file `arenas` ({a floor kind of its floor_kinds, or "~" for its water: arena}) and `arena` (the arena of the
    ground most of it is walked on, else of its kind of place)."""
    zones = os.path.join(world, 'zones')
    for file in sorted(os.listdir(zones)) if os.path.isdir(zones) else []:
        path = os.path.join(zones, file)
        with open(path, encoding='utf-8') as f:
            zone = json.load(f)
        name, kind = os.path.splitext(file)[0], zone.get('kind')
        ground = KINDS.get(kind, 'grass')
        if not zone.get('source'):
            # a cave stays a cave: a ruin's hall is a house's (BUG-5e1a7bb0)
            ground = next((g for word, g in NAMED if word in name and not (kind == 'cave' and g == 'ruins')), ground)
        if zone.get('sky') and ground == 'cave':      # HO-OH's summit: open ground under the sky, never a cave's dark ring
            ground = 'ground' if 'ground' in table else 'grass'      # col_ground names the rock arena (btl_N_mountain); no kind is named 'mountain'
        fallback = table.get(ground)
        kinds = zone.get('floor_kinds', {})
        if zone.get('source'):
            # a "_safe" floor (no wild Pokemon on it) is fought on as its own kind is: the table names no _safe ground
            found = {v: table[of] for v in kinds.values() if (of := fought_as(v)) in table}
            walked = {}
            for row, cells in zip(zone.get('floor', []), zone.get('cells', [])):
                for letter, cell in zip(row, cells):
                    arena = found.get(kinds.get(letter))
                    if arena and cell == '.':
                        walked[arena] = walked.get(arena, 0) + 1
            default = max(walked, key=walked.get) if walked else fallback
        else:
            found = {v: fallback for v in kinds.values() if fallback}
            default = fallback
        water = table.get(zone.get('water_kind') or ('sea' if kind in ('route', 'town') else 'pool')) or table.get('pool')
        if water:
            found['~'] = water
        zone['arenas'] = found
        if default:
            zone['arena'] = default
        with open(path, 'w', encoding='utf-8') as f:
            json.dump(zone, f)
