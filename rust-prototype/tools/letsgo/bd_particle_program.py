"""Brilliant Diamond's particle shader (`FxSystem/Particle` in Effects/fxparticle) read as a listing: a research tool, not part of
the import (needs UnityPy, as the importer does). The shader has thousands of compiled variants; a material's keywords pick one, and
its programs are the Switch's Maxwell instruction words.

    python -I tools/letsgo/bd_particle_program.py <Effects/fxparticle> [--vertex] KEYWORD [KEYWORD ...]

The keywords are a material's own (`m_ValidKeywords`); PROCEDURAL_INSTANCING_ON is added, as a renderer with GPU instancing does.
The listing names what it knows; anything else is printed as `??` with its word, so nothing is passed over in silence. The names of
the instructions are read from the chip's instruction set as remembered, confirmed where constant-buffer reads tell; an operation
under `??` or a half-float one is not settled.
"""
import struct
import sys

FC = ['F', 'LT', 'EQ', 'LE', 'GT', 'NE', 'GE', 'NUM', 'NAN', 'LTU', 'EQU', 'LEU', 'GTU', 'NEU', 'GEU', 'T']
MUFU = ['cos', 'sin', 'ex2', 'lg2', 'rcp', 'rsq', 'rcp64h', 'rsq64h', 'sqrt']


def picked(variants, keywords):
    """Of `variants` [(keywords, value)] the value of the largest keyword set contained in `keywords` (and instancing), or None."""
    have = set(keywords) | {'PROCEDURAL_INSTANCING_ON'}
    fits = [(len(set(k)), i, v) for i, (k, v) in enumerate(variants) if set(k) <= have]
    return max(fits)[2] if fits else None


def cut(blob, lengths, index):
    """The entry `index` of a shader blob (its segments, of `lengths`, laid end to end): (header, keywords, code)."""
    starts = [sum(lengths[:i]) for i in range(len(lengths))]
    off, size, segment = struct.unpack_from('<III', blob, 4 + index * 12)
    entry = blob[starts[segment] + off: starts[segment] + off + size]
    at = 24
    names = []
    for _ in range(2):
        count, at = struct.unpack_from('<I', entry, at)[0], at + 4
        for _ in range(count):
            length, at = struct.unpack_from('<I', entry, at)[0], at + 4
            names.append(entry[at:at + length].decode())
            at += (length + 3) & ~3
    length, at = struct.unpack_from('<I', entry, at)[0], at + 4
    return struct.unpack_from('<II', entry, 0), names, entry[at:at + length]


def _float(bits):
    return struct.unpack('<f', struct.pack('<I', bits & 0xffffffff))[0]


def _immediate(word):
    return _float((((word >> 20) & 0x7ffff) << 12) | (((word >> 56) & 1) << 31))


def listing(words, names=(), textures=(), first=0):
    """[line] of the instruction words of a program, numbered from `first`; every fourth word (index 2 of each four) is a
    scheduling word and left out. `names` {constant-buffer byte offset: name}, `textures` {handle: name}."""
    names, textures = dict(names), dict(textures)
    out = []

    def reg(n):
        return 'RZ' if n == 255 else 'R%d' % n

    for i, w in enumerate(words, first):
        if i % 4 == 2 or w == 0:
            continue
        op, d, a, b, c = w >> 48, w & 0xff, (w >> 8) & 0xff, (w >> 20) & 0xff, (w >> 39) & 0xff
        guard = '' if ((w >> 16) & 7) == 7 and not (w >> 19) & 1 else '@%sP%d ' % ('!' if (w >> 19) & 1 else '', (w >> 16) & 7)
        offset = ((w >> 20) & 0x3fff) * 4
        constant = 'c%d[%s]' % ((w >> 34) & 0x1f, names.get(offset, '0x%x' % offset))
        form = {0x5: 'r', 0x4: 'c', 0x3: 'i'}.get(op >> 12)

        def second():
            return reg(b) if op >> 12 == 5 else constant if op >> 12 == 4 else repr(round(_immediate(w), 6))

        sat = '.sat' if (w >> 50) & 1 else ''
        neg = lambda bit: '-' if (w >> bit) & 1 else ''
        kind = (op >> 3) & 0x1ff if form else None
        text = None
        if kind == 0x18b:
            text = 'FADD%s %s = %s%s + %s%s' % (sat, reg(d), neg(48), reg(a), neg(45), second())
        elif kind == 0x18d:
            text = 'FMUL%s %s = %s * %s%s' % (sat, reg(d), reg(a), neg(48), second())
        elif kind == 0x18c:
            text = 'FMNMX %s = %s(%s%s, %s%s)' % (reg(d), 'max' if (w >> 42) & 1 else 'min', neg(48), reg(a), neg(45), second())
        elif kind == 0x193:
            text = 'MOV %s = %s' % (reg(d), second())
        elif kind == 0x195:
            way = (w >> 39) & 15            # the rounding field, bits 39 to 42
            text = 'F2F %s = %s (%s)%s' % (reg(d), second(), {8: 'round', 9: 'floor', 10: 'ceil', 11: 'trunc'}.get(way, 'round %d' % way), sat)
        elif (op >> 7) in (0x0b3, 0x093, 0x0a3, 0x065, 0x064):
            what, nb, nc = op >> 7, neg(48), neg(49)
            x, y = {0x0b3: (reg(b), reg(c)), 0x093: (constant, reg(c)), 0x0a3: (reg(c), constant)}.get(
                what, (repr(round(_immediate(w), 6)), reg(c)))
            text = 'FFMA%s %s = %s * %s%s + %s%s' % (sat, reg(d), reg(a), nb, x, nc, y)
        elif op >> 3 == 0x5080 >> 3:
            unit = (w >> 20) & 0xf
            text = 'MUFU%s %s = %s(%s%s)' % (sat, reg(d), MUFU[unit] if unit < len(MUFU) else '?', neg(48), reg(a))
        elif op >> 8 == 0xe0:
            text = 'IPA%s %s = a[0x%x]%s' % ('.sat' if (w >> 51) & 1 else '', reg(d), (w >> 28) & 0x3ff, '' if b == 255 else ' * ' + reg(b))
        elif op >> 3 == 0xeff0 >> 3:
            text = 'AST a[0x%x] = %s' % ((w >> 20) & 0x3ff, reg(d))
        elif op >> 3 == 0xefd8 >> 3:
            text = 'ALD %s = a[0x%x]' % (reg(d), (w >> 20) & 0x3ff)
        elif op >> 4 == 0xe33:
            text = 'KIL'
        elif op >> 4 == 0xe30:
            text = 'EXIT'
        elif op >> 4 == 0xe24:
            text = 'BRA'
        elif op >> 4 == 0x010:
            text = 'MOV32I %s = %r' % (reg(d), round(_float(w >> 20), 6))
        elif op >> 8 == 0x1e:
            text = 'FMUL32I %s = %s * %r' % (reg(d), reg(a), round(_float(w >> 20), 6))
        elif op >> 8 in (0xd8, 0xd0, 0xda, 0xd2, 0xdc, 0xde, 0xdf):
            sample = {0xd8: 'TEXS', 0xd0: 'TEXS', 0xda: 'TLDS', 0xd2: 'TLDS', 0xdc: 'TLD', 0xde: 'TEXB', 0xdf: 'TXQ'}[op >> 8]
            handle = (w >> 36) & 0x1fff
            text = '%s %s,%s = %s[%s] coord %s,%s swz %d' % (sample, reg(d), reg((w >> 28) & 0xff), textures.get(handle, handle), handle,
                                                             reg(a), reg(b), (w >> 50) & 7)
        out.append('%3d %s%s' % (i, guard, text or '?? op %04x d%s a%s b%s  %016x' % (op, reg(d), reg(a), reg(b), w)))
    return out


def _names(rev, sub):
    at = {}
    for buffer in sub['m_ConstantBuffers']:
        for v in buffer['m_VectorParams']:
            for k in range(max(v['m_Dim'], 1)):
                at[v['m_Index'] + 4 * k] = rev[v['m_NameIndex']] + ('.' + 'xyzw'[k] if v['m_Dim'] > 1 else '')
        for m in buffer['m_MatrixParams']:
            for k in range(16):
                at[m['m_Index'] + 4 * k] = rev[m['m_NameIndex']] + '[%d]' % k
    return at, {t['m_Index']: rev[t['m_NameIndex']] for t in sub['m_TextureParams']}


def main(argv):
    import UnityPy
    from UnityPy.helpers import CompressionHelper
    kind = 'progVertex' if '--vertex' in argv else 'progFragment'
    argv = [a for a in argv if a != '--vertex']
    path, want = argv[0], set(argv[1:])
    for obj in UnityPy.load(path).objects:
        if obj.type.name != 'Shader':
            continue
        t = obj.read_typetree()
        if t['m_ParsedForm']['m_Name'] != 'FxSystem/Particle':
            continue
        offs, sizes, lengths = t['offsets'][0], t['compressedLengths'][0], t['decompressedLengths'][0]
        data = bytes(t['compressedBlob'])
        blob = b''.join(CompressionHelper.decompress_lz4(data[o:o + s], n) for o, s, n in zip(offs, sizes, lengths))
        pass_ = t['m_ParsedForm']['m_SubShaders'][0]['m_Passes'][0]
        rev = {v: k for k, v in dict(pass_['m_NameIndices']).items()}
        words = lambda sub: {rev[k] for k in list(sub['m_GlobalKeywordIndices']) + list(sub['m_LocalKeywordIndices'])}
        sub = picked([(words(s), s) for s in pass_['progFragment']['m_SubPrograms']], want)
        if sub is None:
            raise SystemExit('no variant fits these keywords')
        if kind == 'progVertex':
            sub = next(s for s in pass_['progVertex']['m_SubPrograms'] if words(s) == words(sub))
        _, _, code = cut(blob, lengths, sub['m_BlobIndex'])
        names, textures = _names(rev, sub)
        print('variant', sub['m_BlobIndex'], sorted(words(sub)))
        print('\n'.join(listing([struct.unpack_from('<Q', code, i)[0] for i in range(0, len(code) - 7, 8)], names, textures)))


if __name__ == '__main__':
    main(sys.argv[1:])
