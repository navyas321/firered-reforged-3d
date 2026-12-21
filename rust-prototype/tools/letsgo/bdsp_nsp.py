"""Reads files of Brilliant Diamond's RomFS straight out of the player's two game files (the .nsp of the game and of its update), in place:
no copy of the program files, no unpacked game (the 12 GB and the ten minutes hactool needs), only the ranges of the files asked for.
(Review of D-1291, proposal 1.)

What an NSP is, what is done here (the pieces hactool does):
  1. NSP = PFS0: a table of names, offsets, sizes. The ticket (.tik) gives the title key; the program NCA is the largest non-.cnmt .nca.
  2. NCA: a 0xC00 header encrypted AES-128-XTS (Nintendo's tweak: the sector number big-endian) with the keys file's `header_key`.
     It names the key generation, the rights id, and up to four sections, each with a 0x200 header.
  3. The title key in the ticket is encrypted with `titlekek_<generation - 1>` (AES-ECB); it is the section key.
  4. The RomFS section of the game is AES-128-CTR: counter = the section's 8 bytes (reversed) then the section's absolute offset / 16.
     The RomFS section of the update is a BKTR: a patch over the game's. Two bucket trees (relocation: which range of the patched section comes
     from the game's section or from the update's; subsection: the counter generation of each range of the update's data), and its data is
     AES-CTR with that generation in bytes 4..8 of the counter.
  5. The RomFS section holds an IVFC hash tree; the last level is the RomFS: a header of tables, then directories and files.
Everything is read with ranged reads; keys are held in memory and are never written, printed or put in a message.
AES is Windows' own bcrypt.dll through ctypes (Setup runs on Windows only and ships no crypto package: nothing to download).

usage: python -I tools/letsgo/bdsp_nsp.py <game.nsp> <prod.keys> [--update <update.nsp>] [list <prefix> | cat <path> <out file>]
"""
import ctypes
import os
import struct
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_romfs

MEDIA = 0x200
NODE = 0x4000


class NspError(Exception):
    pass


# ---------------------------------------------------------------- AES (CNG)

_bcrypt = None


def _cng():
    global _bcrypt
    if _bcrypt is None:
        if os.name != 'nt':
            raise NspError('reading the game files in place needs Windows')
        _bcrypt = ctypes.WinDLL('bcrypt')
        for name in ('BCryptOpenAlgorithmProvider', 'BCryptSetProperty', 'BCryptGenerateSymmetricKey', 'BCryptEncrypt', 'BCryptDecrypt', 'BCryptDestroyKey'):
            getattr(_bcrypt, name).restype = ctypes.c_long
    return _bcrypt


class Ecb:
    """AES-128 in ECB mode over whole blocks."""

    def __init__(self, key):
        if len(key) != 16:
            raise NspError('a key of the wrong length')
        b = _cng()
        self._alg = ctypes.c_void_p()
        if b.BCryptOpenAlgorithmProvider(ctypes.byref(self._alg), 'AES', None, 0):
            raise NspError('the system AES is not available')
        mode = ctypes.create_unicode_buffer('ChainingModeECB')
        if b.BCryptSetProperty(self._alg, 'ChainingMode', mode, ctypes.sizeof(mode), 0):
            raise NspError('the system AES refused ECB')
        self._key = ctypes.c_void_p()
        if b.BCryptGenerateSymmetricKey(self._alg, ctypes.byref(self._key), None, 0, bytes(key), 16, 0):
            raise NspError('the system AES refused a key')

    def _run(self, fn, data):
        if len(data) % 16:
            raise NspError('AES works on whole blocks')
        out = ctypes.create_string_buffer(len(data))
        done = ctypes.c_ulong()
        if fn(self._key, bytes(data), len(data), None, None, 0, out, len(data), ctypes.byref(done), 0):
            raise NspError('the system AES failed')
        return out.raw[:done.value]

    def encrypt(self, data):
        return self._run(_cng().BCryptEncrypt, data)

    def decrypt(self, data):
        return self._run(_cng().BCryptDecrypt, data)

    def __del__(self):
        try:
            b = _cng()
            b.BCryptDestroyKey(self._key)
        except Exception:
            pass


def _gf_double(t):
    """XTS: the tweak (16 bytes, little-endian number) times x in GF(2^128)."""
    n = int.from_bytes(t, 'little')
    n <<= 1
    if n >> 128:
        n = (n & ((1 << 128) - 1)) ^ 0x87
    return n.to_bytes(16, 'little')


def xts(data, key32, first_sector, sector=MEDIA, decrypt=True):
    """AES-128-XTS with Nintendo's tweak (the sector number big-endian), sectors of `sector` bytes counting from `first_sector`."""
    k1, k2 = Ecb(key32[:16]), Ecb(key32[16:])
    out = bytearray()
    for s in range(len(data) // sector):
        t = k2.encrypt((first_sector + s).to_bytes(16, 'big'))
        blocks = bytearray()
        tweaks = []
        for _ in range(sector // 16):
            tweaks.append(t)
            t = _gf_double(t)
        raw = np.frombuffer(data, np.uint8, sector, s * sector).reshape(-1, 16)
        tw = np.frombuffer(b''.join(tweaks), np.uint8).reshape(-1, 16)
        x = (raw ^ tw).tobytes()
        y = k1.decrypt(x) if decrypt else k1.encrypt(x)
        blocks = (np.frombuffer(y, np.uint8).reshape(-1, 16) ^ tw).tobytes()
        out += blocks
    return bytes(out)


def ctr_xor(key, prefix8, generation, first_offset, data):
    """AES-128-CTR over `data` that starts at absolute offset `first_offset` of the NCA: counter = prefix8 (8 bytes), then the 64-bit big-endian
    (offset / 16); with a generation (BKTR data) its 4 bytes big-endian replace bytes 4..8 of the prefix."""
    if not data:
        return b''
    head = first_offset % 16
    first_block = first_offset // 16
    n = (head + len(data) + 15) // 16
    blocks = np.zeros((n, 16), np.uint8)
    pre = bytearray(prefix8)
    if generation is not None:
        pre[4:8] = generation.to_bytes(4, 'big')
    blocks[:, :8] = np.frombuffer(bytes(pre), np.uint8)
    blocks[:, 8:] = (first_block + np.arange(n, dtype=np.uint64)).astype('>u8').view(np.uint8).reshape(n, 8)
    stream = np.frombuffer(key.encrypt(blocks.tobytes()), np.uint8)[head:head + len(data)]
    return (np.frombuffer(data, np.uint8) ^ stream).tobytes()


# ---------------------------------------------------------------- keys, containers

def read_keys(path):
    """{name: bytes} from a prod.keys file; values are not logged anywhere."""
    keys = {}
    try:
        text = open(path, encoding='utf-8', errors='replace').read()
    except OSError:
        raise NspError('the keys file can\'t be read')
    for line in text.splitlines():
        if '=' in line:
            name, _, value = line.partition('=')
            value = value.strip()
            try:
                keys[name.strip()] = bytes.fromhex(value)
            except ValueError:
                pass
    return keys


class Pfs0:
    """An NSP's table: {name: (absolute offset, size)}, read in place."""

    def __init__(self, path):
        self.path = path
        try:
            with open(path, 'rb') as f:
                head = f.read(16)
                if head[:4] != b'PFS0':
                    raise NspError('this is not a Switch game file (.nsp)')
                count, strsize = struct.unpack_from('<II', head, 4)
                if count == 0 or count > 4096 or strsize > 1 << 20:
                    raise NspError('this is not a Switch game file (.nsp), or it is damaged')
                table = f.read(24 * count)
                names = f.read(strsize)
        except OSError:
            raise NspError('a game file can\'t be read: is it on a drive that\'s still connected?')
        data = 16 + 24 * count + strsize
        self.files = {}
        for i in range(count):
            off, size, noff = struct.unpack_from('<QQI', table, 24 * i)
            end = names.find(b'\0', noff)
            self.files[names[noff:end if end >= 0 else len(names)].decode('utf-8', 'replace')] = (data + off, size)

    def read(self, name, off=0, size=None):
        start, total = self.files[name]
        size = total - off if size is None else size
        with open(self.path, 'rb') as f:
            f.seek(start + off)
            return f.read(size)

    def program_nca(self):
        ncas = [n for n in self.files if n.endswith('.nca') and not n.endswith('.cnmt.nca')]
        tik = [n for n in self.files if n.endswith('.tik')]
        if len(tik) != 1 or not ncas:
            raise NspError('not a standard game file of one title')
        return max(ncas, key=lambda n: self.files[n][1]), tik[0]


# ---------------------------------------------------------------- bucket trees (BKTR)

def bucket_entries(raw, count, size):
    """The entries (as tuples of `size` bytes' fields) of a bucket tree stored as raw: an offset node, then buckets of 0x4000 bytes each holding a
    header (index, count, end offset) and its entries."""
    nodes = struct.unpack_from('<i', raw, 4)[0]
    out = []
    for b in range(nodes):
        base = NODE * (1 + b)
        n = struct.unpack_from('<i', raw, base + 4)[0]
        for e in range(n):
            out.append(raw[base + 0x10 + e * size:base + 0x10 + (e + 1) * size])
    if len(out) != count:
        raise NspError('a patch table in the update does not hold the count it says')
    return out


class Section:
    """One NCA section: reads its plain bytes by section offset."""

    def __init__(self, nsp, nca_name, key, fs_index, header, fs_header):
        self.nsp, self.nca_name, self.key = nsp, nca_name, key
        start, end = struct.unpack_from('<II', header, 0x240 + 0x10 * fs_index)
        self.start, self.end = start * MEDIA, end * MEDIA
        self.enc = fs_header[4]
        self.prefix = bytes(reversed(fs_header[0x140:0x148]))
        self.fs = fs_header
        if self.enc not in (3, 4):
            raise NspError('a section with an encryption this reader does not know (%d)' % self.enc)

    def raw(self, off, size):
        return self.nsp.read(self.nca_name, self.start + off, size)

    def plain(self, off, size, generation=None):
        return ctr_xor(self.key, self.prefix, generation, self.start + off, self.raw(off, size))


class Nca:
    def __init__(self, nsp, keys):
        self.nsp = nsp
        name, tik = nsp.program_nca()
        self.name = name
        if 'header_key' not in keys:
            raise NspError('the keys file has no header key')
        head = xts(nsp.read(name, 0, 0xC00), keys['header_key'], 0)
        if head[0x200:0x204] != b'NCA3':
            raise NspError('this content file is not one this reader knows (or the keys are not the ones of this game)')
        gen = max(head[0x206], head[0x220])
        gen = gen - 1 if gen else 0
        rights = head[0x230:0x240]
        if not any(rights):
            raise NspError('a content file without a title key is not supported')
        rights_hex, enc_key = bdsp_romfs.ticket_keys(nsp.read(tik))
        if bytes.fromhex(rights_hex) != rights:
            raise NspError('the ticket is not the one of this content file')
        kek = keys.get('titlekek_%02x' % gen)
        if kek is None:
            raise NspError('the keys file has no key for generation %d' % (gen + 1))
        self.key = Ecb(Ecb(kek).decrypt(bytes.fromhex(enc_key)))
        self.head = head
        self.sections = {}
        for i in range(4):
            s, e = struct.unpack_from('<II', head, 0x240 + 0x10 * i)
            if e > s:
                self.sections[i] = Section(nsp, name, self.key, i, head, head[0x400 + 0x200 * i:0x600 + 0x200 * i])

    def romfs_section(self):
        """The section that holds the RomFS: the one with the IVFC header."""
        for i, s in sorted(self.sections.items()):
            if s.fs[2] == 0 and s.fs[8:12] == b'IVFC':
                return s
        raise NspError('no RomFS in this content file')


class Storage:
    """Bytes of a RomFS section's virtual space: read(offset, size)."""

    def read(self, off, size):
        raise NotImplementedError


class Plain(Storage):
    def __init__(self, section):
        self.s = section

    def read(self, off, size):
        return self.s.plain(off, size)


class Patched(Storage):
    """The update's section over the game's (BKTR)."""

    def __init__(self, upd, base):
        self.upd, self.base = upd, base
        fs = upd.fs
        rel_off, rel_size = struct.unpack_from('<QQ', fs, 0x100)
        sub_off, sub_size = struct.unpack_from('<QQ', fs, 0x120)
        rel_count = struct.unpack_from('<i', fs, 0x110 + 8)[0]
        sub_count = struct.unpack_from('<i', fs, 0x130 + 8)[0]
        if fs[0x110:0x114] != b'BKTR' or fs[0x130:0x134] != b'BKTR':
            raise NspError('the update does not hold the patch tables this reader knows')
        rel = bucket_entries(upd.plain(rel_off, rel_size), rel_count, 0x14)
        sub = bucket_entries(upd.plain(sub_off, sub_size), sub_count, 0x10)
        self.rel = sorted((struct.unpack_from('<qqi', e) for e in rel))
        self.sub = sorted((struct.unpack_from('<qxxxxI', e)[0], struct.unpack_from('<I', e, 12)[0]) for e in sub)
        self.rel_starts = [r[0] for r in self.rel]
        self.sub_starts = [s[0] for s in self.sub]
        self.end = rel_off if self.rel else 0

    def _entry(self, table, starts, off):
        import bisect
        i = bisect.bisect_right(starts, off) - 1
        if i < 0:
            raise NspError('an offset before the first range of a patch table')
        return i

    def read(self, off, size):
        out = bytearray()
        while size > 0:
            i = self._entry(self.rel, self.rel_starts, off)
            virt, phys, which = self.rel[i]
            limit = self.rel[i + 1][0] if i + 1 < len(self.rel) else off + size
            take = min(size, limit - off)
            p = phys + (off - virt)
            if which == 0:
                out += self.base.read(p, take)
            else:
                out += self._patch(p, take)
            off += take
            size -= take
        return bytes(out)

    def _patch(self, p, size):
        out = bytearray()
        while size > 0:
            j = self._entry(self.sub, self.sub_starts, p)
            limit = self.sub[j + 1][0] if j + 1 < len(self.sub) else p + size
            take = min(size, limit - p)
            out += self.upd.plain(p, take, generation=self.sub[j][1])
            p += take
            size -= take
        return bytes(out)


# ---------------------------------------------------------------- RomFS

class RomFs:
    """The RomFS of the game (with its update over it): list(), read(path)."""

    def __init__(self, storage, section):
        fs = section.fs
        n = struct.unpack_from('<I', fs, 8 + 0xC)[0]            # the number of levels (the last but one is the RomFS)
        if n < 3 or n > 7:
            raise NspError('an IVFC header this reader does not know')
        off = struct.unpack_from('<Q', fs, 8 + 0x10 + 0x18 * (n - 2))[0]
        self.st = storage
        self.base = off
        h = storage.read(off, 0x50)
        (hsize, dh_off, dh_size, dm_off, dm_size, fh_off, fh_size, fm_off, fm_size, data_off) = struct.unpack_from('<10Q', h, 0)
        if hsize != 0x50:
            raise NspError('a RomFS header this reader does not know')
        self.data_off = data_off
        dirs = storage.read(off + dm_off, dm_size)
        files = storage.read(off + fm_off, fm_size)
        self.files = {}
        self._walk(dirs, files, 0, '')

    def _walk(self, dirs, files, d, prefix):
        parent, sibling, child_dir, child_file, hsib, nlen = struct.unpack_from('<6I', dirs, d)
        name = dirs[d + 24:d + 24 + nlen].decode('utf-8', 'replace')
        here = prefix + (name + '/' if name else '')
        f = child_file
        while f != 0xFFFFFFFF:
            fp, fs_, off, size, fh, fn = struct.unpack_from('<IIQQII', files, f)
            self.files[here + files[f + 32:f + 32 + fn].decode('utf-8', 'replace')] = (off, size)
            f = fs_
        c = child_dir
        while c != 0xFFFFFFFF:
            self._walk(dirs, files, c, here)
            c = struct.unpack_from('<I', dirs, c + 4)[0]

    def materialize(self, paths, folder):
        """Writes just these files under `folder`, at their RomFS paths; returns the bytes written."""
        total = 0
        for path in paths:
            body = self.read(path)
            dest = os.path.join(folder, *path.split('/'))
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            with open(dest, 'wb') as f:
                f.write(body)
            total += len(body)
        return total

    def close(self):
        """Nothing stays open between reads: here for the day it does."""

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()

    def list(self, prefix=''):
        return sorted(p for p in self.files if p.startswith(prefix))

    def size(self, path):
        return self.files[path][1]

    def read(self, path):
        try:
            off, size = self.files[path]
        except KeyError:
            raise NspError('no such file in the game: %s' % path)
        return self.st.read(self.base + self.data_off + off, size)


def open_game(game_nsp, keys_path, update_nsp=None):
    """The game's RomFS, the update over it when given."""
    keys = read_keys(keys_path)
    base = Nca(Pfs0(game_nsp), keys)
    b_sec = base.romfs_section()
    if update_nsp is None:
        return RomFs(Plain(b_sec), b_sec)
    upd = Nca(Pfs0(update_nsp), keys)
    u_sec = upd.romfs_section()
    return RomFs(Patched(u_sec, Plain(b_sec)), u_sec)


def main(argv):
    args = list(argv)
    upd = None
    if '--update' in args:
        i = args.index('--update')
        upd = args[i + 1]
        del args[i:i + 2]
    if len(args) < 2:
        print(__doc__)
        return 2
    try:
        game = open_game(args[0], args[1], upd)
        cmd = args[2:3]
        if cmd == ['list']:
            for p in game.list(args[3] if len(args) > 3 else ''):
                print(p, game.size(p))
        elif cmd == ['cat']:
            open(args[4], 'wb').write(game.read(args[3]))
        else:
            print('%d files' % len(game.files))
    except (NspError, bdsp_romfs.RomfsError) as e:
        print('bdsp_nsp: ' + str(e))
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
