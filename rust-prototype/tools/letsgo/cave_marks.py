"""cave-floor-marks: what FireRed draws in a made cave that is neither floor nor rock: the braille plates, puzzle signs a player must find, and the round grey dents of
the Dotted Hole's floors. (The pale and yellow patches are stand_in.floor_patch.)"""
import math

# the dents FireRed draws over four cells, the metatile DENT_FIRST at their north west: (east, south, radius) in cells from that cell's north west corner
DENT_FIRST = 725
DENT_TILESET = 'secondary/navel_rock'
DENTS = ((0.75, 1.46, 0.5), (1.48, 0.94, 0.27), (0.77, 0.35, 0.2))
DENT_SIDES = 16
# FireRed's dent and its edge over its floor, channel by channel
DENT_SHADE, RIM_SHADE = (0.83, 0.81, 0.84), (0.66, 0.69, 0.68)
RIM_PART = 0.8      # the dent inside its edge

# FireRed's plate: its frame, its face, the light along its top, its dots
PLATE_FRAME, PLATE_FACE = (74 / 255, 65 / 255, 74 / 255, 1.0), (164 / 255, 172 / 255, 172 / 255, 1.0)
PLATE_LIGHT, PLATE_DOT = (222 / 255, 222 / 255, 213 / 255, 1.0), (255 / 255, 230 / 255, 65 / 255, 1.0)


def braille_cells(fm):
    """{(x, z)} of the blocked cells FireRed draws a braille plate on: a sign whose script reads braille."""
    return {tuple(s['at']) for s in fm.get('signs') or () if 'Braille' in str(s.get('script'))}


def dent_cells(fm):
    """The north west cell of every group of dents on the map."""
    if (fm.get('tilesets') or [None, None])[1] != DENT_TILESET:
        return []
    w = len(fm['tiles'][0])
    return [(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch != 'X' and fm['cells'][z * w + x] & 0x3ff == DENT_FIRST]


def dents(add, x, z, y):
    """The dents of the group whose north west cell is (x, z), laid on the floor at y: each a dark disc with a darker edge."""
    for east, south, radius in DENTS:
        cx, cz = x - 0.5 + east, z - 0.5 + south
        for kind, r, lift in (('floor_dent_rim', radius, 0.004), ('floor_dent', radius * RIM_PART, 0.006)):
            ring = [(cx + r * math.cos(2 * math.pi * i / DENT_SIDES), y + lift, cz + r * math.sin(2 * math.pi * i / DENT_SIDES)) for i in range(DENT_SIDES + 1)]
            for i in range(0, DENT_SIDES, 2):
                add(kind, [(cx, y + lift, cz), ring[i], ring[i + 1], ring[i + 2]])


def plate_piece(out):
    """A braille plate as a low tablet on its cell (foot at y 0), its face to the south, where one reads it from: a frame, a grey face lit along its top and the
    yellow dots."""
    import import_letsgo_rooms as rooms
    frame = [((-0.48, 0.0, -0.14), (0.48, 0.66, 0.08))]
    face = [((-0.41, 0.07, 0.08), (0.41, 0.59, 0.11))]
    light = [((-0.41, 0.50, 0.11), (0.41, 0.56, 0.12))]
    dots = [((x - 0.035, y - 0.035, 0.11), (x + 0.035, y + 0.035, 0.14)) for x, y in ((-0.26, 0.36), (-0.14, 0.36), (-0.14, 0.24), (0.14, 0.36), (0.14, 0.24), (0.26, 0.24))]
    return rooms._made_parts(out, [('plate_frame', PLATE_FRAME, frame), ('plate_face', PLATE_FACE, face), ('plate_light', PLATE_LIGHT, light), ('plate_dots', PLATE_DOT, dots)])
