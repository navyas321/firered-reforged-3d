"""The particle shader reader (a research tool): the listing of one variant's words, and how a material's keywords pick a variant."""
import bd_particle_program as bpp

# Fragment variant 6029 (FLAME WHEEL's wheel, `_COMBINER_DISSOLVE_TEX01_COL_MULTI`), its words 291 to 377.
DISSOLVE = """
4c98078805e70006 e003ff87cff7ff07 4c98078805c70002 001fc400fe2007f4 4c98078805a7000e 4c47020815c70606
4c47020815a70202 003c4401e3a007ff 4c47020815e70e0e 5080000000470707 e043ff8d0077ff04 001cc400e6200711
e043ff8d4077ff05 e043ff8c0077ff00 e043ff8c4077ff01 083fc400ebe00751 e043ff8d8077ff08 e043ff8dc077ff09
deba0003a0670404 001cc484162217b1 deba0007a0270000 deba0000a0e70808 e043ff8a0077ff0a 003c44c2fe00073f
e043ff8e4077ff0b 59a1050000b70a0c e043ff8e0077ff09 001fc000fe6007e1 5c68100000b70a0a f0f0000034170000
5d0a80001007040d 001fc000fe200731 e043ff8ac077ff04 5d0a80001017050f 5d0a800010270602 001dc400fe000754
e043ff8b0077ff06 59a0050000d70c0a e043ff8a4077ff0c 101fc408fc20079f e043ff8a8077ff0d 59a1060000b70c01
5c68100000b70c0c 001dc400fe0687f1 59a1068000b70d05 5c68100000b70d00 e043ff8b8077ff0d 001f8400fe210ff3
32a004c00007080b 59a0060000f70101 7a8708040007ff0c 001d4882fe4007f1 59a0000000270502 5c68100000470b0e
5cac148000e70a0b 001fc000e2c007f0 7062864010070809 e043ff8b4077ff0c 5c68100000470904 001d7404fe000731
e043ff88c077ff08 59a1030000670b06 e043ff8e8077ff09 003fc000efa047f0 59a1068000d70b0d 5cac148000470a04
59a1060000c70b0c 081fc408fc200711 e043ff8bc077ff0b 5c68100000470303 5c68100000670400 005fd800fe2207f3
5c68100000d7040d 5c68100000c7040c 5c68100000870303 003f8400ffa027f6 5c68100000970303 4c68100c00370303
59a0050000b70000 001fc400fe8407f1 59a0008000b70c01 59a0010000b70d02 4c68100c00070000 001ffc00fe0007f1
4c68100c00170101 4c68100c00270202 e30000000007000f
""".split()


def test_the_dissolve_program_is_the_sum_of_the_design():
    lines = bpp.listing([int(w, 16) for w in DISSOLVE], first=291)
    text = '\n'.join(lines)
    reads = [l for l in lines if ' TEXB ' in l]
    assert [l.split(' = ')[0].split()[-1] for l in reads] == ['R4,R58', 'R0,R122', 'R8,R10'], 'three picture reads'
    assert 'FFMA R11 = R8 * 2.0 + R9' in text and 'IPA R9 = a[0xe0]' in text
    assert text.count('a[0xac]') == 1 and len([l for l in lines if '.sat' in l]) == 2
    assert lines[-1].endswith('EXIT')
    assert any('FFMA R0 = R0 * R11 + R10' in l for l in lines) and 'IPA R11 = a[0xbc]' in text
    assert not any('a[0x8%s]' % k in text for k in '048'), 'no read of the particle colour varyings'


def test_a_float_move_that_rounds_down_is_listed_as_floor():
    # (words 345 and 356 of the dissolve: the rounding field, bits 39 to 42, is 9. BUG-5e1a7c4e)
    line = bpp.listing([0x5cac148000e70a0b], first=345)[0]
    assert 'floor' in line and '.sat' in line, line


def test_a_variant_is_picked_by_the_largest_keyword_set_it_holds():
    variants = [({'A'}, 1), ({'A', 'B'}, 2), ({'A', 'B', 'PROCEDURAL_INSTANCING_ON'}, 3), ({'A', 'C'}, 4)]
    assert bpp.picked(variants, ['A', 'B']) == 3
    assert bpp.picked(variants, ['A']) == 1
    assert bpp.picked(variants, ['Z']) is None


def test_an_entry_is_cut_from_the_segments_laid_end_to_end():
    import struct
    entry = struct.pack('<II', 1, 2) + bytes(16) + struct.pack('<II', 1, 1) + b'A\0\0\0' + struct.pack('<I', 0) + struct.pack('<I', 8) + b'CODECODE'
    table = struct.pack('<I', 1) + struct.pack('<III', 2, len(entry), 1)
    blob = table + bytes(4) + entry
    lengths = [len(table) + 2, len(entry) + 2]
    assert bpp.cut(blob, lengths, 0) == ((1, 2), ['A'], b'CODECODE')
