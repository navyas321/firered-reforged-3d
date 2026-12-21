"""The reader of Brilliant Diamond's RomFS straight from the game files (bdsp_nsp.py): known-answer tests of its AES, then a made-up game file and a
made-up update built in the test with a known key, then (skipped when absent) the real files against the bundles kept from an unpack.
Run: python -m pytest tools/letsgo/test_bdsp_nsp.py"""
import hashlib
import json
import os
import struct
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_nsp as nsp

pytestmark = pytest.mark.skipif(os.name != 'nt', reason='the reader uses Windows\' own AES')

HEADER_KEY = bytes(range(32))
TITLEKEK = bytes(range(100, 116))
SECTION_KEY = bytes(range(200, 216))
RIGHTS = bytes(range(16, 32))


def test_aes_ecb_matches_the_published_answer():
    key = bytes(range(16))
    plain = bytes.fromhex('00112233445566778899aabbccddeeff')
    assert nsp.Ecb(key).encrypt(plain).hex() == '69c4e0d86a7b0430d8cdb78070b4c55a'
    assert nsp.Ecb(key).decrypt(bytes.fromhex('69c4e0d86a7b0430d8cdb78070b4c55a')) == plain


def test_aes_xts_matches_the_published_answer_for_sector_zero():
    out = nsp.xts(bytes(32), bytes(32), 0, sector=32, decrypt=False)
    assert out.hex() == '917cf69ebd68b2ec9b9fe9a3eadda692cd43d2f59598ed858c02c2652fbf922e'
    assert nsp.xts(out, bytes(32), 0, sector=32, decrypt=True) == bytes(32)


def test_ctr_counts_blocks_from_the_absolute_offset_and_puts_a_generation_in_bytes_four_to_eight():
    key = nsp.Ecb(bytes(16))
    prefix = bytes([1, 2, 3, 4, 5, 6, 7, 8])
    stream = lambda ctr: key.encrypt(ctr)
    data = bytes(40)
    got = nsp.ctr_xor(key, prefix, None, 0x30, data)          # blocks 3, 4, 5 (the last cut short)
    want = b''.join(stream(prefix + (b).to_bytes(8, 'big')) for b in (3, 4, 5))[:40]
    assert got == want
    got = nsp.ctr_xor(key, prefix, 9, 0x35, bytes(20))         # starts 5 bytes into block 3
    pre = bytes([1, 2, 3, 4, 0, 0, 0, 9])
    want = (stream(pre + (3).to_bytes(8, 'big')) + stream(pre + (4).to_bytes(8, 'big')))[5:25]
    assert got == want


# ---------------------------------------------------------------- a made-up game

def romfs_of(files):
    """A RomFS of {path: bytes}: directories one level deep ('Data/a.bin', 'root.bin')."""
    dirs = {'': []}
    for p in files:
        d, _, n = p.rpartition('/')
        dirs.setdefault(d, []).append(n)
    names = sorted(dirs)
    pad4 = lambda b: b + bytes(-len(b) % 4)
    dir_meta = bytearray()
    dir_at = {}
    for d in names:
        dir_at[d] = len(dir_meta)
        nm = d.encode()
        dir_meta += bytes(24) + pad4(nm)
    file_meta = bytearray()
    data = bytearray()
    first_file = {}
    for d in names:
        prev = None
        for n in sorted(dirs[d]):
            at = len(file_meta)
            body = files[(d + '/' if d else '') + n]
            nb = n.encode()
            file_meta += struct.pack('<IIQQII', dir_at[d], 0xFFFFFFFF, len(data), len(body), 0xFFFFFFFF, len(nb)) + pad4(nb)
            data += body + bytes(-len(body) % 16)
            if prev is None:
                first_file[d] = at
            else:
                struct.pack_into('<I', file_meta, prev + 4, at)
            prev = at
    for d in names:
        struct.pack_into('<IIII', dir_meta, dir_at[d], 0, 0xFFFFFFFF, 0xFFFFFFFF, first_file.get(d, 0xFFFFFFFF))
        struct.pack_into('<II', dir_meta, dir_at[d] + 16, 0xFFFFFFFF, len(d.encode()))
    subdirs = [d for d in names if d]
    if subdirs:
        struct.pack_into('<I', dir_meta, dir_at[''] + 8, dir_at[subdirs[0]])
        for a, b in zip(subdirs, subdirs[1:]):
            struct.pack_into('<I', dir_meta, dir_at[a] + 4, dir_at[b])
    head = 0x50
    dm_off = head + 16
    fm_off = dm_off + len(dir_meta) + 16
    data_off = fm_off + len(file_meta)
    data_off += -data_off % 16
    out = struct.pack('<10Q', 0x50, head, 4, dm_off, len(dir_meta), dm_off + len(dir_meta), 4, fm_off, len(file_meta), data_off)
    out += bytes(16) + bytes(dir_meta) + bytes(16) + bytes(file_meta)
    out += bytes(data_off - len(out)) + bytes(data)
    return out


def ivfc_header(romfs_logical):
    h = bytearray(0xF8)
    h[0:4] = b'IVFC'
    struct.pack_into('<III', h, 4, 0x20000, 0x20, 7)
    for i in range(6):
        struct.pack_into('<QQII', h, 0x10 + 0x18 * i, romfs_logical if i == 5 else 0x1000 * i, 0x100, 14, 0)
    return bytes(h)


LOGICAL = 0x4000


def bucket_tree(entries, size):
    node = bytearray(NODE)
    struct.pack_into('<iiQ', node, 0, 0, 1, 0)
    struct.pack_into('<Q', node, 0x10, 0)
    bucket = bytearray(NODE)
    struct.pack_into('<iiQ', bucket, 0, 0, len(entries), 0)
    for i, e in enumerate(entries):
        bucket[0x10 + i * size:0x10 + (i + 1) * size] = e
    return bytes(node) + bytes(bucket)


NODE = 0x4000


def nca_of(section_plain, enc, kind_header, prefix8, generation_ranges=None, gen_of=None):
    """An NCA3 whose first section is `section_plain` (the section's bytes as the game sees them); returns the file bytes."""
    start = 0xC00
    body = section_plain + bytes(-len(section_plain) % 0x200)
    head = bytearray(0xC00)
    head[0x200:0x204] = b'NCA3'
    head[0x206] = 0
    head[0x220] = 1                       # key generation 1: titlekek_00
    head[0x230:0x240] = RIGHTS
    struct.pack_into('<II', head, 0x240, start // 0x200, (start + len(body)) // 0x200)
    fsh = bytearray(0x200)
    fsh[2], fsh[3], fsh[4] = 0, 3, enc
    fsh[8:8 + 0xF8] = kind_header[:0xF8]
    fsh[0x100:0x100 + len(kind_header) - 0xF8] = kind_header[0xF8:]
    fsh[0x140:0x148] = bytes(reversed(prefix8))
    head[0x400:0x600] = fsh
    enc_head = nsp.xts(bytes(head), HEADER_KEY, 0, decrypt=False)
    key = nsp.Ecb(SECTION_KEY)
    if gen_of is None:
        enc_body = nsp.ctr_xor(key, prefix8, None, start, body)
    else:
        enc_body = gen_of(key, start, body)
    return enc_head + enc_body


def nsp_of(path, nca, title_id=0x0100000011D90000):
    tik = bytearray(4 + 0x13C + 0x180)
    struct.pack_into('<I', tik, 0, 0x10004)
    body = 4 + 0x100 + 0x3C
    tik[body + 0x40:body + 0x50] = nsp.Ecb(TITLEKEK).encrypt(SECTION_KEY)
    tik[body + 0x160:body + 0x170] = RIGHTS
    files = [('a.tik', bytes(tik)), ('b.cnmt.nca', b'meta'), ('c.nca', nca)]
    names = b''.join(n.encode() + b'\0' for n, _ in files)
    table = bytearray()
    off = 0
    pos = 0
    for n, d in files:
        table += struct.pack('<QQII', off, len(d), pos, 0)
        off += len(d)
        pos += len(n) + 1
    pad = -(16 + len(table) + len(names)) % 16
    with open(path, 'wb') as f:
        f.write(b'PFS0' + struct.pack('<III', len(files), len(names) + pad, 0) + bytes(table) + names + bytes(pad))
        for _, d in files:
            f.write(d)


def keys_file(path):
    open(path, 'w').write('header_key = %s\ntitlekek_00 = %s\nother = zz\n' % (HEADER_KEY.hex(), TITLEKEK.hex()))


BASE = {'Data/a.bin': bytes(range(256)) * 3, 'Data/b.bin': b'B' * 100, 'root.bin': b'root file'}


def make_base(tmp_path):
    rom = romfs_of(BASE)
    section = bytes(LOGICAL) + rom
    prefix = bytes([9, 8, 7, 6, 5, 4, 3, 2])
    nca = nca_of(section, 3, ivfc_header(LOGICAL), prefix)
    nsp_of(str(tmp_path / 'game.nsp'), nca)
    keys_file(str(tmp_path / 'prod.keys'))
    return rom


def test_the_game_file_alone_is_read_in_place(tmp_path):
    make_base(tmp_path)
    g = nsp.open_game(str(tmp_path / 'game.nsp'), str(tmp_path / 'prod.keys'))
    assert g.list() == sorted(BASE) and g.list('Data/') == ['Data/a.bin', 'Data/b.bin']
    for p, body in BASE.items():
        assert g.read(p) == body and g.size(p) == len(body)


def test_a_wrong_keys_file_or_a_missing_file_fails_in_words_without_a_key(tmp_path):
    make_base(tmp_path)
    open(tmp_path / 'wrong.keys', 'w').write('header_key = %s\ntitlekek_00 = %s\n' % ((b'\x01' * 32).hex(), TITLEKEK.hex()))
    with pytest.raises(nsp.NspError) as e:
        nsp.open_game(str(tmp_path / 'game.nsp'), str(tmp_path / 'wrong.keys'))
    assert HEADER_KEY.hex() not in str(e.value) and 'NCA' in str(e.value) or 'keys' in str(e.value)
    g = nsp.open_game(str(tmp_path / 'game.nsp'), str(tmp_path / 'prod.keys'))
    with pytest.raises(nsp.NspError) as e:
        g.read('nothing/here')
    assert 'no such file' in str(e.value)


def test_an_update_is_read_over_the_game_range_by_range(tmp_path, monkeypatch):
    make_base(tmp_path)
    new = dict(BASE)
    new['Data/b.bin'] = b'N' * 100                      # the update changes this file and no other
    r0, r1 = romfs_of(BASE), romfs_of(new)
    first = next(i for i in range(len(r0)) if r0[i] != r1[i])
    last = max(i for i in range(len(r0)) if r0[i] != r1[i]) + 1
    a, b = LOGICAL + first, LOGICAL + last
    patch = (bytes(LOGICAL) + r1)[a:b]
    gen = 7
    rel = bucket_tree([struct.pack('<qqi', 0, 0, 0), struct.pack('<qqi', a, 0, 1), struct.pack('<qqi', b, b, 0)], 0x14)
    sub = bucket_tree([struct.pack('<qxxxxI', 0, gen)[:12] + struct.pack('<I', gen)], 0x10)
    rel_off = len(patch) + (-len(patch) % 16)
    sub_off = rel_off + len(rel)
    section = patch + bytes(rel_off - len(patch)) + rel + sub
    prefix = bytes([1, 3, 5, 7, 9, 11, 13, 15])

    def encrypt(key, start, body):
        out = nsp.ctr_xor(key, prefix, gen, start, body[:rel_off])
        return out + nsp.ctr_xor(key, prefix, None, start + rel_off, body[rel_off:])
    patch_info = struct.pack('<QQ', rel_off, len(rel)) + b'BKTR' + struct.pack('<iiI', 1, 3, 0) + struct.pack('<QQ', sub_off, len(sub)) + b'BKTR' + struct.pack('<iiI', 1, 1, 0)
    kind = ivfc_header(LOGICAL) + patch_info
    nca = nca_of(section, 4, kind, prefix, gen_of=encrypt)
    nsp_of(str(tmp_path / 'update.nsp'), nca)
    g = nsp.open_game(str(tmp_path / 'game.nsp'), str(tmp_path / 'prod.keys'), str(tmp_path / 'update.nsp'))
    for p, body in new.items():
        assert g.read(p) == body, p
    assert g.read('Data/a.bin') == BASE['Data/a.bin'] and g.read('Data/b.bin') == b'N' * 100
    # the importer opens them with this very reader (no made-up opener): 1.3.0 called it with an argument it does not have, so every import fell back to unpacking
    import bdsp_import
    monkeypatch.setattr(bdsp_import, 'needed_paths', lambda game: game.list())
    folder = bdsp_import.read_in_place(str(tmp_path / 'game.nsp'), str(tmp_path / 'prod.keys'), str(tmp_path / 'work'), str(tmp_path / 'update.nsp'))
    for p, body in new.items():
        assert open(os.path.join(folder, *p.split('/')), 'rb').read() == body, p
    alone = bdsp_import.read_in_place(str(tmp_path / 'game.nsp'), str(tmp_path / 'prod.keys'), str(tmp_path / 'work2'))
    assert open(os.path.join(alone, 'Data', 'b.bin'), 'rb').read() == BASE['Data/b.bin'], 'without an update: the game alone'


# ---------------------------------------------------------------- the real files

KEEP = r'C:\Users\navya\Downloads\workspace\firered-build\runs\bd-ten-1221\keep'
CHOICES = r'C:\Users\navya\Downloads\workspace\firered-build\playtest-install-1.2.1\setup-choices.json'


@pytest.mark.skipif(not (os.path.isdir(KEEP) and os.path.exists(CHOICES)), reason='the kept bundles or the game files are not on this PC')
def test_the_real_game_files_give_the_bytes_of_the_bundles_an_unpack_made():
    c = json.load(open(CHOICES, encoding='utf-8'))
    game = nsp.open_game(c['bdsp_game']['path'], c['keys']['path'], (c.get('bdsp_update') or {}).get('path'))
    lower = {k.lower(): k for k in game.files}       # the kept folder's names were lower-cased by the recorder (Windows paths ignore case)
    n = 0
    for root, _, files in os.walk(KEEP):
        for f in files:
            full = os.path.join(root, f)
            rel = lower[os.path.relpath(full, KEEP).replace('\\', '/').lower()]
            assert hashlib.sha256(game.read(rel)).hexdigest() == hashlib.sha256(open(full, 'rb').read()).hexdigest(), rel
            n += 1
    assert n > 0


def test_materialize_writes_just_the_named_files_at_their_paths(tmp_path):
    make_base(tmp_path)
    g = nsp.open_game(str(tmp_path / 'game.nsp'), str(tmp_path / 'prod.keys'))
    out = tmp_path / 'folder'
    with g:
        n = g.materialize(['Data/b.bin', 'root.bin'], str(out))
    assert n == 100 + len(b'root file')
    assert (out / 'Data' / 'b.bin').read_bytes() == BASE['Data/b.bin'] and (out / 'root.bin').read_bytes() == BASE['root.bin']
    assert not (out / 'Data' / 'a.bin').exists()
