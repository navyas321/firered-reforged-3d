"""BL-3124, EB-13: a clip is found by the name the pack's own animation config gives its file, never by its place.
The made-up packs below hold their files in an order that matches no sorted list; the checks over the real packs need
your own Let's Go files (FIRERED_LETSGO_ROMFS) and are skipped without them.
Run: python -m pytest tools/letsgo/test_clip_names.py (or run the file)."""
import os, re, struct, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gfpak, anim_names, gfbanm

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')


class FB:
    """A tiny FlatBuffers writer: tables, vectors of tables and strings, enough for an animation config."""
    def __init__(self):
        self.b = bytearray(4)
        self.patches = []

    def _align(self):
        while len(self.b) % 4:
            self.b.append(0)

    def table(self, nfields):
        self._align()
        vt = len(self.b)
        self.b += struct.pack('<HH', 4 + 2 * nfields, 4 + 4 * nfields) + struct.pack('<%dH' % nfields, *[4 + 4 * k for k in range(nfields)])
        self._align()
        pos = len(self.b)
        self.b += struct.pack('<i', pos - vt) + bytes(4 * nfields)
        return pos

    def vector(self, n):
        self._align()
        pos = len(self.b)
        self.b += struct.pack('<I', n) + bytes(4 * n)
        return pos

    def string(self, s):
        self._align()
        pos = len(self.b)
        raw = s.encode()
        self.b += struct.pack('<I', len(raw)) + raw + b'\x00'
        return pos

    def link(self, at, target):
        assert target > at
        struct.pack_into('<I', self.b, at, target - at)


def config(pairs):
    """An animation config (magic 18 00 00 00 is its root offset, 24) whose field 6 lists (label, file name)."""
    f = FB()
    f.b = bytearray()
    f.b += struct.pack('<I', 0)                      # the root offset; the root's vtable (20 bytes) puts the root at 24
    root = f.table(7)
    assert root == 24
    struct.pack_into('<I', f.b, 0, root)
    lst = f.table(1)
    f.link(root + 4 + 4 * 6, lst)
    vec = f.vector(len(pairs))
    f.link(lst + 4, vec)
    for k, (label, fname) in enumerate(pairs):
        e = f.table(2)
        f.link(vec + 4 + 4 * k, e)
        f.link(e + 4, f.string(label))
        f.link(e + 8, f.string(fname))
    return bytes(f.b)


def pack(files_and_names):
    """A GFLXPACK on disk holding `files_and_names` = [(data, file name or None)] uncompressed, in that order."""
    n = len(files_and_names)
    named = [(gfpak.fnv1a64(nm) if nm else 0x1111 + i, i) for i, (_, nm) in enumerate(files_and_names)]
    head = 8 + 4 * 4 + 8 * 3
    hash_off = head
    folder_off = hash_off + 8 * n
    info_off = folder_off + 16 + 16 * n
    data_off = info_off + 24 * n
    out = bytearray(b'GFLXPACK') + struct.pack('<IIIIQQQ', 0x1000, 0, n, 1, info_off, hash_off, folder_off)
    out += b''.join(struct.pack('<Q', h) for h, _ in named)
    out += struct.pack('<QII', 0xABCD, n, 0xCC) + b''.join(struct.pack('<QII', h, i, 0xCC) for h, i in named)
    pos = data_off
    infos = bytearray()
    for d, _ in files_and_names:
        infos += struct.pack('<HHIIIQ', 9, 0, len(d), len(d), 0, pos)
        pos += len(d)
    out += infos + b''.join(d for d, _ in files_and_names)
    path = os.path.join(tempfile.mkdtemp(), 'made_up.gfpak')
    open(path, 'wb').write(out)
    return path


def test_names_come_from_the_config_not_from_the_order():
    anim = lambda tag: b'\x04\x00\x00\x00' + tag
    path = pack([
        (anim(b'check-clip'), None),                                   # a file no config names
        (config([('ba10_waitA01', 'pm9999_00_ba10_waitA01.gfbanm'),
                 ('ba01_land01', 'pm9999_00_ba01_land01.gfbanm'),
                 ('gone01', 'pm9999_00_gone01.gfbanm')]), None),       # a name whose file is not in the pack
        (anim(b'wait'), 'pm9999_00_ba10_waitA01.gfbanm'),              # sorted, land01 would come first
        (anim(b'land'), 'pm9999_00_ba01_land01.gfbanm'),
    ])
    files = gfpak.read(path)
    got = anim_names.file_indexes(files, gfpak.name_hashes(path))
    assert got == {'ba10_waitA01': 2, 'ba01_land01': 3}, got
    assert files[got['ba10_waitA01']][1].endswith(b'wait')


def test_a_label_that_is_not_the_file_name_does_not_matter():
    path = pack([(config([('i20_walk01', 'pm9999_00_fi20_walk01.gfbanm'), ('run01', 'pm9999_00_fi21_run01.gfbanm')]), None),
                 (b'\x04\x00\x00\x00run', 'pm9999_00_fi21_run01.gfbanm'), (b'\x04\x00\x00\x00walk', 'pm9999_00_fi20_walk01.gfbanm')])
    got = anim_names.file_indexes(gfpak.read(path), gfpak.name_hashes(path))
    assert got == {'fi20_walk01': 2, 'fi21_run01': 1}, got


def test_the_same_entry_in_two_configs_counts_once():
    path = pack([(config([('a', 'pm9999_00_x01.gfbanm')]), None), (config([('a', 'pm9999_00_x01.gfbanm')]), None),
                 (b'\x04\x00\x00\x00x', 'pm9999_00_x01.gfbanm')])
    assert anim_names.file_indexes(gfpak.read(path), gfpak.name_hashes(path)) == {'x01': 2}


def test_clip_name():
    assert anim_names.clip_name('pm0092_00_ba10_waitA01.gfbanm') == 'ba10_waitA01'
    assert anim_names.clip_name('pm0016_00_ba01_jump01.gfbanm') == 'ba01_jump01'
    assert gfpak.fnv1a64('pm0092_00_ba01_land01.gfbanm') == 0x4835798021F744A7


def _packs():
    root = os.path.join(ROMFS, 'bin', 'archive', 'pokemon')
    return root, sorted(f for f in os.listdir(root) if f.endswith('.gfpak'))


def test_real_packs_every_config_entry_has_its_file():
    if not ROMFS:
        return
    root, packs = _packs()
    assert len(packs) == 209
    for f in packs:
        path = os.path.join(root, f)
        files, hashes = gfpak.read(path), gfpak.name_hashes(path)
        assert len(hashes) == len(files), f + ': folder hashes not one per file'
        entries = anim_names.config_entries(files)
        assert entries, f
        assert all(gfpak.fnv1a64(n) in hashes for _, n in entries), f
        named = set(anim_names.file_indexes(files, hashes).values())
        unnamed = [i for i, (_, d) in enumerate(files) if d[:4] in (b'\x04\x00\x00\x00', b'\x14\x00\x00\x00') and i not in named]
        assert len(unnamed) <= 2, (f, unnamed)


# The 19 kinds whose exported clips the position rule got wrong, with the frame count of their battle wait by name.
FIXED_IDLE = {10: 51, 11: 61, 12: 65, 13: 61, 14: 76, 15: 41, 44: 39, 48: 61, 68: 41, 89: 81, 92: 65, 100: 61,
              109: 61, 120: 61, 121: 58, 122: 77, 132: 61, 140: 61, 141: 37}


def test_real_packs_battle_wait_by_name():
    if not ROMFS:
        return
    root, _ = _packs()
    for dex in range(1, 152):
        path = os.path.join(root, 'pm%04d_00.gfpak' % dex)
        named = anim_names.resolve(gfpak.read(path), gfpak.name_hashes(path))
        idle = anim_names.pick(named, 'ba10_waitA', 'ba10_wait', 'fi01_wait')
        assert idle is not None, dex
        if dex in FIXED_IDLE:
            assert idle['frames'] == FIXED_IDLE[dex], (dex, idle['frames'])


if __name__ == '__main__':
    for k, v in list(globals().items()):
        if k.startswith('test_'):
            v()
            print('ok', k)
