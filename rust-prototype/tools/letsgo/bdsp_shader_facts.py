"""Brilliant Diamond: what a Pokemon shader does with a material's blend and alpha floats, read from the shader itself (the facts the alpha rule
of bdsp_eyes.material_alpha_mode stands on). A research tool, not part of the import; it needs UnityPy 1.24.2 like the importer.

    python -I tools/letsgo/bdsp_shader_facts.py <romfs> [--uv] [shader name ...]     (default: Mitake/MitakeStandardBumpShader)

For each pass: the blend state rtBlend0 sets (a property name such as _SrcBlend when the material decides it) and alpha-to-coverage. For each
fragment program (the Switch's Maxwell code in the shader blob): how many discard instructions (KIL) it has, and every instruction that reads
_BlendMode, _DiscardValue or _ConstantAlpha from the constant buffer, with its compare, and the immediate compares (FSETP) and KILs.
What it prints for Mitake/MitakeStandardBumpShader: pass 0 blends with [_SrcBlend] [_DstBlend], alpha-to-coverage off; its 16 fragment programs
have no KIL. In each, P0 = (_BlendMode == 1 or 2 or 3) and P1 = (_BlendMode == 4); the output alpha R3 is first
FSET (alpha * _ConstantAlpha >= _DiscardValue) ? 1 : 0, then, @!P1, the picture's alpha (R7), then, @P0, times _ConstantAlpha. So _DiscardValue
decides the alpha only under _BlendMode 4, and _BlendMode 1, 2 and 3 multiply the alpha by _ConstantAlpha.
Pass 1 is a UsePass (m_Type 1) of Legacy Shaders/VertexLit/SHADOWCASTER with no programs of its own.
--uv prints, for the first vertex program of pass 0, the instructions that build the colour and layer UVs: what it prints is
FFMA R19 = R24 * R7 + c[_Col0Tex_ST.z] (R7 = c[_Col0Tex_ST.x]), then FADD R24 = R19 + c[_ColorBaseU.x], then AST a[0x80] = R24: the UV the
fragment program reads is uv * scale + offset + _ColorBase, and the same for V and for the layer with _Layer1Base.
"""
import os
import struct
import sys

FC = ['F', 'LT', 'EQ', 'LE', 'GT', 'NE', 'GE', 'NUM', 'NAN', 'LTU', 'EQU', 'LEU', 'GTU', 'NEU', 'GEU', 'T']
WATCHED = ('_BlendMode', '_DiscardValue', '_ConstantAlpha')
UV_UNIFORMS = ('_Col0Tex_ST', '_ColorBaseU', '_ColorBaseV', '_L1Col0Tex_ST', '_Layer1BaseU', '_Layer1BaseV')
KIL, FSETP_IMM = 0xE33, 0x36B


def shader_programs(t):
    from UnityPy.helpers import CompressionHelper
    from UnityPy.streams import EndianBinaryReader
    from UnityPy.export.ShaderConverter import ShaderProgram
    off, cl, dl = t['offsets'][0], t['compressedLengths'][0], t['decompressedLengths'][0]
    if isinstance(off, list):
        off, cl, dl = off[0], cl[0], dl[0]
    blob = CompressionHelper.decompress_lz4(bytes(t['compressedBlob'])[off:off + cl], dl)
    return ShaderProgram(EndianBinaryReader(blob, endian='<'), (2019, 4, 0, 0))


def constant_names(rev, sp):
    """{constant-buffer byte offset: uniform name (with .x .y .z .w for a vector)} of a sub-program."""
    name_at = {}
    for cb in sp['m_ConstantBuffers']:
        for vp in cb['m_VectorParams']:
            for k in range(vp['m_Dim']):
                name_at[vp['m_Index'] + 4 * k] = rev[vp['m_NameIndex']] + ('.' + 'xyzw'[k] if vp['m_Dim'] > 1 else '')
    return name_at


def code_words(prog, sp):
    code = bytes(prog.m_SubPrograms[sp['m_BlobIndex']].m_ProgramCode)
    return [struct.unpack_from('<Q', code, a)[0] for a in range(0, len(code) - 7, 8)]


def vertex_uv_facts(prog, ps):
    """The instructions of the first vertex program that read the UV uniforms (MOV, FFMA and FADD with a constant), and the attribute stores
    (AST) of the registers the FADDs write."""
    rev = {v: k for k, v in dict(ps['m_NameIndices']).items()}
    sp = ps['progVertex']['m_SubPrograms'][0]
    name_at = constant_names(rev, sp)
    lines, added = [], set()
    for i, w in enumerate(code_words(prog, sp)):
        if i % 4 == 2 or w == 0:
            continue
        op, d, a, c = w >> 48, w & 0xff, (w >> 8) & 0xff, (w >> 39) & 0xff
        name = name_at.get(((w >> 20) & 0x3fff) * 4, '')
        if not name.startswith(UV_UNIFORMS):
            if op == 0xeff0 and d in added:
                lines.append('%d AST a[0x%x] = R%d' % (i, (w >> 20) & 0x3ff, d))
                added.discard(d)
            continue
        if op == 0x4c98:
            lines.append('%d MOV R%d = c[%s]' % (i, d, name))
        elif op == 0x51a0:
            lines.append('%d FFMA R%d = R%d * R%d + c[%s]' % (i, d, a, c, name))
        elif op == 0x4c58:
            lines.append('%d FADD R%d = R%d + c[%s]' % (i, d, a, name))
            added.add(d)
    return lines


def fragment_facts(prog, ps):
    rev = {v: k for k, v in dict(ps['m_NameIndices']).items()}
    out = []
    for sp in ps['progFragment']['m_SubPrograms']:
        name_at = constant_names(rev, sp)
        words = code_words(prog, sp)
        kil, lines = 0, []
        for i, w in enumerate(words):
            if i % 4 == 2 or w == 0:      # every fourth word of Maxwell code is a scheduling word
                continue
            top = w >> 52
            guard = '' if ((w >> 16) & 7) == 7 else '@%sP%d ' % ('!' if (w >> 19) & 1 else '', (w >> 16) & 7)
            if top == KIL:
                kil += 1
                lines.append('%d %sKIL' % (i, guard))
            elif top == FSETP_IMM:
                imm = struct.unpack('<f', struct.pack('<I', (((w >> 20) & 0x7ffff) << 12) | (((w >> 56) & 1) << 31)))[0]
                lines.append('%d %sFSETP P%d = (R%d %s %r) %s P%d' % (i, guard, (w >> 3) & 7, (w >> 8) & 0xff, FC[(w >> 48) & 0xf], imm,
                                                                     ('AND', 'OR', 'XOR', '?')[(w >> 45) & 3], (w >> 39) & 7))
            elif (top >> 8) == 4 and name_at.get(((w >> 20) & 0x3fff) * 4) in WATCHED:
                what = {0x4bb: 'FSETP P%d = (R%d %s c[%s]) %s P%d', 0x489: 'FSET R%d = (R%d %s c[%s]) ? 1 : 0'}.get(top)
                c = name_at[((w >> 20) & 0x3fff) * 4]
                if top == 0x4bb:
                    lines.append('%d %s' % (i, guard) + what % ((w >> 3) & 7, (w >> 8) & 0xff, FC[(w >> 48) & 0xf], c, ('AND', 'OR', 'XOR', '?')[(w >> 45) & 3], (w >> 39) & 7))
                elif top == 0x489:
                    lines.append('%d %s' % (i, guard) + what % (w & 0xff, (w >> 8) & 0xff, FC[(w >> 48) & 0xf], c))
                else:
                    lines.append('%d %sop %03x R%d <- R%d, c[%s]' % (i, guard, top, w & 0xff, (w >> 8) & 0xff, c))
            elif top == 0x010:
                lines.append('%d %sMOV32I R%d = %r' % (i, guard, w & 0xff, struct.unpack('<f', struct.pack('<I', (w >> 20) & 0xffffffff))[0]))
            elif top in (0x5c9,) and (w & 0xff) == 3:
                lines.append('%d %sMOV R3 <- R%d' % (i, guard, (w >> 20) & 0xff))
        keywords = [rev.get(k, k) for k in sp['m_GlobalKeywordIndices']] + [rev.get(k, k) for k in sp['m_LocalKeywordIndices']]
        out.append((sp['m_BlobIndex'], keywords, kil, lines))
    return out


def main(argv):
    import UnityPy
    uv = '--uv' in argv
    argv = [a for a in argv if a != '--uv']
    romfs, names = argv[0], set(argv[1:] or ['Mitake/MitakeStandardBumpShader'])
    env = UnityPy.load(os.path.join(romfs, 'Data', 'StreamingAssets', 'AssetAssistant', 'Dpr', 'shaders'))
    seen = set()
    for obj in env.objects:
        if obj.type.name != 'Shader':
            continue
        t = obj.read_typetree()
        pf = t['m_ParsedForm']
        if pf['m_Name'] not in names:
            continue
        seen.add(pf['m_Name'])
        prog = shader_programs(t)
        for si, ss in enumerate(pf['m_SubShaders']):
            for pi, ps in enumerate(ss['m_Passes']):
                st = ps['m_State']
                b = st['rtBlend0']
                print('%s subshader %d pass %d: Blend %s %s, alpha-to-coverage %s, tags %s' % (
                    pf['m_Name'], si, pi, b['srcBlend']['name'] if b['srcBlend']['name'] != '<noninit>' else b['srcBlend']['val'],
                    b['destBlend']['name'] if b['destBlend']['name'] != '<noninit>' else b['destBlend']['val'], st['alphaToMask']['val'], st.get('m_Tags')))
                if ps['m_Type'] != 0:
                    print('  a %s pass (m_Type %d) of %r, no programs of its own' % ({1: 'UsePass', 2: 'GrabPass'}.get(ps['m_Type'], 'other'), ps['m_Type'], ps['m_UseName']))
                    continue
                if uv:
                    print('  vertex program 0, the UVs:')
                    for ln in vertex_uv_facts(prog, ps):
                        print('    ' + ln)
                for blob, kws, kil, lines in fragment_facts(prog, ps):
                    print('  fragment %d %s: KIL %d' % (blob, ' '.join(map(str, kws)), kil))
                    for ln in lines:
                        print('    ' + ln)
    missing = names - seen
    if missing:
        raise SystemExit('not in the shaders bundle: %s' % sorted(missing))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
