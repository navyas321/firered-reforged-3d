"""furn-made-by-rule (owner pick 12-21 16:29): a piece made by rule takes FireRed's own colour: the mean colour of the metatile picture on its cell (the decomp's
tilesets: metatiles.bin names eight 8x8 tiles of tiles.png, each drawn with one of the tileset's 16-colour palettes; palette index 0 is clear).

`metatile_rgb(proto, tilesets, mid)`: (r, g, b) in 0..1 of metatile `mid` of a map whose tilesets are `tilesets` [primary, secondary] (folder names as world.json holds them,
`primary/general`), or None where the picture is all clear. `cell_rgb(proto, fr, cell)`: the same for a map's cell (x, z)."""
import os
import struct

PRIMARY_METATILES = 0x280       # the first 640 metatiles are the primary tileset's (fieldmap.h NUM_METATILES_IN_PRIMARY)
PRIMARY_TILES = 0x280           # and its first 640 tiles are tiles.png of the primary tileset (NUM_TILES_IN_PRIMARY)
PRIMARY_PALETTES = 7            # the primary tileset owns palettes 0-6 (NUM_PALS_IN_PRIMARY)
_cache = {}


def _folder(proto, name):
    return os.path.join(proto, "reference", "pokefirered", "data", "tilesets", *name.split("/"))


def _palette(proto, name, number):
    key = ("pal", name, number)
    if key not in _cache:
        rows = []
        with open(os.path.join(_folder(proto, name), "palettes", "%02d.pal" % number), encoding="ascii") as f:
            lines = f.read().split()
        count = int(lines[2])
        for i in range(count):
            rows.append(tuple(int(v) for v in lines[3 + 3 * i:6 + 3 * i]))
        _cache[key] = rows
    return _cache[key]


def _tiles(proto, name):
    key = ("tiles", name)
    if key not in _cache:
        from PIL import Image
        img = Image.open(os.path.join(_folder(proto, name), "tiles.png"))
        _cache[key] = (img.convert("P") if img.mode != "P" else img, img.size)
    return _cache[key]


def _entries(proto, name):
    key = ("meta", name)
    if key not in _cache:
        data = open(os.path.join(_folder(proto, name), "metatiles.bin"), "rb").read()
        _cache[key] = [struct.unpack_from("<8H", data, i * 16) for i in range(len(data) // 16)]
    return _cache[key]


def metatile_rgb(proto, tilesets, mid):
    key = ("rgb", tuple(tilesets), mid)
    if key in _cache:
        return _cache[key]
    secondary = mid >= PRIMARY_METATILES
    owner = tilesets[1 if secondary else 0]
    entries = _entries(proto, owner)
    index = mid - PRIMARY_METATILES if secondary else mid
    total, n = [0, 0, 0], 0
    if index < len(entries):
        for entry in entries[index]:
            tile, pal = entry & 0x3FF, (entry >> 12) & 0xF
            tname, tn = (tilesets[0], tile) if tile < PRIMARY_TILES else (tilesets[1], tile - PRIMARY_TILES)
            img, (w, _) = _tiles(proto, tname)
            pname, pn = (tilesets[0], pal) if pal < PRIMARY_PALETTES else (tilesets[1], pal)
            colours = _palette(proto, pname, pn)
            per_row = w // 8
            ox, oy = (tn % per_row) * 8, (tn // per_row) * 8
            for y in range(8):
                for x in range(8):
                    p = img.getpixel((ox + x, oy + y))
                    if p and p < len(colours):
                        c = colours[p]
                        total[0] += c[0]
                        total[1] += c[1]
                        total[2] += c[2]
                        n += 1
    got = tuple(round(v / n / 255.0, 4) for v in total) if n else None
    _cache[key] = got
    return got


def cell_rgb(proto, fr, cell):
    w = len(fr["tiles"][0])
    return metatile_rgb(proto, fr["tilesets"], fr["cells"][cell[1] * w + cell[0]] & 0x3FF)
