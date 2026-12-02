"""Minimal GFLXPACK (Let's Go .gfpak) reader: list / extract with magic-based extensions."""
import struct, sys, os
import lz4.block

MAGICS = {b'BNTX': '.bntx'}

def read(path):
    d = open(path, 'rb').read()
    assert d[:8] == b'GFLXPACK', path
    ver, _, nfiles, nfolders, info_off, hash_off, folder_off = struct.unpack_from('<IIIIQQQ', d, 8)
    hashes = struct.unpack_from('<%dQ' % nfiles, d, hash_off)
    out = []
    for i in range(nfiles):
        o = info_off + i * 24
        unk, comp, dsize, csize, pad, off = struct.unpack_from('<HHIIIQ', d, o)
        raw = d[off:off + csize]
        if comp == 2:
            data = lz4.block.decompress(raw, uncompressed_size=dsize)
        elif comp == 0:
            data = raw
        else:
            raise ValueError('compression %d in %s' % (comp, path))
        out.append((hashes[i], data))
    return out

def fnv1a64(name):
    """FNV-1a 64 of a file name: the key a pack's folder table stores for each file."""
    h = 0xCBF29CE484222645
    for c in name.encode('utf8'):
        h = ((h ^ c) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h

def name_hashes(path):
    """{FNV-1a 64 of a file's own name: its index in read(path)}, from the pack's folder table (each folder: its
    hash, a count, then per file the name hash and the file's index). A name found in the pack's other files (the
    animation config names its clips' files, e.g. pm0092_00_ba10_waitA01.gfbanm) gives its file by
    out[fnv1a64(name)]. Checked over the 209 Pokemon packs: every hash of every folder is unique within its pack."""
    d = open(path, 'rb').read()
    assert d[:8] == b'GFLXPACK', path
    ver, _, nfiles, nfolders, info_off, hash_off, folder_off = struct.unpack_from('<IIIIQQQ', d, 8)
    out, o = {}, folder_off
    for _ in range(nfolders):
        _, count, _ = struct.unpack_from('<QII', d, o)
        for j in range(count):
            h, index, _ = struct.unpack_from('<QII', d, o + 16 + 16 * j)
            out[h] = index
        o += 16 + 16 * count
    return out

def ext_for(data):
    if data[:4] in MAGICS:
        return MAGICS[data[:4]]
    return '.bin'

if __name__ == '__main__':
    src, dst = sys.argv[1], (sys.argv[2] if len(sys.argv) > 2 else None)
    for i, (h, data) in enumerate(read(src)):
        e = ext_for(data)
        print('%3d %016x %9d %s %s' % (i, h, len(data), e, data[:8].hex()))
        if dst:
            os.makedirs(dst, exist_ok=True)
            open(os.path.join(dst, '%03d_%016x%s' % (i, h, e)), 'wb').write(data)
