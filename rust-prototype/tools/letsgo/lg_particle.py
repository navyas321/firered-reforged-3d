"""Let's Go particle files (bin/battle/waza/particle/**/*.ptcl, Nintendo's VFX binary 'VFXB'): the pictures inside and the
sheet layout their emitters give them (for the importer of Let's Go's move effects, design 0.11.0 ML-10, ML-11, ML-4).

Only the container is read, never an emitter's behaviour (ML-4) but for one switch, its fade by depth (`soft`): the sections, the picture names, the BNTX pictures, and per
emitter the texture slots (which picture, and the frame pattern the slot names).

File: 0x20-byte header ('VFXB', ...), sections from 0x40. A section header (0x20 bytes) is: tag, u32 size, u32 first child,
u32 next sibling, u32 attribute section, u32 data (each from the section's start; 0xFFFFFFFF none), u32 0, u16 child count.
Top level ESTA -> GRTF (textures: GTNT, the name table, then ONE BNTX holding every picture) -> PRMA -> G3PR -> GRSN. ESET (an
emitter set) holds EMTR (emitters). An emitter's block of numbers starts at its data and runs to its first child or attribute
section. Read from the block:
  * texture slot k (k = 0, 1, 2): the u64 picture id at block offset 0x9f0 + 0x20 k (GTNT maps id -> name; an id GTNT does not
    hold, or 0, is no picture: the emitter draws a mesh or nothing there). PROVED: on every emitter of EMBER, WATER GUN and SMOG
    the id found there is the one the picture table names, and no other offset holds one.
  * the slot's pattern at 0x110 + 0x90 k: float count (the number of frames the slot's animation steps through, 0 = none),
    float 2.0 (always), u32 flag, float 1.0, then the frame table, u32 cell numbers. LIKELY (read from the numbers): the cell
    numbers index the picture's cells, so the picture holds max(table) + 1 cells.
  * the sheet layout, READ: the two floats at 0x308 + 0x50 k are how many cells the slot divides its picture into across and down
    (FLAMETHROWER's fire strip fxpt_2_fire005_m 8 x 1, the smoke sheet fxpt_2_smoke002_m 8 x 2, the four sparks of fxpt_2_hit014_m
    2 x 2, the tall strip fxpt_2_under004_m 1 x 8; a round flash, fxpt_1_circle001_m, 1 x 1 though its frame table runs to 8). SHOWN
    on the 0.20.5 import's particle files: on 654 of the 711 slots whose picture is a strip of square cells the frame table gives,
    they are that strip; the 57 others are strips of cells that are not square (8 x 1 on a 1024 x 512 picture), which the frame table
    cannot give. Marked "read"; cells is across x down. Where they are not whole numbers that divide the picture (6 slots of the
    import), the cells are guessed from the frame table instead: cells are square, so a picture of w x h holds across = w / s,
    down = h / s cells for the one cell size s that makes across x down equal the cell count. Marked "likely"; where no size does,
    "unknown".
  * how the slot shows its picture: the two bytes after the id in the slot's 0x20-byte record are its wrap across and its wrap down
    (0 mirror, 1 repeat, 2 clamp), and the emitter's byte at 0xa54 + 0x10 k is the slot's repeat (0 once, 1 twice across, 2 twice
    down, 3 twice both ways): Let's Go draws the picture over that many copies, each further copy by the axis's wrap (the picture's
    mirror image, the picture again, or its edge drawn out). SHOWN by the pictures themselves, on the 0.20.5 import's 634 particle
    files: of the one-cell slots whose picture's light reaches its right and bottom edges and not its left and top (a quarter of a
    round flash: FLAMETHROWER's fxpt_1_circle004_m), 959 of 969 repeat twice both ways with both wraps mirror; of those whose light
    reaches the right edge alone (half of one), 139 of 139 repeat twice across, mirror across; of those dark on all four edges (a
    whole picture), 1,713 of 1,821 repeat once.
"""
import re
import struct

NONE = 0xFFFFFFFF
SLOT_ID = 0x9f0
SLOT_ID_STEP = 0x20
SLOT_PATTERN = 0x110
SLOT_PATTERN_STEP = 0x90
SLOTS = 3
TABLE_MAX = 32
SLOT_WRAP = 8          # in the slot's record at SLOT_ID + SLOT_ID_STEP k: u8 wrap across, u8 wrap down
WRAPS = ('mirror', 'repeat', 'clamp')
SLOT_REPEAT = 0xa54
SLOT_REPEAT_STEP = 0x10
SLOT_CELLS = 0x308     # floats: cells across, cells down
SLOT_CELLS_STEP = 0x50
SOFT = 0x994           # byte: 2 the emitter's own program fades by the scene's depth behind its card (every mist), 0 it does not
SOFT_DISTANCE = 0x5f4  # float, centimetres: the distance behind at which the card is whole (never 0 where SOFT is on)
NEAR = 0x996           # byte: 1 the card melts away near the lens, between the two distances at NEAR_AT
NEAR_AT = 0x5d0        # two floats, centimetres


class ParticleError(ValueError):
    pass


def cstr(d, o, n=64):
    e = d.find(b'\0', o, o + n)
    return d[o:e if e >= 0 else o + n].decode('ascii', 'replace')


def section(d, o):
    tag = d[o:o + 4].decode('ascii', 'replace')
    size, child, nxt, attr, data, _, count = struct.unpack_from('<IIIIIIH', d, o + 4)
    return dict(tag=tag, at=o, size=size, child=None if child == NONE else o + child, next=None if nxt == NONE else o + nxt,
                attr=None if attr == NONE else o + attr, data=o + data, count=count)


def walk(d, o, seen=None):
    """A section and its children, attributes and following siblings, as a list of trees."""
    seen = seen if seen is not None else set()
    out = []
    while o is not None and o not in seen and o + 0x20 <= len(d):
        seen.add(o)
        s = section(d, o)
        if not re.fullmatch(r'[A-Z0-9_ ]{4}', s['tag']):
            break
        s['kids'] = walk(d, s['child'], seen) if s['child'] is not None else []
        s['attrs'] = walk(d, s['attr'], seen) if s['attr'] is not None else []
        out.append(s)
        o = s['next']
    return out


def flatten(tree):
    out = []
    for s in tree:
        out.append(s)
        out += flatten(s['kids'])
        out += flatten(s['attrs'])
    return out


def texture_names(d, gtnt):
    """GTNT: entries of u64 id, u32 entry size, u32 name length, name -> {id: name}."""
    out = {}
    o = gtnt['data']
    end = gtnt['at'] + gtnt['size']
    while o + 16 <= end:
        tid, esize, nlen = struct.unpack_from('<QII', d, o)
        if esize == 0 or nlen == 0:
            break
        out[tid] = cstr(d, o + 16, nlen)
        o += esize
    return out


def bntx_entries(blob):
    """name -> {w, h, fmt, block_h, size, mip0} of every picture of a BNTX (the headers only; nothing is decoded or copied;
    mip0 is the offset of the picture's first level in the blob). `blob` may be a memoryview."""
    if blob[:4] != b'BNTX' or blob[0x20:0x24] != b'NX  ':
        raise ParticleError('no BNTX')
    count, info_arr = struct.unpack_from('<IQ', blob, 0x24)
    out = {}
    for i in range(count):
        bi = struct.unpack_from('<Q', blob, info_arr + i * 8)[0]
        fmt, = struct.unpack_from('<I', blob, bi + 0x1C)
        w, h = struct.unpack_from('<II', blob, bi + 0x24)
        layout, = struct.unpack_from('<I', blob, bi + 0x34)
        size, = struct.unpack_from('<I', blob, bi + 0x50)
        name_off, _, ptrs = struct.unpack_from('<QQQ', blob, bi + 0x60)
        mip0 = struct.unpack_from('<Q', blob, ptrs)[0]
        n = struct.unpack_from('<H', blob, name_off)[0]
        name = bytes(blob[name_off + 2:name_off + 2 + n]).decode('utf8', 'replace')
        # 'map': where the sampled red, green, blue and alpha come from (0 nothing, 1 full, 2 to 5 the stored channels)
        out[name] = dict(w=w, h=h, fmt=fmt, block_h=1 << (layout & 7), size=size, mip0=mip0, map=tuple(blob[bi + 0x58:bi + 0x5c]))
    return out


def cell_layout(w, h, cells):
    """(across, down) of a w x h picture that holds `cells` square cells, or None when no cell size gives exactly that."""
    if cells < 1:
        return None
    if cells == 1:
        return (1, 1)         # one cell: the whole picture
    found = []
    for s in range(1, min(w, h) + 1):
        if w % s == 0 and h % s == 0 and (w // s) * (h // s) == cells:
            found.append((w // s, h // s))
    return found[0] if len(found) == 1 else None


def slot_of(block, k, names, infos):
    """One texture slot of an emitter block: {slot, picture, frames, cells, across, down, layout, wrap, repeat} or None for no picture.
    `wrap`: the wrap across and down ('mirror', 'repeat', 'clamp'; None for a number not of the three); `repeat`: how many times the
    picture is drawn across and down (1 or 2)."""
    pic_id = struct.unpack_from('<Q', block, SLOT_ID + SLOT_ID_STEP * k)[0] if len(block) >= SLOT_ID + SLOT_ID_STEP * k + 8 else 0
    name = names.get(pic_id)
    if name is None:
        return None
    o = SLOT_PATTERN + SLOT_PATTERN_STEP * k
    count = int(struct.unpack_from('<f', block, o)[0])
    table = list(struct.unpack_from('<%dI' % TABLE_MAX, block, o + 0x10))
    used = table[:count] if 0 < count <= TABLE_MAX else [0]
    cells = max(used) + 1
    info = infos.get(name)
    w, h = (info['w'], info['h']) if info else (0, 0)
    read_cells = sheet_of(block, k, w, h)
    lay = read_cells or (cell_layout(w, h, cells) if w else None)
    if read_cells:
        cells = read_cells[0] * read_cells[1]
    w_at = SLOT_ID + SLOT_ID_STEP * k + SLOT_WRAP
    wrap = [WRAPS[b] if b < len(WRAPS) else None for b in block[w_at:w_at + 2]] if len(block) >= w_at + 2 else [None, None]
    r_at = SLOT_REPEAT + SLOT_REPEAT_STEP * k
    rep = block[r_at] if len(block) > r_at else 0
    repeat = [1 + (rep & 1), 1 + (rep >> 1 & 1)] if rep <= 3 else [1, 1]
    rest = rest_cell(block, k, count, table) if count <= 1 and lay and lay[0] * lay[1] > 1 else None
    anim = table_play(block, k, count)
    worn = worn_words(block, k, count, table, anim) if k and lay and lay[0] * lay[1] > 1 else None
    return dict(slot=k, picture=name, frames=max(count, 1), cells=cells, **({'rest': rest} if rest else {}), **({'anim': anim} if anim else {}),
                **({'worn': worn} if worn else {}),
                across=lay[0] if lay else None, down=lay[1] if lay else None, layout='read' if read_cells else 'likely' if lay else 'unknown',
                wrap=wrap, repeat=repeat,
                # the frame table, kept where it is not simply the cells one after another (a cell held for some steps)
                **({'table': used} if max(used) and used != list(range(len(used))) else {}))


def worn_words(block, k, count, table, anim):
    """How a sheet worn over the first picture runs, by its own slot's kind (`made.worn_says`): ['held', cell], ['random', among],
    ['table', the entries, once over the life], or `table_play`'s; None where not read."""
    kind = block[SLOT_REPEAT - 4 + SLOT_REPEAT_STEP * k]
    if kind == 0:
        return ['held', 0]
    if kind == 4:
        return rest_cell(block, k, count, table)
    if count == 1:
        return ['held', table[0]]
    if kind == 1 and 1 < count <= TABLE_MAX:
        return ['table', table[:count]]
    return anim


def rest_cell(block, k, count, table):
    """The cell a sheet that plays no table shows, from the slot's kind (PatternAnimType) and NumRandom: ['held', cell] or
    ['random', how many of the first cells]; None where not read (a loop, kinds 2 and 3, with a table to run)."""
    kind = block[SLOT_REPEAT - 4 + SLOT_REPEAT_STEP * k]
    among = int(struct.unpack_from('<f', block, SLOT_PATTERN + SLOT_PATTERN_STEP * k + 8)[0])
    if kind == 4:       # (chance among none: the first cell, a reading)
        return ['random', among] if among > 1 else ['held', 0]
    if kind == 0:
        return ['held', 0]
    if kind in (1, 2) and count == 1:       # a table of one entry: that cell
        return ['held', table[0]]
    if kind == 1:
        return ['held', 0]
    return None


def table_play(block, k, count):
    """How a slot's table runs when not once over the life, from its kind (PatternAnimType) and Frequency (frames an entry):
    ['clamp', frames] (the last entry then held) or ['loop', frames, whether it starts by chance]; None for the others."""
    kind = block[SLOT_REPEAT - 4 + SLOT_REPEAT_STEP * k]
    every = struct.unpack_from('<f', block, SLOT_PATTERN + SLOT_PATTERN_STEP * k + 4)[0]
    if count <= 1 or kind not in (2, 3) or not every > 0:
        return None
    return ['clamp', every] if kind == 2 else ['loop', every, block[SLOT_REPEAT + 3 + SLOT_REPEAT_STEP * k]]


def unnamed(block, names):
    """[(slot, picture id)] of an emitter block's slots whose picture `names` (the file's own table) does not hold: the game
    shares pictures between particle files, and the id is that of one in another file."""
    out = []
    for k in range(SLOTS):
        at = SLOT_ID + SLOT_ID_STEP * k
        pic = struct.unpack_from('<Q', block, at)[0] if len(block) >= at + 8 else 0
        if pic not in (0, 0xFFFFFFFF, 0xFFFFFFFFFFFFFFFF) and pic not in names:
            out.append((k, pic))
    return out


def sheet_of(block, k, w, h):
    """(across, down): the cells slot k divides its picture into (the floats at SLOT_CELLS + SLOT_CELLS_STEP k), or None when they are not
    whole numbers of at least 1 that divide the picture's w x h."""
    at = SLOT_CELLS + SLOT_CELLS_STEP * k
    if not w or len(block) < at + 8:
        return None
    a, d = struct.unpack_from('<2f', block, at)
    if not (1 <= a <= w and 1 <= d <= h and a == int(a) and d == int(d)) or w % int(a) or h % int(d):
        return None
    return int(a), int(d)


def read(d, more=None):
    """{pictures: {name: bntx_entries row}, bntx: (offset, end) of the BNTX in d, emitters: [{set, name, slots: [...],
    unnamed (where it has some)}]}. `more` {picture id: (name, row)} names pictures of other files (`unnamed`): their slots
    are then told with the rest."""
    if d[:4] != b'VFXB':
        raise ParticleError('not VFXB')
    flat = flatten(walk(d, 0x40))
    names = {}
    for s in flat:
        if s['tag'] == 'GTNT':
            names.update(texture_names(d, s))
    grtf = next((s for s in flat if s['tag'] == 'GRTF'), None)
    bntx_at = d.find(b'BNTX', 0x40)
    infos, span = {}, None
    if grtf is not None and bntx_at > 0:
        span = (bntx_at, grtf['at'] + grtf['size'])
        infos = bntx_entries(memoryview(d)[span[0]:span[1]])
    emitters = []
    for es in (s for s in flat if s['tag'] == 'ESET'):
        set_name = cstr(d, es['data'] + 0x10)
        for e in (k for k in flat if k['tag'] == 'EMTR' and es['at'] < k['at'] < es['at'] + es['size']):
            cuts = [k['at'] for k in e['attrs'] + e['kids'] if e['data'] < k['at'] < e['at'] + e['size']]
            block = d[e['data']:min(cuts + [e['at'] + e['size']])]
            lent = {i: name for i, (name, _info) in (more or {}).items() if i not in names}
            sizes = dict({name: info for name, info in (more or {}).values()}, **infos)
            slots = [x for x in (slot_of(block, k, lent | names, sizes) for k in range(SLOTS)) if x]
            emitters.append(dict(set=set_name, name=cstr(d, e['data'] + 0x10), slots=slots))
            if len(block) > SOFT and block[SOFT] == 2:
                emitters[-1]['soft'] = round(struct.unpack_from('<f', block, SOFT_DISTANCE)[0] / 100, 4)
            # 0x908 = 2: the first picture only shifts where the second is read: it is seen by no card.
            if len(block) > 0x908 and block[0x908] == 2 and any(s.get('slot') == 1 for s in slots):
                emitters[-1]['shifts'] = True
            # 0x908 = 2: the program reads the first picture only to shift where the second is read.
            if len(block) > 0x908 and block[0x908] == 2:
                emitters[-1]['first_shifts'] = True
            if len(block) > NEAR and block[NEAR] == 1:
                emitters[-1]['near_fade'] = [round(v / 100, 4) for v in struct.unpack_from('<2f', block, NEAR_AT)]
            elsewhere = unnamed(block, names)
            if elsewhere:
                emitters[-1]['unnamed'] = elsewhere
    return dict(pictures=infos, bntx=span, emitters=emitters)
