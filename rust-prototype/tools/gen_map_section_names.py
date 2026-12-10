"""Writes src/map_section_names.rs from pokefirered's own source: the name of each map section (src/data/region_map/region_map_sections.json,
the "name" of each entry, which region_map.c GetMapName prints) and the maps whose section name GetMapName replaces with CELADON DEPT.
(region_map.c IsCeladonDeptStoreMapsec). Run it once; the output is checked in.

usage: python tools/gen_map_section_names.py [<pokefirered folder>]   (default: reference/pokefirered)
"""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)


def rust_str(text):
    return '"' + text.replace('\\', '\\\\').replace('"', '\\"') + '"'


def main():
    ref = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, 'reference', 'pokefirered')
    sections = json.load(open(os.path.join(ref, 'src/data/region_map/region_map_sections.json'), encoding='utf-8'))['map_sections']
    names = [(s['id'], s['name']) for s in sections if 'name' in s]
    # region_map.c GetMapName prints sMapsecName_CELADON_DEPT_; the strings template (region_map_sections.strings.json.txt) names each
    # string sMapsecName_{{ cleanString(name) }}, cleanString turning every character that is not a letter or a digit into an underscore.
    dept = [s['name'] for s in sections if 'name' in s and re.sub(r'[^A-Za-z0-9]', '_', s['name']) == 'CELADON_DEPT_']
    assert len(dept) == 1, dept
    dept_name = dept[0]
    c = open(os.path.join(ref, 'src/region_map.c'), encoding='utf-8').read()
    body = c[c.index('static bool32 IsCeladonDeptStoreMapsec'):]
    body = body[:body.index('\n}\n')]
    dept_maps = sorted(set(re.findall(r'MAP_NUM\(MAP_(CELADON_CITY_DEPARTMENT_STORE_\w+)\)', body)))
    assert dept_maps and 'MAPSEC_CELADON_CITY' in body
    # pret's map name is the folder name (CeladonCity_DepartmentStore_1F): its constant is the folder in capitals with the underscores kept.
    folders = {}
    for d in os.listdir(os.path.join(ref, 'data/maps')):
        if not os.path.exists(os.path.join(ref, 'data/maps', d, 'map.json')):
            continue
        m = json.load(open(os.path.join(ref, 'data/maps', d, 'map.json'), encoding='utf-8'))
        folders[m['id'].replace('MAP_', '', 1)] = d
    out = []
    out.append('//! The name FireRed prints for a map section, made by tools/gen_map_section_names.py from pokefirered (src/data/region_map/')
    out.append('//! region_map_sections.json, src/region_map.c GetMapName and IsCeladonDeptStoreMapsec): do not edit by hand.')
    out.append('')
    out.append('/// A map section\'s name by its MAPSEC constant (GetMapName\'s sMapNames); none for a section FireRed gives no name.')
    out.append('pub fn section_name(section: &str) -> Option<&\'static str> {')
    out.append('    Some(match section {')
    for sid, name in names:
        out.append('        %s => %s,' % (rust_str(sid), rust_str(name)))
    out.append('        _ => return None,')
    out.append('    })')
    out.append('}')
    out.append('')
    out.append('/// The section name GetMapName prints in place of MAPSEC_CELADON_CITY\'s while the player is in the Celadon Dept. Store.')
    out.append('pub const CELADON_DEPT_NAME: &str = %s;' % rust_str(dept_name))
    out.append('')
    out.append('/// The pret maps (their folder names, which Map::source holds) of the Celadon Dept. Store (IsCeladonDeptStoreMapsec).')
    out.append('pub const CELADON_DEPT_MAPS: &[&str] = &[')
    for m in dept_maps:
        out.append('    %s,' % rust_str(folders[m]))
    out.append('];')
    open(os.path.join(ROOT, 'src', 'map_section_names.rs'), 'w', encoding='utf-8', newline='\n').write('\n'.join(out) + '\n')
    print('wrote src/map_section_names.rs: %d names, %d dept store maps' % (len(names), len(dept_maps)))


main()
