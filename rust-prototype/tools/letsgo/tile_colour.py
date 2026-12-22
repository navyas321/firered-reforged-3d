"""furn-made-by-rule: the mean colour of a FireRed metatile, so a piece made by rule is the colour FireRed's own tile at its cell is.

A metatile is 8 tile entries (the lower layer's four, then the upper layer's four), each a u16: tile number in bits 0-9, horizontal flip bit 10,
vertical flip bit 11, palette in bits 12-15. A tile is 8 x 8 pixels of the tileset's 4-bit indexed picture; index 0 is clear. The primary tileset holds
tiles 0..PRIMARY_TILES-1 and metatiles 0..PRIMARY_METATILES-1, the secondary one the rest; palettes 0..PRIMARY_PALS-1 are the primary's.
"""
import os
import struct

PRIMARY_TILES = 640
PRIMARY_METATILES = 640
PRIMARY_PALS = 7


def read_pal(path):
    """A JASC palette file's colours as a list of (r, g, b)."""
    lines = open(path, encoding="ascii").read().split()
    n = int(lines[2])
    return [tuple(int(v) for v in lines[3 + 3 * i:6 + 3 * i]) for i in range(n)]


def metatile_colour(entries, tiles_of, palette_of):
    """The mean (r, g, b) of the opaque pixels of one metatile: `entries` its 8 u16s, `tiles_of(n)` the 64 palette indices of tile n (row by row),
    `palette_of(p)` palette p's colours. The upper layer is drawn over the lower. None when every pixel is clear."""
    layers = []
    for layer in (entries[:4], entries[4:]):
        px = {}
        for q, e in enumerate(layer):
            tile, hflip, vflip, pal = e & 0x3FF, (e >> 10) & 1, (e >> 11) & 1, e >> 12
            idx, colours = tiles_of(tile), palette_of(pal)
            for y in range(8):
                for x in range(8):
                    v = idx[(7 - y if vflip else y) * 8 + (7 - x if hflip else x)]
                    if v:
                        px[((q % 2) * 8 + x, (q // 2) * 8 + y)] = colours[v]
        layers.append(px)
    shown = {**layers[0], **layers[1]}
    if not shown:
        return None
    return tuple(round(sum(c[i] for c in shown.values()) / len(shown)) for i in range(3))


def tile_colour(decomp, tilesets, mid):
    """The mean colour of metatile `mid` of a map whose tilesets are `tilesets` (world.json: ["primary/general", "secondary/..."]; a secondary
    metatile's number counts from PRIMARY_METATILES), read from the decomp tree at `decomp` (data/tilesets/<folder>/{metatiles.bin,tiles.png,palettes/NN.pal})."""
    from PIL import Image
    folders = [os.path.join(decomp, "data", "tilesets", t) for t in tilesets]
    own = folders[1 if mid >= PRIMARY_METATILES else 0]
    raw = open(os.path.join(own, "metatiles.bin"), "rb").read()
    k = mid - PRIMARY_METATILES if mid >= PRIMARY_METATILES else mid
    entries = struct.unpack_from("<8H", raw, k * 16)
    images = [Image.open(os.path.join(f, "tiles.png")) for f in folders]
    pals = {}

    def tiles_of(n):
        img, m = (images[1], n - PRIMARY_TILES) if n >= PRIMARY_TILES else (images[0], n)
        w = img.size[0] // 8
        bx, by = (m % w) * 8, (m // w) * 8
        return [img.getpixel((bx + x, by + y)) for y in range(8) for x in range(8)]

    def palette_of(p):
        if p not in pals:
            f = folders[0] if p < PRIMARY_PALS else folders[1]
            pals[p] = read_pal(os.path.join(f, "palettes", "%02d.pal" % p))
        return pals[p]

    return metatile_colour(entries, tiles_of, palette_of)


def cell_tint(decomp, fr, cells):
    """The colour (r, g, b as 0..1) a piece made by rule takes from FireRed's own tiles on its `cells` ((x, z) in the room's map `fr`, a world.json map with `cells` and
    `tilesets`): the mean of those metatiles' colours. None when there is no cell, no FireRed tree at `decomp` (the maker keeps its own colours) or every tile is clear."""
    got = []
    try:
        w = len(fr["tiles"][0])
        for x, z in cells:
            c = tile_colour(decomp, fr["tilesets"], fr["cells"][z * w + x] & 0x3FF)
            if c:
                got.append(c)
    except (OSError, ImportError, IndexError, KeyError):
        return None
    if not got:
        return None
    return tuple(sum(c[i] for c in got) / len(got) / 255.0 for i in range(3))

