"""Let's Go's own spawn numbers for the wild Pokemon seen out in the grass, per FireRed map (D-513).

usage: python tools/letsgo/import_letsgo_spawns.py <Let's Go RomFS root> <assets/letsgo folder>

Reads bin/field/param/encount/encount_data_p.bin (encount_data_e.bin when the first is missing) from your own copy
of Let's Go, and writes <assets/letsgo>/spawns.json: for every FireRed map that has a Let's Go area of the same
place, how many wild Pokemon Let's Go lets out at once there (`max_out`) and the most seconds one stays out
(`stay_secs`). Nothing else is taken from the file: which kinds appear and at what levels stay FireRed's own.

The file is a FlatBuffers table: a vector of areas, each holding (in field order) a 64-bit hash of the area's
name (FNV-1a 64, offset basis 0xCBF29CE484222645, the hash gfpak.py uses) and, for the ground, an allowed flag,
the most out at once, the seconds one stays, an encounter rate (its unit is not known, so it is not used), the
levels and the slots. The names come from Let's Go's own placement/table/ZoneNameHashTable.tbl. Plain standard
library, no third-party package.
"""
import json
import os
import struct
import sys

PARAM = os.path.join('bin', 'field', 'param')
FILES = ('encount_data_p.bin', 'encount_data_e.bin')
NAMES = os.path.join(PARAM, 'placement', 'table', 'ZoneNameHashTable.tbl')

# Field numbers of an area table (the file's own vtable order).
F_ZONE, F_GROUND_ALLOWED, F_GROUND_MAX, F_GROUND_STAY = 0, 3, 4, 5

# FireRed map id -> the Let's Go areas of the same place. A map with several areas takes the largest count (its
# areas are halves of one route); a map absent here has no Let's Go area of its place and keeps the game's own
# numbers (Safari Zone, Pokemon Tower, the Sevii islands). Routes are Let's Go's roadNNN with the same number; the
# scenery table (letsgo_roots.json) ties the rest of the first block to the same areas (checked by a test).
MAP_ZONES = {
    'route1': ['road001'],
    'route2': ['road002_1', 'road002_2'],
    'route3': ['road003'],
    'route4': ['road004_1', 'road004_2'],
    'route5': ['road005'],
    'route6': ['road006'],
    'route7': ['road007'],
    'route8': ['road008'],
    'route9': ['road009'],
    'route10': ['road010_1', 'road010_2'],
    'route11': ['road011_1', 'road011_2'],
    'route12': ['road012'],
    'route13': ['road013'],
    'route14': ['road014'],
    'route15': ['road015_1', 'road015_2'],
    'route16': ['road016_1', 'road016_2'],
    'route17': ['road017'],
    'route18': ['road018_1', 'road018_2'],
    'route21_north': ['road021'],
    'route21_south': ['road021'],
    'route22': ['road022'],
    'route23': ['road023'],
    'route24': ['road024'],
    'route25': ['road025'],
    'viridian_forest': ['forest001'],
    'mt_moon_1f': ['r004d0101'],
    'mt_moon_b1f': ['r004d0102'],
    'mt_moon_b2f': ['r004d0103'],
    'digletts_cave_b1f': ['r011d0101'],
    # By place and level range; the areas of one place hold equal numbers, so the floors' order cannot matter.
    'rock_tunnel_1f': ['r010d0101', 'r010d0102'],
    'rock_tunnel_b1f': ['r010d0101', 'r010d0102'],
    'power_plant': ['r010r0101'],
    'seafoam_islands_1f': ['r020d0101', 'r020d0102', 'r020d0103', 'r020d0104_1', 'r020d0104_2', 'r020d0105_1', 'r020d0105_2'],
    'seafoam_islands_b1f': ['r020d0101', 'r020d0102', 'r020d0103', 'r020d0104_1', 'r020d0104_2', 'r020d0105_1', 'r020d0105_2'],
    'seafoam_islands_b2f': ['r020d0101', 'r020d0102', 'r020d0103', 'r020d0104_1', 'r020d0104_2', 'r020d0105_1', 'r020d0105_2'],
    'seafoam_islands_b3f': ['r020d0101', 'r020d0102', 'r020d0103', 'r020d0104_1', 'r020d0104_2', 'r020d0105_1', 'r020d0105_2'],
    'seafoam_islands_b4f': ['r020d0101', 'r020d0102', 'r020d0103', 'r020d0104_1', 'r020d0104_2', 'r020d0105_1', 'r020d0105_2'],
    'victory_road_1f': ['r023d0101', 'r023d0102', 'r023d0103'],
    'victory_road_2f': ['r023d0101', 'r023d0102', 'r023d0103'],
    'victory_road_3f': ['r023d0101', 'r023d0102', 'r023d0103'],
    'cerulean_cave_1f': ['t004d0101', 't004d0102', 't004d0103'],
    'cerulean_cave_2f': ['t004d0101', 't004d0102', 't004d0103'],
    'cerulean_cave_b1f': ['t004d0101', 't004d0102', 't004d0103'],
    'pokemon_mansion_1f': ['t009r0201', 't009r0202', 't009r0203', 't009r0204'],
    'pokemon_mansion_2f': ['t009r0201', 't009r0202', 't009r0203', 't009r0204'],
    'pokemon_mansion_3f': ['t009r0201', 't009r0202', 't009r0203', 't009r0204'],
    'pokemon_mansion_b1f': ['t009r0201', 't009r0202', 't009r0203', 't009r0204'],
}


def fnv1a64(name):
    """Let's Go's name hash (the offset basis is Game Freak's own)."""
    h = 0xCBF29CE484222645
    for c in name.encode():
        h = ((h ^ c) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def _u32(b, o):
    return struct.unpack_from('<I', b, o)[0]


def _table(b, o):
    """{field number: absolute position} of the table at `o`."""
    vt = o - struct.unpack_from('<i', b, o)[0]
    size = struct.unpack_from('<H', b, vt)[0]
    out = {}
    for k in range((size - 4) // 2):
        off = struct.unpack_from('<H', b, vt + 4 + 2 * k)[0]
        if off:
            out[k] = o + off
    return out


def read_areas(data):
    """[{'hash', 'allowed', 'max_out', 'stay_secs'}] of every area table of an encount_data file, in file order. A
    field the table leaves out is 0 (FlatBuffers' default)."""
    root = _u32(data, 0)
    vec_at = _table(data, root).get(0)
    if vec_at is None:
        raise ValueError('the file has no list of areas')
    vec = vec_at + _u32(data, vec_at)
    out = []
    for i in range(_u32(data, vec)):
        p = vec + 4 + 4 * i
        t = _table(data, p + _u32(data, p))
        def num(k, fmt='<i'):
            return struct.unpack_from(fmt, data, t[k])[0] if k in t else 0
        out.append({
            'hash': num(F_ZONE, '<Q'),
            'allowed': bool(data[t[F_GROUND_ALLOWED]]) if F_GROUND_ALLOWED in t else False,
            'max_out': num(F_GROUND_MAX),
            'stay_secs': num(F_GROUND_STAY),
        })
    return out


def read_names(data):
    """{hash: name} of an "AHTB" name table: a 4-byte tag, a 2-byte version, a 2-byte count, then per name its 64-bit
    hash, a 2-byte length (with the closing zero) and the text."""
    if data[:4] != b'AHTB':
        raise ValueError('not a name table (no AHTB tag)')
    out, o = {}, 8
    while o + 10 <= len(data):
        h = struct.unpack_from('<Q', data, o)[0]
        n = struct.unpack_from('<H', data, o + 8)[0]
        out[h] = data[o + 10:o + 10 + n - 1].decode('latin-1')
        o += 10 + n
    return out


def rules(areas, names):
    """{FireRed map: {'zone', 'max_out', 'stay_secs'}} from the areas and their names: for each map the largest count
    of its areas that let a ground Pokemon out (a count above 0 and a stay above 0), and that area's stay. A map none
    of whose areas does is left out (it keeps the game's own numbers)."""
    by_name = {}
    for a in areas:
        name = names.get(a['hash'])
        if name is not None and a['allowed'] and a['max_out'] > 0 and a['stay_secs'] > 0:
            by_name[name] = a
    out = {}
    for fr_map, zones in MAP_ZONES.items():
        found = [(by_name[z]['max_out'], by_name[z]['stay_secs'], z) for z in zones if z in by_name]
        if found:
            best = max(found, key=lambda f: (f[0], f[1]))
            out[fr_map] = {'zone': best[2], 'max_out': best[0], 'stay_secs': best[1]}
    return out


def main(romfs, out_dir):
    param = os.path.join(romfs, PARAM, 'encount')
    path = next((os.path.join(param, f) for f in FILES if os.path.isfile(os.path.join(param, f))), None)
    names_path = os.path.join(romfs, NAMES)
    if path is None or not os.path.isfile(names_path):
        raise SystemExit(f"{romfs}: no {FILES[0]} (or {FILES[1]}) under {PARAM}\\encount, or no ZoneNameHashTable.tbl: "
                         "this does not look like a Let's Go RomFS root")
    areas = read_areas(open(path, 'rb').read())
    names = read_names(open(names_path, 'rb').read())
    unnamed = [a for a in areas if a['hash'] not in names]
    if unnamed:
        raise SystemExit(f'{len(unnamed)} of {len(areas)} areas in {os.path.basename(path)} have a name the name table lacks')
    made = rules(areas, names)
    os.makedirs(out_dir, exist_ok=True)
    target = os.path.join(out_dir, 'spawns.json')
    tmp = target + '.tmp'
    with open(tmp, 'w', encoding='utf-8') as f:
        json.dump({'source': os.path.basename(path), 'maps': made}, f, indent=1, sort_keys=True)
    os.replace(tmp, target)
    print(f'spawns: {len(made)} FireRed maps follow Let\'s Go\'s own counts ({len(areas)} areas read from {os.path.basename(path)})')


if __name__ == '__main__':
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    main(sys.argv[1], sys.argv[2])
