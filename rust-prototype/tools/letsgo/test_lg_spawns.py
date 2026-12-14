"""Tests of tools/letsgo/import_letsgo_spawns.py. They build their own small files (the same FlatBuffers layout, made
up numbers); no Let's Go file is needed and none is quoted.

The one that goes the whole way: a file in the RomFS's own folders -> main() -> spawns.json -> the rules the game reads.
"""
import json
import os
import struct
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_spawns as sp  # noqa: E402


def build_encount(areas):
    """A FlatBuffers file of areas: [(hash, allowed, max_out, stay)] with the layout the real file has (a root table
    whose field 0 is a vector of area tables; an area's fields 0, 3, 4, 5)."""
    buf = bytearray(4)

    def align(n=4):
        while len(buf) % n:
            buf.append(0)

    def vtable(offsets, tsize):
        align(2)
        pos = len(buf)
        buf.extend(struct.pack('<HH', 4 + 2 * len(offsets), tsize))
        for o in offsets:
            buf.extend(struct.pack('<H', o))
        return pos

    root_vt = vtable([4], 8)
    align(4)
    root = len(buf)
    buf.extend(struct.pack('<i', root - root_vt))
    root_field = len(buf)
    buf.extend(b'\0\0\0\0')
    align(4)
    vec = len(buf)
    struct.pack_into('<I', buf, root_field, vec - root_field)
    buf.extend(struct.pack('<I', len(areas)))
    slots = []
    for _ in areas:
        slots.append(len(buf))
        buf.extend(b'\0\0\0\0')
    area_vt = vtable([16, 0, 0, 4, 8, 12], 24)
    for slot, (h, allowed, mx, stay) in zip(slots, areas):
        align(4)
        pos = len(buf)
        struct.pack_into('<I', buf, slot, pos - slot)
        buf.extend(struct.pack('<i', pos - area_vt))
        buf.extend(struct.pack('<B3x', 1 if allowed else 0))
        buf.extend(struct.pack('<ii', mx, stay))
        buf.extend(struct.pack('<Q', h))
    struct.pack_into('<I', buf, 0, root)
    return bytes(buf)


def build_names(names):
    out = bytearray(b'AHTB') + struct.pack('<HH', 1, len(names))
    for n in names:
        out += struct.pack('<QH', sp.fnv1a64(n), len(n) + 1) + n.encode() + b'\0'
    return bytes(out)


def test_name_hash_is_game_freaks_fnv():
    # The name table's own first entry: the hash of the word "outdoor" is stored as this value in Let's Go's name table.
    assert sp.fnv1a64('outdoor') == 0xADEE388A92FA5717


def test_reads_areas_and_names():
    data = build_encount([(sp.fnv1a64('a'), True, 7, 150), (sp.fnv1a64('b'), False, 0, 0)])
    areas = sp.read_areas(data)
    assert [(a['allowed'], a['max_out'], a['stay_secs']) for a in areas] == [(True, 7, 150), (False, 0, 0)]
    assert sp.read_names(build_names(['a', 'b'])) == {sp.fnv1a64('a'): 'a', sp.fnv1a64('b'): 'b'}


def test_a_map_takes_the_largest_count_of_its_areas_and_no_area_means_no_rule():
    names = {sp.fnv1a64(n): n for n in ('road002_1', 'road002_2', 'road004_1', 'road004_2', 'forest001')}
    areas = [
        {'hash': sp.fnv1a64('road002_1'), 'allowed': True, 'max_out': 4, 'stay_secs': 150},
        {'hash': sp.fnv1a64('road002_2'), 'allowed': True, 'max_out': 6, 'stay_secs': 150},
        {'hash': sp.fnv1a64('road004_1'), 'allowed': True, 'max_out': 0, 'stay_secs': 0},   # an area with no ground table
        {'hash': sp.fnv1a64('road004_2'), 'allowed': False, 'max_out': 9, 'stay_secs': 150},   # ground spawns not allowed
        {'hash': sp.fnv1a64('forest001'), 'allowed': True, 'max_out': 20, 'stay_secs': 60},
    ]
    got = sp.rules(areas, names)
    assert got['route2'] == {'zone': 'road002_2', 'max_out': 6, 'stay_secs': 150}
    assert 'route4' not in got
    assert got['viridian_forest']['max_out'] == 20 and got['viridian_forest']['stay_secs'] == 60
    assert 'safari_zone_center' not in got and 'route19' not in got


def test_every_map_of_the_scenery_table_has_its_own_area():
    """The scenery table's model of a map (name_00) is the area the spawn table names, where the spawn table has the
    map: one place, one set of numbers."""
    roots = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'letsgo_roots.json'), encoding='utf-8'))
    first = {}
    for r in roots['models']:
        first.setdefault(r['map'], []).append(r['model'].rsplit('_', 1)[0])
    checked = 0
    for fr_map, models in first.items():
        if fr_map in sp.MAP_ZONES:
            assert set(models) & set(sp.MAP_ZONES[fr_map]), (fr_map, models, sp.MAP_ZONES[fr_map])
            checked += 1
    assert checked >= 10


def test_the_whole_way_from_the_romfs_to_spawns_json():
    with tempfile.TemporaryDirectory() as tmp:
        romfs, out = os.path.join(tmp, 'romfs'), os.path.join(tmp, 'out')
        enc = os.path.join(romfs, sp.PARAM, 'encount')
        os.makedirs(enc)
        os.makedirs(os.path.join(romfs, sp.PARAM, 'placement', 'table'))
        open(os.path.join(enc, 'encount_data_e.bin'), 'wb').write(build_encount([(sp.fnv1a64('forest001'), True, 31, 90), (sp.fnv1a64('road001'), True, 12, 150)]))
        open(os.path.join(romfs, sp.NAMES), 'wb').write(build_names(['forest001', 'road001']))
        sp.main(romfs, out)
        made = json.load(open(os.path.join(out, 'spawns.json'), encoding='utf-8'))
        assert made['source'] == 'encount_data_e.bin'
        assert made['maps']['viridian_forest'] == {'zone': 'forest001', 'max_out': 31, 'stay_secs': 90}
        assert made['maps']['route1']['max_out'] == 12
        # an area the name table lacks stops the import: its numbers would be put on no map
        open(os.path.join(romfs, sp.NAMES), 'wb').write(build_names(['forest001']))
        try:
            sp.main(romfs, out)
        except SystemExit as e:
            assert 'name' in str(e)
        else:
            raise AssertionError('an unnamed area passed')


def test_pikachus_encount_data_p_file_goes_the_whole_way_too():
    """A Pikachu edition dump holds encount_data_p.bin (Eevee's holds _e): the same made-up tables read from the _p file give the same spawns, and the file named is the _p."""
    with tempfile.TemporaryDirectory() as tmp:
        romfs, out = os.path.join(tmp, 'romfs'), os.path.join(tmp, 'out')
        enc = os.path.join(romfs, sp.PARAM, 'encount')
        os.makedirs(enc)
        os.makedirs(os.path.join(romfs, sp.PARAM, 'placement', 'table'))
        open(os.path.join(enc, 'encount_data_p.bin'), 'wb').write(build_encount([(sp.fnv1a64('forest001'), True, 31, 90), (sp.fnv1a64('road001'), True, 12, 150)]))
        open(os.path.join(romfs, sp.NAMES), 'wb').write(build_names(['forest001', 'road001']))
        sp.main(romfs, out)
        made = json.load(open(os.path.join(out, 'spawns.json'), encoding='utf-8'))
        assert made['source'] == 'encount_data_p.bin', made['source']
        assert made['maps']['viridian_forest'] == {'zone': 'forest001', 'max_out': 31, 'stay_secs': 90}
        # with both files the Pikachu one is read first (the order of FILES)
        open(os.path.join(enc, 'encount_data_e.bin'), 'wb').write(build_encount([(sp.fnv1a64('forest001'), True, 5, 90)]))
        sp.main(romfs, out)
        assert json.load(open(os.path.join(out, 'spawns.json'), encoding='utf-8'))['source'] == 'encount_data_p.bin'
