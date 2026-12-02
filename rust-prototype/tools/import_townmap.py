"""Import FireRed's TOWN MAP from the pinned source (0.10.4), into data/townmap.json: the region map's sections (name, place and
size on the 22 x 15 grid), the two Kanto layers of the grid (region_map_layout_kanto.h), the section types by world-map flag
(GetMapsecType, GetDungeonMapsecType), the cursor's fixed starting cells (GetPlayerPositionOnRegionMap_HandleOverrides) and every
map's section, type and size (data/maps/*/map.json, data/layouts). Nothing is typed in by hand: a name, a cell or a flag that is
not found in the source stops the import. The picture is not here (Setup makes it on the player's PC, or the game draws the grid)."""
import hashlib
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference/pokefirered'
REV = '037335f4c725d7c9aecdac87066f2002b4bd7e14'
assert subprocess.check_output(['git', '-C', str(REF), 'rev-parse', 'HEAD'], text=True).strip() == REV
sources = {}


def read(path):
    raw = (REF / path).read_bytes()
    sources[path] = hashlib.sha256(raw).hexdigest()
    return raw.decode('utf-8')


WIDTH, HEIGHT = 22, 15
sections = {}
order = []
for s in json.loads(read('src/data/region_map/region_map_sections.json'))['map_sections']:
    order.append(s['id'])
    if 'x' in s:
        sections[s['id']] = dict(name=s['name'], x=s['x'], y=s['y'], w=s['width'], h=s['height'])
    elif 'name' in s:
        sections[s['id']] = dict(name=s['name'])

# The two layers of the Kanto page.
layout = read('src/data/region_map/region_map_layout_kanto.h')
layers = {}
for name in ('LAYER_MAP', 'LAYER_DUNGEON'):
    start = layout.index('[%s]' % name)
    end = layout.find('[LAYER_', start + 1)
    body = layout[start:end if end > 0 else len(layout)]
    rows = re.findall(r'\{((?:MAPSEC_\w+,?\s*)+)\}', body)
    grid = [[c.strip() for c in r.split(',') if c.strip()] for r in rows]
    assert len(grid) == HEIGHT and all(len(r) == WIDTH for r in grid), (name, len(grid))
    layers[name] = grid
for grid in layers.values():
    for row in grid:
        for c in row:
            assert c == 'MAPSEC_NONE' or c in sections, c

# The flags: FLAG_X (BASE + 0xNN) in include/constants/flags.h.
flags_h = read('include/constants/flags.h')
defines = dict(re.findall(r'#define (\w+)\s+(.+)', flags_h + read('include/constants/opponents.h')))


def value(name, depth=0):
    text = defines[name].split('//')[0].strip()
    assert depth < 6, name
    text = re.sub(r'\b[A-Za-z_]\w*\b', lambda m: str(value(m.group(0), depth + 1)) if m.group(0) in defines else m.group(0), text)
    assert re.fullmatch(r'[0-9a-fA-Fx+\-\s()]+', text), (name, text)
    return eval(text)


region = read('src/region_map.c')


def types_of(func):
    body = re.search(r'static u8 %s\(u8 mapsec\)\s*\{(.*?)\n\}' % func, region, re.S).group(1)
    out = {}
    for sec, flag in re.findall(r'case (MAPSEC_\w+):\s*(?:if \(!GetRegionMapPermission\(MAPPERM_HAS_FLY_DESTINATIONS\)\)\s*return MAPSECTYPE_NONE;\s*)?return FlagGet\((FLAG_\w+)\)', body):
        assert sec in sections, sec
        out[sec] = dict(flag=flag, id=value(flag))
    return out


map_types, dungeon_types = types_of('GetMapsecType'), types_of('GetDungeonMapsecType')

# The cursor's fixed starting cells, per section of the map the player stands in.
over = re.search(r'static void GetPlayerPositionOnRegionMap_HandleOverrides\(void\)\s*\{\s*switch \(GetPlayerCurrentMapSectionId\(\)\)\s*\{(.*?)\n    default:', region, re.S).group(1)
overrides = {}
for group in re.split(r'\n    (?=case MAPSEC_)', '\n' + over):
    labels = re.findall(r'case (MAPSEC_\w+):', group)
    if not labels:
        continue
    body = group[group.rindex(':') + 1:] if False else re.sub(r'(?:\s*case MAPSEC_\w+:)+', '', group, count=1)
    cells = []
    # The conditions first (a map of that section named by `mapNum ==`), then the cell every other map of it gets, if any.
    for mapid, inner in re.findall(r'(?:if|else if) \(gSaveBlock1Ptr->location\.mapNum == MAP_NUM\((MAP_\w+)\)\)\s*\{\s*(.*?)\}', body, re.S):
        x, y = (int(re.search(r'sMapCursor->%s = (\d+);' % a, inner).group(1)) for a in 'xy')
        cells.append(dict(map=mapid, x=x, y=y))
    base = body.split('if (')[0]
    if re.search(r'sMapCursor->x = \d+;', base):
        x, y = (int(re.search(r'sMapCursor->%s = (\d+);' % a, base).group(1)) for a in 'xy')
        cells.append(dict(map=None, x=x, y=y))
    for lab in labels:
        assert lab in sections, lab
        overrides[lab] = cells

# Every map's section, type and size.
layouts = {l['id']: l for l in json.loads(read('data/layouts/layouts.json'))['layouts'] if 'id' in l}
maps = {}
for path in sorted((REF / 'data/maps').glob('*/map.json')):
    m = json.loads(read('data/maps/%s/map.json' % path.parent.name))
    if 'region_map_section' not in m:
        continue
    lay = layouts[m['layout']]
    maps[path.parent.name] = dict(id=m['id'], section=m['region_map_section'], type=m['map_type'], w=lay['width'], h=lay['height'])
for name, m in maps.items():
    assert m['section'] in sections or m['section'] == 'MAPSEC_NONE', (name, m['section'])

out = dict(revision=REV, width=WIDTH, height=HEIGHT, cancel=[21, 13], sections=sections, order=order,
           map_layer=layers['LAYER_MAP'], dungeon_layer=layers['LAYER_DUNGEON'], map_types=map_types, dungeon_types=dungeon_types,
           overrides=overrides, maps=maps,
           texts=dict(a_town_map=re.search(r'Text_ATownMap::\s*\.string "(.*?)"', read('data/text/flavor_text.inc')).group(1)))
(ROOT / 'data/townmap.json').write_text(json.dumps(out, indent=1, ensure_ascii=False) + '\n', encoding='utf-8')
(ROOT / 'data/townmap-provenance.json').write_text(
    json.dumps(dict(revision=REV, sources=sources, sections=len(sections), maps=len(maps), overrides=len(overrides),
                    town_types=len(map_types), dungeon_types=len(dungeon_types)), indent=2) + '\n', encoding='utf-8')
print(f"Town map: {len(sections)} sections, {len(maps)} maps, {len(overrides)} fixed cursor cells, {len(map_types)} towns and {len(dungeon_types)} dungeons by flag")
