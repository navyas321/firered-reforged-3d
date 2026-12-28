"""A move's mesh is read with U and V as its file holds them: every mesh program takes V as it stands, and nothing turns it (design 12-28,
part C). Needs FIRERED_LETSGO_ROMFS; skipped without it. Run: python -m pytest tools/letsgo/test_move_mesh_v.py"""
import glob
import math
import os
import struct

import pytest

import lg_particle
from moves import lg_particles, lg_program, made

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')
PARTICLE = os.path.join(ROMFS, 'bin', 'battle', 'waza', 'particle')
needs_files = pytest.mark.skipif(not (ROMFS and os.path.isdir(PARTICLE)), reason="needs the player's Let's Go files")


def mesh(move, name, emitter):
    with open(os.path.join(PARTICLE, move, name + '.ptcl'), 'rb') as f:
        return next(e['mesh'] for e in lg_particles.read(f.read()) if e['name'] == emitter and 'mesh' in e)


def rows_by_radius(m):
    """(V at the innermost points, V at the outermost) of a flat ring."""
    far = [math.hypot(p[0], p[1]) for p in m['pos']]
    return tuple(sum(uv[1] for r, uv in zip(far, m['uv']) if abs(r - edge) < 0.5) / sum(abs(r - edge) < 0.5 for r in far)
                 for edge in (min(far), max(far)))


def as_filed(move, name, emitter):
    """The same mesh's picture places as the file holds them."""
    with open(os.path.join(PARTICLE, move, name + '.ptcl'), 'rb') as f:
        data = f.read()
    flat = lg_particle.flatten(lg_particle.walk(data, 0x40))
    for es in (s for s in flat if s['tag'] == 'ESET'):
        for e in (k for k in flat if k['tag'] == 'EMTR' and es['at'] < k['at'] < es['at'] + es['size']):
            if lg_particle.cstr(data, e['data'] + 0x10) == emitter:
                number = struct.unpack_from('<Q', data, e['data'] + lg_particles.PRIMITIVE)[0]
                return lg_particles._meshes(data, flat)[number]['uv']


@needs_files
def test_a_clamped_picture_s_mesh_is_as_filed():
    of = ('ew030', 'ew030_df_hit', 'roll')
    assert mesh(*of)['uv'] == as_filed(*of)


def middle_v(m):
    """(V of the points on the axis, V of the outermost ones) of a dish."""
    far = [math.hypot(p[0], p[1]) for p in m['pos']]
    edge = max(far)
    return (sum(uv[1] for r, uv in zip(far, m['uv']) if r < 0.5) / sum(r < 0.5 for r in far),
            sum(uv[1] for r, uv in zip(far, m['uv']) if abs(r - edge) < 0.5) / sum(abs(r - edge) < 0.5 for r in far))


@needs_files
def test_a_clamped_picture_with_a_start_or_a_sheet_is_as_filed():
    """A picture clamped down whose file gives it a start or a slide down, or whose sheet has cells under one another, is laid as the file
    lays the mesh (design 12-28, rings and bursts: TRI ATTACK's rings, JUMP KICK's crown)."""
    inner, outer = rows_by_radius(mesh('ew161', 'ew161_fire_tail', 'ring'))
    assert inner > 0.9 and outer < 0.1, (inner, outer)
    for name in ('hit_ring_back2', 'hit_ring'):
        at_axis, at_rim = middle_v(mesh('ew026', 'ew026_foot', name))
        assert at_axis > 0.99 and at_rim < 0.01, (name, at_axis, at_rim)


def lit_to(move, name, emitter, age, step=0.570):
    """The largest radius of the ring the picture lights `age` frames on: the maker's own record (`made.merge`), the player's sum (V times
    the down times, plus the slide by age, plus where it starts), the clamped picture whole from `step` down (measured in its file)."""
    with open(os.path.join(PARTICLE, move, name + '.ptcl'), 'rb') as f:
        record = next(e for e in lg_particles.read(f.read(), places=True) if e['name'] == emitter and 'mesh' in e)
    slot = {'slot': 0, 'picture': 'p', 'file': 'p', 'across': 1, 'down': 1, 'frames': 1, 'wrap': ['repeat', 'clamp'], 'repeat': [1, 1]}
    e, = made.merge({'steps': []}, {'f': [record]}, {'f': {'emitters': [{'name': emitter, 'slots': [slot]}]}})['files']['f']
    m = e['mesh']
    times, slid = e['slide'][0][1], e['slide'][0][3]
    start = e.get('slide_at', [[0, 0]])[0][1]
    lit = [math.hypot(p[0], p[1]) for p, uv in zip(m['pos'], m['uv']) if min(max(uv[1] * times + slid * age + start, 0.0), 1.0) >= step]
    rows = sorted({(round(math.hypot(p[0], p[1]), 2), uv[1]) for p, uv in zip(m['pos'], m['uv'])})
    # between two rows the step falls where V meets it
    found = max(lit, default=0.0)
    for (r0, v0), (r1, v1) in zip(rows, rows[1:]):
        a, b = (min(max(v * times + slid * age + start, 0.0), 1.0) for v in (v0, v1))
        if a >= step > b:
            found = max(found, r0 + (r1 - r0) * (a - step) / (a - b))
    return found


@needs_files
def test_tri_attack_s_ring_is_a_thin_line_over_its_life():
    of = ('ew161', 'ew161_fire_tail', 'ring')
    assert 21.5 < lit_to(*of, 0) < 22.5, lit_to(*of, 0)
    assert lit_to(*of, 8) < 19.5, lit_to(*of, 8)
    assert lit_to(*of, 12) == 0.0, lit_to(*of, 12)


@needs_files
def test_every_mesh_is_read_as_its_file_holds_it():
    for of in (('ew063', 'ew063_hitbeam', 'hit'), ('ew034', 'ew034_jump', 'nor_circle01'), ('ew076', 'ew076_beam', 'ring_add'),
               ('ew161', 'ew161_fire_tail', 'ring'), ('ew026', 'ew026_foot', 'hit_ring'), ('ew030', 'ew030_df_hit', 'roll')):
        assert mesh(*of)['uv'] == as_filed(*of), of


@needs_files
def test_hyper_beam_s_hit_wears_its_torn_tips_on_its_rim():
    m = mesh('ew063', 'ew063_hitbeam', 'hit')
    inner = [uv[1] for p, uv in zip(m['pos'], m['uv']) if p[2] == 0 and math.hypot(p[0], p[1]) < 232]
    rim = [uv[1] for p, uv in zip(m['pos'], m['uv']) if math.hypot(p[0], p[1]) > 300]
    assert inner and 0.5 < sum(inner) / len(inner) < 0.6, inner[:8]
    assert rim and max(rim) < 0.2, max(rim)


@needs_files
def test_no_mesh_program_turns_v_but_by_its_chance_flag():
    """Why the rule is the file's: a mesh's V is turned in a program only inside two IFs (a bit of the word at 0x50 and the particle's
    chance), and no mesh emitter of the moves sets either bit."""
    seen = 0
    for path in glob.glob(os.path.join(PARTICLE, '*', '*.ptcl')):
        with open(path, 'rb') as f:
            data = f.read()
        flat = lg_particle.flatten(lg_particle.walk(data, 0x40))
        texts = lg_program.programs(data)
        for k in (k for k in flat if k['tag'] == 'EMTR'):
            block = data[k['data']:]
            if not struct.unpack_from('<Q', block, lg_particles.PRIMITIVE)[0]:
                continue
            program = struct.unpack_from('<I', block, lg_program.PROGRAM)[0]
            if program >= len(texts):
                continue
            seen += 1
            assert not struct.unpack_from('<I', block, 0x50)[0] & (3 << 19), path
            depth = 0
            for line in texts[program][0].splitlines():
                word = line.strip()
                depth += word.startswith('IF ') - word.startswith('ENDIF')
                assert '-vertex.attrib[1].y' not in word or depth >= 2, (path, line)
    assert seen > 500, seen


@needs_files
def test_a_move_s_card_in_its_emitter_s_plane_leans_as_the_emitter_is_turned():
    """PSYBEAM's white lines (BUG-5e1a7bfd) are cards in their emitter's plane (0x8aa 3) of an emitter turned a quarter about x, so they
    lie along the beam; a move's card kept no plane and stood upright."""
    with open(os.path.join(PARTICLE, 'ew060', 'ew060_at_beam.ptcl'), 'rb') as f:
        cards = {e['name']: e for e in lg_particles.read(f.read())}
    assert cards['lines']['plane'] == [1.5708, 0.0, 0.0], cards['lines'].get('plane')
    assert 'plane' not in cards['glow']


EFFECTS = os.environ.get('FIRERED_LETSGO_EFFECTS', '')      # a made `letsgo_effects` folder: its effects.json and its pictures
needs_effects = pytest.mark.skipif(not (ROMFS and os.path.isfile(os.path.join(EFFECTS, 'effects.json'))),
                                   reason="needs the player's Let's Go files and the effects made of them (FIRERED_LETSGO_EFFECTS)")


def lit_share(e, out, row):
    """The share of a flat mesh's area that shows (alpha over a half) at the sheet's cell `row`: the two pictures as the player lays
    them, the second by its own keys (else in the first's cell), then the cut's sum with the particle's alpha one."""
    from PIL import Image
    worn = [e['picture'], e['picture']['second']]
    images = []
    for one in worn:
        with Image.open(os.path.join(out, one['file'])) as img:
            images.append(img.convert('RGBA').getchannel('A'))
    age = next(t for t, at in worn[0]['frames_at'] if int(at * worn[0]['down']) == row)
    rows = [row, row]
    if 'frames_at' in worn[1]:
        rows[1] = int([at for t, at in worn[1]['frames_at'] if t <= age][-1] * worn[1]['down'])
    wraps, slides = e['picture']['wrap'], e.get('slide') or [[1.0, 1.0, 0.0, 0.0]] * 2

    def read(k, u, v):
        tx, ty, sx, sy = slides[k]
        at = [u * tx + sx * age, v * ty + sy * age]
        at = [x % 1.0 if wrap == 'repeat' else min(max(x, 0.0), 0.999) for x, wrap in zip(at, wraps[k])]
        width, height = images[k].size
        cell = height / worn[k]['down']
        return images[k].getpixel((int(at[0] * width), int((rows[k] + at[1]) * cell))) / 255.0

    m = e['mesh']
    shown = whole = 0.0
    for i in range(0, len(m['tris']), 3):
        corners = m['tris'][i:i + 3]
        a, b, c = (m['pos'][n] for n in corners)
        side = [[p[n] - a[n] for n in range(3)] for p in (b, c)]
        cross = [side[0][1] * side[1][2] - side[0][2] * side[1][1], side[0][2] * side[1][0] - side[0][0] * side[1][2],
                 side[0][0] * side[1][1] - side[0][1] * side[1][0]]
        area = math.sqrt(sum(x * x for x in cross)) / 2
        # six places inside each triangle
        places = ((4, 1, 1), (1, 4, 1), (1, 1, 4), (3, 2, 1), (1, 3, 2), (2, 1, 3))
        for share in places:
            mixed = lambda of: sum(w * of[n] for w, n in zip(share, corners)) / 6
            u = sum(w * m['uv'][n][0] for w, n in zip(share, corners)) / 6
            v = sum(w * m['uv'][n][1] for w, n in zip(share, corners)) / 6
            alpha = 2 * (read(0, u, v) * read(1, u, v) * mixed(m['alpha']))
            shown += area * (alpha > 0.5)
            whole += area
    return shown / whole


@needs_effects
def test_jump_kick_s_crown_is_seen(tmp_path):
    """BUG-5e1a7be5: the torn burst behind the sole was in none of our pictures: its second picture hid all but specks (the game's
    share of the dish that shows is 0.09 at the sheet's third cell, by the design's sum; ours was 0.004)."""
    import json
    import shutil
    import import_letsgo_effects
    shutil.copytree(os.path.join(EFFECTS, 'pictures'), tmp_path / 'pictures')
    with open(os.path.join(EFFECTS, 'effects.json'), encoding='utf-8') as f:
        manifest = json.load(f)
    assert made.make(os.path.join(ROMFS, import_letsgo_effects.WAZA), str(tmp_path), manifest, moves=[26]) == [26]
    with open(tmp_path / 'made' / '26.json', encoding='utf-8') as f:
        files = json.load(f)['files']
    e, = [e for e in files['ew026_foot.ptcl'] if e['name'] == 'hit_ring']
    shares = [lit_share(e, str(tmp_path), row) for row in (3, 4)]
    print('lit share of the crown at cells 3 and 4: %.4f, %.4f' % tuple(shares))
    assert min(shares) >= 0.045, shares
