"""Which of an emitter's pictures its own shader program reads at the mesh's second places.

A particle file carries its programs as readable assembly in a shader archive (BNSH, in its GRSN section); the emitter block
gives the number of its own. A mesh's two sets of places reach the vertex program in one input, vertex.attrib[1]: the first in
x and y, the second in z and w. What is worked out from z and w is followed through the vertex program into the fragment
program, to the picture reads it reaches."""
import re
import struct

PROGRAM = 0x914             # in the emitter block: the number of the emitter's program in the archive
PLACES = 'vertex.attrib[1]'
_XYZW = 'xyzw'
_REGISTER = re.compile(r'(R\d+|HC|RC|H\d+|D\d+|vertex\.attrib\[\d+\]|fragment\.attrib\[\d+\]|result\.attrib\[\d+\])(?:\.([xyzw]+))?')


def programs(section):
    """[(vertex text, fragment text)] of a particle file's shader archive, in the archive's order; [] where it is not read."""
    base = section.find(b'BNSH')
    if base < 0:
        return []
    b = section[base:]
    try:
        count, entries = struct.unpack_from('<I', b, 0x7c)[0], struct.unpack_from('<Q', b, 0x80)[0]

        def text(program, at):
            source = struct.unpack_from('<Q', b, struct.unpack_from('<Q', b, program + at)[0] + 8)[0]
            start, length = struct.unpack_from('<II', b, source + 0x14)
            found = b[source + start:source + start + length]
            return found.decode('latin1') if found[:4] == b'!!NV' else None

        out = []
        for i in range(count):
            program = struct.unpack_from('<Q', b, entries + 0x40 * i + 0x10)[0]
            out.append((text(program, 0x08), text(program, 0x28)))
        return out
    except struct.error:
        return []


# The cut alpha as a program works it: the picture's alpha and the particle's added, twice over, less two, held to 0 to 1.
CUT = re.compile(r'MAD\.F32\.SAT \w+\.\w, \w+(\.\w)?, \{2, 0, 0, 0\}(\.x)?, -\{2, 0, 0, 0\}')
# The handle of the third picture's slot.
THIRD = 'buf14[16]'


def cuts(fragment):
    return bool(CUT.search(fragment))


# The second colour added by the rim: the rim raised to a power, times a strength, times colour 1, on the body's colour.
RIM_POWER = re.compile(r'POW\.F32 (R\d)\.x, \1\.x, fragment\.attrib\[4\]\.y;\s*MUL\.F32 (R\d)\.x, \1, fragment\.attrib\[5\]\.y;\s*'
                       r'MAD\.F32 result_color0\.xyz, fragment\.attrib\[1\], \2\.x, R\d;')
# The body's colour as the first colour mixed with itself: whatever the pictures' colour, it is the first colour.
SELF_MIX = re.compile(r'MAD\.F32 (R\d)\.xyz, fragment\.attrib\[0\], -(R\d), fragment\.attrib\[0\];\s*MAD\.F32 R\d\.xyz, fragment\.attrib\[0\], \2, \1;')


def adds_rim(fragment):
    """Whether an emitter's fragment program adds its second colour by the rim."""
    return bool(fragment and RIM_POWER.search(fragment.replace('\r', '')))


def mixes_itself(fragment):
    """Whether an emitter's fragment program mixes its first colour with itself: its pictures give alpha alone."""
    return bool(fragment and SELF_MIX.search(fragment.replace('\r', '')))


def reads_third(vertex, fragment):
    return THIRD in vertex + fragment


# The first picture read, and within a few lines it times itself.
SQUARED = re.compile(r'TEX\S* (R\d)\.\w+, fragment\.attrib\[\d\], handle\(\S+\), 2D;\s*(?:(?!TEX)[^\n]*\n){0,3}?MUL\.F32 R\d\.\w+, \1, \1;')


HALF_OFF = re.compile(r'(?:MAD|ADD)\.F32 [^\n]*\{-0\.5, 0, 0, 0\}')
HALF_ON = re.compile(r'ADD\.F32 [^\n]*\{0\.5, 0, 0, 0\}')


def reads_times(vertex, at=736):
    """Whether an emitter's vertex program takes a picture's times (two numbers at byte `at` of the emitter's numbers)."""
    return any('buf6[%d]' % (at + k) in (vertex or '') for k in (0, 4))


def reads_slide(vertex, at=704):
    """Whether an emitter's vertex program takes a picture's slide a frame (two numbers at byte `at` of the emitter's numbers)."""
    return any('buf6[%d]' % (at + k) in (vertex or '') for k in (0, 4))


def about_middle(vertex, at=736):
    """Whether an emitter's vertex program lays a picture about its middle: after it takes that picture's times (at byte `at` of
    the emitter's numbers, the next picture's 80 on) it takes half off the place, and puts half on after. Else from the corner."""
    start = (vertex or '').find('buf6[%d]' % at)
    if start < 0:
        return False
    end = vertex.find('buf6[%d]' % (at + 80), start)
    off = HALF_OFF.search(vertex, start, end if end > 0 else len(vertex))
    return bool(off and HALF_ON.search(vertex, off.end(), end if end > 0 else len(vertex)))


def squares(fragment):
    """Whether an emitter's fragment program takes its picture times itself: the colour mix and the alpha come from the square."""
    return bool(fragment and SQUARED.search(fragment.replace('\r', '')))

def colour_squared_slots(fragment):
    """The pictures (by slot) whose colour the emitter's fragment program takes times itself, whether it reads the picture whole
    first or reads another between the sample and the product (BUG-5e1a7c3e: `squares` saw neither, and never a second picture)."""
    handle, live, out = {}, {}, set()
    for line in (fragment or '').replace('\r', '').split('\n'):
        line = line.strip().rstrip(';')
        named = re.match(r'LDC\.U64 (D\d+)\.x, buf14\[(\d+)\]', line)
        if named:
            handle[named[1]] = int(named[2]) // 8
            continue
        sample = re.match(r'TEX\S* (R\d+)(?:\.(\w+))?, \S+, handle\((D\d+)\.x\), 2D', line)
        if sample:
            for c in 'xyzw':
                live.pop((sample[1], c), None)
            for c in sample[2] or 'xyzw':
                live[sample[1], c] = (handle.get(sample[3]), c)
            continue
        step = re.match(r'(\w+)\.\S+ (R\d+)(?:\.(\w+))?, (.*)', line)
        if not step:
            continue
        mask = step[3] or 'xyzw'
        args = [a.strip() for a in step[4].split(',')]
        if step[1] in ('MUL', 'MAD') and len(args) > 1 and args[0] == args[1]:
            register, _, swizzle = args[0].partition('.')
            for c in mask:
                slot, component = live.get((register, swizzle[min('xyzw'.index(c), len(swizzle) - 1)] if swizzle else c), (None, None))
                if slot is not None and component in 'xyz':
                    out.add(slot)
        for c in mask:
            live.pop((step[2], c), None)
    return sorted(out)


def squared_slots(fragment, words):
    """The pictures (by slot) whose alpha the emitter's fragment program takes times itself: the component each picture's alpha comes
    from (its channel word: `a`, or `r` at 1), followed from its sample to a product with itself. A sample placed by a swizzled
    coordinate counts as any other."""
    handle, live, out = {}, {}, set()
    for line in (fragment or '').replace('\r', '').split('\n'):
        line = line.strip().rstrip(';')
        named = re.match(r'LDC\.U64 (D\d+)\.x, buf14\[(\d+)\]', line)
        if named:
            handle[named[1]] = int(named[2]) // 8
            continue
        sample = re.match(r'TEX\S* (R\d)(?:\.(\w+))?, \S+, handle\((D\d+)\.x\), 2D', line)
        if sample:
            for c in 'xyzw':
                live.pop((sample[1], c), None)
            for c in sample[2] or 'xyzw':
                live[sample[1], c] = (handle.get(sample[3]), c)
            continue
        step = re.match(r'(\w+)\.\S+ (R\d)(?:\.(\w+))?, (.*)', line)
        if not step:
            continue
        mask = step[3] or 'xyzw'
        args = [a.strip() for a in step[4].split(',')]
        if step[1] in ('MUL', 'MAD') and len(args) > 1 and args[0] == args[1]:
            register, _, swizzle = args[0].partition('.')
            for c in mask:
                slot, component = live.get((register, swizzle if len(swizzle) == 1 else c), (None, None))
                if slot is not None and component == ('x' if words.get('_AlphaTexture%dChannel' % slot) == 1 else 'w'):
                    out.add(slot)
        for c in mask:
            live.pop((step[2], c), None)
    return sorted(out)


# A wearing program that multiplies the picture by the point's own alpha before it takes the wear off (STAT RISE's `up` cone).
POINTS_FIRST = re.compile(r'MAD\.F32 (R\d)\.x, fragment\.attrib\[5\]\.w, \1, -fragment\.attrib\[0\]\.w')


ADDS_POINTS = re.compile(r'ADD\.F32(?:\.SAT)? result_color0\.xyz, R\d+, fragment\.attrib\[(\d+)\];')


def adds_points(vertex, fragment):
    """Whether an emitter's fragment program adds its point's own colour (the vertex program's `vertex.attrib[3]`, handed on) to
    what it made of its pictures, where every other one multiplies by it."""
    added = fragment and ADDS_POINTS.search(fragment)
    return bool(added and vertex and 'MOV.F result.attrib[%s], vertex.attrib[3];' % added.group(1) in vertex)


def wears_after_points(fragment):
    """Whether an emitter's fragment program takes its wear off the picture already multiplied by the point's alpha."""
    return bool(fragment and POINTS_FIRST.search(fragment))


def _whole(lines):
    """The lines (by number) of the IFs and ENDIFs that close with nothing after them but the end: such an IF holds all that is
    left of the program, so what is written inside it is written."""
    opened, pairs, elses = [], [], set()
    for n, line in enumerate(lines):
        if line.startswith('IF '):
            opened.append(n)
        elif line.startswith('ELSE') and opened:
            elses.add(opened[-1])
        elif line.startswith('ENDIF') and opened:
            pairs.append((opened.pop(), n))
    return {n for start, end in pairs if start not in elses and all(x in ('', 'END') or x.startswith('ENDIF') for x in lines[end + 1:]) for n in (start, end)}


def _followed(text, seed):
    """Runs through a program's lines in order, carrying which components hold something worked out from `seed`. Gives the
    components so held at the end and the picture slots read at such a place. A write inside an IF leaves what was held,
    but for an IF that holds all that is left of the program (`_whole`)."""
    held, inside, read, slots = set(seed), 0, [], {}
    lines = [x.strip().rstrip(';').replace('result_color0', 'result.color') for x in text.split('\n')]
    whole = _whole(lines)
    for n, line in enumerate(lines):
        if n in whole:
            continue
        if line.startswith('IF '):
            inside += 1
            continue
        if line.startswith('ENDIF'):
            inside -= 1
            continue
        handle = re.match(r'LDC\.U64 (D\d+)\.x, buf\d+\[(\d+)\]', line)
        if handle:
            slots[handle.group(1)] = int(handle.group(2)) // 8
            continue
        found = re.match(r'(\S+) (.*)', line)
        if not found or found.group(1) in ('TEMP', 'ATTRIB', 'OUTPUT', 'CBUFFER', 'OPTION', 'SHORT', 'LONG'):
            continue
        op = found.group(1)
        parts = [x.strip() for x in re.split(r',(?![^{]*\})', found.group(2))]
        to = re.match(r'(R\d+|HC|RC|H\d+|result\.attrib\[\d+\]|result\.color\w*)(?:\.([xyzw]+))?', parts[0])
        if not to:
            continue
        name, mask = to.group(1), to.group(2) or _XYZW
        sources = [m.groups() for part in parts[1:] for m in _REGISTER.finditer(part)]
        if op.startswith('TEX'):
            at, swizzle = sources[0]
            swizzle = swizzle or _XYZW
            used = swizzle[:2] if len(swizzle) != 1 else swizzle
            picture = re.search(r'handle\((D\d+)', found.group(2))
            if picture and any((at, c) in held for c in used) and picture.group(1) in slots:
                read.append(slots[picture.group(1)])
            now = [False] * 4
        else:
            # A dot product and its like take every component of each source to every one written; the rest go component by component.
            across = op.startswith(('DP', 'NRM', 'XPD', 'LIT', 'RFL'))
            now = []
            for k, c in enumerate(_XYZW):
                of = False
                for register, swizzle in sources:
                    if across:
                        used = swizzle or _XYZW
                    elif not swizzle:
                        used = c
                    else:
                        used = swizzle if len(swizzle) == 1 else swizzle[k:k + 1]
                    of = of or any((register, x) in held for x in used)
                now.append(of)
        for k, c in enumerate(_XYZW):
            if c in mask:
                if now[k]:
                    held.add((name, c))
                elif not inside:
                    held.discard((name, c))
    return held, sorted(set(read))


def reads_colour(vertex, fragment):
    """Whether a program pair works the colour it gives out from the mesh's own colour (vertex.attrib[3])."""
    held, _ = _followed(vertex, {('vertex.attrib[3]', c) for c in 'xyz'})
    passed = {(name.replace('result.', 'fragment.'), c) for name, c in held if name.startswith('result.attrib')}
    return any(name.startswith('result.color') for name, _c in _followed(fragment, passed)[0])


def second_slots(vertex, fragment):
    """The picture slots (0 the first picture, 1 the second) that a program pair reads at the mesh's second places."""
    held, _ = _followed(vertex, {(PLACES, 'z'), (PLACES, 'w')})
    passed = {(name.replace('result.', 'fragment.'), c) for name, c in held if name.startswith('result.attrib')}
    return _followed(fragment, passed)[1]
