"""The program an effect model's material ships beside it (`<material>.bnsh_fsh`, `.bnsh_vsh`: NVIDIA assembly as text) read,
worked out and written as shader text, so that the player draws the part with the material's own sum and not a guess at its
switches' names (reports: held features 2, part 5).

The program reads the material's numbers from one buffer (in the file's own order, four bytes each), its colours from the next
(sixteen bytes each) and its pictures by their handles in buffer 14 (eight bytes each). Programs that branch, or use an
instruction not listed here, are left alone. The one run read with an `IF` in it is the cut: under its alpha, draw nothing."""
import math
import os
import re
import struct

# What each instruction makes of its sources (four numbers each). The scalar ones take their source's first place.
SCALAR = {'SIN': math.sin, 'COS': math.cos, 'RCP': lambda x: 1.0 / x, 'RSQ': lambda x: 1.0 / math.sqrt(x)}
BINARY = {'MUL': (lambda x, y: x * y, '{0} * {1}'), 'ADD': (lambda x, y: x + y, '{0} + {1}'), 'DIV': (lambda x, y: x / y, '{0} / {1}'),
          'MAX': (max, 'max({0}, {1})'), 'MIN': (min, 'min({0}, {1})'),
          'SNE': (lambda x, y: float(x != y), 'select(vec4<f32>(0.0), vec4<f32>(1.0), {0} != {1})'),
          'SLE': (lambda x, y: float(x <= y), 'select(vec4<f32>(0.0), vec4<f32>(1.0), {0} <= {1})'),
          'SGT': (lambda x, y: float(x > y), 'select(vec4<f32>(0.0), vec4<f32>(1.0), {0} > {1})'),
          'SLT': (lambda x, y: float(x < y), 'select(vec4<f32>(0.0), vec4<f32>(1.0), {0} < {1})'),
          'SGE': (lambda x, y: float(x >= y), 'select(vec4<f32>(0.0), vec4<f32>(1.0), {0} >= {1})')}
UNARY = {'MOV': (lambda x: x, '{0}'), 'I2F': (lambda x: x, '{0}'), 'TRUNC': (lambda x: float(max(math.trunc(x), 0)), 'max(trunc({0}), vec4<f32>(0.0))'),
         'FLR': (lambda x: float(math.floor(x)), 'floor({0})')}
WGSL_SCALAR = {'SIN': 'sin({0}.x)', 'COS': 'cos({0}.x)', 'RCP': '1.0 / {0}.x', 'RSQ': 'inverseSqrt({0}.x)'}
PLACES = 'xyzw'
# The vertex's attributes by the mesh's types, the first that fits naming what a fragment's input holds.
ATTRIBUTES = ((7, 'colour'), (5, 'uv2'), (4, 'uv1'), (3, 'uv0'), (1, 'normal'), (0, 'place'))
# The cut as a program writes it, its lines stripped: under the register's test nothing is drawn. Other sums may stand between the
# test and the branch that takes it.
CUT = re.compile(r'TRUNC\.U\.CC HC\.x, ([^;\n]+);\n((?:(?!IF|KIL|ENDIF)[^\n]*\n)*?)IF NE\.x;\nMOV\.U\.CC RC\.x, \{1, 0, 0, 0\};\nKIL NE\.x;\nENDIF;')


def text_of(data):
    """The program's text in a `.bnsh_?sh` file: from `!!NV` to the first zero byte; None where there is none."""
    start = data.find(b'!!NV')
    if start < 0:
        return None
    end = data.find(b'\0', start)
    return data[start:end if end >= 0 else len(data)].decode('latin-1')


def _operands(text):
    return [p.strip() for p in re.split(r',(?![^{]*\})', text)]


def _source(word):
    """(kind, which, swizzle, negated) of a source operand; None for one not read."""
    negated = word.startswith('-') and not word.startswith('-{')
    word = word[1:] if negated else word
    m = re.fullmatch(r'\{([^}]*)\}(?:\.([xyzw]+))?', word)
    if m:
        numbers = [float(n) for n in m.group(1).split(',')]
        return ('number', tuple((numbers + [0.0] * 4)[:4]), m.group(2), negated)
    m = re.fullmatch(r'(R\d+)(?:\.([xyzw]+))?', word)
    if m:
        return ('register', m.group(1), m.group(2), negated)
    m = re.fullmatch(r'(?:fragment|vertex)\.attrib\[(\d+)\](?:\.([xyzw]+))?', word)
    if m:
        return ('attribute', int(m.group(1)), m.group(2), negated)
    return None


def parse(text):
    """[(op, saturated, (register, mask), [sources], extra)] of a fragment program; None where it holds a branch or an instruction
    or operand not read."""
    out, handles = [], {}
    text = CUT.sub(lambda m: 'CUT %s;\n%s' % (m.group(1), m.group(2)), '\n'.join(line.strip() for line in text.splitlines()))
    for line in text.splitlines():
        line = line.strip().rstrip(';').strip()
        if not line or line.startswith(('!!', 'OPTION', 'CBUFFER', 'ATTRIB', 'TEMP', 'LONG TEMP', 'SHORT TEMP', 'OUTPUT', '#')) or line == 'END':
            continue
        word, _, rest = line.partition(' ')
        parts = word.split('.')
        op, saturated = parts[0], 'SAT' in parts
        words = _operands(rest)
        if op == 'CUT':
            source = _source(words[0])
            if source is None:
                return None
            out.append(('CUT', False, (None, ''), [source], None))
            continue
        dest, _, mask = words[0].partition('.')
        if op == 'LDC':
            m = re.fullmatch(r'buf(\d+)\[(\d+)\]', words[1])
            if not m:
                return None
            buffer, offset = int(m.group(1)), int(m.group(2))
            if 'U64' in parts:
                if buffer != 14:
                    return None
                handles[dest] = offset // 8
                continue
            out.append(('LDC4' if 'F32X4' in parts else 'LDC', saturated, (dest, mask or PLACES), [], (buffer, offset)))
            continue
        if dest != 'result_color0' and not re.fullmatch(r'R\d+', dest):
            return None
        if op == 'TEX':
            m = re.fullmatch(r'handle\((D\d+)\.x\)', words[2])
            source = _source(words[1])
            if not m or m.group(1) not in handles or source is None or words[3] != '2D':
                return None
            out.append(('TEX', saturated, (dest, mask or PLACES), [source], handles[m.group(1)]))
            continue
        if op not in SCALAR and op not in BINARY and op not in UNARY and op not in ('MAD', 'DP3', 'DP4', 'POW'):
            return None
        sources = [_source(w) for w in words[1:]]
        if any(s is None for s in sources):
            return None
        out.append((op, saturated, (dest, mask or PLACES), sources, None))
    return out


def buffers(text):
    """(the buffer of single numbers, the colours' buffer, [others]) of a fragment program; None where its single numbers come from
    more than one. The colours' is the one after the numbers'."""
    singles = {int(b) for b in re.findall(r'LDC\.F32 [^,]*, buf(\d+)\[', text)}
    if len(singles) != 1:
        return None
    numbers = singles.pop()
    every = {int(b) for b in re.findall(r'LDC\.\w+ [^,]*, buf(\d+)\[', text)}
    return numbers, numbers + 1, sorted(every - {numbers, numbers + 1, 14})


FED = ('light', 'eye')


def feeds(text):
    """{buffer: {byte: 'light' or 'eye'}} of the reads a fragment program makes of buffers beyond its numbers' and colours': a
    three-number direction whose first use meets another in a DP3 is the way the light travels; one whose first use takes a
    fragment input from it (or it from one) is the eye's place. None where a read is neither."""
    held = buffers(text)
    if held is None:
        return None
    lines = [line.strip() for line in text.split(chr(10))]
    out = {}
    for at, line in enumerate(lines):
        read = re.match(r'LDC\.F32X4 (R\d+)[.\w]*, buf(\d+)\[(\d+)\];', line)
        if not read or int(read.group(2)) not in held[2]:
            continue
        register, buffer, byte = read.group(1), int(read.group(2)), int(read.group(3))
        use = next((l for l in lines[at + 1:] if re.search(r'[ -]%s\b' % register, l.split(',', 1)[-1])), '')
        kind = 'light' if use.startswith('DP3') else 'eye' if use.startswith('ADD') and 'fragment.attrib' in use else None
        if kind is None:
            return None
        out.setdefault(buffer, {})[byte] = kind
    # (a buffer read in another way, or not through one of these, is not fed)
    others = {int(b) for l in lines for b in re.findall(r'LDC\.\w+ [^,]*, buf(\d+)\[', l) if not l.startswith('LDC.F32X4')}
    if set(held[2]) - set(out) or others & set(held[2]):
        return None
    return out


def worked(text, values, colours, picture, attributes):
    """The four numbers a fragment program writes, with `values` in its numbers' buffer, `colours` in the next, `picture(slot, u,
    v)` for its pictures and `attributes` {place: four numbers} as its inputs; None for a point the program cuts."""
    instructions = parse(text)
    numbers, coloured, _ = buffers(text)
    registers = {}

    def read(source):
        kind, which, swizzle, negated = source
        if kind == 'number':
            base = list(which)
        else:
            base = list(registers.get(which, [0.0] * 4) if kind == 'register' else attributes.get(which, (0.0,) * 4))
        if swizzle:
            base = [base[PLACES.index((swizzle * 4 if len(swizzle) == 1 else swizzle)[i])] for i in range(4)]
        return [-v for v in base] if negated else base

    for op, saturated, (dest, mask), sources, extra in instructions:
        got = [read(s) for s in sources]
        if op == 'CUT':
            if got[0][0] != 0.0:
                return None
            continue
        if op == 'LDC':
            value = [values[extra[1] // 4]] * 4
        elif op == 'LDC4':
            value = list(colours[extra[1] // 16])
        elif op == 'TEX':
            value = list(picture(extra, got[0][0], got[0][1]))
        elif op == 'MAD':
            value = [got[0][i] * got[1][i] + got[2][i] for i in range(4)]
        elif op in ('DP3', 'DP4'):
            value = [sum(got[0][i] * got[1][i] for i in range(3 if op == 'DP3' else 4))] * 4
        elif op == 'POW':
            value = [math.pow(got[0][0], got[1][0])] * 4
        elif op in SCALAR:
            value = [SCALAR[op](got[0][0])] * 4
        elif op in BINARY:
            value = [BINARY[op][0](got[0][i], got[1][i]) for i in range(4)]
        else:
            value = [UNARY[op][0](got[0][i]) for i in range(4)]
        if saturated:
            value = [min(max(v, 0.0), 1.0) for v in value]
        register = registers.setdefault(dest, [0.0] * 4)
        for c in mask:
            register[PLACES.index(c)] = value[PLACES.index(c)]
    return registers['result_color0']


def _number(value):
    return repr(float(value))


def _wgsl(source):
    kind, which, swizzle, negated = source
    if kind == 'number':
        base = 'vec4<f32>(%s)' % ', '.join(_number(n) for n in which)
    else:
        base = 'r' + which[1:] if kind == 'register' else 'a[%d]' % which
    if swizzle:
        base += '.' + (swizzle * 4 if len(swizzle) == 1 else swizzle)
    return '-(%s)' % base if negated else base


def shader_of(text):
    """The program as one shader function `program(a)`, `a` its inputs; it reads `numbers`, `colours`, `picture0..` and `sample0..`
    of the player's own head. None where the program is not read (`parse`, `buffers`)."""
    instructions, held = parse(text), buffers(text)
    fed = feeds(text) if held else None
    if instructions is None or held is None or fed is None:
        return None
    name = lambda register: 'colour0' if register == 'result_color0' else 'r' + register[1:]
    used = sorted({i[2][0] for i in instructions if i[2][0]} | {s[1] for i in instructions for s in i[3] if s[0] == 'register'},
                  key=lambda r: -1 if r == 'result_color0' else int(r[1:]))
    lines = ['fn program(a: array<vec4<f32>, 8>) -> vec4<f32> {']
    lines += ['    var %s = vec4<f32>(0.0);' % name(r) for r in used]
    for op, saturated, (dest, mask), sources, extra in instructions:
        got = [_wgsl(s) for s in sources]
        if op == 'CUT':
            lines.append('    if ((%s).x != 0.0) { discard; }' % got[0])
            continue
        if op == 'LDC':
            value = 'vec4<f32>(numbers[%d][%d])' % (extra[1] // 16, extra[1] % 16 // 4)
        elif op == 'LDC4':
            kind = fed.get(extra[0], {}).get(extra[1])
            value = 'feeds[%d]' % FED.index(kind) if kind else 'colours[%d]' % (extra[1] // 16)
        elif op == 'TEX':
            value = 'textureSample(picture%d, sample%d, %s.xy)' % (extra, extra, got[0])
        elif op == 'MAD':
            value = '%s * %s + %s' % tuple(got)
        elif op in ('DP3', 'DP4'):
            part = '.xyz' if op == 'DP3' else ''
            value = 'vec4<f32>(dot(%s%s, %s%s))' % (got[0], part, got[1], part)
        elif op == 'POW':
            value = 'vec4<f32>(pow(%s.x, %s.x))' % (got[0], got[1])
        elif op in SCALAR:
            value = 'vec4<f32>(%s)' % WGSL_SCALAR[op].format(got[0])
        elif op in BINARY:
            value = BINARY[op][1].format(*got)
        else:
            value = UNARY[op][1].format(got[0])
        if saturated:
            value = 'clamp(%s, vec4<f32>(0.0), vec4<f32>(1.0))' % value
        if op == 'LDC' and len(mask) == 1:
            lines.append('    %s.%s = numbers[%d][%d];' % (name(dest), mask, extra[1] // 16, extra[1] % 16 // 4))
        elif mask == PLACES:
            lines.append('    %s = %s;' % (name(dest), value))
        else:
            lines.append('    { let v = %s; %s }' % (value, ' '.join('%s.%s = v.%s;' % (name(dest), c, c) for c in mask)))
    lines += ['    return colour0;', '}', '']
    return '\n'.join(lines)


# The instructions whose every place is made from several places of their sources, and those made from the first alone.
ACROSS = ('DP3', 'DP4', 'DPH', 'NRM', 'TEX', 'XPD')
FIRST = ('RCP', 'RSQ', 'SIN', 'COS', 'EX2', 'LG2', 'POW')


def _made_of(word, at, op, registers):
    """The vertex's attributes the place `at` of an instruction `op` takes from its source `word`."""
    out = set()
    for kind, which, swizzle in re.findall(r'(vertex\.attrib\[|\bR)(\d+)\]?(?:\.([xyzw]+))?', word):
        swizzle = swizzle or PLACES
        swizzle = swizzle * 4 if len(swizzle) == 1 else swizzle
        if op in ACROSS:
            read = set(swizzle[:3 if op == 'DP3' else 4])
        elif op in FIRST:
            read = {swizzle[0]}
        else:
            read = {swizzle[min(at, len(swizzle) - 1)]}
        if kind == 'R':
            for place in read:
                out |= registers.get(('R' + which, place), set())
        else:
            out.add(int(which))
    return out


def eyes(fragment):
    """The inputs a fragment program takes from the eye's place (`feeds`)."""
    fed = feeds(fragment) if fragment else None
    out, lines = set(), [line.strip() for line in (fragment or '').split(chr(10))]
    for at, line in enumerate(lines):
        read = re.match(r'LDC\.F32X4 (R\d+)[.\w]*, buf(\d+)\[(\d+)\];', line)
        if read and (fed or {}).get(int(read.group(2)), {}).get(int(read.group(3))) == 'eye':
            use = next((l for l in lines[at + 1:] if re.search(r'[ -]%s\b' % read.group(1), l.split(',', 1)[-1])), '')
            out |= {int(k) for k in re.findall(r'fragment\.attrib\[(\d+)\]', use)}
    return out


def inputs(vertex, fragment=''):
    """{a fragment input's place: what it is worked from, 'colour', 'uv0', 'uv1', 'uv2', 'normal' or 'place'} of a vertex program,
    each register followed back, place by place, to the vertex's attributes it was made of; one the fragment program takes from
    the eye's place is 'place'."""
    registers, branched = {}, 0
    for line in vertex.splitlines():
        line = line.strip().rstrip(';').strip()
        word, _, rest = line.partition(' ')
        branched += word.startswith(('IF', 'REP')) - word.startswith(('ENDIF', 'ENDREP'))
        if not rest or word in ('OPTION', 'CBUFFER', 'ATTRIB', 'TEMP', 'LONG', 'SHORT', 'OUTPUT'):
            continue
        words = _operands(rest)
        m = re.fullmatch(r'(R\d+|result\.attrib\[\d+\]|result\.\w+)(?:\.([xyzw]+))?', words[0])
        if not m:
            continue
        dest, mask = m.groups()
        op = word.split('.')[0]
        made = {c: set().union(*[_made_of(w, PLACES.index(c), op, registers) for w in words[1:]]) for c in mask or PLACES}
        for c, of in made.items():
            registers[dest, c] = of | registers.get((dest, c), set()) if branched else of
    held = {}
    for (dest, _), of in registers.items():
        m = re.fullmatch(r'result\.attrib\[(\d+)\]', dest)
        if m:
            held.setdefault(int(m.group(1)), set()).update(of)
    out = {at: next(name for attribute, name in ATTRIBUTES if attribute in of) for at, of in held.items() if any(a in of for a, _ in ATTRIBUTES)}
    return {**out, **{at: 'place' for at in eyes(fragment)}}


def handles(data):
    """The samplers' names of a `.bnsh_fsh` file in the order of their handles in buffer 14, as the file's own table of the
    program's resources gives them: a dictionary of the names for each kind, and an array of the slots, the inputs' and outputs'
    ahead of the samplers'. None where the file holds no such table that reads."""
    def names(at):
        if data[at:at + 4] != b'_DIC':
            return None
        out = []
        for k in range(1, struct.unpack_from('<I', data, at + 4)[0] + 1):
            p = struct.unpack_from('<Q', data, at + 8 + 16 * k + 8)[0]
            out.append(data[p + 2:p + 2 + struct.unpack_from('<H', data, p)[0]].decode('latin-1'))
        return out
    for ptr in range(16, len(data) - 44, 8):
        dic = struct.unpack_from('<Q', data, ptr)[0]
        samplers = names(dic) if 0 < dic < len(data) - 8 else None
        if not samplers or not all(n.endswith(('WRAP', 'CLAMP', 'MIRROR', 'Tex', 'Texture')) for n in samplers):
            continue
        ahead = [names(struct.unpack_from('<Q', data, ptr - back)[0]) for back in (16, 8)]
        if any(a is None for a in ahead):
            continue
        at = struct.unpack_from('<I', data, ptr + 40)[0] + 4 * sum(map(len, ahead))
        slots = struct.unpack_from('<%di' % len(samplers), data, at)
        if sorted(slots) != list(range(len(samplers))):
            return None
        return [name for _, name in sorted(zip(slots, samplers))]
    return None


def of_folder(folder, material, textures):
    """(the program of `material` of the model in `folder` (`program_of`), its samplers in handle order), or (None, None)."""
    texts = []
    for end in ('.bnsh_fsh', '.bnsh_vsh'):
        path = os.path.join(folder, material['name'] + end)
        if not os.path.isfile(path):
            return None, None
        with open(path, 'rb') as f:
            texts.append(f.read())
    samplers = handles(texts[0])
    return program_of(material, textures, text_of(texts[0]), text_of(texts[1]), samplers), samplers


def program_of(material, textures, fragment, vertex, samplers):
    """What the player needs to draw a part of `material` (gfbmdl.load's, with the model's `textures`) by its own program, its
    samplers in their handles' order (`handles`): the
    shader text, the numbers and colours in the program's order, the pictures' names by handle, what each input is, how it is
    blended and culled. None where the program is not read, it reads a buffer of the scene, or the material says no blend."""
    values, blend = material['values'], material['values'].get('BlendMode')
    shader = shader_of(fragment) if fragment else None
    # (the player holds 64 numbers: a material with more is drawn where its program reads none past them)
    past = [int(n) for n in re.findall(r'LDC\.F32 [^,]*, buf\d+\[(\d+)\]', fragment or '') if int(n) >= 4 * 64]
    if shader is None or blend not in (0, 5) or past:
        return None
    named = {sampler: textures[i] for sampler, i in material['maps'] if 0 <= i < len(textures)}
    slots = [int(n) for n in re.findall(r'picture(\d)', shader)]
    samplers = samplers or []
    if any(name not in named for name in samplers) or max(slots, default=-1) >= min(len(samplers), 6):
        return None
    return dict(shader=shader, numbers=list(values.values())[:64], colours=[[*c[:3], 1.0] for c in material['colors'].values()][:8],
                pictures=[named[name] for name in samplers][:6], samplers=[re.sub('(WRAP|CLAMP|MIRROR|Tex)$', '', n) for n in samplers][:6], inputs=inputs(vertex or '', fragment),
                blend='solid' if blend == 0 else 'premultiplied' if values.get('PreMultiplieMode') == 1 else 'over',
                cull=int(values.get('CullMode', 0)), through=not material['switches'].get('DepthTest', True),
                depth=bool(material['switches'].get('DepthWrite', True)))
