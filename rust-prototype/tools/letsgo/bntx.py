"""Minimal BNTX -> PNG (mip 0 only). Tegra block-linear deswizzle + BCn decode."""
import struct, sys, os
import texture2ddecoder as t2d
from PIL import Image

# format type (high byte) -> (block w/h, bytes per block, decoder or None for raw)
FMTS = {
    0x02: (1, 1, 'r8'), 0x05: (1, 2, 'rgb5a1'), 0x07: (1, 2, 'rgb565'), 0x09: (1, 2, 'rg8'), 0x0a: (1, 2, 'r16'), 0x0b: (1, 4, 'rgba8'), 0x0c: (1, 4, 'rgba8'),
    0x1a: (4, 8, t2d.decode_bc1), 
    0x1c: (4, 16, t2d.decode_bc3), 0x1d: (4, 8, t2d.decode_bc4),
    0x1e: (4, 16, t2d.decode_bc5), 0x20: (4, 16, t2d.decode_bc7),
}

def div_up(a, b): return (a + b - 1) // b

def deswizzle(data, wb, hb, bpp, block_h):
    out = bytearray(wb * hb * bpp)
    gobs_w = div_up(wb * bpp, 64)
    for y in range(hb):
        gy = (y // (8 * block_h)) * 512 * block_h * gobs_w + (y % (8 * block_h) // 8) * 512
        ry = ((y % 8) // 2) * 64 + (y % 2) * 16
        for xb in range(wb):
            x = xb * bpp
            a = gy + (x // 64) * 512 * block_h + ((x % 64) // 32) * 256 + ry + ((x % 32) // 16) * 32 + (x % 16)
            o = (y * wb + xb) * bpp
            out[o:o + bpp] = data[a:a + bpp]
    return bytes(out)

def name_at(d, off):
    n = struct.unpack_from('<H', d, off)[0]
    return d[off + 2:off + 2 + n].decode('utf8', 'replace')

def textures(d):
    assert d[:4] == b'BNTX'
    assert d[0x20:0x24] == b'NX  '
    count, info_arr = struct.unpack_from('<IQ', d, 0x24)
    for i in range(count):
        bi = struct.unpack_from('<Q', d, info_arr + i * 8)[0]
        assert d[bi:bi + 4] == b'BRTI', hex(bi)
        mips, = struct.unpack_from('<H', d, bi + 0x16)
        fmt, = struct.unpack_from('<I', d, bi + 0x1C)
        w, h = struct.unpack_from('<II', d, bi + 0x24)
        layout, = struct.unpack_from('<I', d, bi + 0x34)
        size, = struct.unpack_from('<I', d, bi + 0x50)
        name_off, _, ptrs = struct.unpack_from('<QQQ', d, bi + 0x60)
        mip0 = struct.unpack_from('<Q', d, ptrs)[0]
        yield dict(name=name_at(d, name_off), fmt=fmt, w=w, h=h, block_h=1 << (layout & 7),
                   data=d[mip0:mip0 + size], map=tuple(d[bi + 0x58:bi + 0x5c]))

def rgb5a1(lin, w, h):
    """The 16-bit type 0x05 (the format table's R5G5B5A1, 0x501: Let's Go's 32 x 32 item icons) as RGBA bytes: little-endian words, red in the
    low five bits, then green, then blue, alpha in the top bit. Read off the real icons: the Great Ball's top is blue, the Ultra Ball's yellow."""
    out = bytearray(w * h * 4)
    for i in range(w * h):
        v = lin[i * 2] | (lin[i * 2 + 1] << 8)
        out[i * 4:i * 4 + 4] = bytes(((v & 31) * 255 // 31, ((v >> 5) & 31) * 255 // 31, ((v >> 10) & 31) * 255 // 31, 255 if v >> 15 else 0))
    return bytes(out)


def rgb565(lin, w, h):
    """The 16-bit type 0x07 (the format table's R5G6B5): little-endian words, red in the low five bits as the 0x05 type keeps it (a
    reading), green six, blue five; opaque."""
    out = bytearray(w * h * 4)
    for i in range(w * h):
        v = lin[i * 2] | (lin[i * 2 + 1] << 8)
        out[i * 4:i * 4 + 4] = bytes(((v & 31) * 255 // 31, ((v >> 5) & 63) * 255 // 63, (v >> 11) * 255 // 31, 255))
    return bytes(out)


def to_image(t):
    ft = t['fmt'] >> 8
    if ft not in FMTS:
        raise ValueError('unsupported format 0x%x' % t['fmt'])
    bw, bpp, dec = FMTS[ft]
    wb, hb = div_up(t['w'], bw), div_up(t['h'], bw)
    lin = deswizzle(t['data'], wb, hb, bpp, t['block_h'])
    if dec == 'rgba8':
        return Image.frombytes('RGBA', (t['w'], t['h']), lin)
    if dec == 'rgb5a1':
        return Image.frombytes('RGBA', (t['w'], t['h']), rgb5a1(lin, t['w'], t['h']))
    if dec == 'rgb565':
        return Image.frombytes('RGBA', (t['w'], t['h']), rgb565(lin, t['w'], t['h']))
    if dec == 'r8':
        return Image.frombytes('L', (t['w'], t['h']), lin)
    if dec == 'r16':                                    # little-endian: eight bits of it are the upper byte
        return Image.frombytes('L', (t['w'], t['h']), bytes(lin[1::2]))
    if dec == 'rg8':                                    # the two channels as stored, for whoever maps them
        return Image.merge('RGBA', [Image.frombytes('L', (t['w'], t['h']), bytes(lin[0::2])), Image.frombytes('L', (t['w'], t['h']), bytes(lin[1::2])),
                                    Image.new('L', (t['w'], t['h']), 0), Image.new('L', (t['w'], t['h']), 255)])
    raw = dec(lin, wb * 4, hb * 4)
    # texture2ddecoder returns BGRA for every BCn format (checked against reference rips)
    im = Image.frombytes('RGBA', (wb * 4, hb * 4), raw, 'raw', 'BGRA')
    return im.crop((0, 0, t['w'], t['h']))

def written(t):
    """The picture as a maker writes it for the player: a two-channel one by its file's own channel word (`map`: where the sampled red,
    green, blue and alpha come from, 0 nothing, 1 full, 2 to 5 the stored channels), so that what says red, red, red, green is white with
    that alpha. `to_image` is the stored channels, which the particle pictures' makers map themselves."""
    img = to_image(t)
    if FMTS[t['fmt'] >> 8][2] != 'rg8' or 'map' not in t:
        return img
    stored = img.split()
    return Image.merge('RGBA', [Image.new('L', img.size, 255 * c) if c < 2 else stored[c - 2] for c in t['map']])


def put_whole(tmp, dest):
    """Renames a picture written whole to its place. Windows refuses to replace a file another process has open for reading (WinError 5): the parts of a run
    read one folder of pictures and make the same bytes, so the picture already there is the right one and the temp file is dropped."""
    try:
        os.replace(tmp, dest)
    except PermissionError:
        if not os.path.exists(dest):
            raise
        os.remove(tmp)


def export(d, outdir):
    """Every picture of the BNTX `d` as `outdir`/<name>.png; the names written. A picture in a format FMTS does not read is skipped (and
    said); any other error stops the export: a picture that fails to decode or save (a MemoryError among them) is never a skip."""
    os.makedirs(outdir, exist_ok=True)
    names = []
    for t in textures(d):
        if t['fmt'] >> 8 not in FMTS:
            print('  skip', t['name'], hex(t['fmt']), 'unsupported format 0x%x' % t['fmt'])
            continue
        dest = os.path.join(outdir, t['name'] + '.png')
        tmp = '%s.%d.part' % (dest, os.getpid())      # written whole under a temp name, then renamed: a reader of a shared folder never sees half
        written(t).save(tmp, format='PNG')
        put_whole(tmp, dest)
        names.append(t['name'])
    return names


def export_once(blobs, outdir):
    """Export every BNTX in `blobs` into `outdir` unless it already exists, so that several processes asking at once never read
    a folder another is still filling: the pictures are written beside it and the folder appears whole, in one rename."""
    import shutil, uuid
    if os.path.isdir(outdir):
        return
    tmp = '%s.part%s' % (outdir, uuid.uuid4().hex)
    shutil.rmtree(tmp, ignore_errors=True)
    for d in blobs:
        if d[:4] == b'BNTX':
            export(d, tmp)
    os.makedirs(tmp, exist_ok=True)
    try:
        os.rename(tmp, outdir)
    except OSError:
        shutil.rmtree(tmp, ignore_errors=True)
        if not os.path.isdir(outdir):
            raise
