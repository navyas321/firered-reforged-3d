"""Writes src/pokedex_area_tables.rs from pokefirered's own source: the area markers (src/pokedex_area_markers.c sAreaMarkers) and the tables that
give each map section its Pokedex area (src/wild_pokemon_area.c sDexAreas_Kanto, sDexAreas_Sevii1 to 7). Run it once; the output is checked in.

usage: python tools/gen_pokedex_area_tables.py [<pokefirered folder>]   (default: reference/pokefirered)
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
SHAPES = ['MARKER_CIRCULAR', 'MARKER_SMALL_H', 'MARKER_SMALL_V', 'MARKER_MED_H', 'MARKER_MED_V', 'MARKER_LARGE_H', 'MARKER_LARGE_V']


def read(ref, name):
    return open(os.path.join(ref, 'src', name), encoding='utf-8').read()


def markers(ref):
    text = read(ref, 'pokedex_area_markers.c')
    body = text[text.index('sAreaMarkers[][4]'):]
    body = body[:body.index('};')]
    rows = re.findall(r'\[(DEX_AREA_\w+)\]\s*=\s*\{\s*(MARKER_\w+)\s*,\s*(-?\d+)\s*,\s*(-?\d+)\s*\}', body)
    return [(a, SHAPES.index(s), int(x), int(y)) for a, s, x, y in rows]


def tables(ref):
    text = read(ref, 'wild_pokemon_area.c')
    out = {}
    for name in ['Kanto'] + ['Sevii%d' % i for i in range(1, 8)]:
        m = re.search(r'sDexAreas_%s\[\]\[2\]\s*=\s*\{(.*?)\};' % name, text, re.S)
        out[name] = re.findall(r'\{\s*(MAPSEC_\w+)\s*,\s*(DEX_AREA_\w+)\s*\}', m.group(1))
    return out


def main(ref):
    ms, ts = markers(ref), tables(ref)
    names = [a for a, *_ in ms]
    lines = ['//! The POKeDEX area screen\'s tables, made by tools/gen_pokedex_area_tables.py from pokefirered (pokedex_area_markers.c sAreaMarkers,',
             '//! wild_pokemon_area.c sDexAreas_*): do not edit by hand.', '',
             '/// One area marker: its shape (pokedex_area_markers.c: 0 circular, 1 small horizontal, 2 small vertical, 3 medium horizontal, 4 medium',
             '/// vertical, 5 large horizontal, 6 large vertical) and the place of its top left corner on the screen, in pixels from the area map\'s',
             '/// origin (FireRed\'s sprite at (104, 32 + the Kanto map\'s vertical offset)).',
             '#[derive(Clone, Copy, Debug, PartialEq, Eq)]', 'pub struct Marker {', '    pub shape: u8,', '    pub x: i16,', '    pub y: i16,', '}', '',
             '/// sAreaMarkers by DEX_AREA name.', 'pub const AREA_MARKERS: &[(&str, Marker)] = &[']
    for a, s, x, y in ms:
        lines.append('    ("%s", Marker { shape: %d, x: %d, y: %d }),' % (a, s, x, y))
    lines += ['];', '', '/// sDexAreas_Kanto: the map section (MAPSEC_*) and the Pokedex area it is marked as.', 'pub const DEX_AREAS_KANTO: &[(&str, &str)] = &[']
    lines += ['    ("%s", "%s"),' % p for p in ts['Kanto']]
    lines += ['];', '', '/// sDexAreas_Sevii1 to 7, for the islands (FLAG_WORLD_MAP_*_ISLAND) the player has unlocked.', 'pub const DEX_AREAS_SEVII: [&[(&str, &str)]; 7] = [']
    for i in range(1, 8):
        lines.append('    &[' + ', '.join('("%s", "%s")' % p for p in ts['Sevii%d' % i]) + '],')
    lines.append('];')
    assert all(a in names for t in ts.values() for _, a in t if a != 'DEX_AREA_NONE'), 'a table names a DEX_AREA that has no marker'
    open(os.path.join(ROOT, 'src', 'pokedex_area_tables.rs'), 'w', encoding='utf-8', newline='\n').write('\n'.join(lines) + '\n')
    print(len(ms), 'markers;', {k: len(v) for k, v in ts.items()})


if __name__ == '__main__':
    main(sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, 'reference', 'pokefirered'))
