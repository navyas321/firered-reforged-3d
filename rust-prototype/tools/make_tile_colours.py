"""Makes tile-colours.json, the colours the room importer gives its made pieces: the mean colour of each FireRed metatile picture of the indoor maps, by the
map's tileset pair. Run where the decomp is (a player's PC has none), from rust-prototype:

    python tools/make_tile_colours.py

A metatile is eight 8x8 tiles (metatiles.bin), each drawn from a tileset's tiles.png with one of its 16-colour palettes (colour 0 is clear). Which pictures
and palettes a tileset owns is read from the decomp's own headers, not from its folder: gTileset_SilphCo has no tiles.png and uses Condominiums'."""
import json
import os
import pathlib
import re
import struct
import sys

from PIL import Image

PROTO = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(PROTO / 'tools' / 'letsgo'))
import tile_colour  # noqa: E402
PRIMARY_METATILES = 0x280       # the first 640 metatiles are the primary tileset's (fieldmap.h NUM_METATILES_IN_PRIMARY)
PRIMARY_TILES = 0x280           # and its first 640 tiles are the primary tileset's pictures (NUM_TILES_IN_PRIMARY)
PRIMARY_PALETTES = 7            # the primary tileset owns palettes 0-6 (NUM_PALS_IN_PRIMARY)


def tileset_folders(decomp):
    """{'primary/general': (metatiles.bin, tiles.png, palettes folder)} for every tileset of headers.h, the files found by the symbols it names."""
    src = pathlib.Path(decomp) / 'src' / 'data' / 'tilesets'
    # (a few tilesets' pictures and palettes are declared in src/graphics.c: GenericBuilding1's)
    graphics_c = (pathlib.Path(decomp) / 'src' / 'graphics.c').read_text(encoding='utf-8')
    # src/graphics.c holds both versions' title logos in two #ifdef blocks: the LeafGreen one is never read
    graphics = (src / 'graphics.h').read_text(encoding='utf-8') + re.sub(r'(?ms)^#ifdef LEAFGREEN\b.*?^#endif[^\n]*\n', '', graphics_c)
    metatiles = (src / 'metatiles.h').read_text(encoding='utf-8')
    included = {}      # {symbol: the folder of the file it includes}
    for symbol, path in re.findall(r'(g\w+)\[\]\s*=\s*INCBIN_U(?:8|16|32)\("([^"]+)"', graphics + metatiles):
        included[symbol] = os.path.dirname(path)
    for symbol, body in re.findall(r'(gTilesetPalettes_\w+)\[\]\[16\]\s*=\s*\{(.*?)\};', graphics, re.S):
        first = re.search(r'INCBIN_U16\("([^"]+)"', body)
        included[symbol] = os.path.dirname(first.group(1)) if first else None
    out = {}
    for body in re.findall(r'const struct Tileset gTileset_\w+\s*=\s*\{(.*?)\};', (src / 'headers.h').read_text(encoding='utf-8'), re.S):
        named = dict(re.findall(r'\.(tiles|palettes|metatiles)\s*=\s*(g\w+)', body))
        meta, tiles, pals = (included.get(named.get(k)) for k in ('metatiles', 'tiles', 'palettes'))
        if meta and tiles and pals:
            name = meta.replace('data/tilesets/', '')
            out[name] = (os.path.join(decomp, meta, 'metatiles.bin'), os.path.join(decomp, tiles, 'tiles.png'), os.path.join(decomp, pals))
    return out


class Pictures:
    def __init__(self, decomp):
        self.folders, self.cache = tileset_folders(decomp), {}

    def held(self, key, make):
        if key not in self.cache:
            self.cache[key] = make()
        return self.cache[key]

    def entries(self, name):
        def read():
            data = open(self.folders[name][0], 'rb').read()
            return [struct.unpack_from('<8H', data, i * 16) for i in range(len(data) // 16)]
        return self.held(('meta', name), read)

    def tiles(self, name):
        return self.held(('tiles', name), lambda: Image.open(self.folders[name][1]).convert('P') if Image.open(self.folders[name][1]).mode != 'P' else Image.open(self.folders[name][1]))

    def palette(self, name, number):
        def read():
            words = open(os.path.join(self.folders[name][2], '%02d.pal' % number), encoding='ascii').read().split()
            return [tuple(int(v) for v in words[3 + 3 * i:6 + 3 * i]) for i in range(int(words[2]))]
        return self.held(('pal', name, number), read)

    def picture(self, tilesets, mid):
        """Metatile `mid` as 16 rows of 16 (r, g, b), its two layers laid and its flips turned; black where all is clear."""
        secondary = mid >= PRIMARY_METATILES
        entries = self.entries(tilesets[1 if secondary else 0])
        index = mid - PRIMARY_METATILES if secondary else mid
        out = [[(0, 0, 0)] * 16 for _ in range(16)]
        for k, entry in enumerate(entries[index] if index < len(entries) else ()):
            tile, pal = entry & 0x3FF, (entry >> 12) & 0xF
            image = self.tiles(tilesets[0] if tile < PRIMARY_TILES else tilesets[1])
            number = tile if tile < PRIMARY_TILES else tile - PRIMARY_TILES
            colours = self.palette(tilesets[0] if pal < PRIMARY_PALETTES else tilesets[1], pal)
            ox, oy = (number % (image.size[0] // 8)) * 8, (number // (image.size[0] // 8)) * 8
            if oy + 8 > image.size[1]:
                continue
            for y in range(8):
                for x in range(8):
                    p = image.getpixel((ox + (7 - x if entry & 0x400 else x), oy + (7 - y if entry & 0x800 else y)))
                    if p and p < len(colours):
                        out[(k % 4) // 2 * 8 + y][(k % 2) * 8 + x] = tuple(colours[p])
        return out

    def rgb(self, tilesets, mid):
        """(r, g, b) in 0..1 of metatile `mid` of a map whose tilesets are [primary, secondary], or None where the picture is all clear."""
        secondary = mid >= PRIMARY_METATILES
        entries = self.entries(tilesets[1 if secondary else 0])
        index = mid - PRIMARY_METATILES if secondary else mid
        total, n = [0, 0, 0], 0
        for entry in entries[index] if index < len(entries) else ():
            tile, pal = entry & 0x3FF, (entry >> 12) & 0xF
            image = self.tiles(tilesets[0] if tile < PRIMARY_TILES else tilesets[1])
            number = tile if tile < PRIMARY_TILES else tile - PRIMARY_TILES
            colours = self.palette(tilesets[0] if pal < PRIMARY_PALETTES else tilesets[1], pal)
            per_row = image.size[0] // 8
            ox, oy = (number % per_row) * 8, (number // per_row) * 8
            if oy + 8 > image.size[1]:
                continue      # a tile the game fills while it runs (an animation's place past the picture's end) has no colour of its own here
            for y in range(8):
                for x in range(8):
                    p = image.getpixel((ox + x, oy + y))
                    if p and p < len(colours):
                        total = [t + c for t, c in zip(total, colours[p])]
                        n += 1
        return tuple(round(v / n / 255.0, 4) for v in total) if n else None


def feet(decomp, maps):
    """{'primary/x|secondary/y': {'mid': [r, g, b, rows]}} of the wall faces (a blocked cell with an open one south) of `maps` that FireRed draws a
    skirting on (tile_colour.skirting)."""
    pictures, out, seen = Pictures(decomp), {}, set()
    for m in maps:
        pair, w = '|'.join(m['tilesets']), len(m['tiles'][0])
        for i, cell in enumerate(m['cells'][:-w]):
            mid = cell & 0x3FF
            if (pair, mid) in seen or not cell >> 10 & 3 or m['cells'][i + w] >> 10 & 3:
                continue
            seen.add((pair, mid))
            got = tile_colour.skirting(pictures.picture(m['tilesets'], mid))
            if got:
                out.setdefault(pair, {})[str(mid)] = got
    return out


def table(decomp, maps):
    """{'primary/x|secondary/y': {'mid': [r, g, b] or None}} of every cell of `maps` (world.json maps)."""
    pictures, out = Pictures(decomp), {}
    for m in maps:
        row = out.setdefault('|'.join(m['tilesets']), {})
        for cell in m['cells']:
            mid = cell & 0x3FF
            if str(mid) not in row:
                got = pictures.rgb(m['tilesets'], mid)
                row[str(mid)] = list(got) if got else None
    return out


def maps_with_rooms(world):
    """The maps a room's made piece can stand on: every indoor map, and every map rooms.json names."""
    rooms = {r['map'] for r in json.loads((PROTO / 'rooms.json').read_text(encoding='utf-8'))['rooms']}
    # (and the rule-made islands: the colour of FireRed's roofs picks their houses, sevii-own-houses)
    return [m for m in world['maps'] if m.get('indoor') or m.get('source') in rooms or any('sevii' in t for t in m.get('tilesets') or ())]


def add_kerbs(made, decomp, maps):
    """kerb-mounds: the colour of every outdoor stone thing the field importer makes by rule (area_rules.line_kind: low wall, statue, short pillar)."""
    sys.path.insert(0, str(PROTO / 'tools' / 'letsgo'))
    import area_rules
    pictures = Pictures(decomp)
    for m in maps:
        if m.get('indoor'):
            continue
        for z, line in enumerate(m['tiles']):
            for x, ch in enumerate(line):
                if ch == 'X' and area_rules.line_kind(m, x, z) in area_rules.MADE_LINES and area_rules.line_kind(m, x, z) != 'hedge':
                    mid = m['cells'][z * len(line) + x] & 0x3FF
                    got = pictures.rgb(m['tilesets'], mid)
                    made.setdefault('|'.join(m['tilesets']), {})[str(mid)] = list(got) if got else None


def add_ground(made, decomp, maps):
    """lawn-drawn-bare: the colour of every outdoor cell one walks on, by which the field importer tells FireRed's lawn from its earth and paving."""
    pictures = Pictures(decomp)
    for m in maps:
        if m.get('indoor') or m.get('map_type') == 'MAP_TYPE_UNDERGROUND':
            continue
        for z, line in enumerate(m['tiles']):
            for x, ch in enumerate(line):
                if ch not in 'XW':
                    mid = m['cells'][z * len(line) + x] & 0x3FF
                    got = pictures.rgb(m['tilesets'], mid)
                    made.setdefault('|'.join(m['tilesets']), {})[str(mid)] = list(got) if got else None


def add_caves(made, decomp, maps):
    """cave-own-colours (BUG-227b642e, BUG-c9bb7c76): each underground map's own colours, under 'cave:<id>': the mean over the cells one walks on
    (`floor`), over its blocked cells (`wall`) and, where it has ice (MB_ICE, MB_THIN_ICE), over those cells (`ice`). Its own key, so no rule that asks a metatile of a map's tilesets sees a cave."""
    pictures, seen = Pictures(decomp), {}
    for m in maps:
        if m.get('map_type') != 'MAP_TYPE_UNDERGROUND':
            continue
        row, wide = {}, len(m['tiles'][0])
        behaviours = m.get('behaviors') or []
        icy = {i for i, v in enumerate(behaviours) if v in (0x23, 0x26)}
        for part, pick in (('floor', lambda c, i: c not in 'XW'), ('wall', lambda c, i: c == 'X'), ('ice', lambda c, i: i in icy)):
            got = []
            for z, line in enumerate(m['tiles']):
                for x, ch in enumerate(line):
                    if not pick(ch, z * wide + x):
                        continue
                    key = (tuple(m['tilesets']), m['cells'][z * wide + x] & 0x3FF)
                    if key not in seen:
                        seen[key] = pictures.rgb(m['tilesets'], key[1])
                    if seen[key]:
                        got.append(seen[key])
            if got:
                row[part] = [round(sum(c[i] for c in got) / len(got), 4) for i in range(3)]
        add_patch(made, pictures, m)
        made['cave:' + m['id']] = row


def add_patch(made, pictures, m):
    """cave-floor-marks: where a cave's floor has a patch (stand_in.floor_patch), the colour of the patch's middle tile (`patch`) and of the floor round it (`plain`),
    under 'patch:<id>'."""
    sys.path.insert(0, str(PROTO / 'tools' / 'letsgo'))
    import stand_in
    wide = len(m['tiles'][0])
    cells = [(x, z) for z, line in enumerate(m['tiles']) for x, ch in enumerate(line) if ch not in 'XW']
    patch = [] if m['id'] in stand_in.PATCHES else [c for c in cells if stand_in.floor_patch(m, *c)]      # (those two keep their own tint)
    middle = pictures.rgb(m['tilesets'], stand_in.PATCH_MIDDLE) if patch else None
    plain = [pictures.rgb(m['tilesets'], m['cells'][z * wide + x] & 0x3FF) for x, z in cells if (x, z) not in patch]
    plain = [c for c in plain if c]
    if middle and plain:
        made['patch:' + m['id']] = dict(patch=[round(v, 4) for v in middle], plain=[round(sum(c[i] for c in plain) / len(plain), 4) for i in range(3)])


def main():
    import game_data
    world = json.loads(pathlib.Path(game_data.data_file('world.json', str(PROTO))).read_text(encoding='utf-8'))
    made = table(str(PROTO / 'reference' / 'pokefirered'), maps_with_rooms(world))
    add_kerbs(made, str(PROTO / 'reference' / 'pokefirered'), world['maps'])
    add_ground(made, str(PROTO / 'reference' / 'pokefirered'), world['maps'])
    add_caves(made, str(PROTO / 'reference' / 'pokefirered'), world['maps'])
    made['foot'] = feet(str(PROTO / 'reference' / 'pokefirered'), maps_with_rooms(world))
    rows = ',\n'.join('%s:%s' % (json.dumps(k), json.dumps(v, separators=(',', ':'), sort_keys=True)) for k, v in sorted(made.items()))
    (PROTO / 'tile-colours.json').write_text('{\n%s\n}\n' % rows, encoding='utf-8', newline='\n')
    print('tile-colours.json: %d tileset pairs, %d metatiles' % (len(made), sum(map(len, made.values()))))


if __name__ == '__main__':
    main()
