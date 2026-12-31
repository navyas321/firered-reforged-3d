"""R15: a gate FireRed has and Let's Go has no piece for is made by rule along its cells, as FireRed draws it: Surge's electric beam (two bright
bars between two posts), Cinnabar's quiz gate (a low barrier of two rails) and the Mart's counter. It wears Let's Go's own material where the
zone's model has one for it (its counter's, its rope poles'), else one flat colour of ours."""
import math
import os
import random
import struct
import tempfile

from PIL import Image, ImageDraw, ImageFilter

UNITS = 100.0
BONE = dict(name='gate', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))
OWN = {'worn': (150, 106, 68, 255), 'sand_mark': (170, 146, 98, 255), 'face_blue': (64, 124, 172, 255), 'face_band': (48, 100, 150, 255), 'face_trim': (232, 240, 248, 255), 'face_shade': (136, 160, 176, 255), 'face_frame': (32, 68, 120, 255), 'face_pane': (96, 164, 232, 255), 'face_sky': (192, 224, 248, 255), 'face_glass': (112, 170, 248, 255), 'face_green': (188, 230, 168, 255), 'braille_dot': (255, 230, 65, 255), 'socket_side': (112, 108, 120, 255), 'socket_frame': (72, 66, 80, 255), 'socket_stone': (168, 174, 176, 255), 'socket_light': (236, 236, 218, 255), 'socket_hole': (62, 62, 60, 255), 'bm_combg_made': (0, 0, 0, 255), 'wall_cap': (238, 238, 232, 255), 'wall_counter': (222, 232, 244, 255), 'ice': (168, 214, 240, 255), 'dress_floor': (150, 168, 132, 255), 'dress_wall': (196, 180, 156, 255), 'gate_post': (90, 94, 110, 255), 'gate_beam': (110, 235, 255, 255), 'gate_barrier': (232, 116, 60, 255), 'gate_counter': (222, 232, 244, 255), 'flap_face': (180, 180, 164, 255), 'flap_lip': (238, 238, 232, 255), 'flap_line': (205, 82, 65, 255), 'phone_body': (214, 196, 140, 255), 'phone_hand': (60, 62, 74, 255), 'screen_rim': (44, 48, 60, 255), 'switch_rim': (112, 104, 92, 255), 'switch_plate': (204, 168, 72, 255), 'stall_pole': (156, 116, 150, 255), 'awning_cloth': (240, 228, 72, 255), 'awning_edge': (224, 156, 0, 255), 'arrow_paint': (248, 208, 48, 255), 'ruby_stone': (216, 40, 72, 255), 'sapphire_stone': (40, 96, 216, 255), 'screen_light': (150, 232, 240, 255), 'rail_paint': (64, 140, 96, 255), 'metal': (168, 176, 188, 255), 'drape': (168, 44, 60, 255), 'plush': (232, 150, 160, 255), 'stone': (178, 180, 176, 255), 'rug_edge': (132, 48, 48, 255), 'rug_cloth': (186, 84, 72, 255), 'stud_ring': (78, 66, 104, 255), 'post_stone': (188, 200, 214, 255), 'post_band': (112, 116, 136, 255), 'post_cap': (234, 240, 248, 255), 'post_ring': (84, 84, 96, 255), 'post_foot': (196, 198, 204, 255), 'stud_blue': (80, 130, 184, 255), 'lamp_orange': (248, 112, 40, 255), 'temple_brick': (214, 194, 98, 255), 'temple_lattice': (72, 74, 100, 255), 'temple_ledge': (232, 222, 164, 255), 'temple_shaft': (226, 208, 122, 255), 'temple_foot': (124, 120, 132, 255), 'temple_step': (236, 228, 176, 255), 'pool': (74, 116, 172, 255), 'pool_light': (104, 150, 200, 255), 'blot_face': (164, 172, 170, 255), 'gilt_head': (228, 204, 56, 255), 'gilt_side': (232, 204, 72, 255), 'gilt_frame': (204, 164, 48, 255), 'gilt_pale': (246, 232, 152, 255), 'box_grey': (140, 140, 156, 255), 'box_light': (192, 200, 224, 255), 'box_dark': (58, 58, 107, 255), 'box_slot': (99, 99, 123, 255), 'cage_orange': (232, 160, 72, 255), 'cage_bar': (112, 112, 140, 255), 'braille_plate': (205, 205, 180, 255), 'braille_lip': (230, 230, 205, 255), 'braille_shade': (164, 164, 148, 255), 'braille_edge': (123, 123, 106, 255), 'braille_side': (74, 65, 74, 255), 'snow': (240, 246, 252, 255), 'snow_rim': (123, 180, 230, 255), 'snow_shade': (168, 196, 232, 255), 'dimple': (226, 212, 180, 255), 'crack': (70, 40, 40, 255), 'gravel': (150, 146, 146, 255), 'carpet_edge': (232, 224, 160, 255), 'carpet_cloth': (96, 128, 184, 255), 'way_light': (236, 222, 170, 255), 'speck': (222, 218, 196, 255), 'pebble': (208, 232, 240, 255)}
WORN = {'gym_barrier': 'pole', 'barrier': 'pole', 'counter': 'counter', 'floor_switch': 'switch'}      # a word in the zone's own material's name
KINDS = ('electric_beam', 'gym_barrier', 'barrier', 'counter', 'flap')
LONG = ('rail', 'handrail', 'counter')      # the furnishing kinds made as long as their cells


# FireRed's braille plates, pixel for pixel: the four rows (8 to 11 of the cell's 16) its yellow dots stand in (metatiles 350 to 353 of
# Mt. Ember; the Sapphire Room's sign has a dot fewer), and the colour of each row of the plate from its top (BUG-5e1a7c2a)
BRAILLE_DOTS = {3: ('.......#.#..#....#...#.#.#..#....#...#.#.#......', '......#.#.##..#....#..#.#.##..#....#..#.#.......', '.......#.#..#.##.#.#.#...#..#.##.#.#.#...#......', '......#.#..#.#..#...#.#.#..#.#..#...#.#.#.......'),
                1: ('.......#.#......', '......#.#.......', '.......#.#......', '......#.#.......'),
                'sapphire': ('.......#.#......', '......#.........', '.......#.#......', '......#.#.......')}
BRAILLE_ROWS = ('braille_edge', 'braille_plate', 'braille_plate', 'braille_lip') + ('braille_plate',) * 9 + ('braille_shade',) * 2 + ('braille_edge',)


def parts(kind, length):
    """[(own material, (x0, x1, y0, y1, z0, z1))] of a gate `length` cells long, along x about its middle, on the floor; `dress_floor` and
    `dress_wall`: an added place's floor tile (its top at the floor) and wall block of one cell."""
    a, b = -length / 2, length / 2
    if kind == 'dress_studs':      # FireRed's two rows of studs on a Tanoby block's south face, over dress_wall's z 0.5
        return [(kind_, (x - w, x + w, y - h, y + h, 0.5, out)) for y in (0.2, 0.52) for x in (-0.25, 0.25)
                for kind_, r, out in (('stud_ring', 0.125, 0.53), ('stud_blue', 0.072, 0.55)) for w, h in ((r, r * 0.45), (r * 0.78, r * 0.78), (r * 0.45, r))]
    if kind in ('cage', 'cage_wire'):      # FireRed's cage over a block of two cells by two (BUG-5e1a7c2e): posts and rails, wire on its sides
        e, t, high = 0.9, 0.035, 1.15
        if kind == 'cage_wire':
            return [('metal', (-e, e, 0.06, high - 0.06, s - 0.01, s + 0.01)) for s in (-e, e)] + [('metal', (s - 0.01, s + 0.01, 0.06, high - 0.06, -e, e)) for s in (-e, e)]
        posts = [(x, z) for x in (-e, 0.0, e) for z in (-e, 0.0, e) if x or z]
        return ([('metal', (x - t, x + t, 0.0, high, z - t, z + t)) for x, z in posts]
                + [('metal', (-e, e, y, y + 0.06, s - t, s + t)) for y in (0.0, high - 0.06) for s in (-e, e)]
                + [('metal', (s - t, s + t, y, y + 0.06, -e, e)) for y in (0.0, high - 0.06) for s in (-e, e)])
    if kind == 'cage_top':      # FireRed's cage over its two by two: the flat orange top, a base board and the bars of its front
        e = 0.9
        return ([('cage_orange', (-e - 0.03, e + 0.03, 1.15, 1.21, -e - 0.03, e + 0.03)), ('cage_orange', (-e, e, 0.0, 0.18, e, e + 0.04))]
                + [('cage_bar', (x - 0.025, x + 0.025, 0.18, 1.15, e + 0.02, e + 0.07)) for x in (-0.72, -0.48, -0.24, 0.0, 0.24, 0.48, 0.72)])
    if kind == 'case_stand':      # the low round orange stand on the display cabinet's top (0.761), for its rock
        return [('cage_orange', (-w, w, 0.755, 0.83, -d, d)) for w, d in ((0.24, 0.11), (0.19, 0.19), (0.11, 0.24))]
    if kind == 'flap':      # a counter's flap as FireRed draws it: a grey-beige block, a white lip at its far edge and a thin line of the
        return [('flap_face', (a, b, 0.0, 0.74, -0.5, 0.5)),      # counter's red near its front (BUG-5e1a7b85)
                ('flap_lip', (a, b, 0.74, 0.746, -0.5, -0.38)), ('flap_line', (a, b, 0.74, 0.746, 0.28, 0.34))]
    if kind.startswith(('braille_slab', 'wall_braille')):      # FireRed's plate `length` cells wide, its pixels in their places
        lying, px = kind.startswith('braille_slab'), 1 / 16
        dots = BRAILLE_DOTS['sapphire' if kind.endswith('_sapphire') else length]
        def box(x0, x1, row0, row1, lift):      # from the plate's left and its top, in FireRed's pixels
            x = (a + x0 * px, a + x1 * px)
            return (*x, lift, lift + 0.01, row0 * px - 0.5, row1 * px - 0.5) if lying else (*x, 1.05 - row1 * 0.05, 1.05 - row0 * 0.05, lift, lift + 0.01)
        base = 0.05 if lying else 0.04
        return ([('braille_plate', (a, b, 0.0, base, -0.5, 0.5) if lying else (a, b, 0.25, 1.05, 0.0, base))]
                + [(name, box(0, 16 * length, row, row + 1, base)) for row, name in enumerate(BRAILLE_ROWS) if name != 'braille_plate']
                + [('braille_side', box(x, x + 1, 0, 16, base + 0.01)) for x in (0, 16 * length - 1)]
                + [('braille_dot', box(x, x + 1, 8 + n, 9 + n, base + 0.01)) for n, line in enumerate(dots) for x, c in enumerate(line) if c == '#'])
    if kind == 'stone_socket':      # the stone a gem lies on, as FireRed draws it: a block with sides to see, a dark frame round its
        e, w = 0.36, 0.29                      # top, a lighter stepped diamond round a small square hole
        frame = [(-e, e, -e, -w), (-e, e, w, e), (-e, -w, -w, w), (w, e, -w, w)]
        diamond = [(0.08, -0.24, -0.16), (0.16, -0.16, -0.08), (0.24, -0.08, 0.08), (0.16, 0.08, 0.16), (0.08, 0.16, 0.24)]
        return ([('socket_side', (-e, e, 0.0, 0.24, -e, e)), ('socket_stone', (-w, w, 0.24, 0.248, -w, w))]
                + [('socket_frame', (x0, x1, 0.24, 0.25, z0, z1)) for x0, x1, z0, z1 in frame]
                + [('socket_light', (-half, half, 0.248, 0.252, z0, z1)) for half, z0, z1 in diamond]
                + [('socket_hole', (-0.08, 0.08, 0.252, 0.256, -0.08, 0.08))])
    if kind == 'stone_post':      # the pale post at each side of a door in a mound: a shaft, a dark band, a near-white domed cap
        return [(name, (-w, w, y0, y1, -d, d)) for name, r, y0, y1 in (('post_stone', 0.33, 0.0, 1.1), ('post_band', 0.34, 1.1, 1.16),
                ('post_cap', 0.35, 1.16, 1.36), ('post_cap', 0.27, 1.36, 1.44), ('post_cap', 0.15, 1.44, 1.5))
                for w, d in ((r, r * 0.45), (r * 0.78, r * 0.78), (r * 0.45, r))]
    if kind == 'temple_front':      # FireRed's brick front of Tanoby, z 0 its face: the door's storey 1.5, a cornice, a gable in three steps
        brick = [(-1.5, -0.5, 0.0, 1.5), (0.5, 1.5, 0.0, 1.5), (-0.5, 0.5, 1.48, 1.5), (-1.5, 1.5, 1.65, 2.4), (-1.25, 1.25, 2.4, 2.95),
                 (-0.9, -0.2, 2.95, 3.5), (0.2, 0.9, 2.95, 3.5)]      # (the last two leave the notch in its top)
        return ([('temple_brick', (x0, x1, y0, y1, -1.0, 0.0)) for x0, x1, y0, y1 in brick] + [('temple_ledge', (-1.5, 1.5, 1.5, 1.65, -1.0, 0.06))]
                + [('temple_lattice', (x - 0.15, x + 0.15, 0.6, 1.2, 0.0, 0.03)) for x in (-1.25, 1.25)])
    if kind == 'temple_pillar':      # half a cell wide, forward of the face: plain yellow on a grey foot
        return [('temple_foot', (-0.25, 0.25, 0.0, 0.5, -0.25, 0.25)), ('temple_shaft', (-0.25, 0.25, 0.5, 1.5, -0.25, 0.25))]
    if kind == 'temple_steps':      # three pale steps in the doorway, in the door cell's north part: its middle stays clear
        return [('temple_step', (-0.5, 0.5, y - 0.15, y, 0.0, deep)) for y, deep in ((0.15, 0.45), (0.3, 0.3), (0.45, 0.15))]
    if kind == 'partition':      # a thin white wall along z on a counter's top, a cell long, on a grey foot
        return [('post_band', (-0.17, 0.17, 0.0, 0.12, -0.5, 0.5)), ('post_cap', (-0.15, 0.15, 0.12, 0.55, -0.5, 0.5))]
    if kind == 'floor_lamp':      # a round-enough orange lamp lying on a counter's top
        return [('lamp_orange', (-0.11, 0.11, 0.0, 0.05, -0.08, 0.08)), ('lamp_orange', (-0.08, 0.08, 0.0, 0.05, -0.11, 0.11))]
    if kind == 'wall_phone':      # on the wall behind it (z 0): its box, the handset across it
        return [('phone_body', (-0.16, 0.16, 0.55, 0.95, 0.0, 0.08)), ('phone_hand', (-0.14, 0.14, 0.82, 0.9, 0.08, 0.14))]
    if kind == 'wall_screen':      # a computer hung on a wall: a dark rim round a lit face
        return [('screen_rim', (-0.46, 0.46, 0.84, 1.46, 0.0, 0.05)), ('screen_light', (-0.39, 0.39, 0.91, 1.39, 0.05, 0.07))]
    if kind == 'round_mark':      # FireRed's switch where Let's Go has no floor of its own there: a round mark in the sand (BUG-5e1a7c76)
        return [('sand_mark', (-0.38, 0.38, 0.008, 0.008, -0.38, 0.38))]
    if kind == 'floor_switch':      # a pressure plate in its rim, low enough to walk on
        return [('switch_rim', (-0.36, 0.36, 0.0, 0.03, -0.36, 0.36)), ('switch_plate', (-0.26, 0.26, 0.03, 0.06, -0.26, 0.26))]
    if kind == 'plinth':      # a low stone block a thing lies on where no table is beside it to copy
        return [('stone', (-0.3, 0.3, 0.0, 0.45, -0.3, 0.3))]
    if kind == 'kerb':      # a ledge's hop on paving: a low stone edge across its cell
        return [('stone', (a, b, 0.0, 0.1, -0.09, 0.09))]
    if kind == 'floor_arrow':      # a painted arrow on the floor, its head north
        shaft = [('arrow_paint', (-0.09, 0.09, 0.0, 0.014, -0.02, 0.36))]
        return shaft + [('arrow_paint', (-w, w, 0.0, 0.014, z, z + 0.1)) for w, z in ((0.3, -0.12), (0.2, -0.22), (0.1, -0.32))]
    if kind in ('ruby', 'sapphire'):      # a cut stone set on the front of the network machine
        return [(kind + '_stone', (-0.14, 0.14, 0.86, 1.14, 0.46, 0.6))]
    if kind == 'lit_screen':      # a screen's light on the machine's front
        return [('screen_light', (-0.4, 0.4, 0.8, 1.2, 0.48, 0.52))]
    if kind == 'way_shade':      # the shade over a way in between trees: flat, `length` cells wide and SHADE_DEEP long, soft all round
        return [('way_shade', (a, b, 0.0, 0.0, -SHADE_DEEP / 2, SHADE_DEEP / 2))]
    if kind == 'wall_pool':      # a half-round pool, its straight side on the wall (z 0), and the thread of water down the rock over it
        return [('pool', (-0.04, 0.04, 0.0, 1.0, 0.02, 0.06)), ('pool', HalfDisc(1.0, 0.5, 0.012)), ('pool_light', HalfDisc(0.6, 0.32, 0.016))]
    if kind == 'floor_hole':      # a dark mouth in the floor with a broken rim about it
        return [('hole_soft', (-0.46, 0.46, 0.0, 0.012, -0.46, 0.46))]
    if kind == 'stall_pole':      # a market awning's thin post
        return [('stall_pole', (-0.06, 0.06, 0.0, 1.25, -0.06, 0.06))]
    if kind == 'awning':      # a market stall's cloth at its poles' height, its edge hanging in front; its middle a quarter cell north of them
        return [('awning_cloth', (a, b, 1.25, 1.33, -0.75, 0.75)), ('awning_edge', (a, b, 1.07, 1.25, 0.69, 0.75))]
    if kind in ('bm_combg_made', 'wall_cap', 'wall_counter', 'post_ring', 'post_foot'):      # a room's black, cap and counter (made_rooms.walls): the material alone is taken
        return [(kind, (a, b, 0.0, 0.0, 0.0, 0.0))]
    if kind == 'dress_floor':
        return [(kind, (a, b, -0.02, 0.0, -0.5, 0.5))]
    if kind == 'dress_wall':
        return [(kind, (a, b, 0.0, 1.2, -0.5, 0.5))]
    if kind == 'rail':      # a harbour's railing: a post at every cell's edge, two bars
        posts = [('rail_paint', (x - 0.05, x + 0.05, 0.0, 0.62, -0.05, 0.05)) for x in (a + i for i in range(int(length) + 1))]
        return posts + [('rail_paint', (a, b, y, y + 0.06, -0.03, 0.03)) for y in (0.3, 0.56)]
    if kind == 'handrail':      # a lift's bar, out from its back wall (z 0) on two stubs
        stubs = [('metal', (x - 0.03, x + 0.03, 0.72, 0.78, 0.0, 0.12)) for x in (a + 0.2, b - 0.2)]
        return stubs + [('metal', (a + 0.1, b - 0.1, 0.72, 0.8, 0.1, 0.18))]
    if kind == 'lift_panel':      # the floor buttons in their plate, on the wall
        plate = [('metal', (-0.18, 0.18, 0.55, 1.15, 0.0, 0.05))]
        return plate + [('screen_light', (x - 0.04, x + 0.04, y, y + 0.08, 0.05, 0.07)) for x in (-0.07, 0.07) for y in (0.65, 0.8, 0.95)]
    if kind == 'gilt_panel':      # FireRed's tall gold piece, the whole wall high: a yellow head, a pale panel between gold sides, a foot
        sides = [('gilt_side', (x, x + 0.1, 0.3, 2.5, 0.0, 0.1)) for x in (-0.46, 0.36)]
        ends = [('gilt_frame', (-0.36, 0.36, y, y + 0.2, 0.0, 0.08)) for y in (0.3, 2.3)]
        return sides + ends + [('gilt_frame', (-0.46, 0.46, 0.0, 0.3, 0.0, 0.12)), ('gilt_pale', (-0.36, 0.36, 0.5, 2.3, 0.0, 0.04)),
                               ('gilt_head', (-0.48, 0.48, 2.5, 2.9, 0.0, 0.14))]
    if kind == 'wall_box':      # FireRed's grey metal box beside a harbor's door: a lit top edge, a dark slot and a knob
        return ([('box_dark', (-0.36, 0.4, 0.42, 1.12, 0.0, 0.08)), ('box_grey', (-0.36, 0.34, 0.47, 1.12, 0.0, 0.12)),
                 ('box_light', (-0.36, 0.34, 1.12, 1.16, 0.0, 0.12))]
                + [('box_slot', (-0.2, 0.18, 0.93, 1.02, 0.12, 0.13)), ('box_light', (-0.26, -0.18, 0.74, 0.82, 0.12, 0.15))])
    if kind == 'tower_face':      # the Trainer Tower's wall under its roof as FireRed draws it: x from the middle of its 16 cells, its
        z, over, top = 0.5, 0.52, -0.4      # face on the floor's south edge
        out = [('face_blue', (-6.2, 6.2, -6.0, 0.0, z, z + 0.01)), ('face_trim', (-8.0, 8.0, -0.25, 0.0, z, over + 0.01)),
               ('face_shade', (-8.0, 8.0, top, -0.25, z, over))]
        for x in (-4.9, -2.9, -0.9, 1.0, 3.0, 5.0):      # the dark banding, broken by the windows
            runs = ((-6.0, -4.55), (-2.5, top)) if abs(x) in (2.9, 3.0) else ((-6.0, top),)
            out += [('face_band', (x + d - 0.12, x + d + 0.12, y0, y1, z, z + 0.015)) for y0, y1 in runs for d in (-0.22, 0.22)]
        for x in (-3.0, 3.0):      # the two windows: a dark frame, two panes, the lower one's sky, a sill
            out += [('face_frame', (x - 0.85, x + 0.85, -4.45, -2.55, z, over)), ('face_pane', (x - 0.65, x + 0.65, -3.45, -2.75, z, over + 0.01)),
                    ('face_pane', (x - 0.65, x + 0.65, -4.25, -3.55, z, over + 0.01)), ('face_sky', (x - 0.65, x + 0.65, -4.25, -4.0, z, over + 0.015)),
                    ('face_shade', (x - 0.75, x + 0.75, -4.55, -4.45, z, over + 0.02))]
        for side in (-1, 1):      # a slant face of glass at each corner, its green stripes falling to the outside
            def span(a, b):
                return (a, b) if side > 0 else (-b, -a)
            out.append(('face_glass', (*span(6.2, 8.0), -6.0, top, z, z + 0.01)))
            for k in range(4):
                for i in range(6):
                    high = round(-0.6 - 1.5 * k - 0.3 * i, 2)
                    low = max(-6.0, round(high - 0.7, 2))
                    if low < high:
                        out.append(('face_green', (*span(round(6.2 + 0.3 * i, 2), round(6.2 + 0.3 * (i + 1), 2)), low, high, z, over)))
        return out
    if kind == 'curtain':      # a drawn drape on the wall, its rod over it
        folds = [('drape', (x, x + 0.2, 0.0, 1.15, 0.0, 0.08 + 0.04 * (i % 2))) for i, x in enumerate((-0.4, -0.2, 0.0, 0.2))]
        return folds + [('metal', (-0.46, 0.46, 1.15, 1.2, 0.0, 0.1))]
    if kind == 'doll':      # a plush figure sat on the floor: body, head, ears
        ears = [('plush', (x - 0.06, x + 0.06, 0.6, 0.74, -0.04, 0.04)) for x in (-0.12, 0.12)]
        return [('plush', (-0.22, 0.22, 0.0, 0.3, -0.18, 0.18)), ('plush', (-0.17, 0.17, 0.3, 0.6, -0.14, 0.14))] + ears
    if kind == 'statue':      # a figure's shape on its plinth
        return [('stone', (-0.34, 0.34, 0.0, 0.3, -0.34, 0.34)), ('stone', (-0.2, 0.2, 0.3, 0.95, -0.16, 0.16)),
                ('stone', (-0.14, 0.14, 0.95, 1.22, -0.14, 0.14))]
    if kind == 'column':      # a square pillar from floor to head height with its foot and capital
        return [('stone', (-0.4, 0.4, 0.0, 0.14, -0.4, 0.4)), ('stone', (-0.28, 0.28, 0.14, 1.46, -0.28, 0.28)),
                ('stone', (-0.4, 0.4, 1.46, 1.6, -0.4, 0.4))]
    if kind == 'ball_mark':      # FireRed's Poke Ball painted on a floor: a flat square a cell wide whose picture is the round ball, cut to it
        return [('mark_face', (-0.49, 0.49, 0.0, 0.01, -0.49, 0.49))]
    if kind == 'floor_blot':      # NavelRock's round grey blotches (BUG-5e1a7c4c): one flat face over its two by two cells, cut by its own alpha
        return [('blot_face', (-0.5, 0.5, 0.008, 0.008, -0.5, 0.5))]
    if kind == 'snow_lumps':      # FireRed's three lumps of snow leaning together (tiles 0x2CF, 0x2D7), each body in a low collar of its blue
        return [(name, Heap(x - r * wide, x + r * wide, -0.02, -0.02 + (top + 0.02) * high, z - r * wide, z + r * wide))
                for x, z, r, top in ((0.002, -0.1565, 0.22, 0.18), (-0.128, 0.1435, 0.23, 0.19), (0.232, 0.1635, 0.15, 0.12))
                for name, wide, high in (('snow', 1.0, 1.0), ('snow_rim', 1.3, 0.45))]
    if kind == 'pebble_heap':      # FireRed's small ice pebbles (BUG-5e1a7c34): five round heaps over its two by two cells, each on its shade
        return [part for x, z, r in ((-0.13, -0.19, 0.09), (0.24, -0.27, 0.1), (-0.03, 0.01, 0.1), (-0.34, 0.29, 0.07), (-0.04, 0.24, 0.08))
                for part in (('snow_shade', (x - r + 0.015, x + r + 0.015, 0.004, 0.004, z - r + 0.015, z + r + 0.015)), ('pebble', Heap(x - r, x + r, -0.02, r * 0.9, z - r, z + r)))]
    if kind == 'sand_dimples':      # FireRed's speckled patch of pale sand
        return [('dimple', (-0.45, 0.45, 0.008, 0.008, -0.45, 0.45))]
    if kind == 'worn_patch':      # FireRed's ragged patch of brown earth on the sand, two cells wide from half of its north row to the way out
        return [('worn', (-1.1, 1.1, 0.012, 0.012, -0.8, 0.8))]
    if kind == 'pale_specks':      # FireRed's patch of pale specks on a floor
        return [('speck', (-0.42, 0.42, 0.008, 0.008, -0.42, 0.42))]
    if kind == 'floor_crack':      # FireRed's crack: a dark zigzag
        return [('crack', box) for box in ((-0.36, -0.14, 0.0, 0.008, -0.14, -0.08), (-0.18, -0.12, 0.0, 0.008, -0.1, 0.1),
                                           (-0.14, 0.14, 0.0, 0.008, 0.06, 0.12), (0.1, 0.16, 0.0, 0.008, -0.06, 0.08),
                                           (0.14, 0.38, 0.0, 0.008, -0.08, -0.02), (-0.02, 0.04, 0.0, 0.008, 0.1, 0.3))]
    if kind == 'gravel':      # FireRed's patch of grey gravel, its tip
        return [('gravel', (-0.4, 0.4, 0.008, 0.008, -0.3, 0.34))]
    if kind == 'door_mat':      # FireRed's red mat at a door, stretched over its cells
        return [('rug_edge', (-0.5, 0.5, 0.0, 0.008, -0.4, 0.4)), ('rug_cloth', (-0.44, 0.44, 0.008, 0.012, -0.3, 0.3))]
    if kind == 'blue_carpet':      # the Route 16 gate's blue carpet, stretched over its cells
        return [('carpet_edge', (-0.5, 0.5, 0.0, 0.008, -0.5, 0.5)), ('carpet_cloth', (-0.47, 0.47, 0.008, 0.012, -0.47, 0.47))]
    if kind == 'rug':      # a mat one cell square, stretched by its row; a border about it
        return [('rug_edge', (-0.5, 0.5, 0.0, 0.008, -0.5, 0.5)), ('rug_cloth', (-0.44, 0.44, 0.008, 0.012, -0.44, 0.44))]
    if kind == 'ice_spike':      # FireRed's pointed ice: one rounded pillar with a domed top, two of its sides white in the light (BUG-5e1a7c4b)
        rings = ((0.0, 0.36), (0.28, 0.31), (0.95, 0.27), (1.2, 0.22), (1.34, 0.13), (1.42, 0.0))
        return [('snow' if k in (1, 3) else 'ice', facet(rings, k, 12)) for k in range(12)]
    if kind == 'pillar':      # Memorial Pillar's stacked stones: five courses narrowing upward, 2 cells wide at the foot (FireRed's cells)
        courses = ((0.92, 0.0, 0.55), (0.74, 0.55, 1.1), (0.58, 1.1, 1.65), (0.4, 1.65, 2.2), (0.22, 2.2, 2.7))
        return [('stone', (-w, w, low, top, -w, w)) for w, low, top in courses]
    if kind == 'electric_beam':
        posts = [('gate_post', (x, x + 0.25, 0.0, 1.2, -0.125, 0.125)) for x in (a, b - 0.25)]
        return posts + [('gate_beam', (a + 0.25, b - 0.25, y, y + 0.1, -0.05, 0.05)) for y in (0.45, 0.85)]
    if kind == 'counter':
        return [('gate_counter', (a, b, 0.0, 0.66, -0.35, 0.35)), ('gate_counter', (a, b, 0.66, 0.74, -0.42, 0.42))]
    posts = [('gate_barrier', (x, x + 0.18, 0.0, 0.85, -0.09, 0.09)) for x in (a, b - 0.18)]
    return posts + [('gate_barrier', (a + 0.18, b - 0.18, y, y + 0.1, -0.05, 0.05)) for y in (0.35, 0.65)]


class Heap(tuple):
    """A round heap in the box (x0, x1, y0, y1, z0, z1): a low dome, its foot a circle at y0, its crown flat at y1."""

    def __new__(cls, *box):
        return super().__new__(cls, box)


# the snow on an ice cave's rock (BUG-5e1a7c4b): the rock's own top pushed out. Cells, as the rock stands.
SNOW_THICK, SNOW_BAND = 0.05, 0.05
SNOW_DEEP = {'cap': 0.35, 'lump': 0.7}      # how far down the snow lies, of the rock's height: a capped rock's head, a white lump's blue foot


class Skin(tuple):
    """The faces of `triangles` ((n, 3, 3), a piece's own frame) over the line `deep` of its height under its top, cut there, each corner
    pushed out along the piece's smoothed normal by `thick`: by nothing at the line, the whole depth from `band` over it. A block's bounds,
    with its own `quads` [(a normal at each corner, four corners)]."""

    def __new__(cls, triangles, deep, thick, band):
        key = lambda p: tuple(round(float(v), 4) for v in p)
        tri = [[tuple(float(v) for v in p) for p in t] for t in triangles]
        top = max(p[1] for t in tri for p in t)
        line = top - deep * (top - min(p[1] for t in tri for p in t))
        cross = lambda a, b, c: ((b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1]),
                                 (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]),
                                 (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]))
        inward = sum(cross(*t)[1] for t in tri if max(p[1] for p in t) >= top - 0.25 * (top - line)) < 0      # a piece wound the other way
        total = {}
        for t in tri:
            n = cross(*t)
            for p in t:
                at = key(p)
                total[at] = tuple(a + b for a, b in zip(total.get(at, (0.0, 0.0, 0.0)), (-v for v in n) if inward else n))
        unit = lambda v: tuple(c / (math.sqrt(sum(d * d for d in v)) or 1.0) for c in v)
        normal = {at: unit(n) for at, n in total.items()}
        quads = []
        for t in tri:
            poly = []      # (the point on the rock, its normal)
            for i in range(3):
                a, b = t[i], t[(i + 1) % 3]
                if a[1] >= line:
                    poly.append((a, normal[key(a)]))
                if (a[1] >= line) != (b[1] >= line):
                    k = (line - a[1]) / (b[1] - a[1])
                    poly.append((tuple(u + (v - u) * k for u, v in zip(a, b)),
                                 unit(tuple(u + (v - u) * k for u, v in zip(normal[key(a)], normal[key(b)])))))
            if len(poly) < 3 or max(p[1] for p, _ in poly) <= line + 1e-6:
                continue
            out = [(n, tuple(v + d * thick * min(1.0, max(0.0, p[1] - line) / band) ** 0.5 for v, d in zip(p, n))) for p, n in poly]
            if inward:
                out.reverse()
            out += [out[-1]] * (4 - len(out))
            quads.append(([n for n, _ in out], [c for _, c in out]))
        points = [p for _, corners in quads for p in corners]
        self = super().__new__(cls, [f(p[i] for p in points) for i in range(3) for f in (min, max)])
        self.quads = quads
        return self


class HalfDisc(tuple):
    """A flat half round on the ground: its straight side on z 0, `across` cells to each side, `out` cells from the side, `y` high."""

    def __new__(cls, across, out, y, sides=16):
        rim = [(across * math.cos(math.pi * (sides - k) / sides), y, out * math.sin(math.pi * (sides - k) / sides)) for k in range(sides + 1)]
        self = super().__new__(cls, (-across, across, 0.0, y, 0.0, out))
        self.quads = [([(0, 1, 0)] * 4, [(0.0, y, 0.0)] + rim[k:k + 3]) for k in range(0, sides, 2)]
        return self


def heap_faces(x0, x1, y0, y1, z0, z1, sides=14, rings=4):
    """The faces of a `Heap`, as faces() gives an upright block's, with each corner's own normal (four of them) for a soft surface."""
    cx, cz, radius, high = (x0 + x1) / 2, (z0 + z1) / 2, (x1 - x0) / 2, y1 - y0

    def point(ring, side):
        out, turn = ring / rings, 2 * math.pi * (side % sides) / sides
        x, z = math.cos(turn), math.sin(turn)
        slope = 2 * high * out / radius      # of y = y1 - high * out ** 2
        length = math.hypot(slope, 1)
        return (cx + radius * out * x, y1 - high * out * out, cz + radius * out * z), (slope * x / length, 1 / length, slope * z / length)

    for ring in range(rings):
        for side in range(sides):
            four = point(ring + 1, side + 1), point(ring + 1, side), point(ring, side), point(ring, side + 1)
            yield [n for _, n in four], [c for c, _ in four]


# a made cave's wall runs back from its line by these (height, cells) points (made_ground: LEAN over one course), and an opening lies this far
# proud of it
WALL_FACE, PROUD = ((0.0, 0.0), (0.37, 0.2), (0.9, 0.39), (1.0, 0.5)), 0.025


class facet(tuple):
    """One side of a round upright thing through `rings` [(height, radius)], the `k`th of `sides`, turning smoothly: a block's bounds, with its
    own `quads` [(a normal at each corner, four corners)]. Side 2 of 12 looks south."""

    def __new__(cls, rings, k, sides):
        turns = [(math.cos(t), math.sin(t)) for t in (2 * math.pi * k / sides, 2 * math.pi * (k + 1) / sides)]
        quads = []
        for (y0, r0), (y1, r1) in zip(rings, rings[1:]):
            lean = math.atan2(r0 - r1, y1 - y0)
            a, b = [(c * math.cos(lean), math.sin(lean), s * math.cos(lean)) for c, s in turns]
            (c0, s0), (c1, s1) = turns
            quads.append(([b, a, a, b], [(c1 * r0, y0, s1 * r0), (c0 * r0, y0, s0 * r0), (c0 * r1, y1, s0 * r1), (c1 * r1, y1, s1 * r1)]))
        points = [p for _, corners in quads for p in corners]
        self = super().__new__(cls, [f(p[i] for p in points) for i in range(3) for f in (min, max)])
        self.quads = quads
        return self


def faces(x0, x1, y0, y1, z0, z1):
    """The faces (all but the bottom) of an upright block: (normal, four corners)."""
    return [((0, 1, 0), [(x0, y1, z0), (x0, y1, z1), (x1, y1, z1), (x1, y1, z0)]),
            ((0, 0, 1), [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]),
            ((0, 0, -1), [(x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0)]),
            ((1, 0, 0), [(x1, y0, z1), (x1, y0, z0), (x1, y1, z0), (x1, y1, z1)]),
            ((-1, 0, 0), [(x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0)])]


DESK_TOP = 0.65      # cells: the made quiz desk's height over its floor (make_zone.QUIZ_DESK: Let's Go's seat and mount)
CAP = 0.1      # of a wall picture's height: the strip its top wears


def stud_picture(kind, size=16):
    """The plain colour of a Tanoby stud's blue (`stud_blue`) or of the ring about it (`stud_ring`), as FireRed draws them."""
    return Image.new('RGBA', (size, size), OWN[kind])


def repictured(textures, materials, settings, index, picture, suffix='_top', slots=('Texture01',)):
    """(textures, materials, settings, the new material's number): `materials[index]` once more, `<name><suffix>`, with `picture` for its first
    picture (`Texture01`) and all else its own: the same shader, the same light. The lists given stay as they are."""
    textures = list(textures) + [picture]
    swap = lambda slot, old: len(textures) - 1 if slot in slots else old
    material, said = materials[index], settings[index]
    again = dict(material, name=material['name'] + suffix, maps=[(slot, swap(slot, at)) for slot, at in material['maps']])
    told = dict(said, name=said['name'] + suffix, maps=[dict(m, picture=picture) if m['slot'] in slots else m for m in said['maps']])
    return textures, list(materials) + [again], list(settings) + [told], len(materials)


def built(kind, blocks, textures, materials, cut=(), colours=None, top=None):
    """A model (as gfbmdl.load gives one) of `blocks` [(material index, block, (u0, v0, u1, v1))]. `colours`: (of the tops, of the sides), the
    vertex colours (RGBA bytes) the corners carry; none by default. `top` (material, (u0, v0, u1, v1)): what a wall block's top wears
    where the dress names a material of its own for a wall's top."""
    data, by, stride = bytearray(), {}, 36 if colours else 32
    for material, block, (u0, v0, u1, v1) in blocks:
        flat = block[3] - block[2] < 0.02      # a picture on the floor: its top alone, or its sides show the picture as a square line round it
        if isinstance(block, Heap):      # a heap's faces have a normal at each corner
            sides = list(heap_faces(*block))
        else:
            sides = getattr(block, 'quads', None) or [([normal] * 4, corners) for normal, corners in faces(*block)]
        for normals, corners in sides[:1 if flat and material in cut else None]:
            normal = normals[0]
            at = len(data) // stride
            soft = isinstance(block, Heap)
            cap = kind == 'dress_wall' and not soft and normal[1] and not colours
            named = top if cap else None
            for corner, turned, (p, q) in zip(corners, normals, ((0, 0), (1, 0), (1, 1), (0, 1))):
                uv = (u0 + (u1 - u0) * p, v0 + (v1 - v0) * q)
                if named:
                    a, b, c, d = named[1]
                    uv = (a + (c - a) * p, b + (d - b) * q)
                elif kind == 'ball_mark' and normal[1]:      # the picture's top north, its left west (it lay a quarter turn round)
                    uv = (q, 1 - p)
                elif cap:      # a wall's top is its picture's crown, along the run: the whole face laid flat showed stripe and skirting
                    uv = (u0 + (u1 - u0) * q, v0 + (v1 - v0) * CAP * p)
                data += struct.pack('<8f', *[c * UNITS for c in corner], *turned, *uv)
                if colours:
                    data += struct.pack('<4B', *colours[0 if (turned if soft else normal)[1] else 1])
            by.setdefault(named[0] if named else material, []).extend([at, at + 1, at + 2, at, at + 2, at + 3])
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2)] + ([dict(type=7, fmt=8, count=4)] if colours else [])
    polys = [dict(material=m, faces=f) for m, f in by.items()]
    return dict(textures=textures, materials=materials, bones=[BONE], groups=[dict(bone=0, mesh=0)], meshes=[dict(polys=polys, attrs=attrs, data=bytes(data))])


def dark_skin(triangles):
    """(model, materials, texture folder) of the black skin of a cave's way out: `triangles` [3 x (x, y, z, alpha 0..1) in cells], blended
    by its corners' alpha (a material named a shadow is blended, not cut)."""
    data = bytearray()
    for triangle in triangles:
        u, v = [triangle[1][i] - triangle[0][i] for i in range(3)], [triangle[2][i] - triangle[0][i] for i in range(3)]
        normal = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        length = math.sqrt(sum(n * n for n in normal)) or 1.0
        for p in triangle:
            data += struct.pack('<8f', *[v * UNITS for v in p[:3]], *(n / length for n in normal), 0.5, 0.5)
            data += struct.pack('<4B', 0, 0, 0, round(p[3] * 255))
    folder = tempfile.mkdtemp()
    name = 'shadow_way'
    Image.new('RGBA', (8, 8), (0, 0, 0, 255)).save(os.path.join(folder, name + '.png'))
    cut = dict(BlendMode=5)
    materials = [dict(name=name, shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values=cut, colors={})]
    settings = [dict(name=name, shader='FieldObjectShader', switches={}, values=cut, colors={}, render={}, maps=[dict(slot='Texture01', picture=name, sampler={})])]
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=7, fmt=8, count=4)]
    polys = [dict(material=0, faces=list(range(3 * len(triangles))))]
    model = dict(textures=[name], materials=materials, bones=[BONE], groups=[dict(bone=0, mesh=0)], meshes=[dict(polys=polys, attrs=attrs, data=bytes(data))])
    return model, settings, folder


def tilt(model, a, b):
    """Shear a made model (own()) so that its foot lies along a face rising `a` a cell east and `b` a cell south; its normals with it."""
    for mesh in model['meshes']:
        data = bytearray(mesh['data'])
        stride = 36 if any(at['type'] == 7 for at in mesh['attrs']) else 32
        for at in range(0, len(data), stride):
            x, y, z, nx, ny, nz = struct.unpack_from('<6f', data, at)
            out = (nx - a * ny, ny, nz - b * ny)
            length = math.sqrt(sum(v * v for v in out)) or 1.0
            struct.pack_into('<6f', data, at, x, y + a * x + b * z, z, *(v / length for v in out))
        mesh['data'] = bytes(data)


def worn_of(model, kind, triangles):
    """(the zone's own material for `kind`, the patch of picture it covers), or None."""
    word = WORN.get(kind)
    if not (model and word):
        return None
    for index, material in enumerate(model['materials']):
        if word in material['name'].lower():
            uv = [p for m, _, three in triangles(model, (0, 0)) if m == index for p in three]
            if uv:
                return index, (min(p[0] for p in uv), min(p[1] for p in uv), max(p[0] for p in uv), max(p[1] for p in uv))
    return None


def north_picture(kind, size=128):
    """The Tanoby chambers' north wall as FireRed draws it: yellow brick (`brick`, a cell's square of it, tiling), and between the bricks'
    runs a grey panel in a yellow frame with a ring on it (`pillar`, once over the wall's height)."""
    mortar, light, dark = (132, 112, 58, 255), (214, 194, 98, 255), (186, 160, 80, 255)
    out = Image.new('RGBA', (size, size), mortar)
    draw = ImageDraw.Draw(out)
    if kind == 'brick':
        high, long, gap = size // 4, size // 2, max(2, size // 40)
        for row in range(4):
            for k in range(-1, 3):
                x = k * long + (row % 2) * long // 2
                draw.rectangle((x + gap, row * high + gap, x + long - 1, (row + 1) * high - 1), fill=light if (row + k) % 3 else dark)
        return out
    if kind == 'lattice':      # the temple front's window: a dark panel, a pale grid three wide and five high, in a yellow frame
        draw.rectangle((0, 0, size, size), fill=light)
        draw.rectangle((size // 8, size // 8, size - size // 8, size - size // 8), fill=(72, 74, 100, 255))
        for i in (1, 2):
            x = size // 8 + i * (size * 3 // 4) // 3
            draw.rectangle((x - size // 40, size // 8, x + size // 40, size - size // 8), fill=light)
        for i in (1, 2, 3, 4):
            y = size // 8 + i * (size * 3 // 4) // 5
            draw.rectangle((size // 8, y - size // 40, size - size // 8, y + size // 40), fill=light)
        return out
    draw.rectangle((size // 16, 0, size - size // 16, size), fill=light)
    draw.rectangle((size // 5, size // 12, size - size // 5, size - size // 12), fill=(116, 110, 114, 255))
    draw.ellipse((size * 0.4, size * 0.45, size * 0.6, size * 0.55), outline=(188, 188, 180, 255), width=max(2, size // 32))
    return out


def hole_picture(size=128):
    """A hole in the floor as Let's Go draws one: black inside, going over in steps to a dim edge of no frame, its outline not quite round."""
    out = Image.new('RGBA', (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(out)
    rng = random.Random(3)
    rough = [rng.uniform(0.94, 1.0) for _ in range(24)]
    for step in range(16):
        t = step / 15      # 0 the edge, 1 the black middle
        reach = size * (0.43 - 0.2 * t)
        shade = tuple(int(a + (b - a) * min(1.0, t * 1.2)) for a, b in zip((66, 56, 50), (8, 6, 8)))
        draw.polygon([(size / 2 + math.cos(i * math.pi / 12) * reach * r, size / 2 + math.sin(i * math.pi / 12) * reach * r) for i, r in enumerate(rough)], fill=shade + (255,))
    return out


MARK = dict(top=(72, 132, 208), low=(196, 224, 246), band=(44, 80, 148))      # the ball's halves and its band


def ball_picture(size=256):
    """The floor's Poke Ball, round with a smooth edge: the top half dark, the low half pale, the band across and the button in it."""
    big = size * 4
    out = Image.new('RGBA', (big, big), (0, 0, 0, 0))
    draw = ImageDraw.Draw(out)
    whole = (0, 0, big - 1, big - 1)
    draw.pieslice(whole, 180, 360, fill=MARK['top'] + (255,))
    draw.pieslice(whole, 0, 180, fill=MARK['low'] + (255,))
    disc = Image.new('L', (big, big), 0)
    ImageDraw.Draw(disc).ellipse(whole, fill=255)
    band = Image.new('L', (big, big), 0)
    ImageDraw.Draw(band).rectangle((0, big * 0.45, big, big * 0.55), fill=255)
    out.paste(MARK['band'] + (255,), (0, 0), Image.composite(band, Image.new('L', (big, big), 0), disc))
    button = (big * 0.37, big * 0.37, big * 0.63, big * 0.63)
    draw.ellipse(button, fill=MARK['band'] + (255,))
    draw.ellipse(tuple(v + d * big * 0.04 for v, d in zip(button, (1, 1, -1, -1))), fill=MARK['low'] + (255,))
    return out.resize((size, size), Image.LANCZOS)


def speck_picture(name, size=128, dots=170, radius=(0.022, 0.045), seed=5):
    """FireRed's patch of specks: round dots of OWN[name], thick at the middle and thinning outward, the rest clear."""
    out = Image.new('RGBA', (size, size), (0, 0, 0, 0))
    draw, rng = ImageDraw.Draw(out), random.Random(seed)
    for _ in range(dots):
        reach, turn = 0.44 * size * rng.random(), rng.uniform(0, 2 * math.pi)      # even in the radius: thick at the middle
        x, y, r = size / 2 + math.cos(turn) * reach, size / 2 + math.sin(turn) * reach, size * rng.uniform(*radius)
        draw.ellipse((x - r, y - r, x + r, y + r), fill=OWN[name][:3] + (255,))
    return out


def disc_picture(name='snow_shade', size=128):
    """A flat round disc of OWN[name] for the shade under a heap, its outline not quite round, the rest clear."""
    out = Image.new('RGBA', (size, size), (0, 0, 0, 0))
    rng = random.Random(7)
    rough = [rng.uniform(0.93, 1.0) for _ in range(24)]
    ImageDraw.Draw(out).polygon([(size / 2 + math.cos(i * math.pi / 12) * size * 0.49 * r, size / 2 + math.sin(i * math.pi / 12) * size * 0.49 * r)
                                 for i, r in enumerate(rough)], fill=OWN[name][:3] + (255,))
    return out


def worn_picture(width=176, high=128, seed=11):
    """FireRed's patch of worn earth: OWN['worn'] in a ragged outline with a soft edge, whole inside, a few pale grains on it."""
    rng = random.Random(seed)
    edge = width / 22      # the outline's inset from the picture's sides, so that the soft edge is not cut
    corners = [(edge * 2, edge), (width / 2, edge * 1.4), (width - edge * 2, edge), (width - edge, high / 2), (width - edge * 2.2, high - edge),
               (width / 2, high - edge * 0.8), (edge * 2.2, high - edge), (edge, high / 2)]
    rough = []
    for (ax, ay), (bx, by) in zip(corners, corners[1:] + corners[:1]):
        rough += [(ax + (bx - ax) * t / 6 + rng.uniform(-3, 3), ay + (by - ay) * t / 6 + rng.uniform(-3, 3)) for t in range(6)]
    alpha = Image.new('L', (width, high), 0)
    ImageDraw.Draw(alpha).polygon(rough, fill=255)
    out = Image.new('RGBA', (width, high), OWN['worn'][:3] + (0,))
    draw = ImageDraw.Draw(out)
    for _ in range(26):
        x, y = rng.uniform(edge * 3, width - edge * 3), rng.uniform(edge * 2.5, high - edge * 2.5)
        draw.rectangle((x, y, x + 3, y + 3), fill=(176, 152, 104, 0))
    out.putalpha(alpha.filter(ImageFilter.GaussianBlur(3)))
    return out


# a material whose face is cut to a made picture (clear round its shape): {name: the picture's maker}
SOFT = {'worn': lambda: worn_picture(), 'sand_mark': lambda: disc_picture('sand_mark'), 'hole_soft': lambda: hole_picture(), 'mark_face': lambda: ball_picture(), 'snow_shade': lambda: disc_picture(),
        'dimple': lambda: speck_picture('dimple'), 'speck': lambda: speck_picture('speck', dots=120, seed=13),
        'gravel': lambda: speck_picture('gravel', dots=240, radius=(0.028, 0.055), seed=9)}


SHADE_DEEP = 3.5      # cells: the shade over a way in between trees, from the door row's middle to a cell past the closing fir's foot row
SHADE_DARK = 190      # of 255: its alpha where it is darkest


# NavelRock's three blotches as its 2x2 tiles draw them: (middle across, down, half wide, half deep) in shares of the two cells
BLOTS = ((0.39, 0.18, 0.11, 0.095), (0.74, 0.46, 0.145, 0.125), (0.375, 0.73, 0.25, 0.205))


# the blot's shade, of 255: rim and middle. FireRed's blot is 0.77 (ALTERING CAVE) and 0.81 (DOTTED HOLE) of its floor as shown, so ours is
# a black shade over whatever floor it lies on (blended in linear light), never a colour of its own (lighter than a dim floor, BUG-5e1a7c4c)
BLOT_RIM, BLOT_MIDDLE = 115, 97


def blot_picture(size=128):
    """FireRed's round grey blotches, each a middle in a darker rim, their edges soft and round (no square tile): a shade on the floor."""
    big = size * 4
    alpha = Image.new('L', (big, big), 0)
    cover = ImageDraw.Draw(alpha)
    for x, y, wide, deep in BLOTS:
        box = lambda s: ((x - wide * s) * big, (y - deep * s) * big, (x + wide * s) * big, (y + deep * s) * big)
        cover.ellipse(box(1.0), fill=BLOT_RIM)
        cover.ellipse(box(0.72), fill=BLOT_MIDDLE)
    out = Image.new('RGBA', (big, big), (0, 0, 0, 0))
    out.putalpha(alpha.filter(ImageFilter.GaussianBlur(big / 70)))
    return out.resize((size, size), Image.LANCZOS)


def shade_band(width=96, across=80, sides=0.3):
    """FireRed's shade between the trees of a way in: black, its left end the far end. From there it comes up from nothing over a cell, is
    SHADE_DARK to 2.25 cells, falls to 0.6 of it at the door row's far edge and to nothing half a cell further; and it comes up from nothing
    over `sides` of the width at each side. No straight edge anywhere: its ends and sides lie under the firs' crowns as the camera sees them."""
    smooth = lambda t: max(0.0, min(1.0, t)) ** 2 * (3 - 2 * max(0.0, min(1.0, t)))
    out = Image.new('RGBA', (width, across), (0, 0, 0, 0))
    for x in range(width):
        a = x / (width - 1) * SHADE_DEEP
        along = smooth(a) if a <= 2.25 else 1 - 0.4 * (a - 2.25) / 0.75 if a <= 3.0 else 0.6 * smooth((SHADE_DEEP - a) / 0.5)
        for y in range(across):
            u = y / (across - 1)
            out.putpixel((x, y), (0, 0, 0, round(SHADE_DARK * along * smooth(min(u, 1 - u) / sides))))
    return out


def own(kind, length, blocks=None):
    """(model, materials, texture folder) of the gate in our own flat colours; `blocks`: [(own material, block)] in place of parts()'s."""
    blocks = blocks or parts(kind, length)
    names = list(dict.fromkeys(n for n, _ in blocks))
    folder = tempfile.mkdtemp()
    for name in names:
        picture = (north_picture('brick') if name == 'temple_brick' else north_picture('lattice') if name == 'temple_lattice' else
                   SOFT[name]() if name in SOFT else blot_picture() if name == 'blot_face' else
                   shade_band(sides=1.5 / length) if name == 'way_shade' else Image.new('RGBA', (8, 8), OWN[name]))
        picture.save(os.path.join(folder, name + '.png'))
    # clear round the hole and the ball; the shade is laid over the ground by its own alpha (BlendMode 5)
    cut = lambda n: ((dict(DiscardEnable=True), dict(DiscardValuie=0.5)) if n in SOFT else
                     ({}, dict(BlendMode=5)) if n in ('way_shade', 'blot_face') else
                     # a wall thing takes no shadow, as Let's Go's own: its head, further out than the rest, shaded all of it green
                     (dict(ReceiveShadow=False), {}) if n.startswith('gilt_') else ({}, {}))
    materials = [dict(name=n, shader='FieldObjectShader', maps=[('Texture01', i)], switches=cut(n)[0], values=cut(n)[1], colors={}) for i, n in enumerate(names)]
    settings = [dict(name=n, shader='FieldObjectShader', switches=cut(n)[0], values=cut(n)[1], colors={}, render={}, maps=[dict(slot='Texture01', picture=n, sampler={})]) for n in names]
    # the brick picture is one cell's square: a block takes as much of it as it is wide and high
    taken = lambda n, b: (0, 0, b[1] - b[0], b[3] - b[2]) if n == 'temple_brick' else (0, 0, 1, 1)
    model = built(kind, [(names.index(n), block, taken(n, block)) for n, block in blocks], names, materials, [i for i, n in enumerate(names) if n in SOFT or n in ('way_shade', 'blot_face')])
    return model, settings, folder
