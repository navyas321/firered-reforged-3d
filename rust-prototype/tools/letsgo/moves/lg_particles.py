"""A Let's Go particle file's emitters read into the move form's emitter record (FORM.md, "Particle files").

An emitter's block has no field names. The offsets below were set against Brilliant Diamond's named particle systems of the same
files and names (2,894 twin pairs); what did not follow its twin there is not read."""
import math
import re
import struct

import lg_particle

from . import bd_particles, lg_program

BLOCK = 0xac0
# (count word, table): keys of four floats, the last the time within a life (0 to 1)
COLOUR, ALPHA, COLOUR_2, ALPHA_2, GROW = (0x60, 0x3c0), (0x64, 0x440), (0x68, 0x4c0), (0x6c, 0x540), (0x70, 0x600)


def _f(b, at):
    return round(struct.unpack_from('<f', b, at)[0], 4)


def _i(b, at):
    return struct.unpack_from('<i', b, at)[0]


def _three(b, at):
    return [_f(b, at + 4 * i) for i in range(3)]


def turns(block):
    """The four angle triples a particle turns by, about its own axes: born (0x700), by chance (0x710), spin (0x720), spin by
    chance (0x730). An axis whose byte (0x8b0, 0x8b1, 0x8b2) is 0 takes no turn at all, whatever the triples hold for it
    (BUG-5e1a7c27: DIG's heap turned about every axis, and lies level in Let's Go)."""
    on = [block[0x8b0 + i] != 0 for i in range(3)]
    return [[v if on[i] else 0.0 for i, v in enumerate(_three(block, at))] for at in (0x700, 0x710, 0x720, 0x730)]


def _keys(b, where, wide):
    """[[time, value x wide]] of a table, as many keys as its count word says."""
    count, table = where
    n = _i(b, count)
    if not 0 < n <= 8:
        return []
    return [[_f(b, table + 16 * k + 12)] + [_f(b, table + 16 * k + 4 * i) for i in range(wide)] for k in range(n)]


# how the picture is laid on what is behind it
BLENDS = ('over', 'add', 'subtract', 'multiply', 'screen')
# the volume particles are born in, by its number (circle: the edge; disc: all of it; ball: a filled sphere; drum: a filled cylinder;
# line_z: a line along the emitter's z, in equal parts (13) or by chance (12); its length, centre and parts are words of its own)
SHAPES = ('point', 'circle', 'circle', 'disc', 'sphere', 'sphere', 'sphere', 'ball', 'cylinder', 'drum', 'box', 'block', 'line_z', 'line_z',
          'rectangle', 'mesh')


# How an emitter's cards stand, by the byte at 0x8aa: read against Brilliant Diamond's renderers of the same files and names (5 goes
# with `stretched`, 656 of 690; 2 with `upright`, 13 of 17; 4 with `flat`, 53 of 84). The other numbers are not known and face the eye.
# 6 is read from its own vertex programs: they build the particle from its flight and the emitter's upright alone (the long side
# the flight, the width level across it), with no view matrix in it: `along`.
STANDS = {2: 'upright', 4: 'flat', 5: 'stretched', 6: 'along'}


# The words of an emitter's material, plain bytes of the block, under Brilliant Diamond's names for the same numbers (read against its twin
# emitters; 0x901, 0x902, 0x904 and 0x905 by their place in the run).
SAID = ((0x8f8, '_ColorTextureExpression'), (0x8f9, '_AlphaExpression'), (0x8fa, '_ColorTexture1BlendType'), (0x8fd, '_AlphaTexture1BlendType'),
        (0x8fb, '_ColorTexture2BlendType'), (0x8fe, '_AlphaTexture2BlendType'), (0x900, '_ColorTexture0Channel'),
        (0x903, '_AlphaTexture0Channel'), (0x901, '_ColorTexture1Channel'), (0x902, '_ColorTexture2Channel'),
        (0x904, '_AlphaTexture1Channel'), (0x905, '_AlphaTexture2Channel'), (0x995, '_FresnelAlphaType'))


def said(block):
    """{name: number} of the words the block's material says."""
    return {name: block[at] for at, name in SAID}


# The kinds that are drawn (D-1714): 'colour', 'picture', 'mix', 'add' (how the two colours meet), 'gain', 'cut', 'erode' (how the alpha is
# made), 'channel' (which channel of each picture), 'join' (how the further pictures join the first), 'trail' (the strip's alpha at its ends)
# 'own' (a card that stands in its emitter's plane, 0x8aa 3: the game's part first) and 'stand' (a move's emitter at its own place and
# turned as it says, `stand` and `turned`), 'bend' (a distortion emitter, 0x908 = 1: it paints nothing and bends what is behind it).
# A kind that is not here is read and changes nothing (a distortion emitter then keeps its move from being made).
ON = frozenset(('colour', 'mix', 'add', 'gain', 'cut', 'erode', 'channel', 'own', 'join', 'stand', 'fade', 'light', 'bend', 'shift', 'lay', 'places', 'by_size', 'sound_companion', 'primitive_alpha', 'particle_spot', 'scene_hidden', 'blur_not_drawn', 'move_reset_all', 'camera_ground', 'animation_config', 'card_hang', 'clip_slot', 'model_spot', 'model_delete', 'one_axis_order', 'particle_colour', 'field_fog', 'trainers_other', 'trainer_seen', 'no_variant', 'light_bd', 'squared', 'sphere', 'ice01', 'own_grid', 'born_together', 'born_alike', 'light_third', 'light_shine', 'child_size', 'bd_push', 'stop_fade', 'converge', 'magnet', 'lit_rim', 'flicker', 'motion_12', 'rim_unseen', 'camera_file', 'stage_light_unseen', 'smoke_tone', 'light_norml', 'model_program', 'dissolve', 'sphere_parts', 'sphere_table'))
# How far a distortion's shift reaches: the number its program adds to the projected place, in units of the game's world.
BEND_REACH = 25.0


def switched(words):
    """The colour and alpha words of `words` whose kind is on; a number with no kind is kept, so its emitter says it."""
    colour, alpha = words['_ColorTextureExpression'], words['_AlphaExpression']
    out = {}
    if bd_particles.COMBINES.get(colour) in ON or colour not in bd_particles.COMBINES:
        out['_ColorTextureExpression'] = colour
    if {1: 'gain', 2: 'cut', 3: 'erode', 4: 'erode'}.get(alpha) in ON or alpha > 4:
        out['_AlphaExpression'] = alpha
    return out


def baked(words):
    """The channels and joins `made.lay` bakes into the picture, for the kinds that are on; none where neither is."""
    keys = [k for kind, part in (('channel', 'Channel'), ('join', 'BlendType')) if kind in ON for k in words if part in k]
    if keys and 'colour' in ON:
        keys.append('_ColorTextureExpression')      # 0: the picture's colour is not used (bd_particles.picture_of)
    return {k: words[k] for k in keys}


def stands_by_yaw(block):
    """0x8aa 7: the program turns the card's corner by the particle's own angles with the camera's yaw added about the upright,
    and reads no turn of the emitter's. With no angle of its own (born, by chance) it is an upright card that faces the eye's
    yaw; with one the card is not built (none of FireRed's moves' cards)."""
    born, chance = turns(block)[:2]
    return block[0x8aa] == 7 and not any(born + chance)


def _motion(block):
    """Falling, drag, turning, laying on and the shape of birth: what an emitter says only where it is not the usual."""
    e = {}
    fall = [round(_f(block, 0xbc) * _f(block, 0xb0 + 4 * i), 4) + 0.0 for i in range(3)]
    if any(fall):
        e['fall'] = fall
    if 0 < _f(block, 0xc0) < 1:
        e['drag'] = _f(block, 0xc0)
    _, _, spins, mores = turns(block)
    spin, more = spins[2], mores[2]
    if spin or more:
        e['spin'], e['spin_random'] = spin, 2 * more      # either way by the filed figure
        if 0 < _f(block, 0x72c) < 1:
            e['spin_drag'] = _f(block, 0x72c)
    across = [[spins[i], 2 * mores[i]] for i in range(2)]
    if any(v for axis in across for v in axis):     # about x and y: what a mesh tumbles by (PAY DAY's coins)
        e['spin_across'] = across
    size = _three(block, 0x9c0)
    stands = {**STANDS, **({3: 'own'} if 'own' in ON else {})}
    # (a card hung along its height and flying has a way of its own whatever its shape: the hang is along it, BUG-5e1a7c53)
    hung = _f(block, 0xd4) and any(_f(block, at) for at in (0x964, 0x968, 0x97c))
    if block[0x8aa] in stands and (stands[block[0x8aa]] != 'stretched' or size[1] > size[0] or hung):
        # (A square card along its flight keeps facing the eye: which way its sheet turns then is not read, and it was seen right so.)
        e['draw'] = stands[block[0x8aa]]
    if stands_by_yaw(block):
        e['draw'] = 'upright'
    # A card along its flight with byte 0x9da on is moved, each corner, by its speed x the word at 0x5f0 (its program): its own
    # length and 2 x word frames of its flight (BUG-5e1a7bb2), square and wide ones too, where they fly at all.
    if block[0x8aa] == 5 and block[0x9da] == 1 and _f(block, 0x5f0) and any(_f(block, at) for at in (0x964, 0x968, 0x97c)):
        e['draw'], e['stretch'] = 'stretched', [1.0, round(2 * _f(block, 0x5f0), 4)]
    e['blend'] = BLENDS[block[0x89e]] if block[0x89e] < len(BLENDS) else 'over'
    # 0x898 blending on (the render state: blend, depth test, its way, depth write). Off, the particle is a solid thing: written over
    # what is behind it, its alpha unused, and the blend word says nothing (CELEBRATE's ground, stones, coins: BUG-b2c8d680).
    if block[0x898] == 0:
        e['solid'], e['blend'] = True, 'over'
    if _f(block, 0x3b0) not in (0.0, 1.0):
        e['bright'] = _f(block, 0x3b0)
    e['shape'] = SHAPES[block[0x838]] if block[0x838] < len(SHAPES) else 'point'
    if 0 < _f(block, 0x840) < 6.28:
        e['arc'] = _f(block, 0x840)
        # The angle at 0x848 is the arc's middle where the byte at 0x83a is 0 (dash dust square behind the runner), and its
        # start where it is 1 (SURF's wave, 90 degrees at 315, stands square ahead only so). An arc that starts at random
        # (0x839) has none.
        start = round(_f(block, 0x848) - (0 if block[0x83a] == 1 else e['arc'] / 2), 4) + 0.0
        if start and block[0x839] == 0:
            e['arc_from'] = start
    return e


def switched_off(block, k):
    """Whether all three of picture `k`'s switches are off (slide 0xa51 + 0x10 k, turn 0xa52, size 0xa53): what it holds of times
    and slide is then left over from a copied emitter, and the game lays it once and still (BUG-5e1a7bfe, DARK PULSE's comb)."""
    return not any(block[0xa51 + 0x10 * k + i] for i in range(3))


def _slide(block):
    """[[times across, times down, across a frame, down a frame]] of the first two pictures: how often a picture lies over what
    wears it and how it slides. The block holds a set 0x50 long for each picture from 0x2c0: the slide a frame at its start, the
    times 0x20 on (read in the emitters' vertex programs). None where both lie once and stand; a picture that says no times lies
    once.
    The programs read `uv x times - (start + slide x age)` and the player adds its step, so the step is the file's, taken away."""
    out = []
    for k, at in enumerate((0x2e0, 0x330)):
        if switched_off(block, k):
            out.append([1.0, 1.0, 0.0, 0.0])
            continue
        times = [_f(block, at + 4 * i) or 1.0 for i in range(2)]
        out.append(times + [0.0 - _f(block, at - 0x20 + 4 * i) for i in range(2)])     # as the player adds them
    return out if out != [[1.0, 1.0, 0.0, 0.0]] * 2 else []


def places_of(block):
    """[the first picture's, the second's, the third's] place, each read whole from its own set at 0x2c0 + 0x50 k as the programs take it
    (only what is not once and still): `times` across and down, `slide` a frame, `at` the start, `chance` (that much either way, each
    particle its own), and what the player does not draw yet: `turn` (a frame, at start, by chance), `times_step`, `times_chance`.
    None where all lie once and stand."""
    out = []
    for k in range(3):
        o = 0x2c0 + 0x50 * k
        v = [round(x, 5) + 0.0 for x in struct.unpack_from('<15f', block, o)]
        one = {}
        for key, part in (('slide', v[0:2]), ('at', v[2:4]), ('chance', v[4:6]), ('times_step', v[6:8]), ('times_chance', v[10:12]), ('turn', v[12:15])):
            if any(part):
                one[key] = part
        times = v[8:10]
        if not any(v[6:8]) and not any(v[10:12]):
            times = [t or 1.0 for t in times]       # a picture that says no times lies once
        if times != [1.0, 1.0]:
            one['times'] = times
        if switched_off(block, k):
            one = {key: part for key, part in one.items() if key == 'turn'}
        # A picture drawn twice (the slot's repeat) lies about the middle of its first copy (`made_move.rs`, `placed`).
        repeat = block[lg_particle.SLOT_REPEAT + lg_particle.SLOT_REPEAT_STEP * k]
        if one and 0 < repeat <= 3:
            one['copies'] = [1 + (repeat & 1), 1 + (repeat >> 1 & 1)]
        out.append(one)
    return out if any(out) else None


# Where in a picture's set each of its numbers lies, by the sixteen bytes a program loads at once.
SET_AT = {'slide': 0, 'at': 0, 'chance': 16, 'times_step': 16, 'times': 32, 'times_chance': 32, 'turn': 48}


def read_places(where, vertex):
    """`where` (`places_of`) with only what the vertex program `vertex` reads of each set (each from its own place in the emitter's
    numbers, 0x2c0 + 0x50 k); None where it reads nothing that says a place, or no program is read."""
    loaded = {int(n) for n in re.findall(r'buf6\[(\d+)\]', vertex or '')}
    out = []
    for k, one in enumerate(where):
        base = 0x2c0 + 0x50 * k
        kept = {key: v for key, v in one.items() if key in SET_AT and any(base + SET_AT[key] + i in loaded for i in range(0, 16, 4))}
        if kept and 'copies' in one:
            kept['copies'] = one['copies']
        out.append(kept)
    return out if any(out) else None


# The directions of a ball cut in equal parts, by the engine's table number: the values of the public descriptions of the engine
# (2 the poles, 3 about a circle, then the corners of the tetrahedron, octahedron, cube, icosahedron, dodecahedron and the last two).
SPHERE_PARTS = (
    ((0, 1, 0), (0, -1, 0)),
    ((0, 1, 0), (-0.707107, -0.707107, 0), (0.707107, -0.707107, 0)),
    ((0, -1, 0), (0.471404, 0.333333, 0.816497), (0.471404, 0.333333, -0.816497), (-0.942809, 0.333333, 0)),
    ((0, 0, 1), (0, 1, 0), (0, 0, -1), (0, -1, 0), (1, 0, 0), (-1, 0, 0)),
    ((0.57735, 0.57735, -0.57735), (-0.57735, 0.57735, -0.57735), (-0.57735, 0.57735, 0.57735), (0.57735, 0.57735, 0.57735),
     (0.57735, -0.57735, -0.57735), (-0.57735, -0.57735, -0.57735), (-0.57735, -0.57735, 0.57735), (0.57735, -0.57735, 0.57735)),
    ((0.850651, 0, -0.525731), (0.850651, 0, 0.525731), (0.525731, -0.850651, 0), (0, -0.525731, 0.850651), (-0.525731, -0.850651, 0),
     (0, -0.525731, -0.850651), (0, 0.525731, -0.850651), (0.525731, 0.850651, 0), (0, 0.525731, 0.850651), (-0.850651, 0, 0.525731),
     (-0.525731, 0.850651, 0), (-0.850651, 0, -0.525731)),
    ((0.934172, -0.356822, 0), (0.934172, 0.356822, 0), (0.356822, 0, -0.934172), (0.57735, 0.57735, -0.57735), (0.57735, -0.57735, -0.57735),
     (0.356822, 0, 0.934172), (0.57735, -0.57735, 0.57735), (0.57735, 0.57735, 0.57735), (-0.934172, -0.356822, 0), (-0.934172, 0.356822, 0),
     (-0.356822, 0, 0.934172), (-0.57735, -0.57735, 0.57735), (-0.57735, 0.57735, 0.57735), (-0.356822, 0, -0.934172), (-0.57735, 0.57735, -0.57735),
     (-0.57735, -0.57735, -0.57735), (0, -0.934172, 0.356822), (0, 0.934172, 0.356822), (0, 0.934172, -0.356822), (0, -0.934172, -0.356822)),
    ((0.188492, 0.914958, -0.356822), (-0.400983, 0.914958, 0.045431), (0.193493, 0.939234, 0.28355), (0.729968, 0.68197, 0.045431),
     (-0.386986, 0.727076, -0.5671), (-0.223822, 0.68197, 0.696291), (0.642851, 0.514917, -0.567101), (0.475144, 0.537975, 0.696291),
     (-0.861296, 0.448979, -0.237881), (0.092495, 0.448981, -0.888741), (-0.762436, 0.514917, 0.391857), (0.968623, 0.071996, -0.237879),
     (0.903875, 0.171636, 0.391855), (-0.556309, 0.160992, -0.815231), (0.035359, 0.171639, 0.984525), (-0.574642, 0.071997, 0.815232),
     (0.574642, -0.071997, -0.815232), (0.556309, -0.160992, 0.815231), (-0.903875, -0.171636, -0.391855), (-0.968623, -0.071996, 0.237879),
     (-0.035359, -0.171639, -0.984525), (0.762436, -0.514917, -0.391857), (0.861296, -0.448979, 0.237881), (-0.475144, -0.537975, -0.696291),
     (-0.092495, -0.448981, 0.888741), (-0.642851, -0.514917, 0.567101), (0.223822, -0.68197, -0.696291), (0.386986, -0.727076, 0.5671),
     (-0.729968, -0.68197, -0.045431), (0.400983, -0.914958, -0.045431), (-0.193493, -0.939234, -0.28355), (-0.188492, -0.914958, 0.356822)),
)


# How a burst is dealt to a circle's equal parts (BUG-5e1a7bf6, design superpower-bolts; the meaning from public descriptions of the
# same particle library, not Let's Go's own program): 0 all parts at once, a burst bears count x parts; else it bears the count alone,
# each particle at one part by chance, or at the next in turn.
DEALT = 0x874
DEALT_AS = {1: 'chance', 2: 'next'}


def emitter(name, block, every=True):
    e = {'name': name, 'delay': _i(block, 0x7f4), 'duration': _i(block, 0x7fc), 'count': _f(block, 0x800), 'every': _i(block, 0x808) + 1,
         'life': _i(block, 0x8b8), 'life_random': round(_i(block, 0x8bc) / 100, 4),
         'size': _three(block, 0x9c0), 'size_random': [round(v / 100, 4) for v in _three(block, 0x9cc)],
         'speed': _f(block, 0x964), 'push': _f(block, 0x968), 'direction': _three(block, 0x96c),
         'radius': _three(block, 0x85c), 'position_random': _f(block, 0x810), 'follows': block[0x753] != 1}
    # What a part takes from the point it hangs on (the library's follow type, a reading): 0 place, turn and size; 1 nothing after
    # its birth; 2 the place alone.
    if block[0x753] == 2:
        e['place_only'] = True
    if block[0x838] == 2 and not _i(block, DEALT):    # the circle in equal parts, their number at 0x880: a burst is one to each (a reading)
        e['count'] *= max(1, _i(block, 0x880))
    if block[0x838] == 6 and 'sphere_parts' in ON and block[0x83d] > 1:
        # A ball in equal parts, their number at 0x83d: one emission bears one particle at each, the count word does not multiply it
        # (a reading: JUMP KICK's twenty rays; Brilliant Diamond's twins: the byte in 49 of 110 pairs, the count word in 25).
        # (the word at 0x874 says where a burst is born, as on a line, D-2342: 0 one at every part; 1 the count alone, each at a
        # part by chance; 2 the count alone, each at the next; BUG-5e1a7c59: WRAP's marks, 3 a burst, were 16)
        e['sphere_parts'] = block[0x83d]
        if not _i(block, DEALT):
            e['count'] = float(block[0x83d])
        elif _i(block, DEALT) == 1:
            e['parts_pick'] = 'chance'
    e.update(_motion(block))
    if block[0x838] in (12, 13):
        # A line has words of its own, its length and its centre (-1: from the node on, 0: about it, 1: up to it); the radius is
        # not the line's. Kind 13 stands in equal parts (their number), kind 12 by chance.
        e['line'] = [_f(block, 0x858), _f(block, 0x854)]
        if block[0x838] == 13 and _i(block, 0x888) > 0:
            e['line_parts'] = _i(block, 0x888)
            # The word at 0x874 says where a burst is born (D-2342, from public accounts of the library, a reading): 0 one at
            # every part at once, less by chance the share at 0x88c (a count above 1 bears no more: not settled); 1 the count
            # alone, each at a part by chance; 2 the count alone, each at the next part.
            if _i(block, DEALT) == 1:
                e['parts_pick'] = 'chance'
            elif not _i(block, DEALT) and every:
                e['count'] = e['line_every'] = float(e['line_parts'])
                if 0 < _i(block, 0x88c) <= 100:
                    e['line_less'] = round(_i(block, 0x88c) / 100, 4)
    if block[0x995] in (1, 2) and 'fade' in ON:
        # A part fades by how squarely its face is to the eye: a smooth step from the first number to the second (the file's
        # own program). Kinds 1 and 2 do the same sum.
        e['view_fade'] = [_f(block, 0x5c8), _f(block, 0x5cc)]
    slide = _slide(block)
    if slide:
        e['slide'] = slide
    if _f(block, 0x978) > 0 and e['push'] and any(e['direction']):
        # the angle in degrees the speed along the direction is thrown by, about it (a reading: no program works a particle's speed)
        e['spread'] = round(_f(block, 0x978), 3)
    if _f(block, 0x97c):        # a speed out from the emitter's upright axis (its meaning a reading from the files' numbers)
        e['outward'] = _f(block, 0x97c)
    if block[0x838] == 2 and _i(block, 0x880) > 1:      # in equal parts about the circle, so a burst stands one at each (BUG-5e1a7c27)
        e['parts'] = _i(block, 0x880)
        if _i(block, DEALT) in DEALT_AS:
            e['parts_pick'] = DEALT_AS[_i(block, DEALT)]
    if block[0x838] == 2 and block[0x839] == 1 and _f(block, 0x840) >= 6.28:    # each burst's circle starts at an angle by chance
        e['parts_start'] = 'chance'
    if block[0x838] == 2 and _f(block, 0x84c):       # each particle is thrown up to this many radians either way along the circle
        e['parts_scatter'] = round(_f(block, 0x84c), 4)
    if _f(block, 0xd8):         # the particle is drawn this far (game units) toward the eye: its program adds it to the view depth
        e['toward_eye'] = round(_f(block, 0xd8), 3)
    if 'card_hang' in ON and (_f(block, 0xd0) or _f(block, 0xd4)):    # the card hangs by half this share of its size
        e['pivot'] = [round(_f(block, 0xd0) / 2, 3), round(_f(block, 0xd4) / 2, 3), 0.0]
    # 0x755: stopped, the part's alpha falls to nothing over the frames at 0x768 (a reading: the bytes beside them are read by the
    # same layout, and the frame counts over every move's file are 10 to 40).
    if 'stop_fade' in ON and block[0x755] == 1:
        e['fade_out'] = _i(block, 0x768)
    if block[0x899] == 0:       # no depth test (the render state from 0x898: blend on, depth test, its way, depth write): a reading
        e['through'] = True
    # The turn a particle is born with, three angles from 0x700. A half turn alone is the lower jaw of a bite (the upper one's
    # picture turned over), and a mesh takes it; any other turn about the line of sight is a card's alone (`card_turn`).
    born, chance = turns(block)[:2]
    x, y, z = born
    if not x and not y and abs(abs(z) - math.pi) < 0.01:
        e['rotation'] = abs(z)
    if chance[2]:                                       # a random turn at birth; the turn all start with is not read
        e['turn_random'] = abs(chance[2])
    if block[0x7f2]:                                    # it fires by the distance it goes, not by the clock
        e['travels'] = True
        unit = _f(block, 0x824)                         # one particle each this far (read by its place after gravity: a reading)
        if unit > 0:
            e['per_unit'] = round(1 / unit, 6)
            del e['count'], e['every']
        # The least and the most of its way counted in one frame (0x828, 0x82c; no most: no bound). A reading (D-2332): it fits
        # TAKE DOWN's hoops, WATER GUN's tail and EMBER.
        if _f(block, 0x82c) > 0:
            e['way'] = [round(_f(block, 0x828), 3), round(_f(block, 0x82c), 3)]
        # Its room, the most particles it holds at once (BUG-5e1a7caf (c): LEECH SEED 3, QUIVER DANCE 5).
        if _i(block, 0x834) > 0:
            e['room'] = _i(block, 0x834)
    for key, where, wide in (('colour', COLOUR, 3), ('alpha', ALPHA, 1), ('colour_2', COLOUR_2, 3), ('alpha_2', ALPHA_2, 1), ('grow', GROW, 3)):
        keys = _keys(block, where, wide)
        if keys:
            e[key] = keys
    # without keys a colour (and an alpha) is one for the whole life, written beside them
    e.setdefault('colour', [[0.0] + _three(block, 0x9a0)])
    e.setdefault('alpha', [[0.0, _f(block, 0x9ac)]])
    # The block says which of the two an alpha is, the table over the life (2 or 3) or the one value beside (0, at 0x99e): where it says
    # the one value, what the table holds is a leftover (the same bytes say it for the colours: 0 at 0x99c is where no colour table is
    # written, in all 2,595 emitters). HYDRO PUMP's hit: its big star is 0.65 see-through, and its table's one key says 1.
    # A one value of 0 is one too where the program cuts (alpha expression 2: twice what the particle's and the pictures' alphas pass
    # one): only where the two pictures add up past one does it show, the dot's own shape (HYPER BEAM's sparks were square plates
    # under a table's 1). Without that word it is left as read: an emitter that would not be seen at all, not yet read.
    if block[0x99e] == 0 and (_f(block, 0x9ac) > 0 or block[0x8f9] == 2):
        e['alpha'] = [[0.0, _f(block, 0x9ac)]]
    second = _three(block, 0x9b0)                       # white is the usual, black what an unset block holds
    if second not in ([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]):
        e.setdefault('colour_2', [[0.0] + second])
    unread = set()
    if block[0x8aa] and block[0x8aa] not in STANDS and not (block[0x8aa] == 3 and 'own' in ON) and not stands_by_yaw(block):
        unread.add('stand %d' % block[0x8aa])      # only said: the card faces the eye
    # 0x908: 1 the first picture is a map that shifts the scene behind the part (its program's text); 2 it shifts where the second
    # picture is read, in shares of that picture, by the same strength with no other factor (its program's text). Its strength: 0x100, 0x104; over the life: the keys from 0x680, their
    # count at 0x74 (a reading); the mask scales the shift where 0x909 says (a reading).
    if block[0x908] == 1 and 'bend' in ON:
        e['bend'] = [_f(block, 0x100), _f(block, 0x104)]
        e['bend_over'] = _keys(block, (0x74, 0x680), 1)
        e['bend_reach'], e['bend_masked'] = BEND_REACH, block[0x909] == 1
    elif block[0x908] == 2 and 'shift' in ON:
        e['shift'] = [_f(block, 0x100), _f(block, 0x104)]
        e['bend_over'] = _keys(block, (0x74, 0x680), 1)
    elif block[0x908] == 1 or block[0x908] > 2:
        unread.add('distortion %d' % block[0x908])
    words = said(block)
    bd_particles.words(e, switched(words), unread)
    kept = baked(words)
    if kept:
        e['said'] = kept
        if any(v >= len(bd_particles.ALPHA_CHANNELS if 'Alpha' in k else bd_particles.COLOUR_CHANNELS) for k, v in kept.items() if 'Channel' in k):
            unread.add('picture channel')
        if any(v > 2 for k, v in kept.items() if 'BlendType' in k):
            unread.add('combine')
    if unread:
        e['unread'] = sorted(unread)
    if block[0x838] == 5 and 'sphere_table' in ON and block[0x83c] < len(SPHERE_PARTS):
        # A ball in equal parts by a table (0x83c, a reading of the public descriptions of the engine's volume kinds): one particle
        # at each of the table's points, flying out its way; the count word does not multiply it (EXPLOSION's 4, 4 and 6 rays).
        ways = SPHERE_PARTS[block[0x83c]]
        e.update(shape='points', points=[[*w, *w] for w in ways], count=float(len(ways)), sphere_parts=len(ways))
    return e


# A child emitter (an `EMTR` under another): the share of its parent particle's life, in hundredths, at which it starts, and what
# it takes over from that particle. Read against Brilliant Diamond's sub-emitters of the same files and names (135 pairs): the
# start is 0 to 60 where Diamond's is born with its parent, 90 to 100 where it is born at the parent's death; the byte at 0x7da goes
# with Diamond's "takes the rotation" (123 of 135) and 0x7de with "takes the colour" (120 of 135). Both are readings.
CHILD_AT = 0x7f8
CHILD_SCALED, CHILD_RATE = 0x7d9, 0x7ec
TAKES = ((0x7da, 'rotation'), (0x7de, 'colour'))


# The plugin parts that are taken for trails, and where each says how many frames its trail holds (a reading of the parts'
# values over the game's files)
TRAILS = {'EP02': 0x14, 'EP03': 0x18}
# Where each says the strip's alpha at its head, then at its tail: the two numbers after the history and the divide count (a reading)
TRAIL_ENDS = {'EP02': 0x1c, 'EP03': 0x20}


def trail(e, tag, body, world=False):
    """Adds the trail a plugin part gives the particles (`trail`, moves/FORM.md): as long as the frames it says, a share of
    their life; as wide as they are, of their own colour (readings). The alpha at its two ends is the file's, taken for an effect of the
    `world` (the wind's stripe fades to nothing at its tail); a move's waits for its kind to be on."""
    at = TRAILS.get(tag)
    frames = struct.unpack_from('<f', body, at)[0] if at is not None and len(body) >= at + 4 else 0
    if frames:
        e['trail'] = {'life': round(min(frames / max(e['life'], 1), 1.0), 4), 'width': 1.0, 'colour': [[0.0, 1.0, 1.0, 1.0]],
                      'alpha': [[0.0, 1.0]], 'world': True, 'dies': True, 'inherit': True}
        if (world or 'trail' in ON) and len(body) >= TRAIL_ENDS[tag] + 8:
            head, tail = (round(v, 4) for v in struct.unpack_from('<2f', body, TRAIL_ENDS[tag]))
            e['trail']['alpha'] = [[0.0, head], [1.0, tail]]
        e['trail_part'] = tag
        # EP03's first word: with 0 and 3 the file's own program runs the picture's u across the strip and its v from head to tail,
        # and with 3 it turns the strip by a formula of its own. The other words' and EP02's lines are not traced.
        word = struct.unpack_from('<I', body)[0]
        if tag == 'EP03' and (word == 0 or world and word == 3):      # (a move's word 3 waits: none is made)
            e['trail']['lay'] = 'across'
            if word == 3:
                e['trail']['facing'] = 'ribbon'


# An emitter's own animation parts: each stands for one number of its block, by its frames since the effect began (the particle
# step's: the emitter's delay is inside). tag: (the made row's field, how many of x, y, z say something).
ANIMATION = {'EASL': ('size_over', 3), 'EASS': ('radius_over', 3), 'EAES': ('scale_over', 3), 'EATR': ('count_over', 1),
             'EAOV': ('out_over', 1), 'EADV': ('push_over', 1), 'EAC0': ('own_colour', 3), 'EAA0': ('own_alpha', 1),
             'EAC1': ('own_colour_2', 3), 'EAA1': ('own_alpha_2', 1), 'EAER': ('tilt_over', 3), 'EAGV': ('fall_over', 1),
             'EAPL': ('life_over', 1)}
# The birth shape's and the emitter's own scale, x, y, z.
SHAPE_SCALE, SCALE = 0x868, 0x7a0


def keys_of(body, wide):
    """`[[frame, v1 .. v wide]]` of an animation part: a switch byte, a loop byte, a byte not read, a zero, the number of keys, a
    word, then x, y, z and the frame of each. Empty where it is off, loops, or the bytes are not that."""
    if len(body) < 12 or body[0] != 1 or body[1]:
        return []
    many = struct.unpack_from('<I', body, 4)[0]
    if not 1 <= many <= 8 or len(body) != 12 + 16 * many:
        return []
    keys = [struct.unpack_from('<4f', body, 12 + 16 * i) for i in range(many)]
    return [[round(k[3], 2) + 0.0] + [round(v, 4) + 0.0 for v in k[:wide]] for k in keys]


def keyed(e, tag, body, block):
    """Adds what an animation part says to the emitter's record, by its tag (moves/FORM.md, one line a field)."""
    if tag not in ANIMATION:
        return
    field, wide = ANIMATION[tag]
    keys = keys_of(body, wide)
    if not keys:
        return
    if field == 'count_over' and block[0x838] == 2 and not _i(block, DEALT):     # the circle in equal parts, as the constant's: one to each
        keys = [[f, v * max(1, _i(block, 0x880))] for f, v in keys]
    elif field == 'tilt_over':                          # the keys are degrees, the block's own turn radians
        keys = [[k[0]] + [round(math.radians(v), 4) + 0.0 for v in k[1:]] for k in keys]
    elif field == 'fall_over':                          # the fall's strength by the way it goes (0xb0), as `fall` is
        keys = [[f] + [round(v * _f(block, 0xb0 + 4 * i), 4) + 0.0 for i in range(3)] for f, v in keys]
    if field == 'count_over' and e.get('line_every'):   # one at every part, whatever the count's keys say above none
        e[field] = [[f, e['line_every'] if v > 0 else 0.0] for f, v in keys]
        return
    e[field] = keys


def scaled(e, block):
    """The constants of the birth shape's and the emitter's own scale, where no part says them by the frame: the radius is written
    already times the first (not a line's: its words are its own), the second is one key."""
    shape, own = _three(block, SHAPE_SCALE), _three(block, SCALE)
    if 'radius_over' not in e and shape != [1.0, 1.0, 1.0] and block[0x838] not in (12, 13):
        e['radius'] = [round(r * s, 4) + 0.0 for r, s in zip(e['radius'], shape)]
    if 'scale_over' not in e and own != [1.0, 1.0, 1.0]:
        e['scale_over'] = [[0.0] + own]


def strip_alone(e, vertex):
    """An emitter whose own program is a strip program (it reads the strip's numbers, buf9, and builds no card's corners) draws its strip
    and no card (BUG-5e1a7bf6: SUPERPOWER's black zigzags hung in the air)."""
    if 'trail' in e and vertex and 'buf9[' in vertex:
        e['draw'] = 'none'


# A strip program's lines that take the picture's across from the strip's side and its along from the place along the strip
STRIP_ACROSS = (re.compile(r'SGT\.F32 R\d+\.?\w*, vertex\.attrib\[0\]\.w, \{0, 0, 0, 0\}'), re.compile(r'MOV\.F R\d+\.?\w*, -vertex\.attrib\[1\]'))


def lies_across(e, vertex):
    """A strip lies as its own program lays it (BUG-5e1a7bf6: every one of Let's Go's battle `EP02` programs takes the picture's
    across from the strip's side and its along from the place along it; laid the other way SUPERPOWER's lightning lay sideways)."""
    if 'trail' in e and vertex and 'lay' in ON and all(line.search(vertex) for line in STRIP_ACROSS):
        e['trail']['lay'] = 'across'


FLICKER_WAVES = {8: 'cosine', 16: 'saw', 32: 'square'}      # the byte 0x9e7, one bit each (a reading)


def flickers(e, block, vertex):
    """An emitter's flicker of size and alpha (`flicker`, moves/FORM.md), where its own program loads the numbers at 0xe0:
    SUPERPOWER's chips swell and shrink between a fifth and their whole size (BUG-5e1a7bf6). An emitter that also flickers its
    height alone (0x9e6) loads a second pair that is not traced, and takes none."""
    wave, cycle = FLICKER_WAVES.get(block[0x9e7]), _f(block, 0xe8)
    what = [k for k, at in (('size', 0x9e5), ('alpha', 0x9e4)) if block[at]]
    if 'flicker' not in ON or not (vertex and 'buf6[224]' in vertex) or not wave or cycle <= 0 or block[0x9e6] or not what:
        return
    e['flicker'] = dict({'depth': round(_f(block, 0xe0), 4), 'cycle': round(cycle, 4), 'chance': round(_f(block, 0xf0), 4),
                         'start': round(_f(block, 0xf8), 4), 'wave': wave}, **{k: True for k in what})


def child(e, block, parent, life, size, of=None):
    """Adds to the record of a child emitter whose particles bear it (`born_of`, moves/FORM.md): `parent` the parent's place in the
    file's list, `life` the frames that one's particles live, which is as long as the child goes on from each, `size` the parent's.
    With the byte at `CHILD_SCALED` the child is as large as its parent's particle times the rate at `CHILD_RATE`, and its own size
    is not read (a reading: the byte stands between the velocity's and the turn's, and the children that have it mostly say no size
    of their own, one unit)."""
    e['born_of'] = {'emitter': parent, 'at': round(min(max(_i(block, CHILD_AT), 0), 100) / 100, 4),
                    'inherit': [what for at, what in TAKES if block[at]]}
    if 'child_size' in ON and block[CHILD_SCALED]:
        e['size'] = [round(v * _f(block, CHILD_RATE), 4) for v in size]
        e.pop('size_random', None)
        e['born_of']['inherit'].append('size')      # and it grows with the parent's as that stands at the birth
    if not block[ONCE]:             # marked once, it fires for its own Duration (BUG-5e1a7c2f: FIRE SPIN's bands bear one glow each)
        e['duration'] = life
    e.pop('tilt_frame', None)
    for field, _ in ANIMATION.values():     # keys are by the emitter's frames, and a child's emitter is its parent's particle
        e.pop(field, None)
    borne_on_a_turning_mesh(e, of)


def borne_on_a_turning_mesh(e, of):
    """A child born on the points of a mesh that turns by the frame (`of`, its parent's record, with `tilt_frame`) is born on the
    mesh as it stands: the parent's keys turn its birth points, its own tilt added (a reading: SURF's spray is born on the rolling
    crest's own 2143 vertices, `ew057_base_wave04`, and lay at the rest pose, a white lump beside the foe, BUG-5e1a7c43). The keys
    count from the effect's start, as the one parent particle's age does where it is born there."""
    if not of or not of.get('tilt_frame') or 'mesh' not in of or e.get('shape') != 'points':
        return
    own = e.get('tilt') or [0.0, 0.0, 0.0]
    e['tilt_over'] = [[k[0]] + [round(k[1 + a] + own[a], 4) for a in range(3)] for k in of['tilt_over']]


def takes_colour(e, parent):
    """A child that takes its parent's colour wears it IN PLACE of its own, not times it: ROCK THROW's chunks, a tan of their own
    born of a tan boulder, are tan in Let's Go and were nearly black multiplied (a reading of the real game's frames). Written into
    the child's record as the parent's colour stands at the birth, its alpha times the child's; the second colour stays the child's."""
    of = e.get('born_of')
    if not of or 'colour' not in of['inherit']:
        return

    def stood(keys, k):
        keys = keys or [[0.0, 1.0, 1.0, 1.0]]
        at = of['at']
        for a, b in zip(keys, keys[1:]):
            if a[0] <= at <= b[0]:
                return a[k] + (b[k] - a[k]) * ((at - a[0]) / (b[0] - a[0]) if b[0] > a[0] else 1.0)
        return keys[0][k] if at < keys[0][0] else keys[-1][k]

    bright = parent['bright'] if parent.get('bright', 0) > 0 else 1.0
    e['colour'] = [[0.0] + [round(stood(parent.get('colour'), k) * stood(parent.get('tint'), k) * bright, 4) for k in (1, 2, 3)]]
    e.pop('colour_low', None)
    share = stood([key[:2] for key in parent.get('alpha') or [[0.0, 1.0]]], 1) * stood([key[:2] for key in parent.get('tint_alpha') or [[0.0, 1.0]]], 1)
    if share != 1.0:
        for keys in ('alpha', 'alpha_low'):
            if e.get(keys) or keys == 'alpha':
                e[keys] = [[t, round(v * share, 4)] for t, v in e.get(keys) or [[0.0, 1.0]]]
    of['inherit'] = [what for what in of['inherit'] if what != 'colour']


def path_of(held):
    """[[frame, x, y, z]] of an emitter's own movement (its `EAET` part: three words, the second the number of keys, then a
    position and its frame each, the frames from the emitter's start); empty where the bytes are not that."""
    if len(held) < 12:
        return []
    n = struct.unpack_from('<I', held, 4)[0]
    if len(held) != 12 + 16 * n:
        return []
    keys = [struct.unpack_from('<4f', held, 12 + 16 * k) for k in range(n)]
    return [[round(t, 4), round(x, 4) + 0.0, round(y, 4) + 0.0, round(z, 4) + 0.0] for x, y, z, t in keys]


# An emitter's primitive: the mesh each of its particles is drawn as, named by its number at 0x8c8 of its block. READ: on every
# one of the game's particle files the numbers there are the ones the file's primitive table (`G3NT`) lists, or none.
PRIMITIVE = 0x8c8
# The primitive an emitter of shape `mesh` bears its particles on (EARTHQUAKE's crack: a flat mesh as wide as the field).
BIRTH_MESH = 0x878


def born_on(made, block, meshes):
    """An emitter born on a mesh of its file is born at that mesh's points (`points`), taken as they lie, in the game's units, and
    flies out the way each point faces (both readings). One whose particles get a speed out of a mesh with no ways keeps its shape.
    Where the number names no mesh of the file and the file holds one, it is that one (a reading: SURF's drops, born on its wave)."""
    mesh = meshes.get(struct.unpack_from('<Q', block, BIRTH_MESH)[0]) or (next(iter(meshes.values())) if len(meshes) == 1 else None)
    ways = mesh.get('normal') if mesh else None
    if made.get('shape') == 'mesh' and mesh and (ways or not made.get('speed') and not made.get('outward')):
        ways = ways or [[0.0, 0.0, 0.0]] * len(mesh['pos'])
        made.update(shape='points', points=[[*p, *w] for p, w in zip(mesh['pos'], ways)], radius=[1.0, 1.0, 1.0])
_PLACE = {0x0518: '<3f', 0x0519: '<3f', 0x0515: '<3e'}                  # a vertex's formats that are read
# A picture place's format, and what its number for a whole picture is: floats as they stand, else shares of a whole number.
_PICTURE = {0x0517: ('<2f', 1), 0x0512: ('<2e', 1), 0x0109: ('<2B', 255), 0x0209: ('<2b', 127), 0x0112: ('<2H', 65535),
            0x0212: ('<2h', 32767)}


def ten_bits(word):
    """[x, y, z] of a packed direction: ten bits each from the lowest, signed, 511 the whole."""
    return [round(max((((word >> at) & 1023) ^ 512) - 512, -511) / 511, 4) + 0.0 for at in (0, 10, 20)]


def _model_mesh(d, model, base):
    """The first shape of the model at `model` of a FRES, or None where it is not one that is read."""
    shape = struct.unpack_from('<Q', d, model + 0x30)[0]
    if d[shape:shape + 4] != b'FSHP':
        return None
    vertices, mesh = struct.unpack_from('<QQ', d, shape + 0x18)
    attributes = struct.unpack_from('<Q', d, vertices + 0x10)[0]
    sizes, strides = struct.unpack_from('<QQ', d, vertices + 0x38)
    start, wanted, buffers, _, count = struct.unpack_from('<IBBHI', d, vertices + 0x50)
    at, held = base + start, []
    for k in range(buffers):
        held.append((at, struct.unpack_from('<I', d, strides + 16 * k)[0]))
        at += (struct.unpack_from('<I', d, sizes + 16 * k)[0] + 7) // 8 * 8
    found = {}
    for k in range(wanted):
        text = struct.unpack_from('<Q', d, attributes + 16 * k)[0]
        name = d[text + 2:text + 2 + struct.unpack_from('<H', d, text)[0]]
        form = struct.unpack_from('>H', d, attributes + 16 * k + 8)[0]
        offset, buffer = struct.unpack_from('<HH', d, attributes + 16 * k + 12)
        found[name] = form, held[buffer][0] + offset, held[buffer][1]
    face, shapes, wide, indices = struct.unpack_from('<IIII', d, mesh + 0x20)
    if shapes != 3 or wide not in (1, 2) or b'_p0' not in found or found[b'_p0'][0] not in _PLACE:
        return None                                                     # triangles only
    form, first, stride = found[b'_p0']
    pos = [[round(v, 4) + 0.0 for v in struct.unpack_from(_PLACE[form], d, first + stride * i)] for i in range(count)]
    uv = [[0.0, 0.0] for _ in range(count)]
    if b'_u0' in found and found[b'_u0'][0] in _PICTURE:
        form, first, stride = found[b'_u0']
        stored, full = _PICTURE[form]
        uv = [[round(v / full, 4) + 0.0 for v in struct.unpack_from(stored, d, first + stride * i)] for i in range(count)]
    tris = list(struct.unpack_from('<%d%s' % (indices, 'H' if wide == 1 else 'I'), d, base + face))
    if max(tris, default=count) >= count:
        return None
    mesh = {'pos': pos, 'uv': uv, 'tris': tris}
    # The points' ways out (three signed ten-bit numbers): only a mesh that particles are born on asks for them (`born_on`).
    if b'_n0' in found and found[b'_n0'][0] == 0x020e:
        _, first, stride = found[b'_n0']
        mesh['normal'] = [ten_bits(struct.unpack_from('<I', d, first + stride * i)[0]) for i in range(count)]
    # A second set of places: kept for the emitters whose own program reads a picture at them (`second_places`).
    if b'_u1' in found and found[b'_u1'][0] in _PICTURE:
        form, first, stride = found[b'_u1']
        stored, full = _PICTURE[form]
        mesh['uv2'] = [[round(v / full, 4) + 0.0 for v in struct.unpack_from(stored, d, first + stride * i)] for i in range(count)]
    # The points' own alpha (four bytes, the last): a mesh fades where its file says, the beam to nothing at its end on the target.
    # Unsigned (255 is one), or signed (127 is one, below nothing is nothing): a ground ring, a cylinder, a bowl.
    if b'_c0' in found and found[b'_c0'][0] in (0x010b, 0x020b):
        form, first, stride = found[b'_c0']
        signed = form == 0x020b
        def of(i, k):
            byte = d[first + stride * i + k]
            return max(byte - 256 if byte > 127 else byte, 0) / 127 if signed else byte / 255
        alpha = [round(of(i, 3), 4) + 0.0 for i in range(count)]
        if min(alpha) < 1.0:
            mesh['alpha'] = alpha
        # The first three bytes: the point's own colour, kept for the emitters whose program multiplies by it (`own_colour`).
        colour = [[round(of(i, k), 4) + 0.0 for k in range(3)] for i in range(count)]
        if min(map(min, colour)) < 0.98:
            mesh['colour'] = colour
    return mesh


def primitives(d):
    """The meshes of a particle file's primitives (a FRES), a model each, in the order the file lists them; None for one that is
    not read; [] where the bytes are no such file."""
    try:
        if d[:8] != b'FRES    ':
            return []
        relocation = struct.unpack_from('<I', d, 0x18)[0]
        base = struct.unpack_from('<I', d, relocation + 0x10 + 24 + 8)[0]   # its second section holds the buffers
        out, model = [], d.find(b'FMDL', struct.unpack_from('<Q', d, 0x28)[0])
        while 0 <= model < relocation:
            out.append(_model_mesh(d, model, base))
            model = d.find(b'FMDL', model + 4)
        return out
    except (struct.error, IndexError):
        return []


def _meshes(data, flat):
    """{a primitive's number: its mesh} of a particle file."""
    held = next((s for s in flat if s['tag'] == 'G3PR'), None)
    table = next((s for s in flat if s['tag'] == 'G3NT'), None)
    if held is None or table is None:
        return {}
    numbers, at = [], table['data']
    while at + 12 <= len(data):
        number, ahead = struct.unpack_from('<QI', data, at)
        if not number:
            break
        numbers.append(number)
        if not ahead:
            break
        at += ahead
    return {n: m for n, m in zip(numbers, primitives(data[held['data']:])) if m}


# The byte beside the emission's numbers that says an emitter fires once: set on most of the moves' own, clear on the torches, mists
# and drips that stand in the world (a reading).
ONCE = 0x7f0
# The byte that marks a part never to die (a reading, from which parts carry it: of the made world's effects the cave fall's two, both
# light towers', Silph's fountain's base, LORELEI's ice and the S.S. ANNE's three sheets).
ENDLESS = 0x8a8


def kept_going(e, block):
    """`e` as the world plays it: an emitter not marked to fire once fires every `every` frames with no end."""
    if block[ENDLESS]:      # born once and never gone: nothing starts it again
        e['endless'] = True
        return e
    if not block[ONCE]:
        e['loop'] = True
        if 'every' in e:
            e['duration'] = e['every']
    elif 'mesh' in e:       # a waterfall's body, a tower of light: one is born as the last one ends (a reading)
        e['loop'] = True
        e['every'] = e['duration'] = e['life']
    return e


# How a colour table is read, one byte for each of the two colours: 3, every particle takes one of its keys whole (a reading: all 347
# emitters of this kind in the game's files have every key at time 0, all 2214 of the kind over the life have times).
PICKS = (('colour', 0x99c), ('colour_2', 0x99d))


def picked(e, block):
    """`e` with a colour table of that kind laid as steps, each colour holding its own equal share of 0 to 1 (`colour_pick`)."""
    for key, at in PICKS:
        keys = e.get(key, [])
        if block[at] == 3 and len(keys) > 1:
            n = len(keys)
            e[key] = [[round((i + end) / n, 4)] + keys[i][1:] for i in range(n) for end in (0, 1)]
            e['colour_pick'] = True
    return e


# Where an emitter stands inside its effect, three numbers in units (a reading: the gym's two thunder poles say 300 either way, the
# cave's drops 500 up, the fountain's froth 121, the top of its water column).
PLACE = 0x770


def stand(e, block):
    """`e` at its own place in its effect, as the key of its movement the player plays. A moving one's keys say where it is already
    (11 of the 19 move emitters that hold both begin at the very place, and added it stood twice as far out)."""
    place = _three(block, PLACE)
    if any(place) and 'path' not in e:
        e['path'] = [[0] + [round(a, 4) + 0.0 for a in place]]
    return e


# How an emitter is turned inside its effect: radians about x, y and z (HYPER BEAM's beam on the target says y 3.142: it flies in).
TURN = 0x788


# the byte of an emitter's block that says its pull is in the world's axes (Emission.IsWorldGravity); 0: in the emitter's own
WORLD_PULL = 0x7f1


def _player_turn(turn_of):
    """The turn `turn_of` as the player's three angles [x, y, z]: it turns about z first, then x, then y."""
    right, up, ahead = turn_of([1.0, 0.0, 0.0]), turn_of([0.0, 1.0, 0.0]), turn_of([0.0, 0.0, 1.0])
    x = math.asin(max(-1.0, min(1.0, -ahead[1])))
    if abs(ahead[1]) > 1 - 1e-6:
        # Straight up or down, z and y turn about one line: y carries all of it.
        y, z = math.atan2(-right[2], right[0]), 0.0
    else:
        y, z = math.atan2(ahead[0], ahead[2]), math.atan2(right[1], up[1])
    return [round(math.pi if v < -math.pi + 1e-4 else v, 4) + 0.0 for v in (x, y, z)]


def turned(e, block):
    """`e` turned as its emitter says: its push, its pull where the file says that is in the emitter's own axes (BUG-5e1a7c33: PAY
    DAY's coins hung in the air, pulled aside), and as `tilt` the shape of birth and the speed out of it. The file turns about x, then
    y, then z (a reading: the stat fall's rings run down in Let's Go, BUG-5e1a7ba6); `tilt` is that same turn said in the player's
    order, about z, then x, then y."""
    turn = _three(block, TURN)
    if any(turn):
        a, b, c = turn

        def turn_of(v):
            x, y, z = v
            y, z = y * math.cos(a) - z * math.sin(a), y * math.sin(a) + z * math.cos(a)
            x, z = x * math.cos(b) + z * math.sin(b), z * math.cos(b) - x * math.sin(b)
            x, y = x * math.cos(c) - y * math.sin(c), x * math.sin(c) + y * math.cos(c)
            return [x, y, z]

        e['direction'] = [round(v, 3) + 0.0 for v in turn_of(e['direction'])]
        # (a turn about one axis, or about x and y alone, is the same in both orders)
        e['tilt'] = _player_turn(turn_of) if c and (a or b) else turn
        if e.get('fall') and not block[WORLD_PULL]:
            e['fall'] = [round(v, 5) + 0.0 for v in turn_of(e['fall'])]
    return e


def card_turn(e, block):
    """A card's turn at birth about the line of sight, of any size (HARDEN's stars stand as an X: their upright picture an eighth
    turned). The sign is the spin's (a reading)."""
    z = turns(block)[0][2]
    if z and 'mesh' not in e and 'rotation' not in e:
        e['rotation'] = round(z, 4)
    return e


def born_turned(e, block):
    """A card in its emitter's plane or flat (0x8aa 3, 4) born turned by its block's angles at 0x700, by chance at 0x710, about x or
    y: its `turn3` as `own_turn` writes a mesh's, all three (a reading of program 3 of ew060_at_beam.ptcl: PSYBEAM's glow, a quarter
    about x and y, lies along the beam). Turned about z alone it keeps `rotation`."""
    born, chance = turns(block)[:2]
    if block[0x8aa] == 4:      # a flat card's chance about x or y would tip it off its ground: its program is not traced, left as it lies
        chance = [0.0, 0.0, 0.0]
    if 'mesh' in e or block[0x8aa] not in (3, 4) or not any((born[0], born[1], chance[0], chance[1])):
        return e
    turn = []
    for k in range(3):
        high, wide = born[k] + abs(chance[k]) / 2, abs(chance[k])
        high = high if high or not wide else wide / 2
        turn.append([round(high, 4) + 0.0, round(wide / high, 4) if wide else 0.0])
    e['turn3'] = turn
    e.pop('rotation', None)
    return e


def plane(e, block):
    """`e` whose card stands in its emitter's own plane (0x8aa 3) with that plane's turn, as the file says it."""
    turn = _three(block, TURN)
    if block[0x8aa] == 3 and 'mesh' not in e and any(turn):
        e['plane'] = turn
    return e


def half_turned(e):
    """A mesh born half turned keeps its `rotation`, which the player turns a mesh by about z (own_turn writes its `turn3` with it);
    one that also turns by chance at birth holds its move (the two cannot both be said)."""
    if 'rotation' in e and 'mesh' in e and 'turn_random' in e:
        e['unread'] = sorted(set(e.get('unread', ())) | {'starting half turn'})
    return e


def own_turn(e, block):
    """A mesh's turn at birth is about its own axes (`turn3`), its z by chance turning it about its own length: left to the upright,
    a bolt made along z swung round and crossed the eye. About x and y the particle's turn (0x700, by chance 0x710) lies with the
    emitter's own (0x788, by chance 0x794, either way); about z the player turns it by the particle's turn and chance as it does a
    card. A mesh born half turned holds `rotation`, said as its z pair too. The emitter's own turn is laid on a mesh only where its stand byte keeps
    it in the emitter's frame (3 to 6); one that faces the eye (0, 2, 7: the stat rise's rings, which lie level) takes the
    particle's turn and chance alone, and the emitter's turn places its births only. A card with a `plane` holds its emitter's own
    turn there and nowhere else; here only its chance (BUG-5e1a7bb5)."""
    # (a card that stands in its emitter's plane takes them too: each particle tipped by chance)
    if ('mesh' not in e and e.get('draw') != 'own') or 'turn3' in e:
        return e
    born, chance = turns(block)[:2]
    held = block[0x8aa] in (3, 4, 5, 6)
    emitter, either = (_three(block, 0x788), _three(block, 0x794)) if held else ([0.0] * 3, [0.0] * 3)
    if 'plane' in e:
        emitter = [0.0] * 3         # the plane says it, once: said here too, the player laid it twice
    turn = []
    for k in (0, 1):
        high = born[k] + emitter[k] + abs(chance[k]) / 2 + abs(either[k])      # the particle's chance lies either way
        wide = abs(chance[k]) + 2 * abs(either[k])
        high = high if high or not wide else wide / 2
        turn.append([round(high, 4) + 0.0, round(wide / high, 4) if wide else 0.0])
    about = [0.0, 0.0]      # about z a mesh born turned about x or y too keeps its own (`rotation` says it for one that is not)
    turned = 'rotation' in e and 'mesh' in e
    if turned:
        about = [round(e['rotation'], 4) + 0.0, 0.0]
    elif (born[0] or born[1]) and born[2] and 'rotation' not in e:
        high = born[2] + abs(chance[2]) / 2
        about = [round(high, 4) + 0.0, round(abs(chance[2]) / high, 4) if chance[2] and high else 0.0]
    if turned or 'turn_random' in e or any(v for v, _ in turn):
        e['turn3'] = turn + [about]
    return e


def lies_level(e, block):
    """A dish that takes light away and stands in its emitter's frame lies on the ground: its own axis, z, turned upright. A reading
    of Let's Go's film of JUMP KICK, and not of the file's turn (-30 degrees about x): the disc under the foot darkens the ground
    alone, never the sky or the trees behind it."""
    if e.get('blend') != 'subtract' or block[0x8aa] != 3 or not e.get('mesh'):
        return e
    pos = e['mesh']['pos']
    wide = max(math.hypot(x, y) for x, y, _ in pos)
    deep = max(z for _, _, z in pos) - min(z for _, _, z in pos)
    if deep < 0.7 * wide and min(math.hypot(x, y) for x, y, _ in pos) < 0.3 * wide:
        e['turn3'] = [[-1.5708, 0.0], [0.0, 0.0], list((e.get('turn3') or [[0.0, 0.0]] * 3)[2])]
        e.pop('tilt', None)
    return e


def faces_eye(e, block):
    """A mesh whose stand byte is 1 is turned to the eye: Brilliant Diamond's twins of 19 such meshes in the same effect files all
    say render alignment 3, Unity's Facing. So is a flat mesh in its own upright plane whose byte is 0 (BUG-5e1a7c8c, LEECH LIFE's
    ring on edge): the game's vertex program turns its points by the view's billboard matrix (buf5[192..224]), as a card's corners.
    A card faces the eye already."""
    pos = (e.get('mesh') or {}).get('pos')
    flat = bool(pos) and max(p[2] for p in pos) - min(p[2] for p in pos) < 1e-3
    if 'mesh' not in e or not (block[0x8aa] == 1 or (block[0x8aa] == 0 and flat)):
        return e
    e['stands'] = 'view'            # the turn Brilliant Diamond's view-aligned meshes get

    # A flat ring turned to the eye takes no chance turn about x or y, which would tip it edge on: PSYCHIC's rings stand
    # upright in the real game, and none of Brilliant Diamond's flat facing meshes holds such a turn (a reading).
    if flat and 'turn3' in e:
        e['turn3'] = [[0.0, 0.0] if k < 2 and share else [high, share] for k, (high, share) in enumerate(e['turn3'])]
    unread = [u for u in e.pop('unread', ()) if u != 'stand 1']
    if unread:
        e['unread'] = unread
    return e


def framed(e, block):
    """Says which part stands in its emitter's own frame (a card in its plane, a mesh its stand byte holds there), where the emitter
    turns by the frame: the player turns that part's picture with `tilt_over` (`tilt_frame`)."""
    held = block[0x8aa] in (3, 4, 5, 6) if 'mesh' in e else block[0x8aa] == 3
    if 'tilt_over' in e and held:
        e['tilt_frame'] = True
    return e


def converged(e, field):
    """An emitter's `FCOV` field draws its particles to its middle, the share at byte 16 of the way each frame (a reading: the field
    of the game's own effect tool; its first sixteen bytes, where a middle would stand, are nothing in all 39 such emitters)."""
    share = _f(field, 16)
    if 'converge' in ON and 0 < share <= 1:
        e['converge'] = round(share, 4)
    return e


def magnet(e, field):
    """An emitter's `FMAG` field pulls its particles to a point (`magnet` [power, x, y, z, and 1 or 0 for each axis it works on]):
    each frame `(point - place - speed) * power` is added to the speed (a reading: the effect tool's field magnet). Bytes 1 to 3
    switch the axes, the power stands at byte 4 and the point at byte 8, all from the emitter's middle. TOXIC's drops gather over
    the foe by it (BUG-ad706e76)."""
    power = _f(field, 4)
    axes = [int(bool(field[n])) for n in (1, 2, 3)]
    if 'magnet' in ON and power and any(axes):
        e['magnet'] = [round(power, 5), *[round(_f(field, at), 4) for at in (8, 12, 16)], *axes]
    return e


def cards_stand(e):
    """Only a mesh is drawn sliding: a card's slide is left out."""
    if 'mesh' not in e:
        e.pop('slide', None)
    return e


def at_second_places(made, block, programs):
    """Which of the emitter's two pictures its program reads at the mesh's second places, as `second_places`; a mesh no picture
    is read so on goes without them."""
    mesh = made.get('mesh')
    if not mesh or 'uv2' not in mesh:
        return
    number = struct.unpack_from('<I', block, lg_program.PROGRAM)[0]
    vertex, fragment = programs[number] if number < len(programs) else (None, None)
    slots = [s for s in lg_program.second_slots(vertex, fragment) if s < 2] if vertex and fragment else []
    if slots:
        made['second_places'] = slots
    else:
        made['mesh'] = {k: v for k, v in mesh.items() if k != 'uv2'}


def collided(made, tag, data):
    """The plane a set's particles meet (`FCOL`, 20 bytes: byte kind, byte world, two empty, float height, float keep, int hits, float
    slide; BUG-5e1a7c33, PAY DAY's coins lie on the floor in Let's Go): `ground` with all of them (src/made_move.rs, `Ground`)."""
    if tag == 'FCOL' and len(data) >= 20:
        height, keep, hits, slide = struct.unpack_from('<ffif', data, 4)
        made['ground'] = {'at': round(height, 4) + 0.0, 'keep': round(keep, 4) + 0.0, 'hits': hits, 'slide': round(slide, 4) + 0.0,
                          'kind': data[0], 'world': data[1] == 1}
    return made


def as_program(made, block, programs):
    """What the emitter's own program does stands over what its bytes say: the cut alpha stays only where the program cuts, and a
    third picture is worn only where the program reads one (BUG-5e1a7c2f: FIRE SPIN's ring says cut and holds three pictures; its
    program multiplies two and cuts nothing)."""
    number = struct.unpack_from('<I', block, lg_program.PROGRAM)[0]
    vertex, fragment = programs[number] if number < len(programs) else (None, None)
    if not fragment:
        return
    if made.get('alpha_cut') and not lg_program.cuts(fragment):
        del made['alpha_cut']
    if not lg_program.reads_third(vertex or '', fragment):
        made['no_third'] = True


def rimmed(made, block, programs):
    """The rim the emitter's own program lights (`lit_rim` [from, to, power, strength]), and the first colour alone where the
    program mixes it with itself (BUG-5e1a7c2f: FIRE SPIN's white-hot). Where a program adds the rim and its numbers are not
    where the reader knows them, the emitter is named in `unread`."""
    number = struct.unpack_from('<I', block, lg_program.PROGRAM)[0]
    vertex, fragment = programs[number] if number < len(programs) else (None, None)
    if 'lit_rim' not in ON:
        return
    if lg_program.mixes_itself(fragment):
        made['combine'] = 'colour'
        made.pop('mix', None)
    if not lg_program.adds_rim(fragment):
        return
    if 'buf6[1472]' in fragment and vertex and 'buf6[1664]' in vertex:
        made['lit_rim'] = [round(_f(block, at), 4) for at in (0x5c8, 0x5cc, 0x680, 0x684)]
    else:
        made['unread'] = sorted({*made.get('unread', ()), 'rim'})


def own_colour(made, block, programs):
    """A mesh's colour by point goes on only where the emitter's program multiplies by it."""
    mesh = made.get('mesh')
    if not mesh or 'colour' not in mesh:
        return
    number = struct.unpack_from('<I', block, lg_program.PROGRAM)[0]
    vertex, fragment = programs[number] if number < len(programs) else (None, None)
    if not (vertex and fragment and lg_program.reads_colour(vertex, fragment)):
        made['mesh'] = {k: v for k, v in mesh.items() if k != 'colour'}


def spun(e, raw):
    """`e` with its spin field: radians a frame about one axis (0 x, 1 y, 2 z), by which its particles are taken round (`orbit`).
    That axis 1 is the upright is a reading; the field's third number is a speed outward a frame (`orbit_out`)."""
    turn, axis, out = struct.unpack_from('<fIf', raw, 0)
    if turn and axis < 3:
        e['orbit'] = [round(turn, 5) if k == axis else 0.0 for k in range(3)]
        if out:
            e['orbit_out'] = round(out, 5)


def times_read(e, vertex):
    """A picture's times or slide that the mesh's own program never takes are not applied: that picture lies once, or stands. No
    program read: the file's numbers as they stand."""
    for slide, at, speed in zip(e.get('slide') or (), (736, 816), (704, 784)):
        if vertex and not lg_program.reads_times(vertex, at):
            slide[0] = slide[1] = 1.0
        if vertex and not lg_program.reads_slide(vertex, speed):
            slide[2] = slide[3] = 0.0


# The byte of an emitter's block that a set's covering emitter and its added copy both hold 1 at (7 of the game's 9 exact copies): a READING, such rows
# of one set draw their chance numbers as one, so they are born at the same places, sizes and turns (TAIL WHIP's star count in Let's Go's own
# pictures is that of one row, not two).
ALIKE = 0x757


def born_together(emitters, blocks):
    """Mesh parts of one file born alike (as many, as often, when and as long) with the same turn by chance (the block's twelve
    bytes from 0x710): each after the first says the first's place (`turns_with`), whose chance turns are then its own. The
    grouping is ours, from how the parts lie on each other (no seed word was found): the kind `born_together` switches it."""
    if 'born_together' not in ON:
        return
    first = {}
    for i, (e, block) in enumerate(zip(emitters, blocks)):
        chance = struct.pack('<3f', *turns(block)[1])
        if 'mesh' in e and any(chance) and 'born_of' not in e:
            key = (e.get('count'), e.get('every'), e.get('delay'), e.get('duration'), e.get('life'), bytes(chance))
            if key in first:
                e['turns_with'] = first[key]
            else:
                first[key] = i


DRAWN = 0x750


def undrawn(made, block):
    """An emitter its file says is not drawn (the byte at 0x750 is nothing: 34 of them, carriers of children, copies switched off, and
    EARTHQUAKE's `pri_guid`) has no card and no trail; its children are born as before (BUG-5e1a7be6: TAKE DOWN's comet twice)."""
    if not block[DRAWN]:
        made['draw'] = 'none'
        made.pop('trail', None)


def program_says(made, block, vertex, fragment):
    """What an emitter's own programs do with what was read. The picture program kills a texel whose alpha is at most the block's
    figure at 0x5e8 (`alpha_test`, where it is over 0). A vertex program that loads the gravity works the fall out itself, over the
    frames as a whole (`fall_whole`): g t^2/2, with drag d: g (t - (d^t - 1)/ln d)/(1 - d)."""
    out = {}
    at = round(_f(block, 0x5e8), 4)
    if at > 0 and fragment and 'buf6[1504]' in fragment and 'KIL' in fragment:
        out['alpha_test'] = at
    if 'fall' in made and vertex and 'buf6[176]' in vertex:
        out['fall_whole'] = True
    return out


def read(data, world=False, spins=False, first_speed=False, places=False, goes_on=False, every=True):
    """The emitters of a particle file's bytes, in the file's order, each with its set's name. `world`: an effect that stands in the
    world, whose emitters go on (`kept_going`). `spins`: a spin field (`FSPN`) is read (`spun`).
    `first_speed`: the share of its first speed a card may lose by chance (`speed_random`, at 0x98c in hundredths) is read: only
    BILL's scene asks, the number being unread elsewhere.
    `goes_on`: a move's emitters not marked to fire once fire every `every` frames until their step ends or stops them.
    `places`: each picture's own place (`places_of`) and whether the first only shifts the second (`shifted`), for `made.apart`."""
    if data[:4] != b'VFXB':
        raise lg_particle.ParticleError('not VFXB')
    flat = lg_particle.flatten(lg_particle.walk(data, 0x40))
    out, own = [], []                                       # the emitters, and each one's block
    meshes = _meshes(data, flat)
    archive = next((s for s in flat if s['tag'] == 'GRSN'), None)
    programs = lg_program.programs(data[archive['data']:archive['at'] + archive['size']]) if archive else []
    parents = {k['at']: e['at'] for e in flat if e['tag'] == 'EMTR' for k in e['kids'] if k['tag'] == 'EMTR'}
    placed = {}                                             # an emitter's place in `out`, by its section's
    for es in (s for s in flat if s['tag'] == 'ESET'):
        alike = None                                        # the set's first emitter that holds 1 at ALIKE
        for e in (k for k in flat if k['tag'] == 'EMTR' and es['at'] < k['at'] < es['at'] + es['size']):
            cuts = [k['at'] for k in e['attrs'] + e['kids'] if e['data'] < k['at'] < e['at'] + e['size']]
            block = data[e['data']:min(cuts + [e['at'] + e['size']])]
            if len(block) != BLOCK:
                raise lg_particle.ParticleError('an emitter block of %d bytes, not %d' % (len(block), BLOCK))
            made = emitter(lg_particle.cstr(data, e['data'] + 0x10), block, every)
            bred = parents.get(e['at']) in placed
            for part in e['attrs']:
                path = path_of(data[part['data']:part['at'] + part['size']]) if part['tag'] == 'EAET' else []
                if path:
                    # The keys count from the effect's start and the player counts from the emitter's: less its delay.
                    made['path'] = path if bred or world else [[k[0] - made['delay']] + k[1:] for k in path]
                trail(made, part['tag'], data[part['data']:part['at'] + part['size']], world)
                if not world:
                    keyed(made, part['tag'], data[part['data']:part['at'] + part['size']], block)
                    collided(made, part['tag'], data[part['data']:part['at'] + part['size']])
                if part['tag'] == 'FCOV':
                    converged(made, data[part['data']:part['at'] + part['size']])
                if part['tag'] == 'FMAG':
                    magnet(made, data[part['data']:part['at'] + part['size']])
                if spins and part['tag'] == 'FSPN':
                    spun(made, data[part['data']:part['at'] + part['size']])
            if first_speed and _f(block, 0x98c):
                made['speed_random'] = round(_f(block, 0x98c) / 100, 4)
            number = struct.unpack_from('<I', block, lg_program.PROGRAM)[0]
            if 'squared' in ON and number < len(programs) and lg_program.squares(programs[number][1]):
                made['squared'] = True
            if 'squared' in ON and number < len(programs):
                slots = lg_program.squared_slots(programs[number][1], said(block))
                if slots:
                    made['squared_slots'] = slots
                # A picture whose colour alone the program squares; the first is squared whole already where `squared` says so.
                whole = set(slots) | ({0} if made.get('squared') else set())
                colour = [k for k in lg_program.colour_squared_slots(programs[number][1]) if k not in whole]
                if colour:
                    made['colour_squared'] = colour
            made.update(program_says(made, block, *(programs[number] if number < len(programs) else (None, None))))
            if not world:                   # (a world effect born on a mesh is left as it stands)
                born_on(made, block, meshes)
                scaled(made, block)
            mesh = meshes.get(struct.unpack_from('<Q', block, PRIMITIVE)[0])
            mesh = mesh and {k: v for k, v in mesh.items() if k != 'normal'}
            if mesh:
                made['mesh'] = mesh
                at_second_places(made, block, programs)
                own_colour(made, block, programs)
                if made.get('alpha_erode') and 'colour' in made['mesh'] and number < len(programs) and lg_program.wears_after_points(programs[number][1]):
                    made['erode_points'] = True
                if 'colour' in made['mesh'] and number < len(programs) and lg_program.adds_points(*programs[number]):
                    made['points_added'] = True
                vertex = programs[number][0] if number < len(programs) else None
                times_read(made, vertex)
                middle = [lg_program.about_middle(vertex), lg_program.about_middle(vertex, 816)]
                if any(middle):     # its first two pictures lie about their middles (`made.wear`)
                    made['middle'] = middle
                if 'light' in ON:
                    # What the mesh's own program reads of its light tables: how far on the first is read, how much of the
                    # second is added.
                    made['lit'] = [_f(block, 0x680), _f(block, 0x684)]
            as_program(made, block, programs)
            if not world:
                rimmed(made, block, programs)
            if parents.get(e['at']) in placed:
                child(made, block, placed[parents[e['at']]], out[placed[parents[e['at']]]]['life'], out[placed[parents[e['at']]]]['size'], out[placed[parents[e['at']]]])
                takes_colour(made, out[placed[parents[e['at']]]])
            if places:
                where = places_of(block)
                # (a program may read fewer sets than its block holds, and no turn it holds by chance)
                number = struct.unpack_from('<I', block, lg_program.PROGRAM)[0]
                vertex = programs[number][0] if number < len(programs) else None
                if where and (vertex or made.get('draw') == 'stretched'):
                    where = read_places(where, vertex)
                if where:
                    made['places'] = where
                if block[0x908] == 2:
                    made['shifted'] = True
            if 'tilt_over' in made:     # the keys say the emitter's turn: the block's own is not laid on anything
                block = block[:TURN] + bytes(12) + block[TURN + 12:]
            if 'born_alike' in ON and not world and block[ALIKE] == 1:
                if alike is None:
                    alike = len(out)
                else:
                    made['shares'] = alike
            placed[e['at']] = len(out)
            own.append(block)
            picked(made, block)
            if world:
                turned(stand(made, block), block)
                plane(made, block)
                kept_going(made, block)
            elif goes_on and not block[ONCE] and not block[ENDLESS] and (made.get('count', 0) > 0 or made.get('per_unit')) and 'born_of' not in made:
                made['loop'] = True
                if 'every' in made:     # (one fired by the way it goes holds no count by the frame: its way bears on)
                    made['duration'] = made['every']
                if 'stand' in ON:
                    turned(stand(made, block), block)
            elif 'stand' in ON:
                turned(stand(made, block), block)
            # BUG-5e1a7c38: a move's part that holds the never-dies byte does not die of its age, and is born once, as in the world:
            # WATERFALL's rock and water went at their 100 frames in a set that runs 135, and showed the bare black scene.
            if goes_on and block[ENDLESS]:
                made['endless'] = True
            if not world and 'stand' in ON:
                plane(made, block)
            number = struct.unpack_from('<I', block, lg_program.PROGRAM)[0]
            out.append(framed(faces_eye(cards_stand(lies_level(own_turn(half_turned(born_turned(card_turn(made, block), block)), block), block)), block), block))
            strip_alone(out[-1], programs[number][0] if number < len(programs) else None)
            if not world:
                lies_across(out[-1], programs[number][0] if number < len(programs) else None)
                flickers(out[-1], block, programs[number][0] if number < len(programs) else None)
            undrawn(out[-1], block)
    born_together(out, own)
    return out
