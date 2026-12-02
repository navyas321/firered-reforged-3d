#!/usr/bin/env python3
"""Makes fonts/fr3d-signs-medium.ttf and fonts/fr3d-signs-bold.ttf: this project's own tiny fonts, each with ONE glyph, the
Poke Dollar sign, at the private-use code point U+E000 (BL-3245).

Plain Python, no dependency: it reads the bundled Poppins file of the same weight (unitsPerEm, vertical metrics, the capital
P's advance, bounding box, stem and bowl) and writes the TrueType tables itself (head, hhea, maxp, OS/2, hmtx, cmap, loca,
glyf, name, post). The outline is drawn here, nothing is copied from another font file: a P that has the measured cap height,
stem width, bowl and advance of Poppins' own P, so it sits in a line of Poppins as its own letter, and FireRed's two bars as
FireRed draws them (reference/pokefirered/graphics/fonts/latin_normal.png, glyph 0xB7, a 10 pixel tall P: the bowl on the top
half, two one-pixel bars across the stem below it with a one pixel gap, each reaching one pixel left of the stem and as far
right as the bowl).

    python tools/make_signs_font.py            write the two fonts
    python tools/make_signs_font.py --check    exit 1 when the checked-in files are not what this script makes

The fonts' licence is the repository's (LICENSING.md); the name table says so.
"""
import math
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
FONTS = os.path.join(os.path.dirname(HERE), "fonts")
SIGN = 0xE000
WEIGHTS = [("Medium", 500, "Poppins-Medium.ttf", "fr3d-signs-medium.ttf"), ("Bold", 700, "Poppins-Bold.ttf", "fr3d-signs-bold.ttf")]


# ---- reading Poppins ----------------------------------------------------------------------------------------------------
def tables(data):
    n = struct.unpack(">H", data[4:6])[0]
    out = {}
    for i in range(n):
        tag, _, off, length = struct.unpack(">4sIII", data[12 + 16 * i:28 + 16 * i])
        out[tag.decode("latin1")] = data[off:off + length]
    return out


def glyph_index(cmap, code):
    n = struct.unpack(">H", cmap[2:4])[0]
    for i in range(n):
        pid, eid, off = struct.unpack(">HHI", cmap[4 + 8 * i:12 + 8 * i])
        fmt = struct.unpack(">H", cmap[off:off + 2])[0]
        if fmt == 4:
            segs = struct.unpack(">H", cmap[off + 6:off + 8])[0] // 2
            base = off + 14
            ends = struct.unpack(">%dH" % segs, cmap[base:base + 2 * segs])
            starts = struct.unpack(">%dH" % segs, cmap[base + 2 * segs + 2:base + 4 * segs + 2])
            deltas = struct.unpack(">%dh" % segs, cmap[base + 4 * segs + 2:base + 6 * segs + 2])
            ro_at = base + 6 * segs + 2
            ranges = struct.unpack(">%dH" % segs, cmap[ro_at:ro_at + 2 * segs])
            for s in range(segs):
                if starts[s] <= code <= ends[s]:
                    if ranges[s] == 0:
                        return (code + deltas[s]) & 0xFFFF
                    at = ro_at + 2 * s + ranges[s] + 2 * (code - starts[s])
                    g = struct.unpack(">H", cmap[at:at + 2])[0]
                    return (g + deltas[s]) & 0xFFFF if g else 0
        elif fmt == 12:
            groups = struct.unpack(">I", cmap[off + 12:off + 16])[0]
            for g in range(groups):
                s, e, gi = struct.unpack(">III", cmap[off + 16 + 12 * g:off + 28 + 12 * g])
                if s <= code <= e:
                    return gi + code - s
    raise SystemExit("no glyph for %#x" % code)


def simple_glyph(glyf, loca, long_loca, index):
    if long_loca:
        a, b = struct.unpack(">II", loca[4 * index:4 * index + 8])
    else:
        a, b = (v * 2 for v in struct.unpack(">HH", loca[2 * index:2 * index + 4]))
    g = glyf[a:b]
    contours = struct.unpack(">h", g[:2])[0]
    if contours <= 0:
        raise SystemExit("the capital P is not a simple glyph")
    bbox = struct.unpack(">4h", g[2:10])
    ends = struct.unpack(">%dH" % contours, g[10:10 + 2 * contours])
    pos = 10 + 2 * contours
    ilen = struct.unpack(">H", g[pos:pos + 2])[0]
    pos += 2 + ilen
    count = ends[-1] + 1
    flags = []
    while len(flags) < count:
        f = g[pos]
        pos += 1
        flags.append(f)
        if f & 8:
            flags.extend([f] * g[pos])
            pos += 1
    xs, ys, v = [], [], 0
    for f in flags:
        if f & 2:
            d = g[pos]
            pos += 1
            v += d if f & 16 else -d
        elif not f & 16:
            v += struct.unpack(">h", g[pos:pos + 2])[0]
            pos += 2
        xs.append(v)
    v = 0
    for f in flags:
        if f & 4:
            d = g[pos]
            pos += 1
            v += d if f & 32 else -d
        elif not f & 32:
            v += struct.unpack(">h", g[pos:pos + 2])[0]
            pos += 2
        ys.append(v)
    out, start = [], 0
    for e in ends:
        out.append(list(zip(xs[start:e + 1], ys[start:e + 1])))
        start = e + 1
    return bbox, out


def measure(poppins):
    t = tables(poppins)
    head, hhea, maxp, os2 = t["head"], t["hhea"], t["maxp"], t["OS/2"]
    upm = struct.unpack(">H", head[18:20])[0]
    long_loca = struct.unpack(">h", head[50:52])[0] == 1
    gi = glyph_index(t["cmap"], ord("P"))
    n_h = struct.unpack(">H", hhea[34:36])[0]
    advance = struct.unpack(">H", t["hmtx"][4 * min(gi, n_h - 1):4 * min(gi, n_h - 1) + 2])[0]
    bbox, contours = simple_glyph(t["glyf"], t["loca"], long_loca, gi)
    box = lambda c: (min(p[0] for p in c), min(p[1] for p in c), max(p[0] for p in c), max(p[1] for p in c))
    boxes = sorted((box(c) for c in contours), key=lambda b: -(b[2] - b[0]) * (b[3] - b[1]))
    outer, counter = boxes[0], boxes[1]
    return {
        "upm": upm,
        "advance": advance,
        "outer": outer,
        "counter": counter,
        "stem": counter[0] - outer[0],
        "ascent": struct.unpack(">h", hhea[4:6])[0],
        "descent": struct.unpack(">h", hhea[6:8])[0],
        "line_gap": struct.unpack(">h", hhea[8:10])[0],
        "typo": struct.unpack(">hhh", os2[68:74]),
        "win": struct.unpack(">HH", os2[74:78]),
        "x_height": struct.unpack(">h", os2[86:88])[0] if len(os2) >= 90 else 0,
        "cap_height": struct.unpack(">h", os2[88:90])[0] if len(os2) >= 90 else outer[3],
    }


# ---- drawing the sign ---------------------------------------------------------------------------------------------------
def arc(cx, cy, r, a0, a1):
    """On and off curve points of a circular arc from angle a0 to a1 (degrees, counter-clockwise), quarter or less per quad
    pair: returns the points after the start point, as (x, y, on_curve)."""
    pts = []
    steps = max(1, int(math.ceil(abs(a1 - a0) / 45.0)))
    step = (a1 - a0) / steps
    for i in range(steps):
        s = math.radians(a0 + i * step)
        e = math.radians(a0 + (i + 1) * step)
        half = (e - s) / 2
        k = r / math.cos(half)
        m = (s + e) / 2
        pts.append((cx + k * math.cos(m), cy + k * math.sin(m), False))
        pts.append((cx + r * math.cos(e), cy + r * math.sin(e), True))
    return pts


def design(m):
    """The sign's contours in font units: (list of (x, y, on)), clockwise for ink, counter-clockwise for the counter."""
    (xl, _, xr, cap), (cx0, cy0, cx1, cy1) = m["outer"], m["counter"]
    stem = m["stem"]
    # The bowl is FireRed's: the top half of the letter, so the two bars fit under it on the stem; its stroke is Poppins' own.
    top_stroke = cap - cy1
    bowl_bottom = 0.5 * cap
    cy1 = cap - top_stroke
    cy0 = bowl_bottom + top_stroke
    big = (cap - bowl_bottom) / 2.0
    small = (cy1 - cy0) / 2.0
    ink = []
    # Outer: top edge, the bowl's round right end, back along the bottom of the bowl, down the stem, up its left side.
    ink.append((xl, cap, True))
    ink.append((xr - big, cap, True))
    ink += arc(xr - big, cap - big, big, 90, -90)
    ink.append((xl + stem, bowl_bottom, True))
    ink.append((xl + stem, 0, True))
    ink.append((xl, 0, True))
    counter = [(cx0, cy1, True), (cx0, cy0, True), (cx1 - small, cy0, True)]
    counter += arc(cx1 - small, cy0 + small, small, -90, 90)
    # FireRed's two bars: 0.11 of the cap height thick with 0.11 between, the lower one 0.10 above the baseline, each one bar
    # thickness left of the stem and as far right as the bowl.
    thick = 0.11 * cap
    low = 0.08 * cap
    room = bowl_bottom - 0.5 * thick
    if low + 3 * thick > room:
        # Poppins' bowl comes lower than FireRed's: the bars and their gaps get thinner, never below 0.085 of the cap height.
        low = 0.07 * cap
        thick = (room - low) / 3.0
        if thick < 0.085 * cap:
            raise SystemExit("no room for two bars under the bowl (%.3f of the cap height)" % (thick / cap))
    ext = min(0.10 * cap, xl * 0.9)
    bars = []
    for y0 in (low, low + 2 * thick):
        bars.append([(xl - ext, y0 + thick, True), (xr, y0 + thick, True), (xr, y0, True), (xl - ext, y0, True)])
    return [ink, counter] + bars


def rounded(contours):
    out = []
    for c in contours:
        out.append([(int(round(x)), int(round(y)), on) for x, y, on in c])
    return out


def glyph_bytes(contours):
    pts = [p for c in contours for p in c]
    xs = [p[0] for p in pts]
    ys = [p[1] for p in pts]
    ends, n = [], 0
    for c in contours:
        n += len(c)
        ends.append(n - 1)
    b = struct.pack(">hhhhh", len(contours), min(xs), min(ys), max(xs), max(ys))
    b += struct.pack(">%dH" % len(ends), *ends) + struct.pack(">H", 0)
    b += bytes(1 if p[2] else 0 for p in pts)
    prev = 0
    for x in xs:
        b += struct.pack(">h", x - prev)
        prev = x
    prev = 0
    for y in ys:
        b += struct.pack(">h", y - prev)
        prev = y
    if len(b) % 2:
        b += b"\0"
    return b, (min(xs), min(ys), max(xs), max(ys))


# ---- writing the font -----------------------------------------------------------------------------------------------------
def checksum(b):
    b = b + b"\0" * (-len(b) % 4)
    return sum(struct.unpack(">%dI" % (len(b) // 4), b)) & 0xFFFFFFFF


def utf16(s):
    return s.encode("utf-16-be")


def name_table(weight_name, family):
    full = "%s %s" % (family, weight_name)
    records = [
        (0, "Made by tools/make_signs_font.py for FireRed Reforged 3D. Licensed as the repository (see LICENSING.md)."),
        (1, full),
        (2, "Regular" if weight_name != "Bold" else "Bold"),
        (3, "FR3D-Signs-%s-1.0" % weight_name),
        (4, full),
        (5, "Version 1.000"),
        (6, "FR3DSigns-%s" % weight_name),
        (16, family),
        (17, weight_name),
    ]
    strings, entries, off = b"", b"", 0
    for nid, s in records:
        enc = utf16(s)
        entries += struct.pack(">HHHHHH", 3, 1, 0x409, nid, len(enc), off)
        strings += enc
        off += len(enc)
    return struct.pack(">HHH", 0, len(records), 6 + 12 * len(records)) + entries + strings


def build(weight_name, weight_class, m):
    upm = m["upm"]
    contours = rounded(design(m))
    glyph, (x_min, y_min, x_max, y_max) = glyph_bytes(contours)
    advance = m["advance"]
    notdef = b""
    glyf = notdef + glyph
    loca = struct.pack(">III", 0, 0, len(glyf))
    head = struct.pack(">IIIIHHqqhhhhHHhhh", 0x00010000, 0x00010000, 0, 0x5F0F3CF5, 0x000B, upm, 0, 0, x_min, y_min, x_max, y_max,
                       1 if weight_name == "Bold" else 0, 8, 2, 1, 0)
    hhea = struct.pack(">IhhhHhhhhhhhhhhhH", 0x00010000, m["ascent"], m["descent"], m["line_gap"], advance, x_min, 0,
                       x_max, 1, 0, 0, 0, 0, 0, 0, 0, 2)
    maxp = struct.pack(">IHHHHHHHHHHHHHH", 0x00010000, 2, len(contours) and sum(len(c) for c in contours), len(contours), 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0)
    sel = 0x20 if weight_name == "Bold" else 0x40
    os2 = struct.pack(">HhHHH", 4, advance, weight_class, 5, 0) + struct.pack(">8h", *([0] * 8)) + struct.pack(">hhh", 0, 0, 0)
    os2 += bytes(10) + struct.pack(">IIII", 0, 1 << 28, 0, 0) + b"FR3D" + struct.pack(">HHH", sel, SIGN, SIGN)
    os2 += struct.pack(">hhh", *m["typo"]) + struct.pack(">HH", *m["win"]) + struct.pack(">II", 0, 0)
    os2 += struct.pack(">hhHHH", m["x_height"], m["cap_height"], 0, 0x20, 0)
    assert len(os2) == 96, len(os2)
    hmtx = struct.pack(">HhHh", 0, 0, advance, x_min)
    # cmap: one format 4 subtable for the Windows Unicode BMP: U+E000 -> glyph 1.
    sub = struct.pack(">HHHHHHH", 4, 32, 0, 4, 4, 1, 0) + struct.pack(">HH", SIGN, 0xFFFF) + struct.pack(">H", 0)
    sub += struct.pack(">HH", SIGN, 0xFFFF) + struct.pack(">HH", (1 - SIGN) & 0xFFFF, 1) + struct.pack(">HH", 0, 0)
    assert len(sub) == 32
    cmap = struct.pack(">HH", 0, 1) + struct.pack(">HHI", 3, 1, 12) + sub
    post = struct.pack(">IIhhIIIII", 0x00030000, 0, -100, 50, 0, 0, 0, 0, 0)
    t = {"OS/2": os2, "cmap": cmap, "glyf": glyf, "head": head, "hhea": hhea, "hmtx": hmtx, "loca": loca, "maxp": maxp,
         "name": name_table(weight_name, "FR3D Signs"), "post": post}
    order = sorted(t)
    n = len(order)
    search = 16 * (1 << (n.bit_length() - 1))
    out = struct.pack(">IHHHH", 0x00010000, n, search, n.bit_length() - 1, n * 16 - search)
    off = 12 + 16 * n
    blobs = b""
    for tag in order:
        data = t[tag]
        out += struct.pack(">4sIII", tag.encode(), checksum(data), off + len(blobs), len(data))
        blobs += data + b"\0" * (-len(data) % 4)
    font = bytearray(out + blobs)
    # head.checkSumAdjustment
    head_at = font.index(head[:12]) if False else None
    for i in range(n):
        tag, _, o, _ = struct.unpack(">4sIII", font[12 + 16 * i:28 + 16 * i])
        if tag == b"head":
            head_at = o
    struct.pack_into(">I", font, head_at + 8, (0xB1B0AFBA - checksum(bytes(font))) & 0xFFFFFFFF)
    return bytes(font)


def main():
    check = "--check" in sys.argv
    bad = False
    for name, weight, poppins, target in WEIGHTS:
        with open(os.path.join(FONTS, poppins), "rb") as f:
            m = measure(f.read())
        font = build(name, weight, m)
        path = os.path.join(FONTS, target)
        if check:
            have = open(path, "rb").read() if os.path.exists(path) else b""
            if have != font:
                print("STALE: %s is not what tools/make_signs_font.py makes" % target)
                bad = True
        else:
            with open(path, "wb") as f:
                f.write(font)
            print("wrote %s (%d bytes); measured %s" % (target, len(font), {k: m[k] for k in ("upm", "advance", "outer", "counter", "stem")}))
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
